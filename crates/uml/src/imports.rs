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
//!
//! A package import offers what the imported package passes on, so its members come through
//! routes of any length (design, "propagate removals downstream"). The imported packages are
//! resolved first, each once, deepest first: what one excludes is never passed on, and the answer
//! is the same in whatever order the imports are stored or found. An import cycle is not resolved
//! here; it is refused, never answered by the order it was walked in.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Invalid, Obj, Store, TypeRef, Universe, Uuid, Value};

use crate::effective::{RouteEdge, RouteKind};
use crate::limits::{Budget, LimitReached, depth};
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

/// Why the candidates could not be found: the request's work budget or depth ran out, the store
/// could not be read as its metamodel says, or the namespace's imports reach a package that imports
/// back along the way, which this resolver does not settle.
#[derive(Debug, Clone, PartialEq)]
pub enum CandidatesError {
    Limit(LimitReached),
    Store(Invalid),
    Cycle,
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

/// The candidates of `namespace`, ordered by identity, each step spending one unit of `budget`,
/// those of resolving the packages it imports included.
pub fn candidates(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Candidate>, CandidatesError> {
    Ok(resolved(store, namespace, budget)?.into_iter().map(|(_, candidate)| candidate).collect())
}

/// A member a package passes on, with its element's metaclass.
type Offered = (ClassId, Candidate);

/// A namespace's package imports, each with the package it names, read once: imports without
/// their packages import nothing.
type Imports = Vec<(ImportRoute, Obj)>;

/// A package resolved: what it passes on and its longest chain of package imports.
struct Resolved {
    passed_on: Vec<Offered>,
    height: u64,
}

/// The candidates of `namespace` with their elements' metaclasses, ordered by identity, after every
/// package it reaches by package imports is resolved, each once and before those that import it.
fn resolved(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Offered>, CandidatesError> {
    let imports = package_imports(store, namespace, budget)?;
    let mut done = BTreeMap::new();
    for &(_, package) in &imports {
        resolve(store, package, &mut done, budget)?;
    }
    depth(height(&imports, &done))?;
    gathered(store, namespace, &imports, &done, budget)
}

/// Resolves `package` into `done`, after every package it reaches that `done` does not hold yet,
/// depth first without recursion. A package met again on its own way is a cycle; one that imports
/// the namespace being resolved meets it again on the way back. A chain of imports longer than the
/// depth limit is refused when its package is resolved, at the same length whatever order the
/// chain is found in.
fn resolve(store: &Store, package: Obj, done: &mut BTreeMap<Obj, Resolved>, budget: &mut Budget) -> Result<(), CandidatesError> {
    if done.contains_key(&package) {
        return Ok(());
    }
    // The packages on the way from `package`, each with its imports and the next one to follow.
    let mut path: Vec<(Obj, Imports, usize)> = vec![(package, package_imports(store, package, budget)?, 0)];
    let mut on_path = BTreeSet::from([package]);
    while let Some((_, imports, next)) = path.last_mut() {
        if let Some(&(_, imported)) = imports.get(*next) {
            *next = next.saturating_add(1);
            if on_path.contains(&imported) {
                return Err(CandidatesError::Cycle);
            }
            if !done.contains_key(&imported) {
                path.push((imported, package_imports(store, imported, budget)?, 0));
                on_path.insert(imported);
            }
            continue;
        }
        if let Some((namespace, imports, _)) = path.pop() {
            on_path.remove(&namespace);
            let height = height(&imports, done);
            depth(height)?;
            // What it passes on is what it admits with a public route, as `visible_members` says.
            let found = gathered(store, namespace, &imports, done, budget)?;
            let passed_on = admit(store, found, budget)?.0.into_iter().filter(|(_, member)| member.public).collect();
            done.insert(namespace, Resolved { passed_on, height });
        }
    }
    Ok(())
}

/// The longest chain of package imports from a namespace with `imports`, whose packages `done` holds.
fn height(imports: &[(ImportRoute, Obj)], done: &BTreeMap<Obj, Resolved>) -> u64 {
    imports.iter().filter_map(|(_, package)| done.get(package)).map(|r| r.height.saturating_add(1)).max().unwrap_or(0)
}

/// The package imports of `namespace`, one unit of `budget` each.
fn package_imports(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Imports, CandidatesError> {
    let from = store.uuid(namespace)?;
    let mut imports = Vec::new();
    for import in refs(store.list(namespace, namespace::PACKAGE_IMPORT)?) {
        budget.spend(1)?;
        let Some(package) = store.get(import, package_import::IMPORTED_PACKAGE)?.as_ref() else { continue };
        imports.push((route(store, import, from, package, package_import::VISIBILITY)?, package));
    }
    Ok(imports)
}

/// The candidates of `namespace` with their elements' metaclasses, ordered by identity: its owned
/// members, its ElementImports and what the packages of its `imports` pass on, as `done` holds them.
fn gathered(
    store: &Store,
    namespace: Obj,
    imports: &[(ImportRoute, Obj)],
    done: &BTreeMap<Obj, Resolved>,
    budget: &mut Budget,
) -> Result<Vec<Offered>, CandidatesError> {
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
    for (route, package) in imports {
        // A package offers what it passes on, under the names it has there; every imported package
        // is resolved before its importers.
        for (class, member) in done.get(package).map_or(&[][..], |r| &r.passed_on) {
            budget.spend(1)?;
            gather(&mut found, (member.identity, *class), Origin::Package, member.names.iter().cloned(), *route);
        }
    }
    Ok(found.into_iter().map(|(identity, g)| (g.class, candidate(identity, g))).collect())
}

/// Adds `route` and `names` to the candidate `identity` of metaclass `class` reached as `origin`,
/// unless it is already there by an earlier origin, whose names and visibility stand.
fn gather(
    found: &mut BTreeMap<Uuid, Gathered>,
    (identity, class): (Uuid, ClassId),
    origin: Origin,
    names: impl IntoIterator<Item = Box<str>>,
    route: ImportRoute,
) {
    let g = found.entry(identity).or_insert_with(|| Gathered { class, origin, names: BTreeSet::new(), public: false, routes: BTreeSet::new() });
    if g.origin == origin {
        g.names.extend(names);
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

/// The members of `namespace`: its candidates, each compared with every other once for each name
/// they share, at one unit of `budget` a comparison, a repeated one included, after the units its
/// candidates cost; the work counted is the work done.
pub fn members(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Members, CandidatesError> {
    let (admitted, excluded) = admit(store, resolved(store, namespace, budget)?, budget)?;
    Ok(Members { admitted: admitted.into_iter().map(|(_, member)| member).collect(), excluded: excluded.into() })
}

/// The candidates `found` split into those admitted, with their metaclasses, and those excluded,
/// each ordered by identity, at one unit of `budget` a comparison.
fn admit(store: &Store, found: Vec<Offered>, budget: &mut Budget) -> Result<(Vec<Offered>, Vec<Excluded>), LimitReached> {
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
    for indices in by_name.values() {
        for (at, &a) in indices.iter().enumerate() {
            // UML-I1: each identity is one candidate, so only distinct identities are compared, a
            // lone one with none. A pair sharing several names is compared, and charged, once for
            // each; a repeat records nothing new.
            for &b in indices.iter().skip(at.saturating_add(1)) {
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
    for (((class, candidate), colliding), shadowing) in found.into_iter().zip(colliding).zip(shadowing) {
        if colliding.is_empty() && shadowing.is_empty() {
            admitted.push((class, candidate));
        } else {
            excluded.push(Excluded { candidate, colliding: colliding.into_iter().collect(), shadowing: shadowing.into_iter().collect() });
        }
    }
    Ok((admitted, excluded))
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
