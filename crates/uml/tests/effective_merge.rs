//! Merged results in an effective result (AR-651, design "Expected-result acceptance examples"):
//! P2 merges P1, P2's A holding a and b with their provenance, P1's A keeping a, an importer of P1
//! seeing the original and an importer of P2 P2's result, what the merge alone brings included,
//! admitted by the import rules (a collision excluded, a private copy not passed on, a result public
//! when one of its sources is); an element import of P2's A seeing that result too, paging the
//! import and then the merge, under its alias, passed on only when public, colliding as an authored
//! A does, and one record with a package import's, while P2's rule, which its merges do not make,
//! is imported as itself, and so is an A only another package's merges make (AR-873); what a
//! package both merges and imports its own; R with S and T in every insertion order; the merge
//! diamond's shared element one record with a contribution by each route, its sources paging those
//! routes, and one contribution for an importer of the diamond; a merged interface's operation
//! merged and a merged dependency left out; a receiving ElementImport kept, its target not merged;
//! the paths those of the store resolved after a live rename; an element and a merged copy of it,
//! and two packages' results of one first source, colliding; an unsettled merged result named by
//! its package; an unmerged result of a merging package carried by its import; a merge of nothing
//! bringing nothing; a merged nested package one record; an element import of a merging package
//! importing the package; results sharing a source never mixing their routes; a cancel during the
//! merge part stopping the request.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::atomic::AtomicBool;

use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{EffectiveResult, Inspected, Origins, Record, ResolveError, ResultContext, RouteKind, pages, resolve};
use archforge_uml::limits::{Budget, Limits, Stopped};
use archforge_uml::{
    CLASS, CONSTRAINT, DEPENDENCY, ELEMENT_IMPORT, INTERFACE, OPERATION, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PROPERTY, VisibilityKind, class,
    dependency, element_import, interface, named_element, namespace, package, package_import, package_merge, packageable_element,
};

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// An empty store of the core, the diagrams and UML.
fn store() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

/// An element `[n; 16]` of `kind` named `name`, public, held by `owner` under `prop` when given.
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

/// A class `[n; 16]` named `name` in `package`, with the attributes `attributes`.
fn class_in(st: &mut Store, n: u8, name: &str, package: Obj, attributes: &[(u8, &str)]) -> Obj {
    let c = element(st, CLASS, n, name, Some((package, package::PACKAGED_ELEMENT)));
    for &(a, attribute) in attributes {
        element(st, PROPERTY, a, attribute, Some((c, class::OWNED_ATTRIBUTE)));
    }
    c
}

/// A merge `[n; 16]` of `merged` received by `receiving`.
fn merge(st: &mut Store, n: u8, receiving: Obj, merged: Obj) {
    let m = st.create_with_uuid(PACKAGE_MERGE, id(n)).unwrap();
    st.set(m, package_merge::MERGED_PACKAGE, Value::Ref(merged)).unwrap();
    st.push(receiving, package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
}

/// A public package import `[n; 16]` of `imported` held by `ns`.
fn import(st: &mut Store, n: u8, ns: Obj, imported: Obj) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, id(n)).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

/// A public element import `[n; 16]` of `element` held by `ns`.
fn element_import(st: &mut Store, n: u8, ns: Obj, element: Obj) -> Obj {
    let i = st.create_with_uuid(ELEMENT_IMPORT, id(n)).unwrap();
    st.set(i, element_import::IMPORTED_ELEMENT, Value::Ref(element)).unwrap();
    st.set(i, element_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.push(ns, namespace::ELEMENT_IMPORT, Value::Ref(i)).unwrap();
    i
}

/// The context of the package `[n; 16]` in project 1 at revision 1 of history 1.
fn at(n: u8) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(n) }
}

/// The result of the package `[n; 16]` of `st` with an unlimited budget.
fn of(st: &Store, n: u8) -> EffectiveResult {
    resolve(st, &at(n), &Limits::DESIGN, &mut Budget::new()).unwrap()
}

/// The routes the sources of the record `record` of `result` page.
fn routes(result: &EffectiveResult, record: &Record) -> Vec<Vec<Uuid>> {
    let paged = pages::sources(result, 7, &record.key, None, 100, &mut Budget::new()).unwrap();
    assert!(paged.complete);
    paged.entries.iter().map(|r| r.route.clone()).collect()
}

/// The names of `records`, each record's joined by `/`.
fn names(records: &[Record]) -> Vec<String> {
    records.iter().map(|r| r.names.join("/")).collect()
}

/// Each record's names, path, origins and sources.
fn records(records: &[Record]) -> Vec<(String, &str, Origins, Vec<Uuid>)> {
    records.iter().map(|r| (r.names.join("/"), &*r.path, r.origins, r.key.sources().to_vec())).collect()
}

/// Each contribution to the record `record` of `result`: its source, package, route and path.
fn sources<'a>(result: &'a EffectiveResult, record: &Record) -> Vec<(Uuid, Uuid, Option<Uuid>, &'a str)> {
    let of = result.provenance.contributions.iter().filter(|c| c.result == record.key);
    of.map(|c| (c.source.source, c.source.package, c.source.route, &*c.source.path)).collect()
}

/// The origins `local`, `imported` and `merged`.
fn origins(local: bool, imported: bool, merged: bool) -> Origins {
    Origins { local, imported, merged }
}

/// P1::A has a, P2::A has b and P2 merges P1 (30); P1 also holds C, which P2 lacks, and a private
/// D. P3 imports P1 (31) and P4 imports P2 (32).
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

/// P2's A is one record of both A's, local and merged, with a and b, each with its provenance, and
/// C, which the merge alone brings, merged; P1's A keeps a alone; an importer of P1 sees the
/// original, and an importer of P2 sees P2's result, C included, at P2's path, its merged sources
/// entering by the import and then the merge. The private D is merged into P2 but not passed on.
#[test]
fn p2_merges_p1_and_each_importer_sees_its_own_a() {
    let st = p1_p2_p3();
    let p2 = of(&st, 2);
    let (local_merged, merged) = (origins(true, false, true), origins(false, false, true));
    assert_eq!(
        records(&p2.elements),
        [("A".into(), "P2", local_merged, vec![id(10), id(20)]), ("C".into(), "P2", merged, vec![id(12)]), ("D".into(), "P2", merged, vec![id(14)])]
    );
    assert_eq!(
        records(&p2.members),
        [
            ("b".into(), "P2::A", origins(true, false, false), vec![id(21)]),
            ("c".into(), "P2::C", merged, vec![id(13)]),
            ("a".into(), "P2::A", merged, vec![id(11)])
        ]
    );
    assert_eq!(sources(&p2, &p2.elements[0]), [(id(10), id(1), Some(id(30)), "P1::A"), (id(20), id(2), None, "P2::A")]);
    assert_eq!(sources(&p2, &p2.members[2]), [(id(11), id(1), Some(id(30)), "P1::A::a")]);
    let p1 = of(&st, 1);
    assert_eq!(names(&p1.elements), ["A", "C", "D"]);
    assert_eq!(records(&p1.members)[0], ("a".into(), "P1::A", origins(true, false, false), vec![id(11)]));
    let p3 = of(&st, 3);
    let imported = origins(false, true, false);
    assert_eq!(records(&p3.elements), [("A".into(), "P1", imported, vec![id(10)]), ("C".into(), "P1", imported, vec![id(12)])]);
    assert_eq!(records(&p3.members)[0], ("a".into(), "P1::A", imported, vec![id(11)]));
    let p4 = of(&st, 4);
    let both = origins(false, true, true);
    assert_eq!(records(&p4.elements), [("C".into(), "P2", both, vec![id(12)]), ("A".into(), "P2", both, vec![id(10), id(20)])]);
    let mut members = names(&p4.members);
    members.sort();
    assert_eq!(members, ["a", "b", "c"]);
    assert_eq!(sources(&p4, &p4.elements[1]), [(id(10), id(1), Some(id(32)), "P1::A"), (id(20), id(2), Some(id(32)), "P2::A")]);
    assert_eq!(sources(&p4, &p4.elements[0]), [(id(12), id(1), Some(id(32)), "P1::C")]);
    let a = p4.members.iter().find(|m| m.key.sources() == [id(11)]).unwrap();
    assert_eq!(routes(&p4, a), [vec![id(32), id(30)]]);
    assert_eq!(routes(&p4, &p4.elements[0]), [vec![id(32), id(30)]], "C by the import, then the merge");
}

/// The import rules admit what a merge brings as they admit what a package owns: P5 imports P2,
/// whose merge brings C, and Q, which owns another C; the two cannot be told apart, so both are
/// excluded, a finding for each naming both, and no records.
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

/// R element-imports P2's A (40): it sees P2's result, as an importer of P2 does, one record of both
/// A's with a and b, imported and merged, at P2's path, each source by the import and P1's then by
/// the merge, and nothing else the merge brings (AR-873).
#[test]
fn an_element_import_of_p2s_a_sees_p2s_result() {
    let mut st = p1_p2_p3();
    let (r, a) = (element(&mut st, PACKAGE, 5, "R", None), obj(&st, 20));
    element_import(&mut st, 40, r, a);
    let result = of(&st, 5);
    assert_eq!(records(&result.elements), [("A".into(), "P2", origins(false, true, true), vec![id(10), id(20)])]);
    let a = &result.elements[0];
    assert_eq!(sources(&result, a), [(id(10), id(1), Some(id(40)), "P1::A"), (id(20), id(2), Some(id(40)), "P2::A")]);
    assert_eq!(routes(&result, a), [vec![id(40), id(30)], vec![id(40)]]);
    let members: Vec<_> = result.members.iter().map(|m| (m.names.join("/"), m.origins, routes(&result, m))).collect();
    assert_eq!(
        members,
        [("b".into(), origins(false, true, false), vec![vec![id(40)]]), ("a".into(), origins(false, true, true), vec![vec![id(40), id(30)]])]
    );
}

/// R element-imports P2's A as Base (40), publicly, and X imports R (41): Base is P2's result under
/// its alias for both, X's routes by its import and then R's element import. Y element-imports
/// P2's A privately (42) and Z imports Y (43): Y sees it, Z nothing of it.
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
        assert_eq!(records(&result.elements), [("Base".into(), "P2", origins(false, true, true), vec![id(10), id(20)])]);
        assert_eq!(routes(&result, &result.elements[0]), [[by.as_slice(), &[id(30)]].concat(), by]);
    }
    assert_eq!(names(&of(&st, 7).elements), ["A"]);
    assert_eq!(names(&of(&st, 8).elements), Vec::<String>::new());
}

/// R element-imports P2's A (40) and imports Q (41), which holds another A: the two cannot be told
/// apart, so R excludes both, as it would two authored A's, a finding for each naming both.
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

/// R imports H (41), which element-imports P2's A (40), and P4 (42), which imports P2 (32): A
/// reaches R by an element import and by a package import, and is one record of P2's result, each
/// source by each of R's imports, paging each true route, then the merge for P1's A.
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
    assert_eq!(found, [("A".into(), "P2", origins(false, true, true), vec![id(10), id(20)])]);
    let a = result.elements.iter().find(|e| e.names.as_ref() == ["A".into()]).unwrap();
    let through = |by: [u8; 2]| by.map(id).to_vec();
    let merged = |by: [u8; 2]| [through(by), vec![id(30)]].concat();
    assert_eq!(routes(&result, a), [merged([41, 40]), merged([42, 32]), through([41, 40]), through([42, 32])]);
}

/// R element-imports P2's constraint Rule (40), which P2 owns as a rule, not a packaged element,
/// so P2's merges make no result of it: R imports Rule itself, at P2's path, by the import alone.
#[test]
fn an_element_import_of_what_a_merging_package_does_not_merge_imports_it_itself() {
    let mut st = p1_p2_p3();
    let (r, p2) = (element(&mut st, PACKAGE, 5, "R", None), obj(&st, 2));
    let rule = element(&mut st, CONSTRAINT, 25, "Rule", Some((p2, namespace::OWNED_RULE)));
    element_import(&mut st, 40, r, rule);
    let result = of(&st, 5);
    assert_eq!(records(&result.elements), [("Rule".into(), "P2", origins(false, true, false), vec![id(25)])]);
    assert_eq!(sources(&result, &result.elements[0]), [(id(25), id(25), Some(id(40)), "P2::Rule")]);
    assert_eq!(routes(&result, &result.elements[0]), [vec![id(40)]]);
}

/// R element-imports P2's A as Base (40), and P2 merges nothing; R also imports P3 (41), which
/// merges P2 (30) into its own A. Base is P2's A itself, its edge ending at A, never at P3, and
/// P3's A is another record, by the import and then the merge for P2's A.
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
    assert_eq!(records(&result.elements), [("Base".into(), "P2", imported, vec![id(20)]), ("A".into(), "P3", both, vec![id(20), id(30)])]);
    assert_eq!(result.provenance.routes.iter().find(|edge| edge.relationship == id(40)).map(|edge| edge.to), Some(id(20)));
    assert_eq!(routes(&result, &result.elements[0]), [vec![id(40)]]);
    assert_eq!(routes(&result, &result.elements[1]), [vec![id(41), id(35)], vec![id(41)]]);
}

/// The object `[n; 16]`.
fn obj(st: &Store, n: u8) -> Obj {
    st.by_uuid(id(n)).unwrap()
}

/// R::A has r, S::A s and T::A t, and R merges S (50) and T (51): the result has one A with r, s
/// and t, the same whatever order the elements and merges are created and stored in.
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
    assert_eq!(records(&first.elements), [("A".into(), "R", origins(true, false, true), vec![id(10), id(20), id(30)])]);
    let mut members = names(&first.members);
    members.sort();
    assert_eq!(members, ["r", "s", "t"]);
    for order in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        for reversed in [false, true] {
            assert_eq!(build(&order, reversed), first, "{order:?}, merges reversed: {reversed}");
        }
    }
}

/// The diamond: R merges S (50) and T (51), which both merge U (52, 53); S::A has s, T::A t and
/// U::A u. R's A is one record with s, t and u, u once with a contribution by each route, and u's
/// sources page the diamond's two routes, reading just the merge edges that carry it.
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
    assert_eq!(records(&result.elements), [("A".into(), "R", origins(false, false, true), vec![id(20), id(30), id(40)])]);
    let mut members = names(&result.members);
    members.sort();
    assert_eq!(members, ["s", "t", "u"]);
    let shared = result.members.iter().find(|m| m.key.sources() == [id(41)]).unwrap();
    assert_eq!(sources(&result, shared), [(id(41), id(4), Some(id(50)), "U::A::u"), (id(41), id(4), Some(id(51)), "U::A::u")]);
    assert_eq!(routes(&result, shared), [vec![id(50), id(52)], vec![id(51), id(53)]]);
    assert!(result.provenance.routes.iter().all(|edge| edge.kind == RouteKind::Merge));
    // Resolving charges the list of R's four merge edges once, with the rest of the work, and the
    // three references to A's sources, their attributes', read for its relationships.
    let mut built = Budget::new();
    resolve(&st, &at(1), &Limits::DESIGN, &mut built).unwrap();
    assert_eq!(built.spent(), 64);
    // A carried by R's merges' one shared list of the four merge edges: four read, then two counted
    // (52, 53) and two walked.
    let mut budget = Budget::new();
    pages::sources(&result, 7, &shared.key, None, 100, &mut budget).unwrap();
    assert_eq!(budget.spent(), 8);
}

/// R imports Q::X by an element import (60) and merges P (61), which holds Y: X stays an imported
/// record, not merged, by its import's route, and Y a merged one.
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
        [("X".into(), "Q", origins(false, true, false), vec![id(30)]), ("Y".into(), "R", origins(false, false, true), vec![id(20)])]
    );
    assert_eq!(sources(&result, &result.elements[0]), [(id(30), id(30), Some(id(60)), "Q::X")]);
    assert_eq!(routes(&result, &result.elements[0]), [vec![id(60)]]);
}

/// The paths are those of the store resolved: P1 renamed in the live model leaves the result of a
/// snapshot taken before with P1's paths, while the live model's has the new name.
#[test]
fn the_paths_are_those_of_the_store_resolved_after_a_live_rename() {
    let snapshot = p1_p2_p3();
    let mut live = p1_p2_p3();
    live.set(obj(&live, 1), named_element::NAME, Value::str("Base")).unwrap();
    let before = of(&snapshot, 2);
    assert!(before.provenance.contributions.iter().filter(|c| c.source.route.is_some()).all(|c| c.source.path.starts_with("P1::")));
    let after = of(&live, 2);
    assert!(after.provenance.contributions.iter().filter(|c| c.source.route.is_some()).all(|c| c.source.path.starts_with("Base::")));
    assert_eq!(of(&snapshot, 2), before);
}

/// R imports P2 (40) and H (41); P2 merges P1 (42) and H (43), which holds Z; H imports P1 (44);
/// P1 holds A. A reaches R as P1's A by H and as P2's own copy of it by P2, and Z as H's and as
/// P2's copy: two elements of one name each, so R excludes all four, each finding naming the
/// source and, for P2's copy, P2.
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

/// R imports P2 (40) and P3 (41); P2 merges P1 (30), P3 merges P1 (31) and P5 (32), and neither
/// owns an A: each makes an A of its own from P1's, two elements of one name, so R excludes both,
/// each finding naming P1's A and both packages, and has no record of either.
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
    // R, P1's A, P2 that makes this A, P3 that makes the other, and the import it enters by.
    assert_eq!(*result.findings[0].subjects, [id(1), id(10), id(3), id(4), id(40)]);
}

/// R owns nothing and merges P (30), whose 25 classes named A it matches in the merge part, a unit
/// for each pair compared: the merge part reads past a cancel check, and a cancelled request stops
/// there as cancelled.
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

/// R merges P (30) and imports it (31): what the merge brings is R's own, so P's A is R's merged
/// record by the merge alone, and the import, which never adds what a package owns, adds nothing.
#[test]
fn what_a_package_merges_and_imports_is_its_own() {
    let mut st = store();
    let [r, p] = [(1, "R"), (2, "P")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    class_in(&mut st, 10, "A", p, &[]);
    merge(&mut st, 30, r, p);
    import(&mut st, 31, r, p);
    let result = of(&st, 1);
    let [a] = result.elements.as_slice() else { panic!("one A: {:?}", result.elements) };
    assert_eq!((a.path.as_ref(), a.origins), ("R", origins(false, false, true)));
    assert_eq!(sources(&result, a), [(id(10), id(2), Some(id(30)), "P::A")]);
    assert_eq!(routes(&result, a), [vec![id(30)]]);
}

/// X imports the diamond's R (54): u reaches X by one import, so it has one contribution, by that
/// import, however many merges it came by into R, and pages both routes on from it.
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
    assert_eq!(sources(&result, shared), [(id(41), id(4), Some(id(54)), "U::A::u")]);
    assert_eq!(routes(&result, shared), [vec![id(54), id(50), id(52)], vec![id(54), id(51), id(53)]]);
}

/// R merges P (30), whose Billing has an operation pay and which holds a dependency between its
/// two classes: pay is merged into R, under Billing, while the dependency is left to the
/// relationship step, as R's own would be.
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
    assert_eq!(records(&result.members), [("pay".into(), "R::Billing", origins(false, false, true), vec![id(11)])]);
}

/// P2 merges P1 (30) and P5 (35), and P4 imports it (32): a merged result is public when one of its
/// sources is (T5), so P2's private A, matched by P1's public A, and E, public in P1 and private in
/// P5, are both P2's public members for P4.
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

/// A stored merge of nothing (30) brings nothing: R's result is the one it has without it, its own
/// A and a local, with no route.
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
    assert_eq!(records(&merged.elements), [("A".into(), "R", origins(true, false, false), vec![id(10)])]);
    assert!(merged.provenance.routes.is_empty());
}

/// R merges P (30), which holds the package Nested with C: Nested is one merged record, with its
/// contribution, and its contents stay its own, as an own nested package's do (398-D1).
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
        [("Own".into(), "R", origins(true, false, false), vec![id(13)]), ("Nested".into(), "R", origins(false, false, true), vec![id(11)])]
    );
    assert_eq!(sources(&result, &result.elements[1]), [(id(11), id(2), Some(id(30)), "P::Nested")]);
    assert!(result.members.is_empty());
}

/// R element-imports P (40), a package Root holds that merges Q (41): P is imported as itself, at
/// its owner Root's path, never as a result of its own merges.
#[test]
fn an_element_import_of_a_merging_package_imports_the_package() {
    let mut st = store();
    let [root, r, q] = [(1, "Root"), (2, "R"), (3, "Q")].map(|(n, name)| element(&mut st, PACKAGE, n, name, None));
    let p = element(&mut st, PACKAGE, 4, "P", Some((root, package::PACKAGED_ELEMENT)));
    class_in(&mut st, 10, "B", q, &[]);
    merge(&mut st, 41, p, q);
    element_import(&mut st, 40, r, p);
    let result = of(&st, 2);
    assert_eq!(records(&result.elements), [("P".into(), "Root", origins(false, true, false), vec![id(4)])]);
    assert_eq!(sources(&result, &result.elements[0]), [(id(4), id(4), Some(id(40)), "Root::P")]);
}

/// R imports H (40), which imports P2 (41) and P3 (42); both merge P1 (30, 31), whose A each
/// matches with an A of its own: two results sharing P1's A, both named A, so H cannot tell them
/// apart and passes neither on, and R has no record of either.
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

/// R element-imports P1's A as Base (40) and imports P2 (41), which merges P1 (30): Base and P2's A
/// are two records sharing P1's A, told apart by their names, and each pages only its own routes,
/// Base its element import, P2's A the import and then the merge.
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

/// R imports P2 (40), which merges P1 (30) and owns B, which no merge matches: B is P2's own
/// result, carried by the import alone, so its page reads that one edge, never every edge of the
/// result.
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

/// A imports Shared (20), which holds an Order, and B (21); B imports A (22) and D (23), which
/// merges E (30) and makes an Order of its own from E's: the cycle has no stable answer, so D's
/// Order is unresolved in A, its finding naming E's Order and D, which makes it.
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
