//! Pages of an effective result (AR-657), in the page shape of a merge's findings
//! ([`crate::pages`]): at most [`PAGE_MAX`] entries in a stable order, the total and an opaque
//! cursor for the next page. A [`ResultCursor`] binds the result's context (a shown version's
//! commit included), the request it was resolved for, the list and the offset, sealed as the
//! findings' cursors are, so a cursor of another context or request, or one that does not read, is
//! refused as expired, never answered from another result. A result's sources expand the
//! provenance graph lazily, page by page: routes are counted, never listed, to find where a page
//! starts, all within a [`Budget`], and a list the budget or the depth cap cut short is never said
//! to be complete. Pages read in turn through one [`Routes`] resume each where the last ended.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use archforge_engine::Reason;
use archforge_mof::Uuid;

use super::{EffectiveResult, Inspected, LocalKey, Path, Record, ResultContext, RouteEdge, SourceRef};
use crate::findings::Finding;
use crate::limits::{Budget, depth};
use crate::pages::{PAGE_MAX, open, seal};

/// What a result cursor's check is taken over besides its fields, so no other cursor reads as one.
const DOMAIN: &[u8] = b"archforge.result-cursor.1";

/// The lists of a result that are paged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    Members,
    Findings,
    Sources,
}

impl List {
    /// The lists in the order of the byte a cursor names each by.
    const ALL: [List; 3] = [List::Members, List::Findings, List::Sources];
}

/// Why no page is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A page size outside 1 to [`PAGE_MAX`].
    PageSize,
    /// A cursor that does not read, or was given for another context, request or result, or
    /// points past the list: the pages it continued are gone. The caller asks for the first page.
    ExpiredResult,
    /// A cursor of another list of the same result, or of another result's sources.
    OtherList,
}

impl Refusal {
    /// The reason a refusal carries: [`Reason::ExpiredResult`] for an expired cursor, else none.
    pub fn reason(self) -> Option<Reason> {
        (self == Refusal::ExpiredResult).then_some(Reason::ExpiredResult)
    }
}

/// Where the next page of a result's list starts, and what it is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultCursor {
    pub context: ResultContext,
    /// The request the result was resolved for.
    pub request: u64,
    pub list: List,
    /// For sources, the place of the result they are of in [`EffectiveResult::keys`]; else 0.
    pub subject: u64,
    /// The place in the list of the first entry of the next page, counted from 0.
    pub offset: usize,
}

impl ResultCursor {
    /// The cursor as it is given: project, package, request, list, subject, offset and the
    /// revision (0 with history and revision, or 1 with a version's commit), sealed in its domain.
    pub fn word(&self) -> String {
        let mut fields = [self.context.project.0, self.context.package.0].concat();
        fields.extend(self.request.to_be_bytes());
        fields.extend(List::ALL.iter().position(|l| *l == self.list).and_then(|at| u8::try_from(at).ok()));
        fields.extend(self.subject.to_be_bytes());
        fields.extend(u64::try_from(self.offset).unwrap_or(u64::MAX).to_be_bytes());
        match &self.context.inspected {
            Inspected::Working { history, revision } => {
                fields.push(0);
                fields.extend(history.to_be_bytes().into_iter().chain(revision.to_be_bytes()));
            }
            Inspected::Version { commit } => {
                fields.push(1);
                fields.extend(commit.as_bytes());
            }
        }
        seal(DOMAIN, &fields)
    }

    /// The cursor `word` gives, or none when it is no result cursor's word.
    pub fn read(word: &str) -> Option<ResultCursor> {
        let fields = open(DOMAIN, word)?;
        let rest = &mut fields.as_slice();
        let (project, package) = (Uuid(take(rest)?), Uuid(take(rest)?));
        let request = u64::from_be_bytes(take(rest)?);
        let [list] = take(rest)?;
        let list = *List::ALL.get(usize::from(list))?;
        let subject = u64::from_be_bytes(take(rest)?);
        let offset = usize::try_from(u64::from_be_bytes(take(rest)?)).ok()?;
        let inspected = match take(rest)? {
            [0] => Inspected::Working { history: u64::from_be_bytes(take(rest)?), revision: u64::from_be_bytes(take(rest)?) },
            [1] => Inspected::Version { commit: std::str::from_utf8(std::mem::take(rest)).ok()?.into() },
            _ => return None,
        };
        let context = ResultContext { project, inspected, package };
        rest.is_empty().then_some(ResultCursor { context, request, list, subject, offset })
    }
}

/// The first `N` bytes of `rest`, which is left with what follows them; none when it is shorter.
fn take<const N: usize>(rest: &mut &[u8]) -> Option<[u8; N]> {
    let (head, tail) = rest.split_first_chunk::<N>()?;
    *rest = tail;
    Some(*head)
}

/// One page of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page<T> {
    pub offset: usize,
    pub size: usize,
    /// The entries of the whole list, or, when not complete, those the walk reached.
    pub total: usize,
    /// Whether `total` counts the whole list: false when the budget or the depth cap cut the walk
    /// short, so more entries may follow than it says.
    pub complete: bool,
    pub entries: Vec<T>,
    /// The cursor of the next page, while entries follow or may follow.
    pub next: Option<ResultCursor>,
}

/// A list of one result, resolved for one request, that a cursor is bound to.
struct Listing<'a> {
    result: &'a EffectiveResult,
    request: u64,
    list: List,
    subject: u64,
}

impl Listing<'_> {
    /// The cursor of this list at `offset`.
    fn cursor(&self, offset: usize) -> ResultCursor {
        let context = self.result.header.context.clone();
        ResultCursor { context, request: self.request, list: self.list, subject: self.subject, offset }
    }

    /// Where a page of `size` entries starts: at 0 without a cursor, else where `cursor` says,
    /// when it is this list's. Refused before anything is listed.
    fn start(&self, cursor: Option<&str>, size: usize) -> Result<usize, Refusal> {
        if !(1..=PAGE_MAX).contains(&size) {
            return Err(Refusal::PageSize);
        }
        let Some(word) = cursor else { return Ok(0) };
        let cursor = ResultCursor::read(word).ok_or(Refusal::ExpiredResult)?;
        if (&cursor.context, cursor.request) != (&self.result.header.context, self.request) {
            return Err(Refusal::ExpiredResult);
        }
        if (cursor.list, cursor.subject) != (self.list, self.subject) {
            return Err(Refusal::OtherList);
        }
        Ok(cursor.offset)
    }

    /// The page of `size` of `items` at `cursor`, in the order of their `key`, whatever order the
    /// result holds them in.
    fn sorted<'a, T, K: Ord>(&self, items: &'a [T], key: impl Fn(&'a T) -> K, cursor: Option<&str>, size: usize) -> Result<Page<&'a T>, Refusal> {
        let offset = self.start(cursor, size)?;
        let mut all: Vec<&T> = items.iter().collect();
        all.sort_by_key(|a| key(a));
        if offset > 0 && offset >= all.len() {
            return Err(Refusal::ExpiredResult);
        }
        let entries = all.into_iter().skip(offset).take(size).collect();
        let next = offset.saturating_add(size);
        Ok(Page { offset, size, total: items.len(), complete: true, entries, next: (next < items.len()).then(|| self.cursor(next)) })
    }
}

/// A page of the members of the elements of `result`, resolved for `request`: by owning path,
/// then the UUIDs of their sources.
pub fn members<'a>(result: &'a EffectiveResult, request: u64, cursor: Option<&str>, size: usize) -> Result<Page<&'a Record>, Refusal> {
    Listing { result, request, list: List::Members, subject: 0 }.sorted(&result.members, record_order, cursor, size)
}

/// A record's place in a page: its owning path, its sources' UUIDs, then the rest of its key.
fn record_order(record: &Record) -> (&Path, &[Uuid], &LocalKey) {
    (&record.path, record.key.sources(), &record.key)
}

/// A page of the findings of `result`, resolved for `request`: by the owning path, then the UUIDs
/// of the sources (the one it concerns first), then the rule, the status and the other paths.
pub fn findings<'a>(result: &'a EffectiveResult, request: u64, cursor: Option<&str>, size: usize) -> Result<Page<&'a Finding>, Refusal> {
    let order = |f: &'a Finding| (f.paths.first(), &f.subjects, f.rule, f.status.word(), &f.paths, &f.inspected);
    Listing { result, request, list: List::Findings, subject: 0 }.sorted(&result.findings, order, cursor, size)
}

/// One route by which a source contributes to a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRoute<'a> {
    pub source: &'a SourceRef,
    /// The import and merge relationships from the receiving package to the source's package, in
    /// order: the one it enters by first. None for the receiving package's own source.
    pub route: Vec<Uuid>,
}

/// A page of the routes by which each source of the result `of` contributes to it, in `result`
/// resolved for `request`, read as [`Routes::page`] reads one.
pub fn sources<'a>(
    result: &'a EffectiveResult,
    request: u64,
    of: &LocalKey,
    cursor: Option<&str>,
    size: usize,
    budget: &mut Budget<'static>,
) -> Result<Page<SourceRoute<'a>>, Refusal> {
    Routes::new(result, request, of, budget).page(cursor, size, budget)
}

/// The routes by which each source of one result contributes to it, read a page at a time: the
/// sources in order, the edges they come by, the routes counted, the total and where the last page
/// ended are kept from one page to the next, so a page that starts where the last one ended resumes
/// there and costs its own routes and the sources it lists, however many come before (AR-878).
pub struct Routes<'a> {
    listing: Listing<'a>,
    sources: Vec<&'a SourceRef>,
    /// The edges the routes follow, by relationship, each once.
    graph: Vec<&'a RouteEdge>,
    /// The edges out of each package, by relationship.
    out: BTreeMap<Uuid, Vec<&'a RouteEdge>>,
    /// Whether the edges that carry the result were read within the budget.
    read: bool,
    counts: HashMap<(Uuid, Uuid), Counted<'a>>,
    reached: HashMap<(Uuid, Uuid), Option<HashMap<Uuid, usize>>>,
    /// The routes of all the sources, once a page has counted them all.
    total: Option<usize>,
    /// Where the page after the last one starts, and the source it starts in.
    resume: Option<Resume>,
}

/// Where a page starts, in the list and among the sources: its offset, the place of the source its
/// first route is of, and the routes of the sources before that one.
#[derive(Clone, Copy)]
struct Resume {
    offset: usize,
    source: usize,
    before: usize,
}

impl<'a> Routes<'a> {
    /// The routes of the sources of the result `of` in `result`, resolved for `request`. An
    /// imported or merged result, or a member of one, reads and follows only the edges that carry
    /// its root result ([`super::Provenance::carriers`]), a unit of `budget` each, so no route it did
    /// not come by is listed.
    pub fn new(result: &'a EffectiveResult, request: u64, of: &LocalKey, budget: &mut Budget<'static>) -> Routes<'a> {
        let subject = result.keys().position(|key| **key == *of).and_then(|at| u64::try_from(at).ok()).unwrap_or(u64::MAX);
        let listing = Listing { result, request, list: List::Sources, subject };
        let mut sources: Vec<&SourceRef> = result.provenance.contributions.iter().filter(|c| *c.result == *of).map(|c| &c.source).collect();
        sources.sort_by(|a, b| (&a.path, a.source, a.route, a.package, &a.inspected).cmp(&(&b.path, b.source, b.route, b.package, &b.inspected)));
        // An imported or merged result, or a member of one, comes only by the edges that carry its
        // root: the imports that bring it and the edges of the merges that make it.
        let root = std::iter::successors(Some(of), |key| key.parent().map(|parent| &**parent)).last();
        let carriers = &result.provenance.carriers;
        let entry = root.and_then(|root| carriers.binary_search_by(|c| (*c.result).cmp(root)).ok()).and_then(|at| carriers.get(at));
        let carried: Option<Vec<usize>> = entry.map(|c| c.imports.iter().chain(c.merges.iter().flat_map(|edges| edges.iter())).copied().collect());
        // It reads just those edges, by their places, a unit each; any other result reads every edge.
        let read = carried.as_ref().is_none_or(|edges| budget.spend(u64::try_from(edges.len()).unwrap_or(u64::MAX)).is_ok());
        let mut graph: Vec<&RouteEdge> = match carried {
            Some(_) if !read => Vec::new(),
            Some(edges) => edges.iter().filter_map(|&at| result.provenance.routes.get(at)).collect(),
            None => result.provenance.routes.iter().collect(),
        };
        graph.sort_by_key(|edge| edge.relationship);
        // Two lists of merge edges can share one, as a package's and that of a package it merges do.
        graph.dedup_by_key(|edge| edge.relationship);
        let mut out: BTreeMap<Uuid, Vec<&RouteEdge>> = BTreeMap::new();
        for &edge in &graph {
            out.entry(edge.from).or_default().push(edge);
        }
        out.values_mut().for_each(|edges| edges.sort_by_key(|edge| (edge.relationship, edge.to)));
        Routes { listing, sources, graph, out, read, counts: HashMap::new(), reached: HashMap::new(), total: None, resume: None }
    }

    /// The page of `size` routes at `cursor`, or the first. The sources come by owning path, then
    /// UUID; each one's routes are the paths from the import or merge it enters by to its package
    /// that pass no package twice, each package's routes in the order of their relationships'
    /// UUIDs. Where the routes reached hold no cycle they are counted: a source before or after
    /// the page by the routes from where it enters to every package, counted once for all the
    /// sources entering there, and a source the page lists by the routes to its own package, each
    /// edge leading there walked by the page and no other, so a page and the total cost as much as
    /// the graph's edges once for each way in and for each source the page lists, and the page's
    /// routes, however many routes or sources come before; else the routes are walked. A page that
    /// starts where the last one ended starts in the source that one ended in, and, once the total
    /// is known, ends with the page full. Each edge read spends a unit of `budget`; a walk the
    /// budget or the depth cap cuts short answers what it found, not complete. The budget is one
    /// never cancelled (what `Budget::new` makes): a page reads no cancel flag.
    pub fn page(&mut self, cursor: Option<&str>, size: usize, budget: &mut Budget<'static>) -> Result<Page<SourceRoute<'a>>, Refusal> {
        let offset = self.listing.start(cursor, size)?;
        let from = self.resume.filter(|r| r.offset == offset).unwrap_or(Resume { offset, source: 0, before: 0 });
        let found = Progress { skip: offset - from.before, want: size, routes: Vec::new(), seen: from.before };
        let mut walk = Walk { out: &self.out, counts: &mut self.counts, reached: &mut self.reached, budget, found };
        let (mut complete, mut resume) = (self.read, None);
        let unread: &[&SourceRef] = if self.read { self.sources.get(from.source..).unwrap_or_default() } else { &[] };
        for (at, &source) in (from.source..).zip(unread) {
            let full = walk.found.routes.len() == size;
            if full && self.total.is_some() {
                break;
            }
            let before = walk.found.seen;
            if walk.source(source, &self.graph).is_err() {
                complete = false;
                break;
            }
            if !full && walk.found.routes.len() == size {
                resume = Some(Resume { offset: offset.saturating_add(size), source: at, before });
            }
        }
        let Progress { routes: entries, seen, .. } = walk.found;
        let total = match (complete, self.total) {
            (true, Some(total)) => total,
            _ => seen,
        };
        if complete {
            self.total = Some(total);
        }
        self.resume = resume;
        if complete && offset > 0 && offset >= total {
            return Err(Refusal::ExpiredResult);
        }
        let reached = offset.saturating_add(entries.len());
        Ok(Page { offset, size, total, complete, entries, next: (!complete || reached < total).then(|| self.listing.cursor(reached)) })
    }
}

/// The budget or the depth cap cut a walk short.
struct Cut;

/// Why routes were not counted.
enum Uncounted {
    Cut,
    /// A package was met again on the way: its simple routes are walked, not counted.
    Cycle,
}

/// The routes a page skips and holds, and how many the walk passed.
struct Progress<'a> {
    skip: usize,
    want: usize,
    routes: Vec<SourceRoute<'a>>,
    seen: usize,
}

impl<'a> Progress<'a> {
    /// Passes a route of `source` along `route`: skipped while there are routes to skip, then
    /// held while the page has room.
    fn pass(&mut self, source: &'a SourceRef, route: &[Uuid]) {
        self.seen = self.seen.saturating_add(1);
        if self.skip > 0 {
            self.skip -= 1;
        } else if self.routes.len() < self.want {
            self.routes.push(SourceRoute { source, route: route.to_vec() });
        }
    }
}

/// The routes counted from a package to a target, and the edges out of the package that lead
/// there, in order, each with its routes: those a counted walk follows.
struct Counted<'a> {
    routes: usize,
    ways: Rc<[(&'a RouteEdge, usize)]>,
}

/// A walk of the route graph: the edges out of each package, the routes counted from a package to
/// a target, and those from where a route enters to every package, both kept for every source
/// after, the budget and the page so far.
struct Walk<'g, 'a> {
    out: &'g BTreeMap<Uuid, Vec<&'a RouteEdge>>,
    counts: &'g mut HashMap<(Uuid, Uuid), Counted<'a>>,
    /// By the receiving package a route leaves and the package it enters, the routes from there to
    /// each package they reach; none where they cannot all be counted at once ([`Walk::reach`]).
    reached: &'g mut HashMap<(Uuid, Uuid), Option<HashMap<Uuid, usize>>>,
    budget: &'g mut Budget<'static>,
    found: Progress<'a>,
}

impl<'a> Walk<'_, 'a> {
    /// Passes every route of `source`, which enters by one of `routes`, sorted by relationship, or
    /// is the package's own: counted, and walked only as far as the page needs, or, past a cycle,
    /// all walked.
    fn source(&mut self, source: &'a SourceRef, routes: &[&RouteEdge]) -> Result<(), Cut> {
        let Some(first) = source.route else {
            self.found.pass(source, &[]);
            return Ok(());
        };
        // A route edge the graph lacks leads nowhere: no route.
        let Some(&edge) = routes.binary_search_by_key(&first, |edge| edge.relationship).ok().and_then(|at| routes.get(at)) else { return Ok(()) };
        // A source wholly before the page, or after it, passes by its count from where it enters.
        let full = self.found.routes.len() == self.found.want;
        if (self.found.skip > 0 || full)
            && let Some(n) = self.reach(edge.from, edge.to)?.map(|reached| reached.get(&source.package).copied().unwrap_or(0))
            && (n <= self.found.skip || full)
        {
            self.found.skip -= n.min(self.found.skip);
            self.found.seen = self.found.seen.saturating_add(n);
            return Ok(());
        }
        // The receiving package the route leaves is on its way from the start: no route returns to it.
        let start = || HashSet::from([edge.from]);
        let (on, path) = (&mut start(), &mut vec![first]);
        match self.count(edge.to, source.package, 1, on) {
            Ok(n) => {
                let seen = self.found.seen.saturating_add(n);
                self.walk(edge.to, (source, true), path, on)?;
                self.found.seen = seen;
                Ok(())
            }
            Err(Uncounted::Cycle) => self.walk(edge.to, (source, false), path, &mut start()),
            Err(Uncounted::Cut) => Err(Cut),
        }
    }

    /// The routes from `start`, entered from the receiving package `from`, to each package they
    /// reach, passing no package twice and never `from` again: the packages reached ordered by a
    /// walk of their edges, each a unit of the budget, then each one's routes passed on along its
    /// edges, in that order reversed. None when a package is met again on its own way or the depth
    /// cap cuts a way short, so each source entering there is counted alone.
    fn reach(&mut self, from: Uuid, start: Uuid) -> Result<Option<&HashMap<Uuid, usize>>, Cut> {
        if !self.reached.contains_key(&(from, start)) {
            let mut order = (Vec::new(), HashSet::new());
            let reached = match self.order(start, 1, &mut HashSet::from([from]), &mut order) {
                Ok(()) => {
                    let mut routes = HashMap::from([(start, 1usize)]);
                    for at in order.0.iter().rev() {
                        let n = routes.get(at).copied().unwrap_or(0);
                        for edge in self.out.get(at).into_iter().flatten() {
                            let to = routes.entry(edge.to).or_default();
                            *to = to.saturating_add(n);
                        }
                    }
                    Some(routes)
                }
                Err(Uncounted::Cycle) => None,
                Err(Uncounted::Cut) => return Err(Cut),
            };
            self.reached.insert((from, start), reached);
        }
        Ok(self.reached.get(&(from, start)).and_then(Option::as_ref))
    }

    /// Puts `at`, `level` packages down, and every package reached from it that `order` lacks into
    /// `order`, each after all it reaches, with the set of those put; refused as a cycle when a
    /// package on the way, `on`, is met again, or the depth cap cuts the way short, and as cut when
    /// the budget runs out.
    fn order(&mut self, at: Uuid, level: u64, on: &mut HashSet<Uuid>, order: &mut (Vec<Uuid>, HashSet<Uuid>)) -> Result<(), Uncounted> {
        depth(level).map_err(|_| Uncounted::Cycle)?;
        if !on.insert(at) {
            return Err(Uncounted::Cycle);
        }
        for edge in self.out.get(&at).into_iter().flatten() {
            self.budget.spend(1).map_err(|_| Uncounted::Cut)?;
            if !order.1.contains(&edge.to) {
                self.order(edge.to, level.saturating_add(1), on, order)?;
            }
        }
        on.remove(&at);
        order.0.push(at);
        order.1.insert(at);
        Ok(())
    }

    /// The routes from `at` to `target` that pass no package twice, `level` packages down, `on`
    /// the packages on the way; refused when a package is met again on its own way. Kept with the
    /// edges out of `at` that lead to `target`.
    fn count(&mut self, at: Uuid, target: Uuid, level: u64, on: &mut HashSet<Uuid>) -> Result<usize, Uncounted> {
        if at == target {
            return Ok(1);
        }
        if let Some(counted) = self.counts.get(&(at, target)) {
            return Ok(counted.routes);
        }
        depth(level).map_err(|_| Uncounted::Cut)?;
        if !on.insert(at) {
            return Err(Uncounted::Cycle);
        }
        let (mut routes, mut ways) = (0usize, Vec::new());
        let out = self.out;
        for &edge in out.get(&at).into_iter().flatten() {
            self.budget.spend(1).map_err(|_| Uncounted::Cut)?;
            let n = self.count(edge.to, target, level.saturating_add(1), on)?;
            if n > 0 {
                routes = routes.saturating_add(n);
                ways.push((edge, n));
            }
        }
        on.remove(&at);
        self.counts.insert((at, target), Counted { routes, ways: ways.into() });
        Ok(routes)
    }

    /// Walks the routes of `source` on from `at`, along `path`. When `counted`, only along the
    /// edges that lead to its package, which pass no package twice, a branch the page skips skipped
    /// by its count, and the walk ends with the page full; else along every edge, passing no package
    /// on `on` again, and every route is passed, so the walk counts them.
    fn walk(&mut self, at: Uuid, (source, counted): (&'a SourceRef, bool), path: &mut Vec<Uuid>, on: &mut HashSet<Uuid>) -> Result<(), Cut> {
        if at == source.package {
            self.found.pass(source, path);
            return Ok(());
        }
        depth(u64::try_from(path.len()).unwrap_or(u64::MAX)).map_err(|_| Cut)?;
        if counted {
            let ways = self.counts.get(&(at, source.package)).map(|counted| Rc::clone(&counted.ways)).unwrap_or_default();
            for &(edge, n) in ways.iter() {
                if self.found.routes.len() == self.found.want {
                    break;
                }
                self.budget.spend(1).map_err(|_| Cut)?;
                if n <= self.found.skip {
                    self.found.skip -= n;
                    continue;
                }
                path.push(edge.relationship);
                self.walk(edge.to, (source, true), path, on)?;
                path.pop();
            }
            return Ok(());
        }
        if !on.insert(at) {
            return Ok(());
        }
        let out = self.out;
        for edge in out.get(&at).into_iter().flatten() {
            self.budget.spend(1).map_err(|_| Cut)?;
            path.push(edge.relationship);
            self.walk(edge.to, (source, false), path, on)?;
            path.pop();
        }
        on.remove(&at);
        Ok(())
    }
}
