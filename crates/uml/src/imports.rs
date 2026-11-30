//! The members a namespace's imports offer it, before any is admitted (design, "Import candidate
//! discovery is separate from admitted namespace membership"): one [`Candidate`] for each authored
//! identity, from what the namespace owns, from its ElementImports and from its package imports,
//! with the names and the visibility it has there and the imports it enters by.
//!
//! Each identity is one record however many routes reach it (UML-I1): the routes are kept, never
//! the identity twice. An owned member keeps its own name and visibility. An identity that
//! ElementImports name takes their names and visibility instead of its package-import routes
//! (UML-I3): each import's alias, or the element's own name when it has none, all of them kept, and
//! public when at least one of those imports is. Collisions and shadowing between identities are
//! decided after this, as is what imports import onward.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{Invalid, Obj, Store, Uuid, Value};

use crate::effective::{RouteEdge, RouteKind};
use crate::limits::{Budget, LimitReached};
use crate::{VisibilityKind, element_import, named_element, namespace, package_import, packageable_element};

/// Why a candidate is in its namespace; the first that holds decides its names and visibility.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    /// The namespace owns it.
    Owned,
    /// One or more of the namespace's ElementImports name it.
    Explicit,
    /// Only the namespace's package imports bring it.
    Package,
}

/// An import a candidate enters its namespace by: the import's UUID, the importing namespace's,
/// what it names (the element for an ElementImport, the package for a package import) and
/// whether it is public.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImportRoute {
    pub relationship: Uuid,
    pub from: Uuid,
    pub to: Uuid,
    pub public: bool,
}

impl ImportRoute {
    /// The route as an effective result's provenance edge.
    pub fn edge(&self) -> RouteEdge {
        RouteEdge { relationship: self.relationship, kind: RouteKind::Import, from: self.from, to: self.to }
    }
}

/// One identity a namespace may hold as a member: the authored element's UUID, why it is there,
/// its names in the namespace (sorted, each once; none for an unnamed element), whether the
/// namespace makes it visible onward, and the imports it enters by, sorted (none when owned).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub identity: Uuid,
    pub origin: Origin,
    pub names: Box<[Box<str>]>,
    pub public: bool,
    pub routes: Box<[ImportRoute]>,
}

/// Why the candidates could not be found: the request's work budget ran out, or the store could
/// not be read as its metamodel says.
#[derive(Debug, Clone, PartialEq)]
pub enum CandidatesError {
    Limit(LimitReached),
    Store(Invalid),
}

impl From<LimitReached> for CandidatesError {
    /// A limit reached.
    fn from(limit: LimitReached) -> Self {
        CandidatesError::Limit(limit)
    }
}

impl From<Invalid> for CandidatesError {
    /// A store that could not be read.
    fn from(invalid: Invalid) -> Self {
        CandidatesError::Store(invalid)
    }
}

/// A candidate as it is gathered.
struct Gathered {
    origin: Origin,
    names: BTreeSet<Box<str>>,
    public: bool,
    routes: BTreeSet<ImportRoute>,
}

/// The candidates of `namespace`, ordered by identity, each step spending one unit of `budget`.
pub fn candidates(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Candidate>, CandidatesError> {
    let from = store.uuid(namespace)?;
    let mut found: BTreeMap<Uuid, Gathered> = BTreeMap::new();
    for member in refs(store.list(namespace, namespace::OWNED_MEMBER)?) {
        budget.spend(1)?;
        let names = name(store, member)?.into_iter().collect();
        found.insert(store.uuid(member)?, Gathered { origin: Origin::Owned, names, public: shown(store, member)?, routes: BTreeSet::new() });
    }
    for import in refs(store.list(namespace, namespace::ELEMENT_IMPORT)?) {
        budget.spend(1)?;
        // A stored import without its target is invalid and imports nothing; reporting it is the
        // import findings' work.
        let Some(element) = store.get(import, element_import::IMPORTED_ELEMENT)?.as_ref() else { continue };
        let alias = match store.get(import, element_import::ALIAS)? {
            Value::Str(alias) if !alias.is_empty() => Some(Box::from(&*alias)),
            _ => name(store, element)?,
        };
        let route = route(store, import, from, element, element_import::VISIBILITY)?;
        gather(&mut found, store.uuid(element)?, Origin::Explicit, alias, route);
    }
    for import in refs(store.list(namespace, namespace::PACKAGE_IMPORT)?) {
        budget.spend(1)?;
        let Some(package) = store.get(import, package_import::IMPORTED_PACKAGE)?.as_ref() else { continue };
        let route = route(store, import, from, package, package_import::VISIBILITY)?;
        // A package offers the members it makes visible: its own public ones.
        for member in refs(store.list(package, namespace::OWNED_MEMBER)?) {
            budget.spend(1)?;
            if shown(store, member)? {
                gather(&mut found, store.uuid(member)?, Origin::Package, name(store, member)?, route);
            }
        }
    }
    Ok(found.into_iter().map(|(identity, g)| candidate(identity, g)).collect())
}

/// Adds `route` and `name` to the candidate `identity` reached as `origin`, unless it is already
/// there by an earlier origin, whose names and visibility stand.
fn gather(found: &mut BTreeMap<Uuid, Gathered>, identity: Uuid, origin: Origin, name: Option<Box<str>>, route: ImportRoute) {
    let g = found.entry(identity).or_insert_with(|| Gathered { origin, names: BTreeSet::new(), public: false, routes: BTreeSet::new() });
    if g.origin == origin {
        g.names.extend(name);
        g.public |= route.public;
        g.routes.insert(route);
    }
}

/// The record of a gathered candidate.
fn candidate(identity: Uuid, g: Gathered) -> Candidate {
    Candidate { identity, origin: g.origin, names: g.names.into_iter().collect(), public: g.public, routes: g.routes.into_iter().collect() }
}

/// The route by `import`, held by the namespace `from`, to `to`, public when its `visibility` is.
fn route(store: &Store, import: Obj, from: Uuid, to: Obj, visibility: archforge_mof::PropId) -> Result<ImportRoute, Invalid> {
    let public = store.get(import, visibility)? == Value::Enum(VisibilityKind::Public.index());
    Ok(ImportRoute { relationship: store.uuid(import)?, from, to: store.uuid(to)?, public })
}

/// Whether an owned `member` is visible outside its namespace: whether it is public. A packageable
/// element's visibility redefines a named element's; the store holds one for every element.
fn shown(store: &Store, member: Obj) -> Result<bool, Invalid> {
    let packageable = store.universe().has(store.class_of(member)?, packageable_element::VISIBILITY);
    let visibility = store.get(member, if packageable { packageable_element::VISIBILITY } else { named_element::VISIBILITY })?;
    Ok(visibility == Value::Enum(VisibilityKind::Public.index()))
}

/// The name of `element`; none when it has none or an empty one.
fn name(store: &Store, element: Obj) -> Result<Option<Box<str>>, Invalid> {
    Ok(match store.get(element, named_element::NAME)? {
        Value::Str(name) if !name.is_empty() => Some(Box::from(&*name)),
        _ => None,
    })
}

/// The objects `values` refer to.
fn refs(values: Vec<Value>) -> impl Iterator<Item = Obj> {
    values.into_iter().filter_map(|v| v.as_ref())
}
