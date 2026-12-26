//! What a run that is to be cut off ([`super::cut_off`]) notes of its project: what that may hold before anything
//! can come of it, and what is written for certain.
#![cfg_attr(not(unix), allow(dead_code, reason = "only the runs that are cut off make notes, and those need Unix"))]

use std::collections::BTreeMap;
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use archforge_mof::rows::Rows;
use serde_json::{Value as Json, json};

use super::Held;

/// What the branches hold, by their names.
pub(super) type Branches = BTreeMap<String, Held>;

/// `rows` in words, a line for each row, for a person to compare and to tell two models apart.
pub(super) fn words(rows: &Rows) -> String {
    let (tables, lists) = archforge_notations::NOTATIONS.storage();
    let mut out = String::new();
    for (table, rows) in tables.iter().zip(&rows.tables) {
        out.extend(rows.iter().map(|row| format!("{} {row:?}\n", table.name)));
    }
    for (n, list) in lists.iter().enumerate() {
        out.extend(rows.junctions[n].iter().map(|entry| format!("{} {entry:?}\n", list.name)));
        out.extend(rows.order.ranks.get(n).into_iter().flatten().map(|rank| format!("{} {rank:?}\n", list.name)));
        out.extend(rows.order.marks.get(n).into_iter().flatten().map(|mark| format!("{} {mark:?}\n", list.name)));
    }
    out + &format!("the tree {:?}\n", rows.order.tree)
}

/// The notes of a run that is cut off.
pub(super) struct Notes(Mutex<Page>);

/// The file with the notes, and the texts they mean beside it. Whoever has it keeps the cut waiting, and the cut
/// keeps it.
pub(super) struct Page {
    file: File,
    texts: PathBuf,
    /// Whether the window has handed the last work noted over to the project and does nothing else.
    pub(super) handed_over: bool,
}

impl Notes {
    pub(super) fn new(base: &Path) -> Notes {
        let texts = base.join("texts");
        std::fs::create_dir(&texts).unwrap();
        Notes(Mutex::new(Page { file: File::create(base.join("notes")).unwrap(), texts, handed_over: false }))
    }

    pub(super) fn page(&self) -> MutexGuard<'_, Page> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Page {
    pub(super) fn line(&mut self, line: &Json) {
        self.file.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    fn text(&self, rows: &Rows) -> String {
        let words = words(rows);
        let name = named(&words);
        let file = self.texts.join(&name);
        if !file.exists() {
            std::fs::write(file, words).unwrap();
        }
        name
    }

    /// From now on the project may hold `held`, or still what it held before; `branch` is the one shown.
    pub(super) fn may_be(&mut self, branch: &str, held: &Branches) {
        let held: Json = held
            .iter()
            .map(|(name, held)| {
                let versions: Vec<String> = held.versions.iter().map(|v| self.text(v)).collect();
                (name.clone(), json!([versions, self.text(&held.work)]))
            })
            .collect::<serde_json::Map<_, _>>()
            .into();
        self.line(&json!({ "may be": held, "on": branch }));
        self.handed_over = false;
    }

    pub(super) fn handed_over(&mut self) {
        self.handed_over = true;
    }

    /// What was noted last is written: nothing from before it may come back.
    pub(super) fn stands(&mut self) {
        self.line(&json!("stands"));
    }
}

/// The name of a text.
pub(super) fn named(words: &str) -> String {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
