use super::actor_figures::{added_goal, node_id, open, place, read, redo, with_japanese_and_chinese};
use super::actors::agent;
use super::choose_system::component;
use super::effective::cut_short;
use super::new_actor::{Made, Window, as_before, closed, diagram_of, has_keyboard, rows_under, undo_label};
use super::new_use_case::{CANCEL, CREATE, HELD, NAME, OWNER, TOOL, is_open};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at as object, doc, library, reopened, run, select, tap, typed, undo};
use super::*;
use archforge_mof::Uuid;
use archforge_ui_egui::testing::{said, unnamed};
use archforge_uml::{USE_CASE, use_cases};
use egui::{Key, Pos2, Rect, vec2};
use serde_json::{Value as Json, json};

pub(super) const SUBJECT: &str = "workspace.new-use-case.subject";
const SAID: &str = "workspace.new-use-case.subject.said";
const SERVICES: &str = "Commerce platform › Services";
const NO_SUBJECT: &str = "No subject";
const OUTSIDE: &str = "The goal will be placed outside the boundaries.";

struct Systems {
    h: Window,
    made: Made,
    d: String,
    desk: String,
    kiosk: String,
}

fn systems_in(theme: ThemeKind, size: egui::Vec2) -> Systems {
    let (mut h, mut made) = library(theme, size);
    made.insert("Kiosk", component(&mut h, &made["Services"], "Kiosk"));
    let d = diagram_of(&mut h, &made["Services"], "Lending");
    h.state_mut().state.explorer_collapsed = true;
    h.state_mut().state.panel_collapsed = true;
    let desk = place(&mut h, &d, &made["Desk"], 40, 40);
    let kiosk = place(&mut h, &d, &made["Kiosk"], 560, 40);
    select(&mut h, &[]);
    h.run();
    Systems { h, made, d, desk, kiosk }
}

fn systems(theme: ThemeKind) -> Systems {
    systems_in(theme, SIZE)
}

fn within(h: &Window, node: &str, x: f32, y: f32) -> Pos2 {
    let at = rect_of(h, &node_id(node));
    at.min + at.size() * vec2(x, y)
}

fn below(h: &Window, node: &str) -> Pos2 {
    let at = rect_of(h, &node_id(node));
    egui::pos2(at.center().x, at.bottom() + 120.0)
}

fn form_at(h: &mut Window, spot: Pos2) {
    press(h, TOOL);
    click(h, spot);
    assert!(is_open(h), "the form opens at {spot:?}: {:?}", h.state().canvas.notice);
}

fn field(h: &Window, id: &str, word: &str) -> String {
    let (said, ..) = said(h, id).unwrap();
    said.strip_prefix(&format!("{word}: ")).unwrap_or_else(|| panic!("{said:?}")).to_string()
}

fn subject(h: &Window) -> String {
    field(h, SUBJECT, "Subject")
}

fn stands(h: &Window) -> String {
    said(h, SAID).unwrap().0
}

fn offered(h: &Window) -> Vec<String> {
    rows_under(h, SUBJECT).into_iter().map(|(_, said)| said).collect()
}

fn pick(h: &mut Window, wanted: &str) {
    press(h, SUBJECT);
    let rows = rows_under(h, SUBJECT);
    let row = rows.iter().find(|(_, said)| said == wanted).unwrap_or_else(|| panic!("no {wanted}: {rows:?}")).0.clone();
    press(h, &row);
}

fn box_of(h: &mut Window, d: &str, node: &str) -> Rect {
    let side = |n: &Json, key: &str| n[key].as_f64().unwrap() as f32;
    let nodes = read(h, d);
    let n = nodes.iter().find(|n| n["id"] == node).unwrap_or_else(|| panic!("{node} in {nodes:?}"));
    Rect::from_min_size(egui::pos2(side(n, "x"), side(n, "y")), vec2(side(n, "width"), side(n, "height")))
}

#[derive(Debug, PartialEq)]
struct Goal {
    id: String,
    owner: String,
    subjects: Vec<String>,
    figure: String,
}

fn the_goal(h: &mut Window, d: &str) -> Goal {
    let figures: Vec<(String, String)> = {
        let (st, text) = (doc(h), |v: &Json| v.as_str().unwrap_or_default().to_string());
        let goals: Vec<String> = st.alive().filter(|o| st.class_of(*o).ok() == Some(USE_CASE)).map(|o| st.uuid(o).unwrap().to_string()).collect();
        read(h, d).iter().map(|n| (text(&n["id"]), text(&n["element"]))).filter(|(_, element)| goals.contains(element)).collect()
    };
    let [(figure, id)] = &figures[..] else { panic!("one ellipse: {figures:?}") };
    let st = doc(h);
    let goal = object(st, id);
    let name = |o| st.uuid(o).unwrap().to_string();
    let subjects = use_cases::subjects(st, goal).into_iter().map(name).collect();
    Goal { id: id.clone(), owner: name(st.container(goal).unwrap().unwrap().0), subjects, figure: figure.clone() }
}

#[test]
fn a_click_in_a_boundary_proposes_its_system_and_one_step_makes_the_goal_its_subject_and_its_figure() {
    in_both_appearances(|theme| {
        for (system, path, by_enter) in [("Desk", "Desk · Class", true), ("Kiosk", "Kiosk · Component", false)] {
            let at = format!("{theme:?}, {system}");
            let Systems { mut h, made, d, desk, kiosk } = systems(theme);
            let node = if system == "Desk" { desk } else { kiosk };
            let (rows, label) = (rows_now(&h), undo_label(&h));
            let spot = within(&h, &node, 0.5, 0.6);
            form_at(&mut h, spot);
            assert_eq!((subject(&h), stands(&h)), (format!("{SERVICES} › {path}"), format!("The goal will be placed inside {system}.")), "{at}");
            assert_eq!(field(&h, OWNER, "Owner"), format!("{SERVICES} · Package"), "{at}: the owner starts as outside a boundary");
            assert!(painted_has(&h, "Subject") && has_keyboard(&h, NAME), "{at}");
            assert_eq!((cut_short(&h), unnamed(&h)), (Vec::new(), Vec::new()), "{at}");
            as_before(&h, &rows, &label, &at);
            typed(&mut h, "Reserve a book");
            if by_enter {
                tap(&mut h, Key::Enter);
            } else {
                press(&mut h, CREATE);
            }
            closed(&h, NAME, &at);
            let goal = the_goal(&mut h, &d);
            assert_eq!((goal.owner.clone(), goal.subjects.clone()), (made["Services"].clone(), vec![made[system].clone()]), "{at}");
            let drawn = rect_of(&h, &node_id(&goal.figure));
            assert!((drawn.center() - spot).length() <= 1.5, "{at}: {drawn:?} for {spot:?}");
            assert_eq!(undo_label(&h).as_deref(), Some("Add use case"), "{at}");
            let after = rows_now(&h);
            undo(&mut h);
            as_before(&h, &rows, &label, &format!("{at}, undone"));
            redo(&mut h);
            assert_eq!(the_goal(&mut h, &d), goal, "{at}: redone with the same ids");
            assert!(rows_now(&h) == after, "{at}");
            assert_eq!(the_goal(&mut reopened(&h), &d), goal, "{at}: opened again");
        }
    });
}

#[test]
fn the_ellipse_lies_wholly_inside_wherever_the_click_was_at_every_zoom() {
    for zoom in [0.5, 1.0, 1.7] {
        for (x, y) in [(0.03, 0.03), (0.97, 0.5), (0.5, 0.97), (0.97, 0.97), (0.5, 0.03)] {
            let at = format!("{zoom}, {x}, {y}");
            let Systems { mut h, made, d, desk, .. } = systems(ThemeKind::Light);
            let canvas = &mut h.state_mut().canvas;
            (canvas.zoom, canvas.pan) = (zoom, canvas.pan + vec2(30.0, 25.0));
            h.run();
            let spot = within(&h, &desk, x, y);
            form_at(&mut h, spot);
            assert_eq!(stands(&h), "The goal will be placed inside Desk.", "{at}");
            tap(&mut h, Key::Enter);
            let goal = the_goal(&mut h, &d);
            assert_eq!(goal.subjects, [made["Desk"].clone()], "{at}");
            let (boundary, ellipse) = (box_of(&mut h, &d, &desk), box_of(&mut h, &d, &goal.figure));
            assert!(boundary.contains_rect(ellipse), "{at}: {ellipse:?} in {boundary:?}");
            let middle = boundary.min + boundary.size() * vec2(x, y);
            let (free, way) = (boundary.size() - ellipse.size(), (ellipse.center() - middle).abs());
            assert!(
                free.min_elem() > 0.0 && way.x <= ellipse.width() / 2.0 + 2.0 && way.y <= ellipse.height() / 2.0 + 2.0,
                "{at}: no further than it must"
            );
        }
    }
}

#[test]
fn a_boundary_smaller_than_an_ellipse_holds_its_middle() {
    let Systems { mut h, made, d, desk, .. } = systems(ThemeKind::Light);
    run(&mut h, "diagram.resize", json!({ "node": desk, "width": 160, "height": 80 }));
    for (x, y) in [(0.05, 0.9), (0.95, 0.1)] {
        let spot = within(&h, &desk, x, y);
        form_at(&mut h, spot);
        assert_eq!(stands(&h), "The goal will be placed inside Desk.");
        tap(&mut h, Key::Enter);
        let goal = the_goal(&mut h, &d);
        let (boundary, ellipse) = (box_of(&mut h, &d, &desk), box_of(&mut h, &d, &goal.figure));
        assert!(!boundary.contains_rect(ellipse) && boundary.contains(ellipse.center()), "{ellipse:?} in {boundary:?}");
        assert_eq!(goal.subjects, [made["Desk"].clone()]);
        undo(&mut h);
    }
}

#[test]
fn of_nested_boundaries_the_innermost_is_proposed_and_the_ellipse_stays_in_it() {
    let Systems { mut h, made, d, desk, kiosk } = systems(ThemeKind::Light);
    run(&mut h, "diagram.resize", json!({ "node": desk, "width": 900, "height": 640 }));
    run(&mut h, "diagram.move", json!({ "nodes": [kiosk], "dx": -360, "dy": 120 }));
    select(&mut h, &[]);
    for (node, x, y, system) in [
        (&kiosk, 0.5, 0.5, "Kiosk"),
        (&kiosk, 0.02, 0.02, "Kiosk"),
        (&kiosk, -0.04, 0.5, "Desk"),
        (&kiosk, 0.5, 1.05, "Desk"),
        (&desk, 0.01, 0.01, "Desk"),
    ] {
        let at = format!("{system}, {x}, {y}");
        let spot = within(&h, node, x, y);
        form_at(&mut h, spot);
        assert_eq!(stands(&h), format!("The goal will be placed inside {system}."), "{at}");
        tap(&mut h, Key::Enter);
        let goal = the_goal(&mut h, &d);
        assert_eq!(goal.subjects, [made[system].clone()], "{at}");
        let ellipse = box_of(&mut h, &d, &goal.figure);
        let (inner, outer) = (box_of(&mut h, &d, &kiosk), box_of(&mut h, &d, &desk));
        assert!(outer.contains_rect(ellipse) && inner.contains(ellipse.center()) == (system == "Kiosk"), "{at}: {ellipse:?}");
        undo(&mut h);
    }
}

#[test]
fn outside_every_boundary_any_system_or_none_is_picked_and_the_ellipse_stays_at_the_click() {
    in_both_appearances(|theme| {
        let Systems { mut h, made, d, desk, .. } = systems(theme);
        for (picked, system) in [(None, None), (Some("Kiosk · Component"), Some("Kiosk")), (Some("Desk › Drawer · Class"), Some("Drawer"))] {
            let at = format!("{theme:?}, {picked:?}");
            let (rows, label) = (rows_now(&h), undo_label(&h));
            let spot = below(&h, &desk);
            form_at(&mut h, spot);
            assert_eq!((subject(&h).as_str(), stands(&h).as_str()), (NO_SUBJECT, OUTSIDE), "{at}");
            press(&mut h, SUBJECT);
            let all = ["Rooms › Services · Class", "Desk · Class", "Desk › Drawer · Class", "Loan · Class", "Kiosk · Component"];
            let all = all.map(|system| format!("{SERVICES} › {system}"));
            let all: Vec<String> =
                [NO_SUBJECT.to_string()].into_iter().chain(all).chain(["Commerce platform › Shop › Desk · Class".to_string()]).collect();
            assert_eq!((offered(&h), cut_short(&h)), (all, Vec::new()), "{at}");
            tap(&mut h, Key::Escape);
            assert!(is_open(&h) && has_keyboard(&h, SUBJECT), "{at}: Escape leaves the list alone");
            if let Some(picked) = picked {
                pick(&mut h, &format!("{SERVICES} › {picked}"));
                assert_eq!((subject(&h), stands(&h).as_str()), (format!("{SERVICES} › {picked}"), OUTSIDE), "{at}");
            }
            press(&mut h, CREATE);
            let goal = the_goal(&mut h, &d);
            let wanted: Vec<String> = system.iter().map(|system| made[*system].clone()).collect();
            assert_eq!((goal.subjects, goal.owner), (wanted, made["Services"].clone()), "{at}");
            assert!((rect_of(&h, &node_id(&goal.figure)).center() - spot).length() <= 1.5, "{at}");
            undo(&mut h);
            as_before(&h, &rows, &label, &format!("{at}, undone"));
        }
        let spot = below(&h, &desk);
        form_at(&mut h, spot);
        pick(&mut h, &format!("{SERVICES} › Kiosk · Component"));
        pick(&mut h, NO_SUBJECT);
        assert_eq!(subject(&h), NO_SUBJECT, "{theme:?}: a pick is taken back");
        tap(&mut h, Key::Escape);
    });
}

#[test]
fn in_a_boundary_the_other_systems_and_no_subject_stand_last_and_are_not_taken() {
    in_both_appearances(|theme| {
        let Systems { mut h, kiosk, .. } = systems(theme);
        let spot = within(&h, &kiosk, 0.5, 0.5);
        form_at(&mut h, spot);
        press(&mut h, SUBJECT);
        let refused = [
            format!("{NO_SUBJECT} · the goal is in a system"),
            format!("{SERVICES} › Rooms › Services · Class · the goal is in another system"),
            format!("{SERVICES} › Desk · Class · the goal is in another system"),
            format!("{SERVICES} › Desk › Drawer · Class · the goal is in another system"),
            format!("{SERVICES} › Loan · Class · the goal is in another system"),
            "Commerce platform › Shop › Desk · Class · the goal is in another system".to_string(),
        ];
        let inside = format!("{SERVICES} › Kiosk · Component");
        assert_eq!(offered(&h), [inside.clone()].into_iter().chain(refused.clone()).collect::<Vec<_>>(), "{theme:?}");
        for why in &refused[..3] {
            let rows = rows_under(&h, SUBJECT);
            let row = rows.iter().find(|(_, said)| said == why).unwrap().0.clone();
            press(&mut h, &row);
            assert_eq!((offered(&h).len(), subject(&h)), (7, inside.clone()), "{theme:?}: {why}");
        }
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::Enter);
        assert_eq!((offered(&h).len(), subject(&h)), (7, inside.clone()), "{theme:?}: nor by the keys");
        typed(&mut h, "kiosk");
        tap(&mut h, Key::Enter);
        assert_eq!((offered(&h).len(), subject(&h)), (0, inside), "{theme:?}");
        assert!(is_open(&h) && has_keyboard(&h, SUBJECT), "{theme:?}");
    });
}

#[test]
fn a_reason_is_whole_beside_a_path_shorter_than_it() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let Systems { mut h, kiosk, .. } = systems(ThemeKind::Light);
        with_japanese_and_chinese(&mut h);
        let root = doc(&h).uuid(archforge_uml::commands::root_package(doc(&h)).unwrap()).unwrap().to_string();
        agent(&mut h, "uml.package.rename", json!({ "package": root, "name": "M" }));
        h.state_mut().state.language = lang.code.into();
        h.run();
        let spot = within(&h, &kiosk, 0.5, 0.5);
        let before = cut_short(&h);
        form_at(&mut h, spot);
        press(&mut h, SUBJECT);
        let cut: Vec<String> = cut_short(&h).into_iter().filter(|t| !before.contains(t)).collect();
        assert_eq!((offered(&h).len(), cut), (7, Vec::new()), "{}", lang.code);
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn the_keys_reach_every_stop_of_the_form_and_escape_and_cancel_make_nothing() {
    in_both_appearances(|theme| {
        for way in ["Escape", "Cancel"] {
            let Systems { mut h, desk, .. } = systems(theme);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            let spot = within(&h, &desk, 0.5, 0.5);
            form_at(&mut h, spot);
            for stop in [OWNER, SUBJECT, CREATE, CANCEL, NAME, OWNER, SUBJECT] {
                tap(&mut h, Key::Tab);
                assert!(has_keyboard(&h, stop), "{theme:?}: {stop}");
            }
            tap(&mut h, Key::Enter);
            assert_eq!(offered(&h).len(), 7, "{theme:?}: Enter opens the list");
            tap(&mut h, Key::Escape);
            if way == "Escape" {
                tap(&mut h, Key::Escape);
            } else {
                press(&mut h, CANCEL);
            }
            closed(&h, NAME, &format!("{theme:?}, {way}"));
            as_before(&h, &rows, &label, &format!("{theme:?}, {way}"));
        }
    });
}

#[test]
fn what_an_agent_does_to_the_system_and_its_boundary_is_said_and_create_makes_what_is_shown() {
    in_both_appearances(|theme| {
        let gone = format!("Kiosk is no longer the system around this place. {OUTSIDE}");
        for (what, shows, says) in [
            ("renamed", format!("{SERVICES} › Terminal · Component"), "The goal will be placed inside Terminal.".to_string()),
            ("moved to another package", "Commerce platform › Shop › Kiosk · Component".into(), "The goal will be placed inside Kiosk.".into()),
            ("moved a little", format!("{SERVICES} › Kiosk · Component"), "The goal will be placed inside Kiosk.".into()),
            ("moved away", NO_SUBJECT.into(), gone.clone()),
            ("made too small", NO_SUBJECT.into(), gone.clone()),
            ("its boundary removed", NO_SUBJECT.into(), gone.clone()),
            ("removed", NO_SUBJECT.into(), gone),
            (
                "covered by a smaller one",
                format!("{SERVICES} › Loan · Class"),
                "Kiosk is no longer the system around this place. The goal will be placed inside Loan.".into(),
            ),
            ("the owner renamed", "Commerce platform › Library › Kiosk · Component".into(), "The goal will be placed inside Kiosk.".into()),
        ] {
            let at = format!("{theme:?}, {what}");
            let Systems { mut h, made, d, kiosk, .. } = systems(theme);
            let spot = within(&h, &kiosk, 0.5, 0.8);
            form_at(&mut h, spot);
            let middle = {
                let boundary = box_of(&mut h, &d, &kiosk);
                boundary.min + boundary.size() * vec2(0.5, 0.8)
            };
            match what {
                "renamed" => drop(agent(&mut h, "uml.component.rename", json!({ "component": made["Kiosk"], "name": "Terminal" }))),
                "moved to another package" => {
                    drop(agent(&mut h, "uml.component.move", json!({ "component": made["Kiosk"], "package": made["Shop"] })));
                }
                "moved a little" => drop(agent(&mut h, "diagram.move", json!({ "nodes": [kiosk], "dx": 10, "dy": 20 }))),
                "moved away" => drop(agent(&mut h, "diagram.move", json!({ "nodes": [kiosk], "dx": 1500, "dy": 20 }))),
                "made too small" => drop(agent(&mut h, "diagram.resize", json!({ "node": kiosk, "width": 480, "height": 200 }))),
                "its boundary removed" => drop(agent(&mut h, "diagram.unplace", json!({ "nodes": [kiosk] }))),
                "removed" => drop(agent(&mut h, "element.remove", json!({ "ids": [made["Kiosk"]] }))),
                "the owner renamed" => drop(agent(&mut h, "uml.package.rename", json!({ "package": made["Services"], "name": "Library" }))),
                _ => {
                    let loan = place(&mut h, &d, &made["Loan"], middle.x as i32 - 180, middle.y as i32 - 80);
                    agent(&mut h, "diagram.resize", json!({ "node": loan, "width": 360, "height": 160 }));
                }
            }
            assert_eq!((subject(&h), stands(&h)), (shows.clone(), says), "{at}");
            press(&mut h, CREATE);
            let goal = the_goal(&mut h, &d);
            let wanted = match &shows[..] {
                NO_SUBJECT => vec![],
                loan if loan.contains("Loan") => vec![made["Loan"].clone()],
                _ => vec![made["Kiosk"].clone()],
            };
            assert_eq!((goal.subjects, goal.owner), (wanted, made["Services"].clone()), "{at}");
            let ellipse = box_of(&mut h, &d, &goal.figure);
            assert!((ellipse.center() - middle).length() <= 15.0, "{at}: {ellipse:?} for {middle:?}");
        }
    });
}

#[test]
fn a_system_picked_outside_that_an_agent_removes_is_named() {
    in_both_appearances(|theme| {
        let Systems { mut h, made, d, desk, .. } = systems(theme);
        let spot = below(&h, &desk);
        form_at(&mut h, spot);
        pick(&mut h, &format!("{SERVICES} › Loan · Class"));
        agent(&mut h, "uml.class.rename", json!({ "class": made["Loan"], "name": "Lending desk" }));
        assert_eq!((subject(&h), stands(&h).as_str()), (format!("{SERVICES} › Lending desk · Class"), OUTSIDE), "{theme:?}");
        agent(&mut h, "element.remove", json!({ "ids": [made["Loan"]] }));
        assert_eq!((subject(&h).as_str(), stands(&h)), (NO_SUBJECT, format!("Lending desk was removed. {OUTSIDE}")), "{theme:?}");
        pick(&mut h, NO_SUBJECT);
        assert_eq!(stands(&h), OUTSIDE, "{theme:?}: a pick answers it");
        press(&mut h, CREATE);
        assert_eq!(the_goal(&mut h, &d).subjects, Vec::<String>::new(), "{theme:?}");
    });
}

#[test]
fn the_place_is_held_while_the_owner_goes_and_an_open_list_stays() {
    let Systems { mut h, made, d, kiosk, .. } = systems(ThemeKind::Light);
    let owner = run(&mut h, "uml.package.add", json!({ "name": "Counter", "parent": made["Services"] }));
    let other = diagram_of(&mut h, &owner, "At the counter");
    place(&mut h, &other, &made["Kiosk"], 560, 40);
    open(&mut h, &d);
    let spot = within(&h, &kiosk, 0.5, 0.5);
    form_at(&mut h, spot);
    press(&mut h, SUBJECT);
    agent(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": "Booth" }));
    assert_eq!(offered(&h).len(), 8, "a new system is in the open list");
    agent(&mut h, "element.remove", json!({ "ids": [made["Kiosk"]] }));
    assert!(is_open(&h) && offered(&h)[0] == NO_SUBJECT, "{:?}", offered(&h));
    tap(&mut h, Key::Escape);
    assert!(is_open(&h));
    agent(&mut h, "diagram.remove", json!({ "diagram": d }));
    assert!(!is_open(&h));
    assert_eq!(h.state().canvas.notice.as_deref(), Some("The diagram was removed, so no use case was made."));
}

#[test]
fn while_the_project_is_busy_the_form_makes_nothing_and_keeps_its_subject() {
    use super::actor_properties::{begin_hold, end_hold};
    let Systems { mut h, made, d, kiosk, .. } = systems(ThemeKind::Light);
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let spot = within(&h, &kiosk, 0.5, 0.5);
    form_at(&mut h, spot);
    begin_hold(&mut h, "a switch refused");
    assert!(ids(&h).iter().any(|id| id == HELD), "{:?}", painted(&h));
    let before = rows_now(&h);
    tap(&mut h, Key::Enter);
    assert!(rows_now(&h) == before && is_open(&h));
    end_hold(&mut h, &host, "a switch refused");
    press(&mut h, CREATE);
    assert_eq!(the_goal(&mut h, &d).subjects, [made["Kiosk"].clone()]);
}

#[test]
fn only_a_new_use_case_has_a_subject() {
    let Systems { mut h, kiosk, .. } = systems(ThemeKind::Light);
    let spot = within(&h, &kiosk, 0.5, 0.5);
    press(&mut h, "workspace.tools.actor");
    click(&mut h, spot);
    assert!(ids(&h).iter().any(|id| id == super::new_actor::NAME));
    assert!(!ids(&h).iter().any(|id| id.contains("subject")), "{:?}", ids(&h));
}

#[test]
fn the_form_with_a_subject_is_whole_in_every_language_and_in_a_small_window() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        for size in [SIZE, vec2(640.0, 420.0)] {
            for long in [false, true] {
                let at = format!("{}, {size:?}, long {long}", lang.code);
                let Systems { mut h, made, kiosk, .. } = systems_in(ThemeKind::Light, size);
                added_goal(&mut h, &made["Services"], "Return a book");
                with_japanese_and_chinese(&mut h);
                if long {
                    let name: String = "Self-service kiosk for lending, returning and renewing the books ".repeat(2).chars().take(128).collect();
                    agent(&mut h, "uml.component.rename", json!({ "component": made["Kiosk"], "name": name.trim_end() }));
                }
                h.state_mut().state.language = lang.code.into();
                h.state_mut().canvas.centre_on = Uuid::parse(&kiosk);
                h.run_steps(30);
                let spot = within(&h, &kiosk, 0.5, 0.5);
                let before = cut_short(&h);
                form_at(&mut h, spot);
                typed(&mut h, "Return a book");
                tap(&mut h, Key::Enter);
                let cut: Vec<String> = cut_short(&h).into_iter().filter(|t| !before.contains(t)).collect();
                assert_eq!((cut.iter().filter(|_| !long).count(), unnamed(&h)), (0, Vec::new()), "{at}: {cut:?}");
                let window = Rect::from_min_size(Pos2::ZERO, size);
                let parts = [NAME, OWNER, SUBJECT, SAID, CREATE].map(|id| rect_of(&h, id));
                assert!(parts.iter().all(|r| window.contains_rect(*r)), "{at}: {parts:?}");
                assert!(parts.windows(2).all(|two| two[0].bottom() < two[1].top()), "{at}: {parts:?}");
                assert_eq!(lang.code == "en", stands(&h).starts_with("The goal will be placed inside"), "{at}: {}", stands(&h));
                press(&mut h, SUBJECT);
                assert_eq!(lang.code == "en", offered(&h).iter().any(|row| row.ends_with("the goal is in a system")), "{at}: {:?}", offered(&h));
            }
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_goal_made_in_a_boundary_has_a_subject_that_stays_while_it_is_drawn_there() {
    let Systems { mut h, made, d, kiosk, .. } = systems(ThemeKind::Light);
    let spot = within(&h, &kiosk, 0.5, 0.5);
    form_at(&mut h, spot);
    press(&mut h, CREATE);
    let goal = the_goal(&mut h, &d);
    let params = json!({ "use_case": goal.id, "subject": made["Kiosk"] });
    let params = json!({ "command": "uml.use-case.subject.remove", "params": params });
    let refused = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &params).unwrap_err().to_string();
    assert!(["Use case 1", "Kiosk", "Lending", &d, &goal.figure, "diagram.move"].iter().all(|part| refused.contains(part)), "{refused}");
}
