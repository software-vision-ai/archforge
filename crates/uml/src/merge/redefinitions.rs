//! The general merge rule C8 (UML 2.5.1 §12.2.3.3; design, "General merge C7–C8"): the
//! redefinitions of matching redefinable elements do not conflict.
//!
//! A conflict (owner, 2026-12-01) is a result's combined redefinitions, every redefinition of its
//! elements where T12 points it, breaking one of UML's own constraints on a redefinable element
//! (§9.9.18.8), each redefining and redefined element taken as its result, or as itself when it is
//! no result's source. Different redefinitions that keep them all are no conflict.
//! - `non_leaf_redefinition`: nothing redefined is a leaf, a result being one only when all its
//!   elements are (T13).
//! - `redefinition_context_valid`: some redefinition context of the redefining element has every
//!   redefinition context of the redefined one among its parents. For the kinds merged today, an
//!   attribute and a nested classifier, the context is the classifier holding the element, and the
//!   parents are the classifiers above it through generalizations, followed up to their results.
//! - `redefinition_consistent`: the redefined element `isConsistentWith` the redefining one, by
//!   the redefined element's metatype. For a property: the redefining type conforms to the redefined
//!   one, the redefining lower bound is not below the redefined one, the upper bounds' clause holds
//!   and a composite redefined property is redefined by a composite one. A result's bounds are T9's
//!   and T10's, its type the one result of its elements' types and its aggregation theirs.
//!
//! Where no published formula settles a case the check is unresolved, never passed or refused: a
//! type that is absent (OCL's conformsTo of no type), not one result, or a composite that differs
//! between a result's elements; the upper bounds' clause, which UML 2.5.1 and UML.xmi write as
//! `prop.lowerBound() <= self.lowerBound()` where the upper bounds are meant, when that formula and
//! the upper bounds disagree; and every metatype other than Property, whose isConsistentWith is
//! RedefinableElement's default `false` (a classifier's), or one whose rules are not merged yet (an
//! operation's, until the operation rules match operations).
//!
//! Only results T3 combines are checked, matching elements as the clause says, and only
//! redefinitions T4 rewrites: one without a rewrite is T12's unresolved finding already. Each
//! finding names the element holding the redefinition and the element it redefines, by UUID and
//! display path, one finding a pair at its worst status, in the order of their UUIDs, whatever
//! order the store holds things in. Each redefinition read and each element of a side read spends
//! one unit of the evaluation's budget, as does every generalization followed, and reaching its cap
//! fails the evaluation.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid, Value};

use super::classifiers::conforms;
use super::fields::bounds_of;
use super::general::path;
use super::matching::MatchingError;
use super::transformations::{Made, Target, Transformed};
use super::types::{above, keyed};
use super::{Evaluation, Rule};
use crate::effective::LocalKey;
use crate::findings::FindingStatus;
use crate::{AggregationKind, CLASSIFIER, PROPERTY, property, redefinable_element, typed_element};

/// One side of a redefinition, a result or an authored element, as the constraints read it: whether
/// it is a property, whether it is a leaf, its redefinition contexts, and for a property its bounds, its
/// type (none when unsettled, an absent type `Some(None)`) and whether it is composite (none when
/// its elements differ).
struct Side {
    property: bool,
    leaf: bool,
    contexts: BTreeSet<Target>,
    bounds: (i64, Option<u64>),
    ty: Option<Option<Target>>,
    composite: Option<bool>,
}

/// Finds `merge.general.C8` in the results of `transformed` that T3 combines, as the module says.
/// Findings go into `evaluation` before C5, which reads them.
pub fn redefinitions(store: &Store, transformed: &Transformed, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let graph = &transformed.contributions;
    let mut check = Check { store, keyed: keyed(graph), sources: BTreeMap::new(), sides: BTreeMap::new() };
    for (result, key) in graph.matched.iter().zip(&graph.keys) {
        if let Some(key) = key {
            check.sources.insert(Arc::clone(key), result.receiving.iter().chain(&result.merged).copied().collect());
        }
    }
    let mut found: BTreeMap<(Uuid, Uuid), (Obj, Obj, FindingStatus)> = BTreeMap::new();
    let combined = graph.matched.iter().zip(&graph.keys).zip(&transformed.made).filter(|(_, made)| **made == Some(Made::Combined));
    for ((result, key), _) in combined {
        let Some(key) = key.as_ref().filter(|_| store.universe().has(result.metatype, redefinable_element::REDEFINED_ELEMENT)) else { continue };
        let redefining = Target::Result(Arc::clone(key));
        for &uuid in result.receiving.iter().chain(&result.merged) {
            let element = store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))?;
            for redefined in store.list(element, redefinable_element::REDEFINED_ELEMENT)?.iter().filter_map(Value::as_ref) {
                evaluation.spend(1)?;
                let of = store.uuid(redefined)?;
                let Some(target) = transformed.rewrites.get(&of) else { continue };
                if let Some(status) = check.conflict(&redefining, target, evaluation)? {
                    found.insert((uuid, of), (element, redefined, status));
                }
            }
        }
    }
    for ((a, b), (element, redefined, status)) in found {
        evaluation.find(Rule::GeneralC8, status, Box::new([a, b]), Box::new([path(store, element).into(), path(store, redefined).into()]));
    }
    Ok(())
}

/// The check under way: each result's sources with its key, each result's sources by its key, and
/// each side read so far.
struct Check<'s, 'k> {
    store: &'s Store,
    keyed: BTreeMap<Uuid, &'k Arc<LocalKey>>,
    sources: BTreeMap<Arc<LocalKey>, Vec<Uuid>>,
    sides: BTreeMap<Target, Arc<Side>>,
}

impl Check<'_, '_> {
    /// How `redefining` redefining `redefined` conflicts: a violation when a constraint is broken,
    /// unresolved when one cannot be evaluated, none when they all hold.
    fn conflict(&mut self, redefining: &Target, redefined: &Target, evaluation: &mut Evaluation<'_>) -> Result<Option<FindingStatus>, MatchingError> {
        let (by, of) = (self.side(redefining, evaluation)?, self.side(redefined, evaluation)?);
        let mut valid = false;
        for context in &by.contexts {
            let mut parents = self.above(context, evaluation)?;
            parents.remove(context);
            valid = valid || of.contexts.is_subset(&parents);
        }
        let consistent = if of.property { self.consistent(&by, &of, evaluation)? } else { None };
        Ok(if of.leaf || !valid || consistent == Some(false) {
            Some(FindingStatus::Violation)
        } else {
            consistent.is_none().then_some(FindingStatus::Unresolved)
        })
    }

    /// Property's isConsistentWith of the property `of` with `by` redefining it, each clause true,
    /// false or unsettled (none), and the whole false when one is, else unsettled when one is.
    fn consistent(&mut self, by: &Side, of: &Side, evaluation: &mut Evaluation<'_>) -> Result<Option<bool>, MatchingError> {
        let ty = match (&by.ty, &of.ty) {
            (Some(Some(by)), Some(Some(of))) => Some(self.above(by, evaluation)?.contains(of)),
            _ => None,
        };
        let ((lower, upper), (lower_of, upper_of)) = (by.bounds, of.bounds);
        let meant = upper_of.is_none_or(|of| upper.is_some_and(|by| by <= of));
        let written = lower <= lower_of;
        let uppers = (meant == written).then_some(meant);
        let composite = match (by.composite, of.composite) {
            (_, Some(false)) | (Some(true), _) => Some(true),
            (Some(false), Some(true)) => Some(false),
            _ => None,
        };
        let clauses = [ty, Some(lower >= lower_of), uppers, composite];
        Ok(if clauses.contains(&Some(false)) { Some(false) } else { clauses.iter().all(Option::is_some).then_some(true) })
    }

    /// The classifiers at or above `target`'s elements, each taken as its result.
    fn above(&self, target: &Target, evaluation: &mut Evaluation<'_>) -> Result<BTreeSet<Target>, MatchingError> {
        let mut out = BTreeSet::new();
        for element in self.elements(target)? {
            out.extend(above(self.store, element, &self.keyed, evaluation)?);
        }
        Ok(out)
    }

    /// The elements `target` is made of: a result's sources, or the authored element itself.
    fn elements(&self, target: &Target) -> Result<Vec<Obj>, MatchingError> {
        let uuids = match target {
            Target::Result(key) => self.sources.get(key).cloned().unwrap_or_default(),
            Target::Authored(uuid) => vec![*uuid],
        };
        uuids.into_iter().map(|uuid| self.store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))).collect()
    }

    /// The side `target` is, read once over its elements, one unit each.
    fn side(&mut self, target: &Target, evaluation: &mut Evaluation<'_>) -> Result<Arc<Side>, MatchingError> {
        if let Some(side) = self.sides.get(target) {
            return Ok(Arc::clone(side));
        }
        let store = self.store;
        let elements = self.elements(target)?;
        let property = elements.first().map(|&first| store.class_of(first)).transpose()?.is_some_and(|class| conforms(store, class, PROPERTY));
        let mut side = Side { property, leaf: true, contexts: BTreeSet::new(), bounds: (i64::MAX, Some(0)), ty: None, composite: None };
        let (mut types, mut composites) = (BTreeSet::new(), BTreeSet::new());
        for &element in &elements {
            evaluation.spend(1)?;
            side.leaf &= store.get(element, redefinable_element::IS_LEAF)? == Value::Bool(true);
            if let Some((holder, _)) =
                store.container(element)?.filter(|&(holder, _)| store.class_of(holder).is_ok_and(|c| conforms(store, c, CLASSIFIER)))
            {
                side.contexts.insert(self.target(holder)?);
            }
            if property {
                let (lower, upper) = bounds_of(store, element)?;
                side.bounds = (side.bounds.0.min(lower), side.bounds.1.zip(upper).map(|(a, b)| a.max(b)));
                types.insert(match store.get(element, typed_element::TYPE)?.as_ref() {
                    None => Some(None),
                    Some(ty) if store.is_alive(ty) => Some(Some(self.target(ty)?)),
                    Some(_) => None,
                });
                composites.insert(store.get(element, property::AGGREGATION)? == Value::Enum(AggregationKind::Composite.index()));
            }
        }
        if property {
            side.ty = if types.len() == 1 { types.into_iter().next().flatten() } else { None };
            side.composite = (composites.len() == 1).then(|| composites.contains(&true));
        }
        let side = Arc::new(side);
        self.sides.insert(target.clone(), Arc::clone(&side));
        Ok(side)
    }

    /// `element` taken as its result, or as itself when it is no result's source.
    fn target(&self, element: Obj) -> Result<Target, MatchingError> {
        let uuid = self.store.uuid(element)?;
        Ok(self.keyed.get(&uuid).map_or(Target::Authored(uuid), |&key| Target::Result(Arc::clone(key))))
    }
}
