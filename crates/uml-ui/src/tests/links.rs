//! A link's Properties (AR-966): what it is of, its association, and its ends, each moved onto
//! another object by its list.

use std::collections::BTreeMap;

use archforge_mof::{Uuid, Value};
use archforge_shell_api::testing::TestContext;
use archforge_uml::{instance_specification, links, nary, slot, typed_element};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use serde_json::{Value as Json, json};

use super::slots::{Panel, filed, press, run_as_agent, types};
use super::{Appearance, NotationUi as _, UmlUi, key, links_model, painted, properties, revision, run, select, set_language};
use crate::uml_links::{ASSOCIATION_ID, END_ID};
use crate::uml_slots::MEANWHILE;

type Ids = BTreeMap<String, Uuid>;

/// [`links_model`] with ann, an Employee alone, in Snapshots, and the link `key` selected.
fn model(key: &str) -> (TestContext, Ids) {
    let (mut tc, mut made) = links_model();
    let params = json!({ "package": made["Snapshots"].to_string(), "name": "ann", "classifiers": [made["Employee"].to_string()] });
    let ann = run(&mut tc, "uml.object.add", params).unwrap();
    made.insert("ann".into(), Uuid::parse(ann["id"].as_str().unwrap()).unwrap());
    select(&mut tc, &made[key].to_string());
    (tc, made)
}

fn panel(tc: TestContext) -> Panel {
    properties(tc, Appearance::Light, egui::vec2(900.0, 900.0))
}

fn end(i: usize) -> String {
    format!("{END_ID}.{i}")
}

/// The ends' selects as assistive technology reads them, `father: don : Person`.
fn read(h: &Panel) -> Vec<String> {
    let selects =
        h.state().registry.entries().iter().filter(|e| e.kind == "select").map(|e| archforge_shell_api::widgets::egui_id(&e.id).accesskit_id());
    let node = |id| h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id);
    selects.filter_map(node).map(|n| n.accesskit_node().label().unwrap_or_default()).collect()
}

/// The rows of the open list of the end `i`, each by its object's name in `made`.
fn offered(h: &Panel, made: &Ids, i: usize) -> Vec<String> {
    let stem = format!("{}.", end(i));
    let named = |key: &str| made.iter().find(|(_, id)| id.to_string() == key).map_or(key.to_string(), |(name, _)| name.clone());
    let rows = h.state().registry.entries().iter().filter(|e| e.kind == "menu-item");
    rows.filter_map(|e| e.id.strip_prefix(&stem)).map(named).collect()
}

fn pick(h: &mut Panel, made: &Ids, i: usize, object: &str) {
    press(h, &end(i));
    press(h, &format!("{}.{}", end(i), made[object]));
}

fn kind_of(tc: &TestContext, element: Uuid) -> String {
    let store = tc.session.as_ref().unwrap().doc();
    UmlUi.words(store, store.by_uuid(element).unwrap()).unwrap().kind
}

fn unname(tc: &mut TestContext, made: &Ids) {
    run(tc, "uml.relationship.rename", json!({ "relationship": made["parenthood"].to_string(), "name": "" })).unwrap();
}

#[test]
fn the_kind_line_names_the_association_when_it_has_a_name() {
    let (mut tc, made) = model("don-jim");
    set_language("de");
    assert_eq!(kind_of(&tc, made["don-jim"]), "Link von parenthood · im Paket Snapshots · Modell");
    set_language("en");
    unname(&mut tc, &made);
    assert_eq!(kind_of(&tc, made["don-jim"]), "Link · in package Snapshots · model");
    assert_eq!(kind_of(&tc, made["walk"]), "Link of walk · in package Snapshots · model");
}

#[test]
fn the_association_row_names_the_association_and_selects_it() {
    for (named, text) in [(true, "parenthood"), (false, "father/son")] {
        let (mut tc, made) = model("don-jim");
        if !named {
            unname(&mut tc, &made);
        }
        let mut h = panel(tc);
        assert!(h.query_by_label(text).is_some(), "{text}: {:?}", painted(&h));
        press(&mut h, ASSOCIATION_ID);
        let session = h.state().session.as_ref().unwrap();
        assert_eq!(session.view().selection, [session.doc().by_uuid(made["parenthood"]).unwrap()]);
    }
}

/// A pick moves that end alone, as one undo step, undone and redone; one object may sit at both ends.
#[test]
fn a_pick_moves_the_end_in_one_undo_step() {
    let (tc, made) = model("don-jim");
    let mut h = panel(tc);
    let mut before = "son: jim : Person, Employee";
    for (object, after) in [("ann", "son: ann : Employee"), ("don", "son: don : Person")] {
        let was = revision(h.state());
        pick(&mut h, &made, 1, object);
        assert_eq!(read(&h), ["father: don : Person", after]);
        assert_eq!((revision(h.state()), h.state().panels.menu, h.state().panels.notice.clone()), (was + 1, None, None), "{object}");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(read(&h), ["father: don : Person", before], "{object}: undone");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        assert_eq!(read(&h), ["father: don : Person", after], "{object}: redone");
        before = after;
    }
}

/// The list holds the objects the end takes, a specializing class's among them and another class's
/// never, with the one there ticked; typing filters it and Enter picks.
#[test]
fn the_list_holds_the_objects_the_end_takes() {
    let (tc, made) = model("walk");
    let mut h = panel(tc);
    press(&mut h, &end(0));
    assert_eq!(offered(&h, &made, 0), ["don", "someone", "jim", "ann", "p00", "p01"]);
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    press(&mut h, &end(2));
    assert_eq!((offered(&h, &made, 0).len(), offered(&h, &made, 2)), (0, vec!["rex".to_string()]));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    press(&mut h, &end(1));
    types(&mut h, "ann");
    assert_eq!(offered(&h, &made, 1), ["ann"]);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(read(&h)[1], "person2: ann : Employee");
}

/// An end with no type, as a file may leave one, takes any object, as `uml.link.reconnect` does.
#[test]
fn an_end_without_a_type_lists_every_object() {
    let (mut tc, made) = model("don-jim");
    filed(&mut tc, 0xd0, |st| {
        let son = nary::ends(st, st.by_uuid(made["parenthood"]).unwrap())[1];
        st.set(son, typed_element::TYPE, Value::Null).unwrap();
    });
    select(&mut tc, &made["don-jim"].to_string());
    let mut h = panel(tc);
    pick(&mut h, &made, 1, "rex");
    assert_eq!(read(&h), ["father: don : Person", "son: rex : Dog"]);
}

#[test]
fn picking_the_object_already_there_writes_nothing() {
    let (tc, made) = model("don-jim");
    let mut h = panel(tc);
    let was = revision(h.state());
    pick(&mut h, &made, 0, "don");
    assert_eq!((revision(h.state()), h.state().panels.menu), (was, None));
}

#[test]
fn ends_that_read_alike_are_counted() {
    let (mut tc, made) = model("don-jim");
    for end in [0, 1] {
        run(&mut tc, "uml.association.set-end", json!({ "association": made["parenthood"].to_string(), "end": end, "role": "" })).unwrap();
    }
    assert_eq!(read(&panel(tc)), ["Person, 1 of 2: don : Person", "Person, 2 of 2: jim : Person, Employee"]);
}

/// Ends with neither a role nor a type, as a file may leave them, are said by their place.
#[test]
fn ends_without_a_role_or_a_type_are_numbered() {
    let (mut tc, made) = model("don-jim");
    unname(&mut tc, &made);
    for end in [0, 1] {
        run(&mut tc, "uml.association.set-end", json!({ "association": made["parenthood"].to_string(), "end": end, "role": "" })).unwrap();
    }
    filed(&mut tc, 0xd1, |st| {
        for end in nary::ends(st, st.by_uuid(made["parenthood"]).unwrap()) {
            st.set(end, typed_element::TYPE, Value::Null).unwrap();
        }
    });
    select(&mut tc, &made["don-jim"].to_string());
    let h = panel(tc);
    assert_eq!(read(&h), ["End 1: don : Person", "End 2: jim : Person, Employee"]);
    let row = super::rect_of(&h, ASSOCIATION_ID);
    let said: Vec<String> = super::text_boxes(&h).into_iter().filter(|(_, at)| row.contains(at.center())).map(|(t, _)| t).collect();
    assert_eq!(said, ["Association"]);
}

/// A link of three has a row per end. Its panel is the same for a slot of it, its leg, as an agent
/// may select one.
#[test]
fn a_link_of_three_has_a_row_per_end_and_its_slots_show_it() {
    let (tc, made) = model("walk");
    let mut h = panel(tc);
    let rows = ["person: don : Person", "person2: jim : Person, Employee", "dog: rex : Dog"];
    assert_eq!(read(&h), rows);
    assert!(painted(&h).iter().any(|t| t == "Ends · 3"), "{:?}", painted(&h));
    let slots: Vec<Uuid> = {
        let store = h.state().session.as_ref().unwrap().doc();
        let of = |key: &str| links::end_slots(store, store.by_uuid(made[key]).unwrap());
        [of("walk"), of("don-jim")].concat().into_iter().map(|s| store.uuid(s.unwrap()).unwrap()).collect()
    };
    for s in &slots[..3] {
        select(h.state_mut(), &s.to_string());
        h.run();
        assert_eq!((read(&h), kind_of(h.state(), *s)), (rows.map(str::to_string).to_vec(), kind_of(h.state(), made["walk"])));
    }
    select(h.state_mut(), &slots[3].to_string());
    h.run();
    assert_eq!(read(&h).len(), 2, "a binary link's slot shows its link too");
}

#[test]
fn an_end_without_an_object_says_so_and_takes_one() {
    let (mut tc, made) = model("don-jim");
    filed(&mut tc, 0xd0, |st| {
        let son = links::end_slots(st, st.by_uuid(made["don-jim"]).unwrap())[1].unwrap();
        let value = st.list(son, slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.destroy(value).unwrap();
    });
    select(&mut tc, &made["don-jim"].to_string());
    let mut h = panel(tc);
    assert_eq!(read(&h), ["father: don : Person", "son: no object"]);
    let was = revision(h.state());
    pick(&mut h, &made, 1, "ann");
    assert_eq!((read(&h)[1].as_str(), revision(h.state())), ("son: ann : Employee", was + 1));
}

#[test]
fn a_version_shown_reads_and_does_not_edit() {
    let (mut tc, _) = model("walk");
    tc.looking_only = true;
    let mut h = panel(tc);
    let (was, rows) = (revision(h.state()), read(&h));
    for i in 0..3 {
        press(&mut h, &end(i));
        assert_eq!(h.state().panels.menu, None);
        types(&mut h, "ann");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    }
    assert_eq!((revision(h.state()), read(&h), rows.len()), (was, rows, 3));
}

#[test]
fn the_panel_reads_the_same_after_save_and_reopen() {
    for link in ["don-jim", "walk"] {
        let (tc, made) = model(link);
        let mut h = panel(tc);
        pick(&mut h, &made, 1, "ann");
        let before = painted(&h);
        filed(h.state_mut(), 0xd0, |_| {});
        select(h.state_mut(), &made[link].to_string());
        h.run();
        assert_eq!(painted(&h), before);
    }
}

/// A list whose end is given another object meanwhile closes, says so and writes nothing; one whose
/// reached row goes says so too, and stays for another choice. Another link selected closes it in
/// silence.
#[test]
fn a_list_over_an_end_that_changed_closes_and_says_so() {
    let open = || {
        let (tc, made) = model("don-jim");
        let mut h = panel(tc);
        press(&mut h, &end(1));
        types(&mut h, "ann");
        (h, made)
    };
    let son = |h: &Panel| read(h)[1].clone();

    let (mut h, made) = open();
    let params = |object: &str| -> Json { json!({ "link": made["don-jim"].to_string(), "end": 1, "object": made[object].to_string() }) };
    run_as_agent(&mut h, "uml.link.reconnect", params("p00"));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((son(&h).as_str(), h.state().panels.menu, h.state().panels.notice.as_deref()), ("son: p00 : Person", None, Some(MEANWHILE)));

    let (mut h, made) = open();
    run_as_agent(&mut h, "element.remove", json!({ "ids": [made["ann"].to_string()] }));
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((son(&h).as_str(), h.state().panels.notice.as_deref()), ("son: jim : Person, Employee", Some(MEANWHILE)));

    let (mut h, made) = open();
    run_as_agent(&mut h, "view.select", json!({ "ids": [made["p00-p01"].to_string()] }));
    h.run();
    assert_eq!((son(&h).as_str(), h.state().panels.notice.clone()), ("son: p01 : Person", None));
}

/// With its association gone, as a file may leave it, a link is an object without a classifier and
/// its panel an object's: never empty.
#[test]
fn a_link_whose_association_is_gone_still_has_a_panel() {
    for link in ["don-jim", "walk"] {
        let (mut tc, made) = model(link);
        filed(&mut tc, 0xd0, |st| {
            let l = st.by_uuid(made[link]).unwrap();
            st.remove_at(l, instance_specification::CLASSIFIER, 0).unwrap();
        });
        select(&mut tc, &made[link].to_string());
        let h = panel(tc);
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "Classifiers · 0"), "{link}: {shown:?}");
        assert_eq!(kind_of(h.state(), made[link]), "Object · in package Snapshots · model");
    }
}
