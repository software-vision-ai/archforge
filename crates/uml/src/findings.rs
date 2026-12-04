//! UML findings: what a rule check found in a model, typed by rule and status, about authored
//! sources named by their UUIDs. One source collects them from every contributor, in one stable
//! order, and keeps the last revision's, so the interface and agents read the same findings and a
//! frame never checks the model again. Each finding carries the revision it was read at (AR-400
//! criterion 5): the source gives every contributor the one it collects at, so no contributor names
//! another.

use std::{collections::BTreeSet, sync::Arc};

use archforge_engine::Revision;
use archforge_mof::{Store, Uuid};
use serde_json::{Value as Json, json};

use crate::effective::Inspected;

/// What a finding says of its rule: broken, not checkable (the app cannot evaluate it), or worth
/// telling without being either.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindingStatus {
    Violation,
    Unresolved,
    Diagnostic,
}

impl FindingStatus {
    /// The status as agents read it: `violation`, `unresolved` or `diagnostic`.
    pub fn word(self) -> &'static str {
        match self {
            FindingStatus::Violation => "violation",
            FindingStatus::Unresolved => "unresolved",
            FindingStatus::Diagnostic => "diagnostic",
        }
    }
}

/// One finding: its rule's id, its status, the authored sources it is about (the one it concerns
/// first), their display paths from the same snapshot (the owning path first) and the revision
/// that snapshot is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: &'static str,
    pub status: FindingStatus,
    pub subjects: Box<[Uuid]>,
    pub paths: Box<[Box<str>]>,
    pub inspected: Inspected,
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

    /// Whether `id` is one of its sources.
    pub fn names(&self, id: Uuid) -> bool {
        self.subjects.contains(&id)
    }

    /// The finding as agents read it: `rule`, `status`, `subjects` (the sources' ids), `paths` and
    /// `inspected`, the revision it was read at, `{history, revision}` as the project state gives
    /// them or a saved version's `{commit}`.
    pub fn json(&self) -> Json {
        let inspected = match &self.inspected {
            Inspected::Working { history, revision } => json!({ "history": history, "revision": revision }),
            Inspected::Version { commit } => json!({ "commit": &**commit }),
        };
        let subjects: Vec<String> = self.subjects.iter().map(ToString::to_string).collect();
        json!({ "rule": self.rule, "status": self.status.word(), "subjects": subjects, "paths": &*self.paths, "inspected": inspected })
    }
}

/// The findings of `found` that name `id` among their sources, as agents read them, in their order.
pub fn about(found: &[Finding], id: Uuid) -> Json {
    Json::Array(found.iter().filter(|f| f.names(id)).map(Finding::json).collect())
}

/// A contributor to the source: every finding of its rules in a store read at `at`, which each of
/// them carries.
pub type Contributor = fn(&Store, &Inspected) -> Vec<Finding>;

/// UML's contributors, in the order they are asked. Each rule family adds its own here: the
/// default-diagram bindings (396-K), the imports (400-10a2) and the merges (401-20).
pub const CONTRIBUTORS: &[Contributor] = &[crate::defaults::findings, crate::import_findings::findings, crate::merge_findings::findings];

/// Every finding of `contributors` in `store` read at `at`, each key once (an earlier contributor's
/// kept), ordered by the owning path, then by the sources' UUIDs as named, then by the rule.
pub fn collect(store: &Store, at: &Inspected, contributors: &[Contributor]) -> Vec<Finding> {
    let mut seen = BTreeSet::new();
    let mut out: Vec<Finding> = contributors.iter().flat_map(|c| c(store, at)).filter(|f| seen.insert(f.key())).collect();
    order(&mut out);
    out
}

/// Sorts `found` in the findings' one stable order: by the owning path, then by the sources' UUIDs
/// as named, then by the rule.
pub fn order(found: &mut [Finding]) {
    found.sort_by(|a, b| (a.paths.first(), &a.subjects, a.rule).cmp(&(b.paths.first(), &b.subjects, b.rule)));
}

/// The one UML findings source: its contributors, the findings of the state last read and how many
/// times it collected.
#[derive(Debug, Clone)]
pub struct Source {
    contributors: &'static [Contributor],
    last: Option<((Revision, u64), Arc<[Finding]>)>,
    collected: u64,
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
        Source { contributors, last: None, collected: 0 }
    }

    /// The findings in `store` at `at` (its session's `token()`): those already collected at that
    /// same history and revision while the store has made no change since ([`Store::changes`]), or
    /// collected now and kept in their place. The count tells apart two states a batch runs its
    /// commands on, which share the batch's revision.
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

    /// How many times it collected.
    pub fn collected(&self) -> u64 {
        self.collected
    }
}

thread_local! {
    /// The UML findings source of this thread, which the commands and the interface share.
    static SHARED: std::cell::RefCell<Source> = std::cell::RefCell::new(Source::default());
}

/// The findings in `store` at `at` from this thread's one source ([`Source::at`]), so the agents'
/// listings and the interface's frames at the same state collect once. Asked again while it
/// collects, which no contributor does, they are collected and kept nowhere.
pub fn shared(store: &Store, at: Revision) -> Arc<[Finding]> {
    SHARED.with(|source| match source.try_borrow_mut() {
        Ok(mut source) => source.at(store, at),
        Err(_) => collect(store, &at.into(), CONTRIBUTORS).into(),
    })
}

/// How many times this thread's one source collected ([`shared`]); none while it is borrowed.
pub fn shared_collections() -> u64 {
    SHARED.with(|source| source.try_borrow().map_or(0, |source| source.collected()))
}
