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

const MOST_BYTES: usize = 4 * MAX_READ_BYTES;
const CELL: usize = size_of::<Option<Box<[u8]>>>();

type Row = Rc<[Option<Box<[u8]>>]>;

struct Answer {
    columns: Vec<String>,
    rows: Vec<Row>,
}

enum Stop {
    Unread(String),
    Cut,
    Unfinished(String),
    Wrong(Wrong),
    Bad(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Wrong {
    Clash(Vec<String>),
    Shape(String),
}

impl Stop {
    fn other_columns(table: &str) -> Stop {
        Stop::Wrong(Wrong::Shape(format!("the table {table} has other columns in one of its versions")))
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Looked {
    pub versions: usize,
    pub several: usize,
    pub clashing: usize,
    pub folded: usize,
}

struct Commit {
    hash: String,
    parents: Vec<String>,
    email: String,
}

struct Suspect {
    commits: Vec<Commit>,
    wrong: Vec<(String, Wrong)>,
    not_good: HashSet<String>,
}

struct Judge<'a> {
    c: Session,
    path: &'a Path,
    schema: &'a ModelSchema,
    states: HashMap<String, (again::State, usize)>,
    folds: HashMap<String, (again::State, again::Elements)>,
    used: HashSet<String>,
    looked: Looked,
}

pub(crate) fn branch(sessions: &Sessions, path: &Path, schema: &ModelSchema, branch: &SafeBranch) -> Result<Looked, Error> {
    let mut judge = Judge::on(sessions, path, schema, branch)?;
    match judge.branch(branch) {
        Ok(()) => Ok(judge.looked),
        Err(stop) => Err(refusal(sessions, branch, "HEAD", stop)),
    }
}

pub(crate) fn version(sessions: &Sessions, path: &Path, schema: &ModelSchema, on: &SafeBranch, commit: &str) -> Result<Looked, Error> {
    let mut judge = Judge::on(sessions, path, schema, on)?;
    match judge.version(on, commit) {
        Ok(()) => Ok(judge.looked),
        Err(stop) => Err(refusal(sessions, on, commit, stop)),
    }
}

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

fn is_cut(sessions: &Sessions, branch: &SafeBranch, tip: &str) -> bool {
    let Ok(mut c) = database_connection(sessions, branch) else { return false };
    let Ok(answer) = read_over(&mut c, &history_of(tip, &[]), MOST_BYTES) else { return false };
    let Ok(commits) = answer.rows.iter().map(Commit::read).collect::<Result<Vec<_>, _>>() else { return false };
    let there: HashSet<&str> = commits.iter().map(|commit| commit.hash.as_str()).collect();
    commits.iter().flat_map(|commit| &commit.parents).any(|parent| !there.contains(parent.as_str()))
}

fn history_of(tip: &str, but: &[String]) -> String {
    let not: String = if but.is_empty() { String::new() } else { format!(", '--not', '{}'", but.join("', '")) };
    format!("SELECT commit_hash, parents, email FROM DOLT_LOG('{tip}', '--parents'{not})")
}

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

fn taken(row: &Row) -> usize {
    row.iter().map(|cell| CELL + cell.as_ref().map_or(0, |bytes| bytes.len())).sum()
}

fn text(row: &Row, at: usize) -> Result<Option<String>, Stop> {
    let cell = row.get(at).ok_or_else(|| Stop::Unread("an answer has a column too few".into()))?;
    cell.as_ref().map(|bytes| String::from_utf8(bytes.to_vec()).map_err(|_| Stop::Unread("an answer is not text".into()))).transpose()
}

fn commit(row: &Row, at: usize) -> Result<String, Stop> {
    text(row, at)?.filter(|hash| is_commit(hash)).ok_or_else(|| Stop::Unread("a version does not read as one".into()))
}

impl Commit {
    fn sides(&self) -> Result<[&str; 2], Stop> {
        match &self.parents[..] {
            [one, other] => Ok([one, other]),
            _ => Err(Stop::Wrong(Wrong::Shape("it brings more than two versions together".into()))),
        }
    }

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

    fn read(&mut self, query: &str) -> Result<Answer, Stop> {
        #[cfg(feature = "testing")]
        if let Some(answer) = faults::instead(self.path, &mut self.c, query) {
            return answer;
        }
        read_over(&mut self.c, query, MOST_BYTES)
    }

    fn hashes(&mut self, query: &str) -> Result<Vec<String>, Stop> {
        self.read(query)?.rows.iter().map(|row| commit(row, 0)).collect()
    }

    fn branch(&mut self, branch: &SafeBranch) -> Result<(), Stop> {
        let head = self.head()?.ok_or_else(|| Stop::Unfinished(branch.stored().to_string()))?;
        match self.suspect(&head)? {
            None => Ok(()),
            Some(suspect) => Err(Stop::Bad(self.way_back(branch, &head, &suspect)?)),
        }
    }

    fn version(&mut self, on: &SafeBranch, commit: &str) -> Result<(), Stop> {
        let Some(suspect) = self.suspect(commit)? else { return Ok(()) };
        let mut branches = self.branches()?;
        branches.sort_by_key(|(name, _)| !name.eq_ignore_ascii_case(on.stored()));
        for (branch, head) in branches {
            if self.comes_from(std::slice::from_ref(&head), commit)?
                && let Ok(branch) = SafeBranch::found(&branch)
                && let Some(suspect) = self.suspect(&head)?
            {
                self.c.use_database(&database_name(&branch)).map_err(|e| Stop::Unread(e.to_string()))?;
                if self.head()?.is_none() {
                    return Err(Stop::Unfinished(branch.stored().to_string()));
                }
                return Err(Stop::Bad(self.way_back(&branch, &head, &suspect)?));
            }
        }
        Err(Stop::Bad(way_back::found(&suspect.wrong.into_iter().map(|(_, wrong)| wrong).collect::<Vec<_>>())))
    }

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

    fn branches(&mut self) -> Result<Vec<(String, String)>, Stop> {
        let answer = self.read("SELECT name, hash FROM dolt_branches ORDER BY name")?;
        if answer.rows.is_empty() {
            return Err(Stop::Unread("the branches read as none".into()));
        }
        answer.rows.iter().map(|row| Ok((text(row, 0)?.unwrap_or_default(), commit(row, 1)?))).collect()
    }

    fn comes_from(&mut self, tips: &[String], commit: &str) -> Result<bool, Stop> {
        if tips.is_empty() {
            return Ok(false);
        }
        let query = format!("SELECT commit_hash FROM DOLT_LOG('{}') WHERE commit_hash = '{commit}'", tips.join("', '"));
        Ok(self.hashes(&query)?.iter().any(|found| found == commit))
    }

    fn history(&mut self, tip: &str, but: &[String]) -> Result<Vec<Commit>, Stop> {
        let commits: Vec<Commit> = self.read(&history_of(tip, but))?.rows.iter().map(Commit::read).collect::<Result<_, _>>()?;
        let has_it = if commits.is_empty() { self.comes_from(but, tip)? } else { commits.iter().any(|commit| commit.hash == tip) };
        if has_it { Ok(commits) } else { Err(Stop::Unread(format!("the history of {tip} reads as empty"))) }
    }

    fn suspect(&mut self, tip: &str) -> Result<Option<Suspect>, Stop> {
        let mut known = memory::read(self.path);
        if known.iter().any(|commit| commit == tip) {
            return Ok(None);
        }
        if !known.is_empty() {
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
