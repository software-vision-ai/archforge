use super::actor_figures::{Window, added_goal, hovered, id, notice, open, place, read, redo, selected, undo_label, with_japanese_and_chinese};
use super::actor_properties::{begin_hold, end_hold, focus, outlined};
use super::actors::{agent, row};
use super::choose_system::{component, reached_in};
use super::effective::cut_short;
use super::new_actor::{Made, as_before, rows_under};
use super::new_diagram::keyboard;
use super::participation_properties::{has_keyboard, there};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at as object, doc, library, reopened, run, select, tap, typed, undo, with_store};
use super::*;
use archforge_engine::{Reason, SubjectDepicted};
use archforge_mof::{Store, Value};
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::{notation_uis, said, unnamed};
use archforge_uml as u;
use egui::{Key, Rect, vec2};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

const OWNER: &str = "workspace.properties.use-case.owner";
const SUBJECT: &str = "workspace.properties.use-case.subject";
const ADD: &str = "workspace.properties.use-case.subject.add";
const SEARCH: &str = "workspace.choose-subject.search";
const ROW: &str = "workspace.choose-subject.row";
const DEPICTED: &str = "workspace.subject-depicted.rows";
const DIAGRAM: &str = "workspace.subject-depicted.row";
const SAID: &str = "workspace.subject-depicted.said";
const HOW: &str = "workspace.subject-depicted.how";
const CLOSE: &str = "workspace.subject-depicted.close";

const LOAN: &str = "Commerce platform › Services › Loan · Class";
const DESK: &str = "Commerce platform › Services › Desk · Class";
const DRAWER: &str = "Commerce platform › Services › Desk › Drawer · Class";
const KIOSK: &str = "Commerce platform › Services › Kiosk · Component";
const ROOMS: &str = "Commerce platform › Services › Rooms › Services · Class";
const SHOP: &str = "Commerce platform › Shop › Desk · Class";
const SMALL: egui::Vec2 = vec2(1280.0, 800.0);
const NONE: &str = "No system offers this use case yet. Add the classes and components that offer it with +.";

struct Offered {
    h: Window,
    made: Made,
    goal: String,
    d: String,
}

fn offered_in(theme: ThemeKind, size: egui::Vec2, subjects: &[&str]) -> Offered {
    let (mut h, mut made) = library(theme, size);
    made.insert("Kiosk", component(&mut h, &made["Services"], "Kiosk"));
    let goal = added_goal(&mut h, &made["Services"], "Reserve a book");
    for subject in subjects {
        run(&mut h, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": made[subject] }));
    }
    let d = use_case_diagram(&mut h, &made["Services"], "Lending");
    place(&mut h, &d, &goal, 600, 400);
    shown(&mut h, &d, &goal);
    Offered { h, made, goal, d }
}

fn offered(theme: ThemeKind, subjects: &[&str]) -> Offered {
    offered_in(theme, SIZE, subjects)
}

fn use_case_diagram(h: &mut Window, of: &str, name: &str) -> String {
    run(h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": of, "name": name }))
}

fn shown(h: &mut Window, d: &str, goal: &str) {
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    open(h, d);
    select(h, &[goal]);
}

fn subjects(h: &Window, goal: &str) -> Vec<String> {
    let st = doc(h);
    u::use_cases::subjects(st, object(st, goal)).into_iter().map(|s| st.uuid(s).unwrap().to_string()).collect()
}

fn in_properties(h: &Window) -> Vec<String> {
    let row = |id: &String| id.strip_prefix(SUBJECT).is_some_and(|rest| rest.len() == 37 && rest.starts_with('.'));
    ids(h).iter().filter(|id| row(id)).map(|id| said(h, id).unwrap().0).collect()
}

fn bare(system: &str) -> &str {
    system.rsplit_once(" · ").unwrap().0
}

fn listed(h: &Window) -> Vec<String> {
    rows_under(h, ROW).into_iter().map(|(_, said)| said).collect()
}

fn reached(h: &Window) -> Option<String> {
    reached_in(h, SEARCH, ROW)
}

fn press_row(h: &mut Window, list: &str, said: &str) {
    let rows = rows_under(h, list);
    let row = rows.iter().find(|(_, row)| row == said).unwrap_or_else(|| panic!("no {said}: {rows:?}")).0.clone();
    press(h, &row);
}

fn remove(subject: &str) -> String {
    format!("{SUBJECT}.{subject}.remove")
}

fn owner_of(h: &Window, goal: &str) -> String {
    let st = doc(h);
    st.uuid(st.container(object(st, goal)).unwrap().unwrap().0).unwrap().to_string()
}

fn associated(st: &mut Store, services: &str, goals: [&str; 2]) {
    let a = st.create(u::ASSOCIATION).unwrap();
    let services = object(st, services);
    st.push(services, u::package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
    for goal in goals {
        let (goal, end) = (object(st, goal), st.create(u::PROPERTY).unwrap());
        st.set(end, u::typed_element::TYPE, Value::Ref(goal)).unwrap();
        st.push(a, u::association::MEMBER_END, Value::Ref(end)).unwrap();
        st.push(a, u::association::OWNED_END, Value::Ref(end)).unwrap();
    }
}

#[test]
fn the_plus_lists_every_system_and_adds_the_one_chosen_in_one_step() {
    in_both_appearances(|theme| {
        for way in ["a click", "Enter"] {
            let at = format!("{theme:?}, {way}");
            let Offered { mut h, made, goal, d } = offered(theme, &["Desk"]);
            let (rows, label, figures) = (rows_now(&h), undo_label(&h), read(&mut h, &d));
            assert_eq!(in_properties(&h), ["Desk · Class · Commerce platform › Services"], "{at}");
            assert_eq!(said(&h, ADD).unwrap().0, "Add subject", "{at}");
            if way == "a click" {
                press(&mut h, ADD);
            } else {
                focus(&mut h, OWNER);
                tap(&mut h, Key::Tab);
                assert!(has_keyboard(&h, ADD) && outlined(&h, ADD), "{at}: {:?}", keyboard(&h));
                tap(&mut h, Key::Enter);
            }
            for text in ["Choose a system", "Select a class or component that offers Reserve a book.", "Find a system"] {
                assert!(painted_has(&h, text), "{at}: {text} in {:?}", painted(&h));
            }
            let already = format!("{} · a subject already", bare(DESK));
            assert_eq!(listed(&h), [ROOMS, DRAWER, LOAN, KIOSK, SHOP, &already], "{at}");
            assert_eq!((cut_short(&h), unnamed(&h)), (Vec::new(), Vec::new()), "{at}");
            assert!(has_keyboard(&h, SEARCH), "{at}");
            as_before(&h, &rows, &label, &at);
            if way == "a click" {
                press_row(&mut h, ROW, KIOSK);
            } else {
                typed(&mut h, "services kiosk");
                assert_eq!(reached(&h).as_deref(), Some(KIOSK), "{at}");
                tap(&mut h, Key::Enter);
            }
            assert!(!there(&h, SEARCH) && has_keyboard(&h, ADD), "{at}: {:?}", keyboard(&h));
            let both = [made["Desk"].clone(), made["Kiosk"].clone()];
            assert_eq!((subjects(&h, &goal), owner_of(&h, &goal)), (both.to_vec(), made["Services"].clone()), "{at}");
            assert_eq!(in_properties(&h)[1], "Kiosk · Component · Commerce platform › Services", "{at}");
            assert_eq!((undo_label(&h).as_deref(), &h.state().panels.notice), (Some("Add subject"), &None), "{at}");
            assert!(painted_has(&h, "Subjects · 2") && read(&mut h, &d) == figures, "{at}: the figures stay");
            undo(&mut h);
            as_before(&h, &rows, &label, &format!("{at}, undone"));
            redo(&mut h);
            assert_eq!((subjects(&h, &goal), subjects(&reopened(&h), &goal)), (both.to_vec(), both.to_vec()), "{at}: redone and opened again");
        }
    });
}

#[test]
fn leaving_the_list_of_systems_changes_nothing_and_gives_the_keyboard_back() {
    in_both_appearances(|theme| {
        for way in ["Escape", "a click beside it"] {
            let at = format!("{theme:?}, {way}");
            let Offered { mut h, .. } = offered(theme, &["Desk"]);
            let (rows, label, was) = (rows_now(&h), undo_label(&h), selected(&h));
            focus(&mut h, ADD);
            tap(&mut h, Key::Enter);
            typed(&mut h, "kiosk");
            if way == "Escape" {
                tap(&mut h, Key::Escape);
            } else {
                let beside = rect_of(&h, "workspace.canvas").left_top() + vec2(30.0, 30.0);
                click(&mut h, beside);
            }
            h.run_steps(3);
            assert!(!there(&h, SEARCH) && has_keyboard(&h, ADD), "{at}: {:?}", keyboard(&h));
            as_before(&h, &rows, &label, &at);
            assert_eq!(selected(&h), was, "{at}: the use case stays selected");
        }
    });
}

#[test]
fn a_system_that_cannot_be_a_subject_stands_last_with_the_reason_and_is_not_taken() {
    in_both_appearances(|theme| {
        let Offered { h: mut plain, made, goal, d } = offered(theme, &["Kiosk"]);
        let renew = added_goal(&mut plain, &made["Services"], "Renew a loan");
        for subject in ["Shop.Desk", "Loan"] {
            run(&mut plain, "uml.use-case.subject.add", json!({ "use_case": renew, "subject": made[subject] }));
        }
        let mut h = with_store(&plain, theme, SIZE, |st| associated(st, &made["Services"], [&goal, &renew]));
        shown(&mut h, &d, &goal);
        let (rows, label) = (rows_now(&h), undo_label(&h));
        press(&mut h, ADD);
        let refused = [(LOAN, "offers an associated use case"), (KIOSK, "a subject already"), (SHOP, "offers an associated use case")];
        let refused = refused.map(|(system, why)| format!("{} · {why}", bare(system)));
        let all: Vec<String> = [ROOMS, DESK, DRAWER].map(String::from).into_iter().chain(refused.clone()).collect();
        assert_eq!((listed(&h), cut_short(&h)), (all, Vec::new()), "{theme:?}");
        for why in &refused {
            press_row(&mut h, ROW, why);
            assert!(there(&h, SEARCH), "{theme:?}: {why} by a click");
        }
        let last = Some(refused[2].clone());
        assert!(
            (0..6).any(|_| {
                tap(&mut h, Key::ArrowDown);
                reached(&h) == last
            }),
            "{theme:?}: {:?}",
            reached(&h)
        );
        tap(&mut h, Key::Enter);
        assert!(there(&h, SEARCH), "{theme:?}: by Enter");
        as_before(&h, &rows, &label, &format!("{theme:?}"));

        let mut h = with_store(&plain, theme, SIZE, |st| associated(st, &made["Services"], [&renew, &renew]));
        shown(&mut h, &d, &renew);
        press(&mut h, ADD);
        let itself = listed(&h).iter().filter(|row| row.ends_with(" · the use case is associated with itself")).count();
        assert_eq!(itself, 4, "{theme:?}: {:?}", listed(&h));
    });
}

#[test]
fn the_list_of_systems_is_true_whatever_an_agent_does_meanwhile() {
    in_both_appearances(|theme| {
        let Offered { mut h, made, goal, .. } = offered(theme, &[]);
        press(&mut h, ADD);
        assert_eq!(listed(&h), [ROOMS, DESK, DRAWER, LOAN, KIOSK, SHOP], "{theme:?}");
        typed(&mut h, "kiosk");
        assert_eq!(reached(&h).as_deref(), Some(KIOSK), "{theme:?}");
        agent(&mut h, "uml.component.rename", json!({ "component": made["Kiosk"], "name": "Self-service kiosk" }));
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": goal, "name": "Reserve" }));
        assert_eq!(reached(&h).as_deref(), Some("Commerce platform › Services › Self-service kiosk · Component"), "{theme:?}");
        assert!(painted_has(&h, "Select a class or component that offers Reserve."), "{theme:?}");
        agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": made["Kiosk"] }));
        let (rows, label) = (rows_now(&h), undo_label(&h));
        assert_eq!(listed(&h), ["Commerce platform › Services › Self-service kiosk · a subject already"], "{theme:?}");
        tap(&mut h, Key::Enter);
        assert!(there(&h, SEARCH), "{theme:?}: not twice");
        as_before(&h, &rows, &label, &format!("{theme:?}"));
        agent(&mut h, "element.remove", json!({ "ids": [made["Kiosk"]] }));
        assert_eq!(listed(&h), Vec::<String>::new(), "{theme:?}");
        agent(&mut h, "element.remove", json!({ "ids": [goal] }));
        assert!(!there(&h, SEARCH), "{theme:?}");
        assert_eq!(notice(&h).as_deref(), Some("The use case was removed, so no subject was added."), "{theme:?}");
    });
}

#[test]
fn a_subject_is_removed_alone_in_one_step() {
    in_both_appearances(|theme| {
        for way in ["a click", "Enter"] {
            let at = format!("{theme:?}, {way}");
            let Offered { mut h, made, goal, d } = offered(theme, &["Desk", "Shop.Desk", "Kiosk"]);
            run(&mut h, "uml.use-case.move", json!({ "use_case": goal, "owner": made["Kiosk"] }));
            place(&mut h, &d, &made["Desk"], 20, 20);
            select(&mut h, &[&goal]);
            let figures = read(&mut h, &d);
            for (subject, left) in [("Shop.Desk", vec!["Desk", "Kiosk"]), ("Kiosk", vec!["Desk"]), ("Desk", vec![])] {
                let at = format!("{at}: {subject}");
                let (rows, label) = (rows_now(&h), undo_label(&h));
                let button = remove(&made[subject]);
                assert_eq!(said(&h, &button).unwrap().0, "Remove subject", "{at}");
                if way == "a click" {
                    press(&mut h, &button);
                } else {
                    focus(&mut h, &format!("{SUBJECT}.{}", made[subject]));
                    tap(&mut h, Key::Tab);
                    assert!(has_keyboard(&h, &button) && outlined(&h, &button), "{at}: {:?}", keyboard(&h));
                    tap(&mut h, Key::Enter);
                }
                let left: Vec<String> = left.into_iter().map(|name| made[name].clone()).collect();
                assert_eq!((subjects(&h, &goal), owner_of(&h, &goal)), (left.clone(), made["Kiosk"].clone()), "{at}");
                assert_eq!((undo_label(&h).as_deref(), &h.state().panels.notice), (Some("Remove subject"), &None), "{at}");
                assert!(!there(&h, CLOSE) && read(&mut h, &d) == figures, "{at}: no question, and the figures stay");
                undo(&mut h);
                as_before(&h, &rows, &label, &format!("{at}, undone"));
                redo(&mut h);
                assert_eq!((subjects(&h, &goal), subjects(&reopened(&h), &goal)), (left.clone(), left), "{at}: redone and opened again");
            }
            assert!(painted(&h).iter().any(|t| t.replace('\n', " ") == NONE) && painted_has(&h, "Subjects · 0"), "{at}: {:?}", painted(&h));
        }
    });
}

struct Drawn {
    h: Window,
    made: Made,
    goal: String,
    diagrams: [String; 4],
    figures: Vec<String>,
}

fn drawn(theme: ThemeKind, size: egui::Vec2) -> Drawn {
    let Offered { mut h, made, goal, d: outside } = offered_in(theme, size, &["Desk", "Kiosk"]);
    place(&mut h, &outside, &made["Desk"], 20, 20);
    let mut figures = Vec::new();
    let inside = [("Services", "At the desk"), ("Shop", "At the desk"), ("Services", "At home")].map(|(of, name)| {
        let d = use_case_diagram(&mut h, &made[of], name);
        place(&mut h, &d, &made["Desk"], 1000, 1000);
        figures.push(place(&mut h, &d, &goal, 1100, 1100));
        d
    });
    let [first, second, third] = inside;
    shown(&mut h, &outside, &goal);
    Drawn { h, made, goal, diagrams: [first, second, third, outside], figures }
}

fn out(node: &str) -> Json {
    json!({ "nodes": [node], "dx": -900, "dy": -900 })
}

const ROWS: [&str; 3] =
    ["At home · Commerce platform › Services", "At the desk · Commerce platform › Services", "At the desk · Commerce platform › Shop"];

fn shows(h: &Window, d: &str) -> bool {
    h.state().canvas.active == Some(id(d))
}

#[test]
fn a_subject_that_diagrams_draw_the_goal_in_stays_and_the_dialog_leads_to_each() {
    in_both_appearances(|theme| {
        for way in ["a click", "Enter"] {
            let at = format!("{theme:?}, {way}");
            for (nth, which) in [2, 0, 1].into_iter().enumerate() {
                let at = format!("{at}: {}", ROWS[nth]);
                let Drawn { mut h, made, goal, diagrams, figures } = drawn(theme, SIZE);
                shown(&mut h, &diagrams[which], &goal);
                h.state_mut().canvas.pan = vec2(4000.0, 4000.0);
                h.run();
                shown(&mut h, &diagrams[3], &goal);
                let (rows, label) = (rows_now(&h), undo_label(&h));
                let button = remove(&made["Desk"]);
                focus(&mut h, &button);
                tap(&mut h, Key::Enter);
                assert!(has_keyboard(&h, DEPICTED), "{at}: {:?}", keyboard(&h));
                assert_eq!(said(&h, SAID).unwrap().0, "Reserve a book is drawn inside Desk on 3 diagrams.", "{at}");
                let how = "Move the use case out of the boundary there, or remove it from the diagram. Then remove the subject. Nothing was changed.";
                assert_eq!(said(&h, HOW).unwrap().0, how, "{at}");
                assert!(painted_has(&h, "This subject cannot be removed yet"), "{at}");
                assert_eq!(rows_under(&h, DIAGRAM).into_iter().map(|(_, said)| said).collect::<Vec<_>>(), ROWS, "{at}");
                assert_eq!((cut_short(&h), unnamed(&h)), (Vec::new(), Vec::new()), "{at}");
                as_before(&h, &rows, &label, &at);
                if way == "a click" {
                    press_row(&mut h, DIAGRAM, ROWS[nth]);
                } else {
                    (0..nth).for_each(|_| tap(&mut h, Key::ArrowDown));
                    tap(&mut h, Key::Enter);
                }
                h.run_steps(30);
                assert!(!there(&h, CLOSE) && shows(&h, &diagrams[which]), "{at}");
                assert_eq!((selected(&h), h.state().canvas.focused, keyboard(&h)), (vec![goal.clone()], true, None), "{at}");
                let (figure, canvas) = (rect_of(&h, &format!("workspace.canvas.node.{}", figures[which])), rect_of(&h, "workspace.canvas"));
                assert!(canvas.contains_rect(figure), "{at}: {figure:?} in {canvas:?}");
                as_before(&h, &rows, &label, &at);
                assert!(in_properties(&h).len() == 2, "{at}: Properties shows the use case");
            }
        }
    });
}

#[test]
fn closing_the_dialog_changes_nothing_and_gives_the_keyboard_back() {
    in_both_appearances(|theme| {
        for way in ["Escape", "Close", "Enter on Close"] {
            let at = format!("{theme:?}, {way}");
            let Drawn { mut h, made, diagrams, .. } = drawn(theme, SIZE);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            let button = remove(&made["Desk"]);
            focus(&mut h, &button);
            tap(&mut h, Key::Enter);
            match way {
                "Escape" => tap(&mut h, Key::Escape),
                "Close" => press(&mut h, CLOSE),
                _ => {
                    tap(&mut h, Key::Tab);
                    assert!(has_keyboard(&h, CLOSE) && outlined(&h, CLOSE), "{at}");
                    tap(&mut h, Key::Enter);
                }
            }
            h.run_steps(3);
            assert!(!there(&h, CLOSE) && has_keyboard(&h, &button), "{at}: {:?}", keyboard(&h));
            assert!(shows(&h, &diagrams[3]), "{at}");
            as_before(&h, &rows, &label, &at);
        }
    });
}

#[test]
fn once_the_goal_is_out_of_the_boundary_everywhere_the_subject_goes() {
    in_both_appearances(|theme| {
        let Drawn { mut h, made, goal, diagrams, figures } = drawn(theme, SIZE);
        let button = remove(&made["Desk"]);
        let count = |h: &Window| rows_under(h, DIAGRAM).len();
        run(&mut h, "diagram.move", out(&figures[0]));
        select(&mut h, &[&goal]);
        press(&mut h, &button);
        assert_eq!(count(&h), 2, "{theme:?}: one moved out");
        tap(&mut h, Key::Escape);
        rest(&mut h);
        run(&mut h, "diagram.unplace", json!({ "nodes": [figures[1]] }));
        select(&mut h, &[&goal]);
        press(&mut h, &button);
        assert_eq!((count(&h), said(&h, SAID).unwrap().0.as_str()), (1, "Reserve a book is drawn inside Desk on 1 diagram."), "{theme:?}");
        assert_eq!(rows_under(&h, DIAGRAM)[0].1, ROWS[0], "{theme:?}");
        tap(&mut h, Key::Enter);
        h.run_steps(30);
        assert!(shows(&h, &diagrams[2]), "{theme:?}");
        tap(&mut h, Key::Delete);
        assert!(read(&mut h, &diagrams[2]).len() == 1, "{theme:?}: Delete takes the figure off the diagram");
        select(&mut h, &[&goal]);
        press(&mut h, &button);
        assert!(!there(&h, CLOSE), "{theme:?}");
        assert_eq!(subjects(&h, &goal), [made["Kiosk"].clone()], "{theme:?}");
        undo(&mut h);
        undo(&mut h);
        select(&mut h, &[&goal]);
        press(&mut h, &button);
        assert_eq!(count(&h), 1, "{theme:?}: undone, it is inside again");
    });
}

#[test]
fn the_innermost_boundary_decides_which_subject_stays() {
    let Offered { mut h, made, goal, d } = offered(ThemeKind::Light, &["Desk", "Kiosk"]);
    let desk = place(&mut h, &d, &made["Desk"], 400, 200);
    let kiosk = place(&mut h, &d, &made["Kiosk"], 560, 360);
    for (node, width, height) in [(&desk, 700, 600), (&kiosk, 300, 260)] {
        run(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": height }));
    }
    select(&mut h, &[&goal]);
    press(&mut h, &remove(&made["Kiosk"]));
    assert_eq!(said(&h, SAID).unwrap().0, "Reserve a book is drawn inside Kiosk on 1 diagram.");
    tap(&mut h, Key::Escape);
    press(&mut h, &remove(&made["Desk"]));
    assert!(!there(&h, CLOSE), "it stands in Kiosk, not in Desk around it");
    assert_eq!(subjects(&h, &goal), [made["Kiosk"].clone()]);
}

#[test]
fn the_dialog_is_true_whatever_an_agent_does_meanwhile() {
    in_both_appearances(|theme| {
        for end in ["the last is moved out", "the use case goes", "the system goes", "the subject goes"] {
            let at = format!("{theme:?}, {end}");
            let Drawn { mut h, made, goal, diagrams, figures } = drawn(theme, SIZE);
            press(&mut h, &remove(&made["Desk"]));
            agent(&mut h, "uml.use-case.rename", json!({ "use_case": goal, "name": "Reserve" }));
            agent(&mut h, "uml.class.rename", json!({ "class": made["Desk"], "name": "Counter" }));
            agent(&mut h, "diagram.rename", json!({ "diagram": diagrams[2], "name": "Zoo" }));
            agent(&mut h, "diagram.remove", json!({ "diagram": diagrams[1] }));
            assert_eq!(said(&h, SAID).unwrap().0, "Reserve is drawn inside Counter on 2 diagrams.", "{at}");
            let now: Vec<String> = rows_under(&h, DIAGRAM).into_iter().map(|(_, said)| said).collect();
            assert_eq!(now, ["At the desk · Commerce platform › Services", "Zoo · Commerce platform › Services"], "{at}");
            match end {
                "the last is moved out" => [0, 2].into_iter().for_each(|n| {
                    agent(&mut h, "diagram.move", out(&figures[n]));
                }),
                "the use case goes" => drop(agent(&mut h, "element.remove", json!({ "ids": [goal] }))),
                "the system goes" => drop(agent(&mut h, "element.remove", json!({ "ids": [made["Desk"]] }))),
                _ => {
                    let out = |n: usize| json!({ "command": "diagram.move", "params": out(&figures[n]) });
                    let unlinked = json!({ "command": "uml.use-case.subject.remove", "params": { "use_case": goal, "subject": made["Desk"] } });
                    let steps = json!({ "label": "Unlink", "steps": [out(0), out(2), unlinked] });
                    archforge_ui_egui::control::answer(h.state_mut(), "engine.batch", &steps).unwrap();
                    h.run();
                }
            }
            h.run_steps(3);
            assert!(!there(&h, CLOSE), "{at}");
            assert_eq!(notice(&h).as_deref(), Some("No diagram draws the use case inside that system any more. Nothing was changed."), "{at}");
        }
    });
}

#[test]
fn a_subject_shown_on_no_diagram_or_on_another_one_is_listed_with_its_kind_and_its_path() {
    in_both_appearances(|theme| {
        let Offered { mut h, made, goal, .. } = offered(theme, &["Shop.Desk", "Drawer", "Kiosk"]);
        let other = use_case_diagram(&mut h, &made["Shop"], "Selling");
        place(&mut h, &other, &made["Kiosk"], 20, 20);
        select(&mut h, &[&goal]);
        let listed = [
            "Desk · Class · Commerce platform › Shop",
            "Drawer · Class · Commerce platform › Services › Desk",
            "Kiosk · Component · Commerce platform › Services",
        ];
        assert_eq!(in_properties(&h), listed, "{theme:?}");
        for subject in ["Shop.Desk", "Drawer", "Kiosk"] {
            let at = rect_of(&h, &format!("{SUBJECT}.{}", made[subject]));
            let drawn: Vec<String> = texts_in(&h, at).into_iter().map(|(t, _)| t).collect();
            let (name, kind) = (subject.rsplit('.').next().unwrap(), if subject == "Kiosk" { "Component" } else { "Class" });
            assert!(drawn.len() == 3 && drawn.iter().any(|t| t == name) && drawn.iter().any(|t| t == kind), "{theme:?}: {drawn:?}");
            press(&mut h, &format!("{SUBJECT}.{}", made[subject]));
            assert_eq!(selected(&h), [made[subject].clone()], "{theme:?}");
            select(&mut h, &[&goal]);
        }
    });
}

#[test]
fn an_older_version_and_a_hold_show_the_subjects_and_change_none() {
    in_both_appearances(|theme| {
        let Offered { mut h, made, goal, .. } = offered(theme, &["Desk", "Kiosk"]);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let earlier = rows_now(&h);
        let still = |h: &mut Window, when: &str| {
            let at = format!("{theme:?}, {when}");
            let before = rows_now(h);
            assert_eq!(in_properties(h).len(), 2, "{at}");
            for button in [ADD.to_string(), remove(&made["Kiosk"])] {
                press(h, &button);
                focus(h, &button);
                tap(h, Key::Enter);
                h.run_steps(3);
                assert!(!there(h, SEARCH) && !there(h, CLOSE), "{at}: {button}");
            }
            assert_eq!((rows_now(h) == before, subjects(h, &goal).len()), (true, 2), "{at}");
        };
        press(&mut h, ADD);
        assert!(there(&h, SEARCH), "{theme:?}");
        tap(&mut h, Key::Escape);
        begin_hold(&mut h, "a version not read");
        still(&mut h, "held");
        end_hold(&mut h, &host, "a version not read");
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}");
        h.state_mut().explorer.expanded.insert(id(&made["Services"]));
        select(&mut h, &[&goal]);
        h.run_steps(3);
        still(&mut h, "older");
        let kiosk = format!("{SUBJECT}.{}", made["Kiosk"]);
        press(&mut h, &kiosk);
        h.run_steps(3);
        assert_eq!(selected(&h), [made["Kiosk"].clone()], "{theme:?}: a row leads to its system in an older version");
    });
}

#[test]
fn a_dialog_open_when_a_hold_begins_goes_with_nothing_changed() {
    for depicted in [true, false] {
        let Drawn { mut h, made, goal, .. } = drawn(ThemeKind::Light, SIZE);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        press(&mut h, &if depicted { remove(&made["Desk"]) } else { ADD.to_string() });
        let before = rows_now(&h);
        assert!(h.state_mut().view_version("c1").is_err() || h.state().is_held(), "depicted {depicted}");
        h.run_steps(3);
        assert_eq!((rows_now(&h) == before, subjects(&h, &goal).len()), (true, 2), "depicted {depicted}");
    }
}

fn long(name: &str) -> String {
    let mut long =
        format!("{name} of the self-service kiosk for lending, returning and renewing the books of every branch of the city library of the north");
    while long.chars().count() < 128 {
        long.push('!');
    }
    long.chars().take(128).collect()
}

#[test]
fn long_names_keep_to_the_panel_and_to_the_dialogs_in_a_small_window() {
    in_both_appearances(|theme| {
        for size in [SIZE, vec2(640.0, 400.0)] {
            let at = format!("{theme:?}, {size:?}");
            let Drawn { mut h, made, goal, diagrams, .. } = drawn(theme, SMALL);
            let (desk, reserve) = (long("Desk"), long("Reserve"));
            run(&mut h, "uml.class.rename", json!({ "class": made["Desk"], "name": desk }));
            run(&mut h, "uml.package.rename", json!({ "package": made["Shop"], "name": long("Shop") }));
            run(&mut h, "uml.use-case.rename", json!({ "use_case": goal, "name": reserve }));
            run(&mut h, "diagram.rename", json!({ "diagram": diagrams[1], "name": long("At the desk") }));
            select(&mut h, &[&goal]);
            let (subject, button) = (format!("{SUBJECT}.{}", made["Desk"]), remove(&made["Desk"]));
            reached_in_properties(&mut h, &button);
            let (row, cross) = (rect_of(&h, &subject), rect_of(&h, &button));
            assert!(row.right() <= cross.left() && cross.right() <= rect_of(&h, OWNER).right() + 1.0, "{at}: {row:?} {cross:?}");
            let whole = hovered(&mut h, row.center());
            assert!(whole.iter().any(|t| t.replace('\n', " ").contains(&desk)), "{at}: {whole:?}");
            press(&mut h, &button);
            h.set_size(size);
            h.run_steps(4);
            let window = Rect::from_min_size(egui::Pos2::ZERO, size);
            let rows = rows_under(&h, DIAGRAM);
            assert!(rows.len() >= 2, "{at}: {rows:?}");
            let parts = [SAID, DEPICTED, HOW, CLOSE].map(|id| rect_of(&h, id));
            assert!(parts.iter().all(|part| window.contains_rect(*part)), "{at}: {parts:?}");
            assert!(parts.windows(2).all(|two| two[0].bottom() <= two[1].top() + 0.5), "{at}: {parts:?}");
            let said = said(&h, SAID).unwrap().0;
            assert!(said.contains(&desk) && said.contains(&reserve), "{at}: whole for a screen reader");
            tap(&mut h, Key::Escape);
            h.set_size(SMALL);
            h.run_steps(4);
            reached_in_properties(&mut h, ADD);
            press(&mut h, ADD);
            h.set_size(size);
            h.run_steps(4);
            assert!(window.contains_rect(rect_of(&h, SEARCH)) && !listed(&h).is_empty(), "{at}");
        }
    });
}

#[test]
fn two_hundred_subjects_are_all_listed_and_the_last_is_removed() {
    let Offered { mut h, made, goal, .. } = offered(ThemeKind::Light, &[]);
    let systems: Vec<String> =
        (0..200).map(|n| run(&mut h, "uml.class.add", json!({ "package": made["Rooms"], "name": format!("Room {n:03}") }))).collect();
    for system in &systems {
        run(&mut h, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": system }));
    }
    select(&mut h, &[&goal]);
    assert!(painted_has(&h, "Subjects · 200"));
    let last = remove(&systems[199]);
    let at = reached_in_properties(&mut h, &last);
    click(&mut h, at);
    assert_eq!(subjects(&h, &goal), systems[..199]);
    assert!(painted_has(&h, "Subjects · 199"));
    reached_in_properties(&mut h, ADD);
    press(&mut h, ADD);
    typed(&mut h, "room 199");
    tap(&mut h, Key::Enter);
    assert_eq!(subjects(&h, &goal), systems);
}

#[test]
fn the_subjects_are_whole_in_every_language_and_in_a_small_window() {
    for size in [SIZE, vec2(640.0, 400.0)] {
        for lang in archforge_ui_egui::i18n::LANGUAGES {
            let at = format!("{}, {size:?}", lang.code);
            let Drawn { mut h, made, goal, .. } = drawn(ThemeKind::Light, SMALL);
            let sized = |h: &mut Window, size| {
                h.set_size(size);
                h.run_steps(4);
            };
            with_japanese_and_chinese(&mut h);
            h.state_mut().state.language = lang.code.into();
            select(&mut h, &[&goal]);
            sized(&mut h, size);
            let before = cut_short(&h);
            sized(&mut h, SMALL);
            reached_in_properties(&mut h, &remove(&made["Desk"]));
            for (id, english) in [(ADD.to_string(), "Add subject"), (remove(&made["Desk"]), "Remove subject")] {
                assert_eq!(lang.code == "en", said(&h, &id).unwrap().0 == english, "{at}: {english}");
            }
            press(&mut h, &remove(&made["Desk"]));
            sized(&mut h, size);
            assert_eq!((cut_short(&h), unnamed(&h)), (before.clone(), Vec::new()), "{at}");
            let window = Rect::from_min_size(egui::Pos2::ZERO, size);
            assert!([SAID, DEPICTED, HOW, CLOSE].into_iter().all(|id| window.contains_rect(rect_of(&h, id))), "{at}");
            let words: BTreeSet<String> = [SAID, HOW].map(|id| said(&h, id).unwrap().0).into();
            for english in ["is drawn inside", "Nothing was changed", "This subject cannot be removed yet"] {
                let there = words.iter().any(|said| said.contains(english)) || painted_has(&h, english);
                assert_eq!(lang.code == "en", there, "{at}: {english}");
            }
            tap(&mut h, Key::Escape);
            sized(&mut h, SMALL);
            reached_in_properties(&mut h, ADD);
            press(&mut h, ADD);
            sized(&mut h, size);
            assert_eq!((cut_short(&h), unnamed(&h)), (before, Vec::new()), "{at}");
            assert_eq!(lang.code == "en", listed(&h).iter().any(|row| row.ends_with("a subject already")), "{at}: {:?}", listed(&h));
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_subject_that_stays_is_said_in_every_language() {
    let Offered { h, .. } = offered(ThemeKind::Light, &[]);
    let depicted = |names: &[&str], omitted| {
        let diagrams = names.iter().map(ToString::to_string).collect();
        Reason::SubjectDepicted(Box::new(SubjectDepicted { goal: "Lend".into(), subject: "Kiosk".into(), diagrams, omitted }))
    };
    let reasons = [depicted(&["At home"], 0), depicted(&["At home", "At work"], 0), depicted(&["At home", "At work"], 1), depicted(&["At home"], 7)];
    let mut english = Vec::new();
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        archforge_ui_egui::i18n::set_language(lang.code);
        let said: Vec<String> = reasons.iter().map(|r| archforge_shell_api::panels::said(notation_uis(h.state()), r).expect("said")).collect();
        assert_eq!(said.iter().collect::<BTreeSet<_>>().len(), reasons.len(), "{}: {said:?}", lang.code);
        assert!(said.iter().all(|s| ["Lend", "Kiosk", "At home"].iter().all(|name| s.contains(name)) && !s.contains('{')), "{}: {said:?}", lang.code);
        assert!(said[2].contains('1') && said[3].contains('7'), "{}: {said:?}", lang.code);
        if lang.code == "en" {
            let end = "Move it out of the boundary there or remove it from the diagram first.";
            assert_eq!(said[0], format!("Lend is drawn inside Kiosk on At home. {end}"));
            assert_eq!(said[2], format!("Lend is drawn inside Kiosk on At home, At work and 1 other diagram. {end}"));
            english = said;
        } else {
            assert!(said.iter().zip(&english).all(|(own, en)| own != en), "{}: {said:?}", lang.code);
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_row_in_models_still_leads_to_the_use_case_whose_subjects_change() {
    let Offered { mut h, made, goal, .. } = offered(ThemeKind::Light, &["Desk"]);
    h.state_mut().explorer.expanded.insert(id(&made["Services"]));
    select(&mut h, &[]);
    press(&mut h, &row(&goal));
    press(&mut h, &remove(&made["Desk"]));
    assert_eq!(subjects(&h, &goal), Vec::<String>::new());
    assert_eq!(selected(&h), [goal], "it stays selected");
}
