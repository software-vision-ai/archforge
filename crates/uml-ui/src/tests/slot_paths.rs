//! A slot drawn as a path in the shell (AR-951): its Properties, its check in the slot editor, and
//! Delete on it.

use std::collections::BTreeMap;

use archforge_mof::{Obj, Uuid};
use archforge_shell_api::testing::TestContext;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value as Json, json};

use super::slots::{Panel, press};
use super::{Appearance, NotationUi as _, UmlUi, context, ids, open, properties, revision, run, select, set_language};
use crate::uml_slot_paths::{OBJECT_ID, SHOWN_ID, VALUE_ID};
use crate::uml_slots::SLOT_ID;

type Ids = BTreeMap<&'static str, Uuid>;

/// UML 2.5.1's Figure 9.32: in Shapes, Window, whose size is an Area, `: Window` and `medium : Area`
/// on the diagram Shapes, open, the Window's size set to medium.
fn window() -> (TestContext, Ids) {
    let mut tc = context();
    let mut made = Ids::new();
    let mut add = |tc: &mut TestContext, key: &'static str, cmd: &str, params: Json| -> String {
        let out = run(tc, cmd, params).unwrap_or_else(|e| panic!("{cmd} {key}: {e}"));
        let id = out["id"].as_str().unwrap().to_string();
        made.insert(key, Uuid::parse(&id).unwrap());
        id
    };
    let shapes = add(&mut tc, "Shapes", "uml.package.add", json!({ "name": "Shapes" }));
    let window = add(&mut tc, "Window", "uml.class.add", json!({ "package": shapes, "name": "Window" }));
    let area = add(&mut tc, "Area", "uml.class.add", json!({ "package": shapes, "name": "Area" }));
    add(&mut tc, "size", "uml.attribute.add", json!({ "class": window, "name": "size", "type": area }));
    let a_window = add(&mut tc, "window", "uml.object.add", json!({ "package": shapes, "name": "", "classifiers": [window] }));
    let medium = add(&mut tc, "medium", "uml.object.add", json!({ "package": shapes, "name": "medium", "classifiers": [area] }));
    run(&mut tc, "uml.slot.set", json!({ "object": a_window, "feature": "size", "values": [medium] })).unwrap();
    let d = add(&mut tc, "diagram", "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shapes, "name": "Shapes" }));
    for (o, x) in [(&a_window, 80), (&medium, 480)] {
        run(&mut tc, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": 80 })).unwrap();
    }
    open(&mut tc, made["diagram"]);
    (tc, made)
}

fn show_path(tc: &mut TestContext, made: &Ids, show: bool) -> Json {
    let params = json!({ "diagram": made["diagram"].to_string(), "object": made["window"].to_string(), "feature": "size", "show": show });
    run(tc, "uml.slot.show-path", params).unwrap()
}

/// The value of the Window's size, which the path is drawn for.
fn value(tc: &TestContext, made: &Ids) -> Obj {
    let st = tc.session.as_ref().unwrap().doc();
    let s = archforge_uml::objects::slots(st, st.by_uuid(made["window"]).unwrap())[0];
    st.list(s, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap()
}

fn paths(tc: &TestContext, made: &Ids) -> usize {
    let st = tc.session.as_ref().unwrap().doc();
    archforge_diagram::commands::edges_showing(st, st.by_uuid(made["diagram"]).unwrap(), value(tc, made)).len()
}

fn size_values(tc: &mut TestContext, made: &Ids) -> Json {
    let out = run(tc, "uml.slot.list", json!({ "object": made["window"].to_string() })).unwrap();
    out["features"].as_array().unwrap().iter().find(|f| f["name"] == "size").unwrap()["values"].clone()
}

fn select_path(tc: &mut TestContext, made: &Ids) {
    let v = value(tc, made);
    let id = tc.session.as_ref().unwrap().doc().uuid(v).unwrap();
    select(tc, &id.to_string());
}

/// What is selected, by its ids.
fn selected(tc: &TestContext) -> Vec<Uuid> {
    let session = tc.session.as_ref().unwrap();
    session.view().selection.iter().map(|o| session.doc().uuid(*o).unwrap()).collect()
}

/// A slot whose attribute shares its name with another of the object's is named in Properties and in
/// the toast as its card's row and its path name it, `Framed::size`, whether the path is drawn or not.
#[test]
fn a_shared_name_is_told_apart_in_properties_and_the_toast() {
    let (mut tc, made) = window();
    let (shapes, d) = (made["Shapes"].to_string(), made["diagram"].to_string());
    let mut add = |cmd: &str, params: Json| run(&mut tc, cmd, params).unwrap()["id"].as_str().unwrap().to_string();
    let pane = add("uml.class.add", json!({ "package": shapes, "name": "Pane" }));
    let sizes = ["Framed", "Sized"].map(|name| {
        let general = add("uml.class.add", json!({ "package": shapes, "name": name }));
        add("uml.generalization.add", json!({ "specific": pane, "general": general }));
        add("uml.attribute.add", json!({ "class": general, "name": "size", "type": made["Area"].to_string() }))
    });
    let a_pane = add("uml.object.add", json!({ "package": shapes, "name": "", "classifiers": [pane] }));
    add("diagram.place", json!({ "diagram": d, "element": a_pane, "x": 80, "y": 320 }));
    for size in &sizes {
        run(&mut tc, "uml.slot.set", json!({ "object": a_pane, "feature": size, "values": [made["medium"].to_string()] })).unwrap();
    }
    run(&mut tc, "uml.slot.show-path", json!({ "diagram": d, "object": a_pane, "feature": sizes[0], "show": true })).unwrap();
    let values = {
        let st = tc.session.as_ref().unwrap().doc();
        let slots = archforge_uml::objects::slots(st, st.by_uuid(Uuid::parse(&a_pane).unwrap()).unwrap());
        slots.into_iter().map(|s| st.list(s, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap()).collect::<Vec<_>>()
    };
    let st = tc.session.as_ref().unwrap().doc();
    let names: Vec<String> = values.iter().map(|v| UmlUi.words_on(st, *v, st.by_uuid(made["diagram"])).unwrap().name).collect();
    assert_eq!(names, ["Slot Framed::size of : Pane", "Slot Sized::size of : Pane"], "one drawn, one on the card");
    let drawn = st.uuid(values[0]).unwrap().to_string();
    select(&mut tc, &drawn);
    assert!(tc.cx(|cx| UmlUi.canvas_delete(cx, false)));
    let toast = tc.canvas.toast.as_ref().unwrap().text.clone();
    assert_eq!(toast, "Slot Framed::size of : Pane taken off the diagram; its value stays");
}

/// The path selected says what it is, `Slot size of : Window`, under `Slot as a path · to medium :
/// Area · this diagram`, its panel the Slot's, never a value's generic one: the object holding the
/// slot, the object its value names and the check that draws it as a path, each a row of its own.
#[test]
fn a_path_selected_says_what_it_is() {
    let (mut tc, made) = window();
    show_path(&mut tc, &made, true);
    let v = value(&tc, &made);
    let st = tc.session.as_ref().unwrap().doc();
    let words = UmlUi.words_on(st, v, st.by_uuid(made["diagram"])).unwrap();
    assert_eq!(
        (words.name.as_str(), words.kind.as_str(), words.word.as_str()),
        ("Slot size of : Window", "Slot as a path · to medium : Area · this diagram", "Slot")
    );
    assert_eq!(UmlUi.heading(st, v).as_deref(), Some("Slot"));
    set_language("de");
    assert_eq!(UmlUi.words(st, v).unwrap().name, "Slot size von : Window");
    set_language("en");
    select_path(&mut tc, &made);
    let h = properties(tc, Appearance::Light, egui::vec2(900.0, 900.0));
    assert_eq!(ids(&h), [OBJECT_ID, VALUE_ID, SHOWN_ID]);
}

/// Unticked in the path's Properties, the slot is listed on the card again, in one step, its value
/// kept, and its object selected; the object's slot editor ticks it on again.
#[test]
fn the_check_switches_between_the_path_and_the_row() {
    let (mut tc, made) = window();
    show_path(&mut tc, &made, true);
    select_path(&mut tc, &made);
    let said = size_values(&mut tc, &made);
    let mut h: Panel = properties(tc, Appearance::Light, egui::vec2(900.0, 900.0));
    let was = revision(h.state());
    press(&mut h, SHOWN_ID);
    assert_eq!((paths(h.state(), &made), revision(h.state())), (0, was + 1), "one step");
    assert_eq!(size_values(h.state_mut(), &made), said, "the value stays");
    let selected = h.state().session.as_ref().unwrap().view().selection.clone();
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(selected, [st.by_uuid(made["window"]).unwrap()], "its object selected");
    h.run();
    let check = format!("{SLOT_ID}.{}.path", made["size"]);
    assert!(ids(&h).contains(&check), "the slot editor offers the check: {:?}", ids(&h));
    press(&mut h, &check);
    assert_eq!((paths(h.state(), &made), revision(h.state())), (1, was + 2), "drawn as a path again");
}

/// The slot editor offers the check only for a slot naming an object the open diagram shows.
#[test]
fn the_slot_editor_offers_the_path_only_where_one_can_be_drawn() {
    let (mut tc, made) = window();
    select(&mut tc, &made["window"].to_string());
    let check = format!("{SLOT_ID}.{}.path", made["size"]);
    let medium_card = {
        let st = tc.session.as_ref().unwrap().doc();
        let node = archforge_diagram::views_of(st, st.by_uuid(made["medium"]).unwrap()).2[0];
        st.uuid(node).unwrap().to_string()
    };
    let mut h: Panel = properties(tc, Appearance::Light, egui::vec2(900.0, 1400.0));
    assert!(ids(&h).contains(&check), "medium is on the diagram");
    run(h.state_mut(), "diagram.unplace", json!({ "nodes": [medium_card] })).unwrap();
    h.run();
    assert!(!ids(&h).contains(&check), "medium is off it");
}

/// Delete on a selected path takes it off the diagram, Shift held or not, as one undo step, and the
/// value stays, nothing selected for the next press; with no path selected, a value the diagram does not
/// draw among them, UML leaves Delete to the shell.
#[test]
fn delete_takes_a_path_off_the_diagram_and_keeps_its_value() {
    for shift in [false, true] {
        let (mut tc, made) = window();
        show_path(&mut tc, &made, true);
        let said = size_values(&mut tc, &made);
        select_path(&mut tc, &made);
        let was = revision(&tc);
        assert!(tc.cx(|cx| UmlUi.canvas_delete(cx, shift)), "UML takes the key");
        assert_eq!((paths(&tc, &made), revision(&tc)), (0, was + 1), "one step, shift {shift}");
        assert_eq!(selected(&tc), Vec::<Uuid>::new(), "nothing selected, so the next press takes nothing");
        assert_eq!(size_values(&mut tc, &made), said, "the value stays");
        tc.session.as_mut().unwrap().undo().unwrap();
        assert_eq!(paths(&tc, &made), 1, "undone, the path is back");
        select(&mut tc, &made["window"].to_string());
        assert!(!tc.cx(|cx| UmlUi.canvas_delete(cx, shift)), "an object is the shell's to delete");
        show_path(&mut tc, &made, false);
        select_path(&mut tc, &made);
        assert!(!tc.cx(|cx| UmlUi.canvas_delete(cx, shift)), "a value not drawn leaves the key to the shell");
        let st = tc.session.as_ref().unwrap().doc();
        assert!(UmlUi.line_is_layout(st, value(&tc, &made)), "which never removes it from the model");
        assert!(!UmlUi.line_is_layout(st, st.by_uuid(made["window"]).unwrap()));
    }
}

/// Delete with several paths selected takes every one of them off the open diagram in one undo step,
/// their values kept, and leaves another element selected beside them as it is.
#[test]
fn delete_takes_every_selected_path_off_in_one_step() {
    let (mut tc, made) = window();
    let (shapes, window_class, medium) = (made["Shapes"].to_string(), made["Window"].to_string(), made["medium"].to_string());
    let other = run(&mut tc, "uml.object.add", json!({ "package": shapes, "name": "other", "classifiers": [window_class] })).unwrap();
    let other = other["id"].as_str().unwrap().to_string();
    run(&mut tc, "uml.slot.set", json!({ "object": other, "feature": "size", "values": [medium] })).unwrap();
    run(&mut tc, "diagram.place", json!({ "diagram": made["diagram"].to_string(), "element": other, "x": 80, "y": 320 })).unwrap();
    show_path(&mut tc, &made, true);
    let params = json!({ "diagram": made["diagram"].to_string(), "object": other, "feature": "size", "show": true });
    run(&mut tc, "uml.slot.show-path", params).unwrap();
    let drawn = |tc: &TestContext| {
        let st = tc.session.as_ref().unwrap().doc();
        let d = st.by_uuid(made["diagram"]).unwrap();
        let value_of = |o: Uuid| {
            let s = archforge_uml::objects::slots(st, st.by_uuid(o).unwrap())[0];
            st.list(s, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap()
        };
        let values = [value_of(made["window"]), value_of(Uuid::parse(&other).unwrap())];
        (values.map(|v| archforge_diagram::commands::edges_showing(st, d, v).len()), values.map(|v| st.uuid(v).unwrap().to_string()))
    };
    let (before, values) = drawn(&tc);
    assert_eq!(before, [1, 1], "two paths drawn");
    let said = size_values(&mut tc, &made);
    tc.session.as_mut().unwrap().execute("view.select", &json!({ "ids": [values[0], values[1], window_class] })).unwrap();
    let was = revision(&tc);
    assert!(tc.cx(|cx| UmlUi.canvas_delete(cx, false)), "UML takes the key");
    assert_eq!((drawn(&tc).0, revision(&tc)), ([0, 0], was + 1), "both paths off, in one step");
    assert_eq!(size_values(&mut tc, &made), said, "the values stay");
    assert!(tc.session.as_ref().unwrap().doc().by_uuid(made["Window"]).is_some(), "the class selected beside them stays");
    assert_eq!(selected(&tc), [made["Window"]], "and stays selected, for the next Delete");
    tc.session.as_mut().unwrap().undo().unwrap();
    assert_eq!(drawn(&tc).0, [1, 1], "one undo brings both back");
}

/// Of two values that say the same, as an attribute that is not unique may hold, the first one's
/// remove takes that one away and keeps the second, with its id and its path.
#[test]
fn removing_the_first_of_two_alike_keeps_the_seconds_path() {
    let (mut tc, made) = window();
    let (window_class, medium) = (made["Window"].to_string(), made["medium"].to_string());
    let panes = json!({ "class": window_class, "name": "panes", "type": made["Area"].to_string(), "multiplicity": "*", "unique": false });
    let panes = run(&mut tc, "uml.attribute.add", panes).unwrap()["id"].as_str().unwrap().to_string();
    run(&mut tc, "uml.slot.set", json!({ "object": made["window"].to_string(), "feature": panes, "values": [medium, medium] })).unwrap();
    let params = json!({ "diagram": made["diagram"].to_string(), "object": made["window"].to_string(), "feature": panes, "show": true });
    run(&mut tc, "uml.slot.show-path", params).unwrap();
    let held = |tc: &TestContext| {
        let st = tc.session.as_ref().unwrap().doc();
        let o = st.by_uuid(made["window"]).unwrap();
        let line = archforge_uml::slots::listed(st, o).into_iter().find(|l| archforge_core::name_of(st, l.feature) == "panes").unwrap();
        let d = st.by_uuid(made["diagram"]).unwrap();
        line.values.iter().map(|v| (*v, archforge_diagram::commands::edges_showing(st, d, *v))).collect::<Vec<_>>()
    };
    let Ok([_, second]) = <[_; 2]>::try_from(held(&tc)) else { panic!("two values") };
    assert_eq!(second.1.len(), 1, "each drawn as a path");
    select(&mut tc, &made["window"].to_string());
    let mut h: Panel = properties(tc, Appearance::Light, egui::vec2(900.0, 1400.0));
    let was = revision(h.state());
    press(&mut h, &format!("{SLOT_ID}.{panes}.value.0.remove"));
    assert_eq!(revision(h.state()), was + 1, "one step");
    assert_eq!(held(h.state()), [second], "the second stays, with its path");
}

/// A value the open diagram does not draw as a path is no path there: taken off, its Properties say
/// `Slot · model`, as with no diagram said, never `this diagram`, and offer the check that draws it
/// while the diagram shows both objects, and not once it does not.
#[test]
fn a_value_the_open_diagram_does_not_draw_is_not_said_to_be_a_path_there() {
    let (mut tc, made) = window();
    show_path(&mut tc, &made, true);
    let v = value(&tc, &made);
    let kind = |tc: &TestContext| {
        let st = tc.session.as_ref().unwrap().doc();
        (UmlUi.words_on(st, v, st.by_uuid(made["diagram"])).unwrap().kind, UmlUi.words(st, v).unwrap().kind)
    };
    assert_eq!(kind(&tc), ("Slot as a path · to medium : Area · this diagram".to_string(), "Slot · model".to_string()));
    show_path(&mut tc, &made, false);
    assert_eq!(kind(&tc), ("Slot · model".to_string(), "Slot · model".to_string()), "taken off the open diagram");
    select_path(&mut tc, &made);
    let medium_card = {
        let st = tc.session.as_ref().unwrap().doc();
        let node = archforge_diagram::views_of(st, st.by_uuid(made["medium"]).unwrap()).2[0];
        st.uuid(node).unwrap().to_string()
    };
    let mut h: Panel = properties(tc, Appearance::Light, egui::vec2(900.0, 900.0));
    assert_eq!(ids(&h), [OBJECT_ID, VALUE_ID, SHOWN_ID], "the check that draws it here");
    run(h.state_mut(), "diagram.unplace", json!({ "nodes": [medium_card] })).unwrap();
    h.run();
    assert_eq!(ids(&h), [OBJECT_ID, VALUE_ID], "no check where it cannot be drawn");
}

/// The Window's panes, of many Areas, set to medium and to `small`, placed under medium, and each
/// drawn as a path: the attribute's id.
fn two_panes(tc: &mut TestContext, made: &Ids) -> String {
    let (shapes, area, d) = (made["Shapes"].to_string(), made["Area"].to_string(), made["diagram"].to_string());
    let small = run(tc, "uml.object.add", json!({ "package": shapes, "name": "small", "classifiers": [area] })).unwrap();
    let small = small["id"].as_str().unwrap().to_string();
    run(tc, "diagram.place", json!({ "diagram": d, "element": small, "x": 480, "y": 320 })).unwrap();
    let panes = json!({ "class": made["Window"].to_string(), "name": "panes", "type": area, "multiplicity": "*" });
    let panes = run(tc, "uml.attribute.add", panes).unwrap()["id"].as_str().unwrap().to_string();
    let window = made["window"].to_string();
    run(tc, "uml.slot.set", json!({ "object": window, "feature": panes, "values": [made["medium"].to_string(), small] })).unwrap();
    run(tc, "uml.slot.show-path", json!({ "diagram": d, "object": window, "feature": panes, "show": true })).unwrap();
    panes
}

/// The values of the Window's panes, each with its edges on the diagram and their bends.
fn panes_drawn(tc: &TestContext, made: &Ids) -> Vec<(Obj, Vec<(Obj, usize)>)> {
    let st = tc.session.as_ref().unwrap().doc();
    let o = st.by_uuid(made["window"]).unwrap();
    let line = archforge_uml::slots::listed(st, o).into_iter().find(|l| archforge_core::name_of(st, l.feature) == "panes").unwrap();
    let d = st.by_uuid(made["diagram"]).unwrap();
    let bends = |e: Obj| st.list(e, archforge_diagram::edge::WAYPOINT).unwrap().len();
    line.values.iter().map(|v| (*v, archforge_diagram::commands::edges_showing(st, d, *v).into_iter().map(|e| (e, bends(e))).collect())).collect()
}

/// Of two values drawn as paths, one taken off leaves the slot editor's check with a dash, neither
/// ticked nor empty; a click draws the one taken off, in one step, and keeps the other's path with
/// its id, and the check is ticked.
#[test]
fn some_values_drawn_show_a_dash_and_a_click_draws_the_rest() {
    let (mut tc, made) = window();
    let panes = two_panes(&mut tc, &made);
    let Ok([(_, first), (_, second)]) = <[_; 2]>::try_from(panes_drawn(&tc, &made)) else { panic!("two values") };
    assert_eq!((first.len(), second.len()), (1, 1), "each drawn as a path");
    let second = tc.session.as_ref().unwrap().doc().uuid(second[0].0).unwrap().to_string();
    run(&mut tc, "diagram.disconnect", json!({ "edge": second })).unwrap();
    select(&mut tc, &made["window"].to_string());
    let mut h: Panel = properties(tc, Appearance::Light, egui::vec2(900.0, 1400.0));
    let label = "Show panes as a path on this diagram";
    let toggled = |h: &Panel| h.get_by_label(label).accesskit_node().toggled();
    assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::Mixed), "one of two drawn");
    let was = revision(h.state());
    press(&mut h, &format!("{SLOT_ID}.{panes}.path"));
    assert_eq!(revision(h.state()), was + 1, "one step");
    let Ok([(_, kept), (_, again)]) = <[_; 2]>::try_from(panes_drawn(h.state(), &made)) else { panic!("two values") };
    assert_eq!((kept, again.len()), (first, 1), "the first's path kept, the second drawn again");
    h.run();
    assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::True), "both drawn");
}

/// The check in one path's Properties is a check box ticked while the open diagram draws that value
/// as a path. Unticked, it takes that value's path alone off the diagram, in one step, the other
/// value's path kept with its id and its bends; ticked again with the value selected, it draws that
/// value alone, the other path still as it was.
#[test]
fn the_check_of_one_path_draws_or_takes_off_its_value_alone() {
    let (mut tc, made) = window();
    two_panes(&mut tc, &made);
    let Ok([(_, first), (small, _)]) = <[_; 2]>::try_from(panes_drawn(&tc, &made)) else { panic!("two values") };
    let edge = tc.session.as_ref().unwrap().doc().uuid(first[0].0).unwrap().to_string();
    run(&mut tc, "diagram.route", json!({ "edge": edge, "points": [{ "x": 400, "y": 60 }] })).unwrap();
    let first = panes_drawn(&tc, &made)[0].1.clone();
    assert_eq!(first[0].1, 1, "a bend on medium's path");
    let small = tc.session.as_ref().unwrap().doc().uuid(small).unwrap().to_string();
    select(&mut tc, &small);
    let mut h: Panel = properties(tc, Appearance::Light, egui::vec2(900.0, 900.0));
    let check = |h: &Panel| {
        let node = h.get_by_label("Show as path on this diagram").accesskit_node();
        (node.role(), node.toggled())
    };
    assert_eq!(check(&h), (egui::accesskit::Role::CheckBox, Some(egui::accesskit::Toggled::True)), "a check box, ticked");
    let was = revision(h.state());
    press(&mut h, SHOWN_ID);
    let drawn = |h: &Panel| panes_drawn(h.state(), &made).into_iter().map(|(_, edges)| edges).collect::<Vec<_>>();
    assert_eq!((drawn(&h), revision(h.state())), (vec![first.clone(), vec![]], was + 1), "small's path alone taken off, in one step");
    select(h.state_mut(), &small);
    h.run();
    assert_eq!(check(&h), (egui::accesskit::Role::CheckBox, Some(egui::accesskit::Toggled::False)), "unticked");
    press(&mut h, SHOWN_ID);
    let [kept, again] = <[_; 2]>::try_from(drawn(&h)).unwrap();
    assert_eq!((kept, again.len(), revision(h.state())), (first, 1, was + 2), "small's path alone drawn, in one step");
}
