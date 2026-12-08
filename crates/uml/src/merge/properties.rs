//! The property rules (UML 2.5.1 §12.2.3.6; design, "Property C1–C3, T1–T8"): what matching
//! properties agree on and how their result is made. Properties match by name and metatype, as
//! every element does: a class's or data type's owned attributes, an association end it owns
//! among them, matched under its result by the class rules ([`classifiers`](super::classifiers)).
//! An association's own ends are left to the association rules, which map them.
//!
//! - C1, C2: matching properties are all static or none, and all unique or none. Each two of a
//!   result's properties that differ are a violation about both, named as C4 names a pair: a
//!   receiving one first, two of one side by path.
//! - C3: the constraints of matching properties, each constraint naming one among its constrained
//!   elements, do not conflict. A constraint is never evaluated (design, "Constraint C1, T1"), so
//!   two constraints of different properties of one result are no conflict only when their
//!   specifications are exact copies, the same stored expression, as one constraint's are; any
//!   other two, one without a specification included, are unresolved, never a violation, one
//!   finding a pair, in the order of their UUIDs, however many results find it. One property's own
//!   constraints were together before the merge, so they are not compared.
//! - T1: a property without a match is the general T1's copy, as it is.
//! - T2: matching properties give one result, T3's combination, with their name and
//!   characteristics, those that differ settled by their rules: the general T5–T13 and these T3 and
//!   T4 ([`fields`](super::fields)), C6 and T8 its type ([`types`](super::types)), C1 and C2 here,
//!   T5 the derived unions it subsets and T7 its uniqueness. A characteristic no rule settles that
//!   differs, such as a default value, an aggregation, a comment, whether it is a derived union, or
//!   a subset of a property whose merge result is no derived union (owner, 2026-12-02), leaves the
//!   result unsettled, since no rule picks one: an unresolved finding about all its properties. A reference is compared where T4 points it, an owned or other value
//!   as an exact copy; an unordered list of either in any order, an ordered one in its order. Where
//!   a property sits is no characteristic, and its constraints are none of its own.
//! - T3–T7: read-only only when every property is, ordered when any is, a subset of every derived
//!   union any subsets, with every constraint of any, and unique only when every property is, in the
//!   result's [`Fields`](super::fields::Fields). T5 speaks of derived unions alone: a subset of any
//!   other property is T2's.
//! - T8: the result's type is C6's, the result of its properties' types where T4 points them.
//!
//! Only results T3 combines are checked. Each pair of properties, each characteristic compared and
//! each constraint read spends one unit of the evaluation's budget, and reaching its cap fails the
//! evaluation. The answer is the same in whatever order the store holds things: a result's
//! properties come sorted, and C3's findings are sorted once every pair is compared.

use std::collections::BTreeMap;

use archforge_mof::{ClassId, Obj, PropId, Store, Universe, Uuid, Value};

use super::classifiers::conforms;
use super::fields::{Fields, Unions, own, unions};
use super::general::{exact_copy, path, same_values, violation};
use super::matching::MatchingError;
use super::transformations::{Made, Target, Transformed};
use super::{Evaluation, Rule};
use crate::findings::{FindingStatus, Site};
use crate::{PROPERTY, constraint, feature, multiplicity_element, named_element, property, redefinable_element, structural_feature, typed_element};

/// The characteristics of a property a rule settles, each with those that subset or redefine it
/// (its name, the same by matching, is compared too): its visibility, bounds, leaf, redefinitions and derived flag by the general
/// T5–T13; its type by C6; static and unique by C1 and C2; read-only and ordered by T3 and T4. The
/// derived unions it subsets are T5's too, apart from its other subsets ([`unsettled`]).
const RULED: [PropId; 11] = [
    named_element::VISIBILITY,
    multiplicity_element::LOWER_VALUE,
    multiplicity_element::UPPER_VALUE,
    redefinable_element::IS_LEAF,
    redefinable_element::REDEFINED_ELEMENT,
    property::IS_DERIVED,
    typed_element::TYPE,
    feature::IS_STATIC,
    multiplicity_element::IS_UNIQUE,
    structural_feature::IS_READ_ONLY,
    multiplicity_element::IS_ORDERED,
];

/// Finds `merge.property.C1`–`C3` and `T2` in the results of `transformed` that T3 combines, as the
/// module says, a subsetted property read as its result's `fields` have it. Findings go into
/// `evaluation` in the results' order, C3's last, before C5, which reads them.
pub fn properties(store: &Store, transformed: &Transformed, fields: &[Option<Fields>], evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let graph = &transformed.contributions;
    let unions = unions(graph, fields);
    let mut conflicts = BTreeMap::new();
    for (result, made) in graph.matched.iter().zip(&transformed.made) {
        if *made != Some(Made::Combined) || !conforms(store, result.metatype, PROPERTY) {
            continue;
        }
        let sides = result.receiving.iter().map(|&uuid| (true, uuid)).chain(result.merged.iter().map(|&uuid| (false, uuid)));
        let mut elements = Vec::new();
        for (receiving, uuid) in sides {
            let element = store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))?;
            elements.push(((receiving, uuid, element), constraints(store, element, evaluation)?));
        }
        for (at, (first, of_first)) in elements.iter().enumerate() {
            for (second, of_second) in elements.iter().skip(at.saturating_add(1)) {
                evaluation.spend(1)?;
                for (rule, prop) in [(Rule::PropertyC1, feature::IS_STATIC), (Rule::PropertyC2, multiplicity_element::IS_UNIQUE)] {
                    if store.get(first.2, prop)? != store.get(second.2, prop)? {
                        violation(store, rule, *first, *second, evaluation);
                    }
                }
                for &a in of_first {
                    for &b in of_second {
                        evaluation.spend(1)?;
                        if !agree(store, a, b, evaluation)? {
                            let mut pair = [(store.uuid(a)?, a), (store.uuid(b)?, b)];
                            pair.sort_unstable();
                            conflicts.insert(pair.map(|(uuid, _)| uuid), pair.map(|(_, c)| c));
                        }
                    }
                }
            }
        }
        let properties: Vec<Obj> = elements.iter().map(|((_, _, element), _)| *element).collect();
        if unsettled(store, result.metatype, &properties, (&transformed.rewrites, &unions), evaluation)? {
            let (subjects, paths): (Vec<Uuid>, Vec<Site>) =
                elements.iter().map(|((_, uuid, element), _)| (*uuid, path(store, *element).into())).unzip();
            evaluation.find(Rule::PropertyT2, FindingStatus::Unresolved, subjects.into(), paths.into());
        }
    }
    for (subjects, pair) in conflicts {
        evaluation.find(Rule::PropertyC3, FindingStatus::Unresolved, Box::new(subjects), Box::new(pair.map(|c| path(store, c).into())));
    }
    Ok(())
}

/// The constraints naming `element` among their constrained elements, one unit each element
/// referring to it. Their order decides nothing: every two are compared and C3's findings sorted,
/// and T6 takes each once.
pub(super) fn constraints(store: &Store, element: Obj, evaluation: &mut Evaluation<'_>) -> Result<Vec<Obj>, MatchingError> {
    let mut found = Vec::new();
    for (by, prop) in store.referrers(element) {
        evaluation.spend(1)?;
        if prop == constraint::CONSTRAINED_ELEMENT {
            found.push(by);
        }
    }
    Ok(found)
}

/// Whether the constraints `a` and `b` are known not to conflict: their specifications are exact
/// copies.
pub(super) fn agree(store: &Store, a: Obj, b: Obj, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
    let specification = |c: Obj| -> Result<Option<Obj>, MatchingError> {
        let prop = own(store.universe(), store.class_of(c)?, constraint::SPECIFICATION).unwrap_or(constraint::SPECIFICATION);
        Ok(store.get(c, prop)?.as_ref())
    };
    Ok(match (specification(a)?, specification(b)?) {
        (Some(x), Some(y)) => exact_copy(store, x, y, evaluation)?,
        _ => false,
    })
}

/// Whether a characteristic of the `properties` of one result of `metatype` that no rule settles
/// differs, T2's comparison, each property compared with the first, one unit a characteristic: a
/// reference by where `rewrites` points it, an owned or other value as an exact copy, an unordered
/// list in any order and an ordered one in its order. Where a property sits is not one, and a
/// subset of a derived union, a result's source read by `unions`, is T5's, so only its other
/// subsets are compared, one more unit for each subsetted property read.
pub fn unsettled(
    store: &Store,
    metatype: ClassId,
    properties: &[Obj],
    settled: (&BTreeMap<Uuid, Target>, &Unions),
    evaluation: &mut Evaluation<'_>,
) -> Result<bool, MatchingError> {
    differs(store, metatype, &RULED, properties, settled, evaluation)
}

/// Whether a characteristic of the `properties` of one result of `metatype` differs that is none
/// of the `ruled` ones, nor subsets or redefines one, compared as [`unsettled`] says: the
/// operation rules' T2 reads an operation's with a list of their own.
pub(super) fn differs(
    store: &Store,
    metatype: ClassId,
    ruled: &[PropId],
    properties: &[Obj],
    (rewrites, unions): (&BTreeMap<Uuid, Target>, &Unions),
    evaluation: &mut Evaluation<'_>,
) -> Result<bool, MatchingError> {
    let universe = store.universe();
    let Some(([first, rest @ ..], info)) = Some(properties).zip(universe.info(metatype)) else { return Ok(false) };
    for (prop, p) in info.stored.iter().filter_map(|&prop| universe.prop(prop).map(|p| (prop, p))) {
        let owner = p.opposite.and_then(|o| universe.prop(o)).is_some_and(|o| o.is_composite);
        if owner || ruled.iter().any(|&family| within(universe, prop, family)) {
            continue;
        }
        let read = |o, evaluation: &mut Evaluation<'_>| -> Result<Vec<Value>, MatchingError> {
            let mut values = Vec::new();
            for value in if p.is_many() { store.list(o, prop)? } else { vec![store.get(o, prop)?] } {
                // A subset of a derived union, or of a result unsettled on it, is T5's.
                let union = match value.as_ref().filter(|_| prop == property::SUBSETTED_PROPERTY) {
                    Some(target) => derived_union(store, target, unions, evaluation)?,
                    None => Some(false),
                };
                if union == Some(false) {
                    values.push(value);
                }
            }
            Ok(values)
        };
        let xs = read(*first, evaluation)?;
        for &other in rest {
            evaluation.spend(1)?;
            let ys = read(other, evaluation)?;
            let refers = !p.is_composite && xs.iter().chain(&ys).any(|v| v.as_ref().is_some());
            let same = if refers {
                let targets = |values: &[Value]| -> Result<Vec<Option<Target>>, MatchingError> {
                    let mut targets = Vec::with_capacity(values.len());
                    for value in values {
                        let uuid = value.as_ref().map(|o| store.uuid(o)).transpose()?;
                        targets.push(uuid.map(|uuid| rewrites.get(&uuid).cloned().unwrap_or(Target::Authored(uuid))));
                    }
                    // An unordered list is the same set of targets in any order.
                    if !p.is_ordered {
                        targets.sort_unstable();
                    }
                    Ok(targets)
                };
                targets(&xs)? == targets(&ys)?
            } else {
                same_values(store, p.is_ordered, xs.clone(), ys, evaluation)?
            };
            if !same {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether the property `o` is a derived union, as the property T5 reads a subset: as the merge
/// result has it (owner, 2026-12-02), by `unions` for a result's source, none when unsettled, else
/// as authored. One unit.
pub(super) fn derived_union(store: &Store, o: Obj, unions: &Unions, evaluation: &mut Evaluation<'_>) -> Result<Option<bool>, MatchingError> {
    evaluation.spend(1)?;
    Ok(match unions.get(&store.uuid(o)?) {
        Some(&union) => union,
        None => Some(store.get(o, property::IS_DERIVED_UNION)? == Value::Bool(true)),
    })
}

/// Whether `prop` is `family`, or subsets or redefines it, at any depth.
fn within(universe: &Universe, prop: PropId, family: PropId) -> bool {
    prop == family || universe.prop(prop).is_some_and(|p| p.subsets.iter().chain(&p.redefines).any(|&q| within(universe, q, family)))
}
