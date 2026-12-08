//! The enumeration rules (UML 2.5.1 §12.2.3.9; design, "Enumeration C1, T1"): the order of a
//! merged enumeration's literals.
//!
//! EnumerationLiterals match by their owning enumeration and their name: an Enumeration is a kind
//! of DataType, so the class rules match its literals under its result by name and metatype
//! ([`classifiers`](super::classifiers)), each literal result keyed under it.
//!
//! - C1: matching literals are in the same order. Each two enumerations of a result whose common
//!   literal results stand in another order are a violation about both, named as C4 names a pair:
//!   a receiving one first, two of one side by path.
//! - T1: literals without a match join the result, which has every literal result once, in an order
//!   that keeps each enumeration's own: each literal after those before it in any enumeration, and
//!   of the literals free to come next, the one whose sources' UUIDs, sorted, come first (the UUID
//!   tuple tie-break), so the order is the same whatever order the store holds things in. When
//!   every two enumerations agree but no order keeps them all (three enumerations ordering A before
//!   B, B before C and C before A), no rule settles the order: an unresolved finding about every
//!   enumeration of the result, and no order. A literal listed twice in one enumeration counts
//!   where it first stands.
//!
//! Matching literals combine by no other rule, so a characteristic they differ in apart from their
//! visibility (the general T5), such as a specification, a slot or a comment, leaves the literal
//! result unsettled, as the property T2 reads it (owner, 2026-12-02): an unresolved T1 finding
//! about all its literals. Their stereotypes are the general T11's.
//!
//! Only results T3 combines are read. Each literal read, each two enumerations compared and each
//! literal of the first of them looked up in the second, each literal placed and each characteristic
//! compared spends one unit of the evaluation's budget, so the work spent grows with the literals
//! compared, and reaching its cap fails the evaluation.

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

/// The literal order of each result of `transformed`, by the index of its contributions: for an
/// enumeration T3 combines, its literal results in T1's order; none for any other result, and when
/// C1 refuses the order or no order keeps every enumeration's. Findings of `merge.enumeration.C1`
/// and `T1` go into `evaluation` in the results' order, before C5, which reads them.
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
        // Each enumeration's literal results in its order, each once, and the place of each.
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
                // One unit for the pair and one for each literal of the first looked up in the second.
                evaluation.spend(u64::try_from(a.len()).unwrap_or(u64::MAX).saturating_add(1))?;
                if !a.iter().filter_map(|key| b.get(key)).is_sorted() {
                    violation(store, Rule::EnumerationC1, *first, *second, evaluation);
                    refused = true;
                }
            }
        }
        // A refused pair is a cycle in their orders, so no order keeps them.
        let order = ordered(&orders, evaluation)?;
        if !refused && order.is_none() {
            unresolved(store, &elements, evaluation);
        }
        out.push(order);
    }
    Ok(out)
}

/// The one order of every literal in `orders` that keeps each of them, the least key first of
/// those free to come next, one unit a literal placed; none when no order keeps them all.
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

/// Records `merge.enumeration.T1` as unresolved about a result's `elements`, each
/// `(receiving, uuid, element)`, by UUID and display path, in their order.
fn unresolved(store: &Store, elements: &[(bool, Uuid, Obj)], evaluation: &mut Evaluation<'_>) {
    let (subjects, paths): (Vec<Uuid>, Vec<Site>) = elements.iter().map(|&(_, uuid, o)| (uuid, path(store, o).into())).unzip();
    evaluation.find(Rule::EnumerationT1, FindingStatus::Unresolved, subjects.into(), paths.into());
}
