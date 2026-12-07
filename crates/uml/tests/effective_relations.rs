//! Relationships of an effective result (AR-655, 398-F): a relationship into a merged element ends
//! at the merge's result; the merges' result of two matching associations is one relationship with
//! both sources and the receiving one's ends, and a merge that brings only a relationship pages its
//! route; the package's own dependency to an outside class is a generic read-only member with its
//! sources; a relationship the package does not own with an end outside is listed on the record it
//! touches and counted, with no record made for the outside end; an imported generalization and an
//! import between nested packages are drawn by their routes, the package's own import being a route
//! and no relationship; the same result in whatever order the relationships are stored.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;

use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{EffectiveResult, End, Inspected, LocalKey, Origins, Record, Relationship, ResultContext, Role, pages, resolve};
use archforge_uml::limits::{Budget, Limits};
use archforge_uml::{
    ASSOCIATION, CLASS, DEPENDENCY, ELEMENT_IMPORT, GENERALIZATION, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PROPERTY, VisibilityKind, association,
    classifier, dependency, element_import, generalization, named_element, namespace, package, package_import, package_merge, packageable_element,
    typed_element,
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

/// An element `[n; 16]` of `kind` named `name`, public unless a property, held by `owner` under
/// `prop` when given.
fn element(st: &mut Store, kind: ClassId, n: u8, name: &str, owner: Option<(Obj, archforge_mof::PropId)>) -> Obj {
    let e = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(e, named_element::NAME, Value::str(name)).unwrap();
    if let Some((owner, prop)) = owner {
        st.push(owner, prop, Value::Ref(e)).unwrap();
    }
    if kind != PROPERTY {
        st.set(e, packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    }
    e
}

/// A package `[n; 16]` named `name`, held by `owner` when given.
fn package_in(st: &mut Store, n: u8, name: &str, owner: Option<Obj>) -> Obj {
    element(st, PACKAGE, n, name, owner.map(|o| (o, package::PACKAGED_ELEMENT)))
}

/// A class `[n; 16]` named `name` in `package`.
fn class_in(st: &mut Store, n: u8, name: &str, package: Obj) -> Obj {
    element(st, CLASS, n, name, Some((package, package::PACKAGED_ELEMENT)))
}

/// A dependency `[n; 16]` named `name` in `owner`, from `client` to `supplier`.
fn dependency(st: &mut Store, n: u8, name: &str, owner: Obj, (client, supplier): (Obj, Obj)) {
    let d = element(st, DEPENDENCY, n, name, Some((owner, package::PACKAGED_ELEMENT)));
    st.push(d, dependency::CLIENT, Value::Ref(client)).unwrap();
    st.push(d, dependency::SUPPLIER, Value::Ref(supplier)).unwrap();
}

/// A generalization `[n; 16]` of `specific` to `general`, held by `specific`.
fn generalization(st: &mut Store, n: u8, specific: Obj, general: Obj) {
    let g = st.create_with_uuid(GENERALIZATION, id(n)).unwrap();
    st.set(g, generalization::GENERAL, Value::Ref(general)).unwrap();
    st.push(specific, classifier::GENERALIZATION, Value::Ref(g)).unwrap();
}

/// An association `[n; 16]` named `name` in `package`, its own ends `[n + 1; 16]` and `[n + 2; 16]`
/// typed by `a` and `b`.
fn association(st: &mut Store, n: u8, name: &str, package: Obj, (a, b): (Obj, Obj)) {
    let link = element(st, ASSOCIATION, n, name, Some((package, package::PACKAGED_ELEMENT)));
    for (k, class) in [(n + 1, a), (n + 2, b)] {
        let end = element(st, PROPERTY, k, "", Some((link, association::OWNED_END)));
        st.set(end, typed_element::TYPE, Value::Ref(class)).unwrap();
    }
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

/// The result of the package `[n; 16]` of `st`, in project 1 at revision 1 of history 1, with an
/// unlimited budget.
fn of(st: &Store, n: u8) -> EffectiveResult {
    let ctx = ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(n) };
    resolve(st, &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap()
}

/// The key of the element record of `result` made of `sources`.
fn element_key(result: &EffectiveResult, sources: &[u8]) -> Arc<LocalKey> {
    let sources: Vec<Uuid> = sources.iter().map(|&n| id(n)).collect();
    Arc::clone(&result.elements.iter().find(|e| e.key.sources() == sources).unwrap().key)
}

/// The relationship of `result` made of `sources`.
fn relationship<'a>(result: &'a EffectiveResult, sources: &[u8]) -> &'a Relationship {
    let sources: Vec<Uuid> = sources.iter().map(|&n| id(n)).collect();
    result.relationships.iter().find(|r| r.key.sources() == sources).unwrap()
}

/// Each contribution to the result `key` of `result`: its source, package, route and path.
fn sources(result: &EffectiveResult, key: &LocalKey) -> Vec<(Uuid, Uuid, Option<Uuid>, String)> {
    let of = result.provenance.contributions.iter().filter(|c| *c.result == *key);
    of.map(|c| (c.source.source, c.source.package, c.source.route, c.source.path.to_string())).collect()
}

/// The origins `local`, `imported` and `merged`.
fn origins(local: bool, imported: bool, merged: bool) -> Origins {
    Origins { local, imported, merged }
}

/// R owns A and C, and a dependency uses (14) from C to A; P1 owns A and B, B specializing A (24);
/// R merges P1 (30). Both relationships end at R's A, the merge's result of R's and P1's, never at
/// P1's A: uses is R's own, the generalization comes by the merge from P1, held by B.
#[test]
fn a_relationship_into_a_merged_element_ends_at_the_result() {
    let mut st = store();
    let (r, p1) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "P1", None));
    let a = class_in(&mut st, 10, "A", r);
    let c = class_in(&mut st, 12, "C", r);
    dependency(&mut st, 14, "uses", r, (c, a));
    let merged_a = class_in(&mut st, 20, "A", p1);
    let b = class_in(&mut st, 22, "B", p1);
    generalization(&mut st, 24, b, merged_a);
    merge(&mut st, 30, r, p1);
    let result = of(&st, 1);
    let (a, b, c) = (element_key(&result, &[10, 20]), element_key(&result, &[22]), element_key(&result, &[12]));
    let uses = relationship(&result, &[14]);
    assert_eq!(*uses.key, LocalKey::new(Role::Relationship, DEPENDENCY, None, [id(14)]));
    assert_eq!((&*uses.ends, uses.origins), (&[End::Result(c), End::Result(Arc::clone(&a))][..], origins(true, false, false)));
    let specializes = relationship(&result, &[24]);
    assert_eq!((&*specializes.ends, specializes.origins), (&[End::Result(b), End::Result(a)][..], origins(false, false, true)));
    assert_eq!(sources(&result, &specializes.key), [(id(24), id(2), Some(id(30)), format!("P1::B::{}", id(24)))]);
    assert_eq!(result.relationships.len(), 2, "each relationship once");
}

/// R and P1 each own A, B and an association holds between them (12, 22); R merges P1 (30). The
/// merge makes one association of the two, so R has one relationship made of both, between its
/// merged A and B, with a contribution from each, P1's by the merge, and its sources page, by path,
/// P1's by the merge and R's own with no route.
#[test]
fn a_combined_relationship_lists_both_sources() {
    let mut st = store();
    let (r, p1) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "P1", None));
    let (ra, rb) = (class_in(&mut st, 10, "A", r), class_in(&mut st, 11, "B", r));
    association(&mut st, 12, "holds", r, (ra, rb));
    let (pa, pb) = (class_in(&mut st, 20, "A", p1), class_in(&mut st, 21, "B", p1));
    association(&mut st, 22, "holds", p1, (pa, pb));
    merge(&mut st, 30, r, p1);
    let result = of(&st, 1);
    let [holds] = result.relationships.as_slice() else { panic!("one combined association: {:?}", result.relationships) };
    assert_eq!(*holds.key, LocalKey::new(Role::Relationship, ASSOCIATION, None, [id(12), id(22)]));
    let (a, b) = (element_key(&result, &[10, 20]), element_key(&result, &[11, 21]));
    assert_eq!((&*holds.ends, holds.origins), (&[End::Result(a), End::Result(b)][..], origins(true, false, true)));
    let both = [(id(12), id(1), None, "R::holds".to_string()), (id(22), id(2), Some(id(30)), "P1::holds".to_string())];
    assert_eq!(sources(&result, &holds.key), both);
    let paged = pages::sources(&result, 7, &holds.key, None, 100, &mut Budget::new()).unwrap();
    assert_eq!(paged.entries.iter().map(|r| r.route.clone()).collect::<Vec<_>>(), [vec![id(30)], vec![]]);
}

/// R owns A and C and a dependency uses from C to A (30); P1 owns its own A and C and a dependency
/// uses the other way, from A to C (12), whose UUID sorts first; R merges P1 (40). The two are one
/// relationship, whose ends are the receiving one's: from C to A.
#[test]
fn a_combined_relationship_takes_the_receiving_ones_ends() {
    let mut st = store();
    let (r, p1) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "P1", None));
    let (pa, pc) = (class_in(&mut st, 10, "A", p1), class_in(&mut st, 11, "C", p1));
    dependency(&mut st, 12, "uses", p1, (pa, pc));
    let (ra, rc) = (class_in(&mut st, 20, "A", r), class_in(&mut st, 21, "C", r));
    dependency(&mut st, 30, "uses", r, (rc, ra));
    merge(&mut st, 40, r, p1);
    let result = of(&st, 1);
    let [uses] = result.relationships.as_slice() else { panic!("one combined dependency: {:?}", result.relationships) };
    assert_eq!(*uses.key, LocalKey::new(Role::Relationship, DEPENDENCY, None, [id(12), id(30)]));
    let (a, c) = (element_key(&result, &[10, 20]), element_key(&result, &[11, 21]));
    assert_eq!(&*uses.ends, &[End::Result(c), End::Result(a)][..], "from C to A, as R has it");
}

/// R owns A and B and merges P1 (30), which holds nothing but a dependency from R's A to R's B (14):
/// the merge makes it R's, drawn between A and B, merged, and its source pages the merge, whose edge
/// the result holds though no element comes by it.
#[test]
fn a_merge_that_brings_only_a_relationship_pages_its_route() {
    let mut st = store();
    let (r, p1) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "P1", None));
    let (a, b) = (class_in(&mut st, 10, "A", r), class_in(&mut st, 11, "B", r));
    dependency(&mut st, 14, "uses", p1, (a, b));
    merge(&mut st, 30, r, p1);
    let result = of(&st, 1);
    let uses = relationship(&result, &[14]);
    let (a, b) = (element_key(&result, &[10]), element_key(&result, &[11]));
    assert_eq!((&*uses.ends, uses.origins), (&[End::Result(a), End::Result(b)][..], origins(false, false, true)));
    let paged = pages::sources(&result, 7, &uses.key, None, 100, &mut Budget::new()).unwrap();
    assert_eq!(paged.entries.iter().map(|r| r.route.clone()).collect::<Vec<_>>(), [vec![id(30)]]);
}

/// R owns C and a dependency uses (11) from C to Q's X, which R neither owns nor imports: uses
/// stays R's member, a generic read-only one keyed as the dependency, with its name, R's path and
/// its source, and is no line; no record is made for X.
#[test]
fn a_package_owned_dependency_to_an_outside_class_is_a_generic_member_with_sources() {
    let mut st = store();
    let (r, q) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "Q", None));
    let c = class_in(&mut st, 10, "C", r);
    let x = class_in(&mut st, 20, "X", q);
    dependency(&mut st, 11, "uses", r, (c, x));
    let result = of(&st, 1);
    let key = Arc::new(LocalKey::new(Role::Relationship, DEPENDENCY, None, [id(11)]));
    let uses = Record {
        key: Arc::clone(&key),
        names: Box::new(["uses".into()]),
        path: ["R"].into_iter().collect(),
        origins: origins(true, false, false),
        ty: None,
    };
    assert_eq!(result.elements.iter().map(|e| e.key.sources()[0]).collect::<Vec<_>>(), [id(10), id(11)], "C and uses, never X");
    assert_eq!(result.elements[1], uses);
    assert_eq!(key.metatype(), DEPENDENCY, "shown by its metatype");
    assert_eq!(sources(&result, &key), [(id(11), id(1), None, "R::uses".to_string())]);
    assert!(result.relationships.is_empty(), "not a line");
}

/// R owns A, which specializes Q's X (12); Q's Y depends on A (22). Neither is R's, and each has an
/// end outside R: each is a relationship listed on A by its one end there, the other end Q's own
/// element with no record made for it, and counted; the generalization enters as A does, Q's
/// dependency from Q, which R holds nothing of, by no route and with no origin.
#[test]
fn an_unowned_outside_end_is_counted_not_invented() {
    let mut st = store();
    let (r, q) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "Q", None));
    let a = class_in(&mut st, 10, "A", r);
    let (x, y) = (class_in(&mut st, 20, "X", q), class_in(&mut st, 21, "Y", q));
    generalization(&mut st, 12, a, x);
    dependency(&mut st, 22, "needs", q, (y, a));
    let result = of(&st, 1);
    let a = element_key(&result, &[10]);
    assert_eq!(result.elements.len(), 1, "no record for X or Y");
    let outside = |r: &&Relationship| r.ends.iter().any(|end| matches!(end, End::Outside(_)));
    let on_a = |r: &&Relationship| r.ends.contains(&End::Result(Arc::clone(&a)));
    assert_eq!(result.relationships.iter().filter(outside).filter(on_a).count(), 2);
    let specializes = relationship(&result, &[12]);
    assert_eq!((&*specializes.ends, specializes.origins), (&[End::Result(Arc::clone(&a)), End::Outside(id(20))][..], origins(true, false, false)));
    assert_eq!(sources(&result, &specializes.key), [(id(12), id(1), None, format!("R::A::{}", id(12)))]);
    let needs = relationship(&result, &[22]);
    assert_eq!((&*needs.ends, needs.origins), (&[End::Outside(id(21)), End::Result(a)][..], Origins::default()));
    assert_eq!(sources(&result, &needs.key), [(id(22), id(2), None, "Q::needs".to_string())]);
}

/// R imports Q (30), where X specializes Y (12), imports S's W by an element import (32), and holds
/// N1 and N2, N1 importing N2 (31): the generalization is drawn between the imported X and Y,
/// imported by the import, and N1's import between the nested packages, R's own; R's two imports
/// are routes of the result, no relationships, though the element import ends at W's record.
#[test]
fn imported_and_nested_relationships_are_drawn_by_their_routes() {
    let mut st = store();
    let (r, q, s) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "Q", None), package_in(&mut st, 5, "S", None));
    let (n1, n2) = (package_in(&mut st, 3, "N1", Some(r)), package_in(&mut st, 4, "N2", Some(r)));
    let (x, y) = (class_in(&mut st, 10, "X", q), class_in(&mut st, 11, "Y", q));
    generalization(&mut st, 12, x, y);
    let w = class_in(&mut st, 13, "W", s);
    import(&mut st, 30, r, q);
    import(&mut st, 31, n1, n2);
    let i = st.create_with_uuid(ELEMENT_IMPORT, id(32)).unwrap();
    st.set(i, element_import::IMPORTED_ELEMENT, Value::Ref(w)).unwrap();
    st.set(i, element_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
    st.push(r, namespace::ELEMENT_IMPORT, Value::Ref(i)).unwrap();
    let result = of(&st, 1);
    element_key(&result, &[13]);
    assert_eq!(result.relationships.len(), 2, "the generalization and N1's import, not R's");
    let specializes = relationship(&result, &[12]);
    let (x, y) = (element_key(&result, &[10]), element_key(&result, &[11]));
    assert_eq!((&*specializes.ends, specializes.origins), (&[End::Result(x), End::Result(y)][..], origins(false, true, false)));
    assert_eq!(sources(&result, &specializes.key), [(id(12), id(2), Some(id(30)), format!("Q::X::{}", id(12)))]);
    let imports = relationship(&result, &[31]);
    assert_eq!(*imports.key, LocalKey::new(Role::Relationship, PACKAGE_IMPORT, None, [id(31)]));
    let (n1, n2) = (element_key(&result, &[3]), element_key(&result, &[4]));
    assert_eq!((&*imports.ends, imports.origins), (&[End::Result(n1), End::Result(n2)][..], origins(true, false, false)));
}

/// R owns A, B and C, dependencies from A to B (20) and from B to C (21) and C's generalization to
/// A (22), with one to Q's X (23), stored in one order and in the opposite: the results are equal,
/// the relationships in the order of their keys.
#[test]
fn the_order_is_stable() {
    let build = |reversed: bool| {
        let mut st = store();
        let (r, q) = (package_in(&mut st, 1, "R", None), package_in(&mut st, 2, "Q", None));
        let x = class_in(&mut st, 30, "X", q);
        let mut classes = [(10, "A"), (11, "B"), (12, "C")];
        if reversed {
            classes.reverse();
        }
        let made: Vec<(u8, Obj)> = classes.iter().map(|&(n, name)| (n, class_in(&mut st, n, name, r))).collect();
        let at = |n: u8| made.iter().find(|(m, _)| *m == n).unwrap().1;
        let mut steps: Vec<(u8, Obj, Obj)> = vec![(20, at(10), at(11)), (21, at(11), at(12)), (22, at(12), at(10)), (23, at(12), x)];
        if reversed {
            steps.reverse();
        }
        for (n, from, to) in steps {
            if n < 22 { dependency(&mut st, n, "uses", r, (from, to)) } else { generalization(&mut st, n, from, to) }
        }
        of(&st, 1)
    };
    let (forward, backward) = (build(false), build(true));
    assert_eq!(forward, backward);
    let keys: Vec<&LocalKey> = forward.relationships.iter().map(|r| &*r.key).collect();
    let mut sorted = keys.clone();
    sorted.sort();
    assert_eq!((keys.len(), keys), (4, sorted));
}
