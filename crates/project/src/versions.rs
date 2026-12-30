use std::collections::{BTreeSet, VecDeque};

use archforge_mof::Uuid;
use mysql::prelude::Queryable;

use crate::DATABASE;
use crate::branch_name::SafeBranch;
use crate::branches::{CurrentBranch, branch_now};
use crate::chat::{id_at, is_commit, limits};
use crate::model::{database_connection, sql, unsaved_tables};
use crate::saving::{is_agent, is_version, shown_author};
use crate::sessions::{Session, Sessions};
use crate::{Error, Project};

const NOT_VERSIONS: usize = 2;
const MOST_IN_A_PAGE: usize = 200;
const MOST_COMMITS: usize = 200_000;
const TEXT_CHARS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub hash: String,
    pub description: Option<String>,
    pub author: Option<String>,
    pub by_agent: bool,
    pub date: String,
    pub previous: Option<String>,
    pub shared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Versions {
    pub versions: Vec<Version>,
    pub more: bool,
}

#[derive(Debug, Clone)]
pub struct VersionReader {
    pub(crate) sessions: Sessions,
    path: std::path::PathBuf,
    branch: CurrentBranch,
}

struct Commit {
    hash: String,
    name: String,
    email: String,
    date: String,
    message: String,
}

struct Gathering<'a> {
    after: Option<&'a str>,
    limit: usize,
    page: Versions,
    base: Option<String>,
    shared: bool,
}

impl Gathering<'_> {
    fn take(&mut self, commit: Commit) -> bool {
        self.shared |= self.base.as_deref() == Some(commit.hash.as_str());
        if !is_version(&commit.email) {
            return false;
        }
        if let Some(after) = self.after {
            if after == commit.hash {
                self.after = None;
            }
            return false;
        }
        if let Some(newer) = self.page.versions.last_mut() {
            newer.previous = Some(commit.hash.clone());
        }
        if self.page.versions.len() == self.limit {
            self.page.more = true;
            return true;
        }
        self.page.versions.push(Version {
            author: shown_author(&commit.name, &commit.email).map(str::to_string),
            by_agent: is_agent(&commit.email),
            description: (!is_automatic(&commit.message)).then_some(commit.message),
            date: commit.date,
            previous: None,
            shared: self.shared,
            hash: commit.hash,
        });
        false
    }
}

impl Project {
    pub fn version_reader(&self) -> VersionReader {
        VersionReader { sessions: self.sessions.clone(), path: self.path().to_path_buf(), branch: self.branch.clone() }
    }

    pub fn versions(&self, after: Option<&str>, limit: usize) -> Result<Versions, Error> {
        self.version_reader().versions(after, limit)
    }

    pub fn branches(&self, max: usize) -> Result<crate::Branches, Error> {
        self.version_reader().branches(max)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchCounts {
    pub versions_only_here: u64,
    pub conversations: u64,
    pub unsaved: bool,
}

fn text_at(row: &mysql::Row, i: usize) -> Option<String> {
    row.get_opt::<String, usize>(i).and_then(Result::ok)
}

impl VersionReader {
    pub fn branch_counts(&self, branch: &SafeBranch) -> Result<BranchCounts, Error> {
        self.branch_counts_after(branch, || ())
    }

    #[cfg(feature = "testing")]
    pub fn branch_counts_interrupted(&self, branch: &SafeBranch, meanwhile: impl FnOnce()) -> Result<BranchCounts, Error> {
        self.branch_counts_after(branch, meanwhile)
    }

    pub(crate) fn chats_only_on(&self, branch: &SafeBranch) -> Result<Vec<Uuid>, Error> {
        let mut c = database_connection(&self.sessions, branch)?;
        let others = self.other_heads(&mut c, branch)?;
        let mut only = self.chat_ids(&mut c)?;
        for head in others {
            c.use_database(&format!("{DATABASE}/{head}")).map_err(sql("cannot read another branch's conversations"))?;
            let there = self.chat_ids(&mut c)?;
            only.retain(|id| !there.contains(id));
        }
        Ok(only.into_iter().collect())
    }

    fn chat_ids(&self, c: &mut mysql::Conn) -> Result<BTreeSet<Uuid>, Error> {
        if !self.holds_chats(c)? {
            return Ok(BTreeSet::new());
        }
        let most = limits::CHATS_PER_PROJECT + 1;
        let rows: Vec<mysql::Row> = c.query(format!("SELECT `id` FROM `chat` LIMIT {most}")).map_err(sql("cannot read the conversations"))?;
        if rows.len() == most {
            return Err(Error::Damaged { path: self.path.clone(), why: "it holds too many conversations to tell which go with a branch".into() });
        }
        rows.iter().map(|r| id_at(r, 0).map_err(|why| Error::Damaged { path: self.path.clone(), why })).collect()
    }

    fn holds_chats(&self, c: &mut mysql::Conn) -> Result<bool, Error> {
        let held: Option<mysql::Row> = c
            .query_first("SELECT 1 FROM information_schema.tables WHERE table_schema = DATABASE() AND table_name = 'chat'")
            .map_err(sql("cannot list the branch's tables"))?;
        Ok(held.is_some())
    }

    fn branch_counts_after(&self, branch: &SafeBranch, meanwhile: impl FnOnce()) -> Result<BranchCounts, Error> {
        let mut c = database_connection(&self.sessions, branch)?;
        meanwhile();
        let others = self.other_heads(&mut c, branch)?;
        let versions_only_here = self.versions_only_on(&mut c, branch, &others)?;
        let conversations = self.conversations_held(&mut c)?;
        Ok(BranchCounts { versions_only_here, conversations, unsaved: !unsaved_tables(&mut c, &self.path)?.is_empty() })
    }

    fn other_heads(&self, c: &mut mysql::Conn, branch: &SafeBranch) -> Result<BTreeSet<String>, Error> {
        let rows: Vec<mysql::Row> =
            c.query("SELECT CAST(name AS CHAR), LEFT(CAST(hash AS CHAR), 64) FROM dolt_branches").map_err(sql("cannot list the branches"))?;
        let mut heads = BTreeSet::new();
        for row in &rows {
            if text_at(row, 0).is_none_or(|name| !name.eq_ignore_ascii_case(branch.stored())) {
                heads.insert(text_at(row, 1).filter(|hash| is_commit(hash)).ok_or_else(|| self.damaged_log())?);
            }
        }
        Ok(heads)
    }

    fn versions_only_on(&self, c: &mut mysql::Conn, branch: &SafeBranch, others: &BTreeSet<String>) -> Result<u64, Error> {
        let quoted: Vec<String> = others.iter().map(|hash| format!("'{hash}'")).collect();
        let not = if quoted.is_empty() { String::new() } else { format!(", '--not', {}", quoted.join(", ")) };
        let query = format!(
            "SELECT LEFT(CAST(email AS CHAR), {TEXT_CHARS}), CAST(COUNT(*) AS CHAR) FROM dolt_log('{}'{not}) GROUP BY email",
            branch.stored()
        );
        let rows: Vec<mysql::Row> = c.query(query).map_err(sql("cannot read the branch's versions"))?;
        let mut versions = 0;
        for row in &rows {
            let count = text_at(row, 1).and_then(|n| n.parse::<u64>().ok()).ok_or_else(|| self.damaged_log())?;
            if text_at(row, 0).is_some_and(|email| is_version(&email)) {
                versions += count;
            }
        }
        Ok(if others.is_empty() { versions.saturating_sub(NOT_VERSIONS as u64) } else { versions })
    }

    fn conversations_held(&self, c: &mut mysql::Conn) -> Result<u64, Error> {
        if !self.holds_chats(c)? {
            return Ok(0);
        }
        let row: Option<mysql::Row> = c.query_first("SELECT CAST(COUNT(*) AS CHAR) FROM `chat`").map_err(sql("cannot count the conversations"))?;
        row.and_then(|r| text_at(&r, 0)).and_then(|n| n.parse().ok()).ok_or_else(|| self.damaged_log())
    }

    pub fn active_branch(&self) -> Result<String, Error> {
        let mut c = database_connection(&self.sessions, &branch_now(&self.branch))?;
        let name: Option<String> = c.query_first("SELECT active_branch()").map_err(sql("cannot read the current branch"))?;
        name.ok_or_else(|| self.damaged_log())
    }

    pub(crate) fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub(crate) fn model_connection(&self) -> Result<Session, Error> {
        database_connection(&self.sessions, &branch_now(&self.branch))
    }

    pub(crate) fn branch_connection(&self, branch: &SafeBranch) -> Result<Session, Error> {
        database_connection(&self.sessions, branch)
    }

    pub fn current_branch(&self) -> SafeBranch {
        branch_now(&self.branch)
    }

    pub fn versions(&self, after: Option<&str>, limit: usize) -> Result<Versions, Error> {
        self.versions_on(&branch_now(&self.branch), after, limit)
    }

    pub fn versions_on(&self, branch: &SafeBranch, after: Option<&str>, limit: usize) -> Result<Versions, Error> {
        if limit > MOST_IN_A_PAGE {
            return Err(Error::TooLarge { what: "a page of versions", size: limit, max: MOST_IN_A_PAGE, unit: "versions" });
        }
        let mut c = database_connection(&self.sessions, branch)?;
        let base = self.shared_with_main(&mut c, branch)?;
        let query = format!(
            "SELECT commit_hash, LEFT(committer, {TEXT_CHARS}), email, DATE_FORMAT(date, '%Y-%m-%dT%H:%i:%sZ'), LEFT(message, {TEXT_CHARS}) \
             FROM dolt_log LIMIT {}",
            MOST_COMMITS + 1
        );
        let rows = c.query_iter(query).map_err(sql("cannot read the project's versions"))?;
        let mut held = VecDeque::with_capacity(NOT_VERSIONS + 1);
        let mut gathering = Gathering { after, limit, page: Versions::default(), base, shared: false };
        for (seen, row) in rows.enumerate() {
            if seen == MOST_COMMITS {
                return Err(Error::TooLarge { what: "the project's history", size: seen + 1, max: MOST_COMMITS, unit: "commits" });
            }
            let row = row.map_err(sql("cannot read the project's versions"))?;
            held.push_back(self.commit_of(&row)?);
            if held.len() > NOT_VERSIONS
                && let Some(commit) = held.pop_front()
                && gathering.take(commit)
            {
                break;
            }
        }
        match gathering.after {
            Some(commit) => Err(Error::NotAVersion { commit: commit.to_string() }),
            None => Ok(gathering.page),
        }
    }

    fn shared_with_main(&self, c: &mut mysql::Conn, branch: &SafeBranch) -> Result<Option<String>, Error> {
        if branch.same_branch(&SafeBranch::main()) {
            return Ok(None);
        }
        let base: Option<mysql::Row> =
            match c.query_first("SELECT LEFT(CAST(DOLT_MERGE_BASE('main', 'HEAD') AS CHAR), 64) FROM dolt_branches WHERE name = 'main'") {
                Err(e) if no_common_ancestor(&e) => return Ok(None),
                answer => answer.map_err(sql("cannot find what the branch shares with main"))?,
            };
        match base {
            None => Ok(None),
            Some(row) if matches!(row.as_ref(0), Some(mysql::Value::NULL)) => Ok(None),
            Some(row) => text_at(&row, 0).filter(|hash| is_commit(hash)).map(Some).ok_or_else(|| self.damaged_log()),
        }
    }

    fn commit_of(&self, row: &mysql::Row) -> Result<Commit, Error> {
        let text = |i: usize| match row.as_ref(i) {
            Some(mysql::Value::Bytes(b)) => std::str::from_utf8(b).map(str::to_string).map_err(|_| self.damaged_log()),
            _ => Err(self.damaged_log()),
        };
        Ok(Commit { hash: text(0)?, name: text(1)?, email: text(2)?, date: text(3)?, message: text(4)? })
    }

    fn damaged_log(&self) -> Error {
        Error::Damaged { path: self.path.clone(), why: "a commit in its history cannot be read".into() }
    }
}

fn no_common_ancestor(e: &mysql::Error) -> bool {
    matches!(e, mysql::Error::MySqlError(e) if e.code == 1105 && e.message == "no common ancestor")
}

fn is_automatic(message: &str) -> bool {
    const SHAPE: &[u8] = b"dddd-dd-ddTdd:dd:ddZ";
    message
        .strip_prefix("Saved ")
        .is_some_and(|time| time.len() == SHAPE.len() && time.bytes().zip(SHAPE).all(|(b, s)| if *s == b'd' { b.is_ascii_digit() } else { b == *s }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_exact_no_common_ancestor_refusal_shares_nothing() {
        let refusal = |code: u16, message: &str| mysql::Error::MySqlError(mysql::MySqlError { state: "HY000".into(), code, message: message.into() });
        assert!(no_common_ancestor(&refusal(1105, "no common ancestor")));
        for other in [refusal(1105, "branch not found: main"), refusal(1105, "no common ancestor here"), refusal(1146, "no common ancestor")] {
            assert!(!no_common_ancestor(&other), "{other}");
        }
        assert!(!no_common_ancestor(&mysql::Error::IoError(std::io::Error::other("no common ancestor"))));
    }

    #[test]
    fn only_the_exact_saved_and_a_time_is_automatic() {
        assert!(is_automatic(&format!("Saved {}", crate::timestamp(1_761_670_800))));
        for typed in ["Saved the day", "Saved", "Saved 2026-11-08", "Saved 2026-11-08T10:00:00Z now", "saved 2026-11-08T10:00:00Z"] {
            assert!(!is_automatic(typed), "{typed}");
        }
    }
}
