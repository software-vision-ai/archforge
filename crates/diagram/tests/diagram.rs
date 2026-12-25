//! The diagram metamodel through the engine over the MOF core's toy metamodel, with a test notation
//! whose diagrams show classes as nodes and generalizations as edges: every command's round trip,
//! refusals that change nothing, the cascades, the grid, the rules over hand-made data, the sweep,
//! and seeded random sequences; and a project's view with preview tokens given and spent.
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::sync::Arc;

use archforge_diagram::rules::problems;
use archforge_diagram::*;
use archforge_engine::testing::sweep_with;
use archforge_engine::{Document, EngineError, Options, Registry, Session};
use archforge_mof::schema::{Column, Junction, Table};
use archforge_mof::toy::{self, CLASS, GENERALIZATION, PACKAGE, ToySlabs};
use archforge_mof::{ClassId, CompositeSlabs, Obj, Problem, PropId, Store, Uuid, Value, rows};
use serde_json::{Value as Json, json};

#[derive(Debug, Clone, PartialEq, Default)]
struct TestView {
    selection: Vec<Obj>,
    open: Option<Obj>,
    needs_element: bool,
    layout: arrange::Layout,
}

impl archforge_engine::View<Store> for TestView {
    fn retain_valid(&mut self, doc: &Store) {
        self.selection.retain(|o| doc.is_alive(*o));
        if self.open.is_some_and(|d| !doc.is_alive(d)) {
            self.open = None;
        }
    }
}

impl DiagramView for TestView {
    fn open_diagram(&self) -> Option<Obj> {
        self.open
    }
    fn set_open_diagram(&mut self, diagram: Option<Obj>) {
        self.open = diagram;
    }
    fn selection_mut(&mut self) -> &mut Vec<Obj> {
        &mut self.selection
    }
    fn kinds(&self) -> Vec<&'static str> {
        vec!["toy.class"]
    }
    fn home(&self, _: &Store) -> Result<Option<(Obj, PropId)>, String> {
        Ok(None)
    }
    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String> {
        (store.class_of(element) != Ok(PACKAGE)).then(|| format!("a {kind} diagram is not of a class"))
    }
    fn shows(&self, _: &str, class: ClassId) -> bool {
        class == CLASS
    }
    fn connects(&self, _: &str, class: ClassId) -> bool {
        class == GENERALIZATION
    }
    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        if store.class_of(element).ok()? != GENERALIZATION {
            return None;
        }
        let specific = store.container(element).ok()??.0;
        let general = store.get(element, toy::GENERALIZATION_GENERAL).ok()?.as_ref()?;
        Some((specific, general))
    }
    /// A diagram needs its package where the view says so.
    fn needs_element(&self, _: &str) -> bool {
        self.needs_element
    }
    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        if class == GENERALIZATION { &["general"] } else { &[] }
    }
    fn default_size(&self, _: ClassId) -> (f64, f64) {
        (120.0, 80.0)
    }
    fn layout(&self, _: &str, _: Option<&str>) -> arrange::Layout {
        self.layout
    }
}

type S = Session<Store, TestView>;

fn store() -> Store {
    let universe = universe_with(vec![toy::metamodel().unwrap()]).unwrap();
    let slabs = with_slabs(CompositeSlabs::new().with(toy::INDEX, Box::new(ToySlabs::default())).unwrap()).unwrap();
    Store::new(universe, Box::new(slabs), toy::counter_ids())
}

fn registry() -> Arc<Registry<Store, TestView>> {
    let mut specs = archforge_engine::cmd::edit::specs();
    specs.extend(commands::specs::<TestView>());
    Registry::new(specs).unwrap()
}

/// A package with three classes, `B` and `C` generalizing `A`.
struct Model {
    package: Obj,
    a: Obj,
    b: Obj,
    c: Obj,
    b_gen: Obj,
    c_gen: Obj,
}

fn model(st: &mut Store) -> Model {
    let package = st.create(PACKAGE).unwrap();
    st.set(package, toy::NAMED_ELEMENT_NAME, Value::str("p")).unwrap();
    let class = |st: &mut Store, name: &str| {
        let c = st.create(CLASS).unwrap();
        st.set(c, toy::NAMED_ELEMENT_NAME, Value::str(name)).unwrap();
        st.push(package, toy::PACKAGE_PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
        c
    };
    let (a, b, c) = (class(st, "A"), class(st, "B"), class(st, "C"));
    let generalize = |st: &mut Store, specific: Obj, general: Obj| {
        let g = st.create(GENERALIZATION).unwrap();
        st.set(g, toy::GENERALIZATION_GENERAL, Value::Ref(general)).unwrap();
        st.push(specific, toy::CLASS_GENERALIZATION, Value::Ref(g)).unwrap();
        g
    };
    let (b_gen, c_gen) = (generalize(st, b, a), generalize(st, c, a));
    Model { package, a, b, c, b_gen, c_gen }
}

fn session() -> (S, Model) {
    let mut st = store();
    let m = model(&mut st);
    (Session::new(registry(), st, 1, Options::default()), m)
}

fn id(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    let out = s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value.get("id").and_then(Json::as_str).unwrap_or_default().to_string()
}

/// A diagram of the package with nodes for A and B, the edge for B's generalization, a label on
/// it, a note anchored to A and a style on A.
struct Sample {
    diagram: String,
    a: String,
    b: String,
    edge: String,
    label: String,
    note: String,
    anchor: String,
}

fn sample(s: &mut S, m: &Model) -> Sample {
    let st = s.doc();
    let (package, a, b, b_gen) = (id(st, m.package), id(st, m.a), id(st, m.b), id(st, m.b_gen));
    let diagram = run(s, "diagram.add", json!({ "kind": "toy.class", "element": package, "name": "overview" }));
    let a = run(s, "diagram.place", json!({ "diagram": diagram, "element": a, "x": 100, "y": 100 }));
    let b = run(s, "diagram.place", json!({ "diagram": diagram, "element": b, "x": 400, "y": 100, "width": 200, "height": 120 }));
    let edge = run(s, "diagram.connect", json!({ "diagram": diagram, "element": b_gen, "source": b, "target": a }));
    let label = run(s, "diagram.label", json!({ "edge": edge, "kind": "general", "at": "target", "dx": 4, "dy": -8 }));
    let note = run(s, "diagram.note", json!({ "diagram": diagram, "text": "the root", "x": 100, "y": 300 }));
    let anchor = run(s, "diagram.connect", json!({ "diagram": diagram, "source": note, "target": a }));
    run(s, "diagram.style", json!({ "ids": [a], "fill": "#ffeecc", "line": 2 }));
    Sample { diagram, a, b, edge, label, note, anchor }
}

type Picture = Vec<(Obj, ClassId, Option<(Obj, PropId)>, Vec<(PropId, Vec<Value>)>)>;

/// Everything observable: every live object with its class, container and stored values.
fn picture(st: &Store) -> Picture {
    let u = st.universe();
    st.alive()
        .map(|o| {
            let class = st.class_of(o).unwrap();
            let values = u
                .info(class)
                .unwrap()
                .stored
                .iter()
                .map(|p| (*p, if u.prop(*p).unwrap().is_many() { st.list(o, *p).unwrap() } else { vec![st.get(o, *p).unwrap()] }))
                .collect();
            (o, class, st.container(o).unwrap(), values)
        })
        .collect()
}

fn round_trip(s: &mut S, cmd: &str, p: &Json) {
    let before = picture(s.doc());
    s.execute(cmd, p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    let after = picture(s.doc());
    if after == before {
        return;
    }
    s.undo().unwrap_or_else(|e| panic!("undo of {cmd}: {e}"));
    assert_eq!(picture(s.doc()), before, "undo of {cmd}");
    s.redo().unwrap_or_else(|e| panic!("redo of {cmd}: {e}"));
    assert_eq!(picture(s.doc()), after, "redo of {cmd}");
}

#[test]
fn the_registry_and_the_metamodel_are_what_the_spec_says() {
    let reg = registry();
    assert!(reg.ids().filter(|i| i.starts_with("diagram.")).count() == 21 && reg.ids().any(|i| i == "view.open-diagram"));
    let m = metamodel().unwrap();
    assert_eq!(m.classes.len(), 9, "with View, the abstract end of an edge, and a package's default-diagram binding");
    assert_eq!(m.data_types.len(), 7, "the five primitives, LabelPlace and Routing");
    assert_eq!(LabelPlace::from_index(1), Some(LabelPlace::Middle));
    assert_eq!(commands::place_name(LabelPlace::Target), "target");
    assert!(TABLES.iter().any(|t| t.name == "diagram_node") && JUNCTIONS.iter().any(|j| j.name == "diagram_diagram_node" && j.ordered));
    assert_eq!(INDEX, 5);
}

#[test]
fn every_command_applies_undoes_and_redoes_to_the_identical_store() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let (c, c_gen, package) = (id(s.doc(), m.c), id(s.doc(), m.c_gen), id(s.doc(), m.package));
    let c_node = run(&mut s, "diagram.place", json!({ "diagram": sm.diagram, "element": c, "x": 700, "y": 100 }));
    let port = run(&mut s, "diagram.note", json!({ "diagram": sm.diagram, "text": "in", "x": 710, "y": 110, "parent": c_node }));
    let _ = (port, package);
    let calls: Vec<(&str, Json)> = vec![
        ("diagram.rename", json!({ "diagram": sm.diagram, "name": "classes" })),
        ("diagram.rename", json!({ "diagram": sm.diagram, "name": "" })),
        ("diagram.set-text", json!({ "node": sm.note, "text": "the root\nof all" })),
        ("diagram.move", json!({ "nodes": [sm.a, sm.b], "dx": 10, "dy": -5 })),
        ("diagram.move", json!({ "nodes": [c_node], "dx": 0, "dy": 0 })),
        ("diagram.resize", json!({ "node": sm.a, "width": 300, "height": 50 })),
        ("diagram.route", json!({ "edge": sm.edge, "points": [{ "x": 250, "y": 50 }, { "x": 300, "y": 40 }] })),
        ("diagram.route", json!({ "edge": sm.edge, "points": [] })),
        ("diagram.connect-all", json!({ "diagram": sm.diagram })),
        ("diagram.style", json!({ "ids": [sm.a, sm.edge], "name": "accent", "stroke": "#112233", "text": "#000000" })),
        ("diagram.style", json!({ "ids": [sm.a, sm.edge] })),
        ("diagram.style", json!({ "ids": [sm.diagram, sm.edge], "routing": "curved", "line": 2 })),
        ("diagram.style", json!({ "ids": [sm.edge], "routing": "right-angled", "avoid": true })),
        ("diagram.arrange", json!({ "diagram": sm.diagram })),
        ("diagram.unlabel", json!({ "label": sm.label })),
        ("diagram.disconnect", json!({ "edge": sm.anchor })),
        ("diagram.unplace", json!({ "nodes": [sm.b] })),
        ("diagram.unplace", json!({ "nodes": [c_node] })),
        ("diagram.remove", json!({ "diagram": sm.diagram })),
    ];
    for (cmd, p) in calls {
        round_trip(&mut s, cmd, &p);
        assert_eq!(problems(s.doc()), Vec::<String>::new(), "{cmd}");
    }
    let _ = c_gen;
    // What is left: nothing of the diagram, the model untouched.
    assert!(only_toy(s.doc()));
    assert!(s.view().open.is_none(), "the open diagram went with the diagram");
}

#[test]
fn connect_all_adds_the_missing_edges_once() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let (c_id, package, a_id) = (id(s.doc(), m.c), id(s.doc(), m.package), id(s.doc(), m.a));
    let c = run(&mut s, "diagram.place", json!({ "diagram": sm.diagram, "element": c_id, "x": 700, "y": 100 }));
    let out = s.execute("diagram.connect-all", &json!({ "diagram": sm.diagram })).unwrap();
    assert_eq!(out.value["added"], 1, "C's generalization; B's is shown already");
    let out = s.execute("diagram.connect-all", &json!({ "diagram": sm.diagram })).unwrap();
    assert_eq!(out.value["added"], 0);
    let got = s.execute("diagram.get", &json!({ "diagram": sm.diagram })).unwrap().value;
    assert_eq!(got["edges"].as_array().unwrap().len(), 3, "B's, the anchor, C's");
    assert_eq!(got["nodes"].as_array().unwrap().len(), 4);
    assert_eq!(got["edges"][0]["labels"][0]["at"], "target");
    assert_eq!(got["nodes"][0]["style"]["fill"], "#ffeecc");
    assert_eq!(got["nodes"][0]["style"]["line"], 2.0);
    assert!(got["nodes"][2]["text"] == "the root" && got["nodes"][2]["kind"] == "note");
    let list = s.execute("diagram.list", &json!({ "element": package })).unwrap().value;
    assert_eq!(list.as_array().unwrap().len(), 1);
    assert_eq!(s.execute("diagram.list", &json!({ "element": a_id })).unwrap().value.as_array().unwrap().len(), 0);
    let _ = c;
}

#[test]
fn refusals_name_their_key_and_change_nothing() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let (package, a, c, c_gen, b_gen) = (id(s.doc(), m.package), id(s.doc(), m.a), id(s.doc(), m.c), id(s.doc(), m.c_gen), id(s.doc(), m.b_gen));
    let other = run(&mut s, "diagram.add", json!({ "kind": "toy.class" }));
    let c_in_other = run(&mut s, "diagram.place", json!({ "diagram": other, "element": c, "x": 0, "y": 0 }));
    // Sixteen notes under B reach the deepest level; one more is refused.
    let mut parent = sm.b.clone();
    for i in 0..16 {
        parent = run(&mut s, "diagram.note", json!({ "diagram": sm.diagram, "text": format!("level {i}"), "x": 400, "y": 100, "parent": parent }));
    }
    let before = (picture(s.doc()), s.view().clone(), s.counter());
    let refused: Vec<(&str, Json)> = vec![
        ("diagram.add", json!({ "kind": "other.kind" })),
        ("diagram.add", json!({ "kind": "Toy Class" })),
        ("diagram.add", json!({ "kind": "toy.class", "element": a })),
        ("diagram.add", json!({ "kind": "toy.class", "name": " spaced" })),
        ("diagram.rename", json!({ "diagram": sm.a, "name": "x" })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": package, "x": 0, "y": 0 })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": a, "x": 0, "y": 0 })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": c, "x": 2000000, "y": 0 })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": c, "x": 0, "y": 0, "width": 5 })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": c, "x": 0, "y": 0, "parent": c_in_other })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": c, "x": 0, "y": 0, "parent": parent })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": c, "x": 0, "y": 0, "kind": "Port" })),
        ("diagram.place", json!({ "diagram": sm.diagram, "element": "not-an-id", "x": 0, "y": 0 })),
        ("diagram.note", json!({ "diagram": sm.diagram, "text": "", "x": 0, "y": 0 })),
        ("diagram.note", json!({ "diagram": sm.diagram, "text": "a\u{7}b", "x": 0, "y": 0 })),
        ("diagram.set-text", json!({ "node": sm.a, "text": "x" })),
        ("diagram.move", json!({ "nodes": [], "dx": 1, "dy": 1 })),
        ("diagram.move", json!({ "nodes": [sm.a, c_in_other], "dx": 1, "dy": 1 })),
        ("diagram.move", json!({ "nodes": [sm.a], "dx": 999_999, "dy": 0 })),
        ("diagram.move", json!({ "nodes": [sm.a], "dx": 0, "dy": -1_999_999 })),
        ("diagram.resize", json!({ "node": sm.a, "width": 10, "height": 50 })),
        ("diagram.move", json!({ "nodes": [sm.a, sm.a], "dx": 1, "dy": 1 })),
        ("diagram.resize", json!({ "node": sm.a, "width": 20000, "height": 50 })),
        ("diagram.resize", json!({ "node": sm.edge, "width": 200, "height": 50 })),
        ("diagram.unplace", json!({ "nodes": [] })),
        ("diagram.unplace", json!({ "nodes": [sm.edge] })),
        ("diagram.connect", json!({ "diagram": sm.diagram, "source": sm.a, "target": sm.b })),
        ("diagram.connect", json!({ "diagram": sm.diagram, "element": c_gen, "source": sm.a, "target": sm.b })),
        ("diagram.connect", json!({ "diagram": sm.diagram, "element": c_gen, "source": c_in_other, "target": sm.a })),
        ("diagram.connect", json!({ "diagram": sm.diagram, "element": package, "source": sm.b, "target": sm.a })),
        ("diagram.connect", json!({ "diagram": sm.diagram, "element": b_gen, "source": sm.b, "target": sm.a })),
        ("diagram.route", json!({ "edge": sm.edge, "points": [{ "x": 1 }] })),
        ("diagram.route", json!({ "edge": sm.edge, "points": [{ "x": 1, "y": 2000000 }] })),
        ("diagram.route", json!({ "edge": sm.edge, "points": (0..300).map(|i| json!({ "x": i, "y": i })).collect::<Vec<_>>() })),
        ("diagram.label", json!({ "edge": sm.anchor, "kind": "general" })),
        ("diagram.label", json!({ "edge": sm.edge, "kind": "name" })),
        ("diagram.label", json!({ "edge": sm.edge, "kind": "general" })),
        ("diagram.label", json!({ "edge": sm.edge, "kind": "general", "at": "end" })),
        ("diagram.unlabel", json!({ "label": sm.edge })),
        ("diagram.style", json!({ "ids": [sm.a], "fill": "red" })),
        ("diagram.style", json!({ "ids": [sm.a], "fill": "#12345" })),
        ("diagram.style", json!({ "ids": [sm.a], "name": "Accent Style" })),
        ("diagram.style", json!({ "ids": [sm.a], "line": 500 })),
        ("diagram.style", json!({ "ids": [sm.a], "routing": "zigzag" })),
        ("diagram.style", json!({ "ids": [] })),
        ("view.open-diagram", json!({ "diagram": sm.a })),
        ("diagram.get", json!({ "diagram": "00000000-0000-7000-8000-000000000000" })),
    ];
    for (cmd, p) in &refused {
        let e = s.execute(cmd, p).expect_err(&format!("{cmd} {p} was accepted"));
        // A handler's refusal carries the key; the engine's own refusal names the parameter.
        match &e {
            EngineError::Failed { error, .. } => assert!(error.key.is_some(), "{cmd}: {e}"),
            other => assert!(other.to_string().contains("parameter"), "{cmd}: {other}"),
        }
        assert_eq!((picture(s.doc()), s.view().clone(), s.counter()), before, "{cmd} {p} changed something");
    }
    let _ = sm.label;
}

/// The refusals of placing, a note's text, routing and a kind word carry their reason typed beside
/// the unchanged English, under the parameter each is about: an id missing or of no element, an
/// element of the wrong kind, an element not shown or shown already, a box on another diagram or
/// nested too deep, a size, a text, a box showing an element, a note's link, too many bends and a
/// point's coordinates (AR-439); a diagram's kind, a box's kind, a label's slot and a style's name
/// that is no plain word, and a diagram kind or a text slot none takes (AR-512); a new diagram's
/// element missing where its kind needs one, of no element or of a class its kind cannot be of
/// (AR-513).
#[test]
fn every_place_text_route_and_kind_refusal_carries_its_reason_typed() {
    use archforge_engine::Reason;
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let (package, a, c) = (id(s.doc(), m.package), id(s.doc(), m.a), id(s.doc(), m.c));
    let other = run(&mut s, "diagram.add", json!({ "kind": "toy.class" }));
    let c_in_other = run(&mut s, "diagram.place", json!({ "diagram": other, "element": c, "x": 0, "y": 0 }));
    let mut deep = sm.b.clone();
    for i in 0..16 {
        deep = run(&mut s, "diagram.note", json!({ "diagram": sm.diagram, "text": format!("level {i}"), "x": 0, "y": 0, "parent": deep }));
    }
    let check = |s: &mut S, cmd: &str, p: Json, key: &str, reason: Reason, english: &str| {
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!((error.reason, error.key.as_deref()), (Some(reason), Some(key)), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
    };
    let place = |diagram: &str, element: &str, more: Json| {
        let mut p = json!({ "diagram": diagram, "element": element, "x": 0, "y": 0 });
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        p
    };
    let (d, none) = (sm.diagram.as_str(), json!({}));
    check(&mut s, "diagram.place", place("", &c, none.clone()), "diagram", Reason::IdEmpty { kind: "diagram" }, "\"\" is not an id");
    check(&mut s, "diagram.place", place(d, "", none.clone()), "element", Reason::IdEmpty { kind: "element" }, "\"\" is not an id");
    check(&mut s, "diagram.place", place(d, "nope", none.clone()), "element", Reason::NoElement { id: "nope".into() }, "is not an id");
    let not_a = Reason::NotA { kind: "diagram", name: sm.a.clone() };
    check(&mut s, "diagram.place", place(&sm.a, &c, none.clone()), "diagram", not_a, "is not a diagram");
    check(&mut s, "diagram.place", place(d, &package, none.clone()), "element", Reason::NotShown { name: "p".into() }, "does not show a package");
    check(&mut s, "diagram.place", place(d, &a, none.clone()), "element", Reason::ShownAlready { name: "A".into() }, "shows this element already");
    let parent = |p: &str| json!({ "parent": p });
    check(&mut s, "diagram.place", place(d, &c, parent(&c_in_other)), "parent", Reason::OtherDiagram, "in another diagram");
    let nested = Reason::TooMany { kind: "nesting level", max: 16 };
    check(&mut s, "diagram.place", place(d, &c, parent(&deep)), "parent", nested, "nest at most 16 deep");
    let narrow = Reason::SizeOutOfRange { side: "width" };
    check(&mut s, "diagram.place", place(d, &c, json!({ "width": 5 })), "width", narrow, "the width is not between 20");
    // A note's text, and a text set on a box that shows an element.
    let note = |text: String| json!({ "diagram": d, "text": text, "x": 0, "y": 0 });
    check(&mut s, "diagram.note", note("a\u{7}b".into()), "text", Reason::ControlCharacter, "holds a control character");
    check(&mut s, "diagram.note", note(" x".into()), "text", Reason::EdgeSpace, "starts or ends with a space");
    check(&mut s, "diagram.note", note("x".repeat(4097)), "text", Reason::TooLong { max: 4096 }, "longer than 4096");
    let not_node = Reason::NotA { kind: "node", name: "A".into() };
    check(&mut s, "diagram.set-text", json!({ "node": a, "text": "x" }), "node", not_node, "is not a node");
    check(&mut s, "diagram.set-text", json!({ "node": sm.a, "text": "x" }), "node", Reason::ShowsElement, "draws its text");
    // Routing: a note's link, too many bends, a point without a number y, and points too far.
    let route = |edge: &str, points: Json| json!({ "edge": edge, "points": points });
    check(&mut s, "diagram.route", route(&sm.anchor, json!([])), "edge", Reason::StraightLink, "a note link is straight");
    let bends = (0..300).map(|i| json!({ "x": i, "y": i })).collect::<Vec<_>>();
    let most = Reason::TooMany { kind: "waypoint", max: 256 };
    check(&mut s, "diagram.route", route(&sm.edge, json!(bends)), "points", most, "at most 256 waypoints");
    let nan = Reason::CoordinateNotANumber { axis: "y" };
    check(&mut s, "diagram.route", route(&sm.edge, json!([{ "x": 1 }])), "points", nan, "every point needs a number y");
    for (point, axis) in [(json!({ "x": 2e6, "y": 0 }), "x"), (json!({ "x": 0, "y": -2e6 }), "y")] {
        let far = Reason::CoordinateTooFar { axis };
        check(&mut s, "diagram.route", route(&sm.edge, json!([point])), "points", far, &format!("the {axis} is farther than"));
    }
    // Kind words: no plain word, too long, and none a notation or the line's element takes.
    let plain = "is not a plain identifier";
    check(&mut s, "diagram.add", json!({ "kind": "" }), "kind", Reason::NotAPlainWord, "the kind is empty");
    check(&mut s, "diagram.add", json!({ "kind": "Toy Class" }), "kind", Reason::NotAPlainWord, plain);
    check(&mut s, "diagram.add", json!({ "kind": "a".repeat(65) }), "kind", Reason::TooLong { max: 64 }, "the kind is longer than 64");
    let not_one_of = |what, word: &str, known: &[&str]| {
        let known = known.iter().map(|k| k.to_string()).collect();
        Reason::NotOneOf(Box::new(archforge_engine::NotOneOf { what, word: word.into(), known }))
    };
    let unknown = not_one_of(archforge_engine::WordPlace::DiagramKind, "other.kind", &["toy.class"]);
    check(&mut s, "diagram.add", json!({ "kind": "other.kind" }), "kind", unknown, "\"other.kind\" is not one of toy.class");
    check(&mut s, "diagram.place", place(d, &c, json!({ "kind": "Port" })), "kind", Reason::NotAPlainWord, plain);
    let label = |kind: &str| json!({ "edge": sm.edge, "kind": kind });
    check(&mut s, "diagram.label", label("Name"), "kind", Reason::NotAPlainWord, plain);
    let no_slot = not_one_of(archforge_engine::WordPlace::TextSlot, "name", &["general"]);
    check(&mut s, "diagram.label", label("name"), "kind", no_slot, "has no text slot \"name\"; it has general");
    let style = json!({ "ids": [sm.a], "name": "Accent Style" });
    check(&mut s, "diagram.style", style, "name", Reason::NotAPlainWord, "the style name is not a plain identifier");
    // A new diagram's element: missing where the kind needs one, of no element, and of a class the
    // kind cannot be of.
    let view = TestView { needs_element: true, ..TestView::default() };
    let mut needs = Session::with_view(registry(), store(), 1, Options::default(), view);
    let missing = Reason::IdEmpty { kind: "element" };
    check(&mut needs, "diagram.add", json!({ "kind": "toy.class" }), "element", missing, "a toy.class diagram is of an element; name it");
    let of = |element: &str| json!({ "kind": "toy.class", "element": element });
    check(&mut s, "diagram.add", of("nope"), "element", Reason::NoElement { id: "nope".into() }, "\"nope\" is not an id");
    let not_of = Reason::NotA { kind: commands::DIAGRAM_ELEMENT, name: "A".into() };
    check(&mut s, "diagram.add", of(&a), "element", not_of, "a toy.class diagram is not of a class");
}

/// The node lists of `diagram.move` and `diagram.unplace` and `diagram.style`'s list of ids refuse
/// with their reason typed, of a node or of a styled element: an empty list, an item that is no
/// string, no id, of no element or of the wrong kind, and an item given twice; and nodes of
/// different diagrams moved together (AR-514).
#[test]
fn every_node_list_refusal_carries_its_reason_typed() {
    use archforge_engine::Reason;
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let (a, c) = (id(s.doc(), m.a), id(s.doc(), m.c));
    let other = run(&mut s, "diagram.add", json!({ "kind": "toy.class" }));
    let c_in_other = run(&mut s, "diagram.place", json!({ "diagram": other, "element": c, "x": 0, "y": 0 }));
    let check = |s: &mut S, cmd: &str, key: &str, list: Json, reason: Reason, english: &str| {
        let p = if cmd == "diagram.move" { json!({ key: list, "dx": 1, "dy": 1 }) } else { json!({ key: list }) };
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!((error.reason, error.key.as_deref()), (Some(reason), Some(key)), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
    };
    let lists = [
        ("diagram.move", "nodes", "node", "nothing to move", (a.clone(), "A".to_string()), "is not a node"),
        ("diagram.unplace", "nodes", "node", "nothing to remove", (a.clone(), "A".to_string()), "is not a node"),
        ("diagram.style", "ids", commands::STYLED, "nothing to style", (sm.label.clone(), sm.label.clone()), "is not a diagram, a node or an edge"),
    ];
    for (cmd, key, kind, nothing, (wrong, name), not_a) in lists {
        check(&mut s, cmd, key, json!([]), Reason::TooFew { kind, min: 1 }, nothing);
        check(&mut s, cmd, key, json!([7]), Reason::IdsExpected { kind }, "every id must be a string");
        check(&mut s, cmd, key, json!([""]), Reason::IdEmpty { kind }, "\"\" is not an id");
        check(&mut s, cmd, key, json!(["nope"]), Reason::NoElement { id: "nope".into() }, "\"nope\" is not an id");
        check(&mut s, cmd, key, json!([&wrong]), Reason::NotA { kind, name }, not_a);
        let twice = Reason::NamedTwice { kind, name: sm.a.clone() };
        check(&mut s, cmd, key, json!([&sm.a, &sm.b, &sm.a]), twice, "is listed twice");
    }
    let apart = json!([&sm.a, &c_in_other]);
    check(&mut s, "diagram.move", "nodes", apart, Reason::OtherDiagram, "the nodes are in different diagrams");
}

/// The rules of `diagram.connect`, `diagram.link-note` and `diagram.label` refuse with their reason
/// typed beside the unchanged English, under the parameter each is about: a line between elements
/// with no relationship, one the diagram's kind does not connect, one that lacks an end, a box at
/// either end that does not show that end, and one shown already; a note's link from a box that
/// shows an element, to itself, to what no note links to, onto another diagram and twice, to itself
/// and twice through `diagram.connect` too; and a
/// label on a note's link or of a slot a label shows already (AR-515).
#[test]
fn every_connect_link_and_label_rule_carries_its_reason_typed() {
    use archforge_engine::{End, Reason};
    let mut st = store();
    let m = model(&mut st);
    // A generalization of C's that names no general, as only a file could hold it: it lacks an end.
    let loose = st.create(GENERALIZATION).unwrap();
    st.push(m.c, toy::CLASS_GENERALIZATION, Value::Ref(loose)).unwrap();
    let mut s = Session::new(registry(), st, 1, Options::default());
    let sm = sample(&mut s, &m);
    let doc = s.doc();
    let (package, c, c_gen, b_gen, loose) = (id(doc, m.package), id(doc, m.c), id(doc, m.c_gen), id(doc, m.b_gen), id(doc, loose));
    let c_node = run(&mut s, "diagram.place", json!({ "diagram": sm.diagram, "element": c, "x": 700, "y": 100 }));
    let other = run(&mut s, "diagram.add", json!({ "kind": "toy.class" }));
    let c_in_other = run(&mut s, "diagram.place", json!({ "diagram": other, "element": c, "x": 0, "y": 0 }));
    let second = run(&mut s, "diagram.note", json!({ "diagram": sm.diagram, "text": "two", "x": 600, "y": 300 }));
    let check = |s: &mut S, cmd: &str, p: Json, key: &str, reason: Reason, english: &str| {
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!((error.reason, error.key.as_deref()), (Some(reason), Some(key)), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
    };
    let connect =
        |element: &str, source: &str, target: &str| json!({ "diagram": sm.diagram, "element": element, "source": source, "target": target });
    check(&mut s, "diagram.connect", connect("", &sm.a, &sm.b), "element", Reason::NoRelationship, "shows a relationship; name it");
    let unshown = Reason::NotShown { name: "p".into() };
    check(&mut s, "diagram.connect", connect(&package, &sm.b, &sm.a), "element", unshown, "does not connect a package");
    check(&mut s, "diagram.connect", connect(&loose, &c_node, &sm.a), "element", Reason::LacksEnd, "the relationship lacks an end");
    let first = Reason::NotAtEnd { end: End::Source };
    check(&mut s, "diagram.connect", connect(&c_gen, &sm.a, &sm.b), "source", first, "the relationship's first end");
    let second_end = Reason::NotAtEnd { end: End::Target };
    check(&mut s, "diagram.connect", connect(&c_gen, &c_node, &sm.b), "target", second_end, "the relationship's second end");
    let shown = Reason::ShownAlready { name: b_gen.clone() };
    check(&mut s, "diagram.connect", connect(&b_gen, &sm.b, &sm.a), "element", shown, "shows this relationship already");
    let link = |note: &str, target: &str| json!({ "diagram": sm.diagram, "note": note, "target": target });
    let not_note = Reason::NotA { kind: commands::NOTE, name: "A".into() };
    check(&mut s, "diagram.link-note", link(&sm.a, &sm.b), "note", not_note, "only a note links");
    let itself = Reason::Itself { relationship: commands::NOTE_LINK, kind: commands::NOTE };
    check(&mut s, "diagram.link-note", link(&sm.note, &sm.note), "target", itself.clone(), "does not link to itself");
    for (target, english) in [(&second, "not to another note"), (&sm.anchor, "not to another link"), (&sm.diagram, "to a node or an edge")] {
        check(&mut s, "diagram.link-note", link(&sm.note, target), "target", Reason::NotLinkable, english);
    }
    check(&mut s, "diagram.link-note", link(&sm.note, &c_in_other), "target", Reason::TargetOtherDiagram, "in another diagram");
    let again = Reason::Again { relationship: commands::NOTE_LINK };
    check(&mut s, "diagram.link-note", link(&sm.note, &sm.a), "target", again.clone(), "linked to it already");
    // A line with no element is a note's link too, from either end (AR-1000), to itself (AR-1004) and
    // to another note (AR-1006).
    let anchor = |source: &str, target: &str| json!({ "diagram": sm.diagram, "source": source, "target": target });
    check(&mut s, "diagram.connect", anchor(&sm.note, &sm.note), "target", itself, "does not link to itself");
    check(&mut s, "diagram.connect", anchor(&sm.note, &second), "target", Reason::NotLinkable, "not to another note");
    check(&mut s, "diagram.connect", anchor(&sm.note, &sm.a), "target", again.clone(), "linked to it already");
    check(&mut s, "diagram.connect", anchor(&sm.a, &sm.note), "target", again, "linked to it already");
    let label = |edge: &str| json!({ "edge": edge, "kind": "general" });
    check(&mut s, "diagram.label", label(&sm.anchor), "edge", Reason::LinkUnlabelled, "shows no element");
    check(&mut s, "diagram.label", label(&sm.edge), "kind", Reason::Labelled { slot: "general" }, "has a general label already");
}

#[test]
fn arrange_lays_a_diagram_out_as_its_view_says_in_one_step() {
    for layout in [arrange::Layout::Layers, arrange::Layout::Graph] {
        let mut st = store();
        let m = model(&mut st);
        let mut classes = vec![m.a];
        for i in 0..60 {
            let c = st.create(CLASS).unwrap();
            st.set(c, toy::NAMED_ELEMENT_NAME, Value::str(&format!("C{i}"))).unwrap();
            st.push(m.package, toy::PACKAGE_PACKAGED_ELEMENT, Value::Ref(c)).unwrap();
            let g = st.create(GENERALIZATION).unwrap();
            st.set(g, toy::GENERALIZATION_GENERAL, Value::Ref(*classes.last().unwrap())).unwrap();
            st.push(c, toy::CLASS_GENERALIZATION, Value::Ref(g)).unwrap();
            classes.push(c);
        }
        let view = TestView { layout, ..TestView::default() };
        let mut s = Session::with_view(registry(), st, 1, Options::default(), view);
        let package = id(s.doc(), m.package);
        let d = run(&mut s, "diagram.add", json!({ "kind": "toy.class", "element": package, "name": "chain" }));
        let ids: Vec<String> = classes.iter().map(|c| id(s.doc(), *c)).collect();
        let nodes: Vec<String> = ids.iter().map(|e| run(&mut s, "diagram.place", json!({ "diagram": d, "element": e, "x": 0, "y": 0 }))).collect();
        run(&mut s, "diagram.connect-all", json!({ "diagram": d }));
        let placed = picture(s.doc());
        run(&mut s, "diagram.arrange", json!({ "diagram": d }));
        let arranged = picture(s.doc());
        let boxes: Vec<Rect> = nodes.iter().map(|n| grid::bounds_of(s.doc(), obj(s.doc(), n))).collect();
        let (width, height) = (
            boxes.iter().map(|b| b.x + b.width).fold(f64::MIN, f64::max) - boxes.iter().map(|b| b.x).fold(f64::MAX, f64::min),
            boxes.iter().map(|b| b.y + b.height).fold(f64::MIN, f64::max) - boxes.iter().map(|b| b.y).fold(f64::MAX, f64::min),
        );
        for (i, a) in boxes.iter().enumerate() {
            for b in &boxes[i + 1..] {
                assert!(
                    a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y,
                    "{layout:?}: {a:?} over {b:?}"
                );
            }
        }
        match layout {
            arrange::Layout::Layers => {
                assert!(boxes.windows(2).all(|w| w[1].y < w[0].y), "{layout:?}: each specific class above its general one");
                assert!(height > 20.0 * width, "{layout:?}: one column, {width} wide and {height} tall");
            }
            arrange::Layout::Graph => assert!(height <= 3.0 * width, "{layout:?}: {width} wide and {height} tall"),
        }
        s.undo().unwrap();
        assert_eq!(picture(s.doc()), placed, "{layout:?}: undone in one step");
        s.redo().unwrap();
        assert_eq!(picture(s.doc()), arranged, "{layout:?}: redone the same");
    }
}

/// `diagram.style`'s colours and `diagram.arrange` refuse with their reason typed beside the
/// unchanged English, under the parameter each is about: a fill, stroke or text colour not of the
/// form #rrggbb, each alone, a diagram that shows no box, and boxes arranged beyond the reach of a
/// diagram (AR-516).
#[test]
fn every_style_colour_and_arrange_refusal_carries_its_reason_typed() {
    use archforge_engine::Reason;
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let (a, c) = (id(s.doc(), m.a), id(s.doc(), m.c));
    let check = |s: &mut S, cmd: &str, p: Json, key: &str, reason: Reason, english: &str| {
        let Err(EngineError::Failed { error, .. }) = s.execute(cmd, &p) else { panic!("{cmd} {p} is refused") };
        assert_eq!((error.reason, error.key.as_deref()), (Some(reason), Some(key)), "{cmd} {p}: {}", error.message);
        assert!(error.message.contains(english), "{cmd} {p}: {}", error.message);
    };
    for part in ["fill", "stroke", "text"] {
        let p = json!({ "ids": [&sm.a], part: "#12345" });
        check(&mut s, "diagram.style", p, part, Reason::NotAColour { part }, "\"#12345\" is not a colour of the form #rrggbb");
    }
    let empty = run(&mut s, "diagram.add", json!({ "kind": "toy.class" }));
    let none = Reason::TooFew { kind: commands::ARRANGED, min: 1 };
    check(&mut s, "diagram.arrange", json!({ "diagram": empty }), "diagram", none, "the diagram shows nothing to arrange");
    // Two boxes at the edge of the reach: arranged side by side, the second lands beyond it.
    for element in [&a, &c] {
        run(&mut s, "diagram.place", json!({ "diagram": empty, "element": element, "x": 1_000_000, "y": 1_000_000 }));
    }
    let far = "arranged, a box would land at a place that is farther than 1000000 from the origin";
    check(&mut s, "diagram.arrange", json!({ "diagram": empty }), "diagram", Reason::ArrangedTooFar, far);
}

#[test]
fn removing_an_element_takes_its_views_and_undo_brings_them_back() {
    let mut st = store();
    let m = model(&mut st);
    // A diagram of the package with A, B (with a child showing C) and both edges, built directly.
    let d = st.create(DIAGRAM).unwrap();
    DiagramObj::set_kind(&mut st, d, Some("toy.class")).unwrap();
    DiagramObj::set_element(&mut st, d, Some(m.package)).unwrap();
    let node = |st: &mut Store, element: Obj, x: f64| {
        let n = st.create(NODE).unwrap();
        NodeObj::set_element(st, n, Some(element)).unwrap();
        NodeObj::set_x(st, n, x).unwrap();
        NodeObj::set_width(st, n, 100.0).unwrap();
        NodeObj::set_height(st, n, 50.0).unwrap();
        n
    };
    let (a, b, c) = (node(&mut st, m.a, 0.0), node(&mut st, m.b, 300.0), node(&mut st, m.c, 320.0));
    DiagramObj::push_node(&mut st, d, Value::Ref(a)).unwrap();
    DiagramObj::push_node(&mut st, d, Value::Ref(b)).unwrap();
    NodeObj::push_child(&mut st, b, Value::Ref(c)).unwrap();
    let edge = |st: &mut Store, element: Obj, source: Obj, target: Obj| {
        let e = st.create(EDGE).unwrap();
        EdgeObj::set_element(st, e, Some(element)).unwrap();
        EdgeObj::set_source(st, e, Some(source)).unwrap();
        EdgeObj::set_target(st, e, Some(target)).unwrap();
        DiagramObj::push_edge(st, d, Value::Ref(e)).unwrap();
        e
    };
    let (eb, ec) = (edge(&mut st, m.b_gen, b, a), edge(&mut st, m.c_gen, c, a));
    assert_eq!(problems(&st), Vec::<String>::new());
    assert_eq!(edges_on(&st, b), vec![eb, ec], "the edge on the child counts for the parent");
    assert_eq!(views_of(&st, m.package), (vec![d], vec![], vec![]));

    // Removing the views of B takes its node with the child and both edges; the diagram and A stay.
    let before = picture(&st);
    st.begin();
    let gone = remove_views_of(&mut st, m.b).unwrap();
    let delta = st.end().unwrap();
    assert_eq!(gone, 4, "B's node, C's node under it, the two edges");
    assert!(st.is_alive(d) && st.is_alive(a) && !st.is_alive(b) && !st.is_alive(c) && !st.is_alive(eb) && !st.is_alive(ec));
    assert_eq!(problems(&st), Vec::<String>::new());
    st.apply(&Store::invert(&delta)).unwrap();
    assert_eq!(picture(&st), before);

    // Removing the views of the package takes the diagram with everything in it.
    st.begin();
    assert_eq!(remove_views_of(&mut st, m.package).unwrap(), 6);
    let delta = st.end().unwrap();
    assert!(only_toy(&st));
    st.apply(&Store::invert(&delta)).unwrap();
    assert_eq!(picture(&st), before);

    // A node alone cannot go while an edge needs it; with its edges it can.
    assert!(st.destroy(a).is_err());
    assert_eq!(destroy_node_with_edges(&mut st, a).unwrap(), 3);
    assert_eq!(problems(&st), Vec::<String>::new());
}

/// The diagrams `defaults::replacements` offers for a default are exactly those `diagram.remove`
/// takes as its `replacement_diagram`: of the same element and kind, alive, other than the default;
/// not one of another kind, of another element or of none, nor the default itself.
#[test]
fn the_replacements_offered_are_exactly_those_the_removal_takes() {
    let mut st = store();
    let m = model(&mut st);
    let other = st.create(PACKAGE).unwrap();
    let default = defaults::new_diagram_bound(&mut st, "toy.class", "first", Some(m.package), None, true).unwrap();
    let mut made = |kind: &str, name: &str, of: Option<Obj>| commands::new_diagram(&mut st, kind, name, of, None).unwrap();
    let (second, third) = (made("toy.class", "second", Some(m.package)), made("toy.class", "third", Some(m.package)));
    let others =
        [made("toy.other", "of another kind", Some(m.package)), made("toy.class", "of another", Some(other)), made("toy.class", "of none", None)];
    let gone = made("toy.class", "gone", Some(m.package));
    st.destroy(gone).unwrap();
    assert_eq!(defaults::replacements(&st, default), vec![second, third]);
    assert_eq!(defaults::replacements(&st, others[2]), Vec::<Obj>::new(), "a diagram of no element has none");
    let mut s: S = Session::new(registry(), st, 1, Options::default());
    let offered = defaults::replacements(s.doc(), default);
    let diagrams: Vec<Obj> = s.doc().alive().filter(|o| s.doc().class_of(*o).ok() == Some(DIAGRAM)).collect();
    assert_eq!(diagrams.len(), 6);
    for r in diagrams {
        let at = s.token();
        let p = json!({
            "diagram": id(s.doc(), default),
            "replacement_diagram": id(s.doc(), r),
            "expected_revision": { "history": at.history, "revision": at.revision },
        });
        let taken = s.execute("diagram.remove", &p).is_ok();
        assert_eq!(taken, offered.contains(&r), "{p}");
        if taken {
            s.undo().unwrap();
        }
    }
}

#[test]
fn the_grid_finds_the_topmost_node_the_nearest_edge_and_what_a_viewport_shows() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let (c_id, package) = (id(s.doc(), m.c), id(s.doc(), m.package));
    // C overlaps A and comes later, so it is on top; a port sits inside C.
    let c = run(&mut s, "diagram.place", json!({ "diagram": sm.diagram, "element": c_id, "x": 150, "y": 150, "width": 100, "height": 100 }));
    let port =
        run(&mut s, "diagram.note", json!({ "diagram": sm.diagram, "text": "in", "x": 240, "y": 200, "width": 20, "height": 20, "parent": c }));
    let _ = package;
    run(&mut s, "diagram.route", json!({ "edge": sm.edge, "points": [{ "x": 300, "y": 600 }] }));
    // Straight lines, as the geometry below reads them (a new diagram's run at right angles).
    run(&mut s, "diagram.style", json!({ "ids": [sm.diagram], "routing": "straight" }));
    let st = s.doc();
    let d = obj(st, &sm.diagram);
    let grid = Grid::build(st, d);
    assert_eq!(grid.len(), (5, 2));
    assert_eq!(grid.hit(110.0, 110.0), Some(Hit::Node(obj(st, &sm.a))), "A alone");
    assert_eq!(grid.hit(200.0, 160.0), Some(Hit::Node(obj(st, &c))), "C over A");
    assert_eq!(grid.hit(250.0, 210.0), Some(Hit::Node(obj(st, &port))), "the port over C");
    assert_eq!(grid.hit(500.0, 150.0), Some(Hit::Node(obj(st, &sm.b))));
    // A node a view leaves out is looked through, to the node under it, or to nothing.
    let not_port = |n| n != obj(st, &port);
    assert_eq!(grid.hit_keeping(250.0, 210.0, not_port), Some(Hit::Node(obj(st, &c))), "C under the port");
    let none = |_| false;
    assert_eq!(grid.hit_keeping(250.0, 210.0, none), None, "no node kept, and no line there");
    // B's edge goes from B's centre (500, 160) through (300, 600) to A's centre (160, 140).
    assert_eq!(grid.hit(400.0, 380.0), Some(Hit::Edge(obj(st, &sm.edge))));
    assert_eq!(grid.hit(403.0, 380.0), Some(Hit::Edge(obj(st, &sm.edge))), "within the tolerance");
    assert_eq!(grid.hit(430.0, 380.0), None, "beyond it");
    assert_eq!(grid.hit(5000.0, 5000.0), None);
    assert_eq!(grid.hit(f64::NAN, 0.0), None);
    let seen = grid.visible(Rect::new(0.0, 0.0, 300.0, 290.0));
    assert_eq!(seen.nodes, vec![obj(st, &sm.a), obj(st, &c), obj(st, &port)], "in drawing order; B and the note are outside");
    assert_eq!(seen.edges.len(), 2, "both edges reach into the viewport");
    let seen = grid.visible(Rect::new(0.0, 0.0, 300.0, 300.0));
    assert_eq!(seen.nodes.len(), 4, "the note touches the viewport's edge");
    // The anchor runs from the note's centre (180, 340) to A's centre (160, 140).
    let seen = grid.visible(Rect::new(150.0, 300.0, 50.0, 100.0));
    assert_eq!(seen.nodes, vec![obj(st, &sm.note)]);
    assert!(seen.edges.contains(&obj(st, &sm.anchor)), "culling is by the edges' bounds, so the anchor is in; B's edge may be too");
    assert!(grid.visible(Rect::new(0.0, 300.0, 50.0, 100.0)).edges.is_empty(), "nothing reaches the far left");
    assert_eq!(grid.visible(Rect::new(f64::NAN, 0.0, 10.0, 10.0)), grid::Visible::default());
    assert_eq!(grid.visible(Rect::new(0.0, 0.0, -10.0, 10.0)), grid::Visible::default());
    // A viewport far wider than the cell budget still sees everything in it.
    let wide = grid.visible(Rect::new(-500_000.0, -500_000.0, 1_000_000.0, 1_000_000.0));
    assert_eq!(wide.nodes.len(), 5);
    assert_eq!(wide.edges.len(), 2);
    assert!(grid.visible(Rect::new(-9000.0, -9000.0, 10.0, 10.0)).nodes.is_empty());
    assert!(Grid::build(st, obj(st, &sm.a)).is_empty(), "a node is not a diagram");
    let out = s.execute("diagram.style", &json!({ "ids": [sm.a, sm.b] })).unwrap().value;
    assert_eq!((out["styled"].as_u64(), out["cleared"].as_u64()), (Some(0), Some(1)), "A's style went; B had none");
}

/// A line the diagram keeps but does not draw takes no place beside those drawn: the lines at a box's
/// side spread as they would without it, and the grid neither hits nor shows it.
#[test]
fn a_hidden_line_takes_no_place_at_its_boxes() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    run(&mut s, "diagram.style", json!({ "ids": [sm.diagram], "routing": "straight" }));
    let st = s.doc();
    let (d, e) = (obj(st, &sm.diagram), obj(st, &sm.edge));
    let rect = |n| grid::bounds_of(st, n);
    assert!(archforge_diagram::route::spreads(st, d, |_| false, rect).contains_key(&e));
    assert!(!archforge_diagram::route::spreads(st, d, |x| x == e, rect).contains_key(&e), "no place for a hidden line");
    let drawn = Grid::build_by(st, d, |_| false, |_| LineRole::Own, rect);
    let hiding = Grid::build_by(st, d, |_| false, |x| if x == e { LineRole::Hidden } else { LineRole::Own }, rect);
    let all = Rect::new(-5000.0, -5000.0, 10_000.0, 10_000.0);
    assert!(drawn.visible(all).edges.contains(&e) && !hiding.visible(all).edges.contains(&e));
    assert_eq!((hiding.len().0, hiding.len().1 + 1), drawn.len(), "its line alone left out");
}

#[test]
fn the_rules_report_what_the_commands_never_make() {
    let mut st = store();
    let m = model(&mut st);
    let d = st.create(DIAGRAM).unwrap();
    DiagramObj::set_kind(&mut st, d, Some("Bad Kind")).unwrap();
    let n = st.create(NODE).unwrap();
    NodeObj::set_element(&mut st, n, Some(m.a)).unwrap();
    NodeObj::set_text(&mut st, n, Some("own text")).unwrap();
    NodeObj::set_width(&mut st, n, 50_000.0).unwrap();
    NodeObj::set_height(&mut st, n, 5.0).unwrap();
    NodeObj::set_x(&mut st, n, -2_000_000.0).unwrap();
    DiagramObj::push_node(&mut st, d, Value::Ref(n)).unwrap();
    let other = st.create(DIAGRAM).unwrap();
    DiagramObj::set_kind(&mut st, other, Some("toy.class")).unwrap();
    let far = st.create(NODE).unwrap();
    NodeObj::set_width(&mut st, far, 50.0).unwrap();
    NodeObj::set_height(&mut st, far, 50.0).unwrap();
    DiagramObj::push_node(&mut st, other, Value::Ref(far)).unwrap();
    let e = st.create(EDGE).unwrap();
    EdgeObj::set_source(&mut st, e, Some(n)).unwrap();
    EdgeObj::set_target(&mut st, e, Some(far)).unwrap();
    DiagramObj::push_edge(&mut st, d, Value::Ref(e)).unwrap();
    let l = st.create(LABEL).unwrap();
    LabelObj::set_kind(&mut st, l, Some("")).unwrap_or_default();
    EdgeObj::push_label(&mut st, e, Value::Ref(l)).unwrap();
    let s = st.create(STYLE).unwrap();
    StyleObj::set_fill(&mut st, s, Some("red")).unwrap();
    StyleObj::set_line(&mut st, s, 400.0).unwrap();
    NodeObj::set_style(&mut st, n, Some(s)).unwrap();
    let loose = st.create(NODE).unwrap();
    NodeObj::set_width(&mut st, loose, 50.0).unwrap();
    NodeObj::set_height(&mut st, loose, 50.0).unwrap();
    let found = problems(&st).join("\n");
    for expected in [
        "kind of",
        "shows an element and carries text",
        "width of",
        "height of",
        "x of",
        "is in another diagram",
        "fill of",
        "line width of",
        "belongs to no diagram",
    ] {
        assert!(found.contains(expected), "{expected:?} missing in:\n{found}");
    }
    assert!(st.validate_all().is_empty() || !found.is_empty());
    assert_eq!(diagram_of(&st, e), Some(d));
    assert_eq!(diagram_of(&st, loose), None);
    assert_eq!(rules::kind_problem("toy.class"), None);
    assert!(rules::kind_problem(&"a".repeat(65)).is_some());
    assert_eq!(rules::colour_problem("#A1b2C3"), None);
    assert!(rules::colour_problem("#a1b2c3d").is_some() && rules::colour_problem("a1b2c3").is_some());
    assert!(rules::coord_problem(f64::INFINITY).is_some() && rules::size_problem(f64::NAN).is_some());
}

#[test]
fn the_sweep_finds_nothing() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let c_gen = id(s.doc(), m.c_gen);
    let ids = [&*sm.diagram, &*sm.a, &*sm.edge, &*sm.label, &*sm.note, &*sm.anchor, &*c_gen, "not-an-id", "00000000-0000-7000-8000-000000000000"];
    let calls = sweep_with(&mut s, &ids, picture).unwrap();
    assert!(calls > 1000, "{calls}");
    assert_eq!(problems(s.doc()), Vec::<String>::new());
    let _ = sm.b;
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<'a>(&mut self, v: &'a [String]) -> Option<&'a String> {
        if v.is_empty() { None } else { v.get(self.below(v.len())) }
    }
    fn coord(&mut self) -> i64 {
        (self.next() % 2000) as i64 - 1000
    }
}

fn ids_of(s: &S, class: ClassId) -> Vec<String> {
    s.doc().alive().filter(|o| s.doc().class_of(*o).ok() == Some(class)).map(|o| s.doc().uuid(o).unwrap().to_string()).collect()
}

/// Whether every live object is the toy's: nothing of a diagram is left.
fn only_toy(st: &Store) -> bool {
    st.alive().all(|o| ![DIAGRAM, NODE, EDGE, POINT, LABEL, STYLE].contains(&st.class_of(o).unwrap()))
}

/// A random call against the store as it is.
fn random_call(rng: &mut Rng, s: &S) -> (&'static str, Json) {
    let diagrams = ids_of(s, DIAGRAM);
    let nodes = ids_of(s, NODE);
    let edges = ids_of(s, EDGE);
    let labels = ids_of(s, LABEL);
    let classes = ids_of(s, CLASS);
    let gens = ids_of(s, GENERALIZATION);
    let places = ["source", "middle", "target"];
    let views: Vec<String> = nodes.iter().chain(&edges).cloned().collect();
    match rng.below(17) {
        0 if diagrams.len() < 2 => ("diagram.add", json!({ "kind": "toy.class", "name": format!("d{}", rng.next() % 9) })),
        0..=2 => ("diagram.place", json!({ "diagram": rng.pick(&diagrams), "element": rng.pick(&classes), "x": rng.coord(), "y": rng.coord() })),
        3 => (
            "diagram.note",
            json!({ "diagram": rng.pick(&diagrams), "text": "n", "x": rng.coord(), "y": rng.coord(), "parent": rng.pick(&nodes).cloned().unwrap_or_default() }),
        ),
        4 => ("diagram.move", json!({ "nodes": [rng.pick(&nodes).cloned().unwrap_or_default()], "dx": rng.coord(), "dy": rng.coord() })),
        5 => ("diagram.resize", json!({ "node": rng.pick(&nodes), "width": 20 + rng.below(500), "height": 20 + rng.below(500) })),
        6 => (
            "diagram.connect",
            json!({ "diagram": rng.pick(&diagrams), "element": rng.pick(&gens), "source": rng.pick(&nodes), "target": rng.pick(&nodes) }),
        ),
        7 => ("diagram.connect", json!({ "diagram": rng.pick(&diagrams), "source": rng.pick(&nodes), "target": rng.pick(&nodes) })),
        8 => ("diagram.connect-all", json!({ "diagram": rng.pick(&diagrams) })),
        9 => ("diagram.route", json!({ "edge": rng.pick(&edges), "points": [{ "x": rng.coord(), "y": rng.coord() }] })),
        10 => ("diagram.label", json!({ "edge": rng.pick(&edges), "kind": "general", "at": places[rng.below(3)] })),
        11 => ("diagram.unlabel", json!({ "label": rng.pick(&labels) })),
        12 => ("diagram.style", json!({ "ids": [rng.pick(&nodes).cloned().unwrap_or_default()], "fill": "#abcdef", "line": rng.below(5) })),
        13 => ("diagram.disconnect", json!({ "edge": rng.pick(&edges) })),
        14 => ("diagram.unplace", json!({ "nodes": [rng.pick(&nodes).cloned().unwrap_or_default()] })),
        15 => ("diagram.link-note", json!({ "diagram": rng.pick(&diagrams), "note": rng.pick(&nodes), "target": rng.pick(&views) })),
        _ if rng.below(10) == 0 => ("diagram.remove", json!({ "diagram": rng.pick(&diagrams) })),
        _ => ("diagram.style", json!({ "ids": [rng.pick(&edges).cloned().unwrap_or_default()] })),
    }
}

#[test]
fn random_sequences_keep_every_rule_and_undo_back_to_the_start() {
    for seed in 1..=20u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let (mut s, _) = session();
        let start = picture(s.doc());
        for i in 0..120 {
            let (cmd, p) = random_call(&mut rng, &s);
            let _ = s.execute(cmd, &p);
            assert_eq!(problems(s.doc()), Vec::<String>::new(), "seed {seed} step {i} after {cmd} {p}");
            assert!(s.doc().validate_all().is_empty(), "seed {seed} step {i} after {cmd} {p}");
            if rng.next().is_multiple_of(7) && s.can_undo() {
                s.undo().unwrap();
            }
        }
        while s.can_undo() {
            s.undo().unwrap();
        }
        assert_eq!(picture(s.doc()), start, "seed {seed}: undo back to the start");
    }
}

#[test]
fn a_note_links_to_a_node_or_a_relationships_edge_and_goes_with_what_it_points_at() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    // A note links to the relationship's edge: an edge of its own, with no element.
    let p = json!({ "diagram": sm.diagram, "note": sm.note, "target": sm.edge });
    round_trip(&mut s, "diagram.link-note", &p);
    s.undo().unwrap();
    let link = run(&mut s, "diagram.link-note", p.clone());
    assert_eq!(problems(s.doc()), Vec::<String>::new());
    {
        let st = s.doc();
        let l = st.by_uuid(archforge_mof::Uuid::parse(&link).unwrap()).unwrap();
        assert!(st.get(l, edge::ELEMENT).unwrap().as_ref().is_none(), "it changes no model element");
        assert_eq!(st.get(l, edge::TARGET).unwrap().as_ref(), st.by_uuid(archforge_mof::Uuid::parse(&sm.edge).unwrap()));
    }
    // Twice, to itself, from a node that shows an element, or onto another link: refused.
    let refused = |s: &mut S, p: Json| s.execute("diagram.link-note", &p).expect_err("refused").to_string();
    assert!(refused(&mut s, p.clone()).contains("already"));
    assert!(refused(&mut s, json!({ "diagram": sm.diagram, "note": sm.note, "target": sm.note })).contains("itself"));
    assert!(refused(&mut s, json!({ "diagram": sm.diagram, "note": sm.a, "target": sm.b })).contains("only a note"));
    assert!(refused(&mut s, json!({ "diagram": sm.diagram, "note": sm.note, "target": sm.anchor })).contains("another link"));
    // A link to a node: the note to b.
    let to_b = run(&mut s, "diagram.link-note", json!({ "diagram": sm.diagram, "note": sm.note, "target": sm.b }));
    assert!(!to_b.is_empty());
    // Disconnecting the relationship's edge takes the link on it; undo brings both back.
    let before = picture(s.doc());
    round_trip(&mut s, "diagram.disconnect", &json!({ "edge": sm.edge }));
    assert!(s.doc().by_uuid(archforge_mof::Uuid::parse(&link).unwrap()).is_none(), "the link went with the edge");
    assert_eq!(problems(s.doc()), Vec::<String>::new());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before);
    // Removing a node takes its edges and the links on them.
    run(&mut s, "diagram.unplace", json!({ "nodes": [sm.a] }));
    assert!(s.doc().by_uuid(archforge_mof::Uuid::parse(&link).unwrap()).is_none());
    assert_eq!(problems(s.doc()), Vec::<String>::new());
}

#[test]
fn shapes_only_a_file_can_hold_are_flagged_and_still_removed_whole() {
    // Made in the store directly, as a damaged or merged file could hold them.
    let mut st = store();
    let d = st.create(DIAGRAM).unwrap();
    let node = |st: &mut Store, element: Option<Obj>| {
        let n = st.create(NODE).unwrap();
        if let Some(el) = element {
            st.set(n, node::ELEMENT, Value::Ref(el)).unwrap();
        }
        for (prop, v) in [(node::X, 0.0), (node::Y, 0.0), (node::WIDTH, 100.0), (node::HEIGHT, 60.0)] {
            st.set(n, prop, Value::Real(v)).unwrap();
        }
        st.push(d, diagram::NODE, Value::Ref(n)).unwrap();
        n
    };
    let line = |st: &mut Store, element: Option<Obj>, source: Obj, target: Option<Obj>| {
        let e = st.create(EDGE).unwrap();
        if let Some(el) = element {
            st.set(e, edge::ELEMENT, Value::Ref(el)).unwrap();
        }
        st.set(e, edge::SOURCE, Value::Ref(source)).unwrap();
        st.set(e, edge::TARGET, Value::Ref(target.unwrap_or(e))).unwrap();
        st.push(d, diagram::EDGE, Value::Ref(e)).unwrap();
        e
    };
    let (shown, other) = (st.create(CLASS).unwrap(), st.create(CLASS).unwrap());
    let (a, b, note) = (node(&mut st, Some(shown)), node(&mut st, Some(other)), node(&mut st, None));
    let relationship = line(&mut st, Some(shown), a, Some(b));
    let anchor = line(&mut st, None, note, Some(a));
    // A link onto a link, a link onto itself, and a line with an element that ends on a line.
    let onto_link = line(&mut st, None, note, Some(anchor));
    let onto_self = line(&mut st, None, note, None);
    let elemental = line(&mut st, Some(other), a, Some(relationship));
    let said = problems(&st).join("\n");
    for (o, why) in [(onto_link, "links to another link"), (onto_self, "links to itself"), (elemental, "shows an element and ends on a line")] {
        assert!(said.contains(&format!("{o} {why}")), "{o} {why} in:\n{said}");
    }
    // Each still goes, with what hangs on it: the anchor takes the link onto it, the self-link
    // goes alone, the relationship's line takes the line onto it.
    for o in [anchor, onto_self, relationship] {
        destroy_edge_with_links(&mut st, o).unwrap();
    }
    for o in [anchor, onto_link, onto_self, relationship, elemental] {
        assert!(!st.is_alive(o), "{o} went");
    }
}

#[test]
fn a_note_links_to_a_table_once_either_way_round_and_a_link_is_never_routed() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    // The sample's anchor runs from the note to a; linking again is a duplicate, and linking b to
    // a, or the note to another note, is refused.
    let refused = |s: &mut S, cmd: &str, p: Json| s.execute(cmd, &p).expect_err("refused").to_string();
    assert!(refused(&mut s, "diagram.link-note", json!({ "diagram": sm.diagram, "note": sm.note, "target": sm.a })).contains("already"));
    let other = run(&mut s, "diagram.note", json!({ "diagram": sm.diagram, "text": "two", "x": 600, "y": 300 }));
    assert!(refused(&mut s, "diagram.link-note", json!({ "diagram": sm.diagram, "note": sm.note, "target": other })).contains("another note"));
    assert!(refused(&mut s, "diagram.route", json!({ "edge": sm.anchor, "points": [{ "x": 1, "y": 2 }] })).contains("straight"));
}

#[test]
fn a_new_diagram_routes_its_lines_at_right_angles_around_what_is_in_their_way() {
    let (mut s, m) = session();
    let sm = sample(&mut s, &m);
    let got = s.execute("diagram.get", &json!({ "diagram": sm.diagram })).unwrap().value;
    assert_eq!((got["style"]["routing"].clone(), got["style"]["avoid"].clone()), (json!("right-angled"), json!(true)), "{got}");
    // A line of its own: curved; then back to the diagram's.
    run(&mut s, "diagram.style", json!({ "ids": [sm.edge], "routing": "curved" }));
    let got = s.execute("diagram.get", &json!({ "diagram": sm.diagram })).unwrap().value;
    let edge = got["edges"].as_array().unwrap().iter().find(|e| e["id"] == json!(sm.edge)).unwrap().clone();
    assert_eq!(edge["style"]["routing"], "curved");
    run(&mut s, "diagram.style", json!({ "ids": [sm.edge] }));
    let got = s.execute("diagram.get", &json!({ "diagram": sm.diagram })).unwrap().value;
    let edge = got["edges"].as_array().unwrap().iter().find(|e| e["id"] == json!(sm.edge)).unwrap().clone();
    assert_eq!(edge["style"], Json::Null, "the line takes its diagram's routing again");
}

/// The toy package's rows, as a notation's generated schema gives its own, so a store holding one
/// saves: its name, and its comments and packaged elements as lists.
const TOY_TABLES: &[Table] = &[Table {
    name: "toy_package",
    class: PACKAGE,
    columns: &[Column { name: "id", prop: None, sql: "" }, Column { name: "name", prop: Some(toy::NAMED_ELEMENT_NAME), sql: "" }],
}];
const TOY_JUNCTIONS: &[Junction] = &[
    Junction { name: "toy_package_owned_comment", class: PACKAGE, prop: toy::ELEMENT_OWNED_COMMENT, ordered: false, reference: true },
    Junction { name: "toy_package_packaged_element", class: PACKAGE, prop: toy::PACKAGE_PACKAGED_ELEMENT, ordered: true, reference: true },
];

/// The tables and junctions of a store of the core's model, the toy package and the diagrams.
fn bound_storage() -> (Vec<Table>, Vec<Junction>) {
    let tables = [archforge_core::TABLES, TOY_TABLES, TABLES].concat();
    let junctions = [archforge_core::JUNCTIONS, TOY_JUNCTIONS, JUNCTIONS].concat();
    (tables, junctions)
}

/// A store of the core, the toy and the diagram metamodels, with fresh ids from `ids`.
fn bound_store(ids: Box<dyn FnMut() -> Uuid + Send>) -> Store {
    let universe = universe_with(vec![toy::metamodel().unwrap(), archforge_core::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(toy::INDEX, Box::new(ToySlabs::default()))
        .and_then(|s| s.with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default())))
        .and_then(with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), ids)
}

/// A project's model holding a package, a diagram of it, and the binding naming that diagram the
/// package's default: (model, package, diagram, binding).
fn bound(st: &mut Store) -> (Obj, Obj, Obj, Obj) {
    let model = st.create(archforge_core::MODEL).unwrap();
    let package = st.create(PACKAGE).unwrap();
    st.set(package, toy::NAMED_ELEMENT_NAME, Value::str("p")).unwrap();
    let diagram = st.create(DIAGRAM).unwrap();
    DiagramObj::set_kind(st, diagram, Some("toy.class")).unwrap();
    DiagramObj::set_element(st, diagram, Some(package)).unwrap();
    for o in [package, diagram] {
        st.push(model, archforge_core::model::MEMBER, Value::Ref(o)).unwrap();
    }
    let binding = bind(st, model, package, diagram);
    (model, package, diagram, binding)
}

/// A binding of `package` to its default `diagram`, a member of `model`.
fn bind(st: &mut Store, model: Obj, package: Obj, diagram: Obj) -> Obj {
    let binding = st.create(DEFAULT_DIAGRAM_BINDING).unwrap();
    DefaultDiagramBindingObj::set_owner_element(st, binding, Some(package)).unwrap();
    DefaultDiagramBindingObj::set_default_diagram(st, binding, Some(diagram)).unwrap();
    st.push(model, archforge_core::model::MEMBER, Value::Ref(binding)).unwrap();
    binding
}

/// The uuid `prop` of `obj` refers to.
fn uuid_at(st: &Store, obj: Obj, prop: PropId) -> Option<Uuid> {
    st.get(obj, prop).unwrap().as_ref().map(|o| st.uuid(o).unwrap())
}

/// A binding saved to its rows and read back into another store is the same object: its id, both
/// references and its place among the Model's members, and the rows read back are the rows written.
#[test]
fn a_default_diagram_binding_is_a_model_member_that_comes_back_from_its_rows_whole() {
    let mut st = bound_store(toy::counter_ids());
    let (model, package, diagram, binding) = bound(&mut st);
    assert!(st.validate_all().is_empty(), "{:?}", st.validate_all());
    assert_eq!(st.container(binding).unwrap(), Some((model, archforge_core::model::MEMBER)));
    let (tables, junctions) = bound_storage();
    let saved = rows::snapshot(&st, &tables, &junctions).unwrap();
    // Read back into a store whose own ids could never give the same ones.
    let mut back = bound_store(Box::new(|| Uuid::v7(1, [0xff; 10])));
    rows::restore(&mut back, &saved, &tables, &junctions).unwrap();
    assert!(back.validate_all().is_empty(), "{:?}", back.validate_all());
    let again = back.by_uuid(st.uuid(binding).unwrap()).expect("the binding keeps its id");
    assert_eq!(back.class_of(again).unwrap(), DEFAULT_DIAGRAM_BINDING);
    assert_eq!(uuid_at(&back, again, default_diagram_binding::OWNER_ELEMENT), st.uuid(package).ok());
    assert_eq!(uuid_at(&back, again, default_diagram_binding::DEFAULT_DIAGRAM), st.uuid(diagram).ok());
    let (owner, prop) = back.container(again).unwrap().expect("the binding is still a member");
    assert_eq!((back.uuid(owner).unwrap(), prop), (st.uuid(model).unwrap(), archforge_core::model::MEMBER));
    assert_eq!(rows::snapshot(&back, &tables, &junctions).unwrap(), saved, "the rows read back are the rows written");
}

/// Taking a binding's creation back restores the store exactly, and doing it again brings the
/// binding back under the same id.
#[test]
fn undoing_and_redoing_a_bindings_creation_gives_the_identical_store() {
    let mut st = bound_store(toy::counter_ids());
    let (model, package, diagram, binding) = bound(&mut st);
    st.destroy(binding).unwrap();
    let before = picture(&st);
    st.begin();
    let binding = bind(&mut st, model, package, diagram);
    let delta = st.end().unwrap();
    let (after, id) = (picture(&st), st.uuid(binding).unwrap());
    st.apply(&Store::invert(&delta)).unwrap();
    assert_eq!(picture(&st), before, "undo");
    st.apply(&delta).unwrap();
    assert_eq!(picture(&st), after, "redo");
    assert_eq!(st.uuid(binding).unwrap(), id, "the binding comes back under its id");
}

/// A binding's ends must be set and hold what they name in place, yet destroying the binding takes
/// only the binding.
#[test]
fn a_bindings_references_are_required_and_own_nothing() {
    let mut st = bound_store(toy::counter_ids());
    let (model, package, diagram, binding) = bound(&mut st);
    // Required: an empty end is a problem, and what a binding names cannot go from under it.
    DefaultDiagramBindingObj::set_owner_element(&mut st, binding, None).unwrap();
    let missing = st.validate(binding).unwrap();
    assert!(matches!(missing[..], [Problem::Missing { prop: default_diagram_binding::OWNER_ELEMENT, .. }]), "{missing:?}");
    DefaultDiagramBindingObj::set_owner_element(&mut st, binding, Some(package)).unwrap();
    assert!(st.destroy(diagram).is_err() && st.is_alive(diagram), "the default diagram is held by its binding");
    assert!(st.destroy(package).is_err() && st.is_alive(package), "and so is its package");
    // Owning nothing: destroying the binding leaves its package and diagram in the model.
    assert_eq!(st.destroy(binding).unwrap(), 1);
    assert!(st.is_alive(package) && st.is_alive(diagram));
    assert_eq!(st.list(model, archforge_core::model::MEMBER).unwrap(), vec![Value::Ref(package), Value::Ref(diagram)]);
    assert!(st.validate_all().is_empty(), "{:?}", st.validate_all());
}

/// A binding is found from its package and from its diagram, and among the store's bindings;
/// nothing else names either end.
#[test]
fn a_binding_is_found_from_either_end() {
    let mut st = bound_store(toy::counter_ids());
    let (model, package, diagram, binding) = bound(&mut st);
    assert_eq!((defaults::bindings_of(&st, package), defaults::bindings_to(&st, diagram)), (vec![binding], vec![binding]));
    assert_eq!((defaults::bindings_of(&st, diagram), defaults::bindings_to(&st, package)), (vec![], vec![]), "each end by its own role");
    let second = bind(&mut st, model, package, diagram);
    assert_eq!(defaults::bindings(&st), [binding, second]);
}

/// Removing an element's views takes the bindings it owns first, so its diagram can go, and the
/// element after it (AR-577); another element's binding stays, and the inverse brings all back.
#[test]
fn removing_an_elements_views_takes_the_bindings_it_owns() {
    let mut st = bound_store(toy::counter_ids());
    let (model, package, diagram, binding) = bound(&mut st);
    let (_, other, theirs, kept) = bound(&mut st);
    let before = picture(&st);
    st.begin();
    assert_eq!(remove_views_of(&mut st, package).unwrap(), 2, "the binding, then the diagram");
    assert_eq!(st.destroy(package).unwrap(), 1, "nothing holds the package any more");
    let delta = st.end().unwrap();
    assert!(!st.is_alive(binding) && !st.is_alive(diagram));
    assert_eq!((defaults::bindings_of(&st, other), defaults::bindings_to(&st, theirs)), (vec![kept], vec![kept]));
    assert_eq!(st.list(model, archforge_core::model::MEMBER).unwrap(), vec![], "the binding was a member too");
    st.apply(&Store::invert(&delta)).unwrap();
    assert_eq!(picture(&st), before);
}

/// A project's view with preview tokens given and spent equals one without, so the engine lets a
/// preview, a query, give a number (AR-713); the numbers count up from 1, and each is vouched for
/// with the digest it was given for only.
#[test]
fn a_view_with_preview_tokens_equals_one_without() {
    let fresh = ProjectView::new(&[]);
    let mut used = fresh.clone();
    assert_eq!((used.previews.give("d1"), used.previews.give("d2")), (1, 2));
    used.previews.spend(SpentToken { number: 1, digest: "d1".into(), old: "a".into(), new: "b".into() });
    assert_eq!(used, fresh);
    assert_eq!(used.previews.spent(1, "d1").map(|s| &*s.new), Some("b"));
    assert!(used.previews.vouches_for(2, "d2") && !used.previews.vouches_for(2, "d1"));
}

/// Tokens applied out of their previews' order raise the highest number forgotten to the highest
/// forgotten, never back down: the second preview's token, applied first and forgotten first, is
/// not vouched for once the first preview's token is forgotten after it (AR-713).
#[test]
fn the_highest_number_forgotten_never_goes_down() {
    let mut tokens = PreviewTokens::default();
    let (first, second) = (tokens.give("d1"), tokens.give("d2"));
    let spent = |number: u64| SpentToken { number, digest: "d".into(), old: "a".into(), new: "b".into() };
    tokens.spend(spent(second));
    tokens.spend(spent(first));
    for n in 0..TOKENS_KEPT {
        tokens.spend(spent(100 + n as u64));
    }
    assert!(tokens.spent(first, "d").is_none() && tokens.spent(second, "d").is_none(), "both forgotten");
    assert!(!tokens.vouches_for(second, "d2"));
}

/// A tag of the Model named as a type tag is but not marked as one, as another tool may leave, is
/// never taken for a type tag (AR-956). A type whose tag would have its name is refused, naming it, as
/// a project with two tags of one name does not open (AR-953); the other tag stays as it was.
#[test]
fn a_tag_named_as_a_type_tag_but_unmarked_is_left_alone() {
    let mut st = bound_store(toy::counter_ids());
    let (model, package, diagram, _) = bound(&mut st);
    let other = st.create(archforge_core::TAG).unwrap();
    st.set(other, archforge_core::tag::NAME, Value::str(&format!("{}package", types::TAG_PREFIX))).unwrap();
    st.push(other, archforge_core::tag::ELEMENT, Value::Ref(package)).unwrap();
    st.push(model, archforge_core::model::TAG, Value::Ref(other)).unwrap();
    assert_eq!(types::tag_key(&st, other), None, "unmarked, it is no type tag");
    let typed: &[&'static str] = &["class", "package"];
    assert_eq!(types::type_of(&st, diagram, typed), Some("class"));
    let alive = st.live();
    let refused = types::set(&mut st, diagram, Some("package")).unwrap_err().to_string();
    assert!(refused.contains("archforge.diagram-type.package") && refused.contains("rename"), "{refused}");
    assert_eq!((types::type_of(&st, diagram, typed), st.live()), (Some("class"), alive), "nothing changed");
    assert_eq!(st.list(other, archforge_core::tag::ELEMENT).unwrap(), vec![Value::Ref(package)]);
}

/// A type tag of the Model, marked, named `key`'s and with an id from the store's source, as an
/// earlier build made it.
fn made_earlier(st: &mut Store, model: Obj, key: &str) -> Obj {
    let t = st.create(archforge_core::TAG).unwrap();
    st.set(t, archforge_core::tag::NAME, Value::str(&format!("{}{key}", types::TAG_PREFIX))).unwrap();
    st.set(t, archforge_core::tag::VALUE, Value::str(types::TAG_MARK)).unwrap();
    st.push(model, archforge_core::model::TAG, Value::Ref(t)).unwrap();
    t
}

/// The type tags of `st`, live, by key.
fn type_tags(st: &Store) -> Vec<(String, Obj)> {
    let mut out: Vec<(String, Obj)> = st.alive().filter_map(|t| Some((types::tag_key(st, t)?, t))).collect();
    out.sort();
    out
}

/// A type tag an earlier build made under an id from the store's source is still its type's tag
/// (AR-956): a diagram given that type is listed by it, and no second tag of that name is made.
#[test]
fn a_type_tag_with_an_id_of_its_own_is_still_its_types_tag() {
    let mut st = bound_store(toy::counter_ids());
    let (model, _, diagram, _) = bound(&mut st);
    let earlier = made_earlier(&mut st, model, "package");
    types::set(&mut st, diagram, Some("package")).unwrap();
    assert_eq!(type_tags(&st), [("package".to_string(), earlier)], "one package tag, the earlier one");
    assert_eq!(st.list(earlier, archforge_core::tag::ELEMENT).unwrap(), vec![Value::Ref(diagram)]);
}

/// An object under a type tag's own id that is no longer that type's tag, its name changed by
/// another tool, keeps the id (AR-956): the type's tag is made under a fresh one, and the diagram
/// is given its type all the same.
#[test]
fn a_type_tags_id_held_by_another_object_leaves_the_tag_a_fresh_id() {
    let mut first = bound_store(toy::counter_ids());
    let (_, _, d, _) = bound(&mut first);
    types::set(&mut first, d, Some("object")).unwrap();
    let [(_, t)] = type_tags(&first)[..] else { panic!("one object tag") };
    let fixed = first.uuid(t).unwrap();
    let mut st = bound_store(toy::counter_ids());
    let (model, _, diagram, _) = bound(&mut st);
    let renamed = st.create_with_uuid(archforge_core::TAG, fixed).unwrap();
    st.set(renamed, archforge_core::tag::NAME, Value::str("renamed")).unwrap();
    st.push(model, archforge_core::model::TAG, Value::Ref(renamed)).unwrap();
    types::set(&mut st, diagram, Some("object")).unwrap();
    let [(_, made)] = type_tags(&st)[..] else { panic!("one object tag") };
    assert_ne!(made, renamed);
    assert_eq!(st.list(made, archforge_core::tag::ELEMENT).unwrap(), vec![Value::Ref(diagram)]);
    assert_eq!(types::type_of(&st, diagram, &["class", "object"]), Some("object"));
}

/// A diagram two type tags list, as no edit leaves but a merge or another tool writing the project
/// could, is named by the rules (AR-956); setting its type lists it by one again, and the rules are
/// content.
#[test]
fn a_diagram_two_type_tags_list_is_a_problem_until_its_type_is_set() {
    let mut st = bound_store(toy::counter_ids());
    let (_, _, diagram, _) = bound(&mut st);
    types::set(&mut st, diagram, Some("package")).unwrap();
    // A second marked tag of another type, listing the same diagram.
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).unwrap();
    let t = st.create(archforge_core::TAG).unwrap();
    st.set(t, archforge_core::tag::NAME, Value::str(&format!("{}object", types::TAG_PREFIX))).unwrap();
    st.set(t, archforge_core::tag::VALUE, Value::str(types::TAG_MARK)).unwrap();
    st.push(t, archforge_core::tag::ELEMENT, Value::Ref(diagram)).unwrap();
    st.push(model, archforge_core::model::TAG, Value::Ref(t)).unwrap();
    let found = rules::problems(&st);
    assert!(found.iter().any(|p| p.contains("more than one type tag")), "{found:?}");
    types::set(&mut st, diagram, Some("object")).unwrap();
    assert_eq!(rules::problems(&st), Vec::<String>::new());
    assert_eq!(types::type_of(&st, diagram, &["class", "package", "object"]), Some("object"));
}
