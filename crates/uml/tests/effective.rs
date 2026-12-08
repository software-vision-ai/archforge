//! A package's own scope as an effective result (AR-647, Decision 14): Sales owns Order and Invoice
//! and its overview shows only Order, and the result has both, with Order's attribute; two diagrams
//! of Sales give equal results; an element of another branch shown on Sales's diagram, and the names
//! around Sales, do not widen it; a nested package stays one record; the paths stay those of the
//! snapshot after Sales is renamed in the live model; the model, its revision and its history are
//! unchanged. Over stores built directly: nested classifiers at the depth cap and one past it;
//! the budget at its cap and one below it, and a cancel; an association's own end no member, an
//! association class kept; the same result in whatever order elements are
//! stored; unnamed elements by their UUIDs in paths; a context naming no package.
//!
//! Imports (AR-650): an imported Shared::Money with its owner's path, Imported origin, its route and
//! its attribute; two routes to one identity, one record with both; two distinct Orders both
//! excluded, as findings; the same results in the reversed order, and a private import passing
//! nothing on; a cycle that converges and one without a stable answer, which fails with no result;
//! a cancel in the import pass, and one while the findings conclude; two aliases of one identity, both names of one record; a chain
//! C→B→A whose sources page the whole route, and a diamond keeping each edge once; a source paging
//! only the edges that carry it; a private import carrying nothing onward, a route back to the
//! package resolved being none, and a budget unit for each contribution; an element import of a
//! package only ending a route; a source page charging what it reads; each finding charged.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use archforge_diagram::ProjectView;
use archforge_engine::{Options, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{
    Carriers, EffectiveResult, Inspected, LocalKey, Origins, Path, ResolveError, ResultContext, Role, RouteEdge, RouteKind, pages, resolve,
};
use archforge_uml::findings::FindingStatus;
use archforge_uml::limits::{Budget, CANCEL_EVERY, LimitReached, Limits, MAX_DEPTH, Resource, Stopped};
use archforge_uml::{
    ALONE, ASSOCIATION, ASSOCIATION_CLASS, CLASS, ELEMENT_IMPORT, INSTANCE_SPECIFICATION, PACKAGE, PACKAGE_IMPORT, PROPERTY, STRUCTURE_DIAGRAM,
    VisibilityKind, association, class, element_import, named_element, namespace, package, package_import, packageable_element, registry,
};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// An empty store of the core, the diagrams and UML, its new ids counted on from `n`.
fn store(mut n: u64) -> Store {
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

/// A session over a store holding only the project's Model.
fn session() -> S {
    let mut st = store(0);
    st.create(archforge_core::MODEL).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// Runs `cmd` and gives the id it answers with.
fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// The object under `id`.
fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// The tables and junctions of the core, the diagrams and UML.
fn tables() -> (Vec<archforge_mof::schema::Table>, Vec<archforge_mof::schema::Junction>) {
    (
        archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect(),
        archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect(),
    )
}

/// `st` as rows.
fn rows(st: &Store) -> archforge_mof::rows::Rows {
    archforge_mof::rows::snapshot(st, &tables().0, &tables().1).unwrap()
}

/// A copy of `st` restored from its rows, as the worker's snapshot is.
fn snapshot(st: &Store) -> Store {
    let mut copy = store(1 << 40);
    archforge_mof::rows::restore(&mut copy, &rows(st), &tables().0, &tables().1).unwrap();
    copy
}

/// The working context of the package `package` in project 1 at `s`'s revision.
fn context(s: &S, package: Uuid) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::from(s.token()), package }
}

/// The context of the package `[n; 16]` in project 1 at revision 1 of history 1.
fn at(n: u8) -> ResultContext {
    ResultContext { project: id(1), inspected: Inspected::Working { history: 1, revision: 1 }, package: id(n) }
}

/// The result of the package the diagram under `diagram` belongs to, over `s`'s model, with an
/// unlimited budget.
fn of_diagram(s: &S, diagram: &str) -> EffectiveResult {
    let st = s.doc();
    let package = st.get(obj(st, diagram), archforge_diagram::diagram::ELEMENT).unwrap().as_ref().unwrap();
    resolve(st, &context(s, st.uuid(package).unwrap()), &Limits::DESIGN, &mut Budget::new()).unwrap()
}

/// The names of `records`, each record's joined by `/`.
fn names(records: &[archforge_uml::effective::Record]) -> Vec<String> {
    records.iter().map(|r| r.names.join("/")).collect()
}

/// The ids of Decision 14's scene.
struct Scene {
    sales: String,
    order: String,
    invoice: String,
    payment: String,
    attribute: String,
    overview: String,
}

/// Decision 14: Sales owns Order, with its attribute id, and Invoice; its overview shows only
/// Order. Billing, another branch, owns Payment.
fn scene(s: &mut S) -> Scene {
    let sales = run(s, "uml.package.add", json!({ "name": "Sales" }));
    let billing = run(s, "uml.package.add", json!({ "name": "Billing" }));
    let order = run(s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let invoice = run(s, "uml.class.add", json!({ "package": sales, "name": "Invoice" }));
    let payment = run(s, "uml.class.add", json!({ "package": billing, "name": "Payment" }));
    let attribute = run(s, "uml.attribute.add", json!({ "class": order, "name": "id" }));
    let overview = run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": sales, "name": "Sales overview" }));
    run(s, "diagram.place", json!({ "diagram": overview, "element": order, "x": 40, "y": 60 }));
    Scene { sales, order, invoice, payment, attribute, overview }
}

/// Sales's overview shows only Order, and the result has Order and Invoice, each a local element
/// with Sales's path and one local contribution, and Order's attribute as a member under Order's
/// key; resolving reads only: the model, its revision and its history are unchanged.
#[test]
fn the_whole_package_holds_elements_its_diagram_does_not_show() {
    let mut s = session();
    let sc = scene(&mut s);
    let (before, token, len, live) = (format!("{:?}", rows(s.doc())), s.token(), s.doc().len(), s.doc().live());
    let result = of_diagram(&s, &sc.overview);
    assert_eq!((format!("{:?}", rows(s.doc())), s.token(), s.doc().len(), s.doc().live()), (before, token, len, live), "resolving changes nothing");
    assert_eq!(result.header.context, context(&s, Uuid::parse(&sc.sales).unwrap()));
    let path = result.header.path.to_string();
    assert!(path.ends_with("::Sales"), "the package's path from the top: {path}");
    let mut elements = names(&result.elements);
    elements.sort_unstable();
    assert_eq!(elements, ["Invoice", "Order"], "Invoice is in the package, though not on its overview");
    let local = Origins { local: true, ..Origins::default() };
    assert!(result.elements.iter().all(|e| e.path == result.header.path && e.origins == local));
    let order = result.elements.iter().find(|e| *e.names == [Box::from("Order")]).unwrap();
    assert_eq!(*order.key, LocalKey::new(Role::Element, CLASS, None, [Uuid::parse(&sc.order).unwrap()]));
    let [id] = result.members.as_slice() else { panic!("Order's one attribute: {:?}", result.members) };
    assert_eq!((&*id.names, id.path.to_string(), id.origins), (&[Box::from("id")][..], format!("{path}::Order"), local));
    assert_eq!(*id.key, LocalKey::new(Role::Member, PROPERTY, Some(Arc::clone(&order.key)), [Uuid::parse(&sc.attribute).unwrap()]));
    let contributions = &result.provenance.contributions;
    assert_eq!(contributions.len(), 3, "one local contribution a record");
    assert!(contributions.iter().all(|c| c.source.route.is_none() && c.source.package == result.header.context.package));
    let invoice = contributions.iter().find(|c| c.source.source == Uuid::parse(&sc.invoice).unwrap()).unwrap();
    assert_eq!(invoice.source.path.to_string(), format!("{path}::Invoice"), "a source's own path");
    assert!(result.relationships.is_empty() && result.provenance.routes.is_empty() && result.findings.is_empty());
}

/// A second diagram of Sales showing other elements gives the same result as the overview, and
/// showing Billing's Payment on the overview does not bring Payment in.
#[test]
fn diagrams_and_their_appearances_do_not_decide_the_scope() {
    let mut s = session();
    let sc = scene(&mut s);
    let first = of_diagram(&s, &sc.overview);
    let other = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": sc.sales, "name": "Invoices" }));
    run(&mut s, "diagram.place", json!({ "diagram": other, "element": sc.invoice, "x": 10, "y": 10 }));
    run(&mut s, "diagram.place", json!({ "diagram": sc.overview, "element": sc.payment, "x": 400, "y": 60 }));
    let (overview, invoices) = (of_diagram(&s, &sc.overview), of_diagram(&s, &other));
    assert_eq!(overview, invoices, "two diagrams of Sales, one result");
    assert_eq!((overview.elements, overview.members), (first.elements, first.members), "an appearance from another branch widens nothing");
}

/// A package nested in Sales is one element record, its class not in Sales's result, and the
/// class the root package owns, which unqualified lookup in Sales could find, is not either.
#[test]
fn a_nested_package_stays_one_record_and_outer_names_stay_out() {
    let mut s = session();
    let sc = scene(&mut s);
    let orders = run(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sc.sales }));
    run(&mut s, "uml.class.add", json!({ "package": orders, "name": "Line" }));
    let root = s.doc().container(obj(s.doc(), &sc.sales)).unwrap().unwrap().0;
    let root = s.doc().uuid(root).unwrap().to_string();
    run(&mut s, "uml.class.add", json!({ "package": root, "name": "Customer" }));
    let result = of_diagram(&s, &sc.overview);
    let mut elements = names(&result.elements);
    elements.sort_unstable();
    assert_eq!(elements, ["Invoice", "Order", "Orders"]);
    let nested = result.elements.iter().find(|e| *e.names == [Box::from("Orders")]).unwrap();
    assert_eq!(*nested.key, LocalKey::new(Role::Element, PACKAGE, None, [Uuid::parse(&orders).unwrap()]));
    assert_eq!(names(&result.members), ["id"]);
}

/// Resolved over a snapshot, the paths are the snapshot's: renaming Sales in the live model later
/// changes none of them, and the snapshot resolves the same again; the live model, resolved now,
/// has the new name.
#[test]
fn paths_stay_those_of_the_snapshot() {
    let mut s = session();
    let sc = scene(&mut s);
    let copy = snapshot(s.doc());
    let ctx = context(&s, Uuid::parse(&sc.sales).unwrap());
    let result = resolve(&copy, &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap();
    run(&mut s, "uml.package.rename", json!({ "package": sc.sales, "name": "Trade" }));
    let sales = |path: &Path| path.parts().iter().any(|name| &**name == "Sales");
    assert!(result.header.path.parts().last().is_some_and(|name| &**name == "Sales"));
    assert!(result.elements.iter().chain(&result.members).all(|r| sales(&r.path)));
    assert!(result.provenance.contributions.iter().all(|c| sales(&c.source.path)));
    assert_eq!(resolve(&copy, &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap(), result);
    let live = resolve(s.doc(), &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap();
    assert!(live.header.path.to_string().ends_with("::Trade"), "the live model has the new name: {}", live.header.path);
}

/// A package `[n; 16]` named `name`.
fn package_in(st: &mut Store, n: u8, name: &str) -> Obj {
    let p = st.create_with_uuid(PACKAGE, id(n)).unwrap();
    st.set(p, named_element::NAME, Value::str(name)).unwrap();
    p
}

/// An element of `kind` named `name`, `[n; 16]` when given, held by `owner` under `prop`.
fn element(st: &mut Store, kind: ClassId, n: Option<u8>, name: &str, owner: Obj, prop: archforge_mof::PropId) -> Obj {
    let e = match n {
        Some(n) => st.create_with_uuid(kind, id(n)).unwrap(),
        None => st.create(kind).unwrap(),
    };
    if !name.is_empty() {
        st.set(e, named_element::NAME, Value::str(name)).unwrap();
    }
    st.push(owner, prop, Value::Ref(e)).unwrap();
    e
}

/// The package P `[1; 16]` holding a class C1 with C2 nested in it, and so on to `levels` classes.
fn nested(levels: u64) -> Store {
    let mut st = store(1000);
    let p = package_in(&mut st, 1, "P");
    let mut holder = element(&mut st, CLASS, None, "C1", p, package::PACKAGED_ELEMENT);
    for level in 2..=levels {
        holder = element(&mut st, CLASS, None, &format!("C{level}"), holder, class::NESTED_CLASSIFIER);
    }
    st
}

/// Classifiers nested down to the depth cap are entered, each an element under the one holding
/// it, with its path; one level more fails the request, naming the depth, the level and the cap.
#[test]
fn the_depth_cap_is_entered_and_one_past_it_fails() {
    let st = nested(MAX_DEPTH);
    let result = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new()).unwrap();
    assert_eq!(result.elements.len(), 256);
    let deepest = result.elements.last().unwrap();
    assert_eq!(*deepest.names, [Box::from("C256")]);
    assert_eq!(std::iter::successors(Some(&deepest.key), |k| k.parent()).count(), 256, "each under the one holding it");
    let path = deepest.path.to_string();
    assert!(path.starts_with("P::C1::C2::") && path.ends_with("::C255"));
    let past = resolve(&nested(MAX_DEPTH + 1), &at(1), &Limits::DESIGN, &mut Budget::new());
    let limit = LimitReached { resource: Resource::Depth, attempted: 257, cap: 256 };
    assert_eq!(past, Err(ResolveError::Stopped(Stopped::Limit(limit))));
}

/// The package P `[1; 16]` with `count` classes.
fn wide(count: u8) -> Store {
    let mut st = store(2000);
    let p = package_in(&mut st, 1, "P");
    for n in 0..count {
        element(&mut st, CLASS, None, &format!("C{n}"), p, package::PACKAGED_ELEMENT);
    }
    st
}

/// A request cancelled before it is resolved stops at once, whatever the package holds: an empty
/// one reaches no 256 units of work, and its result is still never given.
#[test]
fn a_request_cancelled_before_an_empty_package_is_resolved_stops_it() {
    let cancelled = AtomicBool::new(true);
    let stopped = resolve(&wide(0), &at(1), &Limits::DESIGN, &mut Budget::cancellable(&Limits::DESIGN, &cancelled));
    assert_eq!(stopped, Err(ResolveError::Stopped(Stopped::Cancelled)));
}

/// Resolving spends a unit for each element a read reaches (the package by its UUID, its holder
/// for its path, each element it holds, read again for the relationships, and each record's source
/// by its UUID), each contribution recorded and the import pass one for each member it reads again
/// as a candidate; the keys, made once each, spend nothing more; a budget with exactly that much
/// succeeds, one unit less fails naming the work, the units attempted and the cap, and a cancelled
/// request stops as cancelled, which is no limit.
#[test]
fn the_budget_at_its_cap_and_a_cancel_are_reported() {
    let st = wide(255);
    let mut budget = Budget::new();
    resolve(&st, &at(1), &Limits::DESIGN, &mut budget).unwrap();
    let expected = 1 + 1 + 255 + 255 + 255 + 255 + 255;
    assert_eq!(
        budget.spent(),
        expected,
        "the package, its path's one level, 255 elements read twice, their 255 contributions, 255 candidates and 255 sources"
    );
    let (idle, cancelled) = (AtomicBool::new(false), AtomicBool::new(true));
    let exact = Limits { work: expected, ..Limits::DESIGN };
    let mut budget = Budget::cancellable(&exact, &idle);
    assert!(resolve(&st, &at(1), &exact, &mut budget).is_ok());
    assert_eq!(budget.spent(), expected);
    let short = Limits { work: expected - 1, ..Limits::DESIGN };
    let refused = resolve(&st, &at(1), &short, &mut Budget::cancellable(&short, &idle));
    assert_eq!(
        refused,
        Err(ResolveError::Stopped(Stopped::Limit(LimitReached { resource: Resource::Work, attempted: expected, cap: expected - 1 })))
    );
    let stopped = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::cancellable(&Limits::DESIGN, &cancelled));
    assert_eq!(stopped, Err(ResolveError::Stopped(Stopped::Cancelled)));
}

/// An association and a non-namespace element in the package: the association's own end is no
/// member, and the association, whose end has no type to draw it to, is the package's generic member
/// (398-F), keyed as a relationship; the instance is an element with no members; an association
/// class is an element with its attribute as a member, its own end left out, and not a member twice.
#[test]
fn an_associations_own_end_is_no_member() {
    let mut st = store(3000);
    let p = package_in(&mut st, 1, "P");
    let link = element(&mut st, ASSOCIATION, Some(2), "", p, package::PACKAGED_ELEMENT);
    element(&mut st, PROPERTY, Some(3), "end", link, association::OWNED_END);
    element(&mut st, INSTANCE_SPECIFICATION, Some(4), "anOrder", p, package::PACKAGED_ELEMENT);
    let held = element(&mut st, ASSOCIATION_CLASS, Some(5), "Holding", p, package::PACKAGED_ELEMENT);
    element(&mut st, PROPERTY, Some(6), "since", held, class::OWNED_ATTRIBUTE);
    element(&mut st, PROPERTY, Some(7), "holder", held, association::OWNED_END);
    let result = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new()).unwrap();
    assert_eq!(names(&result.elements), ["anOrder", "Holding", ""]);
    assert_eq!(*result.elements[2].key, LocalKey::new(Role::Relationship, ASSOCIATION, None, [id(2)]));
    assert_eq!(names(&result.members), ["since"]);
    assert_eq!(result.members[0].key.parent(), Some(&result.elements[1].key));
}

/// The same elements stored in the opposite order give the same result; an unnamed element reads
/// by its UUID in the paths, its name left empty.
#[test]
fn the_order_stored_changes_nothing_and_unnamed_elements_read_by_uuid() {
    let build = |order: &[u8]| {
        let mut st = store(4000);
        let p = package_in(&mut st, 1, "P");
        for &n in order {
            let c = element(&mut st, CLASS, Some(n), if n == 9 { "" } else { "Named" }, p, package::PACKAGED_ELEMENT);
            element(&mut st, PROPERTY, Some(n + 10), "a", c, class::OWNED_ATTRIBUTE);
        }
        resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new()).unwrap()
    };
    let (forward, backward) = (build(&[8, 9]), build(&[9, 8]));
    assert_eq!(forward, backward);
    assert_eq!(forward.elements.iter().map(|e| e.key.sources()[0]).collect::<Vec<_>>(), [id(8), id(9)], "in UUID order");
    assert!(forward.elements[1].names.is_empty(), "an unnamed element has no name");
    assert_eq!(forward.members[1].path.to_string(), format!("P::{}", id(9)));
}

/// A context naming no element, or an element that is no package, is refused with its UUID.
#[test]
fn a_context_naming_no_package_is_refused() {
    let mut st = store(5000);
    let p = package_in(&mut st, 1, "P");
    element(&mut st, CLASS, Some(2), "Order", p, package::PACKAGED_ELEMENT);
    for n in [2, 3] {
        assert_eq!(resolve(&st, &at(n), &Limits::DESIGN, &mut Budget::new()), Err(ResolveError::NoPackage(id(n))));
    }
}

/// The visibility `public` or private as stored.
fn visibility(public: bool) -> Value {
    Value::Enum(if public { VisibilityKind::Public } else { VisibilityKind::Private }.index())
}

/// A class `[n; 16]` named `name` in the package `owner`, public or private.
fn class_in(st: &mut Store, n: u8, name: &str, owner: Obj, public: bool) -> Obj {
    let c = element(st, CLASS, Some(n), name, owner, package::PACKAGED_ELEMENT);
    st.set(c, packageable_element::VISIBILITY, visibility(public)).unwrap();
    c
}

/// A package import `[n; 16]` of `imported` held by `ns`, public or private.
fn import(st: &mut Store, n: u8, ns: Obj, imported: Obj, public: bool) {
    let i = st.create_with_uuid(PACKAGE_IMPORT, id(n)).unwrap();
    st.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).unwrap();
    st.set(i, package_import::VISIBILITY, visibility(public)).unwrap();
    st.push(ns, namespace::PACKAGE_IMPORT, Value::Ref(i)).unwrap();
}

/// The result of the package `[n; 16]` of `st` with an unlimited budget.
fn of(st: &Store, n: u8) -> EffectiveResult {
    resolve(st, &at(n), &Limits::DESIGN, &mut Budget::new()).unwrap()
}

/// The route edge of the package import `[n; 16]` from `[from; 16]` to `[to; 16]`.
fn edge(n: u8, from: u8, to: u8) -> RouteEdge {
    RouteEdge { relationship: id(n), kind: RouteKind::Import, from: id(from), to: id(to) }
}

/// Sales imports Shared, whose Money has the attribute amount: Money is an imported element of
/// Sales at Shared's path, not Sales's, with Shared as its source's package, the import as its
/// route and its own path as its source's; amount follows it, imported, under Money's key.
/// Shared's public association is left to the relationships. Each step spends a unit.
#[test]
fn an_imported_member_has_its_real_owners_path_and_its_route() {
    let mut st = store(6000);
    let (sales, shared) = (package_in(&mut st, 1, "Sales"), package_in(&mut st, 2, "Shared"));
    let money = class_in(&mut st, 10, "Money", shared, true);
    element(&mut st, PROPERTY, Some(11), "amount", money, class::OWNED_ATTRIBUTE);
    let pays = element(&mut st, ASSOCIATION, Some(12), "Pays", shared, package::PACKAGED_ELEMENT);
    st.set(pays, packageable_element::VISIBILITY, visibility(true)).unwrap();
    import(&mut st, 20, sales, shared, true);
    let mut budget = Budget::new();
    let result = resolve(&st, &at(1), &Limits::DESIGN, &mut budget).unwrap();
    // Sales by its UUID and its path; its import, Shared's two members and their two offers; each
    // imported member's one edge, the two members by their UUIDs; Money's owner and the route's end,
    // Shared, by its UUID; Shared's path, Money's carrier edge and contribution, its attribute read
    // and the attribute's contribution; Money by its UUID and the one reference to it, its
    // attribute's, read for its relationships.
    assert_eq!(budget.spent(), 20);
    let imported = Origins { imported: true, ..Origins::default() };
    let [money] = result.elements.as_slice() else { panic!("Money alone: {:?}", result.elements) };
    assert_eq!(
        (names(std::slice::from_ref(money))[0].as_str(), &*money.path.to_string(), money.origins),
        ("Money", "Shared", imported),
        "the path of what really owns it"
    );
    assert_eq!(*money.key, LocalKey::new(Role::Element, CLASS, None, [id(10)]));
    let [amount] = result.members.as_slice() else { panic!("Money's attribute: {:?}", result.members) };
    assert_eq!((names(std::slice::from_ref(amount))[0].as_str(), &*amount.path.to_string(), amount.origins), ("amount", "Shared::Money", imported));
    assert_eq!(amount.key.parent(), Some(&money.key));
    let sources: Vec<_> =
        result.provenance.contributions.iter().map(|c| (c.source.source, c.source.package, c.source.route, c.source.path.to_string())).collect();
    assert_eq!(sources, [(id(10), id(2), Some(id(20)), "Shared::Money".into()), (id(11), id(2), Some(id(20)), "Shared::Money::amount".into())]);
    assert_eq!(result.provenance.routes, [edge(20, 1, 2)]);
    assert!(result.findings.is_empty() && result.header.path.to_string() == "Sales");
}

/// Sales imports Shared directly and through Hub: Money and Rate are each one record with both
/// routes, a contribution each, and each import is one route edge.
#[test]
fn two_routes_to_one_identity_give_one_record_with_both() {
    let mut st = store(7000);
    let [sales, shared, hub] = [(1, "Sales"), (2, "Shared"), (3, "Hub")].map(|(n, name)| package_in(&mut st, n, name));
    class_in(&mut st, 10, "Money", shared, true);
    class_in(&mut st, 12, "Rate", shared, true);
    import(&mut st, 20, sales, shared, true);
    import(&mut st, 21, hub, shared, true);
    import(&mut st, 23, sales, hub, true);
    let result = of(&st, 1);
    assert_eq!(names(&result.elements), ["Money", "Rate"]);
    let routes = |n| result.provenance.contributions.iter().filter(|c| c.source.source == id(n)).map(|c| c.source.route).collect::<Vec<_>>();
    assert_eq!((routes(10), routes(12)), (vec![Some(id(20)), Some(id(23))], vec![Some(id(20)), Some(id(23))]));
    assert_eq!(result.provenance.routes, [edge(20, 1, 2), edge(21, 3, 2), edge(23, 1, 3)], "each import once, Hub's onward one too");
}

/// The Sales/Reports fixture: A owns an Order and Money, B another Order, Ledger a Total; Sales
/// imports A and B publicly and Ledger privately, and Reports imports Sales. With `reversed`, every
/// object is created and every import stored in the opposite order.
fn sales_and_reports(reversed: bool) -> Store {
    let mut st = store(8000);
    let mut packages = [(1, "Sales"), (2, "Reports"), (3, "A"), (4, "B"), (5, "Ledger")];
    let mut classes = [(10, "Order", 3), (11, "Order", 4), (12, "Money", 3), (13, "Total", 5)];
    let mut imports = [(20, 1, 3, true), (21, 1, 4, true), (22, 1, 5, false), (23, 2, 1, true)];
    if reversed {
        packages.reverse();
        classes.reverse();
        imports.reverse();
    }
    for (n, name) in packages {
        package_in(&mut st, n, name);
    }
    let get = |st: &Store, n: u8| st.by_uuid(id(n)).unwrap();
    for (n, name, owner) in classes {
        let owner = get(&st, owner);
        class_in(&mut st, n, name, owner, true);
    }
    for (n, from, to, public) in imports {
        let (from, to) = (get(&st, from), get(&st, to));
        import(&mut st, n, from, to, public);
    }
    st
}

/// Sales cannot tell A's Order from B's and excludes both: no record, a finding of each with the
/// snapshot's paths, each finding charged to the budget. It admits Money and, privately, Total; Reports holds Money through Sales but
/// not Total, which the private import passes on to no one. The reversed order gives the same.
#[test]
fn two_orders_are_findings_and_a_private_import_passes_nothing_on() {
    let st = sales_and_reports(false);
    let mut budget = Budget::new();
    let sales = resolve(&st, &at(1), &Limits::DESIGN, &mut budget).unwrap();
    // 30 units for the scope, the imports and the records with their carrier edges: Sales by its
    // UUID, and for each of Money and Total its owner, the route's end by its UUID and, for the
    // relationships, the element by its UUID, beside the 23 before reads were metered; then each
    // finding a unit and each name in its paths one: Sales, A::Order, B::Order and the import
    // Sales → A, seven, for each Order; concluding reads each finding twice, as the result's own
    // and for its status, a unit each.
    assert_eq!(budget.spent(), 30 + 2 * 8 + 2 * 2);
    assert_eq!(names(&sales.elements), ["Money", "Total"]);
    let found: Vec<_> =
        sales.findings.iter().map(|f| (f.rule, f.status, f.subjects.get(1).copied(), f.paths.get(1).map(ToString::to_string))).collect();
    let diagnostic = |n, path: &str| ("ns.members-distinguishable", FindingStatus::Diagnostic, Some(id(n)), Some(path.to_string()));
    assert_eq!(found, [diagnostic(10, "A::Order"), diagnostic(11, "B::Order")]);
    assert!(sales.findings.iter().all(|f| f.inspected == sales.header.context.inspected));
    let reports = of(&st, 2);
    assert_eq!(names(&reports.elements), ["Money"], "Total stays private to Sales; no Order reaches Reports");
    assert!(reports.findings.is_empty());
    let reversed = sales_and_reports(true);
    assert_eq!((of(&reversed, 1), of(&reversed, 2)), (sales, reports), "the discovery order changes nothing");
}

/// A and B import each other and A imports Shared: the cycle converges on Shared's Order, in A by
/// both of A's imports and in B by its import of A. With C importing D and B importing C, either
/// Order could stand, so A's members have no one stable answer: the request fails, naming both
/// Orders and the cycle's packages, with no result.
#[test]
fn a_converging_cycle_resolves_and_a_conflicting_one_fails_whole() {
    let mut st = store(9000);
    let [a, b, shared] = [(1, "A"), (2, "B"), (3, "Shared")].map(|(n, name)| package_in(&mut st, n, name));
    class_in(&mut st, 10, "Order", shared, true);
    for (n, from, to) in [(20, a, shared), (21, a, b), (22, b, a)] {
        import(&mut st, n, from, to, true);
    }
    let in_a = of(&st, 1);
    assert_eq!(names(&in_a.elements), ["Order"]);
    // A route back to the package resolved is no route: A's Order does not come by A→B→A.
    assert_eq!(in_a.provenance.routes, [edge(20, 1, 3), edge(21, 1, 2)]);
    let by_route = |r: &EffectiveResult| r.provenance.contributions.iter().map(|c| (c.source.route, c.source.package)).collect::<Vec<_>>();
    assert_eq!(by_route(&in_a), [(Some(id(20)), id(3))], "no contribution by a route that returns to A");
    let in_b = of(&st, 2);
    assert_eq!((in_b.provenance.routes.as_slice(), by_route(&in_b)), ([edge(20, 1, 3), edge(22, 2, 1)].as_slice(), vec![(Some(id(22)), id(3))]));
    let paged = pages::sources(&in_a, 7, &in_a.elements[0].key, None, 100, &mut Budget::new()).unwrap();
    assert_eq!(paged.entries.iter().map(|r| r.route.clone()).collect::<Vec<_>>(), [vec![id(20)]]);
    let d = package_in(&mut st, 4, "D");
    class_in(&mut st, 11, "Order", d, true);
    import(&mut st, 23, b, d, true);
    let Err(ResolveError::UnresolvedNamespaceResolution(open)) = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new()) else {
        panic!("no stable answer, no result")
    };
    assert_eq!(open.iter().map(|u| u.candidate.identity).collect::<Vec<_>>(), [id(10), id(11)]);
    assert!(open.iter().all(|u| *u.cycles == [id(1), id(2)]));
}

/// P owns nothing and imports Q, whose 300 private classes it reads in the import pass and admits
/// none of: a cancelled request stops there as cancelled, which no other step would have seen.
#[test]
fn a_cancel_in_the_import_pass_stops_the_request() {
    let mut st = store(10_000);
    let (p, q) = (package_in(&mut st, 1, "P"), package_in(&mut st, 2, "Q"));
    for n in 0..300u16 {
        let c = element(&mut st, CLASS, None, &format!("C{n}"), q, package::PACKAGED_ELEMENT);
        st.set(c, packageable_element::VISIBILITY, visibility(false)).unwrap();
    }
    import(&mut st, 20, p, q, true);
    let (idle, cancelled) = (AtomicBool::new(false), AtomicBool::new(true));
    let mut budget = Budget::cancellable(&Limits::DESIGN, &idle);
    assert!(resolve(&st, &at(1), &Limits::DESIGN, &mut budget).unwrap().elements.is_empty());
    assert!(budget.spent() > 256, "the import pass reads past one cancel check: {}", budget.spent());
    let stopped = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::cancellable(&Limits::DESIGN, &cancelled));
    assert_eq!(stopped, Err(ResolveError::Stopped(Stopped::Cancelled)));
}

/// P imports Q1 (20), owning eleven classes C0..C10, and Q2 (21), owning thirteen C0..C12: the
/// eleven names both give are excluded, 22 findings of the imports and none of a merge, and Q2's
/// C11 and C12 admitted. Every step before the findings conclude spends 255 units, one short of a
/// cancel check; concluding reads each finding twice, as the result's own and for its status, a
/// unit each read, so a cancelled request stops there as cancelled.
#[test]
fn a_cancel_while_the_findings_conclude_stops_the_request() {
    let mut st = store(10_000);
    let (p, q1, q2) = (package_in(&mut st, 1, "P"), package_in(&mut st, 2, "Q1"), package_in(&mut st, 3, "Q2"));
    for (q, count) in [(q1, 11), (q2, 13)] {
        for n in 0..count {
            element(&mut st, CLASS, None, &format!("C{n}"), q, package::PACKAGED_ELEMENT);
        }
    }
    import(&mut st, 20, p, q1, true);
    import(&mut st, 21, p, q2, true);
    let (idle, cancelled) = (AtomicBool::new(false), AtomicBool::new(true));
    let mut budget = Budget::cancellable(&Limits::DESIGN, &idle);
    let result = resolve(&st, &at(1), &Limits::DESIGN, &mut budget).unwrap();
    assert_eq!((names(&result.elements).join(" "), result.findings.len()), ("C11 C12".into(), 22));
    let concluding = 2 * 22;
    assert_eq!(budget.spent(), 255 + concluding, "255 units before the findings conclude, then a unit for each finding read");
    assert!(budget.spent() - concluding < CANCEL_EVERY);
    let stopped = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::cancellable(&Limits::DESIGN, &cancelled));
    assert_eq!(stopped, Err(ResolveError::Stopped(Stopped::Cancelled)));
}

/// An ElementImport `[n; 16]` of `element` held by `ns` under `alias`, public or private.
fn alias(st: &mut Store, n: u8, ns: Obj, element: Obj, alias: &str, public: bool) {
    let i = st.create_with_uuid(ELEMENT_IMPORT, id(n)).unwrap();
    st.set(i, element_import::IMPORTED_ELEMENT, Value::Ref(element)).unwrap();
    st.set(i, element_import::ALIAS, Value::str(alias)).unwrap();
    st.set(i, element_import::VISIBILITY, visibility(public)).unwrap();
    st.push(ns, namespace::ELEMENT_IMPORT, Value::Ref(i)).unwrap();
}

/// A public alias A and a private alias B of one X give one record with both names, a
/// contribution by each import, whose routes end at X itself.
#[test]
fn two_aliases_of_one_identity_are_both_names_of_one_record() {
    let mut st = store(11_000);
    let (sales, shared) = (package_in(&mut st, 1, "Sales"), package_in(&mut st, 2, "Shared"));
    let x = class_in(&mut st, 10, "X", shared, true);
    alias(&mut st, 20, sales, x, "A", true);
    alias(&mut st, 21, sales, x, "B", false);
    let result = of(&st, 1);
    let [record] = result.elements.as_slice() else { panic!("one identity, one record: {:?}", result.elements) };
    assert_eq!(*record.names, [Box::from("A"), Box::from("B")]);
    let sources: Vec<_> = result.provenance.contributions.iter().map(|c| (c.source.route, c.source.package)).collect();
    assert_eq!(sources, [(Some(id(20)), id(10)), (Some(id(21)), id(10))]);
    let paged = pages::sources(&result, 7, &record.key, None, 100, &mut Budget::new()).unwrap();
    assert_eq!(paged.entries.iter().map(|r| r.route.clone()).collect::<Vec<_>>(), [vec![id(20)], vec![id(21)]]);
}

/// C imports B, which imports A, the owner of Money: Money is at A's path, and its sources page the
/// whole route C→B→A, B's onward import recorded as an edge. B also imports A's Rate by an element
/// import, which takes precedence there: Rate's route ends at Rate itself.
#[test]
fn a_chain_of_imports_pages_its_whole_route() {
    let mut st = store(12_000);
    let [c, b, a] = [(1, "C"), (2, "B"), (3, "A")].map(|(n, name)| package_in(&mut st, n, name));
    class_in(&mut st, 10, "Money", a, true);
    let rate = class_in(&mut st, 11, "Rate", a, true);
    import(&mut st, 20, c, b, true);
    import(&mut st, 21, b, a, true);
    alias(&mut st, 22, b, rate, "Rate", true);
    let result = of(&st, 1);
    let [money, rate] = result.elements.as_slice() else { panic!("Money and Rate: {:?}", result.elements) };
    assert_eq!((money.path.to_string(), rate.path.to_string()), ("A".into(), "A".into()));
    let by_alias = RouteEdge { relationship: id(22), kind: RouteKind::Import, from: id(2), to: id(11) };
    assert_eq!(result.provenance.routes, [edge(20, 1, 2), edge(21, 2, 3), by_alias]);
    let routes = |key| {
        let paged = pages::sources(&result, 7, key, None, 100, &mut Budget::new()).unwrap();
        assert!(paged.complete);
        paged.entries.iter().map(|r| (r.source.package, r.route.clone())).collect::<Vec<_>>()
    };
    assert_eq!(routes(&money.key), [(id(3), vec![id(20), id(21)])]);
    assert_eq!(routes(&rate.key), [(id(11), vec![id(20), id(22)])]);
}

/// Top imports Left and Right, which both import Base with Money and Rate: each of the four
/// imports is one edge, however many members and routes cross it, and Money's sources are the two
/// routes of the diamond.
#[test]
fn a_diamond_keeps_each_edge_once() {
    let mut st = store(13_000);
    let [top, left, right, base] = [(1, "Top"), (2, "Left"), (3, "Right"), (4, "Base")].map(|(n, name)| package_in(&mut st, n, name));
    class_in(&mut st, 10, "Money", base, true);
    class_in(&mut st, 11, "Rate", base, true);
    for (n, from, to) in [(20, top, left), (21, top, right), (22, left, base), (23, right, base)] {
        import(&mut st, n, from, to, true);
    }
    let result = of(&st, 1);
    assert_eq!(result.provenance.routes, [edge(20, 1, 2), edge(21, 1, 3), edge(22, 2, 4), edge(23, 3, 4)]);
    let money = &result.elements[0].key;
    let paged = pages::sources(&result, 7, money, None, 100, &mut Budget::new()).unwrap();
    let routes: Vec<_> = paged.entries.iter().map(|r| r.route.clone()).collect();
    assert_eq!(routes, [vec![id(20), id(22)], vec![id(21), id(23)]]);
}

/// Top imports B, which imports A (Money and Rate) and X; X imports A too but keeps Money to itself
/// by a private element import. B→A and B→X both reach A, but only B→A carries Money: Money's
/// sources page only that route, as do those of its attribute amount, and Rate, which both carry,
/// pages its two. Each element's carrying edges are counted in the result's bytes.
#[test]
fn a_source_pages_only_the_edges_that_carry_it() {
    let mut st = store(14_000);
    let [top, b, a, x] = [(1, "Top"), (2, "B"), (3, "A"), (4, "X")].map(|(n, name)| package_in(&mut st, n, name));
    let money = class_in(&mut st, 10, "Money", a, true);
    class_in(&mut st, 11, "Rate", a, true);
    element(&mut st, PROPERTY, Some(12), "amount", money, class::OWNED_ATTRIBUTE);
    for (n, from, to) in [(20, top, b), (21, b, a), (22, b, x), (23, x, a)] {
        import(&mut st, n, from, to, true);
    }
    alias(&mut st, 24, x, money, "Money", false);
    let result = of(&st, 1);
    assert_eq!(result.provenance.routes, [edge(20, 1, 2), edge(21, 2, 3), edge(22, 2, 4), edge(23, 4, 3)], "X's private import carries nothing");
    let routes = |key| {
        let paged = pages::sources(&result, 7, key, None, 100, &mut Budget::new()).unwrap();
        paged.entries.iter().map(|r| r.route.clone()).collect::<Vec<_>>()
    };
    // A page reads only the element's carrying edges, a unit each, then counts and walks: Money's
    // two edges, one counted and one walked; Rate's four, three counted and three walked.
    let spent = |n: usize| {
        let mut budget = Budget::new();
        pages::sources(&result, 7, &result.elements[n].key, None, 100, &mut budget).unwrap();
        budget.spent()
    };
    assert_eq!((spent(0), spent(1)), (4, 10));
    // A budget that cannot read Money's two edges answers no route, and never says it is complete.
    let mut short = Budget::new();
    short.spend(archforge_uml::limits::MAX_WORK - 1).unwrap();
    let cut = pages::sources(&result, 7, &result.elements[0].key, None, 100, &mut short).unwrap();
    assert_eq!((cut.entries.len(), cut.complete, cut.next.map(|c| c.offset)), (0, false, Some(0)));
    assert_eq!(routes(&result.elements[0].key), [vec![id(20), id(21)]], "Money came only by B→A");
    assert_eq!(routes(&result.members[0].key), [vec![id(20), id(21)]], "and so did its attribute");
    assert_eq!(routes(&result.elements[1].key), [vec![id(20), id(21)], vec![id(20), id(22), id(23)]]);
    let mut bare = result.clone();
    bare.provenance.carriers.clear();
    assert_eq!(result.accounted_bytes() - bare.accounted_bytes(), 2 * size_of::<Carriers>() + 6 * size_of::<usize>());
}

/// B imports A's X under a public alias P and a private alias Q, and C imports B: X reaches C only
/// through the public one, so the private import is no edge of C's result and no route of X's.
#[test]
fn a_private_import_carries_nothing_onward() {
    let mut st = store(15_000);
    let [c, b, a] = [(1, "C"), (2, "B"), (3, "A")].map(|(n, name)| package_in(&mut st, n, name));
    let x = class_in(&mut st, 10, "X", a, true);
    alias(&mut st, 20, b, x, "P", true);
    alias(&mut st, 21, b, x, "Q", false);
    import(&mut st, 22, c, b, true);
    let result = of(&st, 1);
    let public = RouteEdge { relationship: id(20), kind: RouteKind::Import, from: id(2), to: id(10) };
    assert_eq!(result.provenance.routes, [public, edge(22, 1, 2)]);
    let paged = pages::sources(&result, 7, &result.elements[0].key, None, 100, &mut Budget::new()).unwrap();
    assert_eq!(paged.entries.iter().map(|r| r.route.clone()).collect::<Vec<_>>(), [vec![id(22), id(20)]]);
}

/// R imports H, which imports the package X and B; B imports X itself by an element import, and X
/// imports A, the owner of M. X comes by R→H→B and its element import, M by R→H→X→A: the package
/// import of X never ends X's route, and the element import of X never leads on to A.
#[test]
fn an_element_import_of_a_package_only_ends_a_route() {
    let mut st = store(16_000);
    let [r, h, x, b, a] = [(1, "R"), (2, "H"), (3, "X"), (4, "B"), (5, "A")].map(|(n, name)| package_in(&mut st, n, name));
    st.set(x, packageable_element::VISIBILITY, visibility(true)).unwrap();
    class_in(&mut st, 10, "M", a, true);
    for (n, from, to) in [(20, r, h), (21, h, x), (22, h, b), (24, x, a)] {
        import(&mut st, n, from, to, true);
    }
    alias(&mut st, 23, b, x, "X", true);
    let result = of(&st, 1);
    assert_eq!(names(&result.elements), ["X", "M"]);
    let routes = |n: usize| {
        let paged = pages::sources(&result, 7, &result.elements[n].key, None, 100, &mut Budget::new()).unwrap();
        paged.entries.iter().map(|r| (r.source.package, r.route.clone())).collect::<Vec<_>>()
    };
    assert_eq!(routes(0), [(id(3), vec![id(20), id(22), id(23)])], "X by B's element import alone");
    assert_eq!(routes(1), [(id(5), vec![id(20), id(21), id(24)])], "M by the package imports alone");
}
