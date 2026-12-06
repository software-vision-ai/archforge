//! The contribution graph of a package merge: what each result of a receiving package's merges is
//! made of, and the merges each contribution comes by (UML 2.5.1 §12.2.3.3; design, "UML audit
//! corrections", the merge diamond).
//!
//! A package merges what the packages it merges are after their own merges, so the receiving
//! package is matched ([`matching`](super::matching)) with every package it reaches through merges,
//! directly or through the packages those merge. Each package is reached once, however many routes
//! lead to it: when S and T both merge U and R merges S and T, U's elements are one contribution
//! each to R's results, entering by both of R's merges, and S's and T's own elements stay
//! contributions of their own. A merge that leads back to the receiving package brings it nothing
//! (a merge cycle is `merge.general.C1`'s, found where merges are added), and a package met again
//! is not walked again.
//!
//! Each result is keyed by the effective results' one structural key, [`LocalKey`], made in the
//! evaluation's key table ([`Evaluation::keys`]): an element's role, its metatype, its holder's key
//! and the UUIDs of every authored element it is made of. A package's results and a classifier's nested classifiers are elements, a classifier's other
//! members members, each keyed under the result that holds it. Operations come after every other
//! result, matched by their signatures ([`operations`](super::operations)), whose parameter types
//! are read as the results so far, each followed by its parameters, and then the ends of binary
//! associations, mapped by their types read the same way ([`associations`](super::associations)). Its
//! [`Provenance`] has one [`Contribution`] for each of those elements and each merge of the
//! receiving package it enters by (none for the receiving package's own), with its package (for a
//! merged one, the merged package its routes end at, however deep it holds it), the revision read
//! and its display path from the same snapshot, and one [`RouteEdge`] for each merge
//! on the way. The answer is the same in whatever order the merges and members are stored, added or
//! walked: everything is read in UUID order and the provenance is sorted. Each merge read, each
//! package walked and each contribution spends one unit of the evaluation's budget, and reaching
//! its cap fails the evaluation. Nothing in the store is changed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Invalid, Obj, Store, Uuid};

use super::classifiers::{conforms, role};
use super::matching::{Found, Matched, MatchingError, matched, merges};
use super::{Checking, Evaluation, associations, operations};
use crate::effective::{Contribution, Inspected, LocalKey, Provenance, RouteEdge, RouteKind, SourceRef};
use crate::limits::Budget;
use crate::{PACKAGE, package};

/// The contribution graph of one receiving package: its matching with every package it reaches
/// through merges, the receiving package first and each holder before what it holds; each result's
/// key, by the same index (none for the receiving package, the results' context and not one of
/// them); and the provenance, its contributions sorted by result, source and route, its route
/// edges by merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contributions {
    pub matched: Vec<Matched>,
    pub keys: Vec<Option<Arc<LocalKey>>>,
    pub provenance: Provenance,
}

/// The contribution graph of the merges of `receiving`, read at the evaluation's revision, which
/// each contribution carries. Findings of the matching go into `evaluation`, which every step
/// spends from.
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
    // Operations match by their signatures, whose parameter types are read as their results.
    for (result, sources) in operations::matched(store, &graph, &found, evaluation)? {
        add(store, &mut graph, (result, &sources), (&reached, &inspected), evaluation)?;
    }
    // A binary association's ends are mapped by their types, read as their results.
    for (result, sources) in associations::matched(store, &graph, &found, evaluation)? {
        add(store, &mut graph, (result, &sources), (&reached, &inspected), evaluation)?;
    }
    graph.provenance.contributions.sort_by(|a, b| (&a.result, a.source.source, a.source.route).cmp(&(&b.result, b.source.source, b.source.route)));
    Ok(graph)
}

/// The contribution graph of the merges `package` receives, as [`contributions`] gives it, read at
/// `inspected` on `budget`, whose cancel stops it: none for an element that is no package, or a
/// package that merges nothing. The rules' findings are dropped here; the checks give the status.
pub fn received(store: &Store, package: Obj, inspected: &Inspected, budget: &mut Budget<'_>) -> Result<Option<Contributions>, MatchingError> {
    if !receives(store, package)? {
        return Ok(None);
    }
    let mut evaluation = Evaluation::new(Checking::StoredModel, inspected.clone(), budget);
    Ok(Some(contributions(store, package, &mut evaluation)?))
}

/// Whether `package` is a package that holds a merge, whose merges have a contribution graph.
pub fn receives(store: &Store, package: Obj) -> Result<bool, Invalid> {
    Ok(conforms(store, store.class_of(package)?, PACKAGE) && !store.list(package, package::PACKAGE_MERGE)?.is_empty())
}

/// Adds `result` to `graph` with its key and a contribution for each of its sources, `found`, and
/// each merge of the receiving package it enters by, as `reached` gives them, read at `inspected`.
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
        // A receiving element is the package's own; a merged one enters by each merge of the
        // receiving package that reaches the merged package it was found in.
        let by: Vec<Option<Uuid>> = match found.top {
            None => vec![None],
            Some(top) => reached.get(&top).into_iter().flat_map(|(_, by)| by.iter().copied().map(Some)).collect(),
        };
        for route in by {
            evaluation.spend(1)?;
            // A merged source's routes end at the merged package it was found in, however deep.
            let package = found.top.unwrap_or(found.package);
            let source = SourceRef { source: found.source, package, inspected: inspected.clone(), route, path: found.path.clone() };
            graph.provenance.contributions.push(Contribution { result: Arc::clone(key), source });
        }
    }
    graph.keys.push(key);
    graph.matched.push(result);
    Ok(())
}

/// Every package `receiving` reaches through merges, by UUID, with the merges of `receiving` it is
/// reached by, sorted; and every merge on the way, sorted, each once. Each package's merges are
/// read once, and each package is walked once for each merge of `receiving`, at one unit.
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
        // A merge back into the receiving package is no route: it brings nothing.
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
