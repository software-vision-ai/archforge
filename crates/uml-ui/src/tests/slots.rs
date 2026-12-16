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

type Panel = Harness<'static, TestContext>;

/// The model the lines are drawn for. In Zoo: the enumeration Status (Active, Retired); the class
/// Being (alive : Boolean); Dog specializing it, with name : String, age : Integer, status : Status,
/// tags : String `[0..*]`, risk : Integer and mood : Status; Old (chip : String), no classifier of an
/// object. rex and tess are objects of Dog, rex placed on the diagram Pets and tess not. As a file
/// may give them, rex has a read-only Expression for risk and an OpaqueExpression in OCL for mood,
/// and a slot left over for chip. Gives the context with rex selected, and the ids by name.
fn zoo() -> (TestContext, BTreeMap<&'static str, Uuid>) {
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
fn filed(tc: &mut TestContext, seed: u8, change: impl FnOnce(&mut Store)) {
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
fn slot(st: &mut Store, object: Obj, feature: Obj, value: Obj) {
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
fn press(h: &mut Panel, id: &str) {
    let centre = rect_of(h, id).center();
    click(h, centre);
}

/// Types `text` over the field `id` and presses Enter.
fn enter(h: &mut Panel, id: &str, text: &str) {
    retype(h, id, text);
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
}

/// The values `object` has for `feature` as `uml.slot.list` gives them, null for no slot.
fn values(h: &mut Panel, object: Uuid, feature: &str) -> Json {
    let listed = run(h.state_mut(), "uml.slot.list", json!({ "object": object.to_string() })).unwrap();
    let row = listed["features"].as_array().unwrap().iter().find(|f| f["name"] == feature).cloned();
    row.unwrap_or_else(|| panic!("no attribute {feature}"))["values"].clone()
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

/// The model the lists of objects are drawn for. In Family: the interface Keeper, the class Person
/// that realizes it, Employee specializing Person, Vet, which has no object, and Dog with owner :
/// Person, keeper : Keeper, vet : Vet, walkers : Person `[0..*]` and callers : Person `[0..*]` that
/// may repeat; rex and tess of Dog; jim of Person, ann of Employee and one of Person without a name.
/// Gives the context with rex selected, and the ids by name, the one without a name under `unnamed`.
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

/// Adds what `cmd` makes of `params` to `made` under `key`; gives its id.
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

/// Presses the row of `object` in the open list of `feature`'s value at `place`.
fn pick(h: &mut Panel, made: &BTreeMap<&str, Uuid>, feature: &str, place: usize, object: &str) {
    press(h, &format!("{}.{}", at(made, feature, &format!("value.{place}")), made[object]));
}

/// Types `text` where the keyboard is, as the keys give it: a space is a press of Space too.
fn types(h: &mut Panel, text: &str) {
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

/// A box opens a list of the objects its attribute takes and no other, in the order Models lists
/// them, each by its header: the type's own, a specializing class's, and for an interface those of a
/// class that realizes it. No text on screen holds an id.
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

/// Picking an object is one undo step, by its id; picking the one already there is none, and the list
/// opens with that one ticked; `not shown` clears the slot, and null gives way to a pick. The box
/// shows the object by its name, or its header when it has none.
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

/// Objects that read alike say what tells them apart: the package that holds each, and which of them
/// it is where one package holds several. The one picked is the one written, and the box and the list
/// know it from its namesake.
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

/// What is typed while the list is open leaves the rows that hold it in any part of their text, a
/// space among it, and Backspace takes it back; Enter picks the row reached, the first left as it is
/// typed, and the arrows walk them. Escape, Tab and a press elsewhere shut the list and write nothing.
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
    // Opened by the keyboard, at the object it is: one up is jim, and its Enter picks nothing yet.
    key(&mut h, egui::Key::Enter, none);
    assert_eq!(listed(&h, &made, "owner", 0).len(), 4, "Enter opens it");
    one_step(&mut h, rex, "owner", objects(&made, &[("jim", "jim")]), |h| {
        key(h, egui::Key::ArrowUp, none);
        key(h, egui::Key::Enter, none);
    });
}

/// Several objects have a box each: one more is picked from the list Add value opens, one is changed
/// or removed, and the others stay, in their places. An attribute that has each once leaves out of a
/// box's list the objects at its other places; one that may repeat leaves out none.
#[test]
fn several_objects_have_a_box_each_and_one_is_offered_once_where_it_may_not_repeat() {
    let (tc, made) = family();
    let rex = made["rex"];
    let mut h = panel(tc);
    let (jim, ann, unnamed) = (("jim", "jim"), ("ann", "ann"), ("unnamed", ": Person"));
    let (walker, add) = (|i: usize| at(&made, "walkers", &format!("value.{i}")), at(&made, "walkers", "add"));
    assert!(!ids(&h).contains(&add), "its first value has the line's own box");
    press(&mut h, &walker(0));
    assert_eq!(listed(&h, &made, "walkers", 0), ["jim", "ann", "unnamed"], "nothing is cleared by a row here");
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
        assert_eq!(listed(&h, &made, "callers", place), ["jim", "ann", "unnamed"], "{place}");
        pick(&mut h, &made, "callers", place, "jim");
    }
    assert_eq!(values(&mut h, rex, "callers"), objects(&made, &[jim, jim]));
}

/// With no object to pick the list says so, naming the type, and offers no row and no field.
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

/// Text an older build left where an object belongs is only read, and Replace… opens the list, which
/// changes nothing until an object is picked.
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

/// A list open as the selection moves on shuts, so no row of it and no key picks for the object shown
/// next, which has the same attribute. One open for a value that goes shuts too.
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

/// A list longer than the window scrolls under the line of its filter: the row the arrows reach is
/// always whole in sight, and it opens at the object the value is.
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
    // not shown, jim, ann and the one without a name come first.
    for down in 1..=44 {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        if down > 4 {
            whole(&h, down - 5);
        }
    }
    one_step(&mut h, rex, "owner", json!([{ "id": many[39], "name": "p39" }]), |h| key(h, egui::Key::Enter, egui::Modifiers::NONE));
    press(&mut h, &owner);
    whole(&h, 39);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    whole(&h, 40);
}

/// A screen reader hears the attribute, its value and that the box opens a list, whether it is open,
/// and the row the keys reached, each row by the whole of its text.
#[test]
fn a_screen_reader_hears_the_box_and_the_row_reached() {
    let (tc, made) = family();
    let mut h = panel(tc);
    let state = |h: &Panel| {
        let node = h.get_by_label("owner: not shown");
        let node = node.accesskit_node();
        (node.role(), node.data().is_expanded(), node.data().active_descendant())
    };
    assert_eq!(state(&h), (egui::accesskit::Role::ComboBox, Some(false), None));
    press(&mut h, &at(&made, "owner", "value.0"));
    types(&mut h, "ann");
    let ann = h.get_by_label("ann : Employee").accesskit_node().data().is_selected();
    assert_eq!(ann, None, "reached, it is not the value yet");
    let (role, open, reached) = state(&h);
    assert_eq!((role, open), (egui::accesskit::Role::ComboBox, Some(true)));
    assert_eq!(reached, Some(archforge_shell_api::panels::menu_row_id(&at(&made, "owner", "value.0"), ("ann : Employee", ""), 0).accesskit_id()));
}

/// A version shown opens no list and changes nothing.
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
