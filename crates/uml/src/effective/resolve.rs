//! A receiving package's own scope (Decision 14): every packaged element the package owns, placed
//! on a diagram or not, with its members, as local records of an [`EffectiveResult`]. No diagram
//! or appearance is read, so two diagrams of one package give the same result, and an element of
//! another branch shown on one of them is not in it. A nested package is one element record, a
//! scope of its own that is not entered: its contents are never flattened into the receiving
//! package. The names of the namespaces around the package, which unqualified lookup could find,
//! are not its members. Its imports and merges follow.
//!
//! An element's members are what it owns as a namespace: its attributes, operations and literals as
//! member records, a nested classifier as an element record under it, entered in its turn. Each
//! record's key is the one structural key, [`LocalKey`], with the role and metatype the merge
//! results give it ([`crate::merge::classifiers::role`]), its holder's key and its own UUID; its
//! provenance is one local contribution with no route. Relationships, an association's own ends
//! among them, are resolved apart (398-F); an association class is also a class, so it is an
//! element here.
//!
//! The imported members are those the imports admit ([`crate::imports::members_reached`]), each
//! identity one element record however many imports reach it, of Imported origin, under all the
//! names the package gives it, with a contribution for each import it enters by and package its
//! routes end at. Every import edge that carries one, onward ones included, is one route edge: a
//! graph the sources expand lazily, never a list of paths. Their members follow them, imported too. A candidate the package excludes, which another
//! imported identity or an owned member cannot be told apart from, is no record but a finding of
//! the imports' ([`crate::import_findings`]). An import cycle that leaves a candidate without one
//! stable answer fails the request ([`ResolveError::UnresolvedNamespaceResolution`]), never giving
//! part of a result. A private import passes nothing on, as the imports decide.
//!
//! A package that receives merges holds their results (398-E1, [`checked`]): each result of
//! the contribution graph one record under its structural key, whose sources are every element it
//! is made of, Merged when one of them comes by a merge, with a contribution for each of the
//! graph's, by its merge and from the merged package its routes end at, at its own display path; a
//! diamond's shared element is one record with a contribution by each route. The package's own
//! element that the merges match is that record, the walk reading its members from it, and what
//! the merged packages alone bring follows under the result that holds it; a member the graph has
//! no result of, as an interface's, is read from the result's first source. The receiving package's
//! ElementImports stay imports, their targets never merged. An imported element of a package that
//! receives merges is that package's result, with its members, so an importer sees what the merges
//! made of it, its merged sources by the import and then the merges; so is an element imported by
//! itself, whose element import reaches that result at the package (398-E1b). A root record is
//! carried by the import edges it comes by and the edges of the merges that make it, one list of
//! those shared by every result of one package's merges, so its pages and its members' follow just
//! those. A result met twice, imported and merged, is one record with both origins and names.
//!
//! Each record knows its merge contexts (AR-874), the packages whose merges made it, or none for an
//! authored element as stored, and they settle its type and path whatever order they came in: the
//! merges' contexts settle a record an authored element's joins; two of them that type it
//! differently, an alias admitting one element's results of two packages' merges, leave it
//! unresolved, with the finding `merge.integrity.conflicting-results`.
//!
//! Each package whose merges the walk reads has every merge rule checked over them (398-E2,
//! [`super::merge`]). Each record that is a typed element has its type: a merged result's as the
//! check gives it, any other's its authored type. A type reference to no element in what the
//! result holds, or one any package's merges it holds a result of found, fails the request
//! ([`ResolveError::DanglingType`]), and the result's status is that of all its findings, the
//! imports' and those of each package's merges it holds a result of. Every key the result holds is
//! made in one table ([`Keys`]), the merges' keys among them, so equal keys made apart, by two
//! packages' merges or by an import and a merge, are one allocation from the start.
//!
//! Every display path is read from the store the result is resolved over, the snapshot, never from
//! another revision: the package's own, the names of the namespaces above it and its own joined by
//! `::`, each unnamed one by its UUID; a record's, the path of what really owns it, an imported
//! element's its own owner's, not the receiving package's; a source's, its own; and those of each
//! source and type an unresolved type names, so its alternatives read as the result does.
//!
//! The walk is an iterative worklist, breadth first, each holder's elements in UUID order, so the
//! result is the same in whatever order the model stores them. An element entered past the depth
//! limit fails the request. Every read of the store goes through a [`Reader`], which spends from
//! the request's budget, a unit for each element a read reaches, before it reads, so a cancel
//! stops the request at a read; each contribution, route edge and carrier edge spends a unit too,
//! and the import pass and the merge rules spend from the same budget by their own rules. The
//! whole result's records, edges and accounted bytes are then checked against their caps (398-H),
//! a result past one failing with its exact count. Nothing in the store is changed.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid};

use super::merge::{Checked, authored, checked, conclude, conflicting, unsettled};
use super::read::Reader;
use super::{
    Carriers, Completeness, Contribution, EffectiveResult, Header, Keys, LocalKey, Origins, Provenance, Record, ResultContext, Role, RouteEdge,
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

/// Why a package's scope could not be resolved: the context names no package of the store, the
/// request stopped (a limit reached, or cancelled), the store could not be read as its metamodel
/// says, or the import cycles the package reaches give its members no one stable answer (the
/// design's unresolvedNamespaceResolution), with each candidate they leave unsettled, the packages
/// of those cycles and the imports it may enter by, the merges read an element the store does not
/// hold, or what the result would hold has a type reference to no element, the integrity error
/// `merge.integrity.dangling-type`, each as its finding. None of them gives a result, not even
/// part of one.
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
    /// The request stopped.
    fn from(stopped: Stopped) -> Self {
        ResolveError::Stopped(stopped)
    }
}

impl From<LimitReached> for ResolveError {
    /// A limit reached, which stopped the request.
    fn from(limit: LimitReached) -> Self {
        ResolveError::Stopped(Stopped::Limit(limit))
    }
}

impl From<Invalid> for ResolveError {
    /// A store that could not be read.
    fn from(invalid: Invalid) -> Self {
        ResolveError::Store(invalid)
    }
}

impl From<CandidatesError> for ResolveError {
    /// The import pass stopped (a limit reached, or cancelled) or could not read the store.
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
    /// Reading the merges stopped (a limit reached, or cancelled), could not read the store, or met
    /// an element the store does not hold.
    fn from(error: MatchingError) -> Self {
        CandidatesError::from(error).into()
    }
}

/// How the records under a holder enter the receiving package: their origins; one contribution
/// for each import they enter by and package its routes end at, the package's own records by none,
/// contributing once with no route; the places in the routes of the import edges that carry them;
/// and, when the package holding them receives merges, those merges, by their place in the build,
/// with how that package's own records enter.
struct Entry {
    origins: Origins,
    sources: Arc<[(Option<Uuid>, Uuid)]>,
    carrying: Arc<[usize]>,
    merges: Option<(usize, Arc<[(Option<Uuid>, Uuid)]>)>,
}

/// What the walk reads the elements of: the receiving package, or an element of the result with
/// its metaclass, its key (none for the package, the result's context), the display path of the
/// result, that of the element itself (another package's for a merged result), the level it is
/// entered at (the package at 0) and how the records under it enter.
#[derive(Clone)]
struct Holder {
    element: Obj,
    class: ClassId,
    key: Option<Arc<LocalKey>>,
    path: Box<str>,
    from: Box<str>,
    level: u64,
    entry: Arc<Entry>,
}

/// The merges one package receives: that package's UUID, their contribution graph, their rules
/// checked, each authored source's result by its place in the graph, the places of their edges in
/// the result's routes once a merged result needs them, one list its results' carriers share, the
/// results recorded, and the holder of each recorded result whose members are the result's too.
struct Merges {
    package: Uuid,
    graph: Contributions,
    checked: Checked,
    at: BTreeMap<Uuid, usize>,
    edges: Option<Arc<[usize]>>,
    done: BTreeSet<usize>,
    open: BTreeMap<usize, Holder>,
}

/// A result being resolved for `ctx` under `limits`: its records so far, the table
/// every key it holds is made in, the namespaces still to be entered, the merges of each package
/// read (none for one that receives none), each route edge's place by its relationship, the
/// carrying edges of each root record and each record by its key, with its merge contexts.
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

/// The merges that made a record, its merge context (AR-874): none, for an authored element as the
/// store holds it, or those of one package, by its UUID. Two contexts can make records of one key:
/// the results of one element by two packages' merges, or a result of merges and the element itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Context {
    Authored,
    Merges(Uuid),
}

/// A record of the result: its place in its list, and the type and display path each merge context
/// that made a record of its key gives it, which settle its own ([`Build::record`]).
struct Joined {
    at: usize,
    contexts: BTreeMap<Context, (Option<ResultType>, Box<str>)>,
}

/// The package `ctx` names, resolved over `store` at `ctx`'s revision: its own elements, the
/// imported members it admits and the results of the merges it receives, with their members, each
/// a record with its type when it is a typed element, the relationships that touch them (398-F),
/// the imports' findings about the candidates it leaves out and the findings of the merges it holds
/// results of, under the depth limit of `limits`, every read and step spending from `budget`
/// ([`resolve_over`]). A result is whole, its status that of its findings.
pub fn resolve(store: &Store, ctx: &ResultContext, limits: &Limits, budget: &mut Budget<'_>) -> Result<EffectiveResult, ResolveError> {
    resolve_over(&mut Reader::new(store, budget), ctx, limits)
}

/// The package `ctx` names, resolved as [`resolve`] does, every read of the store through `read`,
/// which spends from the request's budget before it reads ([`Reader`]); a request cancelled already
/// stops before its first read.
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

/// Where each element the unresolved types of `result` name reads, by its UUID: each source by
/// the display path of the classifier that owns it, each type by its own, read once each and
/// sorted by UUID ([`EffectiveResult::alternatives`]); one the store does not hold has none.
fn unresolved_paths(read: &mut Reader<'_, '_, '_>, result: &EffectiveResult) -> Result<Vec<(Uuid, Box<str>)>, ResolveError> {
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

/// Refuses `result` when its records, edges or accounted bytes pass their caps in `limits`, each
/// counted over the whole result, its findings concluded, so the refusal names
/// the exact count: a result past a cap is never given, not even part of it.
fn within_caps(result: &EffectiveResult, limits: &Limits) -> Result<(), LimitReached> {
    let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
    limits.check(Resource::ResultRecords, count(result.records()))?;
    limits.check(Resource::ResultEdges, count(result.edges()))?;
    limits.check(Resource::ResultBytes, count(result.accounted_bytes()))
}

impl Build<'_> {
    /// Enters every namespace queued, in the order queued, adding the record of each element it
    /// holds under its own name.
    fn drain(&mut self, read: &mut Reader<'_, '_, '_>) -> Result<(), ResolveError> {
        while let Some(holder) = self.work.pop_front() {
            for (uuid, element, class) in held(read, &holder)? {
                let own = read.name(element)?;
                self.add(read, &holder, (uuid, element, class), [own].into_iter().filter(|n| !n.is_empty()).collect())?;
            }
        }
        Ok(())
    }

    /// Adds the record of `element`, with `names`, under `holder`: the merged result it is a
    /// source of, when its package's merges have one ([`Build::merged`]), or else its own, with its
    /// authored type ([`authored`]) and one contribution for each import its holder's records enter
    /// by and end of its routes, one with no route for the package's own, a unit each, entered when
    /// it is a namespace. Held in a result of merges, as a member they copy is, it is part of that
    /// result, made in their context.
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
        let (own, path): (Box<str>, Box<str>) = (format!("{}::{shown}", holder.path).into(), format!("{}::{shown}", holder.from).into());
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

    /// Queues `next`, held by `holder`, to be entered a level below it when it is a namespace: a
    /// nested package is a scope of its own, one record, its contents not the package's. It is
    /// given back when queued.
    fn enter(&mut self, read: &Reader<'_, '_, '_>, holder: &Holder, mut next: Holder) -> Result<Option<Holder>, ResolveError> {
        if !read.conforms(next.class, NAMESPACE) || read.conforms(next.class, PACKAGE) {
            return Ok(None);
        }
        next.level = holder.level.saturating_add(1);
        self.limits.check(Resource::Depth, next.level)?;
        self.work.push_back(next.clone());
        Ok(Some(next))
    }

    /// Adds `record`, made in `context`, as a member or an element by `role`, or, when the result
    /// holds a record under its key already, as an element both imported and merged does, joins it
    /// to that one: their names and origins join, and the contexts that made them settle its type
    /// and path ([`settled`]), whatever order they came in. Merges make a result of the authored
    /// elements they read, so their contexts settle a record an authored one joins. Two of them
    /// that give it different types conflict: no rule settles its type, which is unresolved with
    /// each source's own ([`unsettled`]), and the finding `merge.integrity.conflicting-results`
    /// names its sources and those packages.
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

    /// The merges `package` receives, by their place in the build, read and checked once on the
    /// request's budget ([`checked`]); none when it receives none.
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

    /// The merges `package` receives, by their place in the build, and its UUID, when they make a
    /// result of `identity`; none otherwise.
    fn made(&mut self, read: &mut Reader<'_, '_, '_>, package: Obj, identity: &Uuid) -> Result<Option<(usize, Uuid)>, ResolveError> {
        let merges = self.merges_of(read, package)?.filter(|&m| self.merges.get(m).is_some_and(|merges| merges.at.contains_key(identity)));
        Ok(merges.map(|m| read.uuid(package).map(|uuid| (m, uuid))).transpose()?)
    }

    /// The place of `edge` in the result's routes, each edge added once.
    fn route(&mut self, edge: RouteEdge) -> usize {
        let routes = &mut self.result.provenance.routes;
        *self.edges.entry(edge.relationship).or_insert_with(|| {
            routes.push(edge);
            routes.len().saturating_sub(1)
        })
    }

    /// The places in the result's routes of the edges of the merges `m`, added the first time, a
    /// unit each.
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

    /// Adds to the carriers of the root record `key` the import edges at `imports`, a unit each,
    /// and the merges' shared list `merges`: a package's merges make a result once.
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

    /// Adds the record of the result `at` of the merges `m` under `holder`, with `names`, once:
    /// one contribution for each of the graph's to it and way the merges' package's own records
    /// enter, a unit each, a merged one by its merge (after the holder's import) from the merged
    /// package its routes end at; Merged origin when one is merged, the holder's own or imported
    /// origin when one is the package's own. A root record is carried by the import edges it comes
    /// by and, when merged, the merges' shared list of edges. Its type is the check's, and the
    /// first record of merges whose check found a dangling type fails the request. An element is
    /// entered, its members read from its first source, entering as that source does.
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
                // Through an import, the merges a source comes by are one route on from it.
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
        let path = format!("{}::{}", holder.path, read.shown(element)?).into();
        let next = Holder { element, class, key: Some(key), path, from, level: 0, entry: Arc::new(entry) };
        if let Some(next) = self.enter(read, holder, next)?
            && let Some(merges) = self.merges.get_mut(m)
        {
            merges.open.insert(at, next);
        }
        Ok(())
    }

    /// Adds the results of each package's merges that no walk reached, in the graph's order, each
    /// under the result that holds it once that one is entered: what the merged packages alone
    /// bring. Relationships and an association's own ends are left to 398-F, as the package's own
    /// are, and a nested package's contents stay its own.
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

    /// The imported members `package` admits ([`members_reached`]), each one element record under
    /// all the names the package gives it, with a contribution for each import it enters by and
    /// end of the routes that import starts, and its real owner's display path; every import edge
    /// that carries one of them is a route edge once, however many it carries, so the routes are a
    /// graph, never listed. The candidates it excludes become the imports' findings about it, never
    /// records. An import cycle without one stable answer fails the request with the candidates it
    /// leaves unsettled. Relationships are left to the relationships' step (398-F), as the
    /// package's own are.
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
            // An admitted identity was read from this store in this request.
            let Some(element) = read.by_uuid(*identity)? else { continue };
            let class = read.class_of(element)?;
            if read.conforms(class, RELATIONSHIP) && !read.conforms(class, CLASS) {
                continue;
            }
            // A route ending at a package whose merges make a result of the element enters by those
            // merges, at that package's path; so does one ending at the element itself, by an element
            // import, when the merges of the package that owns it make a result of it: the import
            // reaches that result, at that package. Any other enters as the element itself, at its
            // real owner's path.
            let owner = read.container(element)?.map(|(owner, _)| owner);
            let (mut ends, mut imported_at): (BTreeMap<Option<(usize, Uuid)>, Vec<_>>, _) = (BTreeMap::new(), *identity);
            for &(route, end) in reach.ends.iter() {
                let at = if end == *identity { owner } else { read.by_uuid(end)? };
                let made = at.map_or(Ok(None), |at| self.made(read, at, identity))?;
                imported_at = made.filter(|_| end == *identity).map_or(imported_at, |(_, package)| package);
                ends.entry(made).or_default().push((Some(route), end));
            }
            // Each edge is a route edge once; an element import of the element ends where its own
            // end reaches it: at the package whose merges make its result, so a route goes on from
            // there by those merges, or else at the element. The element's records keep the places
            // of the edges that carry it.
            let carrying: Arc<[usize]> = reach
                .edges
                .iter()
                .map(|route| self.route(RouteEdge { to: if route.to == *identity { imported_at } else { route.to }, ..route.edge() }))
                .collect();
            for (merges, sources) in ends {
                let owner = merges.map_or(Ok(owner), |(_, end)| read.by_uuid(end))?;
                let path = owner.map_or(Ok(Box::default()), |owner| package_path(read, owner))?;
                let sources: Arc<[_]> = sources.into();
                let merges = merges.map(|(m, _)| (m, Arc::clone(&sources)));
                let entry = Arc::new(Entry { origins: imported, sources, carrying: Arc::clone(&carrying), merges });
                // Held by the receiving package, at the path of the element's owner.
                let holder = Holder { element: package, class: PACKAGE, key: None, path: path.clone(), from: path, level: 0, entry };
                self.add(read, &holder, (*identity, element, class), found.names_of(*key).into())?;
            }
        }
        Ok(())
    }
}

/// The types and display path the merge contexts `contexts` of one record settle: those of its
/// contexts of merges, each type once, or, when merges made none of them, of its authored one; and
/// the path of the lowest of those contexts.
fn settled(contexts: &BTreeMap<Context, (Option<ResultType>, Box<str>)>) -> (Vec<&Option<ResultType>>, Box<str>) {
    let merged: Vec<_> = contexts.iter().filter(|(c, _)| **c != Context::Authored).map(|(_, made)| made).collect();
    let settling = if merged.is_empty() { contexts.values().collect() } else { merged };
    let path = settling.first().map_or_else(Box::default, |(_, path)| path.clone());
    let mut types: Vec<&Option<ResultType>> = Vec::new();
    for (ty, _) in settling {
        if !types.contains(&ty) {
            types.push(ty);
        }
    }
    (types, path)
}

/// The elements `holder` owns, with their UUIDs and metaclasses, in UUID order: a package's
/// packaged elements, or what another namespace owns as its members. Relationships and an
/// association's own ends are left out (398-F); an association class stays, as a class.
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

/// Whether `element`, of the metaclass `class`, is left to the relationships (398-F): a
/// relationship other than an association class, or an association's own end, which its owning
/// association names.
fn left_out(read: &mut Reader<'_, '_, '_>, element: Obj, class: ClassId) -> Result<bool, ResolveError> {
    if read.conforms(class, RELATIONSHIP) && !read.conforms(class, CLASS) {
        return Ok(true);
    }
    Ok(read.has(class, property::OWNING_ASSOCIATION) && read.reference(element, property::OWNING_ASSOCIATION)?.is_some())
}

/// The display path of `package`, or of any namespace: the names of the namespaces above it and
/// its own, outermost first, joined by `::`, each level's holder read. The walk up ends: the store
/// refuses an element that contains itself.
pub(super) fn package_path(read: &mut Reader<'_, '_, '_>, package: Obj) -> Result<Box<str>, ResolveError> {
    let (mut names, mut at) = (Vec::new(), Some(package));
    while let Some(element) = at {
        names.push(read.shown(element)?);
        let holder = read.container(element)?.map(|(holder, _)| holder);
        at = holder.filter(|&h| read.class_of(h).is_ok_and(|class| read.conforms(class, NAMESPACE)));
    }
    names.reverse();
    Ok(names.join("::").into())
}
