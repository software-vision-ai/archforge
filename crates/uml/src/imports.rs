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
//! A package that receives merges owns what they bring too (UML 2.5.1 §12.2.3.3): each result a
//! merged package contributes to is an owned member of it ([`crate::merge::contributions`]), by its
//! first source, its own element or else the first merged one by UUID, and public when one of its
//! sources is (T5), so its importers see what the merges made, admitted by the same rules. A result
//! none of its own elements matches is an element of its own ([`Candidate::made_by`]): neither the
//! element it was made from nor another package's result of it, so meeting them is a collision.
//!
//! A package import offers what the imported package passes on, so its members come through
//! routes of any length (design, "propagate removals downstream"). The imported packages are
//! resolved first, each once, deepest first: what one excludes is never passed on, and the answer
//! is the same in whatever order the imports are stored or found.
//!
//! The packages a namespace reaches fall into the strongly connected components of the import
//! graph ([`components`]), found without recursion, so a cycle is one component however it is
//! entered. A cyclic component, of packages that import one another round or of one that imports
//! itself, is resolved whole (design, "evaluate the complete component"): what its packages pass on
//! for sure and what they may pass on narrow each other until neither moves. When they meet, that
//! is the one stable answer. Where they still differ, no answer is the only one, and every
//! candidate it decides is left unresolved ([`Members::unresolved`], the design's
//! unresolvedNamespaceResolution), never answered by the order the cycle was walked in. Reaching
//! a limit fails the whole request ([`CandidatesError::Limit`], resourceLimit), and so does a
//! cancel of a cancellable budget ([`CandidatesError::Cancelled`]), which is no limit.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Invalid, Obj, Store, TypeRef, Universe, Uuid, Value};

use crate::effective::{Inspected, RouteEdge, RouteKind};
use crate::limits::{Budget, LimitReached, Stopped, depth};
use crate::merge::Failed;
use crate::merge::contributions::received;
use crate::merge::matching::MatchingError;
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

/// One identity a namespace may hold as a member: the authored element's UUID, the package whose
/// merges make it when it is a merged result no element of that package matches (an element of
/// its own, however many of its sources it shares with another), why it is there, its names in the
/// namespace (sorted, each once; none for an unnamed element), whether the namespace makes it
/// visible onward, and the imports it enters by, sorted (none when owned).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub identity: Uuid,
    pub made_by: Option<Uuid>,
    pub origin: Origin,
    pub names: Box<[Box<str>]>,
    pub public: bool,
    pub routes: Box<[ImportRoute]>,
}

/// What tells candidates apart: the authored identity and the package whose merges make it.
pub type Key = (Uuid, Option<Uuid>);

impl Candidate {
    /// Its [`Key`].
    pub fn key(&self) -> Key {
        (self.identity, self.made_by)
    }
}

/// Why the candidates could not be found: the request's work budget or depth ran out, the request
/// was cancelled, the store could not be read as its metamodel says, or a package's merges named an
/// element it does not hold. An import cycle is no reason: one without a stable answer leaves
/// candidates unresolved ([`Members::unresolved`]).
#[derive(Debug, Clone, PartialEq)]
pub enum CandidatesError {
    Limit(LimitReached),
    Cancelled,
    Store(Invalid),
    Unknown(Uuid),
}

impl From<MatchingError> for CandidatesError {
    /// Reading a package's merges stopped (a limit reached, or cancelled), could not read the
    /// store, or met an element it does not hold.
    fn from(error: MatchingError) -> Self {
        match error {
            MatchingError::Failed(Failed::Limit(limit)) => CandidatesError::Limit(limit),
            MatchingError::Failed(Failed::Cancelled) => CandidatesError::Cancelled,
            MatchingError::Store(invalid) => CandidatesError::Store(invalid),
            MatchingError::Unknown(uuid) => CandidatesError::Unknown(uuid),
        }
    }
}

impl From<LimitReached> for CandidatesError {
    /// A limit reached.
    fn from(limit: LimitReached) -> Self {
        CandidatesError::Limit(limit)
    }
}

impl From<Stopped> for CandidatesError {
    /// A limit reached, or the request cancelled: a cancellable budget reads its flag as each step
    /// spends, so a cancel stops the walk within [`crate::limits::CANCEL_EVERY`] units.
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::Limit(limit) => CandidatesError::Limit(limit),
            Stopped::Cancelled => CandidatesError::Cancelled,
        }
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

/// The candidates of `namespace`, ordered by key, each step spending one unit of `budget`,
/// those of resolving the packages it imports included. Where an import cycle it reaches has no
/// stable answer, they are every candidate the cycle may offer, with every name and route it may
/// give them; [`members`] says which of them are unresolved.
pub fn candidates(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Candidate>, CandidatesError> {
    Ok(resolved(store, namespace, budget)?.possible.into_iter().map(|(_, candidate)| candidate).collect())
}

/// A member a package passes on, with its element's metaclass.
type Offered = (ClassId, Candidate);

/// A namespace's package imports, each with the package it names, read once: imports without
/// their packages import nothing.
type Imports = Vec<(ImportRoute, Obj)>;

/// What a package passes on: the members it passes on in every stable answer of the cycles it
/// reaches, and, when that is more, those it passes on in some.
struct Passed {
    sure: Vec<Offered>,
    possible: Option<Vec<Offered>>,
}

impl Passed {
    /// A package passing on `sure` for sure and `possible` at most, settled when they are the same.
    fn new(sure: Vec<Offered>, possible: Vec<Offered>) -> Passed {
        let possible = (possible != sure).then_some(possible);
        Passed { sure, possible }
    }

    /// The members it passes on at most, with `high`, or for sure.
    fn bound(&self, high: bool) -> &[Offered] {
        match &self.possible {
            Some(possible) if high => possible,
            _ => &self.sure,
        }
    }
}

/// The candidates of a namespace with their elements' metaclasses, ordered by key: as many as
/// the import cycles it reaches may offer, as few as they offer for sure when that is fewer, and
/// the packages of the cycles without a stable answer, sorted, and what each package it reaches
/// passes on.
struct Found {
    possible: Vec<Offered>,
    sure: Option<Vec<Offered>>,
    unsettled: Vec<Uuid>,
    done: BTreeMap<Obj, Passed>,
}

/// The candidates of `namespace`, after every component it reaches by package imports is resolved,
/// each once and before those that import it. A chain of imports longer than the depth limit is
/// refused when its component is resolved, at the same length whatever order the chain is found in.
fn resolved(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Found, CandidatesError> {
    let mut done: BTreeMap<Obj, Passed> = BTreeMap::new();
    let (mut own, mut unsettled) = (Vec::new(), Vec::new());
    for Part { packages, cyclic, height } in decompose(store, namespace, budget)? {
        depth(height)?;
        if cyclic {
            let passed = settle(store, &packages, &done, budget)?;
            if passed.iter().any(|p| p.possible.is_some()) {
                unsettled.extend(packages.iter().map(|m| m.uuid));
            }
            done.extend(packages.iter().map(|m| m.package).zip(passed));
        }
        for Member { package, imports, .. } in packages {
            // The namespace's own component comes last, above every package it reaches.
            if package == namespace {
                own = imports;
            } else if !cyclic {
                let passed = pass_on(store, package, &imports, &done, budget)?;
                done.insert(package, passed);
            }
        }
    }
    unsettled.sort_unstable();
    let possible = gathered(store, namespace, &own, offers(&BTreeMap::new(), &[], &done, true), budget)?;
    let sure = if settled(&own, &done) { None } else { Some(gathered(store, namespace, &own, offers(&BTreeMap::new(), &[], &done, false), budget)?) };
    Ok(Found { possible, sure, unsettled, done })
}

/// Whether every package `imports` names passes on what it does in every stable answer.
fn settled(imports: &[(ImportRoute, Obj)], done: &BTreeMap<Obj, Passed>) -> bool {
    imports.iter().all(|(_, package)| done.get(package).is_none_or(|passed| passed.possible.is_none()))
}

/// What `package`, a component of its own, passes on: what it admits with a public route, as
/// `visible_members` says. Below a cycle without a stable answer, it passes on for sure what it
/// has for sure and nothing may keep out, and at most what it may have and nothing surely keeps out.
fn pass_on(
    store: &Store,
    package: Obj,
    imports: &[(ImportRoute, Obj)],
    done: &BTreeMap<Obj, Passed>,
    budget: &mut Budget,
) -> Result<Passed, CandidatesError> {
    let possible = gathered(store, package, imports, offers(&BTreeMap::new(), &[], done, true), budget)?;
    let may_keep_out = kept_out(store, &possible, budget)?;
    if settled(imports, done) {
        return Ok(Passed { sure: passes(possible, &may_keep_out), possible: None });
    }
    let sure = gathered(store, package, imports, offers(&BTreeMap::new(), &[], done, false), budget)?;
    let keeps_out = kept_out(store, &sure, budget)?;
    Ok(Passed::new(passes(sure, &may_keep_out), passes(possible, &keeps_out)))
}

/// What each package passes on, at most with `high` or else for sure: `inside`'s for the packages
/// `index` places in it, the component being settled, and `done`'s for the rest.
fn offers<'a>(
    index: &'a BTreeMap<Obj, usize>,
    inside: &'a [Vec<Offered>],
    done: &'a BTreeMap<Obj, Passed>,
    high: bool,
) -> impl Fn(Obj) -> &'a [Offered] {
    move |package| match index.get(&package) {
        Some(&at) => inside.get(at).map_or(&[], Vec::as_slice),
        None => done.get(&package).map_or(&[], |passed| passed.bound(high)),
    }
}

/// What the packages of a cyclic component pass on, by the alternating fixpoint: starting from
/// nothing for sure, what they may pass on is the least answer that keeps out only what the sure
/// members would, and what they pass on for sure the least answer that keeps out all the possible
/// members would. Each narrows the other, the possible answer retracting what the sure one keeps
/// out, until the sure answer stops growing. Where the two still differ, no stable answer is the
/// only one, and the order the cycle is walked in decides nothing.
fn settle(store: &Store, packages: &[Member], done: &BTreeMap<Obj, Passed>, budget: &mut Budget) -> Result<Vec<Passed>, CandidatesError> {
    let index = packages.iter().enumerate().map(|(at, m)| (m.package, at)).collect();
    let mut sure = vec![Vec::new(); packages.len()];
    loop {
        let possible = least(store, packages, &index, done, &sure, true, budget)?;
        let next = least(store, packages, &index, done, &possible, false, budget)?;
        if next == sure {
            return Ok(sure.into_iter().zip(possible).map(|(sure, possible)| Passed::new(sure, possible)).collect());
        }
        sure = next;
    }
}

/// The least that the component's `packages` pass on, from what other components pass on at most
/// (`high`) or for sure, while each package keeps out what it would exclude were the component to
/// pass on `assumed`, from the other bound. Reading a package costs one unit of `budget` besides
/// its steps, each time it is read, so a round over packages that hold nothing is counted too.
fn least(
    store: &Store,
    packages: &[Member],
    index: &BTreeMap<Obj, usize>,
    done: &BTreeMap<Obj, Passed>,
    assumed: &[Vec<Offered>],
    high: bool,
    budget: &mut Budget,
) -> Result<Vec<Vec<Offered>>, CandidatesError> {
    let mut kept = Vec::with_capacity(packages.len());
    for member in packages {
        budget.tick(1)?;
        let found = gathered(store, member.package, &member.imports, offers(index, assumed, done, !high), budget)?;
        kept.push(kept_out(store, &found, budget)?);
    }
    let mut passed = vec![Vec::new(); packages.len()];
    loop {
        let mut next = Vec::with_capacity(packages.len());
        for (member, out) in packages.iter().zip(&kept) {
            budget.tick(1)?;
            next.push(passes(gathered(store, member.package, &member.imports, offers(index, &passed, done, high), budget)?, out));
        }
        if next == passed {
            return Ok(passed);
        }
        passed = next;
    }
}

/// A strongly connected component of the package-import graph: its packages' UUIDs, sorted, and
/// whether it is cyclic, its packages importing one another round or its one package itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub packages: Box<[Uuid]>,
    pub cyclic: bool,
}

/// The components of the package-import graph that `namespace` reaches, its own included, each
/// package in exactly one. They come deepest first: each after every component it imports from,
/// then by their packages' UUIDs, so the answer is the same in whatever order the imports are
/// stored or found. Reading each package's imports spends one unit of `budget` an import; only the
/// budget or the store refuses, never a cycle.
pub fn components(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Component>, CandidatesError> {
    let parts = decompose(store, namespace, budget)?;
    Ok(parts.into_iter().map(|part| Component { packages: part.packages.iter().map(|m| m.uuid).collect(), cyclic: part.cyclic }).collect())
}

/// A package of the import graph, with its UUID and its package imports, read once.
struct Member {
    uuid: Uuid,
    package: Obj,
    imports: Imports,
}

/// A component as it is resolved: its packages ordered by UUID, whether it is cyclic, and the
/// longest chain of package imports from it to packages outside it.
struct Part {
    packages: Vec<Member>,
    cyclic: bool,
    height: u64,
}

/// A package met by the walk: the earliest-met package still open that it reaches (Tarjan's low
/// link, as a place in the order of meeting), and its component once closed.
struct Node {
    member: Member,
    low: usize,
    part: Option<usize>,
}

/// Tarjan's walk over the package-import graph, with explicit stacks in place of recursion: every
/// package met, in the order met; where each sits in that order; the packages met but not yet in a
/// component; the way down, each package with the next of its imports to follow; and the
/// components closed so far, deepest first, their packages still in `nodes`.
#[derive(Default)]
struct Walk {
    nodes: Vec<Node>,
    seen: BTreeMap<Obj, usize>,
    open: Vec<usize>,
    path: Vec<(usize, usize)>,
    parts: Vec<Part>,
}

/// The components of the package-import graph from `namespace`, its own last, deepest first and
/// then by their packages' UUIDs.
fn decompose(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Part>, CandidatesError> {
    let mut walk = Walk::default();
    walk.enter(store, namespace, budget)?;
    while let Some((at, next)) = walk.path.last_mut() {
        let at = *at;
        let imported = walk.nodes.get(at).and_then(|node| node.member.imports.get(*next)).map(|&(_, package)| package);
        *next = next.saturating_add(1);
        match imported.map(|package| (package, walk.seen.get(&package).copied())) {
            Some((package, None)) => walk.enter(store, package, budget)?,
            // A package met before reaches this one's low link only while it is open.
            Some((_, Some(met))) if walk.nodes.get(met).is_some_and(|node| node.part.is_none()) => walk.lower(at, met),
            Some(_) => {}
            None => {
                walk.path.pop();
                let low = walk.nodes.get(at).map_or(at, |node| node.low);
                if let Some(&(below, _)) = walk.path.last() {
                    walk.lower(below, low);
                }
                if low == at {
                    walk.close(at);
                }
            }
        }
    }
    let Walk { nodes, mut parts, .. } = walk;
    for node in nodes {
        if let Some(part) = node.part.and_then(|part| parts.get_mut(part)) {
            part.packages.push(node.member);
        }
    }
    for part in &mut parts {
        part.packages.sort_by_key(|member| member.uuid);
    }
    // Components of the same height import nothing from one another; the namespace's is the
    // highest, above every other it reaches.
    parts.sort_by(|a, b| a.height.cmp(&b.height).then_with(|| a.packages.iter().map(|m| m.uuid).cmp(b.packages.iter().map(|m| m.uuid))));
    Ok(parts)
}

impl Walk {
    /// Meets `package`: reads its imports, at one unit of `budget` each, and goes down into it.
    fn enter(&mut self, store: &Store, package: Obj, budget: &mut Budget) -> Result<(), CandidatesError> {
        let at = self.nodes.len();
        let member = Member { uuid: store.uuid(package)?, package, imports: package_imports(store, package, budget)? };
        self.nodes.push(Node { member, low: at, part: None });
        self.seen.insert(package, at);
        self.open.push(at);
        self.path.push((at, 0));
        Ok(())
    }

    /// Lowers the low link of the package at `at` to `low` when that is earlier.
    fn lower(&mut self, at: usize, low: usize) {
        if let Some(node) = self.nodes.get_mut(at) {
            node.low = node.low.min(low);
        }
    }

    /// Closes the component whose earliest-met package is at `root`: the open packages from it on.
    /// It is cyclic when one of its packages imports one in it; its height is one above the
    /// highest component it imports from, every one of which closed before it.
    fn close(&mut self, root: usize) {
        let id = self.parts.len();
        let mut members = Vec::new();
        while let Some(member) = self.open.pop() {
            if let Some(node) = self.nodes.get_mut(member) {
                node.part = Some(id);
            }
            members.push(member);
            if member == root {
                break;
            }
        }
        let (mut cyclic, mut height) = (false, 0);
        let imported = members.iter().filter_map(|&member| self.nodes.get(member)).flat_map(|node| node.member.imports.iter());
        for part in imported.filter_map(|(_, package)| self.seen.get(package).and_then(|&met| self.nodes.get(met)).and_then(|node| node.part)) {
            if part == id {
                cyclic = true;
            } else if let Some(below) = self.parts.get(part) {
                height = height.max(below.height.saturating_add(1));
            }
        }
        self.parts.push(Part { packages: Vec::new(), cyclic, height });
    }
}

/// The package imports of `namespace`, one unit of `budget` each.
fn package_imports(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Imports, CandidatesError> {
    let from = store.uuid(namespace)?;
    let mut imports = Vec::new();
    for import in refs(store.list(namespace, namespace::PACKAGE_IMPORT)?) {
        budget.tick(1)?;
        let Some(package) = store.get(import, package_import::IMPORTED_PACKAGE)?.as_ref() else { continue };
        imports.push((route(store, import, from, package, package_import::VISIBILITY)?, package));
    }
    Ok(imports)
}

/// The candidates of `namespace` with their elements' metaclasses, ordered by key: its owned
/// members, its ElementImports and what the packages of its `imports` pass on, as `offered` says.
fn gathered<'a>(
    store: &Store,
    namespace: Obj,
    imports: &[(ImportRoute, Obj)],
    offered: impl Fn(Obj) -> &'a [Offered],
    budget: &mut Budget,
) -> Result<Vec<Offered>, CandidatesError> {
    let from = store.uuid(namespace)?;
    let mut found: BTreeMap<Key, Gathered> = BTreeMap::new();
    for member in refs(store.list(namespace, namespace::OWNED_MEMBER)?) {
        budget.tick(1)?;
        let names = name(store, member)?.into_iter().collect();
        let class = store.class_of(member)?;
        found.insert(
            (store.uuid(member)?, None),
            Gathered { class, origin: Origin::Owned, names, public: shown(store, member)?, routes: BTreeSet::new() },
        );
    }
    found.extend(merged_members(store, namespace, budget)?);
    for import in refs(store.list(namespace, namespace::ELEMENT_IMPORT)?) {
        budget.tick(1)?;
        // A stored import without its target is invalid and imports nothing; reporting it is the
        // import findings' work.
        let Some(element) = store.get(import, element_import::IMPORTED_ELEMENT)?.as_ref() else { continue };
        let alias = match store.get(import, element_import::ALIAS)? {
            Value::Str(alias) if !alias.is_empty() => Some(Box::from(&*alias)),
            _ => name(store, element)?,
        };
        let route = route(store, import, from, element, element_import::VISIBILITY)?;
        gather(&mut found, ((store.uuid(element)?, None), store.class_of(element)?), Origin::Explicit, alias, route);
    }
    for (route, package) in imports {
        // A package offers what it passes on, under the names it has there; every imported package
        // is resolved before its importers, or with them in their cycle.
        for (class, member) in offered(*package) {
            budget.tick(1)?;
            gather(&mut found, (member.key(), *class), Origin::Package, member.names.iter().cloned(), *route);
        }
    }
    Ok(found.into_iter().map(|(key, g)| (g.class, candidate(key, g))).collect())
}

/// What the merges `namespace` receives bring it as owned members: each result a merged package
/// contributes to, by its first source, made by `namespace` when none of its own elements matches,
/// with its metaclass, its name, and public when one of its sources is (T5); none when it receives
/// no merges. Reading the merges spends from `budget`, and each source's visibility a unit.
fn merged_members(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<(Key, Gathered)>, CandidatesError> {
    // The graph's sources are not kept, so the revision they would be read at says nothing here.
    let Some(graph) = received(store, namespace, &Inspected::Working { history: 0, revision: 0 }, budget)? else { return Ok(Vec::new()) };
    let mut found = Vec::new();
    for result in graph.matched.iter().filter(|result| result.parent == Some(0) && !result.merged.is_empty()) {
        let mut public = false;
        for &source in result.receiving.iter().chain(&result.merged) {
            budget.tick(1)?;
            public |= store.by_uuid(source).map_or(Ok(false), |source| shown(store, source))?;
        }
        let Some(&identity) = result.receiving.iter().chain(&result.merged).next() else { continue };
        let made_by = result.receiving.is_empty().then(|| store.uuid(namespace)).transpose()?;
        let names = result.name.iter().cloned().collect();
        found.push(((identity, made_by), Gathered { class: result.metatype, origin: Origin::Owned, names, public, routes: BTreeSet::new() }));
    }
    Ok(found)
}

/// Adds `route` and `names` to the candidate `key` of metaclass `class` reached as `origin`,
/// unless it is already there by an earlier origin, whose names and visibility stand.
fn gather(
    found: &mut BTreeMap<Key, Gathered>,
    (key, class): (Key, ClassId),
    origin: Origin,
    names: impl IntoIterator<Item = Box<str>>,
    route: ImportRoute,
) {
    let g = found.entry(key).or_insert_with(|| Gathered { class, origin, names: BTreeSet::new(), public: false, routes: BTreeSet::new() });
    if g.origin == origin {
        g.names.extend(names);
        g.public |= route.public;
        g.routes.insert(route);
    }
}

/// The record of a gathered candidate.
fn candidate((identity, made_by): Key, g: Gathered) -> Candidate {
    Candidate { identity, made_by, origin: g.origin, names: g.names.into_iter().collect(), public: g.public, routes: g.routes.into_iter().collect() }
}

/// A candidate its namespace does not admit, and the identities that keep it out, sorted: the
/// other imported identities it cannot be told apart from (a collision, UML-I1) and the owned
/// members that cannot be told apart from it (shadowing), each merged result with the package
/// whose merges make it. At least one of the two is not empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excluded {
    pub candidate: Candidate,
    pub colliding: Box<[Uuid]>,
    pub shadowing: Box<[Uuid]>,
}

/// A candidate whose admission no stable answer settles (design, unresolvedNamespaceResolution): as
/// it is when the import cycles without one that its namespace reaches offer all they may, every
/// name and route included, and the packages of those cycles, sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved {
    pub candidate: Candidate,
    pub cycles: Box<[Uuid]>,
}

/// A namespace's members: the candidates it admits, those it excludes and those no stable answer
/// settles, each ordered by [`Key`]. Only the first two are its answer; a candidate is either
/// settled or unresolved, never both.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Members {
    pub admitted: Box<[Candidate]>,
    pub excluded: Box<[Excluded]>,
    pub unresolved: Box<[Unresolved]>,
}

impl Members {
    /// The members the namespace makes visible onward, UML's visibleMembers (UML-I2): each admitted
    /// member with a public route of its own, or owned and public. A member that only a private
    /// import brings stays here, and an excluded candidate is passed on by no import.
    pub fn visible_members(&self) -> impl Iterator<Item = &Candidate> {
        self.admitted.iter().filter(|member| member.public)
    }

    /// The names `identity` has in the namespace, UML's getNamesOfMember: its own name when owned,
    /// else the names its imports give it, whether it is admitted or excluded, or all they may give
    /// it when unresolved; none when no import reaches it.
    pub fn names_of_member(&self, identity: Uuid) -> &[Box<str>] {
        self.names_of((identity, None))
    }

    /// The names of the candidate `key`, as [`Members::names_of_member`] gives an element's.
    pub fn names_of(&self, key: Key) -> &[Box<str>] {
        let admitted = self.admitted.binary_search_by_key(&key, Candidate::key).ok().and_then(|i| self.admitted.get(i));
        let excluded = || self.excluded.binary_search_by_key(&key, |out| out.candidate.key()).ok().and_then(|i| self.excluded.get(i));
        let unresolved = || self.unresolved.binary_search_by_key(&key, |open| open.candidate.key()).ok().and_then(|i| self.unresolved.get(i));
        let candidate = admitted.or_else(|| excluded().map(|out| &out.candidate)).or_else(|| unresolved().map(|open| &open.candidate));
        candidate.map_or(&[], |candidate| &candidate.names)
    }
}

/// The members of `namespace`: its candidates, each compared with every other once for each name
/// they share, at one unit of `budget` a comparison, a repeated one included, after the units its
/// candidates cost; the work counted is the work done. Below an import cycle without a stable
/// answer, they are compared as it offers for sure and as it offers at most, and a candidate is
/// settled only when both give it the same outcome, which every stable answer then gives it too.
pub fn members(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Members, CandidatesError> {
    Ok(members_and_passed(store, namespace, budget)?.0)
}

/// Where an admitted imported identity comes from: every import edge that carries it to its
/// namespace, from the namespace's own imports on, each once, and where its routes end, for each
/// of the namespace's imports it enters by: at each package that owns it, or, by an element
/// import, at the identity itself. Beyond the namespace's own imports only public ones carry it,
/// a route through a cycle is followed once round, and none returns to the namespace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    pub edges: Box<[ImportRoute]>,
    /// The namespace's import, by its UUID, and the end of a route it starts.
    pub ends: Box<[(Uuid, Uuid)]>,
}

/// The members of `namespace`, as [`members`] gives them, and the [`Reach`] of each admitted
/// imported candidate, by its key: each route followed into what the package it imports passes on
/// for sure, at one unit of `budget` an edge. No package is resolved again.
pub fn members_reached(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<(Members, BTreeMap<Key, Reach>), CandidatesError> {
    let (found, done) = members_and_passed(store, namespace, budget)?;
    let receiver = store.uuid(namespace)?;
    let mut reached = BTreeMap::new();
    for candidate in found.admitted.iter().filter(|c| c.origin != Origin::Owned) {
        let (mut edges, mut ends) = (BTreeSet::new(), BTreeSet::new());
        for first in &candidate.routes {
            let (mut todo, mut seen) = (vec![(*first, candidate.origin == Origin::Explicit)], BTreeSet::new());
            while let Some((route, explicit)) = todo.pop() {
                budget.tick(1)?;
                // A route back to the namespace is none of its routes: a source's path passes no
                // package twice.
                if route.to == receiver || !seen.insert(route.relationship) {
                    continue;
                }
                edges.insert(route);
                if explicit {
                    ends.insert((first.relationship, candidate.identity));
                    continue;
                }
                let passed = store.by_uuid(route.to).and_then(|package| done.get(&package)).map_or(&[][..], |p| p.bound(false));
                let Some((_, held)) = passed.binary_search_by_key(&candidate.key(), |(_, c)| c.key()).ok().and_then(|i| passed.get(i)) else {
                    continue;
                };
                if held.origin == Origin::Owned {
                    ends.insert((first.relationship, route.to));
                }
                // A package passes a member on only by its public routes (UML-I2): a private import
                // carries nothing onward, whether or not the identity is public by another.
                todo.extend(held.routes.iter().filter(|r| r.public).map(|r| (*r, held.origin == Origin::Explicit)));
            }
        }
        reached.insert(candidate.key(), Reach { edges: edges.into_iter().collect(), ends: ends.into_iter().collect() });
    }
    Ok((found, reached))
}

/// The members of `namespace` and what each package it reaches passes on.
fn members_and_passed(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<(Members, BTreeMap<Obj, Passed>), CandidatesError> {
    let Found { possible, sure, unsettled, done } = resolved(store, namespace, budget)?;
    let (admitted, excluded) = admit(store, possible, budget)?;
    let admitted = admitted.into_iter().map(|(_, member)| member);
    let Some(sure) = sure else {
        return Ok((Members { admitted: admitted.collect(), excluded: excluded.into(), unresolved: [].into() }, done));
    };
    let (in_low, out_low) = admit(store, sure, budget)?;
    let in_both =
        |c: &Candidate| in_low.binary_search_by_key(&c.key(), |(_, m)| m.key()).ok().and_then(|i| in_low.get(i)).is_some_and(|(_, m)| m == c);
    let out_both =
        |x: &Excluded| out_low.binary_search_by_key(&x.candidate.key(), |y| y.candidate.key()).ok().and_then(|i| out_low.get(i)) == Some(x);
    let (admitted, open_in): (Vec<_>, Vec<_>) = admitted.partition(|c| in_both(c));
    let (excluded, open_out): (Vec<_>, Vec<_>) = excluded.into_iter().partition(|x| out_both(x));
    let mut open: Vec<Candidate> = open_in.into_iter().chain(open_out.into_iter().map(|x| x.candidate)).collect();
    open.sort_by_key(Candidate::key);
    let cycles: Box<[Uuid]> = unsettled.into();
    let unresolved = open.into_iter().map(|candidate| Unresolved { candidate, cycles: cycles.clone() }).collect();
    Ok((Members { admitted: admitted.into(), excluded: excluded.into(), unresolved }, done))
}

/// The candidates `found` split into those admitted, with their metaclasses, and those excluded,
/// each ordered by key, at one unit of `budget` a comparison.
fn admit(store: &Store, found: Vec<Offered>, budget: &mut Budget) -> Result<(Vec<Offered>, Vec<Excluded>), Stopped> {
    let (colliding, shadowing) = clashes(store, &found, budget)?;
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

/// The identities of `found` that their namespace excludes, at one unit of `budget` a comparison.
fn kept_out(store: &Store, found: &[Offered], budget: &mut Budget) -> Result<BTreeSet<Key>, Stopped> {
    let (colliding, shadowing) = clashes(store, found, budget)?;
    let clashing = colliding.iter().zip(&shadowing).map(|(c, s)| !c.is_empty() || !s.is_empty());
    Ok(found.iter().zip(clashing).filter(|(_, out)| *out).map(|((_, candidate), _)| candidate.key()).collect())
}

/// The members of `found` its namespace passes on: those with a public route that `out` does not
/// keep out.
fn passes(found: Vec<Offered>, out: &BTreeSet<Key>) -> Vec<Offered> {
    found.into_iter().filter(|(_, candidate)| candidate.public && !out.contains(&candidate.key())).collect()
}

/// For each candidate of `found`, by index, the other imported identities it cannot be told apart
/// from and the owned members that cannot be told apart from it, at one unit of `budget` a
/// comparison.
fn clashes(store: &Store, found: &[Offered], budget: &mut Budget) -> Result<(Vec<BTreeSet<Uuid>>, Vec<BTreeSet<Uuid>>), Stopped> {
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
            // UML-I1: each key is one candidate, so only distinct candidates are compared, a
            // lone one with none. A pair sharing several names is compared, and charged, once for
            // each; a repeat records nothing new.
            for &b in indices.iter().skip(at.saturating_add(1)) {
                budget.tick(1)?;
                let (Some((a_class, a_member)), Some((b_class, b_member))) = (found.get(a), found.get(b)) else { continue };
                if !related(store.universe(), *a_class, *b_class) {
                    continue;
                }
                match (a_member.origin == Origin::Owned, b_member.origin == Origin::Owned) {
                    // Owned members are members whatever their names; a clash between them is
                    // the findings' work.
                    (true, true) => {}
                    (true, false) => record(&mut shadowing, b, a_member),
                    (false, true) => record(&mut shadowing, a, b_member),
                    (false, false) => {
                        record(&mut colliding, a, b_member);
                        record(&mut colliding, b, a_member);
                    }
                }
            }
        }
    }
    Ok((colliding, shadowing))
}

/// Adds `other` to the set of the candidate at `index`: its identity and, for a merged result, the
/// package whose merges make it, which tells apart two results sharing their first source.
fn record(sets: &mut [BTreeSet<Uuid>], index: usize, other: &Candidate) {
    if let Some(set) = sets.get_mut(index) {
        set.extend(std::iter::once(other.identity).chain(other.made_by));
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
