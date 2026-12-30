#[cfg(feature = "testing")]
pub(crate) mod faults;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{MutexGuard, PoisonError};

use archforge_mof::rows::Rows;
use mysql::prelude::Queryable;

use crate::branch_name::SafeBranch;
use crate::chat::is_commit;
use crate::model::{IN_USE, MAX_TABLES, ModelSchema, OWN, holds_rows_unnamed, sql, unsaved_tables};
use crate::saving::reply_lost;
use crate::sessions::Session;
use crate::{DATABASE, Error, Project, judge};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Prints(BTreeMap<String, String>);

impl Prints {
    pub(crate) fn is_none(&self) -> bool {
        self.0.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) prints: Prints,
    pub(crate) merging: bool,
    pub(crate) head: String,
}

#[derive(Debug, Clone)]
pub struct Taken {
    pub(crate) prints: Prints,
    pub(crate) newest: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Work {
    pub rows: Rows,
    pub unsaved: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Known {
    taken: Option<Taken>,
    or: Option<Taken>,
    unanswered: BTreeSet<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Moment {
    ToTake,
    LookedOnce,
    ToRead,
    WriteLooked,
    TablesMade,
    RowsWritten,
    SaveLooked,
    SaveUnstaged,
    SaveListed,
    SaveStaged,
    VersionMade,
    ChatsKept,
    BackLooked,
    WentBack,
}

pub(crate) fn at(path: &Path, moment: Moment) {
    #[cfg(feature = "testing")]
    faults::reached(path, moment);
    #[cfg(not(feature = "testing"))]
    let _ = (path, moment);
}

fn no_such_table(e: &mysql::Error) -> bool {
    matches!(e, mysql::Error::MySqlError(e) if e.code == 1146)
}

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
    let read = rows.iter().map(|row| Some((text(row, 0)?, text(row, 1).filter(|hash| is_commit(hash))?)));
    read.collect::<Option<BTreeMap<_, _>>>().map(Prints).ok_or(Error::ChangedOutside)
}

pub(crate) fn answer(path: &Path, c: &mut mysql::Conn, send: impl FnOnce(&mut mysql::Conn) -> Result<(), mysql::Error>) -> Result<(), mysql::Error> {
    #[cfg(feature = "testing")]
    let send = match faults::answer(path, c, send) {
        Ok(lost) => return Err(lost),
        Err(send) => send,
    };
    let _ = path;
    send(c)
}

pub(crate) struct Stands {
    pub(crate) merging: bool,
    pub(crate) head: String,
    pub(crate) branch: String,
}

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

pub(crate) fn see(c: &mut impl Queryable) -> Result<Seen, Error> {
    let Stands { merging, head, .. } = stands(c)?;
    Ok(Seen { prints: prints(c)?, merging, head })
}

pub(crate) fn unheard(e: &Error) -> bool {
    matches!(e, Error::Sql { source, .. } if reply_lost(source))
}

const MOST_WALKED: usize = 200;

const MOST_LOOKS: usize = 5;

fn first_parent(c: &mut impl Queryable, hash: &str) -> Result<Option<String>, Error> {
    let parent: Option<mysql::Row> = c
        .exec_first("SELECT LEFT(CAST(parent_hash AS CHAR), 64) FROM dolt_commit_ancestors WHERE commit_hash = ? AND parent_index = 0", (hash,))
        .map_err(sql("cannot read the project's history"))?;
    Ok(parent.and_then(|row| row.get_opt::<String, usize>(0)).and_then(Result::ok).filter(|hash| is_commit(hash)))
}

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

    pub(crate) fn go_by(&self, taken: Option<Taken>) {
        let mut known = self.known();
        (known.taken, known.or) = (taken, None);
    }

    pub(crate) fn taken(&self) -> Result<Taken, Error> {
        self.known().taken.clone().ok_or(Error::NotTaken)
    }

    pub(crate) fn settled(&self, branch: &SafeBranch) -> Result<Session, Error> {
        let unanswered = self.known().unanswered.clone();
        for id in unanswered {
            self.sessions.end(id).map_err(|why| Error::Unanswered { why })?;
            self.known().unanswered.remove(&id);
        }
        self.connection_to(branch)
    }

    pub(crate) fn heard<T>(&self, c: &mut Session, done: Result<T, Error>) -> Result<T, Error> {
        if done.as_ref().is_err_and(unheard) {
            c.give_up();
            self.known().unanswered.insert(c.id());
        }
        done
    }

    pub(crate) fn transaction<T>(&self, c: &mut Session, work: impl FnOnce(&mut mysql::Conn) -> Result<T, Error>) -> Result<T, Error> {
        let done = c.query_drop("START TRANSACTION").map_err(sql("cannot start a transaction")).and_then(|()| work(c));
        let done = self.heard(c, done);
        if !done.as_ref().is_err_and(unheard)
            && let Err(e) = c.query_drop("ROLLBACK")
        {
            log::debug!("a transaction was not rolled back: {e}");
        }
        done
    }

    pub(crate) fn see_judged(&self, c: &mut mysql::Conn, branch: &SafeBranch, schema: &ModelSchema) -> Result<Seen, Error> {
        let seen = see(c)?;
        if seen.merging {
            return Err(Error::MergeUnfinished { branch: branch.stored().to_string() });
        }
        judge::version(&self.sessions, self.path(), schema, branch, &seen.head)?;
        Ok(seen)
    }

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

    pub(crate) fn take_rows(&self, c: &mut Session, branch: &SafeBranch, schema: &ModelSchema) -> Result<(Work, Taken), Error> {
        at(self.path(), Moment::ToTake);
        match self.rows_seen(c, branch, schema, |c| self.see_judged(c, branch, schema)) {
            Ok((work, seen)) => Ok((work, Taken { prints: seen.prints, newest: seen.head })),
            Err(Error::ChangedOutside) => {
                at(self.path(), Moment::ToRead);
                self.version_reader().read_rows(c, &mut *self.connection_to(branch)?, schema, None)?;
                Err(Error::ChangedOutside)
            }
            Err(e) => Err(e),
        }
    }

    pub fn read_work(&self, schema: &ModelSchema) -> Result<Work, Error> {
        let branch = self.current_branch();
        self.rows_seen(&mut self.settled(&branch)?, &branch, schema, |c| self.look(c)).map(|(work, _)| work)
    }

    #[cfg(feature = "testing")]
    pub fn go_by_what_is_there(&self) -> Result<(), Error> {
        let seen = self.transaction(&mut self.settled(&self.current_branch())?, see)?;
        self.go_by(Some(Taken { prints: seen.prints, newest: seen.head }));
        Ok(())
    }

    pub(crate) fn proven(&self, version: &str) {
        if let Some(taken) = &mut self.known().taken {
            taken.newest = version.to_string();
        }
    }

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

    pub(crate) fn finish(&self, c: &mut mysql::Conn, last: &str, then: Option<Taken>) -> Result<(), mysql::Error> {
        let done = answer(self.path(), c, |c| c.query_drop(last));
        if let Some(then) = then {
            match &done {
                Ok(()) => self.go_by(Some(then)),
                Err(e) if reply_lost(e) => self.known().or = Some(then),
                Err(_) => {}
            }
        }
        done
    }

    pub fn check_outside(&self) -> Result<(), Error> {
        self.transaction(&mut self.settled(&self.current_branch())?, |c| self.look(c)).map(|_| ())
    }

    pub(crate) fn last_before_outside(&self, schema: &ModelSchema) -> Result<String, Error> {
        let taken = self.taken()?;
        let or = self.known().or.as_ref().map(|or| or.prints.clone());
        let c = &mut self.connection_to(&self.current_branch())?;
        let mut version = stands(&mut **c)?.head;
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

    pub(crate) fn prints_of(&self, hash: &str) -> Result<Prints, Error> {
        let mut c = self.sessions.open()?;
        c.use_database(&format!("{DATABASE}/{hash}")).map_err(sql("cannot open the version"))?;
        prints(&mut c)
    }
}
