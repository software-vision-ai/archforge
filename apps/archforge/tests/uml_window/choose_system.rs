use super::actor_figures::{
    ALREADY, Window, added_goal as goal, hovered, id, in_sight, notice, open, place, read, redo, revision, selected, structure, undo_label, wheel_at,
    with_japanese_and_chinese,
};
use super::actor_properties::{ENDS_AS_IT_WAS, begin_hold, end_hold};
use super::actors::{added, agent};
use super::effective::cut_short;
use super::new_actor::{
    Made, SWITCHES, a_project_with_goals, as_before, diagram_of, free_spot, goes_to, has_keyboard, rows_under, switched_with, value,
};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, reopened, run, select, tap, typed, undo};
use super::*;
use archforge_shell_api::canvas::Tool;
use archforge_ui_egui::actions::available;
use archforge_ui_egui::testing::unnamed;
use archforge_ui_egui::ux::palette;
use archforge_uml::{BOUNDARY_SIZE, STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM};
use egui::{Event, Key, Modifiers, Pos2, vec2};
use serde_json::{Value as Json, json};

const TOOL: &str = "workspace.tools.system-boundary";
pub(super) const SEARCH: &str = "workspace.choose-system.search";
const ROW: &str = "workspace.choose-system.row";
const NONE: &str = "workspace.choose-system.row.none";
const HELD: &str = "workspace.choose-system.held";
const NO_DIAGRAM: &str = "The diagram was removed, so no system was placed.";
const NO_MATCH: &str = "No class or component matches. Type another name or package.";

const LISTED: [&str; 9] = [
    "Commerce platform › Services › Rooms › Services · Class",
    "Commerce platform › Services › Rooms › Kiosk · Class",
    "Commerce platform › Services › Desk · Class",
    "Commerce platform › Services › Desk › Drawer · Class",
    "Commerce platform › Services › Loan · Class",
    "Commerce platform › Services › Kiosk · Component",
    "Commerce platform › Shop › Desk · Class",
    "Commerce platform › Shop › Desk › Desk · Class",
    "Commerce platform › Shop › Kiosk · Component",
];

pub(super) fn component(h: &mut Window, package: &str, name: &str) -> String {
    run(h, "uml.component.add", json!({ "package": package, "name": name }))
}

fn systems_in(theme: ThemeKind, size: egui::Vec2) -> (Window, Made, String) {
    let (mut h, mut made) = library(theme, size);
    made.insert("Kiosk", component(&mut h, &made["Services"], "Kiosk"));
    made.insert("Shop.Kiosk", component(&mut h, &made["Shop"], "Kiosk"));
    made.insert("Rooms.Kiosk", run(&mut h, "uml.class.add", json!({ "package": made["Rooms"], "name": "Kiosk" })));
    made.insert("Shop.Desk.Desk", run(&mut h, "uml.nested.add", json!({ "owner": made["Shop.Desk"], "kind": "class", "name": "Desk" })));
    goal(&mut h, &made["Kiosk"], "Lend a book");
    added(&mut h, &made["Services"], "Member");
    run(&mut h, "uml.template-parameter.add", json!({ "classifier": made["Loan"], "name": "T" }));
    let profile = run(&mut h, "uml.profile.add", json!({ "name": "Library" }));
    run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "Kept", "extends": ["Class"] }));
    let d = diagram_of(&mut h, &made["Services"], "Goals");
    select(&mut h, &[]);
    (h, made, d)
}

pub(super) fn systems(theme: ThemeKind) -> (Window, Made, String) {
    systems_in(theme, SIZE)
}

pub(super) fn open_picker(h: &mut Window) -> Pos2 {
    let spot = free_spot(h);
    press(h, TOOL);
    assert_eq!(h.state().canvas.tool, Tool::Place("system-boundary"));
    click(h, spot);
    assert!(is_open(h), "the picker opens: {:?}", notice(h));
    spot
}

fn is_open(h: &Window) -> bool {
    ids(h).iter().any(|id| id == SEARCH)
}

pub(super) fn rows(h: &Window) -> Vec<(String, String)> {
    rows_under(h, ROW)
}

pub(super) fn listed(h: &Window) -> Vec<String> {
    rows(h).into_iter().map(|(_, said)| said).collect()
}

pub(super) fn row_of(h: &Window, said: &str) -> String {
    let rows = rows(h);
    rows.iter().find(|(_, row)| row == said).unwrap_or_else(|| panic!("no {said}: {rows:?}")).0.clone()
}

pub(super) fn reached(h: &Window) -> Option<String> {
    reached_in(h, SEARCH, ROW)
}

pub(super) fn reached_in(h: &Window, search: &str, row: &str) -> Option<String> {
    use egui_kittest::kittest::NodeT as _;
    let root = h.root();
    let node = |id| root.children_recursive().find(|n| n.accesskit_node().locate().0 == id);
    let field = node(archforge_ui_egui::widgets::egui_id(search).accesskit_id()).expect("the field is drawn");
    let active = field.accesskit_node().data().active_descendant()?;
    let said = node(active).expect("the row reached is drawn").accesskit_node().label().unwrap();
    let tint = palette(h.state().state.theme == ThemeKind::Dark).accent_tint.into();
    let (id, _) = rows_under(h, row).into_iter().find(|(_, row)| *row == said).unwrap();
    let area = rect_of(h, &id);
    assert!(rect_shapes(h).iter().any(|(r, fill, _)| *fill == tint && r.expand(0.1).contains_rect(area)), "{said}: no tint at {area:?}");
    Some(said)
}

fn back_on_the_canvas(h: &Window, at: &str) {
    super::new_actor::closed(h, SEARCH, at);
}

fn is_boundary_of(h: &mut Window, d: &str, element: &str, spot: Pos2, at: &str) {
    let nodes = read(h, d);
    let [node] = &nodes[..] else { panic!("{at}: one figure, {nodes:?}") };
    assert_eq!(node["element"].as_str(), Some(element), "{at}");
    assert_eq!((node["width"].as_f64(), node["height"].as_f64()), (Some(BOUNDARY_SIZE.0), Some(BOUNDARY_SIZE.1)), "{at}");
    let drawn = rect_of(h, &node_ids(h)[0]);
    let canvas = rect_of(h, "workspace.canvas");
    assert!((drawn.center() - spot).length() <= 2.0 || !canvas.contains_rect(drawn), "{at}: {drawn:?} for {spot:?}");
    assert_eq!(selected(h), [element], "{at}: it is selected");
}

#[test]
fn a_system_picked_stands_at_the_click_as_its_boundary() {
    in_both_appearances(|theme| {
        for (way, system, step) in [("a click", "Desk", "Place system boundary"), ("Enter", "Kiosk", "Place system boundary")] {
            let at = format!("{theme:?}, by {way}");
            let (mut h, made, d) = systems(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            let spot = open_picker(&mut h);
            for text in ["Choose a system", "Select a class or component from Models.", "Find a system"] {
                assert!(painted_has(&h, text), "{at}: {text} in {:?}", painted(&h));
            }
            assert!(has_keyboard(&h, SEARCH), "{at}");
            as_before(&h, &rows, &label, &at);
            let said = LISTED[if system == "Desk" { 2 } else { 5 }];
            if way == "Enter" {
                typed(&mut h, "services kiosk component");
                assert_eq!((listed(&h), reached(&h).as_deref()), (vec![said.to_string()], Some(said)), "{at}");
                tap(&mut h, Key::Enter);
            } else {
                let row = row_of(&h, said);
                press(&mut h, &row);
            }
            back_on_the_canvas(&h, &at);
            is_boundary_of(&mut h, &d, &made[system], spot, &at);
            assert_eq!((undo_label(&h).as_deref(), notice(&h)), (Some(step), None), "{at}");
            undo(&mut h);
            as_before(&h, &rows, &label, &format!("{at}, undone"));
            redo(&mut h);
            assert_eq!(read(&mut h, &d)[0]["element"].as_str(), Some(made[system].as_str()), "{at}: redone");
            let mut again = reopened(&h);
            assert_eq!(read(&mut again, &d)[0]["element"].as_str(), Some(made[system].as_str()), "{at}: opened again");
        }
    });
}

#[test]
fn a_class_with_a_card_stands_as_a_boundary_too_and_its_card_stays() {
    let (mut h, made, d) = systems(ThemeKind::Light);
    let classes = structure(&mut h, &made["Services"], "Classes");
    place(&mut h, &classes, &made["Desk"], 20, 20);
    let card = read(&mut h, &classes);
    open(&mut h, &d);
    let spot = open_picker(&mut h);
    let row = row_of(&h, LISTED[2]);
    press(&mut h, &row);
    is_boundary_of(&mut h, &d, &made["Desk"], spot, "on the use case diagram");
    assert_eq!(read(&mut h, &classes), card);
}

#[test]
fn every_class_and_component_of_the_model_is_listed_with_its_path_and_its_kind() {
    in_both_appearances(|theme| {
        let (mut h, _, d) = systems(theme);
        open_picker(&mut h);
        assert_eq!(listed(&h), LISTED, "{theme:?}");
        assert_eq!(reached(&h).as_deref(), Some(LISTED[0]), "{theme:?}");
        assert_eq!((cut_short(&h), unnamed(&h)), (Vec::<String>::new(), Vec::<String>::new()), "{theme:?}");
        let on_rows = |h: &Window, word: &str| {
            let at = |said: &str| rect_of(h, &row_of(h, said));
            LISTED.iter().filter(|said| said.ends_with(&format!(" · {word}"))).all(|said| texts_in(h, at(said)).iter().any(|(t, _)| t == word))
        };
        assert!(on_rows(&h, "Class") && on_rows(&h, "Component"), "{theme:?}: {:?}", painted(&h));
        let st = doc(&h);
        let diagram = st.by_uuid(id(&d)).unwrap();
        assert_eq!(archforge_uml::contexts::systems(st, diagram).len(), LISTED.len(), "{theme:?}: every one it may show");
    });
}

pub(super) fn path_shown(h: &Window, said: &str) -> String {
    let texts = texts_in(h, rect_of(h, &row_of(h, said)));
    let words = ["Class", "Component"];
    texts.into_iter().map(|(t, _)| t).find(|t| !words.contains(&t.as_str())).unwrap()
}

#[test]
fn a_path_too_long_keeps_what_tells_it_apart_and_is_whole_on_hover() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = systems(theme);
        let inside = |h: &mut Window, parent: &str, name: &str| run(h, "uml.package.add", json!({ "name": name, "parent": parent }));
        let mut counters = Vec::new();
        for branch in ["North", "South"] {
            let library = inside(&mut h, &made["Shop"], &format!("{branch} library"));
            let public = inside(&mut h, &library, "Public services of the whole city");
            counters.push(component(&mut h, &public, "Counter"));
        }
        let public = inside(&mut h, &made["Shop"], "Public services");
        let long = "Self-service kiosk for lending, returning and renewing the books of every branch of the city";
        for end in ["north", "south"] {
            component(&mut h, &public, &format!("{long}, {end}"));
        }
        select(&mut h, &[]);
        open_picker(&mut h);
        typed(&mut h, "counter");
        let said = ["North", "South"]
            .map(|branch| format!("Commerce platform › Shop › {branch} library › Public services of the whole city › Counter · Component"));
        assert_eq!(listed(&h), said, "{theme:?}: whole for a screen reader");
        let shown = said.each_ref().map(|said| path_shown(&h, said));
        assert_eq!(shown, ["… › North library › Public …le city › Counter", "… › South library › Public …le city › Counter"], "{theme:?}");
        let at = rect_of(&h, &row_of(&h, &said[1])).center();
        let whole = hovered(&mut h, at);
        assert!(whole.iter().any(|t| t.replace('\n', " ").contains(&said[1])), "{theme:?}: {whole:?}");

        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, "self-service");
        let said = ["north", "south"].map(|end| format!("Commerce platform › Shop › Public services › {long}, {end} · Component"));
        assert_eq!(listed(&h), said, "{theme:?}");
        for (said, end) in said.iter().zip(["north", "south"]) {
            let shown = path_shown(&h, said);
            assert!(shown.starts_with("… › Self-service") && shown.ends_with(end), "{theme:?}: {shown}");
            let (row, path) = (rect_of(&h, &row_of(&h, said)), texts_in(&h, rect_of(&h, &row_of(&h, said))));
            assert_eq!(path.len(), 2, "{theme:?}: its path and its kind in {row:?}, {path:?}");
        }
    });
}

#[test]
fn typing_finds_a_system_by_its_name_its_packages_and_its_kind() {
    let (mut h, _, _) = systems(ThemeKind::Light);
    open_picker(&mut h);
    for (words, found) in [
        ("kiosk", vec![1, 5, 8]),
        ("KIOSK SHOP", vec![8]),
        ("shop desk", vec![6, 7]),
        ("component", vec![5, 8]),
        ("Shop › Desk › Desk", vec![6, 7]),
        ("drawer", vec![3]),
        ("", (0..9).collect()),
    ] {
        key(&mut h, Key::A, Modifiers::COMMAND);
        tap(&mut h, Key::Backspace);
        typed(&mut h, words);
        let found: Vec<&str> = found.into_iter().map(|i| LISTED[i]).collect();
        assert_eq!(listed(&h), found, "{words}");
        assert_eq!(reached(&h).as_deref(), Some(found[0]), "{words}: the first is highlighted");
    }
}

#[test]
fn nothing_found_and_nothing_there_say_what_to_do() {
    in_both_appearances(|theme| {
        let (mut h, _, _) = systems(theme);
        let (rows, label) = (rows_now(&h), undo_label(&h));
        open_picker(&mut h);
        typed(&mut h, "harbour");
        read_out(&h, NO_MATCH, NONE);
        assert!(painted_has(&h, NO_MATCH), "{theme:?}");
        assert_eq!((listed(&h).len(), reached(&h), cut_short(&h)), (0, None, Vec::new()), "{theme:?}");
        for key in [Key::ArrowDown, Key::PageDown, Key::Enter] {
            tap(&mut h, key);
        }
        assert!(is_open(&h) && has_keyboard(&h, SEARCH), "{theme:?}: Enter picks nothing");
        as_before(&h, &rows, &label, &format!("{theme:?}"));

        let (mut h, _) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        a_project_with_goals(&mut h);
        open_picker(&mut h);
        let nothing = "The model has no class and no component yet. Choose New class or New component in the menu of System boundary.";
        read_out(&h, nothing, NONE);
        assert_eq!(cut_short(&h), Vec::<String>::new(), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert!(is_open(&h), "{theme:?}");
        let desk = h.state().session.as_ref().map(|s| archforge_uml::commands::root_package(s.doc()).and_then(|o| s.doc().uuid(o).ok())).unwrap();
        agent(&mut h, "uml.class.add", json!({ "package": desk.unwrap().to_string(), "name": "Desk" }));
        assert_eq!(listed(&h), ["Commerce platform › Desk · Class"], "{theme:?}: one an agent makes appears");
        assert_eq!(reached(&h), None, "{theme:?}: and waits to be reached");
        tap(&mut h, Key::ArrowDown);
        assert_eq!(reached(&h).as_deref(), Some("Commerce platform › Desk · Class"), "{theme:?}");
    });
}

fn many(h: &mut Window, package: &str, classes: std::ops::Range<usize>) -> Vec<String> {
    classes.map(|n| run(h, "uml.class.add", json!({ "package": package, "name": format!("Entity {n:02}") }))).collect()
}

fn entity(n: usize) -> String {
    format!("Commerce platform › Shop › Entity {n:02} · Class")
}

#[test]
fn the_keys_go_through_the_list_and_keep_what_is_reached_in_sight() {
    let (mut h, made, d) = systems(ThemeKind::Light);
    let classes = many(&mut h, &made["Shop"], 0..40);
    select(&mut h, &[]);
    let spot = open_picker(&mut h);
    typed(&mut h, "entity");
    let sight = listed(&h).len();
    assert!((9..=11).contains(&sight), "{sight} rows in sight");
    let go = |h: &mut Window, key: Key, to: usize| {
        tap(h, key);
        assert_eq!(reached(h), Some(entity(to)), "{key:?}");
        assert!(has_keyboard(h, SEARCH), "{key:?}: the field keeps the keyboard");
    };
    go(&mut h, Key::ArrowUp, 0);
    go(&mut h, Key::ArrowDown, 1);
    go(&mut h, Key::ArrowDown, 2);
    go(&mut h, Key::ArrowUp, 1);
    go(&mut h, Key::PageDown, 10);
    go(&mut h, Key::PageDown, 19);
    go(&mut h, Key::PageUp, 10);
    for _ in 0..4 {
        tap(&mut h, Key::PageDown);
    }
    assert_eq!(reached(&h), Some(entity(39)));
    go(&mut h, Key::ArrowDown, 39);
    go(&mut h, Key::ArrowUp, 38);
    assert_eq!(value(&h, SEARCH), "entity");
    tap(&mut h, Key::Tab);
    assert!(is_open(&h) && has_keyboard(&h, SEARCH), "Tab has nowhere else to go");
    for (key, modifiers) in [(Key::Tab, Modifiers::SHIFT), (Key::Home, Modifiers::NONE), (Key::ArrowRight, Modifiers::NONE)] {
        super::key(&mut h, key, modifiers);
    }
    typed(&mut h, "x");
    assert_eq!(value(&h, SEARCH), "exntity", "Home and the arrows to the side go through the text");
    tap(&mut h, Key::Backspace);
    assert_eq!(reached(&h), Some(entity(0)), "a new text starts at the first row");
    let several = [Key::ArrowDown, Key::ArrowDown, Key::PageDown, Key::ArrowUp, Key::Enter];
    for key in several {
        for pressed in [true, false] {
            h.input_mut().events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        }
    }
    h.run_steps(12);
    assert!(!is_open(&h));
    is_boundary_of(&mut h, &d, &classes[10], spot, "keys that come in one frame are taken one by one");
}

#[test]
fn what_is_reached_is_an_element_whatever_an_agent_adds_or_removes() {
    let (mut h, made, d) = systems(ThemeKind::Light);
    let classes = many(&mut h, &made["Shop"], 10..50);
    select(&mut h, &[]);
    let spot = open_picker(&mut h);
    typed(&mut h, "entity");
    (0..14).for_each(|_| tap(&mut h, Key::ArrowDown));
    assert_eq!(reached(&h), Some(entity(24)));
    let place_of = |h: &Window, n: usize| rect_of(h, &row_of(h, &entity(n)));
    let was = place_of(&h, 24);
    let early = run(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": "Entity of Services" }));
    assert_eq!((reached(&h), place_of(&h, 24)), (Some(entity(24)), was), "one more above it");
    agent(&mut h, "element.remove", json!({ "ids": [early, classes[0], classes[3]] }));
    assert_eq!((reached(&h), place_of(&h, 24)), (Some(entity(24)), was), "three fewer above it");
    agent(&mut h, "uml.class.rename", json!({ "class": classes[14], "name": "Entity anew" }));
    assert_eq!(reached(&h).as_deref(), Some("Commerce platform › Shop › Entity anew · Class"));
    undo(&mut h);

    let over = place_of(&h, 24).center();
    wheel_at(&mut h, over, vec2(0.0, -400.0));
    h.run_steps(30);
    let (first, _) = rows(&h)[1].clone();
    let (said, top) = (rows(&h)[1].1.clone(), rect_of(&h, &first));
    agent(&mut h, "element.remove", json!({ "ids": [classes[1]] }));
    assert_eq!(rect_of(&h, &row_of(&h, &said)), top, "what was scrolled to stays where it is");
    undo(&mut h);
    wheel_at(&mut h, over, vec2(0.0, 400.0));
    h.run_steps(30);

    agent(&mut h, "element.remove", json!({ "ids": [classes[14]] }));
    assert_eq!(reached(&h), None, "the one reached is gone");
    let before = revision(&h);
    tap(&mut h, Key::Enter);
    assert!(is_open(&h) && revision(&h) == before, "Enter picks no other one in its place");
    tap(&mut h, Key::ArrowDown);
    let next = reached(&h).unwrap();
    assert!(rows(&h)[..2].iter().any(|(_, said)| *said == next), "it goes on from the first in sight: {next}");
    typed(&mut h, " 30");
    tap(&mut h, Key::Enter);
    is_boundary_of(&mut h, &d, &classes[20], spot, "the one typed");
}

#[test]
fn a_system_shown_already_is_selected_and_brought_into_view() {
    in_both_appearances(|theme| {
        for when in ["before", "while the picker is open"] {
            let at = format!("{theme:?}, {when}");
            let (mut h, made, d) = systems(theme);
            let node = (when == "before").then(|| place(&mut h, &d, &made["Kiosk"], 4000, 3000));
            select(&mut h, &[]);
            open(&mut h, &d);
            h.state_mut().canvas.pan = vec2(0.0, 0.0);
            h.run();
            open_picker(&mut h);
            typed(&mut h, "services kiosk component");
            let node = node.unwrap_or_else(|| place(&mut h, &d, &made["Kiosk"], 4000, 3000));
            assert!(!in_sight(&h, &format!("workspace.canvas.node.{node}")), "{at}: out of sight");
            let (rows, label) = (rows_now(&h), undo_label(&h));
            tap(&mut h, Key::Enter);
            h.run_steps(30);
            back_on_the_canvas(&h, &at);
            as_before(&h, &rows, &label, &at);
            assert_eq!((notice(&h).as_deref(), selected(&h)), (Some(ALREADY), vec![made["Kiosk"].clone()]), "{at}");
            assert!(in_sight(&h, &format!("workspace.canvas.node.{node}")), "{at}: brought into view");
            assert_eq!(read(&mut h, &d).len(), 1, "{at}");
        }
    });
}

#[test]
fn leaving_the_picker_makes_nothing() {
    in_both_appearances(|theme| {
        for way in ["Escape", "a click beside it"] {
            let at = format!("{theme:?}, {way}");
            let (mut h, _, _) = systems(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            open_picker(&mut h);
            typed(&mut h, "kiosk");
            let inside = rect_of(&h, SEARCH).center_top() - vec2(0.0, 20.0);
            click(&mut h, inside);
            assert!(is_open(&h) && has_keyboard(&h, SEARCH), "{at}: a click on its words leaves it open");
            if way == "Escape" {
                tap(&mut h, Key::Escape);
            } else {
                let beside = rect_of(&h, "workspace.canvas").left_top() + vec2(30.0, 30.0);
                click(&mut h, beside);
            }
            back_on_the_canvas(&h, &at);
            as_before(&h, &rows, &label, &at);
            assert_eq!((selected(&h).len(), notice(&h)), (0, None), "{at}: the click goes no further");
            open_picker(&mut h);
            assert_eq!((value(&h, SEARCH).as_str(), listed(&h).len()), ("", LISTED.len()), "{at}: it starts afresh");
            key(&mut h, Key::Z, Modifiers::COMMAND);
            assert_eq!(value(&h, SEARCH), "", "{at}: nothing typed before comes back");
        }
    });
}

#[test]
fn a_system_that_goes_leaves_the_list_and_is_not_placed() {
    let (mut h, made, d) = systems(ThemeKind::Light);
    open_picker(&mut h);
    typed(&mut h, "kiosk services component");
    agent(&mut h, "element.remove", json!({ "ids": [made["Kiosk"]] }));
    read_out(&h, NO_MATCH, NONE);
    let (rows, label) = (rows_now(&h), undo_label(&h));
    tap(&mut h, Key::Enter);
    assert!(is_open(&h));
    as_before(&h, &rows, &label, "nothing is placed");
    undo(&mut h);
    assert_eq!(listed(&h), [LISTED[5]], "and it is back");
    tap(&mut h, Key::ArrowDown);
    tap(&mut h, Key::Enter);
    assert_eq!(read(&mut h, &d).len(), 1);
}

#[test]
fn a_diagram_removed_meanwhile_closes_the_picker_and_says_so() {
    in_both_appearances(|theme| {
        let (mut h, _, d) = systems(theme);
        open_picker(&mut h);
        typed(&mut h, "kiosk");
        agent(&mut h, "diagram.remove", json!({ "diagram": d }));
        back_on_the_canvas(&h, &format!("{theme:?}"));
        assert_eq!(notice(&h).as_deref(), Some(NO_DIAGRAM), "{theme:?}");
        read_out(&h, NO_DIAGRAM, "workspace.canvas.notice");
        let rows = rows_now(&h);
        tap(&mut h, Key::Enter);
        undo(&mut h);
        assert!(!is_open(&h) && *rows_now(&h) != *rows, "{theme:?}: it stays closed");
    });
}

#[test]
fn a_diagram_an_agent_opens_meanwhile_changes_nothing_in_the_picker() {
    for kind in [USE_CASE_DIAGRAM, STRUCTURE_DIAGRAM] {
        let (mut h, made, d) = systems(ThemeKind::Light);
        let other = run(&mut h, "diagram.add", json!({ "kind": kind, "element": made["Shop"], "name": "Other" }));
        let spot = open_picker(&mut h);
        typed(&mut h, "shop kiosk");
        archforge_ui_egui::canvas::open(h.state_mut(), id(&other));
        h.run();
        assert!(is_open(&h) && has_keyboard(&h, SEARCH), "{kind}");
        tap(&mut h, Key::Enter);
        back_on_the_canvas(&h, kind);
        assert_eq!(read(&mut h, &other).len(), 0, "{kind}");
        open(&mut h, &d);
        select(&mut h, &[&made["Shop.Kiosk"]]);
        is_boundary_of(&mut h, &d, &made["Shop.Kiosk"], spot, kind);
    }
}

#[test]
fn while_the_project_is_busy_nothing_is_picked_and_the_picker_says_why() {
    in_both_appearances(|theme| {
        for ending in ENDS_AS_IT_WAS {
            let at = format!("{theme:?}, {ending}");
            let (mut h, made, d) = systems(theme);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            let spot = open_picker(&mut h);
            typed(&mut h, "services desk");
            let rows = rows_now(&h);
            begin_hold(&mut h, ending);
            read_out(&h, "The project is busy", HELD);
            assert!(painted_has(&h, "The project is busy"), "{at}");
            let row = row_of(&h, LISTED[2]);
            press(&mut h, &row);
            tap(&mut h, Key::Enter);
            assert!(is_open(&h) && *rows_now(&h) == *rows, "{at}: it does nothing");
            tap(&mut h, Key::ArrowDown);
            end_hold(&mut h, &host, ending);
            assert!(is_open(&h) && !ids(&h).iter().any(|id| id == HELD), "{at}");
            assert_eq!((value(&h, SEARCH).as_str(), reached(&h).as_deref()), ("services desk", Some(LISTED[3])), "{at}");
            tap(&mut h, Key::ArrowUp);
            tap(&mut h, Key::Enter);
            is_boundary_of(&mut h, &d, &made["Desk"], spot, &at);
        }
    });
}

#[test]
fn the_menus_and_their_shortcuts_rest_behind_the_picker() {
    const ROWS: [&str; 10] = [
        "model.actor",
        "model.use-case",
        "model.system-boundary.existing",
        "model.system-boundary.new-class",
        "model.relate.association",
        "view.find",
        "view.chat",
        "view.models",
        "view.whole",
        "file.save",
    ];
    let (mut h, _, d) = systems(ThemeKind::Light);
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    h.run();
    let on = |h: &Window| ROWS.into_iter().filter(|row| available(h.state(), row)).collect::<Vec<_>>();
    assert_eq!(on(&h), ROWS);
    open_picker(&mut h);
    assert_eq!(on(&h), Vec::<&str>::new(), "nothing is done behind the picker");
    let (shown, state) = (painted(&h), h.state().state.clone());
    for row in ROWS {
        let Some(keys) = archforge_ui_egui::actions::keys(row) else { continue };
        key(&mut h, keys.key, keys.modifiers);
        assert!(is_open(&h) && has_keyboard(&h, SEARCH) && painted(&h) == shown, "{row}: {:?}", painted(&h));
    }
    assert!(h.state().state == state && host.saves.lock().unwrap().is_empty() && read(&mut h, &d).is_empty());
    tap(&mut h, Key::Escape);
    assert_eq!(on(&h), ROWS, "and all of it again once it is closed");
}

#[test]
fn an_older_version_sets_the_picker_aside_until_current_work_is_back() {
    let (mut h, made, d) = systems(ThemeKind::Light);
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let there = rows_now(&h);
    press(&mut h, TOOL);
    begin_hold(&mut h, "a version read");
    let spot = free_spot(&h);
    click(&mut h, spot);
    typed(&mut h, "shop kiosk");
    read_out(&h, "The project is busy", HELD);
    host.reads.lock().unwrap().remove(0).1.send(Ok(there.clone())).unwrap();
    h.steps(4);
    assert!(h.state().viewing().is_some() && !is_open(&h), "the version is shown without it");
    assert!(!available(h.state(), "model.actor"));
    assert!(h.state_mut().back_to_current_work());
    h.run();
    assert_eq!((value(&h, SEARCH).as_str(), has_keyboard(&h, SEARCH), *rows_now(&h) == *there), ("shop kiosk", true, true));
    tap(&mut h, Key::Enter);
    assert_eq!((read(&mut h, &d)[0]["element"].as_str(), is_open(&h)), (Some(made["Shop.Kiosk"].as_str()), false));
}

#[test]
fn after_a_switch_of_branch_and_a_restore_the_picker_lists_what_is_there() {
    for way in SWITCHES {
        let other = |h: &mut Window, made: &Made, _: &str| {
            agent(h, "element.remove", json!({ "ids": [made["Kiosk"]] }));
            agent(h, "uml.component.add", json!({ "package": made["Rooms"], "name": "Kiosk of Rooms" }));
        };
        let (mut h, d) = switched_with(
            [TOOL, HELD],
            || systems(ThemeKind::Light),
            way,
            other,
            |h| {
                typed(h, "kiosk");
                (0..2).for_each(|_| tap(h, Key::ArrowDown));
                assert_eq!(reached(h).as_deref(), Some(LISTED[8]), "{way}");
            },
        );
        let of_rooms = "Commerce platform › Services › Rooms › Kiosk of Rooms · Component";
        assert_eq!((listed(&h), reached(&h).as_deref()), (vec![LISTED[1].into(), of_rooms.into(), LISTED[8].into()], Some(LISTED[8])), "{way}");
        tap(&mut h, Key::ArrowUp);
        tap(&mut h, Key::Enter);
        assert_eq!((is_open(&h), undo_label(&h).as_deref()), (false, Some("Place system boundary")), "{way}");
        let made = named(&h, archforge_uml::COMPONENT, "Kiosk of Rooms").to_string();
        assert_eq!(read(&mut h, &d)[0]["element"].as_str(), Some(made.as_str()), "{way}");

        let without = |h: &mut Window, _: &Made, d: &str| _ = agent(h, "diagram.remove", json!({ "diagram": d }));
        let (h, _) = switched_with([TOOL, HELD], || systems(ThemeKind::Light), way, without, |h| typed(h, "kiosk"));
        assert!(!is_open(&h), "{way}");
        read_out(&h, NO_DIAGRAM, "workspace.canvas.notice");
    }
}

#[test]
fn the_picker_waits_in_its_own_project_while_another_shows() {
    let other = archforge_ui_egui::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() };
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let class = |h: &mut Window, name: &str| {
        let root = run(h, "uml.model.root", json!({}));
        run(h, "uml.class.add", json!({ "package": root, "name": name }))
    };
    let ours = a_project_with_goals(&mut h);
    let till = class(&mut h, "Till");
    select(&mut h, &[]);
    open_picker(&mut h);
    typed(&mut h, "til");
    goes_to(&mut h, &other);
    assert!(!is_open(&h) && !painted_has(&h, "Choose a system"), "nothing of it over the other project");
    a_project_with_goals(&mut h);
    class(&mut h, "Shelf");
    select(&mut h, &[]);
    open_picker(&mut h);
    assert_eq!((value(&h, SEARCH).as_str(), listed(&h)), ("", vec!["Other › Shelf · Class".to_string()]));
    goes_to(&mut h, &commerce());
    assert_eq!((value(&h, SEARCH).as_str(), listed(&h)), ("til", vec!["Commerce platform › Till · Class".to_string()]));
    key(&mut h, Key::Z, Modifiers::COMMAND);
    assert_eq!(value(&h, SEARCH), "til", "nothing typed in the other project comes with it");
    tap(&mut h, Key::Enter);
    assert_eq!(read(&mut h, &ours)[0]["element"].as_str(), Some(till.as_str()));
    goes_to(&mut h, &other);
    assert!(is_open(&h) && has_keyboard(&h, SEARCH));
}

#[test]
fn the_picker_fits_a_small_window_and_a_canvas_zoomed_and_scrolled() {
    for (size, zoom) in [(vec2(900.0, 600.0), 0.4), (vec2(760.0, 480.0), 1.7), (vec2(1600.0, 1000.0), 0.5)] {
        let at = format!("{size:?} at {zoom}");
        let (mut h, made, d) = systems_in(ThemeKind::Light, size);
        let classes = many(&mut h, &made["Shop"], 0..40);
        select(&mut h, &[]);
        let canvas = &mut h.state_mut().canvas;
        (canvas.zoom, canvas.pan) = (zoom, canvas.pan + vec2(-333.0, 214.0));
        h.run();
        let spot = open_picker(&mut h);
        let window = egui::Rect::from_min_size(Pos2::ZERO, size);
        for (row, said) in rows(&h) {
            assert!(window.contains_rect(rect_of(&h, &row)), "{at}: {said}");
        }
        assert!(window.contains_rect(rect_of(&h, SEARCH)) && listed(&h).len() >= 2, "{at}");
        (0..60).for_each(|_| tap(&mut h, Key::ArrowDown));
        assert_eq!(reached(&h), Some(entity(39)), "{at}");
        assert!(window.contains_rect(rect_of(&h, &row_of(&h, &entity(39)))), "{at}");
        tap(&mut h, Key::Enter);
        is_boundary_of(&mut h, &d, &classes[39], spot, &at);
        let drawn = read(&mut h, &d);
        let world = |key: &str| drawn[0][key].as_f64().unwrap() as f32;
        let centre = vec2(world("x") + world("width") / 2.0, world("y") + world("height") / 2.0);
        let canvas = &h.state().canvas;
        let origin = rect_of(&h, "workspace.canvas").min + canvas.pan;
        assert!((origin + centre * canvas.zoom - spot).length() <= 2.0, "{at}: {centre:?} for {spot:?}");
    }
}

#[test]
fn the_picker_is_whole_in_every_language() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let (mut h, _, _) = systems(ThemeKind::Light);
        with_japanese_and_chinese(&mut h);
        h.state_mut().state.language = lang.code.into();
        h.run_steps(3);
        let before = cut_short(&h);
        open_picker(&mut h);
        assert_eq!((cut_short(&h), unnamed(&h)), (before.clone(), Vec::<String>::new()), "{}", lang.code);
        typed(&mut h, "harbour");
        assert_eq!(cut_short(&h), before, "{}", lang.code);
        for english in ["Choose a system", "Select a class or component from Models.", NO_MATCH] {
            assert_eq!(lang.code == "en", painted_has(&h, english), "{}: {english}", lang.code);
        }
    }
}

#[test]
#[ignore = "a measurement, in release"]
fn ten_thousand_systems_open_and_scroll_within_one_screen_refresh() {
    let shown = ["the picker opened", "the list scrolled", "the next row", "the next page"];
    ten_thousand_open_and_scroll("Entity ", &[shown.as_slice(), &["a letter typed"]].concat());
    ten_thousand_open_and_scroll("Self-service kiosk for lending and returning the books of the town, number ", &shown);
}

fn ten_thousand_open_and_scroll(name: &str, shown: &[&str]) {
    use super::use_case_contexts::slowest;
    const ALIKE: &str = "of the library and its branches in the towns along the river";
    let mut h = workspace_harness(ThemeKind::Light, SIZE);
    let s = h.state_mut().session.as_mut().unwrap();
    let mut add = |cmd: &str, params: Json| s.execute(cmd, &params).unwrap().value["id"].as_str().unwrap().to_string();
    let packages: Vec<String> = (0..100).map(|p| add("uml.package.add", json!({ "name": format!("Area {p:02} {ALIKE}") }))).collect();
    for package in &packages {
        (0..100).for_each(|n| drop(add("uml.class.add", json!({ "package": package, "name": format!("{name}{n:02}") }))));
    }
    let d = diagram_of(&mut h, &packages[42], "Goals");
    h.run();
    let one = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    let button = |pos, pressed| Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    let wheel = |by| Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    };
    let mut times: std::collections::BTreeMap<&str, Vec<f64>> = std::collections::BTreeMap::new();
    for n in 0..12 {
        select(&mut h, &[]);
        press(&mut h, TOOL);
        let spot = free_spot(&h);
        for _ in 0..4 {
            h.event(Event::PointerMoved(spot + vec2(1.0, 0.0)));
            times.entry("the window without it").or_default().push(slowest(&mut h));
        }
        h.input_mut().events.extend([Event::PointerMoved(spot), button(spot, true), button(spot, false)]);
        times.entry("the picker opened").or_default().push(slowest(&mut h));
        assert!(is_open(&h));
        h.run();
        let list = rect_of(&h, &rows(&h)[2].0).center();
        h.event(Event::PointerMoved(list));
        h.run();
        for by in [-300.0, -40_000.0, -90_000.0, 20_000.0] {
            h.event(wheel(by));
            times.entry("the list scrolled").or_default().push(slowest(&mut h));
        }
        for (when, key) in [("the next row", Key::ArrowDown), ("the next page", Key::PageDown), ("the next page", Key::PageDown)] {
            h.input_mut().events.extend([one(key, true), one(key, false)]);
            times.entry(when).or_default().push(slowest(&mut h));
        }
        for letter in ["y", " ", "9", "7"] {
            h.event(Event::Text(letter.into()));
            times.entry("a letter typed").or_default().push(slowest(&mut h));
        }
        h.run();
        assert!(listed(&h)[0].ends_with("97 · Class"), "{:?}", listed(&h));
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.add", json!({ "package": packages[n], "name": "Kiosk" })).unwrap();
        times.entry("an agent's change under it").or_default().push(slowest(&mut h));
        tap(&mut h, Key::Escape);
        assert!(!is_open(&h) && read(&mut h, &d).is_empty());
    }
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    let judged = |t: &[f64]| t[t.len() * 95 / 100];
    times.values_mut().for_each(|t| t.sort_by(f64::total_cmp));
    let window = times["the window without it"][times["the window without it"].len() / 2];
    println!(
        "CHOOSE A SYSTEM FRAMES ({build}), 10,000 classes {name}00 to 99; the bar is 16 ms over the {window:.3} ms of the window for {shown:?}:"
    );
    let mut over = Vec::new();
    for (when, t) in &times {
        println!("{when}: median {:.3} ms, judged {:.3} ms, range {:.3} to {:.3} ms", t[t.len() / 2], judged(t), t[0], t[t.len() - 1]);
        if shown.contains(when) && judged(t) > window + 16.0 {
            over.push(format!("{when}: {:.3} ms", judged(t)));
        }
    }
    assert!(over.is_empty(), "longer than one screen refresh: {over:?}");
}
