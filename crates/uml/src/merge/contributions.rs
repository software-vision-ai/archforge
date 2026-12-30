use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Invalid, Obj, Store, Uuid};

use super::classifiers::{conforms, role};
use super::matching::{Found, Matched, MatchingError, matched, merges};
use super::{Checking, Evaluation, associations, operations};
use crate::effective::{Contribution, Inspected, LocalKey, Provenance, RouteEdge, RouteKind, SourceRef};
use crate::limits::Budget;
use crate::{PACKAGE, package};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contributions {
    pub matched: Vec<Matched>,
    pub keys: Vec<Option<Arc<LocalKey>>>,
    pub provenance: Provenance,
}

pub fn contributions(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<Contributions, MatchingError> {
    let inspected = evaluation.inspected().clone();
    let (reached, routes) = reach(store, receiving, evaluation)?;
    let packages = reached.iter().map(|(&uuid, &(package, _))| (uuid, package)).collect();
    let mut graph =
        Contributions { matched: Vec::new(), keys: Vec::new(), provenance: Provenance { contributions: Vec::new(), routes, carriers: Vec::new() } };
    let mut found = Vec::new();
    for (result, sources) in matched(store, receiving, packages, evaluation)? {
        add(store, &mut graph, (result, &sources), (&reached, &inspected), evaluation)?;
        found.push(sources);
    }
    for (result, sources) in operations::matched(store, &graph, &found, evaluation)? {
        add(store, &mut graph, (result, &sources), (&reached, &inspected), evaluation)?;
    }
    for (result, sources) in associations::matched(store, &graph, &found, evaluation)? {
        add(store, &mut graph, (result, &sources), (&reached, &inspected), evaluation)?;
    }
    graph.provenance.contributions.sort_by(|a, b| (&a.result, a.source.source, a.source.route).cmp(&(&b.result, b.source.source, b.source.route)));
    Ok(graph)
}

pub fn received(store: &Store, package: Obj, inspected: &Inspected, budget: &mut Budget<'_>) -> Result<Option<Contributions>, MatchingError> {
    if !receives(store, package)? {
        return Ok(None);
    }
    let mut evaluation = Evaluation::new(Checking::StoredModel, inspected.clone(), budget);
    Ok(Some(contributions(store, package, &mut evaluation)?))
}

pub fn receives(store: &Store, package: Obj) -> Result<bool, Invalid> {
    Ok(conforms(store, store.class_of(package)?, PACKAGE) && !store.list(package, package::PACKAGE_MERGE)?.is_empty())
}

fn add(
    store: &Store,
    graph: &mut Contributions,
    (result, found): (Matched, &[Found]),
    (reached, inspected): (&BTreeMap<Uuid, (Obj, BTreeSet<Uuid>)>, &Inspected),
    evaluation: &mut Evaluation<'_>,
) -> Result<(), MatchingError> {
    let key = result.parent.and_then(|parent| Some((parent, graph.matched.get(parent)?))).map(|(parent, holder): (usize, &Matched)| {
        let sources = result.receiving.iter().chain(&result.merged).copied();
        let role = role(store, holder.metatype, result.metatype);
        evaluation.keys().key(role, result.metatype, graph.keys.get(parent).and_then(Option::as_ref), sources)
    });
    for (key, found) in key.iter().flat_map(|key| found.iter().map(move |found| (key, found))) {
        let by: Vec<Option<Uuid>> = match found.top {
            None => vec![None],
            Some(top) => reached.get(&top).into_iter().flat_map(|(_, by)| by.iter().copied().map(Some)).collect(),
        };
        for route in by {
            evaluation.spend(1)?;
            let package = found.top.unwrap_or(found.package);
            let source = SourceRef { source: found.source, package, inspected: inspected.clone(), route, path: found.path.clone() };
            graph.provenance.contributions.push(Contribution { result: Arc::clone(key), source });
        }
    }
    graph.keys.push(key);
    graph.matched.push(result);
    Ok(())
}

fn reach(
    store: &Store,
    receiving: Obj,
    evaluation: &mut Evaluation<'_>,
) -> Result<(BTreeMap<Uuid, (Obj, BTreeSet<Uuid>)>, Vec<RouteEdge>), MatchingError> {
    let root = store.uuid(receiving)?;
    let mut graph: BTreeMap<Uuid, (Obj, Vec<(Uuid, Uuid, Obj)>)> = BTreeMap::new();
    let mut work = vec![(root, receiving)];
    while let Some((uuid, package)) = work.pop() {
        if graph.contains_key(&uuid) {
            continue;
        }
        let out: Vec<_> = merges(store, package, evaluation)?.into_iter().filter(|&(_, to, _)| to != root).collect();
        work.extend(out.iter().map(|&(_, to, at)| (to, at)));
        graph.insert(uuid, (package, out));
    }
    let mut reached: BTreeMap<Uuid, (Obj, BTreeSet<Uuid>)> = BTreeMap::new();
    for &(entering, first, _) in graph.get(&root).map(|(_, out)| out.as_slice()).unwrap_or_default() {
        let (mut seen, mut walk) = (BTreeSet::new(), vec![first]);
        while let Some(uuid) = walk.pop() {
            let Some((package, out)) = graph.get(&uuid).filter(|_| seen.insert(uuid)) else { continue };
            evaluation.spend(1)?;
            reached.entry(uuid).or_insert_with(|| (*package, BTreeSet::new())).1.insert(entering);
            walk.extend(out.iter().map(|&(_, to, _)| to));
        }
    }
    let edges = graph
        .iter()
        .flat_map(|(&from, (_, out))| out.iter().map(move |&(merge, to, _)| RouteEdge { relationship: merge, kind: RouteKind::Merge, from, to }));
    let mut edges: Vec<RouteEdge> = edges.collect();
    edges.sort_unstable_by_key(|edge| edge.relationship);
    Ok((reached, edges))
}
