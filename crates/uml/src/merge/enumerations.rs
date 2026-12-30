use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid, Value};

use super::classifiers::conforms;
use super::fields::Unions;
use super::general::{path, violation};
use super::matching::MatchingError;
use super::properties::differs;
use super::transformations::{Made, Transformed};
use super::{Evaluation, Rule};
use crate::effective::LocalKey;
use crate::findings::{FindingStatus, Site};
use crate::{ENUMERATION, ENUMERATION_LITERAL, enumeration, named_element};

pub fn enumerations(
    store: &Store,
    transformed: &Transformed,
    evaluation: &mut Evaluation<'_>,
) -> Result<Vec<Option<Box<[Arc<LocalKey>]>>>, MatchingError> {
    let graph = &transformed.contributions;
    let mut literals = BTreeMap::new();
    for (result, key) in graph.matched.iter().zip(&graph.keys) {
        if let Some(key) = key.as_ref().filter(|_| conforms(store, result.metatype, ENUMERATION_LITERAL)) {
            literals.extend(result.receiving.iter().chain(&result.merged).map(|&uuid| (uuid, Arc::clone(key))));
        }
    }
    let mut out = Vec::with_capacity(graph.matched.len());
    for (result, made) in graph.matched.iter().zip(&transformed.made) {
        let (literal, listing) = (conforms(store, result.metatype, ENUMERATION_LITERAL), conforms(store, result.metatype, ENUMERATION));
        if *made != Some(Made::Combined) || !(literal || listing) {
            out.push(None);
            continue;
        }
        let sides = result.receiving.iter().map(|&uuid| (true, uuid)).chain(result.merged.iter().map(|&uuid| (false, uuid)));
        let elements =
            sides.map(|(r, uuid)| store.by_uuid(uuid).map(|o| (r, uuid, o)).ok_or(MatchingError::Unknown(uuid))).collect::<Result<Vec<_>, _>>()?;
        if literal {
            let objects: Vec<Obj> = elements.iter().map(|&(_, _, o)| o).collect();
            if differs(store, result.metatype, &[named_element::VISIBILITY], &objects, (&transformed.rewrites, &Unions::new()), evaluation)? {
                unresolved(store, &elements, evaluation);
            }
            out.push(None);
            continue;
        }
        let (mut orders, mut places) = (Vec::with_capacity(elements.len()), Vec::with_capacity(elements.len()));
        for &(_, _, o) in &elements {
            let (mut order, mut place): (Vec<Arc<LocalKey>>, BTreeMap<Arc<LocalKey>, usize>) = (Vec::new(), BTreeMap::new());
            for literal in store.list(o, enumeration::OWNED_LITERAL)?.iter().filter_map(Value::as_ref) {
                evaluation.spend(1)?;
                let uuid = store.uuid(literal)?;
                let key = literals.get(&uuid).ok_or(MatchingError::Unknown(uuid))?;
                if !place.contains_key(key) {
                    place.insert(Arc::clone(key), order.len());
                    order.push(Arc::clone(key));
                }
            }
            orders.push(order);
            places.push(place);
        }
        let mut refused = false;
        for (at, (first, a)) in elements.iter().zip(&orders).enumerate() {
            for (second, b) in elements.iter().zip(&places).skip(at.saturating_add(1)) {
                evaluation.spend(u64::try_from(a.len()).unwrap_or(u64::MAX).saturating_add(1))?;
                if !a.iter().filter_map(|key| b.get(key)).is_sorted() {
                    violation(store, Rule::EnumerationC1, *first, *second, evaluation);
                    refused = true;
                }
            }
        }
        let order = ordered(&orders, evaluation)?;
        if !refused && order.is_none() {
            unresolved(store, &elements, evaluation);
        }
        out.push(order);
    }
    Ok(out)
}

fn ordered(orders: &[Vec<Arc<LocalKey>>], evaluation: &mut Evaluation<'_>) -> Result<Option<Box<[Arc<LocalKey>]>>, MatchingError> {
    let (mut next, mut waiting) = (BTreeMap::<&Arc<LocalKey>, BTreeSet<&Arc<LocalKey>>>::new(), BTreeMap::new());
    for order in orders {
        for key in order {
            waiting.entry(key).or_insert(0usize);
        }
        for pair in order.windows(2) {
            if let [before, after] = pair
                && next.entry(before).or_default().insert(after)
            {
                waiting.entry(after).and_modify(|n| *n = n.saturating_add(1));
            }
        }
    }
    let mut free: BTreeSet<&Arc<LocalKey>> = waiting.iter().filter(|(_, n)| **n == 0).map(|(key, _)| *key).collect();
    let mut out = Vec::with_capacity(waiting.len());
    while let Some(key) = free.pop_first() {
        evaluation.spend(1)?;
        out.push(Arc::clone(key));
        for &after in next.get(key).into_iter().flatten() {
            if let Some(n) = waiting.get_mut(after) {
                *n = n.saturating_sub(1);
                if *n == 0 {
                    free.insert(after);
                }
            }
        }
    }
    Ok((out.len() == waiting.len()).then(|| out.into()))
}

fn unresolved(store: &Store, elements: &[(bool, Uuid, Obj)], evaluation: &mut Evaluation<'_>) {
    let (subjects, paths): (Vec<Uuid>, Vec<Site>) = elements.iter().map(|&(_, uuid, o)| (uuid, path(store, o).into())).unzip();
    evaluation.find(Rule::EnumerationT1, FindingStatus::Unresolved, subjects.into(), paths.into());
}
