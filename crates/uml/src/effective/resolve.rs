use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid};

use super::merge::{Checked, authored, checked, conclude, conflicting, unsettled};
use super::read::Reader;
use super::{
    Carriers, Completeness, Contribution, EffectiveResult, Header, Keys, LocalKey, Origins, Path, Provenance, Record, ResultContext, Role, RouteEdge,
    SourceRef, Status,
};
use crate::findings::Finding;
use crate::import_findings::of_members;
use crate::imports::{CandidatesError, Unresolved, members_reached};
use crate::limits::{Budget, LimitReached, Limits, Resource, Stopped};
use crate::merge::contributions::Contributions;
use crate::merge::matching::MatchingError;
use crate::merge::types::ResultType;
use crate::{CLASS, NAMESPACE, PACKAGE, RELATIONSHIP, namespace, package, property};

#[derive(Debug, Clone, PartialEq)]
pub enum ResolveError {
    NoPackage(Uuid),
    Stopped(Stopped),
    Store(Invalid),
    UnresolvedNamespaceResolution(Box<[Unresolved]>),
    Unknown(Uuid),
    DanglingType(Box<[Finding]>),
}

impl From<Stopped> for ResolveError {
    fn from(stopped: Stopped) -> Self {
        ResolveError::Stopped(stopped)
    }
}

impl From<LimitReached> for ResolveError {
    fn from(limit: LimitReached) -> Self {
        ResolveError::Stopped(Stopped::Limit(limit))
    }
}

impl From<Invalid> for ResolveError {
    fn from(invalid: Invalid) -> Self {
        ResolveError::Store(invalid)
    }
}

impl From<CandidatesError> for ResolveError {
    fn from(error: CandidatesError) -> Self {
        match error {
            CandidatesError::Limit(limit) => limit.into(),
            CandidatesError::Cancelled => ResolveError::Stopped(Stopped::Cancelled),
            CandidatesError::Store(invalid) => ResolveError::Store(invalid),
            CandidatesError::Unknown(uuid) => ResolveError::Unknown(uuid),
        }
    }
}

impl From<MatchingError> for ResolveError {
    fn from(error: MatchingError) -> Self {
        CandidatesError::from(error).into()
    }
}

struct Entry {
    origins: Origins,
    sources: Arc<[(Option<Uuid>, Uuid)]>,
    carrying: Arc<[usize]>,
    merges: Option<(usize, Arc<[(Option<Uuid>, Uuid)]>)>,
}

#[derive(Clone)]
struct Holder {
    element: Obj,
    class: ClassId,
    key: Option<Arc<LocalKey>>,
    path: Path,
    from: Path,
    level: u64,
    entry: Arc<Entry>,
}

struct Merges {
    package: Uuid,
    graph: Contributions,
    checked: Checked,
    at: BTreeMap<Uuid, usize>,
    edges: Option<Arc<[usize]>>,
    done: BTreeSet<usize>,
    open: BTreeMap<usize, Holder>,
}

struct Build<'a> {
    ctx: &'a ResultContext,
    limits: &'a Limits,
    result: EffectiveResult,
    keys: Keys,
    work: VecDeque<Holder>,
    merges: Vec<Merges>,
    of_package: BTreeMap<Uuid, Option<usize>>,
    edges: BTreeMap<Uuid, usize>,
    carriers: BTreeMap<Arc<LocalKey>, (BTreeSet<usize>, Vec<Arc<[usize]>>)>,
    records: BTreeMap<Arc<LocalKey>, Joined>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Context {
    Authored,
    Merges(Uuid),
}

struct Joined {
    at: usize,
    contexts: BTreeMap<Context, (Option<ResultType>, Path)>,
}

pub fn resolve(store: &Store, ctx: &ResultContext, limits: &Limits, budget: &mut Budget<'_>) -> Result<EffectiveResult, ResolveError> {
    resolve_over(&mut Reader::new(store, budget), ctx, limits)
}

pub fn resolve_over(read: &mut Reader<'_, '_, '_>, ctx: &ResultContext, limits: &Limits) -> Result<EffectiveResult, ResolveError> {
    read.check()?;
    let found = read.by_uuid(ctx.package)?.filter(|&p| read.class_of(p).is_ok_and(|class| read.conforms(class, PACKAGE)));
    let package = found.ok_or(ResolveError::NoPackage(ctx.package))?;
    let path = package_path(read, package)?;
    let header = Header { context: ctx.clone(), completeness: Completeness::Whole, status: Status::NotChecked, path: path.clone() };
    let result = EffectiveResult {
        header,
        elements: Vec::new(),
        members: Vec::new(),
        relationships: Vec::new(),
        provenance: Provenance::default(),
        findings: Vec::new(),
        unresolved_paths: Vec::new(),
    };
    let (work, merges) = (VecDeque::new(), Vec::new());
    let (of_package, edges, carriers, records) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let mut build = Build { ctx, limits, result, keys: Keys::default(), work, merges, of_package, edges, carriers, records };
    let (own, merges): (Arc<[_]>, _) = ([(None, ctx.package)].into(), build.merges_of(read, package)?);
    let local = Origins { local: true, ..Origins::default() };
    let entry = Arc::new(Entry { origins: local, sources: Arc::clone(&own), carrying: Arc::new([]), merges: merges.map(|m| (m, own)) });
    let root = Holder { element: package, class: PACKAGE, key: None, path: path.clone(), from: path, level: 0, entry };
    if let Some(merges) = merges.and_then(|m| build.merges.get_mut(m)) {
        merges.open.insert(0, root.clone());
    }
    build.work.push_back(root);
    build.drain(read)?;
    build.import(read, package)?;
    build.drain(read)?;
    build.rest(read)?;
    let carriers = std::mem::take(&mut build.carriers).into_iter();
    let carriers = carriers.map(|(result, (imports, merges))| Carriers { result, imports: imports.into_iter().collect(), merges: merges.into() });
    build.result.provenance.carriers = carriers.collect();
    let own = build.of_package.get(&ctx.package).copied().flatten();
    let merges = own.and_then(|m| build.merges.get(m)).map(|m| &m.graph);
    let related = super::relations::relationships(read, package, (merges, &mut build.keys), &mut build.result)?;
    let held = build.merges.iter().enumerate().filter(|&(m, merges)| !merges.done.is_empty() || (related && Some(m) == own));
    let held = held.map(|(_, merges)| &merges.checked);
    held.clone().try_for_each(Checked::dangling)?;
    build.result.unresolved_paths = unresolved_paths(read, &build.result)?;
    conclude(&mut build.result, held, read)?;
    within_caps(&build.result, limits)?;
    Ok(build.result)
}

fn unresolved_paths(read: &mut Reader<'_, '_, '_>, result: &EffectiveResult) -> Result<Vec<(Uuid, Path)>, ResolveError> {
    let records = result.elements.iter().chain(&result.members);
    let each = records.filter_map(|r| if let Some(ResultType::Unresolved(each)) = &r.ty { Some(each) } else { None });
    let named: BTreeMap<Uuid, bool> =
        each.flat_map(|each| each.iter().flat_map(|&(source, ty)| [Some((source, true)), ty.map(|t| (t, false))])).flatten().collect();
    let mut paths = Vec::with_capacity(named.len());
    for (uuid, source) in named {
        let Some(element) = read.by_uuid(uuid)? else { continue };
        let owner = if source { read.container(element)?.map(|(owner, _)| owner) } else { None };
        paths.push((uuid, package_path(read, owner.unwrap_or(element))?));
    }
    Ok(paths)
}

fn within_caps(result: &EffectiveResult, limits: &Limits) -> Result<(), LimitReached> {
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    limits.check(Resource::ResultRecords, count(result.records()))?;
    limits.check(Resource::ResultEdges, count(result.edges()))?;
    limits.check(Resource::ResultBytes, count(result.accounted_bytes()))
}

impl Build<'_> {
    fn drain(&mut self, read: &mut Reader<'_, '_, '_>) -> Result<(), ResolveError> {
        while let Some(holder) = self.work.pop_front() {
            for (uuid, element, class) in held(read, &holder)? {
                let own = read.name(element)?;
                self.add(read, &holder, (uuid, element, class), [own].into_iter().filter(|n| !n.is_empty()).collect())?;
            }
        }
        Ok(())
    }

    fn add(
        &mut self,
        read: &mut Reader<'_, '_, '_>,
        holder: &Holder,
        (uuid, element, class): (Uuid, Obj, ClassId),
        names: Box<[Box<str>]>,
    ) -> Result<(), ResolveError> {
        let merged = holder.entry.merges.as_ref().and_then(|&(m, _)| Some((m, *self.merges.get(m)?.at.get(&uuid)?)));
        if let Some(at) = merged {
            return self.merged(read, at, holder, names);
        }
        let role = read.role(holder.class, class);
        let key = self.keys.key(role, class, holder.key.as_ref(), [uuid]);
        let shown = read.shown(element)?;
        let (own, path) = (holder.path.child(&shown), holder.from.child(&shown));
        let entry = &holder.entry;
        let within = entry.merges.as_ref().and_then(|&(m, _)| self.merges.get(m));
        let ty = authored(read, (uuid, element, class), (&path, &self.ctx.inspected), within.map(|merges| &merges.checked))?;
        let context = within.map_or(Context::Authored, |merges| Context::Merges(merges.package));
        read.spend(entry.sources.len())?;
        for &(route, package) in entry.sources.iter() {
            let source = SourceRef { source: uuid, package, inspected: self.ctx.inspected.clone(), route, path: path.clone() };
            self.result.provenance.contributions.push(Contribution { result: Arc::clone(&key), source });
        }
        if holder.key.is_none() && !entry.carrying.is_empty() {
            self.carry(read, &key, &entry.carrying, None)?;
        }
        self.record(read, role, Record { key: Arc::clone(&key), names, path: holder.path.clone(), origins: entry.origins, ty }, context)?;
        if role != Role::Member {
            self.enter(read, holder, Holder { element, class, key: Some(key), path: own, from: path, level: 0, entry: Arc::clone(entry) })?;
        }
        Ok(())
    }

    fn enter(&mut self, read: &Reader<'_, '_, '_>, holder: &Holder, mut next: Holder) -> Result<Option<Holder>, ResolveError> {
        if !read.conforms(next.class, NAMESPACE) || read.conforms(next.class, PACKAGE) {
            return Ok(None);
        }
        next.level = holder.level.saturating_add(1);
        self.limits.check(Resource::Depth, next.level)?;
        self.work.push_back(next.clone());
        Ok(Some(next))
    }

    fn record(&mut self, read: &mut Reader<'_, '_, '_>, role: Role, record: Record, context: Context) -> Result<(), ResolveError> {
        let list = if role == Role::Member { &mut self.result.members } else { &mut self.result.elements };
        let Some(joined) = self.records.get_mut(&record.key) else {
            let contexts = BTreeMap::from([(context, (record.ty.clone(), record.path.clone()))]);
            self.records.insert(Arc::clone(&record.key), Joined { at: list.len(), contexts });
            list.push(record);
            return Ok(());
        };
        let Some(held) = list.get_mut(joined.at) else { return Ok(()) };
        let conflicted = settled(&joined.contexts).0.len() > 1;
        joined.contexts.entry(context).or_insert((record.ty, record.path));
        let names: BTreeSet<Box<str>> = held.names.iter().chain(&record.names).cloned().collect();
        held.names = names.into_iter().collect();
        let (to, from) = (&mut held.origins, record.origins);
        (to.local, to.imported, to.merged) = (to.local || from.local, to.imported || from.imported, to.merged || from.merged);
        let (types, path) = settled(&joined.contexts);
        held.path = path;
        if let [ty] = types.as_slice() {
            held.ty = (*ty).clone();
        } else if !conflicted {
            let packages = joined.contexts.keys().filter_map(|c| if let Context::Merges(p) = c { Some(*p) } else { None });
            let packages: Vec<Uuid> = packages.collect();
            let sources = record.key.sources();
            held.ty = Some(unsettled(read, sources.iter().copied())?);
            let finding = conflicting(read, (sources, &packages), &self.ctx.inspected)?;
            self.result.findings.push(finding);
        }
        Ok(())
    }

    fn merges_of(&mut self, read: &mut Reader<'_, '_, '_>, package: Obj) -> Result<Option<usize>, ResolveError> {
        let uuid = read.uuid(package)?;
        if let Some(&known) = self.of_package.get(&uuid) {
            return Ok(known);
        }
        let found = checked(read, package, (&self.ctx.inspected, &mut self.keys))?.map(|(graph, checked)| {
            let mut at = BTreeMap::new();
            for (index, (found, key)) in graph.matched.iter().zip(&graph.keys).enumerate() {
                at.extend(key.iter().flat_map(|_| found.receiving.iter().chain(&found.merged)).map(|&source| (source, index)));
            }
            self.merges.push(Merges { package: uuid, graph, checked, at, edges: None, done: BTreeSet::new(), open: BTreeMap::new() });
            self.merges.len().saturating_sub(1)
        });
        self.of_package.insert(uuid, found);
        Ok(found)
    }

    fn made(&mut self, read: &mut Reader<'_, '_, '_>, package: Obj, identity: &Uuid) -> Result<Option<(usize, Uuid)>, ResolveError> {
        let merges = self.merges_of(read, package)?.filter(|&m| self.merges.get(m).is_some_and(|merges| merges.at.contains_key(identity)));
        Ok(merges.map(|m| read.uuid(package).map(|uuid| (m, uuid))).transpose()?)
    }

    fn route(&mut self, edge: RouteEdge) -> usize {
        let routes = &mut self.result.provenance.routes;
        *self.edges.entry(edge.relationship).or_insert_with(|| {
            routes.push(edge);
            routes.len().saturating_sub(1)
        })
    }

    fn merge_edges(&mut self, read: &mut Reader<'_, '_, '_>, m: usize) -> Result<Arc<[usize]>, ResolveError> {
        let Some(merges) = self.merges.get(m) else { return Ok(Arc::new([])) };
        if let Some(edges) = &merges.edges {
            return Ok(Arc::clone(edges));
        }
        let routes = merges.graph.provenance.routes.clone();
        read.spend(routes.len())?;
        let edges: Arc<[usize]> = routes.into_iter().map(|edge| self.route(edge)).collect();
        if let Some(merges) = self.merges.get_mut(m) {
            merges.edges = Some(Arc::clone(&edges));
        }
        Ok(edges)
    }

    fn carry(
        &mut self,
        read: &mut Reader<'_, '_, '_>,
        key: &Arc<LocalKey>,
        imports: &[usize],
        merges: Option<Arc<[usize]>>,
    ) -> Result<(), ResolveError> {
        read.spend(imports.len())?;
        let (carried, lists) = self.carriers.entry(Arc::clone(key)).or_default();
        carried.extend(imports);
        lists.extend(merges);
        Ok(())
    }

    fn merged(
        &mut self,
        read: &mut Reader<'_, '_, '_>,
        (m, at): (usize, usize),
        holder: &Holder,
        names: Box<[Box<str>]>,
    ) -> Result<(), ResolveError> {
        let Some(merges) = self.merges.get_mut(m) else { return Ok(()) };
        let (Some(found), Some(Some(key))) = (merges.graph.matched.get(at), merges.graph.keys.get(at)) else { return Ok(()) };
        if !merges.done.insert(at) {
            return Ok(());
        }
        merges.checked.dangling()?;
        let ty = merges.checked.type_at(read, (at, found))?;
        let (key, class, first_own) = (Arc::clone(key), found.metatype, !found.receiving.is_empty());
        let first = found.receiving.iter().chain(&found.merged).next().copied();
        let all = &merges.graph.provenance.contributions;
        let mine = all.get(all.partition_point(|c| c.result < key)..).unwrap_or_default().iter().take_while(|c| c.result == key);
        let mine: Vec<SourceRef> = mine.map(|c| c.source.clone()).collect();
        let entry = Arc::clone(&holder.entry);
        let base = entry.merges.as_ref().map_or_else(|| Arc::clone(&entry.sources), |(_, base)| Arc::clone(base));
        let (mut own, mut merged, mut walked, mut added) = (false, false, Vec::new(), Vec::new());
        for source in &mine {
            let by = source.route.is_some();
            (own, merged) = (own || !by, merged || by);
            for &(route, _) in base.iter() {
                let source = SourceRef { route: route.or(source.route), ..source.clone() };
                if added.contains(&source) {
                    continue;
                }
                read.spend(1)?;
                if Some(source.source) == first {
                    walked.push((source.route, source.package));
                }
                added.push(source);
            }
        }
        let contributions = added.into_iter().map(|source| Contribution { result: Arc::clone(&key), source });
        self.result.provenance.contributions.extend(contributions);
        if key.parent().is_none() && (merged || !entry.carrying.is_empty()) {
            let merges = if merged { Some(self.merge_edges(read, m)?) } else { None };
            self.carry(read, &key, &entry.carrying, merges)?;
        }
        let origins = Origins { local: entry.origins.local && own, imported: entry.origins.imported, merged };
        let role = read.role(holder.class, class);
        let context = self.merges.get(m).map_or(Context::Authored, |merges| Context::Merges(merges.package));
        self.record(read, role, Record { key: Arc::clone(&key), names, path: holder.path.clone(), origins, ty }, context)?;
        let Some(first) = first.filter(|_| role != Role::Member) else { return Ok(()) };
        let Some(element) = read.by_uuid(first)? else { return Ok(()) };
        let from = mine.iter().find(|s| s.source == first).map_or_else(|| holder.from.clone(), |s| s.path.clone());
        let origins = Origins { local: entry.origins.local && first_own, imported: entry.origins.imported, merged: !first_own };
        let entry = Entry { origins, sources: walked.into(), carrying: Arc::clone(&entry.carrying), merges: entry.merges.clone() };
        let path = holder.path.child(&read.shown(element)?);
        let next = Holder { element, class, key: Some(key), path, from, level: 0, entry: Arc::new(entry) };
        if let Some(next) = self.enter(read, holder, next)?
            && let Some(merges) = self.merges.get_mut(m)
        {
            merges.open.insert(at, next);
        }
        Ok(())
    }

    fn rest(&mut self, read: &mut Reader<'_, '_, '_>) -> Result<(), ResolveError> {
        for m in 0..self.merges.len() {
            for at in 1.. {
                let Some(found) = self.merges.get(m).and_then(|merges| merges.graph.matched.get(at)) else { break };
                let open = self.merges.get(m).and_then(|merges| merges.open.get(&found.parent?));
                let Some(holder) = open.cloned() else { continue };
                let names: Box<[Box<str>]> = found.name.iter().cloned().collect();
                let (first, metatype) = (found.receiving.iter().chain(&found.merged).next().copied(), found.metatype);
                if let Some(element) = first.map(|first| read.by_uuid(first)).transpose()?.flatten()
                    && left_out(read, element, metatype)?
                {
                    continue;
                }
                self.merged(read, (m, at), &holder, names)?;
                self.drain(read)?;
            }
        }
        Ok(())
    }

    fn import(&mut self, read: &mut Reader<'_, '_, '_>, package: Obj) -> Result<(), ResolveError> {
        let (store, budget) = read.lend();
        let (found, reached) = members_reached(store, package, budget)?;
        if !found.unresolved.is_empty() {
            return Err(ResolveError::UnresolvedNamespaceResolution(found.unresolved));
        }
        self.result.findings.extend(of_members(store, &self.ctx.inspected, package, &found, budget)?);
        let imported = Origins { imported: true, ..Origins::default() };
        for (key, reach) in &reached {
            let identity = &key.0;
            let Some(element) = read.by_uuid(*identity)? else { continue };
            let class = read.class_of(element)?;
            if read.conforms(class, RELATIONSHIP) && !read.conforms(class, CLASS) {
                continue;
            }
            let owner = read.container(element)?.map(|(owner, _)| owner);
            let (mut ends, mut imported_at): (BTreeMap<Option<(usize, Uuid)>, Vec<_>>, _) = (BTreeMap::new(), *identity);
            for &(route, end) in reach.ends.iter() {
                let at = if end == *identity { owner } else { read.by_uuid(end)? };
                let made = at.map_or(Ok(None), |at| self.made(read, at, identity))?;
                imported_at = made.filter(|_| end == *identity).map_or(imported_at, |(_, package)| package);
                ends.entry(made).or_default().push((Some(route), end));
            }
            let carrying: Arc<[usize]> = reach
                .edges
                .iter()
                .map(|route| self.route(RouteEdge { to: if route.to == *identity { imported_at } else { route.to }, ..route.edge() }))
                .collect();
            for (merges, sources) in ends {
                let owner = merges.map_or(Ok(owner), |(_, end)| read.by_uuid(end))?;
                let path = owner.map_or(Ok(Path::default()), |owner| package_path(read, owner))?;
                let sources: Arc<[_]> = sources.into();
                let merges = merges.map(|(m, _)| (m, Arc::clone(&sources)));
                let entry = Arc::new(Entry { origins: imported, sources, carrying: Arc::clone(&carrying), merges });
                let holder = Holder { element: package, class: PACKAGE, key: None, path: path.clone(), from: path, level: 0, entry };
                self.add(read, &holder, (*identity, element, class), found.names_of(*key).into())?;
            }
        }
        Ok(())
    }
}

fn settled(contexts: &BTreeMap<Context, (Option<ResultType>, Path)>) -> (Vec<&Option<ResultType>>, Path) {
    let merged: Vec<_> = contexts.iter().filter(|(c, _)| **c != Context::Authored).map(|(_, made)| made).collect();
    let settling = if merged.is_empty() { contexts.values().collect() } else { merged };
    let path = settling.first().map_or_else(Path::default, |(_, path)| path.clone());
    let mut types: Vec<&Option<ResultType>> = Vec::new();
    for (ty, _) in settling {
        if !types.contains(&ty) {
            types.push(ty);
        }
    }
    (types, path)
}

fn held(read: &mut Reader<'_, '_, '_>, holder: &Holder) -> Result<Vec<(Uuid, Obj, ClassId)>, ResolveError> {
    let list = if read.conforms(holder.class, PACKAGE) { package::PACKAGED_ELEMENT } else { namespace::OWNED_MEMBER };
    let mut found = Vec::new();
    for element in read.list(holder.element, list)? {
        let class = read.class_of(element)?;
        if !left_out(read, element, class)? {
            found.push((read.uuid(element)?, element, class));
        }
    }
    found.sort_unstable_by_key(|(uuid, ..)| *uuid);
    Ok(found)
}

fn left_out(read: &mut Reader<'_, '_, '_>, element: Obj, class: ClassId) -> Result<bool, ResolveError> {
    if read.conforms(class, RELATIONSHIP) && !read.conforms(class, CLASS) {
        return Ok(true);
    }
    Ok(read.has(class, property::OWNING_ASSOCIATION) && read.reference(element, property::OWNING_ASSOCIATION)?.is_some())
}

pub(super) fn package_path(read: &mut Reader<'_, '_, '_>, package: Obj) -> Result<Path, ResolveError> {
    let (mut names, mut at) = (Vec::new(), Some(package));
    while let Some(element) = at {
        names.push(read.shown(element)?);
        let holder = read.container(element)?.map(|(holder, _)| holder);
        at = holder.filter(|&h| read.class_of(h).is_ok_and(|class| read.conforms(class, NAMESPACE)));
    }
    Ok(names.into_iter().rev().collect())
}
