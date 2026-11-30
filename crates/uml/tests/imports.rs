//! Import candidates (AR-594) over models built through the store, since ElementImport has no
//! authoring command: an only-private ElementImport overrides a public package route (UML-I3); a
//! public and a private alias keep both names on one public identity (UML-I3); one identity reached
//! twice is one record with both routes (UML-I1), and a private member of the imported package is
//! never offered; an owned member keeps its own name and visibility; an import without its target
//! imports nothing; the traversal limits and the work budget.
//!
//! Admission (AR-595): a lone imported Order is admitted (UML-I1); two distinct Orders are both
//! excluded, also by an alias; an owned member shadows an imported one; what a namespace passes on
//! (UML-I2); metaclass conformance in either direction decides distinguishability.
//!
//! Transitive routes (AR-596): the Sales/Reports fixture, where what Sales excludes reaches no one
//! downstream; the same answer and the same work in the reversed discovery order; removing B's
//! route restores A::Order downstream; an import cycle is refused; the depth limit on a chain.
//!
//! Components (AR-597): A and B importing each other are one cyclic component, as is a package
//! importing itself; a longer cycle is one component however it is entered; an acyclic graph is
//! one component a package, deepest first; the same components in the reversed discovery order;
//! a chain at the depth cap and a long cycle are decomposed without running out of stack.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{RouteEdge, RouteKind};
use archforge_uml::imports::{Candidate, CandidatesError, Component, Excluded, ImportRoute, Members, Origin, candidates, components, members};
use archforge_uml::limits::{Budget, LimitReached, MAX_DEPTH, MAX_WORK, Resource, depth};
use archforge_uml::{
    ASSOCIATION_CLASS, CLASS, ELEMENT_IMPORT, INTERFACE, PACKAGE, PACKAGE_IMPORT, PROPERTY, VisibilityKind, class, element_import, named_element,
    namespace, package, package_import, packageable_element,
};

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// An empty store of the core, the diagrams and UML.
fn bare() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

/// The visibility `public` or private as stored.
fn visibility(public: bool) -> Value {
    Value::Enum(if public { VisibilityKind::Public } else { VisibilityKind::Private }.index())
}

/// A package `[n; 16]` named `name`.
fn package(st: &mut Store, n: u8, name: &str) -> Obj {
    let p = st.create_with_uuid(PACKAGE, id(n)).unwrap();
    st.set(p, named_element::NAME, Value::str(name)).unwrap();
    p
}

/// A class `[n; 16]` named `name` in `owner`, with the visibility `public` or private.
fn class_in(st: &mut Store, n: u8, name: &str, owner: Obj, public: bool) -> Obj {
    classifier_in(st, CLASS, n, name, owner, public)
}

/// A classifier of the metaclass `kind`, `[n; 16]`, named `name` in `owner`, with the visibility
/// `public` or private.
fn classifier_in(st: &mut Store, kind: ClassId, n: u8, name: &str, owner: Obj, public: bool) -> Obj {
    let c = st.create_with_uuid(kind, id(n)).unwrap();
    st.set(c, named_element::NAME, Value::str(name)).unwrap();
    st.set(c, packageable_element::VISIBILITY, visibility(public)).unwrap();
    st.push(owner, package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
    c
}

/// An ElementImport `[n; 16]` of `element` held by `ns`, with `alias` when given.
fn element_import(st: &mut Store, n: u8, ns: Obj, element: Obj, alias: Option<&str>, public: bool) {
    let i = st.create_with_uuid(ELEMENT_IMPORT, id(n)).unwrap();
    st.set(i, element_import::IMPORTED_ELEMENT, Value::Ref(element)).unwrap();
    if let Some(alias) = alias {
        st.set(i, element_import::ALIAS, Value::str(alias)).unwrap();
    }
    st.set(i, element_import::VISIBILITY, visibility(public)).unwrap();
    st.push(ns, namespace::ELEMENT_IMPORT, Value::Ref(i)).unwrap();
}

/// A package import `[n; 16]` of `imported` held by `ns`.
fn package_import(st: &mut Store, n: u8, ns: Obj, imported: Obj, public: bool) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, id(n)).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, visibility(public)).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

/// The route by the import `[n; 16]` from the namespace `[from; 16]` to `[to; 16]`.
fn route(n: u8, from: u8, to: u8, public: bool) -> ImportRoute {
    ImportRoute { relationship: id(n), from: id(from), to: id(to), public }
}

/// The candidate `[n; 16]`.
fn candidate(n: u8, origin: Origin, names: &[&str], public: bool, routes: &[ImportRoute]) -> Candidate {
    Candidate { identity: id(n), origin, names: names.iter().map(|s| Box::from(*s)).collect(), public, routes: routes.into() }
}

/// The candidates of `ns` on a fresh budget.
fn of(st: &Store, ns: Obj) -> Vec<Candidate> {
    candidates(st, ns, &mut Budget::new()).unwrap()
}

/// The members of `ns` on a fresh budget.
fn members_of(st: &Store, ns: Obj) -> Members {
    members(st, ns, &mut Budget::new()).unwrap()
}

/// The identities of the members `ns` makes visible onward.
fn visible(st: &Store, ns: Obj) -> Vec<Uuid> {
    members_of(st, ns).visible_members().map(|member| member.identity).collect()
}

/// The candidate `candidate` excluded by the identities `[n; 16]` of `colliding` and `shadowing`.
fn excluded(candidate: Candidate, colliding: &[u8], shadowing: &[u8]) -> Excluded {
    Excluded { candidate, colliding: colliding.iter().copied().map(id).collect(), shadowing: shadowing.iter().copied().map(id).collect() }
}

/// UML-I3: Sales imports Shared publicly and Money privately by an ElementImport; Money is one
/// private candidate by that import alone, under its own name, as the empty alias leaves it.
#[test]
fn an_only_private_element_import_overrides_a_public_package_route() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    package_import(&mut st, 20, sales, shared, true);
    // An empty alias is no alias: the element's own name stands.
    element_import(&mut st, 21, sales, money, Some(""), false);
    let explicit = route(21, 2, 10, false);
    assert_eq!(of(&st, sales), [candidate(10, Origin::Explicit, &["Money"], false, &[explicit])]);
    assert_eq!(explicit.edge(), RouteEdge { relationship: id(21), kind: RouteKind::Import, from: id(2), to: id(10) });
}

/// UML-I3: a public alias Cash and a private alias Amount for Money are two names of one public
/// candidate, with no route by the package import and no name Money.
#[test]
fn a_public_and_a_private_alias_are_two_names_of_one_public_identity() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    package_import(&mut st, 20, sales, shared, true);
    element_import(&mut st, 21, sales, money, Some("Cash"), true);
    element_import(&mut st, 22, sales, money, Some("Amount"), false);
    // No second identity, and no route by the original name "Money".
    let routes = [route(21, 2, 10, true), route(22, 2, 10, false)];
    assert_eq!(of(&st, sales), [candidate(10, Origin::Explicit, &["Amount", "Cash"], true, &routes)]);
}

/// UML-I1: two imports of Shared, one public and one private, offer each public member once, public,
/// with both routes; the private Secret is not offered.
#[test]
fn one_identity_reached_twice_is_one_record_with_both_routes() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    class_in(&mut st, 11, "Order", shared, true);
    class_in(&mut st, 10, "Money", shared, true);
    // A private member of the imported package is never offered.
    class_in(&mut st, 12, "Secret", shared, false);
    package_import(&mut st, 21, sales, shared, false);
    package_import(&mut st, 20, sales, shared, true);
    let routes = [route(20, 2, 1, true), route(21, 2, 1, false)];
    let expected = [candidate(10, Origin::Package, &["Money"], true, &routes), candidate(11, Origin::Package, &["Order"], true, &routes)];
    assert_eq!(of(&st, sales), expected);
}

/// An owned private Order keeps its name and visibility over an ElementImport of it; an attribute
/// of a class is read as a named element; imports without targets bring nothing.
#[test]
fn an_owned_member_keeps_its_own_name_and_visibility() {
    let mut st = bare();
    let sales = package(&mut st, 2, "Sales");
    let order = class_in(&mut st, 10, "Order", sales, false);
    element_import(&mut st, 21, sales, order, Some("Purchase"), true);
    // Stored imports without their targets import nothing.
    for (n, class, prop) in [(22, ELEMENT_IMPORT, namespace::ELEMENT_IMPORT), (23, PACKAGE_IMPORT, namespace::PACKAGE_IMPORT)] {
        let empty = st.create_with_uuid(class, id(n)).unwrap();
        st.push(sales, prop, Value::Ref(empty)).unwrap();
    }
    assert_eq!(of(&st, sales), [candidate(10, Origin::Owned, &["Order"], false, &[])]);
    // A member of another kind of namespace reads its visibility as a named element.
    let total = st.create_with_uuid(PROPERTY, id(11)).unwrap();
    st.set(total, named_element::NAME, Value::str("total")).unwrap();
    st.push(order, class::OWNED_ATTRIBUTE, Value::Ref(total)).unwrap();
    assert_eq!(of(&st, order), [candidate(11, Origin::Owned, &["total"], true, &[])]);
}

/// The limits are 256 levels and 2,000,000 units; each cap is still within it, one past is refused
/// with the resource, the value attempted and the cap, and a refused spending spends nothing.
#[test]
fn the_limits_are_named_once_and_reached_past_their_caps() {
    assert_eq!((MAX_DEPTH, MAX_WORK), (256, 2_000_000));
    assert_eq!(depth(MAX_DEPTH), Ok(()));
    assert_eq!(depth(MAX_DEPTH + 1), Err(LimitReached { resource: Resource::Depth, attempted: 257, cap: 256 }));
    let mut budget = Budget::default();
    assert_eq!((budget.spend(MAX_WORK - 1), budget.spend(1), budget.spent()), (Ok(()), Ok(()), MAX_WORK));
    // A refused spending spends nothing.
    assert_eq!(budget.spend(1), Err(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK }));
    assert_eq!(budget.spent(), MAX_WORK);
}

/// Every owned member, import and offered member costs one unit of the request's budget, those of
/// the imported Shared included: five steps fit in the last five units and are refused in the last
/// four.
#[test]
fn finding_candidates_spends_one_unit_a_step_from_the_requests_budget() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    class_in(&mut st, 11, "Order", sales, true);
    element_import(&mut st, 21, sales, money, None, true);
    package_import(&mut st, 20, sales, shared, true);
    // The owned member, the ElementImport, the package import, Shared's owned Money and the member
    // Shared offers: five steps.
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - 5).unwrap();
    assert!(candidates(&st, sales, &mut budget).is_ok());
    assert_eq!(budget.spent(), MAX_WORK);
    let mut short = Budget::new();
    short.spend(MAX_WORK - 4).unwrap();
    let reached = LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK };
    assert_eq!(candidates(&st, sales, &mut short), Err(CandidatesError::Limit(reached)));
}

/// UML-I1: a lone public Order imported from Shared is not compared with itself; it is admitted
/// and passed on.
#[test]
fn a_lone_imported_order_is_admitted() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    class_in(&mut st, 10, "Order", shared, true);
    package_import(&mut st, 20, sales, shared, true);
    let order = candidate(10, Origin::Package, &["Order"], true, &[route(20, 2, 1, true)]);
    assert_eq!(members_of(&st, sales), Members { admitted: [order].into(), excluded: [].into() });
    assert_eq!(visible(&st, sales), [id(10)]);
}

/// UML-I1: A::Order and B::Order are distinct identities Sales cannot tell apart, so both are
/// excluded and neither is passed on; so are C::Purchase, imported by the alias Order, and its
/// colliders. Their names stay what the imports give them; A::Money is admitted.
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
    assert_eq!(found, Members { admitted: [money].into(), excluded: [a_order, b_order].into() });
    assert_eq!(visible(&st, sales), [id(12)]);
    // An excluded identity keeps its names; an identity no import reaches has none.
    assert_eq!((found.names_of_member(id(10)), found.names_of_member(id(12))), (&[Box::from("Order")][..], &[Box::from("Money")][..]));
    assert!(found.names_of_member(id(3)).is_empty());
    // Any one alias is enough to collide: C::Purchase, imported as Order and Purchase, excludes
    // both Orders and is excluded by them.
    let c = package(&mut st, 4, "C");
    let purchase = class_in(&mut st, 13, "Purchase", c, true);
    element_import(&mut st, 22, sales, purchase, Some("Order"), true);
    element_import(&mut st, 23, sales, purchase, None, true);
    let found = members_of(&st, sales);
    let out: Vec<_> = found.excluded.iter().map(|out| (out.candidate.identity, &*out.colliding)).collect();
    assert_eq!(out, [(id(10), &[id(11), id(13)][..]), (id(11), &[id(10), id(13)][..]), (id(13), &[id(10), id(11)][..])]);
    assert_eq!(found.names_of_member(id(13)), [Box::from("Order"), Box::from("Purchase")]);
}

/// An owned Sales::Order shadows the imported Shared::Order, and an owned Money the imported one,
/// whichever identity sorts first; the owned ones stay. Two owned Invoices are both members.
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
    assert_eq!(members_of(&st, sales), Members { admitted: admitted.into(), excluded: [order, money].into() });
    // The owned Order is passed on, the imported one is not; private owned members stay here.
    assert_eq!(visible(&st, sales), [id(5), id(12)]);
}

/// UML-I2: a private Secret never leaks through a public import, a public Money does; a private
/// import admits Money but passes it on to no one.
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

/// UML-I2: Sales imports Shared privately and Other publicly; the public import passes on Other's
/// Total and not Shared's Money, which Sales reaches only by the private route.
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

/// Distinguishability is UML's: an AssociationClass conforms to a Class, so an Order of each clashes
/// whichever sorts first, as does a Line of each; an Interface Order conforms to neither and is
/// admitted beside them.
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

/// Admission spends one unit for each comparison it makes, after the candidates' own steps: X, Y
/// and Z, each imported as Cash and as Amount, cost six steps, and their three pairs are compared
/// once for each of the two names, six units; the result is the same as for one name.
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
    // One unit short, the last comparison is refused.
    let mut short = Budget::new();
    short.spend(MAX_WORK - 11).unwrap();
    let reached = LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK };
    assert_eq!(members(&st, sales, &mut short), Err(CandidatesError::Limit(reached)));
}

/// The object `[n; 16]` of `st`.
fn obj(st: &Store, n: u8) -> Obj {
    st.by_uuid(id(n)).unwrap()
}

/// The Sales/Reports fixture (design, the import acceptance examples): A::Order and B::Order are
/// distinct, A::Money is alone; Sales imports A and B publicly and Ledger, with its Total,
/// privately; Reports imports Sales publicly; Billing imports Sales and Reports publicly. With
/// `reversed`, every object is created and every import stored in the opposite order. Returns
/// Sales, Reports and Billing.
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

/// The identities admitted in `ns` and those excluded.
fn split(st: &Store, ns: Obj) -> (Vec<Uuid>, Vec<Uuid>) {
    let found = members_of(st, ns);
    (found.admitted.iter().map(|m| m.identity).collect(), found.excluded.iter().map(|out| out.candidate.identity).collect())
}

/// Sales excludes both indistinguishable Orders and admits Money and, privately, Total; Reports
/// retains neither Order through Sales, nor Total, and holds Money by its own import; Billing
/// reaches Money through Sales and through Reports, one member with both routes.
#[test]
fn sales_excludes_both_orders_and_reports_retains_neither() {
    let (st, [sales, reports, billing]) = sales_and_reports(false);
    assert_eq!(split(&st, sales), (vec![id(12), id(13)], vec![id(10), id(11)]));
    assert_eq!(visible(&st, sales), [id(12)]);
    let money = |routes: &[ImportRoute]| candidate(12, Origin::Package, &["Money"], true, routes);
    let in_reports = members_of(&st, reports);
    assert_eq!(in_reports, Members { admitted: [money(&[route(23, 4, 3, true)])].into(), excluded: [].into() });
    assert!(in_reports.names_of_member(id(10)).is_empty() && in_reports.names_of_member(id(11)).is_empty());
    let in_billing = Members { admitted: [money(&[route(24, 5, 3, true), route(25, 5, 4, true)])].into(), excluded: [].into() };
    assert_eq!(members_of(&st, billing), in_billing);
}

/// The reversed discovery order gives the same members in every namespace for the same work:
/// each package is resolved once, however many routes reach it.
#[test]
fn reversing_the_discovery_order_changes_nothing() {
    let (forward, [sales, reports, billing]) = sales_and_reports(false);
    let (reversed, [r_sales, r_reports, r_billing]) = sales_and_reports(true);
    for (ns, r_ns) in [(sales, r_sales), (reports, r_reports), (billing, r_billing)] {
        assert_eq!(members_of(&forward, ns), members_of(&reversed, r_ns));
    }
    let (mut budget, mut r_budget) = (Budget::new(), Budget::new());
    assert_eq!(members(&forward, billing, &mut budget), members(&reversed, r_billing, &mut r_budget));
    // Billing's and Sales's imports and A's, B's and Ledger's members are read once each, as are
    // the members passed on, and Sales compares its two Orders once.
    assert_eq!((budget.spent(), r_budget.spent()), (18, 18));
}

/// Removing B's route restores A::Order in Sales and in every namespace downstream of it.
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

/// An import cycle is refused rather than answered in the order it was walked: A and B import
/// each other, Sales imports A, and C imports itself. Meeting a resolved package again is no
/// cycle: Top imports D, which imports E and F, and E imports F.
#[test]
fn an_import_cycle_is_refused() {
    let mut st = bare();
    let (a, b, sales, c) = (package(&mut st, 1, "A"), package(&mut st, 2, "B"), package(&mut st, 3, "Sales"), package(&mut st, 4, "C"));
    package_import(&mut st, 20, a, b, true);
    package_import(&mut st, 21, b, a, true);
    package_import(&mut st, 22, sales, a, true);
    package_import(&mut st, 23, c, c, true);
    for ns in [a, b, sales, c] {
        assert_eq!(members(&st, ns, &mut Budget::new()), Err(CandidatesError::Cycle));
    }
    let [top, d, e, f] = [(5, "Top"), (6, "D"), (7, "E"), (8, "F")].map(|(n, name)| package(&mut st, n, name));
    class_in(&mut st, 10, "Order", f, true);
    for (n, ns, imported) in [(24, top, d), (25, d, e), (26, d, f), (27, e, f)] {
        package_import(&mut st, n, ns, imported, true);
    }
    assert_eq!(visible(&st, top), [id(10)]);
}

/// The UUID numbered `n`, for graphs too large for one byte.
fn level(n: u16) -> Uuid {
    let mut bytes = [0xEE; 16];
    bytes[..2].copy_from_slice(&n.to_be_bytes());
    Uuid(bytes)
}

/// A public package import numbered `n` of `imported` held by `ns`.
fn numbered_import(st: &mut Store, n: u16, ns: Obj, imported: Obj) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, level(n)).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, visibility(true)).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

/// Packages numbered 0 to `last`, each importing the next by an import numbered from 30,000.
fn chain(st: &mut Store, last: u16) -> Vec<Obj> {
    let chain: Vec<Obj> = (0..=last).map(|n| st.create_with_uuid(PACKAGE, level(n)).unwrap()).collect();
    for (n, pair) in (30_000..).zip(chain.windows(2)) {
        numbered_import(st, n, pair[0], pair[1]);
    }
    chain
}

/// A chain of 256 package imports is resolved; one of 257 or 258 is refused with the depth limit
/// just passed, 257, also when a namespace enters the chain in its middle first.
#[test]
fn a_chain_of_imports_deeper_than_the_depth_limit_is_refused() {
    let mut st = bare();
    let chain = chain(&mut st, 258);
    assert!(members(&st, chain[2], &mut Budget::new()).is_ok());
    let deep = Err(CandidatesError::Limit(LimitReached { resource: Resource::Depth, attempted: 257, cap: 256 }));
    // From chain[0], the imported chain[1] is already too deep.
    assert_eq!((members(&st, chain[1], &mut Budget::new()), members(&st, chain[0], &mut Budget::new())), (deep.clone(), deep));
    let side = st.create_with_uuid(PACKAGE, level(5000)).unwrap();
    numbered_import(&mut st, 5001, side, chain[128]);
    numbered_import(&mut st, 5002, side, chain[2]);
    let deep = Err(CandidatesError::Limit(LimitReached { resource: Resource::Depth, attempted: 257, cap: 256 }));
    assert_eq!(members(&st, side, &mut Budget::new()), deep);
}

/// The component of the packages `[n; 16]` of `packages`, cyclic or not.
fn component(packages: &[u8], cyclic: bool) -> Component {
    Component { packages: packages.iter().copied().map(id).collect(), cyclic }
}

/// The components `ns` reaches, on a fresh budget.
fn components_of(st: &Store, ns: Obj) -> Vec<Component> {
    components(st, ns, &mut Budget::new()).unwrap()
}

/// A and B import each other and Sales imports A: A and B are one cyclic component below Sales's,
/// entered from either; C, importing itself, is a cyclic component of its own.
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

/// A longer cycle: P imports Q, Q R, R S and S P; R also imports Leaf, and Top imports Q. With
/// `reversed`, every package is created and every import stored in the opposite order. Returns
/// Top, P and R.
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

/// The four packages of a longer cycle are one component, between Leaf, which it imports, and
/// Top, whichever of them the walk enters first; resolving any of them is refused as a cycle.
#[test]
fn a_longer_cycle_is_one_component_however_it_is_entered() {
    let (st, [top, p, r]) = longer_cycle(false);
    let cycle = component(&[1, 2, 3, 4], true);
    assert_eq!(components_of(&st, top), [component(&[5], false), cycle.clone(), component(&[6], false)]);
    assert_eq!(components_of(&st, p), [component(&[5], false), cycle.clone()]);
    assert_eq!(components_of(&st, r), [component(&[5], false), cycle]);
    for ns in [top, p, r] {
        assert_eq!(members(&st, ns, &mut Budget::new()), Err(CandidatesError::Cycle));
    }
}

/// An acyclic graph is one component a package, deepest first and then by UUID: Ledger, imported
/// only by Sales, comes before Sales, and Billing, above all, last.
#[test]
fn an_acyclic_graph_is_one_component_a_package_deepest_first() {
    let (st, [_, _, billing]) = sales_and_reports(false);
    let expected: Vec<Component> = [1, 2, 6, 3, 4, 5].map(|n| component(&[n], false)).into();
    assert_eq!(components_of(&st, billing), expected);
}

/// The reversed discovery order gives the same components, for the same work, with a cycle and
/// without one: one unit for each import read.
#[test]
fn the_components_do_not_depend_on_the_discovery_order() {
    let ((forward, [top, ..]), (reversed, [r_top, ..])) = (longer_cycle(false), longer_cycle(true));
    let (mut budget, mut r_budget) = (Budget::new(), Budget::new());
    assert_eq!(components(&forward, top, &mut budget), components(&reversed, r_top, &mut r_budget));
    assert_eq!((budget.spent(), r_budget.spent()), (6, 6));
    let ((forward, [.., billing]), (reversed, [.., r_billing])) = (sales_and_reports(false), sales_and_reports(true));
    assert_eq!(components_of(&forward, billing), components_of(&reversed, r_billing));
}

/// A chain at the depth cap is 257 components, the deepest first, and a cycle of 20,000 packages
/// is one, walked without recursion: neither runs out of stack.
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
    assert_eq!(members(&st, ring[0], &mut Budget::new()), Err(CandidatesError::Cycle));
}
