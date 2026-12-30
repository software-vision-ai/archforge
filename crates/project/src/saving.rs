use crate::Error;
use crate::chat::{CHAT_AUTHOR, is_commit};

const PERSON_EMAIL: &str = "archforge@localhost";
const AGENT_EMAIL: &str = "agent@localhost";
const NO_NAME: &str = "Archforge";
const NO_LABEL: &str = "Agent";
const NAME_CHARS: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Author {
    name: String,
    email: &'static str,
}

impl Author {
    pub fn person(name: &str) -> Author {
        Author { name: usable(name).unwrap_or_else(|| NO_NAME.to_string()), email: PERSON_EMAIL }
    }

    pub fn agent(label: Option<&str>) -> Author {
        Author { name: label.and_then(usable).unwrap_or_else(|| NO_LABEL.to_string()), email: AGENT_EMAIL }
    }

    pub(crate) fn commit_as<T>(&self, mut commit: impl FnMut(&str) -> Result<T, mysql::Error>) -> Result<T, mysql::Error> {
        match commit(&format!("{} <{}>", self.name, self.email)) {
            Err(mysql::Error::MySqlError(e)) if e.message.to_lowercase().contains("author") => {
                let plain = if self.email == AGENT_EMAIL { NO_LABEL } else { NO_NAME };
                commit(&format!("{plain} <{}>", self.email))
            }
            other => other,
        }
    }
}

fn usable(raw: &str) -> Option<String> {
    let kept: String = raw.chars().filter(|c| !"<>()".contains(*c)).map(|c| if c.is_control() { ' ' } else { c }).take(NAME_CHARS).collect();
    let name = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    (!name.is_empty()).then_some(name)
}

pub fn is_version(email: &str) -> bool {
    !CHAT_AUTHOR.ends_with(&format!("<{email}>"))
}

pub(crate) fn is_agent(email: &str) -> bool {
    email == AGENT_EMAIL
}

pub fn shown_author<'a>(name: &'a str, email: &str) -> Option<&'a str> {
    (name != NO_NAME || email != PERSON_EMAIL).then_some(name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Version { hash: String },
    NothingNew,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AfterFailure {
    NoVersion,
    Version(String),
    CannotTell,
}

#[derive(Debug)]
pub struct SaveFailure {
    pub error: Error,
    pub version: AfterFailure,
}

pub(crate) struct After {
    pub(crate) head: String,
    pub(crate) own: bool,
    pub(crate) unsaved: bool,
}

pub(crate) fn after_failed_commit(before: &str, found: Option<After>, reply_lost: bool) -> AfterFailure {
    match found {
        Some(After { head, own: true, unsaved: false }) if head != before => AfterFailure::Version(head),
        Some(After { head, unsaved, .. }) if !reply_lost && (unsaved || head == before) => AfterFailure::NoVersion,
        _ => AfterFailure::CannotTell,
    }
}

pub(crate) fn version_answered(answer: Option<mysql::Row>) -> Result<String, mysql::Error> {
    let hash = answer.and_then(|row| row.get_opt::<String, usize>(0)).and_then(Result::ok).filter(|hash| is_commit(hash));
    hash.ok_or_else(|| mysql::Error::IoError(std::io::Error::other("the answer names no version")))
}

pub(crate) fn reply_lost(e: &mysql::Error) -> bool {
    !matches!(e, mysql::Error::MySqlError(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_cleaned_and_one_that_cannot_be_used_falls_back() {
        let line = |a: Author| format!("{} <{}>", a.name, a.email);
        assert_eq!(line(Author::person("Ada (Countess) <x>\nLovelace")), "Ada Countess x Lovelace <archforge@localhost>");
        assert_eq!(line(Author::person("李雷")), "李雷 <archforge@localhost>");
        assert_eq!(line(Author::person(" () ")), crate::AUTHOR, "the same author as before names were recorded");
        assert_eq!(line(Author::agent(Some("Chat 3"))), "Chat 3 <agent@localhost>");
        assert_eq!(line(Author::agent(Some("<>"))), line(Author::agent(None)));
        assert_eq!(Author::person(&"x".repeat(150)).name.chars().count(), NAME_CHARS);
    }

    #[test]
    fn a_refused_name_never_stops_a_save() {
        let refusal = |message: &str| mysql::Error::MySqlError(mysql::MySqlError { state: "HY000".into(), code: 1105, message: message.into() });
        let mut lines = Vec::new();
        let run = Author::agent(Some("Chat 3")).commit_as(|line| {
            lines.push(line.to_string());
            if lines.len() > 1 { Ok(()) } else { Err(refusal("Author not formatted correctly")) }
        });
        assert!(run.is_ok());
        assert_eq!(lines, ["Chat 3 <agent@localhost>", "Agent <agent@localhost>"]);
        let mut tries = 0;
        assert!(
            Author::person("Ada")
                .commit_as(|_| {
                    tries += 1;
                    Err::<(), _>(refusal("nothing to commit"))
                })
                .is_err()
        );
        assert_eq!(tries, 1, "another refusal is not the name's fault");
    }

    #[test]
    fn a_commit_is_read_by_its_email_and_older_versions_show_nobody() {
        assert!(!is_version("chat@localhost"));
        assert!(is_version("archforge@localhost"), "even when the person is named Archforge chat");
        assert_eq!(shown_author("Archforge", "archforge@localhost"), None);
        assert_eq!(shown_author("Archforge", "agent@localhost"), Some("Archforge"), "an agent labelled so is still shown");
        assert_eq!(shown_author("Ada", "archforge@localhost"), Some("Ada"));
    }

    #[test]
    fn a_failed_commit_is_judged_by_the_head_and_the_work_and_by_whether_the_server_answered() {
        let after = |head: &str, own, unsaved, lost| after_failed_commit("a", Some(After { head: head.into(), own, unsaved }), lost);
        for lost in [false, true] {
            assert_eq!(after("b", true, false, lost), AfterFailure::Version("b".into()), "a moved head with all of the work is proof");
            assert_eq!(after("b", false, false, lost), AfterFailure::CannotTell, "it holds something else too");
            assert_eq!(after_failed_commit("a", None, lost), AfterFailure::CannotTell);
            let refused = if lost { AfterFailure::CannotTell } else { AfterFailure::NoVersion };
            for (head, own, unsaved) in [("a", true, true), ("a", true, false), ("a", false, true), ("b", true, true), ("b", false, true)] {
                assert_eq!(after(head, own, unsaved, lost), refused, "{head} {own} {unsaved} {lost}");
            }
        }
        assert!(!reply_lost(&mysql::Error::MySqlError(mysql::MySqlError { state: "HY000".into(), code: 1105, message: "no".into() })));
        assert!(reply_lost(&mysql::Error::IoError(std::io::Error::from(std::io::ErrorKind::TimedOut))));
    }

    #[cfg(unix)]
    #[test]
    fn an_answer_that_names_no_version_counts_as_lost() {
        use archforge_dolt::{Dolt, Home, ServerOptions};
        use mysql::prelude::Queryable;
        let base = std::env::temp_dir().join(format!("af-answer-{}", std::process::id()));
        std::fs::create_dir_all(base.join("run")).unwrap();
        let dolt = Dolt::find(&Home::prepare(&base.join("home")).unwrap()).unwrap();
        let opts = ServerOptions { run_root: Some(base.join("run")), ..ServerOptions::new(base.join("records")) };
        let project = crate::Project::create(&dolt, &opts, &base.join("Projects"), "Answers", "test", "2026-01-01T00:00:00.000Z").unwrap();
        let mut c = project.model_connection().unwrap();
        let mut answered = |answer: &str| version_answered(c.exec_first(answer, ()).unwrap());
        assert!(answered("CALL DOLT_COMMIT('--allow-empty', '-m', 'one')").is_ok());
        for odd in ["SELECT 1", "SELECT NULL", "SELECT ''", "SELECT 'done'", "SELECT 1.5, HASHOF('HEAD')", "SELECT HASHOF('HEAD') LIMIT 0"] {
            assert!(answered(odd).is_err_and(|e| reply_lost(&e)), "{odd}");
        }
        drop(c);
        project.close().unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }
}
