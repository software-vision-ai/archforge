//! What a UML use case diagram is of, in the window (AR-992): Context in New diagram lists packages and
//! classifiers with their icon, path and kind, narrowed by typing; and the question before an element
//! goes names the use case diagrams that go with it.

use super::effective::cut_short;
use super::toolbars::press;
use super::*;
use archforge_mof::{Obj, Store, Uuid, Value};
use archforge_shell_api::explorer::Delete;
use archforge_ui_egui::diagrams::Step;
use archforge_uml as u;
use archforge_uml::USE_CASE_DIAGRAM;
use egui::{Event, Key, Modifiers};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

pub(super) const OF: &str = "workspace.new-diagram.schema";
pub(super) const CREATE: &str = "workspace.new-diagram.create";
pub(super) const SIZE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// Runs `cmd` on the open model; the id it answers, if any.
pub(super) fn run(h: &mut Harness<'static, Shell>, cmd: &str, params: Json) -> String {
    let made = archforge_ui_egui::testing::run(h.state_mut(), cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run();
    made["id"].as_str().unwrap_or_default().to_string()
}

pub(super) fn select(h: &mut Harness<'static, Shell>, ids: &[&str]) {
    run(h, "view.select", json!({ "ids": ids }));
}

pub(super) fn doc<'a>(h: &'a Harness<'static, Shell>) -> &'a Store {
    h.state().session.as_ref().unwrap().doc()
}

pub(super) fn at(st: &Store, id: &str) -> Obj {
    st.by_uuid(Uuid::parse(id).unwrap()).unwrap()
}

/// A workspace with the packages Services and Shop. Services holds the class Desk, with an attribute and
/// the class Drawer nested in it, the class Loan, the association class Booking between the two, the
/// interface Catalogue and the package Rooms, where there is a class Services; Shop holds another class
/// Desk. Their ids by name, `Shop.Desk` the second Desk's.
pub(super) fn library(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, BTreeMap<&'static str, String>) {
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
pub(super) fn field(h: &Harness<'static, Shell>) -> String {
    let (said, ..) = archforge_ui_egui::testing::said(h, OF).unwrap();
    said.strip_prefix("Context: ").unwrap_or_else(|| panic!("{said:?}")).to_string()
}

/// The name in the open dialog.
pub(super) fn name(h: &Harness<'static, Shell>) -> String {
    h.state().diagrams.new.as_ref().expect("the dialog is open").name.clone()
}

/// Opens New diagram and goes on to the details of a use case diagram, by the mouse, its card brought
/// into a small window by the keys.
pub(super) fn to_details(h: &mut Harness<'static, Shell>) {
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
pub(super) fn typed(h: &mut Harness<'static, Shell>, text: &str) {
    for c in text.chars() {
        h.event(Event::Text(c.into()));
    }
    h.run();
}

/// Presses `pressed` alone.
pub(super) fn tap(h: &mut Harness<'static, Shell>, pressed: Key) {
    key(h, pressed, Modifiers::NONE);
}

/// The model's diagrams: each one's name and the id of the element it is of.
pub(super) fn drawn(st: &Store) -> Vec<(String, String)> {
    let is = |o: &Obj| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM);
    let of = |d: Obj| st.get(d, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().map(|e| st.uuid(e).unwrap().to_string());
    let name = |d: Obj| st.get(d, archforge_diagram::diagram::NAME).unwrap().as_str().unwrap_or_default().to_string();
    let mut all: Vec<_> = st.alive().filter(is).map(|d| (name(d), of(d).unwrap_or_default())).collect();
    all.sort();
    all
}

pub(super) fn undo(h: &mut Harness<'static, Shell>) {
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
}

/// `h`'s project closed and opened again from its rows.
pub(super) fn reopened(h: &Harness<'static, Shell>) -> Harness<'static, Shell> {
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
        let owner = h.state().diagrams.new.as_ref().unwrap().of.element().unwrap().to_string();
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

/// An agent may select a card or a line by its own id, and the canvas draws it selected as it does the element
/// it shows: the dialog starts alike from both, by each way into it.
#[test]
fn the_dialog_starts_with_the_element_a_selected_card_or_line_shows() {
    let (mut h, made, cards) = drawn_library();
    let st = doc(&h);
    let line = st.uuid(archforge_diagram::views_of(st, at(st, &made["line"])).1[0]).unwrap().to_string();
    for (figure, element, shown) in [
        (&cards["Shop.Desk"], &made["Shop.Desk"], "Desk · Class · Commerce platform › Shop"),
        (&cards["Till"], &made["Till"], "Till · Class"),
        (&line, &made["line"], "Below · Class"),
    ] {
        for selected in [element, figure] {
            select(&mut h, &[selected]);
            to_details(&mut h);
            assert_eq!(field(&h), shown, "by the +, the figure: {}", selected == figure);
            tap(&mut h, Key::Escape);
            h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
            h.run();
            press(&mut h, &format!("workspace.diagrams.group.{USE_CASE_DIAGRAM}.add"));
            assert_eq!(field(&h), shown, "by the group's +, the figure: {}", selected == figure);
            tap(&mut h, Key::Escape);
        }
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
pub(super) fn prepared(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, BTreeMap<&'static str, String>) {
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
pub(super) fn owned(st: &Store) -> Vec<(Uuid, Option<Uuid>, Vec<Uuid>)> {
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
pub(super) fn asked(h: &mut Harness<'static, Shell>, element: &str, node: Option<&str>) -> Option<Vec<String>> {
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
        let (uis, desk) = (archforge_ui_egui::testing::notation_uis(h.state()), at(st, &made["Shop.Desk"]));
        let going = Delete::of(uis, h.state_mut().session.as_mut().unwrap(), &[desk], Vec::new()).unwrap().consequences;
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
            press(&mut h, "workspace.explorer.delete.cancel");
            // Several together, a package that hands up among them: every line the dialog has.
            let several = ["Shop.Desk", "Loan", "Rooms"].map(|n| Uuid::parse(&made[n]).unwrap());
            archforge_ui_egui::testing::cx(h.state_mut(), |cx| archforge_shell_api::editing::ask_delete_of(cx, Vec::new(), &several));
            h.run();
            let lines: Vec<String> =
                (0..9).filter_map(|i| Some(archforge_ui_egui::testing::said(&h, &format!("workspace.explorer.delete.line.{i}"))?.0)).collect();
            assert!(lines.len() == 4 && lines.iter().any(|l| l.contains("Selling from the desk")), "{at}: {lines:?}");
            let (cut, shown) = (cut_short(&h), painted(&h));
            assert!(lines.iter().all(|l| shown.contains(l) && !cut.contains(l)), "{at}: {lines:?}, cut {cut:?}, in {shown:?}");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// The question names many diagrams on as many lines as they take, its buttons in sight in any window.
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
        assert!(!cut_short(&h).iter().any(|t| *t == said[0]), "{size:?}, {count}");
        for id in ["workspace.explorer.delete.confirm", "workspace.explorer.delete.cancel"] {
            let b = rect_of(&h, id);
            assert!(b.top() >= 0.0 && b.bottom() <= size.y && b.left() >= 0.0 && b.right() <= size.x, "{size:?}, {count}: {id} at {b:?}");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

/// A use case diagram without a name is one that goes too: alone, the question comes for it, and beside
/// others it is counted with them, each called as the Diagrams list calls it.
#[test]
fn the_question_counts_a_diagram_without_a_name() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    for (name, line) in [
        ("", "1 use case diagram goes with it: Unnamed diagram."),
        ("Selling", "2 use case diagrams go with it: Selling, Unnamed diagram."),
        ("", "3 use case diagrams go with it: Selling, Unnamed diagram, Unnamed diagram."),
    ] {
        let d = run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Shop.Desk"], "name": "Goals" }));
        run(&mut h, "diagram.rename", json!({ "diagram": d, "name": name }));
        assert_eq!(asked(&mut h, &made["Shop.Desk"], None), Some(vec![line.to_string()]));
        press(&mut h, "workspace.explorer.delete.cancel");
    }
}

/// [`library`] with the class diagram Shop open: the class Desk of Shop, with its use case diagram
/// Selling, and in it the class Till, with its own, Counting; the classes Top and Below, and the
/// generalization between the two. The ids of the cards by their elements' names.
pub(super) fn drawn_library() -> (Harness<'static, Shell>, BTreeMap<&'static str, String>, BTreeMap<&'static str, String>) {
    let (mut h, mut made) = library(ThemeKind::Light, SIZE);
    let shop = made["Shop"].clone();
    for name in ["Top", "Below"] {
        made.insert(name, run(&mut h, "uml.class.add", json!({ "package": shop, "name": name })));
    }
    made.insert("Till", run(&mut h, "uml.nested.add", json!({ "owner": made["Shop.Desk"], "kind": "class", "name": "Till" })));
    made.insert("line", run(&mut h, "uml.generalization.add", json!({ "specific": made["Below"], "general": made["Top"] })));
    let d = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": shop, "name": "Shop" }));
    let mut cards = BTreeMap::new();
    for (name, x, y) in [("Top", 100, 50), ("Below", 100, 300), ("Shop.Desk", 400, 50), ("Till", 400, 300)] {
        let place = json!({ "diagram": d, "element": made[name], "x": x, "y": y, "width": 160, "height": 60 });
        cards.insert(name, run(&mut h, "diagram.place", place));
    }
    run(&mut h, "diagram.connect", json!({ "diagram": d, "element": made["line"], "source": cards["Below"], "target": cards["Top"] }));
    for (of, name) in [("Shop.Desk", "Selling"), ("Till", "Counting")] {
        run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made[of], "name": name }));
    }
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
    h.run();
    (h, made, cards)
}

/// Where a person clicks for `name` in [`drawn_library`]: in its card, or on the generalization's line.
pub(super) fn spot(h: &Harness<'static, Shell>, cards: &BTreeMap<&'static str, String>, name: &str) -> egui::Pos2 {
    let card = |name: &str| rect_of(h, &format!("workspace.canvas.node.{}", cards[name]));
    if name != "line" {
        return card(name).center();
    }
    let [above, below] = [card("Top"), card("Below")];
    egui::pos2(above.center().x, (above.bottom() + below.top()) / 2.0)
}

/// Selects `names` on the canvas by the mouse, each after the first with Shift.
pub(super) fn click_each(h: &mut Harness<'static, Shell>, cards: &BTreeMap<&'static str, String>, names: &[&str]) {
    for (i, name) in names.iter().enumerate() {
        let (pos, modifiers) = (spot(h, cards, name), if i == 0 { Modifiers::NONE } else { Modifiers::SHIFT });
        h.event_modifiers(Event::PointerMoved(pos), modifiers);
        for pressed in [true, false] {
            h.event_modifiers(Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers }, modifiers);
        }
        h.run();
    }
    assert_eq!(h.state().session.as_ref().unwrap().view().selection.len(), names.len(), "{names:?} selected");
}

/// Presses Delete from the model in the menu of the generalization's line in [`drawn_library`].
pub(super) fn by_the_lines_menu(h: &mut Harness<'static, Shell>, cards: &BTreeMap<&'static str, String>) {
    let line = spot(h, cards, "line");
    right_click(h, line);
    press(h, "workspace.canvas.contextMenu.delete");
}

/// Whatever is deleted together and whichever way, the one question comes first and names every use case
/// diagram that goes, each once, also where two of the elements would each take it. Cancel leaves
/// everything, and once deleted, one Undo brings it all back.
#[test]
fn every_way_to_delete_names_the_diagrams_that_go() {
    let own = "1 use case diagram goes with it: Counting.";
    let both = "2 use case diagrams go with it: Counting, Selling.";
    let together = "2 use case diagrams go with them: Counting, Selling.";
    let shift_delete = |h: &mut Harness<'static, Shell>, _: &BTreeMap<&'static str, String>| key(h, Key::Delete, Modifiers::SHIFT);
    let in_models = |h: &mut Harness<'static, Shell>, _: &BTreeMap<&'static str, String>| {
        archforge_ui_egui::explorer::remove_selection(h.state_mut());
        h.run();
    };
    let by_menu = |h: &mut Harness<'static, Shell>, cards: &BTreeMap<&'static str, String>| {
        let card = spot(h, cards, "Till");
        right_click(h, card);
        press(h, "workspace.canvas.menu.delete");
    };
    type Way = fn(&mut Harness<'static, Shell>, &BTreeMap<&'static str, String>);
    let ways: [(&str, &[&str], Way, &str, &str); 7] = [
        ("Delete in Models", &["Shop.Desk"], in_models, both, "Desk"),
        ("a card's menu", &["Till"], by_menu, own, "Till"),
        ("Shift+Delete with one card", &["Till"], shift_delete, own, "Till"),
        ("Shift+Delete with a class and the one nested in it", &["Till", "Shop.Desk"], shift_delete, together, "2 elements"),
        ("Shift+Delete with three cards", &["Top", "Till", "Shop.Desk"], shift_delete, together, "3 elements"),
        ("Shift+Delete with a line beside the cards", &["line", "Top", "Shop.Desk"], shift_delete, together, "2 elements"),
        ("a line's menu", &["line", "Shop.Desk", "Till"], by_the_lines_menu, together, "3 elements"),
    ];
    for (way, selected, delete, line, named) in ways {
        let (mut h, made, cards) = drawn_library();
        let (there, diagrams) = (owned(doc(&h)), drawn(doc(&h)));
        let ask = |h: &mut Harness<'static, Shell>| {
            if way.ends_with("in Models") {
                select(h, &[&made[selected[0]]]);
            } else {
                click_each(h, &cards, selected);
            }
            delete(h, &cards);
            let shown = painted(h);
            assert!(shown.contains(&format!("Delete {named} from the model?")), "{way}: {shown:?}");
            assert_eq!(shown.iter().filter(|t| t.contains("use case diagram")).collect::<Vec<_>>(), [line], "{way}");
            assert_eq!(drawn(doc(h)), diagrams, "{way}: nothing goes unasked");
        };
        ask(&mut h);
        press(&mut h, "workspace.explorer.delete.cancel");
        assert_eq!(owned(doc(&h)), there, "{way}: cancelled");
        ask(&mut h);
        press(&mut h, "workspace.explorer.delete.confirm");
        assert!(h.state().explorer.delete.is_none(), "{way}");
        let left = drawn(doc(&h));
        let gone: Vec<&str> = diagrams.iter().filter(|d| !left.contains(d)).map(|(name, _)| name.as_str()).collect();
        assert!(gone.iter().all(|name| line.contains(name)) && gone.len() == line.matches(',').count() + 1, "{way}: {gone:?} went");
        undo(&mut h);
        assert_eq!((owned(doc(&h)), drawn(doc(&h))), (there, diagrams), "{way}: one Undo brings all back");
    }
}

/// Of several elements the question says what each kind of thing does, in words for several; taken off
/// the diagram alone, all of them are. A line nothing goes with is still deleted from its menu at once,
/// and so is each of several with the Delete key.
#[test]
fn several_are_deleted_or_taken_off_together() {
    let (mut h, made, cards) = drawn_library();
    let lines = |h: &Harness<'static, Shell>| painted(h).into_iter().filter(|t| t.contains(" them") || t.contains("They ")).collect::<Vec<_>>();
    click_each(&mut h, &cards, &["Top", "Shop.Desk"]);
    key(&mut h, Key::Delete, Modifiers::SHIFT);
    let wanted = [
        "They disappear from 1 diagram.",
        "1 relationship goes with them.",
        "1 nested classifier goes with them: Desk::Till.",
        "2 use case diagrams go with them: Counting, Selling.",
        "What they hold goes with them.",
    ];
    assert_eq!(lines(&h), wanted);
    press(&mut h, "workspace.explorer.delete.unplace");
    let left: Vec<&str> = cards.iter().filter(|(_, id)| doc(&h).by_uuid(Uuid::parse(id).unwrap()).is_some()).map(|(name, _)| *name).collect();
    assert_eq!(left, ["Below", "Till"], "both cards are off the diagram");
    assert!(made.values().all(|id| doc(&h).by_uuid(Uuid::parse(id).unwrap()).is_some()), "and nothing is gone from the model");
    undo(&mut h);
    // Two generalizations alone.
    let second = run(&mut h, "uml.generalization.add", json!({ "specific": made["Till"], "general": made["Top"] }));
    let d = h.state().canvas.active.unwrap().to_string();
    run(&mut h, "diagram.connect", json!({ "diagram": d, "element": second, "source": cards["Till"], "target": cards["Top"] }));
    let there = owned(doc(&h));
    for by_menu in [true, false] {
        click_each(&mut h, &cards, &["line"]);
        select(&mut h, &[&made["line"], &second]);
        if by_menu {
            by_the_lines_menu(&mut h, &cards)
        } else {
            key(&mut h, Key::Delete, Modifiers::NONE)
        }
        assert!(h.state().explorer.delete.is_none(), "by the menu: {by_menu}: nothing to ask");
        assert_eq!(h.state().canvas.toast.as_ref().map(|t| t.text.as_str()), Some("2 elements removed"), "by the menu: {by_menu}");
        let left = |id: &&String| doc(&h).by_uuid(Uuid::parse(id).unwrap()).is_some();
        assert_eq!(made.values().chain([&second]).filter(left).count(), made.len() - 1, "by the menu: {by_menu}: the two go");
        undo(&mut h);
        assert_eq!(owned(doc(&h)), there, "by the menu: {by_menu}");
    }
}

/// A package inside another hands what it holds up also when several go: the question says where to, past
/// a package that goes too, which it says is not what moves, and names only the diagrams that go.
#[test]
fn several_with_packages_say_what_moves_and_what_goes() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let shelf = run(&mut h, "uml.package.add", json!({ "name": "Shelf", "parent": made["Rooms"] }));
    run(&mut h, "uml.class.add", json!({ "package": shelf, "name": "Board" }));
    let d = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Services" }));
    for (element, x) in [(&made["Rooms"], 50), (&shelf, 300), (&made["Loan"], 550)] {
        run(&mut h, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 50, "width": 160, "height": 80 }));
    }
    for (of, name) in [(&made["Rooms"], "Moving in"), (&shelf, "Storing"), (&made["Loan"], "Lending")] {
        run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": of, "name": name }));
    }
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
    h.run();
    h.state_mut().canvas.focused = true;
    select(&mut h, &[&made["Rooms"], &shelf, &made["Loan"]]);
    key(&mut h, Key::Delete, Modifiers::SHIFT);
    let shown = painted(&h);
    for line in [
        "1 use case diagram goes with them: Lending.",
        "What else Rooms holds moves to Services.",
        "What Shelf holds moves to Services.",
        "What the others hold goes with them.",
    ] {
        assert_eq!(shown.iter().filter(|t| *t == line).count(), 1, "{line}: {shown:?}");
    }
    press(&mut h, "workspace.explorer.delete.confirm");
    let services = &made["Services"];
    let left = [("Moving in", services), ("Services", services), ("Storing", services)];
    assert_eq!(drawn(doc(&h)), left.map(|(name, of)| (name.to_string(), of.clone())));
    assert_eq!(h.state().canvas.toast.as_ref().map(|t| t.text.as_str()), Some("3 elements removed"));
}

/// A screen reader hears what goes: with the question as it opens, and each line where it stands.
#[test]
fn a_screen_reader_hears_what_goes() {
    use egui_kittest::kittest::NodeT as _;
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Shop.Desk"], "name": "Selling" }));
    asked(&mut h, &made["Shop.Desk"], None).unwrap();
    let lines = ["1 use case diagram goes with it: Selling.", "What it holds goes with it."];
    let node = |label: &str| h.root().children_recursive().filter(|n| n.accesskit_node().value().as_deref() == Some(label)).count();
    assert_eq!(lines.map(node), [1, 1]);
    let dialog = h.root().children_recursive().find(|n| n.accesskit_node().role() == egui::accesskit::Role::Dialog).unwrap();
    assert_eq!(dialog.accesskit_node().label().as_deref(), Some("Delete Desk from the model?"));
    assert_eq!(dialog.accesskit_node().description().as_deref(), Some(lines.join(" ").as_str()));
}

/// A row is found by what it shows, typed or pasted: the project's name with the names under it, the
/// signs between them, its kind. The project's name alone finds the project's row alone.
#[test]
fn a_row_is_found_by_the_path_it_shows() {
    let (mut h, _) = library(ThemeKind::Light, SIZE);
    to_details(&mut h);
    let shop = ["Commerce platform › Shop · Package", "Commerce platform › Shop › Desk · Class"];
    for (text, rows) in [
        ("commerce platform shop", &shop[..]),
        ("Commerce platform › Shop", &shop),
        ("Commerce platform › Shop · Package", &shop[..1]),
        ("Commerce platform › Shop › Desk", &shop[1..]),
        ("commerce platform", &["Commerce platform · Package"]),
        ("Commerce platform ›", &["Commerce platform · Package"]),
        (
            "commerce package",
            &["Commerce platform · Package", "Commerce platform › Services · Package", "Commerce platform › Services › Rooms · Package", shop[0]],
        ),
        ("commerce nothing", &[]),
    ] {
        for pasted in [false, true] {
            press(&mut h, OF);
            if pasted {
                h.event(Event::Paste(text.into()));
                h.run();
            } else {
                typed(&mut h, text);
            }
            assert_eq!(said(&h), rows, "{text}, pasted: {pasted}");
            tap(&mut h, Key::Escape);
        }
    }
    // Any row of the list is found by what it says.
    press(&mut h, OF);
    for row in said(&h) {
        h.event(Event::Paste(row.clone()));
        h.run();
        assert!(said(&h).contains(&row), "{row}: {:?}", said(&h));
        tap(&mut h, Key::Escape);
        press(&mut h, OF);
    }
}

/// No two rows read the same while something tells their elements apart: the holders say their kind where
/// a package and a class of one name each hold a class of one name, in the list and in the field; an
/// association class without a name reads by its ends, as in Models, with their packages where that is
/// another's name too; and what nothing tells apart is numbered. So a row is what a person takes it for,
/// and the one picked is the one made.
#[test]
fn no_two_rows_read_the_same() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let hall = run(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": "Rooms" }));
    let nested = run(&mut h, "uml.nested.add", json!({ "owner": hall, "kind": "class", "name": "Chair" }));
    let leg = run(&mut h, "uml.nested.add", json!({ "owner": nested, "kind": "class", "name": "Leg" }));
    let chair = run(&mut h, "uml.class.add", json!({ "package": made["Rooms"], "name": "Chair" }));
    run(&mut h, "uml.nested.add", json!({ "owner": chair, "kind": "class", "name": "Leg" }));
    let lend = |h: &mut Harness<'static, Shell>, to: &str, name: Option<&str>| {
        let mut p = json!({ "from": made["Desk"], "to": to });
        if let Some(name) = name {
            p["name"] = name.into();
        }
        run(h, "uml.association-class.add", p)
    };
    let sold = lend(&mut h, &made["Shop.Desk"], None);
    // Three without a name between classes of the same names, two of them between the same two, and one
    // that has that for its name.
    let other = run(&mut h, "uml.class.add", json!({ "package": made["Shop"], "name": "Loan" }));
    let [first, second] = [(); 2].map(|()| lend(&mut h, &made["Loan"], None));
    let elsewhere = lend(&mut h, &other, None);
    let named = lend(&mut h, &made["Loan"], Some("Desk → Loan"));
    select(&mut h, &[]);
    to_details(&mut h);
    press(&mut h, OF);
    let rows = said(&h);
    h.event(Event::Paste("→".into()));
    h.run();
    let by_ends = said(&h);
    assert_eq!(by_ends.len(), 5, "{by_ends:?}");
    for rows in [&rows, &by_ends] {
        let once: std::collections::BTreeSet<&String> = rows.iter().collect();
        assert_eq!(once.len(), rows.len(), "{rows:?}");
    }
    tap(&mut h, Key::Escape);
    press(&mut h, OF);
    // Each is found by what it says, the kinds of its holders among it.
    for row in &rows {
        h.event(Event::Paste(row.clone()));
        h.run();
        assert!(said(&h).contains(row), "{row}: {:?}", said(&h));
        tap(&mut h, Key::Escape);
        press(&mut h, OF);
    }
    for (row, shown, of) in [
        ("Rooms (Package) › Chair · Class", "Chair · Class · Commerce platform › Services › Rooms (Package)", &chair),
        ("Rooms (Class) › Chair · Class", "Chair · Class · Commerce platform › Services › Rooms (Class)", &nested),
        ("Rooms (Class) › Chair › Leg · Class", "Leg · Class · Commerce platform › Services › Rooms (Class) › Chair", &leg),
        ("Rooms · Class", "Rooms · Class", &hall),
        ("Desk → Desk · Association class", "Desk → Desk · Association class", &sold),
        ("Desk → Loan · Association class", "Desk → Loan · Association class", &named),
        ("Services::Desk → Shop::Loan · Association class", "Services::Desk → Shop::Loan · Association class", &elsewhere),
        (
            "Services::Desk → Services::Loan (1) · Association class",
            "Services::Desk → Services::Loan (1) · Association class · Commerce platform › Services",
            &first,
        ),
        (
            "Services::Desk → Services::Loan (2) · Association class",
            "Services::Desk → Services::Loan (2) · Association class · Commerce platform › Services",
            &second,
        ),
    ] {
        let row = format!("Commerce platform › Services › {row}");
        // Found by what it says, wherever in the list it is.
        h.event(Event::Paste(row.clone()));
        h.run();
        let (id, _) = owner_rows(&h).into_iter().find(|(_, said)| *said == row).unwrap_or_else(|| panic!("{row} in {:?}", said(&h)));
        press(&mut h, &id);
        assert_eq!(field(&h), shown);
        press(&mut h, CREATE);
        let made: Vec<String> = drawn(doc(&h)).into_iter().map(|(_, of)| of).collect();
        assert_eq!(made, [of.as_str()], "{row}");
        undo(&mut h);
        to_details(&mut h);
        press(&mut h, OF);
    }
}

/// Two without a name between the same classes, and no other like them, are numbered alone: the packages of
/// their classes would tell nobody which is which.
#[test]
fn two_between_the_same_classes_are_numbered() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    for _ in 0..2 {
        run(&mut h, "uml.association-class.add", json!({ "from": made["Desk"], "to": made["Loan"] }));
    }
    to_details(&mut h);
    press(&mut h, OF);
    h.event(Event::Paste("→".into()));
    h.run();
    assert_eq!(said(&h), [1, 2].map(|n| format!("Commerce platform › Services › Desk → Loan ({n}) · Association class")));
}

/// An element that has for its name what a number would call one without a name keeps it to itself: the
/// number is passed over, so each row, and the field once one is picked, says one element alone.
#[test]
fn a_number_that_is_a_name_already_is_passed_over() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let lend = |h: &mut Harness<'static, Shell>, name: &str| {
        run(h, "uml.association-class.add", json!({ "from": made["Desk"], "to": made["Loan"], "name": name }))
    };
    let of = [lend(&mut h, ""), lend(&mut h, "DESK → Loan (1)"), lend(&mut h, "")];
    for (n, id) in [("Desk → Loan (2)", &of[0]), ("DESK → Loan (1)", &of[1]), ("Desk → Loan (3)", &of[2])] {
        to_details(&mut h);
        press(&mut h, OF);
        h.event(Event::Paste("→".into()));
        h.run();
        let rows = owner_rows(&h);
        let row = format!("Commerce platform › Services › {n} · Association class");
        let [(at, _)] = rows.iter().filter(|(_, said)| *said == row).collect::<Vec<_>>()[..] else { panic!("one says {row}: {rows:?}") };
        assert_eq!(rows.len(), 3);
        press(&mut h, at);
        assert!(field(&h).starts_with(&format!("{n} · Association class")), "{}", field(&h));
        assert_eq!(h.state().diagrams.new.as_ref().unwrap().of.element().map(|of| of.to_string()).as_ref(), Some(id), "{n}");
        press(&mut h, "workspace.new-diagram.cancel");
    }
}

/// What is added to tell rows apart is never what another row says already. A package and a class `Rooms`,
/// and a class that has `Rooms (Class)` for its name, each hold a class `Chair`: the one in the class `Rooms`
/// is numbered, past a number that is a name there already, and so are two whose paths read alike because a
/// name has the sign between names in it. The field says the path of one called by a number, and of
/// one that has that for its name.
#[test]
fn what_tells_a_row_apart_is_no_other_rows_text() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let class = |h: &mut Harness<'static, Shell>, package: &str, name: &str| run(h, "uml.class.add", json!({ "package": package, "name": name }));
    let nested =
        |h: &mut Harness<'static, Shell>, owner: &str, name: &str| run(h, "uml.nested.add", json!({ "owner": owner, "kind": "class", "name": name }));
    let hall = class(&mut h, &made["Services"], "Rooms");
    let called = class(&mut h, &made["Services"], "Rooms (Class)");
    let in_package = class(&mut h, &made["Rooms"], "Chair");
    let [in_class, in_called] = [&hall, &called].map(|owner| nested(&mut h, owner, "Chair"));
    let first = nested(&mut h, &called, "chair (1)");
    let elsewhere = class(&mut h, &made["Shop"], "Chair (2)");
    let bench = class(&mut h, &made["Rooms"], "Bench");
    let joined = run(&mut h, "uml.package.add", json!({ "name": "Services › Rooms" }));
    let in_joined = class(&mut h, &joined, "Bench");
    select(&mut h, &[]);
    to_details(&mut h);
    press(&mut h, OF);
    let rows = said(&h);
    let once: std::collections::BTreeSet<String> = rows.iter().map(|row| row.to_lowercase()).collect();
    assert_eq!(once.len(), rows.len(), "{rows:?}");
    let path = "Commerce platform › Services › Rooms";
    for (row, shown, of) in [
        (format!("{path} (Package) › Chair · Class"), format!("Chair · Class · {path} (Package)"), &in_package),
        (format!("{path} (Class) › Chair (2) · Class"), format!("Chair (2) · Class · {path} (Class)"), &in_class),
        (format!("{path} (Class) › Chair · Class"), format!("Chair · Class · {path} (Class)"), &in_called),
        (format!("{path} (Class) › chair (1) · Class"), "chair (1) · Class".into(), &first),
        ("Commerce platform › Shop › Chair (2) · Class".into(), "Chair (2) · Class · Commerce platform › Shop".into(), &elsewhere),
        (format!("{path} › Bench (1) · Class"), format!("Bench (1) · Class · {path}"), &bench),
        (format!("{path} › Bench (2) · Class"), format!("Bench (2) · Class · {path}"), &in_joined),
    ] {
        // Found by what it says.
        h.event(Event::Paste(row.clone()));
        h.run();
        let (id, _) = owner_rows(&h).into_iter().find(|(_, said)| *said == row).unwrap_or_else(|| panic!("{row} in {:?} of {rows:?}", said(&h)));
        press(&mut h, &id);
        assert_eq!(field(&h), shown);
        assert_eq!(h.state().diagrams.new.as_ref().unwrap().of.element().map(|of| of.to_string()).as_ref(), Some(of), "{row}");
        press(&mut h, OF);
    }
}

/// The open list of `h` reads what a text field reads, in the order it came, all of it in one frame: a
/// letter taken back between two others, a paste, and what an input method composes, which is on for it
/// and filters as it is composed. The list says what is typed. The test fonts hold no Japanese or Chinese
/// glyph, so what is composed is a letter with its accent.
pub(super) fn reads_as_a_text_field(h: &mut Harness<'static, Shell>) {
    let text = |t: &str| Event::Text(t.into());
    let back = Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let composing = |t: &str| Event::Ime(egui::ImeEvent::Preedit { text: t.into(), active_range_chars: None });
    let composed = Event::Ime(egui::ImeEvent::Commit("\u{e9}".into()));
    for (sent, says) in [
        (vec![], None),
        (vec![text("d"), text("x"), back.clone(), text("e")], Some("Filter: de")),
        (vec![composing("\u{b4}")], Some("Filter: de\u{b4}")),
        (vec![composing("\u{b4}e")], Some("Filter: de\u{b4}e")),
        (vec![composed, text("b")], Some("Filter: de\u{e9}b")),
        (vec![back.clone(), back.clone(), Event::Paste("sk ›\nx".into())], Some("Filter: desk › x")),
        (vec![back; 8], None),
    ] {
        let at = format!("{sent:?}");
        h.input_mut().events.extend(sent);
        h.step();
        assert!(h.output().platform_output.ime.is_some(), "{at}: the input method is on");
        h.run();
        let shown = painted(h);
        assert_eq!(shown.iter().map(String::as_str).find(|t| t.starts_with("Filter: ")), says, "{at}");
    }
}

/// Typing into Context is typing into a text field ([`reads_as_a_text_field`]), and what is composed
/// finds the element of that name.
#[test]
fn context_reads_as_a_text_field() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    run(&mut h, "uml.class.add", json!({ "package": made["Shop"], "name": "Étage" }));
    to_details(&mut h);
    press(&mut h, OF);
    reads_as_a_text_field(&mut h);
    for event in
        [Event::Ime(egui::ImeEvent::Preedit { text: "Ét".into(), active_range_chars: None }), Event::Ime(egui::ImeEvent::Commit("Étag".into()))]
    {
        h.event(event);
        h.run();
        assert_eq!(said(&h), ["Commerce platform › Shop › Étage · Class"]);
    }
    tap(&mut h, Key::Enter);
    assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Étage", "Étage · Class"));
    assert!(h.output().platform_output.ime.is_none(), "with the list closed nothing is typed into");
}

/// The window over a model of 10,000 elements that can all have a use case diagram, 100 packages of 99
/// classes each, and the ids of those packages and of those classes.
fn elements_10_000() -> (Harness<'static, Shell>, Vec<String>, Vec<String>) {
    let mut h = workspace_harness(ThemeKind::Light, SIZE);
    let s = h.state_mut().session.as_mut().unwrap();
    let mut add = |cmd: &str, params: Json| s.execute(cmd, &params).unwrap().value["id"].as_str().unwrap().to_string();
    let (mut packages, mut classes) = (Vec::new(), Vec::new());
    for p in 0..100 {
        let package = add("uml.package.add", json!({ "name": format!("Area {p:02}") }));
        packages.push(package.clone());
        classes.extend((0..99).map(|c| add("uml.class.add", json!({ "package": package, "name": format!("Entity {p:02}{c:02}") }))));
    }
    (h, packages, classes)
}

/// The milliseconds that the slowest of the next three frames takes.
fn slowest(h: &mut Harness<'static, Shell>) -> f64 {
    [(); 3].map(|()| frame(h)).into_iter().fold(0.0, f64::max)
}

/// The milliseconds that the next frame takes.
fn frame(h: &mut Harness<'static, Shell>) -> f64 {
    let started = std::time::Instant::now();
    h.step();
    started.elapsed().as_secs_f64() * 1000.0
}

/// A probe in release: how long the window takes for a frame with Context open over a model of 10,000
/// elements that can all have a use case diagram, 100 packages of 99 classes each. Whole frames are
/// timed, drawn without a screen, so without the graphics card's part: as the kind is chosen, which reads
/// the elements, as the dialog comes to its details, as the list opens, while it stays open, and after each
/// of three letters typed and one taken back, the slowest of the three frames after each. 9 runs, and 120
/// frames for the open list. The bar is one screen refresh, 16 ms: for the 95th percentile of the open
/// list's frames, and for every other frame timed. Run with `cargo test --release -p archforge --test
/// uml_window -- --ignored --nocapture context_lists_10_000`.
#[test]
#[ignore = "a measurement, in release"]
fn context_lists_10_000_elements_within_one_screen_refresh() {
    let (mut h, _, classes) = elements_10_000();
    let last = classes.last().unwrap();
    let pressed = |h: &mut Harness<'static, Shell>, key: Key| {
        let one = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        h.input_mut().events.extend([one(true), one(false)]);
    };
    let mut times: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for _ in 0..9 {
        select(&mut h, &[last]);
        press(&mut h, "workspace.tabs.add");
        let card = rect_of(&h, &format!("workspace.new-diagram.type.{USE_CASE_DIAGRAM}")).center();
        let click = |pressed| Event::PointerButton { pos: card, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        h.input_mut().events.extend([Event::PointerMoved(card), click(true), click(false)]);
        times.entry("the kind chosen").or_default().push(slowest(&mut h));
        pressed(&mut h, Key::Enter);
        times.entry("the details shown").or_default().push(slowest(&mut h));
        assert_eq!(field(&h), "Entity 9998 · Class");
        tap(&mut h, Key::Tab);
        pressed(&mut h, Key::Enter);
        times.entry("opened").or_default().push(slowest(&mut h));
        assert!(said(&h).contains(&"Commerce platform › Area 99 › Entity 9998 · Class".to_string()), "{:?}", said(&h));
        for (letter, first) in [("e", " · Package"), ("n", " › Area 00 › Entity 0000 · Class"), ("t", " › Area 00 › Entity 0000 · Class")]
        {
            h.event(Event::Text(letter.into()));
            times.entry("a letter typed").or_default().push(slowest(&mut h));
            assert_eq!(said(&h).first(), Some(&format!("Commerce platform{first}")), "{letter}");
        }
        pressed(&mut h, Key::Backspace);
        times.entry("a letter taken back").or_default().push(slowest(&mut h));
        assert_eq!(said(&h).first().map(String::as_str), Some("Commerce platform › Area 00 › Entity 0000 · Class"));
        tap(&mut h, Key::Escape);
        tap(&mut h, Key::Escape);
    }
    to_details(&mut h);
    press(&mut h, OF);
    times.insert("open", (0..120).map(|_| frame(&mut h)).collect());
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("CONTEXT FRAMES ({build}), 10,000 elements; the bar is 16 ms:");
    let mut over = Vec::new();
    for (when, mut t) in times {
        t.sort_by(f64::total_cmp);
        let judged = if when == "open" { t[t.len() * 95 / 100] } else { t[t.len() - 1] };
        println!("{when}: median {:.3} ms, judged {judged:.3} ms, range {:.3} to {:.3} ms", t[t.len() / 2], t[0], t[t.len() - 1]);
        if judged > 16.0 {
            over.push(format!("{when}: {judged:.3} ms"));
        }
    }
    assert!(over.is_empty(), "longer than one screen refresh: {over:?}");
}

/// A probe in release: how long the window takes for a frame while an agent changes a model of 10,000
/// elements and New diagram is on its cards, where nothing of the model shows yet. The agent makes 60
/// changes of five kinds in turn: a class added, renamed, moved, removed, and that taken back. The slowest
/// of the three frames after each is timed, not the change itself. The bar is one screen refresh, 16 ms,
/// for the 95th percentile. As many changes with the dialog closed, between those, say how much of a frame
/// is the dialog's. Run with `cargo test --release -p archforge --test uml_window -- --ignored --nocapture
/// new_diagram_on_its_cards`.
#[test]
#[ignore = "a measurement, in release"]
fn new_diagram_on_its_cards_draws_beside_an_agent_within_one_screen_refresh() {
    use archforge_ui_egui::diagrams::Step;
    let (mut h, packages, classes) = elements_10_000();
    let step = |h: &Harness<'static, Shell>| h.state().diagrams.new.as_ref().map(|new| new.step);
    let [mut open, mut closed] = [Vec::new(), Vec::new()];
    for n in 0..120 {
        let on_cards = n / 5 % 2 == 0;
        if n % 10 == 0 {
            press(&mut h, "workspace.tabs.add");
            press(&mut h, &format!("workspace.new-diagram.type.{USE_CASE_DIAGRAM}"));
        } else if n % 5 == 0 {
            tap(&mut h, Key::Escape);
        }
        let (class, package) = (&classes[n * 79], &packages[n % packages.len()]);
        let (command, params) = match n % 5 {
            0 => ("uml.class.add", json!({ "package": package, "name": format!("More {n}") })),
            1 => ("uml.class.rename", json!({ "class": class, "name": format!("Other {n}") })),
            2 => ("uml.class.move", json!({ "class": class, "package": package })),
            3 => ("element.remove", json!({ "ids": [class] })),
            _ => ("edit.undo", json!({})),
        };
        archforge_ui_egui::testing::run(h.state_mut(), command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
        let took = slowest(&mut h);
        assert_eq!(step(&h), on_cards.then_some(Step::Kind));
        if on_cards { open.push(took) } else { closed.push(took) }
    }
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("CARDS BESIDE AN AGENT ({build}), 10,000 elements; the bar is 16 ms:");
    let [judged, _] = [("on the cards", open), ("without the dialog", closed)].map(|(when, mut t)| {
        t.sort_by(f64::total_cmp);
        let judged = t[t.len() * 95 / 100];
        println!("{when}: median {:.3} ms, judged {judged:.3} ms, range {:.3} to {:.3} ms", t[t.len() / 2], t[0], t[t.len() - 1]);
        judged
    });
    assert!(judged <= 16.0, "a frame after a change takes {judged:.3} ms, longer than one screen refresh");
}
