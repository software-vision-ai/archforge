//! UML's one findings source (AR-599): a finding's key is its rule and its sources' UUIDs, whatever
//! their order, repeats or display paths; findings come ordered by owning path, then sources, then
//! rule; two contributors compose, each key once; a source collects once per history and revision.
//!
//! The imports' findings (400-10a2): one per rule, ordered by owning path, then UUID; each read at
//! the revision asked, a historical session's its own; an import cycle with no stable answer leaves
//! its candidates `ns.unresolved`, one that settles none; a namespace the work budget does not reach
//! is unresolved, never clean, and which ones does not depend on the store's order;
//! `uml.relationship.list` and `uml.package.list` give each its findings from one source that
//! collects once for a state, a batch's states told apart; a read-only session over an earlier
//! version lists that version's imports and findings at its own revision (400-16).
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use archforge_diagram::ProjectView;
use archforge_engine::{Options, Revision, Session};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::Inspected;
use archforge_uml::findings::{CONTRIBUTORS, Contributor, Finding, FindingStatus, Site, Source, collect, shared_collections};
use archforge_uml::import_findings::findings_within;
use archforge_uml::limits::{Budget, MAX_WORK};
use archforge_uml::{
    ALONE, CLASS, ELEMENT_IMPORT, PACKAGE, PACKAGE_IMPORT, VisibilityKind, named_element, namespace, package, package_import, packageable_element,
    registry,
};
use serde_json::{Value as Json, json};

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// The revision the tests' findings are read at.
const HERE: Inspected = Inspected::Working { history: 7, revision: 3 };

/// A finding of `rule` about the sources `subjects`, at the display path `path`, read at [`HERE`].
fn finding(rule: &'static str, status: FindingStatus, subjects: &[u8], path: &str) -> Finding {
    let subjects = subjects.iter().map(|n| id(*n)).collect();
    Finding { rule, status, subjects, paths: Box::new([Site::Element(path.split("::").collect())]), inspected: HERE }
}

/// An empty store of the core, the diagrams and UML, its new ids counted.
fn bare() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    // New ids are counted after a first byte no test's own id has.
    let mut n: u64 = 0;
    let ids = Box::new(move || {
        n += 1;
        let mut u = [0xf0; 16];
        u[8..].copy_from_slice(&n.to_be_bytes());
        Uuid(u)
    });
    Store::new(universe, Box::new(slabs), ids)
}

/// A store holding a package under `[n; 16]` for each of `packages` and a class for each of `classes`.
fn store(packages: &[u8], classes: &[u8]) -> Store {
    let mut st = bare();
    for (class, n) in packages.iter().map(|n| (PACKAGE, n)).chain(classes.iter().map(|n| (CLASS, n))) {
        st.create_with_uuid(class, id(*n)).unwrap();
    }
    st
}

/// One finding of `rule` for each live object of `class`, at the path "P<first byte>", read at
/// `at`, last id first.
fn each(store: &Store, at: &Inspected, class: archforge_mof::ClassId, rule: &'static str, status: FindingStatus) -> Vec<Finding> {
    let found = store.alive().filter(|o| store.class_of(*o).ok() == Some(class)).map(|o| store.uuid(o).unwrap());
    let read = |f: Finding| Finding { inspected: at.clone(), ..f };
    let mut out: Vec<Finding> = found.map(|u| read(finding(rule, status, &[u.0[0]], &format!("P{}", u.0[0])))).collect();
    out.sort_by_key(|f| std::cmp::Reverse(f.subjects[0]));
    out
}

/// A violation for each package.
fn packages(store: &Store, at: &Inspected) -> Vec<Finding> {
    each(store, at, PACKAGE, "test.package", FindingStatus::Violation)
}

/// An unresolved finding for each class.
fn classes(store: &Store, at: &Inspected) -> Vec<Finding> {
    each(store, at, CLASS, "test.class", FindingStatus::Unresolved)
}

/// The packages' findings again, as diagnostics under another path: the same keys.
fn packages_again(store: &Store, at: &Inspected) -> Vec<Finding> {
    let again =
        |f: Finding| Finding { status: FindingStatus::Diagnostic, paths: Box::new([Site::Element(["Elsewhere"].into_iter().collect())]), ..f };
    packages(store, at).into_iter().map(again).collect()
}

/// The order and the keys: owning path first, then the sources as named, then the rule; a key
/// takes the rule and the sorted, unique sources, never the paths or the order they were named in.
#[test]
fn findings_come_in_a_stable_order_keyed_by_rule_and_sources() {
    /// Four findings given in no order.
    fn shuffled(_: &Store, _: &Inspected) -> Vec<Finding> {
        vec![
            finding("b.rule", FindingStatus::Violation, &[2], "Sales"),
            finding("a.rule", FindingStatus::Diagnostic, &[3], "Commerce::Sales"),
            finding("a.rule", FindingStatus::Unresolved, &[2], "Sales"),
            finding("a.rule", FindingStatus::Violation, &[1, 4], "Sales"),
        ]
    }
    let order = |found: Vec<Finding>| found.iter().map(|f| (f.paths[0].to_string(), f.subjects[0].0[0], f.rule)).collect::<Vec<_>>();
    let expected =
        [("Commerce::Sales".into(), 3, "a.rule"), ("Sales".into(), 1, "a.rule"), ("Sales".into(), 2, "a.rule"), ("Sales".into(), 2, "b.rule")];
    assert_eq!(order(collect(&bare(), &HERE, &[shuffled])), expected);
    let key = finding("a.rule", FindingStatus::Violation, &[5, 4, 5], "Sales").key();
    assert_eq!(key, ("a.rule", vec![id(4), id(5)]), "sources sorted, each once");
    assert_eq!(finding("a.rule", FindingStatus::Unresolved, &[4, 5], "Commerce::Sales").key(), key, "status and paths take no part");
    assert_ne!(finding("b.rule", FindingStatus::Violation, &[4, 5], "Sales").key(), key, "the rule does");
}

/// Two contributors' findings come together in the one order, whichever is asked first, and a key
/// two contributors give is kept once, the earlier contributor's.
#[test]
fn two_contributors_compose() {
    let st = store(&[1, 3], &[2]);
    let both = collect(&st, &HERE, &[packages, classes]);
    let rules = both.iter().map(|f| (f.paths[0].to_string(), f.rule)).collect::<Vec<_>>();
    assert_eq!(rules, [("P1".into(), "test.package"), ("P2".into(), "test.class"), ("P3".into(), "test.package")]);
    assert_eq!(collect(&st, &HERE, &[classes, packages]), both, "the order does not depend on which contributor is asked first");
    assert_eq!(collect(&st, &HERE, &[packages, classes, packages_again]), both, "a key given again is kept once");
    let first = collect(&st, &HERE, &[packages_again, packages]);
    assert!(first.len() == 2 && first.iter().all(|f| f.status == FindingStatus::Diagnostic), "the earlier contributor's");
}

/// How many times [`counted`] was asked.
static ASKED: AtomicUsize = AtomicUsize::new(0);

/// The packages' findings, counting each time it is asked.
fn counted(store: &Store, at: &Inspected) -> Vec<Finding> {
    ASKED.fetch_add(1, Ordering::SeqCst);
    packages(store, at)
}

/// A source asked again at the same history and revision hands back what it collected without
/// asking its contributors; another revision, or the same number in another history, collects anew.
#[test]
fn a_source_collects_once_per_history_and_revision() {
    const COUNTED: &[Contributor] = &[counted];
    let (mut source, mut st) = (Source::with(COUNTED), store(&[1], &[]));
    let at = |history, revision| Revision { history, revision };
    let first = source.at(&st, at(1, 1));
    assert!(Arc::ptr_eq(&first, &source.at(&st, at(1, 1))), "the same findings handed back");
    assert_eq!((first.len(), ASKED.load(Ordering::SeqCst)), (1, 1), "collected once");
    assert_eq!(first[0].inspected, Inspected::Working { history: 1, revision: 1 }, "read at the revision asked");
    st.create_with_uuid(PACKAGE, id(2)).unwrap();
    assert_eq!((source.at(&st, at(1, 2)).len(), ASKED.load(Ordering::SeqCst)), (2, 2), "a change collects anew");
    st.create_with_uuid(PACKAGE, id(3)).unwrap();
    assert_eq!(source.at(&st, at(1, 2)).len(), 3, "a change at the same revision, as in a batch, collects anew");
    source.at(&st, at(2, 2));
    assert_eq!(ASKED.load(Ordering::SeqCst), 4, "the same revision number in another history is another revision");
    assert_eq!(source.collected(), 4, "it counts what it collected");
}

/// The tables and junctions of the core, the diagrams and UML, as a project stores them.
fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

/// A package `[n; 16]` named `name` in `owner`: the project's Model or another package.
fn package_in(st: &mut Store, owner: Obj, n: u8, name: &str) -> Obj {
    let p = st.create_with_uuid(PACKAGE, id(n)).unwrap();
    st.set(p, named_element::NAME, Value::str(name)).unwrap();
    let prop = if st.class_of(owner).unwrap() == PACKAGE { package::PACKAGED_ELEMENT } else { archforge_core::model::MEMBER };
    st.push(owner, prop, Value::Ref(p)).unwrap();
    p
}

/// A class `[n; 16]` named `name` in `owner`, of the visibility `visibility`.
fn class_in(st: &mut Store, owner: Obj, n: u8, name: &str, visibility: VisibilityKind) -> Obj {
    let c = st.create_with_uuid(CLASS, id(n)).unwrap();
    st.set(c, named_element::NAME, Value::str(name)).unwrap();
    st.set(c, packageable_element::VISIBILITY, Value::Enum(visibility.index())).unwrap();
    st.push(owner, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
    c
}

/// A package import `[n; 16]` held by `ns`, of `imported` when given, of the visibility `visibility`.
fn import(st: &mut Store, n: u8, ns: Obj, imported: Option<Obj>, visibility: VisibilityKind) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, id(n)).unwrap();
    if let Some(imported) = imported {
        st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    }
    st.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

/// A project with one finding of each import rule but `ns.unresolved`:
/// - Sales `10` imports Shared `11` by `30` and Billing `12` by `31`, so Shared::Order `20` and
///   Billing::Order `22` collide, and its own Money `23` shadows Shared::Money `21`;
/// - Sales owns Secret `24`, which is protected;
/// - Reports `13` imports Billing by `33`, protected, and Loose `14`, a package outside the model,
///   by `38`, and holds an import `34` of nothing and an element import `35` of nothing;
/// - Billing::Order, a class, imports Shared by `36`;
/// - an element import `37` of Shared::Order, and a package import `39` of nothing, are held by
///   nothing;
/// - Orders `15` imports Shared::Order by the element import `3a` and Billing::Order by `3b`;
/// - Detached `16`, a package outside the model, imports Shared::Money by the element import `3c`.
fn imports_project() -> Store {
    let mut st = bare();
    let model = st.create(archforge_core::MODEL).unwrap();
    let packages = [(0x10, "Sales"), (0x11, "Shared"), (0x12, "Billing"), (0x13, "Reports"), (0x15, "Orders")];
    let [sales, shared, billing, reports, orders] = packages.map(|(n, name)| package_in(&mut st, model, n, name));
    class_in(&mut st, shared, 0x20, "Order", VisibilityKind::Public);
    class_in(&mut st, shared, 0x21, "Money", VisibilityKind::Public);
    let order = class_in(&mut st, billing, 0x22, "Order", VisibilityKind::Public);
    class_in(&mut st, sales, 0x23, "Money", VisibilityKind::Public);
    class_in(&mut st, sales, 0x24, "Secret", VisibilityKind::Protected);
    import(&mut st, 0x30, sales, Some(shared), VisibilityKind::Public);
    import(&mut st, 0x31, sales, Some(billing), VisibilityKind::Private);
    import(&mut st, 0x33, reports, Some(billing), VisibilityKind::Protected);
    import(&mut st, 0x34, reports, None, VisibilityKind::Public);
    let nothing = st.create_with_uuid(ELEMENT_IMPORT, id(0x35)).unwrap();
    st.push(reports, namespace::ELEMENT_IMPORT, Value::Ref(nothing)).unwrap();
    import(&mut st, 0x36, order, Some(shared), VisibilityKind::Public);
    let loose = st.create_with_uuid(PACKAGE, id(0x14)).unwrap();
    st.set(loose, named_element::NAME, Value::str("Loose")).unwrap();
    import(&mut st, 0x38, reports, Some(loose), VisibilityKind::Public);
    let held_by_nothing = st.create_with_uuid(ELEMENT_IMPORT, id(0x37)).unwrap();
    let shared_order = st.by_uuid(id(0x20)).unwrap();
    st.set(held_by_nothing, archforge_uml::element_import::IMPORTED_ELEMENT, Value::Ref(shared_order)).unwrap();
    st.create_with_uuid(PACKAGE_IMPORT, id(0x39)).unwrap();
    for (n, element) in [(0x3a, shared_order), (0x3b, order)] {
        let i = st.create_with_uuid(ELEMENT_IMPORT, id(n)).unwrap();
        st.set(i, archforge_uml::element_import::IMPORTED_ELEMENT, Value::Ref(element)).unwrap();
        st.push(orders, namespace::ELEMENT_IMPORT, Value::Ref(i)).unwrap();
    }
    let detached = st.create_with_uuid(PACKAGE, id(0x16)).unwrap();
    st.set(detached, named_element::NAME, Value::str("Detached")).unwrap();
    let by_detached = st.create_with_uuid(ELEMENT_IMPORT, id(0x3c)).unwrap();
    let shared_money = st.by_uuid(id(0x21)).unwrap();
    st.set(by_detached, archforge_uml::element_import::IMPORTED_ELEMENT, Value::Ref(shared_money)).unwrap();
    st.push(detached, namespace::ELEMENT_IMPORT, Value::Ref(by_detached)).unwrap();
    st
}

/// What `found` says, each as its rule, status, sources' first bytes and first path.
fn said(found: &[Finding]) -> Vec<(&'static str, FindingStatus, Vec<u8>, String)> {
    found.iter().map(|f| (f.rule, f.status, f.subjects.iter().map(|u| u.0[0]).collect(), f.paths[0].to_string())).collect()
}

/// One finding of each import rule, about the import, the namespace or the element it concerns
/// first, then what it names: the namespace's excluded candidate, the identities that keep it out
/// and the imports it enters by. They come ordered by the owning path, then by the sources' UUIDs;
/// a sound import, Sales → Shared, has none of its own.
#[test]
fn each_import_rule_gives_its_finding_in_the_owning_paths_order() {
    use FindingStatus::{Diagnostic, Violation};
    let st = imports_project();
    let found = collect(&st, &HERE, CONTRIBUTORS);
    let dangling = format!("Reports::{}", id(0x34));
    let dangling_element = format!("Reports::{}", id(0x35));
    assert_eq!(
        said(&found),
        [
            ("ns.import.endpoint", Violation, vec![0x37, 0x20], id(0x37).to_string()),
            ("ns.import.endpoint", Violation, vec![0x39], id(0x39).to_string()),
            ("ns.import.endpoint", Violation, vec![0x36, 0x22, 0x11], "Billing::Order → Shared".into()),
            ("ns.import.endpoint", Violation, vec![0x3c, 0x16, 0x21], "Detached → Shared::Money".into()),
            ("ns.members-distinguishable", Diagnostic, vec![0x15, 0x20, 0x22, 0x3a], "Orders".into()),
            ("ns.members-distinguishable", Diagnostic, vec![0x15, 0x22, 0x20, 0x3b], "Orders".into()),
            ("ns.import.visibility", Violation, vec![0x33, 0x13, 0x12], "Reports → Billing".into()),
            ("ns.import.endpoint", Violation, vec![0x38, 0x13, 0x14], "Reports → Loose".into()),
            ("ns.import.endpoint", Violation, vec![0x34, 0x13], dangling),
            ("ns.import.endpoint", Violation, vec![0x35, 0x13], dangling_element),
            ("ns.members-distinguishable", Diagnostic, vec![0x10, 0x20, 0x22, 0x30], "Sales".into()),
            ("ns.shadowing", Diagnostic, vec![0x10, 0x21, 0x23, 0x30], "Sales".into()),
            ("ns.members-distinguishable", Diagnostic, vec![0x10, 0x22, 0x20, 0x31], "Sales".into()),
            ("pkg.visibility", Violation, vec![0x24, 0x10], "Sales::Secret".into()),
        ]
    );
    let shadowing = found.iter().find(|f| f.rule == "ns.shadowing").unwrap();
    assert_eq!(shadowing.paths.iter().map(|p| p.to_string()).collect::<Vec<_>>(), ["Sales", "Shared::Money", "Sales::Money", "Sales → Shared"]);
}

/// A nested class reads by the class that holds it (AR-939), as a source and as an import's end, in an
/// import that names it and in one it holds.
#[test]
fn a_nested_class_reads_by_what_holds_it() {
    let mut st = imports_project();
    let [order, loose, shared] = [0x20, 0x14, 0x11].map(|n| st.by_uuid(id(n)).unwrap());
    let line = st.create_with_uuid(CLASS, id(0x40)).unwrap();
    st.set(line, named_element::NAME, Value::str("Line")).unwrap();
    st.push(order, archforge_uml::class::NESTED_CLASSIFIER, Value::Ref(line)).unwrap();
    import(&mut st, 0x41, line, Some(loose), VisibilityKind::Public);
    let named = st.create_with_uuid(ELEMENT_IMPORT, id(0x42)).unwrap();
    st.set(named, archforge_uml::element_import::IMPORTED_ELEMENT, Value::Ref(line)).unwrap();
    st.set(named, archforge_uml::element_import::VISIBILITY, Value::Enum(VisibilityKind::Protected.index())).unwrap();
    st.push(shared, namespace::ELEMENT_IMPORT, Value::Ref(named)).unwrap();
    let found = collect(&st, &HERE, CONTRIBUTORS);
    let paths = |import: u8| found.iter().find(|f| f.subjects[0] == id(import)).unwrap().paths.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(paths(0x41), ["Shared::Order::Line → Loose", "Shared::Order::Line", "Loose"]);
    assert_eq!(paths(0x42), ["Shared → Shared::Order::Line", "Shared", "Shared::Order::Line"]);
}

/// A package importing itself is a violation of `ns.import.self`, read from the stored import alone,
/// whatever its members come to; an element import of its own namespace is no package importing
/// itself.
#[test]
fn a_package_importing_itself_is_reported() {
    let mut st = bare();
    let model = st.create(archforge_core::MODEL).unwrap();
    let looped = package_in(&mut st, model, 0x50, "Loop");
    import(&mut st, 0x51, looped, Some(looped), VisibilityKind::Public);
    let named = st.create_with_uuid(ELEMENT_IMPORT, id(0x52)).unwrap();
    st.set(named, archforge_uml::element_import::IMPORTED_ELEMENT, Value::Ref(looped)).unwrap();
    st.push(looped, namespace::ELEMENT_IMPORT, Value::Ref(named)).unwrap();
    let found = collect(&st, &HERE, CONTRIBUTORS);
    let violations: Vec<_> = said(&found).into_iter().filter(|f| f.1 == FindingStatus::Violation).collect();
    assert_eq!(violations, [("ns.import.self", FindingStatus::Violation, vec![0x51, 0x50], "Loop → Loop".into())]);
}

/// The merges' contributor (401-20): packages nested past the 256 levels the merge rules read, none
/// receiving a merge, give nothing; the deepest made to receive one gives one unresolved
/// `merge.general.C5` about its merge, `Receiving → Merged`, read at the revision asked, never
/// nothing, which would pass for a merge with nothing found.
#[test]
fn a_merge_whose_rules_cannot_be_checked_is_unresolved_and_a_package_without_one_gives_nothing() {
    let mut st = bare();
    let model = st.create(archforge_core::MODEL).unwrap();
    let shared = package_in(&mut st, model, 0x61, "Shared");
    let mut deep = package_in(&mut st, model, 0x60, "L0");
    for level in 1..300 {
        let p = st.create(PACKAGE).unwrap();
        st.set(p, named_element::NAME, Value::str(&format!("L{level}"))).unwrap();
        st.push(deep, package::PACKAGED_ELEMENT, Value::Ref(p)).unwrap();
        deep = p;
    }
    assert!(archforge_uml::merge_findings::findings(&st, &HERE).is_empty(), "no merge, nothing to check");
    let merge = st.create_with_uuid(archforge_uml::PACKAGE_MERGE, id(0x70)).unwrap();
    st.set(merge, archforge_uml::package_merge::MERGED_PACKAGE, Value::Ref(shared)).unwrap();
    st.push(deep, package::PACKAGE_MERGE, Value::Ref(merge)).unwrap();
    let found = archforge_uml::merge_findings::findings(&st, &HERE);
    let [f] = found.as_slice() else { panic!("one finding: {found:?}") };
    assert_eq!((f.rule, f.status, &f.subjects[..], f.inspected.clone()), ("merge.general.C5", FindingStatus::Unresolved, &[id(0x70)][..], HERE));
    assert!(f.paths[0].to_string().ends_with("::L299 → Shared"), "{:?}", f.paths);
}

/// A and B `41`, `42` import each other, A also C `43` and B also D `44`, each with an Order, `50`
/// and `51`, C also with a Money `52`, and Sales `45` imports A. With `settled`, D's Order is
/// called Invoice, and the cycle has one answer.
fn cycle_project(settled: bool) -> Store {
    let mut st = bare();
    let model = st.create(archforge_core::MODEL).unwrap();
    let names = [(0x41, "A"), (0x42, "B"), (0x43, "C"), (0x44, "D"), (0x45, "Sales")];
    let [a, b, c, d, sales] = names.map(|(n, name)| package_in(&mut st, model, n, name));
    class_in(&mut st, c, 0x50, "Order", VisibilityKind::Public);
    class_in(&mut st, d, 0x51, if settled { "Invoice" } else { "Order" }, VisibilityKind::Public);
    class_in(&mut st, c, 0x52, "Money", VisibilityKind::Public);
    for (n, ns, imported) in [(0x53, a, c), (0x54, a, b), (0x55, b, a), (0x56, b, d), (0x57, sales, a)] {
        import(&mut st, n, ns, Some(imported), VisibilityKind::Public);
    }
    st
}

/// A cycle with no stable answer, where either Order could keep the other out, leaves both Orders
/// unresolved in A, in B and in Sales below them: one `ns.unresolved` each, about the namespace,
/// the Order, the cycle's packages, A and B, and the imports the Order may come by, ordered by the
/// namespace's path, then UUID, and read at the revision asked. Money, settled in every answer,
/// gives none.
#[test]
fn a_cycle_without_one_answer_leaves_each_unsettled_candidate_unresolved() {
    use FindingStatus::Unresolved;
    let found = collect(&cycle_project(false), &HERE, CONTRIBUTORS);
    let open = |ns: u8, order: u8, routes: &[u8], path: &str| {
        ("ns.unresolved", Unresolved, [&[ns, order, 0x41, 0x42][..], routes].concat(), path.to_string())
    };
    let in_a = [open(0x41, 0x50, &[0x53, 0x54], "A"), open(0x41, 0x51, &[0x54], "A")];
    let in_b = [open(0x42, 0x50, &[0x55], "B"), open(0x42, 0x51, &[0x55, 0x56], "B")];
    let in_sales = [open(0x45, 0x50, &[0x57], "Sales"), open(0x45, 0x51, &[0x57], "Sales")];
    assert_eq!(said(&found), [in_a, in_b, in_sales].concat());
    let paths: Vec<String> = found[4].paths.iter().map(ToString::to_string).collect();
    assert_eq!(paths, ["Sales", "C::Order", "A", "B", "Sales → A"], "the namespace, the Order where it is owned, the cycle, the import");
    assert!(found.iter().all(|f| f.inspected == HERE), "read at the revision asked");
    assert_eq!(found[0].json()["status"], "unresolved", "as agents read it");
}

/// A cycle that settles, with no two members of one name, leaves nothing unresolved.
#[test]
fn a_cycle_that_settles_gives_no_unresolved_finding() {
    assert_eq!(collect(&cycle_project(true), &HERE, CONTRIBUTORS), []);
}

/// Every finding carries the revision it was read at, whichever contributor gave it.
#[test]
fn every_finding_carries_the_revision_it_was_read_at() {
    let mut st = imports_project();
    // A package with a structure diagram and no default binding gives the bindings' finding too.
    let model = st.alive().find(|o| st.class_of(*o).unwrap() == archforge_core::MODEL).unwrap();
    let lone = package_in(&mut st, model, 0x40, "Lone");
    let d = st.create_with_uuid(archforge_diagram::DIAGRAM, id(0x41)).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(d)).unwrap();
    archforge_diagram::DiagramObj::set_kind(&mut st, d, Some(archforge_uml::STRUCTURE_DIAGRAM)).unwrap();
    archforge_diagram::DiagramObj::set_element(&mut st, d, Some(lone)).unwrap();
    let version = Inspected::Version { commit: "c0ffee".into() };
    for at in [HERE, version] {
        let found = collect(&st, &at, CONTRIBUTORS);
        assert!(found.iter().any(|f| f.rule == "default_diagram_missing") && found.iter().any(|f| f.rule == "ns.shadowing"));
        assert!(found.iter().all(|f| f.inspected == at), "{at:?}");
    }
    let of_version = collect(&st, &Inspected::Version { commit: "c0ffee".into() }, CONTRIBUTORS);
    assert_eq!(of_version[0].json()["inspected"], json!({ "commit": "c0ffee" }), "a version by its commit");
}

/// A namespace whose members the request's work budget does not reach gets one unresolved finding
/// of each exclusion rule, about it alone, never a clean result; the stored imports are still
/// checked.
#[test]
fn a_namespace_past_the_work_budget_is_unresolved() {
    let st = imports_project();
    let mut spent = Budget::new();
    spent.spend(MAX_WORK).unwrap();
    let found = findings_within(&st, &HERE, &mut spent);
    let unresolved: Vec<_> = said(&found).into_iter().filter(|f| f.1 == FindingStatus::Unresolved).map(|(rule, _, ids, _)| (rule, ids)).collect();
    let both = |n: u8| [("ns.members-distinguishable", vec![n]), ("ns.shadowing", vec![n])];
    assert_eq!(
        unresolved,
        [both(0x22), both(0x16), both(0x15), both(0x13), both(0x10)].concat(),
        "Billing::Order, Detached, Orders, Reports and Sales, each holding an import, by path"
    );
    assert!(found.iter().all(|f| f.status != FindingStatus::Diagnostic), "nothing passes for checked");
    assert_eq!(found.iter().filter(|f| f.status == FindingStatus::Violation).count(), 9, "the stored imports and visibilities still");
    let unresolved = found.iter().find(|f| f.status == FindingStatus::Unresolved).unwrap();
    assert_eq!(unresolved.json()["status"], "unresolved", "as agents read it");
}

/// A session over `st`.
fn over(st: Store) -> Session<Store, ProjectView> {
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// The findings `cmd` gives the item under `list` whose id is `[n; 16]`.
fn listed(s: &mut Session<Store, ProjectView>, cmd: &str, p: Json, list: &str, n: u8) -> Json {
    let out = s.execute(cmd, &p).unwrap().value;
    let item = out[list].as_array().unwrap().iter().find(|r| r["id"] == id(n).to_string()).cloned();
    item.unwrap()["findings"].clone()
}

/// `uml.relationship.list` gives each relationship UML's findings about it and `uml.package.list`
/// each package its own, as agents read them: rule, status, sources, paths and the revision the
/// call read, the session's; an earlier version's read-only session gives its own revision.
#[test]
fn the_listings_give_each_its_findings_at_the_revision_read() {
    let st = imports_project();
    let then = archforge_mof::rows::snapshot(&st, &tables().0, &tables().1).unwrap();
    let mut s = over(st);
    let collected = shared_collections();
    let sales = json!({ "package": id(0x10).to_string() });
    let at = s.token();
    let read = json!({ "history": at.history, "revision": at.revision });
    let subjects = [0x10, 0x21, 0x23, 0x30].map(|n| id(n).to_string());
    let shadowing = json!({
        "rule": "ns.shadowing", "status": "diagnostic",
        "subjects": subjects,
        "paths": ["Sales", "Shared::Money", "Sales::Money", "Sales → Shared"],
        "path_names": [[["Sales"]], [["Shared", "Money"]], [["Sales", "Money"]], [["Sales"], ["Shared"]]],
        "inspected": read,
    });
    let by_shared = listed(&mut s, "uml.relationship.list", sales.clone(), "relationships", 0x30);
    assert_eq!(shared_collections(), collected + 1, "the relationships listed from the one source");
    let rules: Vec<_> = by_shared.as_array().unwrap().iter().map(|f| f["rule"].clone()).collect();
    assert_eq!(rules, [json!("ns.members-distinguishable"), json!("ns.shadowing")], "the findings naming the import");
    assert_eq!(by_shared[1], shadowing);
    let of_sales = listed(&mut s, "uml.package.list", json!({}), "packages", 0x10);
    let rules: Vec<_> = of_sales.as_array().unwrap().iter().map(|f| f["rule"].as_str().unwrap().to_string()).collect();
    assert_eq!(rules, ["ns.members-distinguishable", "ns.shadowing", "ns.members-distinguishable", "pkg.visibility"]);
    let of_shared = listed(&mut s, "uml.package.list", json!({}), "packages", 0x11);
    let said = |f: &Json| (f["rule"].clone(), f["status"].clone());
    let of_shared: Vec<_> = of_shared.as_array().unwrap().iter().map(said).collect();
    assert_eq!(of_shared, [(json!("ns.import.endpoint"), json!("violation"))], "a class's import of it");
    let shared = json!({ "package": id(0x11).to_string() });
    assert_eq!(listed(&mut s, "uml.relationship.list", shared, "relationships", 0x30), by_shared, "the import listed from either end alike");
    assert_eq!(shared_collections(), collected + 1, "five listings at one revision, collected once");
    let mut st = bare();
    archforge_mof::rows::restore(&mut st, &then, &tables().0, &tables().1).unwrap();
    let mut earlier = over(st);
    earlier.set_read_only(true).unwrap();
    let was = earlier.token();
    assert_ne!(was, at, "another history");
    let found = listed(&mut earlier, "uml.package.list", json!({}), "packages", 0x10);
    assert_eq!(found[1]["inspected"], json!({ "history": was.history, "revision": was.revision }), "the version's own revision");
    assert_eq!(shared_collections(), collected + 2, "the version's state collected once more");
}

/// A batch runs its commands on its one revision, so a listing after a change in the same batch
/// reads the findings of the state the change made, not those kept from before it.
#[test]
fn a_listing_in_a_batch_reads_the_state_the_batch_made() {
    let mut s = over(imports_project());
    let rules = |out: &Json| {
        let sales = out["packages"].as_array().unwrap().iter().find(|p| p["id"] == id(0x10).to_string()).unwrap().clone();
        sales["findings"].as_array().unwrap().iter().map(|f| f["rule"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let (mut before, mut after) = (Vec::new(), Vec::new());
    s.batch("Add an owned Order", |b| {
        before = rules(&b.execute("uml.package.list", &json!({}))?);
        b.execute("uml.class.add", &json!({ "package": id(0x10).to_string(), "name": "Order" }))?;
        after = rules(&b.execute("uml.package.list", &json!({}))?);
        Ok(())
    })
    .unwrap();
    assert_eq!(before, ["ns.members-distinguishable", "ns.shadowing", "ns.members-distinguishable", "pkg.visibility"]);
    assert_eq!(after.iter().filter(|r| *r == "ns.shadowing").count(), 3, "both imported Orders now shadowed too: {after:?}");
}

/// Three namespaces, Alpha `70`, Beta `71` and Gamma `72`, each importing Lib1 `60` and Lib2 `62`,
/// whose Orders `61` and `63` collide; made in that order, or the other way round.
fn three_importers(reversed: bool) -> Store {
    let mut st = bare();
    let model = st.create(archforge_core::MODEL).unwrap();
    let libs = [(0x60, "Lib1"), (0x62, "Lib2")].map(|(n, name)| {
        let lib = package_in(&mut st, model, n, name);
        class_in(&mut st, lib, n + 1, "Order", VisibilityKind::Public);
        lib
    });
    let mut importers = vec![(0x70, "Alpha"), (0x71, "Beta"), (0x72, "Gamma")];
    if reversed {
        importers.reverse();
    }
    for (n, name) in importers {
        let ns = package_in(&mut st, model, n, name);
        for (k, lib) in libs.into_iter().enumerate() {
            import(&mut st, n + 0x10 * (k as u8 + 1), ns, Some(lib), VisibilityKind::Public);
        }
    }
    st
}

/// The namespaces a budget with `left` units leaves unresolved, by their first bytes.
fn unresolved_with(st: &Store, left: u64) -> Vec<u8> {
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - left).unwrap();
    let mut out: Vec<u8> =
        findings_within(st, &HERE, &mut budget).iter().filter(|f| f.status == FindingStatus::Unresolved).map(|f| f.subjects[0].0[0]).collect();
    out.dedup();
    out
}

/// A budget that runs out partway leaves the same namespaces unresolved whatever order the store
/// holds them in: the last by path, Gamma first, never a namespace before one it reached.
#[test]
fn a_budget_running_out_leaves_the_same_namespaces_unresolved_in_any_store_order() {
    let (forward, reversed) = (three_importers(false), three_importers(true));
    let mut whole = Budget::new();
    findings_within(&forward, &HERE, &mut whole);
    let mut partial = false;
    for left in 0..=whole.spent() {
        let found = unresolved_with(&forward, left);
        assert_eq!(found, unresolved_with(&reversed, left), "{left} units left");
        assert!([0x70, 0x71, 0x72].ends_with(&found), "{left}: the last ones by path: {found:?}");
        partial |= !found.is_empty() && found.len() < 3;
    }
    assert!(partial, "some budget reaches some namespaces and not others");
    assert!(unresolved_with(&forward, whole.spent()).is_empty(), "the whole budget reaches every one");
}

/// Runs `cmd` with `p`, which must succeed, and gives the id it made.
fn made(s: &mut Session<Store, ProjectView>, cmd: &str, p: Json) -> String {
    s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string()
}

/// The package `package` as `uml.package.list` gives it, and the imports `uml.relationship.list`
/// gives of it: each finding's rule and the revision it was read at, and each import's id.
fn as_listed(s: &mut Session<Store, ProjectView>, package: &str) -> (Vec<(Json, Json)>, Vec<Json>) {
    let packages = s.execute("uml.package.list", &json!({})).unwrap().value;
    let it = packages["packages"].as_array().unwrap().iter().find(|p| p["id"] == package).unwrap().clone();
    let found = it["findings"].as_array().unwrap().iter().map(|f| (f["rule"].clone(), f["inspected"].clone())).collect();
    let related = s.execute("uml.relationship.list", &json!({ "package": package })).unwrap().value;
    (found, related["relationships"].as_array().unwrap().iter().map(|r| r["id"].clone()).collect())
}

/// Historical isolation on a model made through the commands (400-16): Sales imports Shared and
/// Billing, each holding an Order, and its listing names the two Orders left out; Billing's import
/// removed, it names none. A read-only session over the version saved before the removal still
/// lists both imports and both findings, at its own revision, as does a second one over the same
/// version at its own, and the working session's listing stays its own.
#[test]
fn an_earlier_versions_session_lists_its_own_imports_and_findings_at_its_own_revision() {
    let mut st = bare();
    st.create(archforge_core::MODEL).unwrap();
    let mut s = over(st);
    let [sales, shared, billing] = ["Sales", "Shared", "Billing"].map(|n| made(&mut s, "uml.package.add", json!({ "name": n })));
    let mut imports = Vec::new();
    for package in [&shared, &billing] {
        made(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        let at = s.token();
        let read = json!({ "history": at.history, "revision": at.revision });
        let p = json!({ "importing_package": sales, "imported_package": package, "visibility": "public", "expected_revision": read });
        imports.push(json!(made(&mut s, "uml.package-import.add", p)));
    }
    let revision = |s: &Session<Store, ProjectView>| json!({ "history": s.token().history, "revision": s.token().revision });
    let distinguishable = (json!("ns.members-distinguishable"), revision(&s));
    let both = (vec![distinguishable.clone(), distinguishable], imports.clone());
    assert_eq!(as_listed(&mut s, &sales), both, "both Orders left out");
    let then = archforge_mof::rows::snapshot(s.doc(), &tables().0, &tables().1).unwrap();
    made(&mut s, "element.remove", json!({ "ids": [imports[1]] }));
    let now = (vec![], vec![imports[0].clone()]);
    assert_eq!(as_listed(&mut s, &sales), now, "Billing's import and its findings gone");
    let version = || {
        let mut st = bare();
        archforge_mof::rows::restore(&mut st, &then, &tables().0, &tables().1).unwrap();
        let mut earlier = over(st);
        earlier.set_read_only(true).unwrap();
        earlier
    };
    // Two sessions over the version, each at the same revision of a history of its own.
    for mut earlier in [version(), version()] {
        assert_ne!(revision(&earlier), revision(&s), "a history of its own");
        let distinguishable = (json!("ns.members-distinguishable"), revision(&earlier));
        assert_eq!(as_listed(&mut earlier, &sales), (vec![distinguishable.clone(), distinguishable], imports.clone()), "the version's own");
    }
    assert_eq!(as_listed(&mut s, &sales), now, "the working session's own");
}
