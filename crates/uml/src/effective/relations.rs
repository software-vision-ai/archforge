use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{ClassId, Obj, PropId, Uuid};

use super::merge::dangling;
use super::read::Reader;
use super::resolve::{ResolveError, package_path};
use super::{Contribution, EffectiveResult, End, Inspected, Keys, LocalKey, Origins, Record, Relationship, Role, RouteKind, SourceRef};
use crate::merge::contributions::Contributions;
use crate::{
    ASSOCIATION, CLASS, DEPENDENCY, ELEMENT_IMPORT, GENERALIZATION, INCLUDE, INTERFACE_REALIZATION, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PROPERTY,
    RELATIONSHIP, association, behaviored_classifier, classifier, dependency, element_import, generalization, include, interface_realization,
    namespace, package, package_import, package_merge, property, typed_element, use_case,
};

struct Made {
    key: Arc<LocalKey>,
    first: Uuid,
    names: Box<[Box<str>]>,
    owned: bool,
    merged: Option<(Arc<LocalKey>, Origins)>,
}

struct Entries {
    by_source: BTreeMap<Uuid, BTreeSet<(Option<Uuid>, Uuid)>>,
    by_package: BTreeMap<Uuid, BTreeSet<Option<Uuid>>>,
    kinds: BTreeMap<Uuid, RouteKind>,
}

pub(super) fn relationships(
    read: &mut Reader<'_, '_, '_>,
    package: Obj,
    (merges, keys): (Option<&Contributions>, &mut Keys),
    result: &mut EffectiveResult,
) -> Result<bool, ResolveError> {
    let own = read.uuid(package)?;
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
        let Some(graph) = key.as_ref().filter(|_| found.parent == Some(0) && read.conforms(found.metatype, RELATIONSHIP)) else { continue };
        let Some(&first) = found.receiving.first().or(found.merged.first()) else { continue };
        let sources = found.receiving.iter().chain(&found.merged).copied();
        seen.extend(sources.clone());
        let origins = Origins { local: !found.receiving.is_empty(), imported: false, merged: !found.merged.is_empty() };
        let (key, names) = (keys.key(Role::Relationship, found.metatype, None, sources), found.name.iter().cloned().collect());
        made.push(Made { key, first, names, owned: true, merged: Some((Arc::clone(graph), origins)) });
    }
    let mut found: Vec<(Obj, bool)> = read.list(package, package::PACKAGED_ELEMENT)?.into_iter().map(|r| (r, true)).collect();
    for &source in records.keys() {
        let Some(element) = read.by_uuid(source)? else { continue };
        found.extend(Some(element).filter(|&e| read.class_of(e).is_ok_and(|class| read.conforms(class, ASSOCIATION))).map(|e| (e, false)));
        found.extend(touching(read, element)?.into_iter().map(|r| (r, false)));
    }
    for (r, owned) in found {
        let (uuid, class) = (read.uuid(r)?, read.class_of(r)?);
        if !read.conforms(class, RELATIONSHIP) || entries.kinds.contains_key(&uuid) || !seen.insert(uuid) {
            continue;
        }
        let names = [read.name(r)?].into_iter().filter(|n| !n.is_empty()).collect();
        made.push(Made { key: keys.key(Role::Relationship, class, None, [uuid]), first: uuid, names, owned, merged: None });
    }
    made.sort_by(|a, b| a.key.cmp(&b.key));
    let (mut members, mut held) = (Vec::new(), false);
    let at = |end: Uuid| records.get(&end).filter(|keys| keys.len() == 1).and_then(|keys| keys.first());
    for made in made {
        let Some(r) = read.by_uuid(made.first)? else { continue };
        if made.merged.is_none() && read.conforms(made.key.metatype(), ASSOCIATION) {
            let kept = made.owned || records.contains_key(&made.first);
            dangling_ends(read, r, (kept, |end| at(end).is_some()), &result.header.context.inspected)?;
        }
        let ends = ends(read, r, made.key.metatype())?
            .map(|ends| ends.into_iter().map(|end| at(end).map_or(End::Outside(end), |key| End::Result(Arc::clone(key)))).collect::<Box<[End]>>());
        let drawn = ends.as_ref().is_some_and(|ends| ends.iter().all(|end| matches!(end, End::Result(_))));
        let member = !drawn && made.owned && !read.conforms(made.key.metatype(), CLASS);
        let touches = ends.as_ref().is_some_and(|ends| ends.iter().any(|end| matches!(end, End::Result(_))));
        if !drawn && !member && !touches {
            continue;
        }
        held |= made.merged.is_some();
        let (origins, sources) = contribute(read, (own, &result.header.context.inspected), &made, &entries, merges)?;
        read.spend(sources.len())?;
        result.provenance.contributions.extend(sources.into_iter().map(|source| Contribution { result: Arc::clone(&made.key), source }));
        if made.merged.as_ref().is_some_and(|(_, origins)| origins.merged) {
            for &edge in merges.iter().flat_map(|graph| &graph.provenance.routes) {
                if entries.kinds.insert(edge.relationship, edge.kind).is_none() {
                    read.spend(1)?;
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

fn touching(read: &mut Reader<'_, '_, '_>, element: Obj) -> Result<Vec<Obj>, ResolveError> {
    let mut found = Vec::new();
    for (by, prop) in read.referrers(element)? {
        let class = read.class_of(by)?;
        if read.conforms(class, RELATIONSHIP) {
            found.push(by);
        } else if prop == typed_element::TYPE && read.conforms(class, PROPERTY) {
            let association = read.reference(by, property::ASSOCIATION)?;
            found.extend(if association.is_some() { association } else { read.reference(by, property::OWNING_ASSOCIATION)? });
        }
    }
    let class = read.class_of(element)?;
    let held = [classifier::GENERALIZATION, behaviored_classifier::INTERFACE_REALIZATION, namespace::PACKAGE_IMPORT, namespace::ELEMENT_IMPORT];
    for prop in held.into_iter().chain([package::PACKAGE_MERGE, use_case::INCLUDE]) {
        if read.has(class, prop) {
            found.extend(read.list(element, prop)?);
        }
    }
    found.retain(|&r| read.is_alive(r));
    Ok(found)
}

fn ends(read: &mut Reader<'_, '_, '_>, r: Obj, class: ClassId) -> Result<Option<Vec<Uuid>>, ResolveError> {
    let ends = if read.conforms(class, ASSOCIATION) {
        let mut types = Vec::new();
        for end in read.list(r, association::MEMBER_END)? {
            types.push(read.reference(end, typed_element::TYPE)?);
        }
        types.into_iter().collect::<Option<Vec<Obj>>>().filter(|types| types.len() >= 2)
    } else if class == GENERALIZATION {
        let holder = read.container(r)?.map(|(holder, _)| holder);
        holder.zip(read.reference(r, generalization::GENERAL)?).map(|(specific, general)| vec![specific, general])
    } else if class == INTERFACE_REALIZATION {
        let ends = read.reference(r, interface_realization::IMPLEMENTING_CLASSIFIER)?.zip(read.reference(r, interface_realization::CONTRACT)?);
        ends.map(|(implementing, contract)| vec![implementing, contract])
    } else if read.conforms(class, DEPENDENCY) {
        let (clients, suppliers) = (read.list(r, dependency::CLIENT)?, read.list(r, dependency::SUPPLIER)?);
        Some([clients.as_slice(), &suppliers].concat()).filter(|_| !clients.is_empty() && !suppliers.is_empty())
    } else {
        let target: PropId = match class {
            c if c == PACKAGE_IMPORT => package_import::IMPORTED_PACKAGE,
            c if c == ELEMENT_IMPORT => element_import::IMPORTED_ELEMENT,
            c if c == PACKAGE_MERGE => package_merge::MERGED_PACKAGE,
            c if c == INCLUDE => include::ADDITION,
            _ => return Ok(None),
        };
        let holder = read.container(r)?.map(|(holder, _)| holder);
        holder.zip(read.reference(r, target)?).map(|(from, to)| vec![from, to])
    };
    let ends = ends.filter(|ends| ends.iter().all(|&end| read.is_alive(end)));
    Ok(ends.map(|ends| ends.into_iter().map(|end| read.uuid(end)).collect()).transpose()?)
}

fn dangling_ends(
    read: &mut Reader<'_, '_, '_>,
    r: Obj,
    (kept, at): (bool, impl Fn(Uuid) -> bool),
    inspected: &Inspected,
) -> Result<(), ResolveError> {
    let (mut gone, mut touches, mut untyped) = (Vec::new(), false, false);
    for end in read.list(r, association::MEMBER_END)? {
        match read.reference(end, typed_element::TYPE)? {
            Some(ty) if !read.is_alive(ty) => gone.push(end),
            Some(ty) => touches |= at(read.uuid(ty)?),
            None => untyped = true,
        }
    }
    if gone.is_empty() || !(kept || (touches && !untyped)) {
        return Ok(());
    }
    let mut found = Vec::new();
    for end in gone {
        found.push(dangling(read.uuid(end)?, &package_path(read, end)?, inspected));
    }
    Err(ResolveError::DanglingType(found.into()))
}

fn contribute(
    read: &mut Reader<'_, '_, '_>,
    (own, inspected): (Uuid, &Inspected),
    made: &Made,
    entries: &Entries,
    merges: Option<&Contributions>,
) -> Result<(Origins, Vec<SourceRef>), ResolveError> {
    if let (Some((key, origins)), Some(graph)) = (&made.merged, merges) {
        let all = &graph.provenance.contributions;
        let mine = all.get(all.partition_point(|c| c.result < *key)..).unwrap_or_default().iter().take_while(|c| c.result == *key);
        return Ok((*origins, mine.map(|c| c.source.clone()).collect()));
    }
    let (mut origins, mut sources) = (Origins::default(), Vec::new());
    for &source in made.key.sources() {
        let Some(r) = read.by_uuid(source)? else { continue };
        let path = package_path(read, r)?;
        let (routes, known) = entering(read, r, own, entries)?;
        for (route, package) in routes {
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

fn entering(read: &mut Reader<'_, '_, '_>, r: Obj, own: Uuid, entries: &Entries) -> Result<(Vec<(Option<Uuid>, Uuid)>, bool), ResolveError> {
    let (mut at, mut last) = (read.container(r)?.map(|(holder, _)| holder), read.uuid(r)?);
    while let Some(holder) = at {
        last = read.uuid(holder)?;
        if last == own {
            return Ok((vec![(None, own)], true));
        }
        if let Some(routes) = entries.by_source.get(&last) {
            return Ok((routes.iter().copied().collect(), true));
        }
        if read.conforms(read.class_of(holder)?, PACKAGE) {
            let routes = entries.by_package.get(&last);
            return Ok(routes.map_or_else(|| (vec![(None, last)], false), |routes| (routes.iter().map(|&route| (route, last)).collect(), true)));
        }
        at = read.container(holder)?.map(|(holder, _)| holder);
    }
    Ok((vec![(None, last)], false))
}
