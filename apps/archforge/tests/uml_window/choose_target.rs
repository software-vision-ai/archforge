use super::actor_figures::{RENAME, Window, added_goal, id, notice, open, place, redo, retype, selected, undo_label, with_japanese_and_chinese};
use super::actor_properties::{ENDS_AS_IT_WAS, begin_hold, end_hold, focus, outlined};
use super::actors::{agent, row};
use super::choose_system::reached_in;
use super::effective::cut_short;
use super::include_drawing::{a_thousand, button, drag_begun, include, take_include};
use super::include_lines::{included, includes, reserving};
use super::new_actor::{as_before, rows_under, value};
use super::new_diagram::keyboard;
use super::participation_lines::{KINDS, LONG, Lending, arm, edges, on, text};
use super::participation_properties::{called, has_keyboard, off, there};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, run, select, slowest, tap, typed, undo, with_store};
use super::*;
use archforge_shell_api::canvas::Tool;
use archforge_ui_egui::actions::available;
use archforge_ui_egui::testing::{said, unnamed};
use archforge_uml as u;
use egui::{Event, Key, Modifiers, Rect, vec2};
use serde_json::json;
use uml_relate::Relate;

const TOOL: &str = "workspace.tools.relationship";
const SEARCH: &str = "workspace.choose-target.search";
const ROW: &str = "workspace.choose-target.row";
const NONE: &str = "workspace.choose-target.row.none";
const HEADING: &str = "workspace.choose-target.heading";
const GONE: &str = "workspace.choose-target.gone";
const KEYS: &str = "workspace.choose-target.keys";
const HELD: &str = "workspace.choose-target.held";
const CANCEL: &str = "workspace.choose-target.cancel";
const INCLUDE: &str = "workspace.choose-target.confirm";

const SERVICES: &str = "Commerce platform › Services";
const IN_HAND: Tool = Tool::Connect("relationship");
const NO_LONGER: &str = "The chosen use case is no longer on this diagram.";
const NO_SOURCE: &str = "The including use case is no longer on this diagram, so nothing was included.";
const NO_DIAGRAM: &str = "The diagram was removed, so nothing was included.";

fn goal(name: &str) -> String {
    let owner = match name {
        "Find a copy" => format!("{SERVICES} › Desk"),
        "Look up a shelf" => format!("{SERVICES} › Rooms"),
        _ => SERVICES.to_string(),
    };
    format!("{name} · {owner}")
}

fn because(name: &str, why: &str) -> String {
    format!("{} · {why}", goal(name))
}

fn others() -> Vec<String> {
    ["Check availability", "Find a copy", "Look up a shelf", "Renew a loan"].map(goal).into()
}

fn is_open(h: &Window) -> bool {
    there(h, SEARCH)
}

fn listed(h: &Window) -> Vec<String> {
    rows_under(h, ROW).into_iter().map(|(_, said)| said).collect()
}

fn reached(h: &Window) -> Option<String> {
    reached_in(h, SEARCH, ROW)
}

fn row_saying(h: &Window, said: &str) -> String {
    let rows = rows_under(h, ROW);
    rows.iter().find(|(_, row)| row == said).unwrap_or_else(|| panic!("no {said}: {rows:?}")).0.clone()
}

fn ready(h: &mut Window, goal: &str) {
    take_include(h);
    arm(h);
    select(h, &[goal]);
    h.ctx.memory_mut(|m| m.focused().into_iter().for_each(|held| m.surrender_focus(held)));
    h.run();
}

fn opened(l: &mut Lending, from: &str) {
    ready(&mut l.h, &l.made[from]);
    tap(&mut l.h, Key::Enter);
    assert!(is_open(&l.h), "Enter opens it: {:?}", notice(&l.h));
}

fn on_the_canvas_with(h: &Window, line: &str, at: &str) {
    assert!(!is_open(h), "{at}: it is closed");
    assert_eq!((h.state().canvas.tool, h.state().canvas.focused, keyboard(h)), (Tool::Select, true, None), "{at}: the canvas has the keyboard");
    assert_eq!((selected(h), notice(h)), (vec![line.to_string()], None), "{at}: its line is selected");
}

fn the_include(h: &Window) -> String {
    let st = doc(h);
    let made: Vec<_> = st.alive().filter(|o| st.class_of(*o).ok() == Some(u::INCLUDE)).collect();
    let [one] = made[..] else { panic!("one include: {}", made.len()) };
    st.uuid(one).unwrap().to_string()
}

#[test]
fn enter_lists_the_goals_of_the_diagram_and_includes_the_one_chosen_as_a_drag_does() {
    in_both_appearances(|theme| {
        let dragged = {
            let Lending { mut h, nodes, .. } = reserving(theme, SIZE);
            include(&mut h, &nodes["Reserve a book"], &nodes["Look up a shelf"]);
            (rows_now(&h), undo_label(&h), selected(&h), notice(&h), h.state().canvas.tool)
        };
        for way in ["Enter in the field", "Enter on Include", "a click on Include"] {
            let at = format!("{theme:?}, {way}");
            let mut l = reserving(theme, SIZE);
            let (rows, label) = (rows_now(&l.h), undo_label(&l.h));
            opened(&mut l, "Reserve a book");
            let Lending { mut h, made, d, .. } = l;
            for words in ["Include a use case", "From Reserve a book", "Find a use case", "Choose the included goal", "Cancel", "Include"] {
                assert!(painted_has(&h, words), "{at}: {words} in {:?}", painted(&h));
            }
            assert_eq!(called(&h, KEYS), "↑ ↓ Choose a goal, Enter Include, Esc Cancel", "{at}");
            assert_eq!((listed(&h), reached(&h)), (others(), Some(goal("Check availability"))), "{at}");
            assert!(has_keyboard(&h, SEARCH) && h.state().canvas.tool == IN_HAND, "{at}");
            assert_eq!((cut_short(&h), unnamed(&h)), (Vec::new(), Vec::new()), "{at}");
            as_before(&h, &rows, &label, &at);

            tap(&mut h, Key::ArrowDown);
            tap(&mut h, Key::ArrowDown);
            assert_eq!(reached(&h), Some(goal("Look up a shelf")), "{at}");
            tap(&mut h, Key::ArrowUp);
            assert_eq!(reached(&h), Some(goal("Find a copy")), "{at}");
            typed(&mut h, "shelf rooms");
            assert_eq!((listed(&h), reached(&h)), (vec![goal("Look up a shelf")], Some(goal("Look up a shelf"))), "{at}");
            match way {
                "Enter in the field" => tap(&mut h, Key::Enter),
                "a click on Include" => press(&mut h, INCLUDE),
                _ => {
                    for stop in [CANCEL, INCLUDE, SEARCH, CANCEL, INCLUDE] {
                        tap(&mut h, Key::Tab);
                        assert!(has_keyboard(&h, stop) && (stop == SEARCH || outlined(&h, stop)), "{at}: {stop}");
                    }
                    tap(&mut h, Key::Enter);
                }
            }
            on_the_canvas_with(&h, &the_include(&h), &at);
            let made_so = (rows_now(&h), undo_label(&h), selected(&h), notice(&h), h.state().canvas.tool);
            assert!(made_so == dragged, "{at}: what a drag makes, {:?}", undo_label(&h));
            assert_eq!(edges(&mut h, &d).len(), 1, "{at}: drawn once");
            key(&mut h, Key::Z, Modifiers::COMMAND);
            as_before(&h, &rows, &label, &format!("{at}, undone by its keys at once"));
            redo(&mut h);
            assert_eq!(includes(&h), 1, "{at}: {made:?}");
        }
    });
}

#[test]
fn keys_alone_reach_the_goal_the_tool_the_dialog_the_include_and_undo() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, .. } = reserving(theme, SIZE);
        take_include(&mut h);
        select(&mut h, &[]);
        let (rows, label) = (rows_now(&h), undo_label(&h));
        assert_eq!((h.state().canvas.tool, selected(&h).len(), keyboard(&h)), (Tool::Select, 0, None));
        let tab_to = |h: &mut Window, id: &str| {
            let stops = (0..200).take_while(|_| {
                tap(h, Key::Tab);
                !has_keyboard(h, id)
            });
            let stops = stops.count();
            assert!(has_keyboard(h, id), "{theme:?}: {id} within {stops} tabs");
        };
        tab_to(&mut h, &row(&made["Reserve a book"]));
        tap(&mut h, Key::Space);
        assert_eq!(selected(&h), [made["Reserve a book"].clone()], "{theme:?}");
        tab_to(&mut h, TOOL);
        tap(&mut h, Key::Enter);
        assert!(!is_open(&h) && h.state().canvas.tool == IN_HAND && has_keyboard(&h, TOOL), "{theme:?}: the first Enter takes the tool");
        tap(&mut h, Key::Enter);
        assert!(is_open(&h) && has_keyboard(&h, SEARCH), "{theme:?}: and the second opens the dialog");
        as_before(&h, &rows, &label, &format!("{theme:?}: the Enter that opens it includes nothing"));
        tap(&mut h, Key::ArrowDown);
        tap(&mut h, Key::Enter);
        on_the_canvas_with(&h, &the_include(&h), &format!("{theme:?}"));
        key(&mut h, Key::Z, Modifiers::COMMAND);
        as_before(&h, &rows, &label, &format!("{theme:?}: undone"));
    });
}

#[test]
fn leaving_the_dialog_makes_nothing_and_gives_the_keyboard_back() {
    in_both_appearances(|theme| {
        for from in [None, Some(TOOL)] {
            for way in ["Escape", "Escape on Include", "Cancel", "Enter on Cancel", "a click beside it"] {
                let at = format!("{theme:?}, {way}, from {from:?}");
                let Lending { mut h, made, .. } = reserving(theme, SIZE);
                let (rows, label) = (rows_now(&h), undo_label(&h));
                ready(&mut h, &made["Reserve a book"]);
                if let Some(button) = from {
                    focus(&mut h, button);
                }
                let (mut rows, mut label) = (rows, label);
                for agent_edits in [false, true] {
                    let at = format!("{at}, an agent edits meanwhile: {agent_edits}");
                    tap(&mut h, Key::Enter);
                    assert!(is_open(&h), "{at}");
                    if agent_edits {
                        added_goal(&mut h, &made["Services"], "Not on the diagram");
                        (rows, label) = (rows_now(&h), undo_label(&h));
                        select(&mut h, &[&made["Reserve a book"]]);
                    }
                    assert_eq!((value(&h, SEARCH), listed(&h)), (String::new(), others()), "{at}: it starts afresh");
                    typed(&mut h, "copy");
                    match way {
                        "Escape" => tap(&mut h, Key::Escape),
                        "Cancel" => press(&mut h, CANCEL),
                        "a click beside it" => {
                            let beside = rect_of(&h, "workspace.canvas").left_top() + vec2(30.0, 30.0);
                            click(&mut h, beside);
                        }
                        _ => {
                            tap(&mut h, Key::Tab);
                            assert!(has_keyboard(&h, CANCEL), "{at}");
                            if way == "Enter on Cancel" {
                                tap(&mut h, Key::Enter);
                            } else {
                                tap(&mut h, Key::Tab);
                                assert!(has_keyboard(&h, INCLUDE), "{at}");
                                tap(&mut h, Key::Escape);
                            }
                        }
                    }
                    h.run_steps(3);
                    assert!(!is_open(&h), "{at}");
                    as_before(&h, &rows, &label, &at);
                    assert_eq!((keyboard(&h).as_deref(), h.state().canvas.tool), (from, IN_HAND), "{at}");
                    assert_eq!((selected(&h), notice(&h)), (vec![made["Reserve a book"].clone()], None), "{at}");
                }
                tap(&mut h, Key::Escape);
                assert_eq!((h.state().canvas.tool, keyboard(&h)), (Tool::Select, None), "{at}: the next Escape puts the tool away");
            }
        }
    });
}

#[test]
fn goals_that_cannot_be_included_stand_last_with_the_reason_and_cannot_be_confirmed() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        included(&mut l, "Reserve a book", "Check availability");
        included(&mut l, "Look up a shelf", "Renew a loan");
        included(&mut l, "Renew a loan", "Reserve a book");
        let (rows, label) = (rows_now(&l.h), undo_label(&l.h));
        opened(&mut l, "Reserve a book");
        let Lending { mut h, .. } = l;
        let refused = [
            because("Check availability", "included already"),
            because("Look up a shelf", "would create a cycle"),
            because("Renew a loan", "would create a cycle"),
        ];
        let all: Vec<String> = [goal("Find a copy")].into_iter().chain(refused.clone()).collect();
        assert_eq!((listed(&h), cut_short(&h)), (all, Vec::new()), "{theme:?}");
        for why in ["included already", "would create a cycle"] {
            assert!(painted_has(&h, why), "{theme:?}: {:?}", painted(&h));
        }
        assert!(!off(&h, INCLUDE), "{theme:?}");
        for said_so in &refused {
            let at = format!("{theme:?}, {said_so}");
            tap(&mut h, Key::ArrowDown);
            assert_eq!(reached(&h).as_ref(), Some(said_so), "{at}");
            let (word, disabled, why) = said(&h, INCLUDE).unwrap();
            assert!(disabled && word == "Include" && said_so.ends_with(&format!(" · {why}")), "{at}: {why}");
            tap(&mut h, Key::Enter);
            press(&mut h, INCLUDE);
            for (held, stop) in [Modifiers::NONE, Modifiers::SHIFT].into_iter().flat_map(|held| [(held, CANCEL), (held, SEARCH)]) {
                key(&mut h, Key::Tab, held);
                assert!(has_keyboard(&h, stop), "{at}: Include is no stop, {:?}", keyboard(&h));
            }
            let row = row_saying(&h, said_so);
            press(&mut h, &row);
            assert!(is_open(&h) && reached(&h).as_ref() == Some(said_so), "{at}: a click reaches it and no more");
            as_before(&h, &rows, &label, &at);
        }
        tap(&mut h, Key::Tab);
        tap(&mut h, Key::ArrowUp);
        tap(&mut h, Key::ArrowUp);
        tap(&mut h, Key::ArrowUp);
        assert!(has_keyboard(&h, CANCEL) && reached(&h) == Some(goal("Find a copy")) && !off(&h, INCLUDE), "{theme:?}: the arrows go on");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, INCLUDE), "{theme:?}");
        tap(&mut h, Key::ArrowDown);
        h.run_steps(2);
        assert!(has_keyboard(&h, SEARCH), "{theme:?}: a button that is off gives the keyboard to the field");
        let free = row_saying(&h, &goal("Find a copy"));
        press(&mut h, &free);
        assert!(is_open(&h) && has_keyboard(&h, SEARCH), "{theme:?}: a click chooses, and Include includes");
        press(&mut h, INCLUDE);
        assert_eq!((is_open(&h), includes(&h)), (false, 4), "{theme:?}");
    });
}

#[test]
fn a_diagram_without_another_goal_says_so_and_what_to_do() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, .. } = reserving(theme, SIZE);
        let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Alone" }));
        open(&mut h, &d);
        place(&mut h, &d, &made["Reserve a book"], 100, 100);
        place(&mut h, &d, &made["Member"], 400, 100);
        ready(&mut h, &made["Reserve a book"]);
        let (rows, label) = (rows_now(&h), undo_label(&h));
        tap(&mut h, Key::Enter);
        read_out(&h, "This diagram shows no other use case. Cancel, and place the one to include on the diagram first.", NONE);
        assert_eq!((listed(&h).len(), reached(&h), cut_short(&h)), (0, None, Vec::new()), "{theme:?}");
        assert_eq!(said(&h, INCLUDE), Some(("Include".into(), true, "Choose the included goal".into())), "{theme:?}");
        for pressed in [Key::ArrowDown, Key::PageDown, Key::Enter] {
            tap(&mut h, pressed);
        }
        press(&mut h, INCLUDE);
        assert!(is_open(&h), "{theme:?}");
        as_before(&h, &rows, &label, &format!("{theme:?}"));
        place(&mut h, &d, &made["Find a copy"], 400, 300);
        assert_eq!((listed(&h), reached(&h)), (vec![goal("Find a copy")], None), "{theme:?}: one an agent places is offered");
        typed(&mut h, "harbour");
        read_out(&h, "No use case matches. Type another name or owner.", NONE);
        assert!(off(&h, INCLUDE) && cut_short(&h).is_empty(), "{theme:?}");
        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, "copy");
        tap(&mut h, Key::Enter);
        assert_eq!((is_open(&h), includes(&h)), (false, 1), "{theme:?}");
    });
}

fn unplaced(h: &mut Window, node: &str) {
    agent(h, "diagram.unplace", json!({ "nodes": [node] }));
}

#[test]
fn a_goal_that_goes_is_not_included_and_the_dialog_says_so() {
    in_both_appearances(|theme| {
        for way in ["taken off the diagram", "deleted"] {
            let at = format!("{theme:?}, {way}");
            let mut l = reserving(theme, SIZE);
            opened(&mut l, "Reserve a book");
            let Lending { mut h, made, nodes, d } = l;
            tap(&mut h, Key::ArrowDown);
            assert_eq!((reached(&h), called(&h, HEADING).as_str()), (Some(goal("Find a copy")), "Choose the included goal"), "{at}");
            match way {
                "deleted" => drop(agent(&mut h, "element.remove", json!({ "ids": [made["Find a copy"]] }))),
                _ => unplaced(&mut h, &nodes["Find a copy"]),
            }
            read_out(&h, NO_LONGER, GONE);
            assert!(painted_has(&h, NO_LONGER) && !there(&h, HEADING) && cut_short(&h).is_empty(), "{at}");
            assert_eq!((reached(&h), off(&h, INCLUDE)), (None, true), "{at}: no other one takes its place");
            let (rows, label) = (rows_now(&h), undo_label(&h));
            tap(&mut h, Key::Enter);
            press(&mut h, INCLUDE);
            assert!(is_open(&h) && there(&h, GONE), "{at}");
            as_before(&h, &rows, &label, &at);
            tap(&mut h, Key::ArrowDown);
            assert!(!there(&h, GONE) && there(&h, HEADING), "{at}: another one chosen");
            typed(&mut h, "shelf");
            tap(&mut h, Key::Enter);
            on_the_canvas_with(&h, &the_include(&h), &at);
            assert_eq!(edges(&mut h, &d).len(), 1, "{at}");
        }
    });
}

#[test]
fn the_choice_is_a_goal_whatever_an_agent_changes_beside_it() {
    let mut l = reserving(ThemeKind::Light, SIZE);
    opened(&mut l, "Reserve a book");
    let Lending { mut h, made, nodes, d } = l;
    tap(&mut h, Key::ArrowDown);
    tap(&mut h, Key::ArrowDown);
    let shelf = goal("Look up a shelf");
    assert_eq!(reached(&h).as_ref(), Some(&shelf));
    let asked = added_goal(&mut h, &made["Services"], "Ask a librarian");
    assert_eq!((listed(&h), reached(&h).as_ref()), (others(), Some(&shelf)), "a goal the diagram does not show is none of it");
    place(&mut h, &d, &asked, 700, 500);
    assert_eq!((listed(&h)[0].clone(), reached(&h).as_ref()), (goal("Ask a librarian"), Some(&shelf)), "one more above it");
    unplaced(&mut h, &nodes["Check availability"]);
    agent(&mut h, "uml.use-case.rename", json!({ "use_case": made["Find a copy"], "name": "Zoom in on a copy" }));
    assert_eq!(reached(&h).as_ref(), Some(&shelf), "others gone, and sorted elsewhere");
    agent(&mut h, "uml.use-case.rename", json!({ "use_case": made["Reserve a book"], "name": "Book ahead" }));
    assert!(painted_has(&h, "From Book ahead"));
    agent(&mut h, "uml.use-case.rename", json!({ "use_case": made["Look up a shelf"], "name": "Look it up" }));
    let now = format!("Look it up · {SERVICES} › Rooms");
    assert_eq!(reached(&h).as_ref(), Some(&now));
    let meanwhile =
        text(&agent(&mut h, "uml.include.add", json!({ "including": made["Look up a shelf"], "included": made["Reserve a book"] }))["id"]);
    assert_eq!((reached(&h), off(&h, INCLUDE)), (Some(format!("{now} · would create a cycle")), true), "an agent closes the way");
    let before = rows_now(&h);
    tap(&mut h, Key::Enter);
    assert!(is_open(&h) && *rows_now(&h) == *before);
    agent(&mut h, "element.remove", json!({ "ids": [meanwhile] }));
    assert_eq!((reached(&h), off(&h, INCLUDE)), (Some(now), false), "and opens it again");
    tap(&mut h, Key::Enter);
    on_the_canvas_with(&h, &the_include(&h), "the goal chosen first");
    let st = doc(&h);
    let (_, to) = u::inclusions::ends(st, st.by_uuid(id(&the_include(&h))).unwrap());
    assert_eq!(st.uuid(to.unwrap()).unwrap().to_string(), made["Look up a shelf"]);
}

#[test]
fn the_dialog_closes_and_says_why_when_its_source_or_its_diagram_goes() {
    in_both_appearances(|theme| {
        for (way, why) in [("the figure", NO_SOURCE), ("the use case", NO_SOURCE), ("the diagram", NO_DIAGRAM)] {
            for from in [None, Some(TOOL)] {
                let at = format!("{theme:?}, {way}, {from:?}");
                let Lending { mut h, made, nodes, d } = reserving(theme, SIZE);
                ready(&mut h, &made["Reserve a book"]);
                from.into_iter().for_each(|button| focus(&mut h, button));
                tap(&mut h, Key::Enter);
                assert!(is_open(&h), "{at}");
                match way {
                    "the figure" => unplaced(&mut h, &nodes["Reserve a book"]),
                    "the use case" => drop(agent(&mut h, "element.remove", json!({ "ids": [made["Reserve a book"]] }))),
                    _ => drop(agent(&mut h, "diagram.remove", json!({ "diagram": d }))),
                }
                assert!(!is_open(&h), "{at}");
                assert_eq!((notice(&h).as_deref(), keyboard(&h)), (Some(why), None), "{at}");
                read_out(&h, why, "workspace.canvas.notice");
                let rows = rows_now(&h);
                tap(&mut h, Key::Enter);
                assert!(*rows_now(&h) == *rows, "{at}: nothing is included");
                undo(&mut h);
                assert!(!is_open(&h), "{at}: it stays closed");
            }
        }
    });
}

#[test]
fn nothing_behind_the_dialog_is_reached() {
    const MENUS: [&str; 6] = ["model.actor", "model.use-case", "model.relate.association", "view.find", "view.models", "file.save"];
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        opened(&mut l, "Reserve a book");
        let Lending { mut h, made, .. } = l;
        assert_eq!(MENUS.into_iter().filter(|row| available(h.state(), row)).collect::<Vec<_>>(), Vec::<&str>::new(), "{theme:?}");
        let (rows, label, held) = (rows_now(&h), undo_label(&h), selected(&h));
        for stop in [SEARCH, CANCEL, INCLUDE] {
            assert!(has_keyboard(&h, stop), "{theme:?}: {stop}");
            let shown = painted(&h);
            for pressed in [Key::Delete, Key::Backspace, Key::F2, Key::V, Key::H, Key::N, Key::A] {
                key(&mut h, pressed, Modifiers::NONE);
            }
            for pressed in [Key::Z, Key::A, Key::D, Key::S, Key::F] {
                key(&mut h, pressed, Modifiers::COMMAND);
            }
            key(&mut h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
            for held in [Modifiers::SHIFT, Modifiers::COMMAND].into_iter().filter(|_| stop == SEARCH) {
                key(&mut h, Key::Enter, held);
            }
            let at = format!("{theme:?} on {stop}");
            assert!(is_open(&h) && painted(&h) == shown && has_keyboard(&h, stop), "{at}: {:?}", painted(&h));
            as_before(&h, &rows, &label, &at);
            assert_eq!((selected(&h), h.state().canvas.tool), (held.clone(), IN_HAND), "{at}");
            tap(&mut h, Key::Tab);
        }
        tap(&mut h, Key::Escape);
        assert_eq!((is_open(&h), h.state().canvas.tool, selected(&h)), (false, IN_HAND, vec![made["Reserve a book"].clone()]), "{theme:?}");
    });
}

fn held(h: &mut Window, pressed: bool) {
    h.event(Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

#[test]
fn a_key_held_down_takes_the_tool_and_goes_no_further() {
    let Lending { mut h, made, .. } = reserving(ThemeKind::Light, SIZE);
    take_include(&mut h);
    select(&mut h, &[&made["Reserve a book"]]);
    focus(&mut h, TOOL);
    (0..8).for_each(|_| held(&mut h, true));
    assert_eq!((h.state().canvas.tool, is_open(&h)), (IN_HAND, false), "held down, it takes the tool");
    held(&mut h, false);
    (0..8).for_each(|_| held(&mut h, true));
    assert_eq!((is_open(&h), includes(&h)), (true, 0), "and the next one opens the dialog alone");
    held(&mut h, false);
    held(&mut h, true);
    assert_eq!((is_open(&h), includes(&h)), (false, 1));
}

#[test]
fn only_include_in_hand_with_one_goal_of_the_diagram_opens_the_dialog() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, d } = reserving(theme, SIZE);
        let apart = added_goal(&mut h, &made["Services"], "Not on the diagram");
        let (goal, other, actor) = (&made["Reserve a book"], &made["Find a copy"], &made["Member"]);
        for from in [None, Some(TOOL)] {
            for (kind, chosen, opens) in [
                (Relate::Include, vec![goal], true),
                (Relate::Include, vec![&nodes["Reserve a book"]], true),
                (Relate::Include, vec![], false),
                (Relate::Include, vec![goal, other], false),
                (Relate::Include, vec![goal, actor], false),
                (Relate::Include, vec![actor], false),
                (Relate::Include, vec![&apart], false),
                (Relate::Association, vec![goal], false),
            ] {
                for held in [Modifiers::NONE, Modifiers::SHIFT] {
                    let at = format!("{theme:?}, {from:?}, {kind:?}, {chosen:?}, {held:?}");
                    ready(&mut h, goal);
                    uml_of_mut(h.state_mut()).use_case_relation = kind;
                    select(&mut h, &chosen.iter().map(|id| id.as_str()).collect::<Vec<_>>());
                    from.into_iter().for_each(|button| focus(&mut h, button));
                    key(&mut h, Key::Enter, held);
                    assert_eq!(is_open(&h), opens && held.is_none(), "{at}");
                    assert_eq!(h.state().canvas.tool, IN_HAND, "{at}");
                    if is_open(&h) {
                        tap(&mut h, Key::Escape);
                    }
                    assert_eq!((keyboard(&h).as_deref(), edges(&mut h, &d).len()), (from, 0), "{at}");
                }
            }
        }
        ready(&mut h, goal);
        h.state_mut().canvas.tool = Tool::Select;
        h.run();
        press(&mut h, TOOL);
        press(&mut h, TOOL);
        assert!(!is_open(&h) && h.state().canvas.tool == IN_HAND, "{theme:?}: a click on the tool in hand leaves it there");
    });
}

fn name_of(h: &Window, element: &str) -> String {
    archforge_core::name_of(doc(h), doc(h).by_uuid(id(element)).unwrap())
}

#[test]
fn the_enter_that_keeps_a_name_opens_nothing_and_the_next_one_opens_the_dialog() {
    const NEW: &str = "Reserve an e-book";
    in_both_appearances(|theme| {
        for (names, kept) in [(&[Some(NEW)][..], NEW), (&[None], "Reserve a book"), (&[Some(""), Some(NEW)], NEW)] {
            let at = format!("{theme:?}, {names:?}");
            let Lending { mut h, made, .. } = reserving(theme, SIZE);
            ready(&mut h, &made["Reserve a book"]);
            tap(&mut h, Key::F2);
            for name in names {
                assert!(there(&h, RENAME), "{at}");
                name.iter().for_each(|name| retype(&mut h, name));
                (0..4).for_each(|_| held(&mut h, true));
                held(&mut h, false);
                assert_eq!((is_open(&h), h.state().canvas.tool), (false, IN_HAND), "{at}: the Enter that ends {name:?}");
            }
            assert_eq!((there(&h, RENAME), name_of(&h, &made["Reserve a book"]).as_str()), (false, kept), "{at}");
            tap(&mut h, Key::Enter);
            assert!(is_open(&h) && painted_has(&h, &format!("From {kept}")), "{at}: the next one opens the dialog");
        }
    });
}

#[test]
fn escape_gives_a_name_and_the_tool_up_and_opens_nothing() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, .. } = reserving(theme, SIZE);
        ready(&mut h, &made["Reserve a book"]);
        tap(&mut h, Key::F2);
        retype(&mut h, "Reserve an e-book");
        tap(&mut h, Key::Escape);
        assert_eq!((there(&h, RENAME), name_of(&h, &made["Reserve a book"]).as_str()), (false, "Reserve a book"), "{theme:?}");
        assert_eq!((is_open(&h), h.state().canvas.tool), (false, Tool::Select), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert!(!is_open(&h), "{theme:?}: nothing is in hand");
        arm(&mut h);
        tap(&mut h, Key::Enter);
        assert!(is_open(&h), "{theme:?}");
    });
}

#[test]
fn the_enter_that_keeps_the_name_of_a_boundary_opens_nothing_for_a_goal_an_agent_selects() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, d, .. } = reserving(theme, SIZE);
        place(&mut h, &d, &made["Desk"], 60, 500);
        ready(&mut h, &made["Desk"]);
        tap(&mut h, Key::F2);
        retype(&mut h, "Counter");
        select(&mut h, &[&made["Reserve a book"]]);
        assert!(there(&h, RENAME), "{theme:?}: still being typed");
        tap(&mut h, Key::Enter);
        assert_eq!((is_open(&h), there(&h, RENAME), name_of(&h, &made["Desk"]).as_str()), (false, false, "Counter"), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert!(is_open(&h), "{theme:?}");
    });
}

#[test]
fn the_enter_that_ends_a_field_beside_the_canvas_opens_nothing() {
    use archforge_shell_api::state::Explorer;
    let fields = [
        (Explorer::Models, "workspace.explorer.filter"),
        (Explorer::Diagrams, "workspace.diagrams.filter"),
        (Explorer::Models, "workspace.properties.name"),
        (Explorer::Models, "workspace.header.search"),
    ];
    in_both_appearances(|theme| {
        for (explorer, field) in fields {
            let Lending { mut h, made, .. } = reserving(theme, SIZE);
            h.state_mut().state.show_explorer(explorer);
            ready(&mut h, &made["Reserve a book"]);
            press(&mut h, field);
            typed(&mut h, "R");
            tap(&mut h, Key::Enter);
            let now = (is_open(&h), keyboard(&h), h.state().canvas.tool, selected(&h).len());
            assert_eq!(now, (false, None, IN_HAND, 1), "{theme:?}, {field}");
        }
    });
}

#[test]
fn enter_opens_nothing_while_the_menu_of_kinds_is_open() {
    const ROW: &str = "workspace.relate.include";
    in_both_appearances(|theme| {
        for from in [None, Some(TOOL)] {
            let at = format!("{theme:?}, from {from:?}");
            let Lending { mut h, made, .. } = reserving(theme, SIZE);
            ready(&mut h, &made["Reserve a book"]);
            press(&mut h, KINDS);
            from.into_iter().for_each(|button| focus(&mut h, button));
            for _ in 0..2 {
                tap(&mut h, Key::Enter);
                assert_eq!((is_open(&h), there(&h, ROW), h.state().canvas.tool), (false, true, IN_HAND), "{at}");
            }
            press(&mut h, ROW);
            assert!(!is_open(&h) && !there(&h, ROW), "{at}: a pick closes the menu");
            tap(&mut h, Key::Enter);
            assert!(is_open(&h), "{at}: and the next Enter opens the dialog");
        }
    });
}

#[test]
fn enter_opens_nothing_in_the_middle_of_a_drag() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, .. } = reserving(theme, SIZE);
        ready(&mut h, &made["Reserve a book"]);
        let (from, to) = (on(&h, &nodes["Reserve a book"]), on(&h, &nodes["Look up a shelf"]));
        drag_begun(&mut h, from, to);
        assert_eq!(selected(&h), [made["Reserve a book"].clone()], "{theme:?}");
        tap(&mut h, Key::Enter);
        assert!(!is_open(&h) && h.state().canvas.gesture.is_some(), "{theme:?}: the drag goes on");
        button(&mut h, to, false);
        on_the_canvas_with(&h, &the_include(&h), &format!("{theme:?}"));
    });
}

#[test]
fn enter_opens_nothing_on_an_older_version() {
    let Lending { mut h, made, d, .. } = reserving(ThemeKind::Light, SIZE);
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    ready(&mut h, &made["Reserve a book"]);
    let earlier = rows_now(&h);
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier));
    open(&mut h, &d);
    take_include(&mut h);
    press(&mut h, TOOL);
    select(&mut h, &[&made["Reserve a book"]]);
    for from in [None, Some(TOOL)] {
        from.into_iter().for_each(|button| focus(&mut h, button));
        tap(&mut h, Key::Enter);
        assert_eq!((is_open(&h), h.state().canvas.tool, selected(&h).len()), (false, Tool::Select, 1), "{from:?}");
    }
}

#[test]
fn the_tools_hint_names_the_key() {
    let Lending { mut h, .. } = reserving(ThemeKind::Light, SIZE);
    take_include(&mut h);
    h.run();
    let hint = "Include «include»: from the including use case to the included one. With one use case selected, Enter lists those to include";
    assert_eq!(called(&h, TOOL), hint);
    uml_of_mut(h.state_mut()).use_case_relation = Relate::Association;
    h.run();
    assert!(!called(&h, TOOL).contains("Enter"));
}

#[test]
fn goals_of_one_name_and_names_too_long_are_told_apart() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, d, .. } = reserving(theme, SIZE);
        let more = format!("{LONG}, once more");
        let goals = [
            ("Shop", "Renew a loan"),
            ("Shop.Desk", "Find a copy"),
            ("Desk", LONG),
            ("Shop.Desk", LONG),
            ("Services", &more),
            ("Services", "Nameless"),
        ];
        let goals = goals.map(|(owner, name)| added_goal(&mut h, &made[owner], name));
        for (x, goal) in (60..).step_by(200).zip(&goals) {
            place(&mut h, &d, goal, x, 700);
        }
        let mut h = with_store(&h, theme, SIZE, |st| {
            let nameless = st.by_uuid(id(&goals[5])).unwrap();
            st.set(nameless, u::named_element::NAME, archforge_mof::Value::Str("".into())).unwrap();
        });
        open(&mut h, &d);
        ready(&mut h, &made["Reserve a book"]);
        tap(&mut h, Key::Enter);
        let said = listed(&h);
        let once: std::collections::BTreeSet<&String> = said.iter().collect();
        assert_eq!((said.len(), once.len()), (10, 10), "{theme:?}: {said:?}");
        assert!(said.iter().any(|row| row == &format!("Unnamed · {SERVICES}")), "{theme:?}: {said:?}");
        let mut shown = std::collections::BTreeSet::new();
        for (row, said) in rows_under(&h, ROW) {
            let row = rect_of(&h, &row);
            let mut texts: Vec<(String, Rect)> =
                text_boxes(&h).into_iter().filter(|(_, at)| row.contains_rect(*at) && (at.center().y - row.center().y).abs() < 1.5).collect();
            texts.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
            let [(name, a), (owner, b)] = &texts[..] else { panic!("{theme:?}: a name and an owner, {texts:?}") };
            assert!(row.contains_rect(*a) && row.contains_rect(*b) && a.right() + 6.0 <= b.left(), "{theme:?}: {texts:?} in {row:?}");
            let own = said.rsplit(" › ").next().unwrap();
            assert!(owner.ends_with(own), "{theme:?}: {said} shows its owner, {texts:?}");
            assert!(shown.insert((name.clone(), owner.clone())), "{theme:?}: {said} reads as another one does, {texts:?}");
        }
    });
}

#[test]
fn while_the_project_is_busy_nothing_is_included_and_the_dialog_says_why() {
    in_both_appearances(|theme| {
        for ending in ENDS_AS_IT_WAS {
            let at = format!("{theme:?}, {ending}");
            let mut l = reserving(theme, SIZE);
            let host = std::sync::Arc::new(SavingHost::default());
            l.h.state_mut().services.projects = Some(host.clone());
            opened(&mut l, "Reserve a book");
            let Lending { mut h, .. } = l;
            typed(&mut h, "copy");
            let rows = rows_now(&h);
            begin_hold(&mut h, ending);
            read_out(&h, "The project is busy", HELD);
            assert_eq!(said(&h, INCLUDE).map(|(_, off, why)| (off, why)), Some((true, "The project is busy".into())), "{at}");
            tap(&mut h, Key::Enter);
            press(&mut h, INCLUDE);
            assert!(is_open(&h) && *rows_now(&h) == *rows, "{at}");
            end_hold(&mut h, &host, ending);
            assert_eq!((is_open(&h), value(&h, SEARCH).as_str(), reached(&h)), (true, "copy", Some(goal("Find a copy"))), "{at}");
            tap(&mut h, Key::Enter);
            assert_eq!((is_open(&h), includes(&h)), (false, 1), "{at}");
        }
    });
}

#[test]
fn the_dialog_is_whole_in_every_language_and_in_a_small_window() {
    for size in [SIZE, vec2(640.0, 400.0)] {
        for lang in archforge_ui_egui::i18n::LANGUAGES {
            let at = format!("{}, {size:?}", lang.code);
            let mut l = reserving(ThemeKind::Light, size);
            included(&mut l, "Reserve a book", "Check availability");
            included(&mut l, "Renew a loan", "Reserve a book");
            with_japanese_and_chinese(&mut l.h);
            l.h.state_mut().state.language = lang.code.into();
            ready(&mut l.h, &l.made["Reserve a book"]);
            let before = cut_short(&l.h);
            opened(&mut l, "Reserve a book");
            let Lending { mut h, nodes, .. } = l;
            let inside = |h: &Window| {
                let holds = |r: &Rect| r.contains_rect(rect_of(h, SEARCH)) && r.contains_rect(rect_of(h, INCLUDE)) && r.width() < size.x;
                let card = rect_shapes(h).into_iter().map(|(r, _, _)| r).filter(holds).min_by(|a, b| a.area().total_cmp(&b.area())).unwrap();
                for id in ids(h).iter().filter(|id| id.starts_with("workspace.choose-target.") && !id.contains(".row.")) {
                    assert!(card.contains_rect(rect_of(h, id)), "{at}: {id} {:?} in {card:?}", rect_of(h, id));
                }
                let [list, keys, cancel, include] = [NONE, KEYS, CANCEL, INCLUDE].map(|id| there(h, id).then(|| rect_of(h, id)));
                let (keys, cancel, include) = (keys.unwrap(), cancel.unwrap(), include.unwrap());
                let last = rows_under(h, ROW).iter().map(|(id, _)| rect_of(h, id).bottom()).fold(0.0, f32::max);
                let last = list.map_or(last, |none| none.bottom());
                assert!(last < keys.top() && keys.bottom() < cancel.top() && cancel.right() < include.left(), "{at}");
                assert!(Rect::from_min_size(egui::Pos2::ZERO, size).contains_rect(card), "{at}: {card:?}");
            };
            inside(&h);
            assert_eq!((cut_short(&h), unnamed(&h)), (before.clone(), Vec::<String>::new()), "{at}");
            for english in ["Include a use case", "Choose the included goal", "Choose a goal"] {
                assert_eq!(lang.code == "en", painted_has(&h, english), "{at}: {english}");
            }
            unplaced(&mut h, &nodes["Find a copy"]);
            assert!(there(&h, GONE), "{at}");
            inside(&h);
            assert_eq!(cut_short(&h), before, "{at}");
            typed(&mut h, "harbour");
            inside(&h);
            assert_eq!(cut_short(&h), before, "{at}");
        }
    }
}

#[test]
#[ignore = "a measurement, in release"]
fn a_thousand_goals_open_narrow_and_move_within_one_screen_refresh() {
    for chained in [false, true] {
        let (mut h, _, _) = a_thousand(chained);
        let goals: Vec<String> = {
            let st = doc(&h);
            let named = |name: &str| st.alive().find(|o| archforge_core::name_of(st, *o) == name).and_then(|o| st.uuid(o).ok()).unwrap().to_string();
            ["Goal 0", "Goal 500"].map(named).into()
        };
        let mut times: std::collections::BTreeMap<&str, Vec<f64>> = std::collections::BTreeMap::new();
        for from in goals.iter().cycle().take(12) {
            ready(&mut h, from);
            times.entry("the window without it").or_default().push(slowest(&mut h));
            let one = |key, pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
            let mut timed = |h: &mut Window, when: &'static str, events: Vec<Event>| {
                h.input_mut().events.extend(events);
                times.entry(when).or_default().push(slowest(h));
            };
            timed(&mut h, "opened", vec![one(Key::Enter, true), one(Key::Enter, false)]);
            assert!(is_open(&h));
            for key in [Key::ArrowDown, Key::PageDown, Key::PageDown, Key::ArrowUp] {
                timed(&mut h, "moved", vec![one(key, true), one(key, false)]);
            }
            for letter in ["g", " ", "9"] {
                timed(&mut h, "a letter typed", vec![Event::Text(letter.into())]);
            }
            h.run();
            assert!(!listed(&h).is_empty() && listed(&h).iter().all(|row| row.contains('9')), "{:?}", listed(&h));
            tap(&mut h, Key::Escape);
            assert!(!is_open(&h));
        }
        times.values_mut().for_each(|t| t.sort_by(f64::total_cmp));
        let build = if cfg!(debug_assertions) { "debug" } else { "release" };
        println!("INCLUDE A USE CASE ({build}), 1,000 goals{}", if chained { " in a chain" } else { "" });
        let window = times["the window without it"][6];
        for (when, t) in &times {
            println!("{when}: median {:.2} ms, slowest {:.2} ms", t[t.len() / 2], t[t.len() - 1]);
        }
        let bar = if cfg!(debug_assertions) { 200.0 } else { 16.0 };
        assert!(times.values().flatten().all(|ms| *ms <= window + bar), "{times:?}");
    }
}
