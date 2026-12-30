use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Obj, PropId, Store, Uuid, Value};

use super::classifiers::{conforms, merges_members};
use super::contributions::Contributions;
use super::fields::{Fields, unions};
use super::general::{path, violation};
use super::matching::{Found, Matched, MatchingError, name, shown};
use super::properties::{differs, unsettled};
use super::transformations::{Scope, Target, Transformed};
use super::{Evaluation, Rule};
use crate::findings::{FindingStatus, Site};
use crate::{
    OPERATION, ParameterDirectionKind, multiplicity_element, named_element, namespace, operation, parameter, redefinable_element, typed_element,
};

const RULED: [PropId; 4] =
    [named_element::VISIBILITY, redefinable_element::IS_LEAF, redefinable_element::REDEFINED_ELEMENT, operation::OWNED_PARAMETER];

type Signature = (Option<Box<str>>, ClassId, Vec<Option<Target>>, Option<Uuid>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    At(usize),
    Return,
}

pub(super) fn matched(
    store: &Store,
    graph: &Contributions,
    found: &[Vec<Found>],
    evaluation: &mut Evaluation<'_>,
) -> Result<Vec<(Matched, Vec<Found>)>, MatchingError> {
    let (scope, mut out) = (Scope::of(graph), Vec::new());
    for (at, (result, sources)) in graph.matched.iter().zip(found).enumerate() {
        if result.parent.is_none() || !merges_members(store, result.metatype) {
            continue;
        }
        let mut groups: BTreeMap<Signature, [Vec<Found>; 2]> = BTreeMap::new();
        for holder in sources {
            let element = store.by_uuid(holder.source).ok_or(MatchingError::Unknown(holder.source))?;
            let mut ops = Vec::new();
            for op in store.list(element, namespace::OWNED_MEMBER)?.iter().filter_map(Value::as_ref) {
                let class = store.class_of(op)?;
                if conforms(store, class, OPERATION) {
                    evaluation.spend(1)?;
                    ops.push((store.uuid(op)?, op, class));
                }
            }
            ops.sort_unstable_by_key(|&(uuid, ..)| uuid);
            for (uuid, op, class) in ops {
                let own = name(store, op)?;
                let types = signature(store, op, &scope, evaluation)?;
                if types.is_none() {
                    evaluation.find(Rule::OperationT1, FindingStatus::Unresolved, Box::new([uuid]), Box::new([path(store, op).into()]));
                }
                let alone = (own.is_none() || types.is_none()).then_some(uuid);
                let path = holder.path.child(&shown(store, op, own.clone())?);
                let side = usize::from(result.receiving.binary_search(&holder.source).is_err());
                let group = groups.entry((own, class, types.unwrap_or_default(), alone)).or_default();
                group[side].push(Found { source: uuid, package: holder.package, path, top: holder.top });
            }
        }
        for ((name, metatype, _, _), sides) in groups {
            let held = graph.matched.len().saturating_add(out.len());
            out.push(result_of(Some(at), metatype, name, sides.clone()));
            parameters(store, held, &sides, &mut out, evaluation)?;
        }
    }
    Ok(out)
}

fn signature(store: &Store, op: Obj, scope: &Scope, evaluation: &mut Evaluation<'_>) -> Result<Option<Vec<Option<Target>>>, MatchingError> {
    let mut types = Vec::new();
    for p in store.list(op, operation::OWNED_PARAMETER)?.iter().filter_map(Value::as_ref) {
        evaluation.spend(1)?;
        if returns(store, p)? {
            continue;
        }
        types.push(match store.get(p, typed_element::TYPE)?.as_ref() {
            None => None,
            Some(ty) if store.is_alive(ty) => match scope.target(store, ty, evaluation)? {
                Some(target) => Some(target),
                None => return Ok(None),
            },
            Some(_) => return Ok(None),
        });
    }
    Ok(Some(types))
}

fn parameters(
    store: &Store,
    held: usize,
    ops: &[Vec<Found>; 2],
    out: &mut Vec<(Matched, Vec<Found>)>,
    evaluation: &mut Evaluation<'_>,
) -> Result<(), MatchingError> {
    let mut places: BTreeMap<Place, ([Vec<Found>; 2], BTreeSet<Option<Box<str>>>, ClassId)> = BTreeMap::new();
    for (side, ops) in ops.iter().enumerate() {
        for op in ops {
            let (element, mut next) = (store.by_uuid(op.source).ok_or(MatchingError::Unknown(op.source))?, 0usize);
            for p in store.list(element, operation::OWNED_PARAMETER)?.iter().filter_map(Value::as_ref) {
                evaluation.spend(1)?;
                let place = if returns(store, p)? { Place::Return } else { Place::At(next) };
                next = next.saturating_add(usize::from(place != Place::Return));
                let (own, class) = (name(store, p)?, store.class_of(p)?);
                let path = op.path.child(&shown(store, p, own.clone())?);
                let entry = places.entry(place).or_insert_with(|| (Default::default(), BTreeSet::new(), class));
                entry.0[side].push(Found { source: store.uuid(p)?, package: op.package, path, top: op.top });
                entry.1.insert(own);
            }
        }
    }
    for (sides, mut names, metatype) in places.into_values() {
        let name = if names.len() == 1 { names.pop_first().flatten() } else { None };
        out.push(result_of(Some(held), metatype, name, sides));
    }
    Ok(())
}

pub(super) fn result_of(
    parent: Option<usize>,
    metatype: ClassId,
    name: Option<Box<str>>,
    [mut receiving, mut merged]: [Vec<Found>; 2],
) -> (Matched, Vec<Found>) {
    receiving.sort_by_key(|f| f.source);
    merged.sort_by_key(|f| f.source);
    let uuids = |side: &[Found]| side.iter().map(|f| f.source).collect();
    let result = Matched { parent, metatype, name, receiving: uuids(&receiving), merged: uuids(&merged), imports: Box::default() };
    (result, receiving.into_iter().chain(merged).collect())
}

fn returns(store: &Store, p: Obj) -> Result<bool, MatchingError> {
    Ok(store.get(p, parameter::DIRECTION)? == Value::Enum(ParameterDirectionKind::Return.index()))
}

pub(super) fn parameter(store: &Store, matched: &[Matched], result: &Matched) -> bool {
    result.parent.and_then(|parent| matched.get(parent)).is_some_and(|holder| conforms(store, holder.metatype, OPERATION))
}

pub fn operations(store: &Store, transformed: &Transformed, fields: &[Option<Fields>], evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let graph = &transformed.contributions;
    let unions = unions(graph, fields);
    for result in &graph.matched {
        let op = conforms(store, result.metatype, OPERATION);
        if !(op || parameter(store, &graph.matched, result)) {
            continue;
        }
        let sides = result.receiving.iter().map(|&uuid| (true, uuid)).chain(result.merged.iter().map(|&uuid| (false, uuid)));
        let elements =
            sides.map(|(r, uuid)| store.by_uuid(uuid).map(|o| (r, uuid, o)).ok_or(MatchingError::Unknown(uuid))).collect::<Result<Vec<_>, _>>()?;
        let query = |o| store.get(o, operation::IS_QUERY).map(|v| v == Value::Bool(true));
        for (at, &first) in elements.iter().enumerate() {
            for &second in elements.iter().skip(at.saturating_add(1)) {
                evaluation.spend(1)?;
                if op && first.0 && !second.0 && !query(first.2)? && query(second.2)? {
                    violation(store, Rule::OperationC2, first, second, evaluation);
                } else if !op && store.get(first.2, multiplicity_element::IS_UNIQUE)? != store.get(second.2, multiplicity_element::IS_UNIQUE)? {
                    violation(store, Rule::OperationC1, first, second, evaluation);
                }
            }
        }
        let objects: Vec<Obj> = elements.iter().map(|&(_, _, o)| o).collect();
        let unsettled = if op {
            let counts =
                objects.iter().map(|&o| store.list(o, operation::OWNED_PARAMETER).map(|list| list.len())).collect::<Result<BTreeSet<_>, _>>()?;
            counts.len() > 1 || differs(store, result.metatype, &RULED, &objects, (&transformed.rewrites, &unions), evaluation)?
        } else {
            unsettled(store, result.metatype, &objects, (&transformed.rewrites, &unions), evaluation)?
        };
        if unsettled {
            let (subjects, paths): (Vec<Uuid>, Vec<Site>) = elements.iter().map(|&(_, uuid, o)| (uuid, path(store, o).into())).unzip();
            evaluation.find(Rule::OperationT2, FindingStatus::Unresolved, subjects.into(), paths.into());
        }
    }
    Ok(())
}
