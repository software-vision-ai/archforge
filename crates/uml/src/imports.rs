use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Invalid, Obj, Store, TypeRef, Universe, Uuid, Value};

use crate::effective::{Inspected, RouteEdge, RouteKind};
use crate::limits::{Budget, LimitReached, Stopped, depth};
use crate::merge::Failed;
use crate::merge::contributions::received;
use crate::merge::matching::MatchingError;
use crate::{VisibilityKind, element_import, named_element, namespace, package_import, packageable_element};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Origin {
    Owned,
    Explicit,
    Package,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImportRoute {
    pub relationship: Uuid,
    pub from: Uuid,
    pub to: Uuid,
    pub public: bool,
}

impl ImportRoute {
    pub fn edge(&self) -> RouteEdge {
        RouteEdge { relationship: self.relationship, kind: RouteKind::Import, from: self.from, to: self.to }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub identity: Uuid,
    pub made_by: Option<Uuid>,
    pub origin: Origin,
    pub names: Box<[Box<str>]>,
    pub public: bool,
    pub routes: Box<[ImportRoute]>,
}

pub type Key = (Uuid, Option<Uuid>);

impl Candidate {
    pub fn key(&self) -> Key {
        (self.identity, self.made_by)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CandidatesError {
    Limit(LimitReached),
    Cancelled,
    Store(Invalid),
    Unknown(Uuid),
}

impl From<MatchingError> for CandidatesError {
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
    fn from(limit: LimitReached) -> Self {
        CandidatesError::Limit(limit)
    }
}

impl From<Stopped> for CandidatesError {
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::Limit(limit) => CandidatesError::Limit(limit),
            Stopped::Cancelled => CandidatesError::Cancelled,
        }
    }
}

impl From<Invalid> for CandidatesError {
    fn from(invalid: Invalid) -> Self {
        CandidatesError::Store(invalid)
    }
}

struct Gathered {
    class: ClassId,
    origin: Origin,
    names: BTreeSet<Box<str>>,
    public: bool,
    routes: BTreeSet<ImportRoute>,
}

pub fn candidates(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Candidate>, CandidatesError> {
    Ok(resolved(store, namespace, budget)?.possible.into_iter().map(|(_, candidate)| candidate).collect())
}

type Offered = (ClassId, Candidate);

type Imports = Vec<(ImportRoute, Obj)>;

struct Passed {
    sure: Vec<Offered>,
    possible: Option<Vec<Offered>>,
}

impl Passed {
    fn new(sure: Vec<Offered>, possible: Vec<Offered>) -> Passed {
        let possible = (possible != sure).then_some(possible);
        Passed { sure, possible }
    }

    fn bound(&self, high: bool) -> &[Offered] {
        match &self.possible {
            Some(possible) if high => possible,
            _ => &self.sure,
        }
    }
}

struct Found {
    possible: Vec<Offered>,
    sure: Option<Vec<Offered>>,
    unsettled: Vec<Uuid>,
    done: BTreeMap<Obj, Passed>,
}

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

fn settled(imports: &[(ImportRoute, Obj)], done: &BTreeMap<Obj, Passed>) -> bool {
    imports.iter().all(|(_, package)| done.get(package).is_none_or(|passed| passed.possible.is_none()))
}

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    pub packages: Box<[Uuid]>,
    pub cyclic: bool,
}

pub fn components(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Component>, CandidatesError> {
    let parts = decompose(store, namespace, budget)?;
    Ok(parts.into_iter().map(|part| Component { packages: part.packages.iter().map(|m| m.uuid).collect(), cyclic: part.cyclic }).collect())
}

struct Member {
    uuid: Uuid,
    package: Obj,
    imports: Imports,
}

struct Part {
    packages: Vec<Member>,
    cyclic: bool,
    height: u64,
}

struct Node {
    member: Member,
    low: usize,
    part: Option<usize>,
}

#[derive(Default)]
struct Walk {
    nodes: Vec<Node>,
    seen: BTreeMap<Obj, usize>,
    open: Vec<usize>,
    path: Vec<(usize, usize)>,
    parts: Vec<Part>,
}

fn decompose(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<Part>, CandidatesError> {
    let mut walk = Walk::default();
    walk.enter(store, namespace, budget)?;
    while let Some((at, next)) = walk.path.last_mut() {
        let at = *at;
        let imported = walk.nodes.get(at).and_then(|node| node.member.imports.get(*next)).map(|&(_, package)| package);
        *next = next.saturating_add(1);
        match imported.map(|package| (package, walk.seen.get(&package).copied())) {
            Some((package, None)) => walk.enter(store, package, budget)?,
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
    parts.sort_by(|a, b| a.height.cmp(&b.height).then_with(|| a.packages.iter().map(|m| m.uuid).cmp(b.packages.iter().map(|m| m.uuid))));
    Ok(parts)
}

impl Walk {
    fn enter(&mut self, store: &Store, package: Obj, budget: &mut Budget) -> Result<(), CandidatesError> {
        let at = self.nodes.len();
        let member = Member { uuid: store.uuid(package)?, package, imports: package_imports(store, package, budget)? };
        self.nodes.push(Node { member, low: at, part: None });
        self.seen.insert(package, at);
        self.open.push(at);
        self.path.push((at, 0));
        Ok(())
    }

    fn lower(&mut self, at: usize, low: usize) {
        if let Some(node) = self.nodes.get_mut(at) {
            node.low = node.low.min(low);
        }
    }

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
        let Some(element) = store.get(import, element_import::IMPORTED_ELEMENT)?.as_ref() else { continue };
        let alias = match store.get(import, element_import::ALIAS)? {
            Value::Str(alias) if !alias.is_empty() => Some(Box::from(&*alias)),
            _ => name(store, element)?,
        };
        let route = route(store, import, from, element, element_import::VISIBILITY)?;
        gather(&mut found, ((store.uuid(element)?, None), store.class_of(element)?), Origin::Explicit, alias, route);
    }
    for (route, package) in imports {
        for (class, member) in offered(*package) {
            budget.tick(1)?;
            gather(&mut found, (member.key(), *class), Origin::Package, member.names.iter().cloned(), *route);
        }
    }
    Ok(found.into_iter().map(|(key, g)| (g.class, candidate(key, g))).collect())
}

fn merged_members(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Vec<(Key, Gathered)>, CandidatesError> {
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

fn candidate((identity, made_by): Key, g: Gathered) -> Candidate {
    Candidate { identity, made_by, origin: g.origin, names: g.names.into_iter().collect(), public: g.public, routes: g.routes.into_iter().collect() }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excluded {
    pub candidate: Candidate,
    pub colliding: Box<[Uuid]>,
    pub shadowing: Box<[Uuid]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved {
    pub candidate: Candidate,
    pub cycles: Box<[Uuid]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Members {
    pub admitted: Box<[Candidate]>,
    pub excluded: Box<[Excluded]>,
    pub unresolved: Box<[Unresolved]>,
}

impl Members {
    pub fn visible_members(&self) -> impl Iterator<Item = &Candidate> {
        self.admitted.iter().filter(|member| member.public)
    }

    pub fn names_of_member(&self, identity: Uuid) -> &[Box<str>] {
        self.names_of((identity, None))
    }

    pub fn names_of(&self, key: Key) -> &[Box<str>] {
        let admitted = self.admitted.binary_search_by_key(&key, Candidate::key).ok().and_then(|i| self.admitted.get(i));
        let excluded = || self.excluded.binary_search_by_key(&key, |out| out.candidate.key()).ok().and_then(|i| self.excluded.get(i));
        let unresolved = || self.unresolved.binary_search_by_key(&key, |open| open.candidate.key()).ok().and_then(|i| self.unresolved.get(i));
        let candidate = admitted.or_else(|| excluded().map(|out| &out.candidate)).or_else(|| unresolved().map(|open| &open.candidate));
        candidate.map_or(&[], |candidate| &candidate.names)
    }
}

pub fn members(store: &Store, namespace: Obj, budget: &mut Budget) -> Result<Members, CandidatesError> {
    Ok(members_and_passed(store, namespace, budget)?.0)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reach {
    pub edges: Box<[ImportRoute]>,
    pub ends: Box<[(Uuid, Uuid)]>,
}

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
                todo.extend(held.routes.iter().filter(|r| r.public).map(|r| (*r, held.origin == Origin::Explicit)));
            }
        }
        reached.insert(candidate.key(), Reach { edges: edges.into_iter().collect(), ends: ends.into_iter().collect() });
    }
    Ok((found, reached))
}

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

fn kept_out(store: &Store, found: &[Offered], budget: &mut Budget) -> Result<BTreeSet<Key>, Stopped> {
    let (colliding, shadowing) = clashes(store, found, budget)?;
    let clashing = colliding.iter().zip(&shadowing).map(|(c, s)| !c.is_empty() || !s.is_empty());
    Ok(found.iter().zip(clashing).filter(|(_, out)| *out).map(|((_, candidate), _)| candidate.key()).collect())
}

fn passes(found: Vec<Offered>, out: &BTreeSet<Key>) -> Vec<Offered> {
    found.into_iter().filter(|(_, candidate)| candidate.public && !out.contains(&candidate.key())).collect()
}

fn clashes(store: &Store, found: &[Offered], budget: &mut Budget) -> Result<(Vec<BTreeSet<Uuid>>, Vec<BTreeSet<Uuid>>), Stopped> {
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
            for &b in indices.iter().skip(at.saturating_add(1)) {
                budget.tick(1)?;
                let (Some((a_class, a_member)), Some((b_class, b_member))) = (found.get(a), found.get(b)) else { continue };
                if !related(store.universe(), *a_class, *b_class) {
                    continue;
                }
                match (a_member.origin == Origin::Owned, b_member.origin == Origin::Owned) {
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

fn record(sets: &mut [BTreeSet<Uuid>], index: usize, other: &Candidate) {
    if let Some(set) = sets.get_mut(index) {
        set.extend(std::iter::once(other.identity).chain(other.made_by));
    }
}

fn related(universe: &Universe, a: ClassId, b: ClassId) -> bool {
    universe.conforms(a, TypeRef::Class(b)) || universe.conforms(b, TypeRef::Class(a))
}

fn route(store: &Store, import: Obj, from: Uuid, to: Obj, visibility: archforge_mof::PropId) -> Result<ImportRoute, Invalid> {
    let public = store.get(import, visibility)? == Value::Enum(VisibilityKind::Public.index());
    Ok(ImportRoute { relationship: store.uuid(import)?, from, to: store.uuid(to)?, public })
}

fn shown(store: &Store, member: Obj) -> Result<bool, Invalid> {
    let packageable = store.universe().has(store.class_of(member)?, packageable_element::VISIBILITY);
    let visibility = store.get(member, if packageable { packageable_element::VISIBILITY } else { named_element::VISIBILITY })?;
    Ok(visibility == Value::Enum(VisibilityKind::Public.index()))
}

fn name(store: &Store, element: Obj) -> Result<Option<Box<str>>, Invalid> {
    Ok(match store.get(element, named_element::NAME)? {
        Value::Str(name) if !name.is_empty() => Some(Box::from(&*name)),
        _ => None,
    })
}

fn refs(values: Vec<Value>) -> impl Iterator<Item = Obj> {
    values.into_iter().filter_map(|v| v.as_ref())
}
