//! The general merge transformations T1–T4 (UML 2.5.1 §12.2.3.3; design, "General merge T1–T4"):
//! how each result of a receiving package's merges is made, and where the references inside the
//! result point.
//!
//! T1: an element without a match, receiving or merged, is copied into the result with what it
//! owns. T2: elements that match outside the metatypes with merge rules of their own, and other
//! than an operation's parameters, are exact copies, an n-ary association among them (C4 compares every two of them), so the result is the receiving element, or, with none,
//! the copies' values, read from the first by UUID. T3: matching elements of a metatype with rules
//! of its own are one result, which those rules combine. Every result is keyed by the contribution
//! graph's structural key, with each element it is made of as a source, and traced by its
//! provenance: nothing is keyed or traced a second time.
//!
//! T4: every reference held by a result's sources, or by what they own, is rewritten by its target:
//! to the key of the result the target is a source of; a merged package to the receiving package,
//! the results' context, which has no key, and the receiving package to itself; and a target
//! outside the receiving package and the packages it merges to the authored target itself. A target
//! held inside a result's element without a result of its own has no rewrite here: it is part of
//! that element. A rule the receiving package owns stays itself (owner, 2026-12-02). Such are an
//! association's own end the association rules do not map, a member of an interface or of any
//! other result that does not merge its members, what an operation holds besides its parameters,
//! and a merge. A class's or data type's attributes, operations, other members and nested
//! classifiers, an operation's parameters and a binary association's own ends, are results of
//! their own ([`classifiers`](super::classifiers), [`operations`](super::operations),
//! [`associations`](super::associations)), so they are rewritten. A typed element's type that refers to no element, matched or owned by a result's
//! element, has no rewrite either: it is `merge.integrity.dangling-type`, reported once the walk is
//! done, in the order of the elements' UUIDs. Any other reference to no element fails the walk, as
//! a store that cannot be read.
//!
//! The answer is the same in whatever order the store holds, adds or walks things: each object is
//! walked once and each target looked up once, by UUID. Each object walked, each reference read and
//! each step up from a target to its holders, or from a dangling type's element for its display
//! path, spends one unit of the evaluation's budget, and reaching its cap fails the evaluation. Nothing in the store is changed: the result is a value
//! built from it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid, Value};

use super::contributions::{Contributions, contributions};
use super::general::combined;
use super::matching::{MatchingError, name, shown};
use super::{Evaluation, Rule};
use crate::effective::LocalKey;
use crate::findings::FindingStatus;
use crate::{namespace, typed_element};

/// How a result is made from its elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    /// T1: the one element, without a match, copied with what it owns.
    Copied(Uuid),
    /// T2: exact copies, whose values the result takes from this one: the receiving element, or
    /// with none the first merged one by UUID.
    Kept(Uuid),
    /// T3: matching elements combined by their metatype's rules.
    Combined,
}

/// Where a reference inside the result points.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// The result its authored target is a source of.
    Result(Arc<LocalKey>),
    /// An authored element: the target itself outside the merge, or the receiving package.
    Authored(Uuid),
}

/// The transformed merges of one receiving package: the contribution graph; how each of its results
/// is made, by the graph's index (none for the receiving package, the results' context); and the
/// rewrite of each reference target met inside the result, by the target's UUID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transformed {
    pub contributions: Contributions,
    pub made: Vec<Option<Made>>,
    pub rewrites: BTreeMap<Uuid, Target>,
}

/// The transformed merges of `receiving`, read at the evaluation's revision. Findings of the
/// matching and of dangling types go into `evaluation`, which every step spends from.
pub fn transform(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<Transformed, MatchingError> {
    let graph = contributions(store, receiving, evaluation)?;
    let mut made = Vec::with_capacity(graph.matched.len());
    for (result, key) in graph.matched.iter().zip(&graph.keys) {
        if key.is_none() {
            made.push(None);
            continue;
        }
        let elements: Vec<Uuid> = result.receiving.iter().chain(&result.merged).copied().collect();
        made.push(match elements.as_slice() {
            [only] => Some(Made::Copied(*only)),
            [first, ..] if !combined(store, &graph.matched, result) => Some(Made::Kept(*first)),
            _ => Some(Made::Combined),
        });
    }
    let mut rewrite = Rewrite { store, scope: Scope::of(&graph), found: BTreeMap::new(), dangling: BTreeMap::new() };
    let (mut seen, mut work) = (BTreeSet::new(), Vec::new());
    for &uuid in rewrite.scope.sources.keys() {
        work.push(store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))?);
    }
    while let Some(at) = work.pop() {
        if seen.insert(at) {
            rewrite.walk(at, &mut work, evaluation)?;
        }
    }
    for (uuid, element) in rewrite.dangling {
        let path = held_path(store, element, evaluation)?.into();
        evaluation.find(Rule::DanglingType, FindingStatus::Violation, Box::new([uuid]), Box::new([path]));
    }
    let rewrites = rewrite.found.into_iter().filter_map(|(uuid, target)| target.map(|target| (uuid, target))).collect();
    Ok(Transformed { contributions: graph, made, rewrites })
}

/// What T4 rewrites to: each result's sources with its key, the receiving package and the packages
/// it merges, and the receiving package.
pub(super) struct Scope {
    sources: BTreeMap<Uuid, Arc<LocalKey>>,
    context: BTreeSet<Uuid>,
    receiving: Option<Uuid>,
}

impl Scope {
    /// The scope of the contribution graph `graph`, read off its results and their keys, at no cost.
    pub(super) fn of(graph: &Contributions) -> Scope {
        let mut sources = BTreeMap::new();
        for (result, key) in graph.matched.iter().zip(&graph.keys) {
            let Some(key) = key else { continue };
            sources.extend(result.receiving.iter().chain(&result.merged).map(|&uuid| (uuid, Arc::clone(key))));
        }
        let root = graph.matched.first();
        let context = root.map(|root| root.receiving.iter().chain(&root.merged).copied().collect()).unwrap_or_default();
        Scope { sources, context, receiving: root.and_then(|root| root.receiving.first().copied()) }
    }

    /// The rewrite of `target`, as the module says: a step up to each of its holders, one unit
    /// each, finds whether it is held inside the merge. None for one held inside a result's element,
    /// but a rule the receiving package owns is itself in the result (owner, 2026-12-02).
    pub(super) fn target(&self, store: &Store, target: Obj, evaluation: &mut Evaluation<'_>) -> Result<Option<Target>, MatchingError> {
        let uuid = store.uuid(target)?;
        if let Some(key) = self.sources.get(&uuid) {
            return Ok(Some(Target::Result(Arc::clone(key))));
        }
        if self.context.contains(&uuid) {
            return Ok(self.receiving.map(Target::Authored));
        }
        let mut at = target;
        while let Some((holder, by)) = store.container(at)? {
            evaluation.spend(1)?;
            let held = store.uuid(holder)?;
            if at == target && by == namespace::OWNED_RULE && Some(held) == self.receiving {
                return Ok(Some(Target::Authored(uuid)));
            }
            if self.sources.contains_key(&held) || self.context.contains(&held) {
                return Ok(None);
            }
            at = holder;
        }
        Ok(Some(Target::Authored(uuid)))
    }
}

/// The rewrite under way: the scope it rewrites to, each target looked up so far with its rewrite,
/// none for one held inside a result's element, and each typed element met whose type dangles, by
/// UUID.
struct Rewrite<'s> {
    store: &'s Store,
    scope: Scope,
    found: BTreeMap<Uuid, Option<Target>>,
    dangling: BTreeMap<Uuid, Obj>,
}

impl Rewrite<'_> {
    /// Walks `at`, one unit: what it owns goes on `work`, and each target it refers to, one unit
    /// each, is looked up. The reference to its owner is where it sits, not a reference it holds,
    /// and a type that refers to no element, a dangling one, is noted, with no rewrite. Any other
    /// reference to no element fails the walk, as one the store cannot read.
    fn walk(&mut self, at: Obj, work: &mut Vec<Obj>, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
        evaluation.spend(1)?;
        let (store, universe) = (self.store, self.store.universe());
        let stored = universe.info(store.class_of(at)?).into_iter().flat_map(|info| &info.stored);
        for (prop, p) in stored.filter_map(|&prop| universe.prop(prop).map(|p| (prop, p))) {
            if p.opposite.and_then(|o| universe.prop(o)).is_some_and(|o| o.is_composite) {
                continue;
            }
            let values = if p.is_many() { store.list(at, prop)? } else { vec![store.get(at, prop)?] };
            for target in values.iter().filter_map(Value::as_ref) {
                if p.is_composite {
                    work.push(target);
                    continue;
                }
                evaluation.spend(1)?;
                if prop == typed_element::TYPE && !store.is_alive(target) {
                    self.dangling.insert(store.uuid(at)?, at);
                } else {
                    self.look_up(target, evaluation)?;
                }
            }
        }
        Ok(())
    }

    /// Finds the rewrite of `target` once, by the scope.
    fn look_up(&mut self, target: Obj, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
        let uuid = self.store.uuid(target)?;
        if !self.found.contains_key(&uuid) {
            let rewrite = self.scope.target(self.store, target, evaluation)?;
            self.found.insert(uuid, rewrite);
        }
        Ok(())
    }
}

/// The display path of `element`: the names of the elements holding it, from the top, and its own,
/// joined by `::`, each without a name by its UUID. Each step up costs one unit.
fn held_path(store: &Store, element: Obj, evaluation: &mut Evaluation<'_>) -> Result<String, MatchingError> {
    let (mut names, mut at) = (vec![shown(store, element, name(store, element)?)?], element);
    while let Some((holder, _)) = store.container(at)? {
        evaluation.spend(1)?;
        names.push(shown(store, holder, name(store, holder)?)?);
        at = holder;
    }
    names.reverse();
    Ok(names.join("::"))
}
