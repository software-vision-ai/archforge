//! The relationships of an effective result (398-F): the associations, generalizations,
//! dependencies (interface realizations among them), imports and merges that touch it, each with its
//! ends as the records they are and every authored relationship it is made of.
//!
//! A relationship is read when the receiving package owns it, as its own or as its merges' result,
//! or when it touches an element record: an end at one of the record's sources, or held by one (a
//! classifier's generalizations and realizations, a nested package's imports and merges). The
//! imports and merges the result's routes follow are its provenance, not relationships of it. The
//! merges' result of matching relationships (by name and metatype) is one relationship made of them
//! all; any other is made of itself. Its ends are those of its first source, the receiving one
//! (the lowest merged one when there is none), never the one whose UUID sorts first in its key, so
//! a combined relationship keeps the receiving package's direction. Each end is the one element
//! record its authored element is a source of, so an end at a merged element is the merge's result.
//!
//! Every end a record: a [`Relationship`], drawn. An end outside, and the receiving package owns
//! it: a generic read-only member (design, "Semantic resolution and rule coverage"), a [`Record`]
//! among the elements under the same key, its metatype in it, with its names, the package's path and
//! its sources, never a line or only a count; an association class is an element already, so it is
//! not a member twice. Any other with an end outside: a [`Relationship`] with that [`End::Outside`],
//! not drawn, so it is listed on the records it touches and counted, and no card is made for what is
//! outside. One whose ends cannot all be read (an end with no type, a kind whose ends are not read
//! here) relates nothing to draw: the package's own is a generic member, any other is left out. A
//! result of the package's merges is its own, whichever merged package owns its sources. An
//! association with an end whose type is no element fails the result that keeps it, the integrity
//! error `merge.integrity.dangling-type` (398-E2), never read as an end with no type: a merges'
//! result with every one their check found in any of its sources, any other the result would keep
//! were the type live (the package's own, an association class held as a record, or every end typed
//! and a live one at one record) with its own; one left out fails nothing.
//!
//! Each source contributes as it enters the result. A merges' result's sources contribute as the
//! contribution graph has them, a merged one by each merge it enters by. Any other enters as what
//! holds it does: the element record its owner is a source of, by that source's routes, or the
//! package holding it, the receiving package by none, another by the routes of the records whose
//! routes end at it, and a package with none of them by none and with no origin. The origins
//! follow the routes: none is local, an import's imported, a merge's merged.
//!
//! The answer does not depend on the order the store holds things in: each relationship is read
//! once and the records are sorted by key. Each relationship and each reference read, each level
//! walked up and each contribution spends a unit of the request's budget.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{ClassId, Obj, Store, Uuid, Value};

use super::merge::dangling;
use super::resolve::{ResolveError, name, package_path};
use super::{Contribution, EffectiveResult, End, Inspected, Keys, LocalKey, Origins, Record, Relationship, Role, RouteKind, SourceRef};
use crate::limits::Budget;
use crate::merge::classifiers::conforms;
use crate::merge::contributions::Contributions;
use crate::{
    ASSOCIATION, CLASS, DEPENDENCY, ELEMENT_IMPORT, GENERALIZATION, INTERFACE_REALIZATION, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PROPERTY,
    RELATIONSHIP, association, behaviored_classifier, classifier, dependency, element_import, generalization, interface_realization, namespace,
    package, package_import, package_merge, property, typed_element,
};

/// A relationship to resolve: its key; the authored relationship its ends are read from; its names;
/// whether the receiving package owns it, as its own or as its merges' result, whichever merged
/// package owns its sources, so it is kept whatever its ends touch; and, for a result of its
/// merges, the graph's key and its origins. One the package does not own was found touching a
/// record.
struct Made {
    key: Arc<LocalKey>,
    first: Uuid,
    names: Box<[Box<str>]>,
    owned: bool,
    merged: Option<(Arc<LocalKey>, Origins)>,
}

/// The routes each source and package enters by, read off the records' contributions: a source of
/// an element record by that record's, and a package by those of every record whose routes end
/// there; and the kind of each route edge.
struct Entries {
    by_source: BTreeMap<Uuid, BTreeSet<(Option<Uuid>, Uuid)>>,
    by_package: BTreeMap<Uuid, BTreeSet<Option<Uuid>>>,
    kinds: BTreeMap<Uuid, RouteKind>,
}

/// Adds the relationships that touch `result`, resolved over `store` for `package`, which receives
/// the merges `merges`, as the module says, their keys made in `keys`, each step spending from
/// `budget`; whether it holds one of their results.
pub(super) fn relationships(
    store: &Store,
    package: Obj,
    (merges, keys): (Option<&Contributions>, &mut Keys),
    result: &mut EffectiveResult,
    budget: &mut Budget<'_>,
) -> Result<bool, ResolveError> {
    let own = store.uuid(package)?;
    let mut records: BTreeMap<Uuid, Vec<Arc<LocalKey>>> = BTreeMap::new();
    for key in result.elements.iter().map(|e| &e.key) {
        key.sources().iter().for_each(|&source| records.entry(source).or_default().push(Arc::clone(key)));
    }
    let mut entries = Entries { by_source: BTreeMap::new(), by_package: BTreeMap::new(), kinds: BTreeMap::new() };
    for c in &result.provenance.contributions {
        if c.result.role() == Role::Element {
            entries.by_source.entry(c.source.source).or_default().insert((c.source.route, c.source.package));
        }
        entries.by_package.entry(c.source.package).or_default().insert(c.source.route);
    }
    entries.kinds = result.provenance.routes.iter().map(|edge| (edge.relationship, edge.kind)).collect();
    let (mut made, mut seen) = (Vec::new(), BTreeSet::new());
    for (found, key) in merges.iter().flat_map(|graph| graph.matched.iter().zip(&graph.keys)) {
        let Some(graph) = key.as_ref().filter(|_| found.parent == Some(0) && conforms(store, found.metatype, RELATIONSHIP)) else { continue };
        let Some(&first) = found.receiving.first().or(found.merged.first()) else { continue };
        budget.tick(1)?;
        let sources = found.receiving.iter().chain(&found.merged).copied();
        seen.extend(sources.clone());
        let origins = Origins { local: !found.receiving.is_empty(), imported: false, merged: !found.merged.is_empty() };
        let (key, names) = (keys.key(Role::Relationship, found.metatype, None, sources), found.name.iter().cloned().collect());
        made.push(Made { key, first, names, owned: true, merged: Some((Arc::clone(graph), origins)) });
    }
    let owned = store.list(package, package::PACKAGED_ELEMENT)?.into_iter().filter_map(|v| v.as_ref()).map(|r| (r, true));
    let mut found: Vec<(Obj, bool)> = owned.collect();
    for &source in records.keys() {
        let Some(element) = store.by_uuid(source) else { continue };
        // An association class held as a record is kept whatever its ends touch.
        found.extend(Some(element).filter(|&e| store.class_of(e).is_ok_and(|class| conforms(store, class, ASSOCIATION))).map(|e| (e, false)));
        found.extend(touching(store, element, budget)?.into_iter().map(|r| (r, false)));
    }
    for (r, owned) in found {
        let (uuid, class) = (store.uuid(r)?, store.class_of(r)?);
        if !conforms(store, class, RELATIONSHIP) || entries.kinds.contains_key(&uuid) || !seen.insert(uuid) {
            continue;
        }
        budget.tick(1)?;
        let names = [name(store, r)?].into_iter().filter(|n| !n.is_empty()).collect();
        made.push(Made { key: keys.key(Role::Relationship, class, None, [uuid]), first: uuid, names, owned, merged: None });
    }
    made.sort_by(|a, b| a.key.cmp(&b.key));
    let (mut members, mut held) = (Vec::new(), false);
    let at = |end: Uuid| records.get(&end).filter(|keys| keys.len() == 1).and_then(|keys| keys.first());
    for made in made {
        let Some(r) = store.by_uuid(made.first) else { continue };
        if made.merged.is_none() && conforms(store, made.key.metatype(), ASSOCIATION) {
            let kept = made.owned || records.contains_key(&made.first);
            dangling_ends(store, r, (kept, |end| at(end).is_some()), &result.header.context.inspected, budget)?;
        }
        let ends = ends(store, r, made.key.metatype())?
            .map(|ends| ends.into_iter().map(|end| at(end).map_or(End::Outside(end), |key| End::Result(Arc::clone(key)))).collect::<Box<[End]>>());
        let drawn = ends.as_ref().is_some_and(|ends| ends.iter().all(|end| matches!(end, End::Result(_))));
        let member = !drawn && made.owned && !conforms(store, made.key.metatype(), CLASS);
        let touches = ends.as_ref().is_some_and(|ends| ends.iter().any(|end| matches!(end, End::Result(_))));
        if !drawn && !member && !touches {
            continue;
        }
        held |= made.merged.is_some();
        let (origins, sources) = contribute(store, (own, &result.header.context.inspected), &made, &entries, merges, budget)?;
        result.provenance.contributions.extend(sources.into_iter().map(|source| Contribution { result: Arc::clone(&made.key), source }));
        // A merged source enters by the merges' edges, which its sources page.
        if made.merged.as_ref().is_some_and(|(_, origins)| origins.merged) {
            for &edge in merges.iter().flat_map(|graph| &graph.provenance.routes) {
                if entries.kinds.insert(edge.relationship, edge.kind).is_none() {
                    budget.tick(1)?;
                    result.provenance.routes.push(edge);
                }
            }
        }
        match ends {
            Some(ends) if !member => result.relationships.push(Relationship { key: made.key, ends, origins }),
            _ => members.push(Record { key: made.key, names: made.names, path: result.header.path.clone(), origins, ty: None }),
        }
    }
    result.elements.extend(members);
    Ok(held)
}

/// The relationships that touch `element`, as the module says: those with an end at it, through an
/// association's end typed by it included, and those it holds. Each reference to it and each
/// relationship it holds spends a unit of `budget`.
fn touching(store: &Store, element: Obj, budget: &mut Budget<'_>) -> Result<Vec<Obj>, ResolveError> {
    let referrers = store.referrers(element);
    budget.tick(u64::try_from(referrers.len()).unwrap_or(u64::MAX))?;
    let mut found = Vec::new();
    for (by, prop) in referrers {
        let class = store.class_of(by)?;
        if conforms(store, class, RELATIONSHIP) {
            found.push(by);
        } else if prop == typed_element::TYPE && conforms(store, class, PROPERTY) {
            let owner = store.container(by)?.filter(|&(_, held)| held == association::OWNED_END).map(|(owner, _)| owner);
            found.extend(store.get(by, property::ASSOCIATION)?.as_ref().or(owner));
        }
    }
    let class = store.class_of(element)?;
    let held = [classifier::GENERALIZATION, behaviored_classifier::INTERFACE_REALIZATION, namespace::PACKAGE_IMPORT, namespace::ELEMENT_IMPORT];
    for prop in held.into_iter().chain([package::PACKAGE_MERGE]).filter(|&prop| store.universe().has(class, prop)) {
        let list = store.list(element, prop)?;
        budget.tick(u64::try_from(list.len()).unwrap_or(u64::MAX))?;
        found.extend(list.iter().filter_map(Value::as_ref));
    }
    found.retain(|&r| store.is_alive(r));
    Ok(found)
}

/// The UUIDs of the elements at the ends of the relationship `r` of the metaclass `class`, in its
/// own order; none when they cannot all be read.
fn ends(store: &Store, r: Obj, class: ClassId) -> Result<Option<Vec<Uuid>>, ResolveError> {
    let one = |prop| -> Result<Option<Obj>, ResolveError> { Ok(store.get(r, prop)?.as_ref()) };
    let all = |prop| -> Result<Vec<Obj>, ResolveError> { Ok(store.list(r, prop)?.iter().filter_map(Value::as_ref).collect()) };
    let holder = store.container(r)?.map(|(holder, _)| holder);
    let ends = if conforms(store, class, ASSOCIATION) {
        let types: Result<Vec<Option<Obj>>, ResolveError> =
            all(association::MEMBER_END)?.into_iter().map(|end| Ok(store.get(end, typed_element::TYPE)?.as_ref())).collect();
        types?.into_iter().collect::<Option<Vec<Obj>>>().filter(|types| types.len() >= 2)
    } else if class == GENERALIZATION {
        holder.zip(one(generalization::GENERAL)?).map(|(specific, general)| vec![specific, general])
    } else if class == INTERFACE_REALIZATION {
        let ends = one(interface_realization::IMPLEMENTING_CLASSIFIER)?.zip(one(interface_realization::CONTRACT)?);
        ends.map(|(implementing, contract)| vec![implementing, contract])
    } else if conforms(store, class, DEPENDENCY) {
        let (clients, suppliers) = (all(dependency::CLIENT)?, all(dependency::SUPPLIER)?);
        Some([clients.as_slice(), &suppliers].concat()).filter(|_| !clients.is_empty() && !suppliers.is_empty())
    } else {
        let target = match class {
            c if c == PACKAGE_IMPORT => package_import::IMPORTED_PACKAGE,
            c if c == ELEMENT_IMPORT => element_import::IMPORTED_ELEMENT,
            c if c == PACKAGE_MERGE => package_merge::MERGED_PACKAGE,
            _ => return Ok(None),
        };
        holder.zip(one(target)?).map(|(from, to)| vec![from, to])
    };
    let ends = ends.filter(|ends| ends.iter().all(|&end| store.is_alive(end)));
    Ok(ends.map(|ends| ends.into_iter().map(|end| store.uuid(end)).collect()).transpose()?)
}

/// Fails when an end of the association `r` has a type that is no element and the result would keep
/// `r` were that type live: it is `kept` whatever its ends touch, as the package's own or an
/// association class held as a record, or every end has a type and `at` says a live one is at one
/// record. The integrity error about each such end, at its display path read on
/// `budget`, a unit each end read, at `inspected`, as a record's own dangling type is (398-E2).
/// An end with no type is never dangling: it relates nothing to draw.
fn dangling_ends(
    store: &Store,
    r: Obj,
    (kept, at): (bool, impl Fn(Uuid) -> bool),
    inspected: &Inspected,
    budget: &mut Budget<'_>,
) -> Result<(), ResolveError> {
    let (mut gone, mut touches, mut untyped) = (Vec::new(), false, false);
    for end in store.list(r, association::MEMBER_END)?.iter().filter_map(Value::as_ref) {
        budget.tick(1)?;
        match store.get(end, typed_element::TYPE)?.as_ref() {
            Some(ty) if !store.is_alive(ty) => gone.push(end),
            Some(ty) => touches |= at(store.uuid(ty)?),
            None => untyped = true,
        }
    }
    if gone.is_empty() || !(kept || (touches && !untyped)) {
        return Ok(());
    }
    let found: Result<Vec<_>, ResolveError> =
        gone.into_iter().map(|end| Ok(dangling(store.uuid(end)?, &package_path(store, end, budget)?, inspected))).collect();
    Err(ResolveError::DanglingType(found?.into()))
}

/// The origins of `made` and each of its sources' contributions, as the module says, read at
/// `inspected` for the receiving package `own`: a merges' result's from the graph `merges`, any
/// other's as what holds it enters by `entries`. Each contribution spends a unit of `budget`.
fn contribute(
    store: &Store,
    (own, inspected): (Uuid, &Inspected),
    made: &Made,
    entries: &Entries,
    merges: Option<&Contributions>,
    budget: &mut Budget<'_>,
) -> Result<(Origins, Vec<SourceRef>), ResolveError> {
    if let (Some((key, origins)), Some(graph)) = (&made.merged, merges) {
        let all = &graph.provenance.contributions;
        let mine = all.get(all.partition_point(|c| c.result < *key)..).unwrap_or_default().iter().take_while(|c| c.result == *key);
        let sources: Vec<SourceRef> = mine.map(|c| c.source.clone()).collect();
        budget.tick(u64::try_from(sources.len()).unwrap_or(u64::MAX))?;
        return Ok((*origins, sources));
    }
    let (mut origins, mut sources) = (Origins::default(), Vec::new());
    for &source in made.key.sources() {
        let Some(r) = store.by_uuid(source) else { continue };
        let path = package_path(store, r, budget)?;
        let (routes, known) = entering(store, r, own, entries, budget)?;
        for (route, package) in routes {
            budget.tick(1)?;
            match route.map(|route| entries.kinds.get(&route)) {
                None => origins.local |= known,
                Some(Some(RouteKind::Import)) => origins.imported = true,
                Some(Some(RouteKind::Merge)) => origins.merged = true,
                Some(None) => {}
            }
            sources.push(SourceRef { source, package, inspected: inspected.clone(), route, path: path.clone() });
        }
    }
    Ok((origins, sources))
}

/// The routes by which the authored relationship `r` enters, each with the package it ends at, as
/// what holds it does (the module says how), and whether that holder is known to the result: false
/// for a package none of whose records enter it, which holds `r` by no route. Each level walked up
/// spends a unit of `budget`.
fn entering(store: &Store, r: Obj, own: Uuid, entries: &Entries, budget: &mut Budget<'_>) -> Result<(Vec<(Option<Uuid>, Uuid)>, bool), ResolveError> {
    let (mut at, mut last) = (store.container(r)?.map(|(holder, _)| holder), store.uuid(r)?);
    while let Some(holder) = at {
        budget.tick(1)?;
        last = store.uuid(holder)?;
        if last == own {
            return Ok((vec![(None, own)], true));
        }
        if let Some(routes) = entries.by_source.get(&last) {
            return Ok((routes.iter().copied().collect(), true));
        }
        if conforms(store, store.class_of(holder)?, PACKAGE) {
            let routes = entries.by_package.get(&last);
            return Ok(routes.map_or_else(|| (vec![(None, last)], false), |routes| (routes.iter().map(|&route| (route, last)).collect(), true)));
        }
        at = store.container(holder)?.map(|(holder, _)| holder);
    }
    Ok((vec![(None, last)], false))
}
