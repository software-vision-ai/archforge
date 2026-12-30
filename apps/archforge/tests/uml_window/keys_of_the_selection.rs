use super::actor_figures::{Actors, RENAME, Window, drawing, empty, ends, figures, linked, node_id, note, open, place, read, selected, undo_label};
use super::actors::{agent, row};
use super::toolbars::press;
use super::use_case_contexts::{run, select, tap, typed, undo};
use super::*;
use archforge_ui_egui::{actions, testing::clear_to_leave};
use egui::{Key, Modifiers};
use serde_json::json;

const SELECT_ALL: &str = "edit.select-all";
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
            let on = rect_of(&h, &row(&made["Loan"])).center();
            let below = egui::pos2(on.x, rect_of(&h, "workspace.canvas").bottom() - 30.0);
            click(&mut h, if beside { below } else { on });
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
    let below = egui::pos2(rect_of(&h, &row(&member)).center().x, rect_of(&h, "workspace.canvas").bottom() - 30.0);
    click(&mut h, below);
    assert!(selected(&h).is_empty());
    tap(&mut h, Key::ArrowDown);
    assert_eq!(selected(&h).len(), 1, "with nothing selected anywhere the arrows still enter the tree");
}

#[test]
fn enter_finishes_a_drawing_after_a_click_beside_the_rows_of_models() {
    let (mut h, made, _) = drawing(3);
    let below = egui::pos2(rect_of(&h, &row(&made["Loan"])).center().x, rect_of(&h, "workspace.canvas").bottom() - 30.0);
    click(&mut h, below);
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
                press(&mut h, "workspace.explorer.filter");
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
    press(&mut h, "workspace.explorer.filter");
    typed(&mut h, "Loan");
    tap(&mut h, Key::Escape);
    assert!(!has_id(&h, &row(&member)) && selected(&h) == [member.clone()]);
    tap(&mut h, Key::Delete);
    assert_eq!((asks(&h), read(&mut h, &lending).len()), (false, 1), "off the diagram, and the actor stays");
    assert!(has_id(&h, &row(&member)) || !h.state().explorer.filter.is_empty());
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
                        key(&mut h, Key::K, Modifiers::COMMAND);
                        h.run_steps(2);
                        typed(&mut h, words);
                        h.run_steps(3);
                        tap(&mut h, Key::Enter);
                        h.run_steps(4);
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
                key(&mut h, Key::K, Modifiers::COMMAND);
                h.run_steps(2);
                typed(&mut h, "Loan");
                h.run_steps(3);
                tap(&mut h, Key::Enter);
                h.run_steps(4);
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
    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Classes" });
    let d = run(&mut h, "diagram.add", p);
    let card = place(&mut h, &d, &made["Loan"], 300, 200);
    open(&mut h, &d);
    select(&mut h, &[&made["Loan"]]);
    let was = bounds(&h, &card);
    tap(&mut h, Key::ArrowRight);
    assert_eq!(bounds(&h, &card), (was.0 + 1.0, was.1));
}
