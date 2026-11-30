//! Import candidates (AR-594) over models built through the store, since ElementImport has no
//! authoring command: an only-private ElementImport overrides a public package route (UML-I3); a
//! public and a private alias keep both names on one public identity (UML-I3); one identity reached
//! twice is one record with both routes (UML-I1), and a private member of the imported package is
//! never offered; an owned member keeps its own name and visibility; an import without its target
//! imports nothing; the traversal limits and the work budget.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{RouteEdge, RouteKind};
use archforge_uml::imports::{Candidate, CandidatesError, ImportRoute, Origin, candidates};
use archforge_uml::limits::{Budget, LimitReached, MAX_DEPTH, MAX_WORK, Resource, depth};
use archforge_uml::{
    CLASS, ELEMENT_IMPORT, PACKAGE, PACKAGE_IMPORT, PROPERTY, VisibilityKind, class, element_import, named_element, namespace, package,
    package_import, packageable_element,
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
    let c = st.create_with_uuid(CLASS, id(n)).unwrap();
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

/// Every owned member, import and offered member costs one unit of the request's budget: four
/// steps fit in the last four units and are refused in the last three.
#[test]
fn finding_candidates_spends_one_unit_a_step_from_the_requests_budget() {
    let mut st = bare();
    let (shared, sales) = (package(&mut st, 1, "Shared"), package(&mut st, 2, "Sales"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    class_in(&mut st, 11, "Order", sales, true);
    element_import(&mut st, 21, sales, money, None, true);
    package_import(&mut st, 20, sales, shared, true);
    // The owned member, the ElementImport, the package import and the member it offers: four steps.
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - 4).unwrap();
    assert!(candidates(&st, sales, &mut budget).is_ok());
    assert_eq!(budget.spent(), MAX_WORK);
    let mut short = Budget::new();
    short.spend(MAX_WORK - 3).unwrap();
    let reached = LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK };
    assert_eq!(candidates(&st, sales, &mut short), Err(CandidatesError::Limit(reached)));
}
