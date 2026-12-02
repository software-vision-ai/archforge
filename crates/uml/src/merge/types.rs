//! The general merge rule C6 (UML 2.5.1 §12.2.3.3; design, "Optional types and merge result
//! precision"): matching typed elements have conforming types; and the type of each result that is
//! a typed element, kept as one of three apart, [`ResultType`]: resolved absent, a resolved type, or
//! an unresolved result type with each source's own.
//!
//! The design's seven cases, its types compared as their results through T4's rewrites:
//! 1. an element without a match keeps its type (T1), an absent one with no finding;
//! 2. matching elements that are all untyped, exact copies kept as the receiving one (T2) among
//!    them, have an absent type, with no finding;
//! 3. other matches with a type absent: absence alone is no violation, but no rule settles a result
//!    type, so it is unresolved, an unresolved finding;
//! 4. one type, or types with one result, gives that result type: its rewrite;
//! 5. different Class or DataType types conform when their generalizations, followed up to their
//!    results and through every source of each result, meet in a common supertype, and are a violation when they do not. No rule picks a
//!    result type among conforming ones, and none is invented or chosen: it is unresolved;
//! 6. other different types do not conform: a violation;
//! 7. a type reference to no element is `merge.integrity.dangling-type`, a violation about the
//!    element holding it, never an absent or unresolved type. The transformation's walk reports it
//!    for every typed element it meets, matched or owned by one.
//!
//! A type held inside a result's element without a result of its own, such as a nested classifier,
//! has no rewrite yet (its owner's metatype rules key it), so its result type is unresolved too,
//! unless the types that have one already conflict, a violation. A violation or a dangling type
//! gives its result no type: the merge is refused. Each source's type read, each classifier's
//! generalizations read and each generalization or other source of a result followed spend one
//! unit of the evaluation's budget, and reaching its cap fails the evaluation. The answer is the
//! same in whatever order the store holds things: the results and their sources come sorted, and
//! supertypes are compared as sets.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Obj, Store, TypeRef, Uuid};

use super::contributions::Contributions;
use super::matching::{Matched, MatchingError};
use super::transformations::{Target, Transformed};
use super::{Evaluation, Rule};
use crate::defaults::path_of;
use crate::effective::LocalKey;
use crate::findings::FindingStatus;
use crate::relations::generals;
use crate::{CLASS, DATA_TYPE, TYPED_ELEMENT, typed_element};

/// The type of a result that is a typed element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultType {
    /// Every source is untyped, so the result is too.
    Absent,
    /// The result's type: the one result of every source's type.
    Resolved(Target),
    /// No rule settles the result's type: each source, receiving first, with its authored type,
    /// none for an untyped one.
    Unresolved(Box<[(Uuid, Option<Uuid>)]>),
}

/// Finds `merge.general.C6` in the transformed merges of one receiving package, whose walk found
/// the dangling types, and gives each result's type by the index of its contributions: none for a
/// result that is no typed element, whose type dangles or whose types do not conform. Findings go
/// into `evaluation` in the results' order, before C5, which reads them.
pub fn types(store: &Store, transformed: &Transformed, evaluation: &mut Evaluation<'_>) -> Result<Vec<Option<ResultType>>, MatchingError> {
    let graph = &transformed.contributions;
    let keyed = keyed(graph);
    let mut out = Vec::with_capacity(graph.matched.len());
    for result in &graph.matched {
        let typed = store.universe().conforms(result.metatype, TypeRef::Class(TYPED_ELEMENT));
        out.push(if typed { type_of(store, result, transformed, &keyed, evaluation)? } else { None });
    }
    Ok(out)
}

/// The type of the typed `result`, by the module's cases, its findings recorded.
fn type_of(
    store: &Store,
    result: &Matched,
    transformed: &Transformed,
    keyed: &BTreeMap<Uuid, (&Arc<LocalKey>, &Matched)>,
    evaluation: &mut Evaluation<'_>,
) -> Result<Option<ResultType>, MatchingError> {
    let mut sources = Vec::new();
    for &uuid in result.receiving.iter().chain(&result.merged) {
        evaluation.spend(1)?;
        let element = store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))?;
        sources.push((uuid, element, store.get(element, typed_element::TYPE)?.as_ref()));
    }
    // The transformation's walk has reported a dangling type.
    if sources.iter().any(|&(_, _, ty)| ty.is_some_and(|ty| !store.is_alive(ty))) {
        return Ok(None);
    }
    let elements: Vec<(Uuid, Obj)> = sources.iter().map(|&(uuid, element, _)| (uuid, element)).collect();
    let present: Vec<Obj> = sources.iter().filter_map(|&(_, _, ty)| ty).collect();
    if present.is_empty() {
        return Ok(Some(ResultType::Absent));
    }
    // The types with a rewrite, compared as their results, apart from those without one yet.
    let (mut known, mut distinct, mut missing) = (Vec::new(), BTreeSet::new(), false);
    for &ty in &present {
        match transformed.rewrites.get(&store.uuid(ty)?) {
            Some(target) => {
                known.push(ty);
                distinct.insert(target.clone());
            }
            None => missing = true,
        }
    }
    if distinct.len() == 1 && !missing && present.len() == sources.len() {
        return Ok(distinct.into_iter().next().map(ResultType::Resolved));
    }
    let family = |ty: &Obj| store.class_of(*ty).is_ok_and(|c| [CLASS, DATA_TYPE].iter().any(|&f| store.universe().conforms(c, TypeRef::Class(f))));
    if distinct.len() > 1 && !(known.iter().all(family) && common_supertype(store, &known, keyed, evaluation)?) {
        find(store, Rule::GeneralC6, FindingStatus::Violation, &elements, evaluation);
        return Ok(None);
    }
    find(store, Rule::GeneralC6, FindingStatus::Unresolved, &elements, evaluation);
    let alternatives = sources.iter().map(|&(uuid, _, ty)| Ok((uuid, ty.map(|ty| store.uuid(ty)).transpose()?)));
    Ok(Some(ResultType::Unresolved(alternatives.collect::<Result<_, MatchingError>>()?)))
}

/// Each result's sources, by UUID, with the result's key and the result.
pub(super) fn keyed(graph: &Contributions) -> BTreeMap<Uuid, (&Arc<LocalKey>, &Matched)> {
    let mut keyed = BTreeMap::new();
    for (result, key) in graph.matched.iter().zip(&graph.keys) {
        keyed.extend(key.iter().flat_map(|key| result.receiving.iter().chain(&result.merged).map(move |&uuid| (uuid, (key, result)))));
    }
    keyed
}

/// Whether the classifiers `types` have a common supertype: the sets of each of them with every
/// classifier above it ([`above`]) meet.
fn common_supertype(
    store: &Store,
    types: &[Obj],
    keyed: &BTreeMap<Uuid, (&Arc<LocalKey>, &Matched)>,
    evaluation: &mut Evaluation<'_>,
) -> Result<bool, MatchingError> {
    let mut common: Option<BTreeSet<Target>> = None;
    for &ty in types {
        let above = above(store, ty, keyed, evaluation)?;
        common = Some(match common {
            Some(common) => common.intersection(&above).cloned().collect(),
            None => above,
        });
    }
    Ok(common.is_some_and(|common| !common.is_empty()))
}

/// The classifier `ty` with every classifier above it in the results, each compared as its result,
/// or as itself when it is no result's source. A result has the generalizations of all its sources
/// (T3), so the other sources of a result reached are followed too, once a walk. Each classifier's
/// generalizations are read once, at one unit, and each generalization or other source followed,
/// to a classifier seen or not, costs one more.
pub(super) fn above(
    store: &Store,
    ty: Obj,
    keyed: &BTreeMap<Uuid, (&Arc<LocalKey>, &Matched)>,
    evaluation: &mut Evaluation<'_>,
) -> Result<BTreeSet<Target>, MatchingError> {
    let (mut seen, mut work, mut above) = (BTreeSet::new(), vec![ty], BTreeSet::new());
    seen.insert(ty);
    while let Some(at) = work.pop() {
        evaluation.spend(1)?;
        let uuid = store.uuid(at)?;
        let mut next = generals(store, at);
        if let Some(&(key, result)) = keyed.get(&uuid) {
            // A result's other sources are followed once, from the first of them the walk reaches.
            if above.insert(Target::Result(Arc::clone(key))) {
                for &source in result.receiving.iter().chain(&result.merged).filter(|&&source| source != uuid) {
                    next.push(store.by_uuid(source).ok_or(MatchingError::Unknown(source))?);
                }
            }
        } else {
            above.insert(Target::Authored(uuid));
        }
        for general in next {
            evaluation.spend(1)?;
            if seen.insert(general) {
                work.push(general);
            }
        }
    }
    Ok(above)
}

/// Records `rule` with `status` about `elements`, each by its display path.
fn find(store: &Store, rule: Rule, status: FindingStatus, elements: &[(Uuid, Obj)], evaluation: &mut Evaluation<'_>) {
    let paths = elements.iter().map(|&(_, element)| path_of(store, element).into()).collect();
    evaluation.find(rule, status, elements.iter().map(|&(uuid, _)| uuid).collect(), paths);
}
