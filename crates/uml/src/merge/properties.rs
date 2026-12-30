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

pub fn unsettled(
    store: &Store,
    metatype: ClassId,
    properties: &[Obj],
    settled: (&BTreeMap<Uuid, Target>, &Unions),
    evaluation: &mut Evaluation<'_>,
) -> Result<bool, MatchingError> {
    differs(store, metatype, &RULED, properties, settled, evaluation)
}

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

pub(super) fn derived_union(store: &Store, o: Obj, unions: &Unions, evaluation: &mut Evaluation<'_>) -> Result<Option<bool>, MatchingError> {
    evaluation.spend(1)?;
    Ok(match unions.get(&store.uuid(o)?) {
        Some(&union) => union,
        None => Some(store.get(o, property::IS_DERIVED_UNION)? == Value::Bool(true)),
    })
}

fn within(universe: &Universe, prop: PropId, family: PropId) -> bool {
    prop == family || universe.prop(prop).is_some_and(|p| p.subsets.iter().chain(&p.redefines).any(|&q| within(universe, q, family)))
}
