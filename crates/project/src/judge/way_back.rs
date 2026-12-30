use std::fmt::Write as _;

use super::{Judge, Stop, Suspect, Wrong, text};
use crate::branch_name::SafeBranch;
use crate::model::database_name;
use crate::saving::is_version;

pub(super) const NAMED: usize = 3;
const SHORT: usize = 8;
const GOING: usize = 20;

#[derive(Debug, PartialEq, Eq)]
struct Kept {
    version: String,
    branch: String,
    there: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct OnTop {
    versions: Vec<String>,
    conversations: bool,
    unsaved: bool,
}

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
    pub(super) fn way_back(&mut self, branch: &SafeBranch, head: &str, suspect: &Suspect) -> Result<String, Stop> {
        let of = |hash: &str| suspect.commits.iter().find(|commit| commit.hash == hash);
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
