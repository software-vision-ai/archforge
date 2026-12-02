//! The operation rules (UML 2.5.1 §12.2.3.8; design, "Operation C1–C2, T1–T2"): which operations
//! of a merge's results match, what matching operations agree on and how their result is made.
//!
//! Operations match by name, metatype, and the order and types of their parameters, not including
//! any return one: the operations a result that merges its members
//! ([`classifiers`](super::classifiers)) holds through its elements, receiving and merged, with one
//! name, one metaclass and the same types in the same order of their parameters other than the
//! return one are one [`Matched`] held by that result. Overloads of one name, and two operations
//! with the same parameter types in another order, are different members, each with its own key.
//! A parameter type is compared where T4 points it, the result it is a source of or itself outside
//! the merge, and an absent type is the same as an absent type. A type T4 points nowhere, one held
//! inside a result's element without a result of its own, or one that refers to no element, leaves
//! the match unsettled: the operation matches nothing, an unresolved T1 finding about it. Each
//! operation result holds its parameters as results of their own, matched by their place: the first
//! parameter other than the return one with the first, and so on, the return ones together.
//!
//! - C1: matching operations' parameters conform as properties do: their types by C6, which
//!   [`types`](super::types) checks for a parameter result as for a property, and their
//!   multiplicity by the property C2: each two parameters of one result that differ in isUnique are
//!   a violation about both.
//! - C2: a receiving operation is a query when a merged one it matches is: each receiving one that
//!   is not, with each merged one that is, is a violation about both.
//! - T1: an operation without a match is the general T1's copy, with its name and signature.
//! - T2: matching operations give one result, T3's combination, their parameters merged by the
//!   property transformations: T5–T13, the property T4, T6 and T7 ([`fields`](super::fields)) and
//!   T8, C6's type. A characteristic no rule settles that differs leaves the result unsettled, as
//!   the property T2 reads it (owner, 2026-12-02): an operation's query flag, static flag, raised
//!   exceptions or conditions, a return parameter one has and another lacks, a parameter's name,
//!   direction or default value. That is an unresolved finding about all the operations, or all the
//!   parameters, of the result.
//!
//! The answer is the same in whatever order the store holds things: operations are grouped by
//! their signatures and every side sorted by UUID. Each operation and each parameter read, each
//! step up from a parameter type to its holders, each pair compared and each characteristic spends
//! one unit of the evaluation's budget, and reaching its cap fails the evaluation.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Obj, PropId, Store, Uuid, Value};

use super::classifiers::{conforms, merges_members};
use super::contributions::Contributions;
use super::fields::{Fields, unions};
use super::general::{path, violation};
use super::matching::{Found, Matched, MatchingError, name, shown};
use super::properties::{differs, unsettled};
use super::transformations::{Made, Scope, Target, Transformed};
use super::{Evaluation, Rule};
use crate::findings::FindingStatus;
use crate::{
    OPERATION, ParameterDirectionKind, multiplicity_element, named_element, namespace, operation, parameter, redefinable_element, typed_element,
};

/// The characteristics of an operation a rule settles: its visibility, leaf and redefinitions by
/// the general T5, T13 and T12, and its parameters, results of their own.
const RULED: [PropId; 4] =
    [named_element::VISIBILITY, redefinable_element::IS_LEAF, redefinable_element::REDEFINED_ELEMENT, operation::OWNED_PARAMETER];

/// What an operation is matched by: its name, metaclass and parameter types other than the return
/// one, in order, each where T4 points it (none when absent), and its own UUID when it matches
/// nothing.
type Signature = (Option<Box<str>>, ClassId, Vec<Option<Target>>, Option<Uuid>);

/// A parameter's place in its operation: its index among those other than the return one, or the
/// return one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    At(usize),
    Return,
}

/// The operation results of `graph`, the matching so far, each followed by its parameter results:
/// for each result that merges its members, in the graph's order, its operations grouped by
/// [`Signature`]. A result's index counts on from the graph's; `found` is where each result's
/// sources were found, by the graph's index. T1's unresolved findings go into `evaluation`.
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
                let path = format!("{}::{}", holder.path, shown(store, op, own.clone())?).into();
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

/// The parameter types of `op` other than the return one, in order, each where `scope` points it
/// (none when absent), one unit a parameter; none when one points nowhere or refers to no element.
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

/// Adds to `out` the parameter results of the operation result at `held`, made of the operations
/// `ops`, receiving and merged: each place's parameters one result, named when they share a name,
/// one unit a parameter.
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
                let path = format!("{}::{}", op.path, shown(store, p, own.clone())?).into();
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

/// A result held by `parent`, of `metatype` and `name`, made of the elements found on each side,
/// each side sorted, with where each was found, receiving first.
fn result_of(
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

/// Whether the parameter `p` is a return one.
fn returns(store: &Store, p: Obj) -> Result<bool, MatchingError> {
    Ok(store.get(p, parameter::DIRECTION)? == Value::Enum(ParameterDirectionKind::Return.index()))
}

/// Whether `result`, one of `matched`, is held by an operation result: a parameter the operation
/// rules merge as a property (T2).
pub(super) fn parameter(store: &Store, matched: &[Matched], result: &Matched) -> bool {
    result.parent.and_then(|parent| matched.get(parent)).is_some_and(|holder| conforms(store, holder.metatype, OPERATION))
}

/// Finds `merge.operation.C1`, `C2` and `T2` in the results of `transformed` that T3 combines, as
/// the module says, a subsetted property read as its result's `fields` have it. Findings go into
/// `evaluation` in the results' order, before C5, which reads them.
pub fn operations(store: &Store, transformed: &Transformed, fields: &[Option<Fields>], evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let graph = &transformed.contributions;
    let unions = unions(graph, fields);
    for (result, made) in graph.matched.iter().zip(&transformed.made) {
        let op = conforms(store, result.metatype, OPERATION);
        if *made != Some(Made::Combined) || !(op || parameter(store, &graph.matched, result)) {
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
            let (subjects, paths): (Vec<Uuid>, Vec<Box<str>>) = elements.iter().map(|&(_, uuid, o)| (uuid, path(store, o).into())).unzip();
            evaluation.find(Rule::OperationT2, FindingStatus::Unresolved, subjects.into(), paths.into());
        }
    }
    Ok(())
}
