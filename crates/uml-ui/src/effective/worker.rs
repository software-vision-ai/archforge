//! One background worker per open project for its packages' effective results (design, "Effective
//! result identity, caching and limits": "one resolver worker per open project with one active
//! job and, for the window and for agents each, one replaceable newest pending request"). UML's
//! state holds it, so it is parked with its project and dropped with it.
//!
//! A request copies the model on the interface thread, refused before the copy past the snapshot
//! records ([`freeze_within`]), and hands the copy to a job on craft-host's [`JobQueue`], one lane,
//! whose thread starts with the first request. Who asks keeps its requests apart ([`Requester`]):
//! the window's tabs, which share one, and the agents. A newer request for another context cancels
//! its own requester's job, running or waiting, and never the other's, so one job runs at a time
//! and each requester has at most one, the one asked first running first: neither waits behind
//! more than one of the other's. The same context asked again by the same requester is its
//! request already pending; asked by the other while its request for the same result is pending,
//! it is a request of its own that waits on that request's job, with no copy and no job of its
//! own, so the two asking alike wait on one resolve, and calling off either leaves the job to the
//! other. The job draws its scene in the time of the earliest request still waiting on it, the
//! other's once that one is called off, even while it draws. A scene stopped at the deadline of a
//! request still waiting answers that one, and a request that joined later is drawn again in its
//! own time, from the store the job rebuilt and the result it resolved ([`Work`]), neither rebuilt
//! nor resolved again. A result is
//! published only when it answers a request still wanted: the same job, and the same project,
//! inspected revision and package as that request and as the project shows now. The deadline is
//! measured on the interface thread from egui's input time, and while a request is pending a
//! repaint is asked for by the time it falls due, so it is checked with no input; past it its job's
//! cancel flag is set, unless the other requester's request waits on that job, and the request
//! fails as `DeadlineExceeded`, and asking again is a new request. A job stops
//! drawing its scene a tenth of the deadline before it ([`drawing_time`]), so the records it
//! resolved are published with a scene that names the deadline as its limit; such a scene is drawn
//! again when it is asked for again, not read from the cache, as its time ran out on the machine's
//! load, not on the model. Dropping the
//! worker cancels its job and drops the one waiting; the lane's thread ends when the job has.
//! A thread the system refuses (always on the web, which has none) fails the request.
//!
//! A published result goes into the project's cache ([`Cache`]), and a request whose result the
//! cache holds is answered from it at once, ready, with no job (ADR 0006: "ready when the
//! project's cache already holds the result"). Parking the project cancels the request pending
//! and keeps the cache; a new session generation clears both ([`Worker::park`], [`Worker::clear`]).
//!
//! What resolves a job is given to the worker, so tests give their own; [`resolve_frozen`] is
//! UML's resolver over the rebuilt copy, which also arranges the result's temporary scene there, in
//! the words of the language the request was made in (398-M): a result kept in another language's
//! words, or under other limits, is resolved again, not read from the cache. The view and the agents' requests reach the
//! same worker, and a request the project cannot be asked for as it is (a model invalid as stored)
//! fails there at once, with no job ([`Worker::refuse`]).

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::cache::{Cache, Key, Published, Resolved, out_of_time};
use archforge_engine::InvalidStoredModel;
use archforge_mof::{Frozen, Store, Uuid};
use archforge_notations::{Notations, SnapshotError, freeze_within};
use archforge_shell_api::i18n;
use archforge_uml::effective::scene::scene;
use archforge_uml::effective::{EffectiveResult, Inspected, ResolveError, ResultContext, resolve};
use archforge_uml::limits::{Budget, LimitReached, Limits, Stopped};
use archforge_uml::package_relationships::invalid_stored;
use craft_host::queue::{JobQueue, Priority, QueueCounts, QueueOptions, QueueOrder};
use craft_host::{Jobs, Wake};

/// What a job resolves: the context and number of its request, the work it starts from ([`Work`]),
/// shared with a request that waits on it (locked only so it may be sent: one lane, so one job
/// reads it at a time), the limits it runs under, the language its scene's words are in, by its
/// code, and when the earliest request still waiting on it was made, by the clock, which its
/// scene's time counts from (none on the web, which reads none), moved to the other's when that one
/// is called off.
pub struct Job {
    pub context: ResultContext,
    pub request: u64,
    pub work: Arc<Mutex<Work>>,
    pub limits: Limits,
    pub language: &'static str,
    pub asked: Arc<Mutex<Option<Instant>>>,
}

/// What the requests waiting on one job share of it: the model copied for the first, and, once a
/// job over it drew a scene that stopped at its deadline, the store it rebuilt, the result it
/// resolved and the work both took, so a request that joined later only draws the scene again, in
/// its own time, spending that work again.
pub enum Work {
    Copied(Frozen),
    Resolved { store: Store, result: Arc<EffectiveResult>, spent: u64 },
}

/// Why a request gave no result.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// A snapshot limit was reached copying or rebuilding the model; asking again unchanged
    /// reaches it again.
    Limit(LimitReached),
    /// The resolver refused or stopped.
    Resolve(ResolveError),
    /// The request was still pending at its deadline; asking again may finish.
    DeadlineExceeded,
    /// The request was cancelled.
    Cancelled,
    /// The project shows another revision or version than the request was made for.
    Expired,
    /// The session was opened on a model that breaks, as stored, rules no edit can break, and the
    /// model still breaks them: which, and how many in all. No job ran; once they are corrected,
    /// asking again runs.
    InvalidStoredModel(Box<InvalidStoredModel>),
    /// The model copied for the request did not build again. The cause is what the model holds, or
    /// the history of the version shown, not the moment, so asking again unchanged fails the same
    /// way: what did not build, said for the log.
    Unbuildable(String),
    /// No thread could run the job, the job ended without an answer, or its answer was for another
    /// context: what went wrong, said for the log.
    Unavailable(String),
}

impl From<Stopped> for Failure {
    /// A limit reached, or cancelled.
    fn from(stopped: Stopped) -> Failure {
        match stopped {
            Stopped::Limit(limit) => Failure::Limit(limit),
            Stopped::Cancelled => Failure::Cancelled,
        }
    }
}

impl From<SnapshotError> for Failure {
    /// A copy that stopped, or did not build.
    fn from(error: SnapshotError) -> Failure {
        match error {
            SnapshotError::Stopped(stopped) => stopped.into(),
            SnapshotError::Unbuildable(why) => Failure::Unbuildable(why),
        }
    }
}

impl From<ResolveError> for Failure {
    /// The resolver's refusal, as it gave it.
    fn from(error: ResolveError) -> Failure {
        Failure::Resolve(error)
    }
}

/// What a job answers: the result and its scene, their bytes counted on the worker's thread.
pub type Answer = Result<Resolved, Failure>;

/// What resolves a job on the worker's thread, reading its cancel flag.
type Resolve = dyn Fn(&Job, &AtomicBool) -> Answer + Send + Sync;

/// UML's resolver over the job's copy: the store rebuilt from it within the job's limits, then the
/// package resolved, then the result's scene arranged from that store in the job's language, all
/// spending the job's limits, which its cancel flag stops; their bytes are counted there too. A cap
/// the scene reaches, the work's and its time's among them, is the scene's own
/// (`Scene::CanvasLimit`): the result resolved is still answered. The scene's time is
/// [`drawing_time`] from when the earliest request still waiting was made (`Job::asked`). A scene
/// stopped at that time leaves the store and the result in the job's [`Work`], and a job that finds
/// them there only draws the scene.
pub fn resolve_frozen(notations: &Notations, job: &Job, cancel: &AtomicBool) -> Answer {
    let mut work = lock(&job.work);
    match &*work {
        Work::Copied(frozen) => {
            let mut budget = Budget::cancellable(&job.limits, cancel);
            let store = notations.store_from_frozen(frozen, &job.limits, &mut budget)?;
            let result = Arc::new(resolve(&store, &job.context, &job.limits, &mut budget)?);
            let spent = budget.spent();
            let answer = draw(job, cancel, &store, &result, spent)?;
            if out_of_time(&answer.scene) {
                *work = Work::Resolved { store, result, spent };
            }
            Ok(answer)
        }
        Work::Resolved { store, result, spent } => draw(job, cancel, store, result, *spent),
    }
}

/// The scene of `result` over `store` in the job's language, the work `spent` on them spent first,
/// within [`drawing_time`] from when the earliest request still waiting on the job was made. One
/// stopped there is drawn again while that request was called off since, in the time of the one
/// still waiting.
fn draw(job: &Job, cancel: &AtomicBool, store: &Store, result: &Arc<EffectiveResult>, spent: u64) -> Answer {
    loop {
        let asked = *lock(&job.asked);
        let mut budget = Budget::cancellable(&job.limits, cancel);
        budget.spend(spent).map_err(Failure::Limit)?;
        if let Some(started) = asked {
            budget.until(started, drawing_time(job.limits.deadline));
        }
        i18n::set_language(job.language);
        let scene = scene(store, result, &job.limits, &mut budget, &|word| i18n::tr(word))?;
        if !out_of_time(&scene) || *lock(&job.asked) == asked {
            return Ok(Resolved { drawn: asked, ..Resolved::new(Arc::clone(result), scene) });
        }
    }
}

/// What `mutex` holds, even when a thread panicked holding it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The part of a request's `deadline` its job may take before it stops drawing the scene: nine
/// tenths, measured from when the request was made, as the deadline is. The tenth left,
/// a second of the design's ten, is the margin for the job to answer and the next frame to publish
/// the records resolved before the request's own deadline would fail it.
fn drawing_time(deadline: Duration) -> Duration {
    deadline.saturating_sub(deadline / 10)
}

/// Where a request stands.
#[derive(Debug, PartialEq)]
pub enum Progress<'a> {
    Pending,
    /// Answered: the result as published, shared with those who draw it.
    Ready(&'a Arc<Published>),
    Failed(&'a Failure),
    /// The worker holds no such request: never made, replaced, or answered and followed by another
    /// of its requester's.
    Unknown,
}

/// Who asks the worker: the window's tabs, which share one request among them, or the agents.
/// Each one's requests are kept apart from the other's: only its own next request replaces its
/// request pending or answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requester {
    /// The tabs showing Effective contents, of which only the active one asks.
    View,
    /// The agents, through the control channel's `uml.package.effective.request`.
    Agent,
}

impl Requester {
    pub const ALL: [Requester; 2] = [Requester::View, Requester::Agent];
}

/// The request still wanted: its number, the job it waits on, by the number of the request that
/// submitted it (its own, or the other requester's asked alike before it), the key its result is
/// kept by (its context among it), the input time it was made at and when, by the clock, the work
/// its job starts from and when the earliest request waiting on that job was made, the limits it
/// runs under, its deadline among them, and its language.
struct Asked {
    request: u64,
    job: u64,
    key: Key,
    at: f64,
    started: Option<Instant>,
    work: Arc<Mutex<Work>>,
    drawn_from: Arc<Mutex<Option<Instant>>>,
    limits: Limits,
    language: &'static str,
}

/// One requester's requests: the one still wanted, and the last answered, its context, and how.
#[derive(Default)]
struct Requests {
    wanted: Option<Asked>,
    answered: Option<(u64, ResultContext, Result<Arc<Published>, Failure>)>,
}

impl Requests {
    /// Where `request` stands, while these hold it.
    fn progress(&self, request: u64) -> Option<Progress<'_>> {
        if self.wanted.as_ref().is_some_and(|a| a.request == request) {
            return Some(Progress::Pending);
        }
        match &self.answered {
            Some((number, _, Ok(published))) if *number == request => Some(Progress::Ready(published)),
            Some((number, _, Err(failure))) if *number == request => Some(Progress::Failed(failure)),
            _ => None,
        }
    }

    /// The context of `request`, while these hold it.
    fn context(&self, request: u64) -> Option<&ResultContext> {
        match (&self.wanted, &self.answered) {
            (Some(asked), _) if asked.request == request => Some(&asked.key.context),
            (_, Some((number, context, _))) if *number == request => Some(context),
            _ => None,
        }
    }
}

/// The threads a worker's lane runs on, one per run; a thread the system refuses is noted in
/// `refused`.
struct Threads {
    refused: Arc<AtomicBool>,
}

impl Jobs for Threads {
    /// Runs `job` on a new thread named `name`, or notes that none started.
    fn spawn(&self, name: &str, job: Box<dyn FnOnce() + Send>) {
        if std::thread::Builder::new().name(name.to_owned()).spawn(job).is_err() {
            self.refused.store(true, Ordering::Relaxed);
        }
    }
}

/// One project's effective-result worker.
pub struct Worker {
    resolve: Arc<Resolve>,
    jobs: Arc<dyn Jobs>,
    /// Set when the lane's thread was refused.
    refused: Arc<AtomicBool>,
    /// None until the first request.
    queue: Option<JobQueue<u64, Answer>>,
    /// The number of the last request made, by either requester.
    last: u64,
    /// Each requester's requests, by [`Requester`] in its order.
    requests: [Requests; 2],
    /// The results published for the project.
    cache: Cache,
    /// What the model the project showed breaks as stored, by what it showed, as last checked
    /// ([`Worker::invalid_stored`]).
    stored: Option<(Inspected, Option<Box<InvalidStoredModel>>)>,
}

impl Default for Worker {
    /// A worker that resolves with UML's resolver over the copy, rebuilt by the notations Archforge
    /// composes, which wrote the store it was copied from.
    fn default() -> Worker {
        Worker::new(|job, cancel| resolve_frozen(&archforge_notations::NOTATIONS, job, cancel))
    }
}

impl fmt::Debug for Worker {
    /// Each requester's request pending and last answered, by number.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let numbers = |r: &Requests| (r.wanted.as_ref().map(|a| a.request), r.answered.as_ref().map(|(n, ..)| *n));
        let [view, agent] = self.requests.each_ref().map(numbers);
        f.debug_struct("Worker").field("view", &view).field("agent", &agent).finish()
    }
}

impl Worker {
    /// A worker whose jobs `resolve` answers, each on a thread of its own.
    pub fn new(resolve: impl Fn(&Job, &AtomicBool) -> Answer + Send + Sync + 'static) -> Worker {
        let refused = Arc::new(AtomicBool::new(false));
        Worker::on(resolve, Arc::new(Threads { refused: Arc::clone(&refused) }), refused)
    }

    /// A worker whose lane runs on `jobs`, which sets `refused` when it cannot start one: a test's
    /// order of runs (craft-host's `ManualJobs`) or its refusal.
    pub fn on(resolve: impl Fn(&Job, &AtomicBool) -> Answer + Send + Sync + 'static, jobs: Arc<dyn Jobs>, refused: Arc<AtomicBool>) -> Worker {
        Worker {
            resolve: Arc::new(resolve),
            jobs,
            refused,
            queue: None,
            last: 0,
            requests: Default::default(),
            cache: Cache::default(),
            stored: None,
        }
    }

    /// Asks for the result of `context` for `by`, the model copied from `store` within `limits`, at
    /// egui's input time; gives the request's number. The same context in the same language under
    /// the same limits while `by`'s request for it is pending gives that request. Any other request
    /// of `by`'s pending is dropped, its job cancelled unless the other requester's waits on it too;
    /// the other requester's goes on. A result the cache holds in this thread's language, built
    /// under the same limits, answers the request at once and starts no job ([`Cache::observe`]
    /// first drops the working results of another working state); one the other requester's request
    /// pending waits on is waited on too, with no copy and no job. A model past the snapshot
    /// records, or a thread refused, fails the request at once. What the jobs have finished is
    /// published before its job is asked for, `by`'s request replaced answering nothing
    /// ([`Worker::poll`]), so a scene the other's request needs drawn again is queued first.
    pub fn request(&mut self, egui: &egui::Context, by: Requester, context: ResultContext, store: &Store, limits: Limits) -> u64 {
        // Read first, before the model is copied, as the deadline's input time was.
        let asked = super::clock::started();
        let language = i18n::language();
        let wanted = self.requests[by as usize].wanted.as_ref();
        if let Some(asked) = wanted.filter(|a| a.key.context == context && a.language == language && a.limits == limits) {
            return asked.request;
        }
        self.call_off(by);
        self.poll(egui, context.project, &context.inspected);
        self.last = self.last.saturating_add(1);
        let request = self.last;
        self.cache.observe(&context.inspected, store.changes());
        let key = Key::new(context.clone(), store);
        // A scene stopped at its deadline is drawn again: the time it ran out of was the machine's
        // then, not the model's. Its records stay kept for the pages of the request it answered.
        let reused = |kept: &Published| kept.language == language && kept.limits == limits && !kept.out_of_time();
        if let Some(kept) = self.cache.get(&key).filter(|kept| reused(kept)) {
            self.requests[by as usize].answered = Some((request, context, Ok(kept)));
            return request;
        }
        let at = egui.input(|i| i.time);
        let alike = self.requests.iter().filter_map(|r| r.wanted.as_ref()).find(|a| a.key == key && a.language == language && a.limits == limits);
        if let Some(a) = alike {
            let (job, work, drawn_from) = (a.job, Arc::clone(&a.work), Arc::clone(&a.drawn_from));
            self.requests[by as usize].wanted = Some(Asked { request, job, key, at, started: asked, work, drawn_from, limits, language });
            return request;
        }
        let work = match freeze_within(store, &limits) {
            Ok(frozen) => Arc::new(Mutex::new(Work::Copied(frozen))),
            Err(limit) => {
                self.requests[by as usize].answered = Some((request, context, Err(Failure::Limit(limit))));
                return request;
            }
        };
        let drawn_from = Arc::new(Mutex::new(asked));
        let wanted = Asked { request, job: request, key, at, started: asked, work, drawn_from, limits, language };
        self.submit(egui, &wanted);
        self.requests[by as usize].wanted = Some(wanted);
        if self.refused.swap(false, Ordering::Relaxed) {
            self.fail(by, Failure::Unavailable("no thread could start".into()));
        }
        request
    }

    /// What `store`, the model as the project shows it at `inspected`, breaks of the rules no edit
    /// can break, by UML's check ([`invalid_stored`]); none when it keeps them. Checked once for
    /// each state shown, a working revision or a version being one model, so a request asked again
    /// of the same state does not walk the model again, as the invalid-model banner asks once a
    /// revision.
    pub fn invalid_stored(&mut self, inspected: &Inspected, store: &Store) -> Option<Box<InvalidStoredModel>> {
        if self.stored.as_ref().is_none_or(|(at, _)| at != inspected) {
            self.stored = Some((inspected.clone(), invalid_stored(store)));
        }
        self.stored.as_ref().and_then(|(_, found)| found.clone())
    }

    /// Fails a request of `by`'s for `context` at once as `failure`, with no copy and no job, as the
    /// project cannot be asked for it as it is (a model invalid as stored); gives the request's
    /// number. `by`'s request pending is dropped, its job cancelled, as any other request of `by`'s
    /// drops it.
    pub fn refuse(&mut self, by: Requester, context: ResultContext, failure: Failure) -> u64 {
        self.call_off(by);
        self.last = self.last.saturating_add(1);
        self.requests[by as usize].answered = Some((self.last, context, Err(failure)));
        self.last
    }

    /// Cancels `request` while it is pending: it fails as cancelled, and its job's cancel flag is
    /// set unless the other requester's request waits on that job too. False, changing nothing, for
    /// a request not pending.
    pub fn cancel(&mut self, request: u64) -> bool {
        let Some(by) = Requester::ALL.into_iter().find(|by| self.pending(*by).is_some_and(|(n, _)| n == request)) else {
            return false;
        };
        self.fail(by, Failure::Cancelled);
        true
    }

    /// Takes what the jobs have finished and publishes the answer of each to every request still
    /// wanted that waits on it, a result into the cache too once it answered one, while the project
    /// shows `project` at `inspected`, save a scene stopped at the job's deadline to a request that
    /// joined the job later, whose scene alone is drawn again, in its own time; checks each one's
    /// deadline at egui's input time, and asks for a repaint by then while it is still pending.
    /// Called each frame the worker's answers are read in.
    pub fn poll(&mut self, egui: &egui::Context, project: Uuid, inspected: &Inspected) {
        let refused = self.refused.swap(false, Ordering::Relaxed);
        for by in Requester::ALL {
            let Some((_, context)) = self.pending(by) else { continue };
            if context.project != project || context.inspected != *inspected {
                self.fail(by, Failure::Expired);
            } else if refused {
                self.fail(by, Failure::Unavailable("no thread could start".into()));
            }
        }
        // Read before the answers: a job's answer is filed as it leaves the queue, so a job gone
        // here has filed whatever it answered.
        let mut running =
            self.requests.each_ref().map(|r| r.wanted.as_ref().is_some_and(|a| self.queue.as_ref().is_some_and(|q| q.contains(&a.job))));
        for (job, answer) in self.drain() {
            // Those waiting on one job ask alike: the same key, language and limits.
            let Some(asked) = self.requests.iter().find_map(|r| r.wanted.as_ref().filter(|a| a.job == job)) else { continue };
            if answer.as_ref().is_ok_and(|r| r.result.header.context != asked.key.context) {
                continue;
            }
            let (key, language, limits) = (asked.key.clone(), asked.language, asked.limits);
            // A scene stopped at the deadline of another request than the one waiting, which joined
            // the job later, is drawn again in its own time.
            let late = answer.as_ref().ok().filter(|r| out_of_time(&r.scene)).map(|r| r.drawn);
            let answer = answer.map(|resolved| Arc::new(Published::new(resolved, language, limits)));
            let mut delivered = false;
            for by in Requester::ALL {
                let Some(asked) = self.requests[by as usize].wanted.take_if(|a| a.job == job) else { continue };
                if late.is_some_and(|drawn| drawn != asked.started) {
                    let drawn_from = Arc::new(Mutex::new(asked.started));
                    let asked = Asked { job: asked.request, drawn_from, ..asked };
                    self.submit(egui, &asked);
                    self.requests[by as usize].wanted = Some(asked);
                    running[by as usize] = true;
                } else {
                    self.requests[by as usize].answered = Some((asked.request, asked.key.context, answer.clone()));
                    delivered = true;
                }
            }
            // Kept only once it answered a request: a scene stopped at a deadline is never reused.
            if delivered && let Ok(published) = answer {
                self.cache.put(key, published);
            }
        }
        let now = egui.input(|i| i.time);
        for (by, running) in Requester::ALL.into_iter().zip(running) {
            let Some(asked) = &self.requests[by as usize].wanted else { continue };
            let deadline = asked.limits.deadline;
            let left = deadline.as_secs_f64() - (now - asked.at);
            if !running {
                self.fail(by, Failure::Unavailable("the job ended without an answer for its request".into()));
            } else if left <= 0.0 {
                self.fail(by, Failure::DeadlineExceeded);
            } else {
                egui.request_repaint_after(Duration::try_from_secs_f64(left).unwrap_or(deadline));
            }
        }
    }

    /// Where `request` stands.
    pub fn progress(&self, request: u64) -> Progress<'_> {
        self.requests.iter().find_map(|r| r.progress(request)).unwrap_or(Progress::Unknown)
    }

    /// The context of `request` while the worker holds it, pending or the last answered of its
    /// requester's; none for a request it does not hold ([`Progress::Unknown`]).
    pub fn context(&self, request: u64) -> Option<&ResultContext> {
        self.requests.iter().find_map(|r| r.context(request))
    }

    /// The request of `by`'s pending, by its number and context.
    pub fn pending(&self, by: Requester) -> Option<(u64, &ResultContext)> {
        self.requests[by as usize].wanted.as_ref().map(|a| (a.request, &a.key.context))
    }

    /// The results published for the project.
    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    /// The result kept for `context`, what the project shows now, with its model in `store`, for a
    /// page of it, now the most recently used; none when the cache no longer keeps it: evicted, or
    /// dropped as a working result of another working state ([`Cache::observe`]), as an Undo and a
    /// Redo leave one with the revision number it had.
    pub fn kept(&mut self, context: &ResultContext, store: &Store) -> Option<Arc<Published>> {
        self.cache.observe(&context.inspected, store.changes());
        self.cache.get(&Key::new(context.clone(), store))
    }

    /// The project is parked: each request pending fails as cancelled, its job called off, and the
    /// cache stays (breakdown decision: "Parking a project cancels its pending job and keeps its
    /// cache").
    pub fn park(&mut self) {
        for by in Requester::ALL {
            self.fail(by, Failure::Cancelled);
        }
    }

    /// A new session generation of the project: each request pending is called off, and every
    /// request answered, result kept and check of the model as stored is dropped.
    pub fn clear(&mut self) {
        for by in Requester::ALL {
            self.call_off(by);
            self.requests[by as usize].answered = None;
        }
        self.cache.clear();
        self.stored = None;
    }

    /// The jobs waiting, running and finished but not yet taken.
    pub fn counts(&self) -> QueueCounts {
        self.queue.as_ref().map(JobQueue::counts).unwrap_or_default()
    }

    /// Submits the job `asked` waits on, its own, starting the lane on the first.
    fn submit(&mut self, egui: &egui::Context, asked: &Asked) {
        let queue = self.queue.get_or_insert_with(|| {
            let egui = egui.clone();
            let options = QueueOptions { lanes: 1, name: "effective-worker", order: QueueOrder::OldestFirst };
            JobQueue::new(Arc::clone(&self.jobs), Wake::new(move || egui.request_repaint()), options)
        });
        let resolve = Arc::clone(&self.resolve);
        let Asked { request, ref key, ref work, ref drawn_from, limits, language, .. } = *asked;
        let job = Job { context: key.context.clone(), request, work: Arc::clone(work), limits, language, asked: Arc::clone(drawn_from) };
        queue.submit(request, Priority::VISIBLE, move |cancel| resolve(&job, cancel.flag()));
    }

    /// The answers the jobs have finished, by request.
    fn drain(&mut self) -> Vec<(u64, Answer)> {
        let Some(queue) = &self.queue else { return Vec::new() };
        std::iter::from_fn(|| queue.try_recv()).map(|f| (f.key, f.result)).collect()
    }

    /// Gives `by`'s request pending and cancels its job, running or waiting, unless the other
    /// requester's request waits on it too, whose time the job's scene is drawn in from then;
    /// nothing of `by`'s is pending after, and the other requester's job goes on.
    fn call_off(&mut self, by: Requester) -> Option<Asked> {
        let asked = self.requests[by as usize].wanted.take()?;
        match self.requests.iter().find_map(|r| r.wanted.as_ref().filter(|a| a.job == asked.job)) {
            Some(other) => *lock(&other.drawn_from) = other.started,
            None => {
                if let Some(queue) = &self.queue {
                    queue.reprioritize(|job, priority| (*job != asked.job).then_some(priority));
                }
            }
        }
        Some(asked)
    }

    /// Fails `by`'s request pending as `failure`, its job called off.
    fn fail(&mut self, by: Requester, failure: Failure) {
        if let Some(asked) = self.call_off(by) {
            self.requests[by as usize].answered = Some((asked.request, asked.key.context, Err(failure)));
        }
    }
}
