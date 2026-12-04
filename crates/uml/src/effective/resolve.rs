//! A receiving package's own scope (Decision 14): every packaged element the package owns, placed
//! on a diagram or not, with its members, as local records of an [`EffectiveResult`]. No diagram
//! or appearance is read, so two diagrams of one package give the same result, and an element of
//! another branch shown on one of them is not in it. A nested package is one element record, a
//! scope of its own that is not entered: its contents are never flattened into the receiving
//! package. The names of the namespaces around the package, which unqualified lookup could find,
//! are not its members. Imports and merges come in later steps of the resolver (398-D2, 398-E1).
//!
//! An element's members are what it owns as a namespace: its attributes, operations and literals as
//! member records, a nested classifier as an element record under it, entered in its turn. Each
//! record's key is the one structural key, [`LocalKey`], with the role and metatype the merge
//! results give it ([`crate::merge::classifiers::role`]), its holder's key and its own UUID; its
//! provenance is one local contribution with no route. Relationships, an association's own ends
//! among them, are resolved apart (398-F); an association class is also a class, so it is an
//! element here.
//!
//! Every display path is read from the store the result is resolved over, the snapshot, never from
//! another revision: the package's own, the names of the namespaces above it and its own joined by
//! `::`, each unnamed one by its UUID; a record's, the path of what owns it; a source's, its own.
//!
//! The walk is an iterative worklist, breadth first, each holder's elements in UUID order, so the
//! result is the same in whatever order the model stores them. An element entered past the depth
//! limit fails the request, and each element read and each level of the package's path spends a
//! unit of the request's budget, which also stops it when it is cancelled. Nothing in the store
//! is changed.

use std::collections::VecDeque;
use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid, Value};

use super::{Completeness, Contribution, EffectiveResult, Header, LocalKey, Origins, Provenance, Record, ResultContext, Role, SourceRef, Status};
use crate::limits::{Budget, LimitReached, Limits, Resource, Stopped};
use crate::merge::classifiers::{conforms, role};
use crate::{CLASS, NAMESPACE, PACKAGE, RELATIONSHIP, association, named_element, namespace, package};

/// Why a package's scope could not be resolved: the context names no package of the store, the
/// request stopped (a limit reached, or cancelled), or the store could not be read as its
/// metamodel says. None of them gives a result.
#[derive(Debug, Clone, PartialEq)]
pub enum ResolveError {
    NoPackage(Uuid),
    Stopped(Stopped),
    Store(Invalid),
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

/// What the walk reads the elements of: the receiving package, or an element of the result with
/// its metaclass, its key (none for the package, the result's context), its own display path and
/// the level it is entered at (the package at 0).
struct Holder {
    element: Obj,
    class: ClassId,
    key: Option<Arc<LocalKey>>,
    path: Box<str>,
    level: u64,
}

/// The package `ctx` names, resolved over `store` at `ctx`'s revision: its own elements and their
/// members, each a local record, under the depth limit of `limits`, every step spending from
/// `budget`. A result of a package's own scope is whole and not checked yet.
pub fn resolve(store: &Store, ctx: &ResultContext, limits: &Limits, budget: &mut Budget<'_>) -> Result<EffectiveResult, ResolveError> {
    let found = store.by_uuid(ctx.package).filter(|&p| store.class_of(p).is_ok_and(|class| conforms(store, class, PACKAGE)));
    let package = found.ok_or(ResolveError::NoPackage(ctx.package))?;
    let path = package_path(store, package, budget)?;
    let header = Header { context: ctx.clone(), completeness: Completeness::Whole, status: Status::NotChecked, path: path.clone() };
    let mut result = EffectiveResult {
        header,
        elements: Vec::new(),
        members: Vec::new(),
        relationships: Vec::new(),
        provenance: Provenance::default(),
        findings: Vec::new(),
    };
    let local = Origins { local: true, ..Origins::default() };
    let mut work = VecDeque::from([Holder { element: package, class: PACKAGE, key: None, path, level: 0 }]);
    while let Some(holder) = work.pop_front() {
        for (uuid, element, class) in held(store, &holder, budget)? {
            let role = role(store, holder.class, class);
            let key = Arc::new(LocalKey::new(role, class, holder.key.clone(), [uuid]));
            let own: Box<str> = format!("{}::{}", holder.path, shown(store, element)?).into();
            let source = SourceRef { source: uuid, package: ctx.package, inspected: ctx.inspected.clone(), route: None, path: own.clone() };
            result.provenance.contributions.push(Contribution { result: Arc::clone(&key), source });
            let record = Record { key: Arc::clone(&key), name: name(store, element)?, path: holder.path.clone(), origins: local };
            if role == Role::Member {
                result.members.push(record);
                continue;
            }
            result.elements.push(record);
            // A nested package is a scope of its own, one record: its contents are not the package's.
            if conforms(store, class, NAMESPACE) && !conforms(store, class, PACKAGE) {
                let level = holder.level.saturating_add(1);
                limits.check(Resource::Depth, level)?;
                work.push_back(Holder { element, class, key: Some(key), path: own, level });
            }
        }
    }
    Ok(result)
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

/// The display path of `package`: the names of the namespaces above it and its own, outermost
/// first, joined by `::`, one unit a level. The walk up ends: the store refuses an element that
/// contains itself.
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
