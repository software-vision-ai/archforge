//! Pages of an effective result (AR-657): 99, 100 and 101 members; the same order for any
//! insertion order; a cursor of another context, request, version commit, list or result, or one
//! that does not read, refused; a 24-level merge diamond paged within the budget, its first and
//! last page alike; routes through a cycle walked once each; a list the budget cut short never
//! complete; a merge edge in two carrier lists one edge (AR-873); paths ordered as agents read them
//! (399-L); a deep merge lattice's pages each costing their own routes, asked alone or read in turn
//! (AR-878).

#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;

use archforge_engine::Reason;
use archforge_mof::Uuid;
use archforge_uml::effective::pages::{self, List, Page, Refusal, ResultCursor};
use archforge_uml::effective::{
    Carriers, Completeness, Contribution, EffectiveResult, Header, Inspected, LocalKey, Origins, Path, Provenance, Record, ResultContext, Role,
    RouteEdge, RouteKind, SourceRef, Status,
};
use archforge_uml::findings::{Finding, FindingStatus};
use archforge_uml::limits::{Budget, MAX_WORK};
use archforge_uml::{CLASS, PROPERTY};

/// The display path these names, written with `::` between them, make.
fn at(shown: &str) -> Path {
    shown.split("::").collect()
}

/// A UUID from `n`, ordered as `n`.
fn id(n: u64) -> Uuid {
    let mut bytes = [0u8; 16];
    bytes[8..].copy_from_slice(&n.to_be_bytes());
    Uuid(bytes)
}

/// The working context of package 2 in project 1 at revision `revision`.
fn context(revision: u64) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision }, package: id(2) }
}

/// An empty result in `context`.
fn result(context: ResultContext) -> EffectiveResult {
    EffectiveResult {
        header: Header { context, completeness: Completeness::Whole, status: Status::NotChecked, path: at("Model::Sales") },
        elements: Vec::new(),
        members: Vec::new(),
        relationships: Vec::new(),
        provenance: Provenance::default(),
        findings: Vec::new(),
        unresolved_paths: Vec::new(),
    }
}

/// The class element Order.
fn order() -> Arc<LocalKey> {
    Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(10)]))
}

/// `n` members of Order and of Invoice, the source of each its number from 1000, in an order
/// mixed by `mix`: Invoice's under "Model::Sales::Invoice", which comes first, Order's under
/// "Model::Sales::Order".
fn with_members(n: u64, mix: impl Fn(&mut Vec<u64>)) -> EffectiveResult {
    let mut out = result(context(1));
    let (order, invoice) = (order(), Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(11)])));
    let mut numbers: Vec<u64> = (0..n).collect();
    mix(&mut numbers);
    for i in numbers {
        let (holder, path) = if i % 2 == 0 { (&order, "Model::Sales::Order") } else { (&invoice, "Model::Sales::Invoice") };
        let key = Arc::new(LocalKey::new(Role::Member, PROPERTY, Some(Arc::clone(holder)), [id(1000 + i)]));
        out.members.push(Record {
            key,
            names: [format!("m{i}").into()].into(),
            path: at(path),
            origins: Origins { local: true, ..Origins::default() },
            ty: None,
        });
    }
    out
}

/// Every member of `result` paged 100 at a time from the first page, with the pages.
fn all_members(result: &EffectiveResult) -> (Vec<String>, Vec<Page<&Record>>) {
    let (mut names, mut pages, mut cursor) = (Vec::new(), Vec::new(), None::<String>);
    loop {
        let page = pages::members(result, 7, cursor.as_deref(), 100).unwrap();
        names.extend(page.entries.iter().flat_map(|r| r.names.iter().map(ToString::to_string)));
        cursor = page.next.as_ref().map(ResultCursor::word);
        pages.push(page);
        if cursor.is_none() {
            return (names, pages);
        }
    }
}

/// 99 and 100 members are one page with no cursor after it; 101 are two, the second with the
/// last one, each page with the total and complete.
#[test]
fn ninety_nine_a_hundred_and_a_hundred_and_one_members() {
    for (n, sizes) in [(99, vec![99]), (100, vec![100]), (101, vec![100, 1])] {
        let r = with_members(n, |_| ());
        let (names, pages) = all_members(&r);
        assert_eq!(pages.iter().map(|p| p.entries.len()).collect::<Vec<_>>(), sizes, "{n}");
        assert!(pages.iter().all(|p| p.total == r.members.len() && p.complete && p.size == 100), "{n}");
        assert_eq!(pages.iter().map(|p| p.offset).collect::<Vec<_>>(), (0..sizes.len()).map(|i| i * 100).collect::<Vec<_>>(), "{n}");
        assert_eq!(names.len(), r.members.len(), "{n}: each member once");
    }
}

/// The members come by owning path, then source UUID, in whatever order the result holds them:
/// Invoice's before Order's, each by its source's number.
#[test]
fn the_order_is_the_same_for_any_insertion_order() {
    let (first, _) = all_members(&with_members(101, |_| ()));
    let odd: Vec<String> = (0..101).filter(|i| i % 2 == 1).chain((0..101).filter(|i| i % 2 == 0)).map(|i| format!("m{i}")).collect();
    assert_eq!(first, odd, "owning path, then UUID");
    let mixes: [fn(&mut Vec<u64>); 3] = [|v| v.reverse(), |v| v.rotate_left(37), |v| v.sort_by_key(|i| (i * 7919) % 101)];
    for mix in mixes {
        assert_eq!(all_members(&with_members(101, mix)).0, first);
    }
    // Findings: by owning path, then the sources, whatever order the result holds them in.
    let finding = |path: &str, subject: u64| Finding {
        rule: "merge.property.C1",
        status: FindingStatus::Violation,
        subjects: [id(subject)].into(),
        paths: [archforge_uml::findings::Site::Element(path.split("::").collect())].into(),
        inspected: context(1).inspected,
    };
    let mut r = result(context(1));
    r.findings = vec![finding("B", 1), finding("A", 2), finding("A", 1)];
    let first: Vec<Finding> = pages::findings(&r, 7, None, 100).unwrap().entries.into_iter().cloned().collect();
    assert_eq!(first, [finding("A", 1), finding("A", 2), finding("B", 1)]);
    r.findings.reverse();
    assert_eq!(pages::findings(&r, 7, None, 100).unwrap().entries.into_iter().cloned().collect::<Vec<_>>(), first);
}

/// Members and a result's sources come by their paths as agents read them, joined by `::`, so
/// `Model::Sales-EU` comes before `Model::Sales::Order` ('-' before ':'), as before paths were kept
/// by their names (399-L); paths that read alike, by their names.
#[test]
fn paths_order_as_agents_read_them() {
    let mut r = result(ResultContext { package: id(100), ..context(1) });
    for (n, path) in [(20, "Model::Sales::Order"), (21, "Model::Sales-EU")] {
        let key = Arc::new(LocalKey::new(Role::Member, PROPERTY, Some(order()), [id(n)]));
        r.members.push(Record { key, names: [format!("m{n}").into()].into(), path: at(path), origins: Origins::default(), ty: None });
    }
    assert_eq!(all_members(&r).0, ["m21", "m20"], "Sales-EU's first");
    let member = Arc::new(LocalKey::new(Role::Member, PROPERTY, Some(order()), [id(10), id(11)]));
    for (n, path) in [(10, "Model::Sales::Order::id"), (11, "Model::Sales-EU::Order::id")] {
        let source = SourceRef { source: id(n), package: id(100), inspected: context(1).inspected, route: None, path: at(path) };
        r.provenance.contributions.push(Contribution { result: Arc::clone(&member), source });
    }
    let page = pages::sources(&r, 7, &member, None, 100, &mut Budget::new()).unwrap();
    assert_eq!(page.entries.iter().map(|e| e.source.source).collect::<Vec<_>>(), [id(11), id(10)], "Sales-EU's first");
    let (whole, split): (Path, Path) = (["Model", "Sales::Order"].into_iter().collect(), at("Model::Sales::Order"));
    assert_eq!((whole.to_string() == split.to_string(), split < whole), (true, true), "read alike, by their names");
}

/// A cursor is answered only for the result it was given for: another revision, project,
/// package, version commit or request is expired, as is one that does not read or points past
/// the list; one of another list or another result's sources is refused as such; a page size
/// outside 1 to 100 is refused. Each refusal answers nothing.
#[test]
fn a_cursor_of_another_context_request_or_commit_is_expired() {
    let r = with_members(101, |_| ());
    let cursor = pages::members(&r, 7, None, 100).unwrap().next.unwrap();
    assert_eq!(ResultCursor::read(&cursor.word()), Some(cursor.clone()), "it reads back");
    assert_eq!(pages::members(&r, 7, Some(&cursor.word()), 100).unwrap().offset, 100, "it continues");
    let at = |context: ResultContext| {
        let mut other = r.clone();
        other.header.context = context;
        other
    };
    let version = |commit: &str| ResultContext { inspected: Inspected::Version { commit: commit.into() }, ..context(1) };
    let others = [
        at(context(2)),
        at(ResultContext { project: id(3), ..context(1) }),
        at(ResultContext { package: id(3), ..context(1) }),
        at(version("4f2a9c")),
    ];
    for other in &others {
        let got = pages::members(other, 7, Some(&cursor.word()), 100);
        assert_eq!(got.map(|p| p.offset), Err(Refusal::ExpiredResult), "{:?}", other.header.context);
    }
    // A shown version's cursor is bound to its commit.
    let shown = at(version("4f2a9c"));
    let theirs = pages::members(&shown, 7, None, 100).unwrap().next.unwrap();
    assert_eq!(ResultCursor::read(&theirs.word()), Some(theirs.clone()), "a version's cursor reads back");
    assert_eq!(pages::members(&shown, 7, Some(&theirs.word()), 100).map(|p| p.offset), Ok(100));
    assert_eq!(pages::members(&at(version("4f2a9d")), 7, Some(&theirs.word()), 100).map(|p| p.offset), Err(Refusal::ExpiredResult));
    assert_eq!(pages::members(&r, 8, Some(&cursor.word()), 100).map(|p| p.offset), Err(Refusal::ExpiredResult), "another request");
    let word = cursor.word();
    let swapped = format!("{}{}", &word[..10], if &word[10..11] == "0" { "1" } else { "0" }) + &word[11..];
    let past = ResultCursor { offset: 101, ..cursor.clone() }.word();
    for bad in [String::from("next"), word[..word.len() - 2].to_string(), format!("{word}0"), format!("{word}00"), swapped, past] {
        assert_eq!(pages::members(&r, 7, Some(&bad), 100).map(|p| p.offset), Err(Refusal::ExpiredResult), "{bad}");
    }
    assert_eq!(Refusal::ExpiredResult.reason(), Some(Reason::ExpiredResult));
    assert_eq!(Refusal::OtherList.reason(), None);
    let as_findings = pages::findings(&r, 7, Some(&cursor.word()), 100).map(|p| p.offset);
    assert_eq!(as_findings, Err(Refusal::OtherList), "a members cursor for the findings");
    for size in [0, 101] {
        assert_eq!(pages::members(&r, 7, None, size).map(|p| p.offset), Err(Refusal::PageSize), "{size}");
    }
    let page = pages::members(&r, 7, None, 1).unwrap();
    assert_eq!((page.entries.len(), page.next.map(|c| (c.list, c.offset))), (1, Some((List::Members, 1))));
}

/// A merge chain of `levels` diamonds below package 100: each level's package merges an A and a
/// B package, the A merge's UUID the smaller, both of which merge the next level's package; the
/// member u, a source in the last package, contributes to Order's member by both of the top's
/// merges, and Order's own id too. So u has 2^levels routes.
fn diamond(levels: u64) -> (EffectiveResult, Arc<LocalKey>) {
    let mut r = result(ResultContext { package: id(100), ..context(1) });
    let level = |i: u64| id(100 + 10 * i);
    let mut edge = |relationship: u64, from: Uuid, to: Uuid| {
        r.provenance.routes.push(RouteEdge { relationship: id(relationship), kind: RouteKind::Merge, from, to });
        id(relationship)
    };
    let mut top = Vec::new();
    for i in 0..levels {
        let (a, b) = (id(100 + 10 * i + 1), id(100 + 10 * i + 2));
        top.push(edge(1_000_000 + 10 * i + 1, level(i), a));
        top.push(edge(1_000_000 + 10 * i + 2, level(i), b));
        edge(1_000_000 + 10 * i + 3, a, level(i + 1));
        edge(1_000_000 + 10 * i + 4, b, level(i + 1));
    }
    let member = Arc::new(LocalKey::new(Role::Member, PROPERTY, Some(order()), [id(9), id(10)]));
    let source = |route: Option<Uuid>, source: u64, package: Uuid, path: &str| SourceRef {
        source: id(source),
        package,
        inspected: context(1).inspected,
        route,
        path: at(path),
    };
    let u = format!("Model::Shared{levels}::Order::u");
    for route in [Some(top[1]), Some(top[0]), None] {
        let s = if route.is_some() { source(route, 9, level(levels), &u) } else { source(None, 10, id(100), "Model::Sales::Order::id") };
        r.provenance.contributions.push(Contribution { result: Arc::clone(&member), source: s });
    }
    r.members.push(Record {
        key: Arc::clone(&member),
        names: ["u".into()].into(),
        path: at("Model::Sales::Order"),
        origins: Origins::default(),
        ty: None,
    });
    (r, member)
}

/// A 24-level diamond chain pages its 2^24 routes within the budget: the first page and the last
/// alike cost a few hundred units, never the routes before them, every route a whole path of 48
/// merges in UUID order, and the total exact and complete.
#[test]
fn a_twenty_four_level_diamond_chain_pages_its_routes_within_the_budget() {
    let (r, member) = diamond(24);
    let routes = 1usize << 24;
    let through = |into: u64, out: u64| (0..24).flat_map(|i| [id(1_000_000 + 10 * i + into), id(1_000_000 + 10 * i + out)]).collect::<Vec<_>>();
    let mut budget = Budget::new();
    let first = pages::sources(&r, 7, &member, None, 100, &mut budget).unwrap();
    assert!(budget.spent() < 1_000, "{} units", budget.spent());
    assert_eq!((first.total, first.complete, first.entries.len()), (routes + 1, true, 100));
    assert!(first.entries[0].route.is_empty() && first.entries[0].source.source == id(10), "Order's own id first, by its path");
    let u = &first.entries[1..];
    assert!(u.iter().all(|e| e.route.len() == 48 && e.source.source == id(9)));
    assert!(u.windows(2).all(|w| w[0].route < w[1].route), "in order, each once");
    assert_eq!(u[0].route, through(1, 3), "all through A first");
    let mut last = first.next.clone().unwrap();
    assert_eq!(last.offset, 100);
    last.offset = routes;
    let mut budget = Budget::new();
    let page = pages::sources(&r, 7, &member, Some(&last.word()), 100, &mut budget).unwrap();
    assert!(budget.spent() < 1_000, "{} units", budget.spent());
    assert_eq!((page.total, page.complete, page.entries.len(), page.next), (routes + 1, true, 1, None));
    assert_eq!(page.entries[0].route, through(2, 4), "all through B last");
    let past = ResultCursor { offset: routes + 2, ..last.clone() };
    assert_eq!(pages::sources(&r, 7, &member, Some(&past.word()), 100, &mut Budget::new()).map(|p| p.total), Err(Refusal::ExpiredResult));
    // A cursor of these sources is no other result's.
    let order_key = order();
    assert_eq!(pages::sources(&r, 7, &order_key, Some(&last.word()), 100, &mut Budget::new()).map(|p| p.total), Err(Refusal::OtherList));
}

/// A list the budget cuts short answers the routes it found, never complete, with a cursor where
/// it stopped: whether the routes could not be counted at all, or the page was not filled.
#[test]
fn a_list_cut_short_by_the_budget_is_not_complete() {
    let (r, member) = diamond(24);
    for left in [60, 300] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let page = pages::sources(&r, 7, &member, None, 100, &mut budget).unwrap();
        assert!(!page.complete, "{left}");
        // Order's own id comes before u's routes, which 60 units cannot count, though they would
        // walk to a few, and 300 cannot all walk.
        let found = if left == 60 { 1..2 } else { 2..100 };
        assert!(found.contains(&page.entries.len()), "{left}: {}", page.entries.len());
        assert_eq!(page.next.map(|c| c.offset), Some(page.entries.len()), "{left}");
    }
}

/// The merge chain of `levels` diamonds below package 100, as [`diamond`] builds it, whose last
/// package merges `sources` packages, each holding a source of Order's member u, which comes by
/// both of the top's merges: u has `sources` sources, each by 2^levels routes (AR-878).
fn lattice(levels: u64, sources: u64) -> (EffectiveResult, Arc<LocalKey>) {
    let mut r = result(ResultContext { package: id(100), ..context(1) });
    let level = |i: u64| id(100 + 10 * i);
    let mut edge = |relationship: u64, from: Uuid, to: Uuid| {
        r.provenance.routes.push(RouteEdge { relationship: id(relationship), kind: RouteKind::Merge, from, to });
        id(relationship)
    };
    let mut top = Vec::new();
    for i in 0..levels {
        let (a, b) = (id(100 + 10 * i + 1), id(100 + 10 * i + 2));
        top.push(edge(1_000_000 + 10 * i + 1, level(i), a));
        top.push(edge(1_000_000 + 10 * i + 2, level(i), b));
        edge(1_000_000 + 10 * i + 3, a, level(i + 1));
        edge(1_000_000 + 10 * i + 4, b, level(i + 1));
    }
    let packages: Vec<Uuid> = (0..sources).map(|n| id(10_000 + n)).collect();
    for (n, &package) in (0..).zip(&packages) {
        edge(2_000_000 + n, level(levels), package);
    }
    let member = Arc::new(LocalKey::new(Role::Member, PROPERTY, Some(order()), (0..sources).map(|n| id(20_000 + n))));
    for (n, &package) in (0..).zip(&packages) {
        for &route in &top[..2] {
            let path = at(&format!("Model::Orders{n:03}::Order::u"));
            let source = SourceRef { source: id(20_000 + n), package, inspected: context(1).inspected, route: Some(route), path };
            r.provenance.contributions.push(Contribution { result: Arc::clone(&member), source });
        }
    }
    r.members.push(Record {
        key: Arc::clone(&member),
        names: ["u".into()].into(),
        path: at("Model::Sales::Order"),
        origins: Origins::default(),
        ty: None,
    });
    (r, member)
}

/// The routes of 101 sources, each coming by 128 ways, page 100 at a time: each page asked alone
/// costs less than the edges of its 100 whole routes of 15 merges, wherever it is, reading the
/// edges once for each of the two ways in, for each source it lists and for its routes, never the
/// routes or sources before it (AR-878). Counting every source again for each page cost each over
/// 23,000 units.
#[test]
fn every_page_of_a_deep_lattices_routes_costs_its_own_routes() {
    let (r, member) = lattice(7, 101);
    let (mut cursor, mut spent, mut listed) = (None::<String>, Vec::new(), Vec::new());
    loop {
        let mut budget = Budget::new();
        let page = pages::sources(&r, 7, &member, cursor.as_deref(), 100, &mut budget).unwrap();
        assert_eq!((page.total, page.complete), (101 * 128, true));
        spent.push(budget.spent());
        listed.extend(page.entries.iter().map(|e| (e.source.source, e.route.clone())));
        cursor = page.next.as_ref().map(ResultCursor::word);
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!((spent.len(), listed.len()), (130, 101 * 128));
    assert!(listed.iter().all(|(_, route)| route.len() == 15), "each a whole path of 15 merges");
    assert!(listed.windows(2).all(|w| w[0] < w[1]), "each once, by source, then route");
    assert!(spent.iter().all(|units| *units < 100 * 15), "{spent:?}");
}

/// Up to `pages` pages of the routes of `member`'s sources in `r`, `size` at a time from `cursor`,
/// read in turn through one `Routes`, each the same as that page asked alone: the units each spent
/// read in turn and asked alone.
fn in_turn(r: &EffectiveResult, member: &LocalKey, mut cursor: Option<String>, size: usize, pages: usize) -> Vec<(u64, u64)> {
    let mut routes = pages::Routes::new(r, 7, member, &mut Budget::new());
    let mut spent = Vec::new();
    while spent.len() < pages {
        let (mut read, mut alone) = (Budget::new(), Budget::new());
        let page = routes.page(cursor.as_deref(), size, &mut read).unwrap();
        assert_eq!(page, pages::sources(r, 7, member, cursor.as_deref(), size, &mut alone).unwrap(), "{cursor:?}");
        spent.push((read.spent(), alone.spent()));
        cursor = page.next.as_ref().map(ResultCursor::word);
        if cursor.is_none() {
            break;
        }
    }
    spent
}

/// Read in turn through one `Routes`, each page is the one asked alone, and each after the first
/// resumes in the source the one before it ended in and costs less than asking alone: the routes of
/// 101 sources each coming by 128 ways, the last two pages of the 24-level diamond chain's 2^24,
/// and routes walked past a cycle one at a time. A cursor of another place reads its own page.
#[test]
fn routes_read_in_turn_resume_where_the_last_page_ended() {
    let (r, member) = lattice(7, 101);
    let spent = in_turn(&r, &member, None, 100, usize::MAX);
    assert_eq!(spent.len(), 130);
    assert!(spent[1..].iter().all(|(read, alone)| read < alone), "{spent:?}");
    let mut routes = pages::Routes::new(&r, 7, &member, &mut Budget::new());
    let mut far = routes.page(None, 100, &mut Budget::new()).unwrap().next.unwrap();
    far.offset = 101 * 128 - 50;
    let alone = pages::sources(&r, 7, &member, Some(&far.word()), 100, &mut Budget::new()).unwrap();
    assert_eq!((alone.entries.len(), alone.next.clone()), (50, None));
    assert_eq!(routes.page(Some(&far.word()), 100, &mut Budget::new()).unwrap(), alone, "a cursor of another place");
    let (deep, u) = diamond(24);
    let mut near = pages::sources(&deep, 7, &u, None, 100, &mut Budget::new()).unwrap().next.unwrap();
    near.offset = (1 << 24) - 150;
    let spent = in_turn(&deep, &u, Some(near.word()), 100, usize::MAX);
    assert!(spent.len() == 2 && spent[1].0 < spent[1].1, "{spent:?}");
}

/// Routes through a cycle are each walked once, passing no package twice, and their total is
/// exact: Sales merges X, X and Y merge each other, and both merge T, where the source is.
#[test]
fn routes_through_a_cycle_pass_no_package_twice() {
    let mut r = result(context(1));
    let (sales, x, y, t) = (id(2), id(20), id(21), id(22));
    for (relationship, from, to) in [(31, sales, x), (32, x, y), (33, y, x), (34, x, t), (35, y, t)] {
        r.provenance.routes.push(RouteEdge { relationship: id(relationship), kind: RouteKind::Merge, from, to });
    }
    let member = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(9)]));
    let source = SourceRef { source: id(9), package: t, inspected: context(1).inspected, route: Some(id(31)), path: at("Model::T") };
    r.provenance.contributions.push(Contribution { result: Arc::clone(&member), source });
    r.elements.push(Record { key: Arc::clone(&member), names: ["A".into()].into(), path: at("Model::Sales"), origins: Origins::default(), ty: None });
    let page = pages::sources(&r, 7, &member, None, 100, &mut Budget::new()).unwrap();
    let routes: Vec<Vec<Uuid>> = page.entries.into_iter().map(|e| e.route).collect();
    assert_eq!(routes, [vec![id(31), id(32), id(35)], vec![id(31), id(34)]]);
    assert_eq!((page.total, page.complete, page.next), (2, true, None));
    let first = pages::sources(&r, 7, &member, None, 1, &mut Budget::new()).unwrap();
    let rest = pages::sources(&r, 7, &member, Some(&first.next.unwrap().word()), 1, &mut Budget::new()).unwrap();
    assert_eq!((rest.offset, rest.entries[0].route.clone(), rest.total, rest.next), (1, vec![id(31), id(34)], 2, None));
    assert_eq!(in_turn(&r, &member, None, 1, usize::MAX).len(), 2, "read in turn, one at a time");
}

/// A route deeper than the depth cap is cut short, never counted or walked past it: a chain of
/// 300 merges answers no route of its end's source, not complete, and so does the chain with a
/// cycle at its top, whose routes are walked.
#[test]
fn a_route_past_the_depth_cap_is_cut_short() {
    let mut r = result(context(1));
    let package = |i: u64| if i == 0 { id(2) } else { id(5000 + i) };
    for i in 0..300 {
        r.provenance.routes.push(RouteEdge { relationship: id(9000 + i), kind: RouteKind::Merge, from: package(i), to: package(i + 1) });
    }
    let member = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(9)]));
    let source = SourceRef { source: id(9), package: package(300), inspected: context(1).inspected, route: Some(id(9000)), path: at("Model::Deep") };
    r.provenance.contributions.push(Contribution { result: Arc::clone(&member), source });
    r.elements.push(Record { key: Arc::clone(&member), names: ["A".into()].into(), path: at("Model::Sales"), origins: Origins::default(), ty: None });
    let mut budget = Budget::new();
    let page = pages::sources(&r, 7, &member, None, 100, &mut budget).unwrap();
    assert_eq!((page.entries.len(), page.complete, page.next.map(|c| c.offset)), (0, false, Some(0)));
    assert!(budget.spent() <= 256, "counting stops at the cap: {} units", budget.spent());
    // A cycle on the way, X and Y merging each other, which the walk passes once: still cut at the cap.
    let (x, y) = (id(4000), id(4001));
    r.provenance.routes[0].to = x;
    for (relationship, from, to) in [(8000, x, y), (8001, y, x), (8002, x, package(1))] {
        r.provenance.routes.push(RouteEdge { relationship: id(relationship), kind: RouteKind::Merge, from, to });
    }
    let page = pages::sources(&r, 7, &member, None, 100, &mut Budget::new()).unwrap();
    assert_eq!((page.entries.len(), page.complete), (0, false), "walked, not counted, and cut");
}

/// No route passes the receiving package again: Sales merges B, B merges Sales back and Sales
/// merges C, where the source is, entering by both of Sales's merges. By B there is no route, since
/// [Sales→B, B→Sales, Sales→C] passes Sales twice, so the only route is [Sales→C]; with B merging C
/// as well, B's route is [Sales→B, B→C]. Meeting Sales again ends the way at once: the 50 merges
/// below Sales's first merge, D1 to D50, which reach no source, are never counted or walked.
#[test]
fn no_route_passes_the_receiving_package_again() {
    let mut r = result(context(1));
    let (sales, b, c) = (id(2), id(40), id(41));
    let (sales_b, b_sales, sales_c, b_c) = (id(51), id(52), id(53), id(54));
    for (relationship, from, to) in [(sales_b, sales, b), (b_sales, b, sales), (sales_c, sales, c)] {
        r.provenance.routes.push(RouteEdge { relationship, kind: RouteKind::Merge, from, to });
    }
    let d = |i: u64| if i == 0 { sales } else { id(30_000 + i) };
    for i in 0..50 {
        // Sales's merge into D1 comes before its others, by UUID.
        let relationship = if i == 0 { id(50) } else { id(20_000 + i) };
        r.provenance.routes.push(RouteEdge { relationship, kind: RouteKind::Merge, from: d(i), to: d(i + 1) });
    }
    let member = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(9)]));
    for route in [sales_b, sales_c] {
        let source = SourceRef { source: id(9), package: c, inspected: context(1).inspected, route: Some(route), path: at("Model::C") };
        r.provenance.contributions.push(Contribution { result: Arc::clone(&member), source });
    }
    r.elements.push(Record { key: Arc::clone(&member), names: ["A".into()].into(), path: at("Model::Sales"), origins: Origins::default(), ty: None });
    let routes = |r: &EffectiveResult| {
        let mut budget = Budget::new();
        let page = pages::sources(r, 7, &member, None, 100, &mut budget).unwrap();
        assert!(budget.spent() < 10, "{} units", budget.spent());
        (page.entries.into_iter().map(|e| e.route).collect::<Vec<_>>(), page.total, page.complete)
    };
    assert_eq!(routes(&r), (vec![vec![sales_c]], 1, true));
    r.provenance.routes.push(RouteEdge { relationship: b_c, kind: RouteKind::Merge, from: b, to: c });
    assert_eq!(routes(&r), (vec![vec![sales_b, b_c], vec![sales_c]], 2, true));
}

/// A root carried by two lists of merge edges that share one, Sales's [Sales→P2, P2→P1] and P2's
/// [P2→P1], as a record that two packages' merges make is (AR-873), pages each route once.
#[test]
fn a_merge_edge_in_two_carrier_lists_is_one_edge() {
    let mut r = result(context(1));
    let (sales, p2, p1) = (id(2), id(20), id(21));
    for (relationship, from, to) in [(41, sales, p2), (30, p2, p1)] {
        r.provenance.routes.push(RouteEdge { relationship: id(relationship), kind: RouteKind::Merge, from, to });
    }
    let a = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(9)]));
    let source = SourceRef { source: id(9), package: p1, inspected: context(1).inspected, route: Some(id(41)), path: at("Model::P1::A") };
    r.provenance.contributions.push(Contribution { result: Arc::clone(&a), source });
    r.provenance.carriers.push(Carriers { result: Arc::clone(&a), imports: [].into(), merges: [Arc::from([0, 1]), Arc::from([1])].into() });
    r.elements.push(Record { key: Arc::clone(&a), names: ["A".into()].into(), path: at("Model::Sales"), origins: Origins::default(), ty: None });
    let page = pages::sources(&r, 7, &a, None, 100, &mut Budget::new()).unwrap();
    assert_eq!(page.entries.into_iter().map(|e| e.route).collect::<Vec<_>>(), [vec![id(41), id(30)]]);
    assert_eq!((page.total, page.complete), (1, true));
}
