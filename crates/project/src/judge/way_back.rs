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
use crate::model::database_name;
use crate::saving::is_version;

/// The most elements a message names.
pub(super) const NAMED: usize = 3;
/// How many characters of its version a kept branch is named after.
const SHORT: usize = 8;
/// The most versions a message names of those that go.
const GOING: usize = 20;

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
    /// Newest first.
    versions: Vec<String>,
    /// Whether conversations that are committed go.
    conversations: bool,
    /// Whether anything is not committed, a conversation as well.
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
    /// What it is, in two sentences that end with a space; empty when it is nothing.
    fn sentence(&self) -> String {
        let versions = match self.versions.len() {
            0 => None,
            1 => Some("1 version".to_string()),
            n => Some(format!("{n} versions")),
        };
        let conversations = self.conversations.then(|| "conversations".to_string());
        let unsaved = self.unsaved.then(|| "unsaved work".to_string());
        let what: Vec<String> = [versions, conversations, unsaved].into_iter().flatten().collect();
        if what.is_empty() {
            return String::new();
        }
        let one = !self.conversations && self.versions.len() + usize::from(self.unsaved) == 1;
        let (goes, it) = if one { ("goes", "it") } else { ("go", "them") };
        let what = listed(&what.iter().map(String::as_str).collect::<Vec<_>>());
        format!("If you take it back, {what} since then {goes} with it. The manual says how to keep {it}. ")
    }

    /// The versions that go, in a line of its own; empty when none does.
    fn named(&self) -> String {
        if self.versions.is_empty() {
            return String::new();
        }
        let named = self.versions.iter().take(GOING).map(String::as_str).collect::<Vec<_>>().join(", ");
        let older = match self.versions.len().saturating_sub(GOING) {
            0 => String::new(),
            1 => " and 1 older one".to_string(),
            n => format!(" and {n} older ones"),
        };
        format!("What goes with it: {named}{older}.\n")
    }
}

/// The whole message for `branch`, by its stored name, which goes back to the version `back`, the one
/// right before the merge `merge`.
fn message(branch: &str, wrong: &[Wrong], [back, merge]: [&str; 2], kept: &[Kept], on_top: &OnTop) -> String {
    let mut commands: Vec<String> =
        kept.iter().filter(|kept| !kept.there).map(|kept| format!("dolt branch {} {}", kept.branch, kept.version)).collect();
    commands.push(format!("dolt --branch={branch} reset --hard {back}"));
    let (these, how) = if commands.len() > 1 {
        ("these commands", ", in this order. Run them one at a time, and stop when one reports an error.")
    } else {
        ("this command", ":")
    };
    let mut out = format!("{} {}To take it back, run {these} in the project's database folder{how}\n", found(wrong), on_top.sentence());
    for command in commands {
        out.push_str(&command);
        out.push('\n');
    }
    // Writing to a text does not fail.
    let _ = writeln!(out, "That takes the branch back to before the merge {merge}.");
    for Kept { version, branch, .. } in kept.iter().filter(|kept| kept.there) {
        let _ = writeln!(out, "The version {version} is already on the branch {branch}.");
    }
    out.push_str(&on_top.named());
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
                    on_top.versions.push(commit.hash.clone());
                } else {
                    on_top.conversations = true;
                }
            }
        }
        self.c.use_database(&database_name(branch)).map_err(|e| Stop::Unread(e.to_string()))?;
        // Counted, so that an answer without a row is not taken for nothing to lose.
        let changed = self.read("SELECT COUNT(*) FROM dolt_status")?;
        let changed = changed.rows.first().map(|row| text(row, 0)).transpose()?.flatten();
        on_top.unsaved = changed.ok_or_else(|| Stop::Unread("what is not saved cannot be counted".into()))? != "0";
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The versions `v0`, the newest, to `v{n - 1}`.
    fn versions(n: usize) -> Vec<String> {
        (0..n).map(|n| format!("v{n}")).collect()
    }

    #[test]
    fn a_message_names_three_elements_at_most() {
        let clash = |names: &[&str]| found(&[Wrong::Clash(names.iter().map(|name| name.to_string()).collect())]);
        for (names, said) in [
            (&["A"][..], "changed A."),
            (&["A", "B"], "changed A and B."),
            (&["A", "B", "C"], "changed A, B and C."),
            (&["A", "B", "C", "D"], "changed A, B, C and others."),
        ] {
            assert!(clash(names).contains(said), "{}", clash(names));
        }
        // Of several merges each element once.
        let wrong = [&["A", "B"], &["B", "C"]].map(|names| Wrong::Clash(names.iter().map(|name| name.to_string()).collect()));
        assert!(found(&wrong).contains("changed A, B and C."), "{}", found(&wrong));
    }

    #[test]
    fn a_message_says_what_goes_and_names_twenty_versions_at_most() {
        let on_top = |n, conversations, unsaved| OnTop { versions: versions(n), conversations, unsaved };
        for (on_top, said) in [
            (on_top(0, false, false), ""),
            (on_top(1, false, false), "1 version since then goes with it. The manual says how to keep it. "),
            (on_top(0, false, true), "unsaved work since then goes with it. The manual says how to keep it. "),
            (on_top(2, false, false), "2 versions since then go with it. The manual says how to keep them. "),
            (on_top(1, false, true), "1 version and unsaved work since then go with it. The manual says how to keep them. "),
            (on_top(0, true, false), "conversations since then go with it. The manual says how to keep them. "),
            (on_top(2, true, true), "2 versions, conversations and unsaved work since then go with it. The manual says how to keep them. "),
        ] {
            let whole = if said.is_empty() { String::new() } else { format!("If you take it back, {said}") };
            assert_eq!(on_top.sentence(), whole);
        }
        for (n, older) in [(1, ""), (20, ""), (21, " and 1 older one"), (23, " and 3 older ones")] {
            let named = versions(n.min(20)).join(", ");
            assert_eq!(on_top(n, false, false).named(), format!("What goes with it: {named}{older}.\n"));
        }
        assert_eq!(on_top(0, true, true).named(), "");
    }

    /// One command alone needs no order, and what goes is named after the commands.
    #[test]
    fn a_message_with_one_command_says_nothing_of_an_order() {
        let wrong = [Wrong::Clash(vec!["A".into()])];
        let kept = Kept { version: "v9".into(), branch: "kept-v9".into(), there: true };
        let said = message("main", &wrong, ["v8", "v7"], &[kept], &OnTop { versions: versions(2), ..OnTop::default() });
        let wanted = "To take it back, run this command in the project's database folder:\n\
                      dolt --branch=main reset --hard v8\n\
                      That takes the branch back to before the merge v7.\n\
                      The version v9 is already on the branch kept-v9.\n\
                      What goes with it: v0, v1.\n\
                      Then go on with one of these branches";
        assert!(said.contains(wanted), "{said}");
    }
}
