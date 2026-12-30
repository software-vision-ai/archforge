use std::ops::Range;
use std::path::{Path, PathBuf};

use serde_json::Value;
use toml::de::{DeTable, DeValue};

use crate::util;

const WANTED: &str = "the table `[lints]` with `workspace = true`";

#[derive(Debug, PartialEq)]
pub enum Gap {
    Missing,
    Other { line: usize },
    Unreadable { line: Option<usize>, reason: String },
}

pub fn check(text: &str) -> Result<(), Gap> {
    let line = |span: Range<usize>| line_at(text, span.start);
    let document = DeTable::parse(text).map_err(|e| Gap::Unreadable { line: e.span().map(line), reason: e.message().to_string() })?;
    let Some((key, lints)) = document.get_ref().iter().find(|(k, _)| k.get_ref() == "lints") else {
        return Err(Gap::Missing);
    };
    let DeValue::Table(table) = lints.get_ref() else {
        return Err(Gap::Other { line: line(key.span()) });
    };
    let mut inherits = false;
    for (k, v) in table.iter() {
        if k.get_ref() == "workspace" && matches!(v.get_ref(), DeValue::Boolean(true)) {
            inherits = true;
        } else {
            return Err(Gap::Other { line: line(k.span()) });
        }
    }
    if inherits { Ok(()) } else { Err(Gap::Other { line: line(key.span()) }) }
}

fn line_at(text: &str, offset: usize) -> usize {
    text.bytes().take(offset).filter(|b| *b == b'\n').count() + 1
}

fn refusal(path: &Path, gap: &Gap) -> String {
    let why = "the workspace lints hold the never-crash deny list, and without them clippy passes `unwrap()` in a crate's production code";
    match gap {
        Gap::Missing => format!("{}: takes none of the workspace's lints; add {WANTED}: {why}", path.display()),
        Gap::Other { line } => {
            format!("{}:{line}: sets lints other than by {WANTED} alone; write that table, with nothing else under `lints`: {why}", path.display())
        }
        Gap::Unreadable { line, reason } => {
            let at = line.map(|l| format!(":{l}")).unwrap_or_default();
            format!("{}{at}: cannot be read as TOML, so whether it takes the workspace's lints is unknown: {reason}", path.display())
        }
    }
}

fn manifests() -> Result<Vec<PathBuf>, String> {
    let out =
        util::cargo().args(["metadata", "--format-version", "1", "--no-deps", "--locked"]).output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let meta: Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let packages = meta["packages"].as_array().ok_or("cargo metadata: no package list")?;
    packages
        .iter()
        .map(|p| {
            p["manifest_path"].as_str().map(PathBuf::from).ok_or_else(|| format!("cargo metadata: a package without a manifest path: {}", p["name"]))
        })
        .collect()
}

pub fn run() -> Result<(), String> {
    let root = util::root();
    let manifests = manifests()?;
    let mut refused = Vec::new();
    for manifest in &manifests {
        let shown = manifest.strip_prefix(&root).unwrap_or(manifest);
        let text = std::fs::read_to_string(manifest).map_err(|e| format!("{}: {e}", shown.display()))?;
        if let Err(gap) = check(&text) {
            refused.push(refusal(shown, &gap));
        }
    }
    if refused.is_empty() {
        println!("lints: {} members take the workspace's lints", manifests.len());
        Ok(())
    } else {
        for line in &refused {
            eprintln!("lints: {line}");
        }
        Err(format!("{} member(s) without the workspace's lints", refused.len()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(rest: &str) -> String {
        format!("[package]\nname = \"m\"\nedition.workspace = true\n\n[dependencies]\nlog.workspace = true\n{rest}")
    }

    #[test]
    fn a_member_with_the_table_takes_the_workspaces_lints() {
        assert_eq!(check(&manifest("\n[lints]\nworkspace = true\n")), Ok(()));
        assert_eq!(check(&manifest("[lints] # the workspace's\n  workspace=true   # all of them\n\n[features]\n")), Ok(()));
    }

    #[test]
    fn a_member_without_the_table_is_refused() {
        assert_eq!(check(&manifest("")), Err(Gap::Missing));
        assert_eq!(check(&manifest("[package.metadata]\nlints.workspace = true\n")), Err(Gap::Missing));
    }

    #[test]
    fn a_member_with_lints_of_its_own_is_refused_at_their_line() {
        assert_eq!(check(&manifest("[lints]\nworkspace = false\n")), Err(Gap::Other { line: 8 }));
        assert_eq!(check(&manifest("[lints]\n")), Err(Gap::Other { line: 7 }));
        assert_eq!(check(&manifest("[lints]\nworkspace = true\nclippy = { unwrap_used = \"allow\" }\n")), Err(Gap::Other { line: 9 }));
        assert_eq!(check(&manifest("[lints]\nworkspace = true\n[lints.clippy]\nunwrap_used = \"allow\"\n")), Err(Gap::Other { line: 9 }));
        assert_eq!(check(&manifest("[lints.rust]\nunsafe_code = \"allow\"\n")), Err(Gap::Other { line: 7 }));
        assert_eq!(check(&manifest("[lints]\nworkspaces = true\n")), Err(Gap::Other { line: 8 }));
    }

    #[test]
    fn an_array_element_is_no_table_header() {
        let groups = "[package.metadata]\ngroups = [\n  [\"lints\"],\n  [ 'lints.clippy' ]\n]\n";
        assert_eq!(check(&manifest(&format!("[lints]\nworkspace = true\n{groups}"))), Ok(()));
        assert_eq!(check(&manifest(&format!("{groups}[lints]\nworkspace = true\n"))), Ok(()));
        assert_eq!(
            check(&manifest(&format!("[lints]\nworkspace = true\n{groups}[lints.clippy]\nunwrap_used = \"allow\"\n"))),
            Err(Gap::Other { line: 14 })
        );
    }

    #[test]
    fn another_spelling_of_the_table_is_the_same_table() {
        assert_eq!(check("lints.workspace = true\n[package]\nname = \"m\"\n"), Ok(()));
        assert_eq!(check("\"lints\" = { workspace = true }\n[package]\n"), Ok(()));
        assert_eq!(check(&manifest("[ \"lints\" ]\n'workspace' = true\n")), Ok(()));
        assert_eq!(check("[package]\nname = \"m\"\n\n[lints]\nworkspace = \"true\"\n"), Err(Gap::Other { line: 5 }));
        assert_eq!(check("lints = { workspace = false }\n"), Err(Gap::Other { line: 1 }));
        assert_eq!(check("[package]\nlints = true\n"), Err(Gap::Missing), "a key of another table");
        assert_eq!(check("lints = true\n"), Err(Gap::Other { line: 1 }));
    }

    #[test]
    fn a_manifest_that_does_not_parse_is_refused_with_the_reason() {
        let Err(Gap::Unreadable { line, reason }) = check("[package]\nname = \"m\"\n[lints\nworkspace = true\n") else {
            panic!("an unclosed header parses");
        };
        assert_eq!(line, Some(3));
        assert!(!reason.is_empty());
        let shown = refusal(Path::new("crates/new/Cargo.toml"), &Gap::Unreadable { line: Some(3), reason: "the reason".into() });
        assert_eq!(shown, "crates/new/Cargo.toml:3: cannot be read as TOML, so whether it takes the workspace's lints is unknown: the reason");
        let shown = refusal(Path::new("crates/new/Cargo.toml"), &Gap::Unreadable { line: None, reason: "the reason".into() });
        assert!(shown.starts_with("crates/new/Cargo.toml: cannot be read"), "{shown}");
    }

    #[test]
    fn a_table_in_a_comment_or_a_string_does_not_count() {
        assert_eq!(check(&manifest("# [lints]\n# workspace = true\n")), Err(Gap::Missing));
        assert_eq!(check(&manifest("[lints]\n# clippy = { unwrap_used = \"allow\" }\nworkspace = true # [lints.clippy]\n")), Ok(()));
        let basic = "[package]\ndescription = \"\"\"\n[lints]\nworkspace = true\n\"\"\"\n";
        assert_eq!(check(basic), Err(Gap::Missing));
        let literal = "[package]\ndescription = '''\n[lints]\nworkspace = true\n'''\n";
        assert_eq!(check(literal), Err(Gap::Missing));
        let inner = "[package]\ndescription = \"\"\"a \\\"\"\" \"\" b\n[lints]\nworkspace = true\n\"\"\"\"\"\n";
        assert_eq!(check(inner), Err(Gap::Missing));
        let continued = "[package]\ndescription = \"\"\"a \\\n[lints]\nworkspace = true\n\"\"\"\n";
        assert_eq!(check(continued), Err(Gap::Missing));
        assert_eq!(check(&format!("{continued}[lints]\nworkspace = false\n")), Err(Gap::Other { line: 7 }));
        let after = "[package]\ndescription = '''x\n''' # [lints]\nname = \"a # b\"\n[lints]\nworkspace = true\n";
        assert_eq!(check(after), Ok(()));
        assert_eq!(check("[package]\nname = \"\"\n[lints]\nworkspace = true\n"), Ok(()));
    }

    #[test]
    fn the_refusal_names_the_manifest_what_to_write_and_why() {
        let missing = refusal(Path::new("crates/new/Cargo.toml"), &Gap::Missing);
        assert!(
            missing.starts_with("crates/new/Cargo.toml: takes none of the workspace's lints; add the table `[lints]` with `workspace = true`"),
            "{missing}"
        );
        assert!(missing.contains("never-crash deny list"), "{missing}");
        let other = refusal(Path::new("crates/new/Cargo.toml"), &Gap::Other { line: 4 });
        assert!(other.starts_with("crates/new/Cargo.toml:4: sets lints other than by the table `[lints]` with `workspace = true` alone"), "{other}");
    }
}
