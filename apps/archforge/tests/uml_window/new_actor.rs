use super::actor_properties::{ENDS_AS_IT_WAS, begin_hold, end_hold, other_branch};
use super::actors::{added, agent};
use super::effective::cut_short;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, prepared, reopened, run, select, tap, typed, undo};
use super::*;
use archforge_mof::Uuid;
use archforge_shell_api::canvas::Tool;
use archforge_ui_egui::actions::available;
use archforge_ui_egui::i18n::tr;
use archforge_ui_egui::testing::{menu_row, said, unnamed};
use archforge_uml::{STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM};
use egui::{Event, ImeEvent, Key, Modifiers, Pos2, vec2};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

pub(super) const TOOL: &str = "workspace.tools.actor";
pub(super) const NAME: &str = "workspace.new-actor.name";
pub(super) const PACKAGE: &str = "workspace.new-actor.package";
pub(super) const CREATE: &str = "workspace.new-actor.create";
pub(super) const CANCEL: &str = "workspace.new-actor.cancel";
pub(super) const NAME_REFUSED: &str = "workspace.new-actor.name.refused";
pub(super) const PACKAGE_REFUSED: &str = "workspace.new-actor.package.refused";
pub(super) const HELD: &str = "workspace.new-actor.held";

pub(super) const SERVICES: &str = "Commerce platform › Services";
pub(super) const ROOMS: &str = "Commerce platform › Services › Rooms";
pub(super) const SHOP: &str = "Commerce platform › Shop";

pub(super) type Made = BTreeMap<&'static str, String>;

pub(super) fn diagram_of(h: &mut Harness<'static, Shell>, element: &str, name: &str) -> String {
    let d = run(h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": element, "name": name }));
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
    h.run();
    d
}

fn use_cases_in(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, Made, String) {
    let (mut h, made) = library(theme, size);
    let d = diagram_of(&mut h, &made["Services"], "Goals");
    select(&mut h, &[]);
    (h, made, d)
}

fn use_cases(theme: ThemeKind) -> (Harness<'static, Shell>, Made, String) {
    use_cases_in(theme, SIZE)
}

pub(super) fn free_spot(h: &Harness<'static, Shell>) -> Pos2 {
    let canvas = rect_of(h, "workspace.canvas");
    canvas.center() + canvas.size() * vec2(-0.1, 0.15)
}

fn open_form(h: &mut Harness<'static, Shell>) -> Pos2 {
    let spot = free_spot(h);
    press(h, TOOL);
    assert_eq!(h.state().canvas.tool, Tool::Place("actor"));
    click(h, spot);
    assert!(is_open(h), "the form opens: {:?}", h.state().canvas.notice);
    spot
}

pub(super) fn is_open(h: &Harness<'static, Shell>) -> bool {
    ids(h).iter().any(|id| id == NAME)
}

pub(super) fn has_keyboard(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(id)))
}

pub(super) fn value(h: &Harness<'static, Shell>, id: &str) -> String {
    use egui_kittest::kittest::NodeT as _;
    let id = archforge_ui_egui::widgets::egui_id(id).accesskit_id();
    let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id).expect("it is drawn");
    node.accesskit_node().value().unwrap_or_default()
}

pub(super) fn name(h: &Harness<'static, Shell>) -> String {
    value(h, NAME)
}

pub(super) fn package(h: &Harness<'static, Shell>) -> String {
    let (said, ..) = said(h, PACKAGE).unwrap();
    said.strip_prefix("Package: ").unwrap_or_else(|| panic!("{said:?}")).to_string()
}

fn selected_text(h: &Harness<'static, Shell>) -> String {
    let state = egui::TextEdit::load_state(&h.ctx, archforge_ui_egui::widgets::egui_id(NAME)).unwrap();
    let range = state.cursor.char_range().unwrap().as_sorted_char_range();
    name(h).chars().skip(range.start.0).take(range.end.0 - range.start.0).collect()
}

fn actors(h: &mut Harness<'static, Shell>) -> Vec<(String, String)> {
    let answer = agent(h, "uml.actor.list", json!({}));
    let path = |a: &Json| a["path"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join(" › ");
    answer["actors"].as_array().unwrap().iter().map(|a| (path(a), a["name"].as_str().unwrap().to_string())).collect()
}

pub(super) fn figures(h: &mut Harness<'static, Shell>, diagram: &str) -> Vec<(String, f64, f64, f64, f64)> {
    let answer = agent(h, "diagram.get", json!({ "diagram": diagram }));
    let side = |n: &Json, key: &str| n[key].as_f64().unwrap();
    let nodes = answer["nodes"].as_array().unwrap();
    nodes.iter().map(|n| (n["title"].as_str().unwrap_or_default().into(), side(n, "x"), side(n, "y"), side(n, "width"), side(n, "height"))).collect()
}

pub(super) fn undo_label(h: &Harness<'static, Shell>) -> Option<String> {
    h.state().session.as_ref().unwrap().undo_label().map(str::to_string)
}

pub(super) fn taken(name: &str) -> String {
    format!("There is an actor named {name} already. You can drag it in from Models.")
}

pub(super) fn rows(h: &Harness<'static, Shell>) -> Vec<(String, String)> {
    rows_under(h, PACKAGE)
}

pub(super) fn rows_under(h: &Harness<'static, Shell>, list: &str) -> Vec<(String, String)> {
    use egui_kittest::kittest::NodeT as _;
    let items = |n: &egui_kittest::Node| n.accesskit_node().role() == egui::accesskit::Role::MenuItem;
    let said: Vec<(egui::Rect, String)> =
        h.root().children_recursive().filter(items).map(|n| (n.rect(), n.accesskit_node().label().unwrap_or_default())).collect();
    let row = |id: &String| id.strip_prefix(&format!("{list}.")).is_some_and(|n| n.parse::<usize>().is_ok());
    let at = |id: &str| said.iter().find(|(place, _)| place.contains(rect_of(h, id).center())).map(|(_, said)| said.clone());
    ids(h).into_iter().filter(row).map(|id| (id.clone(), at(&id).unwrap_or_else(|| panic!("{id} says nothing")))).collect()
}

fn offered(h: &Harness<'static, Shell>) -> Vec<String> {
    rows(h).into_iter().map(|(_, said)| said).collect()
}

fn pick(h: &mut Harness<'static, Shell>, path: &str) {
    press(h, PACKAGE);
    let rows = rows(h);
    let (id, _) = rows.iter().find(|(_, said)| said == path).unwrap_or_else(|| panic!("no {path}: {rows:?}"));
    press(h, &id.clone());
}

pub(super) fn as_before(h: &Harness<'static, Shell>, rows: &archforge_mof::rows::Rows, label: &Option<String>, at: &str) {
    assert!(*rows_now(h) == *rows, "{at}: the model is as it was");
    assert_eq!(undo_label(h), *label, "{at}: and so is the undo list");
}

pub(super) fn back_on_the_canvas(h: &Harness<'static, Shell>, at: &str) {
    closed(h, NAME, at);
}

pub(super) fn closed(h: &Harness<'static, Shell>, name: &str, at: &str) {
    assert!(!ids(h).iter().any(|id| id == name), "{at}: the form is closed");
    let canvas = &h.state().canvas;
    assert_eq!((canvas.tool, canvas.focused), (Tool::Select, true), "{at}");
    assert_eq!(h.ctx.memory(|m| m.focused()), None, "{at}: no field has the keyboard");
}

#[test]
fn a_click_a_name_and_create_make_one_actor_with_its_figure() {
    in_both_appearances(|theme| {
        for by_enter in [true, false] {
            let at = format!("{theme:?}, by Enter {by_enter}");
            let (mut h, made, d) = use_cases(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            let spot = open_form(&mut h);
            for text in ["New actor", "A role played by a person or an external system.", "Name", "Package", "Create", "Cancel"] {
                assert!(painted_has(&h, text), "{at}: {text} in {:?}", painted(&h));
            }
            assert_eq!((name(&h), selected_text(&h), package(&h)), ("Actor 1".into(), "Actor 1".into(), SERVICES.into()), "{at}");
            assert!(has_keyboard(&h, NAME), "{at}");
            as_before(&h, &rows, &label, &at);
            typed(&mut h, "Member");
            assert_eq!(name(&h), "Member", "{at}: typing replaces the name suggested");
            if by_enter {
                tap(&mut h, Key::Enter);
            } else {
                press(&mut h, CREATE);
            }
            back_on_the_canvas(&h, &at);
            assert_eq!(actors(&mut h), [(SERVICES.to_string(), "Member".to_string())], "{at}");
            let all = figures(&mut h, &d);
            let [(title, _, _, width, height)] = &all[..] else { panic!("{at}: one figure, {all:?}") };
            assert_eq!((title.as_str(), *width, *height), ("Member", archforge_uml::ACTOR_SIZE.0, archforge_uml::ACTOR_SIZE.1), "{at}");
            let drawn = rect_of(&h, &node_ids(&h)[0]).center();
            assert!((drawn - spot).length() <= 1.5, "{at}: the figure is where the click was, {drawn:?} for {spot:?}");
            let member = named(&h, archforge_uml::ACTOR, "Member");
            assert_eq!(selection(&h), [doc(&h).by_uuid(member).unwrap()], "{at}: it is selected");
            assert_eq!(undo_label(&h).as_deref(), Some("Add actor"), "{at}");
            tap(&mut h, Key::ArrowDown);
            assert_eq!(figures(&mut h, &d)[0].2, all[0].2 + 1.0, "{at}: the canvas has the keys");
            undo(&mut h);
            let mut again = reopened(&h);
            assert_eq!(actors(&mut again), [(SERVICES.to_string(), "Member".to_string())], "{at}: opened again");
            undo(&mut h);
            as_before(&h, &rows, &label, &format!("{at}, undone"));
            assert!(alive_in(&h, Uuid::parse(&made["Services"]).unwrap()));
        }
    });
}

#[test]
fn the_figure_is_where_the_click_was_on_a_canvas_zoomed_and_scrolled() {
    for zoom in [0.5, 1.7] {
        let (mut h, _, d) = use_cases(ThemeKind::Light);
        let canvas = &mut h.state_mut().canvas;
        (canvas.zoom, canvas.pan) = (zoom, canvas.pan + vec2(-333.0, 214.0));
        h.run();
        let spot = open_form(&mut h);
        typed(&mut h, "Member");
        tap(&mut h, Key::Enter);
        assert_eq!(figures(&mut h, &d).len(), 1, "{zoom}");
        let drawn = rect_of(&h, &node_ids(&h)[0]).center();
        assert!((drawn - spot).length() <= 1.0 + zoom, "{zoom}: {drawn:?} for {spot:?}");
    }
}

#[test]
fn a_person_and_an_external_system_are_made_alike() {
    in_both_appearances(|theme| {
        let (mut h, _, d) = use_cases(theme);
        let elements = |h: &Harness<'static, Shell>| doc(h).alive().count();
        let mut grew = Vec::new();
        for (i, called) in ["Member", "Notification service"].into_iter().enumerate() {
            let before = elements(&h);
            let spot = rect_of(&h, "workspace.canvas").center() + vec2(-250.0 + 300.0 * i as f32, 90.0);
            press(&mut h, TOOL);
            click(&mut h, spot);
            let controls: Vec<String> = ids(&h).into_iter().filter(|id| id.starts_with("workspace.new-actor.")).collect();
            assert_eq!(controls.len(), 4, "{theme:?}: a name, a package and two buttons, {controls:?}");
            typed(&mut h, called);
            tap(&mut h, Key::Enter);
            grew.push(elements(&h) - before);
        }
        assert_eq!(grew, [2, 2], "{theme:?}: an actor and its figure each time");
        let all = figures(&mut h, &d);
        let sizes: Vec<_> = all.iter().map(|(title, _, _, width, height)| (title.as_str(), *width, *height)).collect();
        let (width, height) = archforge_uml::ACTOR_SIZE;
        assert_eq!(sizes[0], ("Member", width, height), "{theme:?}");
        assert_eq!((sizes[1].0, sizes[1].2, all.len()), ("Notification service", height, 2), "{theme:?}: {sizes:?}");
    });
}

#[test]
fn escape_and_cancel_make_nothing() {
    in_both_appearances(|theme| {
        for way in ["Escape", "Cancel", "Space on Cancel"] {
            let at = format!("{theme:?}, {way}");
            let (mut h, _, _) = use_cases(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            open_form(&mut h);
            typed(&mut h, "Member");
            match way {
                "Escape" => tap(&mut h, Key::Escape),
                "Cancel" => press(&mut h, CANCEL),
                _ => {
                    (0..3).for_each(|_| tap(&mut h, Key::Tab));
                    assert!(has_keyboard(&h, CANCEL), "{at}");
                    tap(&mut h, Key::Space);
                }
            }
            back_on_the_canvas(&h, &at);
            as_before(&h, &rows, &label, &at);
            open_form(&mut h);
            assert_eq!((name(&h), selected_text(&h)), ("Actor 1".into(), "Actor 1".into()), "{at}: it starts afresh");
        }
    });
}

#[test]
fn an_empty_name_is_refused_under_the_name() {
    in_both_appearances(|theme| {
        for by_enter in [true, false] {
            let at = format!("{theme:?}, by Enter {by_enter}");
            let (mut h, _, _) = use_cases(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            open_form(&mut h);
            tap(&mut h, Key::Backspace);
            assert_eq!(name(&h), "", "{at}: the name suggested can be taken away and stays away");
            let create = |h: &mut Harness<'static, Shell>| if by_enter { tap(h, Key::Enter) } else { press(h, CREATE) };
            create(&mut h);
            read_out(&h, "A name can't be empty.", NAME_REFUSED);
            assert!(is_open(&h) && has_keyboard(&h, NAME), "{at}");
            let (field, why, below) = (rect_of(&h, NAME), rect_of(&h, NAME_REFUSED), rect_of(&h, PACKAGE));
            assert!(field.bottom() < why.top() && why.bottom() < below.top(), "{at}: {field:?} {why:?} {below:?}");
            as_before(&h, &rows, &label, &at);
            typed(&mut h, "Member");
            assert!(!ids(&h).iter().any(|id| id == NAME_REFUSED), "{at}: the refusal was of the empty name");
            create(&mut h);
            assert_eq!(actors(&mut h).len(), 1, "{at}");
        }
    });
}

#[test]
fn a_name_an_actor_has_is_refused_with_the_hint_about_models() {
    in_both_appearances(|theme| {
        let (mut h, made, d) = use_cases(theme);
        added(&mut h, &made["Services"], "Member");
        select(&mut h, &[]);
        let (rows, label) = (rows_now(&h), undo_label(&h));
        open_form(&mut h);
        typed(&mut h, "member");
        tap(&mut h, Key::Enter);
        read_out(&h, &taken("Member"), NAME_REFUSED);
        assert!(is_open(&h) && has_keyboard(&h, NAME), "{theme:?}");
        assert_eq!(cut_short(&h), Vec::<String>::new(), "{theme:?}: the reason is whole");
        as_before(&h, &rows, &label, &format!("{theme:?}"));
        assert_eq!(figures(&mut h, &d).len(), 0, "{theme:?}");
        let refused = |h: &Harness<'static, Shell>| ids(h).iter().any(|id| id == NAME_REFUSED);
        pick(&mut h, SHOP);
        assert_eq!((refused(&h), name(&h).as_str()), (false, "member"), "{theme:?}: no actor of Shop has it");
        pick(&mut h, SERVICES);
        assert!(refused(&h), "{theme:?}: the same name in the same package is refused still");
        let member = named(&h, archforge_uml::ACTOR, "Member").to_string();
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": "Reader" }));
        assert!(!refused(&h), "{theme:?}: the name is free now");
        press(&mut h, CREATE);
        assert_eq!(actors(&mut h).len(), 2, "{theme:?}");
    });
}

#[test]
fn a_typed_name_that_an_agent_takes_meanwhile_is_refused_the_same() {
    in_both_appearances(|theme| {
        let (mut h, made, d) = use_cases(theme);
        open_form(&mut h);
        typed(&mut h, "Member");
        added(&mut h, &made["Services"], "Member");
        assert_eq!((name(&h).as_str(), has_keyboard(&h, NAME)), ("Member", true), "{theme:?}: a typed name stays");
        let rows = rows_now(&h);
        tap(&mut h, Key::Enter);
        read_out(&h, &taken("Member"), NAME_REFUSED);
        assert!(*rows_now(&h) == *rows && figures(&mut h, &d).is_empty(), "{theme:?}: no second actor and no figure");
        typed(&mut h, " of the club");
        tap(&mut h, Key::Enter);
        assert_eq!(figures(&mut h, &d).len(), 1, "{theme:?}");
    });
}

#[test]
fn the_refusal_names_the_actor_as_it_is_called_now() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = use_cases(theme);
        let guest = added(&mut h, &made["Services"], "guest");
        open_form(&mut h);
        typed(&mut h, "GUEST");
        tap(&mut h, Key::Enter);
        read_out(&h, &taken("guest"), NAME_REFUSED);
        agent(&mut h, "uml.actor.rename", json!({ "actor": guest, "name": "GUEST" }));
        read_out(&h, &taken("GUEST"), NAME_REFUSED);
        agent(&mut h, "element.remove", json!({ "ids": [guest] }));
        added(&mut h, &made["Services"], "Guest");
        read_out(&h, &taken("Guest"), NAME_REFUSED);
    });
}

#[test]
fn the_actor_goes_into_the_package_picked() {
    in_both_appearances(|theme| {
        let (mut h, made, d) = use_cases(theme);
        run(&mut h, "uml.package.add", json!({ "name": "Rooms", "parent": made["Shop"] }));
        select(&mut h, &[]);
        open_form(&mut h);
        press(&mut h, PACKAGE);
        let rooms_of_shop = format!("{SHOP} › Rooms");
        assert_eq!(offered(&h), ["Commerce platform", SERVICES, ROOMS, SHOP, &rooms_of_shop], "{theme:?}");
        tap(&mut h, Key::Escape);
        typed(&mut h, "x");
        press(&mut h, NAME);
        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, "Member");
        pick(&mut h, &rooms_of_shop);
        assert_eq!((package(&h), name(&h)), (rooms_of_shop.clone(), "Member".into()), "{theme:?}");
        press(&mut h, CREATE);
        assert_eq!(actors(&mut h), [(rooms_of_shop, "Member".to_string())], "{theme:?}");
        assert_eq!(figures(&mut h, &d).len(), 1, "{theme:?}: on the diagram of Services");
    });
}

#[test]
fn on_a_diagram_of_a_class_the_nearest_package_is_chosen() {
    let (mut h, made) = prepared(ThemeKind::Light, SIZE);
    for (element, package_of_it) in [("Desk", SERVICES), ("Drawer", SERVICES), ("Rooms.Services", ROOMS), ("Shop.Desk", SHOP), ("Shop", SHOP)] {
        diagram_of(&mut h, &made[element], element);
        open_form(&mut h);
        assert_eq!(package(&h), package_of_it, "{element}");
        tap(&mut h, Key::Enter);
        let last = actors(&mut h);
        assert!(last.iter().any(|(path, _)| path == package_of_it), "{element}: {last:?}");
    }
}

#[test]
fn the_suggested_name_is_free_in_the_chosen_package() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = use_cases(theme);
        added(&mut h, &made["Services"], "Actor 1");
        added(&mut h, &made["Shop"], "Actor 2");
        added(&mut h, &made["Shop"], "actor 1");
        select(&mut h, &[]);
        open_form(&mut h);
        assert_eq!((name(&h), selected_text(&h)), ("Actor 2".into(), "Actor 2".into()), "{theme:?}");
        added(&mut h, &made["Services"], "Actor 2");
        assert_eq!((name(&h), selected_text(&h)), ("Actor 3".into(), "Actor 3".into()), "{theme:?}: an agent took it");
        pick(&mut h, ROOMS);
        assert_eq!(name(&h), "Actor 1", "{theme:?}");
        pick(&mut h, SHOP);
        assert_eq!(name(&h), "Actor 3", "{theme:?}");
        press(&mut h, CREATE);
        assert!(actors(&mut h).contains(&(SHOP.to_string(), "Actor 3".to_string())), "{theme:?}");
    });
}

#[test]
fn a_typed_name_is_never_replaced() {
    let composing = |t: &str| Event::Ime(ImeEvent::Preedit { text: t.into(), active_range_chars: None });
    let ways: [(&str, Vec<Event>, &str); 5] = [
        ("typed", vec![Event::Text("Guest".into())], "Guest"),
        ("pasted over itself", vec![Event::Paste("Actor 1".into())], "Actor 1"),
        ("composed", vec![composing("カイ"), Event::Ime(ImeEvent::Commit("会員".into()))], "会員"),
        ("being composed", vec![composing("カイイン")], "カイイン"),
        (
            "one letter more",
            vec![Event::Key { key: Key::End, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }, Event::Text("0".into())],
            "Actor 10",
        ),
    ];
    for (way, events, is) in ways {
        let (mut h, made, _) = use_cases(ThemeKind::Light);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        open_form(&mut h);
        events.into_iter().for_each(|e| h.event(e));
        h.run();
        assert_eq!(name(&h), is, "{way}");
        added(&mut h, &made["Services"], is);
        assert_eq!(name(&h), is, "{way}: an agent took it");
        if way != "being composed" {
            pick(&mut h, SHOP);
            assert_eq!((package(&h).as_str(), name(&h).as_str()), (SHOP, is), "{way}: another package");
            press(&mut h, CREATE);
            assert!(actors(&mut h).contains(&(SHOP.to_string(), is.to_string())), "{way}");
        }
    }
}

#[test]
fn a_package_removed_meanwhile_is_named_and_asks_for_another() {
    in_both_appearances(|theme| {
        let (mut h, made, d) = use_cases(theme);
        open_form(&mut h);
        typed(&mut h, "Member");
        pick(&mut h, ROOMS);
        agent(&mut h, "element.remove", json!({ "ids": [made["Rooms"]] }));
        let why = format!("{ROOMS} was removed. Choose another package.");
        read_out(&h, &why, PACKAGE_REFUSED);
        assert_eq!((name(&h).as_str(), package(&h).as_str()), ("Member", "Choose a package"), "{theme:?}");
        assert_eq!(cut_short(&h), Vec::<String>::new(), "{theme:?}");
        for by_enter in [true, false] {
            if by_enter {
                press(&mut h, NAME);
                tap(&mut h, Key::Enter);
            } else {
                press(&mut h, CREATE);
            }
            assert!(is_open(&h) && has_keyboard(&h, PACKAGE), "{theme:?}: it asks for a package");
            assert_eq!(actors(&mut h), [], "{theme:?}");
        }
        undo(&mut h);
        assert_eq!(package(&h), "Choose a package", "{theme:?}: it picks none itself, not even the same one");
        pick(&mut h, SHOP);
        assert_eq!((name(&h).as_str(), package(&h).as_str()), ("Member", SHOP), "{theme:?}");
        press(&mut h, CREATE);
        assert_eq!(actors(&mut h), [(SHOP.to_string(), "Member".to_string())], "{theme:?}");
        assert_eq!(figures(&mut h, &d).len(), 1, "{theme:?}");
    });
}

#[test]
fn a_diagram_removed_meanwhile_closes_the_form_and_says_so() {
    in_both_appearances(|theme| {
        for another in [true, false] {
            let at = format!("{theme:?}, another open {another}");
            let (mut h, made, d) = use_cases(theme);
            if another {
                diagram_of(&mut h, &made["Shop"], "Shop goals");
                archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
                h.run();
            }
            open_form(&mut h);
            typed(&mut h, "Member");
            press(&mut h, PACKAGE);
            agent(&mut h, "diagram.remove", json!({ "diagram": d }));
            back_on_the_canvas(&h, &at);
            let removed = "The diagram was removed, so no actor was made.";
            assert_eq!(h.state().canvas.notice.as_deref(), Some(removed), "{at}");
            read_out(&h, removed, "workspace.canvas.notice");
            assert_eq!(actors(&mut h), [], "{at}");
            tap(&mut h, Key::Enter);
            undo(&mut h);
            assert!(!is_open(&h) && actors(&mut h).is_empty(), "{at}: it stays closed");
        }
    });
}

#[test]
fn a_diagram_an_agent_opens_meanwhile_changes_nothing_in_the_form() {
    in_both_appearances(|theme| {
        for then in ["another diagram", "a structure diagram", "the tab closed"] {
            let at = format!("{theme:?}, {then}");
            let (mut h, made, d) = use_cases(theme);
            let other = match then {
                "the tab closed" => None,
                "another diagram" => Some(run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Shop"], "name": "Other" }))),
                _ => Some(run(&mut h, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Other" }))),
            };
            let spot = open_form(&mut h);
            typed(&mut h, "Mem");
            match &other {
                Some(other) => archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(other).unwrap()),
                None => archforge_ui_egui::canvas::close_tab(h.state_mut(), Uuid::parse(&d).unwrap()),
            }
            h.run();
            assert!(is_open(&h) && has_keyboard(&h, NAME), "{at}");
            typed(&mut h, "ber");
            tap(&mut h, Key::Enter);
            back_on_the_canvas(&h, &at);
            assert_eq!(actors(&mut h), [(SERVICES.to_string(), "Member".to_string())], "{at}");
            if let Some(other) = &other {
                assert_eq!(figures(&mut h, other).len(), 0, "{at}");
            }
            archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
            h.run();
            assert_eq!(figures(&mut h, &d).len(), 1, "{at}");
            assert!(then == "the tab closed" || (rect_of(&h, &node_ids(&h)[0]).center() - spot).length() < 2.0, "{at}");
        }
    });
}

#[test]
fn what_an_agent_does_leaves_the_form_as_it_is() {
    let (mut h, made, d) = use_cases(ThemeKind::Light);
    open_form(&mut h);
    typed(&mut h, "Member");
    press(&mut h, PACKAGE);
    typed(&mut h, "serv");
    assert_eq!(offered(&h), [SERVICES, ROOMS]);
    let steps: [(&str, &str, Json); 5] = [
        ("a class", "uml.class.add", json!({ "package": made["Shop"], "name": "Till" })),
        ("a selection", "view.select", json!({ "ids": [made["Desk"]] })),
        ("a removal", "element.remove", json!({ "ids": [made["Loan"]] })),
        ("a note", "diagram.note", json!({ "diagram": d, "text": "Ask", "x": 0, "y": 0 })),
        ("a package renamed", "uml.package.rename", json!({ "package": made["Services"], "name": "Service desk" })),
    ];
    for (what, command, params) in steps {
        agent(&mut h, command, params);
        assert!(is_open(&h) && !rows(&h).is_empty(), "{what}: the form and its list stay");
    }
    let session = |h: &mut Harness<'static, Shell>, redo: bool| {
        let s = h.state_mut().session.as_mut().unwrap();
        if redo {
            s.redo().unwrap()
        } else {
            s.undo().unwrap()
        };
        h.run();
    };
    for redo in [false, true] {
        session(&mut h, redo);
        assert!(is_open(&h) && !rows(&h).is_empty(), "redo {redo}");
    }
    tap(&mut h, Key::Escape);
    assert_eq!((name(&h).as_str(), package(&h).as_str()), ("Member", "Commerce platform › Service desk"));
    press(&mut h, CREATE);
    assert_eq!(figures(&mut h, &d).iter().filter(|(title, ..)| title == "Member").count(), 1);
}

#[test]
fn while_the_project_is_busy_create_waits_and_says_why() {
    in_both_appearances(|theme| {
        for ending in ENDS_AS_IT_WAS {
            let at = format!("{theme:?}, {ending}");
            let (mut h, _, _) = use_cases(theme);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            open_form(&mut h);
            typed(&mut h, "Member");
            let rows = rows_now(&h);
            begin_hold(&mut h, ending);
            read_out(&h, "The project is busy", HELD);
            assert!(said(&h, CREATE).unwrap().1, "{at}: Create is off");
            for id in [PACKAGE, CANCEL, NAME] {
                tap(&mut h, Key::Tab);
                assert!(has_keyboard(&h, id), "{at}: {id}");
            }
            tap(&mut h, Key::Enter);
            press(&mut h, CREATE);
            assert!(is_open(&h) && *rows_now(&h) == *rows, "{at}: it does nothing");
            end_hold(&mut h, &host, ending);
            assert_eq!((is_open(&h), name(&h).as_str(), said(&h, CREATE).unwrap().1), (true, "Member", false), "{at}");
            assert!(!ids(&h).iter().any(|id| id == HELD), "{at}");
            tap(&mut h, Key::Enter);
            assert_eq!(actors(&mut h), [(SERVICES.to_string(), "Member".to_string())], "{at}");
        }
    });
}

#[test]
fn an_older_version_sets_the_form_aside_until_current_work_is_back() {
    let (mut h, _, d) = use_cases(ThemeKind::Light);
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let there = rows_now(&h);
    press(&mut h, TOOL);
    begin_hold(&mut h, "a version read");
    let spot = free_spot(&h);
    click(&mut h, spot);
    typed(&mut h, "Member");
    read_out(&h, "The project is busy", HELD);
    host.reads.lock().unwrap().remove(0).1.send(Ok(there.clone())).unwrap();
    h.steps(4);
    assert!(h.state().viewing().is_some() && !is_open(&h), "the version is shown without it");
    assert!(!available(h.state(), "model.actor"));
    assert!(h.state_mut().back_to_current_work());
    h.run();
    assert_eq!((name(&h).as_str(), has_keyboard(&h, NAME), *rows_now(&h) == *there), ("Member", true, true));
    tap(&mut h, Key::Enter);
    assert_eq!((figures(&mut h, &d).len(), is_open(&h)), (1, false));
}

pub(super) const SWITCHES: [&str; 4] =
    ["another branch", "another branch, begun before the form opened", "a restore", "a restore of the version shown"];

pub(super) type Window = Harness<'static, Shell>;

pub(super) fn restored(h: &mut Window, host: &SavingHost, there: std::sync::Arc<archforge_mof::rows::Rows>) {
    host.reads.lock().unwrap().remove(0).1.send(Ok(there)).unwrap();
    h.steps(4);
    host.restores.lock().unwrap().pop().unwrap().0.send(Ok(())).unwrap();
    h.steps(8);
    assert!(!h.state().is_held());
}

fn switched(way: &str, there: impl Fn(&mut Window, &Made, &str), fill: impl Fn(&mut Window)) -> (Window, String) {
    switched_with([TOOL, HELD], || use_cases(ThemeKind::Light), way, there, fill)
}

pub(super) fn switched_with(
    [tool, busy]: [&str; 2],
    start: impl Fn() -> (Window, Made, String),
    way: &str,
    there: impl Fn(&mut Window, &Made, &str),
    fill: impl Fn(&mut Window),
) -> (Window, String) {
    let there = {
        let (mut h, made, d) = start();
        there(&mut h, &made, &d);
        rows_now(&h)
    };
    let (mut h, _, d) = start();
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let next_id = h.state().services.ids.clone().unwrap();
    let not_the_ids_made_there = 100;
    (0..not_the_ids_made_there).for_each(|_| _ = next_id());
    press(&mut h, tool);
    match way {
        "another branch, begun before the form opened" => begin_hold(&mut h, "a switch refused"),
        "a restore of the version shown" => begin_hold(&mut h, "a version read"),
        _ => {}
    }
    let spot = free_spot(&h);
    click(&mut h, spot);
    fill(&mut h);
    if way == "another branch" {
        begin_hold(&mut h, "a switch refused");
    }
    if way == "a restore of the version shown" {
        host.reads.lock().unwrap().remove(0).1.send(Ok(rows_now(&h))).unwrap();
        h.steps(4);
        assert!(h.state().viewing().is_some() && ids(&h).iter().all(|id| !id.ends_with(".create")), "{way}");
    }
    if way.starts_with("a restore") {
        h.state_mut().restore_version("c1", "2026-11-06T15:05:00Z").unwrap();
        h.steps(3);
    }
    read_out(&h, "The project is busy", busy);
    if way.starts_with("a restore") {
        restored(&mut h, &host, there);
    } else {
        other_branch(&mut h, &host, there);
    }
    assert!(!h.state().is_held() && h.state().viewing().is_none(), "{way}");
    (h, d)
}

#[test]
fn a_switch_of_branch_and_a_restore_leave_the_form_with_what_was_typed() {
    for way in SWITCHES {
        let more = |h: &mut Window, made: &Made, _: &str| _ = added(h, &made["Services"], "Actor 1");
        let (mut h, d) = switched(way, more, |h| typed(h, "Member"));
        assert_eq!((name(&h).as_str(), package(&h).as_str(), has_keyboard(&h, NAME)), ("Member", SERVICES, true), "{way}");
        typed(&mut h, "s");
        tap(&mut h, Key::Enter);
        assert!(!is_open(&h), "{way}");
        let both = ["Actor 1", "Members"].map(|name| (SERVICES.to_string(), name.to_string()));
        assert_eq!((actors(&mut h), figures(&mut h, &d).len()), (both.to_vec(), 1), "{way}: made in the model that is there now");

        let (h, _) = switched(way, more, |_| {});
        assert_eq!((name(&h).as_str(), selected_text(&h).as_str()), ("Actor 2", "Actor 2"), "{way}: the name suggested is free there");
    }
}

#[test]
fn a_package_that_is_not_there_after_a_switch_is_asked_for() {
    for way in SWITCHES {
        let without_shop = |h: &mut Window, made: &Made, _: &str| _ = agent(h, "element.remove", json!({ "ids": [made["Shop"]] }));
        let (mut h, d) = switched(way, without_shop, |h| {
            typed(h, "Member");
            pick(h, SHOP);
        });
        read_out(&h, &format!("{SHOP} was removed. Choose another package."), PACKAGE_REFUSED);
        assert_eq!((name(&h).as_str(), package(&h).as_str()), ("Member", "Choose a package"), "{way}");
        pick(&mut h, ROOMS);
        press(&mut h, CREATE);
        assert_eq!((actors(&mut h), figures(&mut h, &d).len()), (vec![(ROOMS.to_string(), "Member".to_string())], 1), "{way}");
    }
}

#[test]
fn an_open_package_list_goes_on_after_a_switch() {
    for way in SWITCHES {
        let services_of_shop = format!("{SHOP} › Services");
        let other_packages = |h: &mut Window, made: &Made, _: &str| {
            agent(h, "element.remove", json!({ "ids": [made["Rooms"]] }));
            run(h, "uml.package.add", json!({ "name": "Services", "parent": made["Shop"] }));
        };
        let (mut h, _) = switched(way, other_packages, |h| {
            typed(h, "Member");
            press(h, PACKAGE);
            typed(h, "serv");
            assert_eq!(offered(h), [SERVICES, ROOMS], "{way}");
        });
        assert_eq!((offered(&h), has_keyboard(&h, PACKAGE)), (vec![SERVICES.to_string(), services_of_shop.clone()], true), "{way}");
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::Enter);
        assert_eq!((name(&h), package(&h), offered(&h).len()), ("Member".to_string(), services_of_shop.clone(), 0), "{way}");
        press(&mut h, CREATE);
        assert_eq!(actors(&mut h), [(services_of_shop, "Member".to_string())], "{way}");
    }
}

#[test]
fn a_diagram_that_is_not_there_after_a_switch_closes_the_form_and_says_so() {
    for way in SWITCHES {
        for list in [false, true] {
            let at = format!("{way}, the list open {list}");
            let without_the_diagram = |h: &mut Window, _: &Made, d: &str| _ = agent(h, "diagram.remove", json!({ "diagram": d }));
            let (mut h, _) = switched(way, without_the_diagram, |h| {
                typed(h, "Member");
                if list {
                    press(h, PACKAGE);
                }
            });
            assert!(!is_open(&h) && h.state().panels.menu.is_none(), "{at}");
            read_out(&h, "The diagram was removed, so no actor was made.", "workspace.canvas.notice");
            tap(&mut h, Key::Enter);
            assert_eq!(actors(&mut h), [], "{at}");
        }
    }
}

pub(super) fn a_project_with_goals(h: &mut Window) -> String {
    let root = run(h, "uml.model.root", json!({}));
    run(h, "uml.package.add", json!({ "name": "Desk" }));
    let d = diagram_of(h, &root, "Goals");
    select(h, &[]);
    d
}

pub(super) fn goes_to(h: &mut Window, project: &archforge_ui_egui::Opened) {
    h.state_mut().open_project(project.clone());
    h.run_steps(8);
}

#[test]
fn the_form_waits_in_its_own_project_while_another_shows() {
    let other = archforge_ui_egui::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() };
    for list in [false, true] {
        let at = format!("the list open {list}");
        let (mut h, _) = saving_harness(Some(commerce()), None);
        let ours = a_project_with_goals(&mut h);
        open_form(&mut h);
        typed(&mut h, "Member");
        if list {
            press(&mut h, PACKAGE);
            typed(&mut h, "desk");
        }

        goes_to(&mut h, &other);
        assert!(!is_open(&h) && !painted_has(&h, "New actor"), "{at}: nothing of it over the other project");
        let theirs = a_project_with_goals(&mut h);
        open_form(&mut h);
        assert_eq!((name(&h).as_str(), selected_text(&h).as_str()), ("Actor 1", "Actor 1"), "{at}: a form of its own");
        (0..2).for_each(|_| tap(&mut h, Key::Tab));
        assert!(has_keyboard(&h, CREATE), "{at}");

        goes_to(&mut h, &commerce());
        assert_eq!(name(&h), "Member", "{at}");
        if list {
            assert_eq!((offered(&h), has_keyboard(&h, PACKAGE)), (vec!["Commerce platform › Desk".to_string()], true), "{at}: still narrowed");
            tap(&mut h, Key::Escape);
            press(&mut h, NAME);
        }
        assert!(has_keyboard(&h, NAME), "{at}");
        key(&mut h, Key::Z, Modifiers::COMMAND);
        assert_eq!(name(&h), "Member", "{at}: nothing typed in the other project's form comes with it");
        let enter = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
        h.input_mut().events.extend([Event::Text("s".into()), enter(true), enter(false)]);
        h.run_steps(8);
        assert_eq!((actors(&mut h), figures(&mut h, &ours).len()), (vec![("Commerce platform".to_string(), "Members".to_string())], 1), "{at}");

        goes_to(&mut h, &other);
        assert_eq!((name(&h).as_str(), selected_text(&h).as_str(), has_keyboard(&h, NAME)), ("Actor 1", "Actor 1", true), "{at}: and back");
        assert_eq!(actors(&mut h), [], "{at}: nothing was made here");
        typed(&mut h, "Guest");
        tap(&mut h, Key::Enter);
        assert_eq!((actors(&mut h), figures(&mut h, &theirs).len()), (vec![("Other".to_string(), "Guest".to_string())], 1), "{at}");
    }
}

#[test]
fn home_and_a_frame_without_a_model_leave_the_form_as_it_was() {
    let (mut h, _) = saving_harness(Some(commerce()), None);
    a_project_with_goals(&mut h);
    open_form(&mut h);
    typed(&mut h, "Member");
    let session = h.state_mut().session.take();
    h.run_steps(2);
    assert!(!is_open(&h));
    h.state_mut().session = session;
    h.run();
    assert_eq!(name(&h), "Member");
    h.state_mut().go_home();
    h.run_steps(8);
    assert!(!is_open(&h));
    goes_to(&mut h, &commerce());
    assert_eq!((name(&h).as_str(), has_keyboard(&h, NAME)), ("Member", true));
}

#[test]
fn a_figure_gets_the_size_its_name_needs() {
    let (mut h, made, d) = use_cases(ThemeKind::Light);
    let long = "Customer service representative for the northern region";
    open_form(&mut h);
    typed(&mut h, long);
    tap(&mut h, Key::Enter);
    let other = run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Shop"], "name": "Other" }));
    let actor = agent(&mut h, "uml.actor.list", json!({}))["actors"][0]["id"].clone();
    run(&mut h, "diagram.place", json!({ "diagram": other, "element": actor, "x": 0, "y": 0 }));
    let size = |(_, _, _, width, height): &(String, f64, f64, f64, f64)| (*width, *height);
    let (made_here, placed) = (size(&figures(&mut h, &d)[0]), size(&figures(&mut h, &other)[0]));
    assert_eq!(made_here, placed);
    let (width, height) = archforge_uml::ACTOR_SIZE;
    assert!(placed.0 > width || placed.1 > height, "{placed:?} for the lines of its name");
}

#[test]
fn a_package_is_found_by_its_path_as_the_list_shows_it() {
    let (mut h, _, _) = use_cases(ThemeKind::Light);
    open_form(&mut h);
    for (path, rows) in [(ROOMS, vec![ROOMS]), ("services › rooms", vec![ROOMS]), ("Commerce platform › Shop", vec![SHOP])] {
        press(&mut h, PACKAGE);
        typed(&mut h, path);
        assert_eq!(offered(&h), rows, "{path}");
        tap(&mut h, Key::Escape);
    }
}

#[test]
fn an_older_notice_goes_as_the_form_opens() {
    let (mut h, made, d) = use_cases(ThemeKind::Light);
    let member = added(&mut h, &made["Services"], "Member");
    run(&mut h, "diagram.place", json!({ "diagram": d, "element": member, "x": 0, "y": 0 }));
    h.state_mut().canvas.notice = Some("Already on this diagram".into());
    h.run();
    assert!(painted_has(&h, "Already on this diagram"));
    open_form(&mut h);
    assert!(!painted_has(&h, "Already on this diagram"));
}

#[test]
fn a_click_beside_the_form_does_nothing() {
    in_both_appearances(|theme| {
        let (mut h, _, d) = use_cases(theme);
        open_form(&mut h);
        let rows = rows_now(&h);
        let form = rect_of(&h, NAME).union(rect_of(&h, CREATE)).expand(24.0);
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, canvas.left_top() + vec2(20.0, 80.0));
        assert_eq!(selected_text(&h), "Actor 1", "{theme:?}: the name suggested is still replaced by typing");
        typed(&mut h, "Member");
        for beside in [canvas.left_top() + vec2(20.0, 80.0), rect_of(&h, TOOL).center(), form.center_top() - vec2(0.0, 40.0), Pos2::new(3.0, 3.0)] {
            assert!(!form.contains(beside));
            click(&mut h, beside);
            assert_eq!((is_open(&h), has_keyboard(&h, NAME)), (true, true), "{theme:?}: {beside:?}");
        }
        typed(&mut h, "s");
        assert_eq!((name(&h).as_str(), *rows_now(&h) == *rows), ("Members", true), "{theme:?}: what was typed stays");
        press(&mut h, PACKAGE);
        click(&mut h, canvas.left_top() + vec2(20.0, 80.0));
        assert_eq!((is_open(&h), offered(&h).len(), has_keyboard(&h, PACKAGE)), (true, 0, true), "{theme:?}: only the list closes");
        press(&mut h, CREATE);
        assert_eq!(figures(&mut h, &d).len(), 1, "{theme:?}");
    });
}

#[test]
fn the_package_list_works_by_its_keys() {
    in_both_appearances(|theme| {
        let (mut h, _, _) = use_cases(theme);
        let rows = rows_now(&h);
        open_form(&mut h);
        typed(&mut h, "Member");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, PACKAGE), "{theme:?}");
        tap(&mut h, Key::Space);
        assert_eq!(offered(&h).len(), 4, "{theme:?}: Space opens it");
        typed(&mut h, "platform sho");
        assert_eq!(offered(&h), [SHOP], "{theme:?}");
        tap(&mut h, Key::Escape);
        assert_eq!((is_open(&h), offered(&h).len(), package(&h).as_str()), (true, 0, SERVICES), "{theme:?}: Escape closes only the list");
        tap(&mut h, Key::Enter);
        assert_eq!(offered(&h).len(), 4, "{theme:?}: it opens whole again");
        typed(&mut h, "serv");
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::Enter);
        assert_eq!((is_open(&h), offered(&h).len(), package(&h).as_str()), (true, 0, ROOMS), "{theme:?}");
        assert!(*rows_now(&h) == *rows, "{theme:?}: Enter did not press Create too");
        assert_eq!((name(&h).as_str(), has_keyboard(&h, PACKAGE)), ("Member", true), "{theme:?}: nothing was typed into the name");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, CREATE), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert_eq!(actors(&mut h), [(ROOMS.to_string(), "Member".to_string())], "{theme:?}");
    });
}

#[test]
fn keys_pressed_in_one_frame_do_what_they_do_one_by_one() {
    let press = |key| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    let (mut h, _, _) = use_cases(ThemeKind::Light);
    open_form(&mut h);
    let text = |text: &str| vec![Event::Text(text.into())];
    let [tab, enter, escape] = [Key::Tab, Key::Enter, Key::Escape].map(|key| press(key).to_vec());
    let [down, up] = press(Key::Space);
    let space = vec![down, Event::Text(" ".into()), up];
    let events = [text("Member"), tab.clone(), space, text("shop"), enter.clone(), tab, enter.clone(), escape, enter].concat();
    h.input_mut().events.extend(events);
    h.run();
    assert_eq!((is_open(&h), actors(&mut h)), (false, vec![(SHOP.to_string(), "Member".to_string())]));
}

pub(super) fn wheel(h: &mut Harness<'static, Shell>, at: Pos2, dy: f32) {
    h.event(Event::PointerMoved(at));
    let (unit, phase, source) = (egui::MouseWheelUnit::Point, egui::TouchPhase::Move, egui::MouseWheelSource::Wheel);
    h.event(Event::MouseWheel { unit, delta: vec2(0.0, dy), modifiers: Modifiers::NONE, phase, source });
    h.run();
}

#[test]
fn the_mouse_and_the_keys_take_turns_on_a_long_list_in_a_small_window() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = use_cases_in(theme, vec2(800.0, 500.0));
        let mut parent = made["Services"].clone();
        for depth in 0..40 {
            parent = run(
                &mut h,
                "uml.package.add",
                json!({ "name": format!("Services {depth}"), "parent": if depth % 8 == 0 { &made["Services"] } else { &parent } }),
            );
        }
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        select(&mut h, &[]);
        open_form(&mut h);
        let window = egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 500.0));
        press(&mut h, PACKAGE);
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::ArrowDown);
        let first = offered(&h);
        let under = (h.state().canvas.pan, h.state().canvas.zoom, h.state().diagrams.scroll.clone());
        let list = rows(&h).iter().map(|(id, _)| rect_of(&h, id)).reduce(egui::Rect::union).unwrap();
        assert!(window.contains_rect(list), "{theme:?}: {list:?}");
        for x in [list.left() + 4.0, list.center().x, list.right() - 4.0] {
            wheel(&mut h, egui::pos2(x, list.center().y), -120.0);
        }
        rest(&mut h);
        assert_ne!(offered(&h), first, "{theme:?}: the wheel scrolls the list");
        assert_eq!((h.state().canvas.pan, h.state().canvas.zoom, h.state().diagrams.scroll.clone()), under, "{theme:?}: and nothing under it");
        tap(&mut h, Key::Enter);
        assert_eq!(package(&h), SERVICES, "{theme:?}: Enter picks the row the keys are on");

        press(&mut h, PACKAGE);
        wheel(&mut h, list.center(), -200.0);
        rest(&mut h);
        let (id, path) = rows(&h)[2].clone();
        press(&mut h, &id);
        assert_eq!((package(&h), has_keyboard(&h, PACKAGE)), (path.clone(), true), "{theme:?}");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, CREATE), "{theme:?}: Tab goes on from there");
        tap(&mut h, Key::Enter);
        assert_eq!(actors(&mut h), [(path, "Actor 1".to_string())], "{theme:?}");
    });
}

#[test]
fn tab_walks_the_form_and_never_leaves_it() {
    let (mut h, _, _) = use_cases(ThemeKind::Light);
    open_form(&mut h);
    for id in [PACKAGE, CREATE, CANCEL, NAME, PACKAGE] {
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, id), "{id}");
    }
    for id in [NAME, CANCEL, CREATE] {
        key(&mut h, Key::Tab, Modifiers::SHIFT);
        assert!(has_keyboard(&h, id), "back to {id}");
    }
    for key in [Key::ArrowDown, Key::ArrowUp, Key::ArrowLeft, Key::ArrowRight] {
        tap(&mut h, key);
        assert!([NAME, PACKAGE, CREATE, CANCEL].iter().any(|id| has_keyboard(&h, id)), "{key:?}");
    }
}

#[test]
fn a_question_over_the_form_takes_the_keys_until_it_is_answered() {
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let root = run(&mut h, "uml.model.root", json!({}));
    diagram_of(&mut h, &root, "Goals");
    open_form(&mut h);
    typed(&mut h, "Member");
    let rows = rows_now(&h);
    h.state_mut().request_quit();
    h.run();
    assert!(h.state().ask.is_some(), "unsaved changes are asked about");
    for key in [Key::Tab, Key::Tab, Key::Escape] {
        assert!(!has_keyboard(&h, NAME), "{key:?}");
        tap(&mut h, key);
    }
    assert!(h.state().ask.is_none() && is_open(&h), "Escape closes the question alone");
    assert!(has_keyboard(&h, NAME) && *rows_now(&h) == *rows);
    tap(&mut h, Key::Enter);
    assert_eq!(actors(&mut h).iter().map(|(_, name)| name.as_str()).collect::<Vec<_>>(), ["Member"]);
}

#[test]
fn a_question_over_the_form_leaves_its_open_list_as_it_is() {
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let root = run(&mut h, "uml.model.root", json!({}));
    for name in ["Shop", "Desk"] {
        run(&mut h, "uml.package.add", json!({ "name": name }));
    }
    diagram_of(&mut h, &root, "Goals");
    open_form(&mut h);
    press(&mut h, PACKAGE);
    let (was, all) = (package(&h), offered(&h));
    assert!(all.len() > 1);
    key(&mut h, Key::K, Modifiers::COMMAND);
    assert!(!h.state().home_search.open, "the search does not open over the form");
    h.state_mut().request_quit();
    h.run();
    typed(&mut h, "shop");
    for pressed in [Key::Backspace, Key::ArrowDown, Key::Tab] {
        tap(&mut h, pressed);
        assert!(h.state().ask.is_some() && offered(&h) == all, "{pressed:?}");
    }
    tap(&mut h, Key::Escape);
    assert!(h.state().ask.is_none() && offered(&h) == all, "Escape closes the question alone");
    tap(&mut h, Key::Enter);
    assert_eq!((is_open(&h), package(&h)), (true, was), "Enter picks nothing");
    typed(&mut h, "shop");
    assert!(offered(&h).len() < all.len(), "the list takes what is typed again");
}

#[test]
fn a_name_open_in_place_ends_before_the_tool_is_picked() {
    in_both_appearances(|theme| {
        for (text, refused) in [("Reader", false), ("Guest", true)] {
            let at = format!("{theme:?}, {text}");
            let (mut h, made, d) = use_cases(theme);
            let member = added(&mut h, &made["Services"], "Member");
            added(&mut h, &made["Services"], "Guest");
            run(&mut h, "diagram.place", json!({ "diagram": d, "element": member, "x": 0, "y": 0 }));
            let figure = rect_of(&h, &node_ids(&h)[0]).center();
            double_click(&mut h, figure);
            assert!(h.state().canvas.rename.is_some(), "{at}: the name is open in place");
            key(&mut h, Key::A, Modifiers::COMMAND);
            typed(&mut h, text);
            press(&mut h, TOOL);
            let open = h.state().canvas.rename.as_ref().map(|r| (r.text.clone(), r.refused.is_some()));
            assert_eq!(open, refused.then(|| (text.to_string(), true)), "{at}");
            assert_eq!(
                archforge_core::name_of(doc(&h), super::use_case_contexts::at(doc(&h), &member)),
                if refused { "Member" } else { text },
                "{at}"
            );
        }
    });
}

#[test]
fn escape_before_the_click_puts_the_tool_down() {
    let (mut h, _, _) = use_cases(ThemeKind::Light);
    let (rows, label) = (rows_now(&h), undo_label(&h));
    press(&mut h, TOOL);
    assert_eq!(h.state().canvas.tool, Tool::Place("actor"));
    tap(&mut h, Key::Escape);
    assert_eq!(h.state().canvas.tool, Tool::Select);
    let spot = free_spot(&h);
    click(&mut h, spot);
    assert!(!is_open(&h));
    as_before(&h, &rows, &label, "put down");
}

#[test]
fn the_model_menu_picks_the_same_tool() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = use_cases(theme);
        h.state_mut().in_window_menu = true;
        h.run();
        click_menu(&mut h, "strip.menu.model");
        assert!(painted_has(&h, "Actor"), "{theme:?}: {:?}", painted(&h));
        tap(&mut h, Key::ArrowDown);
        assert_eq!(menu_row(h.state()), Some("model.actor"), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert_eq!(h.state().canvas.tool, Tool::Place("actor"), "{theme:?}");
        let spot = free_spot(&h);
        click(&mut h, spot);
        assert!(is_open(&h), "{theme:?}");
        assert!(!available(h.state(), "model.actor"), "{theme:?}: a form is open");
        tap(&mut h, Key::Escape);
        assert!(available(h.state(), "model.actor"), "{theme:?}");
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        for row in ["model.actor", "model.note"] {
            assert!(!available(h.state(), row), "{theme:?}: {row} while the project is busy");
        }
        h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
        let structure = run(&mut h, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Classes" }));
        archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&structure).unwrap());
        h.run();
        assert!(!ids(&h).iter().any(|id| id == TOOL), "{theme:?}: a structure diagram has no Actor tool");
    });
}

#[test]
fn the_form_is_whole_in_every_language_and_a_small_window() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for size in [SIZE, vec2(640.0, 420.0)] {
            let (mut h, made, _) = use_cases_in(ThemeKind::Light, size);
            added(&mut h, &made["Services"], "Member");
            select(&mut h, &[]);
            h.state_mut().state.explorer_collapsed = true;
            h.state_mut().state.panel_collapsed = true;
            h.run();
            open_form(&mut h);
            typed(&mut h, "Member");
            tap(&mut h, Key::Enter);
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            h.state_mut().state.language = lang.code.into();
            h.run();
            let at = format!("{}, {size:?}", lang.code);
            let refused = said(&h, NAME_REFUSED).unwrap().0;
            let words = [tr("New actor"), tr("A role played by a person or an external system."), tr("Name"), tr("Package"), tr("Create"), refused];
            let (shown, cut) = (painted(&h), cut_short(&h));
            for word in &words {
                assert!(shown.contains(word) && !cut.contains(word), "{at}: {word} in {shown:?}, cut: {cut:?}");
            }
            assert!(lang.code == "en" || (words[0] != "New actor" && !words[5].contains("Models")), "{at}: {words:?}");
            assert_eq!(unnamed(&h), Vec::<String>::new(), "{at}");
            let window = egui::Rect::from_min_size(Pos2::ZERO, size);
            let controls = [NAME, NAME_REFUSED, PACKAGE, CANCEL, CREATE].map(|id| rect_of(&h, id));
            assert!(controls.iter().all(|r| window.contains_rect(*r)), "{at}: {controls:?}");
            assert!(controls[3].right() < controls[4].left() && controls[2].bottom() < controls[4].top(), "{at}: {controls:?}");
        }
    }
}
