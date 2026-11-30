//! The members a namespace's imports offer it, before any is admitted (design, "Import candidate
//! discovery is separate from admitted namespace membership"): one [`Candidate`] for each authored
//! identity, from what the namespace owns, from its ElementImports and from its package imports,
//! with the names and the visibility it has there and the imports it enters by.
//!
//! Each identity is one record however many routes reach it (UML-I1): the routes are kept, never
//! the identity twice. An owned member keeps its own name and visibility. An identity that
//! ElementImports name takes their names and visibility instead of its package-import routes
//! (UML-I3): each import's alias, or the element's own name when it has none, all of them kept, and
//! public when at least one of those imports is.
//!
//! [`members`] then admits them (UML's importMembers and excludeCollisions): an owned member is
//! always a member, an imported identity is excluded when another imported identity cannot be told
//! apart from it, never by itself (UML-I1), or when an owned member cannot be (shadowing). Two
//! elements cannot be told apart when one's metaclass conforms to the other's and they share a
//! name in the namespace (UML's isDistinguishableFrom). What the namespace passes on is its
//! admitted members with a public route of their own (UML-I2): a private import passes nothing on,
//! and another, public, import does not change that.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Invalid, Obj, Store, TypeRef, Universe, Uuid, Value};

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

/// A candidate as it is gathered, with its element's metaclass.
struct Gathered {
    class: ClassId,
    origin: Origin,
    names: BTreeSet<Box<str>>,
    public: bool,
    routes: BTreeSet<ImportRoute>,
}

/// The candidates of `namespace`, ordered by identity, each step spending one unit of `budget`.
pub fn candidates(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Candidate>, CandidatesError> {
    Ok(gathered(store, namespace, budget)?.into_iter().map(|(_, candidate)| candidate).collect())
}

/// The candidates of `namespace` with their elements' metaclasses, ordered by identity.
fn gathered(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<(ClassId, Candidate)>, CandidatesError> {
    let from = store.uuid(namespace)?;
    let mut found: BTreeMap<Uuid, Gathered> = BTreeMap::new();
    for member in refs(store.list(namespace, namespace::OWNED_MEMBER)?) {
        budget.spend(1)?;
        let names = name(store, member)?.into_iter().collect();
        let class = store.class_of(member)?;
        found.insert(store.uuid(member)?, Gathered { class, origin: Origin::Owned, names, public: shown(store, member)?, routes: BTreeSet::new() });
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
        gather(&mut found, (store.uuid(element)?, store.class_of(element)?), Origin::Explicit, alias, route);
    }
    for import in refs(store.list(namespace, namespace::PACKAGE_IMPORT)?) {
        budget.spend(1)?;
        let Some(package) = store.get(import, package_import::IMPORTED_PACKAGE)?.as_ref() else { continue };
        let route = route(store, import, from, package, package_import::VISIBILITY)?;
        // A package offers the members it makes visible: its own public ones.
        for member in refs(store.list(package, namespace::OWNED_MEMBER)?) {
            budget.spend(1)?;
            if shown(store, member)? {
                gather(&mut found, (store.uuid(member)?, store.class_of(member)?), Origin::Package, name(store, member)?, route);
            }
        }
    }
    Ok(found.into_iter().map(|(identity, g)| (g.class, candidate(identity, g))).collect())
}

/// Adds `route` and `name` to the candidate `identity` of metaclass `class` reached as `origin`,
/// unless it is already there by an earlier origin, whose names and visibility stand.
fn gather(found: &mut BTreeMap<Uuid, Gathered>, (identity, class): (Uuid, ClassId), origin: Origin, name: Option<Box<str>>, route: ImportRoute) {
    let g = found.entry(identity).or_insert_with(|| Gathered { class, origin, names: BTreeSet::new(), public: false, routes: BTreeSet::new() });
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

/// A candidate its namespace does not admit, and the identities that keep it out, sorted: the
/// other imported identities it cannot be told apart from (a collision, UML-I1) and the owned
/// members that cannot be told apart from it (shadowing). At least one of the two is not empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excluded {
    pub candidate: Candidate,
    pub colliding: Box<[Uuid]>,
    pub shadowing: Box<[Uuid]>,
}

/// A namespace's members: the candidates it admits and those it excludes, each ordered by identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Members {
    pub admitted: Box<[Candidate]>,
    pub excluded: Box<[Excluded]>,
}

impl Members {
    /// The members the namespace makes visible onward, UML's visibleMembers (UML-I2): each admitted
    /// member with a public route of its own, or owned and public. A member that only a private
    /// import brings stays here, and an excluded candidate is passed on by no import.
    pub fn visible_members(&self) -> impl Iterator<Item = &Candidate> {
        self.admitted.iter().filter(|member| member.public)
    }

    /// The names `identity` has in the namespace, UML's getNamesOfMember: its own name when owned,
    /// else the names its imports give it, whether it is admitted or excluded; none when no import
    /// reaches it.
    pub fn names_of_member(&self, identity: Uuid) -> &[Box<str>] {
        let admitted = self.admitted.binary_search_by_key(&identity, |member| member.identity).ok().and_then(|i| self.admitted.get(i));
        let excluded = || self.excluded.binary_search_by_key(&identity, |out| out.candidate.identity).ok().and_then(|i| self.excluded.get(i));
        admitted.or_else(|| excluded().map(|out| &out.candidate)).map_or(&[], |candidate| &candidate.names)
    }
}

/// The members of `namespace`: its candidates, each compared once with every other that shares a
/// name with it, at one unit of `budget` a comparison, after the units its candidates cost.
pub fn members(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Members, CandidatesError> {
    let found = gathered(store, namespace, budget)?;
    // Only candidates that share a name can be indistinguishable: they are compared by name, each
    // name listing its candidates by rising index.
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, (_, candidate)) in found.iter().enumerate() {
        for name in &candidate.names {
            by_name.entry(name).or_default().push(i);
        }
    }
    let mut colliding = vec![BTreeSet::new(); found.len()];
    let mut shadowing = vec![BTreeSet::new(); found.len()];
    let mut compared = BTreeSet::new();
    for indices in by_name.values() {
        for (at, &a) in indices.iter().enumerate() {
            // UML-I1: each identity is one candidate, so only distinct identities are compared, a
            // lone one with none; a pair sharing several names is compared once.
            for &b in indices.iter().skip(at.saturating_add(1)) {
                if !compared.insert((a, b)) {
                    continue;
                }
                budget.spend(1)?;
                let (Some((a_class, a_member)), Some((b_class, b_member))) = (found.get(a), found.get(b)) else { continue };
                if !related(store.universe(), *a_class, *b_class) {
                    continue;
                }
                match (a_member.origin == Origin::Owned, b_member.origin == Origin::Owned) {
                    // Owned members are members whatever their names; a clash between them is
                    // the findings' work.
                    (true, true) => {}
                    (true, false) => record(&mut shadowing, b, a_member.identity),
                    (false, true) => record(&mut shadowing, a, b_member.identity),
                    (false, false) => {
                        record(&mut colliding, a, b_member.identity);
                        record(&mut colliding, b, a_member.identity);
                    }
                }
            }
        }
    }
    let (mut admitted, mut excluded) = (Vec::new(), Vec::new());
    for (((_, candidate), colliding), shadowing) in found.into_iter().zip(colliding).zip(shadowing) {
        if colliding.is_empty() && shadowing.is_empty() {
            admitted.push(candidate);
        } else {
            excluded.push(Excluded { candidate, colliding: colliding.into_iter().collect(), shadowing: shadowing.into_iter().collect() });
        }
    }
    Ok(Members { admitted: admitted.into(), excluded: excluded.into() })
}

/// Adds `identity` to the set of the candidate at `index`.
fn record(sets: &mut [BTreeSet<Uuid>], index: usize, identity: Uuid) {
    if let Some(set) = sets.get_mut(index) {
        set.insert(identity);
    }
}

/// Whether elements of the metaclasses `a` and `b` can clash by name: when either conforms to the
/// other, as an AssociationClass does to a Class, but not a Class and an Interface.
fn related(universe: &Universe, a: ClassId, b: ClassId) -> bool {
    universe.conforms(a, TypeRef::Class(b)) || universe.conforms(b, TypeRef::Class(a))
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
