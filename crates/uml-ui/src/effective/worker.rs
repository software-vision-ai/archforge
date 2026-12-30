use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::cache::{Cache, Key, Published, Resolved};
use archforge_engine::InvalidStoredModel;
use archforge_mof::{Frozen, Store, Uuid};
use archforge_notations::{Notations, SnapshotError, freeze_within};
use archforge_shell_api::i18n;
use archforge_uml::effective::scene::scene;
use archforge_uml::effective::{Inspected, ResolveError, ResultContext, resolve};
use archforge_uml::limits::{Budget, LimitReached, Limits, Stopped};
use archforge_uml::package_relationships::invalid_stored;
use craft_host::queue::{JobQueue, Priority, QueueCounts, QueueOptions, QueueOrder};
use craft_host::{Jobs, Wake};

pub struct Job {
    pub context: ResultContext,
    pub request: u64,
    pub frozen: ModelCopy,
    pub limits: Limits,
    pub language: &'static str,
    pub asked: Option<Instant>,
}

pub type ModelCopy = Arc<Mutex<Frozen>>;

#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    Limit(LimitReached),
    Resolve(ResolveError),
    DeadlineExceeded,
    Cancelled,
    Expired,
    InvalidStoredModel(Box<InvalidStoredModel>),
    Unbuildable(String),
    Unavailable(String),
}

impl From<Stopped> for Failure {
    fn from(stopped: Stopped) -> Failure {
        match stopped {
            Stopped::Limit(limit) => Failure::Limit(limit),
            Stopped::Cancelled => Failure::Cancelled,
        }
    }
}

impl From<SnapshotError> for Failure {
    fn from(error: SnapshotError) -> Failure {
        match error {
            SnapshotError::Stopped(stopped) => stopped.into(),
            SnapshotError::Unbuildable(why) => Failure::Unbuildable(why),
        }
    }
}

impl From<ResolveError> for Failure {
    fn from(error: ResolveError) -> Failure {
        Failure::Resolve(error)
    }
}

pub type Answer = Result<Resolved, Failure>;

type Resolve = dyn Fn(&Job, &AtomicBool) -> Answer + Send + Sync;

pub fn resolve_frozen(notations: &Notations, job: &Job, cancel: &AtomicBool) -> Answer {
    let mut budget = Budget::cancellable(&job.limits, cancel);
    let frozen = job.frozen.lock().unwrap_or_else(PoisonError::into_inner);
    let store = notations.store_from_frozen(&frozen, &job.limits, &mut budget)?;
    drop(frozen);
    let result = resolve(&store, &job.context, &job.limits, &mut budget)?;
    if let Some(started) = job.asked {
        budget.until(started, drawing_time(job.limits.deadline));
    }
    i18n::set_language(job.language);
    let scene = scene(&store, &result, &job.limits, &mut budget, &|word| i18n::tr(word))?;
    Ok(Resolved::new(result, scene))
}

fn drawing_time(deadline: Duration) -> Duration {
    deadline.saturating_sub(deadline / 10)
}

#[derive(Debug, PartialEq)]
pub enum Progress<'a> {
    Pending,
    Ready(&'a Arc<Published>),
    Failed(&'a Failure),
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requester {
    View,
    Agent,
}

impl Requester {
    pub const ALL: [Requester; 2] = [Requester::View, Requester::Agent];
}

struct Asked {
    request: u64,
    key: Key,
    at: f64,
    frozen: ModelCopy,
    limits: Limits,
    language: &'static str,
}

impl Asked {
    fn alike(&self, key: &Key, language: &str, limits: Limits) -> bool {
        self.key == *key && self.language == language && self.limits == limits
    }
}

#[derive(Default)]
struct Requests {
    wanted: Option<Asked>,
    answered: Option<(u64, ResultContext, Result<Arc<Published>, Failure>)>,
}

impl Requests {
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

    fn context(&self, request: u64) -> Option<&ResultContext> {
        match (&self.wanted, &self.answered) {
            (Some(asked), _) if asked.request == request => Some(&asked.key.context),
            (_, Some((number, context, _))) if *number == request => Some(context),
            _ => None,
        }
    }
}

struct Threads {
    refused: Arc<AtomicBool>,
}

impl Jobs for Threads {
    fn spawn(&self, name: &str, job: Box<dyn FnOnce() + Send>) {
        if std::thread::Builder::new().name(name.to_owned()).spawn(job).is_err() {
            self.refused.store(true, Ordering::Relaxed);
        }
    }
}

pub struct Worker {
    resolve: Arc<Resolve>,
    jobs: Arc<dyn Jobs>,
    refused: Arc<AtomicBool>,
    queue: Option<JobQueue<u64, Answer>>,
    last: u64,
    requests: [Requests; 2],
    cache: Cache,
    stored: Option<(Inspected, Option<Box<InvalidStoredModel>>)>,
}

impl Default for Worker {
    fn default() -> Worker {
        Worker::new(|job, cancel| resolve_frozen(&archforge_notations::NOTATIONS, job, cancel))
    }
}

impl fmt::Debug for Worker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let numbers = |r: &Requests| (r.wanted.as_ref().map(|a| a.request), r.answered.as_ref().map(|(n, ..)| *n));
        let [view, agent] = self.requests.each_ref().map(numbers);
        f.debug_struct("Worker").field("view", &view).field("agent", &agent).finish()
    }
}

impl Worker {
    pub fn new(resolve: impl Fn(&Job, &AtomicBool) -> Answer + Send + Sync + 'static) -> Worker {
        let refused = Arc::new(AtomicBool::new(false));
        Worker::on(resolve, Arc::new(Threads { refused: Arc::clone(&refused) }), refused)
    }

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

    pub fn request(&mut self, egui: &egui::Context, by: Requester, context: ResultContext, store: &Store, limits: Limits) -> u64 {
        let asked = super::clock::started();
        let language = i18n::language();
        let wanted = self.requests[by as usize].wanted.as_ref();
        if let Some(asked) = wanted.filter(|a| a.key.context == context && a.language == language && a.limits == limits) {
            return asked.request;
        }
        self.call_off(by);
        self.last = self.last.saturating_add(1);
        let request = self.last;
        self.cache.observe(&context.inspected, store.changes());
        let key = Key::new(context.clone(), store);
        let reused = |kept: &Published| kept.language == language && kept.limits == limits && !kept.out_of_time();
        if let Some(kept) = self.cache.get(&key).filter(|kept| reused(kept)) {
            self.requests[by as usize].answered = Some((request, context, Ok(kept)));
            return request;
        }
        let lent = self.requests.iter().filter_map(|r| r.wanted.as_ref()).find(|a| a.alike(&key, language, limits));
        let frozen = match lent.map(|a| Ok(Arc::clone(&a.frozen))).unwrap_or_else(|| freeze_within(store, &limits).map(|f| Arc::new(Mutex::new(f)))) {
            Ok(frozen) => frozen,
            Err(limit) => {
                self.requests[by as usize].answered = Some((request, context, Err(Failure::Limit(limit))));
                return request;
            }
        };
        let jobs = &self.jobs;
        let queue = self.queue.get_or_insert_with(|| {
            let egui = egui.clone();
            let options = QueueOptions { lanes: 1, name: "effective-worker", order: QueueOrder::OldestFirst };
            JobQueue::new(Arc::clone(jobs), Wake::new(move || egui.request_repaint()), options)
        });
        let resolve = Arc::clone(&self.resolve);
        let job = Job { context, request, frozen: Arc::clone(&frozen), limits, language, asked };
        queue.submit(request, Priority::VISIBLE, move |cancel| resolve(&job, cancel.flag()));
        self.requests[by as usize].wanted = Some(Asked { request, key, at: egui.input(|i| i.time), frozen, limits, language });
        if self.refused.swap(false, Ordering::Relaxed) {
            self.settle(by, Err(Failure::Unavailable("no thread could start".into())));
        }
        request
    }

    pub fn invalid_stored(&mut self, inspected: &Inspected, store: &Store) -> Option<Box<InvalidStoredModel>> {
        if self.stored.as_ref().is_none_or(|(at, _)| at != inspected) {
            self.stored = Some((inspected.clone(), invalid_stored(store)));
        }
        self.stored.as_ref().and_then(|(_, found)| found.clone())
    }

    pub fn refuse(&mut self, by: Requester, context: ResultContext, failure: Failure) -> u64 {
        self.call_off(by);
        self.last = self.last.saturating_add(1);
        self.requests[by as usize].answered = Some((self.last, context, Err(failure)));
        self.last
    }

    pub fn cancel(&mut self, request: u64) -> bool {
        let Some(by) = Requester::ALL.into_iter().find(|by| self.pending(*by).is_some_and(|(n, _)| n == request)) else {
            return false;
        };
        self.settle(by, Err(Failure::Cancelled));
        true
    }

    pub fn poll(&mut self, egui: &egui::Context, project: Uuid, inspected: &Inspected) {
        let refused = self.refused.swap(false, Ordering::Relaxed);
        for by in Requester::ALL {
            let Some((_, context)) = self.pending(by) else { continue };
            if context.project != project || context.inspected != *inspected {
                self.settle(by, Err(Failure::Expired));
            } else if refused {
                self.settle(by, Err(Failure::Unavailable("no thread could start".into())));
            }
        }
        let running = Requester::ALL.map(|by| self.pending(by).is_some_and(|(n, _)| self.queue.as_ref().is_some_and(|q| q.contains(&n))));
        for (number, answer) in self.drain() {
            let Some(asked) = self.requests.iter().filter_map(|r| r.wanted.as_ref()).find(|a| a.request == number) else { continue };
            if answer.as_ref().is_ok_and(|r| r.result.header.context != asked.key.context) {
                continue;
            }
            let (key, language, limits) = (asked.key.clone(), asked.language, asked.limits);
            let answer = answer.map(|resolved| Arc::new(Published::new(resolved, language, limits)));
            if let Ok(published) = &answer {
                self.cache.put(key.clone(), Arc::clone(published));
            }
            let in_time = answer.as_ref().is_ok_and(|published| !published.out_of_time());
            for by in Requester::ALL {
                let wanted = self.requests[by as usize].wanted.as_ref();
                if wanted.is_some_and(|a| a.request == number || (in_time && a.alike(&key, language, limits))) {
                    self.settle(by, answer.clone());
                }
            }
        }
        let now = egui.input(|i| i.time);
        for (by, running) in Requester::ALL.into_iter().zip(running) {
            let Some(asked) = &self.requests[by as usize].wanted else { continue };
            let deadline = asked.limits.deadline;
            let left = deadline.as_secs_f64() - (now - asked.at);
            if !running {
                self.settle(by, Err(Failure::Unavailable("the job ended without an answer for its request".into())));
            } else if left <= 0.0 {
                self.settle(by, Err(Failure::DeadlineExceeded));
            } else {
                egui.request_repaint_after(Duration::try_from_secs_f64(left).unwrap_or(deadline));
            }
        }
    }

    pub fn progress(&self, request: u64) -> Progress<'_> {
        self.requests.iter().find_map(|r| r.progress(request)).unwrap_or(Progress::Unknown)
    }

    pub fn context(&self, request: u64) -> Option<&ResultContext> {
        self.requests.iter().find_map(|r| r.context(request))
    }

    pub fn pending(&self, by: Requester) -> Option<(u64, &ResultContext)> {
        self.requests[by as usize].wanted.as_ref().map(|a| (a.request, &a.key.context))
    }

    pub fn cache(&self) -> &Cache {
        &self.cache
    }

    pub fn kept(&mut self, context: &ResultContext, store: &Store) -> Option<Arc<Published>> {
        self.cache.observe(&context.inspected, store.changes());
        self.cache.get(&Key::new(context.clone(), store))
    }

    pub fn park(&mut self) {
        for by in Requester::ALL {
            self.settle(by, Err(Failure::Cancelled));
        }
    }

    pub fn clear(&mut self) {
        for by in Requester::ALL {
            self.call_off(by);
            self.requests[by as usize].answered = None;
        }
        self.cache.clear();
        self.stored = None;
    }

    pub fn counts(&self) -> QueueCounts {
        self.queue.as_ref().map(JobQueue::counts).unwrap_or_default()
    }

    fn drain(&mut self) -> Vec<(u64, Answer)> {
        let Some(queue) = &self.queue else { return Vec::new() };
        std::iter::from_fn(|| queue.try_recv()).map(|f| (f.key, f.result)).collect()
    }

    fn call_off(&mut self, by: Requester) -> Option<Asked> {
        let asked = self.requests[by as usize].wanted.take()?;
        if let Some(queue) = &self.queue {
            queue.reprioritize(|request, priority| (*request != asked.request).then_some(priority));
        }
        Some(asked)
    }

    fn settle(&mut self, by: Requester, answer: Result<Arc<Published>, Failure>) {
        if let Some(asked) = self.call_off(by) {
            self.requests[by as usize].answered = Some((asked.request, asked.key.context, answer));
        }
    }
}
