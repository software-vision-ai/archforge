//! Notices that something else changed the project's database while the project is open, so that
//! nothing is written over it (AR-1028).
//!
//! The project goes by one state of its branch ([`Known`]): what the model's tables held when it last
//! read them for the screen or wrote them, and the version that work rests on. Dolt keeps a hash of
//! what each table holds, so a state is compared by those alone ([`Prints`]). They are the same again
//! after an edit and its undo, and neither a conversation nor a new version of the same work changes
//! them. The settings, the conversations and the newest version are not compared.
//!
//! Every write looks first, in its own transaction, which sees the database as it was when it began.
//! What changes after that Dolt compares itself, row by row, when the transaction is committed, and the
//! next look notices it. A new state is taken over only with the rows that go on screen.

#[cfg(feature = "testing")]
pub(crate) mod faults;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{MutexGuard, PoisonError};

use mysql::prelude::Queryable;

use crate::branch_name::SafeBranch;
use crate::chat::is_commit;
use crate::model::{IN_USE, MAX_TABLES, ModelSchema, OWN, sql};
use crate::sessions::Session;
use crate::{Error, Project};

/// What the tables of the model hold, as the hash Dolt has of each: those the list of the tables in use
/// names, and [`OWN`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Prints(BTreeMap<String, String>);

/// A state of a branch as one look saw it.
#[derive(Debug, Clone)]
pub(crate) struct Seen {
    pub(crate) prints: Prints,
    /// Whether a merge on the branch is not finished.
    pub(crate) merging: bool,
}

/// The state of a branch whose rows go on screen, to go by from then on
/// ([`Project::move_to_branch`]).
#[derive(Debug, Clone)]
pub struct Taken {
    prints: Prints,
}

impl Taken {
    pub(crate) fn of(prints: Prints) -> Taken {
        Taken { prints }
    }
}

/// What the project goes by on its branch.
#[derive(Debug, Default)]
pub(crate) struct Known {
    /// None until something was read for the screen.
    taken: Option<Taken>,
}

/// Where a test acts in the middle of what the project does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Moment {
    /// A branch is about to be looked at, to take its state over.
    ToTake,
    /// Its state is known, and its rows are read next.
    ToRead,
    /// A write has made the tables it lacked, and starts again.
    TablesMade,
    /// A write has written its rows, and is about to commit them.
    RowsWritten,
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
/// does. An answer that a table named is not there is [`Error::ChangedOutside`]: Archforge names a table
/// and makes or drops it in one step.
pub(crate) fn prints(c: &mut impl Queryable) -> Result<Prints, Error> {
    let own: Vec<String> = OWN.iter().map(|table| format!("UNION ALL SELECT '{table}'")).collect();
    let query = format!(
        "SELECT LEFT(CAST(t.name AS CHAR), 64), LEFT(CAST(DOLT_HASHOF_TABLE(t.name) AS CHAR), 64) \
         FROM (SELECT `name` FROM `{IN_USE}` {}) t LIMIT {}",
        own.join(" "),
        MAX_TABLES + 1
    );
    let rows: Vec<mysql::Row> =
        c.query(query).map_err(|e| if no_such_table(&e) { Error::ChangedOutside } else { sql("cannot look at the model's tables")(e) })?;
    if rows.len() > MAX_TABLES {
        return Err(Error::ChangedOutside);
    }
    let text = |row: &mysql::Row, at: usize| row.get_opt::<String, usize>(at).and_then(Result::ok);
    // A name or a hash that does not read is none of Archforge's.
    let read = rows.iter().map(|row| Some((text(row, 0)?, text(row, 1).filter(|hash| is_commit(hash))?)));
    read.collect::<Option<BTreeMap<_, _>>>().map(Prints).ok_or(Error::ChangedOutside)
}

/// Looks at the branch `c` is on, in the transaction `c` has begun.
pub(crate) fn see(c: &mut impl Queryable) -> Result<Seen, Error> {
    let at: Option<mysql::Row> =
        c.query_first("SELECT CAST(is_merging AS SIGNED) FROM dolt_merge_status").map_err(sql("cannot look at the branch"))?;
    let Some(merging) = at.and_then(|row| row.get_opt::<i64, usize>(0)).and_then(Result::ok) else {
        return Err(Error::MergesUnchecked { why: "whether a merge is unfinished cannot be read".into() });
    };
    Ok(Seen { prints: prints(c)?, merging: merging != 0 })
}

/// Runs `work` in a transaction of `c`. What `work` has not committed is rolled back, whether it fails
/// or not.
pub(crate) fn in_transaction<T>(c: &mut mysql::Conn, work: impl FnOnce(&mut mysql::Conn) -> Result<T, Error>) -> Result<T, Error> {
    c.query_drop("START TRANSACTION").map_err(sql("cannot start a transaction"))?;
    let done = work(c);
    // On a connection that is gone there is nothing to roll back: the server drops what it began.
    if let Err(e) = c.query_drop("ROLLBACK") {
        log::debug!("a transaction was not rolled back: {e}");
    }
    done
}

impl Project {
    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Goes by `taken` from now on.
    pub(crate) fn go_by(&self, taken: Option<Taken>) {
        *self.known() = Known { taken };
    }

    /// Looks at `branch` before its rows are read for the screen, and looks at its history after that, so
    /// that a merge that comes in between is not taken for one looked at. None when a table is missing: the
    /// reading that follows says which.
    pub(crate) fn taken_on(&self, c: &mut Session, branch: &SafeBranch, schema: &ModelSchema) -> Result<Option<Taken>, Error> {
        at(self.path(), Moment::ToTake);
        let seen = match in_transaction(c, see) {
            Ok(seen) => seen,
            Err(Error::ChangedOutside) => return Ok(None),
            Err(e) => return Err(e),
        };
        if seen.merging {
            return Err(Error::MergeUnfinished { branch: branch.stored().to_string() });
        }
        self.check_history(branch, schema)?;
        at(self.path(), Moment::ToRead);
        Ok(Some(Taken { prints: seen.prints }))
    }

    /// Goes by what the current branch holds now, whatever merges it comes from, for a test to write over it.
    #[cfg(feature = "testing")]
    pub fn go_by_what_is_there(&self) -> Result<(), Error> {
        let seen = in_transaction(&mut *self.model_connection()?, see)?;
        self.go_by(Some(Taken { prints: seen.prints }));
        Ok(())
    }

    /// Looks whether the branch `c` is on holds what this project goes by, in the transaction `c` has begun.
    pub(crate) fn look(&self, c: &mut impl Queryable) -> Result<Seen, Error> {
        let Some(Taken { prints }) = self.known().taken.clone() else { return Err(Error::NotTaken) };
        let seen = see(c)?;
        if seen.merging || seen.prints != prints { Err(Error::ChangedOutside) } else { Ok(seen) }
    }

    /// Goes by `prints`, which a write of this project has left.
    pub(crate) fn wrote(&self, prints: Prints) {
        if let Some(taken) = &mut self.known().taken {
            taken.prints = prints;
        }
    }

    /// Whether something else has changed the project since this project last read or wrote it
    /// ([`Error::ChangedOutside`]). Only looks.
    pub fn check_outside(&self) -> Result<(), Error> {
        in_transaction(&mut *self.model_connection()?, |c| self.look(c)).map(|_| ())
    }
}
