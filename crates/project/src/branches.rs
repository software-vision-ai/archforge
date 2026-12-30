use std::fmt;
use std::sync::{Arc, Mutex};

use mysql::prelude::Queryable;

use crate::branch_name::{SafeBranch, UnsafeBranch};
use crate::chat::is_commit;
use crate::creation::{self, BranchStore, CreationRecord, CreationRecovery, Found};
use crate::model::{ModelSchema, database_connection, database_name, sql, unsaved_tables};
use crate::outside::{Taken, answer, unheard};
#[cfg(feature = "testing")]
use crate::sessions::Watch;
use crate::sessions::{Hold, Session, Sessions};
use crate::{DATABASE, Error, Project, VersionReader, judge};
use archforge_mof::Uuid;
use archforge_mof::rows::Rows;

pub const MAX_BRANCHES: usize = 200;
const NAME_BYTES: usize = 513;

pub(crate) type CurrentBranch = Arc<Mutex<SafeBranch>>;

pub(crate) fn branch_now(current: &CurrentBranch) -> SafeBranch {
    current.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

struct OpenBranches(Result<Session, String>);

const IN_USE: &str = "branches in use in other sessions";
const UNMERGED: &str = "is not fully merged";

impl OpenBranches {
    fn head(&mut self, branch: &SafeBranch) -> Result<Option<String>, String> {
        let c = self.0.as_mut().map_err(|e| e.clone())?;
        let query =
            format!("SELECT LEFT(CAST(name AS CHAR), {NAME_BYTES}), LEFT(CAST(hash AS CHAR), 64) FROM dolt_branches WHERE LOWER(name) = LOWER(?)");
        let rows: Vec<mysql::Row> = c.exec(query, (branch.stored(),)).map_err(|e| e.to_string())?;
        let exact = |row: &&mysql::Row| row.get_opt::<String, usize>(0).and_then(Result::ok).as_deref() == Some(branch.stored());
        let Some(row) = rows.iter().find(exact) else { return Ok(None) };
        let hash = row.get_opt::<String, usize>(1).and_then(Result::ok).unwrap_or_default();
        if is_commit(&hash) { Ok(Some(hash)) } else { Err("its head does not read as a commit".into()) }
    }

    fn rename(&mut self, from: &SafeBranch, to: &SafeBranch) -> Result<(), String> {
        let c = self.0.as_mut().map_err(|e| e.clone())?;
        c.exec_drop("CALL DOLT_BRANCH('-m', ?, ?)", (from.stored(), to.stored())).map_err(|e| e.to_string())
    }

    fn delete_unless_in_use(&mut self, branch: &SafeBranch) -> Result<(), String> {
        let c = self.0.as_mut().map_err(|e| e.clone())?;
        match c.exec_drop("CALL DOLT_BRANCH('-d', ?)", (branch.stored(),)) {
            Err(e) if e.to_string().contains(UNMERGED) => c.exec_drop("CALL DOLT_BRANCH('-D', ?)", (branch.stored(),)).map_err(|e| e.to_string()),
            answer => answer.map_err(|e| e.to_string()),
        }
    }
}

struct Cleaning<'a> {
    sessions: &'a Sessions,
    branches: OpenBranches,
}

impl BranchStore for Cleaning<'_> {
    fn head(&mut self, branch: &SafeBranch) -> Result<Option<String>, String> {
        self.branches.head(branch)
    }

    fn delete(&mut self, branch: &SafeBranch) -> Result<(), String> {
        let _held = self.sessions.let_go(&database_name(branch))?;
        let c = self.branches.0.as_mut().map_err(|e| e.clone())?;
        c.exec_drop("CALL DOLT_BRANCH('-D', ?)", (branch.stored(),)).map_err(|e| e.to_string())
    }
}

#[cfg(feature = "testing")]
pub struct OutsideSession(mysql::Conn);

#[cfg(feature = "testing")]
impl OutsideSession {
    pub fn active_branch(&mut self) -> Result<Option<String>, String> {
        let on: Option<Option<String>> = self.0.query_first("SELECT active_branch()").map_err(|e| e.to_string())?;
        Ok(on.flatten())
    }

    pub fn run(&mut self, statement: &str) -> Result<(), String> {
        self.0.query_drop(statement).map_err(|e| e.to_string())
    }

    pub fn check_out(&mut self, branch: &str) -> Result<(), String> {
        self.0.query_drop(format!("USE `{DATABASE}`")).map_err(|e| e.to_string())?;
        self.0.exec_drop("CALL DOLT_CHECKOUT(?)", (branch,)).map_err(|e| e.to_string())
    }
}

#[cfg(feature = "testing")]
pub struct ClosedSession {
    _held: Session,
}

#[cfg(feature = "testing")]
pub struct OwnSession(Session);

#[cfg(feature = "testing")]
impl OwnSession {
    pub fn use_branch(&mut self, branch: &str) -> Result<(), String> {
        self.0.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())
    }

    pub fn active_branch(&mut self) -> Result<Option<String>, String> {
        let on: Option<Option<String>> = self.0.query_first("SELECT active_branch()").map_err(|e| e.to_string())?;
        Ok(on.flatten())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreationStep {
    CheckName,
    CheckVersion,
    WriteRecord,
    MakeBranch,
    PrepareModel,
    ReadWork,
    CopyWork,
    RemoveConversations,
    ChatCommit,
    RemoveRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchCreated {
    Listed,
    RecordStays { why: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchCreationError {
    RecordRemains,
    NameTaken,
    NotACommit,
    ChangedOutside,
    Scripted { what: &'static str },
    Failed { step: CreationStep, why: String },
    NotCleanedUp { step: CreationStep, why: String, cleaning: String },
}

impl fmt::Display for BranchCreationError {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameBranchError {
    Main,
    NoSuchBranch,
    NameTaken,
    RecordRemains,
    InUse,
    Failed(String),
    CannotTell(String),
}

impl fmt::Display for RenameBranchError {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeleteBranchError {
    Main,
    Current,
    RecordRemains,
    NoSuchBranch,
    Held,
    InUse,
    Failed(String),
    CannotTell(String),
}

impl fmt::Display for DeleteBranchError {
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredBranch {
    Gone,
    CannotOpen(String),
}

impl fmt::Display for StoredBranch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoredBranch::Gone => f.write_str("the branch is no longer in this project"),
            StoredBranch::CannotOpen(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for StoredBranch {}

struct Halted {
    step: CreationStep,
    why: String,
    clean: bool,
    made: bool,
}

type StepWatch<'a> = &'a mut dyn FnMut(CreationStep) -> Result<(), Halted>;

fn failed<E: fmt::Display>(step: CreationStep) -> impl Fn(E) -> Halted {
    move |e| Halted { step, why: e.to_string(), clean: true, made: step != CreationStep::MakeBranch }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedBranch {
    pub name: String,
    pub usable: Result<SafeBranch, UnsafeBranch>,
    pub current: bool,
    pub unsaved: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Branches {
    pub listed: Vec<ListedBranch>,
    pub cut: bool,
}

impl Project {
    pub fn current_branch(&self) -> SafeBranch {
        branch_now(&self.branch)
    }

    pub fn set_current_branch(&self, branch: SafeBranch) {
        if self.current_branch() != branch {
            self.point_at(branch);
            self.go_by(None);
        }
    }

    fn point_at(&self, branch: SafeBranch) {
        *self.branch.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = branch;
    }

    pub fn move_to_branch(&self, branch: SafeBranch, taken: Taken) {
        self.point_at(branch);
        self.go_by(Some(taken));
        self.forget_changes();
    }

    #[cfg(feature = "testing")]
    pub fn run_on_branch(&self, branch: &str, statement: &str) -> Result<(), String> {
        let mut c = self.sessions.open().map_err(|e| e.to_string())?;
        c.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())?;
        c.query_drop(statement).map_err(|e| e.to_string())
    }

    #[cfg(feature = "testing")]
    pub fn head_of(&self, branch: &str) -> Result<String, String> {
        let mut c = self.sessions.open().map_err(|e| e.to_string())?;
        c.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())?;
        crate::chat::head(&mut c)
    }

    #[cfg(feature = "testing")]
    pub fn first_on_branch(&self, branch: &str, query: &str) -> Result<String, String> {
        let mut c = self.sessions.open().map_err(|e| e.to_string())?;
        c.use_database(&format!("project/{branch}")).map_err(|e| e.to_string())?;
        let row: Option<mysql::Row> = c.query_first(query).map_err(|e| e.to_string())?;
        row.and_then(|r| r.get_opt::<String, usize>(0)).and_then(Result::ok).ok_or_else(|| "no text".to_string())
    }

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

    #[cfg(feature = "testing")]
    pub fn outside_session_on(&self, branch: &str) -> Result<OutsideSession, String> {
        let mut c = self.server().connect().map_err(|e| e.to_string())?;
        c.query_drop(format!("USE `project/{branch}`")).map_err(|e| e.to_string())?;
        Ok(OutsideSession(c))
    }

    #[cfg(feature = "testing")]
    pub fn own_session_on(&self, branch: &str) -> Result<OwnSession, String> {
        let mut c = OwnSession(self.sessions.open().map_err(|e| e.to_string())?);
        c.use_branch(branch)?;
        Ok(c)
    }

    #[cfg(feature = "testing")]
    pub fn closed_session_on(&self, branch: &str) -> Result<ClosedSession, String> {
        let OwnSession(c) = self.own_session_on(branch)?;
        Ok(ClosedSession { _held: c.closed() })
    }

    #[cfg(feature = "testing")]
    pub fn sessions_known(&self) -> usize {
        self.sessions.known()
    }

    pub fn rename_branch(&self, from: &SafeBranch, to: &SafeBranch) -> Result<(), RenameBranchError> {
        self.rename_steps(from, to, |db| self.sessions.let_go(db), |store| store.rename(from, to), || self.where_is(from, to))
    }

    fn unclear(&self) -> std::sync::MutexGuard<'_, Option<(SafeBranch, SafeBranch)>> {
        self.unclear_rename.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn branch_is_unclear(&self) -> bool {
        self.unclear().as_ref().is_some_and(|(from, _)| from.same_branch(&self.current_branch()))
    }

    fn where_is(&self, from: &SafeBranch, to: &SafeBranch) -> Result<(bool, bool), String> {
        let mut store = OpenBranches(database_connection(&self.sessions, &SafeBranch::default()).map_err(|e| e.to_string()));
        Ok((store.head(from)?.is_some(), store.head(to)?.is_some()))
    }

    fn renamed(&self, from: &SafeBranch, to: &SafeBranch) {
        if from.same_branch(&self.current_branch()) {
            self.point_at(to.clone());
        }
    }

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
            && !self.cleaned_up()
        {
            return Err(RenameBranchError::RecordRemains);
        }
        let mut store = OpenBranches(self.connection_to(&SafeBranch::default()).map_err(|e| e.to_string()));
        if store.head(from).map_err(failed)?.is_none() {
            return Err(RenameBranchError::NoSuchBranch);
        }
        if self.branch_name_taken(to).map_err(|e| failed(e.to_string()))? {
            return Err(RenameBranchError::NameTaken);
        }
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
            Ok((true, false)) if why.contains(IN_USE) && !held.entered() => Err(RenameBranchError::InUse),
            Ok((true, false)) => Err(failed(why)),
            _ => {
                *self.unclear() = Some((from.clone(), to.clone()));
                Err(RenameBranchError::CannotTell(why))
            }
        }
    }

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

    #[cfg(feature = "testing")]
    pub fn delete_branch_meanwhile(&self, branch: &SafeBranch, meanwhile: impl FnOnce()) -> Result<Vec<Uuid>, DeleteBranchError> {
        let ask = |store: &mut OpenBranches| {
            meanwhile();
            store.delete_unless_in_use(branch)
        };
        self.delete_steps(branch, ask, |name| self.branch_is_there(name))
    }

    pub fn delete_branch(&self, branch: &SafeBranch) -> Result<Vec<Uuid>, DeleteBranchError> {
        self.delete_steps(branch, |store| store.delete_unless_in_use(branch), |name| self.branch_is_there(name))
    }

    fn branch_is_there(&self, branch: &SafeBranch) -> Result<bool, String> {
        let mut store = OpenBranches(database_connection(&self.sessions, &SafeBranch::default()).map_err(|e| e.to_string()));
        Ok(store.head(branch)?.is_some())
    }

    fn unclear_delete(&self) -> std::sync::MutexGuard<'_, Option<(SafeBranch, Vec<Uuid>)>> {
        self.unclear_delete.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn names_unclear_delete(&self, name: &SafeBranch) -> bool {
        self.unclear_delete().as_ref().is_some_and(|(was, _)| was.same_branch(name))
    }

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
        if store.head(branch).map_err(failed)?.is_none() {
            return Err(DeleteBranchError::NoSuchBranch);
        }
        let chats = self.version_reader().chats_only_on(branch).map_err(|e| failed(e.to_string()))?;
        let held = self.sessions.let_go(&database_name(branch)).map_err(failed)?;
        let asked = ask(&mut store);
        match read(branch) {
            Ok(false) => Ok(chats),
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

    pub fn create_branch(&self, name: &SafeBranch, start: &str, schema: &ModelSchema) -> Result<BranchCreated, BranchCreationError> {
        self.create_branch_watched(name, start, None, schema, &mut |_| Ok(()))
    }

    pub fn create_branch_from_work(
        &self,
        name: &SafeBranch,
        work: Option<&Rows>,
        schema: &ModelSchema,
    ) -> Result<BranchCreated, BranchCreationError> {
        self.create_branch_from_work_watched(name, work, schema, &mut |_| Ok(()))
    }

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
            None => Some(self.read_work(schema).map_err(refused)?.rows),
        };
        let start = self.last_before_outside(schema).map_err(refused)?;
        self.create_branch_watched(name, &start, work.or(read.as_ref()), schema, watch)
    }

    fn create_branch_watched(
        &self,
        name: &SafeBranch,
        start: &str,
        work: Option<&Rows>,
        schema: &ModelSchema,
        watch: StepWatch,
    ) -> Result<BranchCreated, BranchCreationError> {
        let refused = |step: CreationStep, e: Error| BranchCreationError::Failed { step, why: e.to_string() };
        if !self.cleaned_up() {
            return Err(BranchCreationError::RecordRemains);
        }
        let record = CreationRecord::new(name.clone(), self.current_branch(), start).ok_or(BranchCreationError::NotACommit)?;
        if self.names_unclear_delete(name) || self.branch_name_taken(name).map_err(|e| refused(CreationStep::CheckName, e))? {
            return Err(BranchCreationError::NameTaken);
        }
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
            Err(halted) => self.undo_creation(halted),
        }
    }

    fn branch_name_taken(&self, name: &SafeBranch) -> Result<bool, Error> {
        let mut c = self.model_connection()?;
        let rows: Vec<mysql::Row> =
            c.exec("SELECT 1 FROM dolt_branches WHERE LOWER(name) = LOWER(?) LIMIT 1", (name.stored(),)).map_err(sql("cannot list the branches"))?;
        Ok(!rows.is_empty())
    }

    fn build_branch(&self, record: &CreationRecord, work: Option<&Rows>, schema: &ModelSchema, watch: StepWatch) -> Result<(), Halted> {
        let name = &record.branch;
        watch(CreationStep::MakeBranch)?;
        let unmade = failed(CreationStep::MakeBranch);
        let mut c = self.model_connection().map_err(&unmade)?;
        let made = answer(self.path(), &mut c, |c| c.exec_drop("CALL DOLT_BRANCH(?, ?)", (name.stored(), record.start.as_str())));
        self.heard(&mut c, made.map_err(sql("cannot make the branch"))).map_err(|e| Halted { made: unheard(&e), ..unmade(e) })?;
        watch(CreationStep::PrepareModel)?;
        let mut c = self.connection_to(name).and_then(|c| self.prepare_on(c, name, schema)).map_err(failed(CreationStep::PrepareModel))?;
        if let Some(work) = work {
            watch(CreationStep::CopyWork)?;
            self.write_model_on(&mut c, schema, work).map_err(failed(CreationStep::CopyWork))?;
        }
        watch(CreationStep::RemoveConversations)?;
        self.empty_chats(&mut c).map_err(failed(CreationStep::RemoveConversations))?;
        watch(CreationStep::ChatCommit)?;
        self.commit_new_branch(&mut c).map_err(failed(CreationStep::ChatCommit))?;
        watch(CreationStep::RemoveRecord)?;
        creation::remove_seen_gone(self.path()).map_err(failed(CreationStep::RemoveRecord))
    }

    fn undo_creation(&self, halted: Halted) -> Result<BranchCreated, BranchCreationError> {
        let Halted { step, why, made, .. } = halted;
        let cleaned = if made {
            match self.recover_creation() {
                CreationRecovery::Unsettled { why, .. } => Err(why),
                CreationRecovery::Finished(_) if step == CreationStep::ChatCommit => return Ok(BranchCreated::Listed),
                _ => Ok(()),
            }
        } else {
            creation::remove_seen_gone(self.path()).inspect_err(|why| log::warn!("the record of a branch not made stays: {why}"))
        };
        Err(match cleaned {
            Ok(()) => BranchCreationError::Failed { step, why },
            Err(cleaning) => BranchCreationError::NotCleanedUp { step, why, cleaning },
        })
    }

    fn cleaned_up(&self) -> bool {
        creation::read(self.path()) == Found::None || !matches!(self.recover_creation(), CreationRecovery::Unsettled { .. })
    }

    pub fn open_on_stored(&self, stored: &str, schema: &ModelSchema) -> Result<(), StoredBranch> {
        let found = self.stored_branch(stored, schema);
        self.set_current_branch(found.clone().unwrap_or_default());
        found.map(|_| ())
    }

    fn stored_branch(&self, stored: &str, schema: &ModelSchema) -> Result<SafeBranch, StoredBranch> {
        let branch = self.branch_named(stored)?;
        self.check_branch(&branch, schema).map_err(|e| StoredBranch::CannotOpen(e.to_string()))?;
        Ok(branch)
    }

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

    pub fn recover_creation(&self) -> CreationRecovery {
        let connected = self.settled(&SafeBranch::default()).map_err(|e| e.to_string());
        let mut store = Cleaning { sessions: &self.sessions, branches: OpenBranches(connected) };
        let outcome = creation::recover(self.path(), &self.current_branch(), &mut store);
        if outcome != CreationRecovery::NoRecord {
            log::warn!("the unfinished branch creation of {}: {outcome:?}", self.path().display());
        }
        outcome
    }
}

impl VersionReader {
    pub fn branches(&self, max: usize) -> Result<Branches, Error> {
        if max > MAX_BRANCHES {
            return Err(Error::TooLarge { what: "a list", size: max, max: MAX_BRANCHES, unit: "branches" });
        }
        let mut c = self.model_connection()?;
        let current = self.current_branch();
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

    fn model_changed_on(&self, c: &mut Session, branch: &SafeBranch) -> Result<bool, Error> {
        c.use_database(&database_name(branch)).map_err(sql("cannot use the branch"))?;
        Ok(!unsaved_tables(c, self.path())?.is_empty())
    }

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
