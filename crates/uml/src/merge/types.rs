use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Obj, Store, TypeRef, Uuid};

use super::contributions::Contributions;
use super::general::path;
use super::matching::{Matched, MatchingError};
use super::transformations::{Target, Transformed};
use super::{Evaluation, Rule};
use crate::effective::LocalKey;
use crate::findings::FindingStatus;
use crate::relations::generals;
use crate::{CLASS, DATA_TYPE, TYPED_ELEMENT, typed_element};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultType {
    Absent,
    Resolved(Target),
    Unresolved(Box<[(Uuid, Option<Uuid>)]>),
}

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
    if sources.iter().any(|&(_, _, ty)| ty.is_some_and(|ty| !store.is_alive(ty))) {
        return Ok(None);
    }
    let elements: Vec<(Uuid, Obj)> = sources.iter().map(|&(uuid, element, _)| (uuid, element)).collect();
    let present: Vec<Obj> = sources.iter().filter_map(|&(_, _, ty)| ty).collect();
    if present.is_empty() {
        return Ok(Some(ResultType::Absent));
    }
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

pub(super) fn keyed(graph: &Contributions) -> BTreeMap<Uuid, (&Arc<LocalKey>, &Matched)> {
    let mut keyed = BTreeMap::new();
    for (result, key) in graph.matched.iter().zip(&graph.keys) {
        keyed.extend(key.iter().flat_map(|key| result.receiving.iter().chain(&result.merged).map(move |&uuid| (uuid, (key, result)))));
    }
    keyed
}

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

fn find(store: &Store, rule: Rule, status: FindingStatus, elements: &[(Uuid, Obj)], evaluation: &mut Evaluation<'_>) {
    let paths = elements.iter().map(|&(_, element)| path(store, element).into()).collect();
    evaluation.find(rule, status, elements.iter().map(|&(uuid, _)| uuid).collect(), paths);
}
