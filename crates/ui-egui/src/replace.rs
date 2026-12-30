use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use archforge_mof::rows::Rows;
use archforge_notations::Session;

use crate::hold::{CHAT_SETTLE_LIMIT, ChatSettling, HoldRefused};
use crate::i18n::{fmt, tr};
use crate::leaving::{Cleared, Leaving};
use crate::{BranchSwitch, SaveState, SavedBy, Shell, VersionRead, chat_panel};

pub const READ_BACK_LIMIT: u64 = 30;

pub const COMPARE_LIMIT: u64 = 30;

#[cfg(test)]
thread_local! {
    pub(crate) static COMPARED: std::cell::RefCell<Option<Receiver<bool>>> = const { std::cell::RefCell::new(None) };
}

fn compare_off_frame(notations: &'static archforge_notations::Notations, session: &Session, rows: Arc<Rows>) -> Receiver<bool> {
    #[cfg(test)]
    if let Some(answer) = COMPARED.with(|c| c.borrow_mut().take()) {
        return answer;
    }
    let frozen = session.doc().freeze();
    let (tx, rx) = channel();
    let compare = move || {
        let (tables, junctions) = notations.storage();
        let found = frozen
            .rows(&tables, &junctions)
            .ok()
            .and_then(|built| archforge_mof::compare::compare(&rows, &built, &tables, &junctions, archforge_mof::compare::MAX_COMPARED).ok());
        let _ = tx.send(found.is_none_or(|found| !found.is_empty()));
    };
    if let Err(e) = std::thread::Builder::new().name("archforge-replacement-repair".into()).spawn(compare) {
        log::warn!("the replacement could not be compared off the interface thread: {e}");
    }
    rx
}

struct Comparing {
    answer: Receiver<bool>,
    since: u64,
    got: Option<bool>,
}

impl Comparing {
    fn answered(&mut self) -> Option<bool> {
        if self.got.is_none() {
            self.got = match self.answer.try_recv() {
                Ok(differs) => Some(differs),
                Err(TryRecvError::Disconnected) => Some(true),
                Err(TryRecvError::Empty) => None,
            };
        }
        self.got
    }

    fn repaired(&mut self, now: u64) -> Option<bool> {
        self.answered().or_else(|| (now.saturating_sub(self.since) >= COMPARE_LIMIT).then_some(true))
    }
}

#[cfg(any(test, feature = "testing"))]
impl Shell {
    pub(crate) fn comparing(&mut self) -> bool {
        self.replacing.as_mut().and_then(|r| r.repaired.as_mut()).is_some_and(|c| c.answered().is_none())
    }
}

pub enum JobFailure {
    Failed(String),
    WorkSaved(String),
    Same { work_saved: bool },
    Unclear,
}

pub type JobAnswer = Receiver<Result<(), JobFailure>>;
pub type ReadBack = Receiver<Result<bool, String>>;

pub struct Job {
    pub run: Box<dyn FnOnce() -> JobAnswer>,
    pub read_back: Box<dyn FnOnce() -> ReadBack>,
}

enum Stage {
    Chat,
    Save,
    Build,
    Ready(Box<Session>, Option<u64>),
    Writing(Box<Session>, JobAnswer),
    Reading(Box<Session>, ReadBack, u64),
    Unknown,
}

pub(crate) struct Replacing {
    stage: Stage,
    read: Receiver<VersionRead>,
    job: Option<Job>,
    read_back: Option<Box<dyn FnOnce() -> ReadBack>>,
    wrote: bool,
    viewing: Option<String>,
    repaired: Option<Comparing>,
    switch: Option<Box<dyn FnOnce() -> Result<BranchSwitch, String>>>,
    arrives_unsaved: Option<Arc<AtomicBool>>,
    switching_to: Option<(PathBuf, String)>,
    save_first: Option<Option<u64>>,
}

impl Replacing {
    fn stopped(&self, otherwise: String) -> String {
        if self.arrives_unsaved.is_some() { tr("The switch did not finish, so the project stayed on its branch.") } else { otherwise }
    }

    fn before_writing(&self, why: String) -> String {
        if self.job.is_some() && self.arrives_unsaved.is_none() {
            fmt(&tr("{why} Nothing was changed."), &[("why", &crate::switch_ask::sentence(&why))])
        } else {
            why
        }
    }
}

impl Shell {
    pub fn restore_version(&mut self, commit: &str, saved_at: &str) -> Result<(), HoldRefused> {
        let cleared = self.clear_to_leave(Some(Leaving::Restore { commit: commit.to_string(), saved_at: saved_at.to_string() }))?;
        let (Some(host), Some(path)) = (self.services.projects.clone(), self.project.as_ref().map(|p| p.path.clone())) else {
            return Err(HoldRefused::NoProject);
        };
        self.leave_version();
        self.begin_hold()?;
        let by = SavedBy::Person(self.state.user_name.clone());
        let dates = (saved_at.to_string(), crate::restore_ask::asked_at(self));
        let job = host.restore_job(&path, commit.to_string(), dates, by, Box::new(self.open_repair()));
        self.start_replacing(host.read_version(&path, commit.to_string()), Some(job), None, cleared);
        Ok(())
    }

    pub fn switch_branch(&mut self, branch: String) -> Result<(), HoldRefused> {
        self.start_switch(branch, false)
    }

    pub(crate) fn start_switch(&mut self, branch: String, save_first: bool) -> Result<(), HoldRefused> {
        let cleared = self.clear_to_leave((!save_first).then(|| Leaving::Switch(branch.clone())))?;
        let (Some(host), Some(path)) = (self.services.projects.clone(), self.project.as_ref().map(|p| p.path.clone())) else {
            return Err(HoldRefused::NoProject);
        };
        self.leave_version();
        self.begin_hold()?;
        self.start_replacing(channel().1, None, None, cleared);
        if let Some(r) = self.replacing.as_mut() {
            r.switching_to = Some((path.clone(), branch.clone()));
            r.switch = Some(Box::new(move || host.begin_branch_switch(&path, branch)));
            r.save_first = save_first.then_some(None);
        }
        Ok(())
    }

    pub fn branch_renamed(&mut self, path: &Path, from: &str, to: &str) {
        if self.state.branch_of(path).is_some_and(|b| b.eq_ignore_ascii_case(from)) {
            self.state.keep_branch(path, Some(to.to_string()));
        }
        if self.project.as_ref().is_some_and(|o| o.path == path) {
            crate::version_details::compare::branch_renamed(self, from, to);
        }
    }

    pub(crate) fn forget_ways_back(&mut self, path: &Path) {
        let parked = self.tabs.iter_mut().filter_map(|t| t.parked.as_mut()).map(|p| &mut p.project);
        for project in parked.chain(self.project.as_mut()).filter(|o| o.path == path) {
            project.notice = None;
        }
        if self.project.as_ref().is_some_and(|o| o.path == path) {
            crate::version_details::compare::results::forget_reads(self);
        }
    }

    pub fn begin_replacement(&mut self, read: Receiver<VersionRead>, job: Option<Job>) -> Result<(), HoldRefused> {
        let cleared = self.clear_to_leave(None)?;
        self.begin_hold()?;
        self.start_replacing(read, job, None, cleared);
        Ok(())
    }

    pub(crate) fn start_replacing(&mut self, read: Receiver<VersionRead>, job: Option<Job>, viewing: Option<String>, _cleared: Cleared) {
        if viewing.is_none() {
            self.version_list.steps = Default::default();
            self.loads.clear();
            self.versions.unavailable.clear();
            self.versions.load_failed = None;
        }
        self.replacing = Some(Replacing {
            stage: Stage::Chat,
            read,
            job,
            read_back: None,
            wrote: false,
            viewing,
            repaired: None,
            switch: None,
            arrives_unsaved: None,
            switching_to: None,
            save_first: None,
        });
    }

    pub(crate) fn version_being_read(&self) -> Option<&str> {
        self.replacing.as_ref()?.viewing.as_deref()
    }

    pub(crate) fn drive_replacement(&mut self) {
        if let Some(r) = self.replacing.take() {
            self.replacing = self.advance(r);
        }
        crate::switch_ask::keep(self);
        crate::restore_ask::keep(self);
    }

    fn advance(&mut self, mut r: Replacing) -> Option<Replacing> {
        r.stage = match std::mem::replace(&mut r.stage, Stage::Unknown) {
            Stage::Chat => match self.settle_chat() {
                ChatSettling::Waiting => Stage::Chat,
                ChatSettling::Settled => Stage::Save,
                ChatSettling::Refused => {
                    self.stayed(tr("Chat did not finish in time, so nothing was changed."));
                    crate::restore_ask::failed(self, true);
                    return None;
                }
            },
            Stage::Save if self.is_saving() => Stage::Save,
            Stage::Save => {
                if !self.hand_over_held() {
                    return self.give_up(None);
                }
                match r.save_first.take() {
                    Some(None) => {
                        r.save_first = Some(Some(self.save_held()));
                        r.stage = Stage::Save;
                        return Some(r);
                    }
                    Some(Some(ticket)) if !matches!(self.save_state(ticket), SaveState::Saved(_)) => return self.give_up(None),
                    _ => {}
                }
                if let Some(start) = r.switch.take() {
                    match start() {
                        Ok(BranchSwitch { read, unsaved, job }) => {
                            r.read = read;
                            r.job = Some(job);
                            r.arrives_unsaved = Some(unsaved);
                        }
                        Err(why) => return self.give_up(Some(why)),
                    }
                }
                Stage::Build
            }
            Stage::Build => match r.read.try_recv() {
                Err(TryRecvError::Empty) => Stage::Build,
                Err(TryRecvError::Disconnected) => {
                    return self.give_up(Some(r.stopped(tr("The reading stopped without an answer, so nothing was changed."))));
                }
                Ok(Err(why)) => return self.give_up(Some(r.before_writing(why.to_string()))),
                Ok(Ok(rows)) => match self.build(&rows) {
                    Ok(session) => {
                        let since = chat_panel::clock(self).now;
                        r.repaired =
                            r.viewing.is_none().then(|| Comparing { answer: compare_off_frame(self.notations, &session, rows), since, got: None });
                        Stage::Ready(Box::new(session), None)
                    }
                    Err(why) => {
                        if let Some(commit) = r.viewing.take() {
                            self.mark_unbuilt(commit, &why);
                        }
                        return self.give_up(Some(r.before_writing(why)));
                    }
                },
            },
            Stage::Ready(session, since) => {
                let now = chat_panel::clock(self).now;
                let since = since.unwrap_or(now);
                if !chat_panel::settled(self) {
                    if now.saturating_sub(since) < CHAT_SETTLE_LIMIT {
                        Stage::Ready(session, Some(since))
                    } else if r.wrote {
                        self.could_not_tell()
                    } else {
                        return self.give_up(Some(r.stopped(tr("Chat did not finish in time, so nothing was changed."))));
                    }
                } else if let Some(job) = r.job.take() {
                    r.read_back = Some(job.read_back);
                    Stage::Writing(session, (job.run)())
                } else {
                    let repaired = match r.repaired.as_mut().map(|c| c.repaired(now)) {
                        None => false,
                        Some(Some(repaired)) => repaired,
                        Some(None) => {
                            r.stage = Stage::Ready(session, None);
                            return Some(r);
                        }
                    };
                    match r.viewing.take() {
                        Some(commit) => self.show_version(*session, commit),
                        None => self.install(*session, repaired),
                    }
                    if let Some(unsaved) = r.arrives_unsaved {
                        self.save_error = None;
                        self.versions.switching = None;
                        if let Some(o) = self.project.as_mut() {
                            o.notice = None;
                        }
                        if let Some((path, branch)) = r.switching_to.take() {
                            self.state.keep_branch(&path, Some(branch));
                        }
                        if unsaved.load(Ordering::SeqCst)
                            && let Some(session) = self.session.as_mut()
                        {
                            session.mark_unsaved();
                        }
                        chat_panel::branch_changed(self);
                    }
                    return None;
                }
            }
            Stage::Writing(session, answer) => match answer.try_recv() {
                Err(TryRecvError::Empty) => Stage::Writing(session, answer),
                Ok(Ok(())) => {
                    r.wrote = true;
                    Stage::Ready(session, None)
                }
                Ok(Err(JobFailure::Failed(why))) => return self.give_up(Some(why)),
                Ok(Err(JobFailure::WorkSaved(why))) => {
                    self.mark_work_saved();
                    return self.give_up(Some(why));
                }
                Ok(Err(JobFailure::Same { work_saved })) => {
                    let mut why = tr("This version is the same as your current work.");
                    if work_saved {
                        self.mark_work_saved();
                        why = tr("This version is the same as your current work. Your unsaved work was kept as a version.");
                    }
                    return self.end_failed(Some(why), false);
                }
                Ok(Err(JobFailure::Unclear)) | Err(TryRecvError::Disconnected) => match r.read_back.take() {
                    Some(read) => {
                        let since = chat_panel::clock(self).now;
                        Stage::Reading(session, read(), since)
                    }
                    None => self.could_not_tell(),
                },
            },
            Stage::Reading(session, answer, since) => match answer.try_recv() {
                Err(TryRecvError::Empty) => {
                    let now = chat_panel::clock(self).now;
                    if now.saturating_sub(since) < READ_BACK_LIMIT { Stage::Reading(session, answer, since) } else { self.could_not_tell() }
                }
                Ok(Ok(true)) => {
                    r.wrote = true;
                    Stage::Ready(session, None)
                }
                Ok(Ok(false)) => return self.give_up(Some(r.stopped(tr("The change did not finish, so the project is as it was.")))),
                Ok(Err(_)) | Err(TryRecvError::Disconnected) => self.could_not_tell(),
            },
            Stage::Unknown => Stage::Unknown,
        };
        Some(r)
    }

    fn save_held(&mut self) -> u64 {
        self.save_ticket += 1;
        if let (Some(host), Some(project), Some(revision)) = (&self.services.projects, &self.project, self.written) {
            let by = SavedBy::Person(self.state.user_name.clone());
            self.saving = Some((host.save(&project.path, None, by), revision, self.save_ticket));
            self.save_error = None;
        }
        self.save_ticket
    }

    pub(crate) fn build(&self, rows: &Rows) -> Result<Session, String> {
        let Some(source) = self.services.ids.clone() else { return Err(tr("The host gives no ids for the model's elements")) };
        self.notations.session_from_rows_repaired(rows, Box::new(move || source()), self.open_repair()).map_err(crate::open_refusal)
    }

    pub(crate) fn give_up(&mut self, why: Option<String>) -> Option<Replacing> {
        self.end_failed(why, true)
    }

    fn end_failed(&mut self, why: Option<String>, retry: bool) -> Option<Replacing> {
        if let Some(why) = why {
            self.stayed(why);
        }
        self.versions.stale = true;
        self.fail_hold();
        crate::restore_ask::failed(self, retry);
        None
    }

    fn stayed(&mut self, why: String) {
        self.save_error = Some(why).filter(|why| *why != crate::WriteError::ChangedOutside.words());
    }

    fn could_not_tell(&mut self) -> Stage {
        self.versions.stale = true;
        let why = tr("Archforge could not tell whether the last change finished. Nothing more was written. Close the project and reopen it.");
        if let Some(tab) = self.active.and_then(|i| self.tabs.get_mut(i)) {
            tab.close_error = Some(crate::CloseError::Said(why.clone()));
        }
        self.save_error = Some(why);
        let typed = self.holding.keep_until_closed();
        if let Some(refused) = crate::editing::take(self, typed) {
            self.canvas.notice = Some(refused);
        }
        Stage::Unknown
    }

    fn mark_work_saved(&mut self) {
        if let (Some(session), Some(written)) = (self.session.as_mut(), self.written)
            && let Err(e) = session.mark_saved_at(written)
        {
            log::warn!("the work kept as a version could not be marked saved: {e}");
        }
    }

    pub(crate) fn install(&mut self, mut session: Session, repaired: bool) {
        let out_of_sight = self.finish_hold();
        let in_sight = crate::editing::end_typing(self);
        let quoted = [&out_of_sight, &in_sight].map(|typed| crate::editing::not_written(typed));
        let refused = crate::editing::take(self, in_sight);
        self.written = Some(session.revision()).filter(|_| !repaired);
        if repaired {
            session.mark_unsaved();
        }
        self.panels.picker = None;
        self.panels.notice = None;
        self.session = Some(session);
        self.notation_states.history_replaced();
        self.session_replaced();
        if let Some(session) = &self.session {
            crate::canvas::retain_valid(&mut self.canvas, session.doc());
        }
        let said: Vec<String> = [refused].into_iter().chain(quoted).flatten().collect();
        if !said.is_empty() {
            self.canvas.notice = Some(said.join("\n"));
        }
    }
}
