#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use archforge_mof::{ClassId, CompositeSlabs, Delta, Obj, Op, Store, Uuid, Value};
use archforge_uml::effective::{
    EffectiveResult, Inspected, LocalKey, Origins, Path, Record, ResolveError, ResultContext, Role, RouteKind, Status, pages, resolve,
};
use archforge_uml::findings::{Finding, FindingStatus, Site};
use archforge_uml::limits::{Budget, Limits, Stopped};
use archforge_uml::merge::contributions::received;
use archforge_uml::merge::transformations::Target;
use archforge_uml::merge::types::ResultType;
use archforge_uml::merge::{Checking, Evaluation, check};
use archforge_uml::{
    ASSOCIATION, ASSOCIATION_CLASS, CLASS, CONSTRAINT, DEPENDENCY, ELEMENT_IMPORT, GENERALIZATION, INSTANCE_VALUE, INTERFACE, OPERATION, PACKAGE,
    PACKAGE_IMPORT, PACKAGE_MERGE, PROPERTY, VisibilityKind, association, class, classifier, dependency, element_import, generalization, interface,
    named_element, namespace, package, package_import, package_merge, packageable_element, typed_element,
};

fn site(path: &str) -> Site {
    Site::Element(path.split("::").collect())
}

fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

fn store() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

fn element(st: &mut Store, kind: ClassId, n: u8, name: &str, owner: Option<(Obj, archforge_mof::PropId)>) -> Obj {
    let e = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(e, named_element::NAME, Value::str(name)).unwrap();
    if let Some((owner, prop)) = owner {
        st.push(owner, prop, Value::Ref(e)).unwrap();
    }
    if kind != PROPERTY && kind != OPERATION {
        st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    e
}

fn class_in(st: &mut Store, n: u8, name: &str, package: Obj, attributes: &[(u8, &str)]) -> Obj {
    let c = element(st, CLASS, n, name, Some((package, package::PACKAGED_ELEMENT)));
    for &(a, attribute) in attributes {
        element(st, PROPERTY, a, attribute, Some((c, class::OWNED_ATTRIBUTE)));
    }
    c
}

fn merge(st: &mut Store, n: u8, receiving: Obj, merged: Obj) {
    let m = st.create_with_uuid(PACKAGE_MERGE, id(n)).unwrap();
    st.set(m, package_merge::MERGED_PACKAGE, Value::Ref(merged)).unwrap();
    st.push(receiving, package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
}

fn import(st: &mut Store, n: u8, ns: Obj, imported: Obj) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, id(n)).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

fn element_import(st: &mut Store, n: u8, ns: Obj, element: Obj) -> Obj {
    let i = st.create_with_uuid(ELEMENT_IMPORT, id(n)).unwrap();
    st.set(i, element_import::IMPORTED_ELEMENT, Value::Ref(element)).unwrap();
    st.set(i, element_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.push(ns, namespace::ELEMENT_IMPORT, Value::Ref(i)).unwrap();
    i
}

fn at(n: u8) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(n) }
}

fn of(st: &Store, n: u8) -> EffectiveResult {
    resolve(st, &at(n), &Limits::DESIGN, &mut Budget::new()).unwrap()
}

fn routes(result: &EffectiveResult, record: &Record) -> Vec<Vec<Uuid>> {
    let paged = pages::sources(result, 7, &record.key, None, 100, &mut Budget::new()).unwrap();
    assert!(paged.complete);
    paged.entries.iter().map(|r| r.route.clone()).collect()
}

fn names(records: &[Record]) -> Vec<String> {
    records.iter().map(|r| r.names.join("/")).collect()
}

fn records(records: &[Record]) -> Vec<(String, String, Origins, Vec<Uuid>)> {
    records.iter().map(|r| (r.names.join("/"), r.path.to_string(), r.origins, r.key.sources().to_vec())).collect()
}

fn sources(result: &EffectiveResult, record: &Record) -> Vec<(Uuid, Uuid, Option<Uuid>, String)> {
    let of = result.provenance.contributions.iter().filter(|c| c.result == record.key);
    of.map(|c| (c.source.source, c.source.package, c.source.route, c.source.path.to_string())).collect()
}

fn origins(local: bool, imported: bool, merged: bool) -> Origins {
    Origins { local, imported, merged }
}

fn p1_p2_p3() -> Store {
    let mut st = store();
    let [p1, p2, p3, p4] = [(1, "P1"), (2, "P2"), (3, "P3"), (4, "P4")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "A", p1, &[(11, "a")]);
    class_in(&mut st, 12, "C", p1, &[(13, "c")]);
    let d = class_in(&mut st, 14, "D", p1, &[]);
    st.set(d, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
    class_in(&mut st, 20, "A", p2, &[(21, "b")]);
    merge(&mut st, 30, p2, p1);
    import(&mut st, 31, p3, p1);
    import(&mut st, 32, p4, p2);
    st
}

#[test]
fn p2_merges_p1_and_each_importer_sees_its_own_a() {
    let st = p1_p2_p3();
    let p2 = of(&st, 2);
    let (local_merged, merged) = (origins(true, false, true), origins(false, false, true));
    assert_eq!(
        records(&p2.elements),
        [
            ("A".into(), "P2".into(), local_merged, vec![id(10), id(20)]),
            ("C".into(), "P2".into(), merged, vec![id(12)]),
            ("D".into(), "P2".into(), merged, vec![id(14)])
        ]
    );
    assert_eq!(
        records(&p2.members),
        [
            ("b".into(), "P2::A".into(), origins(true, false, false), vec![id(21)]),
            ("c".into(), "P2::C".into(), merged, vec![id(13)]),
            ("a".into(), "P2::A".into(), merged, vec![id(11)])
        ]
    );
    assert_eq!(sources(&p2, &p2.elements[0]), [(id(10), id(1), Some(id(30)), "P1::A".into()), (id(20), id(2), None, "P2::A".into())]);
    assert_eq!(sources(&p2, &p2.members[2]), [(id(11), id(1), Some(id(30)), "P1::A::a".into())]);
    let p1 = of(&st, 1);
    assert_eq!(names(&p1.elements), ["A", "C", "D"]);
    assert_eq!(records(&p1.members)[0], ("a".into(), "P1::A".into(), origins(true, false, false), vec![id(11)]));
    let p3 = of(&st, 3);
    let imported = origins(false, true, false);
    assert_eq!(records(&p3.elements), [("A".into(), "P1".into(), imported, vec![id(10)]), ("C".into(), "P1".into(), imported, vec![id(12)])]);
    assert_eq!(records(&p3.members)[0], ("a".into(), "P1::A".into(), imported, vec![id(11)]));
    let p4 = of(&st, 4);
    let both = origins(false, true, true);
    assert_eq!(records(&p4.elements), [("C".into(), "P2".into(), both, vec![id(12)]), ("A".into(), "P2".into(), both, vec![id(10), id(20)])]);
    let mut members = names(&p4.members);
    members.sort();
    assert_eq!(members, ["a", "b", "c"]);
    assert_eq!(sources(&p4, &p4.elements[1]), [(id(10), id(1), Some(id(32)), "P1::A".into()), (id(20), id(2), Some(id(32)), "P2::A".into())]);
    assert_eq!(sources(&p4, &p4.elements[0]), [(id(12), id(1), Some(id(32)), "P1::C".into())]);
    let a = p4.members.iter().find(|m| m.key.sources() == [id(11)]).unwrap();
    assert_eq!(routes(&p4, a), [vec![id(32), id(30)]]);
    assert_eq!(routes(&p4, &p4.elements[0]), [vec![id(32), id(30)]], "C by the import, then the merge");
}

#[test]
fn what_a_merge_brings_is_admitted_by_the_import_rules() {
    let mut st = p1_p2_p3();
    let [p5, q] = [(5, "P5"), (6, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 60, "C", q, &[]);
    let p2 = obj(&st, 2);
    import(&mut st, 33, p5, p2);
    import(&mut st, 34, p5, q);
    let p5 = of(&st, 5);
    assert_eq!(names(&p5.elements), ["A"]);
    let found: Vec<_> = p5.findings.iter().map(|f| (f.rule, f.names(id(12)), f.names(id(60)))).collect();
    assert_eq!(found, [("ns.members-distinguishable", true, true); 2]);
}

#[test]
fn an_element_import_of_p2s_a_sees_p2s_result() {
    let mut st = p1_p2_p3();
    let (r, a) = (element(&mut st, PACKAGE, 5, "R", None), obj(&st, 20));
    element_import(&mut st, 40, r, a);
    let result = of(&st, 5);
    assert_eq!(records(&result.elements), [("A".into(), "P2".into(), origins(false, true, true), vec![id(10), id(20)])]);
    let a = &result.elements[0];
    assert_eq!(sources(&result, a), [(id(10), id(1), Some(id(40)), "P1::A".into()), (id(20), id(2), Some(id(40)), "P2::A".into())]);
    assert_eq!(routes(&result, a), [vec![id(40), id(30)], vec![id(40)]]);
    let members: Vec<_> = result.members.iter().map(|m| (m.names.join("/"), m.origins, routes(&result, m))).collect();
    assert_eq!(
        members,
        [("b".into(), origins(false, true, false), vec![vec![id(40)]]), ("a".into(), origins(false, true, true), vec![vec![id(40), id(30)]])]
    );
}

#[test]
fn an_element_import_of_p2s_a_keeps_its_alias_and_passes_on_only_when_public() {
    let mut st = p1_p2_p3();
    let [r, x, y, z] = [(5, "R"), (6, "X"), (7, "Y"), (8, "Z")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let a = obj(&st, 20);
    let base = element_import(&mut st, 40, r, a);
    st.set(base, element_import::ALIAS, Value::str("Base")).unwrap();
    import(&mut st, 41, x, r);
    let hidden = element_import(&mut st, 42, y, a);
    st.set(hidden, element_import::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
    import(&mut st, 43, z, y);
    for (n, by) in [(5, vec![id(40)]), (6, vec![id(41), id(40)])] {
        let result = of(&st, n);
        assert_eq!(records(&result.elements), [("Base".into(), "P2".into(), origins(false, true, true), vec![id(10), id(20)])]);
        assert_eq!(routes(&result, &result.elements[0]), [[by.as_slice(), &[id(30)]].concat(), by]);
    }
    assert_eq!(names(&of(&st, 7).elements), ["A"]);
    assert_eq!(names(&of(&st, 8).elements), Vec::<String>::new());
}

#[test]
fn an_element_import_of_p2s_a_collides_as_an_authored_one_does() {
    let mut st = p1_p2_p3();
    let [r, q] = [(5, "R"), (6, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 60, "A", q, &[]);
    let a = obj(&st, 20);
    element_import(&mut st, 40, r, a);
    import(&mut st, 41, r, q);
    let result = of(&st, 5);
    assert_eq!((names(&result.elements), names(&result.members)), (Vec::<String>::new(), Vec::<String>::new()));
    let found: Vec<_> = result.findings.iter().map(|f| (f.rule, f.names(id(20)), f.names(id(60)))).collect();
    assert_eq!(found, [("ns.members-distinguishable", true, true); 2]);
}

#[test]
fn an_element_import_and_a_package_import_of_p2s_a_are_one_record() {
    let mut st = p1_p2_p3();
    let [r, h] = [(5, "R"), (6, "H")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let (a, p4) = (obj(&st, 20), obj(&st, 4));
    element_import(&mut st, 40, h, a);
    import(&mut st, 41, r, h);
    import(&mut st, 42, r, p4);
    let result = of(&st, 5);
    let found: Vec<_> = records(&result.elements).into_iter().filter(|(name, ..)| name == "A").collect();
    assert_eq!(found, [("A".into(), "P2".into(), origins(false, true, true), vec![id(10), id(20)])]);
    let a = result.elements.iter().find(|e| e.names.as_ref() == ["A".into()]).unwrap();
    let through = |by: [u8; 2]| by.map(id).to_vec();
    let merged = |by: [u8; 2]| [through(by), vec![id(30)]].concat();
    assert_eq!(routes(&result, a), [merged([41, 40]), merged([42, 32]), through([41, 40]), through([42, 32])]);
}

#[test]
fn an_element_import_of_what_a_merging_package_does_not_merge_imports_it_itself() {
    let mut st = p1_p2_p3();
    let (r, p2) = (element(&mut st, PACKAGE, 5, "R", None), obj(&st, 2));
    let rule = element(&mut st, CONSTRAINT, 25, "Rule", Some((p2, namespace::OWNED_RULE)));
    element_import(&mut st, 40, r, rule);
    let result = of(&st, 5);
    assert_eq!(records(&result.elements), [("Rule".into(), "P2".into(), origins(false, true, false), vec![id(25)])]);
    assert_eq!(sources(&result, &result.elements[0]), [(id(25), id(25), Some(id(40)), "P2::Rule".into())]);
    assert_eq!(routes(&result, &result.elements[0]), [vec![id(40)]]);
}

#[test]
fn an_element_import_ends_at_the_element_when_another_packages_merges_make_it() {
    let mut st = store();
    let [r, p2, p3] = [(5, "R"), (2, "P2"), (3, "P3")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let a = class_in(&mut st, 20, "A", p2, &[(21, "b")]);
    class_in(&mut st, 30, "A", p3, &[(31, "c")]);
    merge(&mut st, 35, p3, p2);
    let base = element_import(&mut st, 40, r, a);
    st.set(base, element_import::ALIAS, Value::str("Base")).unwrap();
    import(&mut st, 41, r, p3);
    let result = of(&st, 5);
    let (imported, both) = (origins(false, true, false), origins(false, true, true));
    assert_eq!(
        records(&result.elements),
        [("Base".into(), "P2".into(), imported, vec![id(20)]), ("A".into(), "P3".into(), both, vec![id(20), id(30)])]
    );
    assert_eq!(result.provenance.routes.iter().find(|edge| edge.relationship == id(40)).map(|edge| edge.to), Some(id(20)));
    assert_eq!(routes(&result, &result.elements[0]), [vec![id(40)]]);
    assert_eq!(routes(&result, &result.elements[1]), [vec![id(41), id(35)], vec![id(41)]]);
}

fn obj(st: &Store, n: u8) -> Obj {
    st.by_uuid(id(n)).unwrap()
}

#[test]
fn r_with_s_and_t_in_every_insertion_order() {
    let build = |order: &[usize; 3], merges_reversed: bool| {
        let mut st = store();
        let packages = [(1, "R"), (2, "S"), (3, "T")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
        let classes = [(10, "r"), (20, "s"), (30, "t")];
        for &i in order {
            let (n, attribute) = classes[i];
            class_in(&mut st, n, "A", packages[i], &[(n + 1, attribute)]);
        }
        let mut merges = [(50, 1), (51, 2)];
        if merges_reversed {
            merges.reverse();
        }
        for (n, merged) in merges {
            merge(&mut st, n, packages[0], packages[merged]);
        }
        of(&st, 1)
    };
    let first = build(&[0, 1, 2], false);
    assert_eq!(records(&first.elements), [("A".into(), "R".into(), origins(true, false, true), vec![id(10), id(20), id(30)])]);
    let mut members = names(&first.members);
    members.sort();
    assert_eq!(members, ["r", "s", "t"]);
    for order in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        for reversed in [false, true] {
            assert_eq!(build(&order, reversed), first, "{order:?}, merges reversed: {reversed}");
        }
    }
}

#[test]
fn a_diamond_counts_its_shared_element_once_with_both_routes() {
    let mut st = store();
    let [r, s, t, u] = [(1, "R"), (2, "S"), (3, "T"), (4, "U")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 20, "A", s, &[(21, "s")]);
    class_in(&mut st, 30, "A", t, &[(31, "t")]);
    class_in(&mut st, 40, "A", u, &[(41, "u")]);
    for (n, receiving, merged) in [(50, r, s), (51, r, t), (52, s, u), (53, t, u)] {
        merge(&mut st, n, receiving, merged);
    }
    let result = of(&st, 1);
    assert_eq!(records(&result.elements), [("A".into(), "R".into(), origins(false, false, true), vec![id(20), id(30), id(40)])]);
    let mut members = names(&result.members);
    members.sort();
    assert_eq!(members, ["s", "t", "u"]);
    let shared = result.members.iter().find(|m| m.key.sources() == [id(41)]).unwrap();
    assert_eq!(sources(&result, shared), [(id(41), id(4), Some(id(50)), "U::A::u".into()), (id(41), id(4), Some(id(51)), "U::A::u".into())]);
    assert_eq!(routes(&result, shared), [vec![id(50), id(52)], vec![id(51), id(53)]]);
    assert!(result.provenance.routes.iter().all(|edge| edge.kind == RouteKind::Merge));
    let mut built = Budget::new();
    resolve(&st, &at(1), &Limits::DESIGN, &mut built).unwrap();
    let (mut graph, mut rules) = (Budget::new(), Budget::new());
    received(&st, r, &at(1).inspected, &mut graph).unwrap();
    check(&st, r, &mut Evaluation::new(Checking::StoredModel, at(1).inspected, &mut rules)).unwrap();
    assert_eq!(built.spent(), 64 + 9 - graph.spent() + rules.spent());
    let mut budget = Budget::new();
    pages::sources(&result, 7, &shared.key, None, 100, &mut budget).unwrap();
    assert_eq!(budget.spent(), 8);
}

#[test]
fn a_receiving_element_import_is_kept_and_its_target_not_merged() {
    let mut st = store();
    let [r, p, q] = [(1, "R"), (2, "P"), (3, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let x = class_in(&mut st, 30, "X", q, &[]);
    class_in(&mut st, 20, "Y", p, &[]);
    element_import(&mut st, 60, r, x);
    merge(&mut st, 61, r, p);
    let result = of(&st, 1);
    assert_eq!(
        records(&result.elements),
        [("X".into(), "Q".into(), origins(false, true, false), vec![id(30)]), ("Y".into(), "R".into(), origins(false, false, true), vec![id(20)])]
    );
    assert_eq!(sources(&result, &result.elements[0]), [(id(30), id(30), Some(id(60)), "Q::X".into())]);
    assert_eq!(routes(&result, &result.elements[0]), [vec![id(60)]]);
}

#[test]
fn the_paths_are_those_of_the_store_resolved_after_a_live_rename() {
    let snapshot = p1_p2_p3();
    let mut live = p1_p2_p3();
    live.set(obj(&live, 1), named_element::NAME, Value::str("Base")).unwrap();
    let before = of(&snapshot, 2);
    assert!(before.provenance.contributions.iter().filter(|c| c.source.route.is_some()).all(|c| &*c.source.path.parts()[0] == "P1"));
    let after = of(&live, 2);
    assert!(after.provenance.contributions.iter().filter(|c| c.source.route.is_some()).all(|c| &*c.source.path.parts()[0] == "Base"));
    assert_eq!(of(&snapshot, 2), before);
}

#[test]
fn an_element_and_a_merged_copy_of_it_are_two_elements() {
    let mut st = store();
    let [r, p2, h, p1] = [(1, "R"), (2, "P2"), (3, "H"), (4, "P1")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "A", p1, &[]);
    class_in(&mut st, 12, "Z", h, &[]);
    import(&mut st, 40, r, p2);
    import(&mut st, 41, r, h);
    merge(&mut st, 42, p2, p1);
    merge(&mut st, 43, p2, h);
    import(&mut st, 44, h, p1);
    let result = of(&st, 1);
    assert_eq!(names(&result.elements), Vec::<String>::new());
    let found: Vec<_> = result.findings.iter().map(|f| (f.rule, f.names(id(10)), f.names(id(12)), f.names(id(2)))).collect();
    let (a, z) = (("ns.members-distinguishable", true, false, true), ("ns.members-distinguishable", false, true, true));
    assert_eq!(found, [a, a, z, z]);
}

#[test]
fn two_packages_results_of_one_first_source_collide() {
    let mut st = store();
    let [r, p1, p2, p3, p5] = [(1, "R"), (2, "P1"), (3, "P2"), (4, "P3"), (5, "P5")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "A", p1, &[(11, "a")]);
    class_in(&mut st, 50, "A", p5, &[(51, "e")]);
    merge(&mut st, 30, p2, p1);
    merge(&mut st, 31, p3, p1);
    merge(&mut st, 32, p3, p5);
    import(&mut st, 40, r, p2);
    import(&mut st, 41, r, p3);
    let result = of(&st, 1);
    assert_eq!((names(&result.elements), names(&result.members)), (Vec::<String>::new(), Vec::<String>::new()));
    let found: Vec<_> = result.findings.iter().map(|f| (f.rule, f.names(id(10)), f.names(id(3)), f.names(id(4)))).collect();
    assert_eq!(found, [("ns.members-distinguishable", true, true, true); 2]);
    assert_eq!(*result.findings[0].subjects, [id(1), id(10), id(3), id(4), id(40)]);
}

#[test]
fn a_cancel_during_the_merge_part_stops_the_request() {
    let mut st = store();
    let [r, p] = [(1, "R"), (2, "P")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    for n in 0..25 {
        class_in(&mut st, 100 + n, "A", p, &[]);
    }
    merge(&mut st, 30, r, p);
    let (idle, cancelled) = (AtomicBool::new(false), AtomicBool::new(true));
    let mut budget = Budget::cancellable(&Limits::DESIGN, &idle);
    assert_eq!(resolve(&st, &at(1), &Limits::DESIGN, &mut budget).unwrap().elements.len(), 1);
    assert!(budget.spent() > 600, "the merge part reads past a cancel check: {}", budget.spent());
    let stopped = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::cancellable(&Limits::DESIGN, &cancelled));
    assert_eq!(stopped, Err(ResolveError::Stopped(Stopped::Cancelled)));
}

#[test]
fn what_a_package_merges_and_imports_is_its_own() {
    let mut st = store();
    let [r, p] = [(1, "R"), (2, "P")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "A", p, &[]);
    merge(&mut st, 30, r, p);
    import(&mut st, 31, r, p);
    let result = of(&st, 1);
    let [a] = result.elements.as_slice() else { panic!("one A: {:?}", result.elements) };
    assert_eq!((a.path.to_string(), a.origins), ("R".into(), origins(false, false, true)));
    assert_eq!(sources(&result, a), [(id(10), id(2), Some(id(30)), "P::A".into())]);
    assert_eq!(routes(&result, a), [vec![id(30)]]);
}

#[test]
fn an_importer_of_a_diamond_has_one_contribution_for_its_shared_element() {
    let mut st = store();
    let [r, s, t, u, x] = [(1, "R"), (2, "S"), (3, "T"), (4, "U"), (5, "X")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 20, "A", s, &[(21, "s")]);
    class_in(&mut st, 30, "A", t, &[(31, "t")]);
    class_in(&mut st, 40, "A", u, &[(41, "u")]);
    for (n, receiving, merged) in [(50, r, s), (51, r, t), (52, s, u), (53, t, u)] {
        merge(&mut st, n, receiving, merged);
    }
    import(&mut st, 54, x, r);
    let result = of(&st, 5);
    let shared = result.members.iter().find(|m| m.key.sources() == [id(41)]).unwrap();
    assert_eq!(sources(&result, shared), [(id(41), id(4), Some(id(54)), "U::A::u".into())]);
    assert_eq!(routes(&result, shared), [vec![id(54), id(50), id(52)], vec![id(54), id(51), id(53)]]);
}

#[test]
fn a_merged_element_brings_its_members_and_no_relationship() {
    let mut st = store();
    let [r, p] = [(1, "R"), (2, "P")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let billing = element(&mut st, INTERFACE, 10, "Billing", Some((p, package::PACKAGED_ELEMENT)));
    element(&mut st, OPERATION, 11, "pay", Some((billing, interface::OWNED_OPERATION)));
    let a = class_in(&mut st, 12, "A", p, &[]);
    let b = class_in(&mut st, 13, "B", p, &[]);
    let uses = element(&mut st, DEPENDENCY, 14, "uses", Some((p, package::PACKAGED_ELEMENT)));
    st.push(uses, dependency::CLIENT, Value::Ref(a)).unwrap();
    st.push(uses, dependency::SUPPLIER, Value::Ref(b)).unwrap();
    merge(&mut st, 30, r, p);
    let result = of(&st, 1);
    assert_eq!(names(&result.elements), ["A", "B", "Billing"]);
    assert_eq!(records(&result.members), [("pay".into(), "R::Billing".into(), origins(false, false, true), vec![id(11)])]);
}

#[test]
fn a_merged_result_is_public_when_one_of_its_sources_is() {
    let mut st = p1_p2_p3();
    let a = obj(&st, 20);
    st.set(a, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
    let p5 = element(&mut st, PACKAGE, 5, "P5", None);
    let p1 = obj(&st, 1);
    class_in(&mut st, 15, "E", p1, &[]);
    let e = class_in(&mut st, 16, "E", p5, &[]);
    st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
    let p2 = obj(&st, 2);
    merge(&mut st, 35, p2, p5);
    let p4 = of(&st, 4);
    let mut seen = names(&p4.elements);
    seen.sort();
    assert_eq!(seen, ["A", "C", "E"]);
}

#[test]
fn a_merge_of_nothing_brings_nothing() {
    let build = |with_merge: bool| {
        let mut st = store();
        let r = element(&mut st, PACKAGE, 1, "R", None);
        class_in(&mut st, 10, "A", r, &[(11, "a")]);
        if with_merge {
            let m = st.create_with_uuid(PACKAGE_MERGE, id(30)).unwrap();
            st.push(r, package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
        }
        of(&st, 1)
    };
    let merged = build(true);
    assert_eq!(merged, build(false));
    assert_eq!(records(&merged.elements), [("A".into(), "R".into(), origins(true, false, false), vec![id(10)])]);
    assert!(merged.provenance.routes.is_empty());
}

#[test]
fn a_merged_nested_package_is_one_record_as_an_own_one_is() {
    let mut st = store();
    let [r, p] = [(1, "R"), (2, "P")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let nested = element(&mut st, PACKAGE, 11, "Nested", Some((p, package::PACKAGED_ELEMENT)));
    class_in(&mut st, 12, "C", nested, &[]);
    let own = element(&mut st, PACKAGE, 13, "Own", Some((r, package::PACKAGED_ELEMENT)));
    class_in(&mut st, 14, "D", own, &[]);
    merge(&mut st, 30, r, p);
    let result = of(&st, 1);
    assert_eq!(
        records(&result.elements),
        [
            ("Own".into(), "R".into(), origins(true, false, false), vec![id(13)]),
            ("Nested".into(), "R".into(), origins(false, false, true), vec![id(11)])
        ]
    );
    assert_eq!(sources(&result, &result.elements[1]), [(id(11), id(2), Some(id(30)), "P::Nested".into())]);
    assert!(result.members.is_empty());
}

#[test]
fn an_element_import_of_a_merging_package_imports_the_package() {
    let mut st = store();
    let [root, r, q] = [(1, "Root"), (2, "R"), (3, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let p = element(&mut st, PACKAGE, 4, "P", Some((root, package::PACKAGED_ELEMENT)));
    class_in(&mut st, 10, "B", q, &[]);
    merge(&mut st, 41, p, q);
    element_import(&mut st, 40, r, p);
    let result = of(&st, 2);
    assert_eq!(records(&result.elements), [("P".into(), "Root".into(), origins(false, true, false), vec![id(4)])]);
    assert_eq!(sources(&result, &result.elements[0]), [(id(4), id(4), Some(id(40)), "Root::P".into())]);
}

#[test]
fn two_results_sharing_a_source_cannot_both_reach_one_package() {
    let mut st = store();
    let [r, h, p1, p2, p3] = [(1, "R"), (2, "H"), (3, "P1"), (4, "P2"), (5, "P3")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "A", p1, &[]);
    class_in(&mut st, 20, "A", p2, &[(21, "b")]);
    class_in(&mut st, 25, "A", p3, &[(26, "c")]);
    merge(&mut st, 30, p2, p1);
    merge(&mut st, 31, p3, p1);
    import(&mut st, 40, r, h);
    import(&mut st, 41, h, p2);
    import(&mut st, 42, h, p3);
    assert_eq!(names(&of(&st, 1).elements), Vec::<String>::new());
    let found: Vec<_> = of(&st, 2).findings.iter().map(|f| (f.rule, f.names(id(20)), f.names(id(25)))).collect();
    assert_eq!(found, [("ns.members-distinguishable", true, true); 2]);
}

#[test]
fn two_records_sharing_a_source_each_page_their_own_routes() {
    let mut st = p1_p2_p3();
    let r = element(&mut st, PACKAGE, 5, "R", None);
    let (a, p2) = (obj(&st, 10), obj(&st, 2));
    element_import(&mut st, 40, r, a);
    let base = st.list(r, namespace::ELEMENT_IMPORT).unwrap()[0].clone();
    let Value::Ref(base) = base else { panic!("an element import") };
    st.set(base, element_import::ALIAS, Value::str("Base")).unwrap();
    import(&mut st, 41, r, p2);
    let result = of(&st, 5);
    let base = result.elements.iter().find(|e| e.names.as_ref() == ["Base".into()]).unwrap();
    let merged = result.elements.iter().find(|e| e.key.sources() == [id(10), id(20)]).unwrap();
    assert_eq!(base.key.sources(), [id(10)]);
    assert_eq!(routes(&result, base), [vec![id(40)]]);
    assert_eq!(routes(&result, merged), [vec![id(41), id(30)], vec![id(41)]]);
}

#[test]
fn an_unmerged_result_of_a_merging_package_is_carried_by_its_import() {
    let mut st = store();
    let [r, p1, p2] = [(1, "R"), (2, "P1"), (3, "P2")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "A", p1, &[]);
    class_in(&mut st, 20, "B", p2, &[]);
    merge(&mut st, 30, p2, p1);
    import(&mut st, 40, r, p2);
    let result = of(&st, 1);
    let b = result.elements.iter().find(|e| e.key.sources() == [id(20)]).unwrap();
    assert_eq!(routes(&result, b), [vec![id(40)]]);
    let mut budget = Budget::new();
    pages::sources(&result, 7, &b.key, None, 100, &mut budget).unwrap();
    assert_eq!(budget.spent(), 1, "the import read; it ends at P2 at once");
}

#[test]
fn an_unsettled_merged_result_names_the_package_that_makes_it() {
    let mut st = store();
    let [a, b, shared, d, e] = [(1, "A"), (2, "B"), (3, "Shared"), (4, "D"), (6, "E")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "Order", shared, &[]);
    class_in(&mut st, 11, "Order", e, &[]);
    merge(&mut st, 30, d, e);
    for (n, from, to) in [(20, a, shared), (21, a, b), (22, b, a), (23, b, d)] {
        import(&mut st, n, from, to);
    }
    let found = archforge_uml::import_findings::findings(&st, &Inspected::Working { history: 1, revision: 1 });
    let in_a: Vec<_> = found.iter().filter(|f| f.subjects.first() == Some(&id(1)) && f.names(id(11))).map(|f| (f.rule, f.names(id(4)))).collect();
    assert_eq!(in_a, [("ns.unresolved", true)]);
}

fn typed(typed: &[(u8, u8, &str, u8)]) -> Store {
    let mut st = store();
    let [r, p, lib] = [(1, "R"), (2, "P"), (3, "Lib")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    for (n, name, package) in [(10, "A", r), (15, "Amount", r), (20, "A", p), (25, "Amount", p), (31, "Money", lib), (32, "Gold", lib)] {
        class_in(&mut st, n, name, package, &[]);
    }
    for (n, name) in [(33, "Silver"), (34, "Base")] {
        class_in(&mut st, n, name, lib, &[]);
    }
    for (n, name) in [(35, "Port"), (36, "Plug")] {
        element(&mut st, INTERFACE, n, name, Some((lib, package::PACKAGED_ELEMENT)));
    }
    for (n, specific) in [(38, 32), (39, 33)] {
        let g = st.create_with_uuid(GENERALIZATION, id(n)).unwrap();
        st.push(obj(&st, specific), classifier::GENERALIZATION, Value::Ref(g)).unwrap();
        st.set(g, generalization::GENERAL, Value::Ref(obj(&st, 34))).unwrap();
    }
    let ghost = st.create_with_uuid(CLASS, id(37)).unwrap();
    merge(&mut st, 30, r, p);
    for &(n, holder, name, ty) in typed {
        let held = if holder < 10 { (INSTANCE_VALUE, package::PACKAGED_ELEMENT) } else { (PROPERTY, class::OWNED_ATTRIBUTE) };
        let owner = obj(&st, holder);
        let e = element(&mut st, held.0, n, name, Some((owner, held.1)));
        if ty != 0 {
            st.set(e, typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
        }
    }
    st.apply_delta(&Delta(vec![Op::Destroy { obj: ghost, class: CLASS, uuid: id(37) }])).unwrap();
    st
}

fn type_of(result: &EffectiveResult, sources: &[u8]) -> Option<ResultType> {
    let sources: Vec<Uuid> = sources.iter().map(|&n| id(n)).collect();
    let mut records = result.elements.iter().chain(&result.members);
    records.find(|r| r.key.sources() == sources).unwrap_or_else(|| panic!("a record of {sources:?}")).ty.clone()
}

fn found(result: &EffectiveResult) -> Vec<(&'static str, FindingStatus)> {
    result.findings.iter().map(|f| (f.rule, f.status)).collect()
}

fn unresolved(alternatives: &[(u8, u8)]) -> ResultType {
    ResultType::Unresolved(alternatives.iter().map(|&(n, t)| (id(n), (t != 0).then(|| id(t)))).collect())
}

const CLASH: [(u8, u8, &str, u8); 2] = [(12, 10, "clash", 35), (22, 20, "clash", 36)];

#[test]
fn each_type_case_gives_its_type_and_the_status_a_known_violation_dominates() {
    let (none, unsure) = ([], [("merge.general.C6", FindingStatus::Unresolved), ("merge.general.C5", FindingStatus::Unresolved)]);
    let wrong = [("merge.general.C6", FindingStatus::Violation), ("merge.general.C5", FindingStatus::Violation)];
    let amount = ResultType::Resolved(Target::Result(Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]))));
    let money = ResultType::Resolved(Target::Authored(id(31)));
    let cases: [(&str, &[(u8, u8, &str, u8)], &[u8], ResultType, Status, &[(&str, FindingStatus)]); 9] = [
        ("an unmatched untyped attribute", &[(21, 20, "solo", 0)], &[21], ResultType::Absent, Status::NoViolations, &none),
        ("untyped exact copies", &[(61, 1, "blank", 0), (71, 2, "blank", 0)], &[61, 71], ResultType::Absent, Status::NoViolations, &none),
        ("both types absent", &[(11, 10, "bare", 0), (21, 20, "bare", 0)], &[11, 21], ResultType::Absent, Status::NoViolations, &none),
        (
            "one type absent",
            &[(11, 10, "half", 31), (21, 20, "half", 0)],
            &[11, 21],
            unresolved(&[(11, 31), (21, 0)]),
            Status::NotFullyVerified,
            &unsure,
        ),
        ("the same type", &[(11, 10, "cost", 31), (21, 20, "cost", 31)], &[11, 21], money, Status::NoViolations, &none),
        ("types with one result", &[(11, 10, "fee", 15), (21, 20, "fee", 25)], &[11, 21], amount, Status::NoViolations, &none),
        (
            "a common supertype",
            &[(11, 10, "prize", 32), (21, 20, "prize", 33)],
            &[11, 21],
            unresolved(&[(11, 32), (21, 33)]),
            Status::NotFullyVerified,
            &unsure,
        ),
        ("unrelated classes", &[(11, 10, "odd", 31), (21, 20, "odd", 32)], &[11, 21], unresolved(&[(11, 31), (21, 32)]), Status::Violations, &wrong),
        (
            "other nonconforming types",
            &[(11, 10, "link", 35), (21, 20, "link", 36)],
            &[11, 21],
            unresolved(&[(11, 35), (21, 36)]),
            Status::Violations,
            &wrong,
        ),
    ];
    for (case, typed_as, sources, ty, status, findings) in cases {
        let result = of(&typed(typed_as), 1);
        assert_eq!((type_of(&result, sources), result.header.status, found(&result)), (Some(ty.clone()), status, findings.to_vec()), "{case}");
        if let ResultType::Resolved(Target::Result(key)) = &ty {
            assert!(result.elements.iter().any(|e| e.key == *key), "{case}: the type is a record of the result");
        }
        let beside = of(&typed(&[typed_as, &CLASH].concat()), 1);
        assert_eq!((type_of(&beside, sources), beside.header.status), (Some(ty), Status::Violations), "{case} beside a known violation");
        assert_eq!(type_of(&beside, &[12, 22]), Some(unresolved(&[(12, 35), (22, 36)])));
    }
}

#[test]
fn a_dangling_type_fails_the_result_that_holds_it() {
    let dangling = |n: u8, path: &str| {
        let (subjects, paths) = (Box::new([id(n)]), Box::new([site(path)]));
        let found = Finding { rule: "merge.integrity.dangling-type", status: FindingStatus::Violation, subjects, paths, inspected: at(1).inspected };
        Err(ResolveError::DanglingType(Box::new([found])))
    };
    let resolved = |st: &Store, n: u8| resolve(st, &at(n), &Limits::DESIGN, &mut Budget::new());
    let gone = [(11, 10, "gone", 37), (21, 20, "gone", 31)];
    assert_eq!(resolved(&typed(&gone), 1), dangling(11, "R::A::gone"));
    assert_eq!(resolved(&typed(&[&gone[..], &CLASH].concat()), 1), dangling(11, "R::A::gone"));
    assert_eq!(resolved(&typed(&[(41, 31, "lost", 37)]), 3), dangling(41, "Lib::Money::lost"));
    let mut st = typed(&gone);
    let x = element(&mut st, PACKAGE, 6, "X", None);
    let r = obj(&st, 1);
    element_import(&mut st, 40, x, r);
    let x = of(&st, 6);
    assert_eq!((names(&x.elements), x.header.status, x.findings), (vec!["R".to_string()], Status::NoViolations, vec![]));
}

#[test]
fn a_record_no_merge_makes_has_its_authored_type() {
    let mut st = typed(&[(41, 31, "rate", 32), (42, 31, "note", 0)]);
    let lib = of(&st, 3);
    let gold = ResultType::Resolved(Target::Authored(id(32)));
    assert_eq!((type_of(&lib, &[41]), type_of(&lib, &[42]), lib.header.status), (Some(gold), Some(ResultType::Absent), Status::NoViolations));
    assert_eq!(type_of(&lib, &[31]), None, "a class is no typed element");
    let p = obj(&st, 2);
    let gate = element(&mut st, INTERFACE, 40, "Gate", Some((p, package::PACKAGED_ELEMENT)));
    let hook = element(&mut st, CLASS, 44, "Hook", Some((gate, interface::NESTED_CLASSIFIER)));
    for (n, name, ty) in [(43, "total", obj(&st, 25)), (45, "hook", hook), (46, "price", obj(&st, 31))] {
        let a = element(&mut st, PROPERTY, n, name, Some((gate, interface::OWNED_ATTRIBUTE)));
        st.set(a, typed_element::TYPE, Value::Ref(ty)).unwrap();
    }
    let r = of(&st, 1);
    let amount = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]));
    assert_eq!(type_of(&r, &[43]), Some(ResultType::Resolved(Target::Result(amount))));
    assert_eq!(type_of(&r, &[46]), Some(ResultType::Resolved(Target::Authored(id(31)))));
    assert_eq!((type_of(&r, &[45]), r.header.status), (Some(unresolved(&[(45, 44)])), Status::NoViolations));
}

#[test]
fn an_importer_holds_the_merges_types_and_their_findings() {
    let mut st = typed(&[(11, 10, "half", 31), (21, 20, "half", 0), (13, 10, "fee", 15), (23, 20, "fee", 25)]);
    let [q, z] = [(4, "Q"), (5, "Z")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 52, "Amount", z, &[]);
    let r = obj(&st, 1);
    import(&mut st, 50, q, r);
    import(&mut st, 51, q, z);
    let q = of(&st, 4);
    assert_eq!(names(&q.elements), ["A"]);
    assert_eq!((type_of(&q, &[11, 21]), q.header.status), (Some(unresolved(&[(11, 31), (21, 0)])), Status::NotFullyVerified));
    let amount = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]));
    assert_eq!(type_of(&q, &[13, 23]), Some(ResultType::Resolved(Target::Result(Arc::clone(&amount)))));
    let unsure = [("merge.general.C6", FindingStatus::Unresolved), ("merge.general.C5", FindingStatus::Unresolved)];
    assert_eq!(found(&q), [[("ns.members-distinguishable", FindingStatus::Diagnostic); 2].as_slice(), &unsure].concat());
    let mut bare = q.clone();
    for record in &mut bare.members {
        record.ty = None;
    }
    assert_eq!(q.accounted_bytes() - bare.accounted_bytes(), 2 * size_of::<(Uuid, Option<Uuid>)>() + amount.accounted_bytes());
}

#[test]
fn an_unresolved_type_gives_each_sources_alternative_by_the_results_paths() {
    let mut st =
        typed(&[(11, 10, "half", 31), (21, 20, "half", 0), (13, 10, "bare", 0), (23, 20, "bare", 0), (14, 10, "cost", 31), (24, 20, "cost", 31)]);
    let record = |result: &EffectiveResult, sources: &[u8]| {
        let sources: Vec<Uuid> = sources.iter().map(|&n| id(n)).collect();
        result.elements.iter().chain(&result.members).find(|r| r.key.sources() == sources).unwrap().clone()
    };
    let r = of(&st, 1);
    let read = |found: Option<Vec<(&Path, Option<&Path>)>>| {
        found.map(|each| each.iter().map(|(s, t)| (s.to_string(), t.map(ToString::to_string))).collect::<Vec<_>>())
    };
    let half = Some(vec![("R::A".to_string(), Some("Lib::Money".to_string())), ("P::A".to_string(), None)]);
    assert_eq!(read(r.alternatives(&record(&r, &[11, 21]))), half);
    for (case, sources) in [("an absent type", &[13, 23][..]), ("a class", &[10, 20]), ("one type", &[14, 24])] {
        assert_eq!(read(r.alternatives(&record(&r, sources))), None, "{case}");
    }
    let q = element(&mut st, PACKAGE, 4, "Q", None);
    let imported = obj(&st, 1);
    import(&mut st, 50, q, imported);
    let q = of(&st, 4);
    assert_eq!(read(q.alternatives(&record(&q, &[11, 21]))), half, "read by an importer");
}

#[test]
fn types_and_findings_spend_from_the_request() {
    let spent = |typed_as: &[(u8, u8, &str, u8)]| {
        let st = typed(typed_as);
        let (mut resolved, mut checked) = (Budget::new(), Budget::new());
        resolve(&st, &at(1), &Limits::DESIGN, &mut resolved).unwrap();
        check(&st, obj(&st, 1), &mut Evaluation::new(Checking::StoredModel, at(1).inspected, &mut checked)).unwrap();
        (resolved.spent(), checked.spent())
    };
    let (odd, odd_check) = spent(&[(11, 10, "odd", 31), (21, 20, "odd", 32)]);
    let (same, same_check) = spent(&[(11, 10, "odd", 31), (21, 20, "odd", 31)]);
    let paths = [4, 4, 3, 3].iter().sum::<u64>();
    assert_eq!(odd - same, odd_check - same_check + 2 * 2 + 2 * 2 + paths);
}

#[test]
fn a_finding_two_packages_merges_make_is_the_results_once() {
    let mut st = store();
    let [r, p, s] = [(1, "R"), (2, "P"), (3, "S")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "", p, &[]);
    class_in(&mut st, 20, "Extra", s, &[]);
    merge(&mut st, 30, r, p);
    import(&mut st, 31, r, s);
    merge(&mut st, 32, s, p);
    let result = of(&st, 1);
    assert_eq!(records(&result.elements)[1], ("Extra".into(), "S".into(), origins(false, true, false), vec![id(20)]));
    let rules: Vec<_> = result.findings.iter().map(|f| (f.rule, f.subjects.to_vec())).collect();
    let c5 = |merge: u8| ("merge.general.C5", vec![id(merge)]);
    assert_eq!(rules, [("merge.package.C1", vec![id(10)]), c5(30), c5(32)]);
    assert_eq!(result.header.status, Status::Violations);
}

#[test]
fn a_record_the_merge_and_an_import_share_has_the_merges_type() {
    let mut st = typed(&[]);
    let (r, p, amount) = (obj(&st, 1), obj(&st, 2), obj(&st, 25));
    let solo = class_in(&mut st, 26, "Solo", p, &[]);
    let value = element(&mut st, PROPERTY, 27, "value", Some((solo, class::OWNED_ATTRIBUTE)));
    st.set(value, typed_element::TYPE, Value::Ref(amount)).unwrap();
    let next = element(&mut st, PROPERTY, 28, "next", Some((solo, class::OWNED_ATTRIBUTE)));
    st.set(next, typed_element::TYPE, Value::Ref(solo)).unwrap();
    element_import(&mut st, 40, r, solo);
    let Value::Ref(alias) = st.list(r, namespace::ELEMENT_IMPORT).unwrap()[0].clone() else { panic!("an element import") };
    st.set(alias, element_import::ALIAS, Value::str("Alias")).unwrap();
    let result = of(&st, 1);
    let solo = result.elements.iter().find(|e| e.key.sources() == [id(26)]).unwrap();
    assert_eq!(solo.origins, origins(false, true, true));
    let key = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]));
    assert_eq!(type_of(&result, &[27]), Some(ResultType::Resolved(Target::Result(key))));
    let Some(ResultType::Resolved(Target::Result(of_next))) = type_of(&result, &[28]) else { panic!("next's type is a result") };
    assert_eq!(of_next, solo.key);
    assert!(Arc::ptr_eq(&of_next, &solo.key), "the record holds the merge's key, the one its type points to");
    let mut bare = result.clone();
    bare.members.iter_mut().filter(|m| m.key.sources() == [id(28)]).for_each(|m| m.ty = None);
    assert_eq!(bare.accounted_bytes(), result.accounted_bytes());
}

#[test]
fn a_record_a_receiving_packages_own_result_joins_has_the_merges_type() {
    let amount = ResultType::Resolved(Target::Result(Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]))));
    for r_first in [true, false] {
        let mut st = typed(&[]);
        let (r, p_amount) = (obj(&st, 1), obj(&st, 25));
        let own = class_in(&mut st, 16, "Own", r, &[]);
        let value = element(&mut st, PROPERTY, 17, "value", Some((own, class::OWNED_ATTRIBUTE)));
        st.set(value, typed_element::TYPE, Value::Ref(p_amount)).unwrap();
        let [q, s] = [(4, "Q"), (5, "S")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
        element_import(&mut st, 51, s, own);
        let Value::Ref(mine) = st.list(s, namespace::ELEMENT_IMPORT).unwrap()[0].clone() else { panic!("an element import") };
        st.set(mine, element_import::ALIAS, Value::str("Mine")).unwrap();
        let imports = if r_first { [(50, r), (52, s)] } else { [(52, s), (50, r)] };
        for (n, imported) in imports {
            import(&mut st, n, q, imported);
        }
        assert_eq!(type_of(&of(&st, 1), &[17]), Some(amount.clone()), "R's own result");
        let q = of(&st, 4);
        let own = q.elements.iter().find(|e| e.key.sources() == [id(16)]).unwrap();
        assert_eq!((own.names.len(), own.origins), (2, origins(false, true, false)), "R first: {r_first}");
        assert_eq!(type_of(&q, &[17]), Some(amount.clone()), "R first: {r_first}");
    }
}

#[test]
fn an_alias_of_a_receiving_packages_own_element_has_the_merges_type() {
    let mut st = typed(&[]);
    let (r, p_amount) = (obj(&st, 1), obj(&st, 25));
    let own = class_in(&mut st, 16, "Own", r, &[]);
    let value = element(&mut st, PROPERTY, 17, "value", Some((own, class::OWNED_ATTRIBUTE)));
    st.set(value, typed_element::TYPE, Value::Ref(p_amount)).unwrap();
    let q = element(&mut st, PACKAGE, 4, "Q", None);
    element_import(&mut st, 51, q, own);
    let Value::Ref(mine) = st.list(q, namespace::ELEMENT_IMPORT).unwrap()[0].clone() else { panic!("an element import") };
    st.set(mine, element_import::ALIAS, Value::str("Mine")).unwrap();
    import(&mut st, 50, q, r);
    let q = of(&st, 4);
    assert!(names(&q.elements).contains(&"Mine".to_string()));
    let amount = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]));
    assert_eq!(type_of(&q, &[17]), Some(ResultType::Resolved(Target::Result(amount))));
}

#[test]
fn an_association_with_a_dangling_end_type_fails_the_result_that_reads_it() {
    let with = |holder: (u8, &str), (n, name): (u8, &str), other: Option<u8>| {
        let mut st = typed(&[]);
        let money = obj(&st, 31);
        let gone = st.create_with_uuid(CLASS, id(57)).unwrap();
        let package = if holder.0 == 3 { obj(&st, 3) } else { element(&mut st, PACKAGE, holder.0, holder.1, None) };
        let link = element(&mut st, ASSOCIATION, n, name, Some((package, package::PACKAGED_ELEMENT)));
        for (k, end, ty) in [(n + 1, "money", Some(money)), (n + 2, "other", other.map(|_| gone))] {
            let end = element(&mut st, PROPERTY, k, end, Some((link, association::OWNED_END)));
            if let Some(ty) = ty {
                st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
            }
        }
        st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class: CLASS, uuid: id(57) }])).unwrap();
        resolve(&st, &at(3), &Limits::DESIGN, &mut Budget::new())
    };
    let dangling = |n: u8, path: &str| {
        let (subjects, paths) = (Box::new([id(n)]), Box::new([site(path)]));
        let found = Finding { rule: "merge.integrity.dangling-type", status: FindingStatus::Violation, subjects, paths, inspected: at(3).inspected };
        Err(ResolveError::DanglingType(Box::new([found])))
    };
    assert_eq!(with((3, "Lib"), (60, "link"), Some(57)), dangling(62, "Lib::link::other"));
    assert_eq!(with((6, "Y"), (63, "tie"), Some(57)), dangling(65, "Y::tie::other"));
    let loose = with((3, "Lib"), (66, "loose"), None).unwrap();
    assert_eq!((loose.header.status, loose.findings), (Status::NoViolations, vec![]));
}

#[test]
fn a_copied_member_the_merge_and_an_import_share_has_the_merges_type() {
    let amount = ResultType::Resolved(Target::Result(Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]))));
    for r_first in [true, false] {
        let mut st = typed(&[]);
        let (r, p, p_amount) = (obj(&st, 1), obj(&st, 2), obj(&st, 25));
        let gate = element(&mut st, INTERFACE, 40, "Gate", Some((p, package::PACKAGED_ELEMENT)));
        let total = element(&mut st, PROPERTY, 43, "total", Some((gate, interface::OWNED_ATTRIBUTE)));
        st.set(total, typed_element::TYPE, Value::Ref(p_amount)).unwrap();
        let [q, s] = [(4, "Q"), (5, "S")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
        let door = element_import(&mut st, 51, s, gate);
        st.set(door, element_import::ALIAS, Value::str("Door")).unwrap();
        let imports = if r_first { [(50, r), (52, s)] } else { [(52, s), (50, r)] };
        for (n, imported) in imports {
            import(&mut st, n, q, imported);
        }
        assert_eq!(type_of(&of(&st, 1), &[43]), Some(amount.clone()), "R's own result");
        let q = of(&st, 4);
        let gate = q.elements.iter().find(|e| e.key.sources() == [id(40)]).unwrap();
        assert_eq!(gate.origins, origins(false, true, true), "R first: {r_first}");
        assert_eq!(type_of(&q, &[43]), Some(amount.clone()), "R first: {r_first}");
    }
}

#[test]
fn a_merge_whose_only_result_is_an_association_gives_its_findings() {
    let mut st = store();
    let [r, p, lib] = [(1, "R"), (2, "P"), (3, "Lib")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let money = class_in(&mut st, 31, "Money", lib, &[]);
    let port = element(&mut st, INTERFACE, 35, "Port", Some((lib, package::PACKAGED_ELEMENT)));
    let plug = element(&mut st, INTERFACE, 36, "Plug", Some((lib, package::PACKAGED_ELEMENT)));
    for (n, package, other) in [(60, r, port), (70, p, plug)] {
        let link = element(&mut st, ASSOCIATION, n, "link", Some((package, package::PACKAGED_ELEMENT)));
        for (k, end, ty) in [(n + 1, "money", money), (n + 2, "other", other)] {
            let end = element(&mut st, PROPERTY, k, end, Some((link, association::OWNED_END)));
            st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
        }
    }
    merge(&mut st, 30, r, p);
    let mut checked = Budget::new();
    let mut evaluation = Evaluation::new(Checking::StoredModel, at(1).inspected, &mut checked);
    check(&st, r, &mut evaluation).unwrap();
    let expected = evaluation.finish().unwrap().findings;
    let rules: Vec<_> = expected.iter().map(|f| (f.rule, f.status)).collect();
    assert_eq!(rules, [("merge.association.T1", FindingStatus::Unresolved), ("merge.general.C5", FindingStatus::Unresolved)]);
    let result = of(&st, 1);
    assert_eq!(records(&result.elements), [("link".into(), "R".into(), origins(true, false, true), vec![id(60), id(70)])]);
    assert_eq!((result.findings, result.header.status), (expected, Status::NotFullyVerified));
}

#[test]
fn an_associations_ends_spend_from_the_request_each() {
    let spent = |ends: u8| {
        let mut st = typed(&[]);
        let lib = obj(&st, 3);
        let link = element(&mut st, ASSOCIATION, 60, "link", Some((lib, package::PACKAGED_ELEMENT)));
        for k in 0..ends {
            element(&mut st, PROPERTY, 61 + k, &format!("end{k}"), Some((link, association::OWNED_END)));
        }
        let mut budget = Budget::new();
        resolve(&st, &at(3), &Limits::DESIGN, &mut budget).unwrap();
        budget.spent()
    };
    assert_eq!(spent(4) - spent(2), 2 * 2);
}

#[test]
fn a_merge_whose_only_result_is_an_association_fails_on_its_dangling_type() {
    let mut st = store();
    let [r, p, lib] = [(1, "R"), (2, "P"), (3, "Lib")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let money = class_in(&mut st, 31, "Money", lib, &[]);
    let port = element(&mut st, INTERFACE, 35, "Port", Some((lib, package::PACKAGED_ELEMENT)));
    let gone = st.create_with_uuid(CLASS, id(57)).unwrap();
    for (n, package, other) in [(60, r, port), (70, p, gone)] {
        let link = element(&mut st, ASSOCIATION, n, "link", Some((package, package::PACKAGED_ELEMENT)));
        for (k, end, ty) in [(n + 1, "money", money), (n + 2, "other", other)] {
            let end = element(&mut st, PROPERTY, k, end, Some((link, association::OWNED_END)));
            st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
        }
    }
    merge(&mut st, 30, r, p);
    st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class: CLASS, uuid: id(57) }])).unwrap();
    let mut checked = Budget::new();
    let mut evaluation = Evaluation::new(Checking::StoredModel, at(1).inspected, &mut checked);
    check(&st, r, &mut evaluation).unwrap();
    let all = evaluation.finish().unwrap().findings;
    let expected: Box<[Finding]> = all.into_iter().filter(|f| f.rule == "merge.integrity.dangling-type").collect();
    assert_eq!(expected.iter().map(|f| f.subjects.to_vec()).collect::<Vec<_>>(), [vec![id(72)]]);
    assert_eq!(resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new()), Err(ResolveError::DanglingType(expected)));
}

#[test]
fn a_type_two_packages_merges_make_points_to_the_records_own_key() {
    let mut st = typed(&[]);
    let (r, p) = (obj(&st, 1), obj(&st, 2));
    let b = class_in(&mut st, 26, "B", p, &[]);
    let s = element(&mut st, PACKAGE, 5, "S", None);
    merge(&mut st, 53, s, p);
    let owner = class_in(&mut st, 41, "Owner", s, &[]);
    let attribute = element(&mut st, PROPERTY, 42, "b", Some((owner, class::OWNED_ATTRIBUTE)));
    st.set(attribute, typed_element::TYPE, Value::Ref(b)).unwrap();
    element_import(&mut st, 51, r, owner);
    let result = of(&st, 1);
    let b = result.elements.iter().find(|e| e.key.sources() == [id(26)]).unwrap();
    let Some(ResultType::Resolved(Target::Result(of_b))) = type_of(&result, &[42]) else { panic!("b's type is a result") };
    assert_eq!(of_b, b.key);
    assert!(Arc::ptr_eq(&of_b, &b.key), "b's type points to the key B's record holds");
    let mut bare = result.clone();
    bare.members.iter_mut().filter(|m| m.key.sources() == [id(42)]).for_each(|m| m.ty = None);
    assert_eq!(bare.accounted_bytes(), result.accounted_bytes());
}

#[test]
fn a_merged_association_the_receiving_package_does_not_own_is_its_own_and_read() {
    let with = |gone: bool| {
        let mut st = store();
        let [r, p, lib] = [(1, "R"), (2, "P"), (3, "Lib")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
        let money = class_in(&mut st, 31, "Money", lib, &[]);
        let plug = element(&mut st, INTERFACE, 36, "Plug", Some((lib, package::PACKAGED_ELEMENT)));
        let ghost = st.create_with_uuid(CLASS, id(57)).unwrap();
        let link = element(&mut st, ASSOCIATION, 70, "link", Some((p, package::PACKAGED_ELEMENT)));
        for (k, end, ty) in [(71, "money", money), (72, "other", if gone { ghost } else { plug })] {
            let end = element(&mut st, PROPERTY, k, end, Some((link, association::OWNED_END)));
            st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
        }
        merge(&mut st, 30, r, p);
        st.apply_delta(&Delta(vec![Op::Destroy { obj: ghost, class: CLASS, uuid: id(57) }])).unwrap();
        resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new())
    };
    let result = with(false).unwrap();
    assert_eq!(records(&result.elements), [("link".into(), "R".into(), origins(false, false, true), vec![id(70)])]);
    let (subjects, paths) = (Box::new([id(72)]), Box::new([site("P::link::other")]));
    let found = Finding { rule: "merge.integrity.dangling-type", status: FindingStatus::Violation, subjects, paths, inspected: at(1).inspected };
    assert_eq!(with(true), Err(ResolveError::DanglingType(Box::new([found]))));
}

#[test]
fn two_packages_copies_of_one_element_never_join_in_an_importer() {
    let mut st = store();
    let [r, p, s, q] = [(1, "R"), (2, "P"), (5, "S"), (4, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let b = class_in(&mut st, 26, "B", p, &[]);
    class_in(&mut st, 16, "B", r, &[]);
    class_in(&mut st, 17, "B", s, &[]);
    let owner = class_in(&mut st, 41, "Owner", p, &[]);
    let value = element(&mut st, PROPERTY, 42, "value", Some((owner, class::OWNED_ATTRIBUTE)));
    st.set(value, typed_element::TYPE, Value::Ref(b)).unwrap();
    merge(&mut st, 30, r, p);
    merge(&mut st, 53, s, p);
    import(&mut st, 50, q, r);
    import(&mut st, 52, q, s);
    let result = of(&st, 4);
    assert_eq!((names(&result.elements), names(&result.members)), (Vec::<String>::new(), Vec::<String>::new()));
    let found: Vec<_> = result.findings.iter().map(|f| (f.rule, f.paths.iter().map(|p| p.to_string()).collect::<Vec<_>>())).collect();
    let excluded = |paths: &[&str]| ("ns.members-distinguishable", paths.iter().map(|p| p.to_string()).collect::<Vec<_>>());
    let expected = [
        excluded(&["Q", "R::B", "S::B", "Q → R"]),
        excluded(&["Q", "S::B", "R::B", "Q → S"]),
        excluded(&["Q", "P::Owner", "R", "S", "Q → R"]),
        excluded(&["Q", "P::Owner", "S", "R", "Q → S"]),
    ];
    assert_eq!(found, expected);
}

#[test]
fn merged_associations_fail_with_every_dangling_type_their_check_found() {
    let mut st = store();
    let [r, p, lib] = [(1, "R"), (2, "P"), (3, "Lib")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let money = class_in(&mut st, 31, "Money", lib, &[]);
    let port = element(&mut st, INTERFACE, 35, "Port", Some((lib, package::PACKAGED_ELEMENT)));
    let [gone, lost] = [57, 58].map(|n| st.create_with_uuid(CLASS, id(n)).unwrap());
    for (n, package, name, other) in [(60, r, "link", gone), (70, p, "link", port), (80, p, "tie", lost)] {
        let link = element(&mut st, ASSOCIATION, n, name, Some((package, package::PACKAGED_ELEMENT)));
        for (k, end, ty) in [(n + 1, "money", money), (n + 2, "other", other)] {
            let end = element(&mut st, PROPERTY, k, end, Some((link, association::OWNED_END)));
            st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
        }
    }
    merge(&mut st, 30, r, p);
    let destroy = [(gone, 57), (lost, 58)].map(|(obj, n)| Op::Destroy { obj, class: CLASS, uuid: id(n) });
    st.apply_delta(&Delta(destroy.to_vec())).unwrap();
    let mut checked = Budget::new();
    let mut evaluation = Evaluation::new(Checking::StoredModel, at(1).inspected, &mut checked);
    check(&st, r, &mut evaluation).unwrap();
    let all = evaluation.finish().unwrap().findings;
    let expected: Box<[Finding]> = all.into_iter().filter(|f| f.rule == "merge.integrity.dangling-type").collect();
    let mut subjects: Vec<_> = expected.iter().flat_map(|f| f.subjects.to_vec()).collect();
    subjects.sort();
    assert_eq!(subjects, [id(62), id(82)]);
    assert_eq!(resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new()), Err(ResolveError::DanglingType(expected)));
}

#[test]
fn an_imported_class_nesting_an_association_with_a_dangling_end_type_resolves() {
    let mut st = store();
    let [lib, y] = [(3, "Lib"), (6, "Y")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let money = class_in(&mut st, 31, "Money", lib, &[]);
    let holder = class_in(&mut st, 90, "Holder", lib, &[]);
    let gone = st.create_with_uuid(CLASS, id(57)).unwrap();
    let nest = element(&mut st, ASSOCIATION, 91, "nest", Some((holder, class::NESTED_CLASSIFIER)));
    for (k, end, ty) in [(92, "money", money), (93, "other", gone)] {
        let end = element(&mut st, PROPERTY, k, end, Some((nest, association::OWNED_END)));
        st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
    }
    element_import(&mut st, 95, y, holder);
    st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class: CLASS, uuid: id(57) }])).unwrap();
    let result = of(&st, 6);
    assert_eq!(names(&result.elements), ["Holder"]);
    assert_eq!((result.header.status, result.relationships.len(), result.findings.len()), (Status::NoViolations, 0, 0));
    let found = Finding {
        rule: "merge.integrity.dangling-type",
        status: FindingStatus::Violation,
        subjects: Box::new([id(93)]),
        paths: Box::new([site("Lib::Holder::nest::other")]),
        inspected: at(3).inspected,
    };
    assert_eq!(resolve(&st, &at(3), &Limits::DESIGN, &mut Budget::new()), Err(ResolveError::DanglingType(Box::new([found]))));
}

#[test]
fn an_association_at_no_one_record_fails_nothing() {
    let mut st = p1_p2_p3();
    let (a, p2) = (obj(&st, 10), obj(&st, 2));
    let [r, lib, q] = [(5, "R"), (6, "Lib"), (7, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let base = element_import(&mut st, 40, r, a);
    st.set(base, element_import::ALIAS, Value::str("Base")).unwrap();
    import(&mut st, 41, r, p2);
    import(&mut st, 42, q, p2);
    let gone = st.create_with_uuid(CLASS, id(57)).unwrap();
    let tie = element(&mut st, ASSOCIATION, 60, "tie", Some((lib, package::PACKAGED_ELEMENT)));
    for (k, end, ty) in [(61, "a", a), (62, "gone", gone)] {
        let end = element(&mut st, PROPERTY, k, end, Some((tie, association::OWNED_END)));
        st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
    }
    st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class: CLASS, uuid: id(57) }])).unwrap();
    let result = of(&st, 5);
    assert_eq!((result.header.status, result.relationships.len()), (Status::NoViolations, 0));
    let found = Finding {
        rule: "merge.integrity.dangling-type",
        status: FindingStatus::Violation,
        subjects: Box::new([id(62)]),
        paths: Box::new([site("Lib::tie::gone")]),
        inspected: at(7).inspected,
    };
    assert_eq!(resolve(&st, &at(7), &Limits::DESIGN, &mut Budget::new()), Err(ResolveError::DanglingType(Box::new([found]))));
}

#[test]
fn an_association_left_out_for_an_untyped_end_fails_nothing() {
    let mut st = store();
    let [lib, y] = [(3, "Lib"), (6, "Y")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let money = class_in(&mut st, 31, "Money", lib, &[]);
    let gone = st.create_with_uuid(CLASS, id(57)).unwrap();
    let tri = element(&mut st, ASSOCIATION, 60, "tri", Some((lib, package::PACKAGED_ELEMENT)));
    for (k, end, ty) in [(61, "money", Some(money)), (62, "loose", None), (63, "gone", Some(gone))] {
        let end = element(&mut st, PROPERTY, k, end, Some((tri, association::OWNED_END)));
        if let Some(ty) = ty {
            st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
        }
    }
    element_import(&mut st, 95, y, money);
    st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class: CLASS, uuid: id(57) }])).unwrap();
    let result = of(&st, 6);
    assert_eq!(names(&result.elements), ["Money"]);
    assert_eq!((result.header.status, result.relationships.len()), (Status::NoViolations, 0));
    let found = Finding {
        rule: "merge.integrity.dangling-type",
        status: FindingStatus::Violation,
        subjects: Box::new([id(63)]),
        paths: Box::new([site("Lib::tri::gone")]),
        inspected: at(3).inspected,
    };
    assert_eq!(resolve(&st, &at(3), &Limits::DESIGN, &mut Budget::new()), Err(ResolveError::DanglingType(Box::new([found]))));
}

#[test]
fn an_imported_association_class_with_a_dangling_end_type_fails() {
    let mut st = store();
    let [lib, y] = [(3, "Lib"), (6, "Y")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let money = class_in(&mut st, 31, "Money", lib, &[]);
    let gone = st.create_with_uuid(CLASS, id(57)).unwrap();
    let link = element(&mut st, ASSOCIATION_CLASS, 60, "Link", Some((lib, package::PACKAGED_ELEMENT)));
    for (k, end, ty) in [(61, "money", money), (62, "gone", gone)] {
        let end = element(&mut st, PROPERTY, k, end, Some((link, association::OWNED_END)));
        st.set(end, typed_element::TYPE, Value::Ref(ty)).unwrap();
    }
    element_import(&mut st, 95, y, link);
    st.apply_delta(&Delta(vec![Op::Destroy { obj: gone, class: CLASS, uuid: id(57) }])).unwrap();
    for n in [3, 6] {
        let found = Finding {
            rule: "merge.integrity.dangling-type",
            status: FindingStatus::Violation,
            subjects: Box::new([id(62)]),
            paths: Box::new([site("Lib::Link::gone")]),
            inspected: at(n).inspected,
        };
        assert_eq!(resolve(&st, &at(n), &Limits::DESIGN, &mut Budget::new()), Err(ResolveError::DanglingType(Box::new([found]))), "package {n}");
    }
}

#[test]
fn an_alias_of_another_merges_result_beside_its_own_copy_is_unresolved() {
    let mut st = store();
    let [r, s] = [(1, "R"), (5, "S")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let p = element(&mut st, PACKAGE, 2, "P", None);
    let b = class_in(&mut st, 10, "B", r, &[]);
    let owner = class_in(&mut st, 11, "Owner", r, &[]);
    class_in(&mut st, 18, "Owner", s, &[]);
    let next = element(&mut st, PROPERTY, 12, "next", Some((b, class::OWNED_ATTRIBUTE)));
    st.set(next, typed_element::TYPE, Value::Ref(owner)).unwrap();
    merge(&mut st, 30, r, p);
    merge(&mut st, 53, s, r);
    let other = element_import(&mut st, 51, s, b);
    st.set(other, element_import::ALIAS, Value::str("Other")).unwrap();
    let in_r = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(11)]));
    assert_eq!(type_of(&of(&st, 1), &[12]), Some(ResultType::Resolved(Target::Result(in_r))), "R's own result");
    let result = of(&st, 5);
    let bs: Vec<_> = result.elements.iter().filter(|e| e.key.sources() == [id(10)]).map(|e| e.names.join("/")).collect();
    assert_eq!(bs, ["B/Other"]);
    assert_eq!(type_of(&result, &[12]), Some(unresolved(&[(12, 11)])));
    let conflict = result.findings.iter().find(|f| f.rule == "merge.integrity.conflicting-results").expect("a conflict finding");
    assert_eq!((&*conflict.subjects, conflict.status), (&[id(12), id(1), id(5)][..], FindingStatus::Unresolved));
    assert_eq!(&*conflict.paths, &[site("R::B::next"), site("R"), site("S")][..]);
    assert_eq!(result.header.status, Status::NotFullyVerified);
}

#[test]
fn two_merges_copies_an_alias_admits_join_with_their_conflicting_type_unresolved() {
    for alias_first in [true, false] {
        let mut st = typed(&[]);
        let (r, r_amount) = (obj(&st, 1), obj(&st, 15));
        let owner = class_in(&mut st, 41, "Owner", r, &[]);
        let value = element(&mut st, PROPERTY, 42, "value", Some((owner, class::OWNED_ATTRIBUTE)));
        st.set(value, typed_element::TYPE, Value::Ref(r_amount)).unwrap();
        let [q, s] = [(4, "Q"), (5, "S")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
        class_in(&mut st, 18, "Amount", s, &[]);
        merge(&mut st, 53, s, r);
        let (first, second) = if alias_first { (51, 52) } else { (52, 51) };
        for n in [first, second] {
            if n == 51 {
                let other = element_import(&mut st, 51, q, owner);
                st.set(other, element_import::ALIAS, Value::str("Other")).unwrap();
            } else {
                import(&mut st, 52, q, s);
            }
        }
        let in_r = Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(15), id(25)]));
        assert_eq!(type_of(&of(&st, 1), &[42]), Some(ResultType::Resolved(Target::Result(in_r))), "R's own result");
        let Some(ResultType::Resolved(Target::Result(in_s))) = type_of(&of(&st, 5), &[42]) else { panic!("value has S's Amount result") };
        assert!(in_s.sources().contains(&id(18)), "S's Amount result: {in_s:?}");
        let q = of(&st, 4);
        let owners: Vec<_> = q.elements.iter().filter(|e| e.key.sources() == [id(41)]).map(|e| e.names.join("/")).collect();
        assert_eq!(owners, ["Other/Owner"]);
        assert_eq!(type_of(&q, &[42]), Some(unresolved(&[(42, 15)])), "alias first: {alias_first}");
        let conflicts: Vec<_> = q.findings.iter().filter(|f| f.rule == "merge.integrity.conflicting-results").map(|f| f.subjects.to_vec()).collect();
        assert_eq!(conflicts, [vec![id(42), id(1), id(5)]]);
    }
}
