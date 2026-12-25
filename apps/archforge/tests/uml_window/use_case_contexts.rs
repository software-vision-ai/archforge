//! What a UML use case diagram is of, in the window (AR-992): Context in New diagram lists packages and
//! classifiers with their icon, path and kind, narrowed by typing; and the question before an element
//! goes names the use case diagrams that go with it.

use super::effective::cut_short;
use super::toolbars::press;
use super::*;
use archforge_mof::{Obj, Store, Uuid, Value};
use archforge_shell_api::notation_ui::NotationUi as _;
use archforge_ui_egui::diagrams::Step;
use archforge_uml as u;
use archforge_uml::USE_CASE_DIAGRAM;
use egui::{Event, Key, Modifiers};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const OF: &str = "workspace.new-diagram.schema";
const CREATE: &str = "workspace.new-diagram.create";
const SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// Runs `cmd` on the open model; the id it answers, if any.
fn run(h: &mut Harness<'static, Shell>, cmd: &str, params: Json) -> String {
    let made = archforge_ui_egui::testing::run(h.state_mut(), cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run();
    made["id"].as_str().unwrap_or_default().to_string()
}

fn select(h: &mut Harness<'static, Shell>, ids: &[&str]) {
    run(h, "view.select", json!({ "ids": ids }));
}

fn doc<'a>(h: &'a Harness<'static, Shell>) -> &'a Store {
    h.state().session.as_ref().unwrap().doc()
}

fn at(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// A workspace with the packages Services and Shop. Services holds the class Desk, with an attribute and
/// the class Drawer nested in it, the class Loan, the association class Booking between the two, the
/// interface Catalogue and the package Rooms, where there is a class Services; Shop holds another class
/// Desk. Their ids by name, `Shop.Desk` the second Desk's.
fn library(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, size);
    let mut made = BTreeMap::new();
    let mut add = |name: &'static str, cmd: &str, p: Json| {
        let id = run(&mut h, cmd, p);
        made.insert(name, id.clone());
        id
    };
    let services = add("Services", "uml.package.add", json!({ "name": "Services" }));
    let shop = add("Shop", "uml.package.add", json!({ "name": "Shop" }));
    let desk = add("Desk", "uml.class.add", json!({ "package": services, "name": "Desk" }));
    add("number", "uml.attribute.add", json!({ "class": desk, "name": "number" }));
    add("Drawer", "uml.nested.add", json!({ "owner": desk, "kind": "class", "name": "Drawer" }));
    let loan = add("Loan", "uml.class.add", json!({ "package": services, "name": "Loan" }));
    add("Booking", "uml.association-class.add", json!({ "name": "Booking", "from": desk, "to": loan }));
    add("Catalogue", "uml.interface.add", json!({ "package": services, "name": "Catalogue" }));
    let rooms = add("Rooms", "uml.package.add", json!({ "name": "Rooms", "parent": services }));
    add("Rooms.Services", "uml.class.add", json!({ "package": rooms, "name": "Services" }));
    add("Shop.Desk", "uml.class.add", json!({ "package": shop, "name": "Desk" }));
    select(&mut h, &[]);
    (h, made)
}

/// The rows of [`library`]'s Context, as a screen reader says them.
const LIBRARY: [&str; 12] = [
    "Commerce platform · Package",
    "Commerce platform › Services · Package",
    "Commerce platform › Services › Rooms · Package",
    "Commerce platform › Services › Rooms › Services · Class",
    "Commerce platform › Services › Desk · Class",
    "Commerce platform › Services › Desk › Drawer · Class",
    "Commerce platform › Services › Loan · Class",
    "Commerce platform › Services › Booking · Association class",
    "Commerce platform › Services › Catalogue · Interface",
    "Commerce platform › Shop · Package",
    "Commerce platform › Shop › Desk · Class",
    "New package",
];

/// What a screen reader says of each row of the open list.
fn said(h: &Harness<'static, Shell>) -> Vec<String> {
    owner_rows(h).into_iter().map(|(_, said)| said).collect()
}

/// What the Context field says to a screen reader after its label.
fn field(h: &Harness<'static, Shell>) -> String {
    let (said, ..) = archforge_ui_egui::testing::said(h, OF).unwrap();
    said.strip_prefix("Context: ").unwrap_or_else(|| panic!("{said:?}")).to_string()
}

/// The name in the open dialog.
fn name(h: &Harness<'static, Shell>) -> String {
    h.state().diagrams.new.as_ref().expect("the dialog is open").name.clone()
}

/// Opens New diagram and goes on to the details of a use case diagram, by the mouse, its card brought
/// into a small window by the keys.
fn to_details(h: &mut Harness<'static, Shell>) {
    press(h, "workspace.tabs.add");
    let card = format!("workspace.new-diagram.type.{USE_CASE_DIAGRAM}");
    while !ids(h).contains(&card) {
        tap(h, Key::ArrowDown);
    }
    press(h, &card);
    press(h, "workspace.new-diagram.continue");
    assert_eq!(h.state().diagrams.new.as_ref().map(|n| n.step), Some(Step::Details));
}

/// Types `text`, a letter at a time.
fn typed(h: &mut Harness<'static, Shell>, text: &str) {
    for c in text.chars() {
        h.event(Event::Text(c.into()));
    }
    h.run();
}

/// Presses `pressed` alone.
fn tap(h: &mut Harness<'static, Shell>, pressed: Key) {
    key(h, pressed, Modifiers::NONE);
}

/// The model's diagrams: each one's name and the id of the element it is of.
fn drawn(st: &Store) -> Vec<(String, String)> {
    let is = |o: &Obj| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM);
    let of = |d: Obj| st.get(d, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().map(|e| st.uuid(e).unwrap().to_string());
    let name = |d: Obj| st.get(d, archforge_diagram::diagram::NAME).unwrap().as_str().unwrap_or_default().to_string();
    let mut all: Vec<_> = st.alive().filter(is).map(|d| (name(d), of(d).unwrap_or_default())).collect();
    all.sort();
    all
}

fn undo(h: &mut Harness<'static, Shell>) {
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
}

/// `h`'s project closed and opened again from its rows.
fn reopened(h: &Harness<'static, Shell>) -> Harness<'static, Shell> {
    workspace_of(Some(rows_now(h)), ThemeKind::Light, SIZE)
}

/// A package, a class, a nested class, an association class and an interface are each picked, by the
/// mouse and by typing alone, and the diagram made is of the one picked, named like it, its undo step
/// one; undone, redone, and read again when the project opens again.
#[test]
fn a_use_case_diagram_is_of_the_element_picked() {
    for (picked, row, typed_as) in [
        ("Services", 1, "services package"),
        ("Desk", 4, "services desk"),
        ("Drawer", 5, "drawer"),
        ("Booking", 7, "association class"),
        ("Catalogue", 8, "interface"),
    ] {
        for by_key in [false, true] {
            let at = format!("{picked}, by key: {by_key}");
            let (mut h, made) = library(ThemeKind::Light, SIZE);
            to_details(&mut h);
            if by_key {
                for pressed in [Key::Tab, Key::Enter] {
                    tap(&mut h, pressed);
                }
                typed(&mut h, typed_as);
                assert_eq!(said(&h).first().map(String::as_str), Some(LIBRARY[row]), "{at}");
                tap(&mut h, Key::Enter);
                tap(&mut h, Key::Tab);
                tap(&mut h, Key::Tab);
                tap(&mut h, Key::Enter);
            } else {
                press(&mut h, OF);
                assert_eq!(said(&h), LIBRARY, "{at}");
                press(&mut h, &format!("{OF}.{row}"));
                press(&mut h, CREATE);
            }
            assert!(h.state().diagrams.new.is_none(), "{at}: {:?}", h.state().diagrams.new);
            let wanted = vec![(picked.to_string(), made[picked].clone())];
            assert_eq!(drawn(doc(&h)), wanted, "{at}");
            assert!(h.state().canvas.active.is_some(), "{at}: it opens");
            undo(&mut h);
            assert_eq!(drawn(doc(&h)), [], "{at}: undone");
            h.state_mut().session.as_mut().unwrap().redo().unwrap();
            h.run();
            assert_eq!(drawn(doc(&h)), wanted, "{at}: redone");
            assert_eq!(drawn(doc(&reopened(&h))), wanted, "{at}: opened again");
        }
    }
}

/// Two classes of one name are told apart by their path, in the list and in the closed field; a class
/// and a package of one name by their kind, the field then without a path. The field shows it all.
#[test]
fn elements_of_one_name_are_told_apart() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    to_details(&mut h);
    for (row, shown, picked) in [
        (4, "Desk · Class · Commerce platform › Services", "Desk"),
        (10, "Desk · Class · Commerce platform › Shop", "Shop.Desk"),
        (1, "Services · Package", "Services"),
        (3, "Services · Class", "Rooms.Services"),
        (6, "Loan · Class", "Loan"),
        (0, "Commerce platform · Package", ""),
    ] {
        press(&mut h, OF);
        press(&mut h, &format!("{OF}.{row}"));
        assert_eq!(field(&h), shown);
        assert!(painted(&h).iter().any(|t| t == shown), "{shown}: {:?}", painted(&h));
        let owner = h.state().diagrams.new.as_ref().unwrap().owner.unwrap().to_string();
        assert!(picked.is_empty() || owner == made[picked], "{shown}");
    }
    // The one picked is the one saved.
    press(&mut h, OF);
    typed(&mut h, "shop desk");
    tap(&mut h, Key::Enter);
    press(&mut h, CREATE);
    assert_eq!(drawn(doc(&reopened(&h))), [("Desk".to_string(), made["Shop.Desk"].clone())]);
}

/// The dialog starts with the element selected, or with the nearest one that holds it: from a class, from
/// one of its attributes, from an association and from a nested class, by each way into the dialog, and
/// also when the card of another kind was chosen first.
#[test]
fn the_dialog_starts_with_the_element_selected_or_its_nearest_owner() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let lends = run(&mut h, "uml.association.add", json!({ "from": made["Desk"], "to": made["Loan"], "name": "lends" }));
    let desk = "Desk · Class · Commerce platform › Services";
    for (selected, shown, given) in [
        (vec![made["Desk"].as_str()], desk, "Desk"),
        (vec![made["number"].as_str()], desk, "Desk"),
        (vec![made["Drawer"].as_str()], "Drawer · Class", "Drawer"),
        (vec![made["Booking"].as_str()], "Booking · Association class", "Booking"),
        (vec![lends.as_str()], "Services · Package", "Services"),
        (vec![], "Commerce platform · Package", "Commerce platform"),
    ] {
        select(&mut h, &selected);
        to_details(&mut h);
        assert_eq!((field(&h).as_str(), name(&h).as_str()), (shown, given), "{selected:?} by the +");
        // What is typed next goes on at the end of the name given.
        typed(&mut h, " 2");
        assert_eq!(name(&h), format!("{given} 2"));
        tap(&mut h, Key::Escape);
        // By the group's own +, with the keyboard.
        select(&mut h, &selected);
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        h.run();
        press(&mut h, &format!("workspace.diagrams.group.{USE_CASE_DIAGRAM}.add"));
        assert_eq!((field(&h).as_str(), name(&h).as_str()), (shown, given), "{selected:?} by the group's +");
        tap(&mut h, Key::Escape);
        assert!(h.state().diagrams.new.is_none());
    }
}

/// The name follows the element chosen until one is typed, which stays; Back keeps the name and the
/// element; and renaming the class later leaves the diagram's name alone.
#[test]
fn the_name_follows_the_element_and_is_the_diagrams_own() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    to_details(&mut h);
    let pick = |h: &mut Harness<'static, Shell>, text: &str| {
        press(h, OF);
        typed(h, text);
        tap(h, Key::Enter);
    };
    pick(&mut h, "loan");
    assert_eq!(name(&h), "Loan");
    pick(&mut h, "catalogue");
    assert_eq!(name(&h), "Catalogue");
    press(&mut h, "workspace.new-diagram.back");
    press(&mut h, "workspace.new-diagram.continue");
    assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Catalogue", "Catalogue · Interface"), "Back keeps both");
    typed(&mut h, " users");
    pick(&mut h, "loan");
    assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Catalogue users", "Loan · Class"), "a typed name stays");
    press(&mut h, "workspace.new-diagram.back");
    press(&mut h, "workspace.new-diagram.continue");
    assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Catalogue users", "Loan · Class"));
    tap(&mut h, Key::Enter);
    assert_eq!(drawn(doc(&h)), [("Catalogue users".to_string(), made["Loan"].clone())]);
    select(&mut h, &[&made["Desk"]]);
    to_details(&mut h);
    tap(&mut h, Key::Enter);
    run(&mut h, "uml.class.rename", json!({ "class": made["Desk"], "name": "Counter" }));
    let named: Vec<String> = drawn(doc(&h)).into_iter().map(|(name, _)| name).collect();
    assert_eq!(named, ["Catalogue users", "Desk"]);
}

/// Typing narrows the list by any part of the path under the project and by the kind; Escape closes only
/// the list, however much was typed, and a second one the dialog, with nothing made.
#[test]
fn typing_narrows_context_and_escape_closes_the_list_first() {
    let (mut h, _) = library(ThemeKind::Light, SIZE);
    to_details(&mut h);
    let last = |rows: &[&str]| rows.iter().map(|r| format!("Commerce platform › {r}")).collect::<Vec<_>>();
    for (text, rows) in [
        ("desk", last(&["Services › Desk · Class", "Services › Desk › Drawer · Class", "Shop › Desk · Class"])),
        ("SHOP DESK", last(&["Shop › Desk · Class"])),
        ("interface", last(&["Services › Catalogue · Interface"])),
        ("new", vec!["New package".into()]),
        ("commerce", vec!["Commerce platform · Package".into()]),
        ("nothing like it", vec![]),
    ] {
        press(&mut h, OF);
        typed(&mut h, text);
        assert_eq!(said(&h), rows, "{text}");
        tap(&mut h, Key::Escape);
        assert!(h.state().diagrams.new.as_ref().is_some_and(|n| n.menu.is_none()), "{text}: the list alone closes");
        assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Commerce platform", "Commerce platform · Package"), "{text}");
    }
    tap(&mut h, Key::Escape);
    assert!(h.state().diagrams.new.is_none());
    assert_eq!(drawn(doc(&h)), []);
}

/// A model with elements of every kind Archforge has, an enumeration, a data type, a primitive type, an
/// association, an object, a profile and its stereotype and a template's parameter among them: Context
/// lists packages, classes, association classes and interfaces, as Models has them when it is unfolded,
/// each package's before those of the next, and a new package last.
#[test]
fn context_lists_what_can_have_one_in_the_order_of_models() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    for (cmd, name) in [("uml.enumeration.add", "State"), ("uml.data-type.add", "Money"), ("uml.primitive-type.add", "Count")] {
        run(&mut h, cmd, json!({ "package": made["Services"], "name": name }));
    }
    run(&mut h, "uml.association.add", json!({ "from": made["Desk"], "to": made["Loan"], "name": "lends" }));
    run(&mut h, "uml.object.add", json!({ "package": made["Shop"], "name": "front desk", "classifiers": [made["Desk"]] }));
    let profile = run(&mut h, "uml.profile.add", json!({ "name": "Persistence" }));
    run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    run(&mut h, "uml.template-parameter.add", json!({ "classifier": made["Loan"], "name": "T" }));
    run(&mut h, "uml.nested.add", json!({ "owner": made["Loan"], "kind": "interface", "name": "Terms" }));
    run(&mut h, "uml.nested.add", json!({ "owner": made["Loan"], "kind": "enumeration", "name": "Length" }));
    select(&mut h, &[]);
    // Models, every row unfolded.
    let expanded = doc(&h).alive().filter_map(|o| doc(&h).uuid(o).ok()).collect();
    let mut state = archforge_ui_egui::explorer::State::default();
    state.expanded = expanded;
    let shown = archforge_ui_egui::testing::models_rows(archforge_ui_egui::testing::notation_uis(h.state()), doc(&h), &state);
    let st = doc(&h);
    let kinds = [(u::PACKAGE, "Package"), (u::CLASS, "Class"), (u::ASSOCIATION_CLASS, "Association class"), (u::INTERFACE, "Interface")];
    let mut wanted: Vec<String> = Vec::new();
    for row in &shown {
        let Some((o, word)) = st.by_uuid(row.id).and_then(|o| Some((o, kinds.iter().find(|k| st.class_of(o).ok() == Some(k.0))?.1))) else {
            continue;
        };
        let mut path = vec![archforge_core::name_of(st, o)];
        let mut holder = st.container(o).unwrap().map(|(c, _)| c);
        while let Some(c) = holder.filter(|c| st.class_of(*c).ok() != Some(archforge_core::MODEL)) {
            path.insert(0, archforge_core::name_of(st, c));
            holder = st.container(c).unwrap().map(|(c, _)| c);
        }
        wanted.push(format!("{} · {word}", path.join(" › ")));
    }
    assert_eq!(wanted.len(), 12, "{wanted:?}");
    wanted.push("New package".into());
    to_details(&mut h);
    press(&mut h, OF);
    assert_eq!(said(&h), wanted);
}

/// A structure diagram's dialog lists the packages by name and an ER diagram's its schemas, as before,
/// with neither a path nor a kind, and starts with the package of a class selected.
#[test]
fn the_other_kinds_lists_are_as_they_were() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    for schema in ["billing", "stock"] {
        run(&mut h, "er.schema.add", json!({ "name": schema }));
    }
    select(&mut h, &[&made["Desk"]]);
    for (kind, label, starts, rows) in [
        (u::STRUCTURE_DIAGRAM, "Package", "Services", vec!["Commerce platform", "Services", "Rooms", "Shop", "New package"]),
        (archforge_er::DIAGRAM_KIND, "Schema", "billing", vec!["billing", "stock", "New schema"]),
    ] {
        press(&mut h, "workspace.tabs.add");
        press(&mut h, &format!("workspace.new-diagram.type.{kind}"));
        while h.state().diagrams.new.as_ref().is_some_and(|n| n.step != Step::Details) {
            press(&mut h, "workspace.new-diagram.continue");
        }
        assert_eq!(archforge_ui_egui::testing::said(&h, OF).unwrap().0, format!("{label}: {starts}"));
        press(&mut h, OF);
        assert_eq!(said(&h), rows, "{kind}");
        assert!(!ids(&h).contains(&format!("{OF}.filter")), "{kind}: nothing to type into");
        tap(&mut h, Key::Escape);
        tap(&mut h, Key::Escape);
    }
}

/// [`library`]'s project as another tool may have made it, with what Archforge cannot create yet: in
/// Services the component Kiosk, which holds a use case whose subject it is, and an activity; in the
/// class Desk an interaction and a state machine. The ids of all by name.
fn prepared(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, BTreeMap<&'static str, String>) {
    let (h, mut made) = library(theme, size);
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let mut n = 1_u64 << 32;
    let ids = Box::new(move || {
        n += 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.to_be_bytes());
        Uuid::v7(1_761_670_800_000, r)
    });
    // Another tool's work: no command of Archforge writes a component's list, so its lists have no rule.
    let mut st = archforge_notations::NOTATIONS.store(ids).unwrap().with_rules(Default::default());
    archforge_mof::rows::restore(&mut st, &rows_now(&h), &tables, &junctions).unwrap();
    let (services, desk) = (made["Services"].clone(), made["Desk"].clone());
    let mut put = |owner: &str, prop, class, name: &'static str| {
        let o = st.create(class).unwrap();
        st.set(o, u::named_element::NAME, Value::str(name)).unwrap();
        st.push(at(&st, owner), prop, Value::Ref(o)).unwrap();
        made.insert(name, st.uuid(o).unwrap().to_string());
        made[name].clone()
    };
    let kiosk = put(&services, u::package::PACKAGED_ELEMENT, u::COMPONENT, "Kiosk");
    let lend = put(&kiosk, u::component::PACKAGED_ELEMENT, u::USE_CASE, "Lend a book");
    put(&services, u::package::PACKAGED_ELEMENT, u::ACTIVITY, "Sort returns");
    put(&desk, u::behaviored_classifier::OWNED_BEHAVIOR, u::INTERACTION, "Greeting");
    let shift = put(&desk, u::behaviored_classifier::OWNED_BEHAVIOR, u::STATE_MACHINE, "Shift");
    // UML asks a state machine for a region.
    let region = st.create(u::REGION).unwrap();
    st.push(at(&st, &shift), u::state_machine::REGION, Value::Ref(region)).unwrap();
    let subject = Value::Ref(at(&st, &kiosk));
    st.push(at(&st, &lend), u::use_case::SUBJECT, subject).unwrap();
    let rows = std::sync::Arc::new(archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap());
    (workspace_of(Some(rows), theme, size), made)
}

/// Every element but what draws diagrams, with its owner and, for a use case, its subjects.
fn owned(st: &Store) -> Vec<(Uuid, Option<Uuid>, Vec<Uuid>)> {
    let id = |o| st.uuid(o).unwrap();
    let subjects = |o| if st.class_of(o) == Ok(u::USE_CASE) { st.list(o, u::use_case::SUBJECT).unwrap().to_vec() } else { Vec::new() };
    let mut all: Vec<_> = st
        .alive()
        .filter(|o| ![archforge_diagram::DIAGRAM, archforge_diagram::STYLE].contains(&st.class_of(*o).unwrap()))
        .map(|o| (id(o), st.container(o).unwrap().map(|(c, _)| id(c)), subjects(o).iter().filter_map(Value::as_ref).map(id).collect()))
        .collect();
    all.sort();
    all
}

/// In a project that has them, a component, a use case, an activity, an interaction and a state machine
/// are listed with their kind and picked, wherever they are; the diagram of each is there when the
/// project opens again. Every element's owner and each use case's subjects are the same before and after.
#[test]
fn elements_archforge_cannot_create_yet_can_have_one() {
    let (mut h, made) = prepared(ThemeKind::Light, SIZE);
    let before = owned(doc(&h));
    assert_eq!(before.iter().filter(|(.., subjects)| !subjects.is_empty()).count(), 1, "one use case has a subject");
    let mut wanted = Vec::new();
    for (picked, row, shown) in [
        ("Kiosk", "Services › Kiosk · Component", "Kiosk · Component"),
        ("Lend a book", "Services › Kiosk › Lend a book · Use case", "Lend a book · Use case"),
        ("Sort returns", "Services › Sort returns · Activity", "Sort returns · Activity"),
        ("Greeting", "Services › Desk › Greeting · Interaction", "Greeting · Interaction"),
        ("Shift", "Services › Desk › Shift · State machine", "Shift · State machine"),
    ] {
        select(&mut h, &[]);
        to_details(&mut h);
        press(&mut h, OF);
        let row = format!("Commerce platform › {row}");
        let (id, _) = owner_rows(&h).into_iter().find(|(_, said)| *said == row).unwrap_or_else(|| panic!("{row} in {:?}", said(&h)));
        press(&mut h, &id);
        assert_eq!((field(&h).as_str(), name(&h).as_str()), (shown, picked));
        press(&mut h, CREATE);
        wanted.push((picked.to_string(), made[picked].clone()));
    }
    wanted.sort();
    assert_eq!(drawn(doc(&h)), wanted);
    assert_eq!(owned(doc(&h)), before);
    let again = reopened(&h);
    assert_eq!((drawn(doc(&again)), owned(doc(&again))), (wanted, before));
}

/// What a person reads of the question before `element` goes, asked for on the canvas, where `node`
/// shows it, by its menu, else in Models by the Delete key: its lines, none when nothing is asked. A
/// small window has Models folded away, and is asked as its menu asks.
fn asked(h: &mut Harness<'static, Shell>, element: &str, node: Option<&str>) -> Option<Vec<String>> {
    if let Some(node) = node {
        let card = rect_of(h, &format!("workspace.canvas.node.{node}")).center();
        right_click(h, card);
        press(h, "workspace.canvas.menu.delete");
    } else if ids(h).iter().any(|id| id.starts_with("workspace.explorer.row.")) {
        delete_in_models(h, Uuid::parse(element).unwrap());
    } else {
        select(h, &[element]);
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
    }
    let asked = h.state().explorer.delete.clone()?;
    let shown = painted(h);
    assert!(asked.consequences.iter().all(|line| shown.contains(line)), "{:?} in {shown:?}", asked.consequences);
    Some(asked.consequences)
}

/// Before a class goes, its use case diagrams are named, in Models and on the canvas, also when its
/// nested class or its association class alone has one; a class without one goes from Models at once, as
/// before. Cancel leaves everything; Delete takes both, and one Undo brings both back.
#[test]
fn the_question_before_a_class_goes_names_its_use_case_diagrams() {
    for (theme, on_canvas) in [(ThemeKind::Light, false), (ThemeKind::Dark, false), (ThemeKind::Light, true), (ThemeKind::Dark, true)] {
        let (mut h, made) = library(theme, SIZE);
        let node = on_canvas.then(|| {
            let d = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Shop" }));
            let place = json!({ "diagram": d, "element": made["Shop.Desk"], "x": 100, "y": 100 });
            let node = run(&mut h, "diagram.place", place);
            archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
            h.run();
            node
        });
        let shop = made["Shop.Desk"].as_str();
        let at = format!("{theme:?}, on the canvas: {on_canvas}");
        if on_canvas {
            assert_eq!(asked(&mut h, shop, node.as_deref()), Some(vec![]), "{at}: nothing goes with it");
            press(&mut h, "workspace.explorer.delete.cancel");
        } else {
            assert_eq!(asked(&mut h, shop, None), None, "{at}: it goes at once");
            undo(&mut h);
        }
        let add = |h: &mut Harness<'static, Shell>, of: &str, name: &str| {
            run(h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": name }));
        };
        add(&mut h, shop, "Selling");
        let one = vec!["1 use case diagram goes with it: Selling.".to_string()];
        let there = drawn(doc(&h));
        assert_eq!(asked(&mut h, shop, node.as_deref()), Some(one.clone()), "{at}");
        press(&mut h, "workspace.explorer.delete.cancel");
        assert_eq!(drawn(doc(&h)), there, "{at}: cancelled");
        assert_eq!(asked(&mut h, shop, node.as_deref()), Some(one), "{at}");
        press(&mut h, "workspace.explorer.delete.confirm");
        assert_eq!(drawn(doc(&h)).len(), there.len() - 1, "{at}: gone with it");
        undo(&mut h);
        assert_eq!(drawn(doc(&h)), there, "{at}: one Undo brings both back");
        // What it nests has one, and so has the association class at it.
        let nested = run(&mut h, "uml.nested.add", json!({ "owner": shop, "kind": "class", "name": "Till" }));
        add(&mut h, &nested, "Counting");
        let counted = "2 use case diagrams go with it: Counting, Selling.".to_string();
        let nests = "1 nested classifier goes with it: Desk::Till.".to_string();
        assert_eq!(asked(&mut h, shop, node.as_deref()), Some(vec![nests, counted]), "{at}");
        press(&mut h, "workspace.explorer.delete.cancel");
        add(&mut h, &made["Booking"], "Booking a desk");
        let said = asked(&mut h, &made["Loan"], None).unwrap_or_default();
        assert!(said.contains(&"1 use case diagram goes with it: Booking a desk.".to_string()), "{at}: {said:?}");
    }
}

/// A package inside another hands its use case diagrams up when it goes: it asks nothing and names none.
/// Its class that has one goes nowhere, and neither does the diagram.
#[test]
fn a_package_that_hands_its_diagrams_up_names_none() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    for of in ["Services", "Rooms", "Rooms.Services"] {
        run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made[of], "name": of }));
    }
    assert_eq!(asked(&mut h, &made["Rooms"], None), None);
    let services = made["Services"].clone();
    let there = [("Rooms", &services), ("Rooms.Services", &made["Rooms.Services"]), ("Services", &services)];
    assert_eq!(drawn(doc(&h)), there.map(|(name, of)| (name.to_string(), of.clone())));
}

/// In every language each kind has a word, no two the same, and the question before an element goes names
/// its use case diagrams. Where the test fonts can draw it, Context shows each word whole beside the
/// path, whichever row the keys reach, says the whole path to a screen reader, and the question's line is
/// whole too, in a large window and in the smallest, in both appearances.
#[test]
fn context_reads_whole_in_every_language() {
    let mut words: BTreeMap<&str, std::collections::BTreeSet<String>> = BTreeMap::new();
    let mut lines = std::collections::BTreeSet::new();
    let (plain, made) = prepared(ThemeKind::Light, SIZE);
    let kind = SCREENS.kinds().iter().find(|k| k.kind() == USE_CASE_DIAGRAM).unwrap();
    let mut h = workspace_of(Some(rows_now(&plain)), ThemeKind::Light, SIZE);
    run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Shop.Desk"], "name": "Selling" }));
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        archforge_ui_egui::i18n::set_language(lang.code);
        let (st, face) = (doc(&h), kind.owner_face().unwrap());
        words.insert(lang.code, kind.owners(st).into_iter().map(|o| face(st, o).word).collect());
        let uis = archforge_ui_egui::testing::notation_uis(h.state());
        let going = uml_ui::UmlUi.consequences(uis, st, at(st, &made["Shop.Desk"]));
        assert!(matches!(&going[..], [line] if line.contains("Selling")), "{}: {going:?}", lang.code);
        lines.extend(going);
    }
    assert!(words.values().all(|kinds| kinds.len() == 9), "a word of its own for each kind: {words:?}");
    assert_eq!((words.values().collect::<std::collections::BTreeSet<_>>().len(), lines.len()), (7, 7), "{words:?}, {lines:?}");
    // The test fonts hold no Japanese or Chinese glyph.
    for (code, kinds) in words.iter().filter(|(code, _)| !["ja", "zh-Hans"].contains(code)) {
        for (theme, size) in [(ThemeKind::Light, SIZE), (ThemeKind::Dark, egui::vec2(640.0, 400.0))] {
            let at = format!("{code} {size:?}");
            let (mut h, made) = prepared(theme, size);
            h.state_mut().state.language = code.to_string();
            h.run();
            to_details(&mut h);
            press(&mut h, OF);
            // A small window has not every row in sight; the keys bring each there.
            let mut rows = std::collections::BTreeSet::new();
            for _ in 0..18 {
                let (seen, cut, shown) = (owner_rows(&h), cut_short(&h), painted(&h));
                for (path, word) in seen.iter().filter_map(|(_, said)| said.rsplit_once(" · ")) {
                    assert!(kinds.contains(word) && path.starts_with("Commerce platform"), "{at}: {path} · {word}");
                    assert!(shown.iter().any(|t| t == word) && !cut.iter().any(|t| t == word), "{at}: {word} in {shown:?}, cut {cut:?}");
                    rows.insert(path.to_string());
                }
                assert_eq!(archforge_ui_egui::testing::unnamed(&h), Vec::<String>::new(), "{at}");
                tap(&mut h, Key::ArrowDown);
            }
            assert_eq!(rows.len(), 16, "{at}: {rows:?}");
            tap(&mut h, Key::Escape);
            tap(&mut h, Key::Escape);
            run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Shop.Desk"], "name": "Selling from the desk" }));
            let said = asked(&mut h, &made["Shop.Desk"], None).unwrap();
            assert!(!cut_short(&h).iter().any(|t| said.contains(t)), "{at}: {said:?} is cut");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// The question names many diagrams on as many lines as the window has room for, its buttons in sight, and
/// says the whole line in its hover text when it has not.
#[test]
fn the_question_wraps_a_line_too_long_for_it() {
    for (size, count) in [(SIZE, 4), (egui::vec2(640.0, 400.0), 4), (egui::vec2(640.0, 400.0), 60)] {
        let (mut h, made) = library(ThemeKind::Light, size);
        h.state_mut().state.language = "de".into();
        for n in 0..count {
            let name = format!("Was am Schalter {n} geschieht");
            run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Shop.Desk"], "name": name }));
        }
        let said = asked(&mut h, &made["Shop.Desk"], None).unwrap_or_else(|| panic!("{size:?} {count}: {:?}", h.state().explorer));
        assert!(said[0].contains(&format!("Was am Schalter {} geschieht", count - 1)), "{said:?}");
        let cut = cut_short(&h).iter().any(|t| *t == said[0]);
        assert_eq!(cut, count == 60, "{size:?}, {count}");
        for id in ["workspace.explorer.delete.confirm", "workspace.explorer.delete.cancel"] {
            let b = rect_of(&h, id);
            assert!(b.top() >= 0.0 && b.bottom() <= size.y && b.left() >= 0.0 && b.right() <= size.x, "{size:?}, {count}: {id} at {b:?}");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}
