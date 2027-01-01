use super::actor_figures::with_japanese_and_chinese;
use super::actor_properties::{begin_hold, end_hold, focus, other_branch};
use super::actors::{agent, row};
use super::new_diagram::keyboard;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, library, run, select, tap, typed, with_store};
use super::*;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::{models_rows, notation_uis, said, unnamed};
use archforge_ui_egui::ux::palette;
use archforge_uml as u;
use egui::{Event, Key, Modifiers, PointerButton, Rect, vec2};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) const IN_PROPERTIES: &str = "workspace.properties.use-case.owner";
pub(super) const CURRENT: &str = "workspace.move-use-case.current";
pub(super) const OWNER: &str = "workspace.move-use-case.owner";
pub(super) const NOTE: &str = "workspace.move-use-case.note";
pub(super) const REFUSED: &str = "workspace.move-use-case.refused";
pub(super) const MOVE: &str = "workspace.move-use-case.move";
pub(super) const CHOOSE: &str = "workspace.move-use-case.choose";
pub(super) const CANCEL: &str = "workspace.move-use-case.cancel";
const TITLE: &str = "workspace.move-use-case.title";
pub(super) const HELD: &str = "workspace.move-use-case.held";

type Made = BTreeMap<&'static str, String>;
pub(super) type Window = Harness<'static, Shell>;

pub(super) fn diagrams_with(h: &mut Window, services: &str, goal: &str, names: &[&str]) -> Vec<String> {
    let add = |name: &&str| {
        let d = run(h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": services, "name": name }));
        run(h, "diagram.place", json!({ "diagram": d, "element": goal, "x": 80, "y": 80 }));
        d
    };
    names.iter().map(add).collect()
}

fn goal(h: &mut Window, owner: &str, name: &str) -> String {
    run(h, "uml.use-case.add", json!({ "owner": owner, "name": name }))
}

fn offices(theme: ThemeKind, size: egui::Vec2) -> (Window, Made) {
    let (mut h, mut made) = library(theme, size);
    let services = made["Services"].clone();
    made.insert("Kiosk", run(&mut h, "uml.class.add", json!({ "package": services, "name": "Kiosk" })));
    made.insert("Member", run(&mut h, "uml.actor.add", json!({ "package": services, "name": "Member" })));
    made.insert("Reserve", goal(&mut h, &services, "Reserve a book"));
    made.insert("Scan", goal(&mut h, &made["Reserve"], "Scan the code"));
    made.insert("Shelf", goal(&mut h, &made["Scan"], "Check the shelf"));
    made.insert("Lend", goal(&mut h, &made["Rooms"], "Lend a book"));
    made.insert("Taken", goal(&mut h, &made["Shop.Desk"], "RESERVE A BOOK"));
    for subject in ["Desk", "Kiosk"] {
        run(&mut h, "uml.use-case.subject.add", json!({ "use_case": made["Reserve"], "subject": made[subject] }));
    }
    (h, made)
}

pub(super) fn desk(theme: ThemeKind, size: egui::Vec2) -> (Window, Made, Vec<String>) {
    let (mut h, made) = offices(theme, size);
    let diagrams = diagrams_with(&mut h, &made["Services"], &made["Reserve"], &["At the desk", "At home"]);
    show_models(&mut h, &made);
    (h, made, diagrams)
}

fn show_models(h: &mut Window, made: &Made) {
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    let open = ["Services", "Shop", "Rooms", "Shop.Desk", "Reserve", "Scan"].map(|name| archforge_mof::Uuid::parse(&made[name]).unwrap());
    h.state_mut().explorer.expanded.extend(open);
    select(h, &[&made["Reserve"]]);
}

pub(super) fn is_open(h: &Window) -> bool {
    ids(h).iter().any(|id| id == CANCEL)
}

fn place(h: &Window, id: &str) -> Rect {
    use egui_kittest::kittest::NodeT as _;
    let id = archforge_ui_egui::widgets::egui_id(id).accesskit_id();
    h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id).expect("it is drawn").rect()
}

pub(super) fn listing(h: &Window) -> bool {
    ids(h).contains(&format!("{OWNER}.filter"))
}

pub(super) fn words(h: &Window, id: &str) -> Option<String> {
    said(h, id).map(|(said, ..)| said)
}

pub(super) fn title(h: &Window) -> String {
    words(h, TITLE).unwrap_or_else(|| panic!("no title in {:?}", ids(h)))
}

pub(super) fn proposed(h: &Window) -> String {
    let said = words(h, OWNER).unwrap_or_else(|| panic!("no owner in {:?}", ids(h)));
    said.split_once(": ").map(|(_, path)| path.to_string()).unwrap_or(said)
}

pub(super) fn listed(h: &Window, of: &str) -> Vec<(String, String)> {
    use egui_kittest::kittest::NodeT as _;
    let row = |id: &String| id.strip_prefix(&format!("{of}.")).is_some_and(|n| n.parse::<usize>().is_ok());
    let items = |n: &egui_kittest::Node| n.accesskit_node().role() == egui::accesskit::Role::MenuItem;
    let said: Vec<(Rect, String)> =
        h.root().children_recursive().filter(items).map(|n| (n.rect(), n.accesskit_node().label().unwrap_or_default())).collect();
    let at = |id: &str| said.iter().find(|(place, _)| place.contains(rect_of(h, id).center())).map(|(_, said)| said.clone());
    ids(h).into_iter().filter(row).map(|id| (id.clone(), at(&id).unwrap_or_else(|| panic!("{id} says nothing")))).collect()
}

fn reached(h: &Window, of: &str) -> Option<String> {
    let at = h.state().panels.menu_reached.as_ref().filter(|(menu, _)| menu == of)?.1;
    listed(h, of).into_iter().find(|(id, _)| *id == format!("{of}.{at}")).map(|(_, said)| said)
}

pub(super) fn offered(h: &Window, of: &str) -> Vec<String> {
    listed(h, of).into_iter().map(|(_, says)| says).collect()
}

pub(super) fn has_keyboard(h: &Window, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(id)))
}

pub(super) fn propose(h: &mut Window, from: &str, owner: &str) {
    let path = path_of(h, owner);
    press(h, from);
    typed(h, &path.split(" › ").map(|name| name.chars().take(12).collect::<String>()).collect::<Vec<_>>().join(" "));
    let rows = listed(h, from);
    let (row, _) = rows.iter().find(|(_, says)| says.starts_with(&format!("{path} · "))).unwrap_or_else(|| panic!("no {path}: {rows:?}"));
    press(h, &row.clone());
}

pub(super) fn path_of(h: &Window, id: &str) -> String {
    let st = doc(h);
    let up = std::iter::successors(Some(at(st, id)), |o| st.container(*o).ok().flatten().map(|(c, _)| c));
    let mut names: Vec<String> = up.filter(|o| st.class_of(*o) != Ok(archforge_core::MODEL)).map(|o| archforge_core::name_of(st, o)).collect();
    names.reverse();
    names.join(" › ")
}

pub(super) fn owner_of(h: &Window, id: &str) -> String {
    let st = doc(h);
    st.uuid(u::nesting::owner_of(st, at(st, id)).unwrap()).unwrap().to_string()
}

pub(super) fn undo_label(h: &Window) -> Option<String> {
    h.state().session.as_ref().unwrap().undo_label().map(str::to_string)
}

pub(super) fn places_in_models(h: &Window, id: &str) -> Vec<String> {
    let rows = models_rows(notation_uis(h.state()), doc(h), &h.state().explorer);
    let above = |i: usize| rows[..i].iter().rfind(|r| r.depth < rows[i].depth).map(|r| r.id.to_string()).unwrap_or_default();
    (0..rows.len()).filter(|i| rows[*i].id.to_string() == id).map(above).collect()
}

pub(super) fn in_sight(h: &Window, id: &str) -> bool {
    let row = h.state().widgets().iter().find(|w| w.id == row(id)).map(|w| w.rect);
    let filter = rect_of(h, "workspace.explorer.filter").bottom();
    row.is_some_and(|r| r[1] >= filter && r[3] <= h.ctx.content_rect().bottom() - 40.0)
}

pub(super) fn held_over(h: &mut Window, from: egui::Pos2, to: egui::Pos2) {
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run();
    h.event(Event::PointerMoved(to));
    h.run();
}

pub(super) fn let_go_at(h: &mut Window, pos: egui::Pos2) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run();
}

fn put(st: &mut archforge_mof::Store, owner: &str, prop: archforge_mof::PropId, class: archforge_mof::ClassId) -> String {
    let o = st.create(class).unwrap();
    st.push(at(st, owner), prop, archforge_mof::Value::Ref(o)).unwrap();
    st.uuid(o).unwrap().to_string()
}

fn row_centre(h: &Window, id: &str) -> egui::Pos2 {
    rect_of(h, &row(id)).center()
}

fn frame_around(h: &Window, id: &str) -> Option<egui::Color32> {
    let at = row_centre(h, id);
    let tall = |r: &Rect| r.contains(at) && r.height() < 60.0;
    rect_shapes(h).into_iter().filter(|(r, fill, stroke)| tall(r) && fill.a() == 0 && stroke.a() > 0).map(|(.., stroke)| stroke).next_back()
}

#[derive(Debug, PartialEq)]
struct Untouched {
    model: std::sync::Arc<archforge_mof::rows::Rows>,
    undo: Option<String>,
    selected: Vec<archforge_mof::Obj>,
    rows: Vec<(archforge_mof::Uuid, u8)>,
    scrolled: String,
}

fn untouched(h: &Window) -> Untouched {
    let explorer = &h.state().explorer;
    let rows = models_rows(notation_uis(h.state()), doc(h), explorer).into_iter().map(|r| (r.id, r.depth)).collect();
    let selected = h.state().session.as_ref().unwrap().view().selection.clone();
    Untouched { model: rows_now(h), undo: undo_label(h), selected, rows, scrolled: format!("{:?}", explorer.scroll.offset) }
}

const OFFERED: [&str; 18] = [
    "Commerce platform · Package",
    "Commerce platform › Services · Package",
    "Commerce platform › Services › Rooms · Package",
    "Commerce platform › Shop · Package",
    "Commerce platform › Services › Desk · Class",
    "Commerce platform › Services › Desk › Drawer · Class",
    "Commerce platform › Services › Loan · Class",
    "Commerce platform › Services › Booking · Association class",
    "Commerce platform › Services › Catalogue · Interface",
    "Commerce platform › Services › Kiosk · Class",
    "Commerce platform › Services › Member · Actor",
    "Commerce platform › Services › Rooms › Services · Class",
    "Commerce platform › Services › Rooms › Lend a book · Use case",
    "Commerce platform › Shop › Desk › RESERVE A BOOK · Use case",
    "Commerce platform › Services › Reserve a book · Use case · itself",
    "Commerce platform › Services › Reserve a book › Scan the code · Use case · inside it",
    "Commerce platform › Services › Reserve a book › Scan the code › Check the shelf · Use case · inside it",
    "Commerce platform › Shop › Desk · Class · name taken",
];

fn with_root(h: &Window, mut made: Made) -> Made {
    let root = u::commands::root_package(doc(h)).unwrap();
    made.insert("root", doc(h).uuid(root).unwrap().to_string());
    made
}

#[test]
fn owner_in_properties_offers_every_owner_and_the_refused_last() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        let before = untouched(&h);
        press(&mut h, IN_PROPERTIES);
        assert_eq!(offered(&h, IN_PROPERTIES), OFFERED, "{theme:?}");
        assert_eq!(reached(&h, IN_PROPERTIES).as_deref(), Some(OFFERED[1]), "{theme:?}: the list opens at the owner it has");
        let muted = palette(theme == ThemeKind::Dark).text_muted.into();
        let grey = listed(&h, IN_PROPERTIES).into_iter().filter(|(id, _)| first_ink(&h, rect_of(&h, id)) == Some(muted));
        assert_eq!(grey.map(|(_, says)| says).collect::<Vec<_>>(), OFFERED[14..], "{theme:?}");
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
        assert!(!is_open(&h) && untouched(&h) == before, "{theme:?}");
        press(&mut h, &format!("{IN_PROPERTIES}.1"));
        assert!(!is_open(&h) && untouched(&h) == before, "{theme:?}: the owner it has is no other");
        propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
        assert_eq!((title(&h).as_str(), proposed(&h).as_str()), ("Move Reserve a book", "Commerce platform › Services › Kiosk · Class"), "{theme:?}");
        assert_eq!(words(&h, CURRENT).as_deref(), Some("Current owner · Commerce platform › Services"), "{theme:?}");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing has moved yet");
    });
}

#[test]
fn owners_are_narrowed_by_typing_and_walked_by_keys_in_a_small_window() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, vec2(1100.0, 640.0));
        for n in 0..60 {
            run(&mut h, "uml.package.add", json!({ "name": format!("Area {n:02}") }));
        }
        select(&mut h, &[&made["Reserve"]]);
        focus(&mut h, IN_PROPERTIES);
        h.run();
        tap(&mut h, Key::Enter);
        assert_eq!(h.state().panels.menu, Some(uml_state::menus::USE_CASE_OWNER), "{theme:?}");
        typed(&mut h, "area 59");
        assert_eq!(listed(&h, IN_PROPERTIES).len(), 1, "{theme:?}: {:?}", listed(&h, IN_PROPERTIES));
        "area 59".chars().for_each(|_| tap(&mut h, Key::Backspace));
        typed(&mut h, "desk class");
        let two = offered(&h, IN_PROPERTIES);
        assert!(two.contains(&"Commerce platform › Services › Desk · Class".to_string()), "{theme:?}: {two:?}");
        assert_eq!(
            two.last().map(String::as_str),
            Some("Commerce platform › Shop › Desk · Class · name taken"),
            "{theme:?}: two of one name: {two:?}"
        );
        for _ in 1..two.len() {
            tap(&mut h, Key::ArrowDown);
        }
        tap(&mut h, Key::Enter);
        assert_eq!(
            (title(&h).as_str(), proposed(&h).as_str()),
            ("Cannot move Reserve a book", "Commerce platform › Shop › Desk · Class"),
            "{theme:?}"
        );
        tap(&mut h, Key::Escape);
        assert!(!is_open(&h) && has_keyboard(&h, IN_PROPERTIES), "{theme:?}: {:?}", keyboard(&h));
        tap(&mut h, Key::Space);
        tap(&mut h, Key::Escape);
        assert!(h.state().panels.menu.is_none() && !is_open(&h) && has_keyboard(&h, IN_PROPERTIES), "{theme:?}: {:?}", keyboard(&h));
    });
}

#[test]
fn text_and_enter_in_one_frame_pick_no_owner_that_was_not_shown() {
    let enter = [true, false].map(|pressed| egui::Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });
    let at_once = |h: &mut Window| {
        h.input_mut().events.push(egui::Event::Text("kiosk".into()));
        h.input_mut().events.extend(enter.clone());
        h.run();
    };
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        select(&mut h, &[&made["Reserve"]]);
        let before = untouched(&h);
        let kiosk = "Commerce platform › Services › Kiosk · Class";
        press(&mut h, IN_PROPERTIES);
        at_once(&mut h);
        assert_eq!((is_open(&h), offered(&h, IN_PROPERTIES)), (false, vec![kiosk.to_string()]), "{theme:?}: the list shows what it found");
        tap(&mut h, Key::Enter);
        assert_eq!((title(&h).as_str(), proposed(&h).as_str()), ("Move Reserve a book", kiosk), "{theme:?}: the next Enter picks it");

        press(&mut h, OWNER);
        typed(&mut h, "rooms");
        tap(&mut h, Key::Enter);
        let rooms = proposed(&h);
        assert_ne!(rooms, kiosk, "{theme:?}");
        press(&mut h, OWNER);
        at_once(&mut h);
        assert_eq!((proposed(&h).as_str(), offered(&h, OWNER).len(), is_open(&h)), (kiosk, 0, true), "{theme:?}: one by one, as in a form");
        press(&mut h, OWNER);
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::Enter);
        assert_eq!(proposed(&h), OFFERED[10], "{theme:?}: the arrows start at the owner proposed");
        assert_eq!(untouched(&h), before, "{theme:?}: Enter in a list never presses Move");
    });
}

#[test]
fn owners_of_one_path_are_told_apart() {
    let (mut h, made, _) = desk(ThemeKind::Light, SIZE);
    let package = run(&mut h, "uml.package.add", json!({ "name": "Kiosk", "parent": made["Services"] }));
    let inside = |owner: &str| json!({ "owner": owner, "name": "Ask" });
    run(&mut h, "uml.use-case.add", inside(&package));
    run(&mut h, "uml.use-case.add", inside(&made["Kiosk"]));
    select(&mut h, &[&made["Reserve"]]);
    press(&mut h, IN_PROPERTIES);
    let rows = listed(&h, IN_PROPERTIES);
    let said: BTreeSet<&String> = rows.iter().map(|(_, says)| says).collect();
    assert_eq!(said.len(), rows.len(), "{rows:?}");
    let asks: Vec<_> = rows.iter().filter(|(_, says)| says.contains("Ask")).collect();
    assert_eq!(asks.len(), 2, "{rows:?}");
    for (row, says) in asks {
        press(&mut h, row);
        assert_eq!(proposed(&h), *says);
        press(&mut h, MOVE);
        let closed = words(&h, IN_PROPERTIES).unwrap();
        assert_eq!(closed, format!("Owner: {says}"), "the closed field tells them apart as the list does");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        select(&mut h, &[&made["Reserve"]]);
        press(&mut h, IN_PROPERTIES);
    }
}

#[test]
fn an_owner_that_something_else_keeps_is_said_to_stay_for_now() {
    let (mut h, made, diagrams) = desk(ThemeKind::Light, SIZE);
    let theirs = run(&mut h, "uml.class.add", json!({ "package": made["Rooms"], "name": "KIOSK" }));
    let paper = run(&mut h, "uml.class.add", json!({ "package": made["Shop"], "name": "Paper" }));
    let [stock, copy] = ["Stock", "Copy"].map(|name| run(&mut h, "uml.class.add", json!({ "package": made["Shop"], "name": name })));
    run(&mut h, "uml.template-parameter.add", json!({ "classifier": stock, "name": "T" }));
    let binding = json!({ "bound": copy, "template": stock, "arguments": { "T": paper } });
    let binding = run(&mut h, "uml.template-binding.add", binding);
    let up = "Desk and Kiosk will remain subjects. Deleting Rooms will move this use case up to Services.";
    let along = "Desk and Kiosk will remain subjects. Deleting Paper will also delete this use case from 2 diagrams. \
                 2 use cases inside this one will be deleted with it.";
    let rename = ("uml.class.rename", json!({ "class": theirs, "name": "Counter" }));
    let unbind = ("element.remove", json!({ "ids": [binding] }));
    for (owner, called, says, (cmd, params)) in [(&made["Rooms"], "Rooms", up, rename), (&paper, "Paper", along, unbind)] {
        select(&mut h, &[&made["Reserve"]]);
        propose(&mut h, IN_PROPERTIES, owner);
        let kept = Some(format!("{says} For now, something else keeps {called} from being deleted."));
        assert_eq!(words(&h, NOTE), kept);
        propose(&mut h, OWNER, &made["Drawer"]);
        assert!(!words(&h, NOTE).unwrap().contains("For now"), "nothing keeps Drawer");
        propose(&mut h, OWNER, owner);
        assert_eq!(words(&h, NOTE), kept);
        press(&mut h, MOVE);
        let stays = deleted(&mut h, &made["Reserve"], &[], owner, &diagrams);
        assert!(stays.refused && !stays.goes, "{called} stays");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        select(&mut h, &[&made["Reserve"]]);
        propose(&mut h, IN_PROPERTIES, owner);
        run(&mut h, cmd, params);
        assert_eq!(words(&h, NOTE).as_deref(), Some(says), "nothing keeps {called} any more");
        press(&mut h, MOVE);
        assert!(!deleted(&mut h, &made["Reserve"], &[], owner, &diagrams).refused, "{called} goes");
        for _ in 0..2 {
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
        }
        h.run();
    }
}

#[test]
fn a_use_cases_row_let_go_on_an_owner_asks_before_it_moves() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        let before = untouched(&h);
        let p = palette(theme.is_dark());
        let (kiosk, shop) = (made["Kiosk"].clone(), made["Shop"].clone());
        for (to, moves) in [
            (&shop, true),
            (&made["Rooms"], true),
            (&kiosk, true),
            (&made["Member"], true),
            (&made["Catalogue"], true),
            (&made["Lend"], true),
            (&made["Shop.Desk"], false),
            (&made["Scan"], false),
            (&made["Shelf"], false),
        ] {
            let (from, on) = (row_centre(&h, &made["Reserve"]), row_centre(&h, to));
            held_over(&mut h, from, on);
            let frame = frame_around(&h, to);
            assert_eq!(frame, Some(egui::Color32::from(if moves { p.accent } else { p.amber })), "{theme:?}: {}", path_of(&h, to));
            assert!(!is_open(&h), "{theme:?}");
            let_go_at(&mut h, on);
            assert!(is_open(&h), "{theme:?}: {}", path_of(&h, to));
            assert!(proposed(&h).starts_with(&format!("{} · ", path_of(&h, to))), "{theme:?}: {}", proposed(&h));
            assert_eq!((title(&h).starts_with("Move "), ids(&h).contains(&MOVE.to_string())), (moves, moves), "{theme:?}: {}", path_of(&h, to));
            assert_eq!(rows_now(&h), before.model, "{theme:?}: nothing has moved yet");
            tap(&mut h, Key::Escape);
            assert_eq!((is_open(&h), untouched(&h) == before), (false, true), "{theme:?}: {}", path_of(&h, to));
        }
        let elsewhere = run(&mut h, "uml.attribute.add", json!({ "class": kiosk, "name": "slots" }));
        h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&kiosk).unwrap());
        select(&mut h, &[&made["Reserve"]]);
        let before = untouched(&h);
        for (from, to) in [(&made["Reserve"], &made["Services"]), (&made["Reserve"], &elsewhere), (&made["Loan"], &made["Reserve"])] {
            let (from, on) = (row_centre(&h, from), row_centre(&h, to));
            held_over(&mut h, from, on);
            assert_eq!(frame_around(&h, to).filter(|c| [p.accent, p.amber].map(egui::Color32::from).contains(c)), None, "{theme:?}: {to}");
            let_go_at(&mut h, on);
            assert!(!is_open(&h) && rows_now(&h) == before.model, "{theme:?}: {to}");
        }
    });
}

struct After {
    goes: bool,
    up_to: Option<String>,
    refused: bool,
    figures_gone: usize,
    inside_gone: usize,
    subjects: Vec<String>,
}

fn alive(h: &Window, id: &str) -> bool {
    let st = doc(h);
    archforge_mof::Uuid::parse(id).and_then(|id| st.by_uuid(id)).is_some_and(|o| st.is_alive(o))
}

fn diagrams_showing(h: &mut Window, goal: &str, diagrams: &[String]) -> usize {
    let shows = |d: &&String| {
        let read = agent(h, "diagram.get", json!({ "diagram": d }));
        read["nodes"].as_array().unwrap().iter().any(|n| n["element"] == json!(goal))
    };
    diagrams.iter().filter(shows).count()
}

fn subjects(h: &mut Window, goal: &str) -> Vec<String> {
    let listed = agent(h, "uml.use-case.list", json!({}));
    let this = listed["use_cases"].as_array().unwrap().iter().find(|g| g["id"] == json!(goal)).unwrap().clone();
    this["subjects"].as_array().unwrap().iter().map(|s| s["name"].as_str().unwrap().to_string()).collect()
}

fn deleted(h: &mut Window, goal: &str, inside: &[&String], owner: &str, diagrams: &[String]) -> After {
    let (shown, name, was) = (diagrams_showing(h, goal, diagrams), subjects(h, goal), owner_of(h, goal));
    assert_eq!(was, owner, "it moved there");
    let there = inside.iter().filter(|id| alive(h, id)).count();
    let refused = archforge_ui_egui::testing::run(h.state_mut(), "element.remove", json!({ "ids": [owner] })).is_err();
    h.run();
    let goes = !alive(h, goal);
    let left = if goes { 0 } else { diagrams_showing(h, goal, diagrams) };
    let up_to = (!goes && !refused).then(|| owner_of(h, goal)).map(|up| path_of(h, &up).rsplit(" › ").next().unwrap().to_string());
    let inside_gone = there - inside.iter().filter(|id| alive(h, id)).count();
    After { goes, up_to, refused, figures_gone: shown - left, inside_gone, subjects: name }
}

fn expected(owner: &str, goal: &str, above: &str, root: bool, after: &After) -> String {
    let many = |n: usize, one: &str| if n == 1 { format!("{n} {one}") } else { format!("{n} {one}s") };
    let subjects = match &after.subjects[..] {
        [] => String::new(),
        [one] => format!("{one} will remain a subject. "),
        [one, two] => format!("{one} and {two} will remain subjects. "),
        [one, two, three] => format!("{one}, {two} and {three} will remain subjects. "),
        all => format!("Its {} subjects will remain subjects. ", all.len()),
    };
    let deletion = match (after.goes, after.refused, after.figures_gone, &after.up_to) {
        (true, false, 0, _) => format!("Deleting {owner} will also delete this use case."),
        (true, false, n, _) => format!("Deleting {owner} will also delete this use case from {}.", many(n, "diagram")),
        (false, true, 0, _) if root => format!("{owner} can never be deleted."),
        (false, true, 0, _) => format!("{owner} cannot be deleted while {above} also has a use case named {goal}."),
        (false, false, 0, Some(up)) => format!("Deleting {owner} will move this use case up to {up}."),
        _ => panic!("{owner}: nothing the dialog can say"),
    };
    let inside = match after.inside_gone {
        0 => String::new(),
        1 => " 1 use case inside this one will be deleted with it.".into(),
        n => format!(" {n} use cases inside this one will be deleted with it."),
    };
    format!("{subjects}{deletion}{inside}")
}

#[test]
fn what_is_said_of_deleting_an_owner_is_what_then_happens() {
    let owners = ["root", "Services", "Rooms", "Shop", "Desk", "Drawer", "Booking", "Catalogue", "Kiosk", "Member", "Lend", "Loans", "Kinds", "Till"];
    let mut seen = BTreeSet::new();
    for (goal, shown) in [("Reserve", 0), ("Reserve", 1), ("Reserve", 2), ("Scan", 1), ("Shelf", 0), ("Lend", 2)] {
        for owner in owners.into_iter().filter(|owner| *owner != goal) {
            let (mut h, made) = offices(ThemeKind::Light, SIZE);
            let mut made = with_root(&h, made);
            made.insert("Kinds", run(&mut h, "uml.enumeration.add", json!({ "package": made["Shop"], "name": "Kinds" })));
            made.insert("Loans", run(&mut h, "uml.package.add", json!({ "parent": made["Services"], "name": "Loans" })));
            made.insert("Till", run(&mut h, "uml.component.add", json!({ "package": made["Shop"], "name": "Till" })));
            let more = if goal == "Lend" { 4 } else { shown };
            for subject in ["Loan", "Drawer", "Rooms.Services", "Shop.Desk"].into_iter().take(more) {
                run(&mut h, "uml.use-case.subject.add", json!({ "use_case": made[goal], "subject": made[subject] }));
            }
            let diagrams = diagrams_with(&mut h, &made["root"], &made[goal], &["One", "Two"][..shown]);
            show_models(&mut h, &made);
            select(&mut h, &[&made[goal]]);
            if owner_of(&h, &made[goal]) == made[owner] {
                continue;
            }
            propose(&mut h, IN_PROPERTIES, &made[owner]);
            let Some(note) = words(&h, NOTE) else {
                assert!(
                    u::use_cases::owner_problem(doc(&h), Some(at(doc(&h), &made[goal])), "", at(doc(&h), &made[owner])).is_some(),
                    "{goal} to {owner}"
                );
                continue;
            };
            let inside: Vec<&String> = match goal {
                "Reserve" => vec![&made["Scan"], &made["Shelf"]],
                "Scan" => vec![&made["Shelf"]],
                _ => vec![],
            };
            press(&mut h, MOVE);
            assert!(!is_open(&h), "{goal} to {owner}: {:?}", words(&h, REFUSED));
            let name = archforge_core::name_of(doc(&h), at(doc(&h), &made[goal]));
            let called = archforge_core::name_of(doc(&h), at(doc(&h), &made[owner]));
            let after = deleted(&mut h, &made[goal], &inside, &made[owner], &diagrams);
            assert_eq!(note, expected(&called, &name, "Services", owner == "root", &after), "{goal} to {owner}, on {shown} diagrams");
            seen.insert((after.goes, after.up_to.is_some(), after.refused, after.figures_gone, after.inside_gone.min(2)));
        }
    }
    assert_eq!(seen.len(), 8, "{seen:?}");
}

#[test]
fn a_package_whose_parent_has_the_name_already_is_said_to_stay() {
    let (mut h, made, _) = desk(ThemeKind::Light, SIZE);
    let ask = goal(&mut h, &made["Shop"], "Ask");
    goal(&mut h, &made["Services"], "ASK");
    select(&mut h, &[&ask]);
    propose(&mut h, IN_PROPERTIES, &made["Rooms"]);
    assert_eq!(words(&h, NOTE).as_deref(), Some("Rooms cannot be deleted while Services also has a use case named Ask."));
    press(&mut h, MOVE);
    let after = deleted(&mut h, &ask, &[], &made["Rooms"], &[]);
    assert_eq!(words(&h, NOTE), None);
    assert_eq!(expected("Rooms", "Ask", "Services", false, &after), "Rooms cannot be deleted while Services also has a use case named Ask.");
}

#[test]
fn the_words_follow_the_owner_picked() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
        let gone = "2 use cases inside this one will be deleted with it.";
        let to_kiosk = format!("Desk and Kiosk will remain subjects. Deleting Kiosk will also delete this use case from 2 diagrams. {gone}");
        assert_eq!(words(&h, NOTE), Some(to_kiosk.clone()), "{theme:?}");
        let card = |h: &Window| (place(h, TITLE).min, rect_of(h, OWNER), rect_of(h, CANCEL).y_range());
        let place = card(&h);
        propose(&mut h, OWNER, &made["Rooms"]);
        let to_rooms = "Desk and Kiosk will remain subjects. Deleting Rooms will move this use case up to Services.";
        assert_eq!(words(&h, NOTE).as_deref(), Some(to_rooms), "{theme:?}");
        assert_eq!(card(&h), place, "{theme:?}: the dialog stays where it is");
        propose(&mut h, OWNER, &made["Reserve"]);
        assert_eq!((words(&h, NOTE), title(&h).as_str()), (None, "Cannot move Reserve a book"), "{theme:?}");
        assert_eq!(card(&h), place, "{theme:?}: in either look");
        propose(&mut h, OWNER, &made["Kiosk"]);
        assert_eq!((words(&h, NOTE), title(&h).as_str()), (Some(to_kiosk), "Move Reserve a book"), "{theme:?}");
    });
}

#[test]
fn a_move_is_one_step_and_the_use_case_stays_selected_and_in_sight() {
    in_both_appearances(|theme| {
        let (mut h, made, diagrams) = desk(theme, vec2(1280.0, 700.0));
        for n in 0..40 {
            run(&mut h, "uml.package.add", json!({ "name": format!("Area {n:02}") }));
        }
        let zone = run(&mut h, "uml.package.add", json!({ "name": "Zone" }));
        let last = run(&mut h, "uml.class.add", json!({ "package": zone, "name": "Last" }));
        select(&mut h, &[&made["Reserve"]]);
        let (before, steps) = (rows_now(&h), undo_label(&h));
        focus(&mut h, IN_PROPERTIES);
        h.run();
        tap(&mut h, Key::Enter);
        typed(&mut h, "last");
        tap(&mut h, Key::Enter);
        assert!(has_keyboard(&h, MOVE), "{theme:?}: {:?}", keyboard(&h));
        tap(&mut h, Key::Enter);
        assert!(!is_open(&h), "{theme:?}");
        assert_eq!(owner_of(&h, &made["Reserve"]), last, "{theme:?}");
        assert_ne!(undo_label(&h), steps, "{theme:?}");
        let check = |h: &mut Window, owner: &str, what: &str| {
            let selected = h.state().session.as_ref().unwrap().view().selection.clone();
            assert_eq!(selected, [at(doc(h), &made["Reserve"])], "{theme:?}: {what}");
            assert_eq!(places_in_models(h, &made["Reserve"]), [owner.to_string()], "{theme:?}: {what}: once, under its owner");
            assert!(in_sight(h, &made["Reserve"]), "{theme:?}: {what}: {:?}", rect_of(h, &row(&made["Reserve"])));
            assert_eq!(diagrams_showing(h, &made["Reserve"], &diagrams), 2, "{theme:?}: {what}");
        };
        check(&mut h, &last, "moved");
        assert!(has_keyboard(&h, IN_PROPERTIES), "{theme:?}: {:?}", keyboard(&h));
        let moved = rows_now(&h);
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!((rows_now(&h) == before, undo_label(&h)), (true, steps), "{theme:?}: one step");
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        assert_eq!(rows_now(&h), moved, "{theme:?}");
    });
}

#[test]
fn a_row_dropped_and_moved_stays_selected_in_models() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        select(&mut h, &[&made["Loan"]]);
        h.state_mut().explorer.expanded.remove(&archforge_mof::Uuid::parse(&made["Kiosk"]).unwrap());
        h.run();
        let (from, to) = (row_centre(&h, &made["Reserve"]), row_centre(&h, &made["Kiosk"]));
        drag(&mut h, from, to);
        press(&mut h, MOVE);
        let selected = h.state().session.as_ref().unwrap().view().selection.clone();
        assert_eq!(selected, [at(doc(&h), &made["Reserve"])], "{theme:?}");
        assert_eq!(places_in_models(&h, &made["Reserve"]), [made["Kiosk"].clone()], "{theme:?}");
        assert!(in_sight(&h, &made["Reserve"]), "{theme:?}");
        assert_eq!(keyboard(&h), None, "{theme:?}: Models has the keys");
        key(&mut h, Key::Z, Modifiers::COMMAND);
        assert_eq!(owner_of(&h, &made["Reserve"]), made["Services"], "{theme:?}");
    });
}

#[test]
fn a_refused_owner_is_said_with_the_reason_and_another_is_chosen() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        let outside = "Choose a package or another classifier outside this use case.";
        let before = untouched(&h);
        for (to, says) in [
            ("Reserve", format!("A use case cannot own itself. {outside}")),
            ("Scan", format!("Scan the code is inside this use case, so it cannot own it. {outside}")),
            ("Shelf", format!("Check the shelf is inside this use case, so it cannot own it. {outside}")),
            ("Shop.Desk", "Desk already has a use case named RESERVE A BOOK. Choose another owner.".to_string()),
        ] {
            for by_mouse in [true, false] {
                propose(&mut h, IN_PROPERTIES, &made[to]);
                assert_eq!((title(&h).as_str(), words(&h, REFUSED)), ("Cannot move Reserve a book", Some(says.clone())), "{theme:?}: {to}");
                assert_eq!(words(&h, CURRENT).as_deref(), Some("Commerce platform › Services › Reserve a book"), "{theme:?}: {to}");
                assert!(words(&h, OWNER).unwrap().starts_with("Proposed owner: "), "{theme:?}: {to}");
                assert_eq!((words(&h, MOVE), words(&h, NOTE), unnamed(&h)), (None, None, vec![]), "{theme:?}: {to}");
                assert!(has_keyboard(&h, CHOOSE), "{theme:?}: {to}: {:?}", keyboard(&h));
                if by_mouse {
                    press(&mut h, CHOOSE);
                } else {
                    tap(&mut h, Key::Enter);
                }
                assert!(listing(&h), "{theme:?}: {to}, by the mouse {by_mouse}");
                let rows = offered(&h, OWNER);
                assert!(rows.len() > 12 && OFFERED.windows(rows.len()).any(|part| part == rows), "{theme:?}: {to}: {rows:?}");
                typed(&mut h, "kiosk");
                tap(&mut h, Key::Enter);
                assert_eq!((title(&h).as_str(), words(&h, REFUSED)), ("Move Reserve a book", None), "{theme:?}: {to}");
                assert!(has_keyboard(&h, OWNER), "{theme:?}: {to}: the key that chose does not move: {:?}", keyboard(&h));
                assert_eq!(untouched(&h), before, "{theme:?}: {to}");
                tap(&mut h, Key::Escape);
                assert_eq!((is_open(&h), untouched(&h) == before), (false, true), "{theme:?}: {to}");
            }
        }
    });
}

#[test]
fn a_move_that_would_strand_a_stereotype_is_refused_before_it_is_tried() {
    let (h, made) = offices(ThemeKind::Light, SIZE);
    let mut general = String::new();
    let mut h = with_store(&h, ThemeKind::Light, SIZE, |st| {
        general = put(st, &made["Scan"], u::classifier::GENERALIZATION, u::GENERALIZATION);
        let to = archforge_mof::Value::Ref(at(st, &made["Lend"]));
        st.set(at(st, &general), u::generalization::GENERAL, to).unwrap();
    });
    show_models(&mut h, &made);
    let profile = run(&mut h, "uml.profile.add", json!({ "name": "Access" }));
    let kind = run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "Public", "extends": ["Generalization"] }));
    run(&mut h, "uml.profile.apply", json!({ "package": made["Services"], "profile": profile }));
    run(&mut h, "uml.stereotype.apply", json!({ "element": general, "stereotype": kind }));
    select(&mut h, &[&made["Reserve"]]);
    press(&mut h, IN_PROPERTIES);
    let rows = offered(&h, IN_PROPERTIES);
    let refused = rows.iter().position(|says| says.ends_with("Shop · Package · profile not applied")).unwrap_or_else(|| panic!("{rows:?}"));
    let allowed = rows.iter().rposition(|says| says.matches(" · ").count() == 1).unwrap();
    assert!(refused > allowed, "it stands with the refused ones: {rows:?}");
    tap(&mut h, Key::Escape);
    let (from, to) = (row_centre(&h, &made["Reserve"]), row_centre(&h, &made["Shop"]));
    held_over(&mut h, from, to);
    assert_eq!(frame_around(&h, &made["Shop"]), Some(egui::Color32::from(palette(false).amber)));
    let_go_at(&mut h, to);
    let why = words(&h, REFUSED).unwrap();
    assert!(why.contains("«Public»") && title(&h) == "Cannot move Reserve a book", "{why}");
    let move_it = json!({ "use_case": made["Reserve"], "owner": made["Shop"] });
    assert_eq!(archforge_ui_egui::testing::run(h.state_mut(), "uml.use-case.move", move_it).err(), Some(why), "what the engine says");
    run(&mut h, "uml.profile.apply", json!({ "package": made["Shop"], "profile": profile }));
    assert_eq!(title(&h), "Move Reserve a book", "applied there meanwhile");
    press(&mut h, MOVE);
    assert_eq!(owner_of(&h, &made["Reserve"]), made["Shop"]);
}

#[test]
fn leaving_the_dialog_leaves_everything_as_it_was() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, vec2(1280.0, 760.0));
        h.state_mut().explorer.scroll.offset = 40.0;
        h.run();
        let before = untouched(&h);
        for from in ["Models", "the mouse", "the keyboard"] {
            for way in ["Escape", "Cancel", "Enter on Cancel", "Space on Cancel"] {
                for to in ["Kiosk", "Scan"] {
                    match from {
                        "Models" => {
                            let (from, on) = (row_centre(&h, &made["Reserve"]), row_centre(&h, &made[to]));
                            drag(&mut h, from, on);
                        }
                        "the mouse" => propose(&mut h, IN_PROPERTIES, &made[to]),
                        _ => {
                            focus(&mut h, IN_PROPERTIES);
                            tap(&mut h, Key::Enter);
                            let path = path_of(&h, &made[to]);
                            typed(&mut h, &path);
                            tap(&mut h, Key::Enter);
                        }
                    }
                    assert!(proposed(&h).starts_with(&path_of(&h, &made[to])), "{theme:?}: {from}, {way}, {to}: {}", proposed(&h));
                    assert!(is_open(&h), "{theme:?}: {way}, {to}");
                    match way {
                        "Escape" => tap(&mut h, Key::Escape),
                        "Cancel" => press(&mut h, CANCEL),
                        other => {
                            tap(&mut h, Key::Tab);
                            assert!(has_keyboard(&h, CANCEL), "{theme:?}: {way}, {to}: {:?}", keyboard(&h));
                            tap(&mut h, if other.starts_with("Enter") { Key::Enter } else { Key::Space });
                        }
                    }
                    assert!(!is_open(&h), "{theme:?}: {way}, {to}");
                    assert_eq!(untouched(&h), before, "{theme:?}: {way}, {to}");
                    let there = (from == "the keyboard").then(|| IN_PROPERTIES.to_string());
                    assert_eq!(keyboard(&h), there, "{theme:?}: {from}, {way}, {to}");
                }
            }
        }
    });
}

#[test]
fn nothing_behind_the_dialog_is_reached() {
    in_both_appearances(|theme| {
        let (mut h, made, diagrams) = desk(theme, SIZE);
        archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagrams[0]).unwrap());
        select(&mut h, &[&made["Reserve"]]);
        for to in ["Kiosk", "Scan"] {
            propose(&mut h, IN_PROPERTIES, &made[to]);
            let before = untouched(&h);
            let spots =
                [row_centre(&h, &made["Loan"]), rect_of(&h, "workspace.canvas").left_top() + vec2(30.0, 60.0), rect_of(&h, IN_PROPERTIES).center()];
            for spot in spots {
                click(&mut h, spot);
                assert!(is_open(&h) && untouched(&h) == before && h.state().panels.menu.is_none(), "{theme:?}: {to}: a click at {spot:?}");
                let has = keyboard(&h).unwrap_or_default();
                assert!([OWNER, MOVE, CHOOSE, CANCEL].contains(&has.as_str()), "{theme:?}: {to}: the keyboard stays in the dialog: {has}");
            }
            for (pressed, modifiers) in [
                (Key::Z, Modifiers::COMMAND),
                (Key::Z, Modifiers::COMMAND | Modifiers::SHIFT),
                (Key::Delete, Modifiers::NONE),
                (Key::Backspace, Modifiers::NONE),
                (Key::ArrowDown, Modifiers::NONE),
                (Key::ArrowUp, Modifiers::NONE),
                (Key::A, Modifiers::COMMAND),
                (Key::K, Modifiers::COMMAND),
                (Key::N, Modifiers::COMMAND),
                (Key::W, Modifiers::COMMAND),
                (Key::F2, Modifiers::NONE),
            ] {
                key(&mut h, pressed, modifiers);
                assert!(is_open(&h) && untouched(&h) == before, "{theme:?}: {to}: {modifiers:?} {pressed:?}");
            }
            let primary = if to == "Kiosk" { MOVE } else { CHOOSE };
            focus(&mut h, OWNER);
            h.run();
            let mut walked = Vec::new();
            for _ in 0..4 {
                walked.push(keyboard(&h).unwrap_or_default());
                tap(&mut h, Key::Tab);
            }
            assert_eq!(walked, [OWNER, primary, CANCEL, OWNER], "{theme:?}: {to}");
            for wanted in [OWNER, CANCEL, primary] {
                key(&mut h, Key::Tab, Modifiers::SHIFT);
                assert_eq!(keyboard(&h).as_deref(), Some(wanted), "{theme:?}: {to}: back");
            }
            tap(&mut h, Key::Escape);
        }
    });
}

#[test]
fn what_an_agent_changes_shows_in_the_open_dialog() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
        let tell = |h: &mut Window, command: &str, params: Json| _ = agent(h, command, params);
        tell(&mut h, "uml.use-case.rename", json!({ "use_case": made["Reserve"], "name": "Reserve a seat" }));
        assert_eq!(title(&h), "Move Reserve a seat", "{theme:?}");
        tell(&mut h, "uml.class.rename", json!({ "class": made["Kiosk"], "name": "Terminal" }));
        assert_eq!(proposed(&h), "Commerce platform › Services › Terminal · Class", "{theme:?}");
        assert!(words(&h, NOTE).unwrap().starts_with("Desk and Terminal will remain subjects. Deleting Terminal will"), "{theme:?}");
        tell(&mut h, "uml.class.move", json!({ "class": made["Kiosk"], "package": made["Shop"] }));
        assert_eq!(proposed(&h), "Commerce platform › Shop › Terminal · Class", "{theme:?}");
        tell(&mut h, "uml.package.rename", json!({ "package": made["Services"], "name": "Library" }));
        assert_eq!(words(&h, CURRENT).as_deref(), Some("Current owner · Commerce platform › Library"), "{theme:?}");
        tell(&mut h, "uml.use-case.move", json!({ "use_case": made["Reserve"], "owner": made["Member"] }));
        assert_eq!(words(&h, CURRENT).as_deref(), Some("Current owner · Commerce platform › Library › Member"), "{theme:?}");
        tell(&mut h, "element.remove", json!({ "ids": [made["Desk"]] }));
        assert!(words(&h, NOTE).unwrap().starts_with("Terminal will remain a subject. "), "{theme:?}: {:?}", words(&h, NOTE));
        let theirs =
            agent(&mut h, "uml.use-case.add", json!({ "owner": made["Kiosk"], "name": "reserve a SEAT" }))["id"].as_str().unwrap().to_string();
        let taken = "Terminal already has a use case named reserve a SEAT. Choose another owner.";
        assert_eq!(words(&h, REFUSED).as_deref(), Some(taken), "{theme:?}");
        assert!(has_keyboard(&h, OWNER) || has_keyboard(&h, CHOOSE), "{theme:?}: {:?}", keyboard(&h));
        tell(&mut h, "uml.use-case.rename", json!({ "use_case": theirs, "name": "Ask" }));
        assert_eq!((title(&h).as_str(), words(&h, REFUSED)), ("Move Reserve a seat", None), "{theme:?}: free again");
        assert!(!has_keyboard(&h, MOVE), "{theme:?}: a key pressed for the other look does not move");
        tell(&mut h, "uml.use-case.move", json!({ "use_case": made["Reserve"], "owner": made["Kiosk"] }));
        assert_eq!(words(&h, REFUSED).as_deref(), Some("Terminal owns this use case already. Choose another owner."), "{theme:?}");
        tell(&mut h, "uml.use-case.move", json!({ "use_case": made["Reserve"], "owner": made["Services"] }));
        tell(&mut h, "element.remove", json!({ "ids": [made["Kiosk"]] }));
        assert_eq!(words(&h, REFUSED).as_deref(), Some("Terminal was removed. Choose another owner."), "{theme:?}");
        assert_eq!((proposed(&h).as_str(), title(&h).as_str()), ("Choose an owner", "Cannot move Reserve a seat"), "{theme:?}");
        let other = agent(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": "Terminal" }))["id"].as_str().unwrap().to_string();
        assert_eq!(words(&h, REFUSED).as_deref(), Some("Terminal was removed. Choose another owner."), "{theme:?}: another of its name is not it");
        let before = rows_now(&h);
        press(&mut h, CHOOSE);
        assert_eq!(rows_now(&h), before, "{theme:?}");
        typed(&mut h, "terminal");
        tap(&mut h, Key::Enter);
        press(&mut h, MOVE);
        assert_eq!(owner_of(&h, &made["Reserve"]), other, "{theme:?}");
    });
}

#[test]
fn an_owner_removed_and_brought_back_by_an_agent_is_proposed_no_more() {
    let (mut h, made, _) = desk(ThemeKind::Light, SIZE);
    propose(&mut h, IN_PROPERTIES, &made["Loan"]);
    agent(&mut h, "element.remove", json!({ "ids": [made["Loan"]] }));
    assert!(words(&h, REFUSED).is_some());
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(words(&h, REFUSED).as_deref(), Some("Loan was removed. Choose another owner."));
    propose(&mut h, OWNER, &made["Loan"]);
    press(&mut h, MOVE);
    assert_eq!(owner_of(&h, &made["Reserve"]), made["Loan"]);
}

#[test]
fn the_dialog_closes_with_a_notice_when_the_use_case_goes() {
    in_both_appearances(|theme| {
        for (listing, removed) in [(false, "Reserve"), (true, "Reserve"), (false, "Desk")] {
            let (mut h, made, _) = desk(theme, SIZE);
            let goal = if removed == "Desk" { goal(&mut h, &made["Desk"], "Ask") } else { made["Reserve"].clone() };
            select(&mut h, &[&goal]);
            propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
            if listing {
                press(&mut h, OWNER);
            }
            agent(&mut h, "element.remove", json!({ "ids": [made[removed]] }));
            assert!(!is_open(&h), "{theme:?}: {removed}");
            let notice = "The use case was removed, so nothing was moved.";
            assert_eq!(h.state().canvas.notice.as_deref(), Some(notice), "{theme:?}: {removed}");
            assert!(h.state().panels.menu.is_none(), "{theme:?}: {removed}: no list stays");
            select(&mut h, &[&made["Loan"]]);
            tap(&mut h, Key::Delete);
            assert!(!alive(&h, &made["Loan"]) || !delete_dialogs(&h).is_empty(), "{theme:?}: {removed}: the keys work again");
        }
    });
}

fn delete_dialogs(h: &Window) -> Vec<String> {
    painted(h).into_iter().filter(|t| t.starts_with("Delete ")).collect()
}

#[test]
fn the_open_list_follows_what_an_agent_does() {
    let (mut h, made, _) = desk(ThemeKind::Light, SIZE);
    propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
    press(&mut h, OWNER);
    let hall = agent(&mut h, "uml.package.add", json!({ "name": "Hall" }))["id"].as_str().unwrap().to_string();
    agent(&mut h, "element.remove", json!({ "ids": [made["Catalogue"]] }));
    let rows = offered(&h, OWNER);
    let has = |path: &str| rows.contains(&format!("Commerce platform › {path}"));
    assert_eq!((has("Hall · Package"), has("Services › Catalogue · Interface")), (true, false), "{rows:?}");
    typed(&mut h, "hall");
    agent(&mut h, "uml.package.rename", json!({ "package": hall, "name": "Lobby" }));
    assert_eq!(offered(&h, OWNER), Vec::<String>::new());
    tap(&mut h, Key::Enter);
    assert_eq!(proposed(&h), "Commerce platform › Services › Kiosk · Class", "a row that is gone is not picked");
}

#[test]
fn the_dialog_waits_while_the_project_is_busy_and_goes_with_a_switch() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
        let before = rows_now(&h);
        for ending in ["a switch refused", "a version not read"] {
            begin_hold(&mut h, ending);
            assert_eq!(words(&h, HELD).as_deref(), Some("The project is busy"), "{theme:?}: {ending}");
            let at = rect_of(&h, MOVE).center();
            click(&mut h, at);
            focus(&mut h, MOVE);
            tap(&mut h, Key::Enter);
            assert!(is_open(&h) && rows_now(&h) == before, "{theme:?}: {ending}");
            end_hold(&mut h, &host, ending);
            assert_eq!((words(&h, HELD), title(&h).as_str()), (None, "Move Reserve a book"), "{theme:?}: {ending}");
        }
        begin_hold(&mut h, "a switch refused");
        other_branch(&mut h, &host, before.clone());
        assert!(!is_open(&h), "{theme:?}: another branch");
        assert_eq!(h.state().canvas.notice, None, "{theme:?}: nothing to say of it");
        select(&mut h, &[&made["Reserve"]]);
        propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
        h.state_mut().open_project(archforge_ui_egui::Opened {
            name: "Another".into(),
            path: "/tmp/Another.archforge".into(),
            model: Some(before.clone()),
            ..Default::default()
        });
        h.run();
        assert!(!is_open(&h), "{theme:?}: another project");
        h.state_mut().activate(0);
        h.run();
        assert_eq!(rows_now(&h), before, "{theme:?}: back in the first project");
        assert!(!is_open(&h), "{theme:?}: it does not come back with its project");
    });
}

#[test]
fn a_version_is_shown_without_the_dialog_and_current_work_has_it_again() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = desk(theme, SIZE);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let there = rows_now(&h);
        propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
        begin_hold(&mut h, "a version read");
        assert_eq!(words(&h, HELD).as_deref(), Some("The project is busy"), "{theme:?}");
        host.reads.lock().unwrap().remove(0).1.send(Ok(there.clone())).unwrap();
        h.steps(4);
        assert!(h.state().viewing().is_some() && !is_open(&h), "{theme:?}: the version is shown without it");
        assert!(h.state_mut().back_to_current_work());
        h.run();
        assert_eq!((title(&h).as_str(), words(&h, HELD)), ("Move Reserve a book", None), "{theme:?}");
        assert!(*rows_now(&h) == *there, "{theme:?}: nothing moved");
        press(&mut h, MOVE);
        assert_eq!(owner_of(&h, &made["Reserve"]), made["Kiosk"], "{theme:?}");
    });
}

#[test]
fn undo_and_redo_by_hand_from_models_and_from_the_canvas() {
    in_both_appearances(|theme| {
        for from_canvas in [false, true] {
            let (mut h, made, diagrams) = desk(theme, SIZE);
            archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagrams[0]).unwrap());
            h.run();
            select(&mut h, &[&made["Reserve"]]);
            let before = rows_now(&h);
            propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
            press(&mut h, MOVE);
            let moved = rows_now(&h);
            if from_canvas {
                let spot = rect_of(&h, "workspace.canvas").left_top() + vec2(24.0, 24.0);
                click(&mut h, spot);
            } else {
                press(&mut h, &row(&made["Loan"]));
            }
            for round in 0..2 {
                key(&mut h, Key::Z, Modifiers::COMMAND);
                assert_eq!(rows_now(&h), before, "{theme:?}: {from_canvas}, {round}");
                assert_eq!(diagrams_showing(&mut h, &made["Reserve"], &diagrams), 2, "{theme:?}: {from_canvas}, {round}");
                assert_eq!(places_in_models(&h, &made["Reserve"]), [made["Services"].clone()], "{theme:?}: {from_canvas}, {round}");
                key(&mut h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
                assert_eq!(rows_now(&h), moved, "{theme:?}: {from_canvas}, {round}");
                h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&made["Kiosk"]).unwrap());
                h.run();
                assert_eq!(diagrams_showing(&mut h, &made["Reserve"], &diagrams), 2, "{theme:?}: {from_canvas}, {round}");
                assert_eq!(places_in_models(&h, &made["Reserve"]), [made["Kiosk"].clone()], "{theme:?}: {from_canvas}, {round}");
            }
        }
    });
}

#[test]
fn long_names_and_every_language_keep_to_the_dialog() {
    let long = "Remind the members of the reading club of every book that is due back this week or overdue since the last one";
    for (lang, size) in ["en", "de", "es", "fr", "ja", "pt-PT", "zh-Hans"].into_iter().flat_map(|lang| [(lang, SIZE), (lang, vec2(480.0, 420.0))]) {
        for named in ["Reserve a book", long] {
            let (mut h, made, _) = desk(ThemeKind::Light, SIZE);
            run(&mut h, "uml.use-case.rename", json!({ "use_case": made["Reserve"], "name": named }));
            if named == long {
                for (class, end) in [("Desk", "desk"), ("Kiosk", "kiosk")] {
                    run(&mut h, "uml.class.rename", json!({ "class": made[class], "name": format!("{long} {end}") }));
                }
                run(&mut h, "uml.use-case.rename", json!({ "use_case": made["Scan"], "name": format!("{long} scan") }));
            }
            with_japanese_and_chinese(&mut h);
            h.state_mut().state.language = lang.to_string();
            select(&mut h, &[&made["Reserve"]]);
            for to in ["Kiosk", "Rooms", "Scan"] {
                h.set_size(SIZE);
                h.run();
                let of = made["Reserve"].clone();
                let owner = archforge_mof::Uuid::parse(&made[to]).unwrap();
                let (from, on) = (row_centre(&h, &of), row_centre(&h, &owner.to_string()));
                drag(&mut h, from, on);
                h.set_size(size);
                h.run();
                let window = h.ctx.content_rect();
                let what = format!("{lang}, {size:?}, {named}, to {to}");
                assert_eq!(unnamed(&h), Vec::<String>::new(), "{what}");
                let (note, last) = (if to == "Scan" { REFUSED } else { NOTE }, if to == "Scan" { CHOOSE } else { MOVE });
                let parts = [TITLE, CURRENT, OWNER, note, CANCEL, last].map(|id| place(&h, id));
                for (above, below) in parts.iter().zip(&parts[1..4]) {
                    assert!(above.bottom() <= below.top() + 0.5, "{what}: {above:?} over {below:?}");
                }
                assert!(parts[3].bottom() <= parts[4].top() && parts[4].right() <= parts[5].left(), "{what}: {parts:?}");
                assert!(parts.iter().all(|r| window.contains_rect(*r)), "{what}: {parts:?} in {window:?}");
                let shown = said_in(&h, parts[3]);
                let whole = words(&h, note).unwrap();
                assert!(named == long || shown == whole, "{what}: said whole, not {shown}");
                if shown != whole {
                    h.event(Event::PointerMoved(parts[3].center()));
                    rest(&mut h);
                    assert!(painted(&h).contains(&whole), "{what}: whole on hover");
                }
                tap(&mut h, Key::Escape);
                assert!(!is_open(&h), "{what}");
            }
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

const LANGUAGES: [&str; 7] = ["en", "de", "es", "fr", "ja", "pt-PT", "zh-Hans"];
const AROUND: [&str; 2] = [
    "Deleting {owner} will move this use case up to the package around it.",
    "{owner} cannot be deleted while the package around it also has a use case named {name}.",
];

fn ends_with_all_of(drawn: &str, sentences: &str, names: &[String]) -> bool {
    let Some(name) = names.iter().filter(|name| sentences.contains(name.as_str())).max_by_key(|name| sentences.rfind(name.as_str())) else {
        return drawn.ends_with(sentences);
    };
    let (before, after) = sentences.rsplit_once(name.as_str()).unwrap();
    let Some(rest) = drawn.strip_suffix(after) else { return false };
    let cut = |n: usize| format!("{}…", name.chars().take(n).collect::<String>().trim_end());
    let ways = std::iter::once(name.clone()).chain((4..name.chars().count()).map(cut));
    ways.filter_map(|way| rest.strip_suffix(way.as_str())).any(|rest| ends_with_all_of(rest, before, names))
}

#[test]
fn the_subjects_give_way_first_and_then_the_package_above() {
    let (mut h, made, _) = desk(ThemeKind::Light, SIZE);
    for subject in ["Desk", "Kiosk"] {
        run(&mut h, "uml.use-case.subject.remove", json!({ "use_case": made["Reserve"], "subject": made[subject] }));
    }
    let package = |h: &mut Window, parent: &str, name: &str| run(h, "uml.package.add", json!({ "parent": parent, "name": name }));
    let branches = package(&mut h, &made["Services"], "Regional branches");
    let long = "Reading rooms of the regional branches and of the main library";
    let district = package(&mut h, &made["Services"], long);
    let inner = package(&mut h, &district, long);
    for name in ["North district", "South district", "East district"] {
        let at = package(&mut h, &branches, name);
        let at = package(&mut h, &at, "Self-service");
        let kiosk = run(&mut h, "uml.class.add", json!({ "package": at, "name": "Kiosk" }));
        run(&mut h, "uml.use-case.subject.add", json!({ "use_case": made["Reserve"], "subject": kiosk }));
    }
    let drawn = |h: &Window| said_in(h, place(h, NOTE));
    select(&mut h, &[&made["Reserve"]]);
    propose(&mut h, IN_PROPERTIES, &made["Kiosk"]);
    let deletion = "Deleting Kiosk will also delete this use case from 2 diagrams. 2 use cases inside this one will be deleted with it.";
    assert_eq!(drawn(&h), format!("Its 3 subjects will remain subjects. {deletion}"));
    let whole = words(&h, NOTE).unwrap();
    assert!(whole.contains("North district › Self-service › Kiosk · Class") && whole.ends_with(deletion), "said whole to who listens: {whole}");
    propose(&mut h, OWNER, &made["Rooms"]);
    assert_eq!(drawn(&h), "Its 3 subjects will remain subjects. Deleting Rooms will move this use case up to Services.");
    propose(&mut h, OWNER, &inner);
    assert!(words(&h, NOTE).unwrap().ends_with(&format!("up to Commerce platform › Services › {long}.")));
    let around = format!("Its 3 subjects will remain subjects. Deleting {long} will move this use case up to the package around it.");
    let both =
        format!("Deleting Commerce platform › Services › {long} › {long} will move this use case up to Commerce platform › Services › {long}.");
    assert_eq!(drawn(&h), format!("Its 3 subjects will remain subjects. {both}"));
    h.set_size(vec2(360.0, 420.0));
    h.run();
    assert_eq!(drawn(&h), around);
}

#[test]
fn what_deleting_the_owner_does_is_drawn_to_its_last_word() {
    use archforge_shell_api::i18n::{fmt, tr};
    let ways = [("words", "eading rooms of the library ", 127), ("one word", "W", 127), ("japanese", "館", 127), ("short", " desk", 5)];
    for lang in LANGUAGES {
        for (kind, of, long) in ways {
            let (mut h, made, _) = desk(ThemeKind::Light, SIZE);
            with_japanese_and_chinese(&mut h);
            let named = |first: char| std::iter::once(first).chain(of.chars().cycle().take(long)).collect::<String>().trim_end().to_string();
            let names = ['R', 'S', 'K', 'D', 'P', 'G', 'N', 'X'].map(named);
            let [goal_name, services, kiosk, desk, paper, clash, inner, kiosks] = &names;
            let package = |h: &mut Window, parent: &str, name: &str| run(h, "uml.package.add", json!({ "parent": parent, "name": name }));
            let class = |h: &mut Window, package: &str, name: &str| run(h, "uml.class.add", json!({ "package": package, "name": name }));
            for (cmd, key, id, to) in [
                ("uml.use-case.rename", "use_case", &made["Reserve"], goal_name),
                ("uml.package.rename", "package", &made["Services"], services),
                ("uml.package.rename", "package", &made["Rooms"], services),
                ("uml.class.rename", "class", &made["Kiosk"], kiosk),
                ("uml.class.rename", "class", &made["Desk"], desk),
            ] {
                run(&mut h, cmd, json!({ key: id, "name": to }));
            }
            let outer = package(&mut h, &made["Shop"], clash);
            goal(&mut h, &outer, goal_name);
            let (alike, other) = (package(&mut h, &outer, clash), package(&mut h, &outer, inner));
            let kept = package(&mut h, &made["Services"], paper);
            class(&mut h, &kept, kiosk);
            let bound = class(&mut h, &made["Shop"], "Bound");
            let stock = class(&mut h, &made["Shop"], "Stock");
            let argument = class(&mut h, &made["Shop"], paper);
            run(&mut h, "uml.template-parameter.add", json!({ "classifier": stock, "name": "T" }));
            run(&mut h, "uml.template-binding.add", json!({ "bound": bound, "template": stock, "arguments": { "T": argument } }));
            let root = run(&mut h, "uml.model.root", json!({}));
            let owners = [&made["Kiosk"], &argument, &made["Rooms"], &alike, &other, &kept, &made["Shop"], &root];
            for subject in ["Desk", "Kiosk"] {
                run(&mut h, "uml.use-case.subject.remove", json!({ "use_case": made["Reserve"], "subject": made[subject] }));
            }
            let mut at = made["Services"].clone();
            let subjects = [(); 3].map(|()| {
                at = package(&mut h, &at, inner);
                class(&mut h, &at, kiosks)
            });
            h.state_mut().state.language = lang.to_string();
            select(&mut h, &[&made["Reserve"]]);
            for owner in owners {
                let from = if is_open(&h) { OWNER } else { IN_PROPERTIES };
                propose(&mut h, from, owner);
                let note = |h: &Window| words(h, NOTE).unwrap_or_else(|| panic!("{lang}, {kind}: {:?}", words(h, REFUSED)));
                let sentences = note(&h);
                let up = if *owner == alike { Some(clash) } else { Some(services).filter(|_| *owner == made["Rooms"]) };
                let around = up.map(|up| AROUND.map(|line| fmt(&tr(line), &[("owner", up), ("name", goal_name)])));
                let mut known = BTreeSet::new();
                for subject in &subjects {
                    run(&mut h, "uml.use-case.subject.add", json!({ "use_case": made["Reserve"], "subject": subject }));
                    for size in [vec2(640.0, 400.0), vec2(480.0, 420.0), SIZE] {
                        h.set_size(size);
                        h.run();
                        let (whole, drawn) = (note(&h), said_in(&h, place(&h, NOTE)));
                        known.insert(whole.clone());
                        assert!(whole.ends_with(&sentences), "{lang}, {kind}: {whole}");
                        let ends = |said: &String| ends_with_all_of(&drawn, said, &names);
                        assert!(ends(&sentences) || around.iter().flatten().any(ends), "{lang}, {kind}, {size:?}\ndrawn: {drawn}\nwhole: {whole}");
                    }
                }
                assert_eq!(known.len(), subjects.len(), "each subject is told: {known:?}");
                for subject in &subjects {
                    run(&mut h, "uml.use-case.subject.remove", json!({ "use_case": made["Reserve"], "subject": subject }));
                }
            }
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

fn first_ink(h: &Window, within: Rect) -> Option<egui::Color32> {
    fn walk(s: &egui::Shape, within: Rect, found: &mut Vec<(f32, egui::Color32)>) {
        match s {
            egui::Shape::Text(t) if within.contains(t.pos) && !t.galley.text().is_empty() => {
                found.extend(t.galley.job.sections.first().map(|section| (t.pos.x, section.format.color)));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, within, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, within, &mut found));
    found.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, ink)| ink)
}

fn said_in(h: &Window, within: Rect) -> String {
    let mut found = Vec::new();
    fn walk(s: &egui::Shape, within: Rect, found: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) if within.expand(0.5).contains(t.pos) => {
                assert!(t.pos.y + t.galley.size().y <= within.bottom() + 0.5, "{} leaves {within:?}", t.galley.text());
                let rows = t.galley.rows.iter().map(|row| row.glyphs.iter().map(|g| g.chr).collect::<String>());
                let drawn = rows.collect::<Vec<_>>().concat();
                found.push(if drawn.contains('…') { drawn } else { t.galley.text().to_string() });
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, within, found)),
            _ => {}
        }
    }
    h.output().shapes.iter().for_each(|c| walk(&c.shape, within, &mut found));
    found.pop().unwrap_or_default()
}
