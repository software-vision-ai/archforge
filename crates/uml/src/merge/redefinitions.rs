//! The general merge rule C8 (UML 2.5.1 §12.2.3.3; design, "General merge C7–C8"): the
//! redefinitions of matching redefinable elements do not conflict.
//!
//! A conflict (owner, 2026-12-01) is a result's combined redefinitions, every redefinition of its
//! elements where T12 points it, breaking one of UML's own constraints on a redefinable element
//! (§9.9.18.8), each redefining and redefined element taken as its result, or as itself when it is
//! no result's source. Different redefinitions that keep them all are no conflict.
//! - `non_leaf_redefinition`: nothing redefined is a leaf, a combined result being one by T13.
//! - `redefinition_context_valid`: some redefinition context of the redefining element has every
//!   redefinition context of the redefined one among its parents. For the kinds merged today, an
//!   attribute and a nested classifier, the context is the classifier holding the element, and the
//!   parents are the classifiers above it through generalizations, followed up to their results
//!   and through every source of each result, since a result has all their generalizations.
//! - `redefinition_consistent`: the redefined element `isConsistentWith` the redefining one, by
//!   the redefined element's metatype. For a property: the redefining type conforms to the redefined
//!   one, its lower bound is not below the redefined one, its upper bound not above it, and a
//!   composite redefined property is redefined by a composite one. A combined result's bounds are
//!   T9's and T10's ([`fields`](super::fields)), a result's type is C6's ([`types`](super::types))
//!   and its aggregation its elements'.
//!
//! Where no published formula settles a case the check is unresolved, never passed or refused: a
//! type that is absent (OCL's conformsTo of no type) or that C6 does not resolve, a composite that
//! differs between a result's elements, and every metatype other than Property, whose
//! isConsistentWith is RedefinableElement's default `false` (a classifier's), or one whose rules
//! are not merged yet (an operation's, until the operation rules match operations).
//!
//! Only results T3 combines are checked, matching elements as the clause says, and only
//! redefinitions T4 rewrites: one without a rewrite is T12's unresolved finding already. Each
//! finding names the element holding the redefinition and the element it redefines, by UUID and
//! display path, one finding a pair, in the order of their UUIDs, whatever order the store holds
//! things in. Each redefinition read and each element of a side read spends one unit of the
//! evaluation's budget, as does every generalization followed, and reaching its cap fails the
//! evaluation.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid, Value};

use super::classifiers::conforms;
use super::fields::{Fields, bounds_of};
use super::general::path;
use super::matching::{Matched, MatchingError};
use super::transformations::{Made, Target, Transformed};
use super::types::{ResultType, above, keyed};
use super::{Evaluation, Rule};
use crate::effective::LocalKey;
use crate::findings::FindingStatus;
use crate::{AggregationKind, CLASSIFIER, PROPERTY, property, redefinable_element, typed_element};

/// One side of a redefinition, a result or an authored element, as the constraints read it: whether
/// it is a property, whether it is a leaf, its redefinition contexts, and for a property its bounds,
/// its type (none when absent or unsettled) and whether it is composite (none when its elements
/// differ).
struct Side {
    property: bool,
    leaf: bool,
    contexts: BTreeSet<Target>,
    bounds: (i64, Option<u64>),
    ty: Option<Target>,
    composite: Option<bool>,
}

/// Finds `merge.general.C8` in the results of `transformed` that T3 combines, as the module says,
/// with the results' `fields` and `types` that T5–T13 and C6 gave, by the index of their
/// contributions. Findings go into `evaluation` before C5, which reads them.
pub fn redefinitions(
    store: &Store,
    transformed: &Transformed,
    fields: &[Option<Fields>],
    types: &[Option<ResultType>],
    evaluation: &mut Evaluation<'_>,
) -> Result<(), MatchingError> {
    let graph = &transformed.contributions;
    let index = graph.keys.iter().enumerate().filter_map(|(at, key)| key.as_ref().map(|key| (key, at))).collect();
    let mut check = Check { store, transformed, fields, types, keyed: keyed(graph), index, sides: BTreeMap::new() };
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

/// The check under way: the transformed merges with their results' fields and types, each result's
/// sources with its key, each result's index by its key, and each side read so far.
struct Check<'s, 'k> {
    store: &'s Store,
    transformed: &'k Transformed,
    fields: &'k [Option<Fields>],
    types: &'k [Option<ResultType>],
    keyed: BTreeMap<Uuid, (&'k Arc<LocalKey>, &'k Matched)>,
    index: BTreeMap<&'k Arc<LocalKey>, usize>,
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
            (Some(by), Some(of)) => Some(self.above(by, evaluation)?.contains(of)),
            _ => None,
        };
        let ((lower, upper), (lower_of, upper_of)) = (by.bounds, of.bounds);
        // UML 2.5.1 and UML.xmi repeat the lower bounds in the upper bounds' clause
        // (`prop.lowerBound() <= self.lowerBound()`); the owner chose the upper-bound reading on
        // 2026-12-02: the redefining upper bound is not above the redefined one, many above all.
        let uppers = upper_of.is_none_or(|of| upper.is_some_and(|by| by <= of));
        let composite = match (by.composite, of.composite) {
            (_, Some(false)) | (Some(true), _) => Some(true),
            (Some(false), Some(true)) => Some(false),
            _ => None,
        };
        let clauses = [ty, Some(lower >= lower_of), Some(uppers), composite];
        Ok(if clauses.contains(&Some(false)) { Some(false) } else { clauses.iter().all(Option::is_some).then_some(true) })
    }

    /// The classifiers at or above `target` in the results, each taken as its result: the walk from
    /// any one of a result's elements follows all of them.
    fn above(&self, target: &Target, evaluation: &mut Evaluation<'_>) -> Result<BTreeSet<Target>, MatchingError> {
        self.elements(target)?.first().map_or(Ok(BTreeSet::new()), |&first| above(self.store, first, &self.keyed, evaluation))
    }

    /// The index of the result `target` is, none for an authored element.
    fn at(&self, target: &Target) -> Option<usize> {
        if let Target::Result(key) = target { self.index.get(key).copied() } else { None }
    }

    /// The elements `target` is made of: a result's sources, or the authored element itself.
    fn elements(&self, target: &Target) -> Result<Vec<Obj>, MatchingError> {
        let uuids = match (target, self.at(target).and_then(|at| self.transformed.contributions.matched.get(at))) {
            (Target::Authored(uuid), _) => vec![*uuid],
            (_, Some(result)) => result.receiving.iter().chain(&result.merged).copied().collect(),
            (_, None) => Vec::new(),
        };
        uuids.into_iter().map(|uuid| self.store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))).collect()
    }

    /// The side `target` is, read once over its elements, one unit each: a combined result's leaf
    /// and bounds from its fields and any result's type from C6, so that they are the merge
    /// result's own; a result copied or kept, its first element's leaf and bounds; an authored
    /// element, its own.
    fn side(&mut self, target: &Target, evaluation: &mut Evaluation<'_>) -> Result<Arc<Side>, MatchingError> {
        if let Some(side) = self.sides.get(target) {
            return Ok(Arc::clone(side));
        }
        let store = self.store;
        let elements = self.elements(target)?;
        let first = elements.first().copied();
        let property = first.map(|first| store.class_of(first)).transpose()?.is_some_and(|class| conforms(store, class, PROPERTY));
        let (mut contexts, mut composites) = (BTreeSet::new(), BTreeSet::new());
        for &element in &elements {
            evaluation.spend(1)?;
            if let Some((holder, _)) =
                store.container(element)?.filter(|&(holder, _)| store.class_of(holder).is_ok_and(|c| conforms(store, c, CLASSIFIER)))
            {
                contexts.insert(self.target(holder)?);
            }
            if property {
                composites.insert(store.get(element, property::AGGREGATION)? == Value::Enum(AggregationKind::Composite.index()));
            }
        }
        let at = self.at(target);
        let fields = at.and_then(|at| self.fields.get(at)).and_then(Option::as_ref);
        let leaf = match fields {
            Some(fields) => fields.is_leaf == Some(true),
            None => first.map(|first| store.get(first, redefinable_element::IS_LEAF)).transpose()? == Some(Value::Bool(true)),
        };
        // Only a property's bounds are read, and a property always has them.
        let bounds = match (fields.and_then(|fields| fields.bounds), first) {
            (Some(bounds), _) => bounds,
            (None, Some(first)) if property => bounds_of(store, first)?,
            _ => (1, Some(1)),
        };
        let ty = match (at.and_then(|at| self.types.get(at)), first) {
            (Some(Some(ResultType::Resolved(ty))), _) => Some(ty.clone()),
            (None, Some(first)) if property => match store.get(first, typed_element::TYPE)?.as_ref() {
                Some(ty) if store.is_alive(ty) => Some(self.target(ty)?),
                _ => None,
            },
            _ => None,
        };
        let composite = (composites.len() == 1).then(|| composites.contains(&true));
        let side = Arc::new(Side { property, leaf, contexts, bounds, ty, composite });
        self.sides.insert(target.clone(), Arc::clone(&side));
        Ok(side)
    }

    /// `element` taken as its result, or as itself when it is no result's source.
    fn target(&self, element: Obj) -> Result<Target, MatchingError> {
        let uuid = self.store.uuid(element)?;
        Ok(self.keyed.get(&uuid).map_or(Target::Authored(uuid), |&(key, _)| Target::Result(Arc::clone(key))))
    }
}
