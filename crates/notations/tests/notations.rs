//! The project composed from its notations: every notation's metamodel, slabs and tables in one
//! store, a model of two notations rebuilt from its rows, and a second notation's diagrams,
//! removals and descriptions routed to it through the one project view.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::{Notation, OpenProblem, ProjectView};
use archforge_engine::testing::sweep_with;
use archforge_engine::{CommandError, Options};
use archforge_mof::rows::{self, Cell};
use archforge_mof::schema::{Column, Table};
use archforge_mof::{ClassId, Obj, Store, Uuid, Value};
use archforge_notations::{NOTATIONS, OpenError, Session, UnknownDiagram};
use serde_json::{Value as Json, json};

fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

/// Each notation's metamodel is in the universe, and its tables and lists are in the storage once.
#[test]
fn every_notation_joins_the_universe_and_the_tables_once() {
    let u = NOTATIONS.universe().unwrap();
    for n in NOTATIONS.parts() {
        let m = (n.metamodel)().unwrap();
        assert!(u.metamodels().any(|held| held.uri == m.uri), "{} is in the universe", n.name);
    }
    let (tables, junctions) = NOTATIONS.storage();
    assert_eq!(tables.len(), NOTATIONS.parts().map(|n| n.tables.len()).sum::<usize>());
    assert_eq!(junctions.len(), NOTATIONS.parts().map(|n| n.junctions.len()).sum::<usize>());
    let mut names = std::collections::BTreeSet::new();
    assert!(tables.iter().map(|t| t.name).chain(junctions.iter().map(|j| j.name)).all(|n| names.insert(n)), "every table once");
}

/// A model holding an ER schema and a UML class beside it, members of one Model, is written to
/// rows and comes back from them as it was.
#[test]
fn a_model_of_er_and_uml_comes_back_from_its_rows() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = s.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap();
    assert!(shop.value["id"].is_string());
    let (tables, junctions) = NOTATIONS.storage();
    let mut written = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    // A UML class in a package, a member of the same Model, beside the ER schema.
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &written, &tables, &junctions).unwrap();
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let pkg = st.create(archforge_uml::PACKAGE).unwrap();
    archforge_uml::PackageObj::set_name(&mut st, pkg, Some("sales")).unwrap();
    archforge_core::ModelObj::push_member(&mut st, model, Value::Ref(pkg)).unwrap();
    let class = st.create(archforge_uml::CLASS).unwrap();
    archforge_uml::ClassObj::set_name(&mut st, class, Some("Customer")).unwrap();
    st.push(pkg, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(class)).unwrap();
    written = rows::snapshot(&st, &tables, &junctions).unwrap();
    let back = NOTATIONS.session_from_rows(&written, ids(1 << 41)).unwrap();
    assert_eq!(rows::snapshot(back.doc(), &tables, &junctions).unwrap(), written);
    assert_eq!(
        archforge_core::name_of(back.doc(), back.doc().alive().find(|o| back.doc().class_of(*o).ok() == Some(archforge_uml::CLASS)).unwrap()),
        "Customer"
    );
}

/// AR-556: a fresh project's mixed structure diagram, a package, a class and an interface on it
/// and the class's dependency on the package drawn, saved as rows and opened again through
/// `session_from_rows`, is the same store row for row: the diagram still a structure diagram of
/// Sales, each box on it showing its element by the same id where it was placed, the line on it
/// joining the same boxes for the same dependency and drawn as it was. The real save, to a
/// project's database and back, is the app's
/// `a_project_whose_class_skill_overrides_a_project_skill_saves_and_opens_again`.
#[test]
fn a_mixed_structure_diagram_saved_as_rows_opens_again_as_the_same_store() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = id(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let order = id(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let payable = id(&mut s, "uml.interface.add", json!({ "package": sales, "name": "Payable" }));
    let d = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let shown = [&orders, &order, &payable];
    let boxes: Vec<String> =
        shown.iter().zip(0..).map(|(e, i)| id(&mut s, "diagram.place", json!({ "diagram": d, "element": e, "x": 300 * i, "y": 0 }))).collect();
    let dep = id(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": orders }));
    let connector = id(&mut s, "diagram.connect", json!({ "diagram": d, "element": dep, "source": boxes[1], "target": boxes[0] }));
    let (tables, junctions) = NOTATIONS.storage();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let back = NOTATIONS.session_from_rows(&saved, ids(1 << 40)).unwrap();
    assert_eq!(rows::snapshot(back.doc(), &tables, &junctions).unwrap(), saved, "the same store, row for row");
    let st = back.doc();
    let at = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let referred = |o: Obj, prop| uuid(st, st.get(o, prop).unwrap().as_ref().unwrap());
    assert_eq!(st.get(at(&d), archforge_diagram::diagram::KIND).unwrap().as_str(), Some(archforge_uml::STRUCTURE_DIAGRAM));
    assert_eq!(referred(at(&d), archforge_diagram::diagram::ELEMENT), sales);
    for ((b, e), x) in boxes.iter().zip(shown).zip([0.0, 300.0, 600.0]) {
        assert_eq!(&referred(at(b), archforge_diagram::node::ELEMENT), e, "the box shows the same element");
        assert_eq!(archforge_diagram::diagram_of(st, at(b)), Some(at(&d)), "on Sales's diagram still");
        let place = [archforge_diagram::node::X, archforge_diagram::node::Y].map(|p| st.get(at(b), p).unwrap());
        assert_eq!(place, [Value::Real(x), Value::Real(0.0)], "where it was placed");
    }
    let line = |st: &Store| archforge_uml::UmlNotation.line(st, st.by_uuid(Uuid::parse(&dep).unwrap()).unwrap());
    let edge = at(&connector);
    assert_eq!(archforge_diagram::diagram_of(st, edge), Some(at(&d)), "the line is on the diagram still");
    let ends = [archforge_diagram::edge::ELEMENT, archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET].map(|p| referred(edge, p));
    assert_eq!(ends, [dep.clone(), boxes[1].clone(), boxes[0].clone()], "drawing the dependency from the class's box to the package's");
    assert!(line(st).is_some_and(|l| l.dashed), "drawn dashed");
    assert_eq!(line(st), line(s.doc()), "the line drawn as it was");
}

/// What is kept of the order of lists beside them is no content: an order changed and changed back
/// leaves a mark for another branch to meet, and no difference for anyone to see. Undone, the rows
/// are those of before.
#[test]
fn an_order_changed_and_changed_back_leaves_a_mark_and_no_difference() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let order = id(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let [number, _] = ["number", "date"].map(|name| id(&mut s, "uml.attribute.add", json!({ "class": order, "name": name })));
    let (tables, junctions) = NOTATIONS.storage();
    let rows_now = |s: &Session| rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let before = rows_now(&s);
    for at in [1, 0] {
        s.execute("uml.attribute.move", &json!({ "attribute": number, "at": at })).unwrap();
    }
    let after = rows_now(&s);
    assert_ne!(after.order.marks, before.order.marks, "another branch's order would meet this one");
    for (one, other) in [(&before, &after), (&after, &before)] {
        assert!(archforge_mof::compare::compare(one, other, &tables, &junctions, usize::MAX).unwrap().is_empty());
    }
    s.undo().unwrap();
    s.undo().unwrap();
    assert_eq!(rows_now(&s), before);
}

/// Dependencies at packages saved as rows and opened again through `session_from_rows` are the
/// same store row for row, each held where it was: Sales's on Billing by Sales, Order's by its
/// package. Opened again, drawing Sales on Billing once more reuses the one there is, with no undo
/// step. A version saved before Billing was removed, opened read-only twice, each at a revision of
/// a history of its own, still lists Order's dependency on Billing and refuses to add one, while
/// the working session, where it went with Billing, lists none.
#[test]
fn package_dependencies_open_again_from_their_rows_and_an_earlier_version_keeps_its_own() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids(0)).unwrap();
    let [sales, billing] = ["Sales", "Billing"].map(|n| id(&mut s, "uml.package.add", json!({ "name": n })));
    let order = id(&mut s, "uml.class.add", json!({ "package": sales, "name": "Order" }));
    let between = id(&mut s, "uml.dependency.add", json!({ "client": sales, "supplier": billing }));
    let from_order = id(&mut s, "uml.dependency.add", json!({ "client": order, "supplier": billing, "name": "bills" }));
    let (tables, junctions) = NOTATIONS.storage();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut back = NOTATIONS.session_from_rows(&saved, ids(1 << 40)).unwrap();
    assert_eq!(rows::snapshot(back.doc(), &tables, &junctions).unwrap(), saved, "the same store, row for row");
    let owner = |s: &Session, id: &str| uuid(s.doc(), s.doc().container(s.doc().by_uuid(Uuid::parse(id).unwrap()).unwrap()).unwrap().unwrap().0);
    assert_eq!([owner(&back, &between), owner(&back, &from_order)], [sales.clone(), sales.clone()], "each held where it was");
    let label = back.undo_label().map(str::to_string);
    let again = back.execute("uml.dependency.add", &json!({ "client": sales, "supplier": billing })).unwrap().value;
    assert_eq!((again["id"].as_str(), &again["outcome"]), (Some(between.as_str()), &json!("selected")));
    assert_eq!((rows::snapshot(back.doc(), &tables, &junctions).unwrap(), back.undo_label().map(str::to_string)), (saved.clone(), label));
    let listed = |s: &mut Session| {
        let all = s.execute("uml.relationship.list", &json!({ "class": order })).unwrap().value["relationships"].as_array().unwrap().clone();
        all.iter().map(|r| (r["id"].as_str().unwrap().to_string(), r["supplier"].as_str().unwrap().to_string())).collect::<Vec<_>>()
    };
    id(&mut s, "element.remove", json!({ "ids": [billing] }));
    assert_eq!(listed(&mut s), [], "the working session's: gone with Billing");
    for mut earlier in [0, 1].map(|_| NOTATIONS.session_from_rows(&saved, ids(1 << 41)).unwrap()) {
        earlier.set_read_only(true).unwrap();
        assert_ne!(earlier.token(), s.token(), "a history of its own");
        assert_eq!(listed(&mut earlier), [(from_order.clone(), billing.clone())], "the version's own");
        let p = json!({ "client": order, "supplier": billing, "name": "bills" });
        let refused = earlier.execute("uml.dependency.add", &p).err();
        assert!(matches!(refused, Some(archforge_engine::EngineError::ReadOnly)), "a version is only looked at: {refused:?}");
        assert_eq!(rows::snapshot(earlier.doc(), &tables, &junctions).unwrap(), saved, "and stays as it was");
    }
    assert_eq!(listed(&mut s), [], "the working session's own");
}

/// A second notation, for the test alone: diagrams of a UML package that show its classes and
/// their generalizations; removing a class takes it and its views, and describing one names it.
struct Sketch;

const KIND: &str = "test.sketch";

impl Notation for Sketch {
    fn name(&self) -> &'static str {
        "Sketch"
    }
    fn metamodel(&self) -> u16 {
        archforge_uml::INDEX
    }
    fn kinds(&self) -> &'static [&'static str] {
        &[KIND]
    }
    fn is_of(&self, _: &str, class: ClassId) -> bool {
        class == archforge_uml::PACKAGE
    }
    fn shows(&self, _: &str, class: ClassId) -> bool {
        class == archforge_uml::CLASS
    }
    fn connects(&self, _: &str, class: ClassId) -> bool {
        class == archforge_uml::GENERALIZATION
    }
    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        let specific = store.container(element).ok()??.0;
        let general = store.get(element, archforge_uml::generalization::GENERAL).ok()?.as_ref()?;
        Some((specific, general))
    }
    /// Every sketch node's size, its own so a test can tell it from the default.
    fn default_size(&self, _: ClassId) -> (f64, f64) {
        (200.0, 60.0)
    }
    /// Removes each object with its views; it hands nothing up and counts no binding or
    /// relationship apart, only the objects that went.
    fn remove(&self, store: &mut Store, objs: &[Obj]) -> Result<archforge_diagram::Removed, CommandError> {
        let mut gone = 0;
        for o in objs {
            gone += archforge_diagram::remove_views_of(store, *o).map_err(|e| CommandError::new(e.to_string()))?;
            gone += store.destroy(*o).map_err(|e| CommandError::new(e.to_string()))?;
        }
        Ok(archforge_diagram::Removed { gone, ..Default::default() })
    }
    fn describe(&self, store: &mut Store, obj: Obj, text: &str) -> Result<(), CommandError> {
        store.set(obj, archforge_uml::named_element::NAME, Value::str(text)).map_err(|e| CommandError::new(e.to_string()))
    }
}

/// A project of ER and the sketch notation.
static BOTH: &[&dyn Notation] = &[&archforge_er::ErNotation, &Sketch];

/// Boxes nudged out and back in one gesture leave the model as it was, the route of the line between
/// them with its mark among it, so no undo step stays and another branch's route of that line would
/// not meet this one. The step before the gesture is still the one undo takes back.
#[test]
fn boxes_nudged_out_and_back_leave_no_step_and_no_mark() {
    let mut s = NOTATIONS.new_project_session("Commerce", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let d = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let [order, line] = ["Order", "Line"].map(|name| id(&mut s, "uml.class.add", json!({ "package": sales, "name": name })));
    let boxes = [(&order, 0), (&line, 400)].map(|(class, x)| id(&mut s, "diagram.place", json!({ "diagram": d, "element": class, "x": x, "y": 0 })));
    let has = id(&mut s, "uml.association.add", json!({ "from": order, "to": line }));
    let edge = id(&mut s, "diagram.connect", json!({ "diagram": d, "element": has, "source": boxes[0], "target": boxes[1] }));
    s.execute("diagram.route", &json!({ "edge": edge, "points": [{ "x": 200, "y": 300 }] })).unwrap();
    s.mark_saved().unwrap();
    let (tables, junctions) = NOTATIONS.storage();
    let rows_now = |s: &Session| rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let (before, label) = (rows_now(&s), s.undo_label().map(str::to_string));
    let nudge = |s: &mut Session, dx: i32| s.execute("diagram.move", &json!({ "nodes": boxes, "dx": dx, "dy": 0, "coalesce": "nudge" })).unwrap();
    nudge(&mut s, 1);
    assert_ne!(rows_now(&s).order.marks, before.order.marks, "the route went along, and it is marked");
    nudge(&mut s, -1);
    assert_eq!(rows_now(&s), before);
    assert_eq!((s.is_dirty(), s.undo_label().map(str::to_string)), (false, label.clone()));
    for dx in [1, 1] {
        nudge(&mut s, dx);
    }
    s.undo().unwrap();
    assert_eq!((rows_now(&s), s.is_dirty(), s.undo_label().map(str::to_string)), (before, false, label), "only the gesture");
}

/// A data type with a class or an interface for a template parameter goes into a class or an
/// interface, and that closes no loop of owners, though the parameter's own element is of the
/// owner's class: a parameter keeps the element that stands for it, and nothing goes into that one.
#[test]
fn a_data_type_with_a_classifier_for_a_parameter_nests_in_one() {
    for kind in ["class", "interface"] {
        let mut s = NOTATIONS.new_project_session("Commerce", ids(0)).unwrap();
        let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
        let add = |s: &mut Session, kind: &str, name: &str| id(s, &format!("uml.{kind}.add"), json!({ "package": sales, "name": name }));
        let [owner, other] = ["Order", "Line"].map(|name| add(&mut s, kind, name));
        let list = add(&mut s, "data-type", "List");
        let parameter = id(&mut s, "uml.template-parameter.add", json!({ "classifier": list, "name": "T", "kind": kind }));
        id(&mut s, "uml.classifier.set-owner", json!({ "classifier": list, "owner": owner }));
        let at = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
        let st = s.doc();
        assert_eq!(st.container(at(st, &list)).unwrap().map(|(o, _)| uuid(st, o)), Some(owner));
        let element = st.get(at(st, &parameter), archforge_uml::template_parameter::OWNED_PARAMETERED_ELEMENT).unwrap().as_ref().unwrap();
        let element = uuid(st, element);
        let refused = s.execute("uml.classifier.set-owner", &json!({ "classifier": other, "owner": element })).unwrap_err();
        assert!(refused.to_string().contains("is the template parameter T of List"), "{refused}");
    }
}

fn id(s: &mut Session, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// The id of `o` in `st`, as text.
fn uuid(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

/// A diagram, a removal and a description of the second notation's elements are each handled by
/// that notation, not by the first.
#[test]
fn a_second_notations_diagrams_removals_and_descriptions_route_to_it() {
    let mut st = NOTATIONS.store(ids(0)).unwrap();
    let model = st.create(archforge_core::MODEL).unwrap();
    let pkg = st.create(archforge_uml::PACKAGE).unwrap();
    archforge_core::ModelObj::push_member(&mut st, model, Value::Ref(pkg)).unwrap();
    let class = |st: &mut Store, name: &str| {
        let c = st.create(archforge_uml::CLASS).unwrap();
        archforge_uml::ClassObj::set_name(st, c, Some(name)).unwrap();
        st.push(pkg, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
        c
    };
    let (party, customer) = (class(&mut st, "Party"), class(&mut st, "Customer"));
    let g = st.create(archforge_uml::GENERALIZATION).unwrap();
    st.set(g, archforge_uml::generalization::GENERAL, Value::Ref(party)).unwrap();
    st.push(customer, archforge_uml::classifier::GENERALIZATION, Value::Ref(g)).unwrap();
    let (pkg, party, customer, g) = (uuid(&st, pkg), uuid(&st, party), uuid(&st, customer), uuid(&st, g));
    let mut s = Session::with_view(NOTATIONS.registry().unwrap(), st, 1, Options::default(), ProjectView::new(BOTH));

    // The sketch's diagrams: of a package, showing classes and the generalization between them.
    let d = id(&mut s, "diagram.add", json!({ "kind": KIND, "element": pkg, "name": "Parties" }));
    let a = id(&mut s, "diagram.place", json!({ "diagram": d, "element": party, "x": 0, "y": 0 }));
    let b = id(&mut s, "diagram.place", json!({ "diagram": d, "element": customer, "x": 0, "y": 200 }));
    id(&mut s, "diagram.connect", json!({ "diagram": d, "element": g, "source": b, "target": a }));
    let node = s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
    assert_eq!(node["nodes"][0]["width"], 200.0, "the sketch's own size");
    // ER's diagrams beside them, each kind kept to its own notation's elements.
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let table = id(&mut s, "er.entity.add", json!({ "schema": schema, "name": "customer" }));
    let er = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema }));
    id(&mut s, "diagram.place", json!({ "diagram": er, "element": table, "x": 0, "y": 0 }));
    // A node is titled by the card its element's notation draws, and not at all where that draws none.
    let title = |s: &mut Session, d: &str| s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value["nodes"][0]["title"].clone();
    assert_eq!((title(&mut s, &er), title(&mut s, &d)), (json!("customer"), Json::Null));
    assert!(s.execute("diagram.place", &json!({ "diagram": er, "element": party, "x": 0, "y": 0 })).is_err());
    assert!(s.execute("diagram.place", &json!({ "diagram": d, "element": table, "x": 300, "y": 0 })).is_err());
    assert!(s.execute("diagram.add", &json!({ "kind": KIND, "element": schema })).is_err());

    // Describing goes to the element's notation: the sketch names its class, ER describes its table.
    id(&mut s, "element.describe", json!({ "element": customer, "text": "Buyer" }));
    let st = s.doc();
    let named = st.by_uuid(archforge_mof::Uuid::parse(&customer).unwrap()).unwrap();
    assert_eq!(archforge_core::name_of(st, named), "Buyer");
    id(&mut s, "element.describe", json!({ "element": table, "text": "Someone who buys." }));

    // One removal of both notations' elements: each removes its own, with the views of them.
    let out = s.execute("element.remove", &json!({ "ids": [customer, table] })).unwrap();
    assert!(out.value["removed"].as_u64().unwrap() >= 4, "{}", out.value);
    let left = s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value;
    assert_eq!(left["nodes"].as_array().unwrap().len(), 1, "the customer's node went with it");
    assert!(s.execute("diagram.get", &json!({ "diagram": er })).unwrap().value["nodes"].as_array().unwrap().is_empty());
    s.undo().unwrap();
    assert_eq!(s.execute("diagram.get", &json!({ "diagram": d })).unwrap().value["nodes"].as_array().unwrap().len(), 2);

    // Every command, every key, wrong values: nothing panics and the model stays whole.
    let ids = [pkg.as_str(), party.as_str(), customer.as_str(), g.as_str(), d.as_str(), er.as_str(), schema.as_str(), table.as_str(), "not-an-id"];
    let calls = sweep_with(&mut s, &ids, |st| rows::snapshot(st, &NOTATIONS.storage().0, &NOTATIONS.storage().1).unwrap()).unwrap();
    assert!(calls > 100, "{calls}");
}

/// A notation that removes nothing, as a notation does by default.
struct Stubborn;

impl Notation for Stubborn {
    fn name(&self) -> &'static str {
        "Stubborn"
    }
    fn metamodel(&self) -> u16 {
        archforge_uml::INDEX
    }
}

static STUBBORN: &[&dyn Notation] = &[&archforge_er::ErNotation, &Stubborn];

/// Both notations hold a description to one limit, and each reads back through the project's view
/// what describing set, ER's as its own column and UML's as a comment, undone and redone alike.
#[test]
fn descriptions_read_back_through_each_notation_under_one_limit() {
    let limit = archforge_uml::descriptions::MAX_DESCRIPTION;
    assert_eq!(limit, archforge_er::rules::MAX_TEXT, "one limit across the notations");
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let table = id(&mut s, "er.entity.add", json!({ "schema": schema, "name": "customer" }));
    let pkg = id(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let class = id(&mut s, "uml.class.add", json!({ "package": pkg, "name": "Order" }));
    for (element, text) in [(&table, "Someone who buys."), (&class, "One purchase.")] {
        let o = s.doc().by_uuid(Uuid::parse(element).unwrap()).unwrap();
        let n = s.view().of_element(s.doc(), o).unwrap();
        id(&mut s, "element.describe", json!({ "element": element, "text": text }));
        assert_eq!(n.description(s.doc(), o), text, "{}", n.name());
        s.undo().unwrap();
        assert_eq!(n.description(s.doc(), o), "", "{}", n.name());
        s.redo().unwrap();
        assert_eq!(n.description(s.doc(), o), text, "{}", n.name());
        // The limit is the same in both: at it, accepted; past it, refused.
        id(&mut s, "element.describe", json!({ "element": element, "text": "x".repeat(limit) }));
        assert!(s.execute("element.describe", &json!({ "element": element, "text": "x".repeat(limit + 1) })).is_err(), "{}", n.name());
    }
}

/// A removal of elements of both notations that one of them refuses changes nothing in either.
#[test]
fn a_removal_one_notation_refuses_changes_nothing_in_any() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let table = id(&mut s, "er.entity.add", json!({ "schema": schema, "name": "customer" }));
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let pkg = st.create(archforge_uml::PACKAGE).unwrap();
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    archforge_core::ModelObj::push_member(&mut st, model, Value::Ref(pkg)).unwrap();
    let pkg = uuid(&st, pkg);
    let mut s = Session::with_view(NOTATIONS.registry().unwrap(), st, 1, Options::default(), ProjectView::new(STUBBORN));
    let before = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    // ER removes its table first, then the second notation refuses: the table comes back.
    // The refusal carries its reason typed beside the unchanged English (AR-439).
    let Err(archforge_engine::EngineError::Failed { error, .. }) = s.execute("element.remove", &json!({ "ids": [table, pkg] })) else {
        panic!("the removal is refused")
    };
    assert_eq!((error.reason, error.key.as_deref()), (Some(archforge_engine::Reason::NotRemovable { notation: "Stubborn" }), Some("ids")));
    assert_eq!(error.message, "Stubborn elements cannot be removed yet");
    assert_eq!(rows::snapshot(s.doc(), &tables, &junctions).unwrap(), before);
}

/// One removal of both notations' elements adds up what each took (AR-675): every object that went,
/// and the relationships each took along with its own, ER's table its relationship and UML's
/// class its association; the relationships between what stays stay and are not counted.
#[test]
fn a_removal_across_notations_adds_up_what_each_took() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let [customer, order, item] = ["customer", "order", "item"].map(|name| id(&mut s, "er.entity.add", json!({ "schema": schema, "name": name })));
    for (from, to) in [(&customer, &order), (&order, &item)] {
        id(&mut s, "er.relationship.add", json!({ "from": from, "to": to, "from_end": "exactly-one", "to_end": "zero-or-more" }));
    }
    let pkg = id(&mut s, "uml.package.add", json!({ "name": "sales" }));
    let [buyer, sale, line] = ["Buyer", "Sale", "Line"].map(|name| id(&mut s, "uml.class.add", json!({ "package": pkg, "name": name })));
    for (from, to) in [(&buyer, &sale), (&sale, &line)] {
        id(&mut s, "uml.association.add", json!({ "from": from, "to": to }));
    }
    let live = s.doc().alive().count();
    let out = s.execute("element.remove", &json!({ "ids": [customer, buyer] })).unwrap().value;
    assert_eq!(out["removed"], json!(live - s.doc().alive().count()), "{out}");
    assert_eq!((out["relationships"].as_u64(), out["bindings"].as_u64(), out["moved_elements"].as_u64()), (Some(2), Some(0), Some(0)), "{out}");
}

/// The shared commands refuse with their reason typed beside the unchanged English: the lists of
/// `view.select` and `element.remove` with an item that is no string, no id, of no element or gone,
/// or given twice, and an empty list to remove; `element.describe`'s id none, malformed or of no
/// element; an element of no notation removed or described; and a notation's elements it does not
/// describe (AR-517).
#[test]
fn every_shared_command_refusal_carries_its_reason_typed() {
    use archforge_diagram::project::{ELEMENT, NOTATION_ELEMENT};
    use archforge_engine::{EngineError, Reason};
    let mut st = NOTATIONS.store(ids(0)).unwrap();
    let model = st.create(archforge_core::MODEL).unwrap();
    let pkg = st.create(archforge_uml::PACKAGE).unwrap();
    archforge_core::ModelObj::push_member(&mut st, model, Value::Ref(pkg)).unwrap();
    let pkg = uuid(&st, pkg);
    let mut s = Session::with_view(NOTATIONS.registry().unwrap(), st, 1, Options::default(), ProjectView::new(STUBBORN));
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let table = id(&mut s, "er.entity.add", json!({ "schema": schema, "name": "customer" }));
    let gone = id(&mut s, "er.entity.add", json!({ "schema": schema, "name": "gone" }));
    s.execute("element.remove", &json!({ "ids": [gone] })).unwrap();
    let map = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Map" }));
    let missing = ids(1 << 50)().to_string();
    let long = "x".repeat(50);
    let mut check = |cmd: &str, key: &str, value: Json, reason: Reason, english: String| {
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &json!({ key: value })) else { panic!("{cmd} {value} is refused") };
        assert_eq!((error.reason, error.key.as_deref()), (Some(reason), Some(key)), "{cmd} {value}: {}", error.message);
        assert_eq!(error.message, english, "{cmd} {value}");
    };
    let no_element = |id: &str| Reason::NoElement { id: id.chars().take(40).collect() };
    for cmd in ["view.select", "element.remove"] {
        check(cmd, "ids", json!([7]), Reason::IdsExpected { kind: ELEMENT }, "every id must be a string".into());
        check(cmd, "ids", json!([""]), Reason::IdEmpty { kind: ELEMENT }, "\"\" is not an id".into());
        check(cmd, "ids", json!([&table, &long]), no_element(&long), format!("{:?} is not an id", "x".repeat(40)));
        check(cmd, "ids", json!([&missing]), no_element(&missing), format!("there is no element {missing}"));
        check(cmd, "ids", json!([&gone]), no_element(&gone), format!("there is no element {gone}"));
        let twice = Reason::NamedTwice { kind: ELEMENT, name: table.clone() };
        check(cmd, "ids", json!([&table, &schema, &table]), twice, format!("{table} is listed twice"));
    }
    check("element.remove", "ids", json!([]), Reason::TooFew { kind: ELEMENT, min: 1 }, "nothing to remove".into());
    let not_of = Reason::NotA { kind: NOTATION_ELEMENT, name: "Map".into() };
    check("element.remove", "ids", json!([&table, &map]), not_of.clone(), format!("{map} is not an element of a notation"));
    check("element.describe", "element", json!(""), Reason::IdEmpty { kind: ELEMENT }, "\"\" is not an id".into());
    check("element.describe", "element", json!("nope"), no_element("nope"), "\"nope\" is not an id".into());
    check("element.describe", "element", json!(&missing), no_element(&missing), format!("there is no element {missing}"));
    check("element.describe", "element", json!(&map), not_of, format!("{map} is not an element of a notation"));
    let stubborn = Reason::NotDescribable { notation: "Stubborn" };
    check("element.describe", "element", json!(&pkg), stubborn, "Stubborn elements cannot be described yet".into());
}

/// A session made for a new project, and one made from its rows, each hold the composition's
/// notations; a view without notations knows no diagram kind and says so.
#[test]
fn every_session_a_project_makes_holds_its_notations() {
    let s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    assert!(std::ptr::eq(s.view().notations(), NOTATIONS.notations()));
    let (tables, junctions) = NOTATIONS.storage();
    let back = NOTATIONS.session_from_rows(&rows::snapshot(s.doc(), &tables, &junctions).unwrap(), ids(1 << 40)).unwrap();
    assert!(std::ptr::eq(back.view().notations(), NOTATIONS.notations()));
    // A view without notations knows no diagram kind, and says so, the reason typed (AR-512).
    let mut bare = Session::new(NOTATIONS.registry().unwrap(), NOTATIONS.store(ids(1 << 41)).unwrap(), 1, Options::default());
    let Err(archforge_engine::EngineError::Failed { error, .. }) = bare.execute("diagram.add", &json!({ "kind": archforge_er::DIAGRAM_KIND })) else {
        panic!("a view without notations adds no diagram")
    };
    assert!(error.message.contains("holds no notation"), "{}", error.message);
    let none =
        archforge_engine::NotOneOf { what: archforge_engine::WordPlace::DiagramKind, word: archforge_er::DIAGRAM_KIND.into(), known: Vec::new() };
    assert_eq!((error.reason, error.key.as_deref()), (Some(archforge_engine::Reason::NotOneOf(Box::new(none))), Some("kind")));
}

/// A model too big to rebuild in one store transaction opens again from its rows.
#[test]
fn a_model_past_one_transactions_steps_opens_again_from_its_rows() {
    // 400 packages of 1,000 classes each: over a million steps to rebuild, more than one store
    // transaction takes, built straight in the store as a big project's rows would hold them.
    let mut st = NOTATIONS.store(ids(0)).unwrap();
    let model = st.create(archforge_core::MODEL).unwrap();
    for p in 0..400 {
        let pkg = st.create(archforge_uml::PACKAGE).unwrap();
        st.set(pkg, archforge_uml::named_element::NAME, Value::str(&format!("p{p}"))).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(pkg)).unwrap();
        for c in 0..1_000 {
            let class = st.create(archforge_uml::CLASS).unwrap();
            st.set(class, archforge_uml::named_element::NAME, Value::str(&format!("C{c}"))).unwrap();
            st.push(pkg, archforge_uml::package::PACKAGED_ELEMENT, Value::Ref(class)).unwrap();
        }
    }
    let (tables, junctions) = NOTATIONS.storage();
    let saved = rows::snapshot(&st, &tables, &junctions).unwrap();
    // One transaction refuses it; opening builds it without one.
    let mut again = NOTATIONS.store(ids(1)).unwrap();
    assert!(matches!(rows::restore(&mut again, &saved, &tables, &junctions), Err(archforge_mof::Invalid::TooManyOps)));
    let session = NOTATIONS.session_from_rows(&saved, ids(2)).unwrap();
    assert_eq!(session.doc().live(), 1 + 400 + 400_000);
    assert!(!session.is_dirty());
    // A store that already holds something is refused rather than mixed.
    let mut busy = NOTATIONS.store(ids(3)).unwrap();
    busy.create(archforge_core::MODEL).unwrap();
    assert!(rows::restore_into_empty(busy, &saved, &tables, &junctions).is_err());
}

/// A class's skill named as a project skill is saved and opens again, while one subject never
/// holds two skills of one name.
#[test]
fn a_class_skill_named_as_a_project_skill_opens_again_and_one_subject_never_holds_two() {
    // Every skill sits in the model's one list, so the siblings' name check refused a
    // class's skill that overrides the project's of the same name, and the project would not open.
    let mut s = NOTATIONS.new_project_session("Review", ids(0)).unwrap();
    let project = id(&mut s, "skill.add", json!({ "name": "Review export conventions", "body": "Everywhere." }));
    let package = id(&mut s, "uml.package.add", json!({ "name": "Review domain" }));
    let invoice = id(&mut s, "uml.class.add", json!({ "package": package, "name": "Invoice" }));
    let own = id(&mut s, "skill.add", json!({ "subject": invoice, "name": "Review export conventions", "body": "Invoices only." }));
    let (tables, junctions) = NOTATIONS.storage();
    let written = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let back = NOTATIONS.session_from_rows(&written, ids(1 << 40)).expect("the override opens again");
    assert_eq!(rows::snapshot(back.doc(), &tables, &junctions).unwrap(), written);
    let st = back.doc();
    let obj = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let effective = archforge_core::skills::effective_skills(back.view(), st, obj(&invoice), None);
    let found: Vec<(Obj, Option<Obj>, Option<Obj>)> = effective.iter().map(|e| (e.skill, e.origin, e.overridden_by)).collect();
    assert_eq!(found, [(obj(&project), None, Some(obj(&own))), (obj(&own), Some(obj(&invoice)), None)], "the class's own overrides the project's");
    // Two of one name on one subject still do not open, whichever way the rows came to hold them.
    let mut st = NOTATIONS.store(ids(1 << 41)).unwrap();
    rows::restore(&mut st, &written, &tables, &junctions).unwrap();
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let twin = st.create(archforge_core::SKILL).unwrap();
    st.set(twin, archforge_core::named_element::NAME, Value::str("review EXPORT conventions")).unwrap();
    st.set(twin, archforge_core::skill::SUBJECT, Value::Ref(st.by_uuid(Uuid::parse(&invoice).unwrap()).unwrap())).unwrap();
    st.push(model, archforge_core::model::SKILL, Value::Ref(twin)).unwrap();
    let e = NOTATIONS.session_from_rows(&rows::snapshot(&st, &tables, &junctions).unwrap(), ids(1 << 42)).err().expect("refused");
    assert!(e.to_string().contains("DuplicateName"), "{e}");
}

/// A skill aims only at the kinds of its subject's notation and moves only within that notation.
#[test]
fn a_skill_aims_only_at_kinds_of_its_subjects_notation_and_moves_only_within_it() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let package = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let class = id(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
    let refused = |s: &mut Session, cmd: &str, p: Json| s.execute(cmd, &p).map(|o| o.value.to_string()).unwrap_err().to_string();
    let e = refused(&mut s, "skill.add", json!({ "subject": package, "name": "Tables", "applies_to": "table" }));
    assert!(
        e.contains("class, interface, enumeration, data type, primitive type, association class, attribute, operation, association")
            && !e.contains("column"),
        "{e}"
    );
    let e = refused(&mut s, "skill.add", json!({ "subject": schema, "name": "Classes", "applies_to": "class" }));
    assert!(e.contains("table, relationship, column") && !e.contains("operation"), "{e}");
    // The model's skill may aim at any notation's kind.
    id(&mut s, "skill.add", json!({ "subject": "", "name": "Classes", "applies_to": "class" }));
    let columns = id(&mut s, "skill.add", json!({ "subject": schema, "name": "Columns", "applies_to": "column" }));
    let e = refused(&mut s, "skill.move", json!({ "skill": columns, "subject": class }));
    assert!(e.contains("every column cannot sit on Class"), "{e}");
    id(&mut s, "skill.move", json!({ "skill": columns, "subject": "" }));
}

/// The names of the skills that apply to `element`, each with whether a later one replaces it.
fn applying(s: &Session, element: &str) -> Vec<(String, bool)> {
    let st = s.doc();
    let o = st.by_uuid(Uuid::parse(element).unwrap()).unwrap();
    archforge_core::skills::effective_skills(s.view(), st, o, None)
        .into_iter()
        .map(|e| (archforge_core::skills::name_of(st, e.skill), e.overridden_by.is_some()))
        .collect()
}

fn skill_count(s: &Session) -> usize {
    archforge_core::skills::skills(s.doc()).len()
}

/// A diagram carries skills of its own and inherits the project's and those of the elements that
/// hold it.
#[test]
fn a_diagram_carries_skills_and_inherits_the_projects_and_its_elements() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = id(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let diagram = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": orders, "name": "Orders" }));
    id(&mut s, "skill.add", json!({ "subject": "", "name": "House style" }));
    id(&mut s, "skill.add", json!({ "subject": sales, "name": "Layout" }));
    id(&mut s, "skill.add", json!({ "subject": sales, "name": "Classes", "applies_to": "class" }));
    id(&mut s, "skill.add", json!({ "subject": orders, "name": "Naming" }));
    id(&mut s, "skill.add", json!({ "subject": diagram, "name": "Layout", "triggers": ["drawing"] }));
    assert_eq!(
        applying(&s, &diagram),
        [("House style".into(), false), ("Layout".into(), true), ("Naming".into(), false), ("Layout".into(), false)],
        "the project's, the shown package's and its parent's, then its own; a skill for every class aims not at it"
    );
    // A diagram's skill aims at no kind, and a kind's skill does not move onto it.
    let e = s.execute("skill.add", &json!({ "subject": diagram, "name": "Classes", "applies_to": "class" })).unwrap_err().to_string();
    assert!(e.contains("aims at no kind"), "{e}");
    let classes = archforge_core::skills::skills(s.doc()).into_iter().find(|k| archforge_core::skills::name_of(s.doc(), *k) == "Classes").unwrap();
    let classes = uuid(s.doc(), classes);
    let e = s.execute("skill.move", &json!({ "skill": classes, "subject": diagram })).unwrap_err().to_string();
    assert!(e.contains("cannot sit on Diagram"), "{e}");
}

/// In a project of every notation only UML binds a first diagram as a default: a schema's first
/// ER diagram binds nothing, a package's first class diagram is bound (AR-579).
#[test]
fn a_schemas_first_er_diagram_binds_nothing_and_a_packages_first_class_diagram_is_bound() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "shop" }));
    assert_eq!(archforge_diagram::defaults::bindings(s.doc()), [], "the schema's diagram is no default");
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let d = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let st = s.doc();
    let [binding] = archforge_diagram::defaults::bindings(st)[..] else { panic!("the package's diagram is bound") };
    let named = |prop| st.get(binding, prop).unwrap().as_ref().map(|o| uuid(st, o));
    use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
    assert_eq!((named(OWNER_ELEMENT), named(DEFAULT_DIAGRAM)), (Some(sales), Some(d)));
}

/// A diagram's skills go with it, whether the diagram or its element is removed, and come back
/// with undo.
#[test]
fn a_diagrams_skills_go_with_it_whether_it_or_its_element_goes_and_come_back_with_undo() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let schema = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    // Sales's first diagram is its default, which is not removed alone (AR-578): the second goes.
    id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales overview" }));
    let class_diagram = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let er_diagram = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "shop" }));
    id(&mut s, "skill.add", json!({ "subject": class_diagram, "name": "Layout" }));
    id(&mut s, "skill.add", json!({ "subject": er_diagram, "name": "Layout" }));
    assert_eq!(skill_count(&s), 2);
    // The diagram removed alone.
    s.execute("diagram.remove", &json!({ "diagram": class_diagram })).unwrap();
    assert_eq!(skill_count(&s), 1, "its skill went with it, none turned model-wide");
    s.undo().unwrap();
    assert_eq!(skill_count(&s), 2);
    // With the element it shows: a schema's diagram goes with it; a package sits in the model's
    // root package, so its diagram moves up into the root, beside the root's default (AR-673), and
    // keeps its skill.
    let root = uuid(s.doc(), archforge_uml::commands::root_package(s.doc()).unwrap());
    id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root, "name": "Shop" }));
    for (element, left) in [(&sales, 2), (&schema, 1)] {
        s.execute("element.remove", &json!({ "ids": [element] })).unwrap();
        assert_eq!(skill_count(&s), left, "{element}");
        assert!(archforge_core::skills::skills(s.doc()).into_iter().all(|k| archforge_core::skills::subject_of(s.doc(), k).is_some()));
        s.undo().unwrap();
        assert_eq!(skill_count(&s), 2);
    }
}

/// A nested package's diagram keeps its own skill and inherits its package's and the parent's.
#[test]
fn a_nested_packages_diagram_keeps_its_skill_when_the_package_goes_and_inherits_from_the_parent() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let orders = id(&mut s, "uml.package.add", json!({ "name": "Orders", "parent": sales }));
    let diagram = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": orders, "name": "Orders" }));
    id(&mut s, "skill.add", json!({ "subject": sales, "name": "Sales style" }));
    id(&mut s, "skill.add", json!({ "subject": orders, "name": "Orders style" }));
    id(&mut s, "skill.add", json!({ "subject": diagram, "name": "Layout" }));
    // Sales's default takes the diagram in (AR-673).
    id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    s.execute("element.remove", &json!({ "ids": [orders] })).unwrap();
    assert_eq!(applying(&s, &diagram), [("Sales style".into(), false), ("Layout".into(), false)], "moved up to Sales with its skill");
}

/// A diagram crafted to show itself inherits the skills of what holds it, without walking in a
/// circle.
#[test]
fn a_diagram_crafted_to_show_itself_inherits_from_what_holds_it() {
    let mut st = NOTATIONS.store(ids(0)).unwrap();
    let model = st.create(archforge_core::MODEL).unwrap();
    let d = st.create(archforge_diagram::DIAGRAM).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(d)).unwrap();
    st.set(d, archforge_diagram::diagram::ELEMENT, Value::Ref(d)).unwrap();
    let project = st.create(archforge_core::SKILL).unwrap();
    st.push(model, archforge_core::model::SKILL, Value::Ref(project)).unwrap();
    let levels = archforge_core::skills::levels(&archforge_notations::NOTATIONS.view(), &st, d);
    assert_eq!(levels, [model, d], "the model above it, not the diagram again");
    let applying = archforge_core::skills::effective_skills(&archforge_notations::NOTATIONS.view(), &st, d, None);
    assert_eq!(applying.iter().map(|e| e.skill).collect::<Vec<_>>(), [project]);
}

/// A fresh project with an ER diagram, "Orders", and a UML one; the ER diagram's id.
fn two_diagrams() -> (Session, String) {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let orders = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "Orders" }));
    let sales = id(&mut s, "uml.package.add", json!({ "name": "sales" }));
    id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Main" }));
    (s, orders)
}

/// The kind cell of `diagram`'s row in a project's rows.
fn kind_cell<'a>(rows: &'a mut rows::Rows, diagram: &str) -> &'a mut Cell {
    let (tables, _) = NOTATIONS.storage();
    let at = tables.iter().position(|t| t.name == "diagram_diagram").unwrap();
    let kind = tables[at].columns.iter().position(|c| c.name == "kind").unwrap();
    let row = rows.tables[at].iter_mut().find(|r| r[0] == Cell::Id(Uuid::parse(diagram).unwrap())).unwrap();
    &mut row[kind]
}

/// AR-547: a diagram of a kind no notation knows refuses its model, typed and naming it, before
/// any store is built; a fresh project's rows still open.
#[test]
fn a_diagram_of_a_kind_no_notation_knows_refuses_its_model_before_anything_is_built() {
    let (s, orders) = two_diagrams();
    let (tables, junctions) = NOTATIONS.storage();
    let fresh = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    // A fresh project's rows pass the check and open.
    assert_eq!(NOTATIONS.check_kinds_in_rows(&fresh, &tables), Ok(()));
    assert_eq!(NOTATIONS.check_kinds(s.doc()), Ok(()));
    assert!(NOTATIONS.session_from_rows(&fresh, ids(1 << 40)).is_ok());
    // The ER diagram's kind as an earlier version could have stored it.
    let mut legacy = fresh.clone();
    *kind_cell(&mut legacy, &orders) = Cell::Text("legacy.kind".into());
    let refused = NOTATIONS.check_kinds_in_rows(&legacy, &tables).unwrap_err();
    let named = |d: &UnknownDiagram| (d.id.to_string(), d.name.clone(), d.kind.clone());
    assert_eq!(refused.diagrams.iter().map(named).collect::<Vec<_>>(), [(orders.clone(), "Orders".to_string(), "legacy.kind".to_string())]);
    assert_eq!(refused.accepted, [archforge_er::DIAGRAM_KIND, archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM]);
    // Refused whole: the repair never sees a store, so none is built, let alone handed back.
    let mut built = false;
    let why = NOTATIONS.session_from_rows_repaired(&legacy, ids(1 << 40), |_| built = true).err().unwrap();
    assert!(!built, "nothing is built from refused rows");
    assert_eq!(why, OpenError::UnknownKinds(refused), "callers match the refusal");
    let why = why.to_string();
    assert!(
        why.contains("\"Orders\"") && why.contains("\"legacy.kind\"") && why.contains("the kinds known are er, uml.structure, uml.use-case"),
        "{why}"
    );
    // A diagram of no kind is of none a notation knows.
    *kind_cell(&mut legacy, &orders) = Cell::Null;
    assert_eq!(NOTATIONS.check_kinds_in_rows(&legacy, &tables).unwrap_err().diagrams[0].kind, "");
    // A repair that would change a kind is refused too, and no session comes back.
    let why = NOTATIONS
        .session_from_rows_repaired(&fresh, ids(1 << 40), |st| {
            let d = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).unwrap();
            st.set(d, archforge_diagram::diagram::KIND, Value::str("legacy.kind")).unwrap();
        })
        .err()
        .unwrap();
    assert!(matches!(&why, OpenError::UnknownKinds(e) if e.diagrams[0].kind == "legacy.kind"), "{why}");
}

/// The gate's table of diagram kinds (`xtask/diagram-kinds.tsv`) lists exactly the kinds the
/// notations register: `cargo xtask kinds` refuses each listed word written out anywhere but its
/// constant, so a kind registered without its row would slip past that check (AR-770).
#[test]
fn the_gates_table_of_kinds_lists_every_registered_kind() {
    let table = include_str!("../../../xtask/diagram-kinds.tsv");
    let mut listed: Vec<&str> = table.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')).filter_map(|l| l.split('\t').next()).collect();
    let mut registered = archforge_notations::NOTATIONS.kinds();
    listed.sort_unstable();
    registered.sort_unstable();
    assert_eq!(registered, listed, "every registered kind needs its row in xtask/diagram-kinds.tsv, and every row a registered kind");
}

/// AR-551: the project knows the ER kind and UML's, `uml.structure`, which a new UML structure
/// diagram is stored as, and `uml.use-case`; the earlier `uml.class` is no alias of either: adding a
/// diagram of it is refused, typed and naming the kinds known, with no undo entry, and rows holding
/// one are refused.
#[test]
fn the_kinds_known_are_ers_and_umls_and_the_earlier_uml_class_is_refused() {
    let accepted = [archforge_er::DIAGRAM_KIND, archforge_uml::STRUCTURE_DIAGRAM, archforge_uml::USE_CASE_DIAGRAM];
    assert_eq!(archforge_diagram::DiagramView::kinds(&archforge_notations::NOTATIONS.view()), accepted);
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let main = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Main" }));
    let (tables, junctions) = NOTATIONS.storage();
    let state = |s: &Session| (rows::snapshot(s.doc(), &tables, &junctions).unwrap(), s.undo_label().map(String::from), s.revision(), s.counter());
    let before = state(&s);
    let Err(archforge_engine::EngineError::Failed { error, .. }) =
        s.execute("diagram.add", &json!({ "kind": "uml.class", "element": sales, "name": "Old" }))
    else {
        panic!("a diagram of the earlier kind is refused")
    };
    assert!(error.message.contains("\"uml.class\" is not one of er, uml.structure, uml.use-case"), "{}", error.message);
    let known = accepted.map(str::to_string).to_vec();
    let unknown = archforge_engine::NotOneOf { what: archforge_engine::WordPlace::DiagramKind, word: "uml.class".into(), known };
    assert_eq!((error.reason, error.key.as_deref()), (Some(archforge_engine::Reason::NotOneOf(Box::new(unknown))), Some("kind")));
    assert_eq!(state(&s), before, "nothing changed and no undo entry was made");
    // The diagram is stored as `uml.structure`, and its rows open again.
    let mut fresh = before.0;
    assert_eq!(*kind_cell(&mut fresh, &main), Cell::Text(archforge_uml::STRUCTURE_DIAGRAM.into()));
    assert!(NOTATIONS.session_from_rows(&fresh, ids(1 << 40)).is_ok());
    // Rows holding a diagram of the earlier kind are refused whole, never read as a structure diagram.
    *kind_cell(&mut fresh, &main) = Cell::Text("uml.class".into());
    let refused = NOTATIONS.check_kinds_in_rows(&fresh, &tables).unwrap_err();
    let named = |d: &UnknownDiagram| (d.id.to_string(), d.name.clone(), d.kind.clone());
    assert_eq!(refused.diagrams.iter().map(named).collect::<Vec<_>>(), [(main, "Main".to_string(), "uml.class".to_string())]);
    assert_eq!(refused.accepted, accepted);
    let why = NOTATIONS.session_from_rows_repaired(&fresh, ids(1 << 40), |_| ()).err().unwrap();
    assert_eq!(why, OpenError::UnknownKinds(refused));
}

/// A text column of a table of an earlier shape.
const fn column(name: &'static str) -> Column {
    Column { name, prop: None, sql: "MEDIUMTEXT NULL" }
}

/// A diagram table of `columns` alone, as an earlier shape could have stored it.
fn diagrams_of(columns: &'static [Column]) -> [Table; 1] {
    [Table { name: "diagram_diagram", class: archforge_diagram::DIAGRAM, columns }]
}

/// The rows check finds the diagram table and its columns by name, so a host can run it on the
/// rows of an earlier shape; every unknown diagram is named, one of no kind among them.
#[test]
fn the_kind_check_reads_a_diagram_table_of_any_shape_by_its_column_names() {
    // An earlier shape: the diagram table alone, its kind before its id, and no name column.
    const EARLIER: &[Column] = &[column("kind"), column("id")];
    const KINDLESS: &[Column] = &[column("id")];
    let earlier = diagrams_of(EARLIER);
    let [known, legacy, kindless] = [1, 2, 3].map(|n| Uuid::v7(1_761_670_800_000, [n; 10]));
    let row = |kind: Cell, id| vec![kind, Cell::Id(id)];
    let diagrams = vec![
        row(Cell::Text(archforge_uml::STRUCTURE_DIAGRAM.into()), known),
        row(Cell::Text("legacy.kind".into()), legacy),
        row(Cell::Null, kindless),
    ];
    let rows = rows::Rows { tables: vec![diagrams], ..rows::Rows::default() };
    let refused = NOTATIONS.check_kinds_in_rows(&rows, &earlier).unwrap_err();
    let unknown = |id, kind: &str| UnknownDiagram { id, name: String::new(), kind: kind.into() };
    assert_eq!(refused.diagrams, [unknown(legacy, "legacy.kind"), unknown(kindless, "")], "every one, in the order read");
    let said = format!(
        "the diagram ({legacy}) is of the kind \"legacy.kind\", which no notation knows, and so are 1 more; the kinds known are er, uml.structure, uml.use-case"
    );
    assert_eq!(refused.to_string(), said);
    // A shape without the diagram table holds no diagram.
    assert_eq!(NOTATIONS.check_kinds_in_rows(&rows, &[]), Ok(()));
    // One whose diagram table has no kind column holds diagrams of no kind.
    let rows = rows::Rows { tables: vec![vec![vec![Cell::Id(known)]]], ..rows::Rows::default() };
    let refused = NOTATIONS.check_kinds_in_rows(&rows, &diagrams_of(KINDLESS)).unwrap_err();
    assert_eq!((refused.diagrams.len(), refused.diagrams[0].kind.as_str()), (1, ""));
}

/// The rows of a project whose packages' bindings are each unsound in their own way: Sales has
/// two, Billing's names an ER diagram, Stock's names Billing's diagram, and Orders has a diagram
/// but none.
fn unsound_bindings() -> rows::Rows {
    use archforge_diagram::default_diagram_binding::DEFAULT_DIAGRAM;
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = id(&mut s, "er.schema.add", json!({ "name": "shop" }));
    let er = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": shop, "name": "shop" }));
    let mut diagrams = Vec::new();
    for name in ["Sales", "Billing", "Stock", "Orders"] {
        let p = id(&mut s, "uml.package.add", json!({ "name": name }));
        diagrams.push(id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": p, "name": name })));
    }
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let obj = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let binding_to = |st: &Store, d: &str| archforge_diagram::defaults::bindings_to(st, obj(st, d))[0];
    let (sales, billing, stock, orders) =
        (binding_to(&st, &diagrams[0]), binding_to(&st, &diagrams[1]), binding_to(&st, &diagrams[2]), binding_to(&st, &diagrams[3]));
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let twin = st.create(archforge_diagram::DEFAULT_DIAGRAM_BINDING).unwrap();
    for prop in [archforge_diagram::default_diagram_binding::OWNER_ELEMENT, DEFAULT_DIAGRAM] {
        let end = st.get(sales, prop).unwrap();
        st.set(twin, prop, end).unwrap();
    }
    st.push(model, archforge_core::model::MEMBER, Value::Ref(twin)).unwrap();
    st.set(billing, DEFAULT_DIAGRAM, Value::Ref(obj(&st, &er))).unwrap();
    st.set(stock, DEFAULT_DIAGRAM, Value::Ref(obj(&st, &diagrams[1]))).unwrap();
    st.destroy(orders).unwrap();
    rows::snapshot(&st, &tables, &junctions).unwrap()
}

/// Each problem reported as a project opens as the notation reporting it, the name of the element
/// it concerns and its code.
fn diagnosed(st: &Store, all: &[OpenProblem]) -> Vec<(&'static str, String, &'static str)> {
    let owner = |p: &OpenProblem| p.owner.map(|o| archforge_core::name_of(st, o)).unwrap_or_default();
    all.iter().map(|p| (p.notation, owner(p), p.code)).collect()
}

/// AR-586: a project whose bindings are unsound opens as it was stored, its rows unchanged and
/// nothing to save, and says what is wrong with each; a repair that would change a binding is
/// refused.
#[test]
fn unsound_bindings_open_unchanged_and_are_reported() {
    let written = unsound_bindings();
    let (tables, junctions) = NOTATIONS.storage();
    let opened = archforge_notations::NOTATIONS.session_from_rows_diagnosed(&written, ids(1 << 41), |_| {}).unwrap();
    let st = opened.session.doc();
    assert_eq!(rows::snapshot(st, &tables, &junctions).unwrap(), written, "the rows are as they were read");
    assert!(!opened.session.is_dirty(), "nothing to save");
    let named = |pairs: [(&str, &'static str); 4]| pairs.map(|(p, k)| ("UML", p.to_string(), k)).to_vec();
    let expected = named([
        ("Sales", "default_diagram_duplicate"),
        ("Billing", "default_diagram_wrong_kind"),
        ("Stock", "default_diagram_wrong_owner"),
        ("Orders", "default_diagram_missing"),
    ]);
    assert_eq!(diagnosed(st, &opened.problems), expected);
    assert_eq!(opened.problems, archforge_notations::NOTATIONS.open_problems(st), "the problems of the session's own store");
    // UML's own typed problems, asked of UML: the same owners in the same order, in the same words.
    let typed: Vec<_> = archforge_uml::defaults::problems(st).into_iter().map(|d| (d.owner, d.problem.to_string())).collect();
    assert_eq!(opened.problems.iter().map(|p| (p.owner, p.message.clone())).collect::<Vec<_>>(), typed);
    // A repair that touches a binding is refused, and so is one that adds one.
    let retarget = |st: &mut Store| {
        let b = archforge_diagram::defaults::bindings(st)[0];
        st.set(b, archforge_diagram::default_diagram_binding::DEFAULT_DIAGRAM, Value::Null).unwrap();
    };
    let add = |st: &mut Store| {
        st.create(archforge_diagram::DEFAULT_DIAGRAM_BINDING).unwrap();
    };
    for refused in [
        NOTATIONS.session_from_rows_repaired(&written, ids(1 << 41), retarget).err(),
        NOTATIONS.session_from_rows_repaired(&written, ids(1 << 41), add).err(),
    ] {
        assert!(matches!(&refused, Some(OpenError::Unreadable(why)) if why.contains("binding")), "{refused:?}");
    }
}

/// AR-586: a repair is judged by ids, whatever store it leaves: the rows rebuilt as they were open,
/// rebuilt with the binding under another id, its handles all the same, they are refused. What is
/// reported is the store the session gets: a diagram the repair gives another owner is reported so.
#[test]
fn a_repair_is_judged_by_ids_and_the_problems_reported_follow_it() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let billing = id(&mut s, "uml.package.add", json!({ "name": "Billing" }));
    let d = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let (tables, junctions) = NOTATIONS.storage();
    let written = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let rebuilt = |rows: &rows::Rows| rows::restore_into_empty(NOTATIONS.store(ids(1 << 42)).unwrap(), rows, &tables, &junctions).unwrap();
    assert!(NOTATIONS.session_from_rows_repaired(&written, ids(1 << 41), |st| *st = rebuilt(&written)).is_ok(), "the same rows rebuilt open");
    let binding = s.doc().uuid(archforge_diagram::defaults::bindings(s.doc())[0]).unwrap();
    let (old, new) = (Cell::Id(binding), Cell::Id(Uuid::v7(1_761_670_800_000, [8; 10])));
    let mut renamed = written.clone();
    for cell in renamed.tables.iter_mut().flatten().flatten().chain(renamed.junctions.iter_mut().flatten().map(|(_, _, c)| c)) {
        if *cell == old {
            *cell = new.clone();
        }
    }
    let refused = NOTATIONS.session_from_rows_repaired(&written, ids(1 << 41), |st| *st = rebuilt(&renamed)).err();
    assert!(matches!(&refused, Some(OpenError::Unreadable(why)) if why.contains("binding")), "{refused:?}");
    // Sales's diagram given to Billing: Sales's binding names another's diagram, and Billing has one but no binding.
    let opened = archforge_notations::NOTATIONS
        .session_from_rows_diagnosed(&written, ids(1 << 41), |st| {
            let obj = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
            let (d, billing) = (obj(st, &d), obj(st, &billing));
            st.set(d, archforge_diagram::diagram::ELEMENT, Value::Ref(billing)).unwrap();
        })
        .unwrap();
    let expected = [("Sales", "default_diagram_wrong_owner"), ("Billing", "default_diagram_missing")].map(|(p, k)| ("UML", p.to_string(), k));
    assert_eq!(diagnosed(opened.session.doc(), &opened.problems), expected);
}

/// AR-631: a project whose stored merges close a cycle, which no edit makes, opens as it was
/// stored, its rows unchanged and nothing to save, its session marked an invalid stored model
/// naming each merge of the cycle by the rule and the route, as UML's check finds it; edits still
/// run. A merge that breaks only a rule about what its packages hold (Shared's Order's id static,
/// Sales's not) marks nothing, and neither does a model whose merges break no rule.
#[test]
fn a_stored_cycle_of_merges_opens_unchanged_marked_invalid_and_content_rules_mark_nothing() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let [sales, shared] = ["Sales", "Shared"].map(|n| id(&mut s, "uml.package.add", json!({ "name": n })));
    for (package, is_static) in [(&sales, false), (&shared, true)] {
        let order = id(&mut s, "uml.class.add", json!({ "package": package, "name": "Order" }));
        id(&mut s, "uml.attribute.add", json!({ "class": order, "name": "id", "type": "Integer", "static": is_static }));
    }
    let (tables, junctions) = NOTATIONS.storage();
    let opened = |rows: &rows::Rows| NOTATIONS.session_from_rows(rows, ids(1 << 41)).unwrap();
    assert_eq!(opened(&rows::snapshot(s.doc(), &tables, &junctions).unwrap()).invalid(), None, "packages that merge nothing");
    let at = s.token();
    let merge =
        json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": { "history": at.history, "revision": at.revision } });
    assert_eq!(s.execute("uml.package-merge.add", &merge).unwrap().value["status"], "violations", "the property C1 broken");
    assert_eq!(opened(&rows::snapshot(s.doc(), &tables, &junctions).unwrap()).invalid(), None, "a content rule broken");
    // Shared → Sales as a project from an earlier version or edited by hand may hold it.
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    rows::restore(&mut st, &rows::snapshot(s.doc(), &tables, &junctions).unwrap(), &tables, &junctions).unwrap();
    let obj = |st: &Store, id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let back = st.create(archforge_uml::PACKAGE_MERGE).unwrap();
    st.set(back, archforge_uml::package_merge::MERGED_PACKAGE, Value::Ref(obj(&st, &sales))).unwrap();
    st.push(obj(&st, &shared), archforge_uml::package::PACKAGE_MERGE, Value::Ref(back)).unwrap();
    let written = rows::snapshot(&st, &tables, &junctions).unwrap();
    let mut session = opened(&written);
    assert_eq!(rows::snapshot(session.doc(), &tables, &junctions).unwrap(), written, "the rows are as they were read");
    assert!(!session.is_dirty(), "nothing to save");
    let cycle = |route: [&str; 3]| archforge_engine::MergeViolation {
        rule: "merge.general.C1",
        route: route.map(|p| format!("Shop::{p}").into_boxed_str()).into(),
        omitted: 0,
    };
    let violations = Box::new([cycle(["Sales", "Shared", "Sales"]), cycle(["Shared", "Sales", "Shared"])]);
    let expected = archforge_engine::InvalidStoredModel { violations, total: 2 };
    assert_eq!(session.invalid(), Some(&archforge_engine::Reason::InvalidStoredModel(Box::new(expected))));
    id(&mut session, "uml.package.add", json!({ "name": "Billing" }));
    assert!(session.invalid().is_some(), "an edit runs, and the mark stays");
    let fake = archforge_notations::fake::NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    assert_eq!(archforge_notations::fake::NOTATIONS.invalid_stored(fake.doc()), None, "a composition without a check finds nothing");
}

/// AR-635: a stored merge whose merged or receiving package is not in the model, as a damaged or
/// hand-edited project may hold it, cannot be rebuilt safely, so opening it is refused through the
/// open-failure path, with the reference to nothing named: never opened, marked or the merge
/// dropped. The same rows with both packages there open.
#[test]
fn a_stored_merge_whose_package_is_missing_is_refused_on_opening() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let [sales, shared] = ["Sales", "Shared"].map(|n| id(&mut s, "uml.package.add", json!({ "name": n })));
    let at = s.token();
    let merge =
        json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": { "history": at.history, "revision": at.revision } });
    let merge = Uuid::parse(&id(&mut s, "uml.package-merge.add", merge)).unwrap();
    let (tables, junctions) = NOTATIONS.storage();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    assert!(NOTATIONS.session_from_rows(&saved, ids(1 << 41)).is_ok(), "both packages there");
    let missing = ids(1 << 50)();
    // Shared gone from the merge's own row; Sales gone as the package that holds the merge.
    let mut merged_gone = saved.clone();
    let row = tables.iter().position(|t| t.class == archforge_uml::PACKAGE_MERGE).unwrap();
    let shared = Cell::Id(Uuid::parse(&shared).unwrap());
    merged_gone.tables[row].iter_mut().flatten().filter(|c| **c == shared).for_each(|c| *c = Cell::Id(missing));
    let mut receiving_gone = saved.clone();
    let held = junctions.iter().position(|j| j.prop == archforge_uml::package::PACKAGE_MERGE).unwrap();
    receiving_gone.junctions[held].iter_mut().filter(|(_, _, c)| *c == Cell::Id(merge)).for_each(|(owner, _, _)| *owner = missing);
    for (what, damaged) in [("merged", merged_gone), ("receiving", receiving_gone)] {
        assert_ne!(damaged, saved, "{what}: the package's reference changed");
        let Err(refused) = NOTATIONS.session_from_rows(&damaged, ids(1 << 41)) else { panic!("{what}: a merge to nothing opened") };
        assert!(matches!(&refused, OpenError::Unreadable(why) if why.contains(&missing.to_string())), "{what}: {refused:?}");
    }
}

/// A project of both notations with one of each figure the canvas asks its notation about
/// (AR-784): UML's nested package, classes, a qualified binary association, an n-ary association
/// with its diamond, an association class with its card and a generalization set with its label,
/// all on one class diagram; ER's two tables and a relationship on a schema's diagram.
struct Figures {
    s: Session,
    package: Obj,
    package_node: Obj,
    class: Obj,
    class_node: Obj,
    association: Obj,
    end: Obj,
    qualifier: Obj,
    nary: Obj,
    leg: Obj,
    association_class: Obj,
    generalization: Obj,
    set: Obj,
    label_node: Obj,
    schema: Obj,
    entity: Obj,
    entity_node: Obj,
    relationship: Obj,
}

/// [`Figures`], each made through its notation's commands.
fn figures() -> Figures {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let shop = id(&mut s, "uml.package.add", json!({ "name": "shop" }));
    let inner = id(&mut s, "uml.package.add", json!({ "name": "inner", "parent": shop }));
    let class = |s: &mut Session, name: &str| id(s, "uml.class.add", json!({ "package": shop, "name": name }));
    let (order, line, product, card, bank) =
        (class(&mut s, "Order"), class(&mut s, "Line"), class(&mut s, "Product"), class(&mut s, "Card"), class(&mut s, "Bank"));
    let association = id(&mut s, "uml.association.add", json!({ "from": order, "to": line }));
    let qualifier = id(&mut s, "uml.qualifier.add", json!({ "association": association, "end": 0, "name": "lineNo" }));
    let nary = id(&mut s, "uml.association.add-nary", json!({ "classes": [order, line, product] }));
    let association_class = id(&mut s, "uml.association-class.add", json!({ "from": order, "to": product }));
    let generalization = id(&mut s, "uml.generalization.add", json!({ "specific": card, "general": order }));
    let other = id(&mut s, "uml.generalization.add", json!({ "specific": bank, "general": order }));
    let set = id(&mut s, "uml.generalization-set.add", json!({ "generalizations": [generalization, other], "name": "method" }));
    let d = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": "shop" }));
    let place = |s: &mut Session, element: &str, x: f64| id(s, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 0.0 }));
    let package_node = place(&mut s, &inner, 0.0);
    let class_node = place(&mut s, &order, 300.0);
    for (i, c) in [&line, &product, &card, &bank].into_iter().enumerate() {
        place(&mut s, c, 600.0 + 300.0 * i as f64);
    }
    place(&mut s, &nary, 900.0);
    place(&mut s, &association_class, 1200.0);
    id(&mut s, "uml.generalization-set.place", json!({ "diagram": d, "set": set, "x": 300.0, "y": 400.0 }));
    let schema = id(&mut s, "er.schema.add", json!({ "name": "sales" }));
    let customer = id(&mut s, "er.entity.add", json!({ "schema": schema, "name": "customer" }));
    let invoice = id(&mut s, "er.entity.add", json!({ "schema": schema, "name": "invoice" }));
    let relationship =
        id(&mut s, "er.relationship.add", json!({ "from": customer, "to": invoice, "from_end": "exactly-one", "to_end": "zero-or-more" }));
    let er = id(&mut s, "diagram.add", json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema }));
    let entity_node = id(&mut s, "diagram.place", json!({ "diagram": er, "element": customer, "x": 0.0, "y": 0.0 }));
    let st = s.doc();
    let o = |id: &str| st.by_uuid(Uuid::parse(id).unwrap()).unwrap();
    let (association, nary, set) = (o(&association), o(&nary), o(&set));
    let end = archforge_uml::figures::member_ends(st, association).unwrap()[0];
    let leg = archforge_uml::nary::ends(st, nary)[0];
    let label_node = archforge_uml::generalization_sets::label_node(st, o(&d), set).unwrap();
    Figures {
        package: o(&inner),
        package_node: o(&package_node),
        class: o(&order),
        class_node: o(&class_node),
        association,
        end,
        qualifier: o(&qualifier),
        nary,
        leg,
        association_class: o(&association_class),
        generalization: o(&generalization),
        set,
        label_node,
        schema: o(&schema),
        entity: o(&customer),
        entity_node: o(&entity_node),
        relationship: o(&relationship),
        s,
    }
}

/// The answer of each of `elements` as its own notation gives it.
fn told<T>(f: &Figures, elements: &[Obj], own: impl Fn(&dyn Notation, &Store, Obj) -> T) -> Vec<T> {
    let (st, view) = (f.s.doc(), f.s.view());
    elements.iter().map(|e| own(view.of_element(st, *e).unwrap(), st, *e)).collect()
}

/// [`told`], asked through the project's view too, which must give the same answers.
fn answers<T: PartialEq + std::fmt::Debug>(
    f: &Figures,
    elements: &[Obj],
    own: impl Fn(&dyn Notation, &Store, Obj) -> T,
    viewed: impl Fn(&ProjectView, &Store, Obj) -> T,
) -> Vec<T> {
    let told = told(f, elements, own);
    let (st, view) = (f.s.doc(), f.s.view());
    assert_eq!(elements.iter().map(|e| viewed(view, st, *e)).collect::<Vec<_>>(), told, "the view asks each element's notation");
    told
}

/// A click on an n-ary association's leg selects its association, the diamond and every leg
/// being the one element (AR-128); anything else of UML or ER selects itself, ER answering by
/// default; something no notation holds selects itself.
#[test]
fn a_click_selects_what_its_notation_says_the_figure_stands_for() {
    let f = figures();
    let uml = answers(&f, &[f.leg, f.nary, f.end, f.association, f.class], |n, st, e| n.selects_as(st, e), |v, st, e| v.selects_as(st, e));
    assert_eq!(uml, [f.nary, f.nary, f.end, f.association, f.class]);
    let er = answers(&f, &[f.entity, f.relationship, f.schema], |n, st, e| n.selects_as(st, e), |v, st, e| v.selects_as(st, e));
    assert_eq!(er, [f.entity, f.relationship, f.schema]);
    assert_eq!(f.s.view().selects_as(f.s.doc(), f.class_node), f.class_node, "a node belongs to no notation");
}

/// A selected qualifier draws its association selected with it (AR-127, AR-803); nothing else of
/// UML, and nothing of ER, by default, draws another figure selected.
#[test]
fn a_selected_qualifier_draws_its_association_selected_and_nothing_else_does() {
    let f = figures();
    let uml = answers(
        &f,
        &[f.qualifier, f.end, f.association, f.class, f.leg],
        |n, st, e| n.drawn_selected_with(st, e),
        |v, st, e| v.drawn_selected_with(st, e),
    );
    assert_eq!(uml, [Some(f.association), None, None, None, None]);
    let er = answers(&f, &[f.entity, f.relationship], |n, st, e| n.drawn_selected_with(st, e), |v, st, e| v.drawn_selected_with(st, e));
    assert_eq!(er, [None, None]);
    assert_eq!(f.s.view().drawn_selected_with(f.s.doc(), f.class_node), None, "a node belongs to no notation");
}

/// A line keeps its end handles unless a node shows its element, by default, so for ER's
/// relationship and table and for what no notation holds; UML's association class keeps them
/// beside its card, and an n-ary association's leg has none, moving only its class end by its own
/// handle (AR-128).
#[test]
fn a_line_shows_end_handles_unless_its_notation_says_it_has_none() {
    let f = figures();
    let uml = answers(
        &f,
        &[f.association, f.association_class, f.leg, f.nary, f.class],
        |n, st, e| n.line_handles(st, e),
        |v, st, e| v.line_handles(st, e),
    );
    assert_eq!(uml, [true, true, false, false, false]);
    let er = answers(&f, &[f.relationship, f.entity], |n, st, e| n.line_handles(st, e), |v, st, e| v.line_handles(st, e));
    assert_eq!(er, [true, false]);
    // What no notation holds takes the default rule: a node, which no node shows, keeps them.
    assert!(f.s.view().line_handles(f.s.doc(), f.class_node), "a node belongs to no notation");
}

/// An element is drawn as a card when one of its notation's kinds shows its class as nodes, by
/// default and so for ER's table but not its relationship; UML's binary association is a line,
/// though an n-ary one's diamond is a card (AR-128).
#[test]
fn an_element_is_drawn_as_a_card_as_its_notation_says() {
    let f = figures();
    let elements = [f.class, f.association_class, f.nary, f.association, f.generalization, f.package];
    let uml = answers(&f, &elements, |n, st, e| n.drawn_as_card(st, e), |v, st, e| v.drawn_as_card(st, e));
    assert_eq!(uml, [true, true, true, false, false, true]);
    let er = answers(&f, &[f.entity, f.relationship, f.schema], |n, st, e| n.drawn_as_card(st, e), |v, st, e| v.drawn_as_card(st, e));
    assert_eq!(er, [true, false, false]);
    assert!(!f.s.view().drawn_as_card(f.s.doc(), f.class_node), "a node belongs to no notation");
}

/// A package's card is drawn, and hit, under the other figures (AR-570), its node so through the
/// view; nothing else of UML, and nothing of ER by default.
#[test]
fn a_packages_card_is_drawn_behind_and_nothing_else_is() {
    let f = figures();
    let uml = told(&f, &[f.package, f.class, f.association, f.set], |n, st, e| n.drawn_behind(st, e));
    assert_eq!(uml, [true, false, false, false]);
    let er = told(&f, &[f.schema, f.entity, f.relationship], |n, st, e| n.drawn_behind(st, e));
    assert_eq!(er, [false, false, false]);
    let (st, view) = (f.s.doc(), f.s.view());
    let nodes = [f.package_node, f.class_node, f.label_node, f.entity_node].map(|n| view.node_drawn_behind(st, n));
    assert_eq!(nodes, [true, false, false, false]);
    assert!(!view.node_drawn_behind(st, f.package), "an element is no node");
}

/// A generalization set's node holds its label, drawn with its lines (AR-129), its node so through
/// the view; nothing else of UML, and nothing of ER by default.
#[test]
fn a_generalization_sets_node_holds_a_label_and_no_other_does() {
    let f = figures();
    let uml = told(&f, &[f.set, f.generalization, f.class, f.package], |n, st, e| n.is_label(st, e));
    assert_eq!(uml, [true, false, false, false]);
    let er = told(&f, &[f.entity, f.relationship, f.schema], |n, st, e| n.is_label(st, e));
    assert_eq!(er, [false, false, false]);
    let (st, view) = (f.s.doc(), f.s.view());
    let nodes = [f.label_node, f.class_node, f.package_node, f.entity_node].map(|n| view.node_is_label(st, n));
    assert_eq!(nodes, [true, false, false, false]);
    assert!(!view.node_is_label(st, f.set), "an element is no node");
}

/// AR-586: a binding whose diagram or owner the project does not hold, or which names none, is
/// refused as the project opens, typed and naming it, before anything is built; one that names
/// what the project holds opens.
#[test]
fn a_binding_that_names_nothing_refuses_its_model_before_anything_is_built() {
    use archforge_notations::{BindingEnd, BrokenBinding, NOTATIONS, check_bindings_in_rows};
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let (tables, junctions) = NOTATIONS.storage();
    let fresh = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    assert_eq!(check_bindings_in_rows(&fresh, &tables), Ok(()));
    let at = tables.iter().position(|t| t.name == "diagram_default_diagram_binding").unwrap();
    let column = |name| tables[at].columns.iter().position(|c| c.name == name).unwrap();
    let Cell::Id(binding) = fresh.tables[at][0][column("id")] else { panic!("the binding has an id") };
    let gone = Uuid::v7(1_761_670_800_000, [7; 10]);
    for (name, cell, end, names) in [
        ("default_diagram", Cell::Id(gone), BindingEnd::Diagram, Some(gone)),
        ("default_diagram", Cell::Null, BindingEnd::Diagram, None),
        ("owner_element", Cell::Id(gone), BindingEnd::Owner, Some(gone)),
    ] {
        let mut broken = fresh.clone();
        broken.tables[at][0][column(name)] = cell;
        let mut built = false;
        let why = NOTATIONS.session_from_rows_repaired(&broken, ids(1 << 40), |_| built = true).err().unwrap();
        assert!(!built, "nothing is built from refused rows");
        assert_eq!(why, OpenError::BrokenBindings(vec![BrokenBinding { binding, end, names }]), "{name}");
    }
    let mut both = fresh.clone();
    for name in ["owner_element", "default_diagram"] {
        both.tables[at][0][column(name)] = Cell::Id(gone);
    }
    let said = format!("the default-diagram binding {binding} names the owner {gone}, which the project does not hold, and so do 1 more");
    assert_eq!(NOTATIONS.session_from_rows(&both, ids(1 << 40)).err().unwrap().to_string(), said);
}

/// A commit check for the test alone: it refuses a change that leaves a diagram named Refused.
fn no_diagram_named_refused(st: &Store, _: &archforge_mof::Delta) -> Result<(), CommandError> {
    let named = |o: Obj| st.get(o, archforge_diagram::diagram::NAME).ok().and_then(|v| v.as_str().map(|n| n == "Refused"));
    let refused = st.alive().any(|o| st.class_of(o).ok() == Some(archforge_diagram::DIAGRAM) && named(o) == Some(true));
    if refused { Err(CommandError::new("no diagram is named Refused")) } else { Ok(()) }
}

/// A default removed with a new empty replacement whose commit is refused is taken back whole: no
/// diagram made is left, the binding names the old default, which stays, and no undo step is kept.
/// The same session keeps one under another name, so the check alone refused it (AR-641).
#[test]
fn a_new_replacement_whose_commit_is_refused_is_taken_back_whole() {
    let mut st = NOTATIONS.store(ids(0)).unwrap();
    st.create(archforge_core::MODEL).unwrap();
    let checked = archforge_notations::NOTATIONS.registry_checked(no_diagram_named_refused).unwrap();
    let mut s = Session::with_view(checked, st, 1, Options::default(), archforge_notations::NOTATIONS.view());
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    let d = id(&mut s, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": "Sales" }));
    let (tables, junctions) = NOTATIONS.storage();
    let state =
        |s: &Session| (rows::snapshot(s.doc(), &tables, &junctions).unwrap(), s.token(), s.undo_label().map(str::to_string), s.undo_revision());
    let remove = |s: &Session, name: &str| {
        let at = s.token();
        json!({ "diagram": d, "create_replacement": { "name": name }, "expected_revision": { "history": at.history, "revision": at.revision } })
    };
    let before = state(&s);
    let Err(archforge_engine::EngineError::Failed { error, .. }) = s.execute("diagram.remove", &remove(&s, "Refused")) else {
        panic!("the commit check refuses the new replacement")
    };
    assert_eq!(error.message, "no diagram is named Refused");
    assert!(state(&s) == before, "no diagram made, the binding as it was, no undo step");
    let kept = s.execute("diagram.remove", &remove(&s, "Sales map")).unwrap().value;
    assert_eq!((&kept["diagram"], &kept["created"]), (&json!(d), &json!(true)));
}

/// The product's commands check every change against the UML merges it affects as it is about to be
/// kept (401-16), wired by the notations: a package moved into the package that merges it is
/// refused about no parameter with nothing kept, as `merge.general.C3`; the commands with a check
/// of the test's own run that one in its place, so the same move is made.
#[test]
fn the_products_commands_refuse_a_change_that_breaks_a_merges_packages() {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let [sales, shared] = ["Sales", "Shared"].map(|n| id(&mut s, "uml.package.add", json!({ "name": n })));
    let at = s.token();
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": { "history": at.history, "revision": at.revision } });
    id(&mut s, "uml.package-merge.add", p);
    let label = s.undo_label().map(str::to_string);
    let moved = json!({ "package": shared, "to": sales });
    let Err(archforge_engine::EngineError::Failed { error, .. }) = s.execute("uml.package.move", &moved) else { panic!("the move is refused") };
    assert_eq!(error.key, None, "{}", error.message);
    assert!(error.message.starts_with("merge.general.C3: "), "{}", error.message);
    assert_eq!(s.undo_label().map(str::to_string), label, "no undo step");
    let mut st = NOTATIONS.store(ids(1 << 40)).unwrap();
    st.create(archforge_core::MODEL).unwrap();
    let mut other = Session::with_view(NOTATIONS.registry_checked(|_, _| Ok(())).unwrap(), st, 1, Options::default(), NOTATIONS.view());
    let [sales, shared] = ["Sales", "Shared"].map(|n| id(&mut other, "uml.package.add", json!({ "name": n })));
    let at = other.token();
    let p = json!({ "receiving_package": sales, "merged_package": shared, "expected_revision": { "history": at.history, "revision": at.revision } });
    id(&mut other, "uml.package-merge.add", p);
    other.execute("uml.package.move", &json!({ "package": shared, "to": sales })).unwrap();
}

/// A commit check for the test alone: it keeps no change.
fn nothing_kept(_: &Store, _: &archforge_mof::Delta) -> Result<(), CommandError> {
    Err(CommandError::new("nothing is kept"))
}

/// AR-790: the steps a project takes as it opens are each notation's own, taken through the
/// registry: a model from before the root package gets its packages put into the root as one step
/// that can be undone, a model that needs none gets no step, and a refused step changes nothing
/// and is said in English, with the reason.
#[test]
fn each_notation_takes_its_own_step_as_a_project_opens_and_a_refused_one_is_said() {
    // Two packages at the top level, no root package: as older projects saved them.
    let older = |registry| {
        let mut st = NOTATIONS.store(ids(0)).unwrap();
        let model = st.create(archforge_core::MODEL).unwrap();
        st.set(model, archforge_core::named_element::NAME, Value::str("Shop")).unwrap();
        for name in ["Sales", "Billing"] {
            let p = st.create(archforge_uml::PACKAGE).unwrap();
            st.set(p, archforge_uml::named_element::NAME, Value::str(name)).unwrap();
            st.push(model, archforge_core::model::MEMBER, Value::Ref(p)).unwrap();
        }
        Session::with_view(registry, st, 1, Options::default(), archforge_notations::NOTATIONS.view())
    };
    let mut s = older(NOTATIONS.registry().unwrap());
    assert_eq!(archforge_notations::NOTATIONS.open_steps(&mut s), Vec::<String>::new());
    let root = archforge_uml::commands::root_package(s.doc()).expect("the root is made");
    assert_eq!(archforge_core::name_of(s.doc(), root), "Shop");
    let held: Vec<String> = archforge_uml::commands::subpackages(s.doc(), root).into_iter().map(|p| archforge_core::name_of(s.doc(), p)).collect();
    assert_eq!(held, ["Sales", "Billing"]);
    assert_eq!(s.undo_label(), Some("Make the root package"), "one step, to be undone");
    // Once there is a root, and in a model with no package, no step is taken.
    let revision = s.revision();
    assert_eq!(archforge_notations::NOTATIONS.open_steps(&mut s), Vec::<String>::new());
    assert_eq!(s.revision(), revision);
    let mut fresh = NOTATIONS.new_project_session("Shop", ids(1 << 40)).unwrap();
    let revision = fresh.revision();
    assert_eq!(archforge_notations::NOTATIONS.open_steps(&mut fresh), Vec::<String>::new());
    assert_eq!((fresh.revision(), fresh.undo_label()), (revision, None));
    // A refused step leaves the model as it was and says what it could not do, and why.
    let mut refused = older(archforge_notations::NOTATIONS.registry_checked(nothing_kept).unwrap());
    let said = archforge_notations::NOTATIONS.open_steps(&mut refused);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("the model's packages could not be put under its root package: "), "{said:?}");
    assert!(said[0].contains("nothing is kept"), "{said:?}");
    assert_eq!((archforge_uml::commands::root_package(refused.doc()), refused.undo_label()), (None, None));
    assert_eq!(archforge_uml::commands::packages(refused.doc()).len(), 2);
}

/// A session of Shop with a package Sales of `classes` classes, each class a packaged element: its
/// id and Sales's.
fn shop_of(classes: usize) -> (Session, String) {
    let mut s = NOTATIONS.new_project_session("Shop", ids(0)).unwrap();
    let sales = id(&mut s, "uml.package.add", json!({ "name": "Sales" }));
    for c in 0..classes {
        id(&mut s, "uml.class.add", json!({ "package": sales, "name": format!("C{c}") }));
    }
    (s, sales)
}

/// 398-C: the interface thread takes a worker's copy only of a model within the snapshot's records,
/// the handles the store has given out counted before the copy is made: one over the cap is refused
/// with no copy taken, as the limit reached, its count and its cap.
#[test]
fn a_model_over_the_snapshot_records_is_refused_before_a_copy_is_taken() {
    use archforge_uml::limits::{LimitReached, Limits, Resource};
    let (s, _) = shop_of(3);
    let held = s.doc().len() as u64;
    let copies = archforge_mof::store::frozen_here();
    let at_cap = Limits { snapshot_records: held, ..Limits::DESIGN };
    assert!(archforge_notations::freeze_within(s.doc(), &at_cap).is_ok(), "the cap itself is within it");
    assert_eq!(archforge_mof::store::frozen_here(), copies + 1);
    let under = Limits { snapshot_records: held - 1, ..Limits::DESIGN };
    let refused = archforge_notations::freeze_within(s.doc(), &under).unwrap_err();
    assert_eq!(refused, LimitReached { resource: Resource::SnapshotRecords, attempted: held, cap: held - 1 });
    assert_eq!(archforge_mof::store::frozen_here(), copies + 1, "no copy was taken of the model over the cap");
}

/// 398-C: the worker's store is rebuilt from the copy as it was frozen: the same ids, names and
/// references, whatever the session does after the copy; taking and rebuilding it leaves the
/// session's revision and history as they were.
#[test]
fn the_worker_store_is_the_model_as_frozen_and_the_session_is_untouched() {
    use archforge_uml::limits::{Budget, Limits};
    let (mut s, sales) = shop_of(3);
    let (tables, junctions) = NOTATIONS.storage();
    let source = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let before = (s.revision(), s.history(), s.counter(), s.can_undo(), s.undo_label(), s.is_dirty());
    let frozen = archforge_notations::freeze_within(s.doc(), &Limits::DESIGN).unwrap();
    assert_eq!((s.revision(), s.history(), s.counter(), s.can_undo(), s.undo_label(), s.is_dirty()), before, "the copy changes no session");
    // Edits after the copy: Sales renamed and a package added.
    s.execute("uml.package.rename", &json!({ "package": sales, "name": "Billing" })).unwrap();
    id(&mut s, "uml.package.add", json!({ "name": "Stock" }));
    let after = (s.revision(), s.history(), s.counter(), s.can_undo(), s.undo_label(), s.is_dirty());
    let st = NOTATIONS.store_from_frozen(&frozen, &Limits::DESIGN, &mut Budget::new()).unwrap();
    assert_eq!((s.revision(), s.history(), s.counter(), s.can_undo(), s.undo_label(), s.is_dirty()), after, "the rebuild changes no session");
    assert_eq!(rows::snapshot(&st, &tables, &junctions).unwrap(), source, "every id, name and reference as frozen");
    let package = st.by_uuid(Uuid::parse(&sales).unwrap()).unwrap();
    assert_eq!(archforge_core::name_of(&st, package), "Sales");
    let names: Vec<String> = archforge_uml::commands::packages(&st).into_iter().map(|p| archforge_core::name_of(&st, p)).collect();
    assert!(!names.contains(&"Stock".to_string()), "{names:?}");
    let classes = st.list(package, archforge_uml::package::PACKAGED_ELEMENT).unwrap();
    assert_eq!(classes.len(), 3, "Sales's classes, referred to as they were");
    assert_eq!(st.live() + 1, s.doc().live(), "the package added after the copy is not in it");
}

/// The cells of `rows` that refer to an object, and the bytes they hold as the snapshot accounts
/// them: each table row's `Vec` and cells, each list row's tuple, every text's length, and the ranks
/// and marks of the lists.
fn held_by(rows: &rows::Rows) -> (u64, u64) {
    let text = |c: &Cell| if let Cell::Text(t) = c { t.len() } else { 0 };
    let mut references = rows.junctions.iter().flatten().filter(|(_, _, c)| matches!(c, Cell::Id(_))).count();
    let mut bytes = rows.junctions.iter().flatten().map(|(_, _, c)| size_of::<(Uuid, u32, Cell)>() + text(c)).sum::<usize>();
    for row in rows.tables.iter().flatten() {
        // A row's first cell is its own id, which refers to nothing.
        references += row.iter().skip(1).filter(|c| matches!(c, Cell::Id(_))).count();
        bytes += size_of::<Vec<Cell>>() + row.iter().map(|c| size_of::<Cell>() + text(c)).sum::<usize>();
    }
    let order = &rows.order;
    bytes += order.ranks.iter().flatten().map(|rank| size_of_val(rank) + if rank.bytes().len() > 7 { rank.bytes().len() } else { 0 }).sum::<usize>();
    bytes += order.marks.iter().flatten().map(size_of_val).sum::<usize>() + order.tree.map_or(0, |tree| size_of_val(&tree));
    (references as u64, bytes as u64)
}

/// 398-C: the worker counts the copy's reference edges and accounted bytes, without building its
/// rows, as the rows built hold them; a count at its cap is within it, one past it is refused
/// before a row is built, and the walk stops at the first object past a cap.
#[test]
fn the_snapshot_references_and_bytes_are_refused_one_past_their_caps() {
    use archforge_mof::rows::Account;
    use archforge_notations::SnapshotError;
    use archforge_uml::limits::{Budget, LimitReached, Limits, Resource, Stopped};
    let (mut s, sales) = shop_of(3);
    let (tables, junctions) = NOTATIONS.storage();
    // Who owns whom is marked, and a list; an entry put between two others has a longer rank each time.
    let again = id(&mut s, "uml.package.add", json!({ "name": "Again" }));
    s.execute("uml.package.move", &json!({ "package": again, "to": sales })).unwrap();
    let class = id(&mut s, "uml.class.add", json!({ "package": again, "name": "List" }));
    let attributes = ["a", "b", "c", "d"].map(|name| id(&mut s, "uml.attribute.add", json!({ "class": class, "name": name })));
    for turn in 0..200 {
        s.execute("uml.attribute.move", &json!({ "attribute": attributes[1 + turn % 3], "at": 1 })).unwrap();
    }
    let frozen = archforge_notations::freeze_within(s.doc(), &Limits::DESIGN).unwrap();
    let order = frozen.rows(&tables, &junctions).unwrap().order;
    assert!(order.tree.is_some() && order.marks.iter().flatten().count() > 0);
    assert!(order.ranks.iter().flatten().any(|rank| rank.bytes().len() > 7), "a long rank");
    let all = frozen.account(&tables, &junctions, Account { references: u64::MAX, bytes: u64::MAX }).unwrap();
    assert_eq!((all.references, all.bytes), held_by(&frozen.rows(&tables, &junctions).unwrap()), "counted as the rows hold them");
    assert!(all.references > 4, "{all:?}");
    // The walk stops after the first object past a cap.
    let first = frozen.account(&tables, &junctions, Account { references: 0, bytes: u64::MAX }).unwrap();
    assert!(first.references > 0 && first.references < all.references, "{first:?} of {all:?}");
    let first = frozen.account(&tables, &junctions, Account { references: u64::MAX, bytes: 0 }).unwrap();
    assert!(first.bytes > 0 && first.bytes < all.bytes, "{first:?} of {all:?}");
    let rebuilt = |limits: Limits| NOTATIONS.store_from_frozen(&frozen, &limits, &mut Budget::new());
    let at = Limits { snapshot_references: all.references, snapshot_bytes: all.bytes, ..Limits::DESIGN };
    assert!(rebuilt(at).is_ok(), "both caps themselves are within them");
    for (resource, held, limits) in [
        (Resource::SnapshotReferences, all.references, Limits { snapshot_references: all.references - 1, ..at }),
        (Resource::SnapshotBytes, all.bytes, Limits { snapshot_bytes: all.bytes - 1, ..at }),
    ] {
        let cap = limits.cap(resource);
        let Err(SnapshotError::Stopped(Stopped::Limit(LimitReached { resource: reached, attempted, cap: told }))) = rebuilt(limits) else {
            panic!("{resource:?} one past its cap is refused")
        };
        assert_eq!((reached, told), (resource, cap));
        assert!(attempted > cap && attempted <= held, "{attempted} against {cap}");
    }
}

/// 398-C: the restore ticks the request's budget once as each object is made and once as its values
/// are set, so a cancel is seen during the restore, as cancelled, with no store given back.
#[test]
fn a_cancel_during_the_restore_stops_it_as_cancelled() {
    use archforge_uml::limits::{Budget, CANCEL_EVERY, Limits, Stopped};
    use std::sync::atomic::AtomicBool;
    let (s, _) = shop_of(150);
    let frozen = archforge_notations::freeze_within(s.doc(), &Limits::DESIGN).unwrap();
    let (go, stop) = (AtomicBool::new(false), AtomicBool::new(true));
    let mut budget = Budget::cancellable(&Limits::DESIGN, &go);
    let st = NOTATIONS.store_from_frozen(&frozen, &Limits::DESIGN, &mut budget).unwrap();
    assert_eq!(budget.spent(), 2 * st.live() as u64, "two units for each object");
    let mut budget = Budget::cancellable(&Limits::DESIGN, &stop);
    let stopped = NOTATIONS.store_from_frozen(&frozen, &Limits::DESIGN, &mut budget).unwrap_err();
    assert_eq!(stopped, archforge_notations::SnapshotError::Stopped(Stopped::Cancelled));
    assert_eq!(budget.spent(), CANCEL_EVERY - 1, "stopped during the restore, once the flag was read");
}
