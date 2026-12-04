//! Pages of an effective result (AR-657), in the page shape of a merge's findings
//! ([`crate::pages`]): at most [`PAGE_MAX`] entries in a stable order, the total and an opaque
//! cursor for the next page. A [`ResultCursor`] binds the result's context (a shown version's
//! commit included), the request it was resolved for, the list and the offset, sealed as the
//! findings' cursors are, so a cursor of another context or request, or one that does not read, is
//! refused as expired, never answered from another result. A result's sources expand the
//! provenance graph lazily, page by page: routes are counted, never listed, to find where a page
//! starts, all within a [`Budget`], and a list the budget or the depth cap cut short is never said
//! to be complete.

use std::collections::{BTreeMap, HashMap, HashSet};

use archforge_engine::Reason;
use archforge_mof::Uuid;

use super::{EffectiveResult, Inspected, LocalKey, Record, ResultContext, RouteEdge, RouteKind, SourceRef};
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
fn record_order(record: &Record) -> (&str, &[Uuid], &LocalKey) {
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
/// resolved for `request`. The sources come by owning path, then UUID; each one's routes are the
/// paths from the import or merge it enters by to its package that pass no package twice, each
/// package's routes in the order of their relationships' UUIDs. Where the routes reached hold no
/// cycle they are counted, so a page and the total cost as much as the graph's edges and the page's
/// routes, however many routes come before; else the routes are walked. An imported or merged
/// result, or a member of one, reads and follows only the edges that carry its root's sources
/// ([`super::Provenance::carriers`]), a unit of `budget` each, and a route past a merge edge only
/// merge edges, since a merge never brings what a package imports: no route it did not come by is
/// listed. Each edge spends a unit of
/// `budget`; a walk the budget or the depth cap cuts short answers what it found, not complete.
/// The budget is one never cancelled (what `Budget::new` makes): a page reads no cancel flag.
pub fn sources<'a>(
    result: &'a EffectiveResult,
    request: u64,
    of: &LocalKey,
    cursor: Option<&str>,
    size: usize,
    budget: &mut Budget<'static>,
) -> Result<Page<SourceRoute<'a>>, Refusal> {
    let subject = result.keys().position(|key| **key == *of).and_then(|at| u64::try_from(at).ok()).unwrap_or(u64::MAX);
    let listing = Listing { result, request, list: List::Sources, subject };
    let offset = listing.start(cursor, size)?;
    let mut sources: Vec<&SourceRef> = result.provenance.contributions.iter().filter(|c| *c.result == *of).map(|c| &c.source).collect();
    sources.sort_by(|a, b| (&a.path, a.source, a.route, a.package, &a.inspected).cmp(&(&b.path, b.source, b.route, b.package, &b.inspected)));
    // An imported or merged result, or a member of one, comes only by the edges that carry its root's sources.
    let root = std::iter::successors(Some(of), |key| key.parent().map(|parent| &**parent)).last().map_or(&[][..], LocalKey::sources);
    let carriers = &result.provenance.carriers;
    let entry = |element: &Uuid| carriers.binary_search_by_key(element, |(e, _)| *e).ok().and_then(|at| carriers.get(at));
    let found: Vec<&[usize]> = root.iter().filter_map(|element| entry(element).map(|(_, edges)| &**edges)).collect();
    let carried = (!found.is_empty()).then(|| found.concat());
    // It reads just those edges, by their places, a unit each; any other result reads every edge.
    let read = carried.as_ref().map_or(Ok(()), |edges| budget.spend(u64::try_from(edges.len()).unwrap_or(u64::MAX)));
    let mut graph: Vec<&RouteEdge> = match carried {
        Some(_) if read.is_err() => Vec::new(),
        Some(edges) => edges.iter().filter_map(|&at| result.provenance.routes.get(at)).collect(),
        None => result.provenance.routes.iter().collect(),
    };
    graph.sort_by_key(|edge| edge.relationship);
    graph.dedup_by_key(|edge| edge.relationship);
    let (mut out, mut merges): (BTreeMap<Uuid, Vec<&RouteEdge>>, BTreeMap<Uuid, Vec<&RouteEdge>>) = (BTreeMap::new(), BTreeMap::new());
    for &edge in &graph {
        out.entry(edge.from).or_default().push(edge);
        if edge.kind == RouteKind::Merge {
            merges.entry(edge.from).or_default().push(edge);
        }
    }
    out.values_mut().chain(merges.values_mut()).for_each(|edges| edges.sort_by_key(|edge| (edge.relationship, edge.to)));
    let found = Progress { skip: offset, want: size, routes: Vec::new(), seen: 0 };
    let mut walk = Walk { out: &out, merges: &merges, counts: HashMap::new(), budget, found };
    let complete = read.is_ok() && sources.into_iter().try_for_each(|source| walk.source(source, &graph)).is_ok();
    let Progress { routes: entries, seen: total, .. } = walk.found;
    if complete && offset > 0 && offset >= total {
        return Err(Refusal::ExpiredResult);
    }
    let reached = offset.saturating_add(entries.len());
    Ok(Page { offset, size, total, complete, entries, next: (!complete || reached < total).then(|| listing.cursor(reached)) })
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

/// A walk of the route graph: the edges out of each package, its merge edges alone, which a route
/// follows once it has passed a merge edge, the routes counted from a package to a target, past a
/// merge edge or not, kept for every source after, the budget and the page so far.
struct Walk<'g, 'a> {
    out: &'g BTreeMap<Uuid, Vec<&'a RouteEdge>>,
    merges: &'g BTreeMap<Uuid, Vec<&'a RouteEdge>>,
    counts: HashMap<(Uuid, Uuid, bool), usize>,
    budget: &'g mut Budget<'static>,
    found: Progress<'a>,
}

impl<'g, 'a> Walk<'g, 'a> {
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
        // The receiving package the route leaves is on its way from the start: no route returns to it.
        let start = || HashSet::from([edge.from]);
        let (on, path, merged) = (&mut start(), &mut vec![first], edge.kind == RouteKind::Merge);
        match self.count((edge.to, merged), source.package, 1, on) {
            Ok(n) => {
                let seen = self.found.seen.saturating_add(n);
                self.walk((edge.to, merged), (source, true), path, on)?;
                self.found.seen = seen;
                Ok(())
            }
            Err(Uncounted::Cycle) => self.walk((edge.to, merged), (source, false), path, &mut start()),
            Err(Uncounted::Cut) => Err(Cut),
        }
    }

    /// The routes from `at` to `target` that pass no package twice, merge edges alone when
    /// `merged`, past a merge edge, `level` packages down, `on` the packages on the way; refused
    /// when a package is met again on its own way.
    fn count(&mut self, (at, merged): (Uuid, bool), target: Uuid, level: u64, on: &mut HashSet<Uuid>) -> Result<usize, Uncounted> {
        if at == target {
            return Ok(1);
        }
        if let Some(n) = self.counts.get(&(at, target, merged)) {
            return Ok(*n);
        }
        depth(level).map_err(|_| Uncounted::Cut)?;
        if !on.insert(at) {
            return Err(Uncounted::Cycle);
        }
        let mut n = 0usize;
        for edge in self.edges(merged).get(&at).into_iter().flatten() {
            self.budget.spend(1).map_err(|_| Uncounted::Cut)?;
            let next = (edge.to, edge.kind == RouteKind::Merge);
            n = n.saturating_add(self.count(next, target, level.saturating_add(1), on)?);
        }
        on.remove(&at);
        self.counts.insert((at, target, merged), n);
        Ok(n)
    }

    /// The edges out of each package a route follows: merge edges alone once `merged`.
    fn edges(&self, merged: bool) -> &'g BTreeMap<Uuid, Vec<&'a RouteEdge>> {
        if merged { self.merges } else { self.out }
    }

    /// Walks the routes of `source` on from `at`, along `path`, merge edges alone when `merged`,
    /// passing no package on `on` again. When `counted`, a branch the page skips is skipped by its
    /// count and the walk ends with the page full; else every route is passed, so the walk counts
    /// them.
    fn walk(
        &mut self,
        (at, merged): (Uuid, bool),
        (source, counted): (&'a SourceRef, bool),
        path: &mut Vec<Uuid>,
        on: &mut HashSet<Uuid>,
    ) -> Result<(), Cut> {
        if at == source.package {
            self.found.pass(source, path);
            return Ok(());
        }
        depth(u64::try_from(path.len()).unwrap_or(u64::MAX)).map_err(|_| Cut)?;
        if !on.insert(at) {
            return Ok(());
        }
        let out = self.edges(merged);
        for edge in out.get(&at).into_iter().flatten() {
            if counted && self.found.routes.len() == self.found.want {
                break;
            }
            self.budget.spend(1).map_err(|_| Cut)?;
            let next = (edge.to, edge.kind == RouteKind::Merge);
            let known = if edge.to == source.package { Some(1) } else { self.counts.get(&(edge.to, source.package, next.1)).copied() };
            if counted && let Some(n) = known.filter(|n| *n <= self.found.skip) {
                self.found.skip -= n;
                continue;
            }
            path.push(edge.relationship);
            self.walk(next, (source, counted), path, on)?;
            path.pop();
        }
        on.remove(&at);
        Ok(())
    }
}
