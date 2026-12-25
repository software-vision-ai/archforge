//! Notices that something else changed the project's database while the project is open, so that
//! nothing is written over it (AR-1028).
//!
//! The project goes by one state of its branch ([`Known`]): what the model's tables held when it last
//! read them for the screen or wrote them. Dolt keeps a hash of what each table holds, so a state is
//! compared by those alone ([`Prints`]). They are the same again after an edit and its undo, when nothing
//! was unsaved before, and neither a conversation nor a new version of the same work changes them. The
//! settings, the conversations and the newest version are not compared.
//!
//! Beside it the project remembers a version proven to hold the work of then or an earlier state of it
//! ([`Project::proven`]). The newest one is not always that: what is not saved may have taken back what
//! somebody put into it.
//!
//! Every write looks first, in its own transaction, which sees the database as it was when it began.
//! What changes after that Dolt compares itself, row by row, when the transaction is committed, and the
//! next look notices it. A new state is taken over only with the rows that go on screen, and those are read in
//! the transaction that looked, so both are of one state ([`Project::rows_seen`]).
//!
//! Work that cannot be written goes to a new branch, which starts at the last version before the change
//! from outside ([`Project::last_before_outside`]), so that a merge of the two branches has both.
//!
//! A write whose answer was lost may have arrived, or may still. So its connection has to be gone before the
//! next look ([`Project::settled`]), and that look takes what is there for this project's own whether the
//! write arrived or not.

#[cfg(feature = "testing")]
pub(crate) mod faults;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{MutexGuard, PoisonError};

use archforge_mof::rows::Rows;
use mysql::prelude::Queryable;

use crate::branch_name::SafeBranch;
use crate::chat::is_commit;
use crate::held::WORK;
use crate::model::{IN_USE, MAX_TABLES, ModelSchema, OWN, holds_rows, holds_rows_unnamed, sql, unsaved_tables};
use crate::saving::reply_lost;
use crate::sessions::Session;
use crate::{DATABASE, Error, Project, judge};

/// What the tables of the model hold, as the hash Dolt has of each: those the list of the tables in use
/// names, and Archforge's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Prints(BTreeMap<String, String>);

impl Prints {
    /// Whether there are none of those tables.
    pub(crate) fn is_none(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `other` differs at most in the mark of the work.
    fn same_but_for_the_mark(&self, other: &Prints) -> bool {
        let but_that = |(table, _): &(&String, &String)| *table != WORK;
        self.0.iter().filter(but_that).eq(other.0.iter().filter(but_that))
    }
}

/// A state of a branch as one look saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) prints: Prints,
    /// Whether a merge on the branch is not finished.
    pub(crate) merging: bool,
    /// The newest version.
    pub(crate) head: String,
}

/// The state of a branch whose rows go on screen, to go by from then on
/// ([`Project::move_to_branch`]).
#[derive(Debug, Clone)]
pub struct Taken {
    pub(crate) prints: Prints,
    /// The newest version when they were read for the screen, or a later one that is [`Project::proven`].
    pub(crate) newest: String,
}

/// What a branch holds of the model, as one look saw it.
#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    /// Its rows.
    pub rows: Rows,
    /// Whether they differ from the last version, as [`Project::has_unsaved`] says it.
    pub unsaved: bool,
}

/// What the project goes by on its branch.
#[derive(Debug, Default)]
pub(crate) struct Known {
    /// None until something was read for the screen.
    taken: Option<Taken>,
    /// What the branch holds instead if a write whose answer was lost has arrived all the same. The next
    /// look that finds either keeps that one.
    or: Option<Taken>,
    /// The connections such writes went over, on whichever branch. All of them have to be gone before the
    /// next look, or a write could arrive after it.
    unanswered: BTreeSet<u32>,
}

/// Where a test acts in the middle of what the project does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Moment {
    /// A branch is about to be looked at, to take its state over.
    ToTake,
    /// The first of the two connections that read a branch has looked, and the second looks next.
    LookedOnce,
    /// Both have looked, and the rows are read next.
    ToRead,
    /// A write has looked, and does what it is to do next.
    WriteLooked,
    /// A write has made the tables it lacked, and looks next.
    TablesMade,
    /// A write has written its rows, and is about to commit them.
    RowsWritten,
    /// A save has looked, and unstages next.
    SaveLooked,
    /// It has unstaged what an earlier one left, and finds the changed tables next.
    SaveUnstaged,
    /// It has found them, and stages them next.
    SaveListed,
    /// It has staged them, and commits next.
    SaveStaged,
    /// It has made its version, and looks at what that holds next.
    VersionMade,
    /// Don't save has kept the conversations, and looks and goes back next.
    ChatsKept,
    /// It has looked, and goes back next.
    BackLooked,
    /// It has gone back, and removes the tables made since the last save next.
    WentBack,
    /// A new branch is made, with the work in it, and gets its first version next.
    BranchFilled,
}

/// Lets a test act at `moment` in the project at `path`. Nothing happens here otherwise.
pub(crate) fn at(path: &Path, moment: Moment) {
    #[cfg(feature = "testing")]
    faults::reached(path, moment);
    #[cfg(not(feature = "testing"))]
    let _ = (path, moment);
}

/// Whether `e` is Dolt's answer that there is no such table.
fn no_such_table(e: &mysql::Error) -> bool {
    matches!(e, mysql::Error::MySqlError(e) if e.code == 1146)
}

/// What the tables of the database `c` is using hold: as its transaction sees them, or as a version
/// does. A project that was never saved has none of them in its newest version. An answer that one of them
/// alone is not there is [`Error::ChangedOutside`]: Archforge names a table and makes or drops it in one
/// step.
pub(crate) fn prints(c: &mut impl Queryable) -> Result<Prints, Error> {
    let own: Vec<String> = OWN.iter().map(|table| format!("UNION ALL SELECT '{table}'")).collect();
    let query = format!(
        "SELECT LEFT(CAST(t.name AS CHAR), 64), LEFT(CAST(DOLT_HASHOF_TABLE(t.name) AS CHAR), 64) \
         FROM (SELECT `name` FROM `{IN_USE}` {}) t LIMIT {}",
        own.join(" "),
        MAX_TABLES + 1
    );
    let unread = sql("cannot look at the model's tables");
    let rows: Vec<mysql::Row> = match c.query(query) {
        Err(e) if no_such_table(&e) => {
            let own: Vec<String> = OWN.iter().map(|table| format!("'{table}'")).collect();
            let any =
                format!("SELECT 1 FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name IN ({}) LIMIT 1", own.join(", "));
            let any: Option<u8> = c.query_first(any).map_err(unread)?;
            return if any.is_some() { Err(Error::ChangedOutside) } else { Ok(Prints(BTreeMap::new())) };
        }
        answer => answer.map_err(unread)?,
    };
    if rows.len() > MAX_TABLES {
        return Err(Error::ChangedOutside);
    }
    let text = |row: &mysql::Row, at: usize| row.get_opt::<String, usize>(at).and_then(Result::ok);
    // A name or a hash that does not read is none of Archforge's.
    let read = rows.iter().map(|row| Some((text(row, 0)?, text(row, 1).filter(|hash| is_commit(hash))?)));
    read.collect::<Option<BTreeMap<_, _>>>().map(Prints).ok_or(Error::ChangedOutside)
}

/// Sends `last`, with which the transaction of `c` ends.
fn answer(path: &Path, c: &mut mysql::Conn, last: &str) -> Result<(), mysql::Error> {
    #[cfg(feature = "testing")]
    if let Some(lost) = faults::answer(path, c, last) {
        return Err(lost);
    }
    let _ = path;
    c.query_drop(last)
}

/// Where a branch stands.
pub(crate) struct Stands {
    /// Whether a merge on it is not finished.
    pub(crate) merging: bool,
    /// Its newest version.
    pub(crate) head: String,
    /// Its name.
    pub(crate) branch: String,
}

/// Where the branch `c` is on stands.
pub(crate) fn stands(c: &mut impl Queryable) -> Result<Stands, Error> {
    let at: Option<mysql::Row> = c
        .query_first(
            "SELECT CAST(is_merging AS SIGNED), LEFT(CAST(HASHOF('HEAD') AS CHAR), 64), CAST(ACTIVE_BRANCH() AS CHAR) FROM dolt_merge_status",
        )
        .map_err(sql("cannot look at the branch"))?;
    let text = |row: &mysql::Row, n: usize| row.get_opt::<String, usize>(n)?.ok();
    let at = at.and_then(|row| Some(Stands { merging: row.get_opt::<i64, usize>(0)?.ok()? != 0, head: text(&row, 1)?, branch: text(&row, 2)? }));
    at.filter(|at| is_commit(&at.head)).ok_or_else(|| Error::MergesUnchecked { why: "whether a merge is unfinished cannot be read".into() })
}

/// Looks at the branch `c` is on, in the transaction `c` has begun.
pub(crate) fn see(c: &mut impl Queryable) -> Result<Seen, Error> {
    let Stands { merging, head, .. } = stands(c)?;
    Ok(Seen { prints: prints(c)?, merging, head })
}

/// Whether `e` says that an answer of the server did not come, so that what was asked may have happened,
/// or may still.
pub(crate) fn unheard(e: &Error) -> bool {
    matches!(e, Error::Sql { source, .. } if reply_lost(source))
}

/// The most versions gone over for the one a new branch starts at, in either direction.
const MOST_WALKED: usize = 200;

/// How often the two connections that read a branch look at most, until both see the same.
const MOST_LOOKS: usize = 5;

/// The first parent of the version `hash`; the first version of a project has none.
fn first_parent(c: &mut impl Queryable, hash: &str) -> Result<Option<String>, Error> {
    let parent: Option<mysql::Row> = c
        .exec_first("SELECT LEFT(CAST(parent_hash AS CHAR), 64) FROM dolt_commit_ancestors WHERE commit_hash = ? AND parent_index = 0", (hash,))
        .map_err(sql("cannot read the project's history"))?;
    Ok(parent.and_then(|row| row.get_opt::<String, usize>(0)).and_then(Result::ok).filter(|hash| is_commit(hash)))
}

/// What the version `hash` holds of the model, when a new branch can start with it. It cannot where a table is
/// missing or one that nobody named holds a row, beside which nothing is written.
fn start_with(c: &mut Session, hash: &str, schema: &ModelSchema) -> Result<Option<Prints>, Error> {
    c.use_database(&format!("{DATABASE}/{hash}")).map_err(sql("cannot open the version"))?;
    match prints(&mut **c) {
        Ok(prints) => Ok((!holds_rows_unnamed(c, schema)?).then_some(prints)),
        Err(Error::ChangedOutside) => Ok(None),
        Err(e) => Err(e),
    }
}

impl Project {
    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Goes by `taken` from now on.
    pub(crate) fn go_by(&self, taken: Option<Taken>) {
        let mut known = self.known();
        (known.taken, known.or) = (taken, None);
    }

    /// The state the project goes by.
    pub(crate) fn taken(&self) -> Result<Taken, Error> {
        self.known().taken.clone().ok_or(Error::NotTaken)
    }

    /// A connection to `branch` to look over, once nothing that had no answer can arrive there any more.
    pub(crate) fn settled(&self, branch: &SafeBranch) -> Result<Session, Error> {
        let unanswered = self.known().unanswered.clone();
        for id in unanswered {
            self.sessions.end(id).map_err(|why| Error::Unanswered { why })?;
            self.known().unanswered.remove(&id);
        }
        self.connection_to(branch)
    }

    /// `done` over `c`. When an answer was lost, nothing more goes over `c`, and the next look waits until
    /// the server has dropped it.
    pub(crate) fn heard<T>(&self, c: &mut Session, done: Result<T, Error>) -> Result<T, Error> {
        if done.as_ref().is_err_and(unheard) {
            c.give_up();
            self.known().unanswered.insert(c.id());
        }
        done
    }

    /// Runs `work` in a transaction of `c`. What `work` has not committed is rolled back, whether it fails
    /// or not.
    pub(crate) fn transaction<T>(&self, c: &mut Session, work: impl FnOnce(&mut mysql::Conn) -> Result<T, Error>) -> Result<T, Error> {
        let done = c.query_drop("START TRANSACTION").map_err(sql("cannot start a transaction")).and_then(|()| work(c));
        let done = self.heard(c, done);
        // Over a connection that lost an answer nothing is asked: the server rolls back what it drops.
        if !done.as_ref().is_err_and(unheard)
            && let Err(e) = c.query_drop("ROLLBACK")
        {
            log::debug!("a transaction was not rolled back: {e}");
        }
        done
    }

    /// Looks at `branch`, which `c` is on, in the transaction `c` has begun, and at the history of the version
    /// it sees there, so that a merge that comes in meanwhile is not taken for one looked at.
    pub(crate) fn see_judged(&self, c: &mut mysql::Conn, branch: &SafeBranch, schema: &ModelSchema) -> Result<Seen, Error> {
        let seen = see(c)?;
        if seen.merging {
            return Err(Error::MergeUnfinished { branch: branch.stored().to_string() });
        }
        judge::version(&self.sessions, self.path(), schema, branch, &seen.head)?;
        Ok(seen)
    }

    /// Reads the work on `branch` over `c`, which is on it, in the transaction in which `look` looks at it first:
    /// all of it is of one state, whatever changes meanwhile. The places are read over a connection of their own, which
    /// looks too, and both start again until they see the same. When that does not come about, it is
    /// [`Error::ChangedOutside`].
    pub(crate) fn rows_seen(
        &self,
        c: &mut Session,
        branch: &SafeBranch,
        schema: &ModelSchema,
        look: impl Fn(&mut mysql::Conn) -> Result<Seen, Error>,
    ) -> Result<(Work, Seen), Error> {
        let beside = &mut self.connection_to(branch)?;
        for _ in 0..MOST_LOOKS {
            let read = self.transaction(c, |c| {
                let seen = look(c)?;
                at(self.path(), Moment::LookedOnce);
                self.transaction(beside, |beside| {
                    match prints(beside) {
                        Ok(prints) if prints == seen.prints => {}
                        Ok(_) | Err(Error::ChangedOutside) => return Ok(None),
                        Err(e) => return Err(e),
                    }
                    at(self.path(), Moment::ToRead);
                    let rows = self.version_reader().read_rows(c, beside, schema, None)?;
                    Ok(Some((Work { rows, unsaved: !unsaved_tables(c, self.path())?.is_empty() }, seen)))
                })
            })?;
            if let Some(read) = read {
                return Ok(read);
            }
        }
        Err(Error::ChangedOutside)
    }

    /// The work on `branch`, which `c` is on, for the screen, and the state it is of.
    pub(crate) fn take_rows(&self, c: &mut Session, branch: &SafeBranch, schema: &ModelSchema) -> Result<(Work, Taken), Error> {
        at(self.path(), Moment::ToTake);
        match self.rows_seen(c, branch, schema, |c| self.see_judged(c, branch, schema)) {
            Ok((work, seen)) => Ok((work, Taken { prints: seen.prints, newest: seen.head })),
            Err(Error::ChangedOutside) => {
                // Where a table is missing, this says which. Otherwise it is there again, which is a change too.
                at(self.path(), Moment::ToRead);
                self.version_reader().read_rows(c, &mut *self.connection_to(branch)?, schema, None)?;
                Err(Error::ChangedOutside)
            }
            Err(e) => Err(e),
        }
    }

    /// The model's rows as [`Project::read_model`] reads them, when they are the work this project last read or
    /// wrote, and [`Error::ChangedOutside`] otherwise. Nothing is taken over.
    pub fn read_work(&self, schema: &ModelSchema) -> Result<Work, Error> {
        let branch = self.current_branch();
        self.rows_seen(&mut self.settled(&branch)?, &branch, schema, |c| self.look(c)).map(|(work, _)| work)
    }

    /// How a new branch, which `c` is on, is before the work is copied to it: as the version `start` it was made
    /// at. Where preparing it `changed` something, that made the first tables, which are empty, or put foreign keys
    /// back, which leaves every table as it was but the one with the mark.
    pub(crate) fn fresh(&self, c: &mut Session, start: &str, changed: bool) -> Result<Seen, Error> {
        let mut prints = self.prints_of(start)?;
        if changed {
            let new = prints.is_none();
            prints = self.transaction(c, |c| {
                let there = self::prints(c)?;
                if !new && !there.same_but_for_the_mark(&prints) {
                    return Err(Error::ChangedOutside);
                }
                for table in OWN.iter().filter(|_| new) {
                    if holds_rows(c, table)? {
                        return Err(Error::ChangedOutside);
                    }
                }
                Ok(there)
            })?;
        }
        Ok(Seen { prints, merging: false, head: start.to_string() })
    }

    /// Goes by what the current branch holds now, whatever merges it comes from, for a test to write over it.
    #[cfg(feature = "testing")]
    pub fn go_by_what_is_there(&self) -> Result<(), Error> {
        let seen = self.transaction(&mut self.settled(&self.current_branch())?, see)?;
        self.go_by(Some(Taken { prints: seen.prints, newest: seen.head }));
        Ok(())
    }

    /// Remembers `version` as the one a new branch for the work can start at. It holds what the project has stored
    /// of the model, so nothing in it is from outside, nor undone. Nothing else moves that version, but what is
    /// read for the screen anew. Two things prove one: a save that made it, and a look that finds nothing unsaved.
    pub(crate) fn proven(&self, version: &str) {
        if let Some(taken) = &mut self.known().taken {
            taken.newest = version.to_string();
        }
    }

    /// Looks whether the branch `c` is on holds what this project goes by, in the transaction `c` has begun.
    /// `c` is [`Project::settled`].
    pub(crate) fn look(&self, c: &mut impl Queryable) -> Result<Seen, Error> {
        let taken = self.taken()?;
        let or = self.known().or.clone();
        let seen = see(c)?;
        let found = std::iter::once(taken).chain(or).find(|own| !seen.merging && own.prints == seen.prints);
        let found = found.ok_or(Error::ChangedOutside)?;
        let moved = found.newest != seen.head;
        self.go_by(Some(found));
        if moved && unsaved_tables(c, self.path())?.is_empty() {
            self.proven(&seen.head);
        }
        Ok(seen)
    }

    /// Sends `last`, with which the transaction of `c` ends and the branch it is on holds `then`. That is
    /// what the project goes by from then on, or none where it goes by nothing there. When the answer is
    /// lost, the branch may hold either.
    pub(crate) fn finish(&self, c: &mut mysql::Conn, last: &str, then: Option<Taken>) -> Result<(), mysql::Error> {
        let done = answer(self.path(), c, last);
        if let Some(then) = then {
            match &done {
                Ok(()) => self.go_by(Some(then)),
                Err(e) if reply_lost(e) => self.known().or = Some(then),
                Err(_) => {}
            }
        }
        done
    }

    /// Whether something else has changed the project since this project last read or wrote it
    /// ([`Error::ChangedOutside`]). Only looks.
    pub fn check_outside(&self) -> Result<(), Error> {
        self.transaction(&mut self.settled(&self.current_branch())?, |c| self.look(c)).map(|_| ())
    }

    /// The version of the current branch that a new one for the work starts at: the last before the change
    /// from outside, or the newest when there was none.
    ///
    /// From the one remembered ([`Project::proven`]) it goes along the first parents towards the newest there is
    /// now, over the versions that hold the same of the model as the one before or what this project has stored:
    /// those of conversations, the project's own, and one somebody made of its work. When that branch does not
    /// come from the version it begins with any more, it stays there.
    pub(crate) fn last_before_outside(&self, schema: &ModelSchema) -> Result<String, Error> {
        let taken = self.taken()?;
        let or = self.known().or.as_ref().map(|or| or.prints.clone());
        let c = &mut self.connection_to(&self.current_branch())?;
        let mut version = stands(&mut **c)?.head;
        // Newest first.
        let mut later = Vec::new();
        while version != taken.newest {
            let before = if later.len() < MOST_WALKED { first_parent(&mut **c, &version)? } else { None };
            let Some(before) = before else {
                later.clear();
                break;
            };
            later.push(std::mem::replace(&mut version, before));
        }
        let mut start = taken.newest;
        let mut held = start_with(c, &start, schema)?;
        // A look does not see a row in a table nobody named, so the last one may have passed over it.
        for _ in 0..MOST_WALKED {
            if held.is_some() {
                break;
            }
            let Some(before) = first_parent(&mut **c, &start)? else { break };
            later.clear();
            held = start_with(c, &before, schema)?;
            start = before;
        }
        while let (Some(before), Some(version)) = (&held, later.pop()) {
            let there = start_with(c, &version, schema)?;
            if !there.as_ref().is_some_and(|there| there == before || *there == taken.prints || or.as_ref() == Some(there)) {
                break;
            }
            (start, held) = (version, there);
        }
        Ok(start)
    }

    /// What the version `hash` holds.
    pub(crate) fn prints_of(&self, hash: &str) -> Result<Prints, Error> {
        let mut c = self.sessions.open()?;
        c.use_database(&format!("{DATABASE}/{hash}")).map_err(sql("cannot open the version"))?;
        prints(&mut c)
    }
}
