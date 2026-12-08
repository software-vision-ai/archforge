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
//!
//! Types and status (AR-653, design "Optional types and merge result precision"): the type-case
//! table case by case, each with its status, again beside a known violation, which dominates; a
//! dangling type failing the result, merged or not, never absent or Not fully verified, while a
//! package holding a merging package as one record holds none of its results; a record no merge
//! makes typed as authored, or where T4 points it among the merges' results; an importer typed and
//! checked as the merging package's results are; a record the merges make and an import share
//! having the merges' type and key, whichever came first, a member they copy too, and an alias of a
//! receiving package's own element its merges' type (AR-873); the findings of merges whose only
//! result is an association, and their dangling type failing the result, the receiving package
//! owning a merged association or not; a unit spent for each association end read; a type two
//! packages' merges make pointing to its record's own key; two packages' copies of one element
//! never joined in an importer; an imported class nesting an association with a dangling end type
//! resolving, since the relationships read are never what a record nests, and one whose live end
//! is at no one record, or with an end of no type, left out, failing nothing; an imported
//! association class with a dangling end type, held as an element whatever its ends, failing.
//!
//! Merge contexts (AR-874): one element's results of two packages' merges that an alias admits in
//! one result, one record under both names whose conflicting type is unresolved with a finding, in
//! either order, the generator's shrunk model among them.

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

/// The site of an element at `path`, its names joined by `::` as agents read them.
fn site(path: &str) -> Site {
    Site::Element(path.split("::").collect())
}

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
fn records(records: &[Record]) -> Vec<(String, String, Origins, Vec<Uuid>)> {
    records.iter().map(|r| (r.names.join("/"), r.path.to_string(), r.origins, r.key.sources().to_vec())).collect()
}

/// Each contribution to the record `record` of `result`: its source, package, route and path.
fn sources(result: &EffectiveResult, record: &Record) -> Vec<(Uuid, Uuid, Option<Uuid>, String)> {
    let of = result.provenance.contributions.iter().filter(|c| c.result == record.key);
    of.map(|c| (c.source.source, c.source.package, c.source.route, c.source.path.to_string())).collect()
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
        assert_eq!(records(&result.elements), [("Base".into(), "P2".into(), origins(false, true, true), vec![id(10), id(20)])]);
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
    assert_eq!(found, [("A".into(), "P2".into(), origins(false, true, true), vec![id(10), id(20)])]);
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
    assert_eq!(records(&result.elements), [("Rule".into(), "P2".into(), origins(false, true, false), vec![id(25)])]);
    assert_eq!(sources(&result, &result.elements[0]), [(id(25), id(25), Some(id(40)), "P2::Rule".into())]);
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
    assert_eq!(
        records(&result.elements),
        [("Base".into(), "P2".into(), imported, vec![id(20)]), ("A".into(), "P3".into(), both, vec![id(20), id(30)])]
    );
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
    assert_eq!(records(&result.elements), [("A".into(), "R".into(), origins(false, false, true), vec![id(20), id(30), id(40)])]);
    let mut members = names(&result.members);
    members.sort();
    assert_eq!(members, ["s", "t", "u"]);
    let shared = result.members.iter().find(|m| m.key.sources() == [id(41)]).unwrap();
    assert_eq!(sources(&result, shared), [(id(41), id(4), Some(id(50)), "U::A::u".into()), (id(41), id(4), Some(id(51)), "U::A::u".into())]);
    assert_eq!(routes(&result, shared), [vec![id(50), id(52)], vec![id(51), id(53)]]);
    assert!(result.provenance.routes.iter().all(|edge| edge.kind == RouteKind::Merge));
    // Resolving charges the list of R's four merge edges once, with the rest of the work, and the
    // three references to A's sources, their attributes', read for its relationships, and checks
    // R's merges, every rule over the contribution graph: what the rules spend beyond the graph
    // comes on top of the 64 units resolving spent before they were checked (398-E1, 398-F), and
    // the nine elements it reads by their UUIDs, a unit each: R, A's first source to enter it, the
    // first source of each of the merges' four results the walk reaches last, and A's three
    // sources for its relationships. The keys, made once each, spend nothing more.
    let mut built = Budget::new();
    resolve(&st, &at(1), &Limits::DESIGN, &mut built).unwrap();
    let (mut graph, mut rules) = (Budget::new(), Budget::new());
    received(&st, r, &at(1).inspected, &mut graph).unwrap();
    check(&st, r, &mut Evaluation::new(Checking::StoredModel, at(1).inspected, &mut rules)).unwrap();
    assert_eq!(built.spent(), 64 + 9 - graph.spent() + rules.spent());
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
        [("X".into(), "Q".into(), origins(false, true, false), vec![id(30)]), ("Y".into(), "R".into(), origins(false, false, true), vec![id(20)])]
    );
    assert_eq!(sources(&result, &result.elements[0]), [(id(30), id(30), Some(id(60)), "Q::X".into())]);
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
    assert!(before.provenance.contributions.iter().filter(|c| c.source.route.is_some()).all(|c| &*c.source.path.parts()[0] == "P1"));
    let after = of(&live, 2);
    assert!(after.provenance.contributions.iter().filter(|c| c.source.route.is_some()).all(|c| &*c.source.path.parts()[0] == "Base"));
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
    assert_eq!((a.path.to_string(), a.origins), ("R".into(), origins(false, false, true)));
    assert_eq!(sources(&result, a), [(id(10), id(2), Some(id(30)), "P::A".into())]);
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
    assert_eq!(sources(&result, shared), [(id(41), id(4), Some(id(54)), "U::A::u".into())]);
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
    assert_eq!(records(&result.members), [("pay".into(), "R::Billing".into(), origins(false, false, true), vec![id(11)])]);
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
    assert_eq!(records(&merged.elements), [("A".into(), "R".into(), origins(true, false, false), vec![id(10)])]);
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
        [
            ("Own".into(), "R".into(), origins(true, false, false), vec![id(13)]),
            ("Nested".into(), "R".into(), origins(false, false, true), vec![id(11)])
        ]
    );
    assert_eq!(sources(&result, &result.elements[1]), [(id(11), id(2), Some(id(30)), "P::Nested".into())]);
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
    assert_eq!(records(&result.elements), [("P".into(), "Root".into(), origins(false, true, false), vec![id(4)])]);
    assert_eq!(sources(&result, &result.elements[0]), [(id(4), id(4), Some(id(40)), "Root::P".into())]);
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

/// R (1) merges P (2) by 30; each holds a class A, R's 10 and P's 20, and a class Amount, R's 15 and
/// P's 25. Lib (3), outside the merge, holds the classes Money (31), Gold (32) and Silver (33), both
/// specializing Base (34), and the interfaces Port (35) and Plug (36); Ghost (37) is gone, its
/// references left. Each of `typed` is `(n, holder, name, type)`, type 0 for none: an instance value
/// of the package `holder` below 10, else an attribute of the class `holder`.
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

/// The type of the record of `result` made of the sources `sources`, an element or a member.
fn type_of(result: &EffectiveResult, sources: &[u8]) -> Option<ResultType> {
    let sources: Vec<Uuid> = sources.iter().map(|&n| id(n)).collect();
    let mut records = result.elements.iter().chain(&result.members);
    records.find(|r| r.key.sources() == sources).unwrap_or_else(|| panic!("a record of {sources:?}")).ty.clone()
}

/// Each finding of `result` by its rule and status.
fn found(result: &EffectiveResult) -> Vec<(&'static str, FindingStatus)> {
    result.findings.iter().map(|f| (f.rule, f.status)).collect()
}

/// An unresolved type of the sources `[n; 16]`, each with the type `[t; 16]`, none for 0.
fn unresolved(alternatives: &[(u8, u8)]) -> ResultType {
    ResultType::Unresolved(alternatives.iter().map(|&(n, t)| (id(n), (t != 0).then(|| id(t)))).collect())
}

/// A known violation of C6: R's and P's A each with an attribute clash, of the interfaces Port and
/// Plug, which do not conform.
const CLASH: [(u8, u8, &str, u8); 2] = [(12, 10, "clash", 35), (22, 20, "clash", 36)];

/// The design's type cases, each a record of R's result with its type, the result's status and
/// findings: an unmatched untyped attribute and untyped exact copies absent; a match with both
/// types absent absent, with one absent unresolved with each source's type, Not fully verified;
/// the same type itself, and types with one result that result, the record the result holds;
/// different classes with a common supertype unresolved with both, never Base, Not fully verified;
/// unrelated classes and other nonconforming types a known violation, unresolved too, since no rule
/// gives them a type. Beside a known violation each keeps its type, and the violation dominates.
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

/// A type reference to no element fails the result as the integrity error about the element that
/// holds it, never an absent type or Not fully verified: R's merged attribute gone, of Ghost, beside
/// a known violation too, and Money's own attribute lost in Lib, which merges nothing. X, which
/// element-imports R, holds R as one record and none of its results, so it resolves.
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

/// A record no merge makes has its authored type: Lib's Money's attribute rate of Gold, as itself,
/// and note untyped, absent, in a result with no violations. P's interface Gate, which R's merge
/// copies, keeps its attributes under it: total, of P's Amount, has R's Amount result, where T4
/// points it; price, of Lib's Money, outside the merges, has Money itself, where T4 points it too;
/// and hook, of Hook nested in Gate, which T4 points nowhere yet, is unresolved.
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

/// Q imports R (50), whose merge leaves A's attribute half unresolved, and Z (51), whose Amount
/// collides with R's Amount result: Q holds R's A with half's unresolved type and is Not fully
/// verified by R's merge's findings, the collision a diagnostic. A's fee keeps R's Amount result as
/// its type, a result Q holds no record of. The result's account holds half's alternatives and the
/// key of fee's type, which no record shares.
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

/// Each source of an unresolved type gives its own as an alternative, the receiving source first,
/// by the display path of the classifier that owns it, as the result read it from its snapshot:
/// Lib's Money in R's A and none in P's A, so an untyped source reads apart from a typed one. A record whose type is absent, as bare
/// both untyped, and one that is no typed element, the class A, have no alternatives; nor has one
/// typed alike, cost of Money twice. Q, which imports R, reads half's the same.
#[test]
fn an_unresolved_type_gives_each_sources_alternative_by_the_results_paths() {
    let mut st =
        typed(&[(11, 10, "half", 31), (21, 20, "half", 0), (13, 10, "bare", 0), (23, 20, "bare", 0), (14, 10, "cost", 31), (24, 20, "cost", 31)]);
    let record = |result: &EffectiveResult, sources: &[u8]| {
        let sources: Vec<Uuid> = sources.iter().map(|&n| id(n)).collect();
        result.elements.iter().chain(&result.members).find(|r| r.key.sources() == sources).unwrap().clone()
    };
    let r = of(&st, 1);
    // Each source's path and its type's, as agents read them.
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

/// Resolving spends what the merges' check spends, two units for each source an unresolved
/// violation's type reads, the source and its type, and two for each finding it takes, one as it
/// is taken and one for the status, then a unit for each element the unresolved types name and
/// each holder read up its display path, a source's own read to its owner: A's odd, of the
/// unrelated Money and Gold, two sources and two findings, spends eight more than odd of Money
/// twice beyond what their checks do, and fourteen for the paths of R::A, P::A (each from its odd),
/// Lib::Money and Lib::Gold.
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

/// R merges P (30) and imports S (31), which merges P too (32) and owns Extra; P holds a class with
/// no name, which the package rule C1 refuses: R holds results of both packages' merges, and the
/// finding both checks make about that class is R's once, beside each merge's own C5.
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

/// R merges P (30) and element-imports P's Solo (40) as Alias: the merge's copy of Solo and the
/// imported Solo share Solo's key, so they are one record, as are their attributes value, of P's
/// Amount, and next, of Solo. The record is the merge's result, whatever order the two arrive in,
/// so value has the merge's type, R's Amount result, never the authored P::Amount, and next has
/// Solo's result, the record, by the very key the record holds, the merge's. The result's account
/// is the same without next's type: the key it points to is counted once.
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

/// R merges P (30) and owns Own, which nothing matches, so R's merges make a result of Own alone,
/// as they do of each of R's own elements, whose attribute value, of P's Amount, has R's Amount
/// result. Q imports R (50) and S (52), which element-imports Own as Mine (51): Q meets Own as R's
/// result and as the authored element, under one key, so one record, Mine and Own. It is R's
/// result, though no source of it comes by a merge, so value has R's Amount result, in either
/// order of the imports, never the authored P::Amount.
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

/// Q imports R (50) and element-imports R's Own as Mine (51), which R's merges make a result of
/// alone: the alias enters by R's merges (AR-873), so Mine is R's result and value has R's Amount
/// result, never the authored P::Amount.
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

/// An association the result reads with an end whose type is no element fails it as the integrity
/// error about that end, never read as an end with no type (398-F): Lib's own link, between Money
/// and Gone, and Y's tie, which touches Lib's Money. Lib's loose, whose other end has no type,
/// relates nothing to draw and fails nothing.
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

/// P's interface Gate, which R's merge (30) makes a result of, holds total, of P's Amount, which
/// the merge copies with no match of its own. Q imports R (50) and S (52), which element-imports
/// Gate as Door (51): Q meets Gate as R's result and as the authored element, one record, and
/// total under both, one record too. It is held in R's result, so total has R's Amount result, where
/// T4 points it, in either order of the imports, never the authored P::Amount.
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

/// R (1) merges P (2) by 30 and each owns only an association link between Lib's Money and an
/// interface, R's of Port and P's of Plug: the merges' one result is that association, a generic
/// member of R, so the findings of R's merges (T1 and C5 unresolved) are R's, and R is Not fully
/// verified.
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

/// Reading an association's ends spends a unit of the request's budget for each end, typed or
/// not, each time they are read: for a dangling type and for the ends the relationship joins. Lib's
/// own n-ary association of four untyped ends spends four more than one of two.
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

/// R (1) merges P (2) by 30 and each owns only an association link from Lib's Money, R's to Port
/// and P's to Gone, which is gone: the merges' one result is that association, read from R's link,
/// whose ends are typed, so the dangling type is on the merged source alone. R's merges found it,
/// and R holds their result, so R fails as their integrity error, never giving a result.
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

/// R (1) and S (5) each merge P (2), whose B (26) nothing matches, so each makes a result of B alone
/// under one key. R element-imports S's Owner (51), whose attribute b is typed by P's B: b has S's
/// result of B, which is R's B record, by the very key that record holds, so the result's account
/// is the same without b's type.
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

/// R (1) merges P (2) by 30 and owns nothing; P owns an association link from Lib's Money. The
/// merges' result of link is R's own, a generic member of R though no end touches a record of it,
/// so its ends are read: to Plug it is R's member, and to Gone, which is gone, it fails R as the
/// integrity error about P's end.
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

/// R (1) and S (5) each merge P (2), whose Owner (41) holds value, of P's B (26), which R matches
/// with its own B (16) and S with its own (17): R's and S's copies of Owner share one key, but value
/// has a different type in each. Q imports R (50) and S (52) and cannot tell R's Owner from S's, nor
/// R's B from S's, so it excludes all four, each a finding: no record of Owner or value is made of
/// both packages' merges.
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

/// R (1) merges P (2) by 30. R's link and P's link, from Lib's Money, are one result, R's end to a
/// gone class and P's to Port; P's tie, from Money to another gone class, is another. R holds both
/// results and fails with every dangling type its merges' check found, R's end and P's, never only
/// those of the first association read.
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

/// Lib (3) holds Money (31) and Holder (90), which nests the association nest (91) from Money to
/// Gone (57), which is gone. Y (6) element-imports Holder (95): the relationships Y reads are those
/// at Holder or held by it as a relationship, never what it nests, so Y holds Holder, reads no nest
/// and resolves. Lib, whose Money nest's end is typed by, reads nest and fails on its dangling type.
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

/// Lib (6) holds tie, from P1's A to Gone (57), which is gone. R (5) element-imports P1's A as Base
/// (40) and imports P2 (41), so A is a source of two records: tie's live end is at no one record,
/// R leaves tie out, as it does one whose ends are all live, and resolves. Q (7) imports P2 (42)
/// alone, so A is a source of P2's one A result: tie touches it, and Q fails on its dangling type.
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

/// Lib (3) holds Money (31) and tri, from Money to Gone (57), which is gone, with a third end of no
/// type. Y (6) element-imports Money (95): tri touches Money but, with an end of no type, relates
/// nothing to draw, so Y leaves it out, as it would were Gone live, and resolves. Lib owns tri, so it
/// keeps it as a generic member and fails on its dangling type.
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

/// Lib (3) holds Money (31) and the association class Link (60), from Money to Gone (57), which is
/// gone. Y (6) element-imports Link (95): Y holds Link as an element whatever its ends touch, and
/// none touches a record of Y, so Y fails on its dangling type as Lib, which owns Link, does.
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

/// The generator's model (AR-874, seed 2160, shrunk): R (1) merges P (2) by 30 and owns B (10),
/// whose attribute next (12) is of R's Owner (11). S (5) merges R by 53, owns an Owner (18) of its
/// own, and element-imports R's B as Other (51). S holds B as its own merges' copy, whose next is
/// of S's Owner result, and as R's result, whose next is of R's Owner: one key, two merge contexts.
/// S holds one record of B under both names, and next is unresolved with its own type and a
/// finding naming it and both packages, never the type of whichever context came first.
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

/// The reviewer's model (AR-874, "Alias Coalescing"): R (1) merges P (2) by 30 and owns Owner (41),
/// whose attribute value (42) is of R's Amount. S (5) merges R by 53 and owns an Amount (18) of its
/// own, so S's merges make Owner a result whose value is of S's Amount result. Q (4) imports S (52)
/// and element-imports R's Owner as Other (51): the two names tell the two copies apart, so Q
/// admits both, and both have Owner's key. Q holds them as one record under both names, and value,
/// whose two copies have different types, is unresolved with its source's type, in either order of
/// Q's imports, never whichever copy came first.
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
