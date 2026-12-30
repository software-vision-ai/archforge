#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{RouteEdge, RouteKind};
use archforge_uml::imports::{
    Candidate, CandidatesError, Component, Excluded, ImportRoute, Members, Origin, Unresolved, candidates, components, members,
};
use archforge_uml::limits::{Budget, LimitReached, MAX_DEPTH, MAX_WORK, Resource, depth};
use archforge_uml::{
    ASSOCIATION_CLASS, CLASS, ELEMENT_IMPORT, INTERFACE, PACKAGE, PACKAGE_IMPORT, PROPERTY, VisibilityKind, class, element_import, named_element,
    namespace, package, package_import, packageable_element,
};

fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

fn bare() -> Store {
    with_ids(Box::new(|| Uuid([0; 16])))
}

fn with_ids(ids: Box<dyn FnMut() -> Uuid + Send>) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

fn visibility(public: bool) -> Value {
    Value::Enum(if public { VisibilityKind::Public } else { VisibilityKind::Private }.index())
}

fn package(st: &mut Store, n: u8, name: &str) -> Obj {
    let p = st.create_with_uuid(PACKAGE, id(n)).unwrap();
    st.set(p, named_element::NAME, Value::str(name)).unwrap();
    p
}

fn class_in(st: &mut Store, n: u8, name: &str, owner: Obj, public: bool) -> Obj {
    classifier_in(st, CLASS, n, name, owner, public)
}

fn classifier_in(st: &mut Store, kind: ClassId, n: u8, name: &str, owner: Obj, public: bool) -> Obj {
    let c = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(c, named_element::NAME, Value::str(name)).unwrap();
    st.set(c, packageable_element::VISIBILITY, visibility(public)).unwrap();
    st.push(owner, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
    c
}

fn element_import(st: &mut Store, n: u8, ns: Obj, element: Obj, alias: Option<&str>, public: bool) {
    let i = st.create_with_uuid(ELEMENT_IMPORT, id(n)).unwrap();
    st.set(i, element_import::IMPORTED_ELEMENT, Value::Ref(element)).unwrap();
    if let Some(alias) = alias {
        st.set(i, element_import::ALIAS, Value::str(alias)).unwrap();
    }
    st.set(i, element_import::VISIBILITY, visibility(public)).unwrap();
    st.push(ns, namespace::ELEMENT_IMPORT, Value::Ref(i)).unwrap();
}

fn package_import(st: &mut Store, n: u8, ns: Obj, imported: Obj, public: bool) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, id(n)).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, visibility(public)).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

fn route(n: u8, from: u8, to: u8, public: bool) -> ImportRoute {
    ImportRoute { relationship: id(n), from: id(from), to: id(to), public }
}

fn candidate(n: u8, origin: Origin, names: &[&str], public: bool, routes: &[ImportRoute]) -> Candidate {
    Candidate { identity: id(n), made_by: None, origin, names: names.iter().map(|s| Box::from(*s)).collect(), public, routes: routes.into() }
}

fn of(st: &Store, ns: Obj) -> Vec<Candidate> {
    candidates(st, ns, &mut Budget::new()).unwrap()
}

fn members_of(st: &Store, ns: Obj) -> Members {
    members(st, ns, &mut Budget::new()).unwrap()
}

fn visible(st: &Store, ns: Obj) -> Vec<Uuid> {
    members_of(st, ns).visible_members().map(|member| member.identity).collect()
}

fn excluded(candidate: Candidate, colliding: &[u8], shadowing: &[u8]) -> Excluded {
    Excluded { candidate, colliding: colliding.iter().copied().map(id).collect(), shadowing: shadowing.iter().copied().map(id).collect() }
}

#[test]
fn an_only_private_element_import_overrides_a_public_package_route() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    package_import(&mut st, 20, sales, shared, true);
    element_import(&mut st, 21, sales, money, Some(""), false);
    let explicit = route(21, 2, 10, false);
    assert_eq!(of(&st, sales), [candidate(10, Origin::Explicit, &["Money"], false, &[explicit])]);
    assert_eq!(explicit.edge(), RouteEdge { relationship: id(21), kind: RouteKind::Import, from: id(2), to: id(10) });
}

#[test]
fn a_public_and_a_private_alias_are_two_names_of_one_public_identity() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    package_import(&mut st, 20, sales, shared, true);
    element_import(&mut st, 21, sales, money, Some("Cash"), true);
    element_import(&mut st, 22, sales, money, Some("Amount"), false);
    let routes = [route(21, 2, 10, true), route(22, 2, 10, false)];
    assert_eq!(of(&st, sales), [candidate(10, Origin::Explicit, &["Amount", "Cash"], true, &routes)]);
}

#[test]
fn one_identity_reached_twice_is_one_record_with_both_routes() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    class_in(&mut st, 11, "Order", shared, true);
    class_in(&mut st, 10, "Money", shared, true);
    class_in(&mut st, 12, "Secret", shared, false);
    package_import(&mut st, 21, sales, shared, false);
    package_import(&mut st, 20, sales, shared, true);
    let routes = [route(20, 2, 1, true), route(21, 2, 1, false)];
    let expected = [candidate(10, Origin::Package, &["Money"], true, &routes), candidate(11, Origin::Package, &["Order"], true, &routes)];
    assert_eq!(of(&st, sales), expected);
}

#[test]
fn an_owned_member_keeps_its_own_name_and_visibility() {
    let mut st = bare();
    let sales = package(&mut st, 2, "Sales");
    let order = class_in(&mut st, 10, "Order", sales, false);
    element_import(&mut st, 21, sales, order, Some("Purchase"), true);
    for (n, class, prop) in [(22, ELEMENT_IMPORT, namespace::ELEMENT_IMPORT), (23, PACKAGE_IMPORT, namespace::PACKAGE_IMPORT)] {
        let empty = st.create_with_uuid(class, id(n)).unwrap();
        st.push(sales, prop, Value::Ref(empty)).unwrap();
    }
    assert_eq!(of(&st, sales), [candidate(10, Origin::Owned, &["Order"], false, &[])]);
    let total = st.create_with_uuid(PROPERTY, id(11)).unwrap();
    st.set(total, named_element::NAME, Value::str("total")).unwrap();
    st.push(order, class::OWNED_ATTRIBUTE, Value::Ref(total)).unwrap();
    assert_eq!(of(&st, order), [candidate(11, Origin::Owned, &["total"], true, &[])]);
}

#[test]
fn the_limits_are_named_once_and_reached_past_their_caps() {
    assert_eq!((MAX_DEPTH, MAX_WORK), (256, 2_000_000));
    assert_eq!(depth(MAX_DEPTH), Ok(()));
    assert_eq!(depth(MAX_DEPTH + 1), Err(LimitReached { resource: Resource::Depth, attempted: 257, cap: 256 }));
    let mut budget = Budget::default();
    assert_eq!((budget.spend(MAX_WORK - 1), budget.spend(1), budget.spent()), (Ok(()), Ok(()), MAX_WORK));
    assert_eq!(budget.spend(1), Err(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK }));
    assert_eq!(budget.spent(), MAX_WORK);
}

#[test]
fn finding_candidates_spends_one_unit_a_step_from_the_requests_budget() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    class_in(&mut st, 11, "Order", sales, true);
    element_import(&mut st, 21, sales, money, None, true);
    package_import(&mut st, 20, sales, shared, true);
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - 5).unwrap();
    assert!(candidates(&st, sales, &mut budget).is_ok());
    assert_eq!(budget.spent(), MAX_WORK);
    let mut short = Budget::new();
    short.spend(MAX_WORK - 4).unwrap();
    let reached = LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK };
    assert_eq!(candidates(&st, sales, &mut short), Err(CandidatesError::Limit(reached)));
}

#[test]
fn a_lone_imported_order_is_admitted() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    class_in(&mut st, 10, "Order", shared, true);
    package_import(&mut st, 20, sales, shared, true);
    let order = candidate(10, Origin::Package, &["Order"], true, &[route(20, 2, 1, true)]);
    assert_eq!(members_of(&st, sales), Members { admitted: [order].into(), excluded: [].into(), unresolved: [].into() });
    assert_eq!(visible(&st, sales), [id(10)]);
}

#[test]
fn two_distinct_orders_are_both_excluded() {
    let mut st = bare();
    let (a, b, sales) = (package(&mut st, 1, "A"), package(&mut st, 2, "B"), package(&mut st, 3, "Sales"));
    class_in(&mut st, 10, "Order", a, true);
    class_in(&mut st, 11, "Order", b, true);
    class_in(&mut st, 12, "Money", a, true);
    package_import(&mut st, 20, sales, a, true);
    package_import(&mut st, 21, sales, b, true);
    let found = members_of(&st, sales);
    let (from_a, from_b) = ([route(20, 3, 1, true)], [route(21, 3, 2, true)]);
    let a_order = excluded(candidate(10, Origin::Package, &["Order"], true, &from_a), &[11], &[]);
    let b_order = excluded(candidate(11, Origin::Package, &["Order"], true, &from_b), &[10], &[]);
    let money = candidate(12, Origin::Package, &["Money"], true, &from_a);
    assert_eq!(found, Members { admitted: [money].into(), excluded: [a_order, b_order].into(), unresolved: [].into() });
    assert_eq!(visible(&st, sales), [id(12)]);
    assert_eq!((found.names_of_member(id(10)), found.names_of_member(id(12))), (&[Box::from("Order")][..], &[Box::from("Money")][..]));
    assert!(found.names_of_member(id(3)).is_empty());
    let c = package(&mut st, 4, "C");
    let purchase = class_in(&mut st, 13, "Purchase", c, true);
    element_import(&mut st, 22, sales, purchase, Some("Order"), true);
    element_import(&mut st, 23, sales, purchase, None, true);
    let found = members_of(&st, sales);
    let out: Vec<_> = found.excluded.iter().map(|out| (out.candidate.identity, &*out.colliding)).collect();
    assert_eq!(out, [(id(10), &[id(11), id(13)][..]), (id(11), &[id(10), id(13)][..]), (id(13), &[id(10), id(11)][..])]);
    assert_eq!(found.names_of_member(id(13)), [Box::from("Order"), Box::from("Purchase")]);
}

#[test]
fn an_owned_member_shadows_an_imported_one() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    class_in(&mut st, 10, "Order", shared, true);
    class_in(&mut st, 11, "Money", shared, true);
    class_in(&mut st, 5, "Money", sales, true);
    class_in(&mut st, 12, "Order", sales, true);
    class_in(&mut st, 13, "Invoice", sales, false);
    class_in(&mut st, 14, "Invoice", sales, false);
    package_import(&mut st, 20, sales, shared, true);
    let routes = [route(20, 2, 1, true)];
    let owned = |n, name, public| candidate(n, Origin::Owned, &[name], public, &[]);
    let admitted = [owned(5, "Money", true), owned(12, "Order", true), owned(13, "Invoice", false), owned(14, "Invoice", false)];
    let order = excluded(candidate(10, Origin::Package, &["Order"], true, &routes), &[], &[12]);
    let money = excluded(candidate(11, Origin::Package, &["Money"], true, &routes), &[], &[5]);
    assert_eq!(members_of(&st, sales), Members { admitted: admitted.into(), excluded: [order, money].into(), unresolved: [].into() });
    assert_eq!(visible(&st, sales), [id(5), id(12)]);
}

#[test]
fn a_public_import_passes_on_public_members_and_a_private_one_none() {
    let mut st = bare();
    let (shared, sales, billing) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"), package(&mut st, 3, "Billing"));
    class_in(&mut st, 10, "Money", shared, true);
    class_in(&mut st, 11, "Secret", shared, false);
    package_import(&mut st, 20, sales, shared, true);
    package_import(&mut st, 21, billing, shared, false);
    assert_eq!(visible(&st, sales), [id(10)]);
    let admitted: Vec<_> = members_of(&st, billing).admitted.iter().map(|member| member.identity).collect();
    assert_eq!((admitted, visible(&st, billing)), (vec![id(10)], vec![]));
}

#[test]
fn an_unrelated_public_import_does_not_pass_on_a_privately_imported_member() {
    let mut st = bare();
    let (shared, other, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Other"), package(&mut st, 3, "Sales"));
    class_in(&mut st, 10, "Money", shared, true);
    class_in(&mut st, 11, "Total", other, true);
    package_import(&mut st, 20, sales, shared, false);
    package_import(&mut st, 21, sales, other, true);
    let admitted: Vec<_> = members_of(&st, sales).admitted.iter().map(|member| member.identity).collect();
    assert_eq!((admitted, visible(&st, sales)), (vec![id(10), id(11)], vec![id(11)]));
}

#[test]
fn metaclass_conformance_in_either_direction_decides_distinguishability() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    classifier_in(&mut st, CLASS, 10, "Order", shared, true);
    classifier_in(&mut st, INTERFACE, 11, "Order", shared, true);
    classifier_in(&mut st, ASSOCIATION_CLASS, 12, "Order", shared, true);
    classifier_in(&mut st, ASSOCIATION_CLASS, 13, "Line", shared, true);
    classifier_in(&mut st, CLASS, 14, "Line", shared, true);
    package_import(&mut st, 20, sales, shared, true);
    let found = members_of(&st, sales);
    let admitted: Vec<_> = found.admitted.iter().map(|member| member.identity).collect();
    let out: Vec<_> = found.excluded.iter().map(|out| (out.candidate.identity, &*out.colliding)).collect();
    assert_eq!(admitted, [id(11)]);
    assert_eq!(out, [(id(10), &[id(12)][..]), (id(12), &[id(10)][..]), (id(13), &[id(14)][..]), (id(14), &[id(13)][..])]);
}

#[test]
fn admission_spends_one_unit_a_comparison_from_the_requests_budget() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let mut n = 20;
    for (m, name) in [(10, "X"), (11, "Y"), (12, "Z")] {
        let element = class_in(&mut st, m, name, shared, true);
        for alias in ["Cash", "Amount"] {
            element_import(&mut st, n, sales, element, Some(alias), true);
            n += 1;
        }
    }
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - 12).unwrap();
    let found = members(&st, sales, &mut budget).unwrap();
    assert_eq!(budget.spent(), MAX_WORK);
    let out: Vec<_> = found.excluded.iter().map(|out| (out.candidate.identity, &*out.colliding)).collect();
    assert_eq!(out, [(id(10), &[id(11), id(12)][..]), (id(11), &[id(10), id(12)][..]), (id(12), &[id(10), id(11)][..])]);
    let mut short = Budget::new();
    short.spend(MAX_WORK - 11).unwrap();
    let reached = LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK };
    assert_eq!(members(&st, sales, &mut short), Err(CandidatesError::Limit(reached)));
}

fn obj(st: &Store, n: u8) -> Obj {
    st.by_uuid(id(n)).unwrap()
}

fn sales_and_reports(reversed: bool) -> (Store, [Obj; 3]) {
    let mut st = bare();
    let mut packages = [(1, "A"), (2, "B"), (3, "Sales"), (4, "Reports"), (5, "Billing"), (6, "Ledger")];
    let mut classes = [(10, "Order", 1), (11, "Order", 2), (12, "Money", 1), (13, "Total", 6)];
    let mut imports = [(20, 3, 1, true), (21, 3, 2, true), (22, 3, 6, false), (23, 4, 3, true), (24, 5, 3, true), (25, 5, 4, true)];
    if reversed {
        packages.reverse();
        classes.reverse();
        imports.reverse();
    }
    for (n, name) in packages {
        package(&mut st, n, name);
    }
    for (n, name, owner) in classes {
        let owner = obj(&st, owner);
        class_in(&mut st, n, name, owner, true);
    }
    for (n, from, to, public) in imports {
        let (from, to) = (obj(&st, from), obj(&st, to));
        package_import(&mut st, n, from, to, public);
    }
    let namespaces = [obj(&st, 3), obj(&st, 4), obj(&st, 5)];
    (st, namespaces)
}

fn split(st: &Store, ns: Obj) -> (Vec<Uuid>, Vec<Uuid>) {
    let found = members_of(st, ns);
    (found.admitted.iter().map(|m| m.identity).collect(), found.excluded.iter().map(|out| out.candidate.identity).collect())
}

#[test]
fn sales_excludes_both_orders_and_reports_retains_neither() {
    let (st, [sales, reports, billing]) = sales_and_reports(false);
    assert_eq!(split(&st, sales), (vec![id(12), id(13)], vec![id(10), id(11)]));
    assert_eq!(visible(&st, sales), [id(12)]);
    let money = |routes: &[ImportRoute]| candidate(12, Origin::Package, &["Money"], true, routes);
    let in_reports = members_of(&st, reports);
    assert_eq!(in_reports, Members { admitted: [money(&[route(23, 4, 3, true)])].into(), excluded: [].into(), unresolved: [].into() });
    assert!(in_reports.names_of_member(id(10)).is_empty() && in_reports.names_of_member(id(11)).is_empty());
    let in_billing =
        Members { admitted: [money(&[route(24, 5, 3, true), route(25, 5, 4, true)])].into(), excluded: [].into(), unresolved: [].into() };
    assert_eq!(members_of(&st, billing), in_billing);
}

#[test]
fn reversing_the_discovery_order_changes_nothing() {
    let (forward, [sales, reports, billing]) = sales_and_reports(false);
    let (reversed, [r_sales, r_reports, r_billing]) = sales_and_reports(true);
    for (ns, r_ns) in [(sales, r_sales), (reports, r_reports), (billing, r_billing)] {
        assert_eq!(members_of(&forward, ns), members_of(&reversed, r_ns));
    }
    let (mut budget, mut r_budget) = (Budget::new(), Budget::new());
    assert_eq!(members(&forward, billing, &mut budget), members(&reversed, r_billing, &mut r_budget));
    assert_eq!((budget.spent(), r_budget.spent()), (18, 18));
}

#[test]
fn removing_bs_route_restores_a_order_downstream() {
    let (mut st, [sales, reports, billing]) = sales_and_reports(false);
    let b_route = obj(&st, 21);
    st.destroy(b_route).unwrap();
    assert_eq!(split(&st, sales), (vec![id(10), id(12), id(13)], vec![]));
    assert_eq!(split(&st, reports), (vec![id(10), id(12)], vec![]));
    let order = candidate(10, Origin::Package, &["Order"], true, &[route(24, 5, 3, true), route(25, 5, 4, true)]);
    assert_eq!(members_of(&st, billing).admitted.first(), Some(&order));
}

fn nothing() -> Members {
    Members { admitted: [].into(), excluded: [].into(), unresolved: [].into() }
}

#[test]
fn a_and_b_importing_each_other_converge_on_one_order() {
    let mut st = bare();
    let [a, b, shared, sales, c] = [(1, "A"), (2, "B"), (3, "Shared"), (4, "Sales"), (5, "C")].map(|(n, name)| package(&mut st, n, name));
    class_in(&mut st, 10, "Order", shared, true);
    for (n, ns, imported) in [(20, a, shared), (21, a, b), (22, b, a), (23, sales, a), (24, c, c)] {
        package_import(&mut st, n, ns, imported, true);
    }
    let order = |routes: &[ImportRoute]| Members { admitted: [candidate(10, Origin::Package, &["Order"], true, routes)].into(), ..nothing() };
    assert_eq!(members_of(&st, a), order(&[route(20, 1, 3, true), route(21, 1, 2, true)]));
    assert_eq!(members_of(&st, b), order(&[route(22, 2, 1, true)]));
    assert_eq!(members_of(&st, sales), order(&[route(23, 4, 1, true)]));
    assert_eq!(members_of(&st, c), nothing());
    let [top, d, e, f] = [(6, "Top"), (7, "D"), (8, "E"), (9, "F")].map(|(n, name)| package(&mut st, n, name));
    class_in(&mut st, 11, "Money", f, true);
    for (n, ns, imported) in [(25, top, d), (26, d, e), (27, d, f), (28, e, f)] {
        package_import(&mut st, n, ns, imported, true);
    }
    assert_eq!(visible(&st, top), [id(11)]);
}

fn conflicting_source(reversed: bool) -> (Store, [Obj; 2]) {
    let mut st = bare();
    let mut packages = [(1, "A"), (2, "B"), (3, "C")];
    let mut classes = [(10, "Order", 3, true), (11, "Order", 2, true), (12, "Money", 3, true), (15, "Money", 2, false)];
    let mut imports = [(20, 1, 3), (21, 1, 2), (22, 2, 1)];
    if reversed {
        packages.reverse();
        classes.reverse();
        imports.reverse();
    }
    for (n, name) in packages {
        package(&mut st, n, name);
    }
    for (n, name, owner, public) in classes {
        let owner = obj(&st, owner);
        class_in(&mut st, n, name, owner, public);
    }
    for (n, from, to) in imports {
        let (from, to) = (obj(&st, from), obj(&st, to));
        package_import(&mut st, n, from, to, true);
    }
    let namespaces = [obj(&st, 1), obj(&st, 2)];
    (st, namespaces)
}

#[test]
fn a_conflicting_source_excludes_rather_than_picking_the_first_one_visited() {
    let c_order = excluded(candidate(10, Origin::Package, &["Order"], true, &[route(20, 1, 3, true)]), &[11], &[]);
    let b_order = excluded(candidate(11, Origin::Package, &["Order"], true, &[route(21, 1, 2, true)]), &[10], &[]);
    let money = candidate(12, Origin::Package, &["Money"], true, &[route(20, 1, 3, true)]);
    let in_a = Members { admitted: [money].into(), excluded: [c_order, b_order].into(), unresolved: [].into() };
    let owned = [candidate(11, Origin::Owned, &["Order"], true, &[]), candidate(15, Origin::Owned, &["Money"], false, &[])];
    let shadowed = excluded(candidate(12, Origin::Package, &["Money"], true, &[route(22, 2, 1, true)]), &[], &[15]);
    let in_b = Members { admitted: owned.into(), excluded: [shadowed].into(), unresolved: [].into() };
    for reversed in [false, true] {
        let (st, [a, b]) = conflicting_source(reversed);
        assert_eq!((members_of(&st, a), members_of(&st, b)), (in_a.clone(), in_b.clone()));
    }
}

#[test]
fn a_cycle_without_one_stable_answer_leaves_its_candidates_unresolved() {
    let mut st = bare();
    let [a, b, c, d, sales] = [(1, "A"), (2, "B"), (3, "C"), (4, "D"), (5, "Sales")].map(|(n, name)| package(&mut st, n, name));
    class_in(&mut st, 10, "Order", c, true);
    class_in(&mut st, 11, "Order", d, true);
    class_in(&mut st, 12, "Money", c, true);
    for (n, ns, imported) in [(20, a, c), (21, a, b), (22, b, a), (23, b, d), (24, sales, a)] {
        package_import(&mut st, n, ns, imported, true);
    }
    let open =
        |n, routes: &[ImportRoute]| Unresolved { candidate: candidate(n, Origin::Package, &["Order"], true, routes), cycles: [id(1), id(2)].into() };
    let money = |routes: &[ImportRoute]| candidate(12, Origin::Package, &["Money"], true, routes);
    let (by_c, by_b) = (route(20, 1, 3, true), route(21, 1, 2, true));
    let in_a = members_of(&st, a);
    let unresolved = [open(10, &[by_c, by_b]), open(11, &[by_b])];
    assert_eq!(in_a, Members { admitted: [money(&[by_c, by_b])].into(), excluded: [].into(), unresolved: unresolved.into() });
    assert_eq!((visible(&st, a), in_a.names_of_member(id(10))), (vec![id(12)], &[Box::from("Order")][..]));
    let (by_a, by_d) = (route(22, 2, 1, true), route(23, 2, 4, true));
    let unresolved = [open(10, &[by_a]), open(11, &[by_a, by_d])];
    assert_eq!(members_of(&st, b), Members { admitted: [money(&[by_a])].into(), excluded: [].into(), unresolved: unresolved.into() });
    let by_sales = route(24, 5, 1, true);
    let unresolved = [open(10, &[by_sales]), open(11, &[by_sales])];
    assert_eq!(members_of(&st, sales), Members { admitted: [money(&[by_sales])].into(), excluded: [].into(), unresolved: unresolved.into() });
    let offered: Vec<Uuid> = candidates(&st, sales, &mut Budget::new()).unwrap().iter().map(|c| c.identity).collect();
    assert_eq!(offered, [id(10), id(11), id(12)]);
}

#[test]
fn what_an_unsettled_cycle_may_pass_on_stays_unresolved_below_it() {
    let mut st = bare();
    let names =
        [(40, "A"), (41, "B"), (3, "C"), (4, "D"), (5, "Sales"), (6, "E"), (7, "Reports"), (8, "F"), (9, "Audit"), (16, "G"), (17, "H"), (18, "Q")];
    let [a, b, c, d, sales, e, reports, f, audit, g, h, q] = names.map(|(n, name)| package(&mut st, n, name));
    for (n, owner) in [(10, c), (11, d), (13, e), (14, f), (19, f), (15, q)] {
        class_in(&mut st, n, "Order", owner, true);
    }
    let imports = [(20, a, c, true), (21, a, b, true), (22, b, a, true), (23, b, d, true), (24, sales, a, false), (25, sales, e, true)];
    let below = [
        (26, reports, sales, true),
        (27, reports, f, true),
        (32, audit, sales, true),
        (33, audit, e, true),
        (28, g, sales, true),
        (29, g, q, true),
        (30, g, h, true),
        (31, h, g, true),
    ];
    for (n, ns, imported, public) in imports.into_iter().chain(below) {
        package_import(&mut st, n, ns, imported, public);
    }
    let open = |n, routes: &[ImportRoute], cycles: &[u8]| Unresolved {
        candidate: candidate(n, Origin::Package, &["Order"], true, routes),
        cycles: cycles.iter().copied().map(id).collect(),
    };
    let (by_sales, by_f) = (route(26, 7, 5, true), route(27, 7, 8, true));
    let unresolved = [open(13, &[by_sales], &[40, 41]), open(14, &[by_f], &[40, 41]), open(19, &[by_f], &[40, 41])];
    assert_eq!(members_of(&st, reports), Members { unresolved: unresolved.into(), ..nothing() });
    assert_eq!(
        members_of(&st, audit),
        Members { unresolved: [open(13, &[route(32, 9, 5, true), route(33, 9, 6, true)], &[40, 41])].into(), ..nothing() }
    );
    let by_g = route(31, 17, 16, true);
    let unresolved = [open(13, &[by_g], &[16, 17, 40, 41]), open(15, &[by_g], &[16, 17, 40, 41])];
    assert_eq!(members_of(&st, h), Members { unresolved: unresolved.into(), ..nothing() });
}

#[test]
fn settling_a_cycle_spends_from_the_requests_budget_up_to_its_cap() {
    let mut st = bare();
    let [a, b, shared] = [(1, "A"), (2, "B"), (3, "Shared")].map(|(n, name)| package(&mut st, n, name));
    class_in(&mut st, 10, "Order", shared, true);
    for (n, ns, imported) in [(20, a, shared), (21, a, b), (22, b, a)] {
        package_import(&mut st, n, ns, imported, true);
    }
    let mut fresh = Budget::new();
    let found = members(&st, a, &mut fresh).unwrap();
    assert_eq!(fresh.spent(), 92);
    for (spare, spent) in [(1, MAX_WORK - 1), (0, MAX_WORK)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - 92 - spare).unwrap();
        assert_eq!((members(&st, a, &mut budget), budget.spent()), (Ok(found.clone()), spent));
    }
    let mut short = Budget::new();
    short.spend(MAX_WORK - 91).unwrap();
    let reached = LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK };
    assert_eq!(members(&st, a, &mut short), Err(CandidatesError::Limit(reached)));
}

fn level(n: u16) -> Uuid {
    let mut bytes = [0xEE; 16];
    bytes[..2].copy_from_slice(&n.to_be_bytes());
    Uuid(bytes)
}

fn numbered_import(st: &mut Store, n: u16, ns: Obj, imported: Obj) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, level(n)).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, visibility(true)).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

fn chain(st: &mut Store, last: u16) -> Vec<Obj> {
    let chain: Vec<Obj> = (0..=last).map(|n| st.create_with_uuid(PACKAGE, level(n)).unwrap()).collect();
    for (n, pair) in (30_000..).zip(chain.windows(2)) {
        numbered_import(st, n, pair[0], pair[1]);
    }
    chain
}

#[test]
fn a_chain_of_imports_deeper_than_the_depth_limit_is_refused() {
    let mut st = bare();
    let chain = chain(&mut st, 258);
    assert!(members(&st, chain[2], &mut Budget::new()).is_ok());
    let deep = Err(CandidatesError::Limit(LimitReached { resource: Resource::Depth, attempted: 257, cap: 256 }));
    assert_eq!((members(&st, chain[1], &mut Budget::new()), members(&st, chain[0], &mut Budget::new())), (deep.clone(), deep));
    let side = st.create_with_uuid(PACKAGE, level(5000)).unwrap();
    numbered_import(&mut st, 5001, side, chain[128]);
    numbered_import(&mut st, 5002, side, chain[2]);
    let deep = Err(CandidatesError::Limit(LimitReached { resource: Resource::Depth, attempted: 257, cap: 256 }));
    assert_eq!(members(&st, side, &mut Budget::new()), deep);
}

fn component(packages: &[u8], cyclic: bool) -> Component {
    Component { packages: packages.iter().copied().map(id).collect(), cyclic }
}

fn components_of(st: &Store, ns: Obj) -> Vec<Component> {
    components(st, ns, &mut Budget::new()).unwrap()
}

#[test]
fn a_and_b_importing_each_other_are_one_cyclic_component() {
    let mut st = bare();
    let (a, b, sales, c) = (package(&mut st, 1, "A"), package(&mut st, 2, "B"), package(&mut st, 3, "Sales"), package(&mut st, 4, "C"));
    package_import(&mut st, 20, a, b, true);
    package_import(&mut st, 21, b, a, true);
    package_import(&mut st, 22, sales, a, true);
    package_import(&mut st, 23, c, c, true);
    assert_eq!(components_of(&st, sales), [component(&[1, 2], true), component(&[3], false)]);
    assert_eq!((components_of(&st, a), components_of(&st, b)), (vec![component(&[1, 2], true)], vec![component(&[1, 2], true)]));
    assert_eq!(components_of(&st, c), [component(&[4], true)]);
}

fn longer_cycle(reversed: bool) -> (Store, [Obj; 3]) {
    let mut st = bare();
    let mut packages = [(1, "P"), (2, "Q"), (3, "R"), (4, "S"), (5, "Leaf"), (6, "Top")];
    let mut imports = [(20, 1, 2), (21, 2, 3), (22, 3, 4), (23, 4, 1), (24, 3, 5), (25, 6, 2)];
    if reversed {
        packages.reverse();
        imports.reverse();
    }
    for (n, name) in packages {
        package(&mut st, n, name);
    }
    for (n, from, to) in imports {
        let (from, to) = (obj(&st, from), obj(&st, to));
        package_import(&mut st, n, from, to, true);
    }
    let namespaces = [obj(&st, 6), obj(&st, 1), obj(&st, 3)];
    (st, namespaces)
}

#[test]
fn a_longer_cycle_is_one_component_however_it_is_entered() {
    let (st, [top, p, r]) = longer_cycle(false);
    let cycle = component(&[1, 2, 3, 4], true);
    assert_eq!(components_of(&st, top), [component(&[5], false), cycle.clone(), component(&[6], false)]);
    assert_eq!(components_of(&st, p), [component(&[5], false), cycle.clone()]);
    assert_eq!(components_of(&st, r), [component(&[5], false), cycle]);
    for ns in [top, p, r] {
        assert_eq!(members_of(&st, ns), nothing());
    }
}

#[test]
fn an_acyclic_graph_is_one_component_a_package_deepest_first() {
    let (st, [_, _, billing]) = sales_and_reports(false);
    let expected: Vec<Component> = [1, 2, 6, 3, 4, 5].map(|n| component(&[n], false)).into();
    assert_eq!(components_of(&st, billing), expected);
}

#[test]
fn the_components_do_not_depend_on_the_discovery_order() {
    let ((forward, [top, ..]), (reversed, [r_top, ..])) = (longer_cycle(false), longer_cycle(true));
    let (mut budget, mut r_budget) = (Budget::new(), Budget::new());
    assert_eq!(components(&forward, top, &mut budget), components(&reversed, r_top, &mut r_budget));
    assert_eq!((budget.spent(), r_budget.spent()), (6, 6));
    let ((forward, [.., billing]), (reversed, [.., r_billing])) = (sales_and_reports(false), sales_and_reports(true));
    assert_eq!(components_of(&forward, billing), components_of(&reversed, r_billing));
}

#[test]
fn a_deep_graph_is_decomposed_without_running_out_of_stack() {
    let mut st = bare();
    let line = chain(&mut st, 258);
    let expected: Vec<Component> = (2..=258).rev().map(|n| Component { packages: [level(n)].into(), cyclic: false }).collect();
    assert_eq!(components(&st, line[2], &mut Budget::new()), Ok(expected));
    let mut st = bare();
    let ring = chain(&mut st, 19_999);
    numbered_import(&mut st, 60_000, ring[19_999], ring[0]);
    let packages: Box<[Uuid]> = (0..20_000).map(level).collect();
    assert_eq!(components(&st, ring[0], &mut Budget::new()), Ok(vec![Component { packages, cyclic: true }]));
    assert_eq!(members(&st, ring[0], &mut Budget::new()), Ok(nothing()));
}

type S = archforge_engine::Session<Store, archforge_diagram::ProjectView>;

fn counted(start: u64) -> Store {
    let mut n = start;
    with_ids(Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    }))
}

fn over(st: Store) -> S {
    let view = archforge_diagram::ProjectView::new(archforge_uml::ALONE);
    archforge_engine::Session::with_view(archforge_uml::registry().unwrap(), st, 1, archforge_engine::Options::default(), view)
}

fn run(s: &mut S, cmd: &str, mut p: serde_json::Value) -> String {
    if cmd.starts_with("uml.package-import.") {
        let at = s.token();
        p["expected_revision"] = serde_json::json!({ "history": at.history, "revision": at.revision });
    }
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn import_by_command(s: &mut S, importing: &str, imported: &str, visibility: &str) -> String {
    let p = serde_json::json!({ "importing_package": importing, "imported_package": imported, "visibility": visibility });
    run(s, "uml.package-import.add", p)
}

fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

fn reopened(s: &S) -> S {
    let (tables, junctions) = tables();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = counted(1 << 32);
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    over(st)
}

fn owned_name(st: &Store, identity: Uuid) -> String {
    let name = |o: Obj| match st.get(o, named_element::NAME) {
        Ok(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    let o = st.by_uuid(identity).unwrap();
    format!("{}::{}", st.container(o).unwrap().map(|(owner, _)| name(owner)).unwrap_or_default(), name(o))
}

fn held(s: &S, ns: &str) -> Vec<String> {
    let st = s.doc();
    let found = members(st, st.by_uuid(Uuid::parse(ns).unwrap()).unwrap(), &mut Budget::new()).unwrap();
    let mut out: Vec<String> = found
        .admitted
        .iter()
        .map(|m| {
            let onward = if m.public { "public" } else { "private" };
            format!("+ {} {:?} as {} {onward} by {}", owned_name(st, m.identity), m.origin, m.names.join(", "), m.routes.len())
        })
        .chain(found.excluded.iter().map(|x| format!("- {}", owned_name(st, x.candidate.identity))))
        .chain(found.unresolved.iter().map(|u| format!("? {}", owned_name(st, u.candidate.identity))))
        .collect();
    out.sort();
    out
}

#[derive(Debug, PartialEq)]
struct Point {
    rows: String,
    held: Vec<Vec<String>>,
    findings: Vec<archforge_uml::findings::Finding>,
}

fn point(s: &S, ns: &[&str]) -> Point {
    let (tables, junctions) = tables();
    let at = archforge_uml::effective::Inspected::Working { history: 0, revision: 0 };
    Point {
        rows: format!("{:?}", archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap()),
        held: ns.iter().map(|n| held(s, n)).collect(),
        findings: archforge_uml::findings::collect(s.doc(), &at, archforge_uml::findings::CONTRIBUTORS),
    }
}

fn walk(s: &mut S, ns: &[&str], points: &[(Point, archforge_engine::Revision)]) {
    for (i, (was, at)) in points.iter().enumerate().rev().skip(1) {
        s.undo().unwrap();
        assert_eq!((&point(s, ns), s.token()), (was, *at), "Undo back to point {i}");
    }
    for (i, (was, at)) in points.iter().enumerate() {
        if i > 0 {
            s.redo().unwrap();
        }
        assert_eq!((&point(s, ns), s.token()), (was, *at), "Redo to point {i}");
        assert_eq!(&point(&reopened(s), ns), was, "point {i} saved and opened again");
    }
}

#[test]
fn the_import_table_holds_through_the_commands_undo_redo_and_reopening() {
    let mut st = counted(0);
    st.create(archforge_core::MODEL).unwrap();
    let mut s = over(st);
    let [shared, billing, sales, reports] =
        ["Shared", "Billing", "Sales", "Reports"].map(|n| run(&mut s, "uml.package.add", serde_json::json!({ "name": n })));
    for (package, name) in [(&shared, "Order"), (&shared, "Money"), (&billing, "Order"), (&billing, "Tax")] {
        run(&mut s, "uml.class.add", serde_json::json!({ "package": package, "name": name }));
    }
    let ns = [sales.as_str(), reports.as_str()];
    let mut points = vec![(point(&s, &ns), s.token())];
    let mut step = |s: &mut S, expected: [&[&str]; 2]| {
        let now = point(s, &ns);
        assert_eq!(now.held, expected.map(|lines| lines.iter().map(|l| l.to_string()).collect::<Vec<_>>()), "point {}", points.len());
        points.push((now, s.token()));
    };
    let (money, order, tax) =
        ("+ Shared::Money Package as Money public by", "+ Shared::Order Package as Order public by", "+ Billing::Tax Package as Tax");
    let by = |line: &str, n: u8| format!("{line} {n}");
    import_by_command(&mut s, &sales, &shared, "public");
    step(&mut s, [&[&by(money, 1), &by(order, 1)], &[]]);
    import_by_command(&mut s, &reports, &sales, "public");
    step(&mut s, [&[&by(money, 1), &by(order, 1)], &[&by(money, 1), &by(order, 1)]]);
    let access = import_by_command(&mut s, &sales, &billing, "private");
    let excluded = ["- Billing::Order", "- Shared::Order"];
    step(&mut s, [&[&format!("{tax} private by 1"), &by(money, 1), excluded[0], excluded[1]], &[&by(money, 1)]]);
    run(&mut s, "uml.package-import.set", serde_json::json!({ "relationship": access, "visibility": "public" }));
    let tax = format!("{tax} public by 1");
    step(&mut s, [&[&tax, &by(money, 1), excluded[0], excluded[1]], &[&tax, &by(money, 1)]]);
    import_by_command(&mut s, &reports, &shared, "public");
    step(&mut s, [&[&tax, &by(money, 1), excluded[0], excluded[1]], &[&tax, &by(money, 2), &by(order, 1)]]);
    run(&mut s, "uml.class.add", serde_json::json!({ "package": sales, "name": "Money" }));
    let (own, moneys) = ("+ Sales::Money Owned as Money public by 0", ["- Sales::Money", "- Shared::Money"]);
    step(&mut s, [&[&tax, own, excluded[0], moneys[1], excluded[1]], &[&tax, &by(order, 1), moneys[0], moneys[1]]]);
    s.execute("element.remove", &serde_json::json!({ "ids": [access] })).unwrap();
    step(&mut s, [&[own, &by(order, 1), moneys[1]], &[&by(order, 2), moneys[0], moneys[1]]]);
    s.execute("element.remove", &serde_json::json!({ "ids": [shared] })).unwrap();
    step(&mut s, [&[own], &["+ Sales::Money Package as Money public by 1"]]);
    walk(&mut s, &ns, &points);
}

fn packages_by_command<const N: usize>(names: [&str; N]) -> (S, [String; N]) {
    let mut st = counted(0);
    st.create(archforge_core::MODEL).unwrap();
    let mut s = over(st);
    let ids = names.map(|n| run(&mut s, "uml.package.add", serde_json::json!({ "name": n })));
    (s, ids)
}

fn rules(p: &Point) -> Vec<&'static str> {
    let mut rules: Vec<&'static str> = p.findings.iter().map(|f| f.rule).collect();
    rules.dedup();
    rules
}

#[test]
fn a_cycle_authored_through_the_commands_converges_or_stays_unresolved_through_undo_and_reopening() {
    let (mut s, [a, b, c, d]) = packages_by_command(["A", "B", "C", "D"]);
    for package in [&c, &d] {
        run(&mut s, "uml.class.add", serde_json::json!({ "package": package, "name": "Order" }));
    }
    for (importing, imported) in [(&a, &c), (&a, &b), (&b, &a)] {
        import_by_command(&mut s, importing, imported, "public");
    }
    let ns = [a.as_str(), b.as_str()];
    let settled = (point(&s, &ns), s.token());
    let one = |n: u8| vec![format!("+ C::Order Package as Order public by {n}")];
    assert_eq!(settled.0.held, [one(2), one(1)], "A by C and by B, B by A");
    assert_eq!(rules(&settled.0), Vec::<&str>::new(), "a cycle that settles has no finding");
    import_by_command(&mut s, &b, &d, "public");
    let open = (point(&s, &ns), s.token());
    let both = vec!["? C::Order".to_string(), "? D::Order".to_string()];
    assert_eq!(open.0.held, [both.clone(), both], "neither Order picked");
    assert_eq!(rules(&open.0), ["ns.unresolved"]);
    assert_eq!(open.0.findings.len(), 4, "each Order in A and in B");
    walk(&mut s, &ns, &[settled, open]);
}

#[test]
fn element_import_precedence_holds_over_an_import_made_by_command_through_undo_and_reopening() {
    let mut st = counted(0);
    st.create(archforge_core::MODEL).unwrap();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    package(&mut st, 3, "Reports");
    let model = st.alive().find(|o| st.class_of(*o).unwrap() == archforge_core::MODEL).unwrap();
    for p in [shared, sales, obj(&st, 3)] {
        st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
    }
    let (money, rate) = (class_in(&mut st, 10, "Money", shared, true), class_in(&mut st, 11, "Rate", shared, true));
    element_import(&mut st, 20, sales, money, None, false);
    element_import(&mut st, 21, sales, rate, Some("Fx"), true);
    element_import(&mut st, 22, sales, rate, Some("Quote"), false);
    let mut s = over(st);
    let [shared, sales, reports] = [1, 2, 3].map(|n| id(n).to_string());
    let ns = [sales.as_str(), reports.as_str()];
    let explicit = ["+ Shared::Money Explicit as Money private by 1", "+ Shared::Rate Explicit as Fx, Quote public by 2"].map(String::from);
    let mut points = vec![(point(&s, &ns), s.token())];
    assert_eq!(points[0].0.held, [explicit.to_vec(), vec![]]);
    import_by_command(&mut s, &sales, &shared, "public");
    points.push((point(&s, &ns), s.token()));
    assert_eq!(points[1].0.held, [explicit.to_vec(), vec![]], "the package route adds nothing to an explicitly imported identity");
    import_by_command(&mut s, &reports, &sales, "public");
    points.push((point(&s, &ns), s.token()));
    assert_eq!(points[2].0.held, [explicit.to_vec(), vec!["+ Shared::Rate Package as Fx, Quote public by 1".to_string()]]);
    walk(&mut s, &ns, &points);
}
