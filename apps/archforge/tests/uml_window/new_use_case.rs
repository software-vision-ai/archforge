use super::actor_properties::{ENDS_AS_IT_WAS, begin_hold, end_hold};
use super::actors::{added, agent, row};
use super::effective::cut_short;
use super::new_actor::{self, Made, ROOMS, SERVICES, SHOP, SWITCHES, Window};
use super::new_actor::{
    a_project_with_goals, as_before, closed, diagram_of, figures, free_spot, goes_to, has_keyboard, rows_under, switched_with, undo_label, value,
    wheel,
};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, elements_10_000, library, prepared, reopened, run, select, slowest, tap, typed, undo};
use super::*;
use archforge_mof::Uuid;
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::actions::available;
use archforge_ui_egui::i18n::{fmt, tr};
use archforge_ui_egui::testing::{menu_row, said, unnamed};
use archforge_uml::{STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM};
use egui::{Event, ImeEvent, Key, Modifiers, Pos2, vec2};
use serde_json::{Value as Json, json};

pub(super) const TOOL: &str = "workspace.tools.use-case";
pub(super) const NAME: &str = "workspace.new-use-case.name";
pub(super) const OWNER: &str = "workspace.new-use-case.owner";
pub(super) const CREATE: &str = "workspace.new-use-case.create";
pub(super) const CANCEL: &str = "workspace.new-use-case.cancel";
pub(super) const NAME_REFUSED: &str = "workspace.new-use-case.name.refused";
pub(super) const OWNER_REFUSED: &str = "workspace.new-use-case.owner.refused";
pub(super) const HELD: &str = "workspace.new-use-case.held";

const REMOVED: &str = "The diagram was removed, so no use case was made.";
const DESK: &str = "Commerce platform › Services › Desk · Class";

fn package(path: &str) -> String {
    format!("{path} · Package")
}

fn crowd(h: &mut Window, made: &mut Made) -> String {
    let desk = run(h, "uml.package.add", json!({ "name": "Desk", "parent": made["Services"] }));
    made.insert("Desk.Drawer", run(h, "uml.class.add", json!({ "package": desk, "name": "Drawer" })));
    made.insert("Shelf", run(h, "uml.nested.add", json!({ "owner": made["Drawer"], "kind": "class", "name": "Shelf" })));
    made.insert("Services.Desk", desk);
    let d = diagram_of(h, &made["Drawer"], "Lending");
    select(h, &[]);
    d
}

fn crowded_in(theme: ThemeKind, size: egui::Vec2) -> (Window, Made, String) {
    let (mut h, mut made) = prepared(theme, size);
    let d = crowd(&mut h, &mut made);
    (h, made, d)
}

fn crowded(theme: ThemeKind) -> (Window, Made, String) {
    crowded_in(theme, SIZE)
}

fn plain() -> (Window, Made, String) {
    let (mut h, mut made) = library(ThemeKind::Light, SIZE);
    let d = crowd(&mut h, &mut made);
    (h, made, d)
}

pub(super) fn is_open(h: &Window) -> bool {
    ids(h).iter().any(|id| id == NAME)
}

fn open_form(h: &mut Window) -> Pos2 {
    let spot = free_spot(h);
    press(h, TOOL);
    assert_eq!(h.state().canvas.tool, Tool::Place("use-case"));
    click(h, spot);
    assert!(is_open(h), "the form opens: {:?}", h.state().canvas.notice);
    spot
}

fn name(h: &Window) -> String {
    value(h, NAME)
}

fn owner(h: &Window) -> String {
    let (said, ..) = said(h, OWNER).unwrap();
    said.strip_prefix(&format!("{}: ", tr("Owner"))).unwrap_or_else(|| panic!("{said:?}")).to_string()
}

fn selected_text(h: &Window) -> String {
    let state = egui::TextEdit::load_state(&h.ctx, archforge_ui_egui::widgets::egui_id(NAME)).unwrap();
    let range = state.cursor.char_range().unwrap().as_sorted_char_range();
    name(h).chars().skip(range.start.0).take(range.end.0 - range.start.0).collect()
}

fn suggested(h: &Window) -> (String, String) {
    (name(h), selected_text(h))
}

fn twice(name: &str) -> (String, String) {
    (name.into(), name.into())
}

fn goals(h: &mut Window) -> Vec<(String, String)> {
    let answer = agent(h, "uml.use-case.list", json!({}));
    let word = |g: &Json, key: &str| g[key].as_str().unwrap().to_string();
    let goals = answer["use_cases"].as_array().unwrap().iter().filter(|g| g["name"] != "Lend a book");
    goals.map(|g| (g["owner"]["id"].as_str().unwrap().to_string(), word(g, "name"))).collect()
}

fn goal(h: &mut Window, owner: &str, name: &str) -> String {
    agent(h, "uml.use-case.add", json!({ "owner": owner, "name": name }))["id"].as_str().unwrap().to_string()
}

fn one(owner: &str, name: &str) -> Vec<(String, String)> {
    vec![(owner.to_string(), name.to_string())]
}

pub(super) fn taken(name: &str) -> String {
    format!("There is a use case named {name} already. You can drag it in from Models.")
}

fn rows(h: &Window) -> Vec<(String, String)> {
    rows_under(h, OWNER)
}

fn offered(h: &Window) -> Vec<String> {
    rows(h).into_iter().map(|(_, said)| said).collect()
}

fn pick(h: &mut Window, wanted: &str) {
    press(h, OWNER);
    if !offered(h).iter().any(|said| said == wanted) {
        typed(h, wanted);
    }
    let rows = rows(h);
    let (id, _) = rows.iter().find(|(_, said)| said == wanted).unwrap_or_else(|| panic!("no {wanted}: {rows:?}"));
    press(h, &id.clone());
    assert_eq!(owner(h), wanted);
}

fn back_on_the_canvas(h: &Window, at: &str) {
    closed(h, NAME, at);
}

fn refused(h: &Window, id: &str) -> bool {
    ids(h).iter().any(|shown| shown == id)
}

#[test]
fn a_click_a_name_and_create_make_one_use_case_with_its_ellipse() {
    in_both_appearances(|theme| {
        for by_enter in [true, false] {
            let at = format!("{theme:?}, by Enter {by_enter}");
            let (mut h, made, d) = crowded(theme);
            let (rows, label, objects) = (rows_now(&h), undo_label(&h), doc(&h).alive().count());
            let spot = open_form(&mut h);
            for text in ["New use case", "Lending", "Name", "Owner", "Subject", "Create", "Cancel"] {
                assert!(painted_has(&h, text), "{at}: {text} in {:?}", painted(&h));
            }
            let controls: Vec<String> = ids(&h).into_iter().filter(|id| id.starts_with("workspace.new-use-case.")).collect();
            assert_eq!(controls.len(), 6, "{at}: a name, an owner, a subject with its line and two buttons, {controls:?}");
            assert_eq!((suggested(&h), owner(&h)), (twice("Use case 1"), package(SERVICES)), "{at}");
            assert!(has_keyboard(&h, NAME), "{at}");
            as_before(&h, &rows, &label, &at);
            typed(&mut h, "Return a book");
            assert_eq!(name(&h), "Return a book", "{at}: typing replaces the name suggested");
            if by_enter {
                tap(&mut h, Key::Enter);
            } else {
                press(&mut h, CREATE);
            }
            back_on_the_canvas(&h, &at);
            assert_eq!(goals(&mut h), one(&made["Services"], "Return a book"), "{at}");
            assert_eq!(doc(&h).alive().count(), objects + 2, "{at}: the use case, its ellipse and nothing else");
            let all = figures(&mut h, &d);
            let [(title, _, _, width, height)] = &all[..] else { panic!("{at}: one ellipse, {all:?}") };
            assert_eq!((title.as_str(), (*width, *height)), ("Return a book", archforge_uml::USE_CASE_SIZE), "{at}");
            let drawn = rect_of(&h, &node_ids(&h)[0]).center();
            assert!((drawn - spot).length() <= 1.5, "{at}: the ellipse is where the click was, {drawn:?} for {spot:?}");
            let made_now = named(&h, archforge_uml::USE_CASE, "Return a book");
            assert_eq!(selection(&h), [doc(&h).by_uuid(made_now).unwrap()], "{at}: it is selected");
            assert_eq!(undo_label(&h).as_deref(), Some("Add use case"), "{at}");
            tap(&mut h, Key::ArrowDown);
            assert_eq!(figures(&mut h, &d)[0].2, all[0].2 + 1.0, "{at}: the canvas has the keys");
            undo(&mut h);
            let mut again = reopened(&h);
            assert_eq!(goals(&mut again), one(&made["Services"], "Return a book"), "{at}: opened again");
            undo(&mut h);
            as_before(&h, &rows, &label, &format!("{at}, undone"));
        }
    });
}

#[test]
fn the_use_case_goes_under_the_class_picked_and_one_undo_takes_both() {
    in_both_appearances(|theme| {
        let (mut h, mut made, d) = crowded(theme);
        made.insert("Kiosk class", run(&mut h, "uml.class.add", json!({ "package": made["Rooms"], "name": "Kiosk" })));
        for (of, path) in [
            ("Kiosk class", format!("{ROOMS} › Kiosk · Class")),
            ("Shelf", format!("{SERVICES} › Desk › Drawer › Shelf · Class")),
            ("Shop.Desk", format!("{SHOP} › Desk · Class")),
        ] {
            let at = format!("{theme:?}, {path}");
            h.state_mut().state.show_explorer(Explorer::Models);
            h.state_mut().state.show_panel(Panel::Properties);
            h.state_mut().explorer.expanded.clear();
            select(&mut h, &[]);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            open_form(&mut h);
            typed(&mut h, "Renew a card");
            pick(&mut h, &path);
            press(&mut h, CREATE);
            back_on_the_canvas(&h, &at);
            assert_eq!(goals(&mut h), one(&made[of], "Renew a card"), "{at}");
            assert_eq!(figures(&mut h, &d).len(), 1, "{at}: on the diagram of Drawer");
            let id = named(&h, archforge_uml::USE_CASE, "Renew a card").to_string();
            let (its_row, its_owner) = (rect_of(&h, &row(&id)), rect_of(&h, &row(&made[of])));
            assert!(its_row.top() >= its_owner.bottom() - 0.5, "{at}: Models shows it under its owner");
            undo(&mut h);
            as_before(&h, &rows, &label, &at);
            assert!(goals(&mut h).is_empty() && figures(&mut h, &d).is_empty(), "{at}: one undo takes both");
        }
    });
}

#[test]
fn the_owners_are_what_may_own_a_goal_each_with_its_path_and_kind() {
    let (mut h, mut made) = prepared(ThemeKind::Light, vec2(SIZE.x, 1600.0));
    let d = crowd(&mut h, &mut made);
    let services = made["Services"].clone();
    for (cmd, name) in [("enumeration", "Kinds"), ("data-type", "Period"), ("primitive-type", "Isbn"), ("actor", "Member"), ("object", "First loan")]
    {
        run(&mut h, &format!("uml.{cmd}.add"), json!({ "package": services, "name": name }));
    }
    for name in ["", ""] {
        run(&mut h, "uml.association-class.add", json!({ "name": name, "from": made["Desk"], "to": made["Loan"] }));
    }
    select(&mut h, &[]);
    let probe = goal(&mut h, &services, "A goal of no other name");
    let answer = agent(&mut h, "uml.use-case.owners", json!({ "use_case": probe }));
    undo(&mut h);
    let wanted: Vec<String> =
        answer["owners"].as_array().unwrap().iter().filter(|o| o["allowed"] == true).map(|o| o["id"].as_str().unwrap().to_string()).collect();
    open_form(&mut h);
    press(&mut h, OWNER);
    let all = offered(&h);
    let below = |path: &str| format!("Commerce platform › {path}");
    let expected: Vec<String> = [
        "Services · Package",
        "Services › Rooms · Package",
        "Services › Desk · Package",
        "Shop · Package",
        "Services › Desk · Class",
        "Services › Desk (Class) › Drawer · Class",
        "Services › Desk › Drawer › Shelf · Class",
        "Services › Loan · Class",
        "Services › Booking · Association class",
        "Services › Catalogue · Interface",
        "Services › Kiosk · Component",
        "Services › Kiosk › Lend a book · Use case",
        "Services › Sort returns · Activity",
        "Services › Kinds · Enumeration",
        "Services › Period · Data type",
        "Services › Isbn · Primitive type",
        "Services › Member · Actor",
        "Services › Desk → Loan (1) · Association class",
        "Services › Desk → Loan (2) · Association class",
        "Services › Rooms › Services · Class",
        "Services › Desk (Package) › Drawer · Class",
        "Shop › Desk · Class",
    ]
    .map(below)
    .to_vec();
    assert_eq!(all, [vec!["Commerce platform · Package".to_string()], expected].concat());
    assert_eq!(all.len(), wanted.len(), "the owners the command takes and no other");
    tap(&mut h, Key::Escape);
    tap(&mut h, Key::Escape);
    let (rows, label) = (rows_now(&h), undo_label(&h));
    for (path, id) in all.iter().zip(&wanted) {
        open_form(&mut h);
        typed(&mut h, "Return a book");
        pick(&mut h, path);
        press(&mut h, CREATE);
        assert_eq!((goals(&mut h), figures(&mut h, &d).len()), (one(id, "Return a book"), 1), "{path}");
        undo(&mut h);
        as_before(&h, &rows, &label, path);
    }
}

#[test]
fn the_owner_starts_as_the_package_the_diagram_stands_in() {
    let (mut h, made, _) = crowded(ThemeKind::Light);
    for (element, package_of_it) in [
        ("Desk", SERVICES),
        ("Drawer", SERVICES),
        ("Shelf", SERVICES),
        ("Kiosk", SERVICES),
        ("Lend a book", SERVICES),
        ("Greeting", SERVICES),
        ("Rooms.Services", ROOMS),
        ("Desk.Drawer", "Commerce platform › Services › Desk"),
        ("Shop.Desk", SHOP),
        ("Shop", SHOP),
    ] {
        let d = diagram_of(&mut h, &made[element], element);
        open_form(&mut h);
        assert_eq!(owner(&h), package(package_of_it), "a diagram of {element}");
        assert!(painted_has(&h, element), "it names its diagram");
        press(&mut h, CREATE);
        assert_eq!(figures(&mut h, &d).len(), 1, "a diagram of {element}");
    }
}

#[test]
fn the_ellipse_is_where_the_click_was_on_a_canvas_zoomed_and_scrolled() {
    for zoom in [0.5, 1.7] {
        let (mut h, _, d) = crowded(ThemeKind::Light);
        let canvas = &mut h.state_mut().canvas;
        (canvas.zoom, canvas.pan) = (zoom, canvas.pan + vec2(-333.0, 214.0));
        h.run();
        let spot = open_form(&mut h);
        typed(&mut h, "Return a book");
        pick(&mut h, DESK);
        press(&mut h, CREATE);
        assert_eq!(figures(&mut h, &d).len(), 1, "{zoom}");
        let drawn = rect_of(&h, &node_ids(&h)[0]).center();
        assert!((drawn - spot).length() <= 1.0 + zoom, "{zoom}: {drawn:?} for {spot:?}");
    }
}

#[test]
fn escape_and_cancel_make_nothing() {
    in_both_appearances(|theme| {
        for way in ["Escape", "Cancel", "Space on Cancel"] {
            let at = format!("{theme:?}, {way}");
            let (mut h, _, _) = crowded(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            open_form(&mut h);
            typed(&mut h, "Return a book");
            pick(&mut h, DESK);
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
            assert_eq!((suggested(&h), owner(&h)), (twice("Use case 1"), package(SERVICES)), "{at}: it starts afresh");
        }
    });
}

#[test]
fn undo_in_the_name_knows_nothing_of_the_form_before() {
    let back = |h: &mut Window| key(h, Key::Z, Modifiers::COMMAND);
    let retype = |h: &mut Window, text: &str| {
        key(h, Key::A, Modifiers::COMMAND);
        h.event(Event::Text(text.into()));
        h.run_steps(90);
    };
    let forms = [[TOOL, NAME, CANCEL, CREATE], [new_actor::TOOL, new_actor::NAME, new_actor::CANCEL, new_actor::CREATE]];
    for ([tool, name, cancel, create], suggests) in forms.into_iter().zip(["Use case 1", "Actor 1"]) {
        for closing in ["Escape", "Cancel", "Create"] {
            let (mut h, _, _) = crowded(ThemeKind::Light);
            let open = |h: &mut Window, higher: f32| {
                let spot = free_spot(h) - vec2(0.0, higher);
                press(h, tool);
                click(h, spot);
                assert_eq!(value(h, name), suggests, "after {closing}");
            };
            open(&mut h, 0.0);
            retype(&mut h, "Forgotten");
            retype(&mut h, "Gone");
            back(&mut h);
            assert_eq!(value(&h, name), "Forgotten", "{suggests}: undo in the form itself");
            match closing {
                "Escape" => tap(&mut h, Key::Escape),
                "Cancel" => press(&mut h, cancel),
                _ => press(&mut h, create),
            }
            closed(&h, name, closing);
            open(&mut h, 200.0);
            let rows = rows_now(&h);
            for _ in 0..3 {
                back(&mut h);
                assert_eq!(value(&h, name), suggests, "after {closing}: nothing typed before comes back");
            }
            assert!(*rows_now(&h) == *rows, "{suggests}, after {closing}: the model is as it was");
        }
    }
}

#[test]
fn an_empty_name_is_refused_under_the_name() {
    in_both_appearances(|theme| {
        for by_enter in [true, false] {
            let at = format!("{theme:?}, by Enter {by_enter}");
            let (mut h, made, _) = crowded(theme);
            open_form(&mut h);
            pick(&mut h, DESK);
            press(&mut h, NAME);
            key(&mut h, Key::A, Modifiers::COMMAND);
            tap(&mut h, Key::Backspace);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            let create = |h: &mut Window| if by_enter { tap(h, Key::Enter) } else { press(h, CREATE) };
            create(&mut h);
            read_out(&h, "A name can't be empty.", NAME_REFUSED);
            assert!(is_open(&h) && has_keyboard(&h, NAME), "{at}");
            let (field, why, below) = (rect_of(&h, NAME), rect_of(&h, NAME_REFUSED), rect_of(&h, OWNER));
            assert!(field.bottom() < why.top() && why.bottom() < below.top(), "{at}: {field:?} {why:?} {below:?}");
            as_before(&h, &rows, &label, &at);
            typed(&mut h, "Return a book");
            assert!(!refused(&h, NAME_REFUSED), "{at}: the refusal was of the empty name");
            create(&mut h);
            assert_eq!(goals(&mut h), one(&made["Desk"], "Return a book"), "{at}");
        }
    });
}

#[test]
fn a_name_a_use_case_of_that_owner_has_is_refused_with_the_hint_about_models() {
    in_both_appearances(|theme| {
        let (mut h, made, d) = crowded(theme);
        let there = goal(&mut h, &made["Desk"], "Return a book");
        run(&mut h, "uml.nested.add", json!({ "owner": made["Desk"], "kind": "class", "name": "Renew a card" }));
        select(&mut h, &[]);
        let (rows, label) = (rows_now(&h), undo_label(&h));
        open_form(&mut h);
        typed(&mut h, "RETURN a book");
        pick(&mut h, DESK);
        press(&mut h, CREATE);
        read_out(&h, &taken("Return a book"), NAME_REFUSED);
        assert!(is_open(&h) && has_keyboard(&h, NAME), "{theme:?}");
        assert_eq!(cut_short(&h), Vec::<String>::new(), "{theme:?}: the reason is whole");
        as_before(&h, &rows, &label, &format!("{theme:?}"));
        assert_eq!(figures(&mut h, &d).len(), 0, "{theme:?}");
        for elsewhere in [package(SERVICES), package("Commerce platform › Services › Desk"), format!("{SHOP} › Desk · Class")] {
            pick(&mut h, &elsewhere);
            assert_eq!((refused(&h, NAME_REFUSED), name(&h).as_str()), (false, "RETURN a book"), "{theme:?}: free in {elsewhere}");
        }
        pick(&mut h, DESK);
        assert!(refused(&h, NAME_REFUSED), "{theme:?}: the same name of the same owner is refused still");
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": there, "name": "return A book" }));
        read_out(&h, &taken("return A book"), NAME_REFUSED);
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": there, "name": "Take a book back" }));
        assert!(!refused(&h, NAME_REFUSED), "{theme:?}: the name is free now");
        press(&mut h, NAME);
        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, "Renew a card");
        press(&mut h, CREATE);
        assert_eq!(goals(&mut h).len(), 2, "{theme:?}: a class of that name is not in the way");
    });
}

#[test]
fn a_typed_name_that_an_agent_takes_meanwhile_is_refused_the_same() {
    in_both_appearances(|theme| {
        let (mut h, made, d) = crowded(theme);
        open_form(&mut h);
        typed(&mut h, "Return a book");
        pick(&mut h, DESK);
        press(&mut h, NAME);
        goal(&mut h, &made["Desk"], "Return a book");
        assert_eq!((name(&h).as_str(), has_keyboard(&h, NAME)), ("Return a book", true), "{theme:?}: a typed name stays");
        let rows = rows_now(&h);
        tap(&mut h, Key::Enter);
        read_out(&h, &taken("Return a book"), NAME_REFUSED);
        assert!(*rows_now(&h) == *rows && figures(&mut h, &d).is_empty(), "{theme:?}: no second use case and no ellipse");
        typed(&mut h, " by post");
        tap(&mut h, Key::Enter);
        assert_eq!(figures(&mut h, &d).len(), 1, "{theme:?}");
    });
}

#[test]
fn the_suggested_name_is_free_among_the_chosen_owners_goals() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = crowded(theme);
        for (of, name) in [("Services", "Use case 1"), ("Desk", "Use case 2"), ("Desk", "use CASE 1")] {
            goal(&mut h, &made[of], name);
        }
        added(&mut h, &made["Services"], "Use case 2");
        select(&mut h, &[]);
        open_form(&mut h);
        assert_eq!(suggested(&h), twice("Use case 2"), "{theme:?}: an actor of that name is not in the way");
        goal(&mut h, &made["Services"], "Use case 2");
        assert_eq!(suggested(&h), twice("Use case 3"), "{theme:?}: an agent took it");
        pick(&mut h, &format!("{ROOMS} › Services · Class"));
        assert_eq!(name(&h), "Use case 1", "{theme:?}");
        pick(&mut h, DESK);
        assert_eq!(name(&h), "Use case 3", "{theme:?}");
        press(&mut h, CREATE);
        assert!(goals(&mut h).contains(&(made["Desk"].clone(), "Use case 3".to_string())), "{theme:?}");
    });
}

#[test]
fn a_typed_name_is_never_replaced() {
    let composing = |t: &str| Event::Ime(ImeEvent::Preedit { text: t.into(), active_range_chars: None });
    let ways: [(&str, Vec<Event>, &str); 4] = [
        ("typed", vec![Event::Text("Return a book".into())], "Return a book"),
        ("pasted over itself", vec![Event::Paste("Use case 1".into())], "Use case 1"),
        ("composed", vec![composing("カシダシ"), Event::Ime(ImeEvent::Commit("貸出".into()))], "貸出"),
        ("being composed", vec![composing("カシダシ")], "カシダシ"),
    ];
    for (way, events, is) in ways {
        let (mut h, made, _) = crowded(ThemeKind::Light);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        open_form(&mut h);
        events.into_iter().for_each(|e| h.event(e));
        h.run();
        goal(&mut h, &made["Services"], is);
        assert_eq!(name(&h), is, "{way}: an agent took it");
        if way != "being composed" {
            pick(&mut h, DESK);
            assert_eq!(name(&h), is, "{way}: another owner");
            press(&mut h, CREATE);
            assert!(goals(&mut h).contains(&(made["Desk"].clone(), is.to_string())), "{way}");
        }
    }
}

#[test]
fn an_owner_removed_meanwhile_is_named_and_asks_for_another() {
    in_both_appearances(|theme| {
        let shelf = format!("{SERVICES} › Desk › Drawer › Shelf · Class");
        for (removed, picked, called) in [
            ("Booking", format!("{SERVICES} › Booking · Association class"), format!("{SERVICES} › Booking")),
            ("Shelf", shelf, format!("{SERVICES} › Desk › Drawer › Shelf")),
            ("Rooms", package(ROOMS), ROOMS.to_string()),
        ] {
            let at = format!("{theme:?}, {removed}");
            let (mut h, made, d) = crowded(theme);
            open_form(&mut h);
            typed(&mut h, "Return a book");
            pick(&mut h, &picked);
            agent(&mut h, "element.remove", json!({ "ids": [made[removed]] }));
            read_out(&h, &format!("{called} was removed. Choose another owner."), OWNER_REFUSED);
            assert_eq!((name(&h).as_str(), owner(&h).as_str()), ("Return a book", "Choose an owner"), "{at}");
            assert_eq!(cut_short(&h), Vec::<String>::new(), "{at}");
            for by_enter in [true, false] {
                if by_enter {
                    press(&mut h, NAME);
                    tap(&mut h, Key::Enter);
                } else {
                    press(&mut h, CREATE);
                }
                assert!(is_open(&h) && has_keyboard(&h, OWNER), "{at}: it asks for an owner");
                assert_eq!(goals(&mut h), [], "{at}");
            }
            undo(&mut h);
            assert_eq!(owner(&h), "Choose an owner", "{at}: it picks none itself, not even the same one");
            pick(&mut h, DESK);
            press(&mut h, CREATE);
            assert_eq!((goals(&mut h), figures(&mut h, &d).len()), (one(&made["Desk"], "Return a book"), 1), "{at}");
        }
    });
}

#[test]
fn the_owner_shown_follows_what_an_agent_does_to_it() {
    let (mut h, made, d) = crowded(ThemeKind::Light);
    open_form(&mut h);
    typed(&mut h, "Return a book");
    pick(&mut h, DESK);
    let steps: [(&str, Json, &str); 6] = [
        ("uml.class.rename", json!({ "class": made["Desk"], "name": "Counter" }), "Services › Counter · Class"),
        ("uml.package.rename", json!({ "package": made["Services"], "name": "Branch" }), "Branch › Counter · Class"),
        ("uml.class.move", json!({ "class": made["Desk"], "package": made["Shop"] }), "Shop › Counter · Class"),
        (
            "uml.classifier.set-owner",
            json!({ "classifier": made["Desk"], "owner": made["Rooms.Services"] }),
            "Branch › Rooms › Services › Counter · Class",
        ),
        ("element.remove", json!({ "ids": [made["Rooms"]] }), "Branch › Services › Counter · Class"),
        ("diagram.rename", json!({ "diagram": d, "name": "Lending desk" }), "Branch › Services › Counter · Class"),
    ];
    for (command, params, shown) in steps {
        agent(&mut h, command, params);
        assert_eq!((name(&h), owner(&h)), ("Return a book".to_string(), format!("Commerce platform › {shown}")), "{command}");
    }
    let titles = painted(&h);
    assert!(titles.contains(&"Lending desk".into()) && !titles.contains(&"Lending".into()), "the diagram's name follows too");
    press(&mut h, CREATE);
    assert_eq!((goals(&mut h), figures(&mut h, &d).len()), (one(&made["Desk"], "Return a book"), 1));
}

#[test]
fn a_diagram_removed_meanwhile_closes_the_form_and_says_so() {
    in_both_appearances(|theme| {
        for (what, command) in [("the diagram", "diagram.remove"), ("the class it is of", "element.remove")] {
            let at = format!("{theme:?}, {what}");
            let (mut h, made, d) = crowded(theme);
            open_form(&mut h);
            typed(&mut h, "Return a book");
            press(&mut h, OWNER);
            agent(&mut h, command, if command == "diagram.remove" { json!({ "diagram": d }) } else { json!({ "ids": [made["Desk"]] }) });
            back_on_the_canvas(&h, &at);
            assert_eq!(h.state().canvas.notice.as_deref(), Some(REMOVED), "{at}");
            read_out(&h, REMOVED, "workspace.canvas.notice");
            assert_eq!(goals(&mut h), [], "{at}");
            tap(&mut h, Key::Enter);
            undo(&mut h);
            assert!(!is_open(&h) && goals(&mut h).is_empty(), "{at}: it stays closed");
        }
    });
}

#[test]
fn a_diagram_an_agent_opens_meanwhile_changes_nothing_in_the_form() {
    in_both_appearances(|theme| {
        for then in [USE_CASE_DIAGRAM, STRUCTURE_DIAGRAM, "the tab closed"] {
            let at = format!("{theme:?}, {then}");
            let (mut h, made, d) = crowded(theme);
            let other =
                (then != "the tab closed").then(|| run(&mut h, "diagram.add", json!({ "kind": then, "element": made["Shop"], "name": "Other" })));
            let spot = open_form(&mut h);
            typed(&mut h, "Return a bo");
            match &other {
                Some(other) => archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(other).unwrap()),
                None => archforge_ui_egui::canvas::close_tab(h.state_mut(), Uuid::parse(&d).unwrap()),
            }
            h.run();
            assert!(is_open(&h) && has_keyboard(&h, NAME) && painted_has(&h, "Lending"), "{at}: it is of its own diagram still");
            typed(&mut h, "ok");
            tap(&mut h, Key::Enter);
            back_on_the_canvas(&h, &at);
            assert_eq!(goals(&mut h), one(&made["Services"], "Return a book"), "{at}");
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
fn what_an_agent_does_leaves_the_form_and_its_list_as_they_are() {
    let (mut h, made, d) = crowded(ThemeKind::Light);
    open_form(&mut h);
    typed(&mut h, "Return a book");
    press(&mut h, OWNER);
    typed(&mut h, "drawer class");
    let drawers = ["Desk (Class)", "Desk (Package)"].map(|desk| format!("{SERVICES} › {desk} › Drawer · Class"));
    let shelf = format!("{SERVICES} › Desk › Drawer › Shelf · Class");
    assert_eq!(offered(&h), [drawers[0].clone(), shelf, drawers[1].clone()]);
    let steps: [(&str, Json); 5] = [
        ("uml.class.add", json!({ "package": made["Shop"], "name": "Till" })),
        ("view.select", json!({ "ids": [made["Desk"]] })),
        ("element.remove", json!({ "ids": [made["Loan"]] })),
        ("diagram.note", json!({ "diagram": d, "text": "Ask", "x": 0, "y": 0 })),
        ("uml.class.rename", json!({ "class": made["Desk"], "name": "Counter" })),
    ];
    for (command, params) in steps {
        agent(&mut h, command, params);
        assert!(is_open(&h) && rows(&h).len() == 3, "{command}: the form and its list stay");
    }
    let now = ["Counter › Drawer · Class", "Counter › Drawer › Shelf · Class", "Desk › Drawer · Class"].map(|path| format!("{SERVICES} › {path}"));
    assert_eq!(offered(&h), now, "the rows are named as the model is now");
    for redo in [false, true] {
        let session = h.state_mut().session.as_mut().unwrap();
        if redo {
            session.redo().unwrap()
        } else {
            session.undo().unwrap()
        };
        h.run();
        assert!(is_open(&h) && rows(&h).len() == 3, "redo {redo}");
    }
    tap(&mut h, Key::Enter);
    assert_eq!((name(&h).as_str(), owner(&h)), ("Return a book", now[0].clone()));
    press(&mut h, CREATE);
    assert_eq!(goals(&mut h), one(&made["Drawer"], "Return a book"));
}

#[test]
fn while_the_project_is_busy_create_waits_and_says_why() {
    in_both_appearances(|theme| {
        for ending in ENDS_AS_IT_WAS {
            let at = format!("{theme:?}, {ending}");
            let (mut h, made, _) = crowded(theme);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            open_form(&mut h);
            typed(&mut h, "Return a book");
            let rows = rows_now(&h);
            begin_hold(&mut h, ending);
            read_out(&h, "The project is busy", HELD);
            assert!(said(&h, CREATE).unwrap().1, "{at}: Create is off");
            tap(&mut h, Key::Enter);
            press(&mut h, CREATE);
            assert!(is_open(&h) && *rows_now(&h) == *rows, "{at}: it does nothing");
            pick(&mut h, DESK);
            end_hold(&mut h, &host, ending);
            assert_eq!((name(&h).as_str(), owner(&h).as_str(), said(&h, CREATE).unwrap().1), ("Return a book", DESK, false), "{at}");
            assert!(!refused(&h, HELD), "{at}");
            press(&mut h, CREATE);
            assert_eq!(goals(&mut h), one(&made["Desk"], "Return a book"), "{at}");
        }
    });
}

#[test]
fn a_switch_of_branch_and_a_restore_leave_the_form_with_what_was_typed() {
    for way in SWITCHES {
        let more = |h: &mut Window, made: &Made, _: &str| _ = goal(h, &made["Desk"], "Use case 1");
        let (mut h, d) = switched_with([TOOL, HELD], plain, way, more, |h| {
            typed(h, "Return a book");
            pick(h, DESK);
            press(h, NAME);
        });
        assert_eq!((name(&h).as_str(), owner(&h).as_str(), has_keyboard(&h, NAME)), ("Return a book", DESK, true), "{way}");
        tap(&mut h, Key::Enter);
        assert!(!is_open(&h), "{way}");
        let names: Vec<String> = goals(&mut h).into_iter().map(|(_, name)| name).collect();
        assert_eq!((names, figures(&mut h, &d).len()), (vec!["Use case 1".into(), "Return a book".into()], 1), "{way}");
        let (h, _) = switched_with([TOOL, HELD], plain, way, more, |h| pick(h, DESK));
        assert_eq!(name(&h), "Use case 2", "{way}: the name suggested is free there");
    }
}

#[test]
fn an_owner_that_is_not_there_after_a_switch_is_asked_for() {
    for way in SWITCHES {
        let without_desk = |h: &mut Window, made: &Made, _: &str| _ = agent(h, "element.remove", json!({ "ids": [made["Shop.Desk"]] }));
        let (mut h, d) = switched_with([TOOL, HELD], plain, way, without_desk, |h| {
            typed(h, "Return a book");
            pick(h, &format!("{SHOP} › Desk · Class"));
        });
        read_out(&h, &format!("{SHOP} › Desk was removed. Choose another owner."), OWNER_REFUSED);
        assert_eq!((name(&h).as_str(), owner(&h).as_str()), ("Return a book", "Choose an owner"), "{way}");
        pick(&mut h, DESK);
        press(&mut h, CREATE);
        assert_eq!((goals(&mut h).len(), figures(&mut h, &d).len()), (1, 1), "{way}");
    }
}

#[test]
fn a_diagram_that_is_not_there_after_a_switch_closes_the_form_and_says_so() {
    for way in SWITCHES {
        for list in [false, true] {
            let at = format!("{way}, the list open {list}");
            let without_the_diagram = |h: &mut Window, _: &Made, d: &str| _ = agent(h, "diagram.remove", json!({ "diagram": d }));
            let (mut h, _) = switched_with([TOOL, HELD], plain, way, without_the_diagram, |h| {
                typed(h, "Return a book");
                if list {
                    press(h, OWNER);
                }
            });
            assert!(!is_open(&h) && h.state().panels.menu.is_none(), "{at}");
            read_out(&h, REMOVED, "workspace.canvas.notice");
            tap(&mut h, Key::Enter);
            assert_eq!(goals(&mut h), [], "{at}");
        }
    }
}

#[test]
fn the_form_waits_in_its_own_project_beside_a_new_actor_in_another() {
    let other = archforge_ui_egui::Opened { name: "Other".into(), path: "/tmp/Other.archforge".into(), ..Default::default() };
    let (mut h, _) = saving_harness(Some(commerce()), None);
    let ours = a_project_with_goals(&mut h);
    open_form(&mut h);
    typed(&mut h, "Return a book");
    press(&mut h, OWNER);
    typed(&mut h, "desk");

    goes_to(&mut h, &other);
    assert!(!is_open(&h) && !painted_has(&h, "New use case"), "nothing of it over the other project");
    a_project_with_goals(&mut h);
    let spot = free_spot(&h);
    press(&mut h, super::new_actor::TOOL);
    click(&mut h, spot);
    assert_eq!(super::new_actor::name(&h), "Actor 1", "the other form, with nothing of the first");
    assert!(!is_open(&h) && !painted_has(&h, "New use case"));

    goes_to(&mut h, &commerce());
    assert!(!super::new_actor::is_open(&h) && !painted_has(&h, "New actor"));
    let desk = "Commerce platform › Desk · Package";
    assert_eq!((name(&h).as_str(), offered(&h), has_keyboard(&h, OWNER)), ("Return a book", vec![desk.to_string()], true), "still narrowed");
    tap(&mut h, Key::Enter);
    press(&mut h, CREATE);
    assert_eq!(figures(&mut h, &ours).len(), 1);
    goes_to(&mut h, &other);
    assert_eq!(super::new_actor::name(&h), "Actor 1", "and back");
}

#[test]
fn an_owner_is_found_by_its_path_and_its_kind_as_the_list_shows_them() {
    let (mut h, _, _) = crowded(ThemeKind::Light);
    let drawer = format!("{SERVICES} › Desk (Package) › Drawer · Class");
    open_form(&mut h);
    for (path, rows) in [
        (
            DESK,
            vec![
                DESK.to_string(),
                format!("{SERVICES} › Desk (Class) › Drawer · Class"),
                format!("{SERVICES} › Desk › Drawer › Shelf · Class"),
                drawer.clone(),
            ],
        ),
        ("desk (package) › drawer", vec![drawer]),
        ("component", vec![format!("{SERVICES} › Kiosk · Component")]),
        ("shop package", vec![package(SHOP)]),
        ("zz", vec![]),
    ] {
        press(&mut h, OWNER);
        typed(&mut h, path);
        assert_eq!(offered(&h), rows, "{path}");
        tap(&mut h, Key::Escape);
    }
}

#[test]
fn the_owner_list_works_by_its_keys() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = crowded(theme);
        let rows = rows_now(&h);
        open_form(&mut h);
        typed(&mut h, "Return a book");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, OWNER), "{theme:?}");
        tap(&mut h, Key::Space);
        let all = offered(&h).len();
        assert!(all > 5, "{theme:?}: Space opens it");
        typed(&mut h, "platform sho");
        assert_eq!(offered(&h), [package(SHOP), format!("{SHOP} › Desk · Class")], "{theme:?}");
        tap(&mut h, Key::Escape);
        assert_eq!((is_open(&h), offered(&h).len(), owner(&h)), (true, 0, package(SERVICES)), "{theme:?}: Escape closes only the list");
        tap(&mut h, Key::Enter);
        assert_eq!(offered(&h).len(), all, "{theme:?}: it opens whole again");
        typed(&mut h, "platform sho");
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::Enter);
        assert_eq!((is_open(&h), offered(&h).len(), owner(&h)), (true, 0, format!("{SHOP} › Desk · Class")), "{theme:?}");
        assert!(*rows_now(&h) == *rows, "{theme:?}: Enter did not press Create too");
        assert_eq!((name(&h).as_str(), has_keyboard(&h, OWNER)), ("Return a book", true), "{theme:?}: nothing was typed into the name");
        (0..2).for_each(|_| tap(&mut h, Key::Tab));
        assert!(has_keyboard(&h, CREATE), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert_eq!(goals(&mut h), one(&made["Shop.Desk"], "Return a book"), "{theme:?}");
    });
}

#[test]
fn keys_pressed_in_one_frame_do_what_they_do_one_by_one() {
    let press = |key| [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    let (mut h, made, _) = crowded(ThemeKind::Light);
    open_form(&mut h);
    let text = |text: &str| vec![Event::Text(text.into())];
    let [tab, enter, escape] = [Key::Tab, Key::Enter, Key::Escape].map(|key| press(key).to_vec());
    let [down, up] = press(Key::Space);
    let space = vec![down, Event::Text(" ".into()), up];
    let events =
        [text("Return a book"), tab.clone(), space, text("shop class"), enter.clone(), tab.clone(), tab, enter.clone(), escape, enter].concat();
    h.input_mut().events.extend(events);
    h.run();
    assert_eq!((is_open(&h), goals(&mut h)), (false, one(&made["Shop.Desk"], "Return a book")));
}

#[test]
fn the_mouse_and_the_keys_take_turns_on_a_long_list_of_long_names_in_a_small_window() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = crowded_in(theme, vec2(800.0, 500.0));
        let mut holder = made["Shelf"].clone();
        for depth in 0..40 {
            let name = format!("Reading room for the partner libraries of the region {depth}");
            let owner = if depth % 8 == 0 { &made["Shelf"] } else { &holder };
            holder = run(&mut h, "uml.nested.add", json!({ "owner": owner, "kind": "class", "name": name }));
        }
        h.state_mut().state.show_explorer(Explorer::Diagrams);
        select(&mut h, &[]);
        open_form(&mut h);
        let window = egui::Rect::from_min_size(Pos2::ZERO, vec2(800.0, 500.0));
        press(&mut h, OWNER);
        typed(&mut h, "room class");
        let first = offered(&h);
        let list = rows(&h).iter().map(|(id, _)| rect_of(&h, id)).reduce(egui::Rect::union).unwrap();
        assert!(window.contains_rect(list), "{theme:?}: {list:?}");
        let kinds = |h: &Window| texts_in(h, list).iter().filter(|text| text.as_str() == "Class").count();
        assert!(kinds(&h) >= rows(&h).len() - 1, "{theme:?}: every row says its kind, however long its path is");
        let under = (h.state().canvas.pan, h.state().canvas.zoom, h.state().diagrams.scroll.clone());
        for x in [list.left() + 4.0, list.center().x, list.right() - 4.0] {
            wheel(&mut h, egui::pos2(x, list.center().y), -120.0);
        }
        rest(&mut h);
        assert_ne!(offered(&h), first, "{theme:?}: the wheel scrolls the list");
        assert_eq!((h.state().canvas.pan, h.state().canvas.zoom, h.state().diagrams.scroll.clone()), under, "{theme:?}: and nothing under it");
        tap(&mut h, Key::Enter);
        assert_eq!(owner(&h), first[0], "{theme:?}: Enter picks the row the keys are on");
        let field = rect_of(&h, OWNER);
        assert!(texts_in(&h, field).iter().any(|text| text.contains(" · Class")), "{theme:?}: {:?}", texts_in(&h, field));

        press(&mut h, OWNER);
        wheel(&mut h, list.center(), -200.0);
        rest(&mut h);
        let (id, path) = rows(&h)[2].clone();
        press(&mut h, &id);
        assert_eq!((owner(&h), has_keyboard(&h, OWNER)), (path, true), "{theme:?}");
        (0..2).for_each(|_| tap(&mut h, Key::Tab));
        assert!(has_keyboard(&h, CREATE), "{theme:?}: Tab goes on from there");
        tap(&mut h, Key::Enter);
        assert_eq!(goals(&mut h).len(), 1, "{theme:?}");
    });
}

fn texts_in(h: &Window, r: egui::Rect) -> Vec<String> {
    let texts = h.output().shapes.iter().filter_map(|clipped| match &clipped.shape {
        egui::Shape::Text(t) if r.contains(t.pos + t.galley.size() / 2.0) => Some(t.galley.text().to_string()),
        _ => None,
    });
    texts.collect()
}

#[test]
fn a_click_beside_the_form_does_nothing() {
    let (mut h, _, _) = crowded(ThemeKind::Light);
    open_form(&mut h);
    let rows = rows_now(&h);
    typed(&mut h, "Return a book");
    pick(&mut h, DESK);
    let canvas = rect_of(&h, "workspace.canvas");
    for beside in [canvas.left_top() + vec2(20.0, 80.0), rect_of(&h, TOOL).center(), rect_of(&h, super::new_actor::TOOL).center()] {
        click(&mut h, beside);
        assert_eq!((name(&h).as_str(), owner(&h).as_str(), *rows_now(&h) == *rows), ("Return a book", DESK, true), "{beside:?}");
    }
    assert!(!super::new_actor::is_open(&h));
}

#[test]
fn the_tools_and_the_menu_open_each_their_own_form() {
    in_both_appearances(|theme| {
        let (mut h, made, _) = crowded(theme);
        let tools: Vec<String> = ids(&h).into_iter().filter(|id| id.starts_with("workspace.tools.")).collect();
        let place = |id: &str| tools.iter().position(|tool| tool == id).unwrap_or_else(|| panic!("no {id}: {tools:?}"));
        assert_eq!(place(TOOL), place(super::new_actor::TOOL) + 1, "{theme:?}: Use case comes after Actor");
        h.state_mut().in_window_menu = true;
        h.run();
        for (row, tool, title) in [("model.actor", "actor", "New actor"), ("model.use-case", "use-case", "New use case")] {
            click_menu(&mut h, "strip.menu.model");
            while menu_row(h.state()) != Some(row) {
                tap(&mut h, Key::ArrowDown);
            }
            tap(&mut h, Key::Enter);
            assert_eq!(h.state().canvas.tool, Tool::Place(tool), "{theme:?}");
            let spot = free_spot(&h);
            click(&mut h, spot);
            assert!(painted_has(&h, title), "{theme:?}: {title}");
            for off in ["model.actor", "model.use-case"] {
                assert!(!available(h.state(), off), "{theme:?}: {off} while a form is open");
            }
            tap(&mut h, Key::Escape);
            assert!(available(h.state(), row), "{theme:?}");
        }
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        assert!(!available(h.state(), "model.use-case"), "{theme:?}: while the project is busy");
        h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
        let structure = run(&mut h, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Classes" }));
        archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&structure).unwrap());
        h.run();
        assert!(!ids(&h).iter().any(|id| id == TOOL), "{theme:?}: a structure diagram has no Use case tool");
    });
}

#[test]
fn escape_or_a_diagram_without_the_tool_puts_it_down() {
    for way in ["Escape", STRUCTURE_DIAGRAM] {
        let (mut h, made, _) = crowded(ThemeKind::Light);
        let other = run(&mut h, "diagram.add", json!({ "kind": STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Classes" }));
        let (rows, label) = (rows_now(&h), undo_label(&h));
        press(&mut h, TOOL);
        assert_eq!(h.state().canvas.tool, Tool::Place("use-case"), "{way}");
        if way == "Escape" {
            tap(&mut h, Key::Escape);
        } else {
            archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&other).unwrap());
            h.run();
        }
        assert_eq!(h.state().canvas.tool, Tool::Select, "{way}");
        let spot = free_spot(&h);
        click(&mut h, spot);
        assert!(!is_open(&h), "{way}");
        as_before(&h, &rows, &label, way);
    }
}

#[test]
fn the_tool_goes_along_to_another_use_case_diagram_and_makes_the_use_case_there() {
    let (mut h, made, lending) = crowded(ThemeKind::Light);
    let shop = diagram_of(&mut h, &made["Shop"], "Selling");
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&lending).unwrap());
    h.run();
    press(&mut h, TOOL);
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&shop).unwrap());
    h.run();
    let spot = free_spot(&h);
    click(&mut h, spot);
    assert_eq!((owner(&h), painted_has(&h, "Selling")), (package(SHOP), true));
    tap(&mut h, Key::Enter);
    assert_eq!((figures(&mut h, &shop).len(), figures(&mut h, &lending).len()), (1, 0));
}

#[test]
fn a_name_open_in_the_ellipse_ends_before_the_tool_is_picked() {
    for (text, refused) in [("Renew a card", false), ("Reserve a book", true)] {
        let (mut h, made, d) = crowded(ThemeKind::Light);
        let shown = goal(&mut h, &made["Desk"], "Return a book");
        goal(&mut h, &made["Desk"], "Reserve a book");
        run(&mut h, "diagram.place", json!({ "diagram": d, "element": shown, "x": 0, "y": 0 }));
        let figure = rect_of(&h, &node_ids(&h)[0]).center();
        double_click(&mut h, figure);
        assert!(h.state().canvas.rename.is_some(), "{text}: the name is open in place");
        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, text);
        press(&mut h, TOOL);
        let open = h.state().canvas.rename.as_ref().map(|r| (r.text.clone(), r.refused.is_some()));
        assert_eq!(open, refused.then(|| (text.to_string(), true)), "{text}");
        assert_eq!(archforge_core::name_of(doc(&h), at(doc(&h), &shown)), if refused { "Return a book" } else { text });
    }
}

#[test]
fn an_unnamed_and_a_very_long_diagram_are_named_in_the_form() {
    for (called, shown) in [("", "Unnamed diagram".to_string()), ("long", "Lending and returning ".repeat(5).trim().to_string())] {
        let (mut h, _, d) = crowded(ThemeKind::Light);
        run(&mut h, "diagram.rename", json!({ "diagram": d, "name": if called.is_empty() { "" } else { &shown } }));
        select(&mut h, &[]);
        open_form(&mut h);
        let said: Vec<String> = {
            use egui_kittest::kittest::NodeT as _;
            let line = archforge_ui_egui::widgets::egui_id("workspace.new-use-case.step").accesskit_id();
            let nodes = h.root().children_recursive().filter(|n| n.accesskit_node().locate().0 == line);
            nodes.filter_map(|n| n.accesskit_node().value()).collect()
        };
        assert_eq!(said, std::slice::from_ref(&shown), "{called}: it is read out whole");
        let field = rect_of(&h, OWNER);
        let line = h.output().shapes.iter().find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(t) if t.galley.text() == shown && (t.pos.x - field.left()).abs() < 1.0 => Some(t.visual_bounding_rect()),
            _ => None,
        });
        let line = line.unwrap_or_else(|| panic!("{called}: {:?}", painted(&h)));
        assert!(line.right() <= field.right() + 0.5, "{called}: it stays inside the form, {line:?}");
        let times = |h: &Window| painted(h).iter().filter(|text| **text == shown).count();
        let before = times(&h);
        h.hover_at(line.center());
        h.run_steps(90);
        assert_eq!(times(&h) - before, usize::from(called == "long"), "{called}: a name cut short shows whole under the pointer");
    }
}

#[test]
fn the_form_is_whole_in_every_language_and_a_small_window() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for size in [SIZE, vec2(640.0, 420.0)] {
            let (mut h, made, _) = crowded_in(ThemeKind::Light, size);
            goal(&mut h, &made["Services"], "Return a book");
            select(&mut h, &[]);
            h.state_mut().state.explorer_collapsed = true;
            h.state_mut().state.panel_collapsed = true;
            h.run();
            open_form(&mut h);
            typed(&mut h, "Return a book");
            tap(&mut h, Key::Enter);
            h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
            h.state_mut().state.language = lang.code.into();
            h.run();
            let at = format!("{}, {size:?}", lang.code);
            let why = said(&h, NAME_REFUSED).unwrap().0;
            let words = [tr("New use case"), "Lending".into(), tr("Name"), tr("Owner"), tr("Create"), why];
            let (shown, cut) = (painted(&h), cut_short(&h));
            for word in &words {
                assert!(shown.contains(word) && !cut.contains(word), "{at}: {word} in {shown:?}, cut: {cut:?}");
            }
            assert!(lang.code == "en" || (words[0] != "New use case" && !words[5].contains("Models")), "{at}: {words:?}");
            assert_eq!(said(&h, OWNER).unwrap().0, format!("{}: {SERVICES} · {}", tr("Owner"), tr("Package")), "{at}");
            assert_eq!(unnamed(&h), Vec::<String>::new(), "{at}");
            let window = egui::Rect::from_min_size(Pos2::ZERO, size);
            let controls = [NAME, NAME_REFUSED, OWNER, CANCEL, CREATE].map(|id| rect_of(&h, id));
            assert!(controls.iter().all(|r| window.contains_rect(*r)), "{at}: {controls:?}");
            assert!(controls[3].right() < controls[4].left() && controls[2].bottom() < controls[4].top(), "{at}: {controls:?}");
            press(&mut h, OWNER);
            typed(&mut h, &tr("Component"));
            assert_eq!(offered(&h), [format!("{SERVICES} › Kiosk · {}", tr("Component"))], "{at}: a kind is found by its word");
            tap(&mut h, Key::Enter);
            pick(&mut h, &format!("{SERVICES} › Catalogue · {}", tr("Interface")));
            agent(&mut h, "element.remove", json!({ "ids": [made["Catalogue"]] }));
            let gone = fmt(&tr("{name} was removed. Choose another owner."), &[("name", &format!("{SERVICES} › Catalogue"))]);
            read_out(&h, &gone, OWNER_REFUSED);
            assert!(!cut_short(&h).contains(&gone), "{at}");
            assert!(lang.code == "en" || !gone.contains("Choose another"), "{at}: {gone}");
        }
    }
}

#[test]
#[ignore = "a measurement, in release"]
fn ten_thousand_owners_open_and_narrow_within_one_screen_refresh() {
    const JUDGED: [&str; 4] = ["the form opened", "the list opened", "a letter typed", "the next row"];
    let (mut h, packages, classes) = elements_10_000();
    diagram_of(&mut h, &packages[42], "Goals");
    let one = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    let mut times: std::collections::BTreeMap<&str, Vec<f64>> = std::collections::BTreeMap::new();
    for n in 0..24 {
        let with_form = n % 2 == 0;
        if with_form {
            press(&mut h, TOOL);
            let spot = free_spot(&h);
            let button = |pressed| Event::PointerButton { pos: spot, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            h.input_mut().events.extend([Event::PointerMoved(spot), button(true), button(false)]);
            times.entry("the form opened").or_default().push(slowest(&mut h));
            assert!(is_open(&h));
            tap(&mut h, Key::Tab);
            for (when, key) in [("the list opened", Key::Enter), ("the next row", Key::ArrowDown)] {
                h.input_mut().events.extend([one(key, true), one(key, false)]);
                times.entry(when).or_default().push(slowest(&mut h));
            }
            for letter in ["e", "n", "t"] {
                h.event(Event::Text(letter.into()));
                times.entry("a letter typed").or_default().push(slowest(&mut h));
            }
            let first = rows_under(&h, OWNER).first().map(|(_, said)| said.clone());
            assert_eq!(first.as_deref(), Some("Commerce platform › Area 00 › Entity 0000 · Class"));
        }
        let class = &classes[n * 79 + 1];
        for (command, params) in [
            ("uml.class.rename", json!({ "class": class, "name": format!("Other {n}") })),
            ("uml.class.move", json!({ "class": class, "package": packages[n + 50] })),
            ("edit.undo", json!({})),
            ("edit.undo", json!({})),
        ] {
            archforge_ui_egui::testing::run(h.state_mut(), command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
            let when = if with_form { "an agent's change under the list" } else { "an agent's change without the form" };
            times.entry(when).or_default().push(slowest(&mut h));
        }
        assert_eq!(is_open(&h), with_form);
        if with_form {
            tap(&mut h, Key::Escape);
            tap(&mut h, Key::Escape);
        }
    }
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("NEW USE CASE FRAMES ({build}), 10,000 elements; the bar is 16 ms for {JUDGED:?}:");
    let mut over = Vec::new();
    for (when, mut t) in times {
        t.sort_by(f64::total_cmp);
        let judged = t[t.len() * 95 / 100];
        println!("{when}: median {:.3} ms, judged {judged:.3} ms, range {:.3} to {:.3} ms", t[t.len() / 2], t[0], t[t.len() - 1]);
        if JUDGED.contains(&when) && judged > 16.0 {
            over.push(format!("{when}: {judged:.3} ms"));
        }
    }
    assert!(over.is_empty(), "longer than one screen refresh: {over:?}");
}
