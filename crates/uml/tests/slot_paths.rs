#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::figure::{EndMark, Line};
use archforge_diagram::{DIAGRAM, EDGE, NODE, Notation, ProjectView, edge};
use archforge_engine::{CommandError, EngineError, Options, Reason, Session, SlotRule};
use archforge_mof::{CompositeSlabs, Obj, Store, Uuid, Value, rows};
use archforge_uml::{ALONE, INSTANCE_VALUE, STRUCTURE_DIAGRAM, UmlNotation, figures, registry, slot_paths};
use serde_json::{Value as Json, json};

type S = Session<Store, ProjectView>;

fn ids(start: u64) -> Box<dyn FnMut() -> Uuid + Send> {
    let mut n = start;
    Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    })
}

fn store(start: u64) -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = archforge_diagram::with_slabs(
        CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .unwrap()
            .with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default()))
            .unwrap(),
    )
    .unwrap();
    Store::new(universe, Box::new(slabs), ids(start))
}

fn session() -> S {
    let mut st = store(0);
    let model = st.create(archforge_core::MODEL).unwrap();
    st.set(model, archforge_core::named_element::NAME, Value::str("Shapes")).unwrap();
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

/// A session over what `s` holds, saved to rows and read back, as a project reopens.
fn reopened(s: &S) -> S {
    reopened_with(s, |_| {})
}

/// [`reopened`], read back with `edit` made to it, as a merge may leave a project.
fn reopened_with(s: &S, edit: impl FnOnce(&mut Store)) -> S {
    let tables: Vec<_> = archforge_core::TABLES.iter().chain(archforge_diagram::TABLES).chain(archforge_uml::TABLES).copied().collect();
    let junctions: Vec<_> = archforge_core::JUNCTIONS.iter().chain(archforge_diagram::JUNCTIONS).chain(archforge_uml::JUNCTIONS).copied().collect();
    let saved = rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = store(1 << 40);
    rows::restore(&mut st, &saved, &tables, &junctions).unwrap();
    edit(&mut st);
    Session::with_view(registry().unwrap(), st, 1, Options::default(), ProjectView::new(ALONE))
}

fn answer(s: &mut S, cmd: &str, p: Json) -> Json {
    s.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}")).value
}

fn run(s: &mut S, cmd: &str, p: Json) -> String {
    answer(s, cmd, p)["id"].as_str().unwrap_or_default().to_string()
}

fn picture_of(st: &Store, keep: impl Fn(Obj) -> bool) -> Vec<String> {
    let u = st.universe();
    st.alive()
        .filter(|o| keep(*o))
        .map(|o| {
            let class = st.class_of(o).unwrap();
            let values: Vec<String> = u
                .info(class)
                .unwrap()
                .stored
                .iter()
                .map(|p| format!("{:?}", st.list(o, *p).ok().or_else(|| st.get(o, *p).ok().map(|v| vec![v]))))
                .collect();
            format!("{o:?} {class:?} {:?} {values:?}", st.container(o).unwrap())
        })
        .collect()
}

fn picture(st: &Store) -> Vec<String> {
    picture_of(st, |_| true)
}

/// What the model holds, without any diagram or what is drawn on one.
fn model(st: &Store) -> Vec<String> {
    picture_of(st, |o| st.class_of(o).ok() != Some(DIAGRAM) && archforge_diagram::diagram_of(st, o).is_none())
}

fn one_step(s: &mut S, cmd: &str, p: Json) -> Json {
    let before = picture(s.doc());
    let out = answer(s, cmd, p);
    let after = picture(s.doc());
    s.undo().unwrap();
    assert_eq!(picture(s.doc()), before, "undo of {cmd}");
    s.redo().unwrap();
    assert_eq!(picture(s.doc()), after, "redo of {cmd}");
    out
}

fn refusal(s: &mut S, cmd: &str, p: Json) -> CommandError {
    let before = picture(s.doc());
    match s.execute(cmd, &p) {
        Err(EngineError::Failed { error, .. }) => {
            assert_eq!(picture(s.doc()), before, "{cmd} {p} changed nothing");
            error
        }
        Err(other) => panic!("{cmd} {p}: not a refusal: {other}"),
        Ok(_) => panic!("{cmd} {p} was carried out; it should be refused"),
    }
}

fn obj(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

fn id_of(st: &Store, o: Obj) -> String {
    st.uuid(o).unwrap().to_string()
}

/// UML 2.5.1's Figure 9.32: a Window whose size is an Area, an association frames between the two
/// that names neither end, and the objects `: Window` and `medium : Area`, the Window's size set to
/// medium, both on one diagram. `small` is another Area, kept off the diagram.
struct Window {
    shapes: String,
    frames: String,
    window: String,
    medium: String,
    small: String,
    d: String,
    cards: [String; 2],
    window_class: String,
    area: String,
}

fn window(s: &mut S) -> Window {
    let shapes = run(s, "uml.package.add", json!({ "name": "Shapes" }));
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": shapes, "name": name }));
    let (window_class, area) = (class(s, "Window"), class(s, "Area"));
    run(s, "uml.attribute.add", json!({ "class": window_class, "name": "size", "type": area }));
    run(s, "uml.attribute.add", json!({ "class": window_class, "name": "title", "type": "String" }));
    let frames = run(s, "uml.association.add", json!({ "from": window_class, "to": area, "name": "frames" }));
    let object = |s: &mut S, name: &str, of: &str| run(s, "uml.object.add", json!({ "package": shapes, "name": name, "classifiers": [of] }));
    let (window, medium, small) = (object(s, "", &window_class), object(s, "medium", &area), object(s, "small", &area));
    run(s, "uml.slot.set", json!({ "object": window, "feature": "size", "values": [medium] }));
    let d = run(s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": shapes, "name": "Figure 9.32" }));
    let place = |s: &mut S, o: &str, x: i32| run(s, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 0 }));
    let cards = [place(s, &window, 0), place(s, &medium, 400)];
    Window { shapes, frames, window, medium, small, d, cards, window_class, area }
}

fn show_path(s: &mut S, w: &Window, d: &str, show: bool) -> Json {
    one_step(s, "uml.slot.show-path", json!({ "diagram": d, "object": w.window, "feature": "size", "show": show }))
}

fn rows(s: &S, element: &str, d: &str) -> Vec<String> {
    let st = s.doc();
    let card = figures::card(st, obj(st, element), obj(st, d)).unwrap();
    card.compartments.iter().flatten().map(|r| r.text.clone()).collect()
}

/// The paths `d` draws for the Window's size, by the edges whose element is a value.
fn paths(s: &S, d: &str) -> Vec<Obj> {
    let st = s.doc();
    st.list(obj(st, d), archforge_diagram::diagram::EDGE)
        .unwrap()
        .iter()
        .filter_map(Value::as_ref)
        .filter(|e| st.get(*e, edge::ELEMENT).unwrap().as_ref().is_some_and(|v| st.class_of(v).ok() == Some(INSTANCE_VALUE)))
        .collect()
}

fn ends_shown(st: &Store, e: Obj) -> [String; 2] {
    let shown = |prop| {
        let n = st.get(e, prop).unwrap().as_ref().unwrap();
        id_of(st, st.get(n, archforge_diagram::node::ELEMENT).unwrap().as_ref().unwrap())
    };
    [shown(edge::SOURCE), shown(edge::TARGET)]
}

fn values(s: &mut S, w: &Window) -> Json {
    let out = answer(s, "uml.slot.list", json!({ "object": w.window }));
    out["features"].as_array().unwrap().iter().find(|f| f["name"] == "size").unwrap()["values"].clone()
}

/// No edge lost the element it shows: every value that went took its path along.
fn no_edge_lost_its_element(st: &Store) {
    let lost = st.alive().filter(|o| st.class_of(*o).ok() == Some(EDGE)).filter(|e| st.get(*e, edge::ELEMENT).unwrap().as_ref().is_none()).count();
    assert_eq!(lost, 0, "an edge without its element");
}

/// Drawing a slot as a path is one undo step that changes the diagram alone: the model reads the
/// same, the path runs from the object holding the slot to the one its value names, solid, an open
/// arrow and the attribute's name at the target and nothing at its middle, and the card stops
/// listing the slot. Drawing it as text again brings the row back, the value untouched.
#[test]
fn a_slot_drawn_as_a_path_changes_the_diagram_alone() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "title", "values": ["Main"] }));
    assert_eq!(rows(&s, &w.window, &w.d), ["size = medium", "title = \"Main\""]);
    let before = model(s.doc());
    let out = show_path(&mut s, &w, &w.d, true);
    assert_eq!(model(s.doc()), before, "no model element changed");
    let [path] = paths(&s, &w.d)[..] else { panic!("one path") };
    let st = s.doc();
    assert_eq!(out["paths"], json!([id_of(st, path)]), "answered with the path's id");
    assert_eq!(ends_shown(st, path), [w.window.clone(), w.medium.clone()], "from the Window to medium");
    let value = st.get(path, edge::ELEMENT).unwrap().as_ref().unwrap();
    assert_eq!(slot_paths::ends(st, value).map(|(a, b)| [id_of(st, a), id_of(st, b)]), Some([w.window.clone(), w.medium.clone()]));
    let line: Line = UmlNotation.line_on(st, value, obj(st, &w.d), true).unwrap();
    assert_eq!(line.ends.each_ref().map(|e| e.mark), [EndMark::None, EndMark::OpenArrow]);
    assert_eq!(line.ends.each_ref().map(|e| e.text.as_deref()), [None, Some("size")], "the attribute's name at the target");
    assert!(!line.dashed && line.title.is_none() && line.keyword.is_none(), "solid, nothing at its middle: {line:?}");
    assert_eq!(UmlNotation.slot_text(st, value, "to_end"), "size", "what a moved label says");
    assert_eq!(rows(&s, &w.window, &w.d), ["title = \"Main\""], "the card stops listing size");
    show_path(&mut s, &w, &w.d, false);
    assert_eq!(model(s.doc()), before, "still no model element changed");
    assert!(paths(&s, &w.d).is_empty());
    assert_eq!(rows(&s, &w.window, &w.d), ["size = medium", "title = \"Main\""], "the row comes back");
}

/// A path taken away by itself, by diagram.disconnect or with the card at its end, leaves the value
/// as it was, and the card lists it again, grown to show it.
#[test]
fn taking_a_path_away_keeps_the_value() {
    let mut s = session();
    let w = window(&mut s);
    let said = values(&mut s, &w);
    show_path(&mut s, &w, &w.d, true);
    let path = id_of(s.doc(), paths(&s, &w.d)[0]);
    let st = s.doc();
    let card = obj(st, &w.cards[0]);
    let low = figures::card(st, obj(st, &w.window), obj(st, &w.d)).unwrap().height().max(20.0);
    let width = archforge_diagram::grid::bounds_of(st, card).width;
    run(&mut s, "diagram.resize", json!({ "node": w.cards[0], "width": width, "height": low }));
    let st = s.doc();
    let needed = figures::card(st, obj(st, &w.window), obj(st, &w.d)).unwrap().height();
    assert!(f64::from(needed) <= archforge_diagram::grid::bounds_of(st, card).height, "as low as its card without the row");
    one_step(&mut s, "diagram.disconnect", json!({ "edge": path }));
    assert_eq!(values(&mut s, &w), said, "the value stays");
    assert_eq!(rows(&s, &w.window, &w.d), ["size = medium"]);
    let st = s.doc();
    let needed = figures::card(st, obj(st, &w.window), obj(st, &w.d)).unwrap().height();
    assert!(f64::from(needed) > f64::from(low), "the row asks for room");
    assert!(archforge_diagram::grid::bounds_of(st, card).height >= f64::from(needed), "the card grew to show the row again");
    show_path(&mut s, &w, &w.d, true);
    one_step(&mut s, "diagram.unplace", json!({ "nodes": [w.cards[1]] }));
    assert!(paths(&s, &w.d).is_empty(), "the path went with medium's card");
    assert_eq!(values(&mut s, &w), said, "the value stays");
    assert_eq!(rows(&s, &w.window, &w.d), ["size = medium"]);
    no_edge_lost_its_element(s.doc());
}

/// A link between the two objects writes its name, `: frames`, while the diagram draws the slot's
/// path between them, though no end of it is adorned, so the link and the path read apart (L3). The
/// rule reads the diagram: another diagram of the same link without the path leaves the name out.
#[test]
fn a_link_writes_its_name_while_a_path_joins_its_objects() {
    let mut s = session();
    let w = window(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": w.frames, "ends": [w.window, w.medium] }));
    let connect = |s: &mut S, d: &str, cards: &[String]| {
        run(s, "diagram.connect", json!({ "diagram": d, "element": link, "source": cards[0], "target": cards[1] }))
    };
    connect(&mut s, &w.d, &w.cards);
    let other = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.shapes, "name": "Other" }));
    let others: Vec<String> = [&w.window, &w.medium]
        .iter()
        .enumerate()
        .map(|(i, o)| run(&mut s, "diagram.place", json!({ "diagram": other, "element": o, "x": 400 * i, "y": 0 })))
        .collect();
    connect(&mut s, &other, &others);
    let title = |s: &S, d: &str| {
        let st = s.doc();
        UmlNotation.line_on(st, obj(st, &link), obj(st, d), true).unwrap().title.map(|t| t.text().into_owned())
    };
    assert_eq!(title(&s, &w.d), None, "no end adorned, no path");
    show_path(&mut s, &w, &w.d, true);
    assert_eq!(title(&s, &w.d).as_deref(), Some(": frames"), "the path joins the link's objects");
    assert_eq!(title(&s, &other), None, "the other diagram draws no path");
    let drawn = answer(&mut s, "diagram.get", json!({ "diagram": w.d }));
    let edge = |id: &str| drawn["edges"].as_array().unwrap().iter().find(|e| e["element"] == id).unwrap().clone();
    assert_eq!(edge(&link)["title"], json!(": frames"), "diagram.get says the link's name");
    let value = id_of(s.doc(), s.doc().get(paths(&s, &w.d)[0], edge::ELEMENT).unwrap().as_ref().unwrap());
    assert_eq!((edge(&value)["title"].clone(), edge(&value)["texts"].clone()), (Json::Null, json!([null, "size"])), "and the path's words");
    show_path(&mut s, &w, &w.d, false);
    assert_eq!(title(&s, &w.d), None, "the path gone, the name goes");
}

/// Whether a diagram draws a slot's path is told once, as its index is built (`Grid::row_lines`), and a
/// card and a link told that none is drawn look for none: what they say on a diagram that draws one shows
/// that they did not look. So a diagram without paths pays for no look on each card and beside each link.
#[test]
fn no_card_and_no_link_looks_for_a_path_where_the_diagram_draws_none() {
    use archforge_diagram::{DiagramView, Grid, grid::bounds_of};
    let mut s = session();
    let w = window(&mut s);
    let link = run(&mut s, "uml.link.add", json!({ "association": w.frames, "ends": [w.window, w.medium] }));
    run(&mut s, "diagram.connect", json!({ "diagram": w.d, "element": link, "source": w.cards[0], "target": w.cards[1] }));
    let row_lines = |s: &S| {
        let (st, view) = (s.doc(), s.view());
        Grid::build_by(st, obj(st, &w.d), |_| false, |e| view.line_role(st, e), |n| bounds_of(st, n)).row_lines()
    };
    assert!(!row_lines(&s), "a link alone says no card's row");
    show_path(&mut s, &w, &w.d, true);
    assert!(row_lines(&s), "the path says one");
    let (st, d) = (s.doc(), obj(s.doc(), &w.d));
    let said = |row_lines: bool| {
        let card = UmlNotation.card_on(st, obj(st, &w.window), d, row_lines).unwrap();
        let line = UmlNotation.line_on(st, obj(st, &link), d, row_lines).unwrap();
        (card.compartments.iter().flatten().count(), line.title.map(|t| t.text().into_owned()))
    };
    assert_eq!(said(true), (0, Some(": frames".into())), "the path found");
    assert_eq!(said(false), (1, None), "and none looked for");
}

/// A value kept keeps exactly the paths it had: a path taken off stays off when the slot is set to the
/// same values again, while the other value keeps its own edge. A value added after the last one is
/// drawn where the value before it is drawn, and nowhere else.
#[test]
fn a_value_kept_keeps_the_paths_it_had() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "uml.attribute.add", json!({ "class": w.window_class, "name": "panes", "type": w.area, "multiplicity": "*" }));
    let large = run(&mut s, "uml.object.add", json!({ "package": w.shapes, "name": "large", "classifiers": [w.area] }));
    for (o, x) in [(&w.small, 0), (&large, 400)] {
        run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": o, "x": x, "y": 400 }));
    }
    let set = |s: &mut S, values: &[&String]| one_step(s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": values }));
    let to = |s: &S, o: &String| paths(s, &w.d).into_iter().filter(|e| ends_shown(s.doc(), *e)[1] == *o).collect::<Vec<_>>();
    set(&mut s, &[&w.medium, &w.small]);
    one_step(&mut s, "uml.slot.show-path", json!({ "diagram": w.d, "object": w.window, "feature": "panes", "show": true }));
    let (to_medium, to_small) = (to(&s, &w.medium), to(&s, &w.small));
    let ([to_medium], [to_small]) = (to_medium.as_slice(), to_small.as_slice()) else { panic!("a path to each") };
    let (to_medium, to_small) = (*to_medium, *to_small);
    let taken = id_of(s.doc(), to_medium);
    run(&mut s, "diagram.disconnect", json!({ "edge": taken }));
    let unchanged = s.revision();
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [w.medium, w.small] }));
    assert_eq!(s.revision(), unchanged, "the same values are no change");
    assert_eq!(paths(&s, &w.d), [to_small], "the path taken off stays off, the other kept as it was");
    set(&mut s, &[&w.medium, &w.small, &large]);
    assert_eq!((to(&s, &w.small), to(&s, &large).len()), (vec![to_small], 1), "large is drawn after small");
    set(&mut s, &[&w.medium]);
    set(&mut s, &[&w.medium, &large]);
    assert!(paths(&s, &w.d).is_empty(), "added after medium, which is not drawn, large is not either");
    no_edge_lost_its_element(s.doc());
}

/// A value set to another object the diagram shows moves its path there: the same edge, its labels
/// and style kept, joining the Window to the new object, in one undo step. Set to an object the
/// diagram does not show, the path goes.
#[test]
fn a_path_moved_to_another_object_keeps_its_edge() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 0, "y": 400 }));
    show_path(&mut s, &w, &w.d, true);
    let [path] = paths(&s, &w.d)[..] else { panic!("one path") };
    let edge_id = id_of(s.doc(), path);
    run(&mut s, "diagram.label", json!({ "edge": edge_id, "kind": "to_end", "at": "target", "dx": 12, "dy": -8 }));
    run(&mut s, "diagram.style", json!({ "ids": [edge_id], "stroke": "#aa3300" }));
    let layout = |s: &S| {
        let e = archforge_diagram::commands::edge_json(s.doc(), path);
        (e["labels"].clone(), e["style"].clone())
    };
    let before = layout(&s);
    assert_eq!(before.0.as_array().map(Vec::len), Some(1));
    one_step(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [w.small] }));
    assert_eq!(paths(&s, &w.d), [path], "the same edge");
    assert_eq!(ends_shown(s.doc(), path), [w.window.clone(), w.small.clone()], "joining the Window to small now");
    assert_eq!(layout(&s), before, "its label and style kept");
    let large = run(&mut s, "uml.object.add", json!({ "package": w.shapes, "name": "large", "classifiers": [w.area] }));
    one_step(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [large] }));
    assert!(paths(&s, &w.d).is_empty(), "large is not on the diagram");
    no_edge_lost_its_element(s.doc());
}

/// The paths follow the slot's values: a value naming another object moves its path to that object's
/// card where the diagram shows it, and takes it away where it does not; clearing the slot, or
/// removing the object a value names, takes the paths along, never leaving an edge without its element.
#[test]
fn a_slots_paths_follow_its_values() {
    let mut s = session();
    let w = window(&mut s);
    let small = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 0, "y": 400 }));
    show_path(&mut s, &w, &w.d, true);
    one_step(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [w.small] }));
    let [path] = paths(&s, &w.d)[..] else { panic!("one path") };
    assert_eq!(ends_shown(s.doc(), path), [w.window.clone(), w.small.clone()], "the path moved to small");
    assert_eq!(rows(&s, &w.window, &w.d), Vec::<String>::new());
    run(&mut s, "diagram.unplace", json!({ "nodes": [small] }));
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [w.medium] }));
    assert!(paths(&s, &w.d).is_empty(), "the diagram drew no path any more");
    show_path(&mut s, &w, &w.d, true);
    one_step(&mut s, "uml.slot.clear", json!({ "object": w.window, "feature": "size" }));
    assert!(paths(&s, &w.d).is_empty(), "cleared with its values");
    no_edge_lost_its_element(s.doc());
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [w.medium] }));
    show_path(&mut s, &w, &w.d, true);
    one_step(&mut s, "element.remove", json!({ "ids": [w.medium] }));
    assert!(paths(&s, &w.d).is_empty(), "the value went with medium, and its path");
    no_edge_lost_its_element(s.doc());
}

/// The choice is kept with the diagram: reopened, the path is there and the card leaves the row out.
#[test]
fn a_path_is_kept_with_the_project() {
    let mut s = session();
    let w = window(&mut s);
    show_path(&mut s, &w, &w.d, true);
    let s = reopened(&s);
    assert_eq!(paths(&s, &w.d).len(), 1);
    assert_eq!(rows(&s, &w.window, &w.d), Vec::<String>::new());
}

/// Only uml.slot.show-path draws a path: diagram.connect-all leaves the values on the card,
/// diagram.connect refuses one, and uml.slot.list with the diagram names the paths it draws.
#[test]
fn only_show_path_draws_a_path() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "diagram.connect-all", json!({ "diagram": w.d }));
    assert!(paths(&s, &w.d).is_empty(), "connect-all drew no path");
    let value = {
        let st = s.doc();
        let size = archforge_uml::objects::slots(st, obj(st, &w.window))[0];
        id_of(st, st.list(size, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap())
    };
    refusal(&mut s, "diagram.connect", json!({ "diagram": w.d, "element": value, "source": w.cards[0], "target": w.cards[1] }));
    assert_eq!(rows(&s, &w.window, &w.d), ["size = medium"]);
    show_path(&mut s, &w, &w.d, true);
    let path = id_of(s.doc(), paths(&s, &w.d)[0]);
    let listed = answer(&mut s, "uml.slot.list", json!({ "object": w.window, "diagram": w.d }));
    let size = listed["features"].as_array().unwrap().iter().find(|f| f["name"] == "size").unwrap().clone();
    assert_eq!(size["paths"], json!([path]));
    let title = listed["features"].as_array().unwrap().iter().find(|f| f["name"] == "title").unwrap().clone();
    assert_eq!(title["paths"], json!([]));
}

/// A path needs a value naming an object the diagram shows: a slot of text, a slot the object does
/// not have, and a value whose object is off the diagram are refused, typed; so is a diagram without
/// the object.
#[test]
fn a_path_needs_an_object_on_the_diagram() {
    let mut s = session();
    let w = window(&mut s);
    let no_path = |feature: &str| Some(Reason::SlotRefused { object: ": Window".into(), feature: feature.into(), why: SlotRule::NoPath });
    let ask = |d: &str, feature: &str| json!({ "diagram": d, "object": w.window, "feature": feature, "show": true });
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "title", "values": ["Main"] }));
    assert_eq!(refusal(&mut s, "uml.slot.show-path", ask(&w.d, "title")).reason, no_path("title"), "text names no object");
    run(&mut s, "uml.slot.clear", json!({ "object": w.window, "feature": "title" }));
    let e = refusal(&mut s, "uml.slot.show-path", ask(&w.d, "title"));
    assert_eq!((e.key.as_deref(), e.reason), (Some("feature"), no_path("title")), "no slot at all");
    run(&mut s, "diagram.unplace", json!({ "nodes": [w.cards[1]] }));
    assert_eq!(refusal(&mut s, "uml.slot.show-path", ask(&w.d, "size")).reason, no_path("size"), "medium is off the diagram");
    let empty = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.shapes, "name": "Empty" }));
    let e = refusal(&mut s, "uml.slot.show-path", ask(&empty, "size"));
    assert_eq!(e.key.as_deref(), Some("diagram"));
    assert!(matches!(e.reason, Some(Reason::NotOnDiagram { .. })), "{:?}", e.reason);
}

/// A value given that the slot holds already is that one wherever it is given: put in another order,
/// or left after the value before it is removed, each value keeps its id, its path, and the path its
/// bends, labels and style, and a value removed takes no other value's path along.
#[test]
fn a_value_kept_keeps_its_path_wherever_it_is_given() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "uml.attribute.add", json!({ "class": w.window_class, "name": "panes", "type": w.area, "multiplicity": "*" }));
    let set = |s: &mut S, values: &[&String]| one_step(s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": values }));
    set(&mut s, &[&w.small, &w.medium]);
    one_step(&mut s, "uml.slot.show-path", json!({ "diagram": w.d, "object": w.window, "feature": "panes", "show": true }));
    let [path] = paths(&s, &w.d)[..] else { panic!("one path, to medium: small is off the diagram") };
    let edge_id = id_of(s.doc(), path);
    run(&mut s, "diagram.route", json!({ "edge": edge_id, "points": [{ "x": 200, "y": 160 }] }));
    run(&mut s, "diagram.label", json!({ "edge": edge_id, "kind": "to_end", "at": "target", "dx": 12, "dy": -8 }));
    run(&mut s, "diagram.style", json!({ "ids": [edge_id], "stroke": "#aa3300" }));
    let drawn = |s: &S| {
        let st = s.doc();
        let value = st.get(path, edge::ELEMENT).unwrap().as_ref();
        (value, archforge_diagram::commands::edge_json(st, path))
    };
    let before = drawn(&s);
    let held = |s: &S| {
        let st = s.doc();
        let slot =
            archforge_uml::slots::listed(st, obj(st, &w.window)).into_iter().find(|l| archforge_core::name_of(st, l.feature) == "panes").unwrap();
        slot.values
    };
    let [small_value, medium_value] = held(&s)[..] else { panic!("two values") };
    set(&mut s, &[&w.medium, &w.small]);
    assert_eq!(held(&s), [medium_value, small_value], "the same values, put in the other order");
    assert_eq!((paths(&s, &w.d), drawn(&s)), (vec![path], before.clone()), "medium's path as it was");
    set(&mut s, &[&w.medium]);
    assert_eq!(held(&s), [medium_value], "small's value went");
    assert_eq!((paths(&s, &w.d), drawn(&s)), (vec![path], before), "medium's value kept its path, its bend, label and style");
    no_edge_lost_its_element(s.doc());
}

/// Showing a slot as a path, or taking it off, changes no card but the object's on that diagram: a
/// card of the object shortened by hand on another diagram keeps its height, while the card on the
/// diagram asked for grows to show the row that comes back.
#[test]
fn a_path_shown_or_taken_off_resizes_no_other_card() {
    let mut s = session();
    let w = window(&mut s);
    let other = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.shapes, "name": "Other" }));
    let elsewhere = run(&mut s, "diagram.place", json!({ "diagram": other, "element": w.window, "x": 0, "y": 0 }));
    let height = |s: &S, card: &str| archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), card)).height;
    let shorten = |s: &mut S, card: &str| {
        let width = archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), card)).width;
        run(s, "diagram.resize", json!({ "node": card, "width": width, "height": 20 }));
        height(s, card)
    };
    let low = shorten(&mut s, &elsewhere);
    assert_eq!(rows(&s, &w.window, &other), ["size = medium"], "the other diagram lists the value");
    let needed = |s: &S, d: &str| f64::from(figures::card(s.doc(), obj(s.doc(), &w.window), obj(s.doc(), d)).unwrap().height());
    assert!(low < needed(&s, &other), "shorter than its rows");
    show_path(&mut s, &w, &w.d, true);
    assert_eq!(height(&s, &elsewhere), low, "showing the path grew no card elsewhere");
    let here = shorten(&mut s, &w.cards[0]);
    show_path(&mut s, &w, &w.d, false);
    assert_eq!(height(&s, &elsewhere), low, "taking it off grew no card elsewhere");
    assert!(height(&s, &w.cards[0]) > here && height(&s, &w.cards[0]) >= needed(&s, &w.d), "the card here grew to show the row");
}

/// A link object drawn without its card follows the second name rule too: with no end adorned, its
/// line writes `: Frame` while the diagram draws a slot's path between its objects, and none once
/// the diagram shows its card, which says it already.
#[test]
fn a_link_objects_line_names_it_while_a_path_joins_its_objects() {
    let mut s = session();
    let w = window(&mut s);
    let frame = run(&mut s, "uml.association-class.add", json!({ "from": w.window_class, "to": w.area, "name": "Frame" }));
    let link = run(&mut s, "uml.link.add", json!({ "association": frame, "ends": [w.window, w.medium] }));
    assert!(figures::link_title(s.doc(), obj(s.doc(), &link)).is_none(), "no end adorned");
    run(&mut s, "diagram.connect", json!({ "diagram": w.d, "element": link, "source": w.cards[0], "target": w.cards[1] }));
    let title = |s: &S| {
        let st = s.doc();
        UmlNotation.line_on(st, obj(st, &link), obj(st, &w.d), true).unwrap().title.map(|t| t.text().into_owned())
    };
    assert_eq!(title(&s), None, "no path yet");
    show_path(&mut s, &w, &w.d, true);
    assert_eq!(title(&s).as_deref(), Some(": Frame"), "the path joins the link object's objects");
    let drawn = answer(&mut s, "diagram.get", json!({ "diagram": w.d }));
    let edge = drawn["edges"].as_array().unwrap().iter().find(|e| e["element"] == link).unwrap().clone();
    assert_eq!(edge["title"], json!(": Frame"), "diagram.get says it as drawn");
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": link, "x": 200, "y": -200 }));
    assert_eq!(title(&s), None, "its card says it");
}

/// Two attributes of one name that an object has from two classes read apart on its card, and so do
/// their paths: each path says its attribute as the card's row does, `Framed::size` and
/// `Sized::size`, at its arrow and where its label is moved, and one drawn renames neither the other's
/// row nor, once both are drawn, the other's path.
#[test]
fn paths_of_two_attributes_of_one_name_read_apart() {
    let mut s = session();
    let w = window(&mut s);
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": w.shapes, "name": name }));
    let (framed, sized, pane) = (class(&mut s, "Framed"), class(&mut s, "Sized"), class(&mut s, "Pane"));
    let mut sizes = Vec::new();
    for general in [&framed, &sized] {
        sizes.push(run(&mut s, "uml.attribute.add", json!({ "class": general, "name": "size", "type": w.area })));
        run(&mut s, "uml.generalization.add", json!({ "specific": pane, "general": general }));
    }
    let a_pane = run(&mut s, "uml.object.add", json!({ "package": w.shapes, "name": "", "classifiers": [pane] }));
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": a_pane, "x": 0, "y": 400 }));
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 400, "y": 400 }));
    for (size, value) in sizes.iter().zip([&w.medium, &w.small]) {
        run(&mut s, "uml.slot.set", json!({ "object": a_pane, "feature": size, "values": [value] }));
    }
    let listed = rows(&s, &a_pane, &w.d);
    assert_eq!(listed, ["^Framed::size = medium", "^Sized::size = small"], "the card tells them apart");
    for (size, left) in sizes.iter().zip([&["^Sized::size = small"][..], &[]]) {
        run(&mut s, "uml.slot.show-path", json!({ "diagram": w.d, "object": a_pane, "feature": size, "show": true }));
        assert_eq!(rows(&s, &a_pane, &w.d), left, "the row left keeps its name");
    }
    let st = s.doc();
    let mut said: Vec<[String; 2]> = paths(&s, &w.d)
        .into_iter()
        .filter(|e| ends_shown(st, *e)[0] == a_pane)
        .map(|e| {
            let value = st.get(e, edge::ELEMENT).unwrap().as_ref().unwrap();
            let at = UmlNotation.line_on(st, value, obj(st, &w.d), true).unwrap().ends[1].text.clone().unwrap_or_default();
            [at, UmlNotation.slot_text(st, value, "to_end")]
        })
        .collect();
    said.sort();
    assert_eq!(said, [["Framed::size", "Framed::size"], ["Sized::size", "Sized::size"]].map(|p| p.map(String::from)));
}

/// Of two values that say the same, as an attribute that is not unique may hold, the one given by its
/// own id is the one kept: the slot set to that one alone keeps its id and its path, and the other
/// goes with its own. A value given by the id of one the slot does not hold is refused.
#[test]
fn a_value_given_by_its_id_keeps_its_path_among_two_alike() {
    let mut s = session();
    let w = window(&mut s);
    let panes = json!({ "class": w.window_class, "name": "panes", "type": w.area, "multiplicity": "*", "unique": false });
    run(&mut s, "uml.attribute.add", panes);
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [w.medium, w.medium] }));
    one_step(&mut s, "uml.slot.show-path", json!({ "diagram": w.d, "object": w.window, "feature": "panes", "show": true }));
    let held = |s: &S| {
        let st = s.doc();
        let slot =
            archforge_uml::slots::listed(st, obj(st, &w.window)).into_iter().find(|l| archforge_core::name_of(st, l.feature) == "panes").unwrap();
        slot.values
    };
    let [first, second] = held(&s)[..] else { panic!("two values") };
    let edge_of = |s: &S, v: Obj| archforge_diagram::commands::edges_showing(s.doc(), obj(s.doc(), &w.d), v);
    let [kept] = edge_of(&s, second)[..] else { panic!("one path for each") };
    assert_eq!(edge_of(&s, first).len(), 1);
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 0, "y": 400 }));
    let by_id = |s: &S, v: Obj| json!({ "id": id_of(s.doc(), v) });
    let (one, other) = (by_id(&s, first), by_id(&s, second));
    one_step(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [w.small, other] }));
    assert_eq!(held(&s), [first, second], "each value at its own place");
    assert_eq!(edge_of(&s, second), [kept], "the one given by its id keeps its path");
    let moved = edge_of(&s, first);
    assert_eq!(moved.len(), 1);
    assert_eq!(ends_shown(s.doc(), moved[0])[1], w.small, "the other's runs to small now");
    one_step(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [other] }));
    assert_eq!(held(&s), [second], "the second stays, the first goes");
    assert_eq!(paths(&s, &w.d), [kept], "with its path, the first's gone with it");
    let e = refusal(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [one] }));
    assert_eq!(e.key.as_deref(), Some("values"), "a value that went is none of the slot's: {e:?}");
    no_edge_lost_its_element(s.doc());
}

/// A path a merge left at another card than its value names, `small`'s, is no path of the value, as
/// a link's line left so is none of its link's: the Window's card lists the slot, `uml.slot.list`
/// names no path and the slot's paths leave it out, diagram.get gives it without a word, and
/// diagram.arrange does not read it. `uml.slot.show-path` runs it from the Window to
/// medium again, keeping its id; `uml.slot.set` with the value it has does too, and takes it away
/// where the diagram does not show medium.
#[test]
fn a_path_left_at_another_card_is_no_path_until_the_slot_is_drawn_or_set_again() {
    let mut s = session();
    let w = window(&mut s);
    let small_card = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 800, "y": 0 }));
    show_path(&mut s, &w, &w.d, true);
    let [path] = paths(&s, &w.d)[..] else { panic!("one path") };
    let path = id_of(s.doc(), path);
    let left = |s: &S| reopened_with(s, |st| st.set(obj(st, &path), edge::TARGET, Value::Ref(obj(st, &small_card))).unwrap());
    let mut s = left(&s);
    let st = s.doc();
    let size = archforge_uml::objects::slots(st, obj(st, &w.window))[0];
    assert_eq!(slot_paths::stale_paths(st, size), [obj(st, &path)], "left at small's card");
    assert_eq!(slot_paths::paths(st, obj(st, &w.d), size), [], "no path of the value");
    assert_eq!(rows(&s, &w.window, &w.d), ["size = medium"], "the card lists the slot");
    let listed = answer(&mut s, "uml.slot.list", json!({ "object": w.window, "diagram": w.d }));
    let listed = listed["features"].as_array().unwrap().iter().find(|f| f["name"] == "size").unwrap()["paths"].clone();
    assert_eq!(listed, json!([]), "uml.slot.list names no path");
    let drawn = answer(&mut s, "diagram.get", json!({ "diagram": w.d }));
    let edge = drawn["edges"].as_array().unwrap().iter().find(|e| e["id"] == path).unwrap();
    assert_eq!((edge["title"].clone(), edge["texts"].clone()), (Json::Null, json!([null, null])), "diagram.get says it writes nothing");
    let arranged = |s: &S| {
        let mut s = reopened(s);
        run(&mut s, "diagram.arrange", json!({ "diagram": w.d }));
        [&w.cards[0], &w.cards[1], &small_card].map(|n| archforge_diagram::grid::bounds_of(s.doc(), obj(s.doc(), n)))
    };
    let mut without = reopened(&s);
    run(&mut without, "diagram.disconnect", json!({ "edge": path }));
    assert_eq!(arranged(&s), arranged(&without), "arranged as if it were not there");
    let out = show_path(&mut s, &w, &w.d, true);
    assert_eq!(out["paths"], json!([path]), "run to medium again, its id kept");
    assert_eq!(ends_shown(s.doc(), obj(s.doc(), &path)), [w.window.clone(), w.medium.clone()]);
    assert_eq!(rows(&s, &w.window, &w.d), Vec::<String>::new(), "the card leaves the slot to the path");
    let mut s = left(&s);
    one_step(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [w.medium] }));
    assert_eq!(ends_shown(s.doc(), obj(s.doc(), &path)), [w.window.clone(), w.medium.clone()], "set again, it runs to medium");
    let mut s = left(&s);
    run(&mut s, "diagram.unplace", json!({ "nodes": [w.cards[1]] }));
    assert_eq!(paths(&s, &w.d).len(), 1, "left at small's card, it stays as medium goes");
    one_step(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [w.medium] }));
    assert_eq!(paths(&s, &w.d), [], "set again with medium off the diagram, it goes");
    no_edge_lost_its_element(s.doc());
}

/// Given one value of the slot, `uml.slot.show-path` takes that value's path alone off the diagram,
/// in one step, and draws it alone again, the other value's path kept with its id and its bends
/// either way; a value the slot does not hold, or one naming an object off the diagram, is refused, each
/// for its own reason.
#[test]
fn a_value_given_is_drawn_or_taken_off_alone() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "uml.attribute.add", json!({ "class": w.window_class, "name": "panes", "type": w.area, "multiplicity": "*" }));
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [w.medium, w.small] }));
    let small_card = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 400, "y": 300 }));
    let ask = |value: &str, show: bool| json!({ "diagram": w.d, "object": w.window, "feature": "panes", "value": value, "show": show });
    answer(&mut s, "uml.slot.show-path", ask("", true));
    let drawn = |s: &S| {
        let st = s.doc();
        let panes = archforge_uml::objects::slots(st, obj(st, &w.window))[1];
        let bends = |e: Obj| st.list(e, edge::WAYPOINT).unwrap().len();
        let values: Vec<Obj> = st.list(panes, archforge_uml::slot::VALUE).unwrap().iter().filter_map(Value::as_ref).collect();
        let edges =
            values.iter().map(|v| archforge_diagram::commands::edges_showing(st, obj(st, &w.d), *v).into_iter().map(|e| (e, bends(e))).collect());
        (values.iter().map(|v| id_of(st, *v)).collect::<Vec<_>>(), edges.collect::<Vec<Vec<_>>>())
    };
    let (values, edges) = drawn(&s);
    let medium_path = id_of(s.doc(), edges[0][0].0);
    run(&mut s, "diagram.route", json!({ "edge": medium_path, "points": [{ "x": 300, "y": 160 }] }));
    let medium = drawn(&s).1[0].clone();
    assert_eq!((medium.len(), medium[0].1, edges[1].len()), (1, 1, 1), "both drawn, medium's path bent");
    let out = one_step(&mut s, "uml.slot.show-path", ask(&values[1], false));
    assert_eq!(drawn(&s).1, [medium.clone(), vec![]], "small's path alone taken off");
    assert_eq!(out["paths"], json!([medium_path]), "the slot's paths left");
    one_step(&mut s, "uml.slot.show-path", ask(&values[1], true));
    let after = drawn(&s).1;
    assert_eq!((&after[0], after[1].len()), (&medium, 1), "small's path alone drawn again");
    let why = |why: SlotRule| Some(Reason::SlotRefused { object: ": Window".into(), feature: "panes".into(), why });
    for on in [true, false] {
        let e = refusal(&mut s, "uml.slot.show-path", ask(&w.window, on));
        assert_eq!((e.key.as_deref(), e.reason), (Some("value"), why(SlotRule::NotItsValue)), "not a value of the slot, shown {on}");
    }
    run(&mut s, "diagram.unplace", json!({ "nodes": [small_card] }));
    let e = refusal(&mut s, "uml.slot.show-path", ask(&values[1], true));
    assert_eq!((e.key.as_deref(), e.reason), (Some("value"), why(SlotRule::NoPath)), "small is off the diagram");
    assert!(e.message.contains(&values[1]), "said of the value given, as medium's is drawn: {}", e.message);
    no_edge_lost_its_element(s.doc());
}

/// What holds a value drawn as a path takes the path along as it goes, in one undo step: the object
/// holding the slot, alone or with its package, and the object the value names; a package removed
/// alone leaves its object to the package above, and the path with it. An attribute, a class or an object's classifier whose slot is set is refused
/// as it is without a path, and the path stays; a type changed leaves the value and its path.
#[test]
fn a_path_goes_with_whatever_takes_its_value() {
    let mut start = session();
    let w = window(&mut start);
    let inner = run(&mut start, "uml.package.add", json!({ "name": "Inner", "parent": w.shapes }));
    run(&mut start, "uml.object.move", json!({ "object": w.window, "package": inner }));
    show_path(&mut start, &w, &w.d, true);
    let [path] = paths(&start, &w.d)[..] else { panic!("one path") };
    let removed = [
        ("the object holding the slot", json!([w.window]), 0),
        ("the object named", json!([w.medium]), 0),
        ("the package and the object in it", json!([inner, w.window]), 0),
        ("the package alone, its object moved up", json!([inner]), 1),
    ];
    for (what, ids, left) in removed {
        let mut s = reopened(&start);
        one_step(&mut s, "element.remove", json!({ "ids": ids }));
        assert_eq!(paths(&s, &w.d).len(), left, "{what}");
        no_edge_lost_its_element(s.doc());
    }
    let size = {
        let st = start.doc();
        id_of(st, slot_paths::feature(st, st.get(path, edge::ELEMENT).unwrap().as_ref().unwrap()).unwrap())
    };
    for id in [&size, &w.window_class, &w.area] {
        refusal(&mut start, "element.remove", json!({ "ids": [id] }));
    }
    refusal(&mut start, "uml.object.set", json!({ "object": w.window, "classifiers": [w.area] }));
    assert_eq!(paths(&start, &w.d), [path], "refused, the path stays");
    let said = values(&mut start, &w);
    one_step(&mut start, "uml.attribute.set", json!({ "attribute": size, "type": w.window_class }));
    assert_eq!((values(&mut start, &w), paths(&start, &w.d)), (said, vec![path]), "of another type, the value and its path stay");
}

/// A card nested in another, as an object's in a package's card, is one a path runs from or to: drawn,
/// listed and taken away there as between two cards of the diagram itself, and gone with the card that
/// holds it.
#[test]
fn a_path_runs_to_a_card_nested_in_another() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "diagram.unplace", json!({ "nodes": [w.cards[1]] }));
    let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner", "parent": w.shapes }));
    run(&mut s, "uml.object.move", json!({ "object": w.medium, "package": inner }));
    let holder = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": inner, "x": 400, "y": 0, "width": 400, "height": 300 }));
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.medium, "x": 440, "y": 80, "parent": holder }));
    let link = run(&mut s, "uml.link.add", json!({ "association": w.frames, "ends": [w.window, w.medium] }));
    show_path(&mut s, &w, &w.d, true);
    let [path] = paths(&s, &w.d)[..] else { panic!("one path") };
    assert_eq!(ends_shown(s.doc(), path), [w.window.clone(), w.medium.clone()]);
    assert_eq!(rows(&s, &w.window, &w.d), Vec::<String>::new(), "the card leaves the row to the path");
    let st = s.doc();
    let title = UmlNotation.line_on(st, obj(st, &link), obj(st, &w.d), true).unwrap().title.map(|t| t.text().into_owned());
    assert_eq!(title.as_deref(), Some(": frames"), "a link between them says its name");
    show_path(&mut s, &w, &w.d, false);
    assert_eq!((paths(&s, &w.d), rows(&s, &w.window, &w.d)), (vec![], vec!["size = medium".to_string()]));
    show_path(&mut s, &w, &w.d, true);
    one_step(&mut s, "diagram.unplace", json!({ "nodes": [holder] }));
    assert_eq!((paths(&s, &w.d), rows(&s, &w.window, &w.d)), (vec![], vec!["size = medium".to_string()]), "gone with the package's card");
    no_edge_lost_its_element(s.doc());
}

/// A path named from the other object than a link's first reads the same: the link says its name
/// whichever of its objects holds the slot, and a path to a third object names no link between two
/// others.
#[test]
fn a_link_says_its_name_whichever_object_holds_the_slot() {
    let mut s = session();
    let w = window(&mut s);
    run(&mut s, "uml.attribute.add", json!({ "class": w.area, "name": "in", "type": w.window_class }));
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 0, "y": 400 }));
    let mut link = |to: &String| run(&mut s, "uml.link.add", json!({ "association": w.frames, "ends": [w.window, to] }));
    let links = [link(&w.medium), link(&w.small)];
    for area in [&w.medium, &w.small] {
        run(&mut s, "uml.slot.set", json!({ "object": area, "feature": "in", "values": [w.window] }));
    }
    let named = |s: &S| {
        let st = s.doc();
        links.each_ref().map(|l| UmlNotation.line_on(st, obj(st, l), obj(st, &w.d), true).unwrap().title.is_some())
    };
    assert_eq!(named(&s), [false, false]);
    one_step(&mut s, "uml.slot.show-path", json!({ "diagram": w.d, "object": w.small, "feature": "in", "show": true }));
    assert_eq!(named(&s), [false, true], "small's path to the Window names its own link alone");
    show_path(&mut s, &w, &w.d, true);
    assert_eq!(named(&s), [true, true]);
}

/// `diagram.get` gives in `texts` all an edge's line writes at each of its ends: an association end's
/// role, then its multiplicity, which is alone where the end has no role, and null for an end that writes
/// neither. A qualifier, a box the line draws, is not in them.
#[test]
fn an_edges_texts_hold_the_role_and_the_multiplicity_of_each_end() {
    let mut s = session();
    let w = window(&mut s);
    let place = |s: &mut S, o: &str, x: i32| run(s, "diagram.place", json!({ "diagram": w.d, "element": o, "x": x, "y": 600 }));
    let cards = [place(&mut s, &w.window_class, 0), place(&mut s, &w.area, 400)];
    let edge = run(&mut s, "diagram.connect", json!({ "diagram": w.d, "element": w.frames, "source": cards[0], "target": cards[1] }));
    let texts = |s: &mut S| {
        let got = answer(s, "diagram.get", json!({ "diagram": w.d }));
        got["edges"].as_array().unwrap().iter().find(|e| e["id"] == json!(edge)).unwrap()["texts"].clone()
    };
    let drawn = |s: &S| {
        let st = s.doc();
        let line = UmlNotation.line_on(st, obj(st, &w.frames), obj(st, &w.d), false).unwrap();
        line.ends.map(|end| (end.role, end.text, end.qualifiers))
    };
    let end = |s: &mut S, end: usize, role: &str, multiplicity: &str| {
        run(s, "uml.association.set-end", json!({ "association": w.frames, "end": end, "role": role, "multiplicity": multiplicity }));
    };
    assert_eq!(texts(&mut s), json!([null, null]), "neither end names anything");
    end(&mut s, 0, "", "0..1");
    end(&mut s, 1, "panes", "1..*");
    assert_eq!(drawn(&s), [(None, Some("0..1".into()), vec![]), (Some("panes".into()), Some("1..*".into()), vec![])]);
    assert_eq!(texts(&mut s), json!(["0..1", "panes 1..*"]), "the role, then the multiplicity");
    run(&mut s, "uml.qualifier.add", json!({ "association": w.frames, "end": 0, "name": "place", "type": "Integer" }));
    assert_eq!(drawn(&s)[0].2.len(), 1, "the qualifier's box");
    assert_eq!(texts(&mut s), json!(["0..1", "panes 1..*"]), "and no qualifier");
}

/// Whether `diagram.get` says every row of the card of `element` on `d` fits it.
fn rows_fit(s: &mut S, element: &str, d: &str) -> bool {
    let got = answer(s, "diagram.get", json!({ "diagram": d }));
    let node = got["nodes"].as_array().unwrap().iter().find(|n| n["element"] == json!(element)).unwrap().clone();
    node["rows_fit"].as_bool().unwrap()
}

/// A row a path said has room when it is the card's again, whichever command takes the path: the
/// package whose card holds the one the path runs to removed, that package card or the named object's
/// taken off the diagram, the path taken off, and the named object's card gone while a row was added.
#[test]
fn a_row_a_path_said_has_room_whichever_command_takes_the_path() {
    let takes: [(&str, fn(&Window, &str, &str, &str) -> Json); 5] = [
        ("element.remove", |_, inner, _, _| json!({ "ids": [inner] })),
        ("diagram.unplace", |_, _, package, _| json!({ "nodes": [package] })),
        ("diagram.unplace", |w, _, _, _| json!({ "nodes": [w.cards[1]] })),
        ("diagram.disconnect", |_, _, _, path| json!({ "edge": path })),
        ("uml.slot.show-path", |w, _, _, _| json!({ "diagram": w.d, "object": w.window, "feature": "size", "show": false })),
    ];
    for (cmd, given) in takes {
        let mut s = session();
        let mut w = window(&mut s);
        let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner" }));
        let package = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": inner, "x": 400, "y": 300, "width": 400, "height": 300 }));
        run(&mut s, "diagram.unplace", json!({ "nodes": [w.cards[1]] }));
        w.cards[1] = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.medium, "x": 20, "y": 60, "parent": package }));
        show_path(&mut s, &w, &w.d, true);
        let path = id_of(s.doc(), paths(&s, &w.d)[0]);
        // The card keeps the height it had for the row the path says, which this row then takes.
        run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "title", "values": ["Main"] }));
        assert!(rows_fit(&mut s, &w.window, &w.d), "{cmd}");
        one_step(&mut s, cmd, given(&w, &inner, &package, &path));
        assert_eq!(rows(&s, &w.window, &w.d), ["size = medium", "title = \"Main\""], "{cmd}: the value's row is the card's again");
        assert!(rows_fit(&mut s, &w.window, &w.d), "{cmd}: and it has room");
    }
}

/// Each slot of an object has one name, on its card's row, at its path and by itself
/// (`objects::row_name`), whatever its feature is called: alone of its name, of one name with another,
/// named as another told apart is said, or longer than a row writes.
#[test]
fn a_slot_has_one_name_on_its_row_and_at_its_path() {
    let mut s = session();
    let w = window(&mut s);
    let long = "n".repeat(120);
    let class = |s: &mut S, name: &str| run(s, "uml.class.add", json!({ "package": w.shapes, "name": name }));
    let pane = class(&mut s, "Pane");
    let mut features = Vec::new();
    for (general, names) in [("Framed", &["size", "depth"][..]), ("Sized", &["size", "Framed::size", long.as_str()])] {
        let general = class(&mut s, general);
        for name in names {
            features.push(run(&mut s, "uml.attribute.add", json!({ "class": general, "name": name, "type": w.area })));
        }
        run(&mut s, "uml.generalization.add", json!({ "specific": pane, "general": general }));
    }
    let a_pane = run(&mut s, "uml.object.add", json!({ "package": w.shapes, "name": "", "classifiers": [pane] }));
    run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": a_pane, "x": 0, "y": 400 }));
    for feature in &features {
        run(&mut s, "uml.slot.set", json!({ "object": a_pane, "feature": feature, "values": [w.medium] }));
    }
    let listed = rows(&s, &a_pane, &w.d);
    let slots = archforge_uml::objects::slots(s.doc(), obj(s.doc(), &a_pane));
    for ((feature, slot), row) in features.iter().zip(slots).zip(listed) {
        let name = archforge_uml::objects::row_name(s.doc(), slot);
        assert_eq!(row, format!("^{name} = medium"));
        let out = answer(&mut s, "uml.slot.show-path", json!({ "diagram": w.d, "object": a_pane, "feature": feature, "show": true }));
        let got = answer(&mut s, "diagram.get", json!({ "diagram": w.d }));
        let edge = got["edges"].as_array().unwrap().iter().find(|e| e["id"] == out["paths"][0]).unwrap();
        assert_eq!(edge["texts"], json!([null, name]), "the path says the row's name");
    }
}

/// The id `uml.slot.show-path` takes under `value` is read from `uml.slot.list` alone, beside the object
/// the value names, so one of two that name the same object is drawn, and kept by `uml.slot.set` given
/// the same id.
#[test]
fn a_values_own_id_is_read_from_the_list_and_given_back() {
    let mut s = session();
    let w = window(&mut s);
    let panes = json!({ "class": w.window_class, "name": "panes", "type": w.area, "multiplicity": "*", "unique": false });
    run(&mut s, "uml.attribute.add", panes);
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [w.medium, w.medium] }));
    let listed = |s: &mut S| {
        let list = answer(s, "uml.slot.list", json!({ "object": w.window, "diagram": w.d }));
        let panes = list["features"].as_array().unwrap().iter().find(|f| f["name"] == "panes").unwrap().clone();
        (panes["values"].as_array().unwrap().clone(), panes["paths"].clone())
    };
    let (values, _) = listed(&mut s);
    let own: Vec<String> = values.iter().map(|v| v["value"].as_str().unwrap().to_string()).collect();
    assert_eq!(values[1], json!({ "id": w.medium, "name": "medium", "value": own[1] }), "the object it names and its own id");
    assert_ne!(own[0], own[1]);
    let ask = json!({ "diagram": w.d, "object": w.window, "feature": "panes", "value": own[1], "show": true });
    let drawn = one_step(&mut s, "uml.slot.show-path", ask)["paths"].clone();
    assert_eq!((drawn.as_array().unwrap().len(), listed(&mut s).1), (1, drawn.clone()), "the second alone drawn");
    let set = answer(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "panes", "values": [{ "id": own[1] }] }));
    assert_eq!(set["values"], json!([values[1]]), "the second kept, by the id the list gave");
    assert_eq!(listed(&mut s).1, drawn, "and its path with it");
}

/// The project of `s` after a merge that left `edges` of one value of the Window's size on `d`: the path
/// drawn already, and one more from the Window's card to each card of `others`, put after it, or before it
/// where `first`.
fn with_more_edges(s: &S, w: &Window, others: &[&str], first: bool) -> S {
    reopened_with(s, |st| {
        let d = obj(st, &w.d);
        let path = st.list(d, archforge_diagram::diagram::EDGE).unwrap().iter().filter_map(Value::as_ref).next().unwrap();
        let value = st.get(path, edge::ELEMENT).unwrap().as_ref().unwrap();
        for (at, other) in others.iter().enumerate() {
            let e = st.create(EDGE).unwrap();
            st.set(e, edge::ELEMENT, Value::Ref(value)).unwrap();
            st.set(e, edge::SOURCE, Value::Ref(obj(st, &w.cards[0]))).unwrap();
            st.set(e, edge::TARGET, Value::Ref(obj(st, other))).unwrap();
            if first {
                st.insert(d, archforge_diagram::diagram::EDGE, u32::try_from(at).unwrap(), Value::Ref(e)).unwrap();
            } else {
                st.push(d, archforge_diagram::diagram::EDGE, Value::Ref(e)).unwrap();
            }
        }
    })
}

/// A merge may leave several edges of one value on a diagram, one at each side's card. Drawing the slot,
/// or setting it as it is, leaves one, its path: one that joins the value's cards already, whatever comes
/// before it, its id and bends kept, the notes linked to the others linked to it, each once; with no such
/// one, one of the others, run between them; and none where the value's object is off the diagram.
#[test]
fn one_edge_of_a_value_is_left_on_a_diagram() {
    let mut s = session();
    let w = window(&mut s);
    let small_card = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 800, "y": 0 }));
    let [first, second] = ["one", "two"].map(|text| run(&mut s, "diagram.note", json!({ "diagram": w.d, "text": text, "x": 0, "y": 600 })));
    show_path(&mut s, &w, &w.d, true);
    let path = paths(&s, &w.d)[0];
    let path = id_of(s.doc(), path);
    run(&mut s, "diagram.route", json!({ "edge": path, "points": [{ "x": 300, "y": 160 }] }));
    run(&mut s, "diagram.link-note", json!({ "diagram": w.d, "note": first, "target": path }));
    let seen_to: [(&str, Json); 2] = [
        ("uml.slot.show-path", json!({ "diagram": w.d, "object": w.window, "feature": "size", "show": true })),
        ("uml.slot.set", json!({ "object": w.window, "feature": "size", "values": [w.medium] })),
    ];
    let notes = |s: &S, e: Obj| {
        let st = s.doc();
        let links = st.referrers(e).into_iter().filter(|(_, side)| *side == edge::TARGET);
        let mut notes: Vec<String> = links.map(|(link, _)| id_of(st, st.get(link, edge::SOURCE).unwrap().as_ref().unwrap())).collect();
        notes.sort();
        notes
    };
    let mut both = vec![first.clone(), second.clone()];
    both.sort();
    for (cmd, given) in &seen_to {
        for before in [true, false] {
            let mut s = with_more_edges(&s, &w, &[&small_card, &w.cards[1]], before);
            for other in paths(&s, &w.d).into_iter().map(|e| id_of(s.doc(), e)).filter(|e| *e != path).collect::<Vec<_>>() {
                for note in [&first, &second] {
                    run(&mut s, "diagram.link-note", json!({ "diagram": w.d, "note": note, "target": other }));
                }
            }
            assert_eq!(paths(&s, &w.d).len(), 3);
            one_step(&mut s, cmd, given.clone());
            let [left] = paths(&s, &w.d)[..] else { panic!("{cmd}: one edge, {:?}", paths(&s, &w.d)) };
            assert_eq!(ends_shown(s.doc(), left), [w.window.clone(), w.medium.clone()], "{cmd}");
            assert_eq!(notes(&s, left), both, "{cmd}: each note linked to it once");
            assert!(before || id_of(s.doc(), left) == path, "{cmd}: the path drawn first stays");
        }
        // Every one left at small's card: the first is run to medium's, the other goes.
        let mut s = with_more_edges(&s, &w, &[&small_card], false);
        assert_eq!(paths(&s, &w.d).len(), 2);
        s = reopened_with(&s, |st| st.set(obj(st, &path), edge::TARGET, Value::Ref(obj(st, &small_card))).unwrap());
        let mut off = reopened(&s);
        one_step(&mut s, cmd, given.clone());
        let [left] = paths(&s, &w.d)[..] else { panic!("{cmd}: one edge") };
        assert_eq!(ends_shown(s.doc(), left), [w.window.clone(), w.medium.clone()], "{cmd}: run to medium's card");
        // The same two with medium's card off the diagram, which leaves them where they are: both go.
        run(&mut off, "diagram.unplace", json!({ "nodes": [w.cards[1]] }));
        assert_eq!(paths(&off, &w.d).len(), 2, "{cmd}: both at small's card still");
        one_step(&mut off, cmd, given.clone());
        assert_eq!((paths(&off, &w.d), rows(&off, &w.window, &w.d)), (vec![], vec!["size = medium".to_string()]), "{cmd}: neither left");
    }
}

/// An edge left at another card by a merge, its value's object off the diagram, is taken away by drawing
/// the slot, in one undo step, where nothing can be drawn and the call would be refused without it, and
/// by taking its path off.
#[test]
fn a_path_left_at_another_card_goes_where_its_object_is_off_the_diagram() {
    let mut s = session();
    let w = window(&mut s);
    let small_card = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 800, "y": 0 }));
    show_path(&mut s, &w, &w.d, true);
    let path = id_of(s.doc(), paths(&s, &w.d)[0]);
    let mut left = reopened_with(&s, |st| st.set(obj(st, &path), edge::TARGET, Value::Ref(obj(st, &small_card))).unwrap());
    run(&mut left, "diagram.unplace", json!({ "nodes": [w.cards[1]] }));
    for on in [true, false] {
        let mut s = reopened(&left);
        assert_eq!(paths(&s, &w.d).len(), 1);
        assert_eq!(show_path(&mut s, &w, &w.d, on)["paths"], json!([]), "shown {on}");
        assert_eq!((paths(&s, &w.d).len(), rows(&s, &w.window, &w.d)), (0, vec!["size = medium".to_string()]));
    }
    let mut s = reopened(&left);
    show_path(&mut s, &w, &w.d, true);
    let e = refusal(&mut s, "uml.slot.show-path", json!({ "diagram": w.d, "object": w.window, "feature": "size", "show": true }));
    assert!(matches!(e.reason, Some(Reason::SlotRefused { why: SlotRule::NoPath, .. })), "nothing left to do: {:?}", e.reason);
}

/// The row of a path a merge left at another card has room: the card is drawn past its node by the row,
/// as a link object's is for an end its line no longer says, no taller than its rows need, and keeps the
/// height it is drawn at once the edge is taken away.
#[test]
fn the_row_of_a_path_left_at_another_card_has_room() {
    let mut s = session();
    let w = window(&mut s);
    let small_card = run(&mut s, "diagram.place", json!({ "diagram": w.d, "element": w.small, "x": 800, "y": 0 }));
    show_path(&mut s, &w, &w.d, true);
    run(&mut s, "uml.slot.set", json!({ "object": w.window, "feature": "title", "values": ["Main"] }));
    let path = id_of(s.doc(), paths(&s, &w.d)[0]);
    let mut s = reopened_with(&s, |st| st.set(obj(st, &path), edge::TARGET, Value::Ref(obj(st, &small_card))).unwrap());
    assert_eq!(rows(&s, &w.window, &w.d), ["size = medium", "title = \"Main\""]);
    let heights = |s: &S| {
        let (st, card) = (s.doc(), obj(s.doc(), &w.cards[0]));
        let drawn = archforge_diagram::grid::drawn_bounds(st, s.view(), card).height;
        let asks = figures::card(st, obj(st, &w.window), obj(st, &w.d)).unwrap().height();
        (archforge_diagram::grid::bounds_of(st, card).height, drawn, f64::from(asks))
    };
    let (stored, drawn, asks) = heights(&s);
    assert!(stored < asks && drawn == asks, "{drawn} drawn on a node {stored} tall, for rows that ask {asks}");
    assert!(rows_fit(&mut s, &w.window, &w.d));
    let takes = [
        ("diagram.disconnect", json!({ "edge": path })),
        ("diagram.unplace", json!({ "nodes": [small_card] })),
        ("uml.slot.show-path", json!({ "diagram": w.d, "object": w.window, "feature": "size", "show": false })),
        ("element.remove", json!({ "ids": [w.small] })),
    ];
    for (cmd, given) in takes {
        let mut s = reopened(&s);
        one_step(&mut s, cmd, given);
        assert_eq!(heights(&s), (asks, asks, asks), "{cmd}: the row is the card's own");
    }
}

/// A diagram removed takes the paths drawn on it along, in one undo step, and no value: another
/// diagram's paths, the slot and its card there stay as they are.
#[test]
fn a_diagram_removed_takes_its_paths_and_no_value() {
    let mut s = session();
    let w = window(&mut s);
    let other = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.shapes, "name": "Other" }));
    for (o, x) in [(&w.window, 0), (&w.medium, 400)] {
        run(&mut s, "diagram.place", json!({ "diagram": other, "element": o, "x": x, "y": 0 }));
    }
    for d in [&w.d, &other] {
        show_path(&mut s, &w, d, true);
    }
    let [kept] = paths(&s, &w.d)[..] else { panic!("one path") };
    // Each element of the model; the Model itself lists its diagrams.
    let elements = |st: &Store| picture_of(st, |o| st.class_of(o).is_ok_and(|c| c.metamodel() == archforge_uml::INDEX));
    let (held, before) = (values(&mut s, &w), elements(s.doc()));
    one_step(&mut s, "diagram.remove", json!({ "diagram": other }));
    assert!(elements(s.doc()) == before && values(&mut s, &w) == held, "nothing of the model");
    let edges = s.doc().alive().filter(|o| s.doc().class_of(*o).ok() == Some(EDGE)).collect::<Vec<_>>();
    assert_eq!((paths(&s, &w.d), edges), (vec![kept], vec![kept]), "the other diagram's path alone is left");
    assert!(rows(&s, &w.window, &w.d).is_empty());
    no_edge_lost_its_element(s.doc());
}

/// Xorshift: the same steps on every run for one seed, no crate, no clock.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).unwrap()
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len())]
    }
}

/// Every node `diagram.get` gives, those nested in another after it.
fn all_nodes(got: &Json) -> Vec<Json> {
    let mut left: Vec<&Json> = got["nodes"].as_array().unwrap().iter().collect();
    let mut all = Vec::new();
    while let Some(n) = left.pop() {
        all.push(n.clone());
        left.extend(n["children"].as_array().into_iter().flatten());
    }
    all
}

/// The paths `d` draws that end at a card nested in another, each with its value and the node its card is
/// nested in.
fn nested_paths(s: &S, d: &str) -> Vec<[Obj; 3]> {
    let st = s.doc();
    let held_in = |e: Obj, side| {
        let (up, _) = st.container(st.get(e, side).unwrap().as_ref().unwrap()).unwrap().unwrap();
        (st.class_of(up).ok() == Some(NODE)).then(|| [e, st.get(e, edge::ELEMENT).unwrap().as_ref().unwrap(), up])
    };
    paths(s, d).into_iter().flat_map(|e| [edge::SOURCE, edge::TARGET].into_iter().filter_map(move |side| held_in(e, side))).collect()
}

/// The ids `uml.slot.list` gives the values of `feature` of the object `o` themselves.
fn own_ids(s: &mut S, o: &str, feature: &str) -> Vec<String> {
    let list = answer(s, "uml.slot.list", json!({ "object": o }));
    let of = list["features"].as_array().unwrap().iter().find(|f| f["name"] == feature).unwrap().clone();
    of["values"].as_array().into_iter().flatten().filter_map(|v| v["value"].as_str().map(str::to_string)).collect()
}

/// What holds after every step, whatever was run: no edge without its element, at most one edge of a
/// value on a diagram, and every object's card on each diagram as tall as its rows ask.
fn paths_hold(s: &mut S, diagrams: &[String], step: &str) {
    no_edge_lost_its_element(s.doc());
    for d in diagrams {
        let st = s.doc();
        let mut seen: Vec<Obj> = paths(s, d).into_iter().map(|e| st.get(e, edge::ELEMENT).unwrap().as_ref().unwrap()).collect();
        let edges = seen.len();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), edges, "two edges of one value after {step}");
        let got = answer(s, "diagram.get", json!({ "diagram": d }));
        for n in all_nodes(&got) {
            assert_ne!(n["rows_fit"], json!(false), "a card's rows without room after {step}: {n}");
        }
    }
}

/// Commands that draw, move and take away slots' paths, in any order: each is refused and changes
/// nothing, or is one step undone and redone exactly, and after it, its undo and its redo what
/// `paths_hold` says holds. Two Windows, each with a size, panes and a title, three Areas and a package
/// whose card others are nested in, on two diagrams; among the steps some take that card with a path to a
/// card in it, the value staying.
#[test]
fn slot_paths_hold_through_any_sequence_of_commands() {
    let mut taken_with_the_package = 0;
    for seed in 1..=12u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut s = session();
        let w = window(&mut s);
        let panes = json!({ "class": w.window_class, "name": "panes", "type": w.area, "multiplicity": "*", "unique": false });
        run(&mut s, "uml.attribute.add", panes);
        let inner = run(&mut s, "uml.package.add", json!({ "name": "Inner", "parent": w.shapes }));
        let other = run(&mut s, "uml.object.add", json!({ "package": inner, "name": "other", "classifiers": [w.window_class] }));
        let large = run(&mut s, "uml.object.add", json!({ "package": inner, "name": "large", "classifiers": [w.area] }));
        let second = run(&mut s, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": w.shapes, "name": "Second" }));
        let (diagrams, holders, areas) = ([w.d.clone(), second], [w.window.clone(), other], [w.medium.clone(), w.small.clone(), large]);
        let everything: Vec<&String> = holders.iter().chain(&areas).chain([&inner]).collect();
        for d in &diagrams {
            let package = json!({ "diagram": d, "element": inner, "x": 600, "y": 400, "width": 800, "height": 600 });
            let package = run(&mut s, "diagram.place", package);
            for (i, area) in areas[1..].iter().enumerate() {
                run(&mut s, "diagram.place", json!({ "diagram": d, "element": area, "x": 40 + 300 * i, "y": 80, "parent": package }));
            }
        }
        for step in 0..150 {
            let (d, o, a, b) = (rng.pick(&diagrams).clone(), rng.pick(&holders).clone(), rng.pick(&areas).clone(), rng.pick(&areas).clone());
            let objects = ["size", "panes"];
            let feature = *rng.pick(&objects);
            let placed = all_nodes(&answer(&mut s, "diagram.get", json!({ "diagram": d })));
            let nodes: Vec<String> = placed.iter().map(|n| n["id"].as_str().unwrap().to_string()).collect();
            let edges: Vec<String> = paths(&s, &d).into_iter().map(|e| id_of(s.doc(), e)).collect();
            let package = placed.iter().find(|n| n["element"] == json!(inner)).map(|n| n["id"].as_str().unwrap());
            let nested = nested_paths(&s, &d);
            let (cmd, given) = match rng.below(23) {
                0..=5 => ("uml.slot.show-path", json!({ "diagram": d, "object": o, "feature": feature, "show": rng.below(4) > 0 })),
                6 => match own_ids(&mut s, &o, "panes") {
                    held if held.is_empty() => continue,
                    held => {
                        let value = rng.pick(&held).clone();
                        ("uml.slot.show-path", json!({ "diagram": d, "object": o, "feature": "panes", "value": value, "show": rng.below(3) > 0 }))
                    }
                },
                7 | 8 => ("uml.slot.set", json!({ "object": o, "feature": "size", "values": [a] })),
                9 | 10 => ("uml.slot.set", json!({ "object": o, "feature": "panes", "values": [a, b] })),
                11 => ("uml.slot.set", json!({ "object": o, "feature": "title", "values": ["Main"] })),
                12 => ("uml.slot.clear", json!({ "object": o, "feature": *rng.pick(&["size", "panes", "title"]) })),
                13..=15 => {
                    let element = *rng.pick(&everything);
                    let mut place = json!({ "diagram": d, "element": element, "x": rng.below(8) * 150, "y": rng.below(8) * 100 });
                    if let Some(package) = package.filter(|_| *element != inner && rng.below(3) > 0) {
                        place["parent"] = json!(package);
                    }
                    ("diagram.place", place)
                }
                16 if !nodes.is_empty() => ("diagram.unplace", json!({ "nodes": [rng.pick(&nodes)] })),
                17 if !edges.is_empty() => ("diagram.disconnect", json!({ "edge": rng.pick(&edges) })),
                18 => ("uml.object.move", json!({ "object": a, "package": if rng.below(2) == 0 { &inner } else { &w.shapes } })),
                // Nested cards are few, so their package's goes a step of its own often enough to take some.
                20 if !nested.is_empty() => ("diagram.unplace", json!({ "nodes": [package] })),
                // A Window's card no taller than its rows, so that a row that comes back needs room.
                21 | 22 => {
                    let Some(n) = placed.iter().find(|n| n["element"] == json!(o)) else { continue };
                    let height = figures::own_card(s.doc(), obj(s.doc(), &o), obj(s.doc(), &d)).unwrap().height();
                    ("diagram.resize", json!({ "node": n["id"], "width": n["width"], "height": height }))
                }
                19 if rng.below(3) == 0 => ("element.remove", json!({ "ids": [*rng.pick(&everything)] })),
                _ => continue,
            };
            let said = format!("seed {seed}, step {step}: {cmd} {given}");
            let before = picture(s.doc());
            let revision = s.revision();
            if let Err(e) = s.execute(cmd, &given) {
                assert!(!e.to_string().contains("refit "), "{e}: {said}");
                assert!(picture(s.doc()) == before, "refused, and changed something: {said}");
                continue;
            }
            let st = s.doc();
            taken_with_the_package +=
                usize::from(nested.iter().any(|[e, v, package]| [e, v, package].map(|o| st.is_alive(*o)) == [false, true, false]));
            paths_hold(&mut s, &diagrams, &said);
            if s.revision() == revision {
                assert!(picture(s.doc()) == before, "no undo step, and changed something: {said}");
                continue;
            }
            let after = picture(s.doc());
            s.undo().unwrap();
            assert!(picture(s.doc()) == before, "undone: {said}");
            paths_hold(&mut s, &diagrams, &format!("the undo of {said}"));
            s.redo().unwrap();
            assert!(picture(s.doc()) == after, "redone: {said}");
            // What an element removed took along is there for the steps after it.
            if cmd == "element.remove" {
                s.undo().unwrap();
            }
        }
    }
    assert!(taken_with_the_package >= 10, "the steps reach paths to nested cards: {taken_with_the_package}");
}
