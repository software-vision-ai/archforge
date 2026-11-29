//! UML findings: what a rule check found in a model, typed by rule and status, about authored
//! sources named by their UUIDs. One source collects them from every contributor, in one stable
//! order, and keeps the last revision's, so the interface and agents read the same findings and a
//! frame never checks the model again.

use std::{collections::BTreeSet, sync::Arc};

use archforge_engine::Revision;
use archforge_mof::{Store, Uuid};

/// What a finding says of its rule: broken, not checkable (the app cannot evaluate it), or worth
/// telling without being either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindingStatus {
    Violation,
    Unresolved,
    Diagnostic,
}

/// One finding: its rule's id, its status, the authored sources it is about (the one it concerns
/// first) and their display paths from the same snapshot (the owning path first).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub status: FindingStatus,
    pub subjects: Box<[Uuid]>,
    pub paths: Box<[Box<str>]>,
}

impl Finding {
    /// Its key: the rule and the sorted, unique UUIDs of its sources. Display paths and the order
    /// the sources were named in take no part, so a rename or a reordering keeps the key.
    pub fn key(&self) -> (&'static str, Vec<Uuid>) {
        let mut sources = self.subjects.to_vec();
        sources.sort_unstable();
        sources.dedup();
        (self.rule, sources)
    }
}

/// A contributor to the source: every finding of its rules in a store.
pub type Contributor = fn(&Store) -> Vec<Finding>;

/// UML's contributors, in the order they are asked. Each rule family adds its own here: the
/// default-diagram bindings (396-K), the imports (400-10a2) and the merges later.
pub const CONTRIBUTORS: &[Contributor] = &[crate::defaults::findings];

/// Every finding of `contributors` in `store`, each key once (an earlier contributor's kept), ordered
/// by the owning path, then by the sources' UUIDs as named, then by the rule.
pub fn collect(store: &Store, contributors: &[Contributor]) -> Vec<Finding> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<Finding> = contributors.iter().flat_map(|c| c(store)).filter(|f| seen.insert(f.key())).collect();
    out.sort_by(|a, b| (a.paths.first(), &a.subjects, a.rule).cmp(&(b.paths.first(), &b.subjects, b.rule)));
    out
}

/// The one UML findings source: its contributors and the findings of the revision last read.
#[derive(Debug, Clone)]
pub struct Source {
    contributors: &'static [Contributor],
    last: Option<(Revision, Arc<[Finding]>)>,
}

impl Default for Source {
    /// The source of UML's own contributors, nothing read yet.
    fn default() -> Self {
        Source::with(CONTRIBUTORS)
    }
}

impl Source {
    /// A source of these contributors, nothing read yet.
    pub fn with(contributors: &'static [Contributor]) -> Source {
        Source { contributors, last: None }
    }

    /// The findings in `store` at `at` (its session's `token()`): those already collected at that
    /// same history and revision, or collected now and kept in their place.
    pub fn at(&mut self, store: &Store, at: Revision) -> Arc<[Finding]> {
        match &self.last {
            Some((revision, findings)) if *revision == at => Arc::clone(findings),
            _ => {
                let findings: Arc<[Finding]> = collect(store, self.contributors).into();
                self.last = Some((at, Arc::clone(&findings)));
                findings
            }
        }
    }
}
