//! A receiving package's own scope (Decision 14): every packaged element the package owns, placed
//! on a diagram or not, with its members, as local records of an [`EffectiveResult`]. No diagram
//! or appearance is read, so two diagrams of one package give the same result, and an element of
//! another branch shown on one of them is not in it. A nested package is one element record, a
//! scope of its own that is not entered: its contents are never flattened into the receiving
//! package. The names of the namespaces around the package, which unqualified lookup could find,
//! are not its members. Its imports follow; merges come in a later step of the resolver (398-E1).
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
//! Every display path is read from the store the result is resolved over, the snapshot, never from
//! another revision: the package's own, the names of the namespaces above it and its own joined by
//! `::`, each unnamed one by its UUID; a record's, the path of what really owns it, an imported
//! element's its own owner's, not the receiving package's; a source's, its own.
//!
//! The walk is an iterative worklist, breadth first, each holder's elements in UUID order, so the
//! result is the same in whatever order the model stores them. An element entered past the depth
//! limit fails the request, and each element read, each level of a path, each step of the imports,
//! each imported member and each contribution spends a unit of the request's budget, which also
//! stops it when it is cancelled. Nothing in the store is changed.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid, Value};

use super::{Completeness, Contribution, EffectiveResult, Header, LocalKey, Origins, Provenance, Record, ResultContext, Role, SourceRef, Status};
use crate::import_findings::of_members;
use crate::imports::{CandidatesError, Unresolved, members_reached};
use crate::limits::{Budget, LimitReached, Limits, Resource, Stopped};
use crate::merge::classifiers::{conforms, role};
use crate::{CLASS, NAMESPACE, PACKAGE, RELATIONSHIP, association, named_element, namespace, package};

/// Why a package's scope could not be resolved: the context names no package of the store, the
/// request stopped (a limit reached, or cancelled), the store could not be read as its metamodel
/// says, or the import cycles the package reaches give its members no one stable answer (the
/// design's unresolvedNamespaceResolution), with each candidate they leave unsettled, the packages
/// of those cycles and the imports it may enter by. None of them gives a result, not even part of one.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolveError {
    NoPackage(Uuid),
    Stopped(Stopped),
    Store(Invalid),
    UnresolvedNamespaceResolution(Box<[Unresolved]>),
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
        }
    }
}

/// How the records under a holder enter the receiving package: their origins, and one contribution
/// for each import they enter by and package its routes end at; the package's own records enter
/// by none and contribute once, with no route.
struct Entry {
    origins: Origins,
    sources: Box<[(Option<Uuid>, Uuid)]>,
}

/// What the walk reads the elements of: the receiving package, or an element of the result with
/// its metaclass, its key (none for the package, the result's context), its own display path, the
/// level it is entered at (the package at 0) and how the records under it enter.
struct Holder {
    element: Obj,
    class: ClassId,
    key: Option<Arc<LocalKey>>,
    path: Box<str>,
    level: u64,
    entry: Arc<Entry>,
}

/// A result being resolved over `store` for `ctx` under `limits`: its records so far and the
/// namespaces still to be entered.
struct Build<'a> {
    store: &'a Store,
    ctx: &'a ResultContext,
    limits: &'a Limits,
    result: EffectiveResult,
    work: VecDeque<Holder>,
}

/// The package `ctx` names, resolved over `store` at `ctx`'s revision: its own elements and the
/// imported members it admits, with their members, each a record, and the imports' findings about
/// the candidates it leaves out, under the depth limit of `limits`, every step spending from
/// `budget`. A result of a package's own and imported scope is whole and not checked yet.
pub fn resolve(store: &Store, ctx: &ResultContext, limits: &Limits, budget: &mut Budget<'_>) -> Result<EffectiveResult, ResolveError> {
    let found = store.by_uuid(ctx.package).filter(|&p| store.class_of(p).is_ok_and(|class| conforms(store, class, PACKAGE)));
    let package = found.ok_or(ResolveError::NoPackage(ctx.package))?;
    let path = package_path(store, package, budget)?;
    let header = Header { context: ctx.clone(), completeness: Completeness::Whole, status: Status::NotChecked, path: path.clone() };
    let result = EffectiveResult {
        header,
        elements: Vec::new(),
        members: Vec::new(),
        relationships: Vec::new(),
        provenance: Provenance::default(),
        findings: Vec::new(),
    };
    let local = Arc::new(Entry { origins: Origins { local: true, ..Origins::default() }, sources: [(None, ctx.package)].into() });
    let work = VecDeque::from([Holder { element: package, class: PACKAGE, key: None, path, level: 0, entry: local }]);
    let mut build = Build { store, ctx, limits, result, work };
    build.drain(budget)?;
    build.import(package, budget)?;
    build.drain(budget)?;
    Ok(build.result)
}

impl Build<'_> {
    /// Enters every namespace queued, in the order queued, adding the record of each element it
    /// holds under its own name.
    fn drain(&mut self, budget: &mut Budget<'_>) -> Result<(), ResolveError> {
        while let Some(holder) = self.work.pop_front() {
            for (uuid, element, class) in held(self.store, &holder, budget)? {
                let own = name(self.store, element)?;
                self.add(&holder, (uuid, element, class), [own].into_iter().filter(|n| !n.is_empty()).collect(), budget)?;
            }
        }
        Ok(())
    }

    /// Adds the record of `element`, with `names`, under `holder`, with one contribution for each
    /// import its holder's records enter by and end of its routes, one with no route for the package's own, a unit
    /// of `budget` each, and
    /// queues it to be entered when it is a namespace: a nested package is a scope of its own, one
    /// record, its contents not the package's.
    fn add(
        &mut self,
        holder: &Holder,
        (uuid, element, class): (Uuid, Obj, ClassId),
        names: Box<[Box<str>]>,
        budget: &mut Budget<'_>,
    ) -> Result<(), ResolveError> {
        let store = self.store;
        let role = role(store, holder.class, class);
        let key = Arc::new(LocalKey::new(role, class, holder.key.clone(), [uuid]));
        let own: Box<str> = format!("{}::{}", holder.path, shown(store, element)?).into();
        let entry = &holder.entry;
        for &(route, package) in &entry.sources {
            budget.tick(1)?;
            let source = SourceRef { source: uuid, package, inspected: self.ctx.inspected.clone(), route, path: own.clone() };
            self.result.provenance.contributions.push(Contribution { result: Arc::clone(&key), source });
        }
        let record = Record { key: Arc::clone(&key), names, path: holder.path.clone(), origins: entry.origins };
        if role == Role::Member {
            self.result.members.push(record);
            return Ok(());
        }
        self.result.elements.push(record);
        if conforms(store, class, NAMESPACE) && !conforms(store, class, PACKAGE) {
            let level = holder.level.saturating_add(1);
            self.limits.check(Resource::Depth, level)?;
            self.work.push_back(Holder { element, class, key: Some(key), path: own, level, entry: Arc::clone(entry) });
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
    fn import(&mut self, package: Obj, budget: &mut Budget<'_>) -> Result<(), ResolveError> {
        let store = self.store;
        let (found, reached) = members_reached(store, package, budget)?;
        if !found.unresolved.is_empty() {
            return Err(ResolveError::UnresolvedNamespaceResolution(found.unresolved));
        }
        self.result.findings = of_members(store, &self.ctx.inspected, package, &found, budget)?;
        let (imported, mut edges) = (Origins { imported: true, ..Origins::default() }, BTreeMap::new());
        for (identity, reach) in &reached {
            budget.tick(1)?;
            // An admitted identity was read from this store in this request.
            let Some(element) = store.by_uuid(*identity) else { continue };
            let class = store.class_of(element)?;
            if conforms(store, class, RELATIONSHIP) && !conforms(store, class, CLASS) {
                continue;
            }
            // Each edge is a route edge once; the element keeps the places of those that carry it.
            let routes = &mut self.result.provenance.routes;
            let mut carrying = Vec::new();
            for route in &reach.edges {
                let at = edges.entry(route.relationship).or_insert_with(|| {
                    routes.push(route.edge());
                    routes.len().saturating_sub(1)
                });
                carrying.push(*at);
            }
            carrying.sort_unstable();
            self.result.provenance.carriers.push((*identity, carrying.into()));
            let owner = store.container(element)?.map(|(holder, _)| holder);
            let path = owner.map_or(Ok(Box::default()), |owner| package_path(store, owner, budget))?;
            let sources = reach.ends.iter().map(|&(route, end)| (Some(route), end)).collect();
            // Held by the receiving package, at the path of the element's real owner.
            let holder =
                Holder { element: package, class: PACKAGE, key: None, path, level: 0, entry: Arc::new(Entry { origins: imported, sources }) };
            self.add(&holder, (*identity, element, class), found.names_of_member(*identity).into(), budget)?;
        }
        Ok(())
    }
}

/// The elements `holder` owns, with their UUIDs and metaclasses, in UUID order, one unit each read:
/// a package's packaged elements, or what another namespace owns as its members. Relationships and
/// an association's own ends are left out (398-F); an association class stays, as a class.
fn held(store: &Store, holder: &Holder, budget: &mut Budget<'_>) -> Result<Vec<(Uuid, Obj, ClassId)>, ResolveError> {
    let list = if conforms(store, holder.class, PACKAGE) { package::PACKAGED_ELEMENT } else { namespace::OWNED_MEMBER };
    let mut found = Vec::new();
    for element in store.list(holder.element, list)?.into_iter().filter_map(|v| v.as_ref()) {
        budget.tick(1)?;
        let class = store.class_of(element)?;
        let end = store.container(element)?.is_some_and(|(_, held)| held == association::OWNED_END);
        if end || (conforms(store, class, RELATIONSHIP) && !conforms(store, class, CLASS)) {
            continue;
        }
        found.push((store.uuid(element)?, element, class));
    }
    found.sort_unstable_by_key(|(uuid, ..)| *uuid);
    Ok(found)
}

/// The display path of `package`, or of any namespace: the names of the namespaces above it and
/// its own, outermost first, joined by `::`, one unit a level. The walk up ends: the store refuses
/// an element that contains itself.
fn package_path(store: &Store, package: Obj, budget: &mut Budget<'_>) -> Result<Box<str>, ResolveError> {
    let (mut names, mut at) = (Vec::new(), Some(package));
    while let Some(element) = at {
        budget.tick(1)?;
        names.push(shown(store, element)?);
        let holder = store.container(element)?.map(|(holder, _)| holder);
        at = holder.filter(|&h| store.class_of(h).is_ok_and(|class| conforms(store, class, NAMESPACE)));
    }
    names.reverse();
    Ok(names.join("::").into())
}

/// The name of `element`, empty when it has none.
fn name(store: &Store, element: Obj) -> Result<Box<str>, Invalid> {
    Ok(match store.get(element, named_element::NAME)? {
        Value::Str(name) => Box::from(&*name),
        _ => Box::default(),
    })
}

/// How `element` reads in a display path: its name, or its UUID when it has none.
fn shown(store: &Store, element: Obj) -> Result<String, Invalid> {
    let own = name(store, element)?;
    Ok(if own.is_empty() { store.uuid(element)?.to_string() } else { own.into() })
}
