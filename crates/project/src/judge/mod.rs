//! Whether the merges a branch comes from are to be trusted, asked before the branch is read.
//!
//! Two branches that merged each other before can have several newest common versions. Dolt then
//! compares with a version it makes up of them, and may lose a change without a word. So Archforge
//! works such a merge out again from the real versions ([`again`]), and does not read a branch when
//! the merge is not the same: the branch stays as it is, and the reason says how the person takes
//! the merge back without losing a version ([`way_back`]). Each merge is looked at once, as the
//! versions known to be good are remembered ([`memory`]).
//!
//! What Dolt could not read is kept apart from what was found wrong, by type and never by the words
//! of an error: a merge that could not be read is not called a bad one. Every answer that must hold
//! something is refused when it is empty.
//!
//! This covers `dolt merge`. A squash merge, a cherry-pick and whatever else drops or rewrites
//! history leaves no merge to look at.

mod again;
#[cfg(feature = "testing")]
pub(crate) mod faults;
mod memory;
mod way_back;

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;

use mysql::prelude::Queryable;

use crate::Error;
use crate::branch_name::SafeBranch;
use crate::chat::is_commit;
use crate::model::{MAX_READ_BYTES, ModelSchema, database_connection, database_name};
use crate::sessions::{Session, Sessions};

/// The most memory one answer, and all the versions held at once, may take. A merge takes five
/// versions or more, which share the rows they have alike.
const MOST_BYTES: usize = 4 * MAX_READ_BYTES;
/// What a cell takes beside its bytes.
const CELL: usize = size_of::<Option<Box<[u8]>>>();

/// A row as Dolt gives it, each cell as text or bytes, none for `NULL`.
type Row = Rc<[Option<Box<[u8]>>]>;

/// What Dolt answers to a query.
struct Answer {
    columns: Vec<String>,
    rows: Vec<Row>,
}

/// Why the judging of a branch ended without finding it good.
enum Stop {
    /// Something could not be read, or an answer that must hold something is empty; says why.
    Unread(String),
    /// A version named as a parent is not in the project.
    Cut,
    /// A merge is not finished on this branch, by its stored name.
    Unfinished(String),
    /// The merge being looked at is not to be trusted.
    Wrong(Wrong),
    /// The branch comes from a merge that is not; what the person is told.
    Bad(String),
}

/// Why a merge is not to be trusted.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Wrong {
    /// It is not what the versions themselves give. Names what is at stake, oldest merge first.
    Clash(Vec<String>),
    /// It cannot be worked out again; says why.
    Shape(String),
}

impl Stop {
    fn other_columns(table: &str) -> Stop {
        Stop::Wrong(Wrong::Shape(format!("the table {table} has other columns in one of its versions")))
    }
}

/// What was looked at, for a test to see that something was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Looked {
    /// The versions not remembered.
    pub versions: usize,
    /// Of their merges, those with several newest common versions.
    pub several: usize,
    /// Of these, those whose common versions clash.
    pub clashing: usize,
    /// How often several common versions were brought to one state, for these merges and for each other:
    /// of three or more, each two of them as well.
    pub folded: usize,
}

/// One version of a history.
struct Commit {
    hash: String,
    parents: Vec<String>,
    email: String,
}

/// The versions a branch comes from that are not remembered, when one of them is a bad merge.
struct Suspect {
    /// Newest first.
    commits: Vec<Commit>,
    /// The merges not to be trusted, oldest first.
    wrong: Vec<(String, Wrong)>,
    /// They and everything that comes from them.
    not_good: HashSet<String>,
}

/// Judges over one session. `c` is on the branch being judged.
struct Judge<'a> {
    c: Session,
    path: &'a Path,
    schema: &'a ModelSchema,
    /// The versions held, each with the memory it added to those held before.
    states: HashMap<String, (again::State, usize)>,
    /// What several versions come to, by their names in a row; see [`Judge::folded`].
    folds: HashMap<String, (again::State, again::Elements)>,
    /// Those of both that the merge being looked at needed.
    used: HashSet<String>,
    looked: Looked,
}

/// Refuses `branch`, naming how to go back, unless every merge it comes from is to be trusted and
/// none is unfinished. Only looks: the project's database stays as it is.
pub(crate) fn branch(sessions: &Sessions, path: &Path, schema: &ModelSchema, branch: &SafeBranch) -> Result<Looked, Error> {
    let mut judge = Judge::on(sessions, path, schema, branch)?;
    match judge.branch(branch) {
        Ok(()) => Ok(judge.looked),
        Err(stop) => Err(refusal(sessions, branch, "HEAD", stop)),
    }
}

/// Refuses the version `commit` as [`branch()`] does a branch. The reason names the way back of a
/// branch that comes from it, `on` before any other; without one it only says what is wrong. While a
/// merge is not finished on that branch it says so, as opening the branch does.
pub(crate) fn version(sessions: &Sessions, path: &Path, schema: &ModelSchema, on: &SafeBranch, commit: &str) -> Result<Looked, Error> {
    let mut judge = Judge::on(sessions, path, schema, on)?;
    match judge.version(on, commit) {
        Ok(()) => Ok(judge.looked),
        Err(stop) => Err(refusal(sessions, on, commit, stop)),
    }
}

/// `stop` as the project's error. When something could not be read, it looks over a session of its
/// own whether a version is missing from what `tip` comes from: then that is why, whatever is
/// remembered.
fn refusal(sessions: &Sessions, branch: &SafeBranch, tip: &str, stop: Stop) -> Error {
    match stop {
        Stop::Unread(why) if is_cut(sessions, branch, tip) => {
            log::warn!("the history of {} was cut: {why}", branch.stored());
            Error::HistoryCut
        }
        Stop::Unread(why) => Error::MergesUnchecked { why },
        Stop::Cut => Error::HistoryCut,
        Stop::Unfinished(branch) => Error::MergeUnfinished { branch },
        Stop::Wrong(wrong) => Error::BadMerge { why: way_back::found(&[wrong]) },
        Stop::Bad(why) => Error::BadMerge { why },
    }
}

/// Whether a version `tip` comes from is not in the project. Not when that cannot be read either.
fn is_cut(sessions: &Sessions, branch: &SafeBranch, tip: &str) -> bool {
    let Ok(mut c) = database_connection(sessions, branch) else { return false };
    let Ok(answer) = read_over(&mut c, &history_of(tip, &[]), MOST_BYTES) else { return false };
    let Ok(commits) = answer.rows.iter().map(Commit::read).collect::<Result<Vec<_>, _>>() else { return false };
    let there: HashSet<&str> = commits.iter().map(|commit| commit.hash.as_str()).collect();
    commits.iter().flat_map(|commit| &commit.parents).any(|parent| !there.contains(parent.as_str()))
}

/// The query for the versions `tip` comes from, itself among them and newest first, without `but`
/// and what those come from.
fn history_of(tip: &str, but: &[String]) -> String {
    let not: String = if but.is_empty() { String::new() } else { format!(", '--not', '{}'", but.join("', '")) };
    format!("SELECT commit_hash, parents, email FROM DOLT_LOG('{tip}', '--parents'{not})")
}

/// Asks `query` over `c` and gives all of its answer, within `most` bytes. Every failure is
/// [`Stop::Unread`], whatever its kind.
fn read_over(c: &mut mysql::Conn, query: &str, most: usize) -> Result<Answer, Stop> {
    let unread = |e: mysql::Error| Stop::Unread(e.to_string());
    let mut result = c.query_iter(query).map_err(unread)?;
    let columns = result.columns().as_ref().iter().map(|column| column.name_str().into_owned()).collect();
    let (mut rows, mut bytes) = (Vec::new(), 0_usize);
    for row in result.by_ref() {
        let cells = row.map_err(unread)?.unwrap_raw().into_iter().map(|value| match value {
            Some(mysql::Value::Bytes(cell)) => Ok(Some(cell.into_boxed_slice())),
            Some(mysql::Value::NULL) => Ok(None),
            _ => Err(Stop::Unread("a value does not read as text".into())),
        });
        let row = cells.collect::<Result<Row, Stop>>()?;
        bytes = bytes.saturating_add(taken(&row));
        if bytes > most {
            return Err(Stop::Unread("it is more than Archforge reads at once".into()));
        }
        rows.push(row);
    }
    Ok(Answer { columns, rows })
}

/// The memory `row` takes.
fn taken(row: &Row) -> usize {
    row.iter().map(|cell| CELL + cell.as_ref().map_or(0, |bytes| bytes.len())).sum()
}

/// The text in column `at` of `row`; none where it is empty.
fn text(row: &Row, at: usize) -> Result<Option<String>, Stop> {
    let cell = row.get(at).ok_or_else(|| Stop::Unread("an answer has a column too few".into()))?;
    cell.as_ref().map(|bytes| String::from_utf8(bytes.to_vec()).map_err(|_| Stop::Unread("an answer is not text".into()))).transpose()
}

/// The commit in column `at` of `row`.
fn commit(row: &Row, at: usize) -> Result<String, Stop> {
    text(row, at)?.filter(|hash| is_commit(hash)).ok_or_else(|| Stop::Unread("a version does not read as one".into()))
}

impl Commit {
    /// The two versions this merge brings together. Of more it cannot be worked out again: Dolt makes
    /// none, and one made elsewhere is never taken.
    fn sides(&self) -> Result<[&str; 2], Stop> {
        match &self.parents[..] {
            [one, other] => Ok([one, other]),
            _ => Err(Stop::Wrong(Wrong::Shape("it brings more than two versions together".into()))),
        }
    }

    /// A row of [`history_of`].
    fn read(row: &Row) -> Result<Commit, Stop> {
        let parents = text(row, 1)?.unwrap_or_default();
        let parents: Vec<String> = parents.split(',').map(|parent| parent.trim().to_string()).filter(|parent| !parent.is_empty()).collect();
        if !parents.iter().all(|parent| is_commit(parent)) {
            return Err(Stop::Unread("a version before another does not read as one".into()));
        }
        Ok(Commit { hash: commit(row, 0)?, parents, email: text(row, 2)?.unwrap_or_default() })
    }
}

impl<'a> Judge<'a> {
    fn on(sessions: &Sessions, path: &'a Path, schema: &'a ModelSchema, branch: &SafeBranch) -> Result<Judge<'a>, Error> {
        let c = database_connection(sessions, branch)?;
        Ok(Judge { c, path, schema, states: HashMap::new(), folds: HashMap::new(), used: HashSet::new(), looked: Looked::default() })
    }

    /// Asks Dolt; see [`read_over`].
    fn read(&mut self, query: &str) -> Result<Answer, Stop> {
        #[cfg(feature = "testing")]
        if let Some(answer) = faults::instead(self.path, &mut self.c, query) {
            return answer;
        }
        read_over(&mut self.c, query, MOST_BYTES)
    }

    /// The commits in the first column of the answer to `query`.
    fn hashes(&mut self, query: &str) -> Result<Vec<String>, Stop> {
        self.read(query)?.rows.iter().map(|row| commit(row, 0)).collect()
    }

    /// Looks at the branch the session is on, which is `branch`.
    fn branch(&mut self, branch: &SafeBranch) -> Result<(), Stop> {
        let head = self.head()?.ok_or_else(|| Stop::Unfinished(branch.stored().to_string()))?;
        match self.suspect(&head)? {
            None => Ok(()),
            Some(suspect) => Err(Stop::Bad(self.way_back(branch, &head, &suspect)?)),
        }
    }

    /// Looks at the version `commit`; see [`version()`].
    fn version(&mut self, on: &SafeBranch, commit: &str) -> Result<(), Stop> {
        let Some(suspect) = self.suspect(commit)? else { return Ok(()) };
        // What comes from it is no better, so the way back is that of a branch that does.
        let mut branches = self.branches()?;
        branches.sort_by_key(|(name, _)| !name.eq_ignore_ascii_case(on.stored()));
        for (branch, head) in branches {
            if self.comes_from(std::slice::from_ref(&head), commit)?
                && let Ok(branch) = SafeBranch::found(&branch)
                && let Some(suspect) = self.suspect(&head)?
            {
                // The way back ends in a reset, which would throw away the merge being made there.
                self.c.use_database(&database_name(&branch)).map_err(|e| Stop::Unread(e.to_string()))?;
                if self.head()?.is_none() {
                    return Err(Stop::Unfinished(branch.stored().to_string()));
                }
                return Err(Stop::Bad(self.way_back(&branch, &head, &suspect)?));
            }
        }
        Err(Stop::Bad(way_back::found(&suspect.wrong.into_iter().map(|(_, wrong)| wrong).collect::<Vec<_>>())))
    }

    /// The version the session's branch is at; none while a merge on it is not finished.
    fn head(&mut self) -> Result<Option<String>, Stop> {
        let answer = self.read("SELECT HASHOF('HEAD'), is_merging FROM dolt_merge_status")?;
        let [row] = &answer.rows[..] else { return Err(Stop::Unread("where the branch is cannot be read".into())) };
        let head = commit(row, 0)?;
        match text(row, 1)?.as_deref() {
            Some("0" | "false") => Ok(Some(head)),
            Some("1" | "true") => Ok(None),
            _ => Err(Stop::Unread("whether a merge is unfinished cannot be read".into())),
        }
    }

    /// Every branch by its name and the version it is at.
    fn branches(&mut self) -> Result<Vec<(String, String)>, Stop> {
        let answer = self.read("SELECT name, hash FROM dolt_branches ORDER BY name")?;
        if answer.rows.is_empty() {
            return Err(Stop::Unread("the branches read as none".into()));
        }
        answer.rows.iter().map(|row| Ok((text(row, 0)?.unwrap_or_default(), commit(row, 1)?))).collect()
    }

    /// Whether one of `tips`, or a version one of them comes from, is `commit`.
    fn comes_from(&mut self, tips: &[String], commit: &str) -> Result<bool, Stop> {
        if tips.is_empty() {
            return Ok(false);
        }
        let query = format!("SELECT commit_hash FROM DOLT_LOG('{}') WHERE commit_hash = '{commit}'", tips.join("', '"));
        Ok(self.hashes(&query)?.iter().any(|found| found == commit))
    }

    /// The versions [`history_of`] asks for. `tip` is among them unless it is in one of `but`.
    fn history(&mut self, tip: &str, but: &[String]) -> Result<Vec<Commit>, Stop> {
        let commits: Vec<Commit> = self.read(&history_of(tip, but))?.rows.iter().map(Commit::read).collect::<Result<_, _>>()?;
        // The answer holds something, or it is known why it does not.
        let has_it = if commits.is_empty() { self.comes_from(but, tip)? } else { commits.iter().any(|commit| commit.hash == tip) };
        if has_it { Ok(commits) } else { Err(Stop::Unread(format!("the history of {tip} reads as empty"))) }
    }

    /// Looks at every merge `tip` comes from that is not remembered. None when all are to be
    /// trusted, which is remembered then.
    fn suspect(&mut self, tip: &str) -> Result<Option<Suspect>, Stop> {
        let mut known = memory::read(self.path);
        if known.iter().any(|commit| commit == tip) {
            return Ok(None);
        }
        if !known.is_empty() {
            // One that is gone, as after a reset, says nothing; asked for in the history it is an error.
            let there = self.hashes(&format!("SELECT commit_hash FROM dolt_commits WHERE commit_hash IN ('{}')", known.join("', '")))?;
            known.retain(|commit| there.contains(commit));
        }
        let commits = self.history(tip, &known)?;
        if commits.is_empty() {
            return Ok(None);
        }
        self.looked.versions += commits.len();
        let named: HashSet<&String> = commits.iter().flat_map(|commit| &commit.parents).collect();
        let listed: HashSet<&String> = commits.iter().map(|commit| &commit.hash).collect();
        let outside: Vec<&&String> = named.iter().filter(|parent| !listed.contains(*parent) && !known.contains(parent)).collect();
        if !outside.is_empty() {
            // Dolt lists a history that was cut without a word. What is there and not listed is older
            // than a version remembered.
            let whole = if known.is_empty() { Vec::new() } else { self.history(tip, &[])? };
            let there: HashSet<&String> = whole.iter().map(|commit| &commit.hash).collect();
            if outside.iter().any(|parent| !there.contains(**parent)) {
                return Err(Stop::Cut);
            }
        }
        let mut wrong = Vec::new();
        for commit in commits.iter().rev().filter(|commit| commit.parents.len() > 1) {
            match commit.sides().and_then(|[one, other]| self.check_merge(&commit.hash, one, other)) {
                Ok(()) => {}
                Err(Stop::Wrong(why)) => wrong.push((commit.hash.clone(), why)),
                Err(stop) => return Err(stop),
            }
            let used = std::mem::take(&mut self.used);
            self.states.retain(|commit, _| used.contains(commit));
            self.folds.retain(|versions, _| used.contains(versions));
        }
        self.states.clear();
        self.folds.clear();
        if wrong.is_empty() {
            let older: Vec<String> = known.into_iter().filter(|commit| named.contains(commit)).collect();
            memory::remember(self.path, tip, &older);
            return Ok(None);
        }
        let mut not_good: HashSet<String> = wrong.iter().map(|(merge, _)| merge.clone()).collect();
        let mut before = 0;
        while not_good.len() > before {
            before = not_good.len();
            for commit in commits.iter().rev() {
                if commit.parents.iter().any(|parent| not_good.contains(parent)) {
                    not_good.insert(commit.hash.clone());
                }
            }
        }
        Ok(Some(Suspect { commits, wrong, not_good }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_merge_of_more_than_two_versions_is_never_taken() {
        let merge = |parents: &[&str]| Commit { hash: "m".into(), parents: parents.iter().map(|p| p.to_string()).collect(), email: String::new() };
        assert!(matches!(merge(&["a", "b"]).sides(), Ok(["a", "b"])));
        for parents in [&["a", "b", "c"][..], &["a", "b", "c", "d"]] {
            assert!(matches!(merge(parents).sides(), Err(Stop::Wrong(Wrong::Shape(why))) if why == "it brings more than two versions together"));
        }
    }
}
