use std::{collections::BTreeSet, fmt, sync::Arc};

use archforge_engine::Revision;
use archforge_mof::{Store, Uuid};
use serde_json::{Value as Json, json};

use crate::effective::{Inspected, Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindingStatus {
    Violation,
    Unresolved,
    Diagnostic,
}

impl FindingStatus {
    pub fn word(self) -> &'static str {
        match self {
            FindingStatus::Violation => "violation",
            FindingStatus::Unresolved => "unresolved",
            FindingStatus::Diagnostic => "diagnostic",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Site {
    Element(Path),
    Between([Path; 2]),
}

const BETWEEN: &str = " → ";

impl Site {
    pub fn paths(&self) -> &[Path] {
        match self {
            Site::Element(path) => std::slice::from_ref(path),
            Site::Between(ends) => ends,
        }
    }

    pub fn joined<'a>(&'a self, sep: &'a str) -> impl Iterator<Item = &'a str> {
        let paths = self.paths().iter().enumerate();
        paths.flat_map(move |(at, path)| std::iter::once(if at == 0 { "" } else { BETWEEN }).chain(path.joined(sep)))
    }

    pub fn names(&self) -> usize {
        self.paths().iter().map(|p| p.parts().len()).fold(0, usize::saturating_add)
    }

    pub fn bytes(&self) -> usize {
        self.paths().iter().map(Path::bytes).fold(0, usize::saturating_add)
    }
}

impl From<Path> for Site {
    fn from(path: Path) -> Site {
        Site::Element(path)
    }
}

impl Ord for Site {
    fn cmp(&self, other: &Site) -> std::cmp::Ordering {
        self.joined("::").flat_map(str::bytes).cmp(other.joined("::").flat_map(str::bytes)).then_with(|| self.paths().cmp(other.paths()))
    }
}

impl PartialOrd for Site {
    fn partial_cmp(&self, other: &Site) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.joined("::").try_for_each(|piece| f.write_str(piece))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub status: FindingStatus,
    pub subjects: Box<[Uuid]>,
    pub paths: Box<[Site]>,
    pub inspected: Inspected,
}

impl Finding {
    pub fn key(&self) -> (&'static str, Vec<Uuid>) {
        let mut sources = self.subjects.to_vec();
        sources.sort_unstable();
        sources.dedup();
        (self.rule, sources)
    }

    pub fn names(&self, id: Uuid) -> bool {
        self.subjects.contains(&id)
    }

    pub fn json(&self) -> Json {
        let inspected = match &self.inspected {
            Inspected::Working { history, revision } => json!({ "history": history, "revision": revision }),
            Inspected::Version { commit } => json!({ "commit": &**commit }),
        };
        let subjects: Vec<String> = self.subjects.iter().map(ToString::to_string).collect();
        let paths: Vec<String> = self.paths.iter().map(ToString::to_string).collect();
        let names: Vec<Vec<&[Box<str>]>> = self.paths.iter().map(|p| p.paths().iter().map(Path::parts).collect()).collect();
        let status = self.status.word();
        json!({ "rule": self.rule, "status": status, "subjects": subjects, "paths": paths, "path_names": names, "inspected": inspected })
    }
}

pub fn about(found: &[Finding], id: Uuid) -> Json {
    Json::Array(found.iter().filter(|f| f.names(id)).map(Finding::json).collect())
}

pub type Contributor = fn(&Store, &Inspected) -> Vec<Finding>;

pub const CONTRIBUTORS: &[Contributor] =
    &[crate::defaults::findings, crate::import_findings::findings, crate::merge_findings::findings, crate::object_findings::findings];

pub fn collect(store: &Store, at: &Inspected, contributors: &[Contributor]) -> Vec<Finding> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<Finding> = contributors.iter().flat_map(|c| c(store, at)).filter(|f| seen.insert(f.key())).collect();
    order(&mut out);
    out
}

pub fn order(found: &mut [Finding]) {
    found.sort_by(|a, b| (a.paths.first(), &a.subjects, a.rule).cmp(&(b.paths.first(), &b.subjects, b.rule)));
}

#[derive(Debug, Clone)]
pub struct Source {
    contributors: &'static [Contributor],
    last: Option<((Revision, u64), Arc<[Finding]>)>,
    collected: u64,
}

impl Default for Source {
    fn default() -> Self {
        Source::with(CONTRIBUTORS)
    }
}

impl Source {
    pub fn with(contributors: &'static [Contributor]) -> Source {
        Source { contributors, last: None, collected: 0 }
    }

    pub fn at(&mut self, store: &Store, at: Revision) -> Arc<[Finding]> {
        let key = (at, store.changes());
        match &self.last {
            Some((kept, findings)) if *kept == key => Arc::clone(findings),
            _ => {
                let findings: Arc<[Finding]> = collect(store, &at.into(), self.contributors).into();
                self.last = Some((key, Arc::clone(&findings)));
                self.collected = self.collected.saturating_add(1);
                findings
            }
        }
    }

    pub fn collected(&self) -> u64 {
        self.collected
    }
}

thread_local! {
    static SHARED: std::cell::RefCell<Source> = std::cell::RefCell::new(Source::default());
}

pub fn shared(store: &Store, at: Revision) -> Arc<[Finding]> {
    SHARED.with(|source| match source.try_borrow_mut() {
        Ok(mut source) => source.at(store, at),
        Err(_) => collect(store, &at.into(), CONTRIBUTORS).into(),
    })
}

pub fn shared_collections() -> u64 {
    SHARED.with(|source| source.try_borrow().map_or(0, |source| source.collected()))
}
