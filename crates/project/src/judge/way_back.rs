//! What the person is told of a branch that comes from a bad merge: what is at stake, and the
//! commands that take the merge back.
//!
//! A version is good when neither it nor one it comes from is a bad merge. The branch goes back to
//! the first good version of its own line, and every other good version right before one that is
//! not gets a branch first. So no good version is lost, also when the other person's branch had
//! only moved forward to the bad merge.

use std::fmt::Write as _;

use super::{Judge, Stop, Suspect, Wrong, text};
use crate::branch_name::SafeBranch;
use crate::chat::is_chat_table;
use crate::model::database_name;
use crate::saving::is_version;

/// The most elements a message names.
pub(super) const NAMED: usize = 3;
/// How many characters of its version a kept branch is named after.
const SHORT: usize = 8;

/// A good version the branch no longer comes from once it is back.
#[derive(Debug, PartialEq, Eq)]
struct Kept {
    version: String,
    branch: String,
    /// Whether that branch is there and has it.
    there: bool,
}

/// What goes when the branch goes back, beside the bad merges.
#[derive(Debug, Default, PartialEq, Eq)]
struct OnTop {
    versions: usize,
    conversations: bool,
    unsaved: bool,
}

/// What is wrong with the merges `wrong`, as the first sentence of a message.
pub(super) fn found(wrong: &[Wrong]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for name in wrong.iter().flat_map(|wrong| if let Wrong::Clash(names) = wrong { &names[..] } else { &[] }) {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    if names.is_empty() {
        let why = wrong.iter().find_map(|wrong| if let Wrong::Shape(why) = wrong { Some(why.as_str()) } else { None });
        return format!(
            "a merge in it cannot be worked out again, as {}. The merge may have lost something.",
            why.unwrap_or("its versions do not fit")
        );
    }
    format!(
        "two branches in it were merged after they had merged each other before, and both had changed {}. The merge may have lost something.",
        listed(&names)
    )
}

/// `names` in a sentence, at most [`NAMED`] of them.
fn listed(names: &[&str]) -> String {
    if names.len() > NAMED {
        return format!("{} and others", names.iter().take(NAMED).copied().collect::<Vec<_>>().join(", "));
    }
    match names {
        [first @ .., before, last] => format!("{}{before} and {last}", first.iter().map(|name| format!("{name}, ")).collect::<String>()),
        _ => names.concat(),
    }
}

impl OnTop {
    /// What it is, in a sentence of its own that ends with a space; empty when it is nothing.
    fn sentence(&self) -> String {
        let versions = match self.versions {
            0 => None,
            1 => Some("1 version".to_string()),
            n => Some(format!("{n} versions")),
        };
        let conversations = self.conversations.then(|| "conversations".to_string());
        let unsaved = self.unsaved.then(|| "unsaved work".to_string());
        let what: Vec<String> = [versions, conversations, unsaved].into_iter().flatten().collect();
        let goes = if matches!(self, OnTop { versions: 1, conversations: false, unsaved: false } | OnTop { versions: 0, conversations: false, .. }) {
            "goes"
        } else {
            "go"
        };
        if what.is_empty() {
            return String::new();
        }
        let what = listed(&what.iter().map(String::as_str).collect::<Vec<_>>());
        format!("If you take it back, {what} since then {goes} with it. The manual says how to keep them. ")
    }
}

/// The whole message for `branch`, by its stored name, which goes back to the version `back`, the one
/// right before the merge `merge`.
fn message(branch: &str, wrong: &[Wrong], [back, merge]: [&str; 2], kept: &[Kept], on_top: &OnTop) -> String {
    let mut commands: Vec<String> =
        kept.iter().filter(|kept| !kept.there).map(|kept| format!("dolt branch {} {}", kept.branch, kept.version)).collect();
    commands.push(format!("dolt --branch={branch} reset --hard {back}"));
    let (these, order) = if commands.len() > 1 { ("these commands", ", in this order") } else { ("this command", "") };
    let mut out = format!("{} {}To take it back, run {these} in the project's database folder{order}:\n", found(wrong), on_top.sentence());
    for command in commands {
        out.push_str(&command);
        out.push('\n');
    }
    // Writing to a text does not fail.
    let _ = writeln!(out, "That takes the branch back to before the merge {merge}.");
    for Kept { version, branch, .. } in kept.iter().filter(|kept| kept.there) {
        let _ = writeln!(out, "The version {version} is already on the branch {branch}.");
    }
    if kept.is_empty() {
        out.push_str("Then go on with this branch.");
    } else {
        out.push_str(
            "Then go on with one of these branches and make there again what only the others have. Do not merge them with each other again.",
        );
    }
    out
}

impl Judge<'_> {
    /// The message for `branch`, which is at `head` and comes from the bad merges of `suspect`. The
    /// session is on it.
    pub(super) fn way_back(&mut self, branch: &SafeBranch, head: &str, suspect: &Suspect) -> Result<String, Stop> {
        let of = |hash: &str| suspect.commits.iter().find(|commit| commit.hash == hash);
        // The oldest version of the branch's own line that is not good is a merge: the bad one, or the
        // one that brought it in.
        let (mut back, mut merge) = (head, head);
        while suspect.not_good.contains(back) {
            merge = back;
            back = of(back).and_then(|commit| commit.parents.first()).ok_or_else(|| Stop::Unread("no version is before the merge".into()))?;
        }
        let mut versions: Vec<&String> = Vec::new();
        let mut on_top = OnTop::default();
        for commit in suspect.commits.iter().filter(|commit| suspect.not_good.contains(&commit.hash)) {
            for parent in commit.parents.iter().filter(|parent| !suspect.not_good.contains(*parent) && *parent != back) {
                if !versions.contains(&parent) {
                    versions.push(parent);
                }
            }
            if !suspect.wrong.iter().any(|(merge, _)| *merge == commit.hash) {
                if is_version(&commit.email) {
                    on_top.versions += 1;
                } else {
                    on_top.conversations = true;
                }
            }
        }
        self.c.use_database(&database_name(branch)).map_err(|e| Stop::Unread(e.to_string()))?;
        for row in &self.read("SELECT table_name FROM dolt_status")?.rows {
            let table = text(row, 0)?.unwrap_or_default();
            *(if is_chat_table(&table) { &mut on_top.conversations } else { &mut on_top.unsaved }) = true;
        }
        let there: Vec<(String, String)> = self.branches()?.into_iter().map(|(name, head)| (name.to_ascii_lowercase(), head)).collect();
        let mut kept: Vec<Kept> = Vec::new();
        for version in versions {
            kept.push(self.kept(version, branch, &there, &kept)?);
        }
        let wrong: Vec<Wrong> = suspect.wrong.iter().map(|(_, wrong)| wrong.clone()).collect();
        Ok(message(branch.stored(), &wrong, [back, merge], &kept, &on_top))
    }

    /// The branch for `version`, of those named `kept-` and the version's first characters: the
    /// first that has it and opens, or the first name that no branch of `there` and none of `taken`
    /// has. A kept branch is as any other and may have moved, also to the bad merge.
    fn kept(&mut self, version: &str, bad: &SafeBranch, there: &[(String, String)], taken: &[Kept]) -> Result<Kept, Stop> {
        let short: String = version.chars().take(SHORT).collect();
        let mut n = 1;
        loop {
            let name = if n == 1 { format!("kept-{short}") } else { format!("kept-{short}-{n}") };
            n += 1;
            if taken.iter().any(|kept| kept.branch == name) {
                continue;
            }
            let Some((_, head)) = there.iter().find(|(other, _)| *other == name) else {
                return Ok(Kept { version: version.to_string(), branch: name, there: false });
            };
            if !bad.stored().eq_ignore_ascii_case(&name) && self.comes_from(std::slice::from_ref(head), version)? && self.opens(&name)? {
                return Ok(Kept { version: version.to_string(), branch: name, there: true });
            }
        }
    }

    /// Whether the branch `name` comes from no bad merge and has none unfinished.
    fn opens(&mut self, name: &str) -> Result<bool, Stop> {
        let Ok(branch) = SafeBranch::found(name) else { return Ok(false) };
        self.c.use_database(&database_name(&branch)).map_err(|e| Stop::Unread(e.to_string()))?;
        let Some(head) = self.head()? else { return Ok(false) };
        match self.suspect(&head) {
            Ok(suspect) => Ok(suspect.is_none()),
            Err(Stop::Cut) => Ok(false),
            Err(stop) => Err(stop),
        }
    }
}
