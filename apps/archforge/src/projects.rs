//! The host's projects: creates and opens them on a worker thread, keeps those that are open (one
//! per tab of the window, at most [`MAX_OPEN`], each with its own server), and writes their models
//! as the user works (owner decision) on a writer thread: each project's newest
//! rows a moment after its last change, all of them in one transaction; Save writes what waits and
//! commits it, under a description when one is given (AR-247). A failed write keeps the rows and tries again with the next change or Save; the
//! status bar says why meanwhile.
//!
//! One creation or opening runs at a time, and a project joins the open ones only once it is
//! ready, so a failure changes nothing that is open. Rows and saves name their project: any that
//! arrive for one no longer open are dropped, never written into another. Closing a project runs
//! as an opening does, one at a time, and writes what waits for it first; when that fails the
//! project stays open and the window is told, so its tab stays. Dolt is found on the worker the
//! first time, never on the interface thread.
//!
//! The project's conversations (AR-206) are written on the same writer, in the order they are
//! asked with the model's rows, Save and Don't save: a chat job runs against the open project
//! there. Opening marks turns left running as interrupted and commits what of the conversations
//! was not; closing commits what waits; Don't save runs on the writer too, so no chat write can
//! come between the conversations being kept and the model being put back. On exit what waits is written, the running work is cancelled and waited for, then every
//! open project's server is stopped.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use archforge_dolt::{Dolt, Home, ServerOptions};
use archforge_mof::Uuid;
use archforge_mof::compare::{CompareError, compare};
use archforge_mof::rows::Rows;
use archforge_notations::differences::{ClassifyError, Difference};
use archforge_project::{
    Author, BRANCH_NAME_CHARS, BranchCreated, BranchCreationError, BranchNameProblem, DESCRIPTION_CHARS, DeleteBranchError, DescriptionProblem,
    Hooks, MAX_BRANCHES, MOST_UNKNOWN_KINDS, ModelSchema, Project, RenameBranchError, SafeBranch, VersionReader, check_description,
};
use archforge_ui_egui::i18n::{fmt, tr};
use archforge_ui_egui::replace::{Job as ReplacementJob, JobAnswer, JobFailure};
use archforge_ui_egui::{
    BranchCounts, BranchEntry, BranchNotDeleted, BranchNotice, BranchRefused, BranchSwitch, CreateError, Opened, ProjectHost, SaveError, Saved,
    SavedBy, VersionAfter, VersionEntry, VersionRead, VersionReadError, VersionsPage, WriteError, Writing,
};

/// How long the writer waits after a change for the next one before it writes.
const SETTLE: Duration = Duration::from_millis(300);
/// How long a closing, or the exit, waits for pending writes.
const FLUSH_BUDGET: Duration = Duration::from_secs(10);
/// The most a restore may take on the writer before its outcome counts as unclear.
const RESTORE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// How often the wait for a restore looks whether Archforge is exiting.
const RESTORE_WAIT_STEP: Duration = Duration::from_millis(200);
/// The most reads of one project's versions that run at once.
const MOST_READS: usize = 4;
/// The most projects open at once, one per tab: each runs a database server.
const MAX_OPEN: usize = archforge_ui_egui::MAX_TABS;

/// A model handed to the writer: its rows, or a copy frozen on the interface thread whose rows the
/// writer builds, so that thread never does.
enum Handed {
    Rows(Rows),
    /// A model as frozen, with the notations it was made of, whose tables its rows are built in.
    Model(Box<archforge_mof::Frozen>, &'static archforge_notations::Notations),
}

/// What a new branch starts from.
enum BranchFrom {
    /// A version, as its hash.
    Version(String),
    /// Current work. With nothing of it unsaved the model comes along, for the new branch alone.
    Work(Option<(Box<archforge_mof::Frozen>, &'static archforge_notations::Notations)>),
}

/// The writer's work: a project's rows to write; a save (write what waits, then commit the
/// project named, recorded as who asked, under the description given or an automatic one, or only
/// write when no project is named) with its answer; or a flush of one project (write what waits, answer whether that
/// project's rows reached it).
///
/// The generation a job carries is its project's when the job was asked for, before any key check;
/// a job of another generation is refused rather than applied to a branch it was not made for.
enum Job {
    /// The model, its generation, and the words to record if that generation has passed, put in
    /// the language shown while still on the interface thread.
    Write(PathBuf, Handed, u64, String),
    Save(Option<(PathBuf, SavedBy, u64)>, Option<Described>, Sender<Result<Saved, SaveError>>),
    Flush(PathBuf, Sender<Result<(), String>>),
    /// Forget what waits for a project without writing it (Close without writing), then answer.
    Drop(PathBuf, Sender<()>),
    /// Don't save: keep a project's conversations and put its model back to its last save, then
    /// forget what waits for it and answer. The flag is the claim: whoever sets it first, the writer
    /// to run the job or the closing that stopped waiting for it, decides, so a job given up on is
    /// never run late.
    Discard(PathBuf, Arc<AtomicBool>, Sender<Result<(), String>>),
    /// Work on a project's conversations: run against the project while it is open (none when it
    /// is not or its generation has passed), in order with every other job; it answers through its
    /// own channel.
    Chat(PathBuf, u64, ChatJob),
    /// Move a project to another branch; the generation is the project's when it was asked for. The
    /// state its first step read, whose rows go on screen, comes with it.
    Switch(PathBuf, SafeBranch, (u64, u64), Arc<JobWatch>, Shown, Sender<Result<Switched, SwitchError>>),
    /// The first step of a switch: everything but the move. Generation and open instance as for
    /// [`Job::Switch`], whose watch keeps the switch under way until the writer is done with it.
    CheckSwitch(PathBuf, SafeBranch, (u64, u64), Shown, Sender<Result<CheckedBranch, SwitchError>>),
    /// Make a branch at a version, or from current work when none is named; the generation and the
    /// open instance are the project's when it was asked for.
    CreateBranch(PathBuf, SafeBranch, BranchFrom, u64, u64, Sender<Result<BranchCreated, CreateBranchError>>),
    /// Tells a test whether the writer takes the last write to have left rows behind.
    #[cfg(test)]
    Peek(Sender<bool>),
    /// Delete a branch; the generation and the open instance are the project's when it was asked for.
    DeleteBranch(PathBuf, SafeBranch, u64, u64, Sender<Result<Vec<Uuid>, DeleteJobError>>),
    /// Rename a branch, from the name to the name; the generation and the open instance are the
    /// project's when it was asked for.
    RenameBranch(PathBuf, SafeBranch, SafeBranch, u64, u64, Sender<Result<(), RenameJobError>>),
    /// Restore a version of a project, the open instance and generation it was asked for with it;
    /// see [`JobWatch`] for what it shares with those waiting.
    Restore(PathBuf, RestoreRequest, u64, u64, Arc<JobWatch>, Sender<Result<Restored, RestoreError>>),
}

/// The state of a branch as the first step of a switch read it, for the move to go by: the window shows
/// the rows of that step, so what changes the branch between the two is a change from outside.
type Shown = Arc<Mutex<Option<archforge_project::Taken>>>;

/// What a job on the writer shares with the wait for it and with its read-back; held in the mark
/// of a restore whose outcome is unknown, it also says which restore set that mark.
#[derive(Default)]
struct JobWatch {
    /// The claim, as for [`Job::Discard`]: whoever sets it first, the writer to run the job or the
    /// wait that gave up on it, decides, so a job given up on is never run late.
    claim: AtomicBool,
    /// The newest version just before the job's commit, and the branch the job ran on; none until
    /// the job has got that far.
    before_commit: Mutex<Option<(String, SafeBranch)>>,
    /// A switch only: the writer has finished the job, however it went.
    finished: AtomicBool,
    /// The read-back found this restore's version. Set and read under the lock on the marks, so
    /// that it and the writer's mark decide in either order.
    confirmed: AtomicBool,
}

/// A version to restore, and who asks.
pub struct RestoreRequest {
    /// The version's commit.
    pub commit: String,
    /// When the version was saved, as the list says it, for the new version's message.
    pub saved_at: String,
    /// When the restore was asked for, as the list says it, for the name unsaved work is kept under.
    pub before_at: String,
    pub by: SavedBy,
    /// What an opening does to a model with the shell's notations, applied to both sides of the
    /// comparison.
    pub repair: archforge_ui_egui::Repair,
}

/// How a restore that did not fail went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restored {
    /// A new version holds the old model; `kept_work` says unsaved work was saved first.
    Version { kept_work: bool },
    /// Nothing differed from the version, so no version of it was made.
    Same { kept_work: bool },
}

/// Why a restore stopped.
#[derive(Debug)]
pub enum RestoreError {
    /// A switch moved the project after this restore was asked for.
    BranchChanged,
    /// The project was closed after this restore was asked for, though it may be open again.
    Reopened,
    NotOpen,
    /// What waits could not be written: the rows are kept for the next write.
    Unwritten(String),
    /// The version could not be read.
    Version(archforge_project::Error),
    /// It could not start: nothing changed.
    Failed(String),
    /// The unsaved work could not be kept as a version: no version was made and nothing changed.
    WorkNotKept(String),
    /// Whether the unsaved work was kept as a version cannot be told. The model did not change.
    WorkUnknown(String),
    /// The version was not restored and no version of it was made. `kept_work` says whether the
    /// unsaved work was kept as a version first. The work's rows were written back, or, when
    /// `written_back` is false, they wait to be written with the next change.
    NotRestored {
        why: String,
        kept_work: bool,
        written_back: bool,
    },
    /// Whether the version was committed cannot be told, so nothing was written over it. Further
    /// restores of this project are refused until it has been closed or this restore's read-back
    /// has found it finished.
    CannotTell {
        why: String,
        kept_work: bool,
    },
    /// An earlier restore of this project ended in [`RestoreError::CannotTell`].
    OutcomeUnknown,
    /// Something else changed the project, so nothing was written over it. When some of the version was
    /// written before that, the work's rows wait to be written. `kept_work` says whether the unsaved work was
    /// kept as a version first.
    ChangedOutside {
        kept_work: bool,
    },
    /// The version holds diagrams of these kinds, which no notation knows, as an opening names
    /// them, where the notations know the `accepted` ones: refused once what waited was written, as
    /// every restore first writes it, and before any of the version was written or any version
    /// made (AR-551).
    UnsupportedKinds {
        kinds: Vec<String>,
        accepted: Vec<&'static str>,
    },
}

impl std::fmt::Display for RestoreError {
    /// The reason in English, as the project's own errors give it; a screen words it through `tr`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RestoreError::BranchChanged => f.write_str("a switch moved the project first"),
            RestoreError::Reopened => f.write_str("the project was closed after this was asked for"),
            RestoreError::NotOpen => f.write_str("the project is no longer open"),
            RestoreError::Unwritten(why) | RestoreError::Failed(why) => f.write_str(why),
            RestoreError::WorkNotKept(why) | RestoreError::WorkUnknown(why) => f.write_str(why),
            RestoreError::NotRestored { why, kept_work, written_back } => {
                let waits = if *written_back { "" } else { "; the work's rows wait to be written" };
                write!(f, "{why}{}{waits}", kept_note(*kept_work))
            }
            RestoreError::CannotTell { why, kept_work } => write!(f, "{why}{}", kept_note(*kept_work)),
            RestoreError::OutcomeUnknown => f.write_str("whether an earlier restore finished could not be told"),
            RestoreError::ChangedOutside { kept_work } => write!(f, "{}{}", archforge_project::Error::ChangedOutside, kept_note(*kept_work)),
            RestoreError::Version(e) => e.fmt(f),
            RestoreError::UnsupportedKinds { kinds, accepted } => unknown_kinds_reason(f, "the version", kinds, accepted),
        }
    }
}

impl std::error::Error for RestoreError {}

/// The reason, in English, that `holder` (a version, a branch) holds diagrams of `kinds` no notation
/// knows, where the notations know the `accepted` ones.
fn unknown_kinds_reason(f: &mut std::fmt::Formatter<'_>, holder: &str, kinds: &[String], accepted: &[&str]) -> std::fmt::Result {
    // Quoted, so an empty kind or one holding a comma reads as it is stored.
    let quoted = kinds.iter().map(|k| format!("{k:?}")).collect::<Vec<_>>().join(", ");
    write!(f, "{holder} holds diagrams of kinds no notation knows: {quoted}; the kinds known are {}", accepted.join(", "))
}

/// The person's words for a version or a branch refused, with nothing changed, as it holds diagrams
/// of `kinds` no notation knows: as the window refuses a model it cannot build, the kinds as stored.
fn unsupported_kinds_words(kinds: &[String]) -> String {
    fmt(&tr("{why} Nothing was changed."), &[("why", &archforge_ui_egui::unsupported_kinds(kinds))])
}

/// What a failed restore's reason adds about the version of the unsaved work.
fn kept_note(kept_work: bool) -> &'static str {
    if kept_work { "; the unsaved work was kept as a version" } else { "" }
}

/// How a switch of branch went.
#[derive(Debug, Clone, PartialEq)]
pub enum Switched {
    /// The project is on the branch now, whose model this is.
    Moved(Arc<Rows>),
    /// It was on that branch already, under this or another case: nothing moved.
    AlreadyThere,
}

/// What the first step of a switch found on the target branch.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckedBranch {
    pub rows: Arc<Rows>,
    /// Whether the branch holds work not saved as a version.
    pub unsaved: bool,
}

/// The two steps of a switch: the check, already asked of the writer, and the move.
pub struct SwitchSteps {
    pub check: Receiver<Result<CheckedBranch, SwitchError>>,
    pub moving: SwitchMove,
}

/// The second step of a switch, to run once the window has built the branch's model.
pub struct SwitchMove {
    inner: Arc<Inner>,
    path: PathBuf,
    target: SafeBranch,
    asked: (u64, u64),
    under_way: Arc<JobWatch>,
    shown: Shown,
    limit: Duration,
}

impl SwitchMove {
    /// The move as the window runs it: it hands the move to the writer within the limit and reads
    /// back an answer that did not come.
    pub fn into_job(self) -> ReplacementJob {
        let SwitchMove { inner, path, target, asked, under_way, shown, limit } = self;
        let run = {
            let (inner, path, target, under_way) = (inner.clone(), path.clone(), target.clone(), under_way.clone());
            move || start_move(inner, path, target, asked, (under_way, shown), limit)
        };
        let read_back = move || Projects { inner }.read_back_switch(&path, target, under_way);
        ReplacementJob { run: Box::new(run), read_back: Box::new(read_back) }
    }

    /// Hands the move to the writer and returns at once, its answer with its exact reason.
    #[cfg(test)]
    pub fn run(self) -> Receiver<Result<Switched, SwitchError>> {
        let (tx, rx) = channel();
        if let Err(e) = writer(&self.inner).send(Job::Switch(self.path, self.target, self.asked, self.under_way, self.shown, tx.clone())) {
            let _ = tx.send(Err(SwitchError::Failed(format!("the writer stopped: {e}"))));
        }
        rx
    }
}

/// Why a project did not move to another branch: it stays where it was, with its work.
#[derive(Debug)]
pub enum SwitchError {
    /// Another switch moved the project after this one was asked for.
    BranchChanged,
    /// The project was closed after this was asked for, though it may be open again.
    Reopened,
    /// The project is on that branch already, under this or another case.
    AlreadyOnIt,
    /// Another switch of this project is under way.
    UnderWay,
    /// The step gave no answer in time; a move that had not started never will.
    NoAnswer,
    NotOpen,
    /// What waits could not be written: the rows are kept for the next write.
    Unwritten(WriteError),
    /// The target branch did not pass what an opening checks.
    Checks(archforge_project::Error),
    /// The model's tables could not be described, or the writer has stopped.
    Failed(String),
    /// The target branch holds diagrams of these kinds, which no notation knows, as an opening
    /// names them, where the notations know the `accepted` ones: read raw and refused before its
    /// checks, so nothing was written to it (AR-761).
    UnsupportedKinds {
        kinds: Vec<String>,
        accepted: Vec<&'static str>,
    },
}

impl std::fmt::Display for SwitchError {
    /// The reason in English, as the project's own errors give it; a screen words it through `tr`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SwitchError::BranchChanged => f.write_str("another switch moved the project first"),
            SwitchError::Reopened => f.write_str("the project was closed after this was asked for"),
            SwitchError::AlreadyOnIt => f.write_str("the project is on that branch already"),
            SwitchError::UnderWay => f.write_str("another switch of this project is under way"),
            SwitchError::NoAnswer => f.write_str("the switch gave no answer in time"),
            SwitchError::NotOpen => f.write_str("the project is no longer open"),
            SwitchError::Unwritten(why) => why.fmt(f),
            SwitchError::Failed(why) => f.write_str(why),
            SwitchError::Checks(e) => e.fmt(f),
            SwitchError::UnsupportedKinds { kinds, accepted } => unknown_kinds_reason(f, "the branch", kinds, accepted),
        }
    }
}

impl std::error::Error for SwitchError {}

impl SwitchError {
    /// What a person is told. The project stayed on its branch in every case, and nothing more is
    /// claimed, as the check may have upgraded the target's tables, except for a target refused for
    /// its diagram kinds, which was refused before anything was written to it.
    pub fn words(&self) -> String {
        match self {
            SwitchError::AlreadyOnIt => tr("You are already on this branch."),
            SwitchError::BranchChanged | SwitchError::Reopened | SwitchError::UnderWay | SwitchError::NotOpen | SwitchError::NoAnswer => {
                tr("The project stayed on its branch because it changed or was busy.")
            }
            SwitchError::Unwritten(WriteError::ChangedOutside) => WriteError::ChangedOutside.words(),
            SwitchError::Unwritten(WriteError::Failed(_)) => tr("Your latest changes could not be written, so the project stayed on its branch."),
            SwitchError::Checks(e) => fmt(&tr("The project stayed on its branch: {why}"), &[("why", &e.to_string())]),
            SwitchError::Failed(why) => fmt(&tr("The project stayed on its branch: {why}"), &[("why", why)]),
            SwitchError::UnsupportedKinds { kinds, .. } => unsupported_kinds_words(kinds),
        }
    }
}

/// Why the writer made no branch.
#[derive(Debug, PartialEq, Eq)]
pub enum CreateBranchError {
    /// A switch moved the project after this was asked for.
    BranchChanged,
    /// The project was closed after this was asked for, though it may be open again.
    Reopened,
    NotOpen,
    /// What waits could not be written: the rows are kept for the next write.
    Unwritten(String),
    /// The project's own refusal or failure.
    Creation(BranchCreationError),
    /// The model's tables could not be described, or the writer has stopped.
    Failed(String),
}

impl std::fmt::Display for CreateBranchError {
    /// The reason in English, as the project's own errors give it; a screen words it through `tr`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CreateBranchError::BranchChanged => f.write_str("another switch moved the project first"),
            CreateBranchError::Reopened => f.write_str("the project was closed after this was asked for"),
            CreateBranchError::NotOpen => f.write_str("the project is no longer open"),
            CreateBranchError::Creation(e) => e.fmt(f),
            CreateBranchError::Unwritten(why) | CreateBranchError::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for CreateBranchError {}

/// Why the writer deleted no branch. Its `Display` text is English, for logs only: the screen
/// (AR-292) words each variant through `tr` and never shows `to_string()`.
#[derive(Debug, PartialEq, Eq)]
pub enum DeleteJobError {
    /// A switch moved the project after this was asked for.
    BranchChanged,
    /// The project was closed after this was asked for, though it may be open again.
    Reopened,
    NotOpen,
    /// The project's own refusal, failure or uncertainty.
    Delete(DeleteBranchError),
    /// The writer has stopped.
    Failed(String),
}

impl std::fmt::Display for DeleteJobError {
    /// The reason in English, as the project's own errors give it; a screen words it through `tr`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeleteJobError::BranchChanged => f.write_str("another switch moved the project first"),
            DeleteJobError::Reopened => f.write_str("the project was closed after this was asked for"),
            DeleteJobError::NotOpen => f.write_str("the project is no longer open"),
            DeleteJobError::Delete(e) => e.fmt(f),
            DeleteJobError::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for DeleteJobError {}

/// Why the writer renamed no branch.
#[derive(Debug, PartialEq, Eq)]
pub enum RenameJobError {
    /// A switch moved the project after this was asked for.
    BranchChanged,
    /// The project was closed after this was asked for, though it may be open again.
    Reopened,
    NotOpen,
    /// The project's own refusal or failure.
    Rename(RenameBranchError),
    /// The writer has stopped.
    Failed(String),
}

impl std::fmt::Display for RenameJobError {
    /// The reason in English, as the project's own errors give it; a screen words it through `tr`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RenameJobError::BranchChanged => f.write_str("another switch moved the project first"),
            RenameJobError::Reopened => f.write_str("the project was closed after this was asked for"),
            RenameJobError::NotOpen => f.write_str("the project is no longer open"),
            RenameJobError::Rename(e) => e.fmt(f),
            RenameJobError::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for RenameJobError {}

/// Why a job on the conversations has no project to run against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoProject {
    NotOpen,
    /// The project's branch changed after the job was asked for.
    OtherBranch,
}

/// How many sets of rows a project has been handed, and how many of those the writer has taken from its queue.
/// What waits at the writer is always the last one it took.
#[derive(Default)]
struct HandedOver {
    given: u64,
    taken: u64,
}

/// A save's description, and how many sets of rows its project had been handed when the save was
/// asked: its key check runs off the writer, so rows handed over meanwhile can reach the writer
/// first, and they are not the state being saved.
struct Described {
    text: String,
    handed: u64,
}

/// A job on a project's conversations, run on the writer thread.
type ChatJob = Box<dyn FnOnce(Result<&Project, NoProject>) + Send>;

pub struct Projects {
    inner: Arc<Inner>,
}

struct Inner {
    /// The application's settings folder: Dolt's home and the server records go there.
    settings: PathBuf,
    /// Who creates projects, for their settings: the version line.
    created_by: String,
    /// Held for a whole creation, opening or closing, so two never race.
    job: Mutex<()>,
    /// The open projects, one per tab.
    open: Mutex<Vec<Project>>,
    dolt: Mutex<Option<Dolt>>,
    cancel: Arc<AtomicBool>,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
    /// The model's tables, described once.
    schema: Mutex<Option<Arc<ModelSchema>>>,
    /// The writer thread's inbox, started with the first write.
    writer: Mutex<Option<Sender<Job>>>,
    /// How writing stands, per project with rows waiting or a failed write.
    writing: Mutex<BTreeMap<PathBuf, Writing>>,
    /// The closings and the reads of versions under way, waited for at exit.
    closers: Mutex<Vec<std::thread::JoinHandle<()>>>,
    /// A reader of each open project's versions. Apart from `open`, which the writer holds while
    /// it writes, so that a read is held up by no write and holds up none.
    readers: Mutex<BTreeMap<PathBuf, Arc<OpenReader>>>,
    /// Each project's switch generation: absent is 0, and nothing has moved it yet.
    generations: Mutex<BTreeMap<PathBuf, u64>>,
    /// The switch asked for on each project, under way for as long as anything still holds it.
    switches: Mutex<BTreeMap<PathBuf, std::sync::Weak<JobWatch>>>,
    /// The projects a restore of which ended with its outcome unknown, each with that restore,
    /// until they are closed or that restore's read-back finds it finished.
    restores_unknown: Mutex<BTreeMap<PathBuf, Arc<JobWatch>>>,
    /// How many times each project has closed, as the instance a job names: absent is 0.
    instances: Mutex<BTreeMap<PathBuf, u64>>,
    /// Runs in both steps of a switch, once the target is checked, for a test to act just before
    /// the move or its first step's end; and in a switch's read-back between its two reads.
    #[cfg(test)]
    before_move: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// What is to go wrong in a restore, for a test: each fault is used once.
    #[cfg(test)]
    restore_faults: Mutex<Vec<Fault>>,
    /// Makes committing the waiting conversations fail, for a test.
    #[cfg(test)]
    fail_chats: AtomicBool,
    /// Makes the next description of the model's tables fail, once.
    #[cfg(test)]
    fail_schema: AtomicBool,
    /// What each project has been handed. Whether something waits ([`Writing::pending`]) goes by it, so that is
    /// said and taken back under this lock.
    handed: Mutex<BTreeMap<PathBuf, HandedOver>>,
    /// Who checks a description against the kept API keys; while nobody does, a description is refused.
    keys: OnceLock<Arc<crate::agents::Agents>>,
}

/// An open project's reader, and how many reads are using it now. The count is the cap's and the
/// closing's only measure: a clone of this held for any other reason changes neither.
struct OpenReader {
    reader: VersionReader,
    under_way: AtomicUsize,
}

/// One read under way, counted from when it was let in until this is dropped, on every path.
struct ReadUnderWay(Arc<OpenReader>);

impl Drop for ReadUnderWay {
    /// Gives the read's place back.
    fn drop(&mut self) {
        self.0.under_way.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A lock that a panic elsewhere left poisoned is taken over: the data behind it is still whole.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Projects {
    pub fn new(settings: &Path, created_by: String) -> Projects {
        Projects {
            inner: Arc::new(Inner {
                settings: settings.to_path_buf(),
                created_by,
                job: Mutex::new(()),
                open: Mutex::new(Vec::new()),
                dolt: Mutex::new(None),
                cancel: Arc::new(AtomicBool::new(false)),
                worker: Mutex::new(None),
                schema: Mutex::new(None),
                writer: Mutex::new(None),
                writing: Mutex::new(BTreeMap::new()),
                closers: Mutex::new(Vec::new()),
                readers: Mutex::new(BTreeMap::new()),
                generations: Mutex::new(BTreeMap::new()),
                #[cfg(test)]
                before_move: Mutex::new(None),
                #[cfg(test)]
                restore_faults: Mutex::new(Vec::new()),
                restores_unknown: Mutex::new(BTreeMap::new()),
                switches: Mutex::new(BTreeMap::new()),
                instances: Mutex::new(BTreeMap::new()),
                #[cfg(test)]
                fail_chats: AtomicBool::new(false),
                #[cfg(test)]
                fail_schema: AtomicBool::new(false),
                handed: Mutex::new(BTreeMap::new()),
                keys: OnceLock::new(),
            }),
        }
    }

    /// Who creates projects and conversations: the version line.
    pub fn created_by(&self) -> &str {
        &self.inner.created_by
    }

    /// Names who checks a save's description against the kept API keys. Only the first call counts.
    pub fn check_descriptions_with(&self, agents: Arc<crate::agents::Agents>) {
        let _ = self.inner.keys.set(agents);
    }

    /// Stops, on a thread of its own, the database servers a crashed or killed Archforge left
    /// running for any project whose record the sweep can list (a listing cut short is logged), and
    /// logs what it stopped: for the start-up. It holds the job lock, so no opening or creation
    /// meets a record while it is swept. `None` when the thread could not start; the next opening
    /// of each project still recovers its own server.
    pub fn stop_orphans(&self) -> Option<std::thread::JoinHandle<()>> {
        let inner = self.inner.clone();
        let sweep = move || {
            let _job = lock(&inner.job);
            match archforge_dolt::stop_orphans(&ServerOptions::new(inner.settings.join("servers"))) {
                Ok(0) => {}
                Ok(n) => log::info!("stopped {n} database server(s) a closed Archforge left running"),
                Err(e) => log::warn!("the database servers a closed Archforge left running were not looked for: {e}"),
            }
        };
        std::thread::Builder::new()
            .name("archforge-orphans".into())
            .spawn(sweep)
            .map_err(|e| log::warn!("the database servers a closed Archforge left running were not looked for: {e}"))
            .ok()
    }

    /// Runs `job` on the writer against the open project at `path`, after every job sent before
    /// it, and answers with what it gives; a project no longer open is an error.
    pub fn on_writer<T: Send + 'static>(
        &self,
        path: &Path,
        job: impl FnOnce(&Project) -> Result<T, String> + Send + 'static,
    ) -> Receiver<Result<T, String>> {
        on_writer(&self.inner, path, job)
    }

    /// Starts moving `project` to `target` on the writer, and returns at once; see [`switch`]. The
    /// window calls this and the read-back below once it has its hold (AR-289).
    #[cfg(test)]
    pub fn switch_branch(&self, project: &Path, target: SafeBranch) -> Receiver<Result<Switched, SwitchError>> {
        let (tx, rx) = channel();
        let asked = (generation_of(&self.inner, project), instance_of(&self.inner, project));
        if let Err(e) = writer(&self.inner).send(Job::Switch(project.to_path_buf(), target, asked, Arc::default(), Arc::default(), tx.clone())) {
            let _ = tx.send(Err(SwitchError::Failed(format!("the writer stopped: {e}"))));
        }
        rx
    }

    /// Starts making the branch `name` at the version `start` on the writer, and returns at once;
    /// see [`create_branch`].
    pub fn create_branch(&self, project: &Path, name: SafeBranch, start: String) -> Receiver<Result<BranchCreated, CreateBranchError>> {
        self.ask_for_branch(project, name, BranchFrom::Version(start))
    }

    /// Starts making the branch `name` from current work on the writer, and returns at once.
    pub fn create_branch_from_work(&self, project: &Path, name: SafeBranch) -> Receiver<Result<BranchCreated, CreateBranchError>> {
        self.ask_for_branch(project, name, BranchFrom::Work(None))
    }

    /// Reads, off the writer, what deleting `branch` would take with it, for its confirmation. An
    /// answer from before a switch is dropped, as any read of the versions is.
    pub fn branch_counts(&self, project: &Path, branch: SafeBranch) -> Receiver<Result<BranchCounts, String>> {
        let counts = |c: archforge_project::BranchCounts| BranchCounts {
            versions_only_here: c.versions_only_here,
            conversations: c.conversations,
            unsaved: c.unsaved,
        };
        self.on_a_reader(project, move |reader| reader.branch_counts(&branch).map(counts).map_err(|e| e.to_string()))
    }

    /// Starts deleting `branch` on the writer, and returns at once; see [`Project::delete_branch`].
    /// The answer is the conversations whose folders can go. Delete… on a branch row asks for it.
    pub fn delete_branch(&self, project: &Path, branch: SafeBranch) -> Receiver<Result<Vec<Uuid>, DeleteJobError>> {
        let (tx, rx) = channel();
        let asked = (generation_of(&self.inner, project), instance_of(&self.inner, project));
        if let Err(e) = writer(&self.inner).send(Job::DeleteBranch(project.to_path_buf(), branch, asked.0, asked.1, tx.clone())) {
            let _ = tx.send(Err(DeleteJobError::Failed(format!("the writer stopped: {e}"))));
        }
        rx
    }

    /// Starts renaming the branch `from` to `to` on the writer, and returns at once; see
    /// [`Project::rename_branch`].
    pub fn rename_branch(&self, project: &Path, from: SafeBranch, to: SafeBranch) -> Receiver<Result<(), RenameJobError>> {
        let (tx, rx) = channel();
        let asked = (generation_of(&self.inner, project), instance_of(&self.inner, project));
        if let Err(e) = writer(&self.inner).send(Job::RenameBranch(project.to_path_buf(), from, to, asked.0, asked.1, tx.clone())) {
            let _ = tx.send(Err(RenameJobError::Failed(format!("the writer stopped: {e}"))));
        }
        rx
    }

    /// Hands the making of a branch to the writer, under the project's generation now.
    fn ask_for_branch(&self, project: &Path, name: SafeBranch, from: BranchFrom) -> Receiver<Result<BranchCreated, CreateBranchError>> {
        let (tx, rx) = channel();
        let generation = generation_of(&self.inner, project);
        let instance = instance_of(&self.inner, project);
        if let Err(e) = writer(&self.inner).send(Job::CreateBranch(project.to_path_buf(), name, from, generation, instance, tx.clone())) {
            let _ = tx.send(Err(CreateBranchError::Failed(format!("the writer stopped: {e}"))));
        }
        rx
    }

    /// Asks for a switch of `project` to `target` in two steps, each within the limit of a job on
    /// the writer: the check goes to the writer now, and the move runs once the window has built
    /// the branch's model. See [`Projects::start_switch_within`].
    pub fn start_switch(&self, project: &Path, target: SafeBranch) -> Result<SwitchSteps, SwitchError> {
        self.start_switch_within(project, target, RESTORE_LIMIT)
    }

    /// [`Projects::start_switch`] within `limit` for each step. Refused while another switch of the
    /// project is under way, which holds from here until its move has ended or been dropped.
    fn start_switch_within(&self, project: &Path, target: SafeBranch, limit: Duration) -> Result<SwitchSteps, SwitchError> {
        let under_way = Arc::new(JobWatch::default());
        {
            let mut switches = lock(&self.inner.switches);
            if switches.get(project).is_some_and(|held| held.strong_count() > 0) {
                return Err(SwitchError::UnderWay);
            }
            switches.insert(project.to_path_buf(), Arc::downgrade(&under_way));
        }
        let asked = (generation_of(&self.inner, project), instance_of(&self.inner, project));
        let shown = Shown::default();
        let check = ask_for_check(self.inner.clone(), project.to_path_buf(), target.clone(), asked, shown.clone(), limit);
        let moving = SwitchMove { inner: self.inner.clone(), path: project.to_path_buf(), target, asked, under_way, shown, limit };
        Ok(SwitchSteps { check, moving })
    }

    /// Reads back, off the writer, whether a switch moved the project. It cannot be told until the
    /// writer has finished the job, as one still running may yet move it; whether it has is read
    /// before the branch, so that the branch is the one the job left.
    fn read_back_switch(&self, project: &Path, target: SafeBranch, watch: Arc<JobWatch>) -> Receiver<Result<bool, String>> {
        #[cfg(test)]
        let inner = self.inner.clone();
        self.on_a_reader(project, move |reader| {
            if !watch.finished.load(Ordering::SeqCst) {
                return Err("whether the switch finished could not be told".to_string());
            }
            #[cfg(test)]
            if let Some(step) = lock(&inner.before_move).take() {
                step();
            }
            let name = reader.active_branch().map_err(|e| e.to_string())?;
            Ok(SafeBranch::found(&name).map_err(|e| e.to_string())?.same_branch(&target))
        })
    }

    /// Reads back, off the writer, whether `project` is on `target`, for when a switch's answer was
    /// lost; an error says it cannot be told, and no answer at all means the same.
    #[cfg(test)]
    pub fn read_back_branch(&self, project: &Path, target: SafeBranch) -> Receiver<Result<bool, String>> {
        self.on_a_reader(project, move |reader| {
            let name = reader.active_branch().map_err(|e| e.to_string())?;
            Ok(SafeBranch::found(&name).map_err(|e| e.to_string())?.same_branch(&target))
        })
    }

    /// Starts restoring a version of `project` on the writer, and returns at once; see [`restore`].
    #[cfg(test)]
    pub fn restore_version(&self, project: &Path, request: RestoreRequest) -> Receiver<Result<Restored, RestoreError>> {
        let (tx, rx) = channel();
        let generation = generation_of(&self.inner, project);
        let (instance, watch) = (instance_of(&self.inner, project), Arc::new(JobWatch::default()));
        if let Err(e) = writer(&self.inner).send(Job::Restore(project.to_path_buf(), request, generation, instance, watch, tx.clone())) {
            let _ = tx.send(Err(RestoreError::Failed(format!("the writer stopped: {e}"))));
        }
        rx
    }

    /// The project's switch generation now, to take when a job is asked for.
    pub fn generation_of(&self, path: &Path) -> u64 {
        generation_of(&self.inner, path)
    }

    /// Tells the window, as [`looked`] does, whether a job on the conversations of `path` that looks first found
    /// the project as Archforge left it. While work waits to be written, only a write says that it is again.
    pub fn looker(&self, path: &Path) -> impl Fn(bool) + Send + use<> {
        let (inner, path) = (self.inner.clone(), path.to_path_buf());
        move |as_left| {
            if !as_left {
                looked::<()>(&inner, &path, Err(&archforge_project::Error::ChangedOutside));
            } else if !lock(&inner.writing).get(&path).is_some_and(|state| state.pending) {
                looked(&inner, &path, Ok(()));
            }
        }
    }

    /// Runs `job` on the writer against the open project at `path`, or says why there is none, after
    /// every job sent before it, and answers with what it gives; nothing when the writer stopped.
    /// `generation` is the project's when the job was asked for.
    pub fn on_writer_open<T: Send + 'static>(
        &self,
        path: &Path,
        generation: u64,
        job: impl FnOnce(Result<&Project, NoProject>) -> T + Send + 'static,
    ) -> Receiver<T> {
        let (tx, rx) = channel();
        let run: ChatJob = Box::new(move |project| {
            let _ = tx.send(job(project));
        });
        if let Err(e) = writer(&self.inner).send(Job::Chat(path.to_path_buf(), generation, run)) {
            log::warn!("a job on the conversations could not reach the writer: {e}");
        }
        rx
    }

    /// Cancels a running creation and waits for it within the stop budget (std's join has no
    /// timeout, so it polls), then stops every open project's server. Runs on exit, on the interface
    /// thread: it may hold it for up to about twice the stop budget.
    pub fn shutdown(&self) {
        // Whatever waits to be written reaches the project before it closes.
        if let Err(e) = flush(&self.inner) {
            log::error!("at exit: {e:?}");
        }
        self.inner.cancel.store(true, Ordering::SeqCst);
        // A start in progress can outlast this wait (its ready budget is longer): it is then left,
        // and the marker and recovery cover what it leaves.
        let budget = ServerOptions::new(self.inner.settings.join("servers")).stop_budget;
        let started = Instant::now();
        if let Some(worker) = lock(&self.inner.worker).take() {
            while !worker.is_finished() && started.elapsed() < budget {
                std::thread::sleep(Duration::from_millis(20));
            }
            if worker.is_finished() {
                let _ = worker.join();
            } else {
                log::warn!("a project creation was still running at exit; the next start recovers what it left");
            }
        }
        // A closing still stopping its server finishes within the same budget.
        for closer in std::mem::take(&mut *lock(&self.inner.closers)) {
            while !closer.is_finished() && started.elapsed() < budget {
                std::thread::sleep(Duration::from_millis(20));
            }
            if closer.is_finished() {
                let _ = closer.join();
            }
        }
        lock(&self.inner.readers).clear();
        let open: Vec<Project> = std::mem::take(&mut *lock(&self.inner.open));
        for project in open {
            let path = project.path().display().to_string();
            if let Err(e) = project.close() {
                log::error!("the project {path} did not close cleanly: {e}");
            }
        }
    }
}

impl Projects {
    /// Lets one more read of `project` in, counted under the lock that finds its reader, so no two
    /// can take the last place. Refused past [`MOST_READS`] and for a project no longer open.
    fn take_a_read(&self, project: &Path) -> Result<ReadUnderWay, String> {
        let readers = lock(&self.inner.readers);
        let Some(open) = readers.get(project) else {
            return Err(format!("{} is no longer open", project.display()));
        };
        if open.under_way.load(Ordering::SeqCst) >= MOST_READS {
            return Err(tr("Too many versions are being read at once. Try again in a moment."));
        }
        open.under_way.fetch_add(1, Ordering::SeqCst);
        Ok(ReadUnderWay(open.clone()))
    }

    /// The job that restores a version within `limit`, the project's open instance and generation
    /// now, before the version is read.
    fn restore_job_within(&self, project: &Path, request: RestoreRequest, limit: Duration) -> ReplacementJob {
        let asked = (generation_of(&self.inner, project), instance_of(&self.inner, project));
        let message = restored_message(&request.saved_at);
        let (inner, path) = (self.inner.clone(), project.to_path_buf());
        let watch = Arc::new(JobWatch::default());
        let run = {
            let (inner, path, watch) = (inner.clone(), path.clone(), watch.clone());
            move || start_restore(inner, path, request, asked, watch, limit)
        };
        let read_back = move || Projects { inner }.read_back_restore(&path, message, asked, watch);
        ReplacementJob { run: Box::new(run), read_back: Box::new(read_back) }
    }

    /// Reads back, off the writer, whether this restore finished: the job got to its commit and the
    /// newest version is a new one, not the one before that commit, carrying `message`. The message
    /// alone would not do: an earlier restore of a version saved at the same time has the same text
    /// and may still be the newest. Anything else cannot be told, never that it did not finish, as
    /// a commit whose reply was lost may still be running; so too once the project has closed or
    /// its branch moved, the switch's own first step included. A restore found finished clears its own mark, never another restore's.
    fn read_back_restore(&self, project: &Path, message: String, asked: (u64, u64), watch: Arc<JobWatch>) -> Receiver<Result<bool, String>> {
        let (inner, path) = (self.inner.clone(), project.to_path_buf());
        self.on_a_reader(project, move |reader| {
            #[cfg(test)]
            hold_reading(&inner, ReadingAt::Start);
            // The baseline first: read after the page, it could be newer than the page, which
            // would then look like a new version though nothing has happened since.
            let before = lock(&watch.before_commit).clone();
            #[cfg(test)]
            hold_reading(&inner, ReadingAt::Baseline);
            let page = reader.versions(None, 1).map_err(|e| e.to_string())?;
            let newest = page.versions.first();
            let made =
                newest.is_some_and(|v| before.as_ref().is_some_and(|(b, _)| *b != v.hash) && v.description.as_deref() == Some(message.as_str()));
            #[cfg(test)]
            hold_reading(&inner, ReadingAt::Page);
            // After the page: a switch shows its target before its generation moves, so a page
            // read from the target is found here; one read before the switch is refused as well.
            let same_branch = reader.active_branch().ok().and_then(|name| SafeBranch::found(&name).ok());
            let same_branch = before.as_ref().is_some_and(|(_, ran_on)| same_branch.is_some_and(|now| now.same_branch(ran_on)));
            // Under the writer's lock, so that this and its mark decide in either order.
            let mut unknown = lock(&inner.restores_unknown);
            if !made || !same_branch || asked != (generation_of(&inner, &path), instance_of(&inner, &path)) {
                return Err("whether the restore finished could not be told".to_string());
            }
            watch.confirmed.store(true, Ordering::SeqCst);
            if unknown.get(&path).is_some_and(|mark| Arc::ptr_eq(mark, &watch)) {
                unknown.remove(&path);
            }
            Ok(true)
        })
    }

    /// Hands the writer `project`'s newest model, counted for any described save still being checked.
    fn hand(&self, project: &Path, model: Handed) {
        // Counted, said and sent under one lock, so the count always agrees with the writer's queue, and what
        // becomes of older work takes back nothing of this.
        let mut handed = lock(&self.inner.handed);
        handed.entry(project.to_path_buf()).or_default().given += 1;
        lock(&self.inner.writing).entry(project.to_path_buf()).or_default().pending = true;
        let stale = tr("A change arrived after the branch changed, so it was not written.");
        let sent = writer(&self.inner).send(Job::Write(project.to_path_buf(), model, generation_of(&self.inner, project), stale));
        drop(handed);
        if let Err(e) = sent {
            log::error!("the model could not be handed to the writer: {e}");
            lock(&self.inner.writing).entry(project.to_path_buf()).or_default().error = Some(WriteError::Failed("the writer stopped".into()));
        }
    }

    /// Runs `read` with the project's reader on a thread of its own and gives its answer. Only the
    /// short lock on the readers is taken here, so the read waits for no write and no write waits
    /// for it. Refused past [`MOST_READS`] reads under way, and for a project no longer open: its
    /// reader has left the map, so a later read cannot reach it. An answer read across a change of
    /// the project's branch is dropped: the receiver sees no answer rather than another branch's.
    fn on_a_reader<T: Send + 'static, E: From<String> + Send + 'static>(
        &self,
        project: &Path,
        read: impl FnOnce(&VersionReader) -> Result<T, E> + Send + 'static,
    ) -> Receiver<Result<T, E>> {
        let (tx, rx) = channel();
        let generation = generation_of(&self.inner, project);
        let (inner, path) = (self.inner.clone(), project.to_path_buf());
        let slot = match self.take_a_read(project) {
            Ok(slot) => slot,
            Err(why) => {
                let _ = tx.send(Err(why.into()));
                return rx;
            }
        };
        let answer = tx.clone();
        let work = move || {
            // In this order, so that a panic gives the place back before the sender goes.
            let (answer, slot) = (answer, slot);
            let result = read(&slot.0.reader);
            drop(slot);
            if generation_of(&inner, &path) == generation {
                let _ = answer.send(result);
            }
        };
        match std::thread::Builder::new().name("archforge-versions".into()).spawn(work) {
            Ok(handle) => {
                let mut closers = lock(&self.inner.closers);
                closers.retain(|c| !c.is_finished());
                closers.push(handle);
            }
            Err(e) => {
                let _ = tx.send(Err(format!("the read could not start: {e}").into()));
            }
        }
        rx
    }
}

impl ProjectHost for Projects {
    /// The check's answer goes to the window from a thread of its own, worded in the language shown
    /// when the switch was asked for; the unsaved mark is set before the model goes.
    fn begin_branch_switch(&self, project: &Path, branch: String) -> Result<BranchSwitch, String> {
        let target = SafeBranch::found(&branch).map_err(|e| SwitchError::Failed(e.to_string()).words())?;
        let SwitchSteps { check, moving } = self.start_switch(project, target).map_err(|e| e.words())?;
        let language = archforge_ui_egui::i18n::language();
        let unsaved = Arc::new(AtomicBool::new(false));
        let (send, read) = channel();
        let marked = unsaved.clone();
        let forward = move || {
            archforge_ui_egui::i18n::set_language(language);
            let _ = send.send(match check.recv().unwrap_or(Err(SwitchError::NoAnswer)) {
                Ok(checked) => {
                    marked.store(checked.unsaved, Ordering::SeqCst);
                    Ok(checked.rows)
                }
                Err(error) => {
                    log::warn!("a branch check stopped: {error}");
                    Err(error.words().into())
                }
            });
        };
        spawn_wait(&self.inner, forward).map_err(|e| SwitchError::Failed(format!("the switch could not start: {e}")).words())?;
        Ok(BranchSwitch { read, unsaved, job: moving.into_job() })
    }

    /// As it was typed where Archforge made it.
    fn branch_shown(&self, stored: &str) -> String {
        SafeBranch::found(stored).map_or_else(|_| stored.to_string(), |b| b.shown())
    }

    /// Worded on the wait's own thread in the language shown when the job runs.
    fn restore_job(
        &self,
        project: &Path,
        commit: String,
        (saved_at, before_at): (String, String),
        by: SavedBy,
        repair: archforge_ui_egui::Repair,
    ) -> ReplacementJob {
        self.restore_job_within(project, RestoreRequest { commit, saved_at, before_at, by, repair }, RESTORE_LIMIT)
    }

    /// The name typed, stored as the project stores it; a refusal worded as the dialog says it.
    fn branch_name(&self, typed: &str) -> Result<String, String> {
        SafeBranch::typed(typed).map(|b| b.stored().to_string()).map_err(|problem| match problem {
            BranchNameProblem::Empty => tr("Enter a name."),
            BranchNameProblem::TooLong { .. } => fmt(&tr("At most {n} characters."), &[("n", &BRANCH_NAME_CHARS.to_string())]),
            BranchNameProblem::NotOneLine => tr("A name has to be one line."),
            BranchNameProblem::EdgeSpace => tr("A name can't start or end with a space."),
        })
    }

    /// The writer's creation at the version `start`, or with none from current work, its answer put
    /// as the window takes it. A branch made whose record stays is made.
    fn create_branch(&self, path: &Path, name: &str, start: Option<&str>) -> Receiver<Result<(), BranchRefused>> {
        let made = |name| match start {
            Some(start) => Projects::create_branch(self, path, name, start.to_string()),
            None => self.create_branch_from_work(path, name),
        };
        match SafeBranch::found(name) {
            Ok(name) => branch_answer(made(name), branch_made, not_made),
            Err(e) => refused_at_once(e.to_string()),
        }
    }

    /// The writer's creation from current work, `model` along with it.
    fn create_branch_from_saved(
        &self,
        path: &Path,
        name: &str,
        model: archforge_mof::Frozen,
        notations: &'static archforge_notations::Notations,
    ) -> Receiver<Result<(), BranchRefused>> {
        match SafeBranch::found(name) {
            Ok(name) => branch_answer(self.ask_for_branch(path, name, BranchFrom::Work(Some((Box::new(model), notations)))), branch_made, not_made),
            Err(e) => refused_at_once(e.to_string()),
        }
    }

    /// The writer's rename, its answer put as the window takes it.
    fn rename_branch(&self, path: &Path, from: &str, to: &str) -> Receiver<Result<(), BranchRefused>> {
        match (SafeBranch::found(from), SafeBranch::found(to)) {
            (Ok(from), Ok(to)) => branch_answer(Projects::rename_branch(self, path, from, to), |()| {}, not_renamed),
            (Err(e), _) | (_, Err(e)) => refused_at_once(e.to_string()),
        }
    }

    /// Read off the writer, as [`Projects::branch_counts`] is.
    fn branch_counts(&self, path: &Path, branch: &str) -> Receiver<Result<BranchCounts, String>> {
        match SafeBranch::found(branch) {
            Ok(branch) => Projects::branch_counts(self, path, branch),
            Err(e) => {
                let (tx, rx) = channel();
                let _ = tx.send(Err(e.to_string()));
                rx
            }
        }
    }

    /// The writer's delete, its answer put as the window takes it, on a thread of its own as only
    /// the writer can answer it.
    fn delete_branch(&self, path: &Path, name: &str) -> Receiver<Result<Vec<Uuid>, BranchNotDeleted>> {
        match SafeBranch::found(name) {
            Ok(branch) => deleted_answer(Projects::delete_branch(self, path, branch), |wait| {
                std::thread::Builder::new().name("archforge-branch-delete".into()).spawn(wait).map(drop)
            }),
            Err(e) => {
                let (tx, rx) = channel();
                let _ = tx.send(Err(BranchNotDeleted::Failed(e.to_string())));
                rx
            }
        }
    }

    /// Opens the project on `main`, with no branch stored for it.
    fn open(&self, path: &Path) -> Receiver<Result<Opened, CreateError>> {
        self.open_on(path, None)
    }

    /// Opens the project on its own thread, on the stored `branch` when that can still be opened;
    /// otherwise on `main`, and what is opened carries the reason as a notice.
    fn open_on(&self, path: &Path, branch: Option<&str>) -> Receiver<Result<Opened, CreateError>> {
        let (tx, rx) = channel();
        let inner = self.inner.clone();
        let path = path.to_path_buf();
        let stored = branch.map(str::to_string);
        let reply = tx.clone();
        match std::thread::Builder::new().name("archforge-open".into()).spawn(move || open_job(&inner, &path, stored.as_deref(), &reply)) {
            Ok(handle) => *lock(&self.inner.worker) = Some(handle),
            Err(e) => {
                let _ = tx.send(Err(CreateError::Failed { detail: format!("the work could not start: {e}") }));
            }
        }
        rx
    }

    /// Hands the writer `project`'s newest rows, counted for any described save still being checked.
    fn write(&self, project: &Path, rows: Rows) {
        self.hand(project, Handed::Rows(rows));
    }

    /// Hands the writer `project`'s model as frozen, made of `notations`, for it to build the rows in
    /// their tables, counted as `write`'s are.
    fn write_model(&self, project: &Path, model: archforge_mof::Frozen, notations: &'static archforge_notations::Notations) {
        self.hand(project, Handed::Model(Box::new(model), notations));
    }

    /// Save, under `description` when one is given. A description of the wrong shape is refused
    /// here; a good one is checked against the kept API keys first, and only then asked of the
    /// writer, which answers [`SaveError::Changed`] when more rows came in during the check.
    fn save(&self, project: &Path, description: Option<String>, by: SavedBy) -> Receiver<Result<Saved, SaveError>> {
        let (tx, rx) = channel();
        let generation = generation_of(&self.inner, project);
        match description {
            None => send_save(&self.inner, project, by, generation, None, tx),
            Some(text) => match check_description(&text) {
                Ok(()) => save_described(&self.inner, project, by, generation, text, tx),
                Err(problem) => {
                    let _ = tx.send(Err(SaveError::Failed(refusal(problem))));
                }
            },
        }
        rx
    }

    /// A page of the project's versions, read on a thread of its own ([`Projects::on_a_reader`]).
    fn versions(&self, project: &Path, after: Option<String>, limit: usize) -> Receiver<Result<VersionsPage, String>> {
        self.on_a_reader(project, move |reader| reader.versions(after.as_deref(), limit).map(page_of).map_err(|e| e.to_string()))
    }

    /// The project's first [`MAX_BRANCHES`] branches, read on a thread of its own
    /// ([`Projects::on_a_reader`]); see [`branch_entries`].
    fn branches(&self, project: &Path) -> Receiver<Result<(Vec<BranchEntry>, bool), String>> {
        self.on_a_reader(project, |reader| branch_entries(reader, MAX_BRANCHES))
    }

    /// The model a version of the project holds, read on a thread of its own ([`Projects::on_a_reader`]).
    fn read_version(&self, project: &Path, commit: String) -> Receiver<VersionRead> {
        let inner = self.inner.clone();
        self.on_a_reader(project, move |reader| {
            let schema = schema(&inner).map_err(|e| format!("{e:?}"))?;
            reader.read_model_at(&schema, &commit).map(Arc::new).map_err(version_read_error)
        })
    }

    /// The model a version on another branch's line holds, read as [`Projects::read_version`] reads;
    /// a name that can't be used has no versions to read.
    fn read_branch_version(&self, project: &Path, branch: &str, commit: String) -> Receiver<VersionRead> {
        let (inner, branch) = (self.inner.clone(), SafeBranch::found(branch));
        self.on_a_reader(project, move |reader| {
            let branch = branch.map_err(|_| VersionReadError::Unavailable)?;
            let schema = schema(&inner).map_err(|e| format!("{e:?}"))?;
            reader.read_model_on(&schema, &branch, &commit).map(Arc::new).map_err(version_read_error)
        })
    }

    /// The branch the project is on, from its reader: it waits for no write.
    fn current_branch(&self, project: &Path) -> Option<String> {
        lock(&self.inner.readers).get(project).map(|open| open.reader.current_branch().stored().to_string())
    }

    fn writing(&self, project: &Path) -> Writing {
        lock(&self.inner.writing).get(project).cloned().unwrap_or_default()
    }

    fn close(&self, project: &Path) -> Receiver<Result<(), String>> {
        let (tx, rx) = channel();
        let inner = self.inner.clone();
        let path = project.to_path_buf();
        let reply = tx.clone();
        // Its server stops off the interface thread; what waits for it is written first.
        match std::thread::Builder::new().name("archforge-close".into()).spawn(move || close_job(&inner, &path, &reply)) {
            Ok(handle) => {
                let mut closers = lock(&self.inner.closers);
                closers.retain(|c| !c.is_finished());
                closers.push(handle);
            }
            Err(e) => {
                let _ = tx.send(Err(format!("the work could not start: {e}")));
            }
        }
        rx
    }

    fn discard_and_close(&self, project: &Path) -> Receiver<Result<(), String>> {
        self.close_unwritten(project, true)
    }

    fn close_without_writing(&self, project: &Path) -> Receiver<Result<(), String>> {
        self.close_unwritten(project, false)
    }

    fn find_dolt(&self) -> Receiver<Result<(), String>> {
        let (tx, rx) = channel();
        let inner = self.inner.clone();
        let reply = tx.clone();
        // `dolt version` runs off the interface thread; one that is found is kept for every project.
        let looked = std::thread::Builder::new().name("archforge-dolt".into()).spawn(move || {
            let answer = dolt(&inner).map(|_| ()).map_err(|e| match e {
                CreateError::DoltMissing { detail } | CreateError::Failed { detail } | CreateError::FolderUnusable { detail } => detail,
                other => format!("{other:?}"),
            });
            let _ = reply.send(answer);
        });
        if let Err(e) = looked {
            let _ = tx.send(Err(format!("the look for dolt could not start: {e}")));
        }
        rx
    }

    fn create(&self, folder: &Path, name: &str) -> Receiver<Result<Opened, CreateError>> {
        let (tx, rx) = channel();
        let inner = self.inner.clone();
        let (folder, name) = (folder.to_path_buf(), name.to_string());
        let reply = tx.clone();
        match std::thread::Builder::new().name("archforge-create".into()).spawn(move || job(&inner, &folder, &name, &reply)) {
            Ok(handle) => {
                // An earlier worker has finished or waits on the job lock; exit waits for the newest.
                *lock(&self.inner.worker) = Some(handle);
            }
            Err(e) => {
                let _ = tx.send(Err(CreateError::Failed { detail: format!("the work could not start: {e}") }));
            }
        }
        rx
    }
}

/// One creation, on the worker thread.
fn job(inner: &Inner, folder: &Path, name: &str, reply: &Sender<Result<Opened, CreateError>>) {
    let _job = lock(&inner.job);
    if let Err(e) = room(inner) {
        let _ = reply.send(Err(e));
        return;
    }
    let result = dolt(inner).and_then(|dolt| {
        let opts = ServerOptions::new(inner.settings.join("servers"));
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or_else(|e| {
            log::warn!("the clock reads before 1970 ({e}); the project's creation time says 1970");
            0
        });
        let hooks = Hooks { cancel: Some(inner.cancel.clone()), ..Hooks::default() };
        let project =
            Project::create_with(&dolt, &opts, folder, name, &inner.created_by, &archforge_project::timestamp(now), &hooks).map_err(kind)?;
        // The project records which model it holds; each table comes with the first rows that go there.
        match schema(inner).and_then(|s| project.prepare_model(&s).map_err(kind)) {
            Ok(()) => Ok(project),
            Err(e) => {
                let _ = project.close();
                Err(e)
            }
        }
    });
    let answer = match result {
        Ok(project) if inner.cancel.load(Ordering::SeqCst) => {
            // Quitting while it ran: the project exists and is closed again, not kept open.
            let _ = project.close();
            Err(CreateError::Failed { detail: "Archforge is quitting".into() })
        }
        Ok(project) => {
            let opened = Opened { name: project.settings().name.clone(), path: project.path().to_path_buf(), ..Default::default() };
            log::info!("created the project {}", opened.path.display());
            adopt(inner, project).map(|()| opened)
        }
        Err(e) => {
            log::warn!("a project could not be created: {e:?}");
            Err(e)
        }
    };
    let _ = reply.send(answer);
}

/// One opening, on the worker thread: the project's server, its model's tables and rows. A project
/// holding diagrams of kinds no notation knows is refused before anything is written.
fn open_job(inner: &Inner, path: &Path, stored: Option<&str>, reply: &Sender<Result<Opened, CreateError>>) {
    let _job = lock(&inner.job);
    // A project already open is read where it is (the window shows its tab when it has one),
    // after what waits for it was written.
    let same = |p: &&Project| std::fs::canonicalize(path).is_ok_and(|c| c == p.path() || std::fs::canonicalize(p.path()).is_ok_and(|q| q == c));
    let held = lock(&inner.open).iter().find(same).map(|p| p.path().to_path_buf());
    if let Some(held) = held
        && let Err(e) = flush_one(inner, &held)
    {
        let _ = reply.send(Err(CreateError::Failed { detail: e }));
        return;
    }
    let open = lock(&inner.open);
    if let Some(project) = open.iter().find(same) {
        let answer = schema(inner).and_then(|s| {
            // Nothing that came in is taken over: a tab the project has goes on showing the model it has, and
            // these rows go nowhere. The window hears of it, as after any other look.
            let read = project.read_work(&s).inspect_err(|e| looked::<()>(inner, project.path(), Err(e)));
            // A merge made by hand since it opened is checked like any other, and its refusal says more.
            project.check_history(&project.current_branch(), &s).map_err(kind)?;
            let archforge_project::Work { rows, unsaved } = read.map_err(kind)?;
            Ok(Opened {
                name: project.settings().name.clone(),
                path: project.path().to_path_buf(),
                model: Some(Arc::new(rows)),
                unsaved,
                notice: None,
            })
        });
        drop(open);
        let _ = reply.send(answer);
        return;
    }
    drop(open);
    if let Err(e) = room(inner) {
        let _ = reply.send(Err(e));
        return;
    }
    let result = dolt(inner).and_then(|dolt| {
        let opts = ServerOptions::new(inner.settings.join("servers"));
        let project = Project::open(&dolt, &opts, path).map_err(kind)?;
        // Before anything that writes (recovery, the stored branch's checks, the preparation):
        // refused as it is, with no tab opened.
        let unread = match known_kinds_only(&project, stored, |name| project.branch_named(name)) {
            Ok(unread) => unread,
            Err(e) => {
                let _ = project.close();
                return Err(e);
            }
        };
        // Provisional, for recovery alone: told which branch it may open on, so that recovery keeps
        // it, before anything lists or reads branches. `open_on_stored` below settles the branch.
        // A record naming a stored branch that has gone is logged as protected, not as no branch;
        // the record is removed all the same.
        if let Some(wanted) = stored.and_then(|name| SafeBranch::found(name).ok()) {
            project.set_current_branch(wanted);
        }
        project.recover_creation();
        let read = schema(inner).and_then(|s| {
            let notice = match (unread.stored, stored) {
                // A stored branch whose kinds were not read is not opened, so not written: `main` is.
                (Some(why), Some(name)) => {
                    project.set_current_branch(SafeBranch::default());
                    Some(branch_notice(name, why))
                }
                _ => stored.and_then(|name| project.open_on_stored(name, &s).err().map(|e| branch_notice(name, e))),
            };
            // Fallen back to a `main` whose kinds could not be read: refused with why, before it is
            // prepared. Before this, only recovery and the stored branch's checks ran, and they wrote
            // to no branch whose kinds were not read and known.
            if let Some(e) = unread.main.filter(|_| project.current_branch().same_branch(&SafeBranch::default())) {
                return Err(e);
            }
            let archforge_project::Work { rows, unsaved } = project.open_model(&s).map_err(kind)?;
            // Damaged conversations never keep the model from opening: the chat panel says why.
            if let Err(e) = project.open_chats(&now()) {
                log::warn!("the conversations of {} were not prepared: {e}", project.path().display());
            }
            Ok((rows, unsaved, notice))
        });
        match read {
            Ok(read) => Ok((project, read)),
            Err(e) => {
                let _ = project.close();
                Err(e)
            }
        }
    });
    let answer = match result {
        Ok((project, _)) if inner.cancel.load(Ordering::SeqCst) => {
            let _ = project.close();
            Err(CreateError::Failed { detail: "Archforge is quitting".into() })
        }
        Ok((project, (rows, unsaved, notice))) => {
            let opened =
                Opened { name: project.settings().name.clone(), path: project.path().to_path_buf(), model: Some(Arc::new(rows)), unsaved, notice };
            log::info!("opened the project {}", opened.path.display());
            adopt(inner, project).map(|()| opened)
        }
        Err(e) => {
            log::warn!("a project could not be opened: {e:?}");
            Err(e)
        }
    };
    let _ = reply.send(answer);
}

/// Refuses a project just opened when the diagrams of a branch it could open on, the one `stored`
/// names and `main`, are of kinds no notation knows, naming those kinds as stored, the stored
/// branch's first, each once and at most [`MOST_UNKNOWN_KINDS`]: read raw, so before anything is
/// written. `lookup` finds the branch a stored name means ([`Project::branch_named`]). A stored
/// branch that is gone opens nowhere and is not read. One whose kinds cannot be read, or that cannot
/// be looked up (its name not one, or the lookup failing), is not opened, so never written, and
/// `main` opens with the reason, so a damaged branch never keeps the project from opening. Once the
/// stored branch is read, `main` is only where the opening falls back to: a `main` whose kinds
/// cannot be read then refuses only that fallback, with the reason given back here.
fn known_kinds_only(
    project: &Project,
    stored: Option<&str>,
    lookup: impl FnOnce(&str) -> Result<SafeBranch, archforge_project::StoredBranch>,
) -> Result<KindsUnread, CreateError> {
    let (known, main) = (archforge_notations::NOTATIONS.kinds(), SafeBranch::default());
    let (mut kinds, mut read, mut unread) = (Vec::new(), false, None);
    let not_read = |on: &str, why: &dyn std::fmt::Display| {
        log::warn!("the diagram kinds of {} on {on} were not read: {why}", project.path().display());
        Some(archforge_project::StoredBranch::CannotOpen(why.to_string()))
    };
    match stored.map(|name| (name, lookup(name))) {
        Some((_, Ok(branch))) if !branch.same_branch(&main) => match project.unknown_diagram_kinds(&branch, &known) {
            Ok(found) => (kinds, read) = (found, true),
            Err(e) => unread = not_read(branch.stored(), &e),
        },
        // A lookup that failed now may not fail when the branch is opened: it is not read, so not opened.
        Some((name, Err(archforge_project::StoredBranch::CannotOpen(why)))) => unread = not_read(name, &why),
        _ => {}
    }
    let fallback = match project.unknown_diagram_kinds(&main, &known) {
        Ok(found) => {
            add_kinds(&mut kinds, found);
            None
        }
        Err(e) if read => {
            log::warn!("the diagram kinds of {} on main were not read: {e}", project.path().display());
            Some(kind(e))
        }
        Err(e) => return Err(kind(e)),
    };
    if kinds.is_empty() { Ok(KindsUnread { stored: unread, main: fallback }) } else { Err(CreateError::UnsupportedKinds { kinds }) }
}

/// What an opening goes on with once the kinds were read: why the stored branch is not opened, its
/// kinds not having been read, and why `main` may not be fallen back to, its kinds not having been.
struct KindsUnread {
    stored: Option<archforge_project::StoredBranch>,
    main: Option<CreateError>,
}

/// Adds `more` to `kinds` after them, a kind already there not again, until there are
/// [`MOST_UNKNOWN_KINDS`].
fn add_kinds(kinds: &mut Vec<String>, more: Vec<String>) {
    for kind in more {
        if kinds.len() < MOST_UNKNOWN_KINDS && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
}

/// The window's words for why the branch `stored` did not open. A name made in Archforge is shown
/// as it was typed.
fn branch_notice(stored: &str, why: archforge_project::StoredBranch) -> BranchNotice {
    let name = SafeBranch::found(stored).map_or_else(|_| stored.to_string(), |b| b.shown());
    match why {
        archforge_project::StoredBranch::Gone => BranchNotice::Gone { name },
        archforge_project::StoredBranch::CannotOpen(why) => BranchNotice::CannotOpen { name, why },
    }
}

/// Refuses another project when [`MAX_OPEN`] are open.
fn room(inner: &Inner) -> Result<(), CreateError> {
    if lock(&inner.open).len() >= MAX_OPEN {
        return Err(CreateError::Failed { detail: format!("{MAX_OPEN} projects are open; close one to open another") });
    }
    Ok(())
}

/// A project ready to be open joins the open ones.
fn adopt(inner: &Inner, project: Project) -> Result<(), CreateError> {
    let mut open = lock(&inner.open);
    if open.len() >= MAX_OPEN {
        drop(open);
        let _ = project.close();
        return Err(CreateError::Failed { detail: format!("{MAX_OPEN} projects are open; close one to open another") });
    }
    let reader = OpenReader { reader: project.version_reader(), under_way: AtomicUsize::new(0) };
    lock(&inner.readers).insert(project.path().to_path_buf(), Arc::new(reader));
    open.push(project);
    Ok(())
}

/// Closes the project at `path`, one job at a time: what waits for it is written, then its server
/// stops. When its changes cannot be written it stays open and the answer says why, so the window
/// keeps its tab and nothing is lost.
fn close_job(inner: &Arc<Inner>, path: &Path, reply: &Sender<Result<(), String>>) {
    let _job = lock(&inner.job);
    if let Err(e) = flush_one(inner, path) {
        log::error!("{} stays open: {e}", path.display());
        let _ = reply.send(Err(e));
        return;
    }
    keep_chats(inner, path);
    let project = {
        let mut open = lock(&inner.open);
        open.iter().position(|p| p.path() == path).map(|i| open.remove(i))
    };
    settle_reads(inner, path, FLUSH_BUDGET);
    waits_no_more(inner, path);
    lock(&inner.restores_unknown).remove(path);
    *lock(&inner.instances).entry(path.to_path_buf()).or_default() += 1;
    if let Some(project) = project {
        log::info!("closed the project {}", path.display());
        if let Err(e) = project.close() {
            log::warn!("the project {} did not close cleanly: {e}", path.display());
        }
    }
    let _ = reply.send(Ok(()));
}

/// Closes a project without writing what waits for it: the writer forgets its waiting rows, then
/// the project closes. With `reset` (Don't save) it is first put back to its last save, and a
/// reset that fails keeps it open, saying why; without (Close without writing) what was written
/// stays, unsaved, for the next opening. A writer too busy to let go keeps it open too, so no
/// forgotten rows can reach it later.
fn discard_job(inner: &Arc<Inner>, path: &Path, reset: bool, reply: &Sender<Result<(), String>>) {
    let _job = lock(&inner.job);
    let busy = || {
        log::warn!("the writer did not let go of {} in time; it stays open", path.display());
        "the changes are still being written; try again in a moment".to_string()
    };
    if reset {
        // On the writer, after every job sent before it: what waits is forgotten, the conversations
        // are kept, then the model goes back to its last save.
        let (done, answer) = channel();
        let claim = Arc::new(AtomicBool::new(false));
        let undone = match writer(inner).send(Job::Discard(path.to_path_buf(), claim.clone(), done)) {
            Ok(()) => match answer.recv_timeout(FLUSH_BUDGET) {
                Ok(answer) => answer,
                // Given up on before the writer took it: it will not run.
                Err(_) if claim.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() => Err(busy()),
                // The writer has taken it: its answer comes once the reset ends.
                Err(_) => answer.recv().unwrap_or_else(|_| Err("the writer stopped".into())),
            },
            Err(_) => Err(busy()),
        };
        if let Err(e) = undone {
            log::warn!("the project {} could not be put back to its last save: {e}", path.display());
            let _ = reply.send(Err(format!("it could not be put back to its last save ({e})")));
            return;
        }
        log::info!("put the project {} back to its last save", path.display());
    } else {
        let writer = lock(&inner.writer).clone();
        if let Some(tx) = writer {
            let (done, answer) = channel();
            if tx.send(Job::Drop(path.to_path_buf(), done)).is_err() || answer.recv_timeout(FLUSH_BUDGET).is_err() {
                let _ = reply.send(Err(busy()));
                return;
            }
        }
        keep_chats(inner, path);
    }
    let project = {
        let mut open = lock(&inner.open);
        open.iter().position(|p| p.path() == path).map(|i| open.remove(i))
    };
    settle_reads(inner, path, FLUSH_BUDGET);
    waits_no_more(inner, path);
    lock(&inner.restores_unknown).remove(path);
    *lock(&inner.instances).entry(path.to_path_buf()).or_default() += 1;
    if let Some(project) = project
        && let Err(e) = project.close()
    {
        log::warn!("the project {} did not close cleanly: {e}", path.display());
    }
    let _ = reply.send(Ok(()));
}

impl Projects {
    /// Closes `project` without writing what waits for it, off the interface thread; with `reset`
    /// put back to its last save first.
    fn close_unwritten(&self, project: &Path, reset: bool) -> Receiver<Result<(), String>> {
        let (tx, rx) = channel();
        let inner = self.inner.clone();
        let path = project.to_path_buf();
        let reply = tx.clone();
        match std::thread::Builder::new().name("archforge-discard".into()).spawn(move || discard_job(&inner, &path, reset, &reply)) {
            Ok(handle) => {
                let mut closers = lock(&self.inner.closers);
                closers.retain(|c| !c.is_finished());
                closers.push(handle);
            }
            Err(e) => {
                let _ = tx.send(Err(format!("the work could not start: {e}")));
            }
        }
        rx
    }
}

#[cfg(test)]
impl Projects {
    /// Waits until what waits for `project` is written, as a closing does first.
    pub(crate) fn flush_for_test(&self, project: &Path) -> Result<(), String> {
        flush_one(&self.inner, project)
    }

    /// Runs `statement` on `branch` of the open `project`, as another program would.
    pub(crate) fn run_outside(&self, project: &Path, branch: &str, statement: &str) {
        let open = lock(&self.inner.open);
        let open = open.iter().find(|p| p.path() == project).expect("it is open");
        open.outside_session_on(branch).unwrap().run(statement).unwrap();
    }
}

/// The model's tables, described once from every notation's storage.
fn schema(inner: &Inner) -> Result<Arc<ModelSchema>, CreateError> {
    #[cfg(test)]
    if inner.fail_schema.swap(false, Ordering::SeqCst) {
        return Err(CreateError::Failed { detail: "a test refused".into() });
    }
    let mut held = lock(&inner.schema);
    if let Some(s) = held.as_ref() {
        return Ok(s.clone());
    }
    let failed = |detail: String| CreateError::Failed { detail };
    let universe = archforge_notations::NOTATIONS.store(Box::new(|| archforge_mof::Uuid([0; 16]))).map_err(failed)?.universe().clone();
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let s = Arc::new(
        ModelSchema::new(&universe, tables, junctions, &archforge_notations::NOTATIONS.claims(), &archforge_notations::NOTATIONS.list_rules())
            .map_err(failed)?,
    );
    *held = Some(s.clone());
    Ok(s)
}

/// The writer's inbox, starting the writer with the first job.
fn writer(inner: &Arc<Inner>) -> Sender<Job> {
    let mut held = lock(&inner.writer);
    if let Some(tx) = held.as_ref() {
        return tx.clone();
    }
    let (tx, rx) = channel::<Job>();
    let worker = inner.clone();
    if let Err(e) = std::thread::Builder::new().name("archforge-write".into()).spawn(move || write_loop(&worker, &rx)) {
        log::error!("the writer could not start: {e}");
    }
    *held = Some(tx.clone());
    tx
}

/// The writer: each project's newest rows once changes settle; a save writes what waits, then
/// commits. Rows that failed to be written are tried again with the next change or Save, not on a
/// timer. What waits is one set of rows per open project at most.
fn write_loop(inner: &Inner, rx: &Receiver<Job>) {
    let mut waiting: BTreeMap<PathBuf, Handed> = BTreeMap::new();
    // Whether the last write left rows behind, which then wait for the next change or Save. It
    // changes only when a write was tried, or new rows come in, which any write needs first: so
    // forgetting one project's rows says nothing of another's, and a value left over with nothing
    // waiting is cleared before it can matter.
    let mut failed = false;
    loop {
        let job = if !waiting.is_empty() && !failed {
            match rx.recv_timeout(SETTLE) {
                Ok(job) => Some(job),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    write_waiting(inner, &mut waiting);
                    return;
                }
            }
        } else {
            match rx.recv() {
                Ok(job) => Some(job),
                Err(_) => return,
            }
        };
        match job {
            Some(Job::Write(project, handed, generation, stale)) => {
                lock(&inner.handed).entry(project.clone()).or_default().taken += 1;
                if generation != generation_of(inner, &project) {
                    log::warn!("changes for {} made before its branch changed are dropped", project.display());
                    if !waiting.contains_key(&project) {
                        waits_no_more(inner, &project);
                    }
                    lock(&inner.writing).entry(project).or_default().error = Some(WriteError::Failed(stale));
                    continue;
                }
                waiting.insert(project, handed);
                failed = false;
            }
            None => {
                write_waiting(inner, &mut waiting);
                failed = !waiting.is_empty();
            }
            Some(Job::Save(project, described, reply)) => {
                if let Some((p, _, generation)) = &project
                    && *generation != generation_of(inner, p)
                {
                    let _ = reply.send(Err(SaveError::BranchChanged));
                    continue;
                }
                // Before anything is written: the rows that came in stay waiting, as any others do.
                if let (Some((p, ..)), Some(d)) = (&project, &described)
                    && lock(&inner.handed).get(p).map_or(0, |handed| handed.taken) != d.handed
                {
                    let _ = reply.send(Err(SaveError::Changed));
                    continue;
                }
                write_waiting(inner, &mut waiting);
                failed = !waiting.is_empty();
                let answer = match project {
                    // A save needs its own project's rows written; a flush needs all.
                    Some((p, ..)) if waiting.contains_key(&p) => Err(save_refused(unwritten(inner, &p))),
                    Some((p, by, _)) => commit(inner, &p, described.map(|d| d.text), &by),
                    None => match waiting.keys().next() {
                        Some(p) => Err(save_refused(unwritten(inner, p))),
                        None => Ok(Saved::NothingNew),
                    },
                };
                let _ = reply.send(answer);
            }
            #[cfg(test)]
            Some(Job::Peek(reply)) => {
                let _ = reply.send(failed);
            }
            Some(Job::Drop(project, reply)) => {
                waiting.remove(&project);
                let _ = reply.send(());
            }
            Some(Job::Discard(project, claim, reply)) => {
                if claim.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                    // The closing stopped waiting and kept the project open: nothing changes.
                    continue;
                }
                let undone = lock(&inner.open).iter().find(|p| p.path() == project).map(|p| p.discard(&now()));
                let answer = match undone {
                    Some(undone) => {
                        looked(inner, &project, undone.as_ref());
                        undone.map_err(|e| e.to_string())
                    }
                    None => Err(format!("{} is no longer open", project.display())),
                };
                // The rows waiting are forgotten only once the model is back at its save: a refused
                // Don't save keeps the project open with every change it shows.
                if answer.is_ok() {
                    waiting.remove(&project);
                }
                let _ = reply.send(answer);
            }
            Some(Job::Chat(project, generation, job)) => {
                let open = lock(&inner.open);
                let moved = generation != generation_of(inner, &project);
                // A failing job never stops the writer: the model's rows still get written.
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    job(if moved { Err(NoProject::OtherBranch) } else { open.iter().find(|p| p.path() == project).ok_or(NoProject::NotOpen) })
                }));
                if ran.is_err() {
                    log::error!("a job on the conversations of {} failed", project.display());
                }
            }
            Some(Job::CheckSwitch(project, target, asked, shown, reply)) => {
                let _ = reply.send(check_switch(inner, &project, &target, asked, &shown, &mut waiting, &mut failed));
            }
            Some(Job::Switch(project, target, asked, under_way, shown, reply)) => {
                if under_way.claim.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                    // The wait gave up on it before it started: it must not run late.
                    continue;
                }
                let answer = switch(inner, &project, target, asked, &shown, &mut waiting, &mut failed);
                under_way.finished.store(true, Ordering::SeqCst);
                // Released before the answer, so whoever has the answer can ask again at once.
                drop(under_way);
                let _ = reply.send(answer);
            }
            Some(Job::CreateBranch(project, name, from, generation, instance, reply)) => {
                let _ = reply.send(create_branch(inner, &project, &name, from, generation, instance, &mut waiting, &mut failed));
            }
            Some(Job::DeleteBranch(project, branch, generation, instance, reply)) => {
                let _ = reply.send(delete_branch(inner, &project, &branch, generation, instance));
            }
            Some(Job::RenameBranch(project, from, to, generation, instance, reply)) => {
                let _ = reply.send(rename_branch(inner, &project, &from, &to, generation, instance));
            }
            Some(Job::Restore(project, request, generation, instance, watch, reply)) => {
                if watch.claim.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                    // The wait gave up on it before it started: it must not run late.
                    continue;
                }
                let answer = restore(inner, &project, request, (generation, instance), &watch, &mut waiting, &mut failed);
                match &answer {
                    Ok(_) => looked(inner, &project, Ok(&())),
                    Err(RestoreError::ChangedOutside { .. }) => looked::<()>(inner, &project, Err(&archforge_project::Error::ChangedOutside)),
                    Err(_) => {}
                }
                let _ = reply.send(answer);
            }
            Some(Job::Flush(project, reply)) => {
                write_waiting(inner, &mut waiting);
                failed = !waiting.is_empty();
                let _ = reply.send(if waiting.contains_key(&project) { Err(unwritten(inner, &project).to_string()) } else { Ok(()) });
            }
        }
    }
}

/// Why `project`'s rows could not be written, as the last write said.
fn unwritten(inner: &Inner, project: &Path) -> WriteError {
    let said = lock(&inner.writing).get(project).and_then(|w| w.error.clone());
    said.unwrap_or_else(|| WriteError::Failed("the changes could not be written".into()))
}

/// The answer of a save whose rows could not be written.
fn save_refused(why: WriteError) -> SaveError {
    match why {
        WriteError::ChangedOutside => SaveError::ChangedOutside,
        WriteError::Failed(why) => SaveError::Failed(why),
    }
}

/// Why the project could not be written, in the shell's terms.
fn write_error(e: archforge_project::Error) -> WriteError {
    match e {
        archforge_project::Error::ChangedOutside => WriteError::ChangedOutside,
        e => WriteError::Failed(e.to_string()),
    }
}

/// Keeps for the window what a job other than a write found of changes from outside in `project`: one stops
/// Archforge from saving until a job goes through again. Another failure says nothing of that.
fn looked<T>(inner: &Inner, project: &Path, answer: Result<T, &archforge_project::Error>) {
    let mut states = lock(&inner.writing);
    match answer {
        Ok(_) => {
            if let Some(state) = states.get_mut(project) {
                state.error.take_if(|e| *e == WriteError::ChangedOutside);
            }
        }
        Err(archforge_project::Error::ChangedOutside) => {
            log::warn!("{} was changed outside Archforge: nothing is saved to it", project.display());
            states.entry(project.to_path_buf()).or_default().error = Some(WriteError::ChangedOutside);
        }
        Err(_) => {}
    }
}

/// Says that the writer has nothing of `project` left to write, and that nothing is wrong with writing to it. Work
/// handed over since, which the writer has not taken from its queue yet, goes on waiting.
fn waits_no_more(inner: &Inner, project: &Path) {
    let handed = lock(&inner.handed);
    let mut states = lock(&inner.writing);
    if handed.get(project).is_some_and(|handed| handed.taken < handed.given) {
        states.insert(project.to_path_buf(), Writing { pending: true, error: None });
    } else {
        states.remove(project);
    }
}

/// Writes the waiting rows to their projects; those that fail stay waiting, and each project's
/// state says how its own writing stands. Rows for a project that is no longer open are dropped.
fn write_waiting(inner: &Inner, waiting: &mut BTreeMap<PathBuf, Handed>) {
    let targets: Vec<PathBuf> = waiting.keys().cloned().collect();
    for target in targets {
        let open = lock(&inner.open);
        let Some(project) = open.iter().find(|p| p.path() == target) else {
            log::warn!("changes for {} arrived after it closed and are dropped", target.display());
            waiting.remove(&target);
            drop(open);
            waits_no_more(inner, &target);
            continue;
        };
        let Some(handed) = waiting.get_mut(&target) else { continue };
        // A model handed over frozen is built here, off the interface thread, once: a write that
        // fails after keeps its rows. One that can't be built waits as a write that failed does.
        if let Handed::Model(model, notations) = handed {
            let (tables, junctions) = notations.storage();
            match model.rows(&tables, &junctions) {
                Ok(rows) => *handed = Handed::Rows(rows),
                Err(e) => {
                    drop(open);
                    failed_write(inner, &target, WriteError::Failed(format!("the model could not be turned into rows: {e}")));
                    continue;
                }
            }
        }
        let Handed::Rows(rows) = &*handed else { continue };
        #[cfg(test)]
        let refused = take_fault(inner, |f| matches!(f, Fault::WriteBack)).is_some();
        #[cfg(not(test))]
        let refused = false;
        let result = if refused {
            Err(WriteError::Failed("a test refused".to_string()))
        } else {
            schema(inner).map_err(|e| WriteError::Failed(format!("{e:?}"))).and_then(|s| project.write_model(&s, rows).map_err(write_error))
        };
        drop(open);
        match result {
            Ok(()) => {
                waiting.remove(&target);
                waits_no_more(inner, &target);
            }
            Err(e) => failed_write(inner, &target, e),
        }
    }
}

/// Records that `target`'s rows still wait, and why the write failed; the same failure again is
/// logged once.
fn failed_write(inner: &Inner, target: &Path, e: WriteError) {
    let mut states = lock(&inner.writing);
    let state = states.entry(target.to_path_buf()).or_default();
    if state.error.as_ref() != Some(&e) {
        log::error!("the model of {} could not be written: {e}", target.display());
    }
    state.pending = true;
    state.error = Some(e);
}

/// Moves `path` to `target`, on the writer, after everything [`checked_target`] does. Only then do
/// the connections move, the change ledger start again and, last, the generation move: a job
/// asked for before that last step has the old generation and is refused when the writer reaches
/// it. A branch the project is on already, in any case, moves nothing. The project goes by the state
/// `shown`, as the first step left it.
fn switch(
    inner: &Inner,
    path: &Path,
    target: SafeBranch,
    asked: (u64, u64),
    shown: &Shown,
    waiting: &mut BTreeMap<PathBuf, Handed>,
    failed: &mut bool,
) -> Result<Switched, SwitchError> {
    let moved = checked_target(inner, path, &target.clone(), asked, waiting, failed, |project, (work, taken)| {
        project.move_to_branch(target, lock(shown).take().unwrap_or(taken));
        *lock(&inner.generations).entry(path.to_path_buf()).or_default() += 1;
        Ok(Switched::Moved(Arc::new(work.rows)))
    });
    match moved {
        Err(SwitchError::AlreadyOnIt) => Ok(Switched::AlreadyThere),
        Ok(there) => {
            // What still waited is in this branch. What came in from outside stays on the branch left.
            if waiting.remove(path).is_some() {
                *failed = !waiting.is_empty();
                waits_no_more(inner, path);
            }
            looked(inner, path, Ok(&()));
            Ok(there)
        }
        moved => moved,
    }
}

/// The first step of a switch, on the writer: what [`checked_target`] does, and no move. The
/// target's checks may upgrade its tables, which stays: the project stays on the branch it was on.
/// A target holding diagrams of kinds no notation knows is refused before those checks, so it is
/// not written. What it read is left in `shown` for the move.
fn check_switch(
    inner: &Inner,
    path: &Path,
    target: &SafeBranch,
    asked: (u64, u64),
    shown: &Shown,
    waiting: &mut BTreeMap<PathBuf, Handed>,
    failed: &mut bool,
) -> Result<CheckedBranch, SwitchError> {
    checked_target(inner, path, target, asked, waiting, failed, |_, (work, taken)| {
        *lock(shown) = Some(taken);
        Ok(CheckedBranch { rows: Arc::new(work.rows), unsaved: work.unsaved })
    })
}

/// What both steps of a switch do, in this order, on the writer: a job from before a close or
/// another switch is refused, and so is the branch the project is on, before anything is written;
/// what waits is written, and may go on waiting; work that waits is why it stops here, unless a change from
/// outside was known before that, as only then was the person told what becomes of the work; the target's
/// checks that write nothing run and its diagram kinds are read raw, and a target holding kinds no notation
/// knows is refused, naming them as an opening does, with nothing more written (AR-394's first decision: a
/// refused branch is not written at all); the target is checked, which may upgrade its tables, and its model
/// built; work that waits is why it stops here, unless the target holds it already; the waiting conversations
/// are committed, which does not stop the switch when it fails, as their rows stay uncommitted on the
/// branch left; and `then` runs on the result. `failed` changes only once the write has been tried.
fn checked_target<T>(
    inner: &Inner,
    path: &Path,
    target: &SafeBranch,
    (generation, instance): (u64, u64),
    waiting: &mut BTreeMap<PathBuf, Handed>,
    failed: &mut bool,
    then: impl FnOnce(&Project, (archforge_project::Work, archforge_project::Taken)) -> Result<T, SwitchError>,
) -> Result<T, SwitchError> {
    if instance != instance_of(inner, path) {
        return Err(SwitchError::Reopened);
    }
    if generation != generation_of(inner, path) {
        return Err(SwitchError::BranchChanged);
    }
    if lock(&inner.open).iter().find(|p| p.path() == path).ok_or(SwitchError::NotOpen)?.current_branch().same_branch(target) {
        return Err(SwitchError::AlreadyOnIt);
    }
    let schema = schema(inner).map_err(|e| SwitchError::Failed(format!("{e:?}")))?;
    let known = lock(&inner.writing).get(path).is_some_and(|state| state.error == Some(WriteError::ChangedOutside));
    write_waiting(inner, waiting);
    *failed = !waiting.is_empty();
    if waiting.contains_key(path) && !known {
        return Err(SwitchError::Unwritten(unwritten(inner, path)));
    }
    let (open, at) = open_as_asked(inner, path, (generation, instance), (SwitchError::Reopened, SwitchError::BranchChanged, SwitchError::NotOpen))?;
    let project = &open[at];
    known_kinds_on(project, target)?;
    let read = project.take_branch(target, &schema).map_err(SwitchError::Checks)?;
    if waiting.get(path).is_some_and(|waits| !is_there(waits, &read.0.rows)) {
        return Err(SwitchError::Unwritten(unwritten(inner, path)));
    }
    if let Err(e) = keep_conversations(inner, project) {
        log::warn!("the conversations of {} wait in their branch: {e}", path.display());
    }
    #[cfg(test)]
    if let Some(step) = lock(&inner.before_move).take() {
        step();
    }
    then(project, read)
}

/// Whether a branch holds the work that `waits`, `there` being the rows read from it: going to one that does
/// leaves nothing behind. Work that cannot be compared is taken for other work.
fn is_there(waits: &Handed, there: &Rows) -> bool {
    matches!(waits, Handed::Rows(rows) if same_model(rows, there))
}

/// Whether the rows `one` and `other` are the same model: the same elements, and in each list the same entries in
/// the same order. Rows that cannot be compared are taken for two models.
pub fn same_model(one: &Rows, other: &Rows) -> bool {
    let (tables, mut lists) = archforge_notations::NOTATIONS.storage();
    for list in &mut lists {
        // Also where the metamodel gives the order no meaning, as a person sees it all the same. Where nobody
        // does, rows stand in the order of their ids.
        list.ordered = true;
    }
    // As long as it takes: this runs on the writer.
    compare(one, other, &tables, &lists, usize::MAX).is_ok_and(|differences| differences.is_empty())
}

/// Refuses a switch to `target` when it holds diagrams of kinds no notation knows, naming them as an
/// opening does, or when its kinds cannot be read: read raw, so before anything is written to it.
/// The target's own checks that write nothing come first, so a branch that is gone, damaged or
/// scripted is refused for that, as before.
fn known_kinds_on(project: &Project, target: &SafeBranch) -> Result<(), SwitchError> {
    project.check_branch_settings(target).map_err(SwitchError::Checks)?;
    let accepted = archforge_notations::NOTATIONS.kinds();
    let kinds = project.unknown_diagram_kinds(target, &accepted).map_err(SwitchError::Checks)?;
    if kinds.is_empty() { Ok(()) } else { Err(SwitchError::UnsupportedKinds { kinds, accepted }) }
}

/// Whether what `classified` found means the restore goes on. A comparison too large to finish
/// goes on, as the commit still finds out when nothing differs, at the cost of a possibly needless
/// version of the unsaved work.
fn differs(found: Result<Vec<Difference>, ClassifyError>) -> Result<bool, RestoreError> {
    match found {
        Ok(differences) => Ok(!differences.is_empty()),
        Err(ClassifyError::Compare(CompareError::TooLarge { .. })) => Ok(true),
        Err(e) => Err(RestoreError::Failed(e.to_string())),
    }
}

/// Restores a version of `path` as a new version, on the writer. In this order: what waits is
/// written; a version holding diagrams of kinds no notation knows is refused, as an opening refuses
/// it, with nothing more written or made; the version is compared with what is stored, and when
/// nothing differs nothing more is written or made; unsaved work is kept as a version; the version's
/// rows are written in today's table shape, which leaves `settings` and the conversations as they are;
/// and they are committed. Each of these steps is taken only while nothing else has changed the project.
///
/// The comparison is here, not in the window as step 6 of the design's order has it: this spares
/// the frame and compares what is really stored, and nothing has been written at this point.
///
/// | Fails at | Versions made | The working set | The answer |
/// |---|---|---|---|
/// | The version's diagram kinds | None | Unchanged | [`RestoreError::UnsupportedKinds`] |
/// | Keeping the work: no version | None | Unchanged | [`RestoreError::WorkNotKept`] |
/// | Keeping the work: cannot tell | Perhaps that one | Unchanged | [`RestoreError::WorkUnknown`] |
/// | Writing the rows, however it failed | Any of the work | The work's rows are written back | [`RestoreError::NotRestored`] |
/// | The commit: no version | Any of the work | The work's rows are written back | [`RestoreError::NotRestored`] |
/// | The commit: cannot tell | Any of the work, perhaps the restore | Left alone: nothing is written over it | [`RestoreError::CannotTell`] |
/// | A change from outside, before the rows | Perhaps the work with that change | Unchanged | [`RestoreError::ChangedOutside`] |
/// | A change from outside, later | Any of the work, perhaps the restore with that change | Left alone: the work's rows wait | [`RestoreError::ChangedOutside`] |
///
/// A commit that reported a failure but moved `HEAD` has finished, unless its version took in a change
/// from outside. Rows written back are written as autosave writes them, and wait for the next change if
/// that fails too.
fn restore(
    inner: &Inner,
    path: &Path,
    request: RestoreRequest,
    (generation, instance): (u64, u64),
    watch: &Arc<JobWatch>,
    waiting: &mut BTreeMap<PathBuf, Handed>,
    failed: &mut bool,
) -> Result<Restored, RestoreError> {
    if instance != instance_of(inner, path) {
        return Err(RestoreError::Reopened);
    }
    if generation != generation_of(inner, path) {
        return Err(RestoreError::BranchChanged);
    }
    #[cfg(test)]
    if let Some(Fault::Hold(_, step)) = take_fault(inner, |f| matches!(f, Fault::Hold(false, _))) {
        step();
    }
    if lock(&inner.restores_unknown).contains_key(path) {
        return Err(RestoreError::OutcomeUnknown);
    }
    let schema = schema(inner).map_err(|e| RestoreError::Failed(format!("{e:?}")))?;
    write_waiting(inner, waiting);
    *failed = !waiting.is_empty();
    if waiting.contains_key(path) {
        return Err(match unwritten(inner, path) {
            WriteError::ChangedOutside => RestoreError::ChangedOutside { kept_work: false },
            WriteError::Failed(why) => RestoreError::Unwritten(why),
        });
    }
    let (open, at) =
        open_as_asked(inner, path, (generation, instance), (RestoreError::Reopened, RestoreError::BranchChanged, RestoreError::NotOpen))?;
    let project = &open[at];
    let version = project.read_model_at(&schema, &request.commit).map_err(RestoreError::Version)?;
    // Before the comparison, the work's version and the version's rows: one an opening would refuse
    // is never written in (AR-551).
    known_kinds_in(&version)?;
    let current = project.read_work(&schema).map_err(stopped_by)?.rows;
    if !differs(archforge_notations::differences::classified(&archforge_notations::NOTATIONS, &current, &version, &request.repair))? {
        return Ok(Restored::Same { kept_work: false });
    }
    let replaced = replace(inner, project, &schema, &request, &version, watch);
    // While the project is still open: its closing, which forgets this, comes after.
    if matches!(replaced, Err(Stop::CannotTell { .. })) {
        let mut unknown = lock(&inner.restores_unknown);
        if !watch.confirmed.load(Ordering::SeqCst) {
            unknown.insert(path.to_path_buf(), watch.clone());
        }
    }
    drop(open);
    match replaced {
        Ok(done) => Ok(done),
        Err(Stop::Unchanged(error)) => Err(error),
        Err(Stop::WriteBack { why, kept_work }) => {
            waiting.insert(path.to_path_buf(), Handed::Rows(current));
            write_waiting(inner, waiting);
            *failed = !waiting.is_empty();
            Err(RestoreError::NotRestored { why, kept_work, written_back: !waiting.contains_key(path) })
        }
        // They wait, as nothing is written over what came in: the work on screen is written when that goes.
        Err(Stop::ChangedOutside { kept_work }) => {
            waiting.insert(path.to_path_buf(), Handed::Rows(current));
            write_waiting(inner, waiting);
            *failed = !waiting.is_empty();
            Err(RestoreError::ChangedOutside { kept_work })
        }
        Err(Stop::CannotTell { why, kept_work }) => Err(RestoreError::CannotTell { why, kept_work }),
    }
}

/// Why a restore could not look at the work, before it wrote anything.
fn stopped_by(error: archforge_project::Error) -> RestoreError {
    match error {
        archforge_project::Error::ChangedOutside => RestoreError::ChangedOutside { kept_work: false },
        error => RestoreError::Failed(error.to_string()),
    }
}

/// The most bytes of a kind a refused restore names, as an opening's reading of the kinds cuts it.
const RESTORED_KIND_BYTES: usize = 256;

/// Refuses a version's `rows` holding diagrams of kinds no notation knows, naming those kinds as
/// stored, as an opening names them: each cut to [`RESTORED_KIND_BYTES`] at a character boundary,
/// once, and at most [`MOST_UNKNOWN_KINDS`]; and the kinds the notations know. The notations'
/// check gives each such diagram; of those, only the kinds named are copied into the refusal.
fn known_kinds_in(rows: &Rows) -> Result<(), RestoreError> {
    let (tables, _) = archforge_notations::NOTATIONS.storage();
    archforge_notations::NOTATIONS.check_kinds_in_rows(rows, &tables).map_err(|refused| {
        let mut kinds: Vec<String> = Vec::new();
        for kind in refused.diagrams.iter().map(|d| archforge_ui_egui::chat_panel::cut(&d.kind, RESTORED_KIND_BYTES)) {
            if kinds.len() >= MOST_UNKNOWN_KINDS {
                break;
            }
            if !kinds.iter().any(|named| named == kind) {
                kinds.push(kind.to_string());
            }
        }
        RestoreError::UnsupportedKinds { kinds, accepted: refused.accepted }
    })
}

/// Hands a restore to the writer and returns its answer's channel at once, as a [`Job`]'s callback
/// must. The limit's clock starts first, and a thread of its own waits for the writer within it.
fn start_restore(
    inner: Arc<Inner>,
    path: PathBuf,
    request: RestoreRequest,
    (generation, instance): (u64, u64),
    watch: Arc<JobWatch>,
    limit: Duration,
) -> JobAnswer {
    let deadline = Instant::now() + limit;
    let language = archforge_ui_egui::i18n::language();
    let (answer, gives) = channel();
    let (reply, from_writer) = channel();
    let wait = {
        let (inner, watch, answer) = (inner.clone(), watch.clone(), answer.clone());
        move || {
            archforge_ui_egui::i18n::set_language(language);
            let _ = answer.send(forwarded(&from_writer, &watch.claim, deadline, &inner.cancel));
        }
    };
    if let Err(e) = spawn_wait(&inner, wait) {
        let _ = answer.send(Err(JobFailure::Failed(format!("the restore could not start: {e}"))));
        return gives;
    }
    // Should the writer have stopped, the reply's sender goes with the job, and the wait ends.
    let _ = writer(&inner).send(Job::Restore(path, request, generation, instance, watch, reply));
    gives
}

/// Waits for a restore's reply within `deadline` and gives the job's answer.
fn forwarded(
    from_writer: &Receiver<Result<Restored, RestoreError>>,
    claim: &AtomicBool,
    deadline: Instant,
    cancel: &AtomicBool,
) -> Result<(), JobFailure> {
    answered(waited(from_writer, deadline, cancel), claim, job_answer, not_going_ahead)
}

/// Waits for the writer's reply until `deadline` or until Archforge exits; none if neither brought
/// one, or the reply was lost.
fn waited<T>(from_writer: &Receiver<T>, deadline: Instant, cancel: &AtomicBool) -> Option<T> {
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match from_writer.recv_timeout(left.min(RESTORE_WAIT_STEP)) {
            Ok(answer) => return Some(answer),
            Err(RecvTimeoutError::Timeout) if !left.is_zero() && !cancel.load(Ordering::SeqCst) => {}
            Err(_) => return None,
        }
    }
}

/// A job's answer once [`waited`] has ended. With no reply the claim decides, in one step: a job
/// not started never will be, which is a plain failure; one that has started has an outcome nobody
/// can tell yet.
fn answered<T>(reply: Option<T>, claim: &AtomicBool, answer: fn(T) -> Result<(), JobFailure>, not_started: fn() -> String) -> Result<(), JobFailure> {
    match reply {
        Some(reply) => answer(reply),
        None if claim.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_ok() => Err(JobFailure::Failed(not_started())),
        None => Err(JobFailure::Unclear),
    }
}

/// Runs `wait` on a thread of its own that a closing or an exit can wait for.
fn spawn_wait(inner: &Inner, wait: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    let handle = std::thread::Builder::new().name("archforge-job-wait".into()).spawn(wait)?;
    let mut closers = lock(&inner.closers);
    closers.retain(|c| !c.is_finished());
    closers.push(handle);
    Ok(())
}

/// Asks the writer for the first step of a switch and returns its answer's channel at once. An
/// answer that does not come is [`SwitchError::NoAnswer`]: a check that still runs moves nothing.
fn ask_for_check(
    inner: Arc<Inner>,
    path: PathBuf,
    target: SafeBranch,
    asked: (u64, u64),
    shown: Shown,
    limit: Duration,
) -> Receiver<Result<CheckedBranch, SwitchError>> {
    let deadline = Instant::now() + limit;
    let (told, check) = channel();
    let (reply, from_writer) = channel();
    let (waiting, telling) = (inner.clone(), told.clone());
    let wait = move || {
        let _ = telling.send(waited(&from_writer, deadline, &waiting.cancel).unwrap_or(Err(SwitchError::NoAnswer)));
    };
    if let Err(e) = spawn_wait(&inner, wait) {
        let _ = told.send(Err(SwitchError::Failed(format!("the switch could not start: {e}"))));
        return check;
    }
    // Should the writer have stopped, the reply's sender goes with the job, and the wait ends.
    let _ = writer(&inner).send(Job::CheckSwitch(path, target, asked, shown, reply));
    check
}

/// Hands the move of a switch to the writer and returns its answer's channel at once, as a
/// [`ReplacementJob`]'s callback must. The limit's clock starts first.
fn start_move(
    inner: Arc<Inner>,
    path: PathBuf,
    target: SafeBranch,
    asked: (u64, u64),
    (under_way, shown): (Arc<JobWatch>, Shown),
    limit: Duration,
) -> JobAnswer {
    let deadline = Instant::now() + limit;
    let language = archforge_ui_egui::i18n::language();
    let (answer, gives) = channel();
    let (reply, from_writer) = channel();
    let wait = {
        let (inner, under_way, answer) = (inner.clone(), under_way.clone(), answer.clone());
        move || {
            archforge_ui_egui::i18n::set_language(language);
            let reply = waited(&from_writer, deadline, &inner.cancel);
            let outcome = answered(reply, &under_way.claim, switch_answer, || SwitchError::NoAnswer.words());
            // Released before the answer, as the writer does.
            drop(under_way);
            let _ = answer.send(outcome);
        }
    };
    if let Err(e) = spawn_wait(&inner, wait) {
        let _ = answer.send(Err(JobFailure::Failed(SwitchError::Failed(format!("the switch could not start: {e}")).words())));
        return gives;
    }
    let _ = writer(&inner).send(Job::Switch(path, target, asked, under_way, shown, reply));
    gives
}

/// A switch's answer as a [`ReplacementJob`] gives it, in the language of the thread it is made on.
fn switch_answer(answer: Result<Switched, SwitchError>) -> Result<(), JobFailure> {
    answer.map(|_| ()).map_err(|error| {
        log::warn!("a switch stopped: {error}");
        JobFailure::Failed(error.words())
    })
}

/// What the log says of a restore that stopped: the exact reason, which the person's message may
/// put together with others.
fn stop_note(error: &RestoreError) -> String {
    format!("a restore stopped: {error}")
}

/// A restore's answer as a [`Job`] gives it, in the language of the thread it is made on. Only a
/// commit that cannot be told is unclear. Each message is one whole sentence for its translator; a
/// `{why}` in one is the project's own reason, in English, as its errors are wherever they show.
fn job_answer(answer: Result<Restored, RestoreError>) -> Result<(), JobFailure> {
    let error = match answer {
        Ok(Restored::Version { .. }) => return Ok(()),
        Ok(Restored::Same { kept_work }) => return Err(JobFailure::Same { work_saved: kept_work }),
        Err(error) => error,
    };
    log::warn!("{}", stop_note(&error));
    let not_restored = |why: &str| fmt(&tr("The version could not be restored: {why}"), &[("why", why)]);
    Err(match error {
        RestoreError::CannotTell { .. } => JobFailure::Unclear,
        RestoreError::BranchChanged | RestoreError::Reopened | RestoreError::NotOpen => JobFailure::Failed(not_going_ahead()),
        RestoreError::Unwritten(_) | RestoreError::WorkNotKept(_) => {
            JobFailure::Failed(tr("Your unsaved work could not be kept, so nothing was restored."))
        }
        RestoreError::WorkUnknown(_) => {
            JobFailure::Failed(tr("Archforge could not tell whether your unsaved work was kept as a version, so nothing was restored."))
        }
        RestoreError::OutcomeUnknown => JobFailure::Failed(earlier_unknown()),
        RestoreError::ChangedOutside { kept_work: false } => JobFailure::Failed(WriteError::ChangedOutside.words()),
        // What to do now stands in the status bar; that the work is safe stands only here.
        RestoreError::ChangedOutside { kept_work: true } => {
            let why = archforge_project::Error::ChangedOutside.to_string();
            JobFailure::WorkSaved(fmt(&not_restored_template(true, true), &[("why", &why)]))
        }
        RestoreError::Version(e) => JobFailure::Failed(not_restored(&e.to_string())),
        RestoreError::Failed(why) => JobFailure::Failed(not_restored(&why)),
        RestoreError::UnsupportedKinds { kinds, .. } => JobFailure::Failed(unsupported_kinds_words(&kinds)),
        RestoreError::NotRestored { why, kept_work, written_back } => {
            let text = fmt(&not_restored_template(kept_work, written_back), &[("why", &why)]);
            if kept_work { JobFailure::WorkSaved(text) } else { JobFailure::Failed(text) }
        }
    })
}

/// The sentence for a restore that wrote its rows and could not finish, by what became of the work.
fn not_restored_template(kept_work: bool, written_back: bool) -> String {
    match (kept_work, written_back) {
        (false, true) => tr("The version could not be restored: {why}"),
        (false, false) => tr("The version could not be restored: {why}. Your work will be written with your next change."),
        (true, true) => tr("The version could not be restored: {why}. Your unsaved work was kept as a version."),
        (true, false) => kept_and_waiting(),
    }
}

/// The sentence for a restore whose work was kept and whose rows wait for the next change.
fn kept_and_waiting() -> String {
    tr("The version could not be restored: {why}. Your unsaved work was kept as a version, and it will be written with your next change.")
}

/// The message of a restore refused as an earlier one's outcome could not be told.
fn earlier_unknown() -> String {
    tr("Archforge could not tell whether an earlier restore finished. Close the project and open it again before restoring.")
}

/// The message of a restore that could not go ahead, whichever way the project had changed.
fn not_going_ahead() -> String {
    tr("The restore could not go ahead because the project changed or was busy, so nothing was restored.")
}

/// The message of the version a restore makes of the version saved at `saved_at`.
fn restored_message(saved_at: &str) -> String {
    format!("Restored the version of {saved_at}")
}

/// The message of the version unsaved work is kept as before a restore asked for at `before_at`.
fn before_message(before_at: &str) -> String {
    format!("Before restoring {before_at}")
}

/// How a restore's writing stopped, and what is left to do about it.
enum Stop {
    /// The model did not change.
    Unchanged(RestoreError),
    /// The version's rows may be in the working set and are not committed: the work's go back.
    WriteBack { why: String, kept_work: bool },
    /// Something else changed the project once this had begun to write. The work's rows go back when that
    /// goes.
    ChangedOutside { kept_work: bool },
    /// The commit's outcome cannot be told.
    CannotTell { why: String, kept_work: bool },
}

/// Keeps the unsaved work as a version, writes the version's rows and commits them.
fn replace(
    inner: &Inner,
    project: &Project,
    schema: &ModelSchema,
    request: &RestoreRequest,
    version: &Rows,
    watch: &JobWatch,
) -> Result<Restored, Stop> {
    use archforge_project::AfterFailure::{CannotTell, NoVersion, Version};
    use archforge_project::Error::ChangedOutside;
    let author = author_of(&request.by);
    let kept_work = match save_step(inner, project, &before_message(&request.before_at), &author) {
        Ok(saved) => matches!(saved, archforge_project::Saved::Version { .. }),
        // Even when there is a version: it holds more than the work.
        Err(f) if matches!(f.error, ChangedOutside) => return Err(Stop::Unchanged(RestoreError::ChangedOutside { kept_work: false })),
        Err(f) => match f.version {
            Version(_) => true,
            NoVersion => return Err(Stop::Unchanged(RestoreError::WorkNotKept(f.error.to_string()))),
            CannotTell => return Err(Stop::Unchanged(RestoreError::WorkUnknown(f.error.to_string()))),
        },
    };
    match write_step(inner, project, schema, version) {
        Ok(()) => {}
        Err(ChangedOutside) => return Err(Stop::ChangedOutside { kept_work }),
        Err(e) => return Err(Stop::WriteBack { why: e.to_string(), kept_work }),
    }
    *lock(&watch.before_commit) =
        project.versions(None, 1).ok().and_then(|page| page.versions.first().map(|v| (v.hash.clone(), project.current_branch())));
    match save_step(inner, project, &restored_message(&request.saved_at), &author) {
        Ok(saved) => Ok(restored(saved, kept_work)),
        Err(f) if matches!(f.error, ChangedOutside) => Err(Stop::ChangedOutside { kept_work }),
        Err(f) => match f.version {
            Version(_) => Ok(Restored::Version { kept_work }),
            NoVersion => Err(Stop::WriteBack { why: f.error.to_string(), kept_work }),
            CannotTell => Err(Stop::CannotTell { why: f.error.to_string(), kept_work }),
        },
    }
}

/// A save of a restore, and what a test made of it.
fn save_step(inner: &Inner, project: &Project, message: &str, author: &Author) -> Result<archforge_project::Saved, archforge_project::SaveFailure> {
    #[cfg(test)]
    if let Some(Fault::Commit(_, told, lands)) = take_fault(inner, |f| matches!(f, Fault::Commit(start, ..) if message.starts_with(start))) {
        let hash = if lands {
            project.save_version(message, author).map_err(|f| format!("{f:?}")).unwrap();
            "landed"
        } else {
            ""
        };
        if let Some(Fault::Hold(_, step)) = take_fault(inner, |f| matches!(f, Fault::Hold(true, _))) {
            step();
        }
        let version = told.after(hash);
        return Err(archforge_project::SaveFailure { error: refused_by_test(project), version });
    }
    let _ = inner;
    project.save_version(message, author)
}

/// A write of a restore's rows, and what a test made of it.
fn write_step(inner: &Inner, project: &Project, schema: &ModelSchema, rows: &Rows) -> Result<(), archforge_project::Error> {
    #[cfg(test)]
    if let Some(Fault::Write { lands }) = take_fault(inner, |f| matches!(f, Fault::Write { .. })) {
        if lands {
            project.write_model(schema, rows)?;
        }
        return Err(refused_by_test(project));
    }
    let _ = inner;
    project.write_model(schema, rows)
}

/// What goes wrong in a restore, for a test.
#[cfg(test)]
enum Fault {
    /// The commit whose message starts so reports a failure, having landed or not.
    Commit(&'static str, Told, bool),
    /// Writing the version's rows fails, having landed or not.
    Write { lands: bool },
    /// The next writing of what waits fails.
    WriteBack,
    /// Runs when the restore has started, or, when true, after a commit with a fault has landed.
    Hold(bool, Box<dyn FnOnce() + Send>),
    /// Runs at this point of a read-back.
    Reading(ReadingAt, Box<dyn FnOnce() + Send>),
    /// Runs just before a job picks its project, after any checks it made before writing.
    AtSelection(Box<dyn FnOnce() + Send>),
}

/// What a failed commit is judged to have left, for a test.
#[cfg(test)]
#[derive(Clone, Copy)]
enum Told {
    NoVersion,
    Landed,
    CannotTell,
}

#[cfg(test)]
impl Told {
    /// As the judgment of a commit whose new head is `hash`.
    fn after(self, hash: &str) -> archforge_project::AfterFailure {
        match self {
            Told::NoVersion => archforge_project::AfterFailure::NoVersion,
            Told::Landed => archforge_project::AfterFailure::Version(hash.to_string()),
            Told::CannotTell => archforge_project::AfterFailure::CannotTell,
        }
    }
}

/// The points of a read-back a test can hold it at.
#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Debug)]
enum ReadingAt {
    Start,
    Baseline,
    Page,
}

/// Runs the step a test has put at this point of a read-back.
#[cfg(test)]
fn hold_reading(inner: &Inner, here: ReadingAt) {
    if let Some(Fault::Reading(_, step)) = take_fault(inner, |f| matches!(f, Fault::Reading(at, _) if *at == here)) {
        step();
    }
}

/// Takes the first fault `wanted` accepts, using it up.
#[cfg(test)]
fn take_fault(inner: &Inner, wanted: impl Fn(&Fault) -> bool) -> Option<Fault> {
    let mut faults = lock(&inner.restore_faults);
    let at = faults.iter().position(wanted)?;
    Some(faults.remove(at))
}

/// The error a test's fault gives.
#[cfg(test)]
fn refused_by_test(project: &Project) -> archforge_project::Error {
    archforge_project::Error::Damaged { path: project.path().to_path_buf(), why: "a test refused".into() }
}

/// What a restore's commit says: no version when nothing differed after all, which a comparison
/// too large to finish leaves to it.
fn restored(saved: archforge_project::Saved, kept_work: bool) -> Restored {
    match saved {
        archforge_project::Saved::Version { .. } => Restored::Version { kept_work },
        archforge_project::Saved::NothingNew => Restored::Same { kept_work },
    }
}

/// Makes the branch `name` of the project at `path`, on the writer, unless it has closed or a
/// switch has moved it since this was asked for. From a version, what waits is left waiting, as it
/// does not reach a version; from current work it is written first, and rows that cannot be written
/// refuse it. Beside a change from outside they do not: the new branch gets them, and they go on
/// waiting. When none wait it gets the saved model that came along, which is never among what waits.
fn create_branch(
    inner: &Inner,
    path: &Path,
    name: &SafeBranch,
    from: BranchFrom,
    generation: u64,
    instance: u64,
    waiting: &mut BTreeMap<PathBuf, Handed>,
    failed: &mut bool,
) -> Result<BranchCreated, CreateBranchError> {
    if instance != instance_of(inner, path) {
        return Err(CreateBranchError::Reopened);
    }
    if generation != generation_of(inner, path) {
        return Err(CreateBranchError::BranchChanged);
    }
    let schema = schema(inner).map_err(|e| CreateBranchError::Failed(format!("{e:?}")))?;
    if matches!(from, BranchFrom::Work(_)) {
        write_waiting(inner, waiting);
        *failed = !waiting.is_empty();
        // Work that waits as something else changed the project goes to the new branch.
        let why = Some(unwritten(inner, path)).filter(|why| waiting.contains_key(path) && *why != WriteError::ChangedOutside);
        if let Some(why) = why {
            return Err(CreateBranchError::Unwritten(why.to_string()));
        }
    }
    // Checked again now that nothing can move: writing what waits may have taken a while.
    let (open, at) = open_as_asked(
        inner,
        path,
        (generation, instance),
        (CreateBranchError::Reopened, CreateBranchError::BranchChanged, CreateBranchError::NotOpen),
    )?;
    let project = &open[at];
    let saved = match from {
        BranchFrom::Version(start) => return project.create_branch(name, &start, &schema).map_err(CreateBranchError::Creation),
        BranchFrom::Work(saved) => saved,
    };
    let work = match waiting.get(path) {
        Some(Handed::Rows(rows)) => Some(rows),
        Some(Handed::Model(..)) | None => None,
    };
    // They go on waiting until the project is on that branch: it may not get there, and then they are
    // written here once what came in from outside is taken back.
    let mut made = project.create_branch_from_work(name, work, &schema);
    if made == Err(BranchCreationError::ChangedOutside) {
        looked::<()>(inner, path, Err(&archforge_project::Error::ChangedOutside));
        // What the project holds is not what is on screen, and nothing waits: the saved model is, and it
        // goes nowhere but to the new branch.
        if let (None, Some((model, notations))) = (work, saved) {
            let (tables, junctions) = notations.storage();
            let rows =
                model.rows(&tables, &junctions).map_err(|e| CreateBranchError::Failed(format!("the model could not be turned into rows: {e}")))?;
            made = project.create_branch_from_work(name, Some(&rows), &schema);
        }
    }
    made.map_err(CreateBranchError::Creation)
}

/// The open project at `path`, as the guard on the open projects and its place there, if it is
/// still what a job was asked for under: `asked` is the generation and the open instance then, and
/// `refusals` what to answer for a different instance, a different generation and no project.
///
/// All of it under the one lock, so that what passes is what the job gets. A closing removes the
/// project and only later moves the instance, but nothing can reopen it until that closing is
/// over, as both hold the job lock: so a project found here under the old instance is the old one,
/// and one removed but not yet counted is simply not found. Nothing takes these in the other order.
fn open_as_asked<'a, E>(
    inner: &'a Inner,
    path: &Path,
    (generation, instance): (u64, u64),
    (reopened, changed, not_open): (E, E, E),
) -> Result<(MutexGuard<'a, Vec<Project>>, usize), E> {
    #[cfg(test)]
    if let Some(Fault::AtSelection(step)) = take_fault(inner, |f| matches!(f, Fault::AtSelection(_))) {
        step();
    }
    let open = lock(&inner.open);
    if instance != instance_of(inner, path) {
        return Err(reopened);
    }
    if generation != generation_of(inner, path) {
        return Err(changed);
    }
    let at = open.iter().position(|p| p.path() == path).ok_or(not_open)?;
    Ok((open, at))
}

/// Deletes a branch of the project at `path`, on the writer, unless it has closed or a switch has
/// moved it since this was asked for.
fn delete_branch(inner: &Inner, path: &Path, branch: &SafeBranch, generation: u64, instance: u64) -> Result<Vec<Uuid>, DeleteJobError> {
    let (open, at) =
        open_as_asked(inner, path, (generation, instance), (DeleteJobError::Reopened, DeleteJobError::BranchChanged, DeleteJobError::NotOpen))?;
    open[at].delete_branch(branch).map_err(DeleteJobError::Delete)
}

/// Renames a branch of the project at `path`, on the writer, unless it has closed or a switch has
/// moved it since this was asked for. What waits follows, as writes go to the current branch.
fn rename_branch(inner: &Inner, path: &Path, from: &SafeBranch, to: &SafeBranch, generation: u64, instance: u64) -> Result<(), RenameJobError> {
    let (open, at) =
        open_as_asked(inner, path, (generation, instance), (RenameJobError::Reopened, RenameJobError::BranchChanged, RenameJobError::NotOpen))?;
    open[at].rename_branch(from, to).map_err(RenameJobError::Rename)
}

/// The writer's reason for deleting no branch, as the window takes it. None holds conversations.
fn not_deleted(error: DeleteJobError) -> BranchNotDeleted {
    match error {
        DeleteJobError::BranchChanged | DeleteJobError::Reopened | DeleteJobError::NotOpen => BranchNotDeleted::Moved,
        DeleteJobError::Delete(DeleteBranchError::CannotTell(why)) => BranchNotDeleted::Unclear(why),
        DeleteJobError::Delete(DeleteBranchError::InUse) => BranchNotDeleted::InUse,
        other => BranchNotDeleted::Failed(other.to_string()),
    }
}

/// Waits for the writer's answer `job` to a delete on what `spawn` starts, as only the writer can
/// answer it, and gives it as the window takes it. A wait that can't start leaves the delete on the
/// writer, where it may still run, and a writer that stops without answering may have deleted the
/// branch already: in either case whether the branch went can't be told.
fn deleted_answer(
    job: Receiver<Result<Vec<Uuid>, DeleteJobError>>,
    spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> std::io::Result<()>,
) -> Receiver<Result<Vec<Uuid>, BranchNotDeleted>> {
    let (tx, rx) = channel();
    let reply = tx.clone();
    let wait = move || {
        let answer = match job.recv() {
            Ok(answer) => answer.map_err(not_deleted),
            Err(e) => Err(BranchNotDeleted::Unclear(format!("the writer stopped without answering: {e}"))),
        };
        let _ = reply.send(answer);
    };
    if let Err(e) = spawn(Box::new(wait)) {
        let _ = tx.send(Err(BranchNotDeleted::Unclear(format!("no thread could wait for the answer: {e}"))));
    }
    rx
}

/// Waits on a thread of its own for the writer's answer `job`, as only the writer can answer it,
/// and gives it as the window takes it: `kept` takes what a success holds, `refused` a refusal. A
/// writer that stopped without answering may have done the job, so that can't be told.
fn branch_answer<T: Send + 'static, E: Send + 'static>(
    job: Receiver<Result<T, E>>,
    kept: fn(T),
    refused: fn(E) -> BranchRefused,
) -> Receiver<Result<(), BranchRefused>> {
    let (tx, rx) = channel();
    let reply = tx.clone();
    let wait = move || {
        let answer = job.recv().map_err(|e| BranchRefused::Unclear(format!("the writer stopped: {e}")));
        let _ = reply.send(answer.and_then(|a| a.map(kept).map_err(refused)));
    };
    if let Err(e) = std::thread::Builder::new().name("archforge-branch-answer".into()).spawn(wait) {
        // The job is on the writer already, so it may still run.
        let _ = tx.send(Err(BranchRefused::Unclear(format!("no thread could wait for the answer: {e}"))));
    }
    rx
}

/// An answer, already given, that nothing was tried, for `why`.
fn refused_at_once(why: String) -> Receiver<Result<(), BranchRefused>> {
    let (tx, rx) = channel();
    let _ = tx.send(Err(BranchRefused::Failed(why)));
    rx
}

/// A branch made, as the window takes it; one whose record stays is said in the log.
fn branch_made(created: BranchCreated) {
    if let BranchCreated::RecordStays { why } = created {
        log::warn!("a new branch was made, but its creation record stays until the next one is made or the project is opened: {why}");
    }
}

/// The writer's reason for making no branch, as the window takes it.
fn not_made(error: CreateBranchError) -> BranchRefused {
    match error {
        CreateBranchError::Creation(BranchCreationError::NameTaken) => BranchRefused::Taken,
        CreateBranchError::Creation(BranchCreationError::RecordRemains) => BranchRefused::NotCleanedUp,
        // That cleaning up failed as well is in the log: it is tried again before the next branch.
        CreateBranchError::Creation(BranchCreationError::Failed { why, .. } | BranchCreationError::NotCleanedUp { why, .. }) => {
            BranchRefused::Failed(why)
        }
        // Trying again then hands the work over again, for a branch of its own.
        CreateBranchError::Creation(BranchCreationError::ChangedOutside)
        | CreateBranchError::BranchChanged
        | CreateBranchError::Reopened
        | CreateBranchError::NotOpen => BranchRefused::Moved,
        other => BranchRefused::Failed(other.to_string()),
    }
}

/// The writer's reason for renaming no branch, as the window takes it.
fn not_renamed(error: RenameJobError) -> BranchRefused {
    match error {
        RenameJobError::Rename(RenameBranchError::NameTaken) => BranchRefused::Taken,
        RenameJobError::Rename(RenameBranchError::RecordRemains) => BranchRefused::NotCleanedUp,
        RenameJobError::Rename(RenameBranchError::InUse) => BranchRefused::InUse,
        RenameJobError::Rename(RenameBranchError::CannotTell(why)) => BranchRefused::Unclear(why),
        RenameJobError::BranchChanged | RenameJobError::Reopened | RenameJobError::NotOpen => BranchRefused::Moved,
        other => BranchRefused::Failed(other.to_string()),
    }
}

/// Commits what of the conversations waits.
fn keep_conversations(inner: &Inner, project: &Project) -> Result<bool, archforge_project::Error> {
    #[cfg(test)]
    if inner.fail_chats.load(Ordering::SeqCst) {
        return Err(archforge_project::Error::Damaged { path: project.path().to_path_buf(), why: "a test refused".into() });
    }
    let _ = inner;
    project.commit_chats()
}

/// Hands a save to the writer; a writer that has stopped is the save's answer.
fn send_save(
    inner: &Arc<Inner>,
    project: &Path,
    by: SavedBy,
    generation: u64,
    described: Option<Described>,
    reply: Sender<Result<Saved, SaveError>>,
) {
    if let Err(e) = writer(inner).send(Job::Save(Some((project.to_path_buf(), by, generation)), described, reply.clone())) {
        let _ = reply.send(Err(SaveError::Failed(format!("the writer stopped: {e}"))));
    }
}

/// Why a description of the wrong shape is refused, in the language shown.
fn refusal(problem: DescriptionProblem) -> String {
    match problem {
        DescriptionProblem::Empty => tr("A description can't be empty."),
        DescriptionProblem::NotOneLine => tr("A description has to fit on one line."),
        DescriptionProblem::TooLong { chars } => fmt(
            &tr("A description is at most {max} characters; this one has {n}."),
            &[("max", &DESCRIPTION_CHARS.to_string()), ("n", &chars.to_string())],
        ),
    }
}

/// A save under `text`, once the text holds no kept API key: reading a key may wait for the system
/// to ask the person, so that runs on the agents host's thread and the writer is never held up.
/// Text that cannot be checked is not saved: it would stay in the project's history. Both refusals
/// are put in words here, since `tr` reads the language of the thread that calls it.
fn save_described(inner: &Arc<Inner>, project: &Path, by: SavedBy, generation: u64, text: String, reply: Sender<Result<Saved, SaveError>>) {
    let handed = lock(&inner.handed).get(project).map_or(0, |handed| handed.given);
    let held = tr("This description holds one of your saved API keys, so nothing was saved.");
    let unchecked = tr("This description could not be checked against your saved API keys, so nothing was saved.");
    let Some(agents) = inner.keys.get() else {
        log::warn!("a description was refused: nothing checks it against the kept API keys");
        let _ = reply.send(Err(SaveError::Failed(unchecked)));
        return;
    };
    let checked = agents.check_keys(text.clone());
    let (inner, path, answer, words) = (inner.clone(), project.to_path_buf(), reply.clone(), unchecked.clone());
    let started = std::thread::Builder::new().name("archforge-save-keys".into()).spawn(move || {
        match checked.recv().unwrap_or_else(|_| Err("the agents host stopped".into())) {
            Ok(None) => send_save(&inner, &path, by, generation, Some(Described { text, handed }), answer),
            Ok(Some(_)) => {
                let _ = answer.send(Err(SaveError::Failed(held)));
            }
            Err(why) => {
                log::warn!("a description could not be checked against the kept API keys: {why}");
                let _ = answer.send(Err(SaveError::Failed(words)));
            }
        }
    });
    if let Err(e) = started {
        log::warn!("a description could not be checked: {e}");
        let _ = reply.send(Err(SaveError::Failed(unchecked)));
    }
}

/// Save: a commit of everything written to the project at `target`, under `description` or else
/// the automatic description, the time it was made, recorded as `by`; it says what that did to
/// the history.
fn commit(inner: &Inner, target: &Path, description: Option<String>, by: &SavedBy) -> Result<Saved, SaveError> {
    let author = author_of(by);
    let message = description.unwrap_or_else(|| format!("Saved {}", now()));
    let saved = lock(&inner.open).iter().find(|p| p.path() == target).map(|project| project.save_version(&message, &author));
    let Some(saved) = saved else { return Err(SaveError::Failed(format!("{} is no longer open", target.display()))) };
    looked(inner, target, saved.as_ref().map_err(|failure| &failure.error));
    match saved {
        Ok(archforge_project::Saved::Version { hash }) => Ok(Saved::Version { hash: Some(hash) }),
        Ok(archforge_project::Saved::NothingNew) => Ok(Saved::NothingNew),
        Err(failure) => Err(commit_error(failure)),
    }
}

/// Takes `path`'s reader away and waits, within `budget`, for the reads already under way, so its
/// server is not stopped under them. New reads are let in only through the map, so once the reader
/// has left it the count of reads under way can only fall. A read that outlasts the
/// budget fails when the server stops: a closing is never held up for longer.
fn settle_reads(inner: &Inner, path: &Path, budget: Duration) {
    let Some(open) = lock(&inner.readers).remove(path) else { return };
    let running = || open.under_way.load(Ordering::SeqCst) > 0;
    let started = Instant::now();
    while running() && started.elapsed() < budget {
        std::thread::sleep(Duration::from_millis(20));
    }
    if running() {
        log::warn!("a read of the versions of {} outlasted the closing", path.display());
    }
}

/// A version's read refused, by whether asking again can help. Damage counts as a failure that may
/// pass, as a connection lost while listing a version's tables reads as damage too.
fn version_read_error(e: archforge_project::Error) -> VersionReadError {
    log::warn!("a version could not be read: {e}");
    match e {
        archforge_project::Error::NotAVersion { .. } => VersionReadError::Unavailable,
        archforge_project::Error::VersionShape { .. } => VersionReadError::Shape,
        archforge_project::Error::ModelTooLarge { .. } => VersionReadError::TooLarge,
        other => VersionReadError::Failed(other.to_string()),
    }
}

/// The branches `reader` lists, at most `max`, each with when its latest version was saved, and
/// whether more exist. A name that can't be used has no versions to read.
fn branch_entries(reader: &VersionReader, max: usize) -> Result<(Vec<BranchEntry>, bool), String> {
    let found = reader.branches(max).map_err(|e| e.to_string())?;
    let entry = |b: archforge_project::ListedBranch| {
        let latest = match &b.usable {
            Ok(branch) => reader.versions_on(branch, None, 1).map_err(|e| e.to_string())?.versions.into_iter().next(),
            Err(_) => None,
        };
        let (latest, latest_version) = latest.map_or((None, None), |v| (Some(v.date), Some(v.hash)));
        // Changes that can't be looked at may be the model's.
        let (shown, unsaved) = (b.usable.as_ref().map_or_else(|_| b.name.clone(), SafeBranch::shown), b.unsaved.unwrap_or(true));
        Ok(BranchEntry { name: b.name, shown, current: b.current, unsaved, latest, latest_version })
    };
    Ok((found.listed.into_iter().map(entry).collect::<Result<_, String>>()?, found.cut))
}

/// A page of versions in the shell's terms.
fn page_of(page: archforge_project::Versions) -> VersionsPage {
    let versions = page.versions.into_iter().map(|v| VersionEntry {
        hash: v.hash,
        description: v.description,
        author: v.author,
        by_agent: v.by_agent,
        date: v.date,
        previous: v.previous,
        shared: v.shared,
    });
    VersionsPage { versions: versions.collect(), more: page.more }
}

/// A commit's failure in the shell's terms, keeping what is known about a version.
fn commit_error(failure: archforge_project::SaveFailure) -> SaveError {
    if matches!(failure.error, archforge_project::Error::ChangedOutside) {
        return SaveError::ChangedOutside;
    }
    let version = match failure.version {
        archforge_project::AfterFailure::NoVersion => VersionAfter::None,
        archforge_project::AfterFailure::Version(hash) => VersionAfter::Made(hash),
        archforge_project::AfterFailure::CannotTell => VersionAfter::Unknown,
    };
    SaveError::Commit { why: failure.error.to_string(), version }
}

/// Who a version is recorded as saved by.
fn author_of(by: &SavedBy) -> Author {
    match by {
        SavedBy::Person(name) => Author::person(name),
        SavedBy::Agent(label) => Author::agent(label.as_deref()),
    }
}

/// The time now, as the project stores times.
fn now() -> String {
    archforge_project::timestamp(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0))
}

/// The open instance of the project at `path` now: it moves each time the project closes.
fn instance_of(inner: &Inner, path: &Path) -> u64 {
    lock(&inner.instances).get(path).copied().unwrap_or(0)
}

/// The switch generation of the project at `path` now.
fn generation_of(inner: &Inner, path: &Path) -> u64 {
    lock(&inner.generations).get(path).copied().unwrap_or(0)
}

/// Runs `job` against the open project at `path` on the writer thread, after every job sent before
/// it, and answers with what it gives; a project no longer open is an error.
fn on_writer<T: Send + 'static>(
    inner: &Arc<Inner>,
    path: &Path,
    job: impl FnOnce(&Project) -> Result<T, String> + Send + 'static,
) -> Receiver<Result<T, String>> {
    let (tx, rx) = channel();
    let reply = tx.clone();
    let shown = path.display().to_string();
    let generation = generation_of(inner, path);
    let moved = tr("the branch changed while it was on its way");
    let run: ChatJob = Box::new(move |project| {
        let _ = reply.send(match project {
            Ok(project) => job(project),
            Err(NoProject::NotOpen) => Err(format!("{shown} is no longer open")),
            Err(NoProject::OtherBranch) => Err(moved),
        });
    });
    if let Err(e) = writer(inner).send(Job::Chat(path.to_path_buf(), generation, run)) {
        let _ = tx.send(Err(format!("the writer stopped: {e}")));
    }
    rx
}

/// Before a project closes: commits what of its conversations waits, on the writer. A failure only
/// goes to the log: the rows stay in the project's working set, and the next opening commits them.
fn keep_chats(inner: &Arc<Inner>, path: &Path) {
    let answer = on_writer(inner, path, |p| p.commit_chats().map_err(|e| e.to_string())).recv_timeout(FLUSH_BUDGET);
    match answer {
        Ok(Ok(_)) => {}
        Ok(Err(e)) => log::warn!("the conversations of {} wait for the next opening: {e}", path.display()),
        Err(_) => log::warn!("the conversations of {} were not committed in time; they wait for the next opening", path.display()),
    }
}

/// Waits until the writer has written what waits for `project`, within the flush budget; fails when
/// it could not, or did not answer in time. Nothing waits when no writer runs.
fn flush_one(inner: &Inner, project: &Path) -> Result<(), String> {
    let Some(tx) = lock(&inner.writer).clone() else { return Ok(()) };
    let (reply, answer) = channel();
    let unwritten = |why: String| format!("its last changes could not be written ({why})");
    if tx.send(Job::Flush(project.to_path_buf(), reply)).is_err() {
        return Err(unwritten("the writer stopped".into()));
    }
    match answer.recv_timeout(FLUSH_BUDGET) {
        Ok(Ok(())) => Ok(()),
        Ok(Err(e)) => Err(unwritten(e)),
        Err(_) => Err(unwritten(format!("writing took longer than {} seconds", FLUSH_BUDGET.as_secs()))),
    }
}

/// Waits until the writer has written what it holds, without a commit, within the flush budget;
/// fails when it could not, or did not answer in time. Nothing waits when no writer runs.
fn flush(inner: &Inner) -> Result<(), CreateError> {
    let Some(tx) = lock(&inner.writer).clone() else { return Ok(()) };
    let (reply, answer) = channel();
    let unwritten = |why: String| CreateError::Failed { detail: format!("the last changes could not be written ({why})") };
    if tx.send(Job::Save(None, None, reply)).is_err() {
        return Err(unwritten("the writer stopped".into()));
    }
    match answer.recv_timeout(FLUSH_BUDGET) {
        Ok(Ok(_)) => Ok(()),
        Ok(Err(e)) => Err(unwritten(e.to_string())),
        Err(_) => Err(unwritten(format!("writing took longer than {} seconds", FLUSH_BUDGET.as_secs()))),
    }
}

/// Dolt, found once: its home is prepared in the settings folder, its binary checked.
fn dolt(inner: &Inner) -> Result<Dolt, CreateError> {
    let mut found = lock(&inner.dolt);
    if let Some(d) = found.as_ref() {
        return Ok(d.clone());
    }
    let missing = |e: archforge_dolt::Error| CreateError::DoltMissing { detail: e.to_string() };
    let home = Home::prepare(&inner.settings.join("dolt")).map_err(missing)?;
    let dolt = Dolt::find(&home).map_err(missing)?;
    log::info!("dolt {} at {}", dolt.version(), dolt.path().display());
    *found = Some(dolt.clone());
    Ok(dolt)
}

/// A project error as the kind the dialog explains, with the technical text as its detail.
fn kind(e: archforge_project::Error) -> CreateError {
    use archforge_dolt::Error as D;
    use archforge_project::Error as P;
    let detail = e.to_string();
    match e {
        P::BadName { .. } => CreateError::BadName,
        P::NameTaken { .. } => CreateError::NameTaken,
        P::Unfinished { .. } => CreateError::Unfinished,
        // A file-system failure in a creation comes from the folder steps (looking at the target,
        // making it, writing its marker).
        P::FolderUnusable { .. } | P::Io { .. } => CreateError::FolderUnusable { detail },
        P::Server(
            D::BinaryMissing { .. } | D::BinaryNotAbsolute { .. } | D::VersionRefused { .. } | D::VersionUnreadable { .. } | D::HomeUnsafe { .. },
        ) => CreateError::DoltMissing { detail },
        _ => CreateError::Failed { detail },
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;
    use crate::test_host::Sandbox;

    fn wait(rx: &Receiver<Result<Opened, CreateError>>) -> Result<Opened, CreateError> {
        rx.recv_timeout(Duration::from_secs(60)).expect("the host answers")
    }

    fn open_paths(host: &Projects) -> Vec<PathBuf> {
        lock(&host.inner.open).iter().map(|p| p.path().to_path_buf()).collect()
    }

    fn gone(pid: u32) -> bool {
        !std::process::Command::new("/bin/kill")
            .args(["-0", &pid.to_string()])
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Removes a test's folder once the servers that wrote in it have stopped. A file can still
    /// appear in it just after: the removal is tried again for a few seconds, and
    /// what stayed is named when it never empties.
    fn remove_settled(base: &Path) {
        let started = Instant::now();
        loop {
            match std::fs::remove_dir_all(base) {
                Ok(()) => return,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                Err(e) if started.elapsed() < Duration::from_secs(5) => {
                    eprintln!("removing {} again after: {e}; left: {:?}", base.display(), left_in(base));
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => panic!("{} would not empty: {e}; left: {:?}", base.display(), left_in(base)),
            }
        }
    }

    /// The files under `dir`, at most twenty.
    fn left_in(dir: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            for entry in std::fs::read_dir(&d).into_iter().flatten().map(Result::unwrap) {
                let p = entry.path();
                if p.is_dir() {
                    todo.push(p);
                } else if out.len() < 20 {
                    out.push(p);
                }
            }
        }
        out
    }

    /// Closes `path` and waits for the answer.
    fn close(host: &Projects, path: &Path) -> Result<(), String> {
        host.close(path).recv_timeout(Duration::from_secs(60)).expect("the closing answers")
    }

    /// The marker that makes this test binary act as an Archforge that is killed with a project
    /// open, and the folder it works in.
    const ORPHAN_OWNER: &str = "ARCHFORGE_TEST_ORPHAN_OWNER";

    /// Run only by the test below, as a process of its own: opens a project, saves a model, writes
    /// another without saving, says so with its server's id, and waits to be killed.
    #[test]
    #[ignore = "run by the orphan test as a separate process"]
    fn orphan_owner() {
        let Some(base) = std::env::var_os(ORPHAN_OWNER).map(PathBuf::from) else { return };
        let host = Projects::new(&base.join("settings"), "Archforge test".into());
        let path = wait(&host.create(&base.join("p"), "Shop")).unwrap().path;
        host.write(&path, model("shop"));
        assert_eq!(saved(&host, &path), Ok(true));
        host.write(&path, model("crm"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        println!("READY {}", lock(&host.inner.open)[0].server().pid());
        std::thread::sleep(Duration::from_secs(120));
    }

    /// Kills a server a failing test left behind, so no run leaves an orphan.
    struct KillOnDrop(u32);

    impl Drop for KillOnDrop {
        /// Kills the server unless it is gone.
        fn drop(&mut self) {
            if !gone(self.0) {
                let _ = std::process::Command::new("/bin/kill").args(["-KILL", &self.0.to_string()]).status();
            }
        }
    }

    /// An Archforge killed with a project open and with the server's watchdog leaves the server
    /// running; the next start stops it, and the project opens with what was saved and written
    /// (AR-422).
    #[test]
    fn a_server_a_killed_archforge_left_running_is_stopped_at_the_next_start_and_its_project_opens_whole() {
        use std::io::BufRead;
        let sandbox = Sandbox::named("orphan", None);
        let mut owner = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "projects::tests::orphan_owner", "--ignored", "--nocapture", "--test-threads=1"])
            .env(ORPHAN_OWNER, &sandbox.base)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let stdout = owner.stdout.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some((_, pid)) = line.split_once("READY ") {
                    let _ = tx.send(pid.trim().parse::<u32>().unwrap_or(0));
                }
            }
        });
        let ready = rx.recv_timeout(Duration::from_secs(120));
        // The watchdog goes first, as when a whole process group is killed: it would stop the server.
        let untied = ready.as_ref().is_ok_and(|server| {
            let watchdog = format!("archforge-server-watchdog {server}$");
            std::process::Command::new("/usr/bin/pkill").args(["-KILL", "-f", &watchdog]).status().unwrap().success()
        });
        // SIGKILL: no exit path of the owner runs.
        owner.kill().unwrap();
        owner.wait().unwrap();
        let orphan = ready.expect("the owner opened its project");
        let _guard = KillOnDrop(orphan);
        assert!(untied, "the server had a watchdog");
        assert!(!gone(orphan), "the server outlives the killed Archforge");
        sandbox.host.stop_orphans().unwrap().join().unwrap();
        // Stopped means a zombie at least, which its new parent reaps a moment later.
        let started = Instant::now();
        while !gone(orphan) && started.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(gone(orphan), "the next start stopped it");
        let path = sandbox.base.canonicalize().unwrap().join("p/Shop.archforge");
        let back = wait(&sandbox.host.open(&path)).unwrap();
        assert_eq!(back.model.as_deref(), Some(&model("crm")), "what was written stays");
        assert!(back.unsaved, "and stays unsaved over the saved version");
    }

    /// The run folder of the database server `pid`: the folder of the configuration it runs with.
    fn run_folder(pid: u32) -> PathBuf {
        let out = std::process::Command::new("/bin/ps").args(["-o", "command=", "-p", &pid.to_string()]).output().unwrap();
        let command = String::from_utf8(out.stdout).unwrap();
        let (_, config) = command.trim().split_once(" --config ").unwrap_or_else(|| panic!("a server's command: {command:?}"));
        Path::new(config).parent().unwrap().to_path_buf()
    }

    /// A test that fails with a project open and written to, through the test host's guard, leaves
    /// no database server running, and neither its own folder nor the server's run folder behind (AR-421).
    #[test]
    fn a_test_that_panics_with_a_project_open_leaves_no_server_and_no_folder() {
        let seen = Mutex::new(None);
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let sandbox = Sandbox::named("guard", None);
            let path = sandbox.project();
            // A write starts the writer thread, which holds the host: dropping the host alone
            // no longer stops its servers.
            sandbox.host.write(&path, model("shop"));
            assert_eq!(saved(&sandbox.host, &path), Ok(true));
            let pid = lock(&sandbox.host.inner.open)[0].server().pid();
            *lock(&seen) = Some((pid, sandbox.base.clone(), run_folder(pid)));
            panic!("a test fails with its project open");
        }));
        assert!(failed.is_err(), "the test failed");
        let (pid, base, run) = seen.into_inner().unwrap().expect("the project opened");
        assert!(gone(pid), "the server {pid} still runs");
        assert!(!base.exists(), "{} is left", base.display());
        assert!(!run.exists(), "{} is left", run.display());
    }

    /// The host keeps several projects open; closing one stops only its server, and exit stops the rest.
    #[test]
    fn the_host_keeps_several_projects_open_closes_one_on_request_and_all_on_exit() {
        let sandbox = Sandbox::named("host", None);
        let (base, host) = (sandbox.base.clone(), sandbox.host.clone());
        let folder = base.join("Documents/Archforge");
        let opened = wait(&host.create(&folder, "Commerce platform")).unwrap();
        assert_eq!(opened.path, folder.canonicalize().unwrap().join("Commerce platform.archforge"));
        let first_pid = lock(&host.inner.open)[0].server().pid();
        // The same name again is refused, and the open project stays open.
        assert_eq!(wait(&host.create(&folder, "Commerce platform")), Err(CreateError::NameTaken));
        // A second project opens beside the first.
        let second = wait(&host.create(&folder, "Library")).unwrap();
        assert_eq!(second.name, "Library");
        assert_eq!(open_paths(&host), [opened.path.clone(), second.path.clone()]);
        assert!(!gone(first_pid), "the first project's server still runs");
        // Closing one stops its server and leaves the other open.
        close(&host, &opened.path).unwrap();
        let started = Instant::now();
        while !gone(first_pid) && started.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(gone(first_pid), "the closed project's server stopped");
        assert_eq!(open_paths(&host), std::slice::from_ref(&second.path));
        let pid = lock(&host.inner.open)[0].server().pid();
        host.shutdown();
        assert!(gone(pid), "exit stopped every open project's server");
        assert!(open_paths(&host).is_empty());
        remove_settled(&base);
    }

    /// Don't Save puts a project back to its last save (or to how it was created) and closes it;
    /// closing without writing keeps what was written.
    #[test]
    fn dont_save_puts_a_project_back_to_its_last_save_and_closes_it() {
        let sandbox = Sandbox::named("discard", None);
        let (base, host) = (sandbox.base.clone(), sandbox.host.clone());
        let folder = base.join("Documents/Archforge");
        let path = wait(&host.create(&folder, "Commerce platform")).unwrap().path;
        let shop = model("shop");
        host.write(&path, shop.clone());
        assert_eq!(saved(&host, &path), Ok(true));
        // Changes written since the save, rows in a table first used since (UML's), and rows
        // still waiting, are all thrown away.
        host.write(&path, with_uml_package("shop"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        host.write(&path, model("draft"));
        let answer = host.discard_and_close(&path).recv_timeout(Duration::from_secs(60)).expect("the closing answers");
        assert_eq!(answer, Ok(()));
        assert!(open_paths(&host).is_empty());
        let back = wait(&host.open(&path)).unwrap();
        assert_eq!(back.model.as_deref(), Some(&shop), "back to its last save, the newer table gone");
        assert!(!back.unsaved, "nothing unsaved is left");
        // Close without writing keeps what was written, unsaved, and forgets only what waits.
        let crm = model("crm");
        host.write(&path, crm.clone());
        assert_eq!(host.flush_for_test(&path), Ok(()));
        host.write(&path, model("draft"));
        let answer = host.close_without_writing(&path).recv_timeout(Duration::from_secs(60)).expect("the closing answers");
        assert_eq!(answer, Ok(()));
        let back = wait(&host.open(&path)).unwrap();
        assert_eq!(back.model.as_deref(), Some(&crm), "what was written stays");
        assert!(back.unsaved);
        close(&host, &path).unwrap();
        // A project never saved goes back to how it was created: it opens as one never touched.
        let untouched = wait(&host.create(&folder, "Untouched")).unwrap().path;
        close(&host, &untouched).unwrap();
        let as_created = wait(&host.open(&untouched)).unwrap();
        close(&host, &untouched).unwrap();
        let fresh = wait(&host.create(&folder, "Fresh")).unwrap().path;
        host.write(&fresh, with_uml_package("x"));
        assert_eq!(host.flush_for_test(&fresh), Ok(()));
        let answer = host.discard_and_close(&fresh).recv_timeout(Duration::from_secs(60)).expect("the closing answers");
        assert_eq!(answer, Ok(()));
        let back = wait(&host.open(&fresh)).unwrap();
        assert!(back.model.as_deref().is_none_or(|rows| rows.is_empty()), "no model rows are left");
        assert_eq!(back.unsaved, as_created.unsaved, "as a project never touched opens");
        close(&host, &fresh).unwrap();
        host.shutdown();
        remove_settled(&base);
    }

    /// Don't Save through the host puts the model back to its save but keeps the conversations
    /// written on the writer.
    #[test]
    fn dont_save_through_the_host_keeps_the_conversations_written_on_the_writer() {
        use archforge_project::{NewChat, NewQuestion, NewTurn, Provider, TurnEnd, TurnOutcome};
        let sandbox = Sandbox::named("chats", None);
        let (base, host) = (sandbox.base.clone(), sandbox.host.clone());
        let path = wait(&host.create(&base.join("Documents/Archforge"), "Commerce platform")).unwrap().path;
        let shop = model("shop");
        host.write(&path, shop.clone());
        assert_eq!(saved(&host, &path), Ok(true));
        let id = |n: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
        let chat = id(1);
        let answer = |rx: Receiver<Result<(), String>>| rx.recv_timeout(Duration::from_secs(60)).expect("the writer answers");
        // A conversation and a turn, written on the writer in order with the model's rows.
        let made = on_writer(&host.inner, &path, move |p| {
            let now = archforge_project::timestamp(1_762_437_731);
            let new = NewChat {
                id: chat,
                origin: "Chat 1".into(),
                title: "Add a schema".into(),
                provider: Provider::Codex,
                model: "gpt-5-codex".into(),
                created_by: "Archforge test".into(),
                now: now.clone(),
            };
            p.create_chat(&new, &archforge_secrets::MemoryStore::new()).map_err(|e| e.to_string())?;
            let turn = NewTurn { id: id(2), chat, model: "gpt-5-codex".into(), allow_changes: true, now: now.clone() };
            let question = NewQuestion { id: id(3), body: "Add a crm schema".into(), anchors: Vec::new() };
            p.start_turn(&turn, &question, &archforge_secrets::MemoryStore::new()).map_err(|e| e.to_string())?;
            p.end_turn(&TurnEnd { turn: id(2), outcome: TurnOutcome::Completed, error: None, now, changes: None }).map_err(|e| e.to_string())
        });
        assert_eq!(answer(made), Ok(()));
        host.write(&path, model("crm"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let answer = host.discard_and_close(&path).recv_timeout(Duration::from_secs(60)).expect("the closing answers");
        assert_eq!(answer, Ok(()));
        let back = wait(&host.open(&path)).unwrap();
        assert_eq!(back.model.as_deref(), Some(&shop), "the model is back at its save");
        assert!(!back.unsaved, "the conversation never makes the project unsaved");
        let listed = on_writer(&host.inner, &path, |p| p.list_chats().map_err(|e| e.to_string()));
        let listed = listed.recv_timeout(Duration::from_secs(60)).expect("the writer answers").unwrap();
        let summary = listed[0].entry.as_ref().unwrap();
        assert_eq!((listed.len(), summary.chat.provider, summary.messages), (1, Provider::Codex, 1), "the conversation stayed");
        close(&host, &path).unwrap();
        host.shutdown();
        remove_settled(&base);
    }

    /// The host's store of conversations (`crate::chats`), over a real project and a secure store
    /// in memory holding a canary key: a question asked, failed, sent again in place, edited and
    /// sent again, its turn kept once; the chips removed kept; the conversation kept, the project
    /// closed and opened again, and read back whole; a question holding the key refused with
    /// nothing written.
    #[test]
    fn the_hosts_chat_store_runs_a_failed_turn_again_in_place_keeps_conversations_and_refuses_a_key() {
        use archforge_secrets::{MemoryStore, Secret, SecretName, SecretStore};
        use archforge_ui_egui::ai_agents::Provider;
        use archforge_ui_egui::chat::FailureKind;
        use archforge_ui_egui::chat_panel::Chip;
        use archforge_ui_egui::chat_store::{Anchor, AnchorRole, Answer, ChatStore, Outcome, Refusal, StoredBody, Write};
        const CANARY: &str = "sk-ant-api03-canary-chat-store-0000-4F2a";
        let sandbox = Sandbox::named("chat-store", None);
        let (base, host) = (sandbox.base.clone(), sandbox.host.clone());
        let keys = MemoryStore::new();
        keys.set(&SecretName::ANTHROPIC_API_KEY, &Secret::new(CANARY.to_string()).unwrap()).unwrap();
        let agents = std::sync::Arc::new(crate::agents::Agents::with(&base.join("settings"), Box::new(keys), archforge_agents::HostEnv::default()));
        let chats = crate::chats::Chats::new(host.clone(), agents.clone());
        let path = wait(&host.create(&base.join("Documents/Archforge"), "Commerce platform")).unwrap().path;
        host.write(&path, model("shop"));
        assert_eq!(saved(&host, &path), Ok(true));
        let answer = |rx: Receiver<Result<Answer, Refusal>>| rx.recv_timeout(Duration::from_secs(60)).expect("the store answers");
        let id = |n: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
        let now = 1_762_437_731;
        let chat = id(1);
        // A question holding the kept key is refused before anything is written, conversation and all.
        let pasted = format!("Why is {CANARY} refused?");
        let refused =
            answer(chats.write(
                &path,
                Write::Create { chat, title: pasted.clone(), provider: Provider::Claude, model: "sonnet".into(), skip: Vec::new(), now },
            ));
        assert_eq!(refused, Err(Refusal::HeldKey { provider: Some(Provider::Claude) }));
        let listed = chats.list(&path).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        assert!(listed.is_empty(), "nothing was written");
        // Made, asked, failed on a lost connection.
        let made = answer(chats.write(
            &path,
            Write::Create {
                chat,
                title: "Which classes have no description yet?".into(),
                provider: Provider::Claude,
                model: "sonnet".into(),
                skip: Vec::new(),
                now,
            },
        ));
        assert_eq!(made, Ok(Answer::Created { origin: "Chat 1".into() }));
        let chip = Anchor { element: id(9), role: AnchorRole::Selection, metaclass: "uml_class".into(), name: Some("Order".into()) };
        let ask = |turn, question, text: &str, now| Write::Ask {
            chat,
            turn,
            question,
            text: text.into(),
            chips: vec![chip.clone()],
            model: "sonnet".into(),
            allow_changes: false,
            now,
        };
        assert_eq!(answer(chats.write(&path, ask(id(2), id(3), "Which classes have no description yet?", now + 1))), Ok(Answer::Asked { number: 1 }));
        let key_again = answer(chats.write(
            &path,
            Write::Rerun { turn: id(2), model: "sonnet".into(), allow_changes: false, question: Some((pasted.clone(), Vec::new())), now: now + 2 },
        ));
        assert_eq!(key_again, Err(Refusal::HeldKey { provider: Some(Provider::Claude) }), "an edited question is checked too");
        let failed = |now| Write::End { turn: id(2), outcome: Outcome::Failed, error: Some(FailureKind::Network), changes: None, now };
        assert_eq!(answer(chats.write(&path, failed(now + 3))), Ok(Answer::Done));
        // Sent again as it was, and failed again; then edited and sent again, and answered.
        let rerun =
            |question: Option<(String, Vec<Anchor>)>, now| Write::Rerun { turn: id(2), model: "opus".into(), allow_changes: false, question, now };
        assert_eq!(answer(chats.write(&path, rerun(None, now + 4))), Ok(Answer::Done));
        assert_eq!(answer(chats.write(&path, failed(now + 5))), Ok(Answer::Done));
        assert_eq!(
            answer(chats.write(&path, rerun(Some(("Which classes lack a description?".into(), vec![chip.clone()])), now + 6))),
            Ok(Answer::Done)
        );
        assert_eq!(
            answer(
                chats.write(
                    &path,
                    Write::Reply { id: id(4), turn: id(2), text: "Five of them.".into(), complete: true, shortened: false, now: now + 7 }
                )
            ),
            Ok(Answer::Done)
        );
        assert_eq!(
            answer(chats.write(&path, Write::End { turn: id(2), outcome: Outcome::Completed, error: None, changes: None, now: now + 8 })),
            Ok(Answer::Done)
        );
        // The chips the person removed (AR-227), its last activity left alone.
        let removed = std::collections::BTreeSet::from([Chip::Diagram, Chip::Project]);
        assert_eq!(answer(chats.write(&path, Write::Chips { chat, removed: removed.clone() })), Ok(Answer::Done));
        // Closed and opened again: the conversation is there, whole, its turn kept once.
        close(&host, &path).unwrap();
        let back = wait(&host.open(&path)).unwrap();
        assert!(!back.unsaved, "conversations never make a project unsaved");
        let listed = chats.list(&path).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        let row = listed[0].entry.as_ref().unwrap();
        assert_eq!(
            (listed.len(), row.origin.as_str(), row.title.as_str(), row.messages, row.updated_at),
            (1, "Chat 1", "Which classes have no description yet?", 2, now + 8)
        );
        assert_eq!(row.removed, removed, "its chips removed came back with it");
        let stored = chats.load(&path, chat).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        assert_eq!(stored.turns.len(), 1, "one stored row per turn");
        assert_eq!((stored.turns[0].outcome, stored.turns[0].model.as_str()), (Outcome::Completed, "opus"));
        let questions: Vec<&StoredBody> = stored.messages.iter().map(|m| &m.body).filter(|b| matches!(b, StoredBody::Question { .. })).collect();
        assert_eq!(
            questions,
            [&StoredBody::Question { text: "Which classes lack a description?".into(), chips: vec![chip.clone()] }],
            "the edited question replaced the kept one, its chips with it"
        );
        assert!(matches!(&stored.messages[1].body, StoredBody::Reply { text, complete: true, .. } if text == "Five of them."));
        let raw = host.on_writer(&path, |p| p.load_chat(archforge_mof::Uuid::v7(1_762_400_000_000, [1; 10])).map_err(|e| e.to_string()));
        let raw = raw.recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        assert!(raw.messages.iter().all(|m| !m.message.body.as_deref().unwrap_or_default().contains(CANARY)), "the key is nowhere");
        close(&host, &path).unwrap();
        host.shutdown();
        agents.shutdown();
        remove_settled(&base);
    }

    /// The host's store deletes a conversation on the writer after the writes asked before it (a
    /// running turn ended stopped, its reply so far kept), answers with the commit before the
    /// deletion, gives a new conversation a label past the deleted one's while it can come back,
    /// and brings it back whole from that commit, once; a forged commit is refused (AR-217).
    #[test]
    fn the_hosts_chat_store_deletes_after_the_writes_before_it_and_brings_a_conversation_back_from_its_commit() {
        use archforge_ui_egui::ai_agents::Provider;
        use archforge_ui_egui::chat_store::{Answer, ChatStore, Outcome, Refusal, StoredBody, Write};
        let sandbox = Sandbox::named("chat-delete", None);
        let (base, host) = (sandbox.base.clone(), sandbox.host.clone());
        let agents = std::sync::Arc::new(crate::agents::Agents::with(
            &base.join("settings"),
            Box::new(archforge_secrets::MemoryStore::new()),
            archforge_agents::HostEnv::default(),
        ));
        let chats = crate::chats::Chats::new(host.clone(), agents.clone());
        let path = wait(&host.create(&base.join("Documents/Archforge"), "Commerce platform")).unwrap().path;
        let answer = |rx: Receiver<Result<Answer, Refusal>>| rx.recv_timeout(Duration::from_secs(60)).expect("the store answers");
        let id = |n: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
        let now = 1_762_437_731;
        let (chat, other) = (id(1), id(5));
        let create = |chat, skip: Vec<String>| Write::Create {
            chat,
            title: "Review the checkout package".into(),
            provider: Provider::Codex,
            model: "default".into(),
            skip,
            now,
        };
        assert_eq!(answer(chats.write(&path, create(chat, Vec::new()))), Ok(Answer::Created { origin: "Chat 1".into() }));
        let ask = Write::Ask {
            chat,
            turn: id(2),
            question: id(3),
            text: "Review it".into(),
            chips: Vec::new(),
            model: "default".into(),
            allow_changes: false,
            now: now + 1,
        };
        assert_eq!(answer(chats.write(&path, ask)), Ok(Answer::Asked { number: 1 }));
        // The turn still running is ended stopped, its reply so far kept, and deleted: asked one
        // after the other without waiting, they run in that order on the writer.
        let reply =
            chats.write(&path, Write::Reply { id: id(4), turn: id(2), text: "So far".into(), complete: false, shortened: false, now: now + 2 });
        let end = chats.write(&path, Write::End { turn: id(2), outcome: Outcome::Stopped, error: None, changes: None, now: now + 3 });
        let deleted = chats.write(&path, Write::Delete { chat });
        assert_eq!((answer(reply), answer(end)), (Ok(Answer::Done), Ok(Answer::Done)));
        let Ok(Answer::Deleted { before }) = answer(deleted) else { panic!("deleted") };
        assert!(chats.list(&path).recv_timeout(Duration::from_secs(60)).unwrap().unwrap().is_empty());
        // A new conversation skips the label of the one that can still come back.
        assert_eq!(answer(chats.write(&path, create(other, vec!["Chat 1".into()]))), Ok(Answer::Created { origin: "Chat 2".into() }));
        // Brought back whole, from the commit the deletion named; a forged one and a second time refused.
        let forged = answer(chats.write(&path, Write::Restore { chat, from: Some("0".repeat(32)) }));
        assert!(matches!(forged, Err(Refusal::Failed(why)) if why.contains("not a commit")), "a forged commit");
        assert_eq!(answer(chats.write(&path, Write::Restore { chat, from: Some(before.clone()) })), Ok(Answer::Done));
        let again = answer(chats.write(&path, Write::Restore { chat, from: Some(before) }));
        assert_eq!(again, Err(Refusal::Listed), "listed already");
        // Undo pressed before the deletion answered: the restore names no commit, and takes the
        // one the deletion just before it on the writer gave.
        let other_deleted = chats.write(&path, Write::Delete { chat: other });
        let undone = chats.write(&path, Write::Restore { chat: other, from: None });
        assert!(matches!(answer(other_deleted), Ok(Answer::Deleted { .. })));
        assert_eq!(answer(undone), Ok(Answer::Done));
        assert_eq!(
            answer(chats.write(&path, Write::Restore { chat: id(9), from: None })),
            Err(Refusal::Failed("no deletion of it was asked in this project".into()))
        );
        // A commit kept from an earlier deletion never serves a later one: deleted for good, a
        // second deletion of it fails, and an Undo of that brings nothing back.
        assert!(matches!(answer(chats.write(&path, Write::Delete { chat: other })), Ok(Answer::Deleted { .. })));
        assert!(matches!(answer(chats.write(&path, Write::Delete { chat: other })), Err(Refusal::Failed(_))));
        assert_eq!(
            answer(chats.write(&path, Write::Restore { chat: other, from: None })),
            Err(Refusal::Failed("no deletion of it was asked in this project".into()))
        );
        let listed = chats.list(&path).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        assert_eq!(listed.len(), 1);
        let stored = chats.load(&path, chat).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        assert_eq!((stored.row.origin.as_str(), stored.turns[0].outcome), ("Chat 1", Outcome::Stopped));
        assert!(matches!(&stored.messages[1].body, StoredBody::Reply { text, complete: false, .. } if text == "So far"), "the reply so far");
        close(&host, &path).unwrap();
        host.shutdown();
        agents.shutdown();
        remove_settled(&base);
    }

    /// A model's rows with a schema and a UML package: rows in UML's tables too.
    fn with_uml_package(schema: &str) -> Rows {
        let mut n = 0u64;
        let ids = Box::new(move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_670_800_000, r)
        });
        let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", ids).unwrap();
        s.execute("er.schema.add", &serde_json::json!({ "name": schema })).unwrap();
        s.execute("uml.package.add", &serde_json::json!({ "name": "Domain" })).unwrap();
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap()
    }

    /// Runs `read` while another thread holds the open-projects lock, which also stops the writer.
    /// The holder lets go when told or after a bounded wait, so a read that waits for the lock
    /// fails here instead of hanging the test.
    fn with_open_lock_held<T: Send>(host: &Projects, read: impl FnOnce() -> T) -> T {
        std::thread::scope(|scope| {
            let (locked, is_locked) = channel();
            let (release, released) = channel::<()>();
            let holder = scope.spawn(move || {
                let _open = lock(&host.inner.open);
                let _ = locked.send(());
                released.recv_timeout(Duration::from_secs(15)).is_ok()
            });
            is_locked.recv_timeout(Duration::from_secs(60)).expect("the lock is held");
            let answer = read();
            let _ = release.send(());
            assert!(holder.join().unwrap(), "the read waited for the open-projects lock");
            answer
        })
    }

    /// Ids counted from one, so that the same steps make the same ids.
    fn counted_ids() -> Box<dyn FnMut() -> archforge_mof::Uuid + Send> {
        let mut n = 0u64;
        Box::new(move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_670_800_000, r)
        })
    }

    /// A model's rows: a project with one schema of the given name.
    fn model(schema: &str) -> Rows {
        let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", counted_ids()).unwrap();
        s.execute("er.schema.add", &serde_json::json!({ "name": schema })).unwrap();
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap()
    }

    /// A save of `project` without a description, and its answer.
    fn saved(host: &Projects, project: &Path) -> Result<bool, SaveError> {
        made(host.save(project, None, nobody()).recv_timeout(Duration::from_secs(60)).expect("the save answers"))
    }

    /// A person with no name set, who asks for most of these tests' saves.
    fn nobody() -> SavedBy {
        SavedBy::Person(String::new())
    }

    /// A save's answer as whether it made a version.
    fn made(answer: Result<Saved, SaveError>) -> Result<bool, SaveError> {
        answer.map(|saved| matches!(saved, Saved::Version { .. }))
    }

    /// A save of `project` under `text`, and its answer.
    fn described(host: &Projects, project: &Path, text: &str) -> Result<bool, SaveError> {
        made(host.save(project, Some(text.to_string()), nobody()).recv_timeout(Duration::from_secs(60)).expect("the save answers"))
    }

    /// What these tests ask of the shared test host.
    impl Sandbox {
        /// A project made in the sandbox.
        fn project(&self) -> PathBuf {
            wait(&self.host.create(&self.base.join("p"), "Shop")).unwrap().path
        }

        /// The project's commit messages, newest first.
        fn messages(&self) -> Vec<String> {
            lock(&self.host.inner.open)[0].newest_commit_messages(50).unwrap()
        }
    }

    /// A store holding [`KEY`] as the Anthropic key.
    fn store_with_key() -> Box<dyn archforge_secrets::SecretStore> {
        use archforge_secrets::{MemoryStore, Secret, SecretName, SecretStore};
        let keys = MemoryStore::new();
        keys.set(&SecretName::ANTHROPIC_API_KEY, &Secret::new(KEY.to_string()).unwrap()).unwrap();
        Box::new(keys)
    }

    /// A key no real account has.
    const KEY: &str = "sk-ant-canary-0123456789";

    /// The description given is the commit message as typed, and a save without one keeps its time.
    #[test]
    fn a_description_becomes_the_saved_message_exactly_and_a_save_without_one_stays_automatic() {
        let sandbox = Sandbox::new(Some(store_with_key()));
        let (host, path) = (&sandbox.host, sandbox.project());
        host.write(&path, model("a"));
        // Bound as a value: quotes and other languages come back as typed.
        let typed = "Client's \"orders\" renamed · 顧客";
        assert_eq!(described(host, &path, typed), Ok(true));
        assert_eq!(sandbox.messages()[0], typed);
        // A text shaped like one of the commit's options is still only the text: it makes a new
        // version and amends nothing.
        let before = sandbox.messages().len();
        host.write(&path, model("b"));
        assert_eq!(described(host, &path, "--amend"), Ok(true));
        assert_eq!(sandbox.messages()[0], "--amend");
        assert_eq!(sandbox.messages().len(), before + 1);
        // Without a description a save is described by its time, as before.
        host.write(&path, model("d"));
        assert_eq!(saved(host, &path), Ok(true));
        let automatic = sandbox.messages()[0].clone();
        let time = automatic.strip_prefix("Saved ").unwrap_or_else(|| panic!("automatic: {automatic}"));
        assert!(time.len() == 20 && time.ends_with('Z'), "an RFC 3339 time: {automatic}");
        // Nothing new to save makes no version, described or not.
        let before = sandbox.messages();
        assert_eq!(described(host, &path, "Nothing changed"), Ok(false));
        assert_eq!(sandbox.messages(), before);
    }

    /// Every refusal says its own reason, makes no version and leaves the work for the next save.
    #[test]
    fn a_refused_description_makes_no_version_and_the_work_stays_to_be_saved() {
        let sandbox = Sandbox::new(Some(store_with_key()));
        let (host, path) = (&sandbox.host, sandbox.project());
        host.write(&path, model("a"));
        assert_eq!(saved(host, &path), Ok(true));
        host.write(&path, model("b"));
        let before = sandbox.messages();
        let too_long = "x".repeat(DESCRIPTION_CHARS + 1);
        let refusals = [
            ("   ", "A description can't be empty.".to_string()),
            ("two\nlines", "A description has to fit on one line.".to_string()),
            (too_long.as_str(), "A description is at most 200 characters; this one has 201.".to_string()),
            (&format!("see {KEY} here"), "This description holds one of your saved API keys, so nothing was saved.".to_string()),
        ];
        for (text, words) in refusals {
            assert_eq!(described(host, &path, text), Err(SaveError::Failed(words)));
            assert_eq!(sandbox.messages(), before, "no version from {text:?}");
        }
        // The refusal is in the language shown, though the check ran on another thread.
        archforge_ui_egui::i18n::set_language("de");
        let german = described(host, &path, KEY);
        let expected = tr("This description holds one of your saved API keys, so nothing was saved.");
        archforge_ui_egui::i18n::set_language("en");
        assert_eq!(german, Err(SaveError::Failed(expected.clone())));
        assert_ne!(expected, "This description holds one of your saved API keys, so nothing was saved.");
        // What was being saved is still there for the next save, and the key is in no message.
        assert_eq!(described(host, &path, "After the refusals"), Ok(true));
        let after = sandbox.messages();
        assert_eq!(after[0], "After the refusals");
        assert!(after.iter().all(|m| !m.contains(KEY)));
    }

    /// A save answers with the new version's hash or nothing new, and a failure keeps what is known.
    #[test]
    fn a_save_answers_with_its_hash_and_a_failed_commit_keeps_what_is_known() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        host.write(&path, model("a"));
        let ask = || host.save(&path, None, nobody()).recv_timeout(Duration::from_secs(60)).expect("the save answers");
        let answer = ask();
        assert!(matches!(&answer, Ok(Saved::Version { hash: Some(h) }) if h.len() == 32), "a version with a hash: {answer:?}");
        assert_eq!(ask(), Ok(Saved::NothingNew));

        use archforge_project::{AfterFailure as After, Error, SaveFailure};
        let told = |version| commit_error(SaveFailure { error: Error::Damaged { path: "/p".into(), why: "x".into() }, version });
        let why = || "the project /p is damaged: x".to_string();
        assert_eq!(told(After::NoVersion), SaveError::Commit { why: why(), version: VersionAfter::None });
        assert_eq!(told(After::Version("abc".into())), SaveError::Commit { why: why(), version: VersionAfter::Made("abc".into()) });
        assert_eq!(told(After::CannotTell), SaveError::Commit { why: why(), version: VersionAfter::Unknown });
    }

    /// Who asked for a save reaches the version, whether or not the save is described.
    #[test]
    fn a_save_records_who_asked_for_it() {
        let sandbox = Sandbox::new(Some(store_with_key()));
        let (host, path) = (&sandbox.host, sandbox.project());
        let author = |by: SavedBy, schema: &str, text: Option<&str>| {
            host.write(&path, model(schema));
            let answer = host.save(&path, text.map(str::to_string), by).recv_timeout(Duration::from_secs(60)).expect("the save answers");
            assert!(matches!(answer, Ok(Saved::Version { .. })), "{answer:?}");
            lock(&host.inner.open)[0].newest_commit_author().unwrap()
        };
        let person = (String::from("Ada Lovelace"), String::from("archforge@localhost"));
        assert_eq!(author(SavedBy::Person("Ada (Countess) Lovelace".into()), "a", None), (String::from("Ada Countess Lovelace"), person.1.clone()));
        assert_eq!(author(SavedBy::Person("Ada Lovelace".into()), "b", Some("Described")), person);
        assert_eq!(author(SavedBy::Person("李雷".into()), "e", None), (String::from("李雷"), person.1.clone()));
        assert_eq!(author(SavedBy::Person(String::new()), "f", None), (String::from("Archforge"), person.1.clone()));
        assert_eq!(author(SavedBy::Agent(Some("Chat 3".into())), "c", None), ("Chat 3".to_string(), "agent@localhost".to_string()));
        assert_eq!(author(SavedBy::Agent(None), "d", None), ("Agent".to_string(), "agent@localhost".to_string()));
    }

    /// Versions come back while the open-projects lock is held, which also stops the writer, so
    /// the read uses neither; the reader goes with the project and comes back with it.
    #[test]
    fn versions_are_read_without_the_writer_or_the_open_projects() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let read = |after: Option<String>, limit| host.versions(&path, after, limit).recv_timeout(Duration::from_secs(30)).expect("the read answers");
        host.write(&path, model("a"));
        assert_eq!(saved(host, &path), Ok(true));
        host.write(&path, model("b"));
        let by_agent = host.save(&path, None, SavedBy::Agent(Some("Chat 3".into()))).recv_timeout(Duration::from_secs(60)).expect("the save answers");
        assert!(matches!(by_agent, Ok(Saved::Version { .. })), "{by_agent:?}");

        let page = with_open_lock_held(host, || read(None, 1)).expect("the versions, with the lock held");
        let newest = &page.versions[0];
        assert!(page.more);
        assert_eq!((newest.author.as_deref(), newest.by_agent, newest.description.as_ref()), (Some("Chat 3"), true, None));
        assert_eq!(newest.date.len(), 20, "{}", newest.date);

        let older = read(Some(newest.hash.clone()), 1).unwrap();
        assert_eq!((older.versions.len(), older.more), (1, false));
        assert_eq!(newest.previous.as_ref(), Some(&older.versions[0].hash));
        assert_eq!((older.versions[0].author.as_ref(), older.versions[0].by_agent), (None, false));

        let closed = Err(format!("{} is no longer open", path.display()));
        close(host, &path).unwrap();
        assert_eq!(read(None, 1), closed, "the reader goes with the project");
        wait(&host.open(&path)).unwrap();
        assert_eq!(read(None, 1).unwrap().versions[0].hash, newest.hash, "and comes back with it, on the new server");
    }

    /// A version's model comes back while the open-projects lock is held, whatever came after it;
    /// a reader goes with its project and a new one comes with the project opened again.
    #[test]
    fn a_version_is_read_without_the_writer_and_goes_with_the_project() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let read = |commit: &str| host.read_version(&path, commit.to_string()).recv_timeout(Duration::from_secs(30)).expect("the read answers");
        host.write(&path, model("a"));
        assert_eq!(saved(host, &path), Ok(true));
        let first = host.versions(&path, None, 1).recv_timeout(Duration::from_secs(30)).unwrap().unwrap().versions[0].hash.clone();
        host.write(&path, model("b"));
        assert_eq!(saved(host, &path), Ok(true));
        assert_eq!(*with_open_lock_held(host, || read(&first)).expect("the version, with the lock held"), model("a"));
        assert_eq!(read("0123456789abcdefghijklmnopqrstuv").unwrap_err(), VersionReadError::Unavailable, "a commit it does not hold");
        let thread = host.on_a_reader(&path, |_| Ok::<_, String>(std::thread::current().name().map(str::to_string)));
        assert_eq!(thread.recv_timeout(Duration::from_secs(30)).unwrap(), Ok(Some("archforge-versions".to_string())), "a thread of its own");

        // A reader kept past the closing, as a read still running would be, reads nothing more.
        let stale = lock(&host.inner.readers).get(&path).unwrap().reader.clone();
        close(host, &path).unwrap();
        let shape = schema(&host.inner).unwrap();
        assert!(matches!(stale.read_model_at(&shape, &first), Err(archforge_project::Error::Server(_) | archforge_project::Error::Sql { .. })));
        assert_eq!(read(&first), Err(format!("{} is no longer open", path.display()).into()), "and a new read does not reach it");
        wait(&host.open(&path)).unwrap();
        assert_eq!(*read(&first).unwrap(), model("a"), "the project opened again has a reader of its own");
    }

    /// Only what cannot pass counts as lasting: damage may be a connection lost while listing.
    #[test]
    fn a_read_failure_is_typed_by_whether_asking_again_can_help() {
        use archforge_project::Error::{Damaged, ModelTooLarge, NotAVersion, VersionShape};
        assert_eq!(version_read_error(NotAVersion { commit: "c".into() }), VersionReadError::Unavailable);
        assert_eq!(version_read_error(VersionShape { commit: "c".into(), why: "newer".into() }), VersionReadError::Shape);
        assert_eq!(version_read_error(ModelTooLarge { why: "more".into() }), VersionReadError::TooLarge);
        let damage = version_read_error(Damaged { path: "/p".into(), why: "the tables cannot be listed".into() });
        assert!(matches!(&damage, VersionReadError::Failed(why) if why.contains("cannot be listed")), "{damage:?}");
    }

    /// Reads past the cap are refused until one ends, and the cap is each project's own.
    #[test]
    fn reads_of_one_project_are_capped() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let other = wait(&host.create(&sandbox.base.join("p"), "Other")).unwrap().path;
        let read = |project: &Path| host.versions(project, None, 1).recv_timeout(Duration::from_secs(30)).expect("the read answers");
        // A clone held for another reason takes no place.
        let _kept: Vec<_> = (0..2 * MOST_READS).map(|_| lock(&host.inner.readers).get(&path).cloned().unwrap()).collect();
        let mut under_way: Vec<_> = (0..MOST_READS).map(|_| host.take_a_read(&path).expect("a place")).collect();
        let too_many = "Too many versions are being read at once. Try again in a moment.".to_string();
        assert_eq!(read(&path), Err(too_many.clone()));
        assert_eq!(
            host.read_version(&path, "any".into()).recv_timeout(Duration::from_secs(30)).unwrap(),
            Err(too_many.into()),
            "the models read count too"
        );
        assert!(read(&other).is_ok(), "another project is not held back");
        under_way.pop();
        assert!(read(&path).is_ok(), "one ended, so one may start");
    }

    /// A read gives its place back however it ends, and a clone held outside a read holds up nothing.
    #[test]
    fn a_read_gives_its_place_back_on_every_path_and_a_clone_holds_no_closing_up() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let open = lock(&host.inner.readers).get(&path).cloned().expect("the open project's reader");
        let failed = host.read_version(&path, "not a hash".into()).recv_timeout(Duration::from_secs(30)).expect("the read answers");
        assert!(failed.is_err() && open.under_way.load(Ordering::SeqCst) == 0, "a failed read holds no place");
        let panicked = host.on_a_reader(&path, |_| -> Result<(), String> { panic!("a read that panics") });
        assert!(panicked.recv_timeout(Duration::from_secs(30)).is_err() && open.under_way.load(Ordering::SeqCst) == 0, "nor does one that panics");
        assert_eq!(host.close(&path).recv_timeout(Duration::from_secs(5)).expect("the closing does not wait for the clone"), Ok(()));
    }

    /// Closing waits for a read under way, and for no longer than its budget.
    #[test]
    fn closing_waits_for_the_reads_under_way_within_a_budget() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let open = lock(&host.inner.readers).get(&path).cloned().expect("the open project's reader");
        let under_way = host.take_a_read(&path).expect("a read");

        // A read that does not end is given up on when the budget runs out. On a thread of its own,
        // so that a wait with no bound fails here instead of hanging the test.
        lock(&host.inner.readers).insert(PathBuf::from("/held"), open.clone());
        let (inner, (done, settled)) = (host.inner.clone(), channel());
        std::thread::spawn(move || {
            settle_reads(&inner, Path::new("/held"), Duration::from_millis(50));
            let _ = done.send(());
        });
        settled.recv_timeout(Duration::from_secs(30)).expect("the budget ends the wait");
        assert!(!lock(&host.inner.readers).contains_key(Path::new("/held")));

        let closing = host.close(&path);
        assert!(closing.recv_timeout(Duration::from_secs(2)).is_err(), "the closing waits for the read");
        assert!(under_way.0.reader.versions(None, 1).is_ok(), "and the server still answers it");
        drop(under_way);
        assert_eq!(closing.recv_timeout(Duration::from_secs(60)).expect("the closing answers"), Ok(()));
    }

    /// Moves `path`'s generation, as a switch of its branch will.
    fn switched(inner: &Inner, path: &Path) {
        *lock(&inner.generations).entry(path.to_path_buf()).or_default() += 1;
    }

    /// Holds the writer at a job until the sender is used or dropped, so jobs asked for meanwhile
    /// wait in its queue and a generation can move before it reaches them.
    fn hold_the_writer(host: &Projects, path: &Path) -> Sender<()> {
        let (release, wait) = channel::<()>();
        let (started, running) = channel::<()>();
        host.on_writer(path, move |_| {
            let _ = started.send(());
            let _ = wait.recv_timeout(Duration::from_secs(30));
            Ok(())
        });
        running.recv_timeout(Duration::from_secs(30)).expect("the writer reached the job");
        release
    }

    /// Rows from before a switch are dropped and said to be, and another project's are not touched.
    #[test]
    fn a_write_from_before_the_switch_is_dropped_and_recorded_for_that_project_only() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let other = wait(&host.create(&sandbox.base.join("p"), "Other")).unwrap().path;
        host.write(&path, model("a"));
        assert_eq!(saved(host, &path), Ok(true));
        let release = hold_the_writer(host, &path);
        host.write(&path, model("b"));
        host.write(&other, model("z"));
        switched(&host.inner, &path);
        drop(release);
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let words = "A change arrived after the branch changed, so it was not written.".to_string();
        assert_eq!(host.writing(&path), Writing { pending: false, error: Some(WriteError::Failed(words)) });
        assert_eq!(saved(host, &path), Ok(false), "the stale rows did not reach the project");
        assert_eq!(saved(host, &other), Ok(true), "the other project's job was not refused");
        // The next change, of the generation now, is written and clears the word.
        host.write(&path, model("c"));
        assert_eq!(saved(host, &path), Ok(true));
        assert_eq!(host.writing(&path), Writing::default());
    }

    /// A write that is dropped takes nothing back of other work: neither of what the writer could not write before
    /// it, nor of what is still in the queue behind it.
    #[test]
    fn work_beside_a_dropped_write_goes_on_waiting() {
        for before in [true, false] {
            let sandbox = Sandbox::new(None);
            let (host, path) = (&sandbox.host, sandbox.project());
            if before {
                // Both are in the queue before the writer goes on, so it is this flush that is refused.
                let release = hold_the_writer(host, &path);
                lock(&host.inner.restore_faults).push(Fault::WriteBack);
                host.write(&path, model("b"));
                let (reply, flushed) = channel();
                writer(&host.inner).send(Job::Flush(path.clone(), reply)).unwrap();
                drop(release);
                assert!(flushed.recv_timeout(Duration::from_secs(30)).unwrap().is_err());
            }
            let release = hold_the_writer(host, &path);
            host.write(&path, model("a"));
            switched(&host.inner, &path);
            let ((reached, there), (go, wait)) = (channel(), channel::<()>());
            let _between = host.on_writer(&path, move |_| {
                let _ = reached.send(());
                let _ = wait.recv_timeout(Duration::from_secs(30));
                Ok(())
            });
            if !before {
                host.write(&path, model("b"));
            }
            drop(release);
            there.recv_timeout(Duration::from_secs(30)).unwrap();
            let now = host.writing(&path);
            assert!(now.pending && matches!(now.error, Some(WriteError::Failed(_))), "before it: {before}, {now:?}");
            drop(go);
            assert_eq!(host.flush_for_test(&path), Ok(()));
            assert_eq!((host.writing(&path), work(host)), (Writing::default(), model("b")), "before it: {before}");
        }
    }

    /// A save is refused by its reason, its generation taken before the key check it waits on.
    #[test]
    fn a_save_from_before_the_switch_is_refused_even_across_its_key_check() {
        let gate = Arc::new(KeyGate::default());
        let sandbox = Sandbox::new(Some(Box::new(Gated(gate.clone()))));
        let (host, path) = (&sandbox.host, sandbox.project());
        let other = wait(&host.create(&sandbox.base.join("p"), "Other")).unwrap().path;
        host.write(&path, model("a"));
        let release = hold_the_writer(host, &path);
        let queued = host.save(&path, None, nobody());
        switched(&host.inner, &path);
        drop(release);
        assert_eq!(made(queued.recv_timeout(Duration::from_secs(60)).unwrap()), Err(SaveError::BranchChanged));
        let before = sandbox.messages();
        // Across the key check: this project's move refuses it, another project's does not.
        for (moved, answer, next) in [(&other, Ok(true), "b"), (&path, Err(SaveError::BranchChanged), "c")] {
            gate.hold(true);
            let asked = host.save(&path, Some("Described".into()), nobody());
            gate.wait_for_a_read();
            switched(&host.inner, moved);
            gate.hold(false);
            assert_eq!(made(asked.recv_timeout(Duration::from_secs(60)).unwrap()), answer);
            host.write(&path, model(next));
        }
        assert_eq!(sandbox.messages().len(), before.len() + 1, "only the save in the other project's move made a version");
    }

    /// A conversation write is refused by its reason, its generation also taken before the key check.
    #[test]
    fn a_chat_write_from_before_the_switch_is_refused_by_its_reason() {
        use archforge_ui_egui::ai_agents::Provider;
        use archforge_ui_egui::chat_store::{ChatStore, Refusal, Write};
        let gate = Arc::new(KeyGate::default());
        let sandbox = Sandbox::new(Some(Box::new(Gated(gate.clone()))));
        let (host, path) = (&sandbox.host, sandbox.project());
        let chats = crate::chats::Chats::new(host.clone(), sandbox.agents.clone().unwrap());
        let chat = archforge_mof::Uuid::v7(1_762_400_000_000, [1; 10]);
        gate.hold(true);
        let asked = chats.write(
            &path,
            Write::Create { chat, title: "Hello".into(), provider: Provider::Claude, model: "m".into(), skip: Vec::new(), now: 1_762_437_731 },
        );
        gate.wait_for_a_read();
        switched(&host.inner, &path);
        gate.hold(false);
        assert_eq!(asked.recv_timeout(Duration::from_secs(60)).unwrap(), Err(Refusal::BranchChanged));
        assert!(chats.list(&path).recv_timeout(Duration::from_secs(60)).unwrap().unwrap().is_empty(), "nothing was written");
        // A job with no key check: its reason, and a project not open keeps its own.
        let stale = host.generation_of(&path).saturating_sub(1);
        let reason = host.on_writer_open(&path, stale, |p| p.err()).recv_timeout(Duration::from_secs(60)).unwrap();
        assert_eq!(reason, Some(NoProject::OtherBranch));
        let gone = host.on_writer_open(Path::new("/nowhere"), 0, |p| p.err()).recv_timeout(Duration::from_secs(60)).unwrap();
        assert_eq!(gone, Some(NoProject::NotOpen));
        let release = hold_the_writer(host, &path);
        let read = host.on_writer(&path, |_| Ok(()));
        switched(&host.inner, &path);
        drop(release);
        assert_eq!(read.recv_timeout(Duration::from_secs(60)).unwrap(), Err("the branch changed while it was on its way".to_string()));
    }

    /// Conversations are numbered per branch: a new branch lists none and starts at Chat 1, and the
    /// branch left keeps its own list and numbering.
    #[test]
    fn conversations_are_listed_and_numbered_per_branch() {
        use archforge_ui_egui::ai_agents::Provider;
        use archforge_ui_egui::chat_store::{Answer, ChatStore, Write};
        let sandbox = Sandbox::new(Some(Box::new(archforge_secrets::MemoryStore::new())));
        let (host, path) = (&sandbox.host, sandbox.project());
        let chats = crate::chats::Chats::new(host.clone(), sandbox.agents.clone().unwrap());
        let made = |n: u8| {
            let chat = archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
            let create =
                Write::Create { chat, title: "T".into(), provider: Provider::Claude, model: "m".into(), skip: Vec::new(), now: 1_762_437_731 };
            match chats.write(&path, create).recv_timeout(Duration::from_secs(60)).unwrap() {
                Ok(Answer::Created { origin }) => origin,
                other => panic!("not created: {other:?}"),
            }
        };
        let listed = || chats.list(&path).recv_timeout(Duration::from_secs(60)).unwrap().unwrap().len();
        assert_eq!((made(1), made(2)), ("Chat 1".to_string(), "Chat 2".to_string()));
        assert_eq!(host.create_branch_from_work(&path, branch("fresh")).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(BranchCreated::Listed));
        assert!(matches!(switch_to(host, &path, "fresh"), Ok(Switched::Moved(_))));
        assert_eq!(listed(), 0, "a new branch starts with none");
        assert_eq!(made(3), "Chat 1", "and starts its numbering again");
        assert!(matches!(switch_to(host, &path, "main"), Ok(Switched::Moved(_))));
        assert_eq!((listed(), made(4)), (2, "Chat 3".to_string()), "main keeps its own");
    }

    /// A conversation neither starts nor goes on beside a change from outside, and the window is told of it as when a
    /// write finds it. What a running answer writes goes on. Once the change is taken back a question goes through
    /// and the window hears that too, but not while work still waits: only its write tells.
    #[test]
    fn a_question_beside_a_change_from_outside_is_refused_and_told() {
        use archforge_ui_egui::ai_agents::Provider;
        use archforge_ui_egui::chat::FailureKind;
        use archforge_ui_egui::chat_store::{Answer, ChatStore, Outcome, Refusal, Write};
        let sandbox = Sandbox::new(Some(Box::new(archforge_secrets::MemoryStore::new())));
        let (host, path) = (&sandbox.host, sandbox.project());
        let chats = crate::chats::Chats::new(host.clone(), sandbox.agents.clone().unwrap());
        let does = |write: Write| chats.write(&path, write).recv_timeout(Duration::from_secs(60)).unwrap();
        let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
        let id = |n: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
        let now = 1_762_437_731;
        let create = |n: u8| Write::Create { chat: id(n), title: "T".into(), provider: Provider::Claude, model: "m".into(), skip: Vec::new(), now };
        let ask = |n: u8| Write::Ask {
            chat: id(1),
            turn: id(n),
            question: id(n + 1),
            text: "Q".into(),
            chips: Vec::new(),
            model: "m".into(),
            allow_changes: false,
            now,
        };
        let rerun = || Write::Rerun { turn: id(10), model: "m".into(), allow_changes: false, question: None, now };
        host.write(&path, model("a"));
        assert_eq!(saved(host, &path), Ok(true));
        assert!(matches!(does(create(1)), Ok(Answer::Created { .. })));
        assert_eq!(does(ask(10)), Ok(Answer::Asked { number: 1 }));
        let outside = |pending: bool| Writing { pending, error: Some(WriteError::ChangedOutside) };

        run("UPDATE er_schema SET name = 'By hand' WHERE name = 'a'");
        assert_eq!(does(Write::Reply { id: id(20), turn: id(10), text: "So far".into(), complete: false, shortened: false, now }), Ok(Answer::Done));
        let error = Some(FailureKind::Network);
        assert_eq!(does(Write::End { turn: id(10), outcome: Outcome::Failed, error, changes: None, now }), Ok(Answer::Done));
        assert_eq!(host.writing(&path), Writing::default(), "nothing has looked yet");
        for (what, write) in [("a conversation", create(2)), ("a question", ask(30)), ("a repeated question", rerun())] {
            assert_eq!(does(write), Err(Refusal::ChangedOutside), "{what}");
            assert_eq!(host.writing(&path), outside(false), "{what}");
        }
        assert_eq!(does(Write::Model { chat: id(1), model: "n".into(), now }), Ok(Answer::Done));
        assert_eq!(host.writing(&path), outside(false), "what does not look says nothing of it");
        run("UPDATE er_schema SET name = 'a' WHERE name = 'By hand'");
        assert_eq!(does(rerun()), Ok(Answer::Done));
        assert_eq!(host.writing(&path), Writing::default(), "it is taken back");

        run("UPDATE er_schema SET name = 'By hand' WHERE name = 'a'");
        host.write(&path, model("b"));
        assert!(host.flush_for_test(&path).is_err());
        run("UPDATE er_schema SET name = 'a' WHERE name = 'By hand'");
        assert!(matches!(does(create(3)), Ok(Answer::Created { .. })));
        assert_eq!(host.writing(&path), outside(true), "the work waits for a write");
        assert_eq!(saved(host, &path), Ok(true));
        assert_eq!((host.writing(&path), work(host)), (Writing::default(), model("b")));
    }

    /// An answer read across a switch is dropped; the same read with no switch answers.
    #[test]
    fn a_read_across_a_switch_gives_no_answer() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        assert_eq!(host.on_a_reader(&path, |_| Ok::<_, String>(1)).recv_timeout(Duration::from_secs(30)), Ok(Ok(1)));
        let (inner, moved) = (host.inner.clone(), path.clone());
        let across = host.on_a_reader(&path, move |_| {
            switched(&inner, &moved);
            Ok::<_, String>(2)
        });
        assert_eq!(across.recv_timeout(Duration::from_secs(30)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
    }

    /// A saved project on `main` with the branches `elsewhere` (an earlier state) and `scripted`.
    fn branched() -> (Sandbox, PathBuf) {
        let sandbox = Sandbox::new(None);
        let path = sandbox.project();
        sandbox.host.write(&path, model("a"));
        assert_eq!(saved(&sandbox.host, &path), Ok(true));
        let run = |branch: &str, statement: &str| lock(&sandbox.host.inner.open)[0].run_on_branch(branch, statement).unwrap();
        run("main", "CALL DOLT_BRANCH('elsewhere')");
        run("main", "CALL DOLT_BRANCH('scripted')");
        run("scripted", "CREATE TRIGGER t BEFORE UPDATE ON settings FOR EACH ROW SET NEW.`value` = NEW.`value`");
        sandbox.host.write(&path, model("b"));
        assert_eq!(saved(&sandbox.host, &path), Ok(true));
        (sandbox, path)
    }

    /// The branch named `name`.
    fn branch(name: &str) -> SafeBranch {
        SafeBranch::found(name).unwrap()
    }

    /// Asks for a switch and gives its answer.
    fn switch_to(host: &Projects, path: &Path, name: &str) -> Result<Switched, SwitchError> {
        host.switch_branch(path, branch(name)).recv_timeout(Duration::from_secs(60)).expect("the switch answers")
    }

    /// The branch the project is on, by its name.
    fn on(host: &Projects) -> String {
        lock(&host.inner.open)[0].current_branch().stored().to_string()
    }

    /// A conversation with one change link, applied at the last save and undone since.
    fn undone_since_the_save(host: &Projects, path: &Path) -> (archforge_mof::Uuid, archforge_mof::Uuid) {
        use archforge_project::{
            ChangeKind, ChangeState, ChangedElement, NewChat, NewQuestion, NewTurn, Provider, TurnChanges, TurnEnd, TurnOutcome,
        };
        let id = |n: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
        let (chat, turn) = (id(1), id(2));
        let seeded = on_writer(&host.inner, path, move |p| {
            let (now, keys) = (now(), archforge_secrets::MemoryStore::new());
            let e = |e: archforge_project::Error| e.to_string();
            let new = NewChat {
                id: chat,
                origin: "Chat 1".into(),
                title: "T".into(),
                provider: Provider::Codex,
                model: "m".into(),
                created_by: "t".into(),
                now: now.clone(),
            };
            p.create_chat(&new, &keys).map_err(e)?;
            let asked = NewTurn { id: turn, chat, model: "m".into(), allow_changes: true, now: now.clone() };
            p.start_turn(&asked, &NewQuestion { id: id(3), body: "Q".into(), anchors: Vec::new() }, &keys).map_err(e)?;
            let changed = vec![ChangedElement { element: id(4), kind: ChangeKind::Added, metaclass: "er_schema".into(), name: None }];
            let changes = Some(TurnChanges { changes: 1, elements: 1, changed });
            p.end_turn(&TurnEnd { turn, outcome: TurnOutcome::Completed, error: None, now: now.clone(), changes }).map_err(e)?;
            p.commit("Saved").map_err(e)?;
            p.set_change_states(&[(turn, ChangeState::Undone)], &now).map_err(e)
        });
        assert_eq!(seeded.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
        (chat, turn)
    }

    /// What Don't save leaves the conversation's change link as: back at its saved state while the
    /// ledger still knows it, as it is once the ledger has started again.
    fn after_dont_save(host: &Projects, path: &Path, chat: archforge_mof::Uuid) -> Option<archforge_project::ChangeState> {
        let read = on_writer(&host.inner, path, move |p| {
            p.discard(&now()).map_err(|e| e.to_string())?;
            Ok(p.load_chat(chat).map_err(|e| e.to_string())?.turns[0].change.as_ref().map(|c| c.state))
        });
        read.recv_timeout(Duration::from_secs(60)).unwrap().unwrap()
    }

    /// The time the versions restored in these tests were saved at.
    const SAVED_AT: &str = "2026-11-08T14:02:11Z";

    /// When the restores in these tests were asked for, as the list says it.
    const BEFORE_AT: &str = "8 Nov 15:42";

    /// Restores `commit` and gives the answer.
    fn restore_of(host: &Projects, path: &Path, commit: &str) -> Result<Restored, RestoreError> {
        host.restore_version(path, restoring(commit)).recv_timeout(Duration::from_secs(60)).expect("the restore answers")
    }

    /// A restore of `commit`, repaired as an opening repairs a model.
    fn restoring(commit: &str) -> RestoreRequest {
        let (saved_at, before_at) = (SAVED_AT.into(), BEFORE_AT.into());
        RestoreRequest { commit: commit.into(), saved_at, before_at, by: nobody(), repair: Box::new(opening_repair()) }
    }

    /// What an opening does to a model with the app's notations, as a shell hands it to the host.
    fn opening_repair() -> impl Fn(&mut archforge_mof::Store) + Copy + Send + 'static {
        archforge_ui_egui::Shell::new(archforge_ui_egui::Services::default(), &archforge_notations::NOTATIONS, &crate::SCREENS).open_repair()
    }

    /// The commit of the `n`th newest version of the open project.
    fn version(host: &Projects, n: usize) -> String {
        lock(&host.inner.open)[0].versions(None, 50).unwrap().versions[n].hash.clone()
    }

    /// The model the open project's working set holds.
    fn work(host: &Projects) -> Rows {
        lock(&host.inner.open)[0].read_model(&schema(&host.inner).unwrap()).unwrap()
    }

    /// Whether the open project reads as unsaved.
    fn unsaved(host: &Projects) -> bool {
        lock(&host.inner.open)[0].has_unsaved().unwrap()
    }

    /// With unsaved work, a restore keeps it as a version, then makes the new version of the old
    /// model; the project's settings, changed since that version, stay as they are now.
    #[test]
    fn a_restore_keeps_unsaved_work_then_makes_a_version_of_the_old_model() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        lock(&host.inner.open)[0].run_on_branch("main", "UPDATE settings SET `value` = 'Renamed' WHERE `key` = 'name'").unwrap();
        // Handed over just before: the restore writes it first, and keeps it.
        host.write(&path, model("c"));
        let old = version(host, 1);
        assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Version { kept_work: true });
        let messages = sandbox.messages();
        assert_eq!(messages[0], format!("Restored the version of {SAVED_AT}"));
        assert_eq!(messages[1], format!("Before restoring {BEFORE_AT}"), "named by the date the list shows");
        assert_eq!(work(host), model("a"));
        assert!(!unsaved(host));
        let before = version(host, 1);
        assert_eq!(lock(&host.inner.open)[0].read_model_at(&schema(&host.inner).unwrap(), &before).unwrap(), model("c"));
        assert_eq!(close(host, &path), Ok(()));
        wait(&host.open(&path)).unwrap();
        assert_eq!(lock(&host.inner.open)[0].settings().name, "Renamed");
    }

    /// AR-551: a version holding diagrams of the earlier `uml.class` kind is refused by the restore
    /// itself, naming that kind as an opening does, before anything is written or any version made:
    /// the unsaved work stays as it was and unsaved, and so do the versions and the branches. The
    /// window says so in the words of a version it cannot build. A version of known kinds restores.
    #[test]
    fn a_restore_of_a_version_holding_uml_class_diagrams_is_refused_before_anything_is_written() {
        let sandbox = Sandbox::new(None);
        let path = sandbox.project();
        let host = &sandbox.host;
        host.write(&path, structure_diagram());
        assert_eq!(saved(host, &path), Ok(true));
        let known = version(host, 0);
        let mut legacy = structure_diagram();
        let (tables, _) = archforge_notations::NOTATIONS.storage();
        let at = tables.iter().position(|t| t.name == "diagram_diagram").unwrap();
        let kind = tables[at].columns.iter().position(|c| c.name == "kind").unwrap();
        legacy.tables[at].iter_mut().for_each(|row| row[kind] = archforge_mof::rows::Cell::Text("uml.class".into()));
        host.write(&path, legacy);
        assert_eq!(saved(host, &path), Ok(true));
        let earlier = version(host, 0);
        host.write(&path, model("c"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let state = || {
            let stored = "SELECT CONCAT(DOLT_HASHOF_DB('WORKING'), ' ', (SELECT COUNT(*) FROM dolt_branches))";
            let hashed = lock(&host.inner.open)[0].first_on_branch("main", stored).unwrap();
            (hashed, sandbox.messages(), work(host), unsaved(host))
        };
        let before = state();
        assert!(before.3, "the work is unsaved");
        let refused = restore_of(host, &path, &earlier);
        let accepted = [archforge_er::DIAGRAM_KIND, archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM];
        assert!(
            matches!(&refused, Err(RestoreError::UnsupportedKinds { kinds, accepted: known }) if kinds == &["uml.class"] && known == &accepted),
            "{refused:?}"
        );
        let logged = "the version holds diagrams of kinds no notation knows: \"uml.class\"; the kinds known are er, uml.structure, uml.use-case";
        assert_eq!(refused.as_ref().unwrap_err().to_string(), logged);
        assert_eq!(state(), before, "nothing written, no version made");
        archforge_ui_egui::i18n::set_language("en");
        let said = "It holds diagrams whose kind Archforge does not support (uml.class); create a new project to carry on. Nothing was changed.";
        assert!(matches!(job_answer(refused), Err(JobFailure::Failed(text)) if text == said));
        assert_eq!(restore_of(host, &path, &known).unwrap(), Restored::Version { kept_work: true });
        assert_eq!(work(host), structure_diagram());
    }

    /// A refused restore names the kinds as an opening does: each cut to [`RESTORED_KIND_BYTES`] at
    /// a character boundary, once, in the order found and at most [`MOST_UNKNOWN_KINDS`] of them.
    #[test]
    fn a_refused_restore_names_each_kind_cut_once_and_at_most_the_most() {
        let mut rows = structure_diagram();
        let (tables, _) = archforge_notations::NOTATIONS.storage();
        let at = tables.iter().position(|t| t.name == "diagram_diagram").unwrap();
        let kind = tables[at].columns.iter().position(|c| c.name == "kind").unwrap();
        let long = format!("{}é", "k".repeat(RESTORED_KIND_BYTES - 1));
        let more: Vec<String> = (0..MOST_UNKNOWN_KINDS).map(|n| format!("kind.{n}")).collect();
        let stored = ["uml.class", long.as_str(), "uml.class", archforge_uml::STRUCTURE_DIAGRAM].into_iter().chain(more.iter().map(String::as_str));
        let first = rows.tables[at][0].clone();
        rows.tables[at] = stored
            .map(|k| {
                let mut row = first.clone();
                row[kind] = archforge_mof::rows::Cell::Text(k.into());
                row
            })
            .collect();
        let Err(RestoreError::UnsupportedKinds { kinds, .. }) = known_kinds_in(&rows) else { panic!("refused") };
        let mut named = vec!["uml.class".to_string(), "k".repeat(RESTORED_KIND_BYTES - 1)];
        named.extend(more.iter().take(MOST_UNKNOWN_KINDS - 2).cloned());
        assert_eq!(kinds, named);
        // The reason quotes each kind: an empty one, or one holding a comma, reads as stored.
        let odd = RestoreError::UnsupportedKinds { kinds: vec![String::new(), "a, b".into()], accepted: vec![archforge_er::DIAGRAM_KIND] };
        assert_eq!(odd.to_string(), "the version holds diagrams of kinds no notation knows: \"\", \"a, b\"; the kinds known are er");
    }

    /// With only a conversation's rows uncommitted, the restore makes its own version alone and
    /// leaves those rows uncommitted.
    #[test]
    fn a_restore_with_nothing_unsaved_makes_only_its_own_version_and_leaves_chats_alone() {
        use archforge_project::{NewChat, NewQuestion, NewTurn, Provider};
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let id = |n: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n; 10]);
        let new = NewChat {
            id: id(1),
            origin: "Chat 1".into(),
            title: "T".into(),
            provider: Provider::Codex,
            model: "m".into(),
            created_by: "t".into(),
            now: now(),
        };
        let turn = NewTurn { id: id(2), chat: id(1), model: "m".into(), allow_changes: true, now: now() };
        let created = on_writer(&host.inner, &path, move |p| {
            let keys = archforge_secrets::MemoryStore::new();
            p.create_chat(&new, &keys).map_err(|e| e.to_string())?;
            p.start_turn(&turn, &NewQuestion { id: id(3), body: "Q".into(), anchors: Vec::new() }, &keys).map(|_| ()).map_err(|e| e.to_string())
        });
        assert_eq!(created.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
        let (old, count) = (version(host, 1), sandbox.messages().len());
        assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Version { kept_work: false });
        let messages = sandbox.messages();
        assert_eq!(messages.len(), count + 1, "one version: {messages:?}");
        assert_eq!(messages[0], format!("Restored the version of {SAVED_AT}"));
        let chats = on_writer(&host.inner, &path, |p| p.commit_chats().map_err(|e| e.to_string()));
        assert_eq!(chats.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(true), "the conversation's rows were not committed");
    }

    /// A version that holds what the work holds makes no version and writes nothing, unsaved or not.
    #[test]
    fn a_version_the_same_as_the_work_makes_no_version_and_writes_nothing() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, model("a"));
        let (old, messages) = (version(host, 1), sandbox.messages());
        assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Same { kept_work: false });
        assert_eq!(sandbox.messages(), messages);
        assert!(unsaved(host), "the unsaved work is as it was");
    }

    /// A version restored here, on one branch, merges with another branch in Dolt as what it holds,
    /// the places and the marks of its lists among it: whatever was done since it was saved is no
    /// change for the other branch, and what is done after it is.
    #[test]
    fn a_version_the_app_restores_merges_as_what_it_holds() {
        use archforge_mof::Uuid;
        use archforge_notations::Session;
        use serde_json::json;
        type Step = fn(&mut Session);
        let from = |start: u64| {
            let mut ids = counted_ids();
            (0..start).for_each(|_| _ = ids());
            ids
        };
        fn id_of(s: &Session, name: &str) -> String {
            let st = s.doc();
            let named: Vec<_> = st.alive().filter(|o| archforge_core::name_of(st, *o) == name).collect();
            let [one] = named[..] else { panic!("{} are named {name}", named.len()) };
            st.uuid(one).unwrap().to_string()
        }
        fn run(s: &mut Session, command: &str, mut p: serde_json::Value) {
            if command.starts_with("uml.package-") {
                p["expected_revision"] = json!({ "history": s.history(), "revision": s.revision() });
            }
            s.execute(command, &p).unwrap_or_else(|e| panic!("{command} {p}: {e}"));
        }
        fn attribute(s: &mut Session, name: &str) {
            let class = id_of(s, "List");
            run(s, "uml.attribute.add", json!({ "class": class, "name": name }));
        }
        fn remove(s: &mut Session, name: &str) {
            let id = id_of(s, name);
            run(s, "element.remove", json!({ "ids": [id] }));
        }
        fn into(s: &mut Session, name: &str, to: &str) {
            let (package, to) = (id_of(s, name), id_of(s, to));
            run(s, "uml.package.move", json!({ "package": package, "to": to }));
        }
        fn named(s: &mut Session, was: &str, name: &str) {
            let package = id_of(s, was);
            run(s, "uml.package.rename", json!({ "package": package, "name": name }));
        }
        fn integer(s: &mut Session, package: &str) {
            let package = id_of(s, package);
            run(s, "uml.primitive-type.add", json!({ "package": package, "name": "Integer" }));
        }
        fn first(s: &mut Session, attribute: &str) {
            let attribute = id_of(s, attribute);
            run(s, "uml.attribute.move", json!({ "attribute": attribute, "at": 0 }));
        }
        /// What both branches start from, each step a version; what is done, saved, before the version
        /// this many before the newest is restored; what is done after it; what the other branch does;
        /// and the class's attributes as merged, or none where the merge is refused.
        struct Case {
            what: &'static str,
            common: &'static [Step],
            since: Step,
            back: usize,
            after: Step,
            other: Step,
            merged: Option<&'static [&'static str]>,
        }
        let cases = [
            Case {
                what: "27 removes P, saves, restores the version before, moves P into Q / Q into P",
                common: &[],
                since: |s| remove(s, "P"),
                back: 1,
                after: |s| into(s, "P", "Q"),
                other: |s| into(s, "Q", "P"),
                merged: None,
            },
            Case {
                what: "36 restores the first version / adds",
                common: &[|s| remove(s, "a2"), |s| attribute(s, "c")],
                since: |s| attribute(s, "d"),
                back: 3,
                after: |_| {},
                other: |s| attribute(s, "x"),
                merged: Some(&["a1", "a2", "a3", "x"]),
            },
            Case {
                what: "reorders, saves, restores the version before / reorders",
                common: &[],
                since: |s| first(s, "a3"),
                back: 1,
                after: |_| {},
                other: |s| first(s, "a2"),
                merged: Some(&["a2", "a1", "a3"]),
            },
            Case {
                what: "77 the name Types back by restoring / a type added",
                common: &[|s| named(s, "P", "Types"), |s| named(s, "Types", "X")],
                since: |s| attribute(s, "d"),
                back: 2,
                after: |_| {},
                other: |s| integer(s, "X"),
                merged: None,
            },
            Case {
                what: "72 a type back by restoring / its package becomes Types",
                common: &[|s| integer(s, "P"), |s| remove(s, "Integer")],
                since: |s| attribute(s, "d"),
                back: 2,
                after: |_| {},
                other: |s| named(s, "P", "Types"),
                merged: None,
            },
            Case {
                what: "80 Types and its Integer back by restoring / an Integer of the person's own",
                common: &[
                    |s| named(s, "P", "Types"),
                    |s| {
                        let class = id_of(s, "List");
                        run(s, "uml.attribute.add", json!({ "class": class, "name": "n", "type": "Integer" }));
                    },
                    |s| {
                        s.undo().unwrap();
                        named(s, "Types", "X");
                    },
                ],
                since: |s| attribute(s, "d"),
                back: 2,
                after: |s| assert!(s.doc().alive().any(|o| archforge_core::name_of(s.doc(), o) == "Integer"), "the type is back"),
                other: |s| integer(s, "X"),
                merged: None,
            },
        ];
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let rows = |s: &Session| archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
        for case in cases {
            let what = case.what;
            let sandbox = Sandbox::new(None);
            let path = sandbox.project();
            let host = &sandbox.host;
            let keep = |s: &Session| {
                host.write(&path, rows(s));
                assert_eq!(saved(host, &path), Ok(true), "{what}");
            };
            let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", from(0)).unwrap();
            for name in ["P", "Q", "R"] {
                run(&mut s, "uml.package.add", json!({ "name": name }));
            }
            let package = id_of(&s, "R");
            run(&mut s, "uml.class.add", json!({ "package": package, "name": "List" }));
            ["a1", "a2", "a3"].iter().for_each(|name| attribute(&mut s, name));
            keep(&s);
            for step in case.common {
                step(&mut s);
                keep(&s);
            }
            let common = rows(&s);
            let on = |branch: &str, statement: &str| lock(&host.inner.open)[0].run_on_branch(branch, statement);
            on("main", "CALL DOLT_BRANCH('other')").unwrap();

            (case.since)(&mut s);
            keep(&s);
            let old = version(host, case.back);
            assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Version { kept_work: false }, "{what}");
            let mut s = archforge_notations::NOTATIONS.session_from_rows(&work(host), from(1 << 20)).unwrap();
            let restored = rows(&s);
            (case.after)(&mut s);
            if rows(&s) != restored {
                keep(&s);
            }

            let mut theirs = archforge_notations::NOTATIONS.session_from_rows(&common, from(1 << 21)).unwrap();
            (case.other)(&mut theirs);
            let tables_of = schema(&host.inner).unwrap();
            let on_branch = |name: &str, f: &dyn Fn(&Project)| {
                let open = lock(&host.inner.open);
                open[0].set_current_branch(branch(name));
                open[0].go_by_what_is_there().unwrap();
                f(&open[0]);
                open[0].set_current_branch(SafeBranch::default());
            };
            let read = |name: &str| {
                let rows = std::cell::OnceCell::new();
                on_branch(name, &|project| _ = rows.set(project.read_model(&tables_of).unwrap()));
                rows.into_inner().unwrap()
            };
            on_branch("other", &|project| {
                project.write_model(&tables_of, &rows(&theirs)).unwrap();
                assert!(project.commit("Theirs").unwrap(), "{what}");
            });
            // Everything Dolt has of a branch: its tables, what is staged, its history and its status.
            let state = |name: &str| {
                let query = "SELECT CONCAT_WS(' ', DOLT_HASHOF_DB('WORKING'), DOLT_HASHOF_DB('STAGED'), HASHOF('HEAD'), \
                     (SELECT COUNT(*) FROM dolt_log), (SELECT COUNT(*) FROM dolt_status), (SELECT is_merging FROM dolt_merge_status), \
                     (SELECT COUNT(*) FROM dolt_conflicts), (SELECT COUNT(*) FROM dolt_constraint_violations))";
                lock(&host.inner.open)[0].first_on_branch(name, query).unwrap()
            };

            for (into, from) in [("main", "other"), ("other", "main")] {
                let copy = format!("{into}-takes-{from}");
                on(into, &format!("CALL DOLT_BRANCH('{copy}', '{into}')")).unwrap();
                let merge = format!("CALL DOLT_MERGE('--author', 'A Person <a@person>', '-m', 'Merged', '{from}')");
                let before = (state(&copy), read(&copy));
                let answer = on(&copy, &merge);
                let Some(names) = case.merged else {
                    let why = answer.unwrap_err();
                    // By a row both changed, or by what rests on a row that is gone.
                    assert!(why.contains("conflict") || why.contains("constraint violation"), "{what}: {from} into {into}: {why}");
                    assert!((state(&copy), read(&copy)) == before, "{what}: the refused merge of {from} into {into} changed something");
                    continue;
                };
                answer.unwrap_or_else(|e| panic!("{what}: {from} into {into}: {e}"));
                let opened = archforge_notations::NOTATIONS.session_from_rows(&read(&copy), counted_ids()).unwrap();
                let st = opened.doc();
                let list = st.by_uuid(Uuid::parse(&id_of(&opened, "List")).unwrap()).unwrap();
                let held = st.list(list, archforge_uml::class::OWNED_ATTRIBUTE).unwrap();
                let held: Vec<String> = held.iter().filter_map(archforge_mof::Value::as_ref).map(|a| archforge_core::name_of(st, a)).collect();
                assert_eq!(held, names, "{what}: {from} into {into}");
            }
            assert_eq!(close(host, &path), Ok(()));
        }
    }

    /// A table box too short for its columns, as an earlier version left it, and the same box as
    /// an opening fits it: the two differ only by that repair.
    fn short_and_fitted_box() -> (Rows, Rows) {
        let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", counted_ids()).unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let shop = id(s.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap().value);
        let table = id(s.execute("er.entity.add", &serde_json::json!({ "schema": shop, "name": "customer" })).unwrap().value);
        s.execute("er.attribute.add", &serde_json::json!({ "entity": table, "name": "id", "type": "BIGINT", "primary_key": true })).unwrap();
        let diagram =
            id(s.execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Shop" })).unwrap().value);
        s.execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": table, "x": 0, "y": 0, "width": 240, "height": 20 })).unwrap();
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let short = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
        let fitted = archforge_notations::NOTATIONS.session_from_rows_repaired(&short, counted_ids(), opening_repair()).unwrap();
        let fitted = archforge_mof::rows::snapshot(fitted.doc(), &tables, &junctions).unwrap();
        assert_ne!(short, fitted, "the repair changes the box");
        (short, fitted)
    }

    /// A layout only the repair changes is no difference: it makes no false new version.
    #[test]
    fn a_layout_only_the_repair_changes_makes_no_version() {
        let sandbox = Sandbox::new(None);
        let path = sandbox.project();
        let host = &sandbox.host;
        let (short, fitted) = short_and_fitted_box();
        host.write(&path, short);
        assert_eq!(saved(host, &path), Ok(true));
        host.write(&path, fitted.clone());
        assert_eq!(saved(host, &path), Ok(true));
        let (old, messages) = (version(host, 1), sandbox.messages());
        assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Same { kept_work: false });
        assert_eq!((sandbox.messages(), work(host)), (messages, fitted));
    }

    /// A restore asked for before the project's branch moved is refused and touches nothing, moved
    /// by hand while it waits or by a switch in flight when it was asked for.
    #[test]
    fn a_restore_from_before_a_switch_is_refused_by_its_reason() {
        let (sandbox, path) = branched();
        let host = sandbox.host.clone();
        let old = version(&host, 1);
        let (messages, unmoved) = (sandbox.messages(), work(&host));
        let release = hold_the_writer(&host, &path);
        let waiting = host.restore_version(&path, restoring(&old));
        switched(&host.inner, &path);
        drop(release);
        assert!(matches!(waiting.recv_timeout(Duration::from_secs(60)).unwrap(), Err(RestoreError::BranchChanged)));
        assert_eq!((sandbox.messages(), work(&host)), (messages.clone(), unmoved.clone()));

        let (late, late_path, commit) = (host.clone(), path.clone(), old.clone());
        let (asked, answer) = channel();
        *lock(&host.inner.before_move) = Some(Box::new(move || {
            let _ = asked.send(late.restore_version(&late_path, restoring(&commit)));
        }));
        assert!(matches!(switch_to(&host, &path, "elsewhere"), Ok(Switched::Moved(_))));
        let queued = answer.recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(matches!(queued.recv_timeout(Duration::from_secs(60)).unwrap(), Err(RestoreError::BranchChanged)));
        assert_eq!(switch_to(&host, &path, "main").map(|_| sandbox.messages()).unwrap(), messages, "the branch left has no new version");
    }

    /// A commit that is no version, a project not open and rows that cannot be written each stop
    /// it, with no version made; rows that cannot be written stay waiting.
    #[test]
    fn a_restore_is_refused_by_its_reason() {
        use archforge_project::Error;
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (old, messages) = (version(host, 1), sandbox.messages());
        assert!(matches!(restore_of(host, &path, &"0".repeat(32)), Err(RestoreError::Version(Error::NotAVersion { .. }))));
        assert!(matches!(restore_of(host, &sandbox.base.join("nowhere"), &old), Err(RestoreError::NotOpen)));
        let mut broken = model("c");
        broken.tables.iter_mut().find(|t| !t.is_empty()).unwrap()[0].clear();
        host.write(&path, broken);
        assert!(matches!(restore_of(host, &path, &old), Err(RestoreError::Unwritten(_))));
        assert!(host.writing(&path).pending, "the rows are still waiting");
        assert_eq!(sandbox.messages(), messages);
    }

    /// Work handed over while the work before it is being written still counts as on its way after that, as an undo
    /// that follows its edit at once. It does until it is written itself, also while the save that wrote the work
    /// before goes on, which takes nothing more from the queue until it is done.
    #[test]
    fn work_handed_over_during_a_write_goes_on_waiting() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let stop_at = |moment| {
            let ((reached, there), (go, on)) = (channel(), channel::<()>());
            archforge_project::meanwhile(&path, moment, move || {
                reached.send(()).unwrap();
                let _ = on.recv();
            });
            (there, go)
        };
        let waits = Writing { pending: true, error: None };
        let (written, mut go) = stop_at(archforge_project::Moment::RowsWritten);
        host.write(&path, model("c"));
        let saving = host.save(&path, None, nobody());
        written.recv_timeout(Duration::from_secs(60)).unwrap();
        host.write(&path, model("b"));
        for moment in [archforge_project::Moment::SaveLooked, archforge_project::Moment::WriteLooked] {
            let (looked, go_on) = stop_at(moment);
            drop(std::mem::replace(&mut go, go_on));
            looked.recv_timeout(Duration::from_secs(60)).unwrap();
            assert_eq!(host.writing(&path), waits, "the undo is not written yet");
        }
        drop(go);
        assert_eq!(made(saving.recv_timeout(Duration::from_secs(60)).unwrap()), Ok(true));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert_eq!((host.writing(&path), work(host), unsaved(host)), (Writing::default(), model("b"), true));
    }

    /// A restore that stops before it tried to write leaves the writer's timer running.
    #[test]
    fn a_restore_that_wrote_nothing_leaves_the_rows_to_the_timer() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let old = version(host, 1);
        let release = hold_the_writer(host, &path);
        host.write(&path, model("c"));
        let nowhere = sandbox.base.join("nowhere");
        let asked = host.restore_version(&nowhere, restoring(&old));
        switched(&host.inner, &nowhere);
        drop(release);
        assert!(matches!(asked.recv_timeout(Duration::from_secs(60)).unwrap(), Err(RestoreError::BranchChanged)));
        let deadline = Instant::now() + Duration::from_secs(30);
        while host.writing(&path).pending {
            assert!(Instant::now() < deadline, "the rows are still waiting");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(work(host), model("c"));
    }

    /// Nothing found stops a restore, anything found goes on, too large to tell goes on, and a side
    /// that cannot be read is refused.
    #[test]
    fn a_comparison_decides_whether_a_restore_goes_on() {
        let too_large = ClassifyError::Compare(CompareError::TooLarge { work: 2, max: 1 });
        assert!(!differs(Ok(Vec::new())).unwrap());
        assert!(differs(Err(too_large)).unwrap());
        let unreadable = ClassifyError::Unreadable { side: "before", why: "x".into() };
        assert!(matches!(differs(Err(unreadable)), Err(RestoreError::Failed(_))));
        assert_eq!(restored(archforge_project::Saved::NothingNew, true), Restored::Same { kept_work: true });
    }

    /// A project with unsaved work, restored with `faults` waiting; the commits it held before.
    fn restored_with(faults: Vec<Fault>) -> (Sandbox, PathBuf, Vec<String>, Result<Restored, RestoreError>) {
        let (sandbox, path) = branched();
        let host = sandbox.host.clone();
        host.write(&path, model("c"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let (old, messages) = (version(&host, 1), sandbox.messages());
        *lock(&host.inner.restore_faults) = faults;
        let answer = restore_of(&host, &path, &old);
        (sandbox, path, messages, answer)
    }

    /// Asserts that the work is what the working set holds, and whether it is saved.
    #[track_caller]
    fn the_work_is_back(host: &Projects, saved_first: bool) {
        assert_eq!(work(host), model("c"));
        assert_eq!(unsaved(host), !saved_first);
    }

    /// Whether the newest commit is a `Before restoring` version.
    fn before_on_top(messages: &[String]) -> bool {
        messages[0].starts_with("Before restoring ")
    }

    /// Keeping the work fails: nothing moves, and the answer says whether a version exists.
    #[test]
    fn when_the_work_cannot_be_kept_nothing_is_restored() {
        let before = "Before restoring";
        let (sandbox, _path, messages, answer) = restored_with(vec![Fault::Commit(before, Told::NoVersion, false)]);
        assert!(matches!(answer, Err(RestoreError::WorkNotKept(_))), "{answer:?}");
        assert_eq!(sandbox.messages(), messages);
        the_work_is_back(&sandbox.host, false);
        for lands in [false, true] {
            let (sandbox, _path, messages, answer) = restored_with(vec![Fault::Commit(before, Told::CannotTell, lands)]);
            assert!(matches!(answer, Err(RestoreError::WorkUnknown(_))), "{answer:?}");
            assert_eq!(sandbox.messages().len(), messages.len() + usize::from(lands));
            the_work_is_back(&sandbox.host, lands);
        }
        // A commit that reported a failure and moved the head has finished.
        let (sandbox, .., answer) = restored_with(vec![Fault::Commit(before, Told::Landed, true)]);
        assert_eq!(answer.unwrap(), Restored::Version { kept_work: true });
        assert_eq!(work(&sandbox.host), model("a"));
    }

    /// A project that is open and asked for once more, by whatever path, answers with what it holds, and with
    /// nothing that comes in while that is read. It takes over nothing that came in before: the window goes on
    /// showing the tab it has, so an edit made there is still not written over it.
    #[test]
    fn a_project_asked_for_once_more_takes_nothing_over() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let elsewhere = path.join("..").join(path.file_name().unwrap());
        let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
        let (change, back) = ("UPDATE er_schema SET name = 'theirs'", "UPDATE er_schema SET name = 'b'");
        let mut other = lock(&host.inner.open)[0].outside_session_on("main").unwrap();
        archforge_project::meanwhile(&path, archforge_project::Moment::ToRead, move || other.run(change).unwrap());
        assert_eq!(wait(&host.open(&elsewhere)).unwrap().model.as_deref(), Some(&model("b")));
        let named = |name: &str| lock(&host.inner.open)[0].first_on_branch("main", "SELECT name FROM er_schema").unwrap() == name;
        assert!(named("theirs"), "it came in after the look");
        match wait(&host.open(&elsewhere)) {
            Err(CreateError::Failed { detail }) => assert_eq!(detail, archforge_project::Error::ChangedOutside.to_string()),
            other => panic!("{:?}", other.map(|_| ())),
        }
        assert_eq!(host.writing(&path), Writing { pending: false, error: Some(WriteError::ChangedOutside) }, "the window hears of it");
        host.write(&path, model("c"));
        assert!(host.flush_for_test(&path).is_err());
        assert!(host.writing(&path).error == Some(WriteError::ChangedOutside) && named("theirs"), "the edit waits");
        run(back);
        assert_eq!((host.flush_for_test(&path), work(host)), (Ok(()), model("c")));
    }

    /// Work that somebody takes back just while it is read is shown, and as unsaved, as no version has it: by an
    /// opening, by one once more and by a switch.
    #[test]
    fn work_taken_back_while_it_is_read_is_shown_as_unsaved() {
        const BACK: &str = "CALL DOLT_RESET('--hard')";
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let taken_back = |branch: &str| {
            let mut other = lock(&host.inner.open)[0].outside_session_on(branch).unwrap();
            archforge_project::meanwhile(&path, archforge_project::Moment::ToRead, move || other.run(BACK).unwrap());
        };
        host.write(&path, model("c"));
        assert!(matches!(switch_to(host, &path, "elsewhere"), Ok(Switched::Moved(_))));
        taken_back("main");
        assert_eq!(checked(host, &path, "main").0.unwrap(), CheckedBranch { rows: Arc::new(model("c")), unsaved: true }, "a switch");
        host.write(&path, model("d"));
        host.flush_for_test(&path).unwrap();
        taken_back("elsewhere");
        let once_more = wait(&host.open(&path)).unwrap();
        assert_eq!((once_more.model.as_deref(), once_more.unsaved), (Some(&model("d")), true), "an opening once more");
        lock(&host.inner.open)[0].run_on_branch("main", "UPDATE er_schema SET name = 'e'").unwrap();
        close(host, &path).unwrap();
        // Its server only runs while it is open, so this one comes over the command line.
        let dolt = dolt(&host.inner).unwrap();
        let (folder, home) = (path.join(archforge_project::DATABASE), sandbox.base.join("theirs"));
        archforge_project::meanwhile(&path, archforge_project::Moment::ToRead, move || {
            let home = Home::prepare(&home).unwrap();
            let mut command = std::process::Command::new(dolt.path());
            command.current_dir(folder).args(["sql", "-q", BACK]).env("DOLT_ROOT_PATH", home.path()).env("DOLT_DISABLE_EVENT_FLUSH", "true");
            assert!(command.stdin(std::process::Stdio::null()).output().unwrap().status.success());
        });
        let opened = wait(&host.open(&path)).unwrap();
        assert_eq!((opened.model.as_deref(), opened.unsaved), (Some(&model("e")), true), "an opening");
        assert!(!unsaved(host), "it is gone there");
    }

    /// What a restore compares, and writes back should it fail, is the work as it was looked at. What comes in
    /// while that is read is found by its next step, which ends the restore with nothing done.
    #[test]
    fn a_restore_reads_nothing_that_comes_in_meanwhile() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, model("c"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let (old, messages) = (version(host, 1), sandbox.messages());
        let mut other = lock(&host.inner.open)[0].outside_session_on("main").unwrap();
        archforge_project::meanwhile(&path, archforge_project::Moment::ToRead, move || other.run("UPDATE er_schema SET name = 'a'").unwrap());
        assert!(matches!(restore_of(host, &path, &old), Err(RestoreError::ChangedOutside { kept_work: false })));
        assert_eq!(sandbox.messages(), messages);
        lock(&host.inner.open)[0].run_on_branch("main", "UPDATE er_schema SET name = 'c'").unwrap();
        assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Version { kept_work: true });
        assert_eq!(work(host), model("a"));
    }

    /// A restore writes nothing over a change from outside, whenever it comes in: before the version's
    /// rows the work stays stored, and later its rows wait until that change is taken back.
    #[test]
    fn a_restore_writes_nothing_over_a_change_from_outside() {
        use archforge_project::Moment::{self, RowsWritten, SaveLooked, SaveStaged};
        const ROW: &str = "INSERT INTO model_work VALUES (UNHEX(REPEAT('1', 32)))";
        const GONE: &str = "DELETE FROM model_work WHERE mark = UNHEX(REPEAT('1', 32))";
        // When it comes in, whether as a version, whether the work is unsaved, and whether the work's rows
        // then wait: with nothing unsaved the first save of a restore ends before it stages anything. Work that
        // was unsaved is a version of its own by the time they wait, and the restore says so.
        let cases: [(Option<Moment>, bool, bool, bool); 6] = [
            (None, false, true, false),
            (Some(SaveLooked), false, true, false),
            (Some(SaveStaged), true, true, false),
            (Some(RowsWritten), false, false, true),
            (Some(RowsWritten), true, true, true),
            (Some(SaveStaged), true, false, true),
        ];
        for (moment, committed, unsaved_work, waits) in cases {
            let what = format!("{moment:?}, {committed}, {unsaved_work}");
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let kept = if unsaved_work { model("c") } else { model("b") };
            host.write(&path, kept.clone());
            assert_eq!(host.flush_for_test(&path), Ok(()));
            let old = version(host, 1);
            let mut other = lock(&host.inner.open)[0].outside_session_on("main").unwrap();
            let mut come = move || {
                other.run(ROW).unwrap();
                if committed {
                    other.run("CALL DOLT_COMMIT('-am', 'By hand')").unwrap();
                }
            };
            match moment {
                None => come(),
                Some(moment) => archforge_project::meanwhile(&path, moment, come),
            }
            let answer = restore_of(host, &path, &old);
            let kept_work = waits && unsaved_work;
            assert!(matches!(answer, Err(RestoreError::ChangedOutside { kept_work: said }) if said == kept_work), "{what}: {answer:?}");
            assert_eq!(host.writing(&path).pending, waits, "{what}");
            if kept_work {
                let read = lock(&host.inner.open)[0].versions(None, 50).unwrap().versions;
                let own =
                    read.iter().find(|v| v.description.as_ref().is_some_and(|d| d.starts_with("Before restoring"))).expect("the version of the work");
                assert_eq!(lock(&host.inner.open)[0].read_model_at(&schema(&host.inner).unwrap(), &own.hash).unwrap(), kept, "{what}");
            }
            let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
            let there = lock(&host.inner.open)[0].first_on_branch("main", "SELECT COUNT(*) FROM model_work WHERE mark = UNHEX(REPEAT('1', 32))");
            assert_eq!(there.unwrap(), "1", "{what}: it is still there");
            run(GONE);
            assert_eq!(host.flush_for_test(&path), Ok(()), "{what}");
            assert_eq!(work(host), kept, "{what}: the work on screen is what the project holds");
        }
        // The version's rows are refused, as they do not go with what came in. The work was kept by then.
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, model("c"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let old = version(host, 1);
        let named = |from: &str, to: &str| format!("UPDATE er_schema SET name = '{to}' WHERE name = '{from}'");
        let (mut other, theirs) = (lock(&host.inner.open)[0].outside_session_on("main").unwrap(), named("c", "theirs"));
        archforge_project::meanwhile(&path, RowsWritten, move || other.run(&theirs).unwrap());
        let answer = restore_of(host, &path, &old);
        assert!(matches!(answer, Err(RestoreError::ChangedOutside { kept_work: true })), "{answer:?}");
        assert!(host.writing(&path).pending);
        lock(&host.inner.open)[0].run_on_branch("main", &named("theirs", "c")).unwrap();
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert_eq!(work(host), model("c"));
        // It looks before it compares: nothing is said of a version that is the same as the work.
        let (sandbox, path) = branched();
        lock(&sandbox.host.inner.open)[0].run_on_branch("main", ROW).unwrap();
        let answer = restore_of(&sandbox.host, &path, &version(&sandbox.host, 0));
        assert!(matches!(answer, Err(RestoreError::ChangedOutside { kept_work: false })), "{answer:?}");
    }

    /// Writing the rows fails, whether or not they landed: the work's go back and its version stays.
    #[test]
    fn when_the_rows_cannot_be_written_the_work_goes_back() {
        for lands in [false, true] {
            let (sandbox, _path, _messages, answer) = restored_with(vec![Fault::Write { lands }]);
            assert!(matches!(answer, Err(RestoreError::NotRestored { kept_work: true, written_back: true, .. })), "{answer:?}");
            assert!(before_on_top(&sandbox.messages()));
            the_work_is_back(&sandbox.host, true);
        }
    }

    /// When the work's rows cannot go back either, they wait for the next write.
    #[test]
    fn rows_that_cannot_go_back_wait_for_the_next_write() {
        let (sandbox, path, _messages, answer) = restored_with(vec![Fault::Write { lands: true }, Fault::WriteBack]);
        assert!(matches!(answer, Err(RestoreError::NotRestored { kept_work: true, written_back: false, .. })), "{answer:?}");
        let said = answer.unwrap_err().to_string();
        assert!(said.contains("kept as a version") && said.contains("wait to be written"), "the reason says what exists: {said}");
        let host = &sandbox.host;
        // Not tried again on a timer: as after any failed write, the next change or flush tries it.
        std::thread::sleep(SETTLE * 3);
        assert_eq!((host.writing(&path).pending, work(host)), (true, model("a")), "still the version's rows");
        assert!(host.writing(&path).error.is_some());
        assert_eq!(host.flush_for_test(&path), Ok(()));
        the_work_is_back(host, true);
    }

    /// The final commit fails: the work goes back and a retry still makes the restore's version, so
    /// the history cannot be left without it behind an answer of "the same".
    #[test]
    fn a_failed_commit_writes_the_work_back_and_a_retry_makes_the_version() {
        let restoring = "Restored the version";
        let (sandbox, path, _messages, answer) = restored_with(vec![Fault::Commit(restoring, Told::NoVersion, false)]);
        assert!(matches!(answer, Err(RestoreError::NotRestored { kept_work: true, written_back: true, .. })), "{answer:?}");
        let host = &sandbox.host;
        assert!(before_on_top(&sandbox.messages()));
        the_work_is_back(host, true);
        let old = version(host, 2);
        assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Version { kept_work: false });
        assert_eq!((sandbox.messages()[0].as_str(), work(host)), (format!("Restored the version of {SAVED_AT}").as_str(), model("a")));
        // A commit that reported a failure and moved the head has finished.
        let (sandbox, .., answer) = restored_with(vec![Fault::Commit(restoring, Told::Landed, true)]);
        assert_eq!(answer.unwrap(), Restored::Version { kept_work: true });
        assert_eq!(work(&sandbox.host), model("a"));
    }

    /// A commit whose outcome cannot be read is never written over, and until the project closes
    /// a retry is refused rather than answering "the same" about a restore that may not exist.
    #[test]
    fn a_commit_that_cannot_be_told_is_not_written_over_and_stops_a_retry() {
        for lands in [false, true] {
            let (sandbox, path, _messages, answer) = restored_with(vec![Fault::Commit("Restored the version", Told::CannotTell, lands)]);
            assert!(matches!(answer, Err(RestoreError::CannotTell { kept_work: true, .. })), "{answer:?}");
            let host = &sandbox.host;
            assert_eq!(work(host), model("a"), "nothing was written over it");
            assert_eq!(unsaved(host), !lands);
            assert_eq!(sandbox.messages()[0].starts_with("Restored the version"), lands);
            let old = version(host, if lands { 3 } else { 2 });
            assert!(matches!(restore_of(host, &path, &old), Err(RestoreError::OutcomeUnknown)));
            let closing = if lands { host.close_without_writing(&path) } else { host.close(&path) };
            assert_eq!(closing.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
            wait(&host.open(&path)).unwrap();
            assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Same { kept_work: false }, "reopened, it reads what is stored");
        }
    }

    /// The answer to a restore job's `run`, within the time a test waits.
    fn ran(answer: &JobAnswer) -> Result<(), JobFailure> {
        answer.recv_timeout(Duration::from_secs(60)).expect("the job answers")
    }

    /// A job restoring `commit`, within the real limit.
    fn job_of(host: &Projects, path: &Path, commit: &str) -> ReplacementJob {
        host.restore_job_within(path, restoring(commit), RESTORE_LIMIT)
    }

    /// Holds a restore at its start, or after its faulted commit has landed, and takes the same way
    /// out of the wait as its limit, with no clock to wait for: its answer is unclear. Dropping
    /// what this gives lets it go on.
    fn started_then_unclear(host: &Projects, run: Box<dyn FnOnce() -> JobAnswer>, after_commit: bool) -> Sender<()> {
        let (running, started) = channel();
        let (finish, hold) = channel::<()>();
        let step = move || {
            let _ = running.send(());
            let _ = hold.recv_timeout(Duration::from_secs(30));
        };
        lock(&host.inner.restore_faults).push(Fault::Hold(after_commit, Box::new(step)));
        let answer = run();
        started.recv_timeout(Duration::from_secs(60)).expect("the job started");
        host.inner.cancel.store(true, Ordering::SeqCst);
        assert!(matches!(ran(&answer), Err(JobFailure::Unclear)));
        host.inner.cancel.store(false, Ordering::SeqCst);
        finish
    }

    /// Waits for every thread a job started to have ended, so none outlives its answer.
    fn no_thread_left(host: &Projects) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while lock(&host.inner.closers).iter().any(|c| !c.is_finished()) {
            assert!(Instant::now() < deadline, "a thread is still waiting");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The reply decides; with none the claim does, whether it timed out, was lost or Archforge exits.
    #[test]
    fn a_job_with_no_reply_is_decided_by_its_claim() {
        let (no, past) = (AtomicBool::new(false), Instant::now());
        let far = Instant::now() + Duration::from_secs(3600);
        let (tx, waiting) = channel();
        tx.send(Ok(Restored::Version { kept_work: false })).unwrap();
        assert!(matches!(forwarded(&waiting, &AtomicBool::new(false), far, &no), Ok(())));
        // Timed out, and Archforge exiting, with the sender still there.
        for (deadline, exiting) in [(past, false), (far, true)] {
            let unclaimed = AtomicBool::new(false);
            assert!(matches!(forwarded(&waiting, &unclaimed, deadline, &AtomicBool::new(exiting)), Err(JobFailure::Failed(_))));
            assert!(unclaimed.load(Ordering::SeqCst), "the job can no longer start");
            assert!(matches!(forwarded(&waiting, &AtomicBool::new(true), deadline, &AtomicBool::new(exiting)), Err(JobFailure::Unclear)));
        }
        drop(tx);
        assert!(matches!(forwarded(&waiting, &AtomicBool::new(false), far, &no), Err(JobFailure::Failed(_))), "the reply was lost, not started");
        assert!(matches!(forwarded(&waiting, &AtomicBool::new(true), far, &no), Err(JobFailure::Unclear)), "the reply was lost, started");
    }

    /// Each answer becomes the failure it should; a commit that cannot be told is the only unclear
    /// one, and only the work having been kept makes a failure one that saved it.
    #[test]
    fn a_restores_answer_becomes_the_jobs() {
        let not_restored = |kept_work, written_back| RestoreError::NotRestored { why: "x".into(), kept_work, written_back };
        assert!(matches!(job_answer(Ok(Restored::Version { kept_work: true })), Ok(())));
        assert!(matches!(job_answer(Ok(Restored::Same { kept_work: false })), Err(JobFailure::Same { work_saved: false })));
        assert!(matches!(job_answer(Ok(Restored::Same { kept_work: true })), Err(JobFailure::Same { work_saved: true })));
        assert!(matches!(job_answer(Err(RestoreError::CannotTell { why: "x".into(), kept_work: true })), Err(JobFailure::Unclear)));
        assert!(matches!(job_answer(Err(not_restored(true, true))), Err(JobFailure::WorkSaved(_))));
        assert!(matches!(job_answer(Err(not_restored(false, true))), Err(JobFailure::Failed(_))));
        let said = job_answer(Err(RestoreError::ChangedOutside { kept_work: true }));
        let why = "the project was changed outside Archforge, so nothing was written over it";
        let kept = format!("The version could not be restored: {why}. Your unsaved work was kept as a version.");
        assert!(matches!(said, Err(JobFailure::WorkSaved(text)) if text == kept));
        let plain = [
            RestoreError::BranchChanged,
            RestoreError::Reopened,
            RestoreError::NotOpen,
            RestoreError::Unwritten("x".into()),
            RestoreError::WorkNotKept("x".into()),
            RestoreError::WorkUnknown("x".into()),
            RestoreError::OutcomeUnknown,
            RestoreError::ChangedOutside { kept_work: false },
            RestoreError::Failed("x".into()),
        ];
        for error in plain {
            let said = format!("{error:?}");
            assert!(matches!(job_answer(Err(error)), Err(JobFailure::Failed(text)) if !text.is_empty()), "{said}");
        }
        assert!(matches!(job_answer(Err(not_restored(true, false))), Err(JobFailure::WorkSaved(_))));
        assert!(matches!(job_answer(Err(not_restored(false, false))), Err(JobFailure::Failed(_))));
        // Merged for the person, the three reasons stay apart in the log.
        let notes = [RestoreError::BranchChanged, RestoreError::Reopened, RestoreError::NotOpen].map(|e| stop_note(&e));
        assert!(notes[0] != notes[1] && notes[1] != notes[2] && notes[0] != notes[2], "{notes:?}");
    }

    /// In every language each outcome of a restore that could not finish has a sentence of its
    /// own, with the reason in its place and nothing left to fill in.
    #[test]
    fn each_way_a_restore_stops_has_a_whole_sentence_in_every_language() {
        use archforge_ui_egui::i18n::set_language;
        for language in ["en", "de", "es", "fr", "ja", "pt-PT", "zh-Hans"] {
            set_language(language);
            let said = [(false, true), (false, false), (true, true), (true, false)].map(|(kept_work, written_back)| {
                let answer = job_answer(Err(RestoreError::NotRestored { why: "reason-x".into(), kept_work, written_back }));
                let (Err(JobFailure::Failed(text)) | Err(JobFailure::WorkSaved(text))) = answer else { panic!("a failure") };
                text
            });
            set_language("en");
            assert!(said.iter().all(|text| text.contains("reason-x") && !text.contains("{why}")), "{language}: {said:?}");
            for (n, text) in said.iter().enumerate() {
                assert!(said[n + 1..].iter().all(|other| other != text), "{language}: {said:?}");
            }
        }
    }

    /// The words are made on the wait's own thread in the language the job was run under, not that
    /// thread's default.
    #[test]
    fn a_jobs_failure_comes_in_the_interfaces_language() {
        use archforge_ui_egui::i18n::set_language;
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let stale = job_of(host, &path, &version(host, 1));
        switched(&host.inner, &path);
        set_language("en");
        let in_english = not_going_ahead();
        set_language("de");
        let in_german = not_going_ahead();
        let Err(JobFailure::Failed(told)) = ran(&(stale.run)()) else { panic!("a failure") };
        set_language("en");
        assert_ne!(in_german, in_english, "the sentence is translated");
        assert_eq!(told, in_german);
    }

    /// A job taken for a branch the project has since left is refused, its generation taken when
    /// it was asked for; a project closed meanwhile is refused too, and neither leaves a thread.
    #[test]
    fn a_restore_job_from_before_a_switch_or_a_close_is_refused() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let old = version(host, 1);
        let (stale, closed) = (job_of(host, &path, &old), job_of(host, &path, &old));
        let messages = sandbox.messages();
        switched(&host.inner, &path);
        assert!(matches!(ran(&(stale.run)()), Err(JobFailure::Failed(why)) if why == not_going_ahead()));
        assert_eq!(sandbox.messages(), messages);
        let fresh = ProjectHost::restore_job(&**host, &path, old.clone(), (SAVED_AT.into(), BEFORE_AT.into()), nobody(), Box::new(opening_repair()));
        assert!(matches!(ran(&(fresh.run)()), Ok(())), "a job asked for now runs");
        assert_eq!(work(host), model("a"));
        assert_eq!(close(host, &path), Ok(()));
        assert!(matches!(ran(&(closed.run)()), Err(JobFailure::Failed(_))));
        no_thread_left(host);
    }

    /// Past the limit a job the writer has not reached is a plain failure and never runs late; both
    /// callbacks return while the writer is busy, and the read-back answers without it.
    #[test]
    fn a_restore_not_started_within_the_limit_never_runs() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (old, messages) = (version(host, 1), sandbox.messages());
        let job = host.restore_job_within(&path, restoring(&old), Duration::ZERO);
        let release = hold_the_writer(host, &path);
        assert!(matches!(ran(&(job.run)()), Err(JobFailure::Failed(why)) if why == not_going_ahead()));
        assert!((job.read_back)().recv_timeout(Duration::from_secs(60)).unwrap().is_err(), "the read-back needs no writer");
        drop(release);
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert_eq!((sandbox.messages(), work(host)), (messages, model("b")));
        no_thread_left(host);
    }

    /// A job that has started and passes its limit is unclear; when it finishes late the read-back
    /// finds its version.
    #[test]
    fn a_restore_started_but_late_is_unclear_and_read_back_when_it_lands() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let ReplacementJob { run, read_back } = job_of(host, &path, &version(host, 1));
        drop(started_then_unclear(host, run, false));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert_eq!(work(host), model("a"));
        assert_eq!(read_back().recv_timeout(Duration::from_secs(60)).unwrap(), Ok(true));
        no_thread_left(host);
    }

    /// An earlier restore of a version saved at the same time is still the newest version and has
    /// the same message: that is no sign this one finished, however far this one got.
    #[test]
    fn a_read_back_is_not_fooled_by_an_earlier_restore_with_the_same_message() {
        let (sandbox, path) = branched();
        let host = sandbox.host.clone();
        let (old, other) = (version(&host, 1), version(&host, 0));
        assert_eq!(restore_of(&host, &path, &old).unwrap(), Restored::Version { kept_work: false });
        // It reached its commit, which did not land. Only the head can tell the two apart.
        *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, false)];
        let job = job_of(&host, &path, &other);
        assert!(matches!(ran(&(job.run)()), Err(JobFailure::Unclear)));
        assert_eq!(sandbox.messages()[0], restored_message(SAVED_AT), "the earlier one is still on top");
        assert!((job.read_back)().recv_timeout(Duration::from_secs(60)).unwrap().is_err());

        // Another that has only started, its limit passed, has reached no commit at all.
        let (sandbox, path) = branched();
        let host = sandbox.host.clone();
        let old = version(&host, 1);
        assert_eq!(restore_of(&host, &path, &old).unwrap(), Restored::Version { kept_work: false });
        host.write(&path, model("c"));
        let ReplacementJob { run, read_back } = job_of(&host, &path, &old);
        let finish = started_then_unclear(&host, run, false);
        assert!(read_back().recv_timeout(Duration::from_secs(60)).unwrap().is_err());
        drop(finish);
        assert_eq!(host.flush_for_test(&path), Ok(()));
    }

    /// A read-back that confirms the restore before the writer has finished saying it cannot tell:
    /// its mark must not refuse later restores. The test below has the mark come first.
    #[test]
    fn a_read_back_that_confirms_first_stops_the_writers_mark() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, true)];
        let old = version(host, 1);
        let ReplacementJob { run, read_back } = job_of(host, &path, &old);
        let finish = started_then_unclear(host, run, true);
        assert_eq!(read_back().recv_timeout(Duration::from_secs(60)).unwrap(), Ok(true));
        drop(finish);
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Same { kept_work: false });
    }

    /// A commit that cannot be told is unclear, and the writer marks it so. Read back afterwards, a
    /// version found finishes it and lets restores through again; none found keeps them refused.
    #[test]
    fn a_read_back_settles_an_unknown_restore_only_when_it_landed() {
        for lands in [false, true] {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, lands)];
            let old = version(host, 1);
            let job = job_of(host, &path, &old);
            assert!(matches!(ran(&(job.run)()), Err(JobFailure::Unclear)));
            if !lands {
                // A newer version that is not this restore's says nothing about it.
                host.write(&path, model("z"));
                assert_eq!(saved(host, &path), Ok(true));
            }
            let read = (job.read_back)().recv_timeout(Duration::from_secs(60)).unwrap();
            assert_eq!(read.is_ok(), lands, "{read:?}");
            let again = restore_of(host, &path, &version(host, usize::from(lands)));
            assert_eq!(matches!(again, Err(RestoreError::OutcomeUnknown)), !lands, "{again:?}");
        }
        // Read back after the branch moved, it says nothing about the project as it is now.
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, true)];
        let job = job_of(host, &path, &version(host, 1));
        assert!(matches!(ran(&(job.run)()), Err(JobFailure::Unclear)));
        switched(&host.inner, &path);
        assert!((job.read_back)().recv_timeout(Duration::from_secs(60)).unwrap().is_err());
        assert!(matches!(restore_of(host, &path, &version(host, 1)), Err(RestoreError::OutcomeUnknown)));
    }

    /// The writer records its baseline while a read-back is under way, the read-back having taken
    /// the baseline or not yet. An earlier restore with the same message is the newest until then,
    /// and no commit of this one lands unless asked. Neither is taken for this restore finishing,
    /// and a baseline read as none says nothing even when the commit has landed since.
    #[test]
    fn a_read_back_is_not_fooled_while_the_writer_records_its_baseline() {
        for (at, lands) in [(ReadingAt::Start, false), (ReadingAt::Baseline, false), (ReadingAt::Baseline, true)] {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let old = version(host, 1);
            assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Version { kept_work: false });
            host.write(&path, model("c"));
            let ReplacementJob { run, read_back } = job_of(host, &path, &old);
            let (reached, reading) = channel();
            let (go_on, hold) = channel::<()>();
            let step = move || {
                let _ = reached.send(());
                let _ = hold.recv_timeout(Duration::from_secs(30));
            };
            *lock(&host.inner.restore_faults) =
                vec![Fault::Commit("Restored the version", Told::CannotTell, lands), Fault::Reading(at, Box::new(step))];
            let read = read_back();
            reading.recv_timeout(Duration::from_secs(60)).expect("the read-back is under way");
            assert!(matches!(ran(&run()), Err(JobFailure::Unclear)));
            drop(go_on);
            assert!(read.recv_timeout(Duration::from_secs(60)).unwrap().is_err(), "at {at:?}, lands {lands}");
            assert!(matches!(restore_of(host, &path, &old), Err(RestoreError::OutcomeUnknown)), "the mark stays");
        }
    }

    /// A read-back during a switch, which shows its target before the generation moves, cannot
    /// tell: read from the target, where the same message is the newest, or from the job's branch
    /// just before the switch, where the restore did land.
    #[test]
    fn a_read_back_during_a_switch_cannot_tell() {
        for (at, lands) in [(ReadingAt::Baseline, false), (ReadingAt::Page, true)] {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let message = format!("Restored the version of {SAVED_AT}");
            let on_target = format!("CALL DOLT_COMMIT('--allow-empty', '-m', '{message}', '--author', 'Archforge <archforge@localhost>')");
            lock(&host.inner.open)[0].run_on_branch("elsewhere", &on_target).unwrap();
            let ReplacementJob { run, read_back } = job_of(host, &path, &version(host, 1));
            *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, lands)];
            assert!(matches!(ran(&run()), Err(JobFailure::Unclear)));
            let (reached, reading) = channel();
            let (go_on, hold) = channel::<()>();
            let step = move || {
                let _ = reached.send(());
                let _ = hold.recv_timeout(Duration::from_secs(30));
            };
            lock(&host.inner.restore_faults).push(Fault::Reading(at, Box::new(step)));
            let read = read_back();
            reading.recv_timeout(Duration::from_secs(60)).expect("the read-back is under way");
            lock(&host.inner.open)[0].set_current_branch(branch("elsewhere"));
            drop(go_on);
            assert!(read.recv_timeout(Duration::from_secs(60)).unwrap().is_err(), "at {at:?}");
            lock(&host.inner.open)[0].set_current_branch(branch("main"));
            assert!(matches!(restore_of(host, &path, &version(host, 0)), Err(RestoreError::OutcomeUnknown)), "the mark stays");
        }
    }

    /// A restore that finishes late confirms itself and nothing else: another's mark stays.
    #[test]
    fn a_late_read_back_leaves_another_restores_mark() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (old, other) = (version(host, 1), version(host, 0));
        let ReplacementJob { run, read_back } = job_of(host, &path, &old);
        drop(started_then_unclear(host, run, false));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, false)];
        let another = job_of(host, &path, &other);
        assert!(matches!(ran(&(another.run)()), Err(JobFailure::Unclear)));
        assert_eq!(read_back().recv_timeout(Duration::from_secs(60)).unwrap(), Ok(true), "its own version is there");
        assert!(matches!(restore_of(host, &path, &old), Err(RestoreError::OutcomeUnknown)));
    }

    /// A read-back from before a close and reopen settles nothing about the project opened since.
    #[test]
    fn a_read_back_from_before_a_reopen_settles_nothing() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (old, other) = (version(host, 1), version(host, 0));
        *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, true)];
        let job = job_of(host, &path, &old);
        assert!(matches!(ran(&(job.run)()), Err(JobFailure::Unclear)));
        assert_eq!(close(host, &path), Ok(()));
        wait(&host.open(&path)).unwrap();
        *lock(&host.inner.restore_faults) = vec![Fault::Commit("Restored the version", Told::CannotTell, false)];
        let reopened = job_of(host, &path, &other);
        assert!(matches!(ran(&(reopened.run)()), Err(JobFailure::Unclear)));
        assert!((job.read_back)().recv_timeout(Duration::from_secs(60)).unwrap().is_err());
        assert!(matches!(restore_of(host, &path, &old), Err(RestoreError::OutcomeUnknown)));
    }

    /// Asks the writer for a restore of the project at `path`, naming the open instance `instance`.
    fn restore_of_instance(host: &Projects, path: &Path, commit: &str, instance: u64) -> Result<Restored, RestoreError> {
        let (reply, answer) = channel();
        let watch = Arc::new(JobWatch::default());
        writer(&host.inner)
            .send(Job::Restore(path.to_path_buf(), restoring(commit), generation_of(&host.inner, path), instance, watch, reply))
            .unwrap();
        answer.recv_timeout(Duration::from_secs(60)).expect("the restore answers")
    }

    /// Both of the routes by which a project closes.
    fn closing_routes() -> [fn(&Projects, &Path) -> Receiver<Result<(), String>>; 2] {
        [|h, p| h.close(p), |h, p| h.close_without_writing(p)]
    }

    /// A branch asked for before a close and reopen makes nothing, by either closing route; one
    /// asked for from the instance open now is made.
    #[test]
    fn a_branch_job_from_before_a_close_and_reopen_is_refused() {
        for closing in closing_routes() {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let (start, stale) = (lock(&host.inner.open)[0].head_of("main").unwrap(), instance_of(&host.inner, &path));
            assert_eq!(closing(host, &path).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
            wait(&host.open(&path)).unwrap();
            let (reply, refused) = channel();
            writer(&host.inner)
                .send(Job::CreateBranch(
                    path.clone(),
                    branch("stale"),
                    BranchFrom::Version(start.clone()),
                    generation_of(&host.inner, &path),
                    stale,
                    reply,
                ))
                .unwrap();
            assert_eq!(refused.recv_timeout(Duration::from_secs(60)).unwrap(), Err(CreateBranchError::Reopened));
            assert!(!has_branch(&lock(&host.inner.open)[0], "stale"));
            assert!(!path.join(".creating-branch").exists(), "no record was left");
            let made = host.create_branch(&path, branch("fresh"), start).recv_timeout(Duration::from_secs(60)).unwrap();
            assert_eq!(made, Ok(BranchCreated::Listed));
            assert!(has_branch(&lock(&host.inner.open)[0], "fresh"));
        }
    }

    /// A branch from current work asked for before a close and reopen makes nothing and leaves the
    /// source's unsaved work alone, by either closing route; one asked for now is made.
    #[test]
    fn a_branch_job_from_current_work_from_before_a_reopen_is_refused() {
        for closing in closing_routes() {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let schema = schema(&host.inner).unwrap();
            host.write(&path, model("work"));
            assert_eq!(host.flush_for_test(&path), Ok(()));
            let stale = instance_of(&host.inner, &path);
            assert_eq!(closing(host, &path).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
            wait(&host.open(&path)).unwrap();
            let (reply, refused) = channel();
            writer(&host.inner)
                .send(Job::CreateBranch(path.clone(), branch("stale"), BranchFrom::Work(None), generation_of(&host.inner, &path), stale, reply))
                .unwrap();
            assert_eq!(refused.recv_timeout(Duration::from_secs(60)).unwrap(), Err(CreateBranchError::Reopened));
            {
                let open = lock(&host.inner.open);
                assert!(!has_branch(&open[0], "stale") && !path.join(".creating-branch").exists(), "nothing was made");
                assert_eq!(open[0].read_model(&schema).unwrap(), model("work"));
                assert!(open[0].has_unsaved().unwrap(), "the unsaved work is untouched");
            }
            assert_eq!(
                host.create_branch_from_work(&path, branch("fresh")).recv_timeout(Duration::from_secs(60)).unwrap(),
                Ok(BranchCreated::Listed)
            );
            assert_eq!(lock(&host.inner.open)[0].check_branch(&branch("fresh"), &schema).unwrap(), model("work"));
        }
    }

    /// A job from before a close and reopen is refused and writes nothing, by either closing route;
    /// one from the instance open now runs.
    #[test]
    fn a_restore_from_before_a_close_and_reopen_is_refused() {
        for closing in closing_routes() {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let (old, before) = (version(host, 1), instance_of(&host.inner, &path));
            assert_eq!(closing(host, &path).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
            wait(&host.open(&path)).unwrap();
            assert_eq!(instance_of(&host.inner, &path), before + 1);
            let (messages, unmoved) = (sandbox.messages(), work(host));
            assert!(matches!(restore_of_instance(host, &path, &old, before), Err(RestoreError::Reopened)));
            assert_eq!((sandbox.messages(), work(host)), (messages, unmoved));
            assert_eq!(restore_of(host, &path, &old).unwrap(), Restored::Version { kept_work: false }, "the instance open now runs");
        }
    }

    /// Another project's closing leaves this one's instance as it was.
    #[test]
    fn another_projects_close_does_not_refuse_a_restore() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let other = wait(&host.create(&sandbox.base.join("q"), "Other")).unwrap().path;
        let job = job_of(host, &path, &version(host, 1));
        assert_eq!(close(host, &other), Ok(()));
        assert!(matches!(ran(&(job.run)()), Ok(())));
        assert_eq!(work(host), model("a"));
    }

    /// Asks for a switch in two steps; gives its check's answer and the move.
    fn checked(host: &Projects, path: &Path, name: &str) -> (Result<CheckedBranch, SwitchError>, SwitchMove) {
        let SwitchSteps { check, moving } = host.start_switch(path, branch(name)).unwrap();
        (check.recv_timeout(Duration::from_secs(60)).expect("the check answers"), moving)
    }

    /// The answer of a move, once run.
    fn moved(moving: SwitchMove) -> Result<Switched, SwitchError> {
        moving.run().recv_timeout(Duration::from_secs(60)).expect("the move answers")
    }

    /// Asserts that the project is on `main`, at the generation `before`.
    #[track_caller]
    fn still_on_main(host: &Projects, path: &Path, before: u64) {
        assert_eq!((on(host).as_str(), host.generation_of(path)), ("main", before));
    }

    /// The check does everything but move: what waits is written, the conversations are committed
    /// and the target's model and unsaved state come back. The move then moves.
    #[test]
    fn a_switch_checks_first_and_moves_only_when_told() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        undone_since_the_save(host, &path);
        let before = host.generation_of(&path);
        host.write(&path, model("c"));
        let (check, moving) = checked(host, &path, "elsewhere");
        assert_eq!(moving.limit, Duration::from_secs(5 * 60));
        assert_eq!(check.unwrap(), CheckedBranch { rows: Arc::new(model("a")), unsaved: false });
        still_on_main(host, &path, before);
        assert_eq!(work(host), model("c"), "what waited was written, on the branch left");
        let chats = on_writer(&host.inner, &path, |p| p.commit_chats().map_err(|e| e.to_string()));
        assert_eq!(chats.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(false), "the conversations were committed");
        assert!(matches!(moved(moving), Ok(Switched::Moved(_))));
        assert_eq!((on(host).as_str(), host.generation_of(&path)), ("elsewhere", before + 1));
        // Unsaved work left on a branch is told when coming back to it.
        host.write(&path, model("d"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let (back, moving) = checked(host, &path, "main");
        assert_eq!(back.unwrap(), CheckedBranch { rows: Arc::new(model("c")), unsaved: true });
        assert!(matches!(moved(moving), Ok(Switched::Moved(_))));
        let (there, _moving) = checked(host, &path, "elsewhere");
        assert_eq!(there.unwrap(), CheckedBranch { rows: Arc::new(model("d")), unsaved: true });
    }

    /// The window shows the rows of the check, so what changes the target between the check and the move is
    /// a change from outside, though the move reads the target again.
    #[test]
    fn what_changes_the_target_between_the_two_steps_of_a_switch_is_noticed() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        for (to, changed) in [("elsewhere", false), ("main", true)] {
            let (check, moving) = checked(host, &path, to);
            check.unwrap();
            if changed {
                let by_hand = "INSERT INTO model_work VALUES (UNHEX(REPEAT('1', 32)))";
                lock(&host.inner.open)[0].run_on_branch(to, by_hand).unwrap();
            }
            assert!(matches!(moved(moving), Ok(Switched::Moved(_))));
            let said = lock(&host.inner.open)[0].check_outside();
            assert_eq!(matches!(said, Err(archforge_project::Error::ChangedOutside)), changed, "{to}: {said:?}");
        }
    }

    /// A switch writes nothing to the model of the branch it leaves, so a change from outside there stops it
    /// only while work waits to be written. Coming back takes over what is there.
    #[test]
    fn a_switch_leaves_a_change_from_outside_where_it_is() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let outside = || matches!(lock(&host.inner.open)[0].check_outside(), Err(archforge_project::Error::ChangedOutside));
        let stored = || lock(&host.inner.open)[0].first_on_branch("main", "SELECT DOLT_HASHOF_DB('WORKING')").unwrap();
        lock(&host.inner.open)[0].run_on_branch("main", "UPDATE er_schema SET name = 'By hand' WHERE name = 'b'").unwrap();
        let there = stored();
        host.write(&path, model("c"));
        assert!(matches!(switch_to(host, &path, "elsewhere"), Err(SwitchError::Unwritten(_))));
        assert!(host.writing(&path).pending && on(host) == "main", "the work waits");
        let (done, dropped) = channel();
        writer(&host.inner).send(Job::Drop(path.clone(), done)).unwrap();
        dropped.recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(matches!(switch_to(host, &path, "elsewhere"), Ok(Switched::Moved(_))));
        assert!(stored() == there && !outside(), "nothing was written to it, and this branch is as it was read");
        assert!(matches!(switch_to(host, &path, "main"), Ok(Switched::Moved(_))));
        assert!(!outside(), "it goes by what it shows now");
        host.write(&path, model("c"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
    }

    /// Work that was stored is not lost with a change of the branch after a save was refused: the window hands it
    /// over once more, and it waits for what came in to be taken back.
    #[test]
    fn work_handed_over_again_after_a_refused_save_stops_a_switch() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
        host.write(&path, model("c"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        run("UPDATE er_schema SET name = 'By hand' WHERE name = 'c'");
        assert_eq!(saved(host, &path), Err(SaveError::ChangedOutside));
        host.write(&path, model("c"));
        for _ in 0..2 {
            let refused = switch_to(host, &path, "elsewhere");
            assert!(matches!(refused, Err(SwitchError::Unwritten(WriteError::ChangedOutside))), "{refused:?}");
        }
        assert_eq!((on(host), host.writing(&path).pending), ("main".to_string(), true));
        run("UPDATE er_schema SET name = 'c' WHERE name = 'By hand'");
        assert!(matches!(switch_to(host, &path, "elsewhere"), Ok(Switched::Moved(_))));
        assert!(matches!(switch_to(host, &path, "main"), Ok(Switched::Moved(rows)) if *rows == model("c")), "the work is there");
    }

    /// Work that could not be written is let go of for a branch that holds it only when a change from outside was
    /// known before the switch: the person was told then what becomes of the work. Otherwise the switch stops with
    /// what the write says, before it reads the target. Where nothing is let go of, a target that cannot be read
    /// says why itself.
    #[test]
    fn a_switch_lets_work_go_only_when_the_change_was_known_before() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let run = |branch: &str, statement: &str| lock(&host.inner.open)[0].run_on_branch(branch, statement).unwrap();
        run("main", "CALL DOLT_BRANCH('same')");
        run("elsewhere", "CALL DOLT_MERGE('--no-commit', '--no-ff', 'main')");
        host.write(&path, model("c"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        // Taking the edit back leaves what `same` holds; the switch comes before the timer writes it.
        let undone = |name: &str| {
            let release = hold_the_writer(host, &path);
            host.write(&path, model("b"));
            let asked = host.switch_branch(&path, branch(name));
            drop(release);
            asked.recv_timeout(Duration::from_secs(60)).expect("the switch answers")
        };
        let stays = || assert_eq!((on(host), host.writing(&path).pending), ("main".to_string(), true));
        for name in ["same", "elsewhere"] {
            lock(&host.inner.restore_faults).push(Fault::WriteBack);
            let refused = undone(name);
            assert!(matches!(&refused, Err(SwitchError::Unwritten(WriteError::Failed(why))) if why == "a test refused"), "{name}: {refused:?}");
            stays();
        }
        run("main", "UPDATE er_schema SET description = 'By hand' WHERE name = 'c'");
        // The work before it failed for another reason, so this is still the first word of the change.
        for name in ["elsewhere", "same"] {
            let refused = undone(name);
            assert!(matches!(refused, Err(SwitchError::Unwritten(WriteError::ChangedOutside))), "{name}: {refused:?}");
            stays();
            // As on a project that nothing has found it in yet.
            lock(&host.inner.writing).get_mut(&path).unwrap().error = None;
        }
        assert!(matches!(undone("elsewhere"), Err(SwitchError::Unwritten(WriteError::ChangedOutside))));
        let refused = undone("elsewhere");
        assert!(matches!(refused, Err(SwitchError::Checks(archforge_project::Error::MergeUnfinished { .. }))), "{refused:?}");
        stays();
        assert!(matches!(undone("same"), Ok(Switched::Moved(rows)) if *rows == model("b")));
        assert_eq!((on(host), host.writing(&path)), ("same".to_string(), Writing::default()));
    }

    /// The order of a list is work as well, also where UML gives it no meaning: an object's classifiers are shown in
    /// it. So a branch that has them in the old order does not hold them turned round, and a new branch does.
    #[test]
    fn a_branch_with_another_order_does_not_hold_the_work() {
        let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", counted_ids()).unwrap();
        let mut run = |name: &str, params| s.execute(name, &params).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let package = run("uml.package.add", serde_json::json!({ "name": "p" }));
        let [a, b] = ["A", "B"].map(|name| run("uml.class.add", serde_json::json!({ "package": package, "name": name })));
        let object = run("uml.object.add", serde_json::json!({ "package": package, "name": "o", "classifiers": [a, b] }));
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let rows = |s: &archforge_notations::Session| archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
        let first = rows(&s);
        s.execute("uml.object.set", &serde_json::json!({ "object": object, "classifiers": [b, a] })).unwrap();
        let turned = rows(&s);
        assert!(!same_model(&first, &turned) && same_model(&turned, &turned));

        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, first);
        assert_eq!(saved(host, &path), Ok(true));
        let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
        run("CALL DOLT_BRANCH('same')");
        run("UPDATE uml_class SET is_abstract = 1 WHERE name = 'A'");
        host.write(&path, turned.clone());
        assert!(host.flush_for_test(&path).is_err());
        assert!(matches!(switch_to(host, &path, "same"), Err(SwitchError::Unwritten(WriteError::ChangedOutside))));
        assert_eq!((on(host), host.writing(&path).pending), ("main".to_string(), true));
        let made = host.create_branch_from_work(&path, branch("turned")).recv_timeout(Duration::from_secs(60)).unwrap();
        assert_eq!(made, Ok(BranchCreated::Listed));
        assert!(matches!(switch_to(host, &path, "turned"), Ok(Switched::Moved(rows)) if *rows == turned));
    }

    /// New branch… beside a change from outside takes the work that could not be written: the switch there goes
    /// through, and the new branch is written as any other. What was changed stays as it is. The work waits
    /// until then, for any other switch and for a save here, and newer work that comes in before the switch
    /// stops it, until a new branch takes that too.
    #[test]
    fn a_new_branch_takes_the_work_away_from_a_change_from_outside() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let shape = schema(&host.inner).unwrap();
        let outside = Some(WriteError::ChangedOutside);
        let make = |name: &str| host.create_branch_from_work(&path, branch(name)).recv_timeout(Duration::from_secs(60)).unwrap();
        let stored = || lock(&host.inner.open)[0].first_on_branch("main", "SELECT DOLT_HASHOF_DB('WORKING')").unwrap();
        // Handed over once more, work that is saved stays saved.
        host.write(&path, model("b"));
        assert_eq!(make("usual"), Ok(BranchCreated::Listed));
        assert!(!unsaved(host));

        let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
        run("UPDATE er_schema SET name = 'By hand' WHERE name = 'b'");
        host.write(&path, model("a"));
        assert_eq!(make("stayed"), Ok(BranchCreated::Listed));
        run("UPDATE er_schema SET name = 'b' WHERE name = 'By hand'");
        assert_eq!(saved(host, &path), Ok(true), "it never got there, and the change was taken back");
        assert_eq!((work(host), unsaved(host), host.writing(&path)), (model("a"), false, Writing::default()));

        run("UPDATE er_schema SET name = 'By hand' WHERE name = 'a'");
        let there = stored();
        let refused = make("none");
        assert_eq!(refused, Err(CreateBranchError::Creation(BranchCreationError::ChangedOutside)), "the work is not what is read there");
        assert!(matches!(not_made(refused.unwrap_err()), BranchRefused::Moved));
        assert_eq!(host.writing(&path), Writing { pending: false, error: outside.clone() });
        host.write(&path, model("c"));
        assert_eq!(saved(host, &path), Err(SaveError::ChangedOutside));
        assert_eq!(host.writing(&path), Writing { pending: true, error: outside.clone() });
        assert_eq!(make("kept"), Ok(BranchCreated::Listed));
        assert_eq!(host.writing(&path), Writing { pending: true, error: outside });
        // At the first step already, before the window has gone anywhere, and at the move.
        let refused = |name: &str| {
            let check = checked(host, &path, name).0.unwrap_err();
            for refused in [check, switch_to(host, &path, name).unwrap_err()] {
                assert!(matches!(refused, SwitchError::Unwritten(WriteError::ChangedOutside)), "{name}: {refused:?}");
                assert_eq!(refused.words(), WriteError::ChangedOutside.words());
            }
        };
        refused("elsewhere");
        // What counts is what a branch holds. Once the new one is gone, another one may get its name without
        // having the work, and under another name it still has it.
        host.delete_branch(&path, branch("kept")).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        let first = version(host, 1);
        assert_eq!(host.create_branch(&path, branch("kept"), first).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(BranchCreated::Listed));
        refused("kept");
        assert_eq!(make("renamed"), Ok(BranchCreated::Listed));
        host.rename_branch(&path, branch("renamed"), branch("away")).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        host.rename_branch(&path, branch("elsewhere"), branch("renamed")).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        refused("renamed");
        // The window hands the work over once more as it leaves.
        host.write(&path, model("c"));
        let (check, moving) = checked(host, &path, "away");
        assert_eq!(check.unwrap(), CheckedBranch { rows: Arc::new(model("c")), unsaved: true });
        // Somebody takes the work back there, before the move and before the next check.
        let on_away = |statement: &str| lock(&host.inner.open)[0].run_on_branch("away", statement).unwrap();
        on_away("UPDATE er_schema SET name = 'By hand' WHERE name = 'c'");
        assert!(matches!(moved(moving), Err(SwitchError::Unwritten(WriteError::ChangedOutside))));
        refused("away");
        assert_eq!((on(host), host.writing(&path).pending), ("main".to_string(), true), "the work goes on waiting");
        on_away("UPDATE er_schema SET name = 'c' WHERE name = 'By hand'");
        checked(host, &path, "away").0.unwrap();
        assert_eq!(make("before"), Ok(BranchCreated::Listed));
        host.write(&path, model("d"));
        refused("before");
        assert_eq!(make("newer"), Ok(BranchCreated::Listed));
        for (name, rows) in [("away", model("c")), ("before", model("c")), ("newer", model("d"))] {
            assert_eq!(lock(&host.inner.open)[0].check_branch(&branch(name), &shape).unwrap(), rows, "{name}");
        }
        assert!(matches!(switch_to(host, &path, "newer"), Ok(Switched::Moved(_))));
        assert_eq!(host.writing(&path), Writing::default(), "it is another branch now");
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert_eq!(work(host), model("d"), "nothing was waiting for it");
        assert_eq!(saved(host, &path), Ok(true));
        assert_eq!(stored(), there, "and the branch it left is as it was changed");
    }

    /// Whatever finds a change from outside tells the window, which says it until a write, a save, a restore
    /// or Don't save goes through again. The work stays on screen, and Close without writing closes the project and
    /// touches nothing.
    #[test]
    fn the_window_is_told_of_a_change_from_outside_until_it_is_taken_back() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
        let old = version(host, 1);
        let writes = |rows: Rows| {
            host.write(&path, rows);
            host.flush_for_test(&path).is_ok()
        };
        let discards = || {
            let (reply, answer) = channel();
            writer(&host.inner).send(Job::Discard(path.clone(), Arc::new(AtomicBool::new(false)), reply)).unwrap();
            answer.recv_timeout(Duration::from_secs(60)).unwrap().is_ok()
        };
        let tries: [(&str, &dyn Fn() -> bool, bool); 4] = [
            ("a save", &|| saved(host, &path).is_ok(), false),
            ("a write", &|| writes(model("d")), true),
            ("a restore", &|| restore_of(host, &path, &old).is_ok(), false),
            ("Don't save", &discards, false),
        ];
        for (what, goes, waits) in tries {
            assert!(writes(model("c")), "{what}");
            run("INSERT INTO model_work VALUES (UNHEX(REPEAT('1', 32)))");
            assert_eq!(host.writing(&path), Writing::default(), "{what}: nothing has looked yet");
            for _ in 0..2 {
                assert!(!goes(), "{what} is refused");
                assert_eq!(host.writing(&path), Writing { pending: waits, error: Some(WriteError::ChangedOutside) }, "{what}");
            }
            run("DELETE FROM model_work WHERE mark = UNHEX(REPEAT('1', 32))");
            assert!(goes(), "{what} goes through once that is taken back");
            assert_eq!(host.writing(&path), Writing::default(), "{what}");
        }
        assert!(writes(model("e")));
        run("UPDATE er_schema SET name = 'By hand' WHERE name = 'e'");
        assert!(!writes(model("f")));
        assert_eq!(host.close(&path).recv_timeout(Duration::from_secs(60)).unwrap().map_err(|_| ()), Err(()), "a usual closing is refused");
        let there = |host: &Projects| lock(&host.inner.open)[0].first_on_branch("main", "SELECT DOLT_HASHOF_DB('WORKING')").unwrap();
        let before = there(host);
        assert_eq!(host.close_without_writing(&path).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
        wait(&host.open(&path)).unwrap();
        assert_eq!(there(host), before, "what was changed is there, and nothing of the last edit");
    }

    /// Nothing Archforge does itself is a change from outside to it, so a new branch starts at the newest version.
    #[test]
    fn nothing_archforge_does_is_a_change_from_outside() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let fine = |what: &str| {
            let looked = lock(&host.inner.open)[0].check_outside();
            assert!(looked.is_ok(), "{what}: {looked:?}");
        };
        let writes = |rows: Rows, what: &str| {
            host.write(&path, rows);
            assert_eq!(host.flush_for_test(&path), Ok(()), "{what}");
            fine(what);
        };
        let chat = |n: u8, what: &str| {
            let id = |of: u8| archforge_mof::Uuid::v7(1_762_400_000_000, [n * 8 + of; 10]);
            let new = archforge_project::NewChat {
                id: id(1),
                origin: format!("Chat {n}"),
                title: "T".into(),
                provider: archforge_project::Provider::Codex,
                model: "m".into(),
                created_by: "t".into(),
                now: now(),
            };
            let turn = archforge_project::NewTurn { id: id(2), chat: id(1), model: "m".into(), allow_changes: true, now: now() };
            let asked = archforge_project::NewQuestion { id: id(3), body: "Q".into(), anchors: Vec::new() };
            let kept = on_writer(&host.inner, &path, move |p| {
                let keys = archforge_secrets::MemoryStore::new();
                let steps = p.create_chat(&new, &keys).and_then(|_| p.start_turn(&turn, &asked, &keys)).and_then(|_| p.commit_chats());
                steps.map_err(|e| e.to_string())
            });
            assert_eq!(kept.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(true), "{what}");
            fine(what);
        };
        writes(model("c"), "an edit");
        writes(model("b"), "its undo");
        writes(structure_diagram(), "an edit with new tables");
        chat(1, "a conversation beside unsaved work");
        assert_eq!(saved(host, &path), Ok(true));
        fine("a save");
        assert_eq!(saved(host, &path), Ok(false));
        fine("a save of nothing");
        chat(2, "a conversation beside a save");
        writes(model("c"), "tables that go");
        assert!(matches!(restore_of(host, &path, &version(host, 0)), Ok(Restored::Version { kept_work: true })));
        fine("a restore");
        assert!(matches!(switch_to(host, &path, "elsewhere"), Ok(Switched::Moved(_))));
        fine("a switch");
        writes(model("d"), "an edit on another branch");
        assert!(matches!(switch_to(host, &path, "main"), Ok(Switched::Moved(_))));
        fine("the switch back");
        writes(model("e"), "an edit after it");
        chat(3, "a conversation beside that");
        assert_eq!(host.create_branch_from_work(&path, branch("more")).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(BranchCreated::Listed));
        let first = |on: &str, query: &str| lock(&host.inner.open)[0].first_on_branch(on, query).unwrap();
        assert_eq!(first("more", "SELECT parents FROM dolt_log('--parents', '-n', '1')"), first("main", "SELECT HASHOF('HEAD')"));
        fine("a new branch");
        let undone = on_writer(&host.inner, &path, |p| p.discard(&now()).map_err(|e| e.to_string()));
        assert_eq!(undone.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
        fine("Don't save");
        writes(model("f"), "an edit after that");
        assert_eq!(saved(host, &path), Ok(true));
        fine("a save after that");
    }

    /// The branch the project is on, in any case, is refused before anything is written: what
    /// waits is still unwritten by the job right behind the check, ahead of any timer.
    #[test]
    fn a_switch_to_the_branch_in_use_is_refused_before_anything_is_written() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (before, was, shape) = (host.generation_of(&path), work(host), schema(&host.inner).unwrap());
        let release = hold_the_writer(host, &path);
        host.write(&path, model("c"));
        let SwitchSteps { check, moving: _moving } = host.start_switch(&path, branch("MAIN")).unwrap();
        let behind = on_writer(&host.inner, &path, move |p| p.read_model(&shape).map_err(|e| e.to_string()));
        drop(release);
        let check = check.recv_timeout(Duration::from_secs(60)).expect("the check answers");
        assert!(matches!(check, Err(SwitchError::AlreadyOnIt)), "{check:?}");
        assert_eq!(behind.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(was), "nothing was written yet");
        still_on_main(host, &path, before);
    }

    /// A failed check leaves the project where it was, and the switch can be asked for again.
    #[test]
    fn a_failed_check_leaves_the_project_on_its_branch() {
        use archforge_project::Error;
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let before = host.generation_of(&path);
        let (check, moving) = checked(host, &path, "scripted");
        assert!(matches!(check, Err(SwitchError::Checks(Error::Scripted { .. }))), "{check:?}");
        let why = check.unwrap_err();
        assert!(why.words().contains(&why.to_string()), "the words carry the reason: {why}");
        still_on_main(host, &path, before);
        drop(moving);
        let (check, _moving) = checked(host, &path, "elsewhere");
        assert!(check.is_ok(), "{check:?}");
    }

    /// A second request between the steps is refused for as long as the first holds, and goes
    /// through once its move has ended or been dropped. Another project's switch is no reason.
    #[test]
    fn a_second_switch_is_refused_while_the_first_is_under_way() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (_, first) = checked(host, &path, "elsewhere");
        assert!(matches!(host.start_switch(&path, branch("scripted")), Err(SwitchError::UnderWay)));
        assert!(host.start_switch(&sandbox.base.join("nowhere"), branch("x")).is_ok(), "another project's");
        let (running, started) = channel();
        let (go_on, hold) = channel::<()>();
        *lock(&host.inner.before_move) = Some(Box::new(move || {
            let _ = running.send(());
            let _ = hold.recv_timeout(Duration::from_secs(30));
        }));
        let reply = first.run();
        started.recv_timeout(Duration::from_secs(60)).expect("the move is under way");
        assert!(matches!(host.start_switch(&path, branch("scripted")), Err(SwitchError::UnderWay)), "during the move");
        drop(go_on);
        assert!(matches!(reply.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(Switched::Moved(_))));
        let (_, second) = checked(host, &path, "main");
        assert!(matches!(host.start_switch(&path, branch("elsewhere")), Err(SwitchError::UnderWay)));
        drop(second);
        let (check, _third) = checked(host, &path, "main");
        assert!(check.is_ok(), "{check:?}");
    }

    /// Between the steps a change of generation, or a close and reopen by either route, refuses the
    /// move by its reason, and nothing moves.
    #[test]
    fn a_move_from_before_a_change_between_the_steps_is_refused() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (_, moving) = checked(host, &path, "elsewhere");
        switched(&host.inner, &path);
        let before = host.generation_of(&path);
        assert!(matches!(moved(moving), Err(SwitchError::BranchChanged)));
        still_on_main(host, &path, before);
        for closing in closing_routes() {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let (_, moving) = checked(host, &path, "elsewhere");
            assert_eq!(closing(host, &path).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
            wait(&host.open(&path)).unwrap();
            let before = host.generation_of(&path);
            assert!(matches!(moved(moving), Err(SwitchError::Reopened)));
            still_on_main(host, &path, before);
        }
    }

    /// A check asked for before the project closed or its generation moved is refused too.
    #[test]
    fn a_check_from_before_a_change_is_refused_by_its_reason() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let release = hold_the_writer(host, &path);
        let SwitchSteps { check, .. } = host.start_switch(&path, branch("elsewhere")).unwrap();
        switched(&host.inner, &path);
        drop(release);
        assert!(matches!(check.recv_timeout(Duration::from_secs(60)).unwrap(), Err(SwitchError::BranchChanged)));
        let (generation, instance) = (host.generation_of(&path), instance_of(&host.inner, &path));
        let (mut waiting, mut failed) = (BTreeMap::new(), false);
        let stale = check_switch(
            &host.inner,
            &path,
            &branch("elsewhere"),
            (generation, instance.wrapping_sub(1)),
            &Shown::default(),
            &mut waiting,
            &mut failed,
        );
        assert!(matches!(stale, Err(SwitchError::Reopened)), "{stale:?}");
        let both = check_switch(
            &host.inner,
            &path,
            &branch("elsewhere"),
            (generation.wrapping_sub(1), instance.wrapping_sub(1)),
            &Shown::default(),
            &mut waiting,
            &mut failed,
        );
        assert!(matches!(both, Err(SwitchError::Reopened)), "a close is the reason that outlasts the rest: {both:?}");
    }

    /// A switch whose check has answered within the real limit, its move left with `limit`: the
    /// check does real work on the writer, which a short limit must not bound.
    fn checked_within(host: &Projects, path: &Path, limit: Duration) -> SwitchMove {
        let SwitchSteps { check, mut moving } = host.start_switch(path, branch("elsewhere")).unwrap();
        check.recv_timeout(Duration::from_secs(60)).expect("the check answers").expect("the check passes");
        moving.limit = limit;
        moving
    }

    /// A check that gets no answer in time says so by its reason, and the project stays.
    #[test]
    fn a_check_with_no_answer_in_time_says_so() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let before = host.generation_of(&path);
        let release = hold_the_writer(host, &path);
        let SwitchSteps { check, moving } = host.start_switch_within(&path, branch("elsewhere"), Duration::from_millis(20)).unwrap();
        let check = check.recv_timeout(Duration::from_secs(60)).expect("the wait answers");
        assert!(matches!(check, Err(SwitchError::NoAnswer)), "{check:?}");
        drop((moving, release));
        no_thread_left(host);
        still_on_main(host, &path, before);
    }

    /// A move not started when the limit passes never runs: the wait's claim stops the writer, the
    /// answer is a plain failure in words, and the switch can be asked for again.
    #[test]
    fn a_move_given_up_on_before_it_starts_never_runs() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let before = host.generation_of(&path);
        let moving = checked_within(host, &path, Duration::from_millis(20));
        let release = hold_the_writer(host, &path);
        let ReplacementJob { run, read_back } = moving.into_job();
        let answer = run().recv_timeout(Duration::from_secs(60)).expect("the wait answers");
        assert!(matches!(answer, Err(JobFailure::Failed(_))), "a plain failure");
        drop((release, read_back));
        assert_eq!(host.on_writer(&path, |_| Ok(())).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()), "the writer went past the job");
        still_on_main(host, &path, before);
        assert!(checked(host, &path, "elsewhere").0.is_ok(), "the claim was released");
    }

    /// A move that started and whose wait ended, as it does at the limit or an exit, cannot be told:
    /// its answer is unclear, the read-back says it cannot tell until the writer has finished, and
    /// then finds where it went. The wait is ended by the exit flag once the writer holds the move,
    /// as a short limit could pass before the writer reached it. The move is held until the test
    /// lets it go, and the probe of the writer is queued while it is held, so that neither depends
    /// on how fast a loaded machine runs either thread.
    #[test]
    fn a_move_past_its_wait_is_read_back_only_once_the_writer_has_finished() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let moving = checked_within(host, &path, RESTORE_LIMIT);
        let (running, started) = channel();
        let (go_on, hold) = channel::<()>();
        *lock(&host.inner.before_move) = Some(Box::new(move || {
            let _ = running.send(());
            // Until the test lets go, or drops `go_on` as it fails.
            let _ = hold.recv();
        }));
        let ReplacementJob { run, read_back } = moving.into_job();
        let answer = run();
        started.recv_timeout(Duration::from_secs(60)).expect("the move is under way");
        host.inner.cancel.store(true, Ordering::SeqCst);
        let answer = answer.recv_timeout(Duration::from_secs(60)).expect("the wait answers");
        host.inner.cancel.store(false, Ordering::SeqCst);
        assert!(matches!(answer, Err(JobFailure::Unclear)), "unclear");
        let watch = lock(&host.inner.switches).get(&path).and_then(std::sync::Weak::upgrade).expect("still under way");
        let told = host.read_back_switch(&path, branch("elsewhere"), watch).recv_timeout(Duration::from_secs(60));
        assert!(matches!(told, Ok(Err(_))), "an answer, and not while the writer still runs it: {told:?}");
        // Asked for while the move is held, the probe carries the generation from before it, and
        // is refused by the generation the move changed: the writer has got past the move.
        let probe = host.on_writer(&path, |_| Ok(()));
        drop(go_on);
        let probe = probe.recv_timeout(Duration::from_secs(60)).expect("the writer finished the move");
        assert!(probe.is_err(), "the probe queued behind the move ran on the generation it was asked with: {probe:?}");
        assert_eq!(on(host), "elsewhere");
        let told = read_back().recv_timeout(Duration::from_secs(60)).expect("the read-back answers");
        assert_eq!(told, Ok(true), "the read-back finds the move");
    }

    /// A finished move that stayed reads back as not moved; and the branch is read after the job is
    /// known finished, so one finishing during the read-back is not mistaken for one that stayed.
    #[test]
    fn a_switch_read_back_reads_whether_it_finished_first() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let target = branch("elsewhere");
        let finished = Arc::new(JobWatch::default());
        finished.finished.store(true, Ordering::SeqCst);
        assert_eq!(host.read_back_switch(&path, target.clone(), finished).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(false));
        let unfinished = Arc::new(JobWatch::default());
        let late = unfinished.clone();
        *lock(&host.inner.before_move) = Some(Box::new(move || late.finished.store(true, Ordering::SeqCst)));
        let told = host.read_back_switch(&path, target, unfinished).recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(told.is_err(), "unfinished when first looked at: {told:?}");
    }

    /// Each reason is worded through the catalogue and only a switch that happened is no failure.
    #[test]
    fn a_switchs_reasons_are_worded() {
        use archforge_ui_egui::i18n::set_language;
        let reasons = || {
            let words = |e: SwitchError| e.words();
            [
                words(SwitchError::AlreadyOnIt),
                words(SwitchError::NoAnswer),
                words(SwitchError::BranchChanged),
                words(SwitchError::Reopened),
                words(SwitchError::UnderWay),
                words(SwitchError::NotOpen),
                words(SwitchError::Unwritten(WriteError::Failed("w".to_string()))),
                words(SwitchError::Failed("reason".to_string())),
                words(SwitchError::UnsupportedKinds { kinds: vec!["uml.class".into()], accepted: vec![archforge_er::DIAGRAM_KIND] }),
            ]
        };
        let english = reasons();
        set_language("de");
        let german = reasons();
        set_language("en");
        assert!(english.iter().zip(&german).all(|(en, de)| en != de && !de.is_empty()), "{german:?}");
        assert!(german[7].contains("reason"), "the reason is told");
        assert_eq!(english[2], english[5], "one wording for changed or busy");
        assert_ne!(english[0], english[1]);
        assert_ne!(english[6], english[1]);
        assert!(german[8].contains("uml.class"), "the kinds are named as stored");
        let refused = SwitchError::UnsupportedKinds { kinds: vec![String::new(), "a, b".into()], accepted: vec![archforge_er::DIAGRAM_KIND] };
        assert_eq!(refused.to_string(), "the branch holds diagrams of kinds no notation knows: \"\", \"a, b\"; the kinds known are er");
        assert!(matches!(switch_answer(Ok(Switched::AlreadyThere)), Ok(())));
        assert!(matches!(switch_answer(Err(SwitchError::NoAnswer)), Err(JobFailure::Failed(_))));
    }

    /// What the window starts, on the real writer: the check, the move, and refusals in words.
    #[test]
    fn the_windows_switch_forwards_the_check_and_moves() {
        let wait = Duration::from_secs(60);
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let there = |name: &str| host.begin_branch_switch(&path, name.to_string());
        host.write(&path, model("c"));
        let BranchSwitch { read, unsaved, job } = there("elsewhere").unwrap();
        assert_eq!(read.recv_timeout(wait).unwrap(), Ok(Arc::new(model("a"))));
        assert!(!unsaved.load(Ordering::SeqCst));
        let ReplacementJob { run, read_back } = job;
        assert!(matches!(run().recv_timeout(wait).unwrap(), Ok(())));
        drop(read_back);
        assert_eq!(on(host), "elsewhere");
        let same = there("ELSEWHERE").unwrap();
        assert_eq!(same.read.recv_timeout(wait).unwrap(), Err(SwitchError::AlreadyOnIt.words().into()));
        drop(same);
        let back = there("main").unwrap();
        assert!(back.read.recv_timeout(wait).unwrap().is_ok() && back.unsaved.load(Ordering::SeqCst), "main holds unsaved work");
        assert_eq!(there("scripted").err(), Some(SwitchError::UnderWay.words()));
    }

    /// A close asked for while either step runs on the writer waits for it: the step ends as it
    /// would have, and only then does the project close.
    #[test]
    fn a_close_during_either_step_waits_for_it() {
        for step in ["check", "move"] {
            let (sandbox, path) = branched();
            let host = sandbox.host.clone();
            let (running, started) = channel();
            let (go_on, hold) = channel::<()>();
            let held: Box<dyn FnOnce() + Send> = Box::new(move || {
                let _ = running.send(());
                let _ = hold.recv_timeout(Duration::from_secs(30));
            });
            let (answer, closing) = if step == "check" {
                *lock(&host.inner.before_move) = Some(held);
                let SwitchSteps { check, moving } = host.start_switch(&path, branch("elsewhere")).unwrap();
                started.recv_timeout(Duration::from_secs(60)).expect("the check is under way");
                let closing = host.close(&path);
                assert!(closing.recv_timeout(Duration::from_millis(300)).is_err(), "the close waits for the check");
                drop(go_on);
                let answer = check.recv_timeout(Duration::from_secs(60)).unwrap().map(|_| ());
                drop(moving);
                (answer, closing)
            } else {
                let (check, moving) = checked(&host, &path, "elsewhere");
                assert!(check.is_ok());
                *lock(&host.inner.before_move) = Some(held);
                let reply = moving.run();
                started.recv_timeout(Duration::from_secs(60)).expect("the move is under way");
                let closing = host.close(&path);
                assert!(closing.recv_timeout(Duration::from_millis(300)).is_err(), "the close waits for the move");
                drop(go_on);
                (reply.recv_timeout(Duration::from_secs(60)).unwrap().map(|_| ()), closing)
            };
            assert!(answer.is_ok(), "{step}: the step finished with the project open: {answer:?}");
            assert_eq!(closing.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()), "{step}");
        }
    }

    /// A switch that stopped before it tried to write leaves the writer's timer running: rows queued
    /// just ahead of it, so no timer got to them first, are written with no further job.
    #[test]
    fn a_switch_that_wrote_nothing_leaves_the_rows_to_the_timer() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let nowhere = sandbox.base.join("nowhere");
        let timed_after = |name: &str, ask: &dyn Fn() -> Receiver<Result<Switched, SwitchError>>| {
            let release = hold_the_writer(host, &path);
            host.write(&path, model(name));
            let asked = ask();
            drop(release);
            let answer = asked.recv_timeout(Duration::from_secs(60)).expect("the switch answers");
            let deadline = Instant::now() + Duration::from_secs(30);
            while host.writing(&path).pending {
                assert!(Instant::now() < deadline, "{name}: the rows are still waiting after {answer:?}");
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(lock(&host.inner.open)[0].check_branch(&branch("main"), &schema(&host.inner).unwrap()).unwrap(), model(name));
            answer
        };
        assert!(matches!(timed_after("c", &|| host.switch_branch(&path, branch("MAIN"))), Ok(Switched::AlreadyThere)));
        assert!(matches!(timed_after("d", &|| host.switch_branch(&nowhere, branch("elsewhere"))), Err(SwitchError::NotOpen)));
        let stale = || {
            let asked = host.switch_branch(&nowhere, branch("elsewhere"));
            switched(&host.inner, &nowhere);
            asked
        };
        assert!(matches!(timed_after("e", &stale), Err(SwitchError::BranchChanged)));
        host.inner.fail_schema.store(true, Ordering::SeqCst);
        assert!(matches!(timed_after("f", &|| host.switch_branch(&path, branch("elsewhere"))), Err(SwitchError::Failed(_))));
        assert_eq!(on(host), "main");
    }

    /// A switch whose write failed leaves the writer waiting for the next change, as any failed
    /// write does (each retry would record its error again), and a later early stop leaves that.
    #[test]
    fn a_switch_whose_write_failed_stops_the_timer() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let mut broken = model("c");
        broken.tables.iter_mut().find(|t| !t.is_empty()).unwrap()[0].clear();
        let release = hold_the_writer(host, &path);
        host.write(&path, broken);
        let asked = host.switch_branch(&path, branch("elsewhere"));
        drop(release);
        assert!(matches!(asked.recv_timeout(Duration::from_secs(60)).unwrap(), Err(SwitchError::Unwritten(_))));
        assert_eq!(switch_to(host, &path, "main").unwrap(), Switched::AlreadyThere);
        lock(&host.inner.writing).get_mut(&path).unwrap().error = None;
        std::thread::sleep(SETTLE * 4);
        assert_eq!(host.writing(&path).error, None, "no timer after a failed write");
        host.write(&path, model("b"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
    }

    /// Leaves a creation record in the project folder, as a stop would.
    fn stopped_creation(path: &Path, branch: &str, source: &str, start: &str) {
        std::fs::write(path.join(".creating-branch"), format!("archforge branch creation 1\nbranch {branch}\nsource {source}\nstart {start}\n"))
            .unwrap();
    }

    /// Whether the project has a branch of exactly this name.
    fn has_branch(project: &Project, name: &str) -> bool {
        project.branches(50).unwrap().listed.iter().any(|b| b.name == name)
    }

    /// Opening cleans up after a creation that stopped, before the project is used.
    #[test]
    fn opening_cleans_up_a_creation_that_stopped() {
        let (sandbox, path) = branched();
        let start = lock(&sandbox.host.inner.open)[0].head_of("main").unwrap();
        lock(&sandbox.host.inner.open)[0].run_on_branch("main", "CALL DOLT_BRANCH('halfway')").unwrap();
        stopped_creation(&path, "halfway", "main", &start);
        close(&sandbox.host, &path).unwrap();
        wait(&sandbox.host.open(&path)).unwrap();
        assert!(!has_branch(&lock(&sandbox.host.inner.open)[0], "halfway"));
        assert!(!path.join(".creating-branch").exists());
    }

    /// On a real server, with the head and the delete real: only a branch still at its start goes.
    #[test]
    fn recovery_deletes_only_a_branch_still_at_its_start() {
        use archforge_project::CreationRecovery::{Deleted, Finished, NoBranch, NoRecord, Protected};
        let (sandbox, path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        let start = project.head_of("main").unwrap();
        let on_branch = |name: &str, statement: &str| project.run_on_branch(name, statement).unwrap();
        let made = |name: &str| on_branch("main", &format!("CALL DOLT_BRANCH('{name}')"));
        let recover = |name: &str, source: &str| {
            stopped_creation(&path, name, source, &start);
            project.recover_creation()
        };
        // Stopped before the branch was made, and after it, with rows the delete does not warn of.
        assert_eq!(recover("notmade", "main"), NoBranch(branch("notmade")));
        made("halfway");
        on_branch("halfway", "CREATE TABLE unsaved (a INT PRIMARY KEY)");
        assert_eq!(recover("halfway", "main"), Deleted(branch("halfway")));
        assert!(!has_branch(project, "halfway"));
        assert_eq!(project.recover_creation(), NoRecord, "the record went");
        // Made from a branch that is not merged anywhere, which only a forced delete can remove.
        made("topic");
        on_branch("topic", "CALL DOLT_COMMIT('--allow-empty', '-m', 't', '--author', 'A Person <a@person>')");
        on_branch("topic", "CALL DOLT_BRANCH('fromtopic')");
        stopped_creation(&path, "fromtopic", "topic", &project.head_of("topic").unwrap());
        assert_eq!(project.recover_creation(), Deleted(branch("fromtopic")));
        // A record that came back: a later Save or the chat commit that finishes a creation.
        for (name, author) in [("saved", "A Person <a@person>"), ("chatted", archforge_project::CHAT_AUTHOR)] {
            made(name);
            on_branch(name, &format!("CALL DOLT_COMMIT('--allow-empty', '-m', 'm', '--author', '{author}')"));
            assert_eq!(recover(name, "main"), Finished(branch(name)));
            assert!(has_branch(project, name));
        }
        // A name that differs only in case reaches no branch; protected names stay in any case.
        made("cased");
        assert_eq!(recover("CASED", "main"), NoBranch(branch("CASED")));
        assert!(has_branch(project, "cased"));
        assert_eq!(recover("MAIN", "main"), Protected(branch("MAIN")));
        made("opening");
        project.set_current_branch(branch("OPENING"));
        assert_eq!(recover("opening", "main"), Protected(branch("opening")));
        project.set_current_branch(branch("main"));
        assert!(has_branch(project, "opening") && has_branch(project, "main"));
    }

    /// How many rows `table` holds on `branch`.
    fn rows_on(project: &Project, branch: &str, table: &str) -> u64 {
        project.first_on_branch(branch, &format!("SELECT CAST(COUNT(*) AS CHAR) FROM `{table}`")).unwrap().parse().unwrap()
    }

    /// A new branch has no conversations and the version's model, whatever was inherited, and its
    /// one chat commit is not a version; the branch it came from is untouched.
    #[test]
    fn a_new_branch_starts_at_the_version_with_no_conversations() {
        let (sandbox, path) = branched();
        undone_since_the_save(&sandbox.host, &path);
        assert_eq!(sandbox.host.flush_for_test(&path), Ok(()));
        let schema = schema(&sandbox.host.inner).unwrap();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        let (held, old) = (project.head_of("main").unwrap(), project.head_of("elsewhere").unwrap());
        let chats = rows_on(project, "main", "chat_turn");
        assert!(chats > 0, "there is something to inherit");
        project.create_branch(&branch("inherits"), &held, &schema).unwrap();
        for table in archforge_project::CHAT_TABLES {
            assert_eq!(rows_on(project, "inherits", table), 0, "{table}");
        }
        assert_eq!(project.check_branch(&branch("inherits"), &schema).unwrap(), project.check_branch(&branch("main"), &schema).unwrap());
        assert_eq!((project.head_of("main").unwrap(), rows_on(project, "main", "chat_turn")), (held.clone(), chats), "the source is untouched");
        // A version with nothing to inherit: the commit is an empty one, and made all the same.
        project.create_branch(&branch("empty"), &old, &schema).unwrap();
        assert_eq!(project.check_branch(&branch("empty"), &schema).unwrap(), model("a"));
        // The creation commit, which has no model tables: they are prepared on the new branch.
        let first = project.first_on_branch("main", "SELECT CAST(commit_hash AS CHAR) FROM dolt_log WHERE message = 'Create the project'").unwrap();
        project.create_branch(&branch("first"), &first, &schema).unwrap();
        assert!(project.first_on_branch("first", "SELECT CAST(COUNT(*) AS CHAR) FROM `model_tables`").is_ok(), "prepared");
        for (name, start) in [("inherits", &held), ("empty", &old), ("first", &first)] {
            assert_ne!(&project.head_of(name).unwrap(), start, "{name}: finished, so past its start");
            let parent = format!("SELECT CAST(parent_hash AS CHAR) FROM dolt_commit_ancestors WHERE commit_hash = HASHOF('{name}')");
            assert_eq!(&project.first_on_branch(name, &parent).unwrap(), start, "{name}: one commit on its start");
            let email = project.first_on_branch(name, "SELECT CAST(email AS CHAR) FROM dolt_log LIMIT 1").unwrap();
            assert!(!archforge_project::is_version(&email), "{name}: left out of History");
            // What was removed is in that commit; only the tables prepared on `first` are unsaved.
            let dirty = format!("SELECT CAST(dirty AS CHAR) FROM dolt_branches WHERE name = '{name}'");
            assert_eq!(project.first_on_branch("main", &dirty).unwrap() == "1", name == "first", "{name}");
        }
        assert!(!path.join(".creating-branch").exists());
    }

    /// A stop just before each step, then the real recovery on reopening: the branch goes up to
    /// the chat commit, and is kept once that is made.
    #[test]
    fn a_creation_that_stops_is_cleaned_up_only_before_its_chat_commit() {
        use archforge_project::CreationStep::{ChatCommit, MakeBranch, PrepareModel, RemoveConversations, RemoveRecord};
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let reopened = || {
            close(host, &path).unwrap();
            wait(&host.open(&path)).unwrap();
        };
        let name = |n: usize| format!("stop{n}");
        for (n, (step, kept)) in [(MakeBranch, false), (PrepareModel, false), (RemoveConversations, false), (ChatCommit, false), (RemoveRecord, true)]
            .into_iter()
            .enumerate()
        {
            {
                let open = lock(&host.inner.open);
                let start = open[0].head_of("main").unwrap();
                assert!(open[0].create_branch_halted(&branch(&name(n)), Some(&start), &schema(&host.inner).unwrap(), (step, false)).is_err());
                assert!(path.join(".creating-branch").exists(), "{step:?}: a stop leaves the record");
            }
            reopened();
            assert_eq!(has_branch(&lock(&host.inner.open)[0], &name(n)), kept, "{step:?}");
            assert!(!path.join(".creating-branch").exists(), "{step:?}");
        }
        // Finished, and then the record came back: only the record goes.
        let start = lock(&host.inner.open)[0].head_of("main").unwrap();
        lock(&host.inner.open)[0].create_branch(&branch("finished"), &start, &schema(&host.inner).unwrap()).unwrap();
        stopped_creation(&path, "finished", "main", &start);
        reopened();
        assert!(has_branch(&lock(&host.inner.open)[0], "finished"));
    }

    /// A version holding a script is refused by what it holds, before the record or the branch, so
    /// that nothing that could fire it is ever run. Each is committed at the version.
    #[test]
    fn a_version_with_a_script_is_refused_before_anything_is_written() {
        let (sandbox, path) = branched();
        undone_since_the_save(&sandbox.host, &path);
        let schema = schema(&sandbox.host.inner).unwrap();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        let rows = [
            ("trigger", "CREATE TRIGGER t BEFORE DELETE ON chat FOR EACH ROW BEGIN SIGNAL SQLSTATE '45000'; END", "triggers"),
            ("procedure", "CREATE PROCEDURE p() SELECT 1", "stored procedures"),
            ("event", "CREATE EVENT e ON SCHEDULE EVERY 1 YEAR DO SELECT 1", "events"),
        ];
        for (name, script, what) in rows {
            project.run_on_branch("main", &format!("CALL DOLT_BRANCH('{name}')")).unwrap();
            project.run_on_branch(name, script).unwrap();
            project.run_on_branch(name, "CALL DOLT_COMMIT('-A', '-m', 'x', '--author', 'A Person <a@person>')").unwrap();
            let made = format!("from{name}");
            let answer = project.create_branch(&branch(&made), &project.head_of(name).unwrap(), &schema);
            assert_eq!(answer, Err(archforge_project::BranchCreationError::Scripted { what }), "{name}");
            assert!(!has_branch(project, &made) && !path.join(".creating-branch").exists(), "{name}: nothing was made");
        }
    }

    /// After the chat commit the branch is finished: a record that stays hides it until it is
    /// cleaned up, here by an opening, which removes the record and leaves the branch.
    #[test]
    fn a_record_that_cannot_be_removed_leaves_a_finished_branch() {
        use archforge_project::CreationStep::RemoveRecord;
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        {
            let open = lock(&host.inner.open);
            let start = open[0].head_of("main").unwrap();
            let answer = open[0].create_branch_halted(&branch("kept"), Some(&start), &schema(&host.inner).unwrap(), (RemoveRecord, true));
            assert!(matches!(answer, Ok(BranchCreated::RecordStays { .. })), "{answer:?}");
            assert_ne!(open[0].head_of("kept").unwrap(), start, "it was not undone");
            assert!(path.join(".creating-branch").exists() && !has_branch(&open[0], "kept"), "hidden while the record stays");
        }
        close(host, &path).unwrap();
        wait(&host.open(&path)).unwrap();
        assert!(has_branch(&lock(&host.inner.open)[0], "kept") && !path.join(".creating-branch").exists());
    }

    /// The list leaves out what a good record names, before the cap, so `cut` counts only what
    /// could be listed; a damaged record says nothing, and the branch in use always shows.
    #[test]
    fn the_list_leaves_out_a_recorded_branch_before_the_cap() {
        let (sandbox, path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        let start = project.head_of("main").unwrap();
        let names = |max: usize| {
            let list = project.branches(max).unwrap();
            (list.listed.iter().map(|b| b.name.clone()).collect::<Vec<_>>(), list.cut)
        };
        let cut = |names: &[&str], cut: bool| (names.iter().map(ToString::to_string).collect::<Vec<_>>(), cut);
        assert_eq!(names(2), cut(&["elsewhere", "main"], true));
        stopped_creation(&path, "ELSEWHERE", "main", &start);
        assert_eq!(names(2), cut(&["main", "scripted"], false), "left out in any case, and not counted");
        stopped_creation(&path, "MAIN", "elsewhere", &start);
        assert_eq!(names(3), cut(&["elsewhere", "main", "scripted"], false), "the branch in use");
        std::fs::write(path.join(".creating-branch"), b"broken").unwrap();
        assert_eq!(names(3), cut(&["elsewhere", "main", "scripted"], false), "a damaged record names nothing");
        std::fs::remove_file(path.join(".creating-branch")).unwrap();
    }

    /// The writer makes the branch, and refuses a job from before a switch or for no open project.
    #[test]
    fn the_writer_makes_a_branch_and_refuses_a_stale_job() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let start = lock(&host.inner.open)[0].head_of("main").unwrap();
        let ask = |at: &Path, name: &str| host.create_branch(at, branch(name), start.clone());
        let answer = |asked: Receiver<_>| asked.recv_timeout(Duration::from_secs(60)).expect("the job answers");
        assert_eq!(answer(ask(&path, "fresh")), Ok(BranchCreated::Listed));
        assert!(has_branch(&lock(&host.inner.open)[0], "fresh"));
        assert_eq!(answer(ask(&path, "FRESH")), Err(CreateBranchError::Creation(BranchCreationError::NameTaken)));
        assert_eq!(answer(ask(&sandbox.base.join("nowhere"), "lost")), Err(CreateBranchError::NotOpen));
        let release = hold_the_writer(host, &path);
        let asked = ask(&path, "stale");
        switched(&host.inner, &path);
        drop(release);
        assert_eq!(answer(asked), Err(CreateBranchError::BranchChanged));
        assert!(!has_branch(&lock(&host.inner.open)[0], "stale"));
        assert!(!path.join(".creating-branch").exists());
    }

    /// The window's side: a typed name is stored as the project stores it or refused in the
    /// dialog's words, translated; a creation from current work and a rename answer as the window
    /// takes them, as does one at a version, which leaves current work behind; a name taken in
    /// another case, a record that remains, a project not open and a name outside the safe set each
    /// by its own kind; the counts are the branch's.
    #[test]
    fn the_window_names_makes_renames_and_counts_branches() {
        let (sandbox, path) = branched();
        let host: &dyn ProjectHost = sandbox.host.as_ref();
        assert_eq!(host.branch_name("fresh").as_deref(), Ok("fresh"));
        let typed = host.branch_name("Try it").unwrap();
        assert_eq!((typed.as_str() != "Try it", host.branch_shown(&typed).as_str()), (true, "Try it"));
        archforge_ui_egui::i18n::set_language("de");
        let too_long = "x".repeat(61);
        let at_most = fmt(&tr("At most {n} characters."), &[("n", "60")]);
        assert!(at_most.contains("60") && at_most != "At most 60 characters." && host.branch_name(&too_long) == Err(at_most));
        let refusals = [("  ", "Enter a name."), ("a\nb", "A name has to be one line."), (" a", "A name can't start or end with a space.")];
        for (text, words) in refusals {
            assert!(tr(words) != words && host.branch_name(text) == Err(tr(words)), "{text:?}");
        }
        archforge_ui_egui::i18n::set_language("en");
        let answer = |asked: Receiver<_>| asked.recv_timeout(Duration::from_secs(60)).expect("it answers");
        let counts = BranchCounts { versions_only_here: 1, conversations: 0, unsaved: false };
        let read = |name: &str| host.branch_counts(&path, name).recv_timeout(Duration::from_secs(60)).expect("it answers");
        assert_eq!((read("main"), read("odd+name").is_err()), (Ok(counts), true));
        assert_eq!(answer(host.create_branch(&path, &typed, None)), Ok(()));
        assert!(has_branch(&lock(&sandbox.host.inner.open)[0], &typed));
        // At a version, the branch starts there and leaves the unsaved work behind.
        let schema = schema(&sandbox.host.inner).unwrap();
        let (start, saved) = {
            let open = lock(&sandbox.host.inner.open);
            (open[0].head_of("main").unwrap(), open[0].read_model(&schema).unwrap())
        };
        host.write(&path, model("work"));
        assert_eq!(sandbox.host.flush_for_test(&path), Ok(()));
        assert_eq!(answer(host.create_branch(&path, "at-version", Some(&start))), Ok(()));
        let at = lock(&sandbox.host.inner.open)[0].check_branch(&branch("at-version"), &schema).unwrap();
        assert!(at == saved && at != model("work"), "it holds the version, and current work stayed behind");
        assert_eq!(answer(host.create_branch(&path, "ELSEWHERE", None)), Err(BranchRefused::Taken));
        assert_eq!(answer(host.create_branch(&sandbox.base.join("nowhere"), "lost", None)), Err(BranchRefused::Moved));
        let unsafe_name = BranchRefused::Failed(SafeBranch::found("odd+name").unwrap_err().to_string());
        assert_eq!(answer(host.create_branch(&path, "odd+name", None)), Err(unsafe_name.clone()));
        assert_eq!(answer(host.rename_branch(&path, &typed, "renamed")), Ok(()));
        assert!(has_branch(&lock(&sandbox.host.inner.open)[0], "renamed") && !has_branch(&lock(&sandbox.host.inner.open)[0], &typed));
        assert_eq!(answer(host.rename_branch(&path, "renamed", "MAIN")), Err(BranchRefused::Taken));
        assert_eq!(answer(host.rename_branch(&sandbox.base.join("nowhere"), "renamed", "x")), Err(BranchRefused::Moved));
        assert_eq!(answer(host.rename_branch(&path, "renamed", "odd+name")), Err(unsafe_name));
        let main = BranchRefused::Failed(RenameJobError::Rename(RenameBranchError::Main).to_string());
        assert_eq!(answer(host.rename_branch(&path, "main", "other")), Err(main));
        // Of what an earlier new branch left, nobody hears.
        stopped_creation(&path, "held", "main", &start);
        assert_eq!(answer(host.create_branch(&path, "another", None)), Ok(()));
        stopped_creation(&path, "held", "main", &start);
        assert_eq!(answer(host.rename_branch(&path, "renamed", "held")), Ok(()));
        // A branch whose record stays is made; a writer that stopped without answering, or a rename
        // whose reply was lost, may have done it.
        let (kept, recorded) = channel::<Result<BranchCreated, CreateBranchError>>();
        kept.send(Ok(BranchCreated::RecordStays { why: "a test".into() })).unwrap();
        assert_eq!(answer(branch_answer(recorded, branch_made, not_made)), Ok(()));
        let (lost, stopped) = channel::<Result<(), RenameJobError>>();
        drop(lost);
        assert!(matches!(answer(branch_answer(stopped, |()| {}, not_renamed)), Err(BranchRefused::Unclear(_))));
        let unclear = RenameJobError::Rename(RenameBranchError::CannotTell("lost".into()));
        assert_eq!(not_renamed(unclear), BranchRefused::Unclear("lost".into()));
    }

    /// A rename moves the branch with what it holds, and a branch in use stays current under its
    /// new name, with what was waiting and no change of generation.
    #[test]
    fn a_rename_takes_what_the_branch_holds_and_the_current_branch_follows() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let schema = schema(&host.inner).unwrap();
        {
            let open = lock(&host.inner.open);
            let head = open[0].head_of("elsewhere").unwrap();
            open[0].run_on_branch("elsewhere", "CREATE TABLE unsaved (a INT PRIMARY KEY)").unwrap();
            assert_eq!(open[0].rename_branch(&branch("elsewhere"), &branch("other")), Ok(()));
            assert!(has_branch(&open[0], "other") && !has_branch(&open[0], "elsewhere"));
            assert_eq!(open[0].head_of("other").unwrap(), head);
            assert_eq!(
                open[0].first_on_branch("main", "SELECT CAST(dirty AS CHAR) FROM dolt_branches WHERE name = 'other'").unwrap(),
                "1",
                "its work went with it"
            );
            assert_eq!(open[0].current_branch().stored(), "main", "another branch's rename moves nothing here");
        }
        switch_to(host, &path, "other").unwrap();
        let generation = host.generation_of(&path);
        let release = hold_the_writer(host, &path);
        host.write(&path, model("waited"));
        let asked = host.rename_branch(&path, branch("other"), branch("again"));
        drop(release);
        assert_eq!(asked.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
        assert_eq!((on(host).as_str(), host.generation_of(&path)), ("again", generation));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert_eq!(lock(&host.inner.open)[0].check_branch(&branch("again"), &schema).unwrap(), model("waited"));
        // The current branch may be held in another case, which `USE` accepts: it follows too.
        let open = lock(&host.inner.open);
        open[0].set_current_branch(branch("AGAIN"));
        assert_eq!(open[0].rename_branch(&branch("again"), &branch("third")), Ok(()));
        assert_eq!(open[0].current_branch().stored(), "third");
    }

    /// Each refusal by its own reason, with nothing renamed.
    #[test]
    fn a_rename_is_refused_by_its_own_reason() {
        use archforge_project::RenameBranchError::{Main, NameTaken, NoSuchBranch};
        let (sandbox, path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        let rename = |from: &str, to: &str| project.rename_branch(&branch(from), &branch(to));
        let rows = [
            ("main", "x", Main),
            ("MAIN", "x", Main),
            ("Elsewhere", "x", NoSuchBranch),
            ("nowhere", "x", NoSuchBranch),
            ("elsewhere", "scripted", NameTaken),
            ("elsewhere", "SCRIPTED", NameTaken),
            ("elsewhere", "MAIN", NameTaken),
            ("elsewhere", "ELSEWHERE", NameTaken),
            ("elsewhere", "elsewhere", NameTaken),
        ];
        for (from, to, why) in rows {
            assert_eq!(rename(from, to), Err(why), "{from} to {to}");
        }
        std::fs::write(path.join(".creating-branch"), b"broken").unwrap();
        assert_eq!(rename("scripted", "renamed"), Ok(()), "a damaged record names nothing");
        std::fs::remove_file(path.join(".creating-branch")).unwrap();
        assert!(has_branch(project, "elsewhere") && has_branch(project, "renamed"), "only that one was renamed");
    }

    /// Dolt said yes and the check after it broke; the reply lost, landed; lost, not landed: the
    /// next write and the next switch carry on under the name that is true.
    #[test]
    fn a_rename_whose_outcome_is_known_carries_on_under_the_true_name() {
        for (lands, answered, readable, name) in [(true, true, false, "moved"), (true, false, true, "moved"), (false, false, true, "elsewhere")] {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let schema = schema(&host.inner).unwrap();
            switch_to(host, &path, "elsewhere").unwrap();
            let answer = lock(&host.inner.open)[0].rename_branch_faulted(&branch("elsewhere"), &branch("moved"), lands, answered, readable);
            assert_eq!(answer.is_ok(), lands, "{answer:?}");
            assert!(lands || matches!(answer, Err(RenameBranchError::Failed(_))), "{answer:?}");
            assert_eq!(on(host), name);
            host.write(&path, model("next"));
            assert_eq!(host.flush_for_test(&path), Ok(()), "the next write goes through");
            assert_eq!(lock(&host.inner.open)[0].check_branch(&branch(name), &schema).unwrap(), model("next"));
            assert!(matches!(switch_to(host, &path, "main"), Ok(Switched::Moved(_))));
        }
    }

    /// Neither the reply nor where the branch is can be had: nothing is written to either name and
    /// a switch is refused, even with nothing waiting, until the same rename, asked again, settles
    /// it or the project closes. Another branch's unclear rename holds nothing of this one.
    #[test]
    fn a_rename_that_cannot_be_told_holds_the_project_until_it_is_settled() {
        let unclear = |answer: Result<(), RenameBranchError>| assert!(matches!(answer, Err(RenameBranchError::CannotTell(_))), "{answer:?}");
        let (from, to) = (branch("elsewhere"), branch("moved"));
        for (lands, settled) in [(true, "moved"), (false, "moved")] {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let schema = schema(&host.inner).unwrap();
            switch_to(host, &path, "elsewhere").unwrap();
            unclear(lock(&host.inner.open)[0].rename_branch_faulted(&from, &to, lands, false, false));
            host.write(&path, model("held"));
            assert!(host.flush_for_test(&path).is_err() && host.writing(&path).pending, "not written to either name");
            assert!(matches!(switch_to(host, &path, "main"), Err(SwitchError::Unwritten(_))), "the next switch is refused");
            unclear(lock(&host.inner.open)[0].rename_branch_faulted(&from, &to, lands, false, false));
            unclear(lock(&host.inner.open)[0].rename_branch(&branch("scripted"), &branch("other")));
            assert_eq!(lock(&host.inner.open)[0].rename_branch(&from, &to), Ok(()), "asked again, it is settled");
            assert_eq!(on(host), settled);
            assert_eq!(host.flush_for_test(&path), Ok(()), "what waited now has somewhere to go");
            assert_eq!(lock(&host.inner.open)[0].check_branch(&to, &schema).unwrap(), model("held"));
        }
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        switch_to(host, &path, "elsewhere").unwrap();
        unclear(lock(&host.inner.open)[0].rename_branch_faulted(&from, &to, false, false, false));
        let answer = switch_to(host, &path, "main");
        assert!(matches!(answer, Err(SwitchError::Checks(archforge_project::Error::BranchUnclear { .. }))), "{answer:?}");
        let kinds = lock(&host.inner.open)[0].unknown_diagram_kinds(&to, &[]);
        assert!(matches!(kinds, Err(archforge_project::Error::BranchUnclear { .. })), "no kinds are read either: {kinds:?}");
        close(host, &path).unwrap();
        wait(&host.open(&path)).unwrap();
        host.write(&path, model("after"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        let open = lock(&host.inner.open);
        unclear(open[0].rename_branch_faulted(&branch("scripted"), &to, true, false, false));
        assert!(open[0].has_unsaved().is_ok(), "the branch in use is not held");
        assert_eq!(open[0].rename_branch(&branch("scripted"), &to), Ok(()), "and a retry does not fail");
    }

    /// The writer's job is refused when it comes from before a switch or a reopen, or finds no project.
    #[test]
    fn a_rename_job_from_before_a_switch_or_a_reopen_is_refused() {
        for closing in closing_routes() {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let answer = |asked: Receiver<Result<(), RenameJobError>>| asked.recv_timeout(Duration::from_secs(60)).expect("the job answers");
            assert_eq!(answer(host.rename_branch(&sandbox.base.join("nowhere"), branch("a"), branch("b"))), Err(RenameJobError::NotOpen));
            let stale = instance_of(&host.inner, &path);
            assert_eq!(closing(host, &path).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
            wait(&host.open(&path)).unwrap();
            let (reply, refused) = channel();
            writer(&host.inner)
                .send(Job::RenameBranch(path.clone(), branch("elsewhere"), branch("x"), generation_of(&host.inner, &path), stale, reply))
                .unwrap();
            assert_eq!(answer(refused), Err(RenameJobError::Reopened));
            let release = hold_the_writer(host, &path);
            let asked = host.rename_branch(&path, branch("elsewhere"), branch("y"));
            switched(&host.inner, &path);
            drop(release);
            assert_eq!(answer(asked), Err(RenameJobError::BranchChanged));
            assert!(has_branch(&lock(&host.inner.open)[0], "elsewhere"), "nothing was renamed");
            assert_eq!(answer(host.rename_branch(&path, branch("elsewhere"), branch("z"))), Ok(()));
        }
    }

    /// The counts are the target's, read while another branch is current, and that branch differs
    /// from it in versions, conversations and unsaved work.
    #[test]
    fn the_counts_are_those_of_the_branch_asked_about() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let counts = |name: &str| host.branch_counts(&path, branch(name)).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        let on_it = |name: &str, statement: &str| lock(&host.inner.open)[0].run_on_branch(name, statement).unwrap();
        let commit = |name: &str, author: &str| on_it(name, &format!("CALL DOLT_COMMIT('--allow-empty', '-m', 'x', '--author', '{author}')"));
        let main = BranchCounts { versions_only_here: 1, conversations: 0, unsaved: false };
        assert_eq!(counts("main"), main, "its second save");
        assert_eq!(counts("elsewhere"), BranchCounts { versions_only_here: 0, conversations: 0, unsaved: false }, "its head is on main too");
        // Conversations made on the target, whose chat commits are no versions.
        switch_to(host, &path, "elsewhere").unwrap();
        undone_since_the_save(host, &path);
        assert_eq!(host.flush_for_test(&path), Ok(()));
        switch_to(host, &path, "main").unwrap();
        let base = counts("elsewhere");
        assert_eq!((base.conversations, counts("main")), (1, main.clone()));
        commit("elsewhere", "A Person <a@person>");
        let first = lock(&host.inner.open)[0].head_of("elsewhere").unwrap();
        commit("elsewhere", archforge_project::CHAT_AUTHOR);
        commit("elsewhere", "A Person <a@person>");
        assert_eq!(counts("elsewhere").versions_only_here, base.versions_only_here + 2, "a chat commit is no version");
        // Another branch holding the first of them, under a name outside the safe set.
        on_it("main", &format!("CALL DOLT_BRANCH('odd+name', '{first}')"));
        assert!(SafeBranch::found("odd+name").is_err());
        assert_eq!(counts("elsewhere").versions_only_here, 1, "only what no other branch has");
        // Only the model's changes are unsaved: a conversation's are not.
        on_it("elsewhere", "UPDATE chat SET title = 'not committed'");
        assert!(!counts("elsewhere").unsaved);
        on_it("elsewhere", "CREATE TABLE unsaved (a INT PRIMARY KEY)");
        assert!(counts("elsewhere").unsaved);
        assert_eq!(counts("main"), main, "nothing of that is the current branch's");
        // The other way round: asked from the branch that has the conversations.
        lock(&host.inner.open)[0].set_current_branch(branch("elsewhere"));
        assert_eq!(counts("main"), main);
    }

    /// With no other branch to leave out, its whole line counts, less the commits never shown.
    #[test]
    fn the_counts_of_the_only_branch_need_no_other() {
        let sandbox = Sandbox::new(None);
        let path = sandbox.project();
        sandbox.host.write(&path, model("a"));
        assert_eq!(saved(&sandbox.host, &path), Ok(true));
        let counts = sandbox.host.branch_counts(&path, branch("main")).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        assert_eq!(counts, BranchCounts { versions_only_here: 1, conversations: 0, unsaved: false });
    }

    /// Each branch comes with when its own latest version was saved, a later chat commit being no
    /// version, and the one in use is marked; a name outside the safe set has no versions read, and
    /// a list cut short says so.
    #[test]
    fn each_branch_is_listed_with_its_latest_version() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let on_it = |name: &str, statement: &str| lock(&host.inner.open)[0].run_on_branch(name, statement).unwrap();
        let commit = |author: &str, date: &str| {
            on_it("elsewhere", &format!("CALL DOLT_COMMIT('--allow-empty', '-m', 'x', '--author', '{author}', '--date', '{date}')"));
        };
        commit("A Person <a@person>", "2030-01-02T03:04:05");
        commit(archforge_project::CHAT_AUTHOR, "2031-01-01T00:00:00");
        on_it("main", "CALL DOLT_BRANCH('odd+name')");
        let (listed, cut) = host.branches(&path).recv_timeout(Duration::from_secs(60)).unwrap().unwrap();
        let reader = lock(&host.inner.readers).get(&path).unwrap().reader.clone();
        let (two, two_cut) = branch_entries(&reader, 2).unwrap();
        assert!(!cut && two.len() == 2 && two_cut, "only a list cut short says so");
        let main_latest = host.versions(&path, None, 1).recv_timeout(Duration::from_secs(30)).unwrap().unwrap().versions.remove(0);
        let seen: Vec<_> = listed.iter().map(|b| (b.name.as_str(), b.current, b.latest.as_deref())).collect();
        let main = ("main", true, Some(main_latest.date.as_str()));
        assert!(seen.contains(&("elsewhere", false, Some("2030-01-02T03:04:05Z"))) && seen.contains(&main), "{seen:?}");
        assert!(seen.contains(&("odd+name", false, None)), "{seen:?}");
        let hashes: Vec<_> = listed.iter().map(|b| (b.name.as_str(), b.latest_version.as_deref())).collect();
        assert!(hashes.contains(&("main", Some(main_latest.hash.as_str()))) && hashes.contains(&("odd+name", None)), "{hashes:?}");
    }

    /// A chat seeded on `name`, a branch of its own, with the project back on `main`.
    fn chat_on(host: &Projects, path: &Path, name: &str) -> Uuid {
        switch_to(host, path, name).unwrap();
        let (chat, _) = undone_since_the_save(host, path);
        assert_eq!(host.flush_for_test(path), Ok(()));
        switch_to(host, path, "main").unwrap();
        chat
    }

    /// The branch goes and its own conversations are answered; one shared with a branch made
    /// outside Archforge is not, until the last branch holding it goes.
    #[test]
    fn a_deleted_branch_answers_only_the_conversations_no_other_branch_holds() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let chat = chat_on(host, &path, "elsewhere");
        let on_main = |statement: &str| lock(&host.inner.open)[0].run_on_branch("main", statement).unwrap();
        on_main("CALL DOLT_BRANCH('outside', 'elsewhere')");
        let delete = |name: &str| lock(&host.inner.open)[0].delete_branch(&branch(name));
        assert_eq!(delete("elsewhere"), Ok(Vec::new()), "the branch made outside still holds it");
        assert!(!has_branch(&lock(&host.inner.open)[0], "elsewhere"));
        // A name outside the safe set holds it just as well, and the last holder answers it.
        on_main("CALL DOLT_BRANCH('odd+name', 'outside')");
        on_main("CALL DOLT_BRANCH('last', 'outside')");
        assert_eq!(delete("outside"), Ok(Vec::new()));
        on_main("CALL DOLT_BRANCH('-D', 'odd+name')");
        assert_eq!(delete("last"), Ok(vec![chat]));
    }

    /// Each refusal by its own reason, in each case, and no delete is asked for.
    #[test]
    fn a_delete_is_refused_by_its_own_reason_and_asks_nothing() {
        use archforge_project::DeleteBranchError::{Current, Held, Main, NoSuchBranch, RecordRemains};
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        switch_to(host, &path, "elsewhere").unwrap();
        let open = lock(&host.inner.open);
        let project = &open[0];
        let asked = std::cell::Cell::new(false);
        let delete = |name: &str| project.delete_branch_faulted(&branch(name), true, true, &asked);
        let start = project.head_of("main").unwrap();
        for (name, why) in [
            ("main", Main),
            ("MAIN", Main),
            ("Main", Main),
            ("elsewhere", Current),
            ("ELSEWHERE", Current),
            ("Scripted", NoSuchBranch),
            ("nowhere", NoSuchBranch),
        ] {
            assert_eq!(delete(name), Err(why), "{name}");
        }
        for recorded in ["scripted", "SCRIPTED"] {
            stopped_creation(&path, recorded, "main", &start);
            assert_eq!(delete("scripted"), Err(RecordRemains), "{recorded}");
        }
        std::fs::remove_file(path.join(".creating-branch")).unwrap();
        assert!(!asked.get() && has_branch(project, "scripted"), "no delete was asked for");
        assert!(project.rename_branch_faulted(&branch("elsewhere"), &branch("moved"), false, false, false).is_err());
        assert_eq!(delete("scripted"), Err(Held));
        assert!(!asked.get());
    }

    /// The read decides. Still there is a failure with no ids; gone answers them; and what cannot
    /// be told answers none, until the same delete asked again says, whichever way it went.
    #[test]
    fn a_delete_is_read_back_and_a_second_try_is_safe() {
        for (lands, then_there) in [(true, false), (false, true)] {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let chat = chat_on(host, &path, "elsewhere");
            let open = lock(&host.inner.open);
            let project = &open[0];
            let (target, asked) = (branch("elsewhere"), std::cell::Cell::new(false));
            let answer = project.delete_branch_faulted(&target, false, true, &asked);
            assert!(matches!(answer, Err(DeleteBranchError::Failed(_))) && has_branch(project, "elsewhere"), "not landed: {answer:?}");
            let answer = project.delete_branch_faulted(&target, lands, false, &asked);
            assert!(matches!(answer, Err(DeleteBranchError::CannotTell(_))), "{answer:?}");
            assert_eq!(has_branch(project, "elsewhere"), then_there);
            assert!(
                matches!(project.delete_branch_faulted(&target, true, false, &asked), Err(DeleteBranchError::CannotTell(_))),
                "still cannot tell"
            );
            assert_eq!(project.delete_branch(&target), Ok(vec![chat]), "the ids, whichever way it went");
            assert!(!has_branch(project, "elsewhere"));
            assert_eq!(project.delete_branch(&target), Err(DeleteBranchError::NoSuchBranch));
        }
    }

    /// While a delete is unclear nothing may change what its name means, and nothing else is held;
    /// once it is settled all of that is allowed again. Asked in another case, it reads the branch
    /// it recorded, so a name that merely differs in case does not read as the branch being gone.
    #[test]
    fn an_unclear_delete_keeps_its_name_from_changing_meaning() {
        use archforge_project::BranchCreationError::NameTaken;
        use archforge_project::RenameBranchError::CannotTell as Unsettled;
        for lands in [false, true] {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let chat = chat_on(host, &path, "elsewhere");
            let schema = schema(&host.inner).unwrap();
            let open = lock(&host.inner.open);
            let project = &open[0];
            let (target, other, asked) = (branch("elsewhere"), branch("scripted"), std::cell::Cell::new(false));
            let start = project.head_of("main").unwrap();
            assert!(matches!(project.delete_branch_faulted(&target, lands, false, &asked), Err(DeleteBranchError::CannotTell(_))));
            for from in ["elsewhere", "ELSEWHERE"] {
                assert!(matches!(project.rename_branch(&branch(from), &branch("moved")), Err(Unsettled(_))), "{from}");
            }
            for to in ["elsewhere", "Elsewhere"] {
                assert!(matches!(project.rename_branch(&other, &branch(to)), Err(Unsettled(_))), "{to}");
                assert_eq!(project.create_branch(&branch(to), &start, &schema), Err(NameTaken), "{to}");
            }
            assert!(matches!(project.delete_branch(&other), Err(DeleteBranchError::CannotTell(_))), "not recorded over it");
            assert!(has_branch(project, "scripted"));
            assert!(project.write_model(&schema, &model("saved on")).is_ok(), "autosave is not held");
            // Settled, the first delete answers its own ids, and in another case reads what it recorded.
            let variant = project.delete_branch(&branch("ELSEWHERE"));
            if lands {
                assert_eq!(variant, Ok(vec![chat]));
            } else {
                assert_eq!(variant, Err(DeleteBranchError::NoSuchBranch), "still there, under its exact name");
                assert_eq!(project.delete_branch(&target), Ok(vec![chat]));
            }
            assert_eq!(project.create_branch(&target, &start, &schema), Ok(BranchCreated::Listed));
            assert_eq!(project.rename_branch(&target, &branch("moved")), Ok(()));
            assert_eq!(project.rename_branch(&other, &target), Ok(()));
            assert_eq!(project.delete_branch(&branch("moved")), Ok(Vec::new()));
        }
    }

    /// Asked again once its branch is the one in use, an unclear delete is settled all the same,
    /// so that the name is free to change again, and it still deletes nothing there.
    #[test]
    fn an_unclear_delete_is_settled_even_on_the_branch_now_in_use() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (target, asked) = (branch("elsewhere"), std::cell::Cell::new(false));
        let unclear = lock(&host.inner.open)[0].delete_branch_faulted(&target, false, false, &asked);
        assert!(matches!(unclear, Err(DeleteBranchError::CannotTell(_))), "{unclear:?}");
        asked.set(false);
        switch_to(host, &path, "elsewhere").unwrap();
        let open = lock(&host.inner.open);
        let still = open[0].delete_branch_faulted(&target, true, false, &asked);
        assert!(matches!(still, Err(DeleteBranchError::CannotTell(_))), "not settled yet: {still:?}");
        assert_eq!(open[0].delete_branch_faulted(&target, true, true, &asked), Err(DeleteBranchError::Current));
        assert!(!asked.get() && has_branch(&open[0], "elsewhere"), "no delete was asked for");
        assert_eq!(open[0].rename_branch(&target, &branch("moved")), Ok(()), "settled, so the name may change");
    }

    /// A read on the branch when it goes fails; it does not answer for anything else.
    #[test]
    fn a_read_in_flight_on_a_deleted_branch_only_fails() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let target = branch("elsewhere");
        let read = open[0].version_reader().branch_counts_interrupted(&target, || assert_eq!(open[0].delete_branch(&target), Ok(Vec::new())));
        assert!(read.is_err(), "{read:?}");
    }

    /// A session of this Archforge's own on the branch, here a read in flight, does not stop a
    /// rename of another branch or of the one in use, whatever the case it names the branch in: the
    /// project lets go of it first, and the read fails. Dolt refuses such a rename while the session
    /// is there.
    #[test]
    fn a_rename_lets_go_of_this_archforges_own_session_on_the_branch() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        {
            let open = lock(&host.inner.open);
            open[0].run_on_branch("main", "CALL DOLT_BRANCH('Upper')").unwrap();
            // Held in another case, which Dolt takes as the same branch; and a name made elsewhere.
            for (held, from, to) in [("ELSEWHERE", "elsewhere", "moved"), ("Upper", "Upper", "lower")] {
                let renamed = || assert_eq!(open[0].rename_branch(&branch(from), &branch(to)), Ok(()));
                let read = open[0].version_reader().branch_counts_interrupted(&branch(held), renamed);
                assert!(read.is_err(), "{read:?}");
                assert!(has_branch(&open[0], to) && !has_branch(&open[0], from));
            }
        }
        switch_to(host, &path, "moved").unwrap();
        let open = lock(&host.inner.open);
        let (current, to) = (open[0].current_branch(), branch("again"));
        let read = open[0].version_reader().branch_counts_interrupted(&current, || assert_eq!(open[0].rename_branch(&current, &to), Ok(())));
        assert!(read.is_err(), "{read:?}");
        assert_eq!(open[0].current_branch().stored(), "again");
        assert!(open[0].version_reader().branch_counts(&to).is_ok(), "the next read finds it under its new name");
    }

    /// A rename ends the project's own sessions still on the branch, idle ones too, and only those:
    /// one that has moved off it goes on.
    #[test]
    fn a_rename_ends_only_the_own_sessions_still_on_the_branch() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let mut idle = open[0].own_session_on("elsewhere").unwrap();
        let mut left = open[0].own_session_on("elsewhere").unwrap();
        left.use_branch("main").unwrap();
        assert_eq!(open[0].rename_branch(&branch("elsewhere"), &branch("moved")), Ok(()));
        assert!(idle.active_branch().is_err(), "the idle session on it was ended");
        assert_eq!(left.active_branch(), Ok(Some("main".into())), "the one that left goes on");
    }

    /// A session the project has closed may stay on the server a while, as Dolt drops it some time
    /// after the quit; it left the branch first, so it stops no rename. These were the sessions
    /// behind the refusals on Linux: a rename of another branch, of the branch in use by the host,
    /// of the branch in use held in another case, and an unclear rename asked again.
    #[test]
    fn a_session_closed_but_not_yet_dropped_stops_no_rename() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let renamed = |from: &str, to: &str| {
            let open = lock(&host.inner.open);
            let closed = (open[0].closed_session_on(from).unwrap(), open[0].closed_session_on(&from.to_uppercase()).unwrap());
            let answer = open[0].rename_branch(&branch(from), &branch(to));
            drop(closed);
            answer
        };
        assert_eq!(renamed("elsewhere", "other"), Ok(()));
        switch_to(host, &path, "other").unwrap();
        let held = lock(&host.inner.open)[0].closed_session_on("other").unwrap();
        assert_eq!(host.rename_branch(&path, branch("other"), branch("again")).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
        drop(held);
        lock(&host.inner.open)[0].set_current_branch(branch("AGAIN"));
        assert_eq!(renamed("again", "third"), Ok(()));
        let unclear = lock(&host.inner.open)[0].rename_branch_faulted(&branch("third"), &branch("fourth"), false, false, false);
        assert!(matches!(unclear, Err(RenameBranchError::CannotTell(_))), "{unclear:?}");
        assert_eq!(renamed("third", "fourth"), Ok(()), "asked again, it is settled and goes ahead");
        assert_eq!(on(host), "fourth");
    }

    /// A read asked to start on the branch once the rename has let go of it waits for the rename,
    /// so it cannot stand in its way, and then finds the branch gone.
    #[test]
    fn a_read_that_starts_on_the_branch_during_a_rename_waits_for_it() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let (target, reader) = (branch("elsewhere"), open[0].version_reader());
        let (reached, on_it) = channel::<()>();
        let (release, held) = channel::<()>();
        let (renamed, read) = std::thread::scope(|scope| {
            let mut started = None;
            let renamed = open[0].rename_branch_meanwhile(
                &target,
                &branch("moved"),
                || {
                    let target = target.clone();
                    started = Some(scope.spawn(move || {
                        reader.branch_counts_interrupted(&target, || {
                            let _ = reached.send(());
                            let _ = held.recv_timeout(Duration::from_secs(30));
                        })
                    }));
                    // Unheld, the read would be on the branch well within this.
                    assert!(on_it.recv_timeout(Duration::from_secs(1)).is_err(), "the read reached the branch during the rename");
                },
                || {},
            );
            drop(release);
            (renamed, started.map(|read| read.join().unwrap()))
        });
        assert_eq!(renamed, Ok(()));
        assert!(read.is_some_and(|read| read.is_err()), "the read found the branch gone");
    }

    /// A session of this Archforge's own that waited for the rename past its bound and went on to the
    /// branch is not taken for another program's: the rename fails with Dolt's words. With
    /// `leaves`, that session leaves again once Dolt has refused, before the refusal is looked at.
    fn own_late_session_is_not_another_program(leaves: bool) {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        open[0].run_on_branch("main", "CALL DOLT_BRANCH('Upper')").unwrap();
        let late = std::cell::RefCell::new(None);
        let enter = || *late.borrow_mut() = Some(open[0].own_session_on("UPPER").unwrap());
        let answered = || {
            if leaves {
                drop(late.borrow_mut().take());
            }
        };
        let answer = open[0].rename_branch_meanwhile(&branch("Upper"), &branch("moved"), enter, answered);
        assert!(matches!(&answer, Err(RenameBranchError::Failed(why)) if why.contains("in use")), "{answer:?}");
        assert!(has_branch(&open[0], "Upper") && !has_branch(&open[0], "moved"));
        let still = late.into_inner();
        assert_eq!(still.is_none(), leaves);
        assert!(still.is_none_or(|mut s| s.active_branch() == Ok(Some("Upper".into()))));
        // The next hold starts clear: another program on the branch now is said to be one.
        let _outside = open[0].outside_session_on("Upper").unwrap();
        assert_eq!(open[0].rename_branch(&branch("Upper"), &branch("moved")), Err(RenameBranchError::InUse));
    }

    /// [`own_late_session_is_not_another_program`], the late session still there.
    #[test]
    fn a_rename_never_blames_another_program_for_its_own_session() {
        own_late_session_is_not_another_program(false);
    }

    /// [`own_late_session_is_not_another_program`], the late session gone again before the refusal
    /// is looked at: that it entered during the hold is what counts.
    #[test]
    fn a_rename_never_blames_another_program_for_its_own_session_gone_since() {
        own_late_session_is_not_another_program(true);
    }

    /// How many times `signals` is told something before its sender goes, for a test of a release:
    /// the release's thread drops its senders when it ends.
    fn signals_until_gone(signals: &Receiver<()>) -> usize {
        let mut count = 0;
        while signals.recv_timeout(Duration::from_secs(60)).is_ok() {
            count += 1;
        }
        count
    }

    /// Letting go of the project's own sessions stops once its budget is spent, however long the
    /// server or the release's thread takes: the rename fails by that reason, nothing is renamed, a
    /// request the thread comes to too late is never started, and the session it was to end stays.
    #[test]
    fn a_rename_stops_letting_go_when_its_budget_is_spent() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let mut idle = open[0].own_session_on("elsewhere").unwrap();
        let (budget, stall) = (Duration::from_millis(300), Duration::from_secs(5));
        let (started, starts) = channel::<()>();
        let begun = Instant::now();
        let stalled = move || std::thread::sleep(stall);
        let answer = open[0].rename_branch_watched(&branch("elsewhere"), &branch("moved"), budget, stalled, move || started.send(()).unwrap(), || {});
        assert!(begun.elapsed() < stall, "it waited for the stalled thread: {:?}", begun.elapsed());
        assert!(matches!(&answer, Err(RenameBranchError::Failed(why)) if why.contains("in time")), "{answer:?}");
        assert!(has_branch(&open[0], "elsewhere") && !has_branch(&open[0], "moved"));
        assert_eq!(signals_until_gone(&starts), 0, "the request it came to after the budget was not started");
        assert_eq!(idle.active_branch(), Ok(Some("elsewhere".into())), "nothing was ended");
    }

    /// Once the budget is spent after an answer, the release asks nothing more: the rename fails by
    /// that reason and nothing is renamed.
    #[test]
    fn a_release_asks_nothing_once_its_budget_is_spent() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let _idle = open[0].own_session_on("elsewhere").unwrap();
        let budget = Duration::from_secs(2);
        let (received, receipts) = channel::<()>();
        let spend = move || std::thread::sleep(budget + Duration::from_millis(500));
        let answer = open[0].rename_branch_watched(&branch("elsewhere"), &branch("moved"), budget, move || received.send(()).unwrap(), || {}, spend);
        assert!(matches!(&answer, Err(RenameBranchError::Failed(why)) if why.contains("in time")), "{answer:?}");
        assert!(has_branch(&open[0], "elsewhere") && !has_branch(&open[0], "moved"));
        assert_eq!(signals_until_gone(&receipts), 1, "only the request before the budget ran out was sent");
    }

    /// Another program's session on the branch is left alone: the rename is refused by its own
    /// reason, not Dolt's words, and the name stays. Once that session leaves, the rename goes ahead.
    #[test]
    fn a_rename_is_refused_while_another_program_is_on_the_branch() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let (target, to) = (branch("elsewhere"), branch("moved"));
        let mut outside = open[0].outside_session_on("elsewhere").unwrap();
        assert_eq!(open[0].rename_branch(&target, &to), Err(RenameBranchError::InUse));
        assert!(has_branch(&open[0], "elsewhere") && !has_branch(&open[0], "moved"));
        assert_eq!(outside.active_branch(), Ok(Some("elsewhere".into())), "the other program's session goes on");
        assert_eq!(not_renamed(RenameJobError::Rename(RenameBranchError::InUse)), BranchRefused::InUse);
        drop(outside);
        let until = Instant::now() + Duration::from_secs(30);
        while open[0].rename_branch(&target, &to) == Err(RenameBranchError::InUse) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(has_branch(&open[0], "moved") && !has_branch(&open[0], "elsewhere"));
    }

    /// Another program's session on the branch is left alone, as for a rename: the delete is
    /// refused by its own reason, whether the branch is merged or holds versions no other branch
    /// has, and whether that session moved to it, in any case, or checked it out. Once those
    /// sessions leave, every one of them is deleted, unmerged ones too.
    #[test]
    fn a_delete_is_refused_while_another_program_is_on_the_branch() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        for unmerged in ["ahead", "checked"] {
            open[0].run_on_branch("main", &format!("CALL DOLT_BRANCH('{unmerged}')")).unwrap();
            open[0].run_on_branch(unmerged, "CALL DOLT_COMMIT('--allow-empty', '-m', 'only here')").unwrap();
        }
        let names = ["elsewhere", "ahead", "checked"];
        let mut outside = [open[0].outside_session_on("ELSEWHERE").unwrap(), open[0].outside_session_on("ahead").unwrap(), {
            let mut checked_out = open[0].outside_session_on("main").unwrap();
            checked_out.check_out("checked").unwrap();
            checked_out
        }];
        for (name, on) in names.into_iter().zip(&mut outside) {
            assert_eq!(open[0].delete_branch(&branch(name)), Err(DeleteBranchError::InUse), "{name}");
            assert!(has_branch(&open[0], name), "{name}");
            assert_eq!(on.active_branch(), Ok(Some(name.into())), "{name}: the other program's session goes on");
        }
        drop(outside);
        let until = Instant::now() + Duration::from_secs(30);
        for name in names {
            while open[0].delete_branch(&branch(name)) == Err(DeleteBranchError::InUse) && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(!has_branch(&open[0], name), "{name}");
        }
    }

    /// This Archforge's own sessions on the branch never stop a delete, merged or not, whatever case
    /// they name it in: an idle one and a read in flight are let go of first, and the read fails; one
    /// closed but not yet dropped by the server has left it already. Dolt's `-d` refuses while one
    /// is there.
    #[test]
    fn a_delete_lets_go_of_this_archforges_own_sessions_on_the_branch() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        open[0].run_on_branch("main", "CALL DOLT_BRANCH('ahead')").unwrap();
        open[0].run_on_branch("ahead", "CALL DOLT_COMMIT('--allow-empty', '-m', 'only here')").unwrap();
        for (name, held) in [("elsewhere", "ELSEWHERE"), ("ahead", "ahead")] {
            let mut idle = open[0].own_session_on(held).unwrap();
            let closed = open[0].closed_session_on(held).unwrap();
            let deleted = || assert_eq!(open[0].delete_branch(&branch(name)), Ok(Vec::new()), "{name}");
            let read = open[0].version_reader().branch_counts_interrupted(&branch(held), deleted);
            assert!(read.is_err(), "{name}: {read:?}");
            assert!(idle.active_branch().is_err(), "{name}: the idle session on it was ended");
            assert!(!has_branch(&open[0], name), "{name}");
            drop(closed);
        }
    }

    /// A session of this Archforge's own that waited for the delete past its bound and went on to the
    /// branch is not taken for another program's: the delete fails with Dolt's words, and the branch
    /// and that session stay.
    #[test]
    fn a_delete_never_blames_another_program_for_its_own_session() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let late = std::cell::RefCell::new(None);
        let enter = || *late.borrow_mut() = Some(open[0].own_session_on("ELSEWHERE").unwrap());
        let answer = open[0].delete_branch_meanwhile(&branch("elsewhere"), enter);
        assert!(matches!(&answer, Err(DeleteBranchError::Failed(why)) if why.contains("in use")), "{answer:?}");
        assert!(has_branch(&open[0], "elsewhere"));
        assert_eq!(late.into_inner().map(|mut s| s.active_branch()), Some(Ok(Some("elsewhere".into()))));
    }

    /// A session the project closes leaves its branch first and is forgotten, so the project keeps
    /// no record of every read it made.
    #[test]
    fn closed_sessions_are_forgotten() {
        let (sandbox, _path) = branched();
        let open = lock(&sandbox.host.inner.open);
        let before = open[0].sessions_known();
        for _ in 0..3 {
            open[0].version_reader().branch_counts(&branch("elsewhere")).unwrap();
        }
        assert_eq!(open[0].sessions_known(), before);
    }

    /// Forgetting one project's rows, by Close without writing or by Don't save, leaves alone what
    /// the writer knows of another's. With nothing left waiting, new rows are written on the timer.
    #[test]
    fn forgetting_one_projects_rows_says_nothing_of_anothers() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let other = wait(&host.create(&sandbox.base.join("p"), "Other")).unwrap().path;
        host.write(&path, model("a"));
        assert_eq!(saved(host, &path), Ok(true));
        let mut broken = model("c");
        broken.tables.iter_mut().find(|t| !t.is_empty()).unwrap()[0].clear();
        let send = |job: Job| writer(&host.inner).send(job).unwrap();
        let peek = || {
            let (reply, answer) = channel();
            send(Job::Peek(reply));
            answer.recv_timeout(Duration::from_secs(60)).unwrap()
        };
        type Done = Box<dyn FnOnce()>;
        let forget: [&dyn Fn() -> Done; 2] = [
            &|| {
                let (reply, answer) = channel();
                send(Job::Drop(path.clone(), reply));
                Box::new(move || answer.recv_timeout(Duration::from_secs(60)).unwrap())
            },
            &|| {
                let (reply, answer) = channel();
                send(Job::Discard(path.clone(), Arc::new(AtomicBool::new(false)), reply));
                Box::new(move || assert_eq!(answer.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(())))
            },
        ];
        for job in forget {
            // Queued behind a held writer, so that no timer runs between these jobs.
            let release = hold_the_writer(host, &path);
            host.write(&other, model("waits"));
            let done = job();
            let not_failed = peek_queued(host);
            drop(release);
            done();
            assert!(!not_failed.recv_timeout(Duration::from_secs(60)).unwrap(), "no write was tried, so none failed");
            assert_eq!(host.flush_for_test(&other), Ok(()));
            // Another project's rows that could not be written: they wait for the next change.
            let release = hold_the_writer(host, &path);
            host.write(&other, broken.clone());
            let (reply, flushed) = channel();
            send(Job::Flush(other.clone(), reply));
            let done = job();
            let still_failed = peek_queued(host);
            drop(release);
            done();
            assert!(flushed.recv_timeout(Duration::from_secs(60)).unwrap().is_err());
            assert!(still_failed.recv_timeout(Duration::from_secs(60)).unwrap(), "their write failed, and no other was tried");
            // Those rows forgotten as well, nothing waits; what comes next is written on the timer.
            let (reply, gone) = channel();
            send(Job::Drop(other.clone(), reply));
            gone.recv_timeout(Duration::from_secs(60)).unwrap();
            assert!(peek(), "left as it was, with nothing waiting");
            let release = hold_the_writer(host, &path);
            host.write(&path, model("next"));
            let next = peek_queued(host);
            drop(release);
            assert!(!next.recv_timeout(Duration::from_secs(60)).unwrap(), "the value left over does not hold back the next rows");
            assert_eq!(host.flush_for_test(&path), Ok(()));
        }
    }

    /// Asks the writer, behind whatever is queued, whether it takes the last write to have failed.
    fn peek_queued(host: &Projects) -> Receiver<bool> {
        let (reply, answer) = channel();
        writer(&host.inner).send(Job::Peek(reply)).unwrap();
        answer
    }

    /// The writer's job is refused from before a reopen, by either closing route, from before a
    /// switch, by either route that moves the project, and with no project; one asked for now runs.
    #[test]
    fn a_delete_job_from_before_a_switch_or_a_reopen_is_refused() {
        for closing in closing_routes() {
            let (sandbox, path) = branched();
            let host = &sandbox.host;
            let answer = |asked: Receiver<Result<Vec<Uuid>, DeleteJobError>>| asked.recv_timeout(Duration::from_secs(60)).expect("the job answers");
            assert_eq!(answer(host.delete_branch(&sandbox.base.join("nowhere"), branch("a"))), Err(DeleteJobError::NotOpen));
            let stale = instance_of(&host.inner, &path);
            assert_eq!(closing(host, &path).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
            wait(&host.open(&path)).unwrap();
            let (reply, refused) = channel();
            writer(&host.inner).send(Job::DeleteBranch(path.clone(), branch("scripted"), generation_of(&host.inner, &path), stale, reply)).unwrap();
            assert_eq!(answer(refused), Err(DeleteJobError::Reopened));
            // The switch is queued first and the delete asked for before the writer reaches it.
            let release = hold_the_writer(host, &path);
            let switch = host.switch_branch(&path, branch("elsewhere"));
            let stale = host.delete_branch(&path, branch("scripted"));
            drop(release);
            assert!(matches!(switch.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(Switched::Moved(_))));
            assert_eq!(answer(stale), Err(DeleteJobError::BranchChanged), "one switch route");
            let (check, moving) = checked(host, &path, "main");
            assert!(check.is_ok());
            let release = hold_the_writer(host, &path);
            let switch = moving.run();
            let stale = host.delete_branch(&path, branch("scripted"));
            drop(release);
            assert!(matches!(switch.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(Switched::Moved(_))));
            assert_eq!(answer(stale), Err(DeleteJobError::BranchChanged), "the other, in two steps");
            assert!(has_branch(&lock(&host.inner.open)[0], "scripted"), "nothing was deleted");
            assert_eq!(answer(host.delete_branch(&path, branch("scripted"))), Ok(Vec::new()));
            assert_eq!(answer(host.delete_branch(&path, branch("main"))), Err(DeleteJobError::Delete(DeleteBranchError::Main)));
        }
    }

    /// A delete whose wait can't start may still run on the writer, so it is unclear, even when
    /// the writer has answered already; so is one whose writer stops without answering. A wait
    /// that starts gives the writer's answer as it is.
    #[test]
    fn a_delete_nobody_sees_answered_is_unclear() {
        let spawn = |wait: Box<dyn FnOnce() + Send>| std::thread::Builder::new().spawn(wait).map(drop);
        let answered = |reply: Option<Result<Vec<Uuid>, DeleteJobError>>, waits: bool| {
            let (tx, job) = channel();
            if let Some(reply) = reply {
                let _ = tx.send(reply);
            }
            drop(tx);
            let asked = if waits { deleted_answer(job, spawn) } else { deleted_answer(job, |_| Err(std::io::Error::other("no threads left"))) };
            asked.recv_timeout(Duration::from_secs(60)).expect("it answers")
        };
        assert!(matches!(answered(Some(Ok(Vec::new())), false), Err(BranchNotDeleted::Unclear(_))), "no wait");
        assert!(matches!(answered(None, true), Err(BranchNotDeleted::Unclear(_))), "the writer stopped");
        assert_eq!(answered(Some(Ok(Vec::new())), true), Ok(Vec::new()), "answered");
        assert_eq!(answered(Some(Err(DeleteJobError::NotOpen)), true), Err(BranchNotDeleted::Moved), "refused");
    }

    /// The window is told of conversations only for a branch seen gone: not for a job's refusal,
    /// an unclear delete or a failure, each by its reason; asked again, the delete names them.
    #[test]
    fn the_window_hears_of_conversations_only_for_a_branch_seen_gone() {
        use BranchNotDeleted::{Failed, InUse, Moved, Unclear};
        use DeleteBranchError::{CannotTell, Current, Held, Main, NoSuchBranch, RecordRemains};
        use archforge_ui_egui::ai_agents::Provider;
        use archforge_ui_egui::chat_store::{Answer, ChatStore, Write};
        for (error, kept) in [
            (DeleteJobError::BranchChanged, Moved),
            (DeleteJobError::Reopened, Moved),
            (DeleteJobError::NotOpen, Moved),
            (DeleteJobError::Delete(CannotTell("why".into())), Unclear("why".into())),
            (DeleteJobError::Delete(DeleteBranchError::InUse), InUse),
            (DeleteJobError::Delete(DeleteBranchError::Failed("why".into())), Failed("why".into())),
            (DeleteJobError::Failed("why".into()), Failed("why".into())),
        ] {
            assert_eq!(not_deleted(error), kept);
        }
        for refused in [Main, Current, RecordRemains, NoSuchBranch, Held] {
            assert!(matches!(not_deleted(DeleteJobError::Delete(refused)), Failed(_)));
        }
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let delete = |at: &Path, name: &str| ProjectHost::delete_branch(&**host, at, name);
        let answer = |asked: Receiver<_>| asked.recv_timeout(Duration::from_secs(60)).expect("the delete answers");
        let moved = |to: &str| assert!(matches!(wait_for_switch(host, &path, to), Ok(Switched::Moved(_))), "{to}");
        assert_eq!(answer(delete(&sandbox.base.join("nowhere"), "a")), Err(Moved));
        assert!(matches!(answer(delete(&path, "a'b")), Err(Failed(_))));
        assert!(matches!(answer(delete(&path, "main")), Err(Failed(_))));
        let release = hold_the_writer(host, &path);
        let switch = host.switch_branch(&path, branch("elsewhere"));
        let stale = delete(&path, "scripted");
        drop(release);
        assert!(matches!(switch.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(Switched::Moved(_))));
        assert_eq!(answer(stale), Err(Moved), "a switch got there first");
        // A conversation only on the branch: unclear, the delete names it to nobody; asked again, it does.
        let keys = archforge_secrets::MemoryStore::new();
        let agents = Arc::new(crate::agents::Agents::with(&sandbox.base.join("agents"), Box::new(keys), archforge_agents::HostEnv::default()));
        let chats = crate::chats::Chats::new(host.clone(), agents);
        let chat = Uuid::v7(1_762_400_000_000, [7; 10]);
        let create =
            Write::Create { chat, title: "On it".into(), provider: Provider::Claude, model: "sonnet".into(), skip: Vec::new(), now: 1_762_437_731 };
        assert!(matches!(chats.write(&path, create).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(Answer::Created { .. })));
        moved("main");
        let asked = std::cell::Cell::new(false);
        let unclear = lock(&host.inner.open)[0].delete_branch_faulted(&branch("elsewhere"), false, false, &asked);
        assert!(matches!(unclear, Err(CannotTell(_))));
        assert_eq!(answer(delete(&path, "elsewhere")), Ok(vec![chat]));
        assert!(!has_branch(&lock(&host.inner.open)[0], "elsewhere"));
    }

    /// Switches to `to` and waits for the answer.
    fn wait_for_switch(host: &Projects, path: &Path, to: &str) -> Result<Switched, SwitchError> {
        host.switch_branch(path, branch(to)).recv_timeout(Duration::from_secs(60)).expect("the switch answers")
    }

    /// What an agent saves lands on the branch in use and only there, and the window can tell which
    /// that is while a write holds the open projects; a closed project is on none.
    #[test]
    fn a_save_lands_on_the_branch_in_use_and_the_window_can_tell_which() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let on = |host: &Projects| ProjectHost::current_branch(host, &path);
        assert_eq!(on(host).as_deref(), Some("main"));
        let head = |name: &str| lock(&host.inner.open)[0].head_of(name).unwrap();
        let main = head("main");
        assert!(matches!(host.switch_branch(&path, branch("elsewhere")).recv_timeout(Duration::from_secs(60)).unwrap(), Ok(Switched::Moved(_))));
        assert_eq!(with_open_lock_held(host, || on(host)).as_deref(), Some("elsewhere"));
        let before = head("elsewhere");
        host.write(&path, model("on the branch"));
        let answer = host.save(&path, None, SavedBy::Agent(None)).recv_timeout(Duration::from_secs(60)).expect("the save answers");
        assert!(matches!(answer, Ok(Saved::Version { .. })), "{answer:?}");
        assert_ne!(head("elsewhere"), before);
        assert_eq!(head("main"), main, "main is as it was");
        close(host, &path).unwrap();
        assert_eq!(on(host), None);
    }

    /// Has the project close and open again just before the next job picks it, as a closing does
    /// it: on the writer's thread the closing's own wait for the writer could not end.
    fn reopened_at_selection(host: &Arc<Projects>, path: &Path) {
        let (late, at) = (host.clone(), path.to_path_buf());
        let reopen = move || {
            let project = lock(&late.inner.open).remove(0);
            settle_reads(&late.inner, &at, Duration::from_secs(30));
            *lock(&late.inner.instances).entry(at.clone()).or_default() += 1;
            project.close().unwrap();
            wait(&late.open(&at)).unwrap();
        };
        lock(&host.inner.restore_faults).push(Fault::AtSelection(Box::new(reopen)));
    }

    /// A close and reopen just before a job picks its project answers `Reopened` and touches
    /// nothing in the new instance, for every job that names the instance it was asked for under.
    #[test]
    fn a_job_is_refused_when_the_project_reopens_just_before_it_picks_it() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let wait_for = Duration::from_secs(60);
        let start = lock(&host.inner.open)[0].head_of("main").unwrap();
        let old = version(host, 1);
        reopened_at_selection(host, &path);
        assert_eq!(host.delete_branch(&path, branch("scripted")).recv_timeout(wait_for).unwrap(), Err(DeleteJobError::Reopened));
        reopened_at_selection(host, &path);
        assert_eq!(host.rename_branch(&path, branch("scripted"), branch("x")).recv_timeout(wait_for).unwrap(), Err(RenameJobError::Reopened));
        reopened_at_selection(host, &path);
        assert_eq!(host.create_branch(&path, branch("made"), start).recv_timeout(wait_for).unwrap(), Err(CreateBranchError::Reopened));
        reopened_at_selection(host, &path);
        assert!(matches!(host.switch_branch(&path, branch("elsewhere")).recv_timeout(wait_for).unwrap(), Err(SwitchError::Reopened)));
        reopened_at_selection(host, &path);
        assert!(matches!(restore_of(host, &path, &old), Err(RestoreError::Reopened)));
        let open = lock(&host.inner.open);
        assert!(has_branch(&open[0], "scripted") && !has_branch(&open[0], "x") && !has_branch(&open[0], "made"));
        assert_eq!(open[0].current_branch().stored(), "main");
    }

    /// Closes the project and opens it again on `stored`, and says what the opening said.
    fn reopened_on(host: &Projects, path: &Path, stored: Option<&str>) -> Opened {
        close(host, path).unwrap();
        wait(&host.open_on(path, stored)).unwrap()
    }

    /// A project opens on the branch it was left on, a name in another case being that branch, and
    /// on `main` otherwise, by its typed reason: gone, unusable, or refused by an opening's checks.
    #[test]
    fn a_project_reopens_on_the_branch_it_was_left_on_or_says_why_not() {
        use BranchNotice::{CannotOpen, Gone};
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        for (stored, on_it) in [("elsewhere", "elsewhere"), ("ELSEWHERE", "elsewhere")] {
            let opened = reopened_on(host, &path, Some(stored));
            assert_eq!((opened.notice, on(host).as_str()), (None, on_it), "{stored}");
            assert_eq!(opened.model.as_deref(), Some(&model("a")), "{stored}: that branch's own model");
        }
        let opened = reopened_on(host, &path, None);
        assert_eq!((opened.notice, on(host).as_str()), (None, "main"), "a preference from before branches");
        assert_eq!(opened.model.as_deref(), Some(&model("b")));
        let opened = reopened_on(host, &path, Some("gone"));
        assert_eq!((opened.notice, on(host).as_str()), (Some(Gone { name: "gone".into() }), "main"));
        for stored in ["a'b", "scripted"] {
            let opened = reopened_on(host, &path, Some(stored));
            assert!(matches!(&opened.notice, Some(CannotOpen { name, .. }) if name == stored), "{stored}: {:?}", opened.notice);
            assert_eq!(on(host), "main", "{stored}");
            assert_eq!(opened.model.as_deref(), Some(&model("b")), "{stored}: main's own model");
        }
    }

    /// A creation record naming the branch the project reopens on leaves it standing.
    #[test]
    fn recovery_keeps_the_branch_the_project_reopens_on() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        for (recorded, stored) in [("elsewhere", "elsewhere"), ("elsewhere", "ELSEWHERE")] {
            let start = lock(&host.inner.open)[0].head_of("elsewhere").unwrap();
            stopped_creation(&path, recorded, "main", &start);
            let opened = reopened_on(host, &path, Some(stored));
            assert_eq!((opened.notice, on(host).as_str()), (None, "elsewhere"), "{stored}");
            assert!(has_branch(&lock(&host.inner.open)[0], "elsewhere") && !path.join(".creating-branch").exists(), "{stored}");
        }
        // Recovery does its work even when the branch it was told about has gone.
        let start = lock(&host.inner.open)[0].head_of("main").unwrap();
        lock(&host.inner.open)[0].run_on_branch("main", "CALL DOLT_BRANCH('halfway')").unwrap();
        stopped_creation(&path, "halfway", "main", &start);
        reopened_on(host, &path, Some("gone"));
        assert!(!has_branch(&lock(&host.inner.open)[0], "halfway") && !path.join(".creating-branch").exists());
    }

    /// Runs `f` on the project at `path`, which the host does not hold, through a server of the
    /// test's own that is stopped before the answer is looked at.
    fn closed<T>(host: &Projects, path: &Path, f: impl FnOnce(&Project) -> Result<T, String>) -> T {
        let dolt = dolt(&host.inner).unwrap();
        let project = Project::open(&dolt, &ServerOptions::new(host.inner.settings.join("servers")), path).unwrap();
        let answer = f(&project);
        project.close().unwrap();
        answer.unwrap()
    }

    /// What a refused opening leaves as it was: the working set of `main` and of `kinds` by their
    /// hashes (rows, fingerprint and settings included), and how many branches there are.
    fn on_disk(host: &Projects, path: &Path) -> Vec<String> {
        closed(host, path, |p| {
            let hash = "SELECT CAST(DOLT_HASHOF_DB('WORKING') AS CHAR)";
            let branches = p.first_on_branch("main", "SELECT CAST(COUNT(*) AS CHAR) FROM dolt_branches");
            [p.first_on_branch("main", hash), p.first_on_branch("kinds", hash), branches].into_iter().collect()
        })
    }

    /// The rows of the open project at `path`.
    fn rows_at(host: &Projects, path: &Path) -> Rows {
        lock(&host.inner.open).iter().find(|p| p.path() == path).unwrap().read_model(&schema(&host.inner).unwrap()).unwrap()
    }

    /// Diagrams of kinds no notation knows, on `main` or on the branch the project was left on,
    /// refuse the opening with their kinds, as the window takes them, before anything is written:
    /// no recovery, no upgrade of an earlier fingerprint, no tab; another open project reads as
    /// before. A branch it could not open on is not read, and one whose kinds cannot be read is not
    /// written.
    #[test]
    fn a_project_holding_diagrams_of_unknown_kinds_is_refused_before_anything_is_written() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let other = wait(&host.create(&sandbox.base.join("q"), "Other")).unwrap().path;
        host.write(&other, model("kept"));
        assert_eq!(host.flush_for_test(&other), Ok(()));
        let others = rows_at(host, &other);
        host.write(&path, short_and_fitted_box().0);
        assert_eq!(saved(host, &path), Ok(true));
        let earlier = format!("UPDATE settings SET `value` = '{}' WHERE `key` = 'model_schema'", archforge_project::EARLIER_MODELS.last().unwrap());
        let start = {
            let open = lock(&host.inner.open);
            let run = |branch: &str, statement: &str| open.iter().find(|p| p.path() == path).unwrap().run_on_branch(branch, statement).unwrap();
            run("main", "CALL DOLT_BRANCH('kinds')");
            for (branch, kind) in [("main", "legacy.kind"), ("kinds", "other.kind")] {
                run(branch, &format!("UPDATE diagram_diagram SET kind = '{kind}'"));
                run(branch, &earlier);
            }
            open.iter().find(|p| p.path() == path).unwrap().head_of("scripted").unwrap()
        };
        close(host, &path).unwrap();
        stopped_creation(&path, "scripted", "main", &start);
        let before = on_disk(host, &path);
        let refused = |kinds: &[&str]| Err(CreateError::UnsupportedKinds { kinds: kinds.iter().map(|k| k.to_string()).collect() });
        let cases =
            [(None, refused(&["legacy.kind"])), (Some("KINDS"), refused(&["other.kind", "legacy.kind"])), (Some("MAIN"), refused(&["legacy.kind"]))];
        for (stored, kinds) in cases {
            assert_eq!(wait(&host.open_on(&path, stored)), kinds, "{stored:?}");
            assert_eq!(open_paths(host), vec![other.clone()], "{stored:?}: no tab, and the other stays open");
            assert_eq!(on_disk(host, &path), before, "{stored:?}: nothing written");
            assert!(path.join(".creating-branch").exists(), "{stored:?}: no recovery");
            assert_eq!(rows_at(host, &other), others, "{stored:?}");
        }
        // With `main` known again, only the branch it was left on refuses it; not left there, it opens.
        closed(host, &path, |p| p.run_on_branch("main", "UPDATE diagram_diagram SET kind = 'er'"));
        assert_eq!(wait(&host.open_on(&path, Some("kinds"))), refused(&["other.kind"]));
        assert!(wait(&host.open(&path)).is_ok());
        // Left on a branch whose kinds cannot be read, it opens on `main`, says why, and that branch
        // (of an earlier fingerprint, which its checks would upgrade) is not written.
        close(host, &path).unwrap();
        closed(host, &path, |p| p.run_on_branch("kinds", "UPDATE diagram_diagram SET kind = REPEAT('x', 262141)"));
        let unread = on_disk(host, &path)[1].clone();
        let opened = wait(&host.open_on(&path, Some("kinds"))).unwrap();
        assert!(
            matches!(&opened.notice, Some(BranchNotice::CannotOpen { name, why }) if name == "kinds" && why.contains("longer than")),
            "{:?}",
            opened.notice
        );
        assert_eq!(lock(&host.inner.open).iter().find(|p| p.path() == path).unwrap().current_branch().stored(), "main");
        close(host, &path).unwrap();
        assert_eq!(on_disk(host, &path)[1], unread, "the branch whose kinds were not read is not written");
    }

    /// The project at `path`, closed, gets the branches `one` and `other` from `main`, which crossed
    /// over the class Loose, and `bad` with the two merged as `dolt merge` does it, which nobody but
    /// Archforge finds fault with. Gives what `main` has.
    fn merged_badly(host: &Projects, path: &Path) -> Rows {
        use serde_json::json;
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let mut s = archforge_notations::NOTATIONS.new_project_session("Shop", counted_ids()).unwrap();
        let package = s.execute("uml.package.add", &json!({ "name": "P" })).unwrap().value["id"].clone();
        let loose = s.execute("uml.class.add", &json!({ "package": package, "name": "Loose" })).unwrap().value["id"].clone();
        let mut after = |command: &str, p: serde_json::Value| {
            s.execute(command, &p).unwrap();
            archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap()
        };
        let named = after("uml.class.set", json!({ "class": loose, "abstract": true }));
        let first = after("uml.class.set", json!({ "class": loose, "abstract": false }));
        let gone = after("element.remove", json!({ "ids": [loose] }));
        let schema = schema(&host.inner).unwrap();
        closed(host, path, |p| {
            let run = |branch: &str, statement: &str| p.run_on_branch(branch, statement).unwrap();
            let save = |on: &str, rows: &Rows| {
                p.set_current_branch(branch(on));
                p.go_by_what_is_there().unwrap();
                p.write_model(&schema, rows).unwrap();
                p.commit("A version").unwrap();
                p.set_current_branch(branch("main"));
            };
            let merge = |into: &str, from: &str| {
                run(into, &format!("CALL DOLT_MERGE('--author', 'Me <me@example.invalid>', '--no-ff', '-m', 'Merged', '{from}')"));
            };
            save("main", &first);
            for (name, clash) in [("one", &gone), ("other", &named)] {
                run("main", &format!("CALL DOLT_BRANCH('{name}')"));
                save(name, clash);
                run(name, &format!("CALL DOLT_BRANCH('{name}-clashes')"));
                save(name, &first);
            }
            for (into, from, rows) in [("one", "other-clashes", &first), ("other", "one-clashes", &gone)] {
                merge(into, from);
                save(into, rows);
            }
            run("one", "CALL DOLT_BRANCH('bad')");
            merge("bad", "other");
            Ok(())
        });
        first
    }

    /// A branch that comes from a bad merge is not opened, switched to or branched from: each says why
    /// and how to take it back, and nothing changes, the project's other branch included. The same
    /// when it is `main`, which then does not open at all. The commands followed, it opens.
    #[test]
    fn a_bad_merge_is_not_opened_until_it_is_taken_back() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        close(host, &path).unwrap();
        let first = merged_badly(host, &path);
        let look = |p: &Project| {
            let names = p.first_on_branch("main", "SELECT CAST(GROUP_CONCAT(CONCAT(name, ' ', hash) ORDER BY name) AS CHAR) FROM dolt_branches");
            let of = |branch: &str| p.first_on_branch(branch, "SELECT CAST(DOLT_HASHOF_DB('WORKING') AS CHAR)");
            [names, of("main"), of("bad"), of("one")].into_iter().collect::<Result<Vec<_>, _>>()
        };
        let before = closed(host, &path, look);
        let (one, other, bad) = closed(host, &path, |p| Ok((p.head_of("one")?, p.head_of("other")?, p.head_of("bad")?)));
        let commands = |branch: &str| {
            let kept = &other[..8];
            format!(
                "in this order. Run them one at a time, and stop when one reports an error.\ndolt branch kept-{kept} {other}\ndolt --branch={branch} reset --hard {one}\n\
                 That takes the branch back to before the merge {bad}.\nThen go on with one of these branches"
            )
        };
        let tells = |why: &str, branch: &str| {
            assert!(why.contains("both had changed Loose. The merge may have lost something.") && why.contains(&commands(branch)), "{why}");
        };
        // Left on it, the project opens on `main` and says why.
        let opened = wait(&host.open_on(&path, Some("bad"))).unwrap();
        match &opened.notice {
            Some(BranchNotice::CannotOpen { name, why }) if name == "bad" => tells(why, "bad"),
            other => panic!("{other:?}"),
        }
        assert_eq!((on(host).as_str(), opened.model.as_deref()), ("main", Some(&first)));
        match wait_for_switch(host, &path, "bad") {
            Err(SwitchError::Checks(why)) => tells(&why.to_string(), "bad"),
            other => panic!("{:?}", other.map(|_| ())),
        }
        match host.create_branch(&path, branch("from-it"), bad.clone()).recv_timeout(Duration::from_secs(60)).unwrap() {
            Err(CreateBranchError::Creation(why)) => tells(&why.to_string(), "bad"),
            other => panic!("{:?}", other.map(|_| ())),
        }
        assert_eq!(on(host), "main");
        close(host, &path).unwrap();
        assert_eq!(closed(host, &path, look), before, "something changed");

        // `main` moves forward to it: the project does not open, wherever it was left.
        closed(host, &path, |p| p.run_on_branch("main", "CALL DOLT_MERGE('bad')"));
        let before = closed(host, &path, look);
        assert!(before[0].contains(&format!("main {bad}")), "{before:?}");
        for stored in [None, Some("main"), Some("bad")] {
            match wait(&host.open_on(&path, stored)) {
                Err(CreateError::Failed { detail }) => tells(&detail, "main"),
                other => panic!("{stored:?}: {:?}", other.map(|_| ())),
            }
            assert_eq!(open_paths(host), Vec::<PathBuf>::new(), "{stored:?}");
        }
        assert_eq!(closed(host, &path, look), before, "something changed");

        // Taken back, it opens with what was there. A merge made while it is open is found when it is
        // asked for once more.
        closed(host, &path, |p| {
            p.run_on_branch("main", &format!("CALL DOLT_BRANCH('kept-{}', '{other}')", &other[..8]))?;
            p.run_on_branch("main", &format!("CALL DOLT_RESET('--hard', '{one}')"))
        });
        assert_eq!(wait(&host.open(&path)).unwrap().model.as_deref(), Some(&first));
        lock(&host.inner.open)[0].run_on_branch("main", "CALL DOLT_MERGE('bad')").unwrap();
        match wait(&host.open(&path)) {
            Err(CreateError::Failed { detail }) => {
                assert!(detail.contains("had changed Loose.") && detail.contains(&format!("\ndolt --branch=main reset --hard {one}\n")), "{detail}");
                assert!(detail.contains(&format!("The version {other} is already on the branch kept-{}.", &other[..8])), "{detail}");
            }
            other => panic!("{:?}", other.map(|_| ())),
        }
        assert_eq!(host.writing(&path).error, Some(WriteError::ChangedOutside), "the window hears that something came in");
    }

    /// A model's rows: a project with a package `Sales` and a UML structure diagram of it.
    fn structure_diagram() -> Rows {
        let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", counted_ids()).unwrap();
        let sales = s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value["id"].as_str().unwrap().to_string();
        s.execute("diagram.add", &serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" })).unwrap();
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap()
    }

    /// The default-diagram binding the rows hold for the package `Sales`: the binding's id and the
    /// id of the diagram it names, as UML's resolver reads it.
    fn sales_binding(rows: &Rows) -> (archforge_mof::Uuid, archforge_mof::Uuid) {
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let mut st = archforge_notations::NOTATIONS.store(counted_ids()).unwrap();
        archforge_mof::rows::restore(&mut st, rows, &tables, &junctions).unwrap();
        let named = |o: &archforge_mof::Obj| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(&st, *o) == "Sales";
        let sales = st.alive().find(named).expect("Sales");
        let [binding] = archforge_diagram::defaults::bindings_of(&st, sales)[..] else { panic!("Sales has one binding") };
        let Ok(archforge_uml::defaults::DefaultDiagram::Bound(d)) = archforge_uml::defaults::resolve(&st, sales) else { panic!("Sales is bound") };
        (st.uuid(binding).unwrap(), st.uuid(d).unwrap())
    }

    /// A package's default-diagram binding comes back from Dolt as it was written (Decision 12,
    /// 396-M2): saved, closed and opened again, Sales's binding keeps its id and names the same
    /// diagram, in the working set and in the version the save made. Then a second diagram, Detail,
    /// is chosen as Sales's default and saved: opened again, the binding keeps its id and names
    /// Detail, the version this save made names Detail, and the version before names the first.
    #[test]
    fn a_saved_default_diagram_binding_keeps_its_id_and_its_diagram_through_dolt() {
        let sandbox = Sandbox::new(None);
        let path = sandbox.project();
        let host = &sandbox.host;
        let written = structure_diagram();
        let bound = sales_binding(&written);
        host.write(&path, written);
        assert_eq!(saved(host, &path), Ok(true));
        close(host, &path).unwrap();
        wait(&host.open(&path)).unwrap();
        assert_eq!(sales_binding(&rows_at(host, &path)), bound, "the working set, opened again");
        let made = version(host, 0);
        let at = lock(&host.inner.open)[0].read_model_at(&schema(&host.inner).unwrap(), &made).unwrap();
        assert_eq!(sales_binding(&at), bound, "the version the save made");
        // Detail made and chosen on the rows read back, with ids apart from the counted ones.
        let mut n = 0u64;
        let later = Box::new(move || {
            n += 1;
            let mut r = [1u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_670_800_000, r)
        });
        let mut s = archforge_notations::NOTATIONS.session_from_rows(&rows_at(host, &path), later).unwrap();
        let st = s.doc();
        let named = |o: &archforge_mof::Obj| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Sales";
        let sales = st.uuid(st.alive().find(named).unwrap()).unwrap().to_string();
        let add = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Detail" });
        let detail = s.execute("diagram.add", &add).unwrap().value["id"].as_str().unwrap().to_string();
        let at = s.token();
        let revision = serde_json::json!({ "history": at.history, "revision": at.revision });
        s.execute("uml.package.default.set", &serde_json::json!({ "package": sales, "diagram": detail, "expected_revision": revision })).unwrap();
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let changed = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
        let rebound = sales_binding(&changed);
        assert_eq!((rebound.0, rebound.1.to_string()), (bound.0, detail), "the choice names Detail on the same binding");
        host.write(&path, changed);
        assert_eq!(saved(host, &path), Ok(true));
        close(host, &path).unwrap();
        wait(&host.open(&path)).unwrap();
        assert_eq!(sales_binding(&rows_at(host, &path)), rebound, "the changed binding, opened again");
        let read = |n: usize| {
            let made = version(host, n);
            lock(&host.inner.open)[0].read_model_at(&schema(&host.inner).unwrap(), &made).unwrap()
        };
        assert_eq!(sales_binding(&read(0)), rebound, "the version the second save made");
        assert_eq!(sales_binding(&read(1)), bound, "the version before it");
    }

    /// A replaced default comes back from Dolt as it was written (397-K): Sales's default Overview,
    /// removed with a replacement, Detail there already or a new empty diagram, is saved, closed
    /// and opened again through the project host, and Sales's binding keeps its id and names the
    /// replacement. Undone and saved again, it names Overview, back with the same id; the version
    /// the first save made still names the replacement.
    #[test]
    fn a_replaced_default_diagram_binding_keeps_its_id_and_names_the_replacement_through_dolt() {
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let rows_of = |st: &archforge_mof::Store| archforge_mof::rows::snapshot(st, &tables, &junctions).unwrap();
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        for create in [false, true] {
            let sandbox = Sandbox::new(None);
            let (path, host) = (sandbox.project(), &sandbox.host);
            let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", counted_ids()).unwrap();
            let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
            let [overview, detail] = ["Overview", "Detail"].map(|name| {
                let add = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": name });
                id(s.execute("diagram.add", &add).unwrap().value)
            });
            let bound = sales_binding(&rows_of(s.doc()));
            assert_eq!(bound.1, overview, "{create}: the first diagram made is the default");
            let at = s.token();
            let mut remove =
                serde_json::json!({ "diagram": overview.to_string(), "expected_revision": { "history": at.history, "revision": at.revision } });
            remove[if create { "create_replacement" } else { "replacement_diagram" }] =
                if create { serde_json::json!({ "name": "New" }) } else { serde_json::json!(detail.to_string()) };
            let removed = s.execute("diagram.remove", &remove).unwrap().value;
            let replacement = archforge_mof::Uuid::parse(removed["replacement"].as_str().unwrap()).unwrap();
            assert_eq!(replacement == detail, !create, "{create}: Detail, or a new diagram");
            let replaced = (bound.0, replacement);
            let round_trip = |rows: Rows| {
                host.write(&path, rows);
                assert_eq!(saved(host, &path), Ok(true), "{create}");
                close(host, &path).unwrap();
                wait(&host.open(&path)).unwrap();
                sales_binding(&rows_at(host, &path))
            };
            assert_eq!(round_trip(rows_of(s.doc())), replaced, "{create}: the binding names the replacement, opened again");
            s.undo().unwrap();
            assert_eq!(round_trip(rows_of(s.doc())), bound, "{create}: undone and saved, it names Overview again");
            let made = version(host, 1);
            let first = lock(&host.inner.open)[0].read_model_at(&schema(&host.inner).unwrap(), &made).unwrap();
            assert_eq!(sales_binding(&first), replaced, "{create}: the version the first save made");
        }
    }

    /// AR-551: a saved project whose UML diagrams an earlier version stored as `uml.class` is
    /// refused, naming that kind as stored, before anything is written: no recovery, no upgrade of
    /// its earlier fingerprint, no tab. Stored as `uml.structure`, the same project opens.
    #[test]
    fn a_project_whose_uml_diagrams_are_stored_as_the_earlier_uml_class_is_refused_and_left_as_it_was() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, structure_diagram());
        assert_eq!(saved(host, &path), Ok(true));
        let earlier = format!("UPDATE settings SET `value` = '{}' WHERE `key` = 'model_schema'", archforge_project::EARLIER_MODELS.last().unwrap());
        let start = {
            let open = lock(&host.inner.open);
            let run = |statement: &str| open[0].run_on_branch("main", statement).unwrap();
            let stored = "SELECT CAST(GROUP_CONCAT(DISTINCT kind) AS CHAR) FROM diagram_diagram";
            assert_eq!(open[0].first_on_branch("main", stored).as_deref(), Ok(archforge_uml::STRUCTURE_DIAGRAM), "saved as the structure kind");
            run("CALL DOLT_BRANCH('kinds')");
            run("UPDATE diagram_diagram SET kind = 'uml.class'");
            run(&earlier);
            open[0].head_of("scripted").unwrap()
        };
        close(host, &path).unwrap();
        stopped_creation(&path, "scripted", "main", &start);
        let before = on_disk(host, &path);
        assert_eq!(wait(&host.open(&path)), Err(CreateError::UnsupportedKinds { kinds: vec!["uml.class".into()] }));
        assert!(open_paths(host).is_empty(), "no tab");
        assert_eq!(on_disk(host, &path), before, "nothing written");
        assert!(path.join(".creating-branch").exists(), "no recovery");
        closed(host, &path, |p| p.run_on_branch("main", "UPDATE diagram_diagram SET kind = 'uml.structure'"));
        assert!(wait(&host.open(&path)).is_ok(), "stored as uml.structure, it opens");
    }

    /// AR-761: a switch to a branch whose UML diagrams an earlier version stored as `uml.class` is
    /// refused, naming that kind as stored and in the window's words, before anything is written
    /// to it: its working set, whose earlier fingerprint the branch's checks would upgrade, and the
    /// branches stay as they were, the conversations waiting on the branch left stay uncommitted,
    /// and the project stays where it was. So is one whose kinds cannot be read. Stored as the one
    /// UML kind, the same branch is switched to.
    #[test]
    fn a_switch_to_a_branch_of_unsupported_kinds_is_refused_before_it_is_written() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, structure_diagram());
        assert_eq!(saved(host, &path), Ok(true));
        let (_, turn) = undone_since_the_save(host, &path);
        let earlier = format!("UPDATE settings SET `value` = '{}' WHERE `key` = 'model_schema'", archforge_project::EARLIER_MODELS.last().unwrap());
        let run = |statement: &str| lock(&host.inner.open)[0].run_on_branch("kinds", statement).unwrap();
        let stored = || {
            let open = lock(&host.inner.open);
            let hash = open[0].first_on_branch("kinds", "SELECT CAST(DOLT_HASHOF_DB('WORKING') AS CHAR)").unwrap();
            (hash, open[0].first_on_branch("main", "SELECT CAST(COUNT(*) AS CHAR) FROM dolt_branches").unwrap())
        };
        let before = host.generation_of(&path);
        let unmoved = |why: &str| assert_eq!((on(host).as_str(), host.generation_of(&path)), ("main", before), "{why}");
        lock(&host.inner.open)[0].run_on_branch("main", "CALL DOLT_BRANCH('kinds')").unwrap();
        run("UPDATE diagram_diagram SET kind = 'uml.class'");
        run(&earlier);
        let left = stored();
        let refused = switch_to(host, &path, "kinds");
        assert!(
            matches!(&refused, Err(SwitchError::UnsupportedKinds { kinds, accepted }) if kinds == &["uml.class"] && accepted == &archforge_notations::NOTATIONS.kinds()),
            "{refused:?}"
        );
        assert_eq!(stored(), left, "nothing written to the branch, and no branch made or removed");
        unmoved("the move");
        // The window's first step refuses it the same way, in the person's words.
        let check = host.begin_branch_switch(&path, "kinds".into()).unwrap();
        let words = format!("{} Nothing was changed.", archforge_ui_egui::unsupported_kinds(&["uml.class".into()]));
        assert_eq!(check.read.recv_timeout(Duration::from_secs(60)).unwrap(), Err(words.into()));
        drop(check);
        assert_eq!(stored(), left, "nothing written by the check");
        unmoved("the check");
        let waited = || {
            let chats = on_writer(&host.inner, &path, |p| p.commit_chats().map_err(|e| e.to_string()));
            assert_eq!(chats.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(true), "the conversations still waited");
        };
        waited();
        // A branch whose kinds cannot be read is not written either, by either step.
        let redone = on_writer(&host.inner, &path, move |p| {
            p.set_change_states(&[(turn, archforge_project::ChangeState::Applied)], &now()).map_err(|e| e.to_string())
        });
        assert_eq!(redone.recv_timeout(Duration::from_secs(60)).unwrap(), Ok(()));
        run("UPDATE diagram_diagram SET kind = REPEAT('x', 262141)");
        let unread = stored();
        let refused = switch_to(host, &path, "kinds");
        assert!(
            matches!(&refused, Err(SwitchError::Checks(archforge_project::Error::Damaged { why, .. })) if why.contains("longer than")),
            "{refused:?}"
        );
        let check = host.begin_branch_switch(&path, "kinds".into()).unwrap();
        let said = check.read.recv_timeout(Duration::from_secs(60)).unwrap();
        assert!(matches!(&said, Err(why) if why.to_string().contains("longer than")), "{said:?}");
        drop(check);
        assert_eq!(stored(), unread, "the branch whose kinds were not read is not written");
        unmoved("unread kinds");
        waited();
        // Back to the structure kind and today's fingerprint, as saved, it is switched to.
        run("CALL DOLT_RESET('--hard')");
        assert!(matches!(switch_to(host, &path, "kinds"), Ok(Switched::Moved(_))));
        assert_eq!(on(host), "kinds");
    }

    /// Once the branch it was left on is read, a `main` whose kinds cannot be read keeps the project
    /// from opening there neither when that branch's kinds are known nor, naming them, when they are
    /// not; an opening that falls back to that `main`, or needs it, is refused with why, before
    /// anything is written to it.
    #[test]
    fn a_main_whose_kinds_cannot_be_read_refuses_only_an_opening_that_needs_it() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, short_and_fitted_box().0);
        assert_eq!(saved(host, &path), Ok(true));
        close(host, &path).unwrap();
        closed(host, &path, |p| {
            p.run_on_branch("main", "CALL DOLT_BRANCH('kinds')")?;
            p.run_on_branch("main", "ALTER TABLE diagram_diagram DROP COLUMN kind")
        });
        let opened = wait(&host.open_on(&path, Some("kinds"))).unwrap();
        assert_eq!(opened.notice, None);
        assert_eq!(lock(&host.inner.open)[0].current_branch().stored(), "kinds");
        close(host, &path).unwrap();
        closed(host, &path, |p| p.run_on_branch("kinds", "UPDATE diagram_diagram SET kind = 'other.kind'"));
        let refused = Err(CreateError::UnsupportedKinds { kinds: vec!["other.kind".into()] });
        assert_eq!(wait(&host.open_on(&path, Some("kinds"))), refused);
        // The branch failing its own checks, the opening would fall back to `main`.
        closed(host, &path, |p| {
            p.run_on_branch("kinds", "UPDATE diagram_diagram SET kind = 'er'")?;
            p.run_on_branch("kinds", "UPDATE settings SET `value` = 'nonsense' WHERE `key` = 'model_schema'")
        });
        let main = || closed(host, &path, |p| p.first_on_branch("main", "SELECT CAST(DOLT_HASHOF_DB('WORKING') AS CHAR)"));
        let before = main();
        for stored in [Some("kinds"), None] {
            let answer = wait(&host.open_on(&path, stored));
            assert!(matches!(&answer, Err(CreateError::Failed { detail }) if detail.contains("kinds cannot be read")), "{stored:?}: {answer:?}");
            assert!(open_paths(host).is_empty(), "{stored:?}");
            assert_eq!(main(), before, "{stored:?}: nothing written to main");
        }
    }

    /// A stored branch whose lookup fails is not read, and so not opened, though its kinds are not
    /// known and a later lookup might find it: the opening goes on to `main` with why (AR-751). One
    /// that is gone opens nowhere; one found is read.
    #[test]
    fn a_stored_branch_whose_lookup_fails_is_left_unread_not_taken_for_none() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        host.write(&path, short_and_fitted_box().0);
        assert_eq!(saved(host, &path), Ok(true));
        close(host, &path).unwrap();
        closed(host, &path, |p| {
            p.run_on_branch("main", "CALL DOLT_BRANCH('kinds')")?;
            p.run_on_branch("kinds", "UPDATE diagram_diagram SET kind = 'other.kind'")
        });
        let (lost, gone, found) = closed(host, &path, |p| {
            let answer = |lookup: Result<SafeBranch, archforge_project::StoredBranch>| known_kinds_only(p, Some("kinds"), |_| lookup);
            let stored = |answer: Result<KindsUnread, CreateError>| answer.map(|unread| unread.stored).map_err(|e| format!("{e:?}"));
            let lost = stored(answer(Err(archforge_project::StoredBranch::CannotOpen("lost".into()))))?;
            let gone = stored(answer(Err(archforge_project::StoredBranch::Gone)))?;
            Ok((lost, gone, known_kinds_only(p, Some("kinds"), |name| p.branch_named(name)).err()))
        });
        assert!(matches!(&lost, Some(archforge_project::StoredBranch::CannotOpen(why)) if why == "lost"), "{lost:?}");
        assert!(gone.is_none(), "{gone:?}");
        assert_eq!(found, Some(CreateError::UnsupportedKinds { kinds: vec!["other.kind".into()] }));
    }

    /// The kinds of two branches are given each once, the first branch's first, at most
    /// [`MOST_UNKNOWN_KINDS`] in all.
    #[test]
    fn the_kinds_of_two_branches_are_given_each_once_up_to_the_most() {
        let names = |range: std::ops::Range<usize>| range.map(|n| format!("k{n:02}")).collect::<Vec<_>>();
        let mut kinds = vec!["b".to_string(), "a".into()];
        add_kinds(&mut kinds, vec!["a".into(), "c".into(), "b".into()]);
        assert_eq!(kinds, ["b", "a", "c"]);
        let mut kinds = names(0..10);
        add_kinds(&mut kinds, names(5..30));
        assert_eq!(kinds, names(0..MOST_UNKNOWN_KINDS));
    }

    /// A saved model and unsaved work on the source that differ in the rows and diagrams.
    fn saved_then_work(host: &Projects, path: &Path, saved_rows: Rows, work: Rows) {
        host.write(path, saved_rows);
        assert_eq!(saved(host, path), Ok(true));
        host.write(path, work);
        assert_eq!(host.flush_for_test(path), Ok(()));
    }

    /// Makes the branch `name` from the work `project` holds.
    fn made_of(project: &Project, name: &str, schema: &ModelSchema) -> Result<BranchCreated, BranchCreationError> {
        project.create_branch_from_work(&branch(name), None, schema)
    }

    /// The unsaved rows reach the new branch, those that were removed and the diagrams too, in
    /// both directions, and stay unsaved there; the source keeps its work and its head.
    #[test]
    fn a_branch_from_current_work_holds_what_is_unsaved() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let schema = schema(&host.inner).unwrap();
        let (with_diagram, _) = short_and_fitted_box();
        let without = model("without");
        let listed = |project: &Project, name: &str| project.branches(50).unwrap().listed.into_iter().find(|b| b.name == name).unwrap().unsaved;
        for (name, saved_rows, work) in [("removes", &with_diagram, &without), ("adds", &without, &with_diagram)] {
            saved_then_work(host, &path, saved_rows.clone(), work.clone());
            let open = lock(&host.inner.open);
            let project = &open[0];
            let start = project.head_of("main").unwrap();
            assert_eq!(made_of(project, name, &schema), Ok(BranchCreated::Listed));
            assert_eq!(&project.check_branch(&branch(name), &schema).unwrap(), work, "{name}: the work was copied");
            assert_eq!(&project.read_model_at(&schema, &start).unwrap(), saved_rows, "{name}: the start is the save");
            assert_eq!(
                project
                    .first_on_branch(name, "SELECT CAST(parent_hash AS CHAR) FROM dolt_commit_ancestors WHERE commit_hash = HASHOF('HEAD')")
                    .unwrap(),
                start
            );
            assert_eq!(listed(project, name), Some(true), "{name}: unsaved there, as Save would commit it");
            assert_eq!((&project.read_model(&schema).unwrap(), project.head_of("main").unwrap()), (work, start), "{name}: the source");
            assert!(project.has_unsaved().unwrap(), "{name}: the source keeps its unsaved work");
        }
        // With nothing unsaved, the new branch has nothing unsaved either.
        assert_eq!(saved(host, &path), Ok(true));
        let open = lock(&host.inner.open);
        assert_eq!(made_of(&open[0], "clean", &schema), Ok(BranchCreated::Listed));
        assert_eq!(listed(&open[0], "clean"), Some(false));
        drop(open);
        // At the creation commit, which has no model tables to copy to until they are prepared.
        let fresh = Sandbox::new(None);
        let path = fresh.project();
        fresh.host.write(&path, model("first"));
        assert_eq!(fresh.host.flush_for_test(&path), Ok(()));
        let open = lock(&fresh.host.inner.open);
        assert_eq!(made_of(&open[0], "early", &schema), Ok(BranchCreated::Listed));
        assert_eq!(open[0].check_branch(&branch("early"), &schema).unwrap(), model("first"));
    }

    /// A stop before or after the copy leaves an unfinished branch for the real recovery, a failed
    /// step undoes it (by a test hook: the failing statement is not real), and the source's unsaved
    /// work is as it was each time.
    #[test]
    fn a_branch_from_current_work_that_stops_or_fails_leaves_the_source_as_it_was() {
        use archforge_project::CreationStep::{ChatCommit, CopyWork, RemoveConversations};
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let schema = schema(&host.inner).unwrap();
        saved_then_work(host, &path, model("saved"), model("work"));
        let source_kept = |what: String| {
            let open = lock(&host.inner.open);
            assert_eq!(open[0].read_model(&schema).unwrap(), model("work"), "{what}");
            assert!(open[0].has_unsaved().unwrap(), "{what}");
        };
        for (n, step) in [CopyWork, RemoveConversations, ChatCommit].into_iter().enumerate() {
            let (stopped, broke) = (format!("stop{n}"), format!("fail{n}"));
            let answer = lock(&host.inner.open)[0].create_branch_halted(&branch(&stopped), None, &schema, (step, false));
            assert!(answer.is_err() && path.join(".creating-branch").exists(), "{step:?}");
            source_kept(format!("stopped at {step:?}"));
            close(host, &path).unwrap();
            wait(&host.open(&path)).unwrap();
            assert!(!has_branch(&lock(&host.inner.open)[0], &stopped) && !path.join(".creating-branch").exists(), "{step:?}: recovery removed it");
            source_kept(format!("reopened after {step:?}"));
            let answer = lock(&host.inner.open)[0].create_branch_halted(&branch(&broke), None, &schema, (step, true));
            assert!(matches!(answer, Err(BranchCreationError::Failed { step: s, .. }) if s == step), "{step:?}: {answer:?}");
            assert!(!has_branch(&lock(&host.inner.open)[0], &broke) && !path.join(".creating-branch").exists(), "{step:?}");
            source_kept(format!("failed at {step:?}"));
        }
    }

    /// So it is in a project that was never saved, whose newest version has no table of the model: whatever step a
    /// new branch stops or fails at, it goes, and its name can be used again.
    #[test]
    fn a_new_branch_that_stops_or_fails_goes_in_a_project_never_saved() {
        use archforge_project::CreationStep::{ChatCommit, CopyWork, MakeBranch, PrepareModel, RemoveConversations};
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let schema = schema(&host.inner).unwrap();
        host.write(&path, model("work"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        for step in [MakeBranch, PrepareModel, CopyWork, RemoveConversations, ChatCommit] {
            let halted = |clean: bool| lock(&host.inner.open)[0].create_branch_halted(&branch("draft"), None, &schema, (step, clean));
            let gone = |what: &str| {
                let open = lock(&host.inner.open);
                assert!(!has_branch(&open[0], "draft") && !path.join(".creating-branch").exists(), "{step:?}: {what}");
                assert_eq!(open[0].read_model(&schema).unwrap(), model("work"), "{step:?}: {what}");
            };
            assert_eq!(halted(true), Err(BranchCreationError::Failed { step, why: "halted".into() }));
            gone("it failed");
            assert!(halted(false).is_err() && path.join(".creating-branch").exists(), "{step:?}");
            close(host, &path).unwrap();
            wait(&host.open(&path)).unwrap();
            gone("it stopped, and the project was opened again");
        }
        let open = lock(&host.inner.open);
        assert_eq!(made_of(&open[0], "draft", &schema), Ok(BranchCreated::Listed));
        assert_eq!(open[0].check_branch(&branch("draft"), &schema).unwrap(), model("work"));
    }

    /// What an earlier new branch left is cleaned up before the next one is made, by the rule of an opening: a branch
    /// that is not finished goes, one that is finished stays, and a damaged record is set aside. So is it before a
    /// branch gets the name that a record has.
    #[test]
    fn what_a_new_branch_left_is_cleaned_up_before_the_next() {
        use archforge_project::CreationStep::{ChatCommit, CopyWork, PrepareModel, RemoveConversations};
        let (sandbox, path) = branched();
        let schema = schema(&sandbox.host.inner).unwrap();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        let record = path.join(".creating-branch");
        for (n, step) in [PrepareModel, CopyWork, RemoveConversations, ChatCommit].into_iter().enumerate() {
            let left = format!("left{n}");
            let leaves = || assert!(project.create_branch_halted(&branch(&left), None, &schema, (step, false)).is_err() && record.exists());
            leaves();
            assert_eq!(made_of(project, &format!("next{n}"), &schema), Ok(BranchCreated::Listed), "{step:?}");
            assert!(!has_branch(project, &left) && !record.exists(), "{step:?}");
            leaves();
            assert_eq!(made_of(project, &left, &schema), Ok(BranchCreated::Listed), "{step:?}: under the same name");
            assert_eq!(project.delete_branch(&branch(&left)).map(|_| ()), Ok(()));
            leaves();
            assert_eq!(project.rename_branch(&branch(&format!("next{n}")), &branch(&left)), Ok(()), "{step:?}: by a rename");
            assert!(has_branch(project, &left) && !record.exists(), "{step:?}");
        }
        // One that is finished, whose record only could not be removed.
        let start = project.head_of("main").unwrap();
        stopped_creation(&path, "left0", "main", &project.first_on_branch("left0", "SELECT HASHOF('HEAD~1')").unwrap());
        assert!(!has_branch(project, "left0"));
        assert_eq!(project.create_branch(&branch("after"), &start, &schema), Ok(BranchCreated::Listed));
        assert!(has_branch(project, "left0") && has_branch(project, "after"));
        std::fs::write(&record, b"broken").unwrap();
        assert_eq!(project.create_branch(&branch("last"), &start, &schema), Ok(BranchCreated::Listed));
        assert!(!record.exists());
    }

    /// Where cleaning up fails too, right after the new branch did, only the reason is what the person reads. The next
    /// one is refused as long as cleaning up fails, and then made.
    #[cfg(unix)]
    #[test]
    fn a_new_branch_is_refused_only_while_the_last_cannot_be_cleaned_up() {
        use archforge_project::{CreationStep::CopyWork, RenameBranchError};
        use std::os::unix::fs::PermissionsExt;
        let (sandbox, path) = branched();
        let schema = schema(&sandbox.host.inner).unwrap();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        // Nothing in the folder can be removed then, so neither can the record.
        let lock_folder = |mode: u32| std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
        let failed = project.create_branch_meanwhile(&branch("left"), None, &schema, |step| {
            if step != CopyWork {
                return Ok(());
            }
            lock_folder(0o500);
            Err("the disk is full".into())
        });
        assert!(matches!(&failed, Err(BranchCreationError::NotCleanedUp { step: CopyWork, .. })), "{failed:?}");
        assert_eq!(not_made(CreateBranchError::Creation(failed.unwrap_err())), BranchRefused::Failed("the disk is full".into()));
        assert_eq!(made_of(project, "next", &schema), Err(BranchCreationError::RecordRemains));
        // Its name is held then, though the list leaves it out, in any case and from either side.
        for (from, to) in [("elsewhere", "LEFT"), ("left", "free")] {
            assert_eq!(project.rename_branch(&branch(from), &branch(to)), Err(RenameBranchError::RecordRemains), "{from} to {to}");
        }
        lock_folder(0o700);
        assert_eq!(made_of(project, "next", &schema), Ok(BranchCreated::Listed));
        assert!(!has_branch(project, "left") && has_branch(project, "next"));
    }

    /// No conversation reaches the new branch, and rows of one not yet committed stay on the source.
    #[test]
    fn a_branch_from_current_work_takes_no_conversations() {
        let (sandbox, path) = branched();
        undone_since_the_save(&sandbox.host, &path);
        let schema = schema(&sandbox.host.inner).unwrap();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        project.run_on_branch("main", "UPDATE chat SET title = 'not committed'").unwrap();
        assert_eq!(made_of(project, "clear", &schema), Ok(BranchCreated::Listed));
        for table in archforge_project::CHAT_TABLES {
            assert_eq!(rows_on(project, "clear", table), 0, "{table}");
        }
        assert_eq!(project.first_on_branch("main", "SELECT CAST(title AS CHAR) FROM chat").unwrap(), "not committed");
        let email = project.first_on_branch("clear", "SELECT CAST(email AS CHAR) FROM dolt_log LIMIT 1").unwrap();
        assert!(!archforge_project::is_version(&email));
        // The version it starts at is checked for scripts as any version is.
        project.run_on_branch("main", "CALL DOLT_BRANCH('guarded')").unwrap();
        project.run_on_branch("guarded", "CREATE PROCEDURE p() SELECT 1").unwrap();
        project.run_on_branch("guarded", "CALL DOLT_COMMIT('-A', '-m', 'x', '--author', 'A Person <a@person>')").unwrap();
        project.set_current_branch(branch("guarded"));
        project.go_by_what_is_there().unwrap();
        assert_eq!(made_of(project, "scriptless", &schema), Err(BranchCreationError::Scripted { what: "stored procedures" }));
        project.set_current_branch(branch("main"));
    }

    /// The writer writes what waits first, and rows it cannot write refuse the branch and keep waiting.
    #[test]
    fn the_writer_writes_what_waits_before_a_branch_from_current_work() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let schema = schema(&host.inner).unwrap();
        let answer =
            |asked: Receiver<Result<BranchCreated, CreateBranchError>>| asked.recv_timeout(Duration::from_secs(60)).expect("the job answers");
        let release = hold_the_writer(host, &path);
        host.write(&path, model("waited"));
        let asked = host.create_branch_from_work(&path, branch("fromwork"));
        drop(release);
        assert_eq!(answer(asked), Ok(BranchCreated::Listed));
        assert_eq!(lock(&host.inner.open)[0].check_branch(&branch("fromwork"), &schema).unwrap(), model("waited"));
        let mut broken = model("c");
        broken.tables.iter_mut().find(|t| !t.is_empty()).unwrap()[0].clear();
        let release = hold_the_writer(host, &path);
        host.write(&path, broken);
        let asked = host.create_branch_from_work(&path, branch("refused"));
        drop(release);
        assert!(matches!(answer(asked), Err(CreateBranchError::Unwritten(_))));
        assert!(host.writing(&path).pending, "the rows are still waiting");
        assert!(!has_branch(&lock(&host.inner.open)[0], "refused"));
        // That write failed, so the timer stops, as after any failed write (a retry would say so).
        lock(&host.inner.writing).get_mut(&path).unwrap().error = None;
        std::thread::sleep(SETTLE * 4);
        assert_eq!(host.writing(&path).error, None, "no timer after a failed write");
        // A branch from a version does not depend on what waits, which does not reach it.
        let start = lock(&host.inner.open)[0].head_of("main").unwrap();
        assert_eq!(answer(host.create_branch(&path, branch("fromversion"), start)), Ok(BranchCreated::Listed));
        host.write(&path, model("b"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
    }

    /// A failure at any step deletes the branch and then the record, and refusals change nothing.
    #[test]
    fn a_creation_that_fails_leaves_the_project_as_it_was() {
        use archforge_project::BranchCreationError::{Failed, NameTaken, NotACommit};
        use archforge_project::CreationStep::{ChatCommit, CheckVersion, MakeBranch, PrepareModel, RemoveConversations};
        let (sandbox, path) = branched();
        undone_since_the_save(&sandbox.host, &path);
        let schema = schema(&sandbox.host.inner).unwrap();
        let open = lock(&sandbox.host.inner.open);
        let project = &open[0];
        let start = project.head_of("main").unwrap();
        let as_it_was =
            |name: &str| !has_branch(project, name) && !path.join(".creating-branch").exists() && project.head_of("main").unwrap() == start;
        // By a test hook just before each step: the failure path is real, the failing statement is not.
        for (n, step) in [MakeBranch, PrepareModel, RemoveConversations, ChatCommit].into_iter().enumerate() {
            let name = format!("fail{n}");
            let answer = project.create_branch_halted(&branch(&name), Some(&start), &schema, (step, true));
            assert!(matches!(answer, Err(Failed { step: s, .. }) if s == step), "{step:?}: {answer:?}");
            assert!(as_it_was(&name), "{step:?}");
        }
        // A commit that does not exist, a start that is none, and names taken in any case.
        let unknown = "0123456789abcdefghijklmnopqrstuv";
        assert!(matches!(project.create_branch(&branch("nowhere"), unknown, &schema), Err(Failed { step: CheckVersion, .. })));
        assert!(as_it_was("nowhere"));
        assert_eq!(project.create_branch(&branch("bad"), "'; DROP DATABASE project; --", &schema), Err(NotACommit));
        assert_eq!(project.create_branch(&branch("ELSEWHERE"), &start, &schema), Err(NameTaken));
        assert_eq!(project.create_branch(&branch("MAIN"), &start, &schema), Err(NameTaken));
    }

    /// The whole of a switch: what waits is written first, the target's rows come back, and the
    /// connections, ledger and generation move once.
    #[test]
    fn a_switch_writes_what_waits_then_moves_to_the_target() {
        use archforge_project::ChangeState::Undone;
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (chat, _) = undone_since_the_save(host, &path);
        let before = host.generation_of(&path);
        host.write(&path, model("c"));
        let moved = switch_to(host, &path, "elsewhere").unwrap();
        assert_eq!(moved, Switched::Moved(Arc::new(model("a"))));
        assert_eq!((on(host).as_str(), host.generation_of(&path)), ("elsewhere", before + 1));
        // The rows that waited went to the branch left.
        assert_eq!(lock(&host.inner.open)[0].check_branch(&branch("main"), &schema(&host.inner).unwrap()).unwrap(), model("c"));
        // A later switch back leaves the ledger empty: Don't save moves nothing back.
        switch_to(host, &path, "main").unwrap();
        assert_eq!(after_dont_save(host, &path, chat), Some(Undone), "the ledger started again");
    }

    /// Each way a switch can fail leaves the branch, the generation and the ledger as they were.
    #[test]
    fn a_failed_switch_moves_nothing() {
        use archforge_project::{ChangeState::Applied, Error};
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let (chat, _) = undone_since_the_save(host, &path);
        let before = host.generation_of(&path);
        let unmoved = || assert_eq!((on(host).as_str(), host.generation_of(&path)), ("main", before));
        assert!(matches!(switch_to(host, &path, "nosuchbranch"), Err(SwitchError::Checks(Error::Damaged { .. }))));
        unmoved();
        assert!(matches!(switch_to(host, &path, "scripted"), Err(SwitchError::Checks(Error::Scripted { what: "triggers", .. }))));
        unmoved();
        // Rows that cannot be written stop it, and stay waiting.
        let mut broken = model("c");
        broken.tables.iter_mut().find(|t| !t.is_empty()).unwrap()[0].clear();
        host.write(&path, broken);
        assert!(matches!(switch_to(host, &path, "elsewhere"), Err(SwitchError::Unwritten(_))));
        unmoved();
        assert!(host.writing(&path).pending, "the rows are still waiting");
        host.write(&path, model("b"));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        // The same case of the same branch is no switch at all.
        assert_eq!(switch_to(host, &path, "MAIN").unwrap(), Switched::AlreadyThere);
        unmoved();
        assert_eq!(after_dont_save(host, &path, chat), Some(Applied), "the ledger still knew the save");
    }

    /// A job asked for between the steps, before the generation moved, is refused; one after is not.
    #[test]
    fn a_job_asked_for_during_a_switch_is_refused_and_a_later_one_is_not() {
        let (sandbox, path) = branched();
        let host = sandbox.host.clone();
        let (late, late_path) = (host.clone(), path.clone());
        let (asked, answer) = channel();
        *lock(&host.inner.before_move) = Some(Box::new(move || {
            late.write(&late_path, model("late"));
            let _ = asked.send(late.save(&late_path, None, nobody()));
        }));
        let before = host.generation_of(&path);
        assert!(matches!(switch_to(&host, &path, "elsewhere"), Ok(Switched::Moved(_))));
        assert_eq!(host.generation_of(&path), before + 1, "moved exactly once");
        let queued = answer.recv_timeout(Duration::from_secs(60)).unwrap();
        assert_eq!(made(queued.recv_timeout(Duration::from_secs(60)).unwrap()), Err(SaveError::BranchChanged));
        assert_eq!(host.flush_for_test(&path), Ok(()));
        assert!(host.writing(&path).error.is_some(), "the write from before the move was recorded");
        host.write(&path, model("after"));
        assert_eq!(saved(&host, &path), Ok(true), "a job asked for after the move is accepted");
    }

    /// A switch asked for before another moved the project is refused and moves nothing.
    #[test]
    fn a_switch_from_before_another_is_refused() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let release = hold_the_writer(host, &path);
        let asked = host.switch_branch(&path, branch("elsewhere"));
        switched(&host.inner, &path);
        drop(release);
        assert!(matches!(asked.recv_timeout(Duration::from_secs(60)).unwrap(), Err(SwitchError::BranchChanged)));
        assert_eq!(on(host), "main");
    }

    /// A lost answer is read back from the branch the connections are on, in any case of its name.
    #[test]
    fn a_lost_switch_answer_is_read_back() {
        let (sandbox, path) = branched();
        let host = &sandbox.host;
        let read = |name: &str| host.read_back_branch(&path, branch(name)).recv_timeout(Duration::from_secs(30)).unwrap();
        assert_eq!(read("elsewhere"), Ok(false));
        // Conversations that cannot be committed do not stop a switch.
        host.inner.fail_chats.store(true, Ordering::SeqCst);
        assert!(matches!(switch_to(host, &path, "elsewhere"), Ok(Switched::Moved(_))));
        assert_eq!((read("elsewhere"), read("ELSEWHERE"), read("main")), (Ok(true), Ok(true), Ok(false)));
        close(host, &path).unwrap();
        assert!(read("elsewhere").is_err(), "a project not open cannot be told");
    }

    /// A store that is locked: no key can be read from it.
    struct Locked;

    impl archforge_secrets::SecretStore for Locked {
        /// Refuses every read, as a locked store does.
        fn get(&self, name: &archforge_secrets::SecretName) -> Result<archforge_secrets::Secret, archforge_secrets::SecretError> {
            Err(archforge_secrets::SecretError::Denied { name: name.to_string(), detail: "locked".into() })
        }
        /// Not used here.
        fn set(&self, _: &archforge_secrets::SecretName, _: &archforge_secrets::Secret) -> Result<(), archforge_secrets::SecretError> {
            Ok(())
        }
        /// Not used here.
        fn delete(&self, _: &archforge_secrets::SecretName) -> Result<archforge_secrets::Deleted, archforge_secrets::SecretError> {
            Ok(archforge_secrets::Deleted::WasAbsent)
        }
    }

    /// A description whose keys cannot be checked is refused, whether the store or the checker is missing.
    #[test]
    fn a_description_that_cannot_be_checked_for_keys_is_not_saved() {
        let unchecked =
            Err(SaveError::Failed("This description could not be checked against your saved API keys, so nothing was saved.".to_string()));
        // Keys that cannot be read, and a host told of no one to check them.
        for keys in [Some(Box::new(Locked) as Box<dyn archforge_secrets::SecretStore>), None] {
            let sandbox = Sandbox::new(keys);
            let (host, path) = (&sandbox.host, sandbox.project());
            host.write(&path, model("a"));
            let before = sandbox.messages();
            assert_eq!(described(host, &path, "Renamed the client"), unchecked);
            assert_eq!(sandbox.messages(), before);
            // A save without a description needs no check.
            assert_eq!(saved(host, &path), Ok(true));
        }
    }

    /// Holds every key read until released, so a test can act while a key check is under way.
    #[derive(Default)]
    struct KeyGate {
        /// Whether reads are held, and how many reads have arrived.
        state: Mutex<(bool, usize)>,
        changed: std::sync::Condvar,
    }

    impl KeyGate {
        /// Holds or lets through the reads to come.
        fn hold(&self, held: bool) {
            *lock(&self.state) = (held, 0);
            self.changed.notify_all();
        }

        /// Waits until a read has arrived and is held.
        fn wait_for_a_read(&self) {
            let guard = lock(&self.state);
            let (state, timeout) = self.changed.wait_timeout_while(guard, Duration::from_secs(60), |s| s.1 == 0).unwrap();
            assert!(!timeout.timed_out() && state.0, "the key check reached the store");
        }
    }

    /// A store with no keys whose reads pass through a [`KeyGate`].
    struct Gated(Arc<KeyGate>);

    impl archforge_secrets::SecretStore for Gated {
        /// Waits at the gate, then finds no key.
        fn get(&self, name: &archforge_secrets::SecretName) -> Result<archforge_secrets::Secret, archforge_secrets::SecretError> {
            let mut state = lock(&self.0.state);
            state.1 += 1;
            self.0.changed.notify_all();
            let _released = self.0.changed.wait_while(state, |s| s.0).unwrap();
            Err(archforge_secrets::SecretError::NotFound { name: name.to_string() })
        }
        /// Not used here.
        fn set(&self, _: &archforge_secrets::SecretName, _: &archforge_secrets::Secret) -> Result<(), archforge_secrets::SecretError> {
            Ok(())
        }
        /// Not used here.
        fn delete(&self, _: &archforge_secrets::SecretName) -> Result<archforge_secrets::Deleted, archforge_secrets::SecretError> {
            Ok(archforge_secrets::Deleted::WasAbsent)
        }
    }

    /// Rows handed over during a described save's key check answer "changed" and commit nothing;
    /// rows for another project do not, as they are not this save's.
    #[test]
    fn rows_handed_over_during_the_key_check_stop_a_described_save() {
        let gate = Arc::new(KeyGate::default());
        let sandbox = Sandbox::new(Some(Box::new(Gated(gate.clone()))));
        let (host, path) = (&sandbox.host, sandbox.project());
        let other = wait(&host.create(&sandbox.base.join("p"), "Other")).unwrap().path;
        let answer = |rx: Receiver<Result<Saved, SaveError>>| made(rx.recv_timeout(Duration::from_secs(60)).expect("the save answers"));

        host.write(&path, model("a"));
        gate.hold(true);
        let asked = host.save(&path, Some("Another project moved".into()), nobody());
        gate.wait_for_a_read();
        host.write(&other, model("z"));
        gate.hold(false);
        assert_eq!(answer(asked), Ok(true));
        assert_eq!(sandbox.messages()[0], "Another project moved");

        host.write(&path, model("b"));
        let before = sandbox.messages();
        gate.hold(true);
        let asked = host.save(&path, Some("This project moved".into()), nobody());
        gate.wait_for_a_read();
        host.write(&path, model("c"));
        gate.hold(false);
        assert_eq!(answer(asked), Err(SaveError::Changed));
        assert_eq!(sandbox.messages(), before, "no version of a state nobody reviewed");

        // The edit that stopped it is kept, and the next save carries it.
        assert_eq!(described(host, &path, "Reviewed again"), Ok(true));
        assert_eq!(sandbox.messages()[0], "Reviewed again");
    }

    /// The application's services wire the key check, so a description reaches the writer.
    #[test]
    fn the_native_services_give_the_host_its_key_check() {
        let sandbox = Sandbox::new(Some(Box::new(archforge_secrets::MemoryStore::new())));
        let host = Arc::new(Projects::new(&sandbox.base.join("wired"), "Archforge test".into()));
        let _services = crate::services::native(host.clone(), sandbox.agents.clone().unwrap(), crate::services::Asks::default());
        assert!(host.inner.keys.get().is_some(), "a description would be refused in the application");
    }

    /// A project whose class skill has the name of a project skill saves, and its model opens again
    /// with both skills.
    #[test]
    fn a_project_whose_class_skill_overrides_a_project_skill_saves_and_opens_again() {
        // The project saved, but its model would not open again.
        let sandbox = Sandbox::named("skills", None);
        let (base, host) = (sandbox.base.clone(), sandbox.host.clone());
        let path = wait(&host.create(&base.join("Documents/Archforge"), "MVPFlowReview")).unwrap().path;
        let mut n = 0u64;
        let ids = move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_670_800_000, r)
        };
        let mut s = archforge_notations::NOTATIONS.new_project_session("MVPFlowReview", Box::new(ids)).unwrap();
        let mut id = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap().to_string();
        id("skill.add", serde_json::json!({ "name": "Review export conventions", "body": "Everywhere." }));
        let package = id("uml.package.add", serde_json::json!({ "name": "Review domain" }));
        let invoice = id("uml.class.add", serde_json::json!({ "package": package, "name": "Invoice" }));
        let diagram = id("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Review domain" }));
        id("diagram.place", serde_json::json!({ "diagram": diagram, "element": invoice, "x": 100, "y": 120 }));
        id("skill.add", serde_json::json!({ "subject": invoice, "name": "Review export conventions", "body": "Invoices only." }));
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
        host.write(&path, rows.clone());
        assert_eq!(saved(&host, &path), Ok(true));
        close(&host, &path).unwrap();
        // Opened again, its rows make a model as the window makes it, with both skills and the class's
        // box on its diagram.
        let back = wait(&host.open(&path)).unwrap();
        assert_eq!(back.model.as_deref(), Some(&rows));
        let more = Box::new(|| archforge_mof::Uuid::v7(1_761_670_900_000, [7; 10]));
        let session = archforge_notations::NOTATIONS.session_from_rows(back.model.as_deref().unwrap(), more).expect("the model opens");
        let st = session.doc();
        let bodies: Vec<String> = archforge_core::skills::skills(st)
            .into_iter()
            .map(|k| st.get(k, archforge_core::skill::BODY).unwrap().as_str().unwrap_or_default().to_string())
            .collect();
        assert_eq!(bodies, ["Everywhere.", "Invoices only."]);
        let d = st.by_uuid(archforge_mof::Uuid::parse(&diagram).unwrap()).unwrap();
        assert_eq!(st.list(d, archforge_diagram::diagram::NODE).unwrap().len(), 1);
        close(&host, &path).unwrap();
        host.shutdown();
        remove_settled(&base);
    }

    /// A model that no table can hold: an unlimited natural past what a cell stores.
    fn unbuildable() -> archforge_mof::Frozen {
        let mut st = archforge_notations::NOTATIONS.store(counted_ids()).unwrap();
        let u = st.universe().clone();
        let class = u.classes().find(|c| u.class_name(*c) == "LiteralUnlimitedNatural").unwrap();
        let value = u.info(class).unwrap().stored.iter().copied().find(|p| u.prop(*p).is_some_and(|x| &*x.name == "value")).unwrap();
        let o = st.create(class).unwrap();
        st.set(o, value, archforge_mof::Value::Unlimited(Some(u64::MAX))).unwrap();
        st.freeze()
    }

    /// A model handed over frozen is built into rows by the writer and written as rows are; one
    /// that cannot be turned into rows fails that write, which says why, and nothing is saved.
    #[test]
    fn the_writer_builds_and_writes_a_frozen_model() {
        let sandbox = Sandbox::new(None);
        let (host, path) = (&sandbox.host, sandbox.project());
        let mut s = archforge_notations::NOTATIONS.new_project_session("Commerce platform", counted_ids()).unwrap();
        s.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap();
        host.write_model(&path, s.doc().freeze(), &archforge_notations::NOTATIONS);
        assert_eq!(saved(host, &path), Ok(true));
        let (tables, junctions) = archforge_notations::NOTATIONS.storage();
        assert_eq!(work(host), archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap(), "the rows of the model handed over");
        host.write_model(&path, unbuildable(), &archforge_notations::NOTATIONS);
        let answer = saved(host, &path);
        let why = host.writing(&path).error.map(|e| e.to_string()).unwrap_or_default();
        assert!(matches!(&answer, Err(SaveError::Failed(e)) if *e == why), "a model that could not be written is not saved: {answer:?}");
        assert!(why.contains("too large to store") && host.writing(&path).pending, "it waits, and the status bar says why: {why}");
        host.write_model(&path, s.doc().freeze(), &archforge_notations::NOTATIONS);
        assert_eq!(saved(host, &path), Ok(false), "the same model again leaves nothing to commit");
        assert_eq!(host.writing(&path), Writing::default(), "and clears the failure");
    }

    /// The host writes, saves and reopens models per project, keeps a project whose rows cannot be
    /// written open, and drops rows for a closed project.
    #[test]
    fn the_host_writes_saves_and_reopens_models_and_drops_rows_for_a_closed_project() {
        let sandbox = Sandbox::named("save", None);
        let (base, host) = (sandbox.base.clone(), sandbox.host.clone());
        let folder = base.join("Documents/Archforge");
        let first = wait(&host.create(&folder, "Commerce platform")).unwrap().path;
        // Rows written and saved come back on opening, with nothing unsaved.
        let shop = model("shop");
        host.write(&first, model("draft"));
        host.write(&first, shop.clone());
        assert!(host.writing(&first).pending, "the rows wait for the changes to settle");
        assert_eq!(saved(&host, &first), Ok(true));
        assert_eq!(host.writing(&first), Writing::default());
        let second = wait(&host.create(&folder, "Library")).unwrap().path;
        // Each project's rows wait apart: writes to the second never displace the first's.
        let crm = model("crm");
        host.write(&first, crm.clone());
        host.write(&second, model("books"));
        assert_eq!(saved(&host, &second), Ok(true));
        // Closed and opened again, the first shows its saved rows and the written ones as unsaved.
        close(&host, &first).unwrap();
        let back = wait(&host.open(&first)).unwrap();
        assert_eq!(back.model.as_deref(), Some(&crm), "the newest rows were written before it closed");
        assert!(back.unsaved);
        // An open project chosen again is read where it is.
        let again = wait(&host.open(&first)).unwrap();
        assert_eq!(again.model.as_deref(), Some(&crm));
        assert_eq!(open_paths(&host).len(), 2);
        // Rows and a save for a project no longer open are dropped.
        close(&host, &second).unwrap();
        host.write(&second, model("stray"));
        assert!(saved(&host, &second).is_err());
        assert_eq!(saved(&host, &first), Ok(true));
        // Rows that cannot be written keep their project open, and the closing says why; the
        // failure is that project's own.
        let third = wait(&host.create(&folder, "Billing")).unwrap().path;
        host.write(&first, Rows::default());
        assert!(saved(&host, &first).is_err());
        assert!(host.writing(&first).error.is_some(), "the status bar says why");
        assert_eq!(host.writing(&third), Writing::default(), "another project's status is its own");
        assert!(close(&host, &first).is_err());
        assert!(open_paths(&host).contains(&first), "it stays open");
        // Another project closes meanwhile; its own rows reached it.
        host.write(&third, model("invoices"));
        close(&host, &third).unwrap();
        // Rows that can be written clear the failure, and it closes.
        host.write(&first, crm.clone());
        assert_eq!(saved(&host, &first), Ok(false), "the same rows again leave nothing to commit");
        assert_eq!(host.writing(&first), Writing::default());
        close(&host, &first).unwrap();
        assert!(open_paths(&host).is_empty());
        host.shutdown();
        remove_settled(&base);
    }
}
