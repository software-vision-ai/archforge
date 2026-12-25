//! The current branch and the branches of a project. Every connection uses the current branch, so
//! every read and write follows it; the list says of each branch whether it holds unsaved work.

use std::fmt;
use std::sync::{Arc, Mutex};

use mysql::prelude::Queryable;

use crate::branch_name::{SafeBranch, UnsafeBranch};
use crate::chat::is_commit;
use crate::creation::{self, BranchStore, CreationRecord, CreationRecovery, Found, Tip};
use crate::model::{ModelSchema, database_connection, database_name, sql, unsaved_tables};
use crate::outside::{Moment, Taken, at};
use crate::saving::reply_lost;
#[cfg(feature = "testing")]
use crate::sessions::Watch;
use crate::sessions::{Hold, Session, Sessions};
use crate::{DATABASE, Error, Project, VersionReader, judge};
use archforge_mof::Uuid;
use archforge_mof::rows::Rows;

/// The most branches listed.
pub const MAX_BRANCHES: usize = 200;
/// The most bytes read of a branch's name: one more than a usable name can have, so a longer one
/// is refused as too long and not cut into a name that fits.
const NAME_BYTES: usize = 513;

/// The current branch, shared by the project and its readers so they all follow it.
pub(crate) type CurrentBranch = Arc<Mutex<SafeBranch>>;

/// The branch `current` holds now.
pub(crate) fn branch_now(current: &CurrentBranch) -> SafeBranch {
    current.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

/// The branches over one connection.
struct OpenBranches(Result<Session, String>);

/// What Dolt says, in no code of its own, when another session has the branch a rename or a delete
/// names.
const IN_USE: &str = "branches in use in other sessions";
/// What Dolt's `-d` says, in no code of its own, of a branch with commits the branch asking lacks.
const UNMERGED: &str = "is not fully merged";

impl OpenBranches {
    /// Where the branch is, both from its one row; `None` if there is no such branch. Only a byte-exact name
    /// counts: `DOLT_BRANCH` is exact, and a record naming `FOO` must not reach a branch `foo`.
    fn tip(&mut self, branch: &SafeBranch) -> Result<Option<Tip>, String> {
        let c = self.0.as_mut().map_err(|e| e.clone())?;
        let query = format!(
            "SELECT LEFT(CAST(name AS CHAR), {NAME_BYTES}), LEFT(CAST(hash AS CHAR), 64), CAST(dirty AS SIGNED) FROM dolt_branches \
             WHERE LOWER(name) = LOWER(?)"
        );
        let rows: Vec<mysql::Row> = c.exec(query, (branch.stored(),)).map_err(|e| e.to_string())?;
        let exact = |row: &&mysql::Row| row.get_opt::<String, usize>(0).and_then(Result::ok).as_deref() == Some(branch.stored());
        let Some(row) = rows.iter().find(exact) else { return Ok(None) };
        let head = row.get_opt::<String, usize>(1).and_then(Result::ok).filter(|hash| is_commit(hash));
        let head = head.ok_or("its head does not read as a commit")?;
        let dirty = row.get_opt::<i64, usize>(2).and_then(Result::ok).ok_or("whether it holds changes cannot be read")? != 0;
        Ok(Some(Tip { head, dirty }))
    }

    /// Whether there is a branch of byte for byte this name.
    fn has(&mut self, branch: &SafeBranch) -> Result<bool, String> {
        Ok(self.tip(branch)?.is_some())
    }

    /// Renames the branch; what the answer is worth is for the caller to read back.
    fn rename(&mut self, from: &SafeBranch, to: &SafeBranch) -> Result<(), String> {
        let c = self.0.as_mut().map_err(|e| e.clone())?;
        c.exec_drop("CALL DOLT_BRANCH('-m', ?, ?)", (from.stored(), to.stored())).map_err(|e| e.to_string())
    }

    /// Deletes the branch, merged or not, unless another session is on it. Dolt's `-d` refuses while
    /// any other session is on the branch, by its database or by a checkout, and only then while it
    /// is not merged; `-D` skips both, and nothing skips only the second (measured on 2.7.7, and so
    /// in 2.7.5's source). So `-D` comes only once `-d` has refused the branch as not merged, and a
    /// session that moves to it between the two is passed over.
    fn delete_unless_in_use(&mut self, branch: &SafeBranch) -> Result<(), String> {
        let c = self.0.as_mut().map_err(|e| e.clone())?;
        match c.exec_drop("CALL DOLT_BRANCH('-d', ?)", (branch.stored(),)) {
            Err(e) if e.to_string().contains(UNMERGED) => c.exec_drop("CALL DOLT_BRANCH('-D', ?)", (branch.stored(),)).map_err(|e| e.to_string()),
            answer => answer.map_err(|e| e.to_string()),
        }
    }
}

/// The branches as cleaning up after a creation asks of them, and its hold on the branch, until this is dropped.
struct Cleaning<'a> {
    sessions: &'a Sessions,
    branches: OpenBranches,
    held: Option<Hold>,
}

impl BranchStore for Cleaning<'_> {
    fn tip(&mut self, branch: &SafeBranch) -> Result<Option<Tip>, String> {
        self.branches.tip(branch)
    }

    fn let_go(&mut self, branch: &SafeBranch) -> Result<(), String> {
        self.held = Some(self.sessions.let_go(&database_name(branch))?);
        Ok(())
    }

    /// Dolt's `-d` refuses while another session is on the branch, and to delete a branch with a commit that
    /// `source` lacks. It does not look at what is uncommitted (measured, Dolt 2.9.0).
    fn delete(&mut self, branch: &SafeBranch, source: &SafeBranch) -> Result<(), String> {
        let c = self.branches.0.as_mut().map_err(|e| e.clone())?;
        c.use_database(&database_name(source)).map_err(|e| e.to_string())?;
        c.exec_drop("CALL DOLT_BRANCH('-d', ?)", (branch.stored(),)).map_err(|e| e.to_string())
    }
}

/// A session the project does not know, as another program's would be: for a test.
#[cfg(feature = "testing")]
pub struct OutsideSession(mysql::Conn);

#[cfg(feature = "testing")]
impl OutsideSession {
    /// The branch this session is on, as Dolt names it.
    pub fn active_branch(&mut self) -> Result<Option<String>, String> {
        let on: Option<Option<String>> = self.0.query_first("SELECT active_branch()").map_err(|e| e.to_string())?;
        Ok(on.flatten())
    }

    /// Runs `statement` on what this session is on.
    pub fn run(&mut self, statement: &str) -> Result<(), String> {
        self.0.query_drop(statement).map_err(|e| e.to_string())
    }

    /// Puts this session on `branch` as a `dolt sql` shell can: on the project's database, with the
    /// branch checked out, rather than on the branch's own database.
    pub fn check_out(&mut self, branch: &str) -> Result<(), String> {
        self.0.query_drop(format!("USE `{DATABASE}`")).map_err(|e| e.to_string())?;
        self.0.exec_drop("CALL DOLT_CHECKOUT(?)", (branch,)).map_err(|e| e.to_string())
    }
}

/// A session of the project's that is closed but not yet dropped by the server: for a test.
#[cfg(feature = "testing")]
pub struct ClosedSession {
    _held: Session,
}

/// A session of the project's, open and idle: for a test.
#[cfg(feature = "testing")]
pub struct OwnSession(Session);

#[cfg(feature = "testing")]
impl OwnSession {
    /// Moves the session to `branch`.
    pub fn use_branch(&mut self, branch: &str) -> Result<(), String> {
        self.0.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())
    }

    /// The branch this session is on, as Dolt names it.
    pub fn active_branch(&mut self) -> Result<Option<String>, String> {
        let on: Option<Option<String>> = self.0.query_first("SELECT active_branch()").map_err(|e| e.to_string())?;
        Ok(on.flatten())
    }
}

/// A step of making a branch, as a failure names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreationStep {
    CheckName,
    CheckVersion,
    WriteRecord,
    MakeBranch,
    PrepareModel,
    /// Reading the source's unsaved rows and its head.
    ReadWork,
    /// Writing those rows to the new branch.
    CopyWork,
    RemoveConversations,
    ChatCommit,
    RemoveRecord,
}

/// A branch that was made. Its chat commit marks it finished, so nothing after that undoes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchCreated {
    /// The record is gone and the branch is listed.
    Listed,
    /// The record could not be removed. The branch is complete but left out of the list, and
    /// another creation is refused, until the next opening removes the record.
    RecordStays { why: String },
}

/// Why a branch was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchCreationError {
    /// A record from an earlier creation remains, until the next opening clears it.
    RecordRemains,
    /// A branch of that name exists, in any case, or may still, as a delete of it is unsettled.
    NameTaken,
    /// The start is not a commit hash.
    NotACommit,
    /// Something other than Archforge changed the branch in use, so its rows are not the work on screen.
    ChangedOutside,
    /// The version holds these scripts, which Archforge does not run.
    Scripted { what: &'static str },
    /// `step`, before the chat commit or that itself, failed, and there is no record any more. There is no
    /// branch either, or `why` says that it stays, and for what.
    Failed { step: CreationStep, why: String },
    /// `step`, before the chat commit, failed and cleaning up did too. The record stays, so the
    /// next opening finishes it.
    NotCleanedUp { step: CreationStep, why: String, cleaning: String },
}

impl fmt::Display for BranchCreationError {
    /// The reason in English, for logs; the dialog words its own.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BranchCreationError::RecordRemains => f.write_str("the last new branch is not cleaned up yet"),
            BranchCreationError::NameTaken => f.write_str("a branch of that name exists"),
            BranchCreationError::NotACommit => f.write_str("the start is not a commit hash"),
            BranchCreationError::ChangedOutside => Error::ChangedOutside.fmt(f),
            BranchCreationError::Scripted { what } => write!(f, "the version holds {what}, which Archforge does not run"),
            BranchCreationError::Failed { step, why } => write!(f, "{step:?} failed: {why}"),
            BranchCreationError::NotCleanedUp { step, why, cleaning } => write!(f, "{step:?} failed: {why}; cleaning up failed: {cleaning}"),
        }
    }
}

impl std::error::Error for BranchCreationError {}

/// Why a branch was not renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameBranchError {
    /// `main` keeps its name, in any case.
    Main,
    /// No branch has exactly this name.
    NoSuchBranch,
    /// A branch has the new name, in any case, this one included.
    NameTaken,
    /// A creation record names one of the two, until the next opening clears it.
    RecordRemains,
    /// Another program's session on the project's server is on the branch, so it was not renamed.
    /// This Archforge's own sessions are no reason: they let go of it first.
    InUse,
    /// The rename did not happen; Dolt's own words.
    Failed(String),
    /// The reply was lost and where the branch is could not be read. Until the same rename is asked
    /// again or the project closes, nothing is written to either name if it is the branch in use.
    CannotTell(String),
}

impl fmt::Display for RenameBranchError {
    /// The reason in English, for logs; the dialog words its own.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenameBranchError::Main => f.write_str("main cannot be renamed"),
            RenameBranchError::NoSuchBranch => f.write_str("there is no such branch"),
            RenameBranchError::NameTaken => f.write_str("a branch of that name exists"),
            RenameBranchError::RecordRemains => f.write_str("the last new branch is not cleaned up yet"),
            RenameBranchError::InUse => f.write_str("another program is using the branch"),
            RenameBranchError::Failed(why) | RenameBranchError::CannotTell(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for RenameBranchError {}

/// Why a branch was not deleted, or whether it was cannot be said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteBranchError {
    /// `main` stays, in any case.
    Main,
    /// The branch in use stays, in any case.
    Current,
    /// A creation record names it: the next opening deals with it.
    RecordRemains,
    /// No branch has exactly this name.
    NoSuchBranch,
    /// An unclear rename holds the project until it is settled or closes.
    Held,
    /// Another program's session on the project's server is on the branch, so it was not deleted.
    /// This Archforge's own sessions are no reason: they let go of it first.
    InUse,
    /// It is still there, or what it held could not be read; nothing was deleted.
    Failed(String),
    /// Whether it went cannot be told. Asking for the same delete again settles it.
    CannotTell(String),
}

impl fmt::Display for DeleteBranchError {
    /// The reason in English, for logs; the dialog words its own.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeleteBranchError::Main => f.write_str("main cannot be deleted"),
            DeleteBranchError::Current => f.write_str("the branch in use cannot be deleted"),
            DeleteBranchError::RecordRemains => f.write_str("the last new branch is not cleaned up yet"),
            DeleteBranchError::NoSuchBranch => f.write_str("there is no such branch"),
            DeleteBranchError::Held => f.write_str("whether a branch was renamed cannot be told"),
            DeleteBranchError::InUse => f.write_str("another program is using the branch"),
            DeleteBranchError::Failed(why) | DeleteBranchError::CannotTell(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for DeleteBranchError {}

/// Why a project did not open on the branch it was left on; it is on `main`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredBranch {
    /// The project no longer has it.
    Gone,
    /// Its name is not safe to use, or it did not pass what an opening checks.
    CannotOpen(String),
}

impl fmt::Display for StoredBranch {
    /// The reason in English, for logs; the status bar words its own.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoredBranch::Gone => f.write_str("the branch is no longer in this project"),
            StoredBranch::CannotOpen(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for StoredBranch {}

/// A step that did not go on: `clean` is false when a test stops as a crash would. `made` is false when it is
/// known that this creation has not made the branch: one of its name is another's then.
struct Halted {
    step: CreationStep,
    why: String,
    clean: bool,
    made: bool,
}

/// Told of each step before it runs; a test's answer stands in for that step failing or a stop.
type StepWatch<'a> = &'a mut dyn FnMut(CreationStep) -> Result<(), Halted>;

/// Maps a failure of `step` to its halt.
fn failed<E: fmt::Display>(step: CreationStep) -> impl Fn(E) -> Halted {
    move |e| Halted { step, why: e.to_string(), clean: true, made: step != CreationStep::MakeBranch }
}

/// One branch of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedBranch {
    /// The name as the project holds it.
    pub name: String,
    /// The name to use, or why it cannot be opened.
    pub usable: Result<SafeBranch, UnsafeBranch>,
    /// Whether connections use this branch now.
    pub current: bool,
    /// Whether it holds changes to the model that are not saved: conversations do not count. None
    /// when it holds changes that cannot be looked at, as its name cannot be used.
    pub unsaved: Option<bool>,
}

/// The branches of a project, by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Branches {
    pub listed: Vec<ListedBranch>,
    /// Whether there are more than the list holds.
    pub cut: bool,
}

impl Project {
    /// The branch every connection of this project uses.
    pub fn current_branch(&self) -> SafeBranch {
        branch_now(&self.branch)
    }

    /// Points every later connection at `branch`, and nothing more: the caller has already done
    /// what leaving one branch for another takes. Nothing is known of another branch until
    /// [`Project::prepare_model`], so until then nothing is written to it.
    pub fn set_current_branch(&self, branch: SafeBranch) {
        if self.current_branch() != branch {
            self.point_at(branch);
            self.go_by(None);
        }
    }

    /// Points every later connection at `branch`.
    fn point_at(&self, branch: SafeBranch) {
        *self.branch.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = branch;
    }

    /// Moves this project to `branch`, whose rows as `taken` has them go on screen
    /// ([`Project::take_branch`]): connections follow it, and the change ledger starts again, as on
    /// opening.
    pub fn move_to_branch(&self, branch: SafeBranch, taken: Taken) {
        self.point_at(branch);
        self.go_by(Some(taken));
        self.forget_changes();
    }

    /// Runs `statement` on `branch`, for a test to shape a branch with.
    #[cfg(feature = "testing")]
    pub fn run_on_branch(&self, branch: &str, statement: &str) -> Result<(), String> {
        let mut c = self.sessions.open().map_err(|e| e.to_string())?;
        c.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())?;
        c.query_drop(statement).map_err(|e| e.to_string())
    }

    /// The head of `branch`, for a test to record as a start.
    #[cfg(feature = "testing")]
    pub fn head_of(&self, branch: &str) -> Result<String, String> {
        let mut c = self.sessions.open().map_err(|e| e.to_string())?;
        c.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())?;
        crate::chat::head(&mut c)
    }

    /// Runs `query` on `branch` and gives its first column as text, for a test to look with.
    #[cfg(feature = "testing")]
    pub fn first_on_branch(&self, branch: &str, query: &str) -> Result<String, String> {
        let mut c = self.sessions.open().map_err(|e| e.to_string())?;
        c.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())?;
        let row: Option<mysql::Row> = c.query_first(query).map_err(|e| e.to_string())?;
        row.and_then(|r| r.get_opt::<String, usize>(0)).and_then(Result::ok).ok_or_else(|| "no text".to_string())
    }

    /// [`Project::create_branch`], halted just before `step`: a stop as a crash would, or a failure.
    #[cfg(feature = "testing")]
    pub fn create_branch_halted(
        &self,
        name: &SafeBranch,
        start: Option<&str>,
        schema: &ModelSchema,
        halt: (CreationStep, bool),
    ) -> Result<BranchCreated, BranchCreationError> {
        let (step, clean) = halt;
        let mut watch = |s: CreationStep| if s == step { Err(Halted { clean, ..failed(step)("halted") }) } else { Ok(()) };
        match start {
            Some(start) => self.create_branch_watched(name, start, None, schema, &mut watch),
            None => self.create_branch_from_work_watched(name, None, schema, &mut watch),
        }
    }

    /// [`Project::create_branch_from_work`], telling `meanwhile` of each step just before it. It acts as
    /// another program might, or fails the step with why.
    #[cfg(feature = "testing")]
    pub fn create_branch_meanwhile(
        &self,
        name: &SafeBranch,
        work: Option<&Rows>,
        schema: &ModelSchema,
        mut meanwhile: impl FnMut(CreationStep) -> Result<(), String>,
    ) -> Result<BranchCreated, BranchCreationError> {
        self.create_branch_from_work_watched(name, work, schema, &mut |step| meanwhile(step).map_err(failed(step)))
    }

    /// [`Project::rename_branch`] with its answer and its read-back shaped by a test: whether the
    /// rename lands, whether its reply comes, and whether where the branch is can be read.
    #[cfg(feature = "testing")]
    pub fn rename_branch_faulted(
        &self,
        from: &SafeBranch,
        to: &SafeBranch,
        lands: bool,
        answered: bool,
        readable: bool,
    ) -> Result<(), RenameBranchError> {
        let ask = |store: &mut OpenBranches| {
            let done = if lands { store.rename(from, to) } else { Ok(()) };
            done.and_then(|()| if answered { Ok(()) } else { Err("the reply was lost".to_string()) })
        };
        let read = || if readable { self.where_is(from, to) } else { Err("it cannot be read".to_string()) };
        self.rename_steps(from, to, |db| self.sessions.let_go(db), ask, read)
    }

    /// [`Project::rename_branch`] with `meanwhile` run once this project's own sessions have let go
    /// of `from`, just before the rename is asked for, and `answered` once Dolt has answered.
    #[cfg(feature = "testing")]
    pub fn rename_branch_meanwhile(
        &self,
        from: &SafeBranch,
        to: &SafeBranch,
        meanwhile: impl FnOnce(),
        answered: impl FnOnce(),
    ) -> Result<(), RenameBranchError> {
        let ask = |store: &mut OpenBranches| {
            meanwhile();
            let answer = store.rename(from, to);
            answered();
            answer
        };
        self.rename_steps(from, to, |db| self.sessions.let_go(db), ask, || self.where_is(from, to))
    }

    /// [`Project::rename_branch`] with this project's own sessions let go of within `budget`, for a
    /// test to see the budget hold: `received` runs on the release's thread as each request reaches
    /// it, before the budget is looked at, `started` just before one is started, and `answered` on
    /// this thread after each answer.
    #[cfg(feature = "testing")]
    pub fn rename_branch_watched(
        &self,
        from: &SafeBranch,
        to: &SafeBranch,
        budget: std::time::Duration,
        received: impl Fn() + Send + 'static,
        started: impl Fn() + Send + 'static,
        answered: impl Fn() + 'static,
    ) -> Result<(), RenameBranchError> {
        let watch = Watch { received: Box::new(received), started: Box::new(started), answered: Box::new(answered) };
        let let_go = |db: &str| self.sessions.let_go_within(db, budget, watch);
        self.rename_steps(from, to, let_go, |store| store.rename(from, to), || self.where_is(from, to))
    }

    /// A session on `branch` that this project does not know, as another program's would be, for a
    /// test to hold.
    #[cfg(feature = "testing")]
    pub fn outside_session_on(&self, branch: &str) -> Result<OutsideSession, String> {
        let mut c = self.server().connect().map_err(|e| e.to_string())?;
        c.query_drop(format!("USE `project/{branch}`")).map_err(|e| e.to_string())?;
        Ok(OutsideSession(c))
    }

    /// A session of this project's on `branch`, open, for a test to hold.
    #[cfg(feature = "testing")]
    pub fn own_session_on(&self, branch: &str) -> Result<OwnSession, String> {
        let mut c = OwnSession(self.sessions.open().map_err(|e| e.to_string())?);
        c.use_branch(branch)?;
        Ok(c)
    }

    /// A session of this project's on `branch`, closed as every one is, but held open on the server
    /// as the server may hold one a while after it is closed, for a test.
    #[cfg(feature = "testing")]
    pub fn closed_session_on(&self, branch: &str) -> Result<ClosedSession, String> {
        let OwnSession(c) = self.own_session_on(branch)?;
        Ok(ClosedSession { _held: c.closed() })
    }

    /// How many of this project's sessions it knows of now, for a test to see closed ones forgotten.
    #[cfg(feature = "testing")]
    pub fn sessions_known(&self) -> usize {
        self.sessions.known()
    }

    /// Renames the branch `from` to `to`, on the writer only. A branch this project is on stays
    /// current under its new name. Conversations and unsaved work go with it, and a rename does not
    /// move the switch generation, so jobs already asked for still run.
    ///
    /// Names are compared as Dolt stores them, where `foo` and `Foo` are one name, so a rename to
    /// the same stored name in another case is refused as taken. That is no limit on what a person
    /// types: [`SafeBranch::typed`] encodes anything not lower case, so `foo` and `Foo` from the
    /// dialog are two different stored names and both allowed.
    pub fn rename_branch(&self, from: &SafeBranch, to: &SafeBranch) -> Result<(), RenameBranchError> {
        self.rename_steps(from, to, |db| self.sessions.let_go(db), |store| store.rename(from, to), || self.where_is(from, to))
    }

    /// The rename, from and to, whose outcome could not be told.
    fn unclear(&self) -> std::sync::MutexGuard<'_, Option<(SafeBranch, SafeBranch)>> {
        self.unclear_rename.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether a rename of the branch in use has an unknown outcome.
    pub(crate) fn branch_is_unclear(&self) -> bool {
        self.unclear().as_ref().is_some_and(|(from, _)| from.same_branch(&self.current_branch()))
    }

    /// Whether `from` and `to` exist, over a connection of its own, as the one that asked may be
    /// the one that was lost, and on `main`, which no unclear rename can be.
    fn where_is(&self, from: &SafeBranch, to: &SafeBranch) -> Result<(bool, bool), String> {
        let mut store = OpenBranches(database_connection(&self.sessions, &SafeBranch::default()).map_err(|e| e.to_string()));
        Ok((store.has(from)?, store.has(to)?))
    }

    /// The rename has happened: a branch in use stays current under its new name.
    fn renamed(&self, from: &SafeBranch, to: &SafeBranch) {
        if from.same_branch(&self.current_branch()) {
            self.point_at(to.clone());
        }
    }

    /// [`Project::rename_branch`], `let_go` letting go of the branch's database, `ask` making the
    /// rename and `read` saying which of the names exist. Dolt's success is taken as the rename done. Its failure is read back, as the reply
    /// can be what was lost: only "still at the old name" is a failure, and not being able to tell
    /// holds the project until the same rename is asked for again or it closes.
    fn rename_steps(
        &self,
        from: &SafeBranch,
        to: &SafeBranch,
        let_go: impl FnOnce(&str) -> Result<Hold, String>,
        ask: impl FnOnce(&mut OpenBranches) -> Result<(), String>,
        read: impl Fn() -> Result<(bool, bool), String>,
    ) -> Result<(), RenameBranchError> {
        let failed = |why: String| RenameBranchError::Failed(why);
        if from.same_branch(&SafeBranch::default()) {
            return Err(RenameBranchError::Main);
        }
        if self.names_unclear_delete(from) || self.names_unclear_delete(to) {
            return Err(RenameBranchError::CannotTell("an earlier delete of this branch is not settled".into()));
        }
        if self.unclear().as_ref().is_some_and(|(was, then)| was == from && then == to) {
            match read() {
                Ok((true, false)) => *self.unclear() = None,
                Ok((false, true)) => {
                    *self.unclear() = None;
                    self.renamed(from, to);
                    return Ok(());
                }
                other => return Err(RenameBranchError::CannotTell(other.err().unwrap_or_else(|| "neither name, or both, can be found".into()))),
            }
        } else if self.branch_is_unclear() {
            return Err(RenameBranchError::CannotTell("an earlier rename of this branch is not settled".into()));
        }
        if let Found::Good(record) = creation::read(self.path())
            && (record.branch.same_branch(to) || record.branch.same_branch(from))
        {
            return Err(RenameBranchError::RecordRemains);
        }
        // Over a connection on `main`, which stays good whatever becomes of the branch.
        let mut store = OpenBranches(self.connection_to(&SafeBranch::default()).map_err(|e| e.to_string()));
        if !store.has(from).map_err(failed)? {
            return Err(RenameBranchError::NoSuchBranch);
        }
        if self.branch_name_taken(to).map_err(|e| failed(e.to_string()))? {
            return Err(RenameBranchError::NameTaken);
        }
        // Dolt refuses while any other session has the branch as its database, idle or not
        // (measured on 2.7.5). Its `--force` would pass over another program's session and overwrite
        // a branch named `to`, so it is never used: this project's own sessions let go first, held
        // off the branch until the answer is read, and a refusal left is another program's.
        let held = let_go(&database_name(from)).map_err(failed)?;
        let Err(why) = ask(&mut store) else {
            self.renamed(from, to);
            return Ok(());
        };
        match read() {
            Ok((false, true)) => {
                self.renamed(from, to);
                Ok(())
            }
            // Only when no session of this project's entered during the hold, there or gone since:
            // one that waited past its budget is no other program's.
            Ok((true, false)) if why.contains(IN_USE) && !held.entered() => Err(RenameBranchError::InUse),
            Ok((true, false)) => Err(failed(why)),
            _ => {
                *self.unclear() = Some((from.clone(), to.clone()));
                Err(RenameBranchError::CannotTell(why))
            }
        }
    }

    /// [`Project::delete_branch`] shaped by a test: whether the delete lands, whether where the
    /// branch is can be read, and `asked` set if the delete was asked for at all.
    #[cfg(feature = "testing")]
    pub fn delete_branch_faulted(
        &self,
        branch: &SafeBranch,
        lands: bool,
        readable: bool,
        asked: &std::cell::Cell<bool>,
    ) -> Result<Vec<Uuid>, DeleteBranchError> {
        let ask = |store: &mut OpenBranches| {
            asked.set(true);
            if lands { store.delete_unless_in_use(branch) } else { Err("the reply was lost".to_string()) }
        };
        self.delete_steps(branch, ask, |name| if readable { self.branch_is_there(name) } else { Err("it cannot be read".to_string()) })
    }

    /// [`Project::delete_branch`] with `meanwhile` run once this project's own sessions have let go
    /// of `branch`, just before the delete is asked for.
    #[cfg(feature = "testing")]
    pub fn delete_branch_meanwhile(&self, branch: &SafeBranch, meanwhile: impl FnOnce()) -> Result<Vec<Uuid>, DeleteBranchError> {
        let ask = |store: &mut OpenBranches| {
            meanwhile();
            store.delete_unless_in_use(branch)
        };
        self.delete_steps(branch, ask, |name| self.branch_is_there(name))
    }

    /// Deletes the branch for good, on the writer only, and answers the conversations that held
    /// only there, for their private folders to be let go: none unless the branch is seen gone.
    /// Another program's session on the branch refuses it; this project's own sessions there let go
    /// of it first, so a read on the branch at that moment fails; it never answers for something
    /// else. No reader starts on it, as readers follow the current branch, which this refuses.
    pub fn delete_branch(&self, branch: &SafeBranch) -> Result<Vec<Uuid>, DeleteBranchError> {
        self.delete_steps(branch, |store| store.delete_unless_in_use(branch), |name| self.branch_is_there(name))
    }

    /// Whether `branch` exists, over a connection of its own on `main`.
    fn branch_is_there(&self, branch: &SafeBranch) -> Result<bool, String> {
        let mut store = OpenBranches(database_connection(&self.sessions, &SafeBranch::default()).map_err(|e| e.to_string()));
        store.has(branch)
    }

    /// The delete whose outcome is unknown.
    fn unclear_delete(&self) -> std::sync::MutexGuard<'_, Option<(SafeBranch, Vec<Uuid>)>> {
        self.unclear_delete.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether `name` is that of a delete whose outcome is unknown: until that is settled nothing
    /// may change what the name means, or asking again would answer for another branch.
    fn names_unclear_delete(&self, name: &SafeBranch) -> bool {
        self.unclear_delete().as_ref().is_some_and(|(was, _)| was.same_branch(name))
    }

    /// [`Project::delete_branch`], `ask` deleting and `read` saying whether a branch exists. The
    /// read decides, whatever the answer was: only "still there" is a refusal or a failure. Not
    /// being able to tell keeps what it held, so that asking again answers as the first would have.
    fn delete_steps(
        &self,
        branch: &SafeBranch,
        ask: impl FnOnce(&mut OpenBranches) -> Result<(), String>,
        read: impl Fn(&SafeBranch) -> Result<bool, String>,
    ) -> Result<Vec<Uuid>, DeleteBranchError> {
        let failed = |why: String| DeleteBranchError::Failed(why);
        if branch.same_branch(&SafeBranch::default()) {
            return Err(DeleteBranchError::Main);
        }
        // An earlier try is settled first: its branch may be the one in use by now.
        let earlier = self.unclear_delete().clone().filter(|(was, _)| was.same_branch(branch));
        if let Some((was, chats)) = earlier {
            match read(&was) {
                Ok(false) => {
                    *self.unclear_delete() = None;
                    return Ok(chats);
                }
                Ok(true) => *self.unclear_delete() = None,
                Err(why) => return Err(DeleteBranchError::CannotTell(why)),
            }
        }
        if branch.same_branch(&self.current_branch()) {
            return Err(DeleteBranchError::Current);
        }
        if let Found::Good(record) = creation::read(self.path())
            && record.branch.same_branch(branch)
        {
            return Err(DeleteBranchError::RecordRemains);
        }
        if self.unclear_delete().is_some() {
            return Err(DeleteBranchError::CannotTell("another delete is not settled".into()));
        }
        let connected = self.connection_to(&SafeBranch::default());
        if matches!(connected, Err(Error::BranchUnclear { .. })) {
            return Err(DeleteBranchError::Held);
        }
        let mut store = OpenBranches(connected.map_err(|e| e.to_string()));
        if !store.has(branch).map_err(failed)? {
            return Err(DeleteBranchError::NoSuchBranch);
        }
        let chats = self.version_reader().chats_only_on(branch).map_err(|e| failed(e.to_string()))?;
        // As before a rename: this project's own sessions let go first, held off the branch until
        // the answer is read, so a refusal for a session on it is another program's.
        let held = self.sessions.let_go(&database_name(branch)).map_err(failed)?;
        let asked = ask(&mut store);
        match read(branch) {
            Ok(false) => Ok(chats),
            // Only when no session of this project's entered during the hold, as for a rename.
            Ok(true) => match asked {
                Err(why) if why.contains(IN_USE) && !held.entered() => Err(DeleteBranchError::InUse),
                asked => Err(failed(asked.err().unwrap_or_else(|| "the branch is still there".into()))),
            },
            Err(why) => {
                *self.unclear_delete() = Some((branch.clone(), chats));
                Err(DeleteBranchError::CannotTell(why))
            }
        }
    }

    /// Makes the branch `name` at the version `start`, with no conversations. On the writer only.
    /// A version holding triggers, procedures or events is refused first, as an opening refuses
    /// them, so none can run, and so is one that comes from a merge not to be trusted. Then, in this
    /// order: the record, the branch, its model tables, the inherited conversations removed, the chat
    /// commit that marks it finished, and the record removed. If anything fails up to that commit, the branch
    /// is deleted when it is still exactly the version, and stays otherwise, which the failure says; then the
    /// record goes. After it the branch is finished and stays, whatever becomes of the record.
    ///
    /// Start a branch here… asks for this at the version shown.
    pub fn create_branch(&self, name: &SafeBranch, start: &str, schema: &ModelSchema) -> Result<BranchCreated, BranchCreationError> {
        self.create_branch_watched(name, start, None, schema, &mut |_| Ok(()))
    }

    /// Makes the branch `name` at the newest version, with the work's rows and no conversations, as
    /// [`Project::create_branch`] does, and the rows copied once its model tables are prepared.
    /// On the writer only, once what waits is written. The source keeps its own unsaved work and
    /// its conversations, committed or not: only the model's rows are read from it.
    ///
    /// Work that the source does not hold is given as `work`, and the source is not read. After a change from
    /// outside that is the work on screen beside that change, and the branch starts at the last version before
    /// it, so that a merge of the two branches has both. That version need not be on the source any more.
    pub fn create_branch_from_work(
        &self,
        name: &SafeBranch,
        work: Option<&Rows>,
        schema: &ModelSchema,
    ) -> Result<BranchCreated, BranchCreationError> {
        self.create_branch_from_work_watched(name, work, schema, &mut |_| Ok(()))
    }

    /// [`Project::create_branch_from_work`], telling `watch` of each step.
    fn create_branch_from_work_watched(
        &self,
        name: &SafeBranch,
        work: Option<&Rows>,
        schema: &ModelSchema,
        watch: StepWatch,
    ) -> Result<BranchCreated, BranchCreationError> {
        let refused = |e: Error| match e {
            Error::ChangedOutside => BranchCreationError::ChangedOutside,
            e => BranchCreationError::Failed { step: CreationStep::ReadWork, why: e.to_string() },
        };
        let read = match work {
            Some(_) => None,
            None => Some(self.read_work(schema).map_err(refused)?),
        };
        let start = self.last_before_outside(schema).map_err(refused)?;
        self.create_branch_watched(name, &start, work.or(read.as_ref()), schema, watch)
    }

    /// [`Project::create_branch`], telling `watch` of each step. A record that remains goes first,
    /// so that a branch it hides is reported as that and not as a name taken.
    fn create_branch_watched(
        &self,
        name: &SafeBranch,
        start: &str,
        work: Option<&Rows>,
        schema: &ModelSchema,
        watch: StepWatch,
    ) -> Result<BranchCreated, BranchCreationError> {
        let refused = |step: CreationStep, e: Error| BranchCreationError::Failed { step, why: e.to_string() };
        if creation::read(self.path()) != Found::None {
            return Err(BranchCreationError::RecordRemains);
        }
        let record = CreationRecord::new(name.clone(), self.current_branch(), start).ok_or(BranchCreationError::NotACommit)?;
        if self.names_unclear_delete(name) || self.branch_name_taken(name).map_err(|e| refused(CreationStep::CheckName, e))? {
            return Err(BranchCreationError::NameTaken);
        }
        // As an opening checks a branch, and of the commit itself: only looking, so nothing is written
        // to a version whose scripts could run, and there is nothing to undo.
        match crate::checked_database(&self.sessions, self.path(), &format!("{DATABASE}/{}", record.start)) {
            Ok(_) => {}
            Err(Error::Scripted { what, .. }) => return Err(BranchCreationError::Scripted { what }),
            Err(e) => return Err(refused(CreationStep::CheckVersion, e)),
        }
        judge::version(&self.sessions, self.path(), schema, &self.current_branch(), &record.start)
            .map_err(|e| refused(CreationStep::CheckVersion, e))?;
        if !creation::write(self.path(), &record).map_err(|e| refused(CreationStep::WriteRecord, e))? {
            return Err(BranchCreationError::RecordRemains);
        }
        match self.build_branch(&record, work, schema, watch) {
            Ok(()) => Ok(BranchCreated::Listed),
            Err(Halted { step, why, clean: false, .. }) => Err(BranchCreationError::Failed { step, why }),
            Err(Halted { step: CreationStep::RemoveRecord, why, .. }) => Ok(BranchCreated::RecordStays { why }),
            Err(halted) => Err(self.undo_creation(&record, halted)),
        }
    }

    /// Whether a branch has this name in any case, among all of them, as Dolt treats such names as one.
    fn branch_name_taken(&self, name: &SafeBranch) -> Result<bool, Error> {
        let mut c = self.model_connection()?;
        let rows: Vec<mysql::Row> =
            c.exec("SELECT 1 FROM dolt_branches WHERE LOWER(name) = LOWER(?) LIMIT 1", (name.stored(),)).map_err(sql("cannot list the branches"))?;
        Ok(!rows.is_empty())
    }

    /// The steps after the record is written.
    fn build_branch(&self, record: &CreationRecord, work: Option<&Rows>, schema: &ModelSchema, watch: StepWatch) -> Result<(), Halted> {
        let name = &record.branch;
        watch(CreationStep::MakeBranch)?;
        let unmade = failed(CreationStep::MakeBranch);
        let asked = self.model_connection().map_err(&unmade)?.exec_drop("CALL DOLT_BRANCH(?, ?)", (name.stored(), record.start.as_str()));
        asked.map_err(|e| Halted { made: reply_lost(&e), ..unmade(sql("cannot make the branch")(e)) })?;
        watch(CreationStep::PrepareModel)?;
        let prepared = self.connection_to(name).and_then(|c| self.prepare_on(c, name, schema));
        let (mut c, changed) = prepared.map_err(failed(CreationStep::PrepareModel))?;
        if let Some(work) = work {
            watch(CreationStep::CopyWork)?;
            let copied = self.fresh(&mut c, &record.start, changed).and_then(|fresh| self.write_model_on(&mut c, schema, work, &fresh));
            copied.map_err(failed(CreationStep::CopyWork))?;
        }
        watch(CreationStep::RemoveConversations)?;
        self.empty_chats(&mut c, &record.start).map_err(failed(CreationStep::RemoveConversations))?;
        watch(CreationStep::ChatCommit)?;
        at(self.path(), Moment::BranchFilled);
        self.commit_new_branch(&mut c).map_err(failed(CreationStep::ChatCommit))?;
        watch(CreationStep::RemoveRecord)?;
        creation::remove_seen_gone(self.path()).map_err(failed(CreationStep::RemoveRecord))
    }

    /// After a step failed: the creation of `record` is undone, and the answer says what came of that.
    fn undo_creation(&self, record: &CreationRecord, halted: Halted) -> BranchCreationError {
        let Halted { step, why, made, .. } = halted;
        let undone =
            if made { creation::undo(self.path(), &mut self.cleaning(), record) } else { creation::remove_seen_gone(self.path()).map(|()| None) };
        match undone {
            Ok(None) => BranchCreationError::Failed { step, why },
            // On a line of its own, as the reason can end in a command to copy.
            Ok(Some(stays)) => BranchCreationError::Failed { step, why: format!("{why}\nThe new branch stays in the list, because {stays}.") },
            Err(cleaning) => BranchCreationError::NotCleanedUp { step, why, cleaning },
        }
    }

    /// The branches to clean up after a creation, over `main`: the branch in use may be the one that has gone.
    fn cleaning(&self) -> Cleaning<'_> {
        let connected = self.connection_to(&SafeBranch::default()).map_err(|e| e.to_string());
        Cleaning { sessions: &self.sessions, branches: OpenBranches(connected), held: None }
    }

    /// Puts a project just opened on the branch it was left on, `stored`, or on `main` when it
    /// cannot be, saying why. It goes through what an opening checks. A name that differs only in
    /// case is that branch, as Dolt treats such names as one, and is taken as Dolt has it.
    pub fn open_on_stored(&self, stored: &str, schema: &ModelSchema) -> Result<(), StoredBranch> {
        let found = self.stored_branch(stored, schema);
        self.set_current_branch(found.clone().unwrap_or_default());
        found.map(|_| ())
    }

    /// The branch `stored` names, once it has passed what an opening checks.
    fn stored_branch(&self, stored: &str, schema: &ModelSchema) -> Result<SafeBranch, StoredBranch> {
        let branch = self.branch_named(stored)?;
        self.check_branch(&branch, schema).map_err(|e| StoredBranch::CannotOpen(e.to_string()))?;
        Ok(branch)
    }

    /// The branch `stored` names as Dolt has it, a name that differs only in case being that
    /// branch; only looked up, so nothing is written. The reason is as [`Project::open_on_stored`]
    /// gives it when the name is not one.
    pub fn branch_named(&self, stored: &str) -> Result<SafeBranch, StoredBranch> {
        let cannot = |e: &dyn fmt::Display| StoredBranch::CannotOpen(e.to_string());
        let asked = SafeBranch::found(stored).map_err(|e| cannot(&e))?;
        let mut c = database_connection(&self.sessions, &SafeBranch::default()).map_err(|e| cannot(&e))?;
        let row: Option<mysql::Row> = c
            .exec_first(format!("SELECT LEFT(CAST(name AS CHAR), {NAME_BYTES}) FROM dolt_branches WHERE LOWER(name) = LOWER(?)"), (asked.stored(),))
            .map_err(|e| cannot(&e))?;
        let Some(row) = row else { return Err(StoredBranch::Gone) };
        let name = row.get_opt::<String, usize>(0).and_then(Result::ok).unwrap_or_default();
        SafeBranch::found(&name).map_err(|e| cannot(&e))
    }

    /// Cleans up after a branch creation that stopped, and logs what it did. For an opening, before
    /// anything lists or reads branches; see the `creation` module for why this is safe.
    pub fn recover_creation(&self) -> CreationRecovery {
        let outcome = creation::recover(self.path(), &self.current_branch(), &mut self.cleaning());
        if outcome != CreationRecovery::NoRecord {
            log::warn!("the unfinished branch creation of {}: {outcome:?}", self.path().display());
        }
        outcome
    }

    /// Whether `branch` holds model changes not saved as a version.
    pub fn branch_has_unsaved(&self, branch: &SafeBranch) -> Result<bool, Error> {
        let mut c = self.connection_to(branch)?;
        Ok(!unsaved_tables(&mut c, self.path())?.is_empty())
    }
}

impl VersionReader {
    /// The project's branches, at most `max` of them. A name that cannot be used is listed with
    /// its reason rather than left out. Refused when `max` is over [`MAX_BRANCHES`], before
    /// anything is read: a dirty branch costs its own statements.
    pub fn branches(&self, max: usize) -> Result<Branches, Error> {
        if max > MAX_BRANCHES {
            return Err(Error::TooLarge { what: "a list", size: max, max: MAX_BRANCHES, unit: "branches" });
        }
        let mut c = self.model_connection()?;
        let current = self.current_branch();
        // What a record names is left out in the query, so the cap counts only what is listed. No
        // name is empty; a damaged record cannot say which branch it meant; the branch in use shows.
        let hidden = match creation::read(self.path()) {
            Found::Good(record) if !record.branch.same_branch(&current) => record.branch.stored().to_string(),
            _ => String::new(),
        };
        let query = format!(
            "SELECT LEFT(CAST(name AS CHAR), {NAME_BYTES}), dirty FROM dolt_branches WHERE LOWER(name) <> LOWER(?) ORDER BY name LIMIT {}",
            max.saturating_add(1)
        );
        let rows: Vec<mysql::Row> = c.exec(query, (hidden,)).map_err(sql("cannot list the branches"))?;
        let mut listed = Vec::new();
        for row in rows.iter().take(max) {
            let (name, dirty) = self.branch_row(row)?;
            let usable = SafeBranch::found(&name);
            let is_current = usable.as_ref().is_ok_and(|b| b.same_branch(&current));
            let unsaved = match &usable {
                _ if !dirty => Some(false),
                Err(_) => None,
                Ok(branch) => Some(self.model_changed_on(&mut c, branch)?),
            };
            listed.push(ListedBranch { name, usable, current: is_current, unsaved });
        }
        Ok(Branches { listed, cut: rows.len() > max })
    }

    /// Whether `branch`'s own working set holds changes other than conversations.
    fn model_changed_on(&self, c: &mut Session, branch: &SafeBranch) -> Result<bool, Error> {
        c.use_database(&database_name(branch)).map_err(sql("cannot use the branch"))?;
        Ok(!unsaved_tables(c, self.path())?.is_empty())
    }

    /// A row of `dolt_branches` as its name and whether anything on it is uncommitted.
    fn branch_row(&self, row: &mysql::Row) -> Result<(String, bool), Error> {
        let damaged = || Error::Damaged { path: self.path().to_path_buf(), why: "a branch in its list cannot be read".into() };
        let name = match row.as_ref(0) {
            Some(mysql::Value::Bytes(b)) => std::str::from_utf8(b).map_err(|_| damaged())?.to_string(),
            _ => return Err(damaged()),
        };
        let dirty = match row.as_ref(1) {
            Some(mysql::Value::Int(n)) => *n != 0,
            Some(mysql::Value::Bytes(b)) => b.as_slice() != b"0",
            _ => return Err(damaged()),
        };
        Ok((name, dirty))
    }
}
