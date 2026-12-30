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

struct Side {
    property: bool,
    leaf: bool,
    contexts: BTreeSet<Target>,
    bounds: (i64, Option<u64>),
    ty: Option<Target>,
    composite: Option<bool>,
}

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

    fn consistent(&mut self, by: &Side, of: &Side, evaluation: &mut Evaluation<'_>) -> Result<Option<bool>, MatchingError> {
        let ty = match (&by.ty, &of.ty) {
            (Some(by), Some(of)) => Some(self.above(by, evaluation)?.contains(of)),
            _ => None,
        };
        let ((lower, upper), (lower_of, upper_of)) = (by.bounds, of.bounds);
        let uppers = upper_of.is_none_or(|of| upper.is_some_and(|by| by <= of));
        let composite = match (by.composite, of.composite) {
            (_, Some(false)) | (Some(true), _) => Some(true),
            (Some(false), Some(true)) => Some(false),
            _ => None,
        };
        let clauses = [ty, Some(lower >= lower_of), Some(uppers), composite];
        Ok(if clauses.contains(&Some(false)) { Some(false) } else { clauses.iter().all(Option::is_some).then_some(true) })
    }

    fn above(&self, target: &Target, evaluation: &mut Evaluation<'_>) -> Result<BTreeSet<Target>, MatchingError> {
        self.elements(target)?.first().map_or(Ok(BTreeSet::new()), |&first| above(self.store, first, &self.keyed, evaluation))
    }

    fn at(&self, target: &Target) -> Option<usize> {
        if let Target::Result(key) = target { self.index.get(key).copied() } else { None }
    }

    fn elements(&self, target: &Target) -> Result<Vec<Obj>, MatchingError> {
        let uuids = match (target, self.at(target).and_then(|at| self.transformed.contributions.matched.get(at))) {
            (Target::Authored(uuid), _) => vec![*uuid],
            (_, Some(result)) => result.receiving.iter().chain(&result.merged).copied().collect(),
            (_, None) => Vec::new(),
        };
        uuids.into_iter().map(|uuid| self.store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))).collect()
    }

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

    fn target(&self, element: Obj) -> Result<Target, MatchingError> {
        let uuid = self.store.uuid(element)?;
        Ok(self.keyed.get(&uuid).map_or(Target::Authored(uuid), |&(key, _)| Target::Result(Arc::clone(key))))
    }
}
