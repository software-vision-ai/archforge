use super::actor_figures::{
    Actors, RENAME, Window, drawing, empty, ends, figures, linked, node_id, note, open, place, read, selected, structure, undo_label,
};
use super::actors::{agent, hold_down, let_go, row};
use super::toolbars::press;
use super::use_case_contexts::{click_holding, run, select, tap, typed, undo};
use super::*;
use archforge_shell_api::state::Panel;
use archforge_ui_egui::actions;
use archforge_ui_egui::testing::{ask_restore, clear_to_leave, menu_row, open_menu as open_title, open_new_diagram};
use egui::{Key, Modifiers};
use serde_json::json;

const SELECT_ALL: &str = "edit.select-all";
const FILTER: &str = "workspace.explorer.filter";
const NAME_IN_MODELS: &str = "workspace.explorer.rename";

struct Drawn {
    a: Actors,
    figure: String,
    note: String,
    link: String,
}

fn drawn() -> Drawn {
    let (mut a, [figure, _]) = figures(ThemeKind::Light);
    let the_note = note(&mut a.h, &a.lending, (560, 420));
    let link = linked(&mut a.h, &a.lending, [&the_note, &figure]);
    open(&mut a.h, &a.lending.clone());
    Drawn { a, figure, note: the_note, link }
}

fn canvas_click(h: &mut Window) {
    let at = empty(h);
    click(h, at);
}

fn bounds(h: &Window, node: &str) -> (f64, f64) {
    let b = node_bounds(h, node);
    (b.x, b.y)
}

fn asks(h: &Window) -> bool {
    has_id(h, "workspace.explorer.delete.cancel")
}

#[test]
fn the_arrows_move_what_the_diagram_shows_selected_after_a_click_in_models() {
    for what in ["note", "link", "hidden actor"] {
        for beside in [false, true] {
            let Drawn { a: Actors { mut h, made, member, .. }, figure, note, link } = drawn();
            canvas_click(&mut h);
            if beside {
                beside_the_rows(&mut h);
            } else {
                press(&mut h, &row(&made["Loan"]));
            }
            let (id, moved) = match what {
                "note" => (&note, Some(&note)),
                "link" => (&link, None),
                _ => {
                    h.state_mut().explorer.filter = "Loan".into();
                    h.run_steps(2);
                    (&member, Some(&figure))
                }
            };
            select(&mut h, &[id]);
            let was = [bounds(&h, &note), bounds(&h, &figure)];
            tap(&mut h, Key::ArrowDown);
            key(&mut h, Key::ArrowRight, Modifiers::SHIFT);
            for (node, was) in [&note, &figure].into_iter().zip(was) {
                let by = if moved == Some(node) { (10.0, 1.0) } else { (0.0, 0.0) };
                assert_eq!(bounds(&h, node), (was.0 + by.0, was.1 + by.1), "{what}, beside the rows: {beside}");
            }
            assert_eq!(selected(&h), std::slice::from_ref(id), "{what}, beside the rows: {beside}: Models selects no row of its own");
            tap(&mut h, Key::Home);
            tap(&mut h, Key::End);
            assert_eq!(selected(&h), std::slice::from_ref(id), "{what}: nor by Home and End");
        }
    }
}

#[test]
fn a_row_of_models_keeps_the_arrows_and_enter() {
    let Drawn { a: Actors { mut h, member, .. }, figure, .. } = drawn();
    canvas_click(&mut h);
    press(&mut h, &row(&member));
    let was = bounds(&h, &figure);
    tap(&mut h, Key::Enter);
    assert!(has_id(&h, NAME_IN_MODELS) && !has_id(&h, RENAME));
    tap(&mut h, Key::Escape);
    tap(&mut h, Key::ArrowDown);
    assert!(bounds(&h, &figure) == was && selected(&h) != [member.clone()] && selected(&h).len() == 1);
    beside_the_rows(&mut h);
    assert!(selected(&h).is_empty());
    tap(&mut h, Key::ArrowDown);
    assert_eq!(selected(&h).len(), 1, "with nothing selected anywhere the arrows still enter the tree");
}

#[test]
fn enter_finishes_a_drawing_after_a_click_beside_the_rows_of_models() {
    let (mut h, ..) = drawing(3);
    beside_the_rows(&mut h);
    assert_eq!(ends(&h), 3);
    tap(&mut h, Key::Enter);
    assert_eq!((ends(&h), undo_label(&h).as_deref()), (0, Some("Add n-ary association")));
}

#[test]
fn select_all_of_the_edit_menu_goes_by_what_is_selected() {
    for by_mouse in [false, true] {
        let Drawn { a: Actors { mut h, made, member, .. }, note, link, .. } = drawn();
        h.state_mut().in_window_menu = by_mouse;
        h.run();
        canvas_click(&mut h);
        for (what, id, on_canvas) in [("a note", &note, true), ("a link", &link, true), ("a row", &member, false)] {
            press(&mut h, &row(&made["Loan"]));
            if on_canvas {
                select(&mut h, &[id]);
            } else {
                press(&mut h, &row(id));
            }
            let menu = if by_mouse { "the menu opened" } else { "no menu in the window" };
            if by_mouse {
                press(&mut h, "strip.menu.edit");
            }
            assert_eq!(actions::available(h.state(), SELECT_ALL), on_canvas, "{what}, {menu}");
            if by_mouse {
                press(&mut h, "strip.menu.row.edit.select-all");
                tap(&mut h, Key::Escape);
            } else {
                key(&mut h, Key::A, Modifiers::COMMAND);
            }
            h.run_steps(2);
            assert_eq!(selected(&h).len() > 1, on_canvas, "{what}, {menu}: {:?}", selected(&h));
        }
    }
}

#[test]
fn delete_and_f2_after_the_filter_act_on_the_row_selected() {
    for from in ["row", "figure"] {
        for done in [Key::Enter, Key::Escape] {
            for pressed in [Key::Delete, Key::Backspace, Key::F2] {
                let case = format!("{from}, {done:?}, {pressed:?}");
                let Drawn { a: Actors { mut h, member, lending, .. }, figure, .. } = drawn();
                canvas_click(&mut h);
                press(&mut h, &if from == "row" { row(&member) } else { node_id(&figure) });
                press(&mut h, FILTER);
                typed(&mut h, "Member");
                tap(&mut h, done);
                assert!(has_id(&h, &row(&member)) && selected(&h) == [member.clone()], "{case}");
                tap(&mut h, pressed);
                h.run_steps(2);
                assert_eq!(read(&mut h, &lending).len(), 2, "{case}: the figure stays");
                let names = (has_id(&h, NAME_IN_MODELS), has_id(&h, RENAME));
                assert_eq!((asks(&h), names), (pressed != Key::F2, (pressed == Key::F2, false)), "{case}");
            }
        }
    }
}

#[test]
fn a_row_the_filter_hides_leaves_the_keys_to_the_diagram() {
    let Drawn { a: Actors { mut h, member, lending, .. }, .. } = drawn();
    canvas_click(&mut h);
    press(&mut h, &row(&member));
    press(&mut h, FILTER);
    typed(&mut h, "Loan");
    tap(&mut h, Key::Escape);
    assert!(!has_id(&h, &row(&member)) && selected(&h) == [member.clone()]);
    tap(&mut h, Key::Delete);
    assert_eq!((asks(&h), read(&mut h, &lending).len()), (false, 1), "off the diagram, and the actor stays");
}

#[test]
fn what_the_search_or_an_agent_selects_has_the_keys_without_a_click_on_the_canvas() {
    for after_skill in [false, true] {
        for by in ["search", "agent"] {
            for pressed in [Key::Delete, Key::ArrowDown, Key::F2] {
                for what in ["note", "actor", "actor, Models hidden"] {
                    if pressed == Key::F2 && what == "note" {
                        continue;
                    }
                    let case = format!("{what} by {by}, after a skill: {after_skill}, {pressed:?}");
                    let Drawn { a: Actors { mut h, member, lending, .. }, figure, note, .. } = drawn();
                    if what.ends_with("hidden") {
                        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
                    }
                    if after_skill {
                        let skill = run(&mut h, "skill.add", json!({ "name": "Rules", "body": "Be kind." }));
                        open(&mut h, &skill);
                        press(&mut h, &format!("workspace.tabs.{lending}"));
                    }
                    let (id, node, words) = if what == "note" { (&note, &note, "Asks first") } else { (&member, &figure, "Member") };
                    if by == "search" {
                        found(&mut h, words);
                    } else {
                        select(&mut h, &[id]);
                    }
                    assert_eq!(selected(&h), std::slice::from_ref(id), "{case}");
                    let was = bounds(&h, node);
                    tap(&mut h, pressed);
                    h.run_steps(2);
                    match pressed {
                        Key::Delete => assert_eq!((read(&mut h, &lending).len(), asks(&h)), (1, false), "{case}"),
                        Key::F2 => assert!(has_id(&h, RENAME), "{case}"),
                        _ => assert_eq!(bounds(&h, node), (was.0, was.1 + 1.0), "{case}"),
                    }
                }
            }
        }
    }
}

#[test]
fn what_only_models_shows_has_the_keys_there_once_the_search_or_an_agent_selects_it() {
    for (clicked, by) in [false, true].into_iter().flat_map(|clicked| ["search", "agent"].map(|by| (clicked, by))) {
        for pressed in [Key::Delete, Key::ArrowDown, Key::F2] {
            let case = format!("{by}, the canvas clicked before: {clicked}, {pressed:?}");
            let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
            let loan = made["Loan"].clone();
            agent(&mut h, "uml.attribute.add", json!({ "class": loan, "name": "due", "type": "" }));
            if clicked {
                canvas_click(&mut h);
            }
            if by == "search" {
                found(&mut h, "Loan");
            } else {
                select(&mut h, &[&loan]);
                h.run_steps(2);
            }
            assert_eq!(selected(&h), std::slice::from_ref(&loan), "{case}");
            tap(&mut h, pressed);
            h.run_steps(2);
            if clicked && by == "agent" {
                assert!(
                    selected(&h) == [loan.clone()] && !asks(&h) && !has_id(&h, NAME_IN_MODELS),
                    "{case}: the canvas has the keys and shows none of it"
                );
                continue;
            }
            match pressed {
                Key::Delete => assert!(asks(&h) || !has_id(&h, &row(&loan)), "{case}"),
                Key::F2 => assert!(has_id(&h, NAME_IN_MODELS), "{case}"),
                _ => assert!(selected(&h).len() == 1 && selected(&h) != [loan.clone()], "{case}"),
            }
        }
    }
}

#[test]
fn a_second_delete_after_a_figure_leaves_its_diagram_keeps_the_actor() {
    for by_agent in [false, true] {
        let Drawn { a: Actors { mut h, member, lending, returns, .. }, figure, .. } = drawn();
        let there = read(&mut h, &returns)[0]["id"].clone();
        run(&mut h, "diagram.unplace", json!({ "nodes": [there] }));
        if by_agent {
            select(&mut h, &[&member]);
        } else {
            press(&mut h, &node_id(&figure));
        }
        tap(&mut h, Key::Delete);
        tap(&mut h, Key::Delete);
        tap(&mut h, Key::Delete);
        assert_eq!((read(&mut h, &lending).len(), has_id(&h, &row(&member)), asks(&h)), (1, true, false), "by an agent: {by_agent}");
        undo(&mut h);
        assert_eq!(read(&mut h, &lending).len(), 2, "by an agent: {by_agent}: one step to undo");
    }
}

#[test]
fn the_tool_in_hand_keeps_the_keys_as_an_agent_selects_a_row() {
    let (mut h, made, _) = drawing(3);
    let unplaced = run(&mut h, "uml.class.add", json!({ "name": "Unplaced", "package": made["Services"] }));
    select(&mut h, &[&unplaced]);
    h.run_steps(2);
    assert!(clear_to_leave(h.state_mut(), None).is_err());
    tap(&mut h, Key::Enter);
    assert_eq!((ends(&h), has_id(&h, NAME_IN_MODELS)), (0, false), "Enter finishes the drawing");
}

#[test]
fn a_card_of_a_structure_diagram_found_first_takes_the_keys() {
    let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
    let d = structure(&mut h, &made["Services"], "Classes");
    let card = place(&mut h, &d, &made["Loan"], 300, 200);
    open(&mut h, &d);
    select(&mut h, &[&made["Loan"]]);
    let was = bounds(&h, &card);
    tap(&mut h, Key::ArrowRight);
    assert_eq!(bounds(&h, &card), (was.0 + 1.0, was.1));
}

fn beside_the_rows(h: &mut Window) {
    let below = egui::pos2(rect_of(h, FILTER).center().x, rect_of(h, "workspace.canvas").bottom() - 30.0);
    click(h, below);
}

fn empty_part_of_properties(h: &mut Window) {
    let canvas = rect_of(h, "workspace.canvas");
    let chosen = selected(h);
    click(h, egui::pos2(canvas.right() + 120.0, canvas.bottom() - 10.0));
    assert_eq!(selected(h), chosen, "nothing there takes the click");
}

fn found(h: &mut Window, name: &str) {
    key(h, Key::K, Modifiers::COMMAND);
    h.run_steps(2);
    typed(h, name);
    h.run_steps(3);
    tap(h, Key::Enter);
    h.run_steps(4);
}

fn acts_on_the_diagram(h: &mut Window, d: &str, nodes: &[String], pressed: Key, case: &str) {
    let places = |h: &Window| nodes.iter().map(|n| bounds(h, n)).collect::<Vec<_>>();
    let (was, there, chosen) = (places(h), read(h, d).len(), selected(h));
    tap(h, pressed);
    h.run_steps(2);
    assert!(!asks(h) && !has_id(h, NAME_IN_MODELS), "{case}: Models takes the key");
    assert_eq!(selected(h), chosen.iter().filter(|id| pressed != Key::Delete || !nodes.contains(id)).cloned().collect::<Vec<_>>(), "{case}");
    match pressed {
        Key::Delete => assert_eq!(read(h, d).len(), there - nodes.len(), "{case}: off the diagram"),
        Key::F2 => assert!(has_id(h, RENAME), "{case}: the name opens on the canvas"),
        _ => assert_eq!(places(h), was.iter().map(|(x, y)| (*x, y + 1.0)).collect::<Vec<_>>(), "{case}: moved"),
    }
}

fn acts_on_the_row(h: &mut Window, element: &str, pressed: Key, case: &str) {
    assert!(has_id(h, &row(element)) && selected(h) == [element], "{case}: its row shows");
    tap(h, pressed);
    h.run_steps(2);
    match pressed {
        Key::Delete => assert!(asks(h) || !has_id(h, &row(element)), "{case}: out of the model"),
        Key::F2 => assert!(has_id(h, NAME_IN_MODELS) && !has_id(h, RENAME), "{case}: the name opens in Models"),
        _ => assert!(selected(h).len() == 1 && selected(h) != [element], "{case}: another row"),
    }
}

fn does_nothing(h: &mut Window, pressed: Key, case: &str) {
    let now = |h: &Window| (h.state().session.as_ref().unwrap().revision(), selected(h));
    let was = now(h);
    tap(h, pressed);
    h.run_steps(2);
    assert_eq!(now(h), was, "{case}");
    assert!(!asks(h) && !has_id(h, NAME_IN_MODELS) && !has_id(h, RENAME), "{case}");
}

#[test]
fn what_select_all_takes_in_has_the_keys_after_a_click_beside_the_rows_of_models() {
    for (alone, by_mouse) in [(false, false), (false, true), (true, false), (true, true)] {
        for pressed in [Key::Delete, Key::ArrowDown] {
            let case = format!("one figure: {alone}, by the menu: {by_mouse}, {pressed:?}");
            let (Actors { mut h, lending, .. }, [figure, _]) = figures(ThemeKind::Light);
            let mut nodes = vec![figure];
            if !alone {
                nodes.push(note(&mut h, &lending, (560, 420)));
            }
            h.state_mut().in_window_menu = by_mouse;
            h.run();
            canvas_click(&mut h);
            beside_the_rows(&mut h);
            assert!(selected(&h).is_empty(), "{case}");
            if by_mouse {
                press(&mut h, "strip.menu.edit");
                press(&mut h, "strip.menu.row.edit.select-all");
            } else {
                key(&mut h, Key::A, Modifiers::COMMAND);
            }
            h.run_steps(2);
            assert_eq!(selected(&h).len(), nodes.len(), "{case}");
            acts_on_the_diagram(&mut h, &lending, &nodes, pressed, &case);
        }
    }
}

#[test]
fn several_things_selected_that_the_diagram_shows_have_the_keys_after_models_was_used() {
    for by in ["an agent", "Shift and a click"] {
        for pressed in [Key::Delete, Key::ArrowDown] {
            let case = format!("{by}, {pressed:?}");
            let Drawn { a: Actors { mut h, made, member, lending, .. }, figure, note, .. } = drawn();
            canvas_click(&mut h);
            if by == "an agent" {
                press(&mut h, &row(&made["Loan"]));
                select(&mut h, &[&member, &note]);
            } else {
                press(&mut h, &node_id(&figure));
                let on = rect_of(&h, &node_id(&note)).center();
                click_holding(&mut h, on, Modifiers::SHIFT);
                press(&mut h, FILTER);
                typed(&mut h, "Member");
                tap(&mut h, Key::Enter);
            }
            assert_eq!(selected(&h), [member, note.clone()], "{case}");
            acts_on_the_diagram(&mut h, &lending, &[figure, note], pressed, &case);
        }
    }
}

const FOLDS: [&str; 2] = ["its package's arrow", "Collapse all"];

fn fold(h: &mut Window, by: &str, package: &str) {
    if by == "Collapse all" {
        press(h, "workspace.explorer.fold-all");
    } else {
        let on = rect_of(h, &row(package));
        click(h, egui::pos2(on.left() + 26.0, on.center().y));
    }
}

#[test]
fn a_row_folded_away_keeps_its_keys_in_models() {
    for by in FOLDS {
        for pressed in [Key::Delete, Key::Backspace, Key::F2, Key::Enter, Key::ArrowDown, Key::ArrowRight] {
            let case = format!("{by}, {pressed:?}");
            let Drawn { a: Actors { mut h, made, member, lending, .. }, .. } = drawn();
            canvas_click(&mut h);
            press(&mut h, &row(&member));
            fold(&mut h, by, &made["Services"]);
            assert!(!has_id(&h, &row(&member)) && selected(&h) == [member.clone()], "{case}");
            assert!(!actions::available(h.state(), SELECT_ALL), "{case}");
            if pressed == Key::ArrowDown {
                let was = read(&mut h, &lending);
                tap(&mut h, pressed);
                assert_eq!(read(&mut h, &lending), was, "{case}: the figure stays where it is");
                assert!(selected(&h).len() == 1 && selected(&h) != [member], "{case}: a row that shows is selected");
                continue;
            }
            does_nothing(&mut h, pressed, &case);
            fold(&mut h, by, &made["Services"]);
            acts_on_the_row(&mut h, &member, Key::Delete, &format!("{case}, its row back"));
        }
    }
}

#[test]
fn a_row_folded_away_and_then_hidden_by_the_filter_leaves_the_keys_to_the_diagram() {
    for by in FOLDS {
        for pressed in [Key::Delete, Key::F2, Key::ArrowDown] {
            let case = format!("{by}, {pressed:?}");
            let Drawn { a: Actors { mut h, made, member, lending, .. }, figure, .. } = drawn();
            canvas_click(&mut h);
            press(&mut h, &row(&member));
            fold(&mut h, by, &made["Services"]);
            press(&mut h, FILTER);
            typed(&mut h, "Loan");
            tap(&mut h, Key::Enter);
            assert!(!has_id(&h, &row(&member)) && selected(&h) == [member], "{case}");
            acts_on_the_diagram(&mut h, &lending, &[figure], pressed, &case);
        }
    }
}

#[test]
fn a_fold_leaves_the_diagram_the_keys_of_what_was_selected_there() {
    for by in FOLDS {
        for start in ["its figure clicked", "an agent"] {
            for pressed in [Key::Delete, Key::F2, Key::ArrowDown] {
                let case = format!("{by}, {start}, {pressed:?}");
                let Drawn { a: Actors { mut h, made, member, lending, .. }, figure, .. } = drawn();
                if start == "an agent" {
                    select(&mut h, &[&member]);
                } else {
                    press(&mut h, &node_id(&figure));
                }
                fold(&mut h, by, &made["Services"]);
                assert!(!has_id(&h, &row(&member)) && selected(&h) == [member], "{case}");
                acts_on_the_diagram(&mut h, &lending, &[figure], pressed, &case);
            }
        }
    }
}

#[test]
fn a_line_without_a_row_leaves_the_keys_to_the_diagram_though_its_package_is_folded() {
    for by in FOLDS {
        let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
        let (loan, services) = (&made["Loan"], &made["Services"]);
        let d = structure(&mut h, services, "Classes");
        let book = run(&mut h, "uml.class.add", json!({ "name": "Book", "package": services }));
        for (class, x) in [(loan, 100), (&book, 500)] {
            place(&mut h, &d, class, x, 200);
        }
        let line = run(&mut h, "uml.association.add", json!({ "from": book, "to": loan }));
        agent(&mut h, "diagram.connect-all", json!({ "diagram": d }));
        open(&mut h, &d);
        canvas_click(&mut h);
        press(&mut h, &row(loan));
        select(&mut h, &[&line]);
        h.run_steps(2);
        fold(&mut h, by, services);
        assert!(!has_id(&h, &row(loan)) && selected(&h) == [line], "{by}");
        does_nothing(&mut h, Key::ArrowDown, by);
        tap(&mut h, Key::Delete);
        assert!(selected(&h).is_empty(), "{by}: the line goes");
    }
}

#[test]
fn a_skill_folded_away_in_models_takes_no_end_off_a_drawing() {
    for by in FOLDS {
        for pressed in [Key::Delete, Key::Backspace, Key::Enter] {
            let case = format!("{by}, {pressed:?}");
            let (mut h, made, _) = drawing(3);
            let skill = run(&mut h, "skill.add", json!({ "subject": made["Services"], "name": "Rules", "body": "Be kind." }));
            press(&mut h, &row(&skill));
            assert_eq!((ends(&h), selected(&h)), (3, vec![skill.clone()]), "{case}");
            fold(&mut h, by, &made["Services"]);
            assert!(!has_id(&h, &row(&skill)), "{case}");
            does_nothing(&mut h, pressed, &case);
            assert_eq!(ends(&h), 3, "{case}");
        }
    }
}

const CLASSIFIERS: &str = "workspace.tools.classifier-kinds";
const OWN_COLOUR: &str = "workspace.appearance.fill.own";

fn a_class_on_its_diagram(panel: Panel) -> (Window, [String; 4]) {
    let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
    let profile = run(&mut h, "uml.profile.add", json!({ "name": "Web" }));
    run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "page", "extends": ["Class"] }));
    run(&mut h, "uml.profile.apply", json!({ "package": made["Services"], "profile": profile }));
    let d = structure(&mut h, &made["Services"], "Classes");
    let loan = made["Loan"].clone();
    let card = place(&mut h, &d, &loan, 300, 200);
    let beside = note(&mut h, &d, (600, 500));
    open(&mut h, &d);
    h.state_mut().state.show_panel(panel);
    h.run_steps(2);
    (h, [loan, d, card, beside])
}

fn menu_open(h: &Window) -> bool {
    let shell = h.state();
    shell.panels.menu.is_some() || shell.panels.picker.is_some() || shell.canvas.popover.is_some()
}

#[test]
fn the_keys_of_an_open_menu_reach_neither_the_diagram_nor_the_rows_of_models() {
    let properties = ["class.owner", "class.visibility", "class.nested.add", "stereotypes.add"].map(|id| format!("workspace.properties.{id}"));
    for menu in properties.iter().map(String::as_str).chain([OWN_COLOUR, CLASSIFIERS]) {
        for start in ["the card clicked", "selected by an agent", "its row clicked", "a row alone"] {
            if (menu, start) == (OWN_COLOUR, "a row alone") {
                continue;
            }
            let panel = if menu == OWN_COLOUR { Panel::Appearance } else { Panel::Properties };
            let (mut h, [loan, d, card, _]) = a_class_on_its_diagram(panel);
            match start {
                "the card clicked" => press(&mut h, &node_id(&card)),
                "its row clicked" => press(&mut h, &row(&loan)),
                "a row alone" => {
                    run(&mut h, "diagram.unplace", json!({ "nodes": [card] }));
                    select(&mut h, &[&loan]);
                }
                _ => select(&mut h, &[&loan]),
            }
            h.run_steps(2);
            press(&mut h, menu);
            h.run_steps(2);
            assert!(menu_open(&h), "{menu}, {start}");
            for pressed in [Key::ArrowDown, Key::ArrowUp, Key::ArrowRight, Key::Delete, Key::Backspace, Key::F2] {
                let case = format!("{menu}, {start}, {pressed:?}");
                does_nothing(&mut h, pressed, &case);
                assert!(menu_open(&h), "{case}: still open");
            }
            tap(&mut h, Key::Escape);
            let case = format!("{menu}, {start}, closed");
            assert!(!menu_open(&h), "{case}");
            match (start, menu) {
                ("a row alone", CLASSIFIERS) => does_nothing(&mut h, Key::ArrowDown, &case),
                ("a row alone", _) => acts_on_the_row(&mut h, &loan, Key::ArrowDown, &case),
                _ => acts_on_the_diagram(&mut h, &d, &[card], Key::ArrowDown, &case),
            }
        }
    }
}

#[test]
fn a_package_stays_closed_while_a_menu_of_properties_is_open() {
    let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
    let inner = run(&mut h, "uml.package.add", json!({ "name": "Inner", "parent": made["Services"] }));
    let [d, _] = [&made["Services"], &inner].map(|of| structure(&mut h, of, "Classes"));
    place(&mut h, &d, &inner, 300, 200);
    open(&mut h, &d);
    h.state_mut().state.show_panel(Panel::Properties);
    select(&mut h, &[&inner]);
    h.run_steps(2);
    press(&mut h, "workspace.properties.package.visibility");
    h.run_steps(2);
    let shown = h.state().canvas.active;
    key(&mut h, Key::ArrowDown, Modifiers::COMMAND);
    h.run_steps(2);
    assert!(menu_open(&h) && h.state().canvas.active == shown, "the menu open");
    tap(&mut h, Key::Escape);
    key(&mut h, Key::ArrowDown, Modifiers::COMMAND);
    h.run_steps(2);
    assert!(!menu_open(&h) && h.state().canvas.active != shown, "the menu closed");
}

#[test]
fn delete_on_a_row_of_models_takes_no_end_off_a_drawing() {
    for pressed in [Key::Delete, Key::Backspace] {
        let (mut h, made, _) = drawing(3);
        let unplaced = run(&mut h, "uml.class.add", json!({ "name": "Unplaced", "package": made["Services"] }));
        press(&mut h, &row(&made["Loan"]));
        press(&mut h, &row(&unplaced));
        assert_eq!((ends(&h), selected(&h)), (3, vec![unplaced.clone()]), "{pressed:?}");
        tap(&mut h, pressed);
        h.run_steps(2);
        assert_eq!((ends(&h), has_id(&h, &row(&unplaced))), (3, false), "{pressed:?}: the row alone goes");
    }
}

pub(super) fn deletes_a_conversation(h: &mut Window) {
    use archforge_ui_egui::chat_fixture::{history, rig};
    let rig = rig(h.state_mut(), true);
    history(h.state_mut(), &rig).unwrap();
    h.run_steps(2);
    let on = rect_of(h, "workspace.chat.history.0").center();
    h.event(egui::Event::PointerMoved(on));
    h.run();
    press(h, "workspace.chat.history.0.delete");
    press(h, "workspace.chat.delete.confirm");
    h.run_steps(2);
}

#[test]
fn a_menu_no_longer_drawn_holds_no_keys_while_a_deleted_conversation_can_be_brought_back() {
    for pressed in [Key::ArrowDown, Key::Delete] {
        let (mut h, [loan, d, card, _]) = a_class_on_its_diagram(Panel::Properties);
        deletes_a_conversation(&mut h);
        h.state_mut().state.show_panel(Panel::Properties);
        select(&mut h, &[&loan]);
        press(&mut h, "workspace.properties.class.visibility");
        h.run_steps(2);
        let case = format!("{pressed:?}");
        does_nothing(&mut h, pressed, &case);
        assert!(menu_open(&h) && has_id(&h, "workspace.chat.toast"), "{case}: the menu keeps its keys");
        h.state_mut().state.show_panel(Panel::Appearance);
        h.run_steps(3);
        assert!(has_id(&h, "workspace.chat.toast"), "{case}");
        acts_on_the_diagram(&mut h, &d, &[card], pressed, &case);
    }
}

#[test]
fn a_menu_no_longer_drawn_holds_no_keys() {
    let (visibility, other_panel) = ("workspace.properties.class.visibility", "another panel");
    let ways = [
        (visibility, Panel::Properties, Panel::Appearance, other_panel),
        (visibility, Panel::Properties, Panel::Properties, "something else selected"),
        (OWN_COLOUR, Panel::Appearance, Panel::Properties, other_panel),
    ];
    for (menu, panel, next, away) in ways {
        for pressed in [Key::ArrowDown, Key::Delete] {
            let case = format!("{menu}, {away}, {pressed:?}");
            let (mut h, [loan, d, card, beside]) = a_class_on_its_diagram(panel);
            select(&mut h, &[&loan]);
            press(&mut h, menu);
            h.run_steps(2);
            assert!(menu_open(&h), "{case}");
            h.state_mut().state.show_panel(next);
            if away != other_panel {
                select(&mut h, &[&beside]);
            }
            h.run_steps(3);
            let on = if away == other_panel { card } else { beside };
            acts_on_the_diagram(&mut h, &d, &[on], pressed, &case);
        }
    }
}

#[test]
fn a_row_the_diagram_does_not_show_keeps_the_keys_until_the_canvas_is_used() {
    for by in ["an agent", "the search", "the search after the canvas", "its row after the canvas"] {
        for pressed in [Key::Delete, Key::ArrowDown, Key::F2] {
            let case = format!("{by}, {pressed:?}");
            let chosen = || {
                let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
                let shop = made["Shop"].clone();
                if by.ends_with("the canvas") {
                    canvas_click(&mut h);
                }
                match by {
                    "an agent" => select(&mut h, &[&shop]),
                    "its row after the canvas" => press(&mut h, &row(&shop)),
                    _ => found(&mut h, "Shop"),
                }
                h.run_steps(2);
                empty_part_of_properties(&mut h);
                (h, shop)
            };
            let (mut h, shop) = chosen();
            acts_on_the_row(&mut h, &shop, pressed, &case);
            let (mut h, shop) = chosen();
            h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Pan;
            let from = empty(&h);
            drag(&mut h, from, from - egui::vec2(40.0, 0.0));
            assert_eq!(selected(&h), [shop], "{case}: a pan selects nothing");
            does_nothing(&mut h, pressed, &format!("{case}, the canvas dragged since"));
        }
    }
}

#[test]
fn what_is_selected_has_the_keys_in_models_while_a_skill_shows() {
    for by in ["an agent", "a click on its figure", "its row"] {
        for selected_first in [true, false] {
            for pressed in [Key::Delete, Key::F2, Key::ArrowDown] {
                let case = format!("{by}, selected first: {selected_first}, {pressed:?}");
                let Drawn { a: Actors { mut h, member, .. }, figure, .. } = drawn();
                let skill = run(&mut h, "skill.add", json!({ "name": "Rules", "body": "Be kind." }));
                let choose = |h: &mut Window| match by {
                    "an agent" => select(h, &[&member]),
                    "its row" => press(h, &row(&member)),
                    _ => press(h, &node_id(&figure)),
                };
                if selected_first {
                    choose(&mut h);
                    open(&mut h, &skill);
                } else if by == "a click on its figure" {
                    continue;
                } else {
                    open(&mut h, &skill);
                    choose(&mut h);
                }
                h.run_steps(2);
                acts_on_the_row(&mut h, &member, pressed, &case);
            }
        }
    }
}

#[test]
fn what_delete_took_off_its_diagram_stays_in_the_model_whatever_shows_next() {
    for by in ["its figure clicked", "an agent", "several by an agent after its row", "several, then the filter", "its figure clicked, folded away"] {
        for next in ["nothing", "Properties clicked", "a skill"] {
            let case = format!("{by}, {next}");
            let Drawn { a: Actors { mut h, member, lending, .. }, figure, note, .. } = drawn();
            let skill = run(&mut h, "skill.add", json!({ "name": "Rules", "body": "Be kind." }));
            match by {
                "its figure clicked" => press(&mut h, &node_id(&figure)),
                "an agent" => select(&mut h, &[&member]),
                "several by an agent after its row" => {
                    press(&mut h, &row(&member));
                    select(&mut h, &[&member, &note]);
                }
                "several, then the filter" => {
                    press(&mut h, &node_id(&figure));
                    let on = rect_of(&h, &node_id(&note)).center();
                    click_holding(&mut h, on, Modifiers::SHIFT);
                    press(&mut h, FILTER);
                    typed(&mut h, "Member");
                    tap(&mut h, Key::Enter);
                }
                _ => {
                    press(&mut h, &node_id(&figure));
                    press(&mut h, "workspace.explorer.fold-all");
                }
            }
            tap(&mut h, Key::Delete);
            h.run_steps(2);
            let left = if by.starts_with("several") { 0 } else { 1 };
            assert_eq!((read(&mut h, &lending).len(), selected(&h)), (left, vec![member.clone()]), "{case}: off the diagram");
            if by.ends_with("folded away") {
                press(&mut h, "workspace.explorer.fold-all");
            }
            match next {
                "Properties clicked" => empty_part_of_properties(&mut h),
                "a skill" => open(&mut h, &skill),
                _ => {}
            }
            h.run_steps(2);
            assert!(has_id(&h, &row(&member)), "{case}: its row shows");
            does_nothing(&mut h, Key::Delete, &case);
            press(&mut h, FILTER);
            tap(&mut h, Key::Escape);
            if next != "a skill" {
                empty_part_of_properties(&mut h);
            }
            acts_on_the_row(&mut h, &member, Key::Delete, &format!("{case}, Models used since"));
        }
    }
}

fn opens_the_menu_of(h: &mut Window, id: &str) {
    let on = rect_of(h, id).center();
    h.event(egui::Event::PointerMoved(on));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: on, button: egui::PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(1);
    }
    h.run_steps(2);
}

#[test]
fn a_menu_put_away_with_its_list_by_the_keyboard_holds_no_keys() {
    use archforge_ui_egui::chat_fixture::{history, rig};
    let (conversation, diagram) = ("workspace.chat.history.menu.open", "workspace.diagrams.contextMenu.delete");
    for (menu, put_away) in [(conversation, Key::C), (conversation, Key::P), (diagram, Key::M)] {
        for on_the_row in [true, false] {
            for pressed in [Key::ArrowDown, Key::F2, Key::Delete] {
                let case = format!("{menu}, {put_away:?}, on the row: {on_the_row}, {pressed:?}");
                let Drawn { a: Actors { mut h, made, member, lending, .. }, figure, .. } = drawn();
                h.state_mut().in_window_menu = true;
                if menu == diagram {
                    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
                    h.run_steps(2);
                    opens_the_menu_of(&mut h, &format!("workspace.diagrams.row.{lending}"));
                } else {
                    let rig = rig(h.state_mut(), true);
                    history(h.state_mut(), &rig).unwrap();
                    h.run_steps(2);
                    opens_the_menu_of(&mut h, "workspace.chat.history.0");
                }
                assert!(has_id(&h, menu), "{case}");
                key(&mut h, Key::V, Modifiers::ALT);
                h.run_steps(2);
                key(&mut h, put_away, Modifiers::NONE);
                h.run_steps(3);
                assert!(!has_id(&h, menu), "{case}");
                if on_the_row {
                    press(&mut h, &row(&made["Loan"]));
                    acts_on_the_row(&mut h, &made["Loan"], pressed, &case);
                } else {
                    press(&mut h, &node_id(&figure));
                    assert_eq!(selected(&h), std::slice::from_ref(&member), "{case}");
                    acts_on_the_diagram(&mut h, &lending, &[figure], pressed, &case);
                }
            }
        }
    }
}

#[test]
fn enter_held_down_in_the_filter_or_the_search_opens_no_name() {
    for from in ["the filter", "the search"] {
        let Drawn { a: Actors { mut h, made, member, .. }, .. } = drawn();
        canvas_click(&mut h);
        let led_to = if from == "the filter" {
            press(&mut h, &row(&member));
            press(&mut h, FILTER);
            typed(&mut h, "Member");
            &member
        } else {
            key(&mut h, Key::K, Modifiers::COMMAND);
            h.run_steps(2);
            typed(&mut h, "Shop");
            h.run_steps(3);
            &made["Shop"]
        };
        hold_down(&mut h, Key::Enter, |h| assert!(!has_id(h, NAME_IN_MODELS), "{from}"));
        let_go(&mut h, Key::Enter);
        assert!(has_id(&h, &row(led_to)) && selected(&h) == std::slice::from_ref(led_to), "{from}: its row shows");
        tap(&mut h, Key::Enter);
        assert!(has_id(&h, NAME_IN_MODELS), "{from}: pressed anew, Enter opens the name");
    }
}

const MORE_TOOLS: &str = "workspace.tools.more-tools";
const REST_OF_THE_TOOLBAR: &str = "workspace.tools.more";
const AGENT_AND_MODEL: &str = "workspace.chat.badge";

fn a_row_clicked_and_then(menu: &str, canvas_first: bool) -> (Window, String) {
    let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
    let d = structure(&mut h, &made["Services"], "Packages");
    run(&mut h, "diagram.set-type", json!({ "diagram": d, "type": archforge_uml::PACKAGE_DIAGRAM_TYPE }));
    open(&mut h, &d);
    h.state_mut().in_window_menu = true;
    match menu {
        REST_OF_THE_TOOLBAR => {
            h.set_size(egui::vec2(1000.0, 900.0));
        }
        AGENT_AND_MODEL => {
            archforge_ui_egui::chat_fixture::rig(h.state_mut(), true);
            archforge_ui_egui::ai_agents::look(h.state_mut());
            archforge_ui_egui::chat_fixture::settle(h.state_mut());
        }
        _ => {}
    }
    h.run_steps(3);
    if canvas_first {
        canvas_click(&mut h);
    }
    press(&mut h, &row(&made["Loan"]));
    press(&mut h, menu);
    h.run_steps(2);
    (h, made["Shop"].clone())
}

fn shows(h: &Window, menu: &str) -> bool {
    has_id(h, if menu == REST_OF_THE_TOOLBAR { "workspace.tools.arrange" } else { menu })
        && match menu {
            AGENT_AND_MODEL => has_id(h, "workspace.chat.badge.0"),
            MORE_TOOLS => has_id(h, "workspace.tools.more-tools.model.class"),
            _ => true,
        }
}

#[test]
fn a_menu_opened_after_a_row_of_models_takes_the_keys_from_the_row() {
    for (menu, canvas_first) in [MORE_TOOLS, REST_OF_THE_TOOLBAR, AGENT_AND_MODEL].into_iter().flat_map(|menu| [(menu, false), (menu, true)]) {
        for pressed in [Key::ArrowDown, Key::ArrowUp, Key::Delete, Key::Backspace, Key::F2, Key::Enter] {
            let case = format!("{menu}, the canvas clicked before: {canvas_first}, {pressed:?}");
            let (mut h, _) = a_row_clicked_and_then(menu, canvas_first);
            assert!(shows(&h, menu), "{case}");
            does_nothing(&mut h, pressed, &case);
            assert!(shows(&h, menu), "{case}: still open");
            if (menu, pressed) == (MORE_TOOLS, Key::ArrowDown) {
                let first = archforge_ui_egui::widgets::egui_id("workspace.tools.more-tools.model.class");
                assert!(h.ctx.memory(|m| m.has_focus(first)), "{case}: its first row is reached");
            }
        }
    }
}

#[test]
fn a_menu_of_the_toolbar_or_of_chat_that_no_longer_shows_leaves_the_row_its_keys() {
    for (menu, away) in [
        (MORE_TOOLS, "closed by Escape"),
        (MORE_TOOLS, "a skill shows"),
        (REST_OF_THE_TOOLBAR, "a skill shows"),
        (AGENT_AND_MODEL, "Chat folded"),
        (AGENT_AND_MODEL, "Properties shown"),
        (AGENT_AND_MODEL, "the history shown"),
        (AGENT_AND_MODEL, "an answer awaited"),
    ] {
        for pressed in [Key::ArrowDown, Key::F2, Key::Delete] {
            let case = format!("{menu}, {away}, {pressed:?}");
            let (mut h, shop) = a_row_clicked_and_then(menu, false);
            assert!(shows(&h, menu), "{case}");
            match away {
                "closed by Escape" => tap(&mut h, Key::Escape),
                "a skill shows" => {
                    let skill = run(&mut h, "skill.add", json!({ "name": "Rules", "body": "Be kind." }));
                    open(&mut h, &skill);
                }
                "Chat folded" | "Properties shown" => {
                    key(&mut h, Key::V, Modifiers::ALT);
                    h.run_steps(2);
                    key(&mut h, if away == "Chat folded" { Key::C } else { Key::P }, Modifiers::NONE);
                }
                "the history shown" => {
                    archforge_ui_egui::chat_panel::toggle_history(h.state_mut());
                }
                _ => archforge_ui_egui::chat_fixture::ask(h.state_mut(), "What is a loan?"),
            }
            h.run_steps(3);
            assert!(!shows(&h, menu), "{case}");
            press(&mut h, &row(&shop));
            h.run_steps(2);
            acts_on_the_row(&mut h, &shop, pressed, &case);
        }
    }
}

fn the_picker_left_open(by_agent: bool) -> Window {
    let (mut h, [_, _, card, _]) = a_class_on_its_diagram(Panel::Appearance);
    press(&mut h, &node_id(&card));
    press(&mut h, OWN_COLOUR);
    h.run_steps(2);
    assert!(h.state().panels.picker.is_some());
    if by_agent {
        h.state_mut().state.show_panel(Panel::Properties);
    } else {
        let properties = archforge_ui_egui::widgets::egui_id("workspace.panels.properties");
        for _ in 0..400 {
            if h.ctx.memory(|m| m.has_focus(properties)) {
                break;
            }
            tap(&mut h, Key::Tab);
        }
        tap(&mut h, Key::Enter);
    }
    h.run_steps(3);
    assert_eq!(h.state().state.panel, Panel::Properties);
    h
}

#[test]
fn escape_gives_up_a_card_of_properties_with_the_colour_picker_left_open() {
    for by_agent in [true, false] {
        let mut h = the_picker_left_open(by_agent);
        press(&mut h, "workspace.properties.attributes.add");
        h.run_steps(3);
        assert!(has_id(&h, "workspace.properties.member.name"), "by an agent: {by_agent}");
        tap(&mut h, Key::Escape);
        h.run_steps(2);
        assert!(!has_id(&h, "workspace.properties.member.name"), "by an agent: {by_agent}: Escape gives the card up");
    }
}

#[test]
fn enter_applies_an_extension_with_the_colour_picker_left_open() {
    let mut h = the_picker_left_open(true);
    let shelves = run(&mut h, "uml.profile.add", json!({ "name": "Shelves" }));
    let page = run(&mut h, "uml.stereotype.add", json!({ "profile": shelves, "name": "page", "extends": ["Class"] }));
    select(&mut h, &[&page]);
    uml_of_mut(h.state_mut()).profile_edit = Some(uml_profiles::ProfileEdit {
        owner: archforge_mof::Uuid::parse(&page).unwrap(),
        target: Some("Class".into()),
        choice: "Interface".into(),
        opened: true,
    });
    h.run_steps(3);
    tap(&mut h, Key::Enter);
    h.run_steps(2);
    assert_eq!((uml_of(h.state()).profile_edit.is_none(), undo_label(&h).as_deref()), (true, Some("Change stereotype")));
}

const CTRL_SHIFT: Modifiers = Modifiers::COMMAND.plus(Modifiers::SHIFT);
const QUESTION_OF_CHAT: &str = "Chat's question";

type Opens = fn(&mut Window);

const DIALOGS: [(&str, Opens, &str); 13] = [
    ("the question before an element is deleted", |h| tap(h, Key::Delete), "workspace.explorer.delete.cancel"),
    ("Settings", |h| key(h, Key::Comma, Modifiers::COMMAND), "settings.close"),
    ("About", |h| chosen(h, actions::ABOUT), "about.done"),
    ("Generate", |h| key(h, Key::G, CTRL_SHIFT), "generate.close"),
    ("New project", |h| chosen(h, actions::NEW), "new-project.cancel"),
    ("New diagram", |h| open_new_diagram(h.state_mut(), archforge_uml::USE_CASE_DIAGRAM), "workspace.new-diagram.cancel"),
    ("Save version", |h| key(h, Key::S, CTRL_SHIFT), "workspace.versions.dialog.cancel"),
    ("New branch", |h| chosen(h, actions::NEW_BRANCH), "branch-ask.cancel"),
    ("the question before a switch of branch", |h| h.state_mut().ask_switch_branch("next".into()).unwrap(), "switch-ask.cancel"),
    ("the question before a restore", |h| ask_restore(h.state_mut(), ("c1".into(), "First".into(), String::new())), "restore-ask.close"),
    ("the question before the project closes", |h| key(h, Key::W, Modifiers::COMMAND), "close-ask.cancel"),
    (QUESTION_OF_CHAT, asks_about_a_conversation, "workspace.chat.delete.cancel"),
    ("Change relationship kind", changes_a_kind, "workspace.properties.relationship.convert.cancel"),
];

fn chosen(h: &mut Window, action: &str) {
    assert!(actions::available(h.state(), action), "{action}");
    actions::run(h.state_mut(), action);
}

fn asks_about_a_conversation(h: &mut Window) {
    use archforge_ui_egui::chat_fixture::{history, rig};
    let rig = rig(h.state_mut(), true);
    let conversations = history(h.state_mut(), &rig).unwrap();
    h.run_steps(2);
    archforge_ui_egui::chat_delete::ask(h.state_mut(), conversations[0], 0);
}

fn changes_a_kind(h: &mut Window) {
    let dependency = archforge_ui_egui::chat_fixture::element(h.state(), archforge_uml::DEPENDENCY, "Uses").unwrap();
    uml_of_mut(h.state_mut()).convert = Some(archforge_uml_ui::snapshot::uml_convert::Review::new(dependency));
}

fn drawn_with_a_version_to_save() -> Drawn {
    let mut drawn = drawn();
    let h = &mut drawn.a.h;
    let saved = rows_now(h);
    let [client, supplier] = ["Sales", "Shared"].map(|name| run(h, "uml.package.add", json!({ "name": name })));
    run(h, "uml.dependency.add", json!({ "client": client, "supplier": supplier, "name": "Uses" }));
    let host = std::sync::Arc::new(SavingHost::default());
    *host.branch_now.lock().unwrap() = Some("main".into());
    h.state_mut().services.projects = Some(host.clone());
    let versions = vec![version_row("c1", None, (None, false), "2026-11-06T15:05:00Z")];
    versions_answer(h, &host, Ok(archforge_ui_egui::VersionsPage { versions, more: false }));
    answer_read(h, &host, Ok(saved));
    compared(h);
    drawn
}

const PRESSES: [&str; 2] = ["its button", "its veil"];

fn put_away(h: &mut Window, button: &str, press_on: &str, case: &str) {
    h.run_steps(2);
    assert!(has_id(h, button), "{case}: it shows");
    if press_on == "its button" {
        press(h, button);
    } else {
        let over_the_canvas = rect_of(h, "workspace.canvas").right_bottom() - egui::vec2(20.0, 20.0);
        click(h, over_the_canvas);
        if has_id(h, button) {
            tap(h, Key::Escape);
        }
    }
    h.run_steps(2);
    assert!(!has_id(h, button), "{case}: it is gone");
}

#[test]
fn a_press_on_a_dialog_leaves_the_row_of_models_its_keys() {
    for (dialog, opens, button) in DIALOGS {
        for press_on in PRESSES {
            for pressed in [Key::F2, Key::Delete] {
                let case = format!("{dialog}, {press_on}, {pressed:?}");
                let Drawn { a: Actors { mut h, member, .. }, .. } = drawn_with_a_version_to_save();
                press(&mut h, &row(&member));
                opens(&mut h);
                put_away(&mut h, button, press_on, &case);
                if dialog == QUESTION_OF_CHAT {
                    tap(&mut h, Key::Escape);
                }
                acts_on_the_row(&mut h, &member, pressed, &case);
            }
        }
    }
}

#[test]
fn cancel_in_the_question_of_models_leaves_the_keys_to_the_row_the_filter_found() {
    for pressed in [Key::F2, Key::Delete, Key::Backspace, Key::Enter, Key::ArrowDown] {
        let Drawn { a: Actors { mut h, lending, .. }, figure, .. } = drawn();
        press(&mut h, &node_id(&figure));
        press(&mut h, FILTER);
        typed(&mut h, "Member");
        tap(&mut h, Key::Enter);
        for press_on in PRESSES {
            tap(&mut h, Key::Delete);
            put_away(&mut h, "workspace.explorer.delete.cancel", press_on, press_on);
        }
        let was = (bounds(&h, &figure), read(&mut h, &lending));
        tap(&mut h, pressed);
        h.run_steps(2);
        assert_eq!((bounds(&h, &figure), read(&mut h, &lending)), was, "{pressed:?}: the figure stays where it is");
        let opens_the_name = [Key::F2, Key::Enter].contains(&pressed);
        let asked = [Key::Delete, Key::Backspace].contains(&pressed);
        assert_eq!((asks(&h), has_id(&h, NAME_IN_MODELS), has_id(&h, RENAME)), (asked, opens_the_name, false), "{pressed:?}");
    }
}

#[test]
fn a_press_on_the_search_or_the_version_list_leaves_the_row_of_models_its_keys() {
    let (first, versions) = ("workspace.header.search.result.0", "workspace.header.version.filter");
    for (list, press_on) in [(first, "a heading"), (first, "a result"), (versions, "its filter")] {
        for pressed in [Key::F2, Key::Delete] {
            let case = format!("{press_on}, {pressed:?}");
            let Drawn { a: Actors { mut h, member, .. }, .. } = drawn_with_a_version_to_save();
            press(&mut h, &row(&member));
            if list == versions {
                key(&mut h, Key::H, CTRL_SHIFT);
            } else {
                key(&mut h, Key::K, Modifiers::COMMAND);
                h.run_steps(2);
                typed(&mut h, "Member");
            }
            h.run_steps(3);
            let on = rect_of(&h, list);
            click(&mut h, if press_on == "a heading" { on.center_top() - egui::vec2(0.0, 10.0) } else { on.center() });
            assert_eq!(has_id(&h, list), press_on != "a result", "{case}");
            if press_on != "a result" {
                tap(&mut h, Key::Escape);
            }
            h.run_steps(2);
            assert!(!has_id(&h, list), "{case}: it is gone");
            acts_on_the_row(&mut h, &member, pressed, &case);
        }
    }
}

#[test]
fn a_press_on_the_menu_of_a_row_leaves_it_the_keys_where_the_menu_lies_over_the_canvas() {
    for pressed in [Key::F2, Key::Delete] {
        let case = format!("{pressed:?}");
        let Drawn { a: Actors { mut h, member, .. }, .. } = drawn();
        press(&mut h, &row(&member));
        opens_the_menu_of(&mut h, &row(&member));
        let on = rect_of(&h, "workspace.explorer.contextMenu.rename").right_center() - egui::vec2(10.0, 0.0);
        assert!(rect_of(&h, "workspace.canvas").contains(on), "the menu reaches over the canvas");
        click(&mut h, on);
        h.run_steps(2);
        assert!(has_id(&h, NAME_IN_MODELS), "{case}");
        tap(&mut h, Key::Escape);
        acts_on_the_row(&mut h, &member, pressed, &case);
    }
}

#[test]
fn a_question_asked_from_the_canvas_leaves_it_the_keys() {
    for press_on in PRESSES {
        for pressed in [Key::F2, Key::Delete, Key::ArrowDown] {
            let case = format!("{press_on}, {pressed:?}");
            let Drawn { a: Actors { mut h, member, lending, .. }, figure, .. } = drawn();
            press(&mut h, &row(&member));
            press(&mut h, &node_id(&figure));
            key(&mut h, Key::Delete, Modifiers::SHIFT);
            put_away(&mut h, "workspace.explorer.delete.cancel", press_on, &case);
            acts_on_the_diagram(&mut h, &lending, &[figure], pressed, &case);
        }
    }
}

#[test]
fn a_press_beside_models_takes_the_keys_from_its_row_once_no_dialog_shows() {
    for asked_before in [false, true] {
        for press_on in ["an empty part of Properties", "its figure"] {
            for pressed in [Key::F2, Key::Delete, Key::ArrowDown] {
                let case = format!("{press_on}, asked before: {asked_before}, {pressed:?}");
                let Drawn { a: Actors { mut h, member, lending, .. }, figure, .. } = drawn();
                press(&mut h, &row(&member));
                if asked_before {
                    tap(&mut h, Key::Delete);
                    put_away(&mut h, "workspace.explorer.delete.cancel", "its button", &case);
                }
                if press_on == "its figure" {
                    press(&mut h, &node_id(&figure));
                } else {
                    empty_part_of_properties(&mut h);
                }
                acts_on_the_diagram(&mut h, &lending, &[figure], pressed, &case);
            }
        }
    }
}

const VISIBILITY: &str = "workspace.properties.class.visibility";
const SEARCH: &str = "workspace.header.search";
const VERSIONS: &str = "workspace.header.version";

#[test]
fn select_all_of_the_edit_menu_takes_everything_with_a_menu_left_open_out_of_sight() {
    for (menu, panel, next) in [
        (OWN_COLOUR, Panel::Appearance, Panel::Properties),
        (VISIBILITY, Panel::Properties, Panel::Appearance),
        ("workspace.properties.stereotypes.add", Panel::Properties, Panel::Appearance),
    ] {
        let (mut h, [_, _, card, _]) = a_class_on_its_diagram(panel);
        h.state_mut().in_window_menu = true;
        press(&mut h, &node_id(&card));
        press(&mut h, menu);
        h.run_steps(2);
        assert!(menu_open(&h), "{menu}");
        h.state_mut().state.show_panel(next);
        h.run_steps(3);
        press(&mut h, "strip.menu.edit");
        press(&mut h, &format!("strip.menu.row.{SELECT_ALL}"));
        h.run_steps(2);
        assert_eq!(selected(&h).len(), 2, "{menu}: the class and the note");
    }
}

struct Packages {
    h: Window,
    d: String,
    card: String,
    loan: String,
    shop: String,
}

fn shows_panel(h: &mut Window, panel: Panel, opens: &str) {
    h.state_mut().state.show_panel(panel);
    h.run_steps(2);
    press(h, opens);
}

fn opens_the_menu_of_a_conversation(h: &mut Window) {
    use archforge_ui_egui::chat_fixture::{history, rig};
    let rig = rig(h.state_mut(), true);
    history(h.state_mut(), &rig).unwrap();
    h.run_steps(2);
    opens_the_menu_of(h, "workspace.chat.history.0");
}

fn shows_chat(h: &mut Window) {
    archforge_ui_egui::chat_fixture::rig(h.state_mut(), true);
    archforge_ui_egui::ai_agents::look(h.state_mut());
    archforge_ui_egui::chat_fixture::settle(h.state_mut());
    h.run_steps(3);
}

fn opens_the_agent_and_model_menu(h: &mut Window) {
    shows_chat(h);
    press(h, AGENT_AND_MODEL);
}

fn opens_the_rest_of_the_toolbar(h: &mut Window) {
    h.set_size(egui::vec2(1000.0, 900.0));
    h.run_steps(3);
    press(h, REST_OF_THE_TOOLBAR);
}

fn opens_the_menu_of_a_diagram(h: &mut Window) {
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
    h.run_steps(2);
    let shown = h.state().canvas.active.unwrap();
    opens_the_menu_of(h, &format!("workspace.diagrams.row.{shown}"));
}

fn the_card(h: &Window) -> String {
    ids(h).into_iter().find(|id| id.strip_prefix("workspace.canvas.node.").is_some_and(|node| !node.contains('.'))).unwrap()
}

fn opens_the_menu_of_the_card(h: &mut Window) {
    let card = the_card(h);
    opens_the_menu_of(h, &card);
}

const MENUS: [(&str, Opens, &str); 9] = [
    ("More tools", |h| press(h, MORE_TOOLS), "workspace.tools.more-tools.model.class"),
    ("the rest of the toolbar", opens_the_rest_of_the_toolbar, "workspace.tools.arrange"),
    ("Chat's agent and model", opens_the_agent_and_model_menu, "workspace.chat.badge.0"),
    ("the menu of a conversation", opens_the_menu_of_a_conversation, "workspace.chat.history.menu.open"),
    ("the visibility in Properties", |h| shows_panel(h, Panel::Properties, VISIBILITY), "workspace.properties.class.visibility.0"),
    ("the colour picker", |h| shows_panel(h, Panel::Appearance, OWN_COLOUR), "workspace.appearance.picker.code"),
    ("the menu of a diagram", opens_the_menu_of_a_diagram, "workspace.diagrams.contextMenu.delete"),
    ("the menu of a card", opens_the_menu_of_the_card, "workspace.canvas.menu.remove"),
    ("the + of Models", |h| press(h, "workspace.explorer.add"), "workspace.explorer.add.actor"),
];

fn a_package_diagram() -> Packages {
    let (Actors { mut h, made, .. }, _) = figures(ThemeKind::Light);
    let [loan, shop] = ["Loan", "Shop"].map(|name| made[name].clone());
    let d = structure(&mut h, &made["Services"], "Packages");
    let card = place(&mut h, &d, &loan, 300, 200);
    run(&mut h, "diagram.set-type", json!({ "diagram": d, "type": archforge_uml::PACKAGE_DIAGRAM_TYPE }));
    open(&mut h, &d);
    h.state_mut().in_window_menu = true;
    h.run_steps(3);
    Packages { h, d, card, loan, shop }
}

fn the_package(h: &Window) -> String {
    archforge_ui_egui::chat_fixture::element(h.state(), archforge_uml::PACKAGE, "Services").unwrap().to_string()
}

fn a_card_selected_and_then((menu, opens, shows): (&str, Opens, &str)) -> Packages {
    let mut packages = a_package_diagram();
    press(&mut packages.h, &node_id(&packages.card));
    opens(&mut packages.h);
    packages.h.run_steps(2);
    assert!(has_id(&packages.h, shows), "{menu}");
    packages
}

#[test]
fn what_the_search_selects_has_the_keys_though_a_menu_was_open() {
    for menu in MENUS {
        for only_in_models in [false, true] {
            for pressed in [Key::ArrowDown, Key::F2, Key::Delete] {
                let case = format!("{}, only Models shows it: {only_in_models}, {pressed:?}", menu.0);
                let Packages { mut h, d, card, shop, .. } = a_card_selected_and_then(menu);
                found(&mut h, if only_in_models { "Shop" } else { "Loan" });
                assert!(!has_id(&h, menu.2), "{case}: closed");
                if only_in_models {
                    acts_on_the_row(&mut h, &shop, pressed, &case);
                } else {
                    acts_on_the_diagram(&mut h, &d, std::slice::from_ref(&card), pressed, &case);
                }
            }
        }
    }
}

#[test]
fn what_the_search_selects_has_the_keys_though_the_menu_of_an_association_was_open() {
    let Packages { mut h, d, card, .. } = a_package_diagram();
    let package = the_package(&h);
    let class = run(&mut h, "uml.class.add", json!({ "name": "Contract", "package": package }));
    let association = run(&mut h, "uml.association.add-nary", json!({ "classes": [class, class, class] }));
    let diamond = place(&mut h, &d, &association, 700, 200);
    opens_the_menu_of(&mut h, &node_id(&diamond));
    let row = "workspace.canvas.menu.add-end";
    assert!(has_id(&h, row), "its menu shows");
    found(&mut h, "Loan");
    assert!(!has_id(&h, row), "closed");
    acts_on_the_diagram(&mut h, &d, &[card], Key::ArrowDown, "the menu of an association");
}

fn leaves_a_dependency_without_its_supplier(h: &mut Window) {
    let canvas = rect_of(h, "workspace.canvas");
    let card = rect_of(h, &the_card(h)).center();
    relate_from(h, uml_relate::Relate::Dependency, card, canvas.right_bottom() - egui::vec2(230.0, 60.0));
}

fn leaves_a_dependency_there_is_already(h: &mut Window) {
    use archforge_mof::Uuid;
    let card = the_card(h).strip_prefix("workspace.canvas.node.").and_then(Uuid::parse).unwrap();
    let canvas = &mut h.state_mut().canvas;
    canvas.reuse = Some(archforge_shell_api::relationship_reuse::Chooser {
        title: "Dependency".to_string(),
        kind: "dependency",
        candidates: Vec::new(),
        reason: None,
        restore: Vec::new(),
        diagram: canvas.active.unwrap(),
        source: card,
        target: card,
    });
}

fn leaves_a_link_two_associations_fit(h: &mut Window) {
    let d = h.state().canvas.active.unwrap().to_string();
    let package = the_package(h);
    let person = run(h, "uml.class.add", json!({ "name": "Person", "package": package }));
    let cards = [("don", 100), ("jim", 500)].map(|(name, x)| {
        let object = run(h, "uml.object.add", json!({ "name": name, "package": package, "classifiers": [person] }));
        place(h, &d, &object, x, 420)
    });
    for name in ["parents", "mentoring"] {
        run(h, "uml.association.add", json!({ "from": person, "to": person, "name": name }));
    }
    h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Connect("object-link");
    h.run_steps(2);
    let [from, to] = cards.map(|card| rect_of(h, &node_id(&card)).center());
    drag(h, from, to);
}

const WAITING: [(&str, Opens, &str, Option<&str>); 3] = [
    (
        "a dependency without its supplier",
        leaves_a_dependency_without_its_supplier,
        "workspace.canvas.dependency.create.class",
        Some("Add dependency"),
    ),
    ("a link two associations fit", leaves_a_link_two_associations_fit, "workspace.canvas.link.association.0", Some("Add link")),
    ("a dependency there is already", leaves_a_dependency_there_is_already, archforge_shell_api::relationship_reuse::ID, None),
];

fn waits_for_its_answer_after(case: &str, then: impl Fn(&mut Window)) {
    for (line, leaves, answer, step) in WAITING {
        let case = format!("{line}, {case}");
        let Packages { mut h, .. } = a_package_diagram();
        leaves(&mut h);
        h.run_steps(2);
        assert!(has_id(&h, answer), "{case}: it waits");
        then(&mut h);
        assert!(has_id(&h, answer), "{case}: it still waits");
        does_nothing(&mut h, Key::Delete, &case);
        if step.is_some() {
            press(&mut h, answer);
            h.run_steps(2);
            assert_eq!(undo_label(&h).as_deref(), step, "{case}: drawn once answered");
        }
    }
}

#[test]
fn a_line_that_waits_for_an_answer_is_kept_by_a_choice_in_the_search() {
    waits_for_its_answer_after("a choice in the search", |h| {
        found(h, "Loan");
        assert_eq!(selected(h).len(), 1);
    });
}

const OPENS_THE_MENU_BAR: [(Key, Modifiers); 2] = [(Key::F10, Modifiers::NONE), (Key::E, Modifiers::ALT)];

fn opens_and_puts_away_the_menu_bar(h: &mut Window, (pressed, held): (Key, Modifiers)) {
    key(h, pressed, held);
    h.run_steps(2);
    assert!(open_title(h.state()).is_some(), "{pressed:?} opens the menu bar");
    tap(h, Key::Escape);
    h.run_steps(3);
    assert!(open_title(h.state()).is_none(), "Escape puts it away");
}

#[test]
fn a_line_that_waits_for_an_answer_is_kept_by_the_menu_bar() {
    for opens in OPENS_THE_MENU_BAR {
        waits_for_its_answer_after(&format!("{:?}", opens.0), |h| opens_and_puts_away_the_menu_bar(h, opens));
    }
}

#[test]
fn a_question_that_waits_has_the_keys_until_it_is_put_away() {
    for (line, leaves, answer, _) in WAITING {
        for by in ["the search", "an agent", "an agent after the search"] {
            for pressed in [Key::Delete, Key::F2, Key::ArrowDown] {
                let case = format!("{line}, a package chosen by {by}, {pressed:?}");
                let Packages { mut h, shop, .. } = a_package_diagram();
                leaves(&mut h);
                h.run_steps(2);
                if by != "an agent" {
                    found(&mut h, if by == "the search" { "Shop" } else { "Loan" });
                }
                if by != "the search" {
                    select(&mut h, &[&shop]);
                    h.run_steps(2);
                }
                assert!(has_id(&h, answer) && selected(&h) == [shop.clone()], "{case}: it waits");
                does_nothing(&mut h, pressed, &case);
                assert!(has_id(&h, answer), "{case}: it still waits");
                tap(&mut h, Key::Escape);
                h.run_steps(2);
                assert!(!has_id(&h, answer), "{case}: put away");
                if by == "the search" && selected(&h) == [shop.clone()] {
                    acts_on_the_row(&mut h, &shop, pressed, &format!("{case}, the question put away"));
                }
            }
        }
    }
}

#[test]
fn a_row_of_models_pressed_while_a_question_waits_puts_it_away_and_has_the_keys() {
    for (line, leaves, answer, _) in WAITING {
        for pressed in [Key::Delete, Key::F2, Key::ArrowDown] {
            let case = format!("{line}, {pressed:?}");
            let Packages { mut h, shop, .. } = a_package_diagram();
            leaves(&mut h);
            h.run_steps(2);
            assert!(has_id(&h, answer), "{case}: it waits");
            press(&mut h, &row(&shop));
            h.run_steps(2);
            assert!(!has_id(&h, answer), "{case}: put away");
            acts_on_the_row(&mut h, &shop, pressed, &case);
        }
    }
}

const COLOUR_CODE: &str = "workspace.appearance.picker.code";

fn colour_code(h: &Window) -> Option<String> {
    h.state().panels.picker.as_ref().map(|picker| picker.code.clone())
}

fn types_a_colour_code(h: &mut Window) {
    shows_panel(h, Panel::Appearance, OWN_COLOUR);
    h.run_steps(2);
    press(h, COLOUR_CODE);
    key(h, Key::A, Modifiers::COMMAND);
    typed(h, "#12ab34");
    h.run_steps(2);
}

fn has_the_keyboard(h: &Window, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(id)))
}

#[test]
fn the_menu_bar_put_away_gives_the_keyboard_back_to_the_menu_it_was_opened_from() {
    let menus: [(&str, Opens, &str); 3] = [
        ("the colour picker", types_a_colour_code, COLOUR_CODE),
        (
            "Chat's agent and model",
            |h| {
                opens_the_agent_and_model_menu(h);
                tab_to(h, "workspace.chat.badge.1");
            },
            "workspace.chat.badge.1",
        ),
        (
            "More tools",
            |h| {
                press(h, MORE_TOOLS);
                tap(h, Key::ArrowDown);
            },
            "workspace.tools.more-tools.model.class",
        ),
    ];
    for (menu, reaches, control) in menus {
        for opens in OPENS_THE_MENU_BAR {
            let case = format!("{menu}, {:?}", opens.0);
            let Packages { mut h, card, .. } = a_package_diagram();
            press(&mut h, &node_id(&card));
            reaches(&mut h);
            assert!(has_the_keyboard(&h, control), "{case}");
            opens_and_puts_away_the_menu_bar(&mut h, opens);
            assert!(has_the_keyboard(&h, control), "{case}: where it was");
            does_nothing(&mut h, Key::Backspace, &case);
            assert_eq!(colour_code(&h).as_deref(), (control == COLOUR_CODE).then_some("#12ab3"), "{case}");
        }
    }
}

fn chooses_in_the_edit_menu(h: &mut Window, row: &str) {
    key(h, Key::E, Modifiers::ALT);
    for _ in 0..12 {
        if menu_row(h.state()) == Some(row) {
            break;
        }
        tap(h, Key::ArrowDown);
    }
    assert_eq!(menu_row(h.state()), Some(row));
    tap(h, Key::Enter);
    h.run_steps(4);
}

#[test]
fn the_edit_menu_opened_by_keyboard_acts_on_the_colour_code_being_typed() {
    let typing = || {
        let Packages { mut h, card, .. } = a_package_diagram();
        press(&mut h, &node_id(&card));
        types_a_colour_code(&mut h);
        h
    };
    let mut h = typing();
    chooses_in_the_edit_menu(&mut h, SELECT_ALL);
    typed(&mut h, "#ff0000");
    assert_eq!(colour_code(&h).as_deref(), Some("#ff0000"), "Select all");
    let mut h = typing();
    chooses_in_the_edit_menu(&mut h, "edit.undo");
    assert!(colour_code(&h).is_some_and(|code| code != "#12ab34"), "Undo");
}

const HOLD_THE_EDIT_MENU: [&str; 4] = ["More tools", "the menu of a conversation", "the menu of a card", "the + of Models"];

#[test]
fn select_all_of_the_edit_menu_acts_on_the_diagram_behind_an_open_menu() {
    let ways: [(&str, Opens); 3] = [
        ("its shortcut", |h| key(h, Key::A, Modifiers::COMMAND)),
        ("the keyboard", |h| chooses_in_the_edit_menu(h, SELECT_ALL)),
        ("the mouse", |h| {
            press(h, "strip.menu.edit");
            press(h, &format!("strip.menu.row.{SELECT_ALL}"));
        }),
    ];
    for (by, chooses) in ways {
        for menu in MENUS.into_iter().filter(|menu| by == "the mouse" || !HOLD_THE_EDIT_MENU.contains(&menu.0)) {
            for pressed in [Key::ArrowDown, Key::Delete] {
                let case = format!("{}, by {by}, {pressed:?}", menu.0);
                let Packages { mut h, d, card, .. } = a_card_selected_and_then(menu);
                let beside = note(&mut h, &d, (600, 500));
                h.run_steps(2);
                chooses(&mut h);
                h.run_steps(2);
                assert_eq!(selected(&h).len(), 2, "{case}: the class and the note");
                if has_id(&h, menu.2) {
                    does_nothing(&mut h, pressed, &format!("{case}, still open"));
                    tap(&mut h, Key::Escape);
                }
                assert!(!has_id(&h, menu.2), "{case}: closed");
                tap(&mut h, Key::Escape);
                acts_on_the_diagram(&mut h, &d, &[card, beside], pressed, &case);
            }
        }
    }
}

#[test]
fn a_menu_left_open_behind_a_list_or_a_dialog_closes_with_the_next_escape() {
    let searching = |h: &Window| h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id("workspace.header.search.input")));
    let overs: [(&str, (Key, Modifiers), &dyn Fn(&Window) -> bool); 3] = [
        ("the search", (Key::K, Modifiers::COMMAND), &searching),
        ("the version list", (Key::H, CTRL_SHIFT), &|h| has_id(h, "workspace.header.version.filter")),
        ("Settings", (Key::Comma, Modifiers::COMMAND), &|h| h.state().settings.is_some()),
    ];
    for (over, keys, shows) in overs {
        for menu in MENUS {
            let case = format!("{over} over {}", menu.0);
            let Packages { mut h, d, card, .. } = a_card_selected_and_then(menu);
            key(&mut h, keys.0, keys.1);
            h.run_steps(3);
            assert!(shows(&h), "{case}");
            for open in [true, false] {
                tap(&mut h, Key::Escape);
                h.run_steps(2);
                assert!(!shows(&h) && has_id(&h, menu.2) == open, "{case}: first what lies over it, then the menu");
            }
            tap(&mut h, Key::Escape);
            acts_on_the_diagram(&mut h, &d, &[card], Key::ArrowDown, &case);
        }
    }
}

#[test]
fn a_diagram_created_by_keyboard_closes_a_menu_left_open() {
    for menu in MENUS {
        let Packages { mut h, d, .. } = a_card_selected_and_then(menu);
        open_new_diagram(h.state_mut(), archforge_uml::STRUCTURE_DIAGRAM);
        h.run_steps(3);
        for id in ["workspace.new-diagram.continue", "workspace.new-diagram.continue", "workspace.new-diagram.create"] {
            if has_id(&h, id) {
                h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(id)));
                h.run_steps(2);
                tap(&mut h, Key::Enter);
                h.run_steps(3);
            }
        }
        let shown = h.state().canvas.active.unwrap().to_string();
        assert!(h.state().diagrams.new.is_none() && shown != d, "{}: another diagram shows", menu.0);
        assert!(!has_id(&h, menu.2), "{}: closed once a diagram is created", menu.0);
    }
}

#[test]
fn escape_closes_the_agent_and_model_menu_of_chat_alone() {
    for by_keyboard in [false, true] {
        for pressed in [Key::ArrowDown, Key::F2, Key::Delete] {
            let case = format!("opened by keyboard: {by_keyboard}, {pressed:?}");
            let (mut h, _) = a_row_clicked_and_then(AGENT_AND_MODEL, false);
            if by_keyboard {
                press(&mut h, AGENT_AND_MODEL);
                h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(AGENT_AND_MODEL)));
                h.run_steps(2);
                tap(&mut h, Key::Enter);
                h.run_steps(2);
            }
            assert!(shows(&h, AGENT_AND_MODEL), "{case}");
            tap(&mut h, Key::Escape);
            h.run_steps(2);
            assert!(!shows(&h, AGENT_AND_MODEL), "{case}: closed");
            let [loan] = &selected(&h)[..] else { panic!("{case}: its row stays selected") };
            acts_on_the_row(&mut h, loan, pressed, &case);
        }
    }
    let Packages { mut h, .. } = a_package_diagram();
    opens_the_agent_and_model_menu(&mut h);
    tab_to(&mut h, "workspace.chat.badge.1");
    tap(&mut h, Key::Escape);
    h.run_steps(2);
    let on_its_button = h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(AGENT_AND_MODEL)));
    assert!(!shows(&h, AGENT_AND_MODEL) && on_its_button, "from one of its rows the keyboard goes back to its button");
}

#[test]
fn select_all_stays_off_while_a_list_of_properties_takes_what_is_typed() {
    let (mut h, [loan, ..]) = a_class_on_its_diagram(Panel::Properties);
    select(&mut h, &[&loan]);
    press(&mut h, "workspace.properties.stereotypes.add");
    typed(&mut h, "pa");
    assert!(!actions::available(h.state(), SELECT_ALL));
    key(&mut h, Key::A, Modifiers::COMMAND);
    h.run_steps(2);
    assert!(menu_open(&h) && selected(&h) == [loan], "the list stays open, and nothing else is selected");
}

#[test]
fn one_escape_closes_the_menu_of_the_toolbar_and_the_next_the_agent_and_model_menu() {
    for (menu, opens, shows_it) in &MENUS[..2] {
        for on_a_row in [false, true] {
            let case = format!("{menu}, the keyboard on a row of Chat's menu: {on_a_row}");
            let Packages { mut h, .. } = a_package_diagram();
            shows_chat(&mut h);
            opens(&mut h);
            h.run_steps(2);
            tab_to(&mut h, AGENT_AND_MODEL);
            tap(&mut h, Key::Enter);
            h.run_steps(2);
            let row = "workspace.chat.badge.1";
            if on_a_row {
                tab_to(&mut h, row);
            }
            let open = |h: &Window| (has_id(h, shows_it), has_id(h, row));
            assert_eq!(open(&h), (true, true), "{case}");
            for (left, keyboard) in [((false, true), row), ((false, false), AGENT_AND_MODEL)] {
                tap(&mut h, Key::Escape);
                h.run_steps(2);
                assert_eq!(open(&h), left, "{case}");
                assert_eq!(has_the_keyboard(&h, keyboard), on_a_row, "{case}: {keyboard}");
            }
        }
    }
}

#[test]
fn escape_closes_the_agent_and_model_menu_before_it_puts_the_tool_away() {
    use archforge_shell_api::canvas::Tool;
    let Packages { mut h, .. } = a_package_diagram();
    press(&mut h, "workspace.tools.note");
    opens_the_agent_and_model_menu(&mut h);
    h.run_steps(2);
    for then in [Tool::Note, Tool::Select] {
        tap(&mut h, Key::Escape);
        h.run_steps(2);
        assert!(!shows(&h, AGENT_AND_MODEL) && h.state().canvas.tool == then, "first the menu, then the tool in hand");
    }
}

#[test]
fn an_open_menu_of_chat_or_the_toolbar_keeps_the_keys_from_the_diagram() {
    for (menu, opens, shows) in &MENUS[..3] {
        for canvas_first in [false, true] {
            for pressed in [Key::ArrowDown, Key::ArrowRight, Key::F2, Key::Delete, Key::Backspace] {
                let case = format!("{menu}, the canvas clicked before: {canvas_first}, {pressed:?}");
                let Packages { mut h, loan, .. } = a_package_diagram();
                if canvas_first {
                    canvas_click(&mut h);
                }
                press(&mut h, &row(&loan));
                opens(&mut h);
                h.run_steps(2);
                does_nothing(&mut h, pressed, &case);
                assert!(has_id(&h, shows), "{case}: still open");
            }
        }
    }
}

#[test]
fn a_press_on_the_title_strip_or_the_header_leaves_the_row_of_models_its_keys() {
    let empty_part = |h: &Window, beside: &str| rect_of(h, beside).left_center() - egui::vec2(8.0, 0.0);
    let on = |h: &Window, id: &str| rect_of(h, id).center();
    type At<'a> = &'a dyn Fn(&Window) -> egui::Pos2;
    let presses: [(&str, At<'_>); 8] = [
        ("the search field", &|h| on(h, SEARCH)),
        ("the version chip", &|h| on(h, VERSIONS)),
        ("Settings", &|h| on(h, "workspace.header.account")),
        ("About", &|h| on(h, "workspace.header.help")),
        ("the project's own tab", &|h| on(h, "workspace.header.project.0")),
        ("an empty part of the header", &|h| empty_part(h, VERSIONS)),
        ("the switch of appearance", &|h| on(h, "strip.theme")),
        ("an empty part of the title strip", &|h| empty_part(h, "strip.theme")),
    ];
    for (press_on, at) in presses {
        for pressed in [Key::F2, Key::Delete] {
            let case = format!("{press_on}, {pressed:?}");
            let Drawn { a: Actors { mut h, member, .. }, .. } = drawn();
            press(&mut h, &row(&member));
            let at = at(&h);
            click(&mut h, at);
            h.run_steps(2);
            tap(&mut h, Key::Escape);
            h.run_steps(2);
            acts_on_the_row(&mut h, &member, pressed, &case);
        }
    }
}

#[test]
fn a_press_on_the_tabs_or_the_toolbar_takes_the_keys_from_the_row_of_models() {
    type At = fn(&Window, &str) -> egui::Pos2;
    let presses: [(&str, At); 3] = [
        ("an empty part of the tabs", |h, lending| rect_of(h, &format!("workspace.tabs.{lending}")).right_center() + egui::vec2(60.0, 0.0)),
        ("the grid button", |h, _| rect_of(h, "workspace.tools.grid").center()),
        ("the select tool", |h, _| rect_of(h, "workspace.tools.select").center()),
    ];
    for (press_on, at) in presses {
        for pressed in [Key::F2, Key::Delete, Key::ArrowDown] {
            let Drawn { a: Actors { mut h, member, lending, .. }, figure, .. } = drawn();
            press(&mut h, &row(&member));
            let at = at(&h, &lending);
            click(&mut h, at);
            acts_on_the_diagram(&mut h, &lending, &[figure], pressed, &format!("{press_on}, {pressed:?}"));
        }
    }
}

fn tab_to(h: &mut Window, id: &str) {
    let wanted = archforge_ui_egui::widgets::egui_id(id);
    for _ in 0..400 {
        if h.ctx.memory(|m| m.has_focus(wanted)) {
            return;
        }
        tap(h, Key::Tab);
    }
    panic!("Tab never comes to {id}");
}

#[test]
fn tab_past_the_filter_leaves_the_keys_to_the_figure_clicked() {
    for pressed in [Key::ArrowDown, Key::F2, Key::Delete] {
        let Drawn { a: Actors { mut h, lending, .. }, figure, .. } = drawn();
        press(&mut h, &node_id(&figure));
        for id in [FILTER, "workspace.properties.name"] {
            tab_to(&mut h, id);
        }
        tap(&mut h, Key::Enter);
        h.run_steps(2);
        acts_on_the_diagram(&mut h, &lending, &[figure], pressed, &format!("{pressed:?}"));
    }
}

#[test]
fn what_is_typed_in_the_filter_reached_with_tab_gives_the_row_found_the_keys() {
    for pressed in [Key::F2, Key::Delete] {
        let Drawn { a: Actors { mut h, member, .. }, figure, .. } = drawn();
        press(&mut h, &node_id(&figure));
        tab_to(&mut h, FILTER);
        typed(&mut h, "Member");
        tap(&mut h, Key::Enter);
        acts_on_the_row(&mut h, &member, pressed, &format!("{pressed:?}"));
    }
}

#[test]
fn enter_held_down_on_another_control_opens_no_name_in_models() {
    let controls: [(&str, Opens); 5] = [
        ("the name in Properties", |h| {
            tab_to(h, "workspace.properties.name");
            typed(h, "due");
        }),
        ("a new attribute", |h| {
            tab_to(h, "workspace.properties.attributes.add");
            tap(h, Key::Enter);
            h.run_steps(3);
            typed(h, "due");
        }),
        ("Chat's agent and model", |h| {
            opens_the_agent_and_model_menu(h);
            tab_to(h, "workspace.chat.badge.1");
        }),
        ("the rest of the toolbar", |h| {
            opens_the_rest_of_the_toolbar(h);
            tab_to(h, "workspace.tools.grid");
        }),
        ("Settings", |h| {
            key(h, Key::Comma, Modifiers::COMMAND);
            h.run_steps(2);
            tab_to(h, "settings.close");
        }),
    ];
    for (on, reaches) in controls {
        let Packages { mut h, loan, .. } = a_package_diagram();
        h.state_mut().state.show_panel(Panel::Properties);
        press(&mut h, &row(&loan));
        reaches(&mut h);
        hold_down(&mut h, Key::Enter, |h| assert!(!has_id(h, NAME_IN_MODELS), "{on}"));
        let_go(&mut h, Key::Enter);
        assert_eq!(selected(&h), [loan], "{on}: its row stays selected");
    }
}

fn on_effective_contents() -> (Window, [String; 3]) {
    let Drawn { a: Actors { mut h, made, .. }, .. } = drawn();
    let d = structure(&mut h, &made["Services"], "Classes");
    let card = place(&mut h, &d, &made["Loan"], 300, 200);
    let skill = run(&mut h, "skill.add", json!({ "name": "Rules", "body": "Be kind." }));
    open(&mut h, &skill);
    open(&mut h, &d);
    press(&mut h, "workspace.canvas.effective.toggle");
    h.run_steps(3);
    assert!(has_id(&h, "workspace.canvas.effective.status") && !h.state().canvas.focused);
    (h, [made["Loan"].clone(), card, skill])
}

#[test]
fn what_an_agent_selects_has_the_keys_in_models_while_effective_contents_show() {
    for pressed in [Key::Delete, Key::F2, Key::ArrowDown, Key::ArrowUp] {
        let (mut h, [loan, ..]) = on_effective_contents();
        select(&mut h, &[&loan]);
        h.run_steps(2);
        acts_on_the_row(&mut h, &loan, pressed, &format!("{pressed:?}"));
        assert_eq!(h.state().canvas.notice, None, "{pressed:?}: nothing refused");
    }
}

#[test]
fn effective_contents_keep_the_keys_once_they_were_clicked() {
    for pressed in [Key::Delete, Key::F2, Key::ArrowDown] {
        let (mut h, [loan, card, skill]) = on_effective_contents();
        canvas_click(&mut h);
        select(&mut h, &[&loan]);
        h.run_steps(2);
        let was = bounds(&h, &card);
        does_nothing(&mut h, pressed, &format!("{pressed:?}"));
        assert_eq!(bounds(&h, &card), was, "{pressed:?}");
        assert_eq!(h.state().canvas.notice.as_deref(), Some("Effective contents are read only; nothing was changed."), "{pressed:?}");
        open(&mut h, &skill);
        acts_on_the_row(&mut h, &loan, Key::Delete, &format!("{pressed:?}, then a skill"));
    }
}
