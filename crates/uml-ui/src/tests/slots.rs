//! An object's Slots in its Properties (AR-954): its values filled, changed, cleared and shown, each
//! attribute's line found by the attribute's name.

use std::collections::BTreeMap;

use archforge_mof::{ClassId, Obj, PropId, Store, Uuid, Value};
use archforge_shell_api::testing::{TestContext, click};
use archforge_uml::values::{Value as Given, make};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value as Json, json};

use super::{Appearance, context, ids, key, open, painted, properties, rect_of, retype, revision, run, select, uml};
use crate::uml_slots::SLOT_ID;

pub(super) type Panel = Harness<'static, TestContext>;

/// The model the lines are drawn for. In Zoo: the enumeration Status (Active, Retired); the class
/// Being (alive : Boolean); Dog specializing it, with name : String, age : Integer, status : Status,
/// tags : String `[0..*]`, risk : Integer and mood : Status; Old (chip : String), no classifier of an
/// object. rex and tess are objects of Dog, rex placed on the diagram Pets and tess not. As a file
/// may give them, rex has a read-only Expression for risk and an OpaqueExpression in OCL for mood,
/// and a slot left over for chip. Gives the context with rex selected, and the ids by name.
pub(super) fn zoo() -> (TestContext, BTreeMap<&'static str, Uuid>) {
    let mut tc = context();
    let mut made = BTreeMap::new();
    let mut add = |tc: &mut TestContext, key: &'static str, cmd: &str, params: Json| -> String {
        let out = run(tc, cmd, params).unwrap_or_else(|e| panic!("{cmd} {key}: {e}"));
        let id = out["id"].as_str().unwrap().to_string();
        made.insert(key, Uuid::parse(&id).unwrap());
        id
    };
    let zoo = add(&mut tc, "Zoo", "uml.package.add", json!({ "name": "Zoo" }));
    let status = add(&mut tc, "Status", "uml.enumeration.add", json!({ "package": zoo, "name": "Status" }));
    for literal in ["Active", "Retired"] {
        add(&mut tc, literal, "uml.literal.add", json!({ "enumeration": status, "name": literal }));
    }
    let being = add(&mut tc, "Being", "uml.class.add", json!({ "package": zoo, "name": "Being" }));
    let dog = add(&mut tc, "Dog", "uml.class.add", json!({ "package": zoo, "name": "Dog" }));
    let old = add(&mut tc, "Old", "uml.class.add", json!({ "package": zoo, "name": "Old" }));
    add(&mut tc, "is-a", "uml.generalization.add", json!({ "specific": dog, "general": being }));
    for (class, name, ty, multiplicity) in [
        (&being, "alive", "Boolean", "1"),
        (&dog, "name", "String", "1"),
        (&dog, "age", "Integer", "1"),
        (&dog, "status", &status, "1"),
        (&dog, "tags", "String", "0..*"),
        (&dog, "risk", "Integer", "1"),
        (&dog, "mood", &status, "1"),
        (&old, "chip", "String", "1"),
    ] {
        add(&mut tc, name, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty, "multiplicity": multiplicity }));
    }
    for name in ["rex", "tess"] {
        add(&mut tc, name, "uml.object.add", json!({ "package": zoo, "name": name, "classifiers": [dog] }));
    }
    let pets = add(&mut tc, "Pets", "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": zoo, "name": "Pets" }));
    run(&mut tc, "diagram.place", json!({ "diagram": pets, "element": made["rex"].to_string(), "x": 80, "y": 80 })).unwrap();
    filed(&mut tc, 0xa0, |st| {
        let of = |key: &str| st.by_uuid(made[key]).unwrap();
        let (rex, risk, mood, chip) = (of("rex"), of("risk"), of("mood"), of("chip"));
        let sum = told(st, archforge_uml::EXPRESSION, archforge_uml::expression::SYMBOL, "sum");
        let ocl = told(st, archforge_uml::OPAQUE_EXPRESSION, archforge_uml::opaque_expression::BODY, "calm");
        st.push(ocl, archforge_uml::opaque_expression::LANGUAGE, Value::str("OCL")).unwrap();
        let number = make(st, &Given::String("N 7".into()), None).unwrap();
        for (feature, value) in [(risk, sum), (mood, ocl), (chip, number)] {
            slot(st, rex, feature, value);
        }
    });
    select(&mut tc, &made["rex"].to_string());
    (tc, made)
}

/// Changes the model as a file may have it, which no command does, its new ids from `seed`.
pub(super) fn filed(tc: &mut TestContext, seed: u8, change: impl FnOnce(&mut Store)) {
    let ids = |seed: u8| {
        let mut n: u64 = 0;
        Box::new(move || {
            n += 1;
            let mut r = [seed; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            Uuid::v7(1_761_670_800_000, r)
        })
    };
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let now = archforge_mof::rows::snapshot(tc.session.as_ref().unwrap().doc(), &tables, &junctions).unwrap();
    let mut st = archforge_notations::NOTATIONS.store(ids(seed)).unwrap();
    archforge_mof::rows::restore(&mut st, &now, &tables, &junctions).unwrap();
    change(&mut st);
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    tc.session = Some(archforge_notations::NOTATIONS.session_from_rows(&rows, ids(seed + 1)).unwrap());
}

/// A value specification of `class` whose `prop` holds `text`.
fn told(st: &mut Store, class: ClassId, prop: PropId, text: &str) -> Obj {
    let v = st.create(class).unwrap();
    if st.push(v, prop, Value::str(text)).is_err() {
        st.set(v, prop, Value::str(text)).unwrap();
    }
    v
}

/// Gives `object` one more slot of `feature`, holding `value`.
pub(super) fn slot(st: &mut Store, object: Obj, feature: Obj, value: Obj) {
    let s = st.create(archforge_uml::SLOT).unwrap();
    st.set(s, archforge_uml::slot::DEFINING_FEATURE, Value::Ref(feature)).unwrap();
    st.push(s, archforge_uml::slot::VALUE, Value::Ref(value)).unwrap();
    st.push(object, archforge_uml::instance_specification::SLOT, Value::Ref(s)).unwrap();
}

/// The panel of `tc`'s selection, tall enough for every line.
fn panel(tc: TestContext) -> Panel {
    properties(tc, Appearance::Light, egui::vec2(900.0, 1400.0))
}

/// The id of `part` of `feature`'s line.
fn at(made: &BTreeMap<&str, Uuid>, feature: &str, part: &str) -> String {
    format!("{SLOT_ID}.{}.{part}", made[feature])
}

/// Clicks the control `id`.
pub(super) fn press(h: &mut Panel, id: &str) {
    let centre = rect_of(h, id).center();
    click(h, centre);
}

/// Types `text` over the field `id` and presses Enter.
fn enter(h: &mut Panel, id: &str, text: &str) {
    retype(h, id, text);
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
}

/// The values `object` has for `feature` as `uml.slot.list` gives them, null for no slot; one that
/// names an object by that object alone, without the id of the value itself.
fn values(h: &mut Panel, object: Uuid, feature: &str) -> Json {
    let listed = run(h.state_mut(), "uml.slot.list", json!({ "object": object.to_string() })).unwrap();
    let row = listed["features"].as_array().unwrap().iter().find(|f| f["name"] == feature).cloned();
    let mut values = row.unwrap_or_else(|| panic!("no attribute {feature}"))["values"].clone();
    for object in values.as_array_mut().into_iter().flatten().filter_map(Json::as_object_mut).filter(|o| o.contains_key("name")) {
        object.remove("value").expect("the value's own id");
    }
    values
}

/// Does `act`, which gives `feature` of `object` the values `after`, in one undo step: undone, it has
/// those it had; redone, `after` again.
fn one_step(h: &mut Panel, object: Uuid, feature: &str, after: Json, act: impl FnOnce(&mut Panel)) {
    let (before, was) = (values(h, object, feature), revision(h.state()));
    act(h);
    assert_eq!(values(h, object, feature), after, "{feature}: what it has after");
    assert_eq!(revision(h.state()), was + 1, "{feature}: one step");
    assert_eq!(h.state().panels.notice, None, "{feature}");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(values(h, object, feature), before, "{feature}: undone");
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
    assert_eq!(values(h, object, feature), after, "{feature}: redone");
}

/// Whether what the control named `label` says it is, on or off, is `on`.
fn is_on(h: &Panel, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// Whether the keyboard is in the control `id`.
fn focused(h: &Panel, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(archforge_shell_api::widgets::egui_id(id)))
}

/// An object's panel lists every attribute its classifiers have or inherit, its own first, set or
/// not, then the one a slot is left over for, under `Slots · n`, `n` the slots it has; an inherited
/// one carries its card's `^`, each its type; and each says which state it is in, the String "null"
/// never as null. An object with nothing to fill says so.
#[test]
fn every_attribute_has_a_line_that_says_what_the_object_has_for_it() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "name", "values": ["null"] })).unwrap();
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "age", "values": [null] })).unwrap();
    let mut h = panel(tc);
    let lines: Vec<String> = ids(&h).into_iter().filter(|id| id.starts_with(SLOT_ID) && id.matches('.').count() == 3).collect();
    let order = ["name", "age", "status", "tags", "risk", "mood", "alive", "chip"];
    assert_eq!(lines, order.map(|f| format!("{SLOT_ID}.{}", made[f])));
    let shown = painted(&h);
    for text in ["Slots · 5", "^alive", " : Boolean", "name", " : String"] {
        assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
    }
    for said in [
        "name : String: \"null\"",
        "age : Integer: explicitly null",
        "status : Status: not shown",
        "risk : Integer: read only, Expression · sum",
        "mood : Status: read only, OpaqueExpression · {OCL} calm",
        "^alive : Boolean: not shown",
    ] {
        assert!(h.query_by_label(said).is_some(), "{said}");
    }
    let chip = h.get_by_label_contains("chip : String: \"N 7\"").accesskit_node().label().unwrap();
    assert!(chip.contains("can only be cleared"), "{chip}");
    let (null, text) = (is_on(&h, "age is explicitly null"), is_on(&h, "name is explicitly null"));
    assert!(null && !text, "the text null is a String");
    // Nothing to fill.
    run(h.state_mut(), "uml.object.set", json!({ "object": made["tess"].to_string(), "classifiers": [] })).unwrap();
    select(h.state_mut(), &made["tess"].to_string());
    h.run();
    assert!(painted(&h).iter().any(|t| t == "No classifier gives the object an attribute yet."), "{:?}", painted(&h));
}

/// Each form of value is given by its own control and read back by its type: a String and an Integer
/// typed, a Boolean and an enumeration's literal picked, an inherited one as any other. Emptying the
/// field, or picking `not shown`, clears the slot. Each is one undo step, and what is there already
/// is none.
#[test]
fn each_form_of_value_is_given_changed_and_cleared_in_one_step_each() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    for (feature, text, again) in [("name", "Rex, the \"dog", "Rex"), ("age", "7", "8")] {
        let field = at(&made, feature, "value.0");
        let as_shown = text.replace('"', "\\\"");
        one_step(&mut h, rex, feature, json!([as_shown]), |h| enter(h, &field, text));
        // Left as it is, by Enter and by a click elsewhere: no step.
        let was = revision(h.state());
        enter(&mut h, &field, text);
        enter(&mut h, &field, &as_shown);
        press(&mut h, &field);
        click(&mut h, egui::pos2(20.0, 20.0));
        assert_eq!((revision(h.state()), uml(h.state()).slots.len()), (was, 0), "{feature}: no step for what is there");
        // Leaving the field writes it too.
        one_step(&mut h, rex, feature, json!([again]), |h| {
            retype(h, &field, again);
            click(h, egui::pos2(20.0, 20.0));
        });
        one_step(&mut h, rex, feature, Json::Null, |h| enter(h, &field, ""));
    }
    for (feature, rows) in [("alive", ["true", "false"]), ("status", ["Active", "Retired"])] {
        let select = at(&made, feature, "value.0");
        for (i, value) in rows.into_iter().enumerate() {
            one_step(&mut h, rex, feature, json!([value]), |h| {
                press(h, &select);
                press(h, &format!("{select}.{}", i + 1));
            });
            assert!(h.query_by_label(&format!("{feature}: {value}")).is_some(), "{feature}: {value}");
        }
        let was = revision(h.state());
        press(&mut h, &select);
        press(&mut h, &format!("{select}.2"));
        assert_eq!(revision(h.state()), was, "{feature}: the value it has is no step");
        one_step(&mut h, rex, feature, Json::Null, |h| {
            press(h, &select);
            press(h, &format!("{select}.0"));
        });
        press(&mut h, &select);
        press(&mut h, &format!("{select}.0"));
        assert_eq!(h.state().panels.notice, None, "{feature}: nothing to clear is nothing refused");
    }
}

/// Null has a control of its own for every attribute that may be set, on while the value is null: on,
/// it sets null in one step; off again, it clears the slot; and a value typed in its field takes its
/// place.
#[test]
fn null_is_turned_on_and_off_and_gives_way_to_a_value() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    for feature in ["name", "status", "tags", "alive"] {
        let (null, label) = (at(&made, feature, "null"), format!("{feature} is explicitly null"));
        assert!(!is_on(&h, &label), "{feature}");
        one_step(&mut h, rex, feature, json!([null]), |h| press(h, &null));
        assert!(is_on(&h, &label), "{feature}: on");
        assert!(h.query_by_label(&format!("{feature}: explicitly null")).is_some(), "{feature}: its control says so");
        one_step(&mut h, rex, feature, Json::Null, |h| press(h, &null));
        assert!(!is_on(&h, &label), "{feature}: off");
    }
    press(&mut h, &at(&made, "age", "null"));
    let field = at(&made, "age", "value.0");
    retype(&mut h, &field, "3");
    assert!(!is_on(&h, "age is explicitly null"), "off as soon as a value is typed");
    one_step(&mut h, rex, "age", json!(["3"]), |h| key(h, egui::Key::Enter, egui::Modifiers::NONE));
    // The text null in a String's field is that text.
    enter(&mut h, &at(&made, "name", "value.0"), "null");
    assert_eq!(values(&mut h, rex, "name"), json!(["null"]));
    assert!(!is_on(&h, "name is explicitly null"));
}

/// Clear stands on a line with a slot alone, and takes the slot away in one step, whatever it holds.
#[test]
fn clear_is_there_for_a_slot_alone_and_takes_it_away() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "tags", "values": ["good", "loud"] })).unwrap();
    let mut h = panel(tc);
    let cleared = |h: &Panel| -> Vec<&str> {
        let drawn = ids(h);
        let all = ["name", "age", "status", "tags", "risk", "mood", "alive", "chip"];
        all.into_iter().filter(|f| drawn.contains(&at(&made, f, "clear"))).collect()
    };
    assert_eq!(cleared(&h), ["tags", "risk", "mood", "chip"]);
    one_step(&mut h, rex, "tags", Json::Null, |h| press(h, &at(&made, "tags", "clear")));
    assert_eq!(cleared(&h), ["risk", "mood", "chip"]);
}

/// Several values have a field each, so one may hold a comma; one is changed, removed and emptied
/// without touching the others, and added while the multiplicity allows more. One left empty in its
/// new field adds nothing.
#[test]
fn several_values_have_a_field_each_and_one_may_hold_a_comma() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let (field, add) = (|i: usize| at(&made, "tags", &format!("value.{i}")), at(&made, "tags", "add"));
    assert!(!ids(&h).contains(&add), "its first value has the line's own field");
    one_step(&mut h, rex, "tags", json!(["big, brown"]), |h| enter(h, &field(0), "big, brown"));
    press(&mut h, &add);
    assert!(focused(&h, &field(1)), "the new field has the keyboard");
    assert_eq!(values(&mut h, rex, "tags"), json!(["big, brown"]), "nothing is written yet");
    one_step(&mut h, rex, "tags", json!(["big, brown", "loud"]), |h| {
        h.event(egui::Event::Text("loud".into()));
        h.run();
        key(h, egui::Key::Enter, egui::Modifiers::NONE);
    });
    let was = revision(h.state());
    press(&mut h, &add);
    click(&mut h, egui::pos2(20.0, 20.0));
    assert!(!ids(&h).contains(&field(2)) && revision(h.state()) == was, "left empty, it is gone");
    press(&mut h, &add);
    one_step(&mut h, rex, "tags", json!(["big, brown", "loud", "old"]), |h| enter(h, &field(2), "old"));
    one_step(&mut h, rex, "tags", json!(["big, brown", "quiet", "old"]), |h| enter(h, &field(1), "quiet"));
    assert!(h.query_by_label("tags, value 2: \"quiet\"").is_some(), "each field says which value it is");
    one_step(&mut h, rex, "tags", json!(["quiet", "old"]), |h| press(h, &format!("{}.remove", field(0))));
    one_step(&mut h, rex, "tags", json!(["old"]), |h| enter(h, &field(0), ""));
    one_step(&mut h, rex, "tags", Json::Null, |h| press(h, &format!("{}.remove", field(0))));
    // No more than the multiplicity takes.
    run(h.state_mut(), "uml.attribute.set", json!({ "attribute": made["tags"].to_string(), "multiplicity": "0..2" })).unwrap();
    run(h.state_mut(), "uml.slot.set", json!({ "object": rex.to_string(), "feature": "tags", "values": ["a", "b"] })).unwrap();
    h.run();
    assert!(!ids(&h).contains(&add), "two of two");
    press(&mut h, &format!("{}.remove", field(1)));
    assert!(ids(&h).contains(&add), "one of two");
}

/// A value emptied among several goes as its field is left, and the click that left it is done on the
/// value it was made on, though that value has moved up: its remove takes it away and no other, the
/// emptied one's own remove takes nothing more, and a field clicked keeps the keyboard.
#[test]
fn a_click_that_leaves_an_emptied_value_is_done_on_the_value_clicked() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    let set = json!({ "object": rex.to_string(), "feature": "tags", "values": ["a", "b", "c"] });
    run(&mut tc, "uml.slot.set", set.clone()).unwrap();
    let mut h = panel(tc);
    for held in [0, 2] {
        for (clicked, left) in
            [(format!("{}.remove", field(0)), vec!["b", "c"]), (format!("{}.remove", field(1)), vec!["c"]), (field(1), vec!["b", "c"])]
        {
            run(h.state_mut(), "uml.slot.set", set.clone()).unwrap();
            h.run();
            retype(&mut h, &field(0), "");
            let on = rect_of(&h, &clicked).center();
            h.event(egui::Event::PointerMoved(on));
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: on, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.run_steps(held);
            }
            h.run();
            assert_eq!(values(&mut h, rex, "tags"), json!(left), "{clicked}, held {held} frames");
            assert_eq!(focused(&h, &field(0)), clicked == field(1), "{clicked}, held {held} frames: the field clicked, first now");
            assert!(!focused(&h, &field(1)), "{clicked}, held {held} frames");
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        }
    }
}

/// A refused value stays in its field, ringed, with the reason under it and the model untouched, while
/// another attribute is given a value, and until it reads, is given up by Escape, or the line is
/// given another value whole.
#[test]
fn a_refused_value_stays_in_its_field_with_the_reason() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let (field, refusal) = (at(&made, "age", "value.0"), at(&made, "age", "value.0.refusal"));
    let why = "old is no value of age. A whole number, such as 42 or -7.";
    let was = revision(h.state());
    let refuse = |h: &mut Panel| {
        enter(h, &field, "old");
        assert!(ids(h).contains(&refusal) && painted(h).iter().any(|t| t == why), "{:?}", painted(h));
        assert!(painted(h).iter().any(|t| t == "old"), "the text stays");
    };
    refuse(&mut h);
    assert_eq!((values(&mut h, rex, "age"), revision(h.state())), (Json::Null, was));
    assert_eq!(h.state().panels.notice, None, "said at its field alone");
    enter(&mut h, &at(&made, "name", "value.0"), "Rex");
    assert_eq!(values(&mut h, rex, "name"), json!(["Rex"]));
    assert!(ids(&h).contains(&refusal) && painted(&h).iter().any(|t| t == "old"), "it stays while another is given a value");
    retype(&mut h, &field, "4");
    assert!(!ids(&h).contains(&refusal), "gone as it changes");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "age"), json!(["4"]));
    refuse(&mut h);
    press(&mut h, &field);
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!ids(&h).contains(&refusal), "given up");
    assert_eq!(values(&mut h, rex, "age"), json!(["4"]));
    refuse(&mut h);
    one_step(&mut h, rex, "age", json!([null]), |h| press(h, &at(&made, "age", "null")));
    assert!(!ids(&h).contains(&refusal), "the whole attribute is null");
}

/// A read-only value shows its kind and its text and no field, and survives an edit of another
/// attribute; `Replace…` opens the attribute's own control, which changes nothing until a value is
/// committed, a field left empty or given up and a select shut without a pick among it.
#[test]
fn a_read_only_value_is_replaced_only_by_a_value_committed() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let (risk, mood) = (json!([{ "kind": "Expression", "text": "sum" }]), json!([{ "kind": "OpaqueExpression", "text": "{OCL} calm" }]));
    let (field, select) = (at(&made, "risk", "value.0"), at(&made, "mood", "value.0"));
    for text in ["Expression · sum", "OpaqueExpression · {OCL} calm"] {
        assert!(painted(&h).iter().any(|t| t == text), "{text}");
    }
    assert!(!ids(&h).contains(&field) && !ids(&h).contains(&select), "no field");
    enter(&mut h, &at(&made, "age", "value.0"), "7");
    assert_eq!((values(&mut h, rex, "risk"), values(&mut h, rex, "mood")), (risk.clone(), mood.clone()), "kept by another's edit");
    let was = revision(h.state());
    press(&mut h, &at(&made, "risk", "replace"));
    assert!(focused(&h, &field), "its field opens with the keyboard");
    click(&mut h, egui::pos2(20.0, 20.0));
    assert!(!ids(&h).contains(&field), "left empty, it is shut");
    press(&mut h, &at(&made, "risk", "replace"));
    h.event(egui::Event::Text("5".into()));
    h.run();
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!ids(&h).contains(&field), "given up");
    press(&mut h, &at(&made, "mood", "replace"));
    assert!(ids(&h).contains(&select) && ids(&h).contains(&format!("{select}.1")), "its select opens");
    assert!(!ids(&h).contains(&format!("{select}.2")), "with its literals alone, as nothing is cleared here");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    h.run();
    assert!(!ids(&h).contains(&select), "shut without a pick");
    assert_eq!((values(&mut h, rex, "risk"), values(&mut h, rex, "mood"), revision(h.state())), (risk, mood, was), "nothing changed");
    one_step(&mut h, rex, "risk", json!(["5"]), |h| {
        press(h, &at(&made, "risk", "replace"));
        h.event(egui::Event::Text("5".into()));
        h.run();
        key(h, egui::Key::Enter, egui::Modifiers::NONE);
    });
    one_step(&mut h, rex, "mood", json!(["Retired"]), |h| {
        press(h, &at(&made, "mood", "replace"));
        press(h, &format!("{select}.1"));
    });
}

/// Where one of several values is read only, what replaces them says that all of them go; and the select
/// that replaces one opens for the next object too, whose own value is another.
#[test]
fn what_replaces_read_only_values_says_so_and_opens_for_each_object() {
    let (mut tc, made) = zoo();
    filed(&mut tc, 0xb0, |st| {
        let (tess, tags, mood) = (st.by_uuid(made["tess"]).unwrap(), st.by_uuid(made["tags"]).unwrap(), st.by_uuid(made["mood"]).unwrap());
        let body = |st: &mut Store, text: &str| {
            let v = told(st, archforge_uml::OPAQUE_EXPRESSION, archforge_uml::opaque_expression::BODY, text);
            st.push(v, archforge_uml::opaque_expression::LANGUAGE, Value::str("OCL")).unwrap();
            v
        };
        let (ocl, wild) = (body(st, "a"), body(st, "wild"));
        slot(st, tess, tags, ocl);
        slot(st, tess, mood, wild);
        let held = archforge_uml::objects::slots(st, tess)[0];
        let plain = make(st, &Given::String("b".into()), None).unwrap();
        st.push(held, archforge_uml::slot::VALUE, Value::Ref(plain)).unwrap();
    });
    let mut h = panel(tc);
    for who in ["rex", "tess"] {
        select(h.state_mut(), &made[who].to_string());
        h.run();
        press(&mut h, &at(&made, "mood", "replace"));
        assert!(ids(&h).contains(&at(&made, "mood", "value.0.1")), "{who}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.run();
    }
    assert!(painted(&h).iter().any(|t| t == "Replace all values…"), "{:?}", painted(&h));
    assert!(h.query_by_label("Replace all values of tags").is_some() && h.query_by_label("Replace the value of mood").is_some());
}

/// A slot left over for an attribute its classifiers no longer have comes last, says so, and offers
/// nothing but Clear; so does an attribute a merge gave two slots, which is then set as any other.
#[test]
fn a_slot_left_over_and_one_of_two_can_only_be_cleared() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    filed(&mut tc, 0xb0, |st| {
        let (o, age) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["age"]).unwrap());
        for n in [3, 4] {
            let v = make(st, &Given::Integer(n), None).unwrap();
            slot(st, o, age, v);
        }
    });
    open(&mut tc, made["Pets"]);
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    for (feature, why) in [
        ("chip", "No classifier gives the object this attribute any more. Its slot can only be cleared."),
        ("age", "The object has 2 slots for this attribute, not one. Clear them to give it a value."),
    ] {
        let parts: Vec<String> = ids(&h).into_iter().filter(|id| id.starts_with(&format!("{SLOT_ID}.{}.", made[feature]))).collect();
        assert_eq!(parts, [at(&made, feature, "clear"), at(&made, feature, "kept")], "{feature}");
        assert!(painted(&h).iter().any(|t| t == why), "{feature}: {:?}", painted(&h));
    }
    assert!(painted(&h).iter().any(|t| t == "3\n4"), "both of its values");
    press(&mut h, &at(&made, "chip", "clear"));
    assert!(!ids(&h).contains(&format!("{SLOT_ID}.{}", made["chip"])), "the line goes with it");
    one_step(&mut h, rex, "age", Json::Null, |h| press(h, &at(&made, "age", "clear")));
    one_step(&mut h, rex, "age", json!(["5"]), |h| enter(h, &at(&made, "age", "value.0"), "5"));
}

/// What was typed for an object is written on it, in one step, as the selection moves on, and never on
/// the object shown next, which has the same attribute; a value refused then is said in the panel's
/// notice with the object's name; and Escape writes nothing.
#[test]
fn an_edit_left_open_as_the_selection_changes_stays_with_its_object() {
    let (tc, made) = zoo();
    let (rex, tess) = (made["rex"], made["tess"]);
    let mut h = panel(tc);
    let field = at(&made, "age", "value.0");
    for (next, text) in [(tess, "7"), (made["Zoo"], "8")] {
        select(h.state_mut(), &rex.to_string());
        h.run();
        one_step(&mut h, rex, "age", json!([text]), |h| {
            retype(h, &field, text);
            select(h.state_mut(), &next.to_string());
            h.run();
        });
    }
    assert_eq!(values(&mut h, tess, "age"), Json::Null, "never the object shown next");
    select(h.state_mut(), &rex.to_string());
    h.run();
    let was = revision(h.state());
    retype(&mut h, &field, "old");
    select(h.state_mut(), &tess.to_string());
    h.run();
    let notice = h.state().panels.notice.clone().unwrap_or_default();
    assert!(notice.contains("rex") && notice.contains("old is no value of age"), "{notice}");
    assert!(!painted(&h).iter().any(|t| t == "old"), "tess's field is its own");
    assert_eq!((values(&mut h, rex, "age"), values(&mut h, tess, "age")), (json!(["8"]), Json::Null));
    retype(&mut h, &field, "9");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    select(h.state_mut(), &rex.to_string());
    h.run();
    assert_eq!((values(&mut h, tess, "age"), revision(h.state())), (Json::Null, was), "given up");
    assert!(uml(h.state()).slots.is_empty());
}

/// Show type is a check on each line with a slot that may be set, while a diagram that shows the
/// object is open: on and off, the diagram's choice in one step each, the object's card there writing
/// the type or not. No diagram open, or one that does not show the object, offers none.
#[test]
fn show_type_is_the_open_diagrams_choice_for_each_slot() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "age", "values": ["7"] })).unwrap();
    run(&mut tc, "uml.slot.set", json!({ "object": made["tess"].to_string(), "feature": "age", "values": ["2"] })).unwrap();
    let mut h = panel(tc);
    let checks = |h: &Panel| ids(h).into_iter().filter(|id| id.starts_with(SLOT_ID) && id.ends_with(".type")).collect::<Vec<_>>();
    assert!(checks(&h).is_empty(), "no diagram is open");
    open(h.state_mut(), made["Pets"]);
    select(h.state_mut(), &rex.to_string());
    h.run();
    assert_eq!(checks(&h), ["age", "risk", "mood"].map(|f| at(&made, f, "type")), "each slot that may be set");
    let shown = |h: &mut Panel| {
        let list = json!({ "object": rex.to_string(), "diagram": made["Pets"].to_string() });
        let listed = run(h.state_mut(), "uml.slot.list", list).unwrap();
        let rows = listed["features"].as_array().unwrap().clone();
        rows.iter().filter(|f| f["type_shown"] == true).map(|f| f["name"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let label = "Show the type of age on this diagram";
    for (on, after) in [(true, vec!["age".to_string()]), (false, Vec::new())] {
        let was = revision(h.state());
        press(&mut h, &at(&made, "age", "type"));
        assert_eq!((is_on(&h, label), shown(&mut h), revision(h.state())), (on, after.clone(), was + 1));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(is_on(&h, label), !on, "one step");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
    }
    select(h.state_mut(), &made["tess"].to_string());
    h.run();
    assert!(checks(&h).is_empty(), "Pets does not show tess");
}

/// A slot's row in Models opens its object's panel with its attribute's line marked and no other;
/// cleared there, it leaves the object selected.
#[test]
fn a_selected_slot_marks_its_attributes_line() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let set = run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "age", "values": ["7"] })).unwrap();
    let mut h = panel(tc);
    let marked = |h: &Panel| -> Vec<&str> {
        let lines = [("age", "age : Integer: 7"), ("risk", "risk : Integer: read only, Expression · sum")];
        let selected = |said: &str| h.query_by_label(said).is_some_and(|n| n.accesskit_node().data().is_selected() == Some(true));
        lines.into_iter().filter(|(_, said)| selected(said)).map(|(f, _)| f).collect()
    };
    assert!(marked(&h).is_empty(), "the object itself is selected");
    select(h.state_mut(), set["slot"].as_str().unwrap());
    h.run();
    assert_eq!(marked(&h), ["age"]);
    press(&mut h, &at(&made, "age", "clear"));
    let selected = archforge_shell_api::panels::selected_id_cx;
    assert_eq!(h.state_mut().cx(|cx| selected(&cx.cx_ref())), Some(rex), "the panel stays its object's");
    assert_eq!(values(&mut h, rex, "age"), Json::Null);
}

/// A value emptied as another object's slot for the same attribute is selected clears its own object's
/// slot and leaves the selection where it went.
#[test]
fn a_value_emptied_as_another_objects_slot_is_selected_keeps_that_selection() {
    let (mut tc, made) = zoo();
    let (rex, tess) = (made["rex"], made["tess"]);
    let mut set = |object: Uuid| {
        run(&mut tc, "uml.slot.set", json!({ "object": object.to_string(), "feature": made["age"].to_string(), "values": ["7"] })).unwrap()
    };
    set(rex);
    let other = set(tess)["slot"].as_str().unwrap().to_string();
    let mut h = panel(tc);
    retype(&mut h, &at(&made, "age", "value.0"), "");
    select(h.state_mut(), &other);
    h.run();
    let selected = archforge_shell_api::panels::selected_id_cx;
    assert_eq!(h.state_mut().cx(|cx| selected(&cx.cx_ref())), Uuid::parse(&other));
    assert_eq!((values(&mut h, rex, "age"), values(&mut h, tess, "age")), (Json::Null, json!(["7"])));
}

/// A remove that is refused, as a file left the other value one its type does not take, moves nothing:
/// what was typed for the other stays in its own field, and the notice says why.
#[test]
fn a_refused_remove_leaves_what_is_typed_in_its_field() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "tags", "values": ["a", "b"] })).unwrap();
    filed(&mut tc, 0xb0, |st| {
        let integer = st.get(st.by_uuid(made["age"]).unwrap(), archforge_uml::typed_element::TYPE).unwrap();
        st.set(st.by_uuid(made["tags"]).unwrap(), archforge_uml::typed_element::TYPE, integer).unwrap();
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    enter(&mut h, &field(1), "typed");
    let drafts = |h: &Panel| {
        let slots = &uml(h.state()).slots;
        slots.iter().map(|e| (e.place, e.text.clone())).collect::<Vec<_>>()
    };
    assert_eq!(drafts(&h), [(1, "typed".to_string())], "refused, it stays");
    press(&mut h, &format!("{}.remove", field(0)));
    assert_eq!(values(&mut h, rex, "tags"), json!(["a", "b"]));
    assert!(h.state().panels.notice.is_some(), "the remove is refused");
    assert_eq!(drafts(&h), [(1, "typed".to_string())]);
}

/// What is typed for a value is never written over another: where an agent took a value away, changed it or
/// gave the first one meanwhile, the model stays as the agent left it and the reason stands at the field.
/// Entered again, it replaces the value there now. One more value goes after those added meanwhile.
#[test]
fn a_value_an_agent_changed_while_it_was_typed_over_is_kept() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.attribute.set", json!({ "attribute": made["tags"].to_string(), "unique": false })).unwrap();
    let mut h = panel(tc);
    let field = |f: &str, i: usize| at(&made, f, &format!("value.{i}"));
    let set = |h: &mut Panel, f: &str, to: Json| {
        run(h.state_mut(), "uml.slot.set", json!({ "object": rex.to_string(), "feature": f, "values": to })).unwrap();
        h.run();
    };
    let enter_key = |h: &mut Panel| key(h, egui::Key::Enter, egui::Modifiers::NONE);
    let said = |h: &Panel| painted(h).iter().any(|t| t.contains("The value changed while you typed"));
    let tags = ("tags", json!(["a", "b", "c"]), 1, json!(["a", "c"]), json!(["a", "typed"]));
    let twice = ("tags", json!(["a", "b", "b", "c"]), 1, json!(["b", "b", "c"]), json!(["b", "typed", "c"]));
    let name = ("name", json!(["Rex"]), 0, json!(["Max"]), json!(["typed"]));
    for (f, before, place, agents, after) in [tags, twice, name] {
        set(&mut h, f, before);
        retype(&mut h, &field(f, place), "typed");
        set(&mut h, f, agents.clone());
        enter_key(&mut h);
        assert!(said(&h), "{f}: {:?}", painted(&h));
        assert_eq!(values(&mut h, rex, f), agents, "{f}: nothing is written over another value");
        retype(&mut h, &field(f, place), "typed");
        enter_key(&mut h);
        assert_eq!(values(&mut h, rex, f), after, "{f}: entered again");
        assert!(!said(&h), "{f}");
    }
    retype(&mut h, &field("age", 0), "7");
    set(&mut h, "age", json!(["5"]));
    enter_key(&mut h);
    assert!(said(&h) && values(&mut h, rex, "age") == json!(["5"]), "the first value, given meanwhile");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    run(h.state_mut(), "uml.slot.clear", json!({ "object": rex.to_string(), "feature": "tags" })).unwrap();
    h.run();
    retype(&mut h, &field("tags", 0), "first");
    set(&mut h, "tags", json!(["a"]));
    enter_key(&mut h);
    assert!(said(&h) && values(&mut h, rex, "tags") == json!(["a"]), "the first of several, given meanwhile");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    set(&mut h, "tags", json!(["a", "b", "c"]));
    press(&mut h, &at(&made, "tags", "add"));
    h.event(egui::Event::Text("mine".into()));
    h.run();
    for agents in [json!(["a"]), json!(["a", "b", "c", "d"]), json!(["a", "b"])] {
        set(&mut h, "tags", agents);
    }
    let typed: Vec<_> = uml(h.state()).slots.iter().filter(|e| e.text == "mine").map(|e| e.place).collect();
    assert_eq!(typed, [2], "its field stays the last, beside no other's remove");
    assert!(focused(&h, &field("tags", 2)), "and keeps the keyboard");
    select(h.state_mut(), &made["Zoo"].to_string());
    h.run();
    assert_eq!(values(&mut h, rex, "tags"), json!(["a", "b", "mine"]), "one more goes after them");
    // But not where the attribute is of another type now, which reads it as another value.
    select(h.state_mut(), &rex.to_string());
    h.run();
    set(&mut h, "tags", json!(["1"]));
    press(&mut h, &at(&made, "tags", "add"));
    h.event(egui::Event::Text("007".into()));
    h.run();
    run(h.state_mut(), "uml.slot.clear", json!({ "object": rex.to_string(), "feature": "tags" })).unwrap();
    run(h.state_mut(), "uml.attribute.set", json!({ "attribute": made["tags"].to_string(), "type": "Integer" })).unwrap();
    set(&mut h, "tags", json!(["1"]));
    enter_key(&mut h);
    assert!(painted(&h).iter().any(|t| t.contains("type changed while you typed")), "{:?}", painted(&h));
    assert_eq!(values(&mut h, rex, "tags"), json!(["1"]));
}

/// A first value typed while an agent gave the attribute null is not written over the null; and what is
/// typed for a value that went with its field is said in the panel's notice, the model untouched.
#[test]
fn a_null_given_meanwhile_is_kept_and_a_field_that_goes_is_said() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let field = |f: &str, i: usize| at(&made, f, &format!("value.{i}"));
    let slot = |h: &mut Panel, command: &str, mut params: Json, f: &str| {
        params["object"] = json!(rex.to_string());
        params["feature"] = json!(f);
        run(h.state_mut(), command, params).unwrap();
        h.run();
    };
    for f in ["age", "tags"] {
        retype(&mut h, &field(f, 0), "7");
        slot(&mut h, "uml.slot.set", json!({ "values": [null] }), f);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(values(&mut h, rex, f), json!([null]), "{f}: the null stays");
        assert!(painted(&h).iter().any(|t| t.contains("The value changed while you typed")), "{f}");
        enter(&mut h, &field(f, 0), "7");
        assert_eq!(values(&mut h, rex, f), json!(["7"]), "{f}: entered again");
    }
    slot(&mut h, "uml.slot.set", json!({ "values": ["a", "b"] }), "tags");
    retype(&mut h, &field("tags", 1), "typed");
    slot(&mut h, "uml.slot.clear", json!({}), "tags");
    assert!(focused(&h, &field("tags", 0)), "what is typed is in the one field left, with the keyboard");
    let gone = |h: &Panel| painted(h).iter().any(|t| t.contains("The value you typed over is gone"));
    for after in [Json::Null, json!(["typed"])] {
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(values(&mut h, rex, "tags"), after, "kept as the agent left it, then entered again");
        assert_eq!(gone(&h), after.is_null());
        press(&mut h, &field("tags", 0));
    }
    // Typed over a value that went from the end, it says so and is one more when entered again.
    slot(&mut h, "uml.slot.set", json!({ "values": ["a", "b", "c"] }), "tags");
    retype(&mut h, &field("tags", 2), "typed");
    slot(&mut h, "uml.slot.set", json!({ "values": ["a"] }), "tags");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(gone(&h) && values(&mut h, rex, "tags") == json!(["a"]), "{:?}", painted(&h));
    slot(&mut h, "uml.slot.set", json!({ "values": ["a", "b"] }), "tags");
    press(&mut h, &field("tags", 2));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["a", "b", "typed"]));
    // One more value goes on as the only one.
    press(&mut h, &at(&made, "tags", "add"));
    h.event(egui::Event::Text("more".into()));
    h.run();
    slot(&mut h, "uml.slot.clear", json!({}), "tags");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["more"]));
    // The whole line goes.
    let old = made["tess"];
    select(h.state_mut(), &old.to_string());
    h.run();
    retype(&mut h, &field("age", 0), "7");
    run(h.state_mut(), "uml.object.set", json!({ "object": old.to_string(), "classifiers": [made["Being"].to_string()] })).unwrap();
    h.run();
    let notice = h.state().panels.notice.clone();
    assert!(notice.as_deref().is_some_and(|n| n.contains("“7” was not written")), "{notice:?}");
    // So does an attribute that is taken out of the model.
    select(h.state_mut(), &rex.to_string());
    h.run();
    retype(&mut h, &field("name", 0), "typed");
    run(h.state_mut(), "element.remove", json!({ "ids": [made["name"].to_string()] })).unwrap();
    h.run();
    let notice = h.state().panels.notice.clone();
    assert!(notice.as_deref().is_some_and(|n| n.contains("“typed” was not written")), "{notice:?}");
}

/// An attribute that asks for two values takes the first alone and then the second, as an object may be
/// told in part.
#[test]
fn an_attribute_of_two_values_or_more_is_filled_one_by_one() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.attribute.set", json!({ "attribute": made["tags"].to_string(), "multiplicity": "2..*" })).unwrap();
    let mut h = panel(tc);
    one_step(&mut h, rex, "tags", json!(["a"]), |h| enter(h, &at(&made, "tags", "value.0"), "a"));
    press(&mut h, &at(&made, "tags", "add"));
    one_step(&mut h, rex, "tags", json!(["a", "b"]), |h| enter(h, &at(&made, "tags", "value.1"), "b"));
}

/// An open menu stays its attribute's where the lines change their order under it: what is picked goes to
/// the attribute it was opened for.
#[test]
fn an_open_menu_stays_its_attributes_as_the_lines_move() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let cat = run(&mut tc, "uml.class.add", json!({ "package": made["Zoo"].to_string(), "name": "Cat" })).unwrap()["id"].clone();
    let tame = run(&mut tc, "uml.attribute.add", json!({ "class": cat, "name": "tame", "type": "Boolean" })).unwrap()["id"].clone();
    select(&mut tc, &rex.to_string());
    let classed = |h: &mut Panel, classifiers: Json| {
        run(h.state_mut(), "uml.object.set", json!({ "object": rex.to_string(), "classifiers": classifiers })).unwrap();
        h.run();
    };
    let mut h = panel(tc);
    let dog = made["Dog"].to_string();
    classed(&mut h, json!([cat, dog]));
    press(&mut h, &format!("{SLOT_ID}.{}.value.0", tame.as_str().unwrap()));
    classed(&mut h, json!([dog, cat]));
    let rows: Vec<String> = ids(&h).into_iter().filter(|id| id.contains(".value.0.")).collect();
    assert!(!rows.is_empty() && rows.iter().all(|id| id.contains(tame.as_str().unwrap())), "{rows:?}");
}

/// A press on a value's remove takes away that value or none: where an agent changes the values before the
/// pointer is up, the one that moved under it stays. What the press itself had written is no such change.
#[test]
fn a_remove_whose_values_change_under_the_press_takes_none_away() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    let set = |h: &mut Panel, to: Json| {
        run(h.state_mut(), "uml.slot.set", json!({ "object": rex.to_string(), "feature": "tags", "values": to })).unwrap();
        h.run();
    };
    let button = |h: &mut Panel, pos: egui::Pos2, pressed: bool| {
        h.event(egui::Event::PointerMoved(pos));
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        // One frame, a quarter of a second here: a press held longer is no click.
        h.run_steps(1);
    };
    set(&mut h, json!(["a", "b", "c"]));
    let on = rect_of(&h, &format!("{}.remove", field(1))).center();
    button(&mut h, on, true);
    let agents = json!({ "object": rex.to_string(), "feature": "tags", "values": ["b", "c"] });
    run(h.state_mut(), "uml.slot.set", agents).unwrap();
    button(&mut h, on, false);
    assert_eq!(values(&mut h, rex, "tags"), json!(["b", "c"]));
    // So when they change before the press is seen, down and up in one frame.
    set(&mut h, json!(["a", "b", "c"]));
    let agents = json!({ "object": rex.to_string(), "feature": "tags", "values": ["b", "c"] });
    run(h.state_mut(), "uml.slot.set", agents).unwrap();
    let once = |pressed| egui::Event::PointerButton { pos: on, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    h.input_mut().events.extend([egui::Event::PointerMoved(on), once(true), once(false)]);
    h.run_steps(1);
    assert_eq!(values(&mut h, rex, "tags"), json!(["b", "c"]));
    set(&mut h, json!(["a", "b", "c"]));
    retype(&mut h, &field(0), "typed");
    let on = rect_of(&h, &format!("{}.remove", field(1))).center();
    button(&mut h, on, true);
    button(&mut h, on, false);
    assert_eq!(values(&mut h, rex, "tags"), json!(["typed", "c"]), "what was typed is written, then the value goes");
    // So with the whole slot; and a press on one object's line does nothing to the next object's.
    let clear = at(&made, "tags", "clear");
    set(&mut h, json!(["a"]));
    retype(&mut h, &field(0), "typed");
    let on = rect_of(&h, &clear).center();
    button(&mut h, on, true);
    button(&mut h, on, false);
    assert_eq!(values(&mut h, rex, "tags"), Json::Null);
    // Emptied, the click that leaves the field clears nothing more, and there is nothing to refuse.
    open(h.state_mut(), made["Pets"]);
    select(h.state_mut(), &rex.to_string());
    for control in [clear, at(&made, "tags", "type")] {
        set(&mut h, json!(["a"]));
        retype(&mut h, &field(0), "");
        press(&mut h, &control);
        assert_eq!((values(&mut h, rex, "tags"), h.state().panels.notice.clone()), (Json::Null, None), "{control}");
    }
    let tess = made["tess"];
    for object in [rex, tess] {
        let same = json!({ "object": object.to_string(), "feature": "name", "values": ["same"] });
        run(h.state_mut(), "uml.slot.set", same).unwrap();
    }
    h.run();
    let on = rect_of(&h, &at(&made, "name", "clear")).center();
    button(&mut h, on, true);
    select(h.state_mut(), &tess.to_string());
    button(&mut h, on, false);
    assert_eq!([rex, tess].map(|o| values(&mut h, o, "name")), [json!(["same"]), json!(["same"])]);
}

/// A press on the null control does what it said when the pointer went down, or nothing: where an agent
/// gives a value before the pointer is up, the value stays.
#[test]
fn a_null_turned_off_as_a_value_is_given_leaves_the_value() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let set = |value: Json| json!({ "object": rex.to_string(), "feature": "age", "values": [value] });
    run(&mut tc, "uml.slot.set", set(Json::Null)).unwrap();
    let mut h = panel(tc);
    let other = json!({ "object": rex.to_string(), "feature": "name", "values": ["Max"] });
    for (agents, after) in [(Some(set(json!("5"))), json!(["5"])), (None, json!([null])), (Some(other), Json::Null)] {
        let pos = rect_of(&h, &at(&made, "age", "null")).center();
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(pos));
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(1);
            if let Some(params) = agents.as_ref().filter(|_| pressed) {
                h.state_mut().session.as_mut().unwrap().execute("uml.slot.set", params).unwrap();
            }
        }
        assert_eq!(values(&mut h, rex, "age"), after);
    }
}

/// Each of several values of an enumeration is picked from its literals, as one is, and so is one more;
/// a refused one says why. A menu whose place may be another value's, as an agent changes them, closes.
#[test]
fn several_values_of_an_enumeration_are_picked_one_by_one() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.attribute.set", json!({ "attribute": made["status"].to_string(), "multiplicity": "0..*" })).unwrap();
    let mut h = panel(tc);
    let part = |part: &str| at(&made, "status", part);
    let status = |h: &mut Panel| values(h, rex, "status");
    for (menu, row, after) in [
        ("value.0", "value.0.1", json!(["Active"])),
        ("add", "add.1", json!(["Active", "Retired"])),
        ("value.1.remove", "", json!(["Active"])),
        ("value.0", "value.0.2", json!(["Retired"])),
        ("add", "add.0", json!(["Retired", "Active"])),
    ] {
        one_step(&mut h, rex, "status", after, |h| {
            press(h, &part(menu));
            if !row.is_empty() {
                press(h, &part(row));
            }
        });
    }
    assert!(h.query_by_label("status, value 2: Active").is_some());
    press(&mut h, &part("value.1"));
    press(&mut h, &part("value.1.1"));
    assert_eq!(status(&mut h), json!(["Retired", "Active"]), "each value once");
    assert!(h.state().panels.notice.is_some(), "and it says why");
    press(&mut h, &part("value.1"));
    let set = json!({ "object": rex.to_string(), "feature": "status", "values": ["Active", "Retired"] });
    h.state_mut().session.as_mut().unwrap().execute("uml.slot.set", &set).unwrap();
    h.run();
    assert_eq!(h.state().panels.menu, None);
}

/// What is typed for an attribute that an agent gives a type whose values are picked stays in its field,
/// with the keyboard, until it is entered or given up; then the select is there.
#[test]
fn what_is_typed_stays_as_its_attribute_becomes_a_picked_one() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let field = at(&made, "name", "value.0");
    let typed = |h: &Panel| uml(h.state()).slots.iter().map(|e| e.text.clone()).collect::<Vec<_>>();
    let retyped = |h: &mut Panel, to: &str| {
        let params = json!({ "attribute": made["name"].to_string(), "type": to });
        h.state_mut().session.as_mut().unwrap().execute("uml.attribute.set", &params).unwrap();
        h.run();
    };
    for given_up in [true, false] {
        retyped(&mut h, "String");
        retype(&mut h, &field, "true");
        retyped(&mut h, "Boolean");
        assert_eq!((typed(&h), focused(&h, &field)), (vec!["true".to_string()], true));
        if given_up {
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        } else {
            for after in [Json::Null, json!(["true"])] {
                press(&mut h, &field);
                key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
                assert_eq!(values(&mut h, rex, "name"), after, "refused for the change, then written");
            }
        }
        h.run();
        assert!(typed(&h).is_empty());
        press(&mut h, &field);
        assert!(ids(&h).contains(&format!("{field}.1")), "its select opens");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
}

/// An edit that would turn another value into one of the attribute's type, as a file may have one of
/// another, is refused and says so; that value is edited or removed as any other.
#[test]
fn an_edit_that_would_change_another_value_is_refused() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.attribute.set", json!({ "attribute": made["age"].to_string(), "multiplicity": "0..*" })).unwrap();
    filed(&mut tc, 0xb0, |st| {
        let (o, age) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["age"]).unwrap());
        let (text, one) = (make(st, &Given::String("007".into()), None).unwrap(), make(st, &Given::Integer(1), None).unwrap());
        slot(st, o, age, text);
        let held = *archforge_uml::objects::slots(st, o).last().unwrap();
        st.push(held, archforge_uml::slot::VALUE, Value::Ref(one)).unwrap();
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "age", &format!("value.{i}"));
    let before = json!(["007", "1"]);
    enter(&mut h, &field(1), "2");
    assert!(painted(&h).iter().any(|t| t.contains("this edit would change it")), "{:?}", painted(&h));
    assert_eq!(values(&mut h, rex, "age"), before);
    press(&mut h, &format!("{}.remove", field(1)));
    assert!(h.state().panels.notice.as_deref().is_some_and(|n| n.contains("this edit would change it")));
    assert_eq!(values(&mut h, rex, "age"), before);
    // Entered as it reads, it becomes one of the type.
    let was = revision(h.state());
    press(&mut h, &field(0));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((values(&mut h, rex, "age"), revision(h.state())), (json!(["7", "1"]), was + 1));
    press(&mut h, &field(0));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(revision(h.state()), was + 1, "one that is of it is no change");
    one_step(&mut h, rex, "age", json!(["8", "1"]), |h| enter(h, &field(0), "8"));
    // What was refused is still in its field, and is taken now.
    one_step(&mut h, rex, "age", json!(["8", "2"]), |h| {
        press(h, &field(1));
        key(h, egui::Key::Enter, egui::Modifiers::NONE);
    });
}

/// What is typed over a value that an agent makes one of the attribute's type meanwhile, though it reads
/// the same, is kept back as over any other change.
#[test]
fn a_value_made_one_of_the_type_meanwhile_is_kept() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    filed(&mut tc, 0xb0, |st| {
        let (o, age) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["age"]).unwrap());
        let text = make(st, &Given::String("7".into()), None).unwrap();
        slot(st, o, age, text);
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let field = at(&made, "age", "value.0");
    retype(&mut h, &field, "8");
    let params = json!({ "object": rex.to_string(), "feature": "age", "values": ["7"] });
    h.state_mut().session.as_mut().unwrap().execute("uml.slot.set", &params).unwrap();
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "age"), json!(["7"]));
    assert_eq!(uml(h.state()).slots.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["8"], "still there to enter");
}

/// Picking one value of several, refused or not, leaves what is typed for another in its field.
#[test]
fn a_pick_leaves_what_is_typed_for_another_value() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    let agent = |h: &mut Panel, cmd: &str, params: Json| {
        h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap();
        h.run();
    };
    retype(&mut h, &field(0), "tall");
    agent(&mut h, "uml.attribute.set", json!({ "attribute": made["tags"].to_string(), "type": made["Status"].to_string() }));
    agent(&mut h, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "tags", "values": ["Active", "Retired"] }));
    for (unique, after) in [(true, json!(["Active", "Retired"])), (false, json!(["Active", "Active"]))] {
        agent(&mut h, "uml.attribute.set", json!({ "attribute": made["tags"].to_string(), "unique": unique }));
        press(&mut h, &field(1));
        press(&mut h, &format!("{}.0", field(1)));
        assert_eq!((values(&mut h, rex, "tags"), h.state().panels.notice.is_some()), (after, unique));
        assert_eq!(uml(h.state()).slots.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), ["tall"], "unique: {unique}");
    }
}

/// What is typed over a value that goes and comes back is for that value again, with the keyboard, and is
/// never written over another one.
#[test]
fn what_is_typed_goes_back_to_its_value_as_it_comes_back() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let given = json!({ "object": rex.to_string(), "feature": "tags", "values": ["a", "b", "c"] });
    run(&mut tc, "uml.slot.set", given.clone()).unwrap();
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    let agent = |h: &mut Panel, cmd: &str, params: Json| {
        h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap();
        h.run();
    };
    retype(&mut h, &field(2), "typed");
    agent(&mut h, "uml.slot.clear", json!({ "object": rex.to_string(), "feature": "tags" }));
    assert!(focused(&h, &field(0)), "the one field left");
    agent(&mut h, "uml.slot.set", given);
    assert!(focused(&h, &field(2)), "its own again");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["a", "b", "typed"]));
}

/// Enter in the field of an empty text, or of null, that was left as it was takes nothing away.
#[test]
fn an_empty_text_and_null_stay_as_their_field_is_entered() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "age", "values": [null] })).unwrap();
    filed(&mut tc, 0xb0, |st| {
        let (o, name) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["name"]).unwrap());
        let empty = make(st, &Given::String(String::new()), None).unwrap();
        slot(st, o, name, empty);
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let was = revision(h.state());
    for (feature, held) in [("name", json!([""])), ("age", json!([null]))] {
        press(&mut h, &at(&made, feature, "value.0"));
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!((values(&mut h, rex, feature), revision(h.state())), (held, was), "{feature}");
    }
}

/// What is typed over values that are there no longer keeps its place as another value is removed, so it
/// is never written over a neighbour once its own values are back.
#[test]
fn a_remove_among_other_values_leaves_the_place_typed_over() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let given = |values: Json| json!({ "object": rex.to_string(), "feature": "tags", "values": values });
    run(&mut tc, "uml.slot.set", given(json!(["a", "b", "c"]))).unwrap();
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    let agent = |h: &mut Panel, values: Json| {
        h.state_mut().session.as_mut().unwrap().execute("uml.slot.set", &given(values)).unwrap();
        h.run();
    };
    enter(&mut h, &field(2), "b");
    assert_eq!(uml(h.state()).slots.len(), 1, "refused, as each is there once");
    agent(&mut h, json!(["a", "b", "d"]));
    press(&mut h, &format!("{}.remove", field(0)));
    assert_eq!(values(&mut h, rex, "tags"), json!(["b", "d"]));
    agent(&mut h, json!(["a", "b", "c"]));
    let typed: Vec<_> = uml(h.state()).slots.iter().map(|e| (e.text.clone(), e.place)).collect();
    assert_eq!(typed, [("b".to_string(), 2)], "in the field of the value it was typed over");
    enter(&mut h, &field(2), "x");
    assert_eq!(values(&mut h, rex, "tags"), json!(["a", "b", "x"]));
}

/// A list of choices closes as its attribute gets another type, also one that offers the same names.
#[test]
fn a_list_closes_as_its_attribute_gets_another_type() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let other = run(&mut tc, "uml.enumeration.add", json!({ "package": made["Zoo"].to_string(), "name": "Other" })).unwrap()["id"].clone();
    for literal in ["Active", "Retired"] {
        run(&mut tc, "uml.literal.add", json!({ "enumeration": other, "name": literal })).unwrap();
    }
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    press(&mut h, &at(&made, "status", "value.0"));
    for _ in 0..2 {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    }
    let params = json!({ "attribute": made["status"].to_string(), "type": other });
    h.state_mut().session.as_mut().unwrap().execute("uml.attribute.set", &params).unwrap();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "status"), Json::Null);
}

/// A text longer than a command takes, as a file may give one, is shown cut and locked as any value that
/// cannot be typed. A click does nothing when what such a value holds changes under it, past what is shown.
#[test]
fn a_value_longer_than_its_line_shows_is_locked_and_guarded() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let long = "x".repeat(archforge_uml::values::MAX_TEXT + 1);
    filed(&mut tc, 0xb0, |st| {
        let of = |key: &str| st.by_uuid(made[key]).unwrap();
        let (rex, tess, name, tags, status) = (of("rex"), of("tess"), of("name"), of("tags"), of("status"));
        let text = make(st, &Given::String(long.clone()), None).unwrap();
        let sum = told(st, archforge_uml::EXPRESSION, archforge_uml::expression::SYMBOL, &long);
        let state = told(st, archforge_uml::EXPRESSION, archforge_uml::expression::SYMBOL, &long);
        for whole in [sum, state] {
            let operand = make(st, &Given::Instance(tess), None).unwrap();
            st.push(whole, archforge_uml::expression::OPERAND, Value::Ref(operand)).unwrap();
        }
        slot(st, rex, name, text);
        slot(st, rex, tags, sum);
        slot(st, rex, status, state);
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    assert!(!ids(&h).contains(&at(&made, "name", "value.0")) && ids(&h).contains(&at(&made, "name", "replace")));
    assert_eq!(values(&mut h, rex, "name"), json!([long]));
    let on = rect_of(&h, &at(&made, "tags", "clear")).center();
    let once = |pressed| egui::Event::PointerButton { pos: on, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let rename = |h: &mut Panel, name: &str| {
        let params = json!({ "object": made["tess"].to_string(), "name": name });
        h.state_mut().session.as_mut().unwrap().execute("uml.object.rename", &params).unwrap();
        h.run_steps(1);
    };
    // So does a pick that would replace one, however long its menu was open since.
    press(&mut h, &at(&made, "status", "replace"));
    let literal = at(&made, "status", "value.0.1");
    assert!(ids(&h).contains(&literal));
    rename(&mut h, "jess");
    h.run();
    assert!(!ids(&h).contains(&literal), "its menu closes");
    for renamed in [true, false] {
        if renamed {
            let params = json!({ "object": made["tess"].to_string(), "name": "bess" });
            h.state_mut().session.as_mut().unwrap().execute("uml.object.rename", &params).unwrap();
        }
        h.input_mut().events.extend([egui::Event::PointerMoved(on), once(true), once(false)]);
        h.run_steps(1);
        assert_eq!(values(&mut h, rex, "tags") == Json::Null, !renamed, "renamed: {renamed}");
    }
}

/// Gives `object` the values `to` of `feature` as an agent does, the panel not drawn since.
fn agent(h: &mut Panel, object: Uuid, feature: &str, to: Json) {
    let params = json!({ "object": object.to_string(), "feature": feature, "values": to });
    h.state_mut().session.as_mut().unwrap().execute("uml.slot.set", &params).unwrap();
}

/// Types `text` where the keyboard is.
fn text(h: &mut Panel, text: &str) {
    h.event(egui::Event::Text(text.into()));
    h.run();
}

/// Puts the keyboard on the control `id`, as Tab does.
fn focus(h: &mut Panel, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id(id)));
    h.run();
}

/// `Replace…` left empty takes no read-only value away, also one whose text the attribute's type would read.
#[test]
fn what_replaces_a_read_only_value_left_empty_keeps_it() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    filed(&mut tc, 0xb0, |st| {
        let (o, name) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["name"]).unwrap());
        let ocl = told(st, archforge_uml::OPAQUE_EXPRESSION, archforge_uml::opaque_expression::BODY, "calm");
        st.push(ocl, archforge_uml::opaque_expression::LANGUAGE, Value::str("OCL")).unwrap();
        slot(st, o, name, ocl);
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let was = (values(&mut h, rex, "name"), revision(h.state()));
    for by_key in [true, false] {
        press(&mut h, &at(&made, "name", "replace"));
        assert!(focused(&h, &at(&made, "name", "value.0")));
        if by_key {
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        } else {
            click(&mut h, egui::pos2(20.0, 20.0));
        }
        assert_eq!((values(&mut h, rex, "name"), revision(h.state())), was, "by key: {by_key}");
    }
}

/// The rest of a text goes nowhere once an agent moves the selection to another object, whose field has
/// the same place; nor does what was undone on one object come back on the next.
#[test]
fn typing_and_its_undo_never_go_on_in_the_next_objects_field() {
    let (tc, made) = zoo();
    let (rex, tess) = (made["rex"], made["tess"]);
    let mut h = panel(tc);
    let name = at(&made, "name", "value.0");
    agent(&mut h, tess, "name", json!(["Tess"]));
    retype(&mut h, &name, "Re");
    select(h.state_mut(), &tess.to_string());
    text(&mut h, "x");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((values(&mut h, rex, "name"), values(&mut h, tess, "name")), (json!(["Re"]), json!(["Tess"])));
    press(&mut h, &name);
    key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, tess, "name"), json!(["Tess"]));
}

/// Tab from an emptied value goes to what takes the next one away, and stays with it as the values move
/// up; after that one is gone, Enter takes no other.
#[test]
fn the_keyboard_stays_with_its_value_as_the_ones_before_go() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    agent(&mut h, rex, "tags", json!(["a", "b", "c", "d"]));
    h.run();
    retype(&mut h, &field(0), "");
    key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["b", "c", "d"]));
    assert!(focused(&h, &format!("{}.remove", field(0))), "on b's own");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["c", "d"]));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["c", "d"]), "the field has the keyboard now");
    // The place in the text goes with the keyboard.
    agent(&mut h, rex, "tags", json!(["a", "bbb", "c"]));
    h.run();
    retype(&mut h, &field(0), "");
    press(&mut h, &field(1));
    key(&mut h, egui::Key::End, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["bbb", "c"]));
    text(&mut h, "x");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["bbbx", "c"]));
}

/// What was refused stays while the object's own slot is selected, and as the panel takes the selection
/// off a slot it clears.
#[test]
fn a_refused_text_stays_while_its_object_does() {
    use archforge_shell_api::notation_ui::NotationState as _;
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let given = run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "name", "values": ["Rex"] })).unwrap();
    let mut h = panel(tc);
    enter(&mut h, &at(&made, "age", "value.0"), "old");
    let refused = |h: &Panel| ids(h).contains(&at(&made, "age", "value.0.refusal")) && painted(h).iter().any(|t| t == "old");
    assert!(refused(&h));
    // As the shell does with a new selection.
    let moved = |h: &mut Panel| {
        crate::uml_state::uml_mut(&mut h.state_mut().notation_states).unwrap().close_editors(&mut None);
        h.run();
    };
    let slot = h.state().session.as_ref().map(|s| {
        let st = s.doc();
        let slots = archforge_uml::objects::slots(st, st.by_uuid(rex).unwrap());
        let name = |f: &Obj| st.get(*f, archforge_uml::slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()) == st.by_uuid(made["name"]);
        st.uuid(slots.into_iter().find(name).unwrap()).unwrap()
    });
    select(h.state_mut(), &slot.unwrap_or_else(|| panic!("{given}")).to_string());
    moved(&mut h);
    assert!(refused(&h), "its slot is selected");
    press(&mut h, &at(&made, "name", "clear"));
    moved(&mut h);
    assert!(values(&mut h, rex, "name").is_null() && refused(&h), "the slot selected is cleared");
}

/// A text past the limit is refused whole, never cut.
#[test]
fn a_text_that_is_too_long_is_refused_and_kept() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let long = "y".repeat(archforge_uml::values::MAX_TEXT + 1);
    press(&mut h, &at(&made, "name", "value.0"));
    h.event(egui::Event::Paste(long.clone()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "name"), Json::Null);
    assert!(ids(&h).contains(&at(&made, "name", "value.0.refusal")));
    assert_eq!(uml(h.state()).slots[0].text, long);
    // One longer than any value can be typed is left out, and said.
    press(&mut h, &at(&made, "age", "value.0"));
    h.event(egui::Event::Paste("1".repeat(100_000)));
    h.run();
    let notice = h.state().panels.notice.clone().unwrap_or_default();
    assert!(notice.contains("too long") && notice.contains("1000"), "{notice}");
    text(&mut h, "7");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "age"), json!(["7"]), "the field holds what was typed alone");
    // What it replaces does not count.
    agent(&mut h, rex, "tags", json!(["\"".repeat(600)]));
    h.run();
    press(&mut h, &at(&made, "tags", "value.0"));
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    h.event(egui::Event::Paste("z".repeat(900)));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["z".repeat(900)]));
}

/// What is typed is for the values there were as the keyboard came to the field: a change before the first
/// key, or one to what the text says on its way, is not written over unsaid.
#[test]
fn a_change_before_or_between_the_keys_is_not_written_over() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    agent(&mut h, rex, "age", json!(["7"]));
    agent(&mut h, rex, "tags", json!(["a", "b", "c"]));
    h.run();
    retype(&mut h, &at(&made, "age", "value.0"), "4");
    agent(&mut h, rex, "age", json!(["4"]));
    h.run();
    text(&mut h, "2");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "age"), json!(["4"]), "{:?}", painted(&h));
    press(&mut h, &at(&made, "tags", "value.1"));
    agent(&mut h, rex, "tags", json!(["b", "c"]));
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    text(&mut h, "x");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["b", "c"]));
    let told = |h: &Panel| painted(h).iter().filter(|t| t.contains("changed while you typed")).count();
    assert_eq!(told(&h), 2);
}

/// Enter on a control whose values an agent changed does nothing, in the frame of the change and after it.
#[test]
fn enter_on_a_control_whose_values_changed_does_nothing() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    for later in [false, true] {
        for (feature, part, before, after) in [
            ("tags", "value.1.remove", json!(["a", "b", "c"]), json!(["b", "c"])),
            ("age", "null", json!([null]), json!(["5"])),
            ("age", "clear", json!(["4"]), json!(["5"])),
        ] {
            agent(&mut h, rex, feature, before);
            h.run();
            focus(&mut h, &at(&made, feature, part));
            agent(&mut h, rex, feature, after.clone());
            if later {
                h.run();
            }
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
            assert_eq!(values(&mut h, rex, feature), after, "{part}, later: {later}");
        }
    }
    focus(&mut h, &at(&made, "age", "clear"));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "age"), Json::Null, "unchanged, it is done");
    // Nor does Replace open its field or its menu.
    for (seed, feature, class, prop) in [
        (0xd0, "risk", archforge_uml::EXPRESSION, archforge_uml::expression::SYMBOL),
        (0xe0, "mood", archforge_uml::OPAQUE_EXPRESSION, archforge_uml::opaque_expression::BODY),
    ] {
        let replace = at(&made, feature, "replace");
        focus(&mut h, &replace);
        assert!(focused(&h, &replace));
        run(h.state_mut(), "uml.slot.clear", json!({ "object": rex.to_string(), "feature": feature })).unwrap();
        filed(h.state_mut(), seed, |st| {
            let (o, f) = (st.by_uuid(rex).unwrap(), st.by_uuid(made[feature]).unwrap());
            let other = told(st, class, prop, "other");
            if class == archforge_uml::OPAQUE_EXPRESSION {
                st.push(other, archforge_uml::opaque_expression::LANGUAGE, Value::str("OCL")).unwrap();
            }
            slot(st, o, f, other);
        });
        select(h.state_mut(), &rex.to_string());
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(h.state().panels.menu.is_none() && !ids(&h).contains(&at(&made, feature, "value.0")), "{feature}");
    }
}

/// A refusal says what Enter does next: a null and read-only values are replaced, not added to.
#[test]
fn a_refusal_says_whether_values_are_replaced_or_one_is_added() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let last = |h: &Panel| painted(h).iter().find(|t| t.contains("Enter it again")).cloned().unwrap_or_default();
    for (file, words) in [(false, "to replace the value there now"), (true, "to replace all of them")] {
        agent(&mut h, rex, "tags", json!(["a", "b"]));
        h.run();
        retype(&mut h, &at(&made, "tags", "value.1"), "typed");
        if file {
            h.state_mut().session.as_mut().unwrap().execute("uml.slot.clear", &json!({ "object": rex.to_string(), "feature": "tags" })).unwrap();
            filed(h.state_mut(), 0xc0, |st| {
                let (o, tags) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["tags"]).unwrap());
                let mut sum = |text| told(st, archforge_uml::EXPRESSION, archforge_uml::expression::SYMBOL, text);
                let (one, two) = (sum("one"), sum("two"));
                slot(st, o, tags, one);
                let s = archforge_uml::objects::slots(st, o).into_iter().last().unwrap();
                st.push(s, archforge_uml::slot::VALUE, Value::Ref(two)).unwrap();
            });
            select(h.state_mut(), &rex.to_string());
        } else {
            agent(&mut h, rex, "tags", json!([null]));
        }
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(last(&h).contains(words), "{words}: {:?}", painted(&h));
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        press(&mut h, &at(&made, "tags", "clear"));
    }
}

/// What can't be written any more is said with its text: all that was typed for attributes that went, for
/// an object that went, and for a value that changed as another object was selected.
#[test]
fn what_is_not_written_is_said_with_its_text() {
    let (tc, made) = zoo();
    let (rex, tess) = (made["rex"], made["tess"]);
    let mut h = panel(tc);
    let notice = |h: &Panel| h.state().panels.notice.clone().unwrap_or_default();
    agent(&mut h, rex, "name", json!(["Rex"]));
    h.run();
    retype(&mut h, &at(&made, "name", "value.0"), "typed");
    agent(&mut h, rex, "name", json!(["Max"]));
    select(h.state_mut(), &tess.to_string());
    h.run();
    assert!(notice(&h).contains("rex") && notice(&h).contains("“typed” was not written"), "{}", notice(&h));
    assert_eq!(values(&mut h, rex, "name"), json!(["Max"]));
    enter(&mut h, &at(&made, "age", "value.0"), "old");
    retype(&mut h, &at(&made, "name", "value.0"), "new");
    let params = json!({ "object": tess.to_string(), "classifiers": [made["Being"].to_string()] });
    h.state_mut().session.as_mut().unwrap().execute("uml.object.set", &params).unwrap();
    h.run();
    assert!(notice(&h).contains("old") && notice(&h).contains("new"), "{}", notice(&h));
    select(h.state_mut(), &rex.to_string());
    h.run();
    retype(&mut h, &at(&made, "age", "value.0"), "12");
    run(h.state_mut(), "element.remove", json!({ "ids": [rex.to_string()] })).unwrap();
    h.run();
    assert_eq!(notice(&h), "The object is gone, so “12” was not written.");
}

/// A refused text entered again goes where its field stands, so it never writes over a neighbour.
#[test]
fn a_refused_text_is_entered_again_where_its_field_stands() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    let given = |h: &mut Panel, to: Json| {
        agent(h, rex, "tags", to);
        h.run();
    };
    given(&mut h, json!(["a", "b", "c"]));
    enter(&mut h, &field(1), "c");
    given(&mut h, json!(["a", "b", "d"]));
    enter(&mut h, &field(2), "a");
    press(&mut h, &format!("{}.remove", field(0)));
    let shown: Vec<_> = uml(h.state()).slots.iter().map(|e| (e.text.clone(), e.place)).collect();
    assert!(shown.contains(&("c".into(), 2)) && shown.contains(&("a".into(), 1)), "both were for the second value: {shown:?}");
    for after in [json!(["b", "d"]), json!(["b", "d", "c"])] {
        press(&mut h, &field(2));
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(values(&mut h, rex, "tags"), after);
    }
}

/// `Replace…` of an attribute that is picked opens for the value it was pressed on: one an agent gives
/// before the list shows is not replaced.
#[test]
fn a_pick_that_replaces_is_for_the_value_it_was_pressed_on() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let on = rect_of(&h, &at(&made, "mood", "replace")).center();
    for pressed in [true, false] {
        h.event(egui::Event::PointerMoved(on));
        h.event(egui::Event::PointerButton { pos: on, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run_steps(1);
    }
    assert!(h.state().panels.menu.is_some(), "it opens");
    agent(&mut h, rex, "mood", json!(["Active"]));
    h.run();
    assert_eq!(h.state().panels.menu, None);
    assert_eq!(values(&mut h, rex, "mood"), json!(["Active"]));
}

/// The menu of one value gives way to another's, each with its own choices.
#[test]
fn one_menu_gives_way_to_another() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let (status, alive) = (at(&made, "status", "value.0"), at(&made, "alive", "value.0"));
    press(&mut h, &status);
    for id in [&alive, &status] {
        // The next select opens by a key, the first one's menu still open.
        focus(&mut h, id);
        assert!(h.state().panels.menu.is_some());
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        assert!(ids(&h).contains(&format!("{id}.1")), "{id}");
    }
    press(&mut h, &format!("{status}.1"));
    assert_eq!(values(&mut h, rex, "status"), json!(["Active"]));
}

/// Nor does the list of an ordinary value open for another that took its place as it was pressed, or since
/// the keyboard came to it.
#[test]
fn a_pick_opens_for_no_value_that_took_the_place_pressed() {
    let (mut tc, mut made) = zoo();
    let moods =
        json!({ "class": made["Dog"].to_string(), "name": "moods", "type": made["Status"].to_string(), "multiplicity": "0..*", "unique": false });
    let out = run(&mut tc, "uml.attribute.add", moods).unwrap();
    made.insert("moods", Uuid::parse(out["id"].as_str().unwrap()).unwrap());
    select(&mut tc, &made["rex"].to_string());
    let rex = made["rex"];
    let mut h = panel(tc);
    let three = json!(["Active", "Retired", "Active"]);
    for by_key in [false, true] {
        agent(&mut h, rex, "moods", three.clone());
        h.run();
        let second = at(&made, "moods", "value.1");
        if by_key {
            focus(&mut h, &second);
            assert!(focused(&h, &second));
            agent(&mut h, rex, "moods", json!(["Retired", "Active"]));
            h.run();
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        } else {
            let on = rect_of(&h, &second).center();
            for pressed in [true, false] {
                h.event(egui::Event::PointerMoved(on));
                h.event(egui::Event::PointerButton { pos: on, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.run_steps(1);
                if pressed {
                    agent(&mut h, rex, "moods", json!(["Retired", "Active"]));
                }
            }
        }
        h.run();
        assert_eq!(h.state().panels.menu, None, "by key: {by_key}");
    }
    press(&mut h, &at(&made, "moods", "value.1"));
    assert!(h.state().panels.menu.is_some(), "unchanged, it opens");
}

/// A list whose value goes closes for good: it is not there again as the value comes back, nor for another
/// object.
#[test]
fn a_pick_whose_value_goes_stays_closed() {
    let (mut tc, mut made) = zoo();
    let moods = json!({ "class": made["Dog"].to_string(), "name": "moods", "type": made["Status"].to_string(), "multiplicity": "0..*" });
    let out = run(&mut tc, "uml.attribute.add", moods).unwrap();
    made.insert("moods", Uuid::parse(out["id"].as_str().unwrap()).unwrap());
    let (rex, tess) = (made["rex"], made["tess"]);
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    for object in [rex, tess] {
        agent(&mut h, object, "moods", json!(["Active", "Retired"]));
    }
    h.run();
    let second = at(&made, "moods", "value.1");
    press(&mut h, &second);
    assert!(h.state().panels.menu.is_some());
    h.state_mut().session.as_mut().unwrap().execute("uml.slot.clear", &json!({ "object": rex.to_string(), "feature": "moods" })).unwrap();
    h.run();
    assert_eq!(h.state().panels.menu, None, "its value went");
    agent(&mut h, rex, "moods", json!(["Active", "Retired"]));
    h.run();
    press(&mut h, &second);
    assert!(ids(&h).contains(&format!("{second}.0")));
    select(h.state_mut(), &tess.to_string());
    h.run();
    assert_eq!(h.state().panels.menu, None, "another object's");
}

/// More values than a command takes, as a file may give, are shown by the first and a count, with no field
/// for each, and guarded whole though the line shows a few: they are replaced or cleared together.
#[test]
fn more_values_than_a_command_takes_are_locked_and_counted() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let most = archforge_uml::applications::MAX_VALUES;
    filed(&mut tc, 0xf0, |st| {
        let (rex, tags) = (st.by_uuid(made["rex"]).unwrap(), st.by_uuid(made["tags"]).unwrap());
        let first = make(st, &Given::String("t0".into()), None).unwrap();
        slot(st, rex, tags, first);
        let s = archforge_uml::objects::slots(st, rex).into_iter().last().unwrap();
        for n in 1..=most {
            let v = make(st, &Given::String(format!("t{n}")), None).unwrap();
            st.push(s, archforge_uml::slot::VALUE, Value::Ref(v)).unwrap();
        }
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let fields = |h: &Panel| ids(h).iter().filter(|id| id.starts_with(&at(&made, "tags", "value."))).count();
    assert_eq!(fields(&h), 0);
    let values_said = format!("read only, \"t0\", \"t1\", \"t2\", + {} more values", most - 2);
    assert!(h.query_by_label_contains(&format!("tags: {values_said}")).is_some());
    press(&mut h, &at(&made, "tags", "replace"));
    text(&mut h, "one");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "tags"), json!(["one"]));
    assert_eq!(fields(&h), 2, "a field and what removes it");
}

/// A type an agent shows or hides after the keyboard came to its check is not turned back by the key meant
/// for what it said then. The key works again once the keyboard comes back to it.
#[test]
fn a_key_on_show_type_turns_back_no_change_made_since() {
    let (mut tc, made) = zoo();
    run(&mut tc, "uml.slot.set", json!({ "object": made["rex"].to_string(), "feature": "age", "values": ["7"] })).unwrap();
    open(&mut tc, made["Pets"]);
    select(&mut tc, &made["rex"].to_string());
    let mut h = panel(tc);
    let check = at(&made, "age", "type");
    let shown = |h: &Panel| is_on(h, "Show the type of age on this diagram");
    focus(&mut h, &check);
    assert!(focused(&h, &check) && !shown(&h));
    let params = json!({ "diagram": made["Pets"].to_string(), "object": made["rex"].to_string(), "feature": "age", "show": true });
    h.state_mut().session.as_mut().unwrap().execute("uml.slot.show-type", &params).unwrap();
    h.run();
    key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
    assert!(shown(&h), "the agent's stays");
    focus(&mut h, &check);
    for on in [false, true] {
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        assert_eq!(shown(&h), on, "its own keys go on");
    }
}

/// The check is the same control for every object: a key meant for one object's changes no other's, also
/// where an agent selected it.
#[test]
fn a_key_on_show_type_is_for_the_object_it_was_reached_on() {
    let (mut tc, made) = zoo();
    run(&mut tc, "diagram.place", json!({ "diagram": made["Pets"].to_string(), "element": made["tess"].to_string(), "x": 80, "y": 300 })).unwrap();
    for object in ["rex", "tess"] {
        run(&mut tc, "uml.slot.set", json!({ "object": made[object].to_string(), "feature": "age", "values": ["7"] })).unwrap();
    }
    open(&mut tc, made["Pets"]);
    select(&mut tc, &made["rex"].to_string());
    let mut h = panel(tc);
    let check = at(&made, "age", "type");
    focus(&mut h, &check);
    assert!(focused(&h, &check));
    select(h.state_mut(), &made["tess"].to_string());
    h.run();
    key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
    assert!(!is_on(&h, "Show the type of age on this diagram"), "tess's type is not shown");
}

/// *Add value*, *Replace…* and the box of an object are the same controls for every object too: a key meant
/// for one object's opens no field or list of the next one's.
#[test]
fn a_key_on_what_opens_a_field_or_a_list_is_for_the_object_it_was_reached_on() {
    for (feature, part) in [("tags", "add"), ("name", "replace"), ("owner", "value.0")] {
        let (mut tc, mut made) = zoo();
        let person = run(&mut tc, "uml.class.add", json!({ "package": made["Zoo"].to_string(), "name": "Person" })).unwrap()["id"].clone();
        let ann = json!({ "package": made["Zoo"].to_string(), "name": "ann", "classifiers": [person] });
        run(&mut tc, "uml.object.add", ann).unwrap();
        let owner = json!({ "class": made["Dog"].to_string(), "name": "owner", "type": person });
        let owner = run(&mut tc, "uml.attribute.add", owner).unwrap();
        made.insert("owner", Uuid::parse(owner["id"].as_str().unwrap()).unwrap());
        for object in ["rex", "tess"] {
            for (feature, value) in [("tags", "a"), ("owner", "ann")] {
                run(&mut tc, "uml.slot.set", json!({ "object": made[object].to_string(), "feature": feature, "values": [value] })).unwrap();
            }
        }
        filed(&mut tc, 0xb1, |st| {
            let name = st.by_uuid(made["name"]).unwrap();
            for object in ["rex", "tess"] {
                let o = st.by_uuid(made[object]).unwrap();
                let ocl = told(st, archforge_uml::OPAQUE_EXPRESSION, archforge_uml::opaque_expression::BODY, "calm");
                st.push(ocl, archforge_uml::opaque_expression::LANGUAGE, Value::str("OCL")).unwrap();
                slot(st, o, name, ocl);
            }
        });
        select(&mut tc, &made["rex"].to_string());
        let mut h = panel(tc);
        let control = at(&made, feature, part);
        let opened = |h: &Panel| h.state().panels.menu.is_some() || !ids(h).contains(&control);
        focus(&mut h, &control);
        assert!(focused(&h, &control));
        select(h.state_mut(), &made["tess"].to_string());
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(!opened(&h), "{control}: reached on rex, it opens nothing of tess's");
        focus(&mut h, &control);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert!(opened(&h), "{control}: reached on tess, it opens hers");
    }
}

/// A click on a value's field gives it the keyboard only while the values are those that were drawn: one
/// an agent took away moves the next under the pointer, and typing would go over that.
#[test]
fn a_field_is_not_reached_by_a_click_on_a_value_that_went() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "tags", "values": ["a", "b", "c"] })).unwrap();
    let mut h = panel(tc);
    let field = at(&made, "tags", "value.1");
    let centre = rect_of(&h, &field).center();
    let button =
        |pressed| egui::Event::PointerButton { pos: centre, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    for (before_press, to) in [(true, json!(["b", "c"])), (false, json!(["c", "d"]))] {
        h.event(egui::Event::PointerMoved(centre));
        h.run();
        if before_press {
            agent(&mut h, rex, "tags", to.clone());
        }
        h.event(button(true));
        h.step();
        if !before_press {
            agent(&mut h, rex, "tags", to.clone());
        }
        h.event(button(false));
        h.run();
        // Reached by the press, it is typed over what was drawn then, and refused.
        assert_eq!(focused(&h, &field), !before_press);
        text(&mut h, "x");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(values(&mut h, rex, "tags"), to, "changed before the press: {before_press}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    press(&mut h, &field);
    assert!(focused(&h, &field), "a click on what is drawn reaches it");
}

/// Another app's window in front takes no field away and writes nothing half typed: the person may be
/// copying the value there.
#[test]
fn another_window_in_front_leaves_what_is_typed() {
    let (mut tc, made) = zoo();
    run(&mut tc, "uml.slot.set", json!({ "object": made["rex"].to_string(), "feature": "tags", "values": ["calm"] })).unwrap();
    let mut h = panel(tc);
    let (add, field) = (at(&made, "tags", "add"), at(&made, "tags", "value.1"));
    let front = |h: &mut Panel, front: bool| {
        h.input_mut().focused = front;
        h.run();
    };
    press(&mut h, &add);
    h.run();
    assert!(focused(&h, &field));
    front(&mut h, false);
    front(&mut h, true);
    assert!(focused(&h, &field), "the new value's field is still there");
    h.event(egui::Event::Text("qui".into()));
    h.run();
    let before = revision(h.state());
    front(&mut h, false);
    assert_eq!(revision(h.state()), before, "half a value is not written");
    front(&mut h, true);
    h.event(egui::Event::Text("et".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, made["rex"], "tags"), json!(["calm", "quiet"]));
}

/// Assistive technology hears on the field why its text was refused.
#[test]
fn a_refusal_is_the_fields_description() {
    let (tc, made) = zoo();
    let mut h = panel(tc);
    let field = at(&made, "age", "value.0");
    let told = |h: &Panel| {
        let node = h.get_by_role_and_label(egui::accesskit::Role::TextInput, "age: not shown");
        let node = node.accesskit_node();
        (node.description(), node.data().invalid())
    };
    assert_eq!(told(&h).1, None);
    enter(&mut h, &field, "old");
    let (why, invalid) = told(&h);
    assert!(why.is_some_and(|why| why.contains("old is no value of age")));
    assert_eq!(invalid, Some(egui::accesskit::Invalid::True));
}

/// What is typed for an attribute that had nothing is told of its new type, not of a value that went.
#[test]
fn a_type_changed_under_a_first_value_is_said() {
    let (tc, made) = zoo();
    let mut h = panel(tc);
    retype(&mut h, &at(&made, "name", "value.0"), "007");
    let params = json!({ "attribute": made["name"].to_string(), "type": "Integer" });
    h.state_mut().session.as_mut().unwrap().execute("uml.attribute.set", &params).unwrap();
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(painted(&h).iter().any(|t| t.contains("type changed while you typed")), "{:?}", painted(&h));
    assert_eq!(values(&mut h, made["rex"], "name"), Json::Null);
}

/// Nor does it open where the read-only value changed as it was pressed.
#[test]
fn a_pick_that_replaces_opens_for_no_value_changed_under_the_press() {
    let (tc, made) = zoo();
    let mut h = panel(tc);
    let on = rect_of(&h, &at(&made, "mood", "replace")).center();
    for changes in [true, false] {
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(on));
            h.event(egui::Event::PointerButton { pos: on, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(1);
            if pressed && changes {
                filed(h.state_mut(), 0xc0, |st| {
                    let (rex, mood) = (st.by_uuid(made["rex"]).unwrap(), st.by_uuid(made["mood"]).unwrap());
                    let feature = |s: &Obj| st.get(*s, archforge_uml::slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref());
                    let s = archforge_uml::objects::slots(st, rex).into_iter().find(|s| feature(s) == Some(mood)).unwrap();
                    let v = st.list(s, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap();
                    st.push(v, archforge_uml::opaque_expression::BODY, Value::str("more")).unwrap();
                });
                select(h.state_mut(), &made["rex"].to_string());
            }
        }
        assert_eq!(h.state().panels.menu.is_some(), !changes, "changes: {changes}");
    }
}

/// Two things typed for one attribute, one of them refused, each keep a field of their own when an agent
/// clears its values, the keyboard where it was, and each is written when it is entered.
#[test]
fn two_things_typed_keep_their_fields_as_the_values_go() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let field = |i: usize| at(&made, "tags", &format!("value.{i}"));
    let agent = |h: &mut Panel, cmd: &str, mut params: Json| {
        (params["object"], params["feature"]) = (json!(rex.to_string()), json!("tags"));
        h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap();
        h.run();
    };
    agent(&mut h, "uml.slot.set", json!({ "values": ["a", "b", "c"] }));
    enter(&mut h, &field(0), "b");
    assert_eq!(values(&mut h, rex, "tags"), json!(["a", "b", "c"]), "refused, as each value is there once");
    retype(&mut h, &field(2), "mine");
    agent(&mut h, "uml.slot.clear", json!({}));
    let typed = |h: &Panel| uml(h.state()).slots.iter().map(|e| (e.place, e.text.clone())).collect::<BTreeMap<_, _>>();
    assert_eq!(typed(&h), BTreeMap::from([(0, "b".to_string()), (1, "mine".to_string())]));
    assert!(focused(&h, &field(1)));
    // Refused for the change first, then written, one after the other.
    for (at, after) in [(1, Json::Null), (1, json!(["mine"]))] {
        press(&mut h, &field(at));
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(values(&mut h, rex, "tags"), after, "{:?}", typed(&h));
    }
    assert!(typed(&h).values().any(|text| text == "b"), "what was refused is still there: {:?}", typed(&h));
}

/// A press on a row of an open menu picks what it was on or nothing: where an agent takes a literal away
/// before the pointer is up, the one that moved under it is not picked.
#[test]
fn a_pick_whose_choices_change_under_the_press_picks_nothing() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    run(&mut tc, "uml.literal.add", json!({ "enumeration": made["Status"].to_string(), "name": "Pending" })).unwrap();
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let field = at(&made, "status", "value.0");
    for (goes, after) in [(true, Json::Null), (false, json!(["Pending"]))] {
        press(&mut h, &field);
        let pos = rect_of(&h, &format!("{field}.2")).center();
        for pressed in [true, false] {
            h.event(egui::Event::PointerMoved(pos));
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run_steps(1);
            if pressed && goes {
                // As an agent does it, which leaves the menu open.
                let retired = json!({ "ids": [made["Retired"].to_string()] });
                h.state_mut().session.as_mut().unwrap().execute("element.remove", &retired).unwrap();
            }
        }
        assert_eq!(values(&mut h, rex, "status"), after);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    select(h.state_mut(), &rex.to_string());
    h.run();
    // So with the keyboard: the row it reached is kept by its text, so one renamed is reached no more.
    for (goes, after) in [(true, json!(["Pending"])), (false, json!(["Idle"]))] {
        press(&mut h, &field);
        for _ in 0..2 {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        }
        if goes {
            let idle = json!({ "literal": made["Active"].to_string(), "name": "Idle" });
            h.state_mut().session.as_mut().unwrap().execute("uml.literal.rename", &idle).unwrap();
        }
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(values(&mut h, rex, "status"), after, "renamed under it: {goes}");
        if h.state().panels.menu.is_some() {
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        }
    }
}

/// Each value of each attribute has a menu of its own, also past the values a command takes.
#[test]
fn no_two_values_share_a_menu() {
    let all: std::collections::BTreeSet<usize> = (0..600).flat_map(|a| (0..600).map(move |b| crate::uml_slots::pair(a, b))).collect();
    assert_eq!(all.len(), 600 * 600);
}

/// A field of nothing but spaces is not an emptied one: it takes no value away, and is refused.
#[test]
fn spaces_alone_take_no_value_away() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    run(h.state_mut(), "uml.slot.set", json!({ "object": rex.to_string(), "feature": "name", "values": ["Rex"] })).unwrap();
    h.run();
    let field = at(&made, "name", "value.0");
    enter(&mut h, &field, "  ");
    assert_eq!(values(&mut h, rex, "name"), json!(["Rex"]));
    assert!(uml(h.state()).slots.iter().any(|e| e.refused.is_some()), "{:?}", uml(h.state()).slots);
    enter(&mut h, &field, "");
    assert_eq!(values(&mut h, rex, "name"), Json::Null);
}

/// The words on quotes stand under a String's field while it is typed in or refused, and say what the
/// field does: quotes typed are kept in the text, and a double quote reads the same with a backslash
/// before it and without, and is written with one.
#[test]
fn a_strings_field_says_what_it_does_with_quotes() {
    let (tc, made) = zoo();
    let rex = made["rex"];
    let mut h = panel(tc);
    let says = "Quotes are part of the text. A double quote in it is written \\\"; typed without the backslash, it reads the same.";
    let field = at(&made, "name", "value.0");
    assert!(!painted(&h).iter().any(|t| t == says));
    press(&mut h, &at(&made, "age", "value.0"));
    assert!(!painted(&h).iter().any(|t| t == says), "a number has no quotes");
    press(&mut h, &field);
    assert!(painted(&h).iter().any(|t| t == says));
    let stored = |h: &Panel| {
        let st = h.state().session.as_ref().unwrap().doc();
        let o = st.by_uuid(rex).unwrap();
        let line = archforge_uml::slots::listed(st, o).into_iter().find(|l| st.uuid(l.feature) == Ok(made["name"])).unwrap();
        archforge_uml::values::stored(st, line.values[0])
    };
    for typed in ["\"Rex\"", "\\\"Rex\\\""] {
        enter(&mut h, &field, "other");
        enter(&mut h, &field, typed);
        assert_eq!(stored(&h), Some(Given::String("\"Rex\"".into())), "{typed}: the quotes are part of it");
        assert!(painted(&h).iter().any(|t| t == "\\\"Rex\\\""), "{typed}: each written with its backslash");
    }
}

/// The package Family with rex and tess of Dog, whose owner, walkers and callers are Persons, the callers
/// repeatable, whose keeper is an interface Person realizes, and whose vet has a type without an object.
/// Gives the context with rex selected, and the ids by name, the Person without a name under `unnamed`.
fn family() -> (TestContext, BTreeMap<&'static str, Uuid>) {
    let mut tc = context();
    let mut made = BTreeMap::new();
    let family = add(&mut tc, &mut made, "Family", "uml.package.add", json!({ "name": "Family" }));
    let keeper = add(&mut tc, &mut made, "Keeper", "uml.interface.add", json!({ "package": family, "name": "Keeper" }));
    let mut class = |name: &'static str| add(&mut tc, &mut made, name, "uml.class.add", json!({ "package": family, "name": name }));
    let [person, employee, vet, dog] = ["Person", "Employee", "Vet", "Dog"].map(&mut class);
    add(&mut tc, &mut made, "keeps", "uml.realization.add", json!({ "class": person, "interface": keeper }));
    add(&mut tc, &mut made, "is-a", "uml.generalization.add", json!({ "specific": employee, "general": person }));
    for (name, ty, multiplicity, unique) in [
        ("owner", &person, "1", true),
        ("keeper", &keeper, "1", true),
        ("vet", &vet, "1", true),
        ("walkers", &person, "0..*", true),
        ("callers", &person, "0..*", false),
    ] {
        let params = json!({ "class": dog, "name": name, "type": ty, "multiplicity": multiplicity, "unique": unique });
        add(&mut tc, &mut made, name, "uml.attribute.add", params);
    }
    for (key, name, classifier) in
        [("rex", "rex", &dog), ("tess", "tess", &dog), ("jim", "jim", &person), ("ann", "ann", &employee), ("unnamed", "", &person)]
    {
        add(&mut tc, &mut made, key, "uml.object.add", json!({ "package": family, "name": name, "classifiers": [classifier] }));
    }
    select(&mut tc, &made["rex"].to_string());
    (tc, made)
}

fn add(tc: &mut TestContext, made: &mut BTreeMap<&'static str, Uuid>, key: &'static str, cmd: &str, params: Json) -> String {
    let out = run(tc, cmd, params).unwrap_or_else(|e| panic!("{cmd} {key}: {e}"));
    let id = out["id"].as_str().unwrap().to_string();
    made.insert(key, Uuid::parse(&id).unwrap());
    id
}

/// The rows of the open list of `feature`'s value at `place`, in the order drawn, each by its
/// object's name in `made`, or by its key when it is no object's.
fn listed(h: &Panel, made: &BTreeMap<&str, Uuid>, feature: &str, place: usize) -> Vec<String> {
    let stem = format!("{}.", at(made, feature, &format!("value.{place}")));
    let named = |key: String| made.iter().find(|(_, id)| id.to_string() == key).map_or(key, |(name, _)| name.to_string());
    let rows = h.state().registry.entries().iter().filter(|e| e.kind == "menu-item");
    rows.filter_map(|e| e.id.strip_prefix(&stem)).map(|key| named(key.to_string())).collect()
}

fn pick(h: &mut Panel, made: &BTreeMap<&str, Uuid>, feature: &str, place: usize, object: &str) {
    press(h, &format!("{}.{}", at(made, feature, &format!("value.{place}")), made[object]));
}

/// Types `text` where the keyboard is, as the keys give it: a space is a press of Space too.
pub(super) fn types(h: &mut Panel, text: &str) {
    for c in text.chars() {
        if c == ' ' {
            h.key_down(egui::Key::Space);
        }
        h.event(egui::Event::Text(c.into()));
        h.key_up(egui::Key::Space);
        h.run();
    }
}

/// `objects` as `uml.slot.list` gives them, each by its id in `made` and as it is said.
fn objects(made: &BTreeMap<&str, Uuid>, objects: &[(&str, &str)]) -> Json {
    objects.iter().map(|(key, said)| json!({ "id": made[key].to_string(), "name": said })).collect()
}

/// The type's own objects and a specializing class's, and for an interface those of a class that realizes
/// it. No text on screen holds an id.
#[test]
fn the_list_offers_the_objects_the_attribute_takes_by_their_headers() {
    let (tc, made) = family();
    let mut h = panel(tc);
    for feature in ["owner", "keeper"] {
        assert!(listed(&h, &made, feature, 0).is_empty(), "{feature}: shut");
        press(&mut h, &at(&made, feature, "value.0"));
        assert_eq!(listed(&h, &made, feature, 0), ["not-shown", "jim", "ann", "unnamed"], "{feature}");
        let shown = painted(&h);
        for row in ["jim : Person", "ann : Employee", ": Person"] {
            assert!(shown.iter().any(|t| t == row), "{feature}: {row} in {shown:?}");
        }
        let ids: Vec<String> = made.values().map(Uuid::to_string).collect();
        assert!(!shown.iter().any(|t| ids.iter().any(|id| t.contains(&id[..8]))), "{feature}: {shown:?}");
        press(&mut h, &at(&made, feature, "value.0"));
        assert!(listed(&h, &made, feature, 0).is_empty(), "{feature}: its box shuts it");
    }
}

/// `not shown` clears the slot, and null gives way to a pick. The box shows the object by its name, or its
/// header when it has none.
#[test]
fn a_pick_is_one_step_and_the_object_already_there_is_none() {
    let (tc, made) = family();
    let rex = made["rex"];
    let mut h = panel(tc);
    let owner = at(&made, "owner", "value.0");
    for (object, said) in [("jim", "jim"), ("unnamed", ": Person")] {
        one_step(&mut h, rex, "owner", objects(&made, &[(object, said)]), |h| {
            press(h, &owner);
            pick(h, &made, "owner", 0, object);
        });
        assert!(h.query_by_label(&format!("owner: {said}")).is_some() && painted(&h).iter().any(|t| t == said), "{said}");
        let was = revision(h.state());
        press(&mut h, &owner);
        pick(&mut h, &made, "owner", 0, object);
        assert!(listed(&h, &made, "owner", 0).is_empty(), "{said}: shut");
        assert_eq!((revision(h.state()), h.state().panels.notice.clone()), (was, None), "{said}: no step");
    }
    press(&mut h, &owner);
    let ticked = |h: &Panel, row: &str| h.get_by_label(row).accesskit_node().data().is_selected() == Some(true);
    assert!(ticked(&h, ": Person") && !ticked(&h, "jim : Person"));
    one_step(&mut h, rex, "owner", Json::Null, |h| press(h, &format!("{owner}.{}", crate::uml_object_pick::NOT_SHOWN)));
    press(&mut h, &at(&made, "owner", "null"));
    assert!(h.query_by_label("owner: explicitly null").is_some());
    one_step(&mut h, rex, "owner", objects(&made, &[("ann", "ann")]), |h| {
        press(h, &owner);
        pick(h, &made, "owner", 0, "ann");
    });
}

/// By the package that holds each, and by which of them it is where one package holds several.
#[test]
fn objects_that_read_alike_are_told_apart_and_the_one_picked_is_written() {
    let (mut tc, mut made) = family();
    let (rex, family, person) = (made["rex"], made["Family"].to_string(), made["Person"].to_string());
    let work = add(&mut tc, &mut made, "Work", "uml.package.add", json!({ "parent": family, "name": "Work" }));
    for (key, name, package) in [("other jim", "Jim", &work), ("second unnamed", "", &family)] {
        add(&mut tc, &mut made, key, "uml.object.add", json!({ "package": package, "name": name, "classifiers": [person] }));
    }
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let owner = at(&made, "owner", "value.0");
    let rows = [
        ("jim", "jim : Person · Family"),
        ("other jim", "Jim : Person · Family › Work"),
        ("unnamed", ": Person · Family, 1 of 2"),
        ("second unnamed", ": Person · Family, 2 of 2"),
    ];
    press(&mut h, &owner);
    for (_, said) in rows {
        assert!(h.query_by_label(said).is_some(), "{said}: {:?}", painted(&h));
    }
    assert!(h.query_by_label("ann : Employee").is_some(), "read alike by none, it says no package");
    press(&mut h, &owner);
    for (key, said) in rows {
        press(&mut h, &owner);
        pick(&mut h, &made, "owner", 0, key);
        assert_eq!(values(&mut h, rex, "owner")[0]["id"], made[key].to_string(), "{said}");
        press(&mut h, &owner);
        let ticked = |row: &str| h.get_by_label(row).accesskit_node().data().is_selected() == Some(true);
        assert_eq!(rows.map(|(_, row)| ticked(row)), rows.map(|(_, row)| row == said), "{said}: ticked alone");
        press(&mut h, &owner);
    }
}

/// A space is typed too, not a press of the box. Escape, Tab and a press elsewhere shut the list and write
/// nothing.
#[test]
fn typing_filters_the_list_and_the_keys_walk_and_pick() {
    let (tc, made) = family();
    let rex = made["rex"];
    let mut h = panel(tc);
    let (owner, none) = (at(&made, "owner", "value.0"), egui::Modifiers::NONE);
    press(&mut h, &owner);
    assert!(focused(&h, &owner), "the box has the keyboard");
    types(&mut h, "n : EMP");
    assert_eq!(listed(&h, &made, "owner", 0), ["ann"]);
    assert!(painted(&h).iter().any(|t| t == "Filter: n : EMP"), "{:?}", painted(&h));
    for _ in 0..7 {
        key(&mut h, egui::Key::Backspace, none);
    }
    assert_eq!(listed(&h, &made, "owner", 0), ["not-shown", "jim", "ann", "unnamed"], "as it opened");
    types(&mut h, "zz");
    assert!(listed(&h, &made, "owner", 0).is_empty() && painted(&h).iter().any(|t| t == "No object matches."));
    let was = revision(h.state());
    key(&mut h, egui::Key::Enter, none);
    key(&mut h, egui::Key::Escape, none);
    assert!(!ids(&h).contains(&format!("{owner}.filter")), "shut");
    press(&mut h, &owner);
    assert_eq!(listed(&h, &made, "owner", 0).len(), 4, "opened anew, nothing is typed");
    key(&mut h, egui::Key::ArrowDown, none);
    key(&mut h, egui::Key::Tab, none);
    assert!(listed(&h, &made, "owner", 0).is_empty(), "Tab leaves it");
    press(&mut h, &owner);
    key(&mut h, egui::Key::ArrowDown, none);
    click(&mut h, egui::pos2(20.0, 20.0));
    assert!(listed(&h, &made, "owner", 0).is_empty(), "a press elsewhere");
    assert_eq!((values(&mut h, rex, "owner"), revision(h.state())), (Json::Null, was), "nothing was written");
    one_step(&mut h, rex, "owner", objects(&made, &[("ann", "ann")]), |h| {
        press(h, &owner);
        types(h, "ann");
        key(h, egui::Key::Enter, none);
    });
    focus(&mut h, &owner);
    key(&mut h, egui::Key::Enter, none);
    assert_eq!(listed(&h, &made, "owner", 0).len(), 4, "Enter opens it");
    one_step(&mut h, rex, "owner", objects(&made, &[("jim", "jim")]), |h| {
        key(h, egui::Key::ArrowUp, none);
        key(h, egui::Key::Enter, none);
    });
}

/// One is added, changed or removed, and the others stay in their places. An attribute whose values may
/// repeat offers every object at each place.
#[test]
fn several_objects_have_a_box_each_and_one_is_offered_once_where_it_may_not_repeat() {
    let (tc, made) = family();
    let rex = made["rex"];
    let mut h = panel(tc);
    let (jim, ann, unnamed) = (("jim", "jim"), ("ann", "ann"), ("unnamed", ": Person"));
    let (walker, add) = (|i: usize| at(&made, "walkers", &format!("value.{i}")), at(&made, "walkers", "add"));
    assert!(!ids(&h).contains(&add), "its first value has the line's own box");
    press(&mut h, &walker(0));
    assert_eq!(listed(&h, &made, "walkers", 0), ["not-shown", "jim", "ann", "unnamed"], "no value yet, or one alone, may be left out");
    one_step(&mut h, rex, "walkers", objects(&made, &[jim]), |h| pick(h, &made, "walkers", 0, "jim"));
    let was = revision(h.state());
    press(&mut h, &add);
    assert!(focused(&h, &walker(1)) && revision(h.state()) == was, "its list opens and nothing is written yet");
    assert_eq!(listed(&h, &made, "walkers", 1), ["ann", "unnamed"], "jim walks rex already");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!ids(&h).contains(&walker(1)) && ids(&h).contains(&add), "given up");
    for (place, object, after) in [(1, "ann", vec![jim, ann]), (2, "unnamed", vec![jim, ann, unnamed])] {
        one_step(&mut h, rex, "walkers", objects(&made, &after), |h| {
            press(h, &add);
            pick(h, &made, "walkers", place, object);
        });
    }
    press(&mut h, &add);
    assert!(painted(&h).iter().any(|t| t == "Every instance of Person is a value here already."), "{:?}", painted(&h));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    one_step(&mut h, rex, "walkers", objects(&made, &[jim, unnamed]), |h| press(h, &format!("{}.remove", walker(1))));
    press(&mut h, &walker(0));
    assert_eq!(listed(&h, &made, "walkers", 0), ["jim", "ann"], "its own object and those at no place");
    one_step(&mut h, rex, "walkers", objects(&made, &[ann, unnamed]), |h| pick(h, &made, "walkers", 0, "ann"));
    assert!(h.query_by_label("walkers, value 2: : Person").is_some(), "each box says which value it is");
    for place in 0..2 {
        press(&mut h, &if place == 0 { at(&made, "callers", "value.0") } else { at(&made, "callers", "add") });
        let rows = listed(&h, &made, "callers", place);
        assert_eq!(rows[usize::from(place == 0)..], ["jim", "ann", "unnamed"], "{place}");
        pick(&mut h, &made, "callers", place, "jim");
    }
    assert_eq!(values(&mut h, rex, "callers"), objects(&made, &[jim, jim]));
}

#[test]
fn a_type_without_an_object_says_so_in_place_of_the_rows() {
    let (tc, made) = family();
    let mut h = panel(tc);
    let vet = at(&made, "vet", "value.0");
    press(&mut h, &vet);
    assert!(painted(&h).iter().any(|t| t == "No object is an instance of Vet yet."), "{:?}", painted(&h));
    assert!(listed(&h, &made, "vet", 0).is_empty());
    let field = |h: &Panel| h.state().registry.entries().iter().any(|e| e.id.starts_with(&vet) && e.kind == "field");
    assert!(!field(&h));
    let was = revision(h.state());
    types(&mut h, "jim");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!field(&h) && revision(h.state()) == was);
}

/// An older build wrote such a text. Replace… changes nothing until an object is picked.
#[test]
fn a_text_left_where_an_object_belongs_is_replaced_from_the_list() {
    let (mut tc, made) = family();
    let rex = made["rex"];
    filed(&mut tc, 0xa0, |st| {
        let (o, owner) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["owner"]).unwrap());
        let text = told(st, archforge_uml::OPAQUE_EXPRESSION, archforge_uml::opaque_expression::BODY, "jim");
        slot(st, o, owner, text);
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let (kept, replace) = (json!([{ "kind": "OpaqueExpression", "text": "jim" }]), at(&made, "owner", "replace"));
    assert!(h.query_by_label("owner : Person: read only, OpaqueExpression · jim").is_some());
    assert!(!ids(&h).contains(&at(&made, "owner", "value.0")), "no box");
    press(&mut h, &replace);
    assert_eq!(listed(&h, &made, "owner", 0), ["jim", "ann", "unnamed"], "nothing is cleared here");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(ids(&h).contains(&replace));
    assert_eq!(values(&mut h, rex, "owner"), kept);
    one_step(&mut h, rex, "owner", objects(&made, &[("jim", "jim")]), |h| {
        press(h, &replace);
        pick(h, &made, "owner", 0, "jim");
    });
}

/// As the selection moves to an object with the same attribute, and as the value itself goes.
#[test]
fn a_list_left_open_shuts_as_its_value_is_no_longer_shown() {
    let (tc, made) = family();
    let (rex, tess) = (made["rex"], made["tess"]);
    let mut h = panel(tc);
    press(&mut h, &at(&made, "owner", "value.0"));
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    let was = revision(h.state());
    select(h.state_mut(), &tess.to_string());
    h.run();
    assert!(listed(&h, &made, "owner", 0).is_empty() && h.state().panels.menu.is_none(), "shut");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((values(&mut h, tess, "owner"), values(&mut h, rex, "owner"), revision(h.state())), (Json::Null, Json::Null, was));
    run(h.state_mut(), "uml.slot.set", json!({ "object": tess.to_string(), "feature": "walkers", "values": ["jim"] })).unwrap();
    h.run();
    press(&mut h, &at(&made, "walkers", "add"));
    assert!(h.state().panels.menu.is_some());
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(h.state().panels.menu, None, "there is no place for one more");
}

/// The row the arrows reach is always whole in sight, and the list opens at the object the value is.
#[test]
fn a_long_list_scrolls_to_the_row_reached() {
    let (mut tc, made) = family();
    let (rex, family, person) = (made["rex"], made["Family"].to_string(), made["Person"].to_string());
    let mut many = Vec::new();
    for n in 0..60 {
        let params = json!({ "package": family, "name": format!("p{n:02}"), "classifiers": [person] });
        many.push(run(&mut tc, "uml.object.add", params).unwrap()["id"].as_str().unwrap().to_string());
    }
    select(&mut tc, &rex.to_string());
    let mut h = properties(tc, Appearance::Light, egui::vec2(900.0, 600.0));
    let owner = at(&made, "owner", "value.0");
    let whole = |h: &Panel, n: usize| {
        let row = rect_of(h, &format!("{owner}.{}", many[n]));
        assert!(row.height() > 29.0 && row.bottom() < 592.0 && row.top() > rect_of(h, &format!("{owner}.filter")).bottom(), "p{n}: {row:?}");
    };
    press(&mut h, &owner);
    assert!(!ids(&h).contains(&format!("{owner}.{}", many[40])), "out of sight");
    for _ in ["not shown", "jim", "ann", "the one without a name"] {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    }
    for n in 0..40 {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        whole(&h, n);
    }
    one_step(&mut h, rex, "owner", json!([{ "id": many[39], "name": "p39" }]), |h| key(h, egui::Key::Enter, egui::Modifiers::NONE));
    press(&mut h, &owner);
    whole(&h, 39);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    whole(&h, 40);
    // The wheel takes the row out of sight: a screen reader is told of no row, and Enter still picks it.
    let told = |h: &Panel| {
        use egui_kittest::kittest::NodeT as _;
        let field = archforge_shell_api::widgets::egui_id(&owner).accesskit_id();
        h.root().children_recursive().any(|n| n.accesskit_node().locate().0 == field && n.accesskit_node().data().active_descendant().is_some())
    };
    assert!(told(&h), "in sight");
    let over = rect_of(&h, &format!("{owner}.{}", many[40])).center();
    for _ in 0..40 {
        h.event(egui::Event::PointerMoved(over));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, 200.0),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run();
    }
    assert!(!ids(&h).contains(&format!("{owner}.{}", many[40])) && !told(&h), "out of sight");
    one_step(&mut h, rex, "owner", json!([{ "id": many[40], "name": "p40" }]), |h| key(h, egui::Key::Enter, egui::Modifiers::NONE));
}

#[test]
fn a_screen_reader_hears_the_box_and_the_row_reached() {
    let (tc, made) = family();
    let mut h = panel(tc);
    let state = |h: &Panel| {
        let node = h.get_by_label("owner: not shown");
        let node = node.accesskit_node();
        (node.role(), node.data().is_expanded(), node.data().active_descendant())
    };
    assert_eq!(state(&h), (egui::accesskit::Role::Button, Some(false), None));
    press(&mut h, &at(&made, "owner", "value.0"));
    types(&mut h, "ann");
    let ann = h.get_by_label("ann : Employee").accesskit_node().data().is_selected();
    assert_eq!(ann, None, "reached, it is not the value yet");
    let (role, open, reached) = state(&h);
    assert_eq!((role, open), (egui::accesskit::Role::Button, Some(true)));
    let row = archforge_shell_api::panels::menu_row_id(&at(&made, "owner", "value.0"), (&made["ann"].to_string(), ""), 0);
    assert_eq!(reached, Some(row.accesskit_id()));
}

#[test]
fn a_version_shown_opens_no_list() {
    let (mut tc, made) = family();
    tc.looking_only = true;
    let mut h = panel(tc);
    let (owner, was) = (at(&made, "owner", "value.0"), revision(h.state()));
    press(&mut h, &owner);
    assert!(listed(&h, &made, "owner", 0).is_empty() && h.state().panels.menu.is_none());
    types(&mut h, "jim");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(revision(h.state()), was);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Fate {
    Removed,
    Renamed,
    /// Removed, another of its name and its class made in its package.
    Replaced,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    Pointer,
    Keyboard,
}

pub(super) fn run_as_agent(h: &mut Panel, cmd: &str, params: Json) -> String {
    let out = h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd} {params}: {e:?}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// Has jim of [`family`] meet `fate` at an agent's hands, rex staying selected; gives the id of the object
/// read as jim was, or jim's own.
fn meets(h: &mut Panel, made: &BTreeMap<&str, Uuid>, fate: Fate) -> String {
    let jim = made["jim"].to_string();
    if fate == Fate::Renamed {
        run_as_agent(h, "uml.object.rename", json!({ "object": jim, "name": "zed" }));
        return jim;
    }
    run_as_agent(h, "element.remove", json!({ "ids": [jim] }));
    if fate == Fate::Removed {
        return jim;
    }
    let other = run_as_agent(
        h,
        "uml.object.add",
        json!({ "package": made["Family"].to_string(), "name": "jim", "classifiers": [made["Person"].to_string()] }),
    );
    run_as_agent(h, "view.select", json!({ "ids": [made["rex"].to_string()] }));
    other
}

/// One frame only: egui takes a press held longer than `max_click_duration` for no click.
fn button(h: &mut Panel, pos: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerMoved(pos));
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
}

/// Where an agent removes jim as his row is pressed or reached, nothing is picked, also where another jim of
/// the same class stands in his row by then. Renamed, he is still the one picked, unless what was typed finds
/// him no more. The list stays open for another choice.
#[test]
fn a_row_picks_the_object_it_was_chosen_for_or_none() {
    for fate in [Fate::Removed, Fate::Renamed, Fate::Replaced] {
        for way in ["pointer", "arrows", "typed", "screen reader"] {
            let (tc, made) = family();
            let rex = made["rex"];
            let mut h = panel(tc);
            let owner = at(&made, "owner", "value.0");
            press(&mut h, &owner);
            let row = format!("{owner}.{}", made["jim"]);
            let on = rect_of(&h, &row).center();
            let target_node = h.get_by_label("jim : Person").accesskit_node().locate().0;
            match way {
                "pointer" => button(&mut h, on, true),
                "arrows" => (0..2).for_each(|_| key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE)),
                "typed" => types(&mut h, "jim"),
                _ => {}
            }
            let other = meets(&mut h, &made, fate);
            let was = revision(h.state());
            match way {
                "pointer" => button(&mut h, on, false),
                "screen reader" => {
                    let (action, target_tree) = (egui::accesskit::Action::Click, egui::accesskit::TreeId::ROOT);
                    let click = egui::accesskit::ActionRequest { action, target_tree, target_node, data: None };
                    h.input_mut().events.push(egui::Event::AccessKitActionRequest(click));
                    h.run_steps(1);
                }
                _ => key(&mut h, egui::Key::Enter, egui::Modifiers::NONE),
            }
            h.run();
            let said = h.state().panels.notice.clone();
            if fate == Fate::Renamed && way != "typed" {
                assert_eq!(values(&mut h, rex, "owner"), objects(&made, &[("jim", "zed")]), "{way}");
                assert_eq!(said, None, "{way}");
                continue;
            }
            assert_eq!((values(&mut h, rex, "owner"), revision(h.state())), (Json::Null, was), "{fate:?}, {way}");
            assert!(h.state().panels.menu.is_some(), "{fate:?}, {way}: open");
            // A screen reader's click on a row that went is on nothing the panel draws.
            assert_eq!(said, (way != "screen reader").then(|| crate::uml_slots::MEANWHILE.to_string()), "{fate:?}, {way}");
            if fate == Fate::Replaced {
                types(&mut h, if way == "typed" { "" } else { "jim" });
                press(&mut h, &format!("{owner}.{other}"));
                assert_eq!(values(&mut h, rex, "owner"), json!([{ "id": other, "name": "jim" }]), "{way}: chosen again");
            }
        }
    }
}

/// Also where the other object reads as the first did. A new name for the object there is no change.
#[test]
fn a_list_over_values_that_changed_closes_and_picks_nothing() {
    for (feature, part, place) in [("owner", "value.0", 0), ("walkers", "value.0", 0), ("walkers", "add", 2)] {
        for fate in [Fate::Removed, Fate::Renamed, Fate::Replaced] {
            for by in [By::Pointer, By::Keyboard] {
                let (tc, made) = family();
                let rex = made["rex"];
                let mut h = panel(tc);
                let ann = made["ann"].to_string();
                let with = |jim: &str| if feature == "owner" { json!([jim]) } else { json!([jim, ann]) };
                agent(&mut h, rex, feature, with(&made["jim"].to_string()));
                h.run();
                press(&mut h, &at(&made, feature, part));
                let row = format!("{}.{}", at(&made, feature, &format!("value.{place}")), made["unnamed"]);
                let on = rect_of(&h, &row).center();
                match by {
                    By::Pointer => button(&mut h, on, true),
                    By::Keyboard => {
                        types(&mut h, ": person");
                        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
                    }
                }
                let other = meets(&mut h, &made, fate);
                if fate == Fate::Replaced {
                    agent(&mut h, rex, feature, with(&other));
                }
                let after = values(&mut h, rex, feature);
                match by {
                    By::Pointer => button(&mut h, on, false),
                    By::Keyboard => key(&mut h, egui::Key::Enter, egui::Modifiers::NONE),
                }
                h.run();
                let case = format!("{feature} {part}, {fate:?}, {by:?}");
                let said = h.state().panels.notice.clone();
                assert_eq!(h.state().panels.menu, None, "{case}");
                if fate == Fate::Renamed {
                    assert!(values(&mut h, rex, feature).to_string().contains(&made["unnamed"].to_string()), "{case}");
                    assert_eq!(said, None, "{case}");
                } else {
                    assert_eq!((values(&mut h, rex, feature), said), (after, Some(crate::uml_slots::MEANWHILE.to_string())), "{case}");
                }
            }
        }
    }
}

/// Also where another object that reads as it did takes its place. A new name for it is no change.
#[test]
fn a_control_acts_on_the_object_it_was_chosen_over_or_not_at_all() {
    let parts =
        [("owner", "value.0"), ("owner", "null"), ("owner", "clear"), ("walkers", "value.0.remove"), ("walkers", "add"), ("walkers", "clear")];
    for (feature, part) in parts {
        for fate in [Fate::Removed, Fate::Renamed, Fate::Replaced] {
            for by in [By::Pointer, By::Keyboard] {
                let (tc, made) = family();
                let rex = made["rex"];
                let mut h = panel(tc);
                let ann = made["ann"].to_string();
                let with = |jim: &str| if feature == "owner" { json!([jim]) } else { json!([jim, ann]) };
                agent(&mut h, rex, feature, with(&made["jim"].to_string()));
                h.run();
                let control = at(&made, feature, part);
                let on = rect_of(&h, &control).center();
                match by {
                    By::Pointer => button(&mut h, on, true),
                    By::Keyboard => focus(&mut h, &control),
                }
                let other = meets(&mut h, &made, fate);
                if fate == Fate::Replaced {
                    agent(&mut h, rex, feature, with(&other));
                }
                let after = values(&mut h, rex, feature);
                match by {
                    By::Pointer => button(&mut h, on, false),
                    By::Keyboard => key(&mut h, egui::Key::Enter, egui::Modifiers::NONE),
                }
                h.run();
                let case = format!("{feature} {part}, {fate:?}, {by:?}");
                let acts = fate == Fate::Renamed;
                let opens = h.state().panels.menu.is_some();
                assert_eq!(opens || values(&mut h, rex, feature) != after, acts, "{case}");
                assert_eq!(opens, acts && ["value.0", "add"].contains(&part), "{case}");
                // Clear over a value that went with its object finds nothing left to clear.
                let cleared_already = (fate, feature, part) == (Fate::Removed, "owner", "clear");
                let says_so = !acts && by == By::Pointer && !cleared_already;
                assert_eq!(h.state().panels.notice, says_so.then(|| crate::uml_slots::MEANWHILE.to_string()), "{case}");
            }
        }
    }
}

/// An Enter that comes in one frame with the text that filters picks none of the rows it leaves.
#[test]
fn enter_picks_a_row_once_it_is_drawn() {
    let (tc, made) = family();
    let rex = made["rex"];
    let mut h = panel(tc);
    press(&mut h, &at(&made, "owner", "value.0"));
    let enter = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
    h.input_mut().events.extend([egui::Event::Text("ann".into()), enter(true), enter(false)]);
    h.run();
    assert_eq!((values(&mut h, rex, "owner"), listed(&h, &made, "owner", 0)), (Json::Null, vec!["ann".to_string()]));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(values(&mut h, rex, "owner"), objects(&made, &[("ann", "ann")]));
}

#[test]
fn a_long_text_left_where_an_object_belongs_is_locked_and_cut() {
    let (mut tc, made) = family();
    let rex = made["rex"];
    let most = archforge_uml::values::MAX_TEXT;
    filed(&mut tc, 0xa0, |st| {
        let (o, owner) = (st.by_uuid(rex).unwrap(), st.by_uuid(made["owner"]).unwrap());
        let text = told(st, archforge_uml::LITERAL_STRING, archforge_uml::literal_string::VALUE, &"x".repeat(most + 1));
        slot(st, o, owner, text);
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let whole = format!("LiteralString · {}", "x".repeat(most));
    let shown = whole.chars().take(most).collect::<String>();
    assert!(h.query_by_label(&format!("owner : Person: read only, {shown}")).is_some());
    press(&mut h, &at(&made, "owner", "replace"));
    pick(&mut h, &made, "owner", 0, "jim");
    assert_eq!(values(&mut h, rex, "owner"), objects(&made, &[("jim", "jim")]));
}

/// The keyboard is not on the box that took the field's place.
#[test]
fn what_is_typed_as_its_attribute_takes_objects_is_said() {
    let (mut tc, made) = family();
    let rex = made["rex"];
    run(&mut tc, "uml.attribute.add", json!({ "class": made["Dog"].to_string(), "name": "note", "type": "String" })).unwrap();
    let mut made = made;
    let note = run(&mut tc, "uml.slot.list", json!({ "object": rex.to_string() })).unwrap()["features"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["name"] == "note"))
        .and_then(|r| Uuid::parse(r["id"].as_str().unwrap()))
        .unwrap();
    made.insert("note", note);
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let field = at(&made, "note", "value.0");
    retype(&mut h, &field, "jim");
    run_as_agent(&mut h, "uml.attribute.set", json!({ "attribute": note.to_string(), "type": made["Person"].to_string() }));
    h.run();
    assert_eq!(h.state().panels.notice.as_deref(), Some("The attribute changed while you typed, so “jim” was not written."));
    assert!(!focused(&h, &field) && h.query_by_label("note: not shown").is_some());
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((values(&mut h, rex, "note"), h.state().panels.menu), (Json::Null, None));
}

/// Adds to Zoo the data type Address with street and city, and Dog's `name` of it, as `multiplicity`
/// says; gives the ids of the attribute and the fields (AR-949).
fn addresses(tc: &mut TestContext, made: &BTreeMap<&str, Uuid>, name: &str, multiplicity: &str) -> (Uuid, Uuid, Uuid) {
    let id = |out: Json| Uuid::parse(out["id"].as_str().unwrap()).unwrap();
    let address = id(run(tc, "uml.data-type.add", json!({ "package": made["Zoo"].to_string(), "name": format!("{name}Address") })).unwrap());
    let field = |tc: &mut TestContext, name: &str| {
        id(run(tc, "uml.attribute.add", json!({ "class": address.to_string(), "name": name, "type": "String" })).unwrap())
    };
    let (street, city) = (field(tc, "street"), field(tc, "city"));
    let params = json!({ "class": made["Dog"].to_string(), "name": name, "type": address.to_string(), "multiplicity": multiplicity });
    (id(run(tc, "uml.attribute.add", params).unwrap()), street, city)
}

/// The data value of an attribute a data type types (AR-949) is filled field by field under its line:
/// `Add value` gives it one with no field set, each field is then given as any value is, in one undo
/// step, the data value keeping its id, and emptied it has the field no more. Each field's line says
/// whose it is, `home, street`.
#[test]
fn a_data_value_is_filled_field_by_field_under_its_attributes_line() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let (home, street, city) = addresses(&mut tc, &made, "home", "0..1");
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let add = format!("{SLOT_ID}.{home}.add");
    let was = revision(h.state());
    press(&mut h, &add);
    assert_eq!(revision(h.state()), was + 1, "one step");
    let held = values(&mut h, rex, "home");
    assert_eq!(held[0]["fields"], json!({}), "{held}");
    let n = held[0]["id"].as_str().unwrap().to_string();
    assert!(!ids(&h).contains(&add), "a value of one is added once");
    let field = |f: Uuid| format!("{SLOT_ID}.{n}.{f}.value.0");
    let after = |fields: Json| json!([{ "id": n, "fields": fields }]);
    one_step(&mut h, rex, "home", after(json!({ "street": ["Crown Street 14"] })), |h| enter(h, &field(street), "Crown Street 14"));
    one_step(&mut h, rex, "home", after(json!({ "street": ["Crown Street 14"], "city": ["Springfield"] })), |h| {
        enter(h, &field(city), "Springfield")
    });
    for said in ["home : homeAddress: (street = \"Crown Street 14\", city = \"Springfield\")", "home, street: \"Crown Street 14\""] {
        assert!(h.query_by_label(said).is_some(), "{said}");
    }
    one_step(&mut h, rex, "home", after(json!({ "city": ["Springfield"] })), |h| enter(h, &field(street), ""));
    one_step(&mut h, rex, "home", Json::Null, |h| press(h, &format!("{SLOT_ID}.{home}.clear")));
}

/// An attribute that takes several data values lists each under `Value n`, with what takes it away,
/// and `Add value` under the last (AR-949).
#[test]
fn several_data_values_are_each_listed_and_taken_away_alone() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let (homes, street, _) = addresses(&mut tc, &made, "homes", "0..*");
    let given = json!([{ "fields": { "street": "North" } }, { "fields": { "street": "South" } }]);
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "homes", "values": given })).unwrap();
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let held = values(&mut h, rex, "homes");
    let n: Vec<String> = (0..2).map(|i| held[i]["id"].as_str().unwrap().to_string()).collect();
    for place in 0..2 {
        assert!(ids(&h).contains(&format!("{SLOT_ID}.{}.{street}.value.0", n[place])), "{place}");
    }
    assert!(painted(&h).iter().any(|t| t == "Value 2"), "{:?}", painted(&h));
    assert!(ids(&h).contains(&format!("{SLOT_ID}.{homes}.add")));
    one_step(&mut h, rex, "homes", json!([{ "id": n[1], "fields": { "street": ["South"] } }]), |h| {
        press(h, &format!("{SLOT_ID}.{homes}.value.0.remove"))
    });
}

/// A data value is never given again as text, so writing the others never changes it, whatever text it
/// would read as (`archforge_uml::slots::converts`): with the first of homes named `north`, as a file may
/// name one, taking the second away goes through, the first kept by its id, and nothing is refused (AR-949).
#[test]
fn a_named_data_value_stays_while_another_is_taken_away() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let (homes, _, _) = addresses(&mut tc, &made, "homes", "0..*");
    let given = json!([{ "fields": { "street": "North" } }, { "fields": { "street": "South" } }]);
    let out = run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "homes", "values": given })).unwrap();
    let north = Uuid::parse(out["values"][0]["id"].as_str().unwrap()).unwrap();
    filed(&mut tc, 0xc4, |st| {
        let n = st.by_uuid(north).unwrap();
        let name = st.universe().info(st.class_of(n).unwrap()).and_then(|i| i.name_prop).unwrap();
        st.set(n, name, Value::str("north")).unwrap();
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let first = values(&mut h, rex, "homes")[0].clone();
    assert_eq!(first["id"], json!(north.to_string()));
    one_step(&mut h, rex, "homes", json!([first]), |h| press(h, &format!("{SLOT_ID}.{homes}.value.1.remove")));
}

/// A circle of data values, a data value whose field `next` names itself, which no command makes, opens
/// as a file holds it, and Properties draw it so many data values deep and no further (AR-949).
#[test]
fn a_data_value_that_names_itself_opens_and_is_drawn_so_deep() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let id = |out: Json| Uuid::parse(out["id"].as_str().unwrap()).unwrap();
    let place = id(run(&mut tc, "uml.data-type.add", json!({ "package": made["Zoo"].to_string(), "name": "Place" })).unwrap());
    let attribute = |tc: &mut TestContext, class: Uuid, name: &str, ty: &str| {
        let params = json!({ "class": class.to_string(), "name": name, "type": ty, "multiplicity": "0..1" });
        id(run(tc, "uml.attribute.add", params).unwrap())
    };
    attribute(&mut tc, place, "street", "String");
    let next = attribute(&mut tc, place, "next", &place.to_string());
    attribute(&mut tc, made["Dog"], "home", &place.to_string());
    let given = json!([{ "fields": { "street": "North" } }]);
    let out = run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "home", "values": given })).unwrap();
    let north = Uuid::parse(out["values"][0]["id"].as_str().unwrap()).unwrap();
    filed(&mut tc, 0xc6, |st| {
        let (n, next) = (st.by_uuid(north).unwrap(), st.by_uuid(next).unwrap());
        let s = st.create(archforge_uml::SLOT).unwrap();
        st.set(s, archforge_uml::slot::DEFINING_FEATURE, Value::Ref(next)).unwrap();
        st.push(n, archforge_uml::instance_specification::SLOT, Value::Ref(s)).unwrap();
        let v = st.create(archforge_uml::INSTANCE_VALUE).unwrap();
        st.set(v, archforge_uml::instance_value::INSTANCE, Value::Ref(n)).unwrap();
        st.push(s, archforge_uml::slot::VALUE, Value::Ref(v)).unwrap();
    });
    select(&mut tc, &rex.to_string());
    let h = panel(tc);
    let drawn = painted(&h).iter().filter(|t| t.contains("North")).count();
    assert!((2..10).contains(&drawn), "drawn some data values deep, no further: {:?}", painted(&h));
}

/// A slot without a value, as a file may hold one, is a data value's line only where a data type with
/// attributes types the attribute (AR-949): an Integer's has its empty field and says it has no value,
/// and an Address's has `Add value`, which gives it one.
#[test]
fn an_empty_slot_is_a_data_values_line_only_for_a_data_type() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let (home, _, _) = addresses(&mut tc, &made, "home", "0..1");
    filed(&mut tc, 0xc0, |st| {
        let o = st.by_uuid(rex).unwrap();
        for feature in [made["age"], home] {
            let s = st.create(archforge_uml::SLOT).unwrap();
            st.set(s, archforge_uml::slot::DEFINING_FEATURE, Value::Ref(st.by_uuid(feature).unwrap())).unwrap();
            st.push(o, archforge_uml::instance_specification::SLOT, Value::Ref(s)).unwrap();
        }
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let shown = ids(&h);
    assert!(shown.contains(&at(&made, "age", "value.0")) && !shown.contains(&at(&made, "age", "add")), "age has its field alone");
    for said in ["age : Integer: No value", "home : homeAddress: No value"] {
        assert!(h.query_by_label(said).is_some(), "{said}");
    }
    let was = revision(h.state());
    press(&mut h, &format!("{SLOT_ID}.{home}.add"));
    assert_eq!((revision(h.state()), h.state().panels.notice.clone()), (was + 1, None), "one step, nothing refused");
    assert_eq!(values(&mut h, rex, "home")[0]["fields"], json!({}));
}

/// `Add value` adds one data value and leaves those held as they are, a field among them that no text
/// gives back, as a file may hold an expression (AR-949).
#[test]
fn add_value_keeps_the_data_values_held_whatever_their_fields_hold() {
    let (mut tc, made) = zoo();
    let rex = made["rex"];
    let (homes, _, city) = addresses(&mut tc, &made, "homes", "0..*");
    run(&mut tc, "uml.slot.set", json!({ "object": rex.to_string(), "feature": "homes", "values": [{ "fields": { "street": "A" } }] })).unwrap();
    let listed = run(&mut tc, "uml.slot.list", json!({ "object": rex.to_string() })).unwrap();
    let held = listed["features"].as_array().unwrap().iter().find(|f| f["name"] == "homes").unwrap()["values"][0]["id"].as_str().unwrap().to_string();
    filed(&mut tc, 0xd0, |st| {
        let sum = told(st, archforge_uml::EXPRESSION, archforge_uml::expression::SYMBOL, "sum");
        slot(st, st.by_uuid(Uuid::parse(&held).unwrap()).unwrap(), st.by_uuid(city).unwrap(), sum);
    });
    select(&mut tc, &rex.to_string());
    let mut h = panel(tc);
    let before = values(&mut h, rex, "homes");
    assert_eq!(before[0]["fields"]["city"], json!([{ "kind": "Expression", "text": "sum" }]), "{before}");
    let was = revision(h.state());
    press(&mut h, &format!("{SLOT_ID}.{homes}.add"));
    assert_eq!((revision(h.state()), h.state().panels.notice.clone()), (was + 1, None), "one step, nothing refused");
    let after = values(&mut h, rex, "homes");
    assert_eq!(after[0], before[0], "the value held is kept whole, its id and fields");
    assert_eq!(after[1]["fields"], json!({}), "{after}");
    assert_eq!(after.as_array().map(Vec::len), Some(2));
}

/// A link object of Pair, an association class whose two ends are Person's with no role and take many
/// each, lists its ends as its link's panel lists them, `Person, 1 of 2` and `Person, 2 of 2`, and each
/// as one object picked, never a list added to: an end takes one object whatever its multiplicity,
/// which counts the links at an object (AR-946).
#[test]
fn a_link_objects_ends_are_told_apart_and_each_takes_one_object() {
    let (mut tc, made) = family();
    let person = made["Person"].to_string();
    let out = run(&mut tc, "uml.association-class.add", json!({ "from": person, "to": person, "name": "Pair" })).unwrap();
    let pair = out["id"].as_str().unwrap().to_string();
    for end in [0, 1] {
        run(&mut tc, "uml.association.set-end", json!({ "association": pair, "end": end, "multiplicity": "*" })).unwrap();
    }
    let ends = json!([made["jim"].to_string(), made["ann"].to_string()]);
    let link = run(&mut tc, "uml.link.add", json!({ "association": pair, "ends": ends })).unwrap()["id"].as_str().unwrap().to_string();
    select(&mut tc, &link);
    let h = panel(tc);
    let st = h.state().session.as_ref().unwrap().doc();
    let pair = st.by_uuid(Uuid::parse(&pair).unwrap()).unwrap();
    let shown = painted(&h);
    for (end, label) in archforge_uml::nary::ends(st, pair).into_iter().zip(["Person, 1 of 2", "Person, 2 of 2"]) {
        assert!(shown.iter().any(|t| t == label), "{label}: {shown:?}");
        let line = format!("{SLOT_ID}.{}", st.uuid(end).unwrap());
        let parts: Vec<String> = ids(&h).into_iter().filter(|id| id.starts_with(&format!("{line}."))).collect();
        assert!(parts.contains(&format!("{line}.value.0")), "{label}: its object picked: {parts:?}");
        assert!(!parts.iter().any(|id| id.ends_with(".add") || id.ends_with(".remove")), "{label}: never added to: {parts:?}");
    }
}
