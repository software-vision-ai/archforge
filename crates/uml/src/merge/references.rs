//! The general merge rule C7 (UML 2.5.1 §12.2.3.3; design, "General merge C7–C8" and the merge
//! diamond): a receiving element has no explicit reference to a merged element.
//!
//! A receiving element is an element the receiving package holds, at any depth, outside a merged
//! package it holds (C3's to refuse); a merged element one that a package the receiving package
//! reaches through merges holds, at any depth, the diamond's farther packages too
//! ([`contributions`](super::contributions)). The packages themselves are neither, so a merge's or
//! a package import's reference to a merged package is no C7 case, even when another merged
//! package holds it. The nearest of a target and its holders that is the receiving package or a
//! merged one decides, so a receiving package held by a package it merges (C2's to refuse) keeps
//! its own.
//!
//! Only authored references count: the stored references a receiving element holds (the one to its
//! owner leads to a receiving element), never a derived one such as a classifier's generals, nor
//! the result's references T4 generates, which point at results made of merged elements by design.
//! A receiving ElementImport's imported element is exempt (owner, 2026-12-01): when its package is
//! merged too, the package rules' T2 merge it. A reference to no element is the integrity checks'
//! to report, not C7's.
//!
//! Each violation names the receiving element and the merged element, each by UUID and display
//! path, one finding a pair, in the order of their UUIDs, whatever order the store holds things in.
//! Each element walked, each reference read and each step up from a target to its holders spends
//! one unit of the evaluation's budget, and reaching its cap fails the evaluation.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{Obj, Store, Uuid, Value};

use super::general::path;
use super::matching::MatchingError;
use super::transformations::Transformed;
use super::{Evaluation, Rule};
use crate::element_import;
use crate::findings::FindingStatus;

/// Finds `merge.general.C7` in the receiving package of `transformed`, read from the store's
/// authored references as the module says. Findings go into `evaluation` before C5, which reads
/// them.
pub fn references(store: &Store, transformed: &Transformed, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let Some(root) = transformed.contributions.matched.first() else { return Ok(()) };
    let Some(&receiving) = root.receiving.first() else { return Ok(()) };
    let mut sides = Sides { store, receiving, merged: root.merged.iter().copied().collect(), found: BTreeMap::new() };
    let universe = store.universe();
    let mut found = BTreeSet::new();
    // Ownership has no cycles: the store refuses an element that contains itself.
    let mut work = vec![store.by_uuid(receiving).ok_or(MatchingError::Unknown(receiving))?];
    while let Some(at) = work.pop() {
        evaluation.spend(1)?;
        let own = store.uuid(at)?;
        let stored = universe.info(store.class_of(at)?).into_iter().flat_map(|info| &info.stored);
        for (prop, p) in stored.filter_map(|&prop| universe.prop(prop).map(|p| (prop, p))) {
            if prop == element_import::IMPORTED_ELEMENT {
                continue;
            }
            let values = if p.is_many() { store.list(at, prop)? } else { vec![store.get(at, prop)?] };
            for target in values.iter().filter_map(Value::as_ref).filter(|&t| store.is_alive(t)) {
                if p.is_composite {
                    // A merged package the receiving package holds holds merged elements.
                    if !sides.merged.contains(&store.uuid(target)?) {
                        work.push(target);
                    }
                    continue;
                }
                evaluation.spend(1)?;
                if own != receiving && sides.merged_element(target, evaluation)? {
                    found.insert((own, store.uuid(target)?, at, target));
                }
            }
        }
    }
    for (a, b, at, target) in found {
        evaluation.find(Rule::GeneralC7, FindingStatus::Violation, Box::new([a, b]), Box::new([path(store, at).into(), path(store, target).into()]));
    }
    Ok(())
}

/// The two sides of one receiving package's merges: the receiving package, the packages it reaches
/// through merges, and each target looked up so far, with whether it is a merged element.
struct Sides<'s> {
    store: &'s Store,
    receiving: Uuid,
    merged: BTreeSet<Uuid>,
    found: BTreeMap<Obj, bool>,
}

impl Sides<'_> {
    /// Whether `target` is a merged element: the nearest of it and its holders that is the receiving
    /// package or a merged one is a merged one holding it, not `target` itself, a merged package
    /// that another merged package holds included. Found once, a step up to each holder at one unit.
    fn merged_element(&mut self, target: Obj, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
        if let Some(&merged) = self.found.get(&target) {
            return Ok(merged);
        }
        let mut at = target;
        let merged = loop {
            let uuid = self.store.uuid(at)?;
            if uuid == self.receiving || self.merged.contains(&uuid) {
                break at != target && self.merged.contains(&uuid);
            }
            let Some((holder, _)) = self.store.container(at)? else { break false };
            evaluation.spend(1)?;
            at = holder;
        };
        self.found.insert(target, merged);
        Ok(merged)
    }
}
