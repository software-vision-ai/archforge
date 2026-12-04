//! A package's own scope as an effective result (AR-647, Decision 14): Sales owns Order and Invoice
//! and its overview shows only Order, and the result has both, with Order's attribute; two diagrams
//! of Sales give equal results; an element of another branch shown on Sales's diagram, and the names
//! around Sales, do not widen it; a nested package stays one record; the paths stay those of the
//! snapshot after Sales is renamed in the live model; the model, its revision and its history are
//! unchanged. Over stores built directly: nested classifiers at the depth cap and one past it;
//! the budget at its cap and one below it, and a cancel; relationships and an association's own
//! ends left out, an association class kept; the same result in whatever order elements are
//! stored; unnamed elements by their UUIDs in paths; a context naming no package.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use archforge_diagram::ProjectView;
use archforge_engine::{Options, Session};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Store, Uuid, Value};
use archforge_uml::effective::{EffectiveResult, Inspected, LocalKey, Origins, ResolveError, ResultContext, Role, resolve};
use archforge_uml::limits::{Budget, LimitReached, Limits, MAX_DEPTH, Resource, Stopped};
use archforge_uml::{
    ALONE, ASSOCIATION, ASSOCIATION_CLASS, CLASS, INSTANCE_SPECIFICATION, PACKAGE, PROPERTY, STRUCTURE_DIAGRAM, association, class, named_element,
    package, registry,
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

/// The names of `records`.
fn names(records: &[archforge_uml::effective::Record]) -> Vec<&str> {
    records.iter().map(|r| &*r.name).collect()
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
    let path = &*result.header.path;
    assert!(path.ends_with("::Sales"), "the package's path from the top: {path}");
    let mut elements = names(&result.elements);
    elements.sort_unstable();
    assert_eq!(elements, ["Invoice", "Order"], "Invoice is in the package, though not on its overview");
    let local = Origins { local: true, ..Origins::default() };
    assert!(result.elements.iter().all(|e| *e.path == *path && e.origins == local));
    let order = result.elements.iter().find(|e| &*e.name == "Order").unwrap();
    assert_eq!(*order.key, LocalKey::new(Role::Element, CLASS, None, [Uuid::parse(&sc.order).unwrap()]));
    let [id] = result.members.as_slice() else { panic!("Order's one attribute: {:?}", result.members) };
    assert_eq!((&*id.name, &*id.path, id.origins), ("id", &*format!("{path}::Order"), local));
    assert_eq!(*id.key, LocalKey::new(Role::Member, PROPERTY, Some(Arc::clone(&order.key)), [Uuid::parse(&sc.attribute).unwrap()]));
    let contributions = &result.provenance.contributions;
    assert_eq!(contributions.len(), 3, "one local contribution a record");
    assert!(contributions.iter().all(|c| c.source.route.is_none() && c.source.package == result.header.context.package));
    let invoice = contributions.iter().find(|c| c.source.source == Uuid::parse(&sc.invoice).unwrap()).unwrap();
    assert_eq!(&*invoice.source.path, format!("{path}::Invoice"), "a source's own path");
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
    let nested = result.elements.iter().find(|e| &*e.name == "Orders").unwrap();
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
    assert!(result.header.path.ends_with("::Sales"));
    assert!(result.elements.iter().chain(&result.members).all(|r| r.path.contains("::Sales")));
    assert!(result.provenance.contributions.iter().all(|c| c.source.path.contains("::Sales::")));
    assert_eq!(resolve(&copy, &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap(), result);
    let live = resolve(s.doc(), &ctx, &Limits::DESIGN, &mut Budget::new()).unwrap();
    assert!(live.header.path.ends_with("::Trade"), "the live model has the new name: {}", live.header.path);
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
    assert_eq!(&*deepest.name, "C256");
    assert_eq!(std::iter::successors(Some(&deepest.key), |k| k.parent()).count(), 256, "each under the one holding it");
    assert!(deepest.path.starts_with("P::C1::C2::") && deepest.path.ends_with("::C255"));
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

/// Resolving spends a unit for each level of the package's path and each element read; a budget
/// with exactly that much succeeds, one unit less fails naming the work, the units attempted and
/// the cap, and a cancelled request stops as cancelled, which is no limit.
#[test]
fn the_budget_at_its_cap_and_a_cancel_are_reported() {
    let st = wide(255);
    let mut budget = Budget::new();
    resolve(&st, &at(1), &Limits::DESIGN, &mut budget).unwrap();
    assert_eq!(budget.spent(), 256, "the path's one level and 255 elements");
    let (idle, cancelled) = (AtomicBool::new(false), AtomicBool::new(true));
    let exact = Limits { work: 256, ..Limits::DESIGN };
    let mut budget = Budget::cancellable(&exact, &idle);
    assert!(resolve(&st, &at(1), &exact, &mut budget).is_ok());
    assert_eq!(budget.spent(), 256);
    let short = Limits { work: 255, ..Limits::DESIGN };
    let refused = resolve(&st, &at(1), &short, &mut Budget::cancellable(&short, &idle));
    assert_eq!(refused, Err(ResolveError::Stopped(Stopped::Limit(LimitReached { resource: Resource::Work, attempted: 256, cap: 255 }))));
    let stopped = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::cancellable(&Limits::DESIGN, &cancelled));
    assert_eq!(stopped, Err(ResolveError::Stopped(Stopped::Cancelled)));
}

/// An association and a non-namespace element in the package: the association and its own end are
/// left to the relationships, the instance is an element with no members; an association class is
/// an element with its attribute as a member, its own end left out.
#[test]
fn relationships_and_their_ends_are_left_out() {
    let mut st = store(3000);
    let p = package_in(&mut st, 1, "P");
    let link = element(&mut st, ASSOCIATION, Some(2), "", p, package::PACKAGED_ELEMENT);
    element(&mut st, PROPERTY, Some(3), "end", link, association::OWNED_END);
    element(&mut st, INSTANCE_SPECIFICATION, Some(4), "anOrder", p, package::PACKAGED_ELEMENT);
    let held = element(&mut st, ASSOCIATION_CLASS, Some(5), "Holding", p, package::PACKAGED_ELEMENT);
    element(&mut st, PROPERTY, Some(6), "since", held, class::OWNED_ATTRIBUTE);
    element(&mut st, PROPERTY, Some(7), "holder", held, association::OWNED_END);
    let result = resolve(&st, &at(1), &Limits::DESIGN, &mut Budget::new()).unwrap();
    assert_eq!(names(&result.elements), ["anOrder", "Holding"]);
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
    assert_eq!(&*forward.elements[1].name, "");
    assert_eq!(&*forward.members[1].path, format!("P::{}", id(9)));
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
