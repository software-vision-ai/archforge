use super::actor_figures::{RENAME, Window, place, read, selected, undo_label};
use super::actors::{added, agent};
use super::include_drawing::include;
use super::include_lines::{included, reserving};
use super::move_use_case::{IN_PROPERTIES, propose};
use super::new_actor::{Made, as_before, diagram_of};
use super::participation_lines::Lending;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, library, run, select, tap, typed};
use super::*;
use archforge_mof::Uuid;
use archforge_shell_api::state::{Explorer, Panel};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, vec2};
use serde_json::json;
use uml_system::System;

const TOOL: &str = "workspace.tools.system-boundary";
const SEARCH: &str = "workspace.choose-system.search";
const FIRST_ROW: &str = "workspace.choose-system.row.0";

const COMINGS: [(&str, [usize; 3]); 6] = [
    ("as by hand", [4, 6, 3]),
    ("as slowly as a double click may", [1, 16, 1]),
    ("one by one", [1, 1, 1]),
    ("the second in the frame after the first", [0, 1, 0]),
    ("the second pressed in the frame of the first", [0, 0, 1]),
    ("both in one frame", [0, 0, 0]),
];

fn clicked(h: &mut Window, at: Pos2, times: usize, [held, between, held_again]: [usize; 3]) {
    h.event(Event::PointerMoved(at));
    h.step();
    for n in 0..times {
        for (pressed, frames) in [(true, if n == 0 { held } else { held_again }), (false, between)] {
            h.input_mut().events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            h.run_steps(frames);
        }
    }
    h.run();
}

fn shows(h: &Window, id: &str) -> bool {
    ids(h).iter().any(|shown| shown == id)
}

fn goals() -> (Window, Made, String) {
    let (mut h, mut made) = library(ThemeKind::Light, SIZE);
    made.insert("Member", added(&mut h, &made["Services"], "Member"));
    let d = diagram_of(&mut h, &made["Services"], "Goals");
    select(&mut h, &[]);
    (h, made, d)
}

fn armed(h: &mut Window, (tool, system): (&str, Option<System>)) {
    if let Some(system) = system {
        uml_of_mut(h.state_mut()).system = system;
    }
    press(h, tool);
}

#[test]
fn the_second_click_of_a_double_click_with_a_tool_presses_nothing_in_the_dialog_the_first_opened() {
    const ACTOR: (&str, Option<System>) = ("workspace.tools.actor", None);
    const GOAL: (&str, Option<System>) = ("workspace.tools.use-case", None);
    const EXISTING: (&str, Option<System>) = (TOOL, Some(System::Existing));
    const CLASS: (&str, Option<System>) = (TOOL, Some(System::NewClass));
    const COMPONENT: (&str, Option<System>) = (TOOL, Some(System::NewComponent));
    for (tool, field, under) in [
        (EXISTING, SEARCH, Some(FIRST_ROW)),
        (EXISTING, SEARCH, None),
        (CLASS, "workspace.new-class.name", Some("workspace.new-class.create")),
        (CLASS, "workspace.new-class.name", Some("workspace.new-class.cancel")),
        (COMPONENT, "workspace.new-component.name", Some("workspace.new-component.create")),
        (ACTOR, "workspace.new-actor.name", Some("workspace.new-actor.create")),
        (GOAL, "workspace.new-use-case.name", Some("workspace.new-use-case.cancel")),
    ] {
        for (coming, frames) in COMINGS {
            let at = format!("{field} over {under:?}, {coming}");
            let (mut h, _, d) = goals();
            let canvas = rect_of(&h, "workspace.canvas");
            armed(&mut h, tool);
            click(&mut h, canvas.center());
            let spot = under.map_or(canvas.left_top() + vec2(40.0, 40.0), |id| rect_of(&h, id).center());
            tap(&mut h, Key::Escape);
            a_while_later(&mut h);
            let (rows, label) = (rows_now(&h), undo_label(&h));
            armed(&mut h, tool);
            clicked(&mut h, spot, 2, frames);
            assert!(shows(&h, field), "{at}: it waits for a choice");
            as_before(&h, &rows, &label, &at);
            a_while_later(&mut h);
            click(&mut h, spot);
            let made = under.is_some_and(|id| !id.ends_with("cancel"));
            assert_eq!((shows(&h, field), read(&mut h, &d).len()), (false, usize::from(made)), "{at}: a click of its own works");
        }
    }
}

fn under_everything(h: &mut Window, made: &Made, d: &str) -> String {
    let place = json!({ "diagram": d, "element": made["Desk"], "x": -3000, "y": -3000, "width": 9000, "height": 9000 });
    let node = agent(h, "diagram.place", place)["id"].as_str().unwrap().to_string();
    h.run();
    node
}

type Opens = fn(&mut Window, &Made, &str);

fn by_tool(h: &mut Window, tool: &str, system: Option<System>) {
    armed(h, (tool, system));
    let at = rect_of(h, "workspace.canvas").center() - vec2(0.0, 30.0);
    click(h, at);
    a_while_later(h);
}

fn ask_to_delete(h: &mut Window, made: &Made, d: &str) {
    place(h, d, &made["Member"], -2000, -2000);
    delete_in_models(h, Uuid::parse(&made["Member"]).unwrap());
}

const CLOSED_BY: [(&str, Opens); 15] = [
    (FIRST_ROW, |h, _, _| by_tool(h, TOOL, Some(System::Existing))),
    ("workspace.choose-system.row.1", |h, _, _| by_tool(h, TOOL, Some(System::Existing))),
    ("workspace.new-class.create", |h, _, _| by_tool(h, TOOL, Some(System::NewClass))),
    ("workspace.new-class.cancel", |h, _, _| by_tool(h, TOOL, Some(System::NewClass))),
    ("workspace.new-component.create", |h, _, _| by_tool(h, TOOL, Some(System::NewComponent))),
    ("workspace.new-actor.create", |h, _, _| by_tool(h, "workspace.tools.actor", None)),
    ("workspace.new-actor.cancel", |h, _, _| by_tool(h, "workspace.tools.actor", None)),
    ("workspace.new-use-case.create", |h, _, _| by_tool(h, "workspace.tools.use-case", None)),
    ("workspace.explorer.delete.cancel", ask_to_delete),
    ("workspace.explorer.delete.confirm", ask_to_delete),
    ("workspace.move-use-case.cancel", |h, made, _| {
        h.state_mut().state.show_panel(Panel::Properties);
        select(h, &[&made["Lend"]]);
        propose(h, IN_PROPERTIES, &made["Shop"]);
    }),
    ("workspace.diagrams.delete.default.cancel", |h, made, d| {
        let overview = run(h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Overview" }));
        super::actor_figures::open(h, d);
        archforge_ui_egui::diagram_delete::open(h.state_mut(), Uuid::parse(&overview).unwrap());
        h.run();
    }),
    ("workspace.new-diagram.cancel", |h, _, _| {
        h.state_mut().state.show_explorer(Explorer::Diagrams);
        h.run();
        press(h, &format!("workspace.diagrams.group.{}.add", archforge_uml::USE_CASE_DIAGRAM));
    }),
    ("settings.done", |h, _, _| {
        archforge_ui_egui::settings::open(h.state_mut());
        h.run();
    }),
    ("about.close", |h, _, _| {
        archforge_ui_egui::support::open(h.state_mut());
        h.run();
    }),
];

fn opens_the_name_when_meant(h: &mut Window, at: Pos2, what: &str) {
    a_while_later(h);
    double_click(h, at);
    assert!(shows(h, RENAME), "{what}: a double click of its own opens the name of what lies there");
}

#[test]
fn a_double_click_that_closes_a_dialog_opens_nothing_on_the_canvas_behind_it() {
    let mut wrong = Vec::new();
    for (button, opens) in CLOSED_BY {
        for (times, (coming, frames)) in COMINGS.map(|coming| (2, coming)).into_iter().chain([(3, COMINGS[0]), (3, COMINGS[5])]) {
            let what = format!("{button} {times} times, {coming}");
            let (mut h, mut made, d) = goals();
            made.insert("Lend", run(&mut h, "uml.use-case.add", json!({ "owner": made["Services"], "name": "Lend a book" })));
            under_everything(&mut h, &made, &d);
            select(&mut h, &[]);
            opens(&mut h, &made, &d);
            let at = rect_of(&h, button).center();
            a_while_later(&mut h);
            clicked(&mut h, at, times, frames);
            assert!(!shows(&h, button), "{what}: the dialog is closed");
            if shows(&h, RENAME) {
                wrong.push(what);
                continue;
            }
            let rows = rows_now(&h);
            typed(&mut h, "m");
            assert!(*rows_now(&h) == *rows, "{what}: a letter typed next renames nothing");
            opens_the_name_when_meant(&mut h, at, &what);
        }
    }
    assert!(wrong.is_empty(), "a name is open behind {wrong:#?}");
}

#[test]
fn a_double_click_on_close_of_the_circles_dialog_opens_nothing_behind_it() {
    for (coming, frames) in COMINGS {
        let mut l = reserving(ThemeKind::Light, SIZE);
        included(&mut l, "Reserve a book", "Check availability");
        let Lending { mut h, made, nodes, d } = l;
        under_everything(&mut h, &made, &d);
        include(&mut h, &nodes["Check availability"], &nodes["Reserve a book"]);
        let close = "workspace.include-cycle.close";
        let at = rect_of(&h, close).center();
        a_while_later(&mut h);
        clicked(&mut h, at, 2, frames);
        assert!(!shows(&h, close) && !shows(&h, RENAME), "{coming}");
        opens_the_name_when_meant(&mut h, at, coming);
    }
}

#[test]
fn a_click_elsewhere_right_after_a_dialog_opened_or_closed_works_at_once() {
    let (mut h, made, d) = goals();
    let member = place(&mut h, &d, &made["Member"], 40, 40);
    select(&mut h, &[]);
    armed(&mut h, (TOOL, Some(System::Existing)));
    let spot = rect_of(&h, "workspace.canvas").center();
    let steps = [1, 1, 1];
    clicked(&mut h, spot, 1, steps);
    let row = rect_of(&h, "workspace.choose-system.row.1").center();
    assert!((row - spot).length() > 6.0);
    clicked(&mut h, row, 1, steps);
    assert!(!shows(&h, SEARCH), "a row pressed as soon as it shows is chosen");
    assert_eq!(selected(&h), [made["Desk"].clone()]);
    let figure = rect_of(&h, &format!("workspace.canvas.node.{member}")).center();
    clicked(&mut h, figure, 1, steps);
    assert_eq!(selected(&h), [made["Member"].clone()], "and a figure pressed right after it is selected");
}

#[test]
fn a_double_click_within_a_dialog_still_marks_a_word_of_its_field() {
    let (mut h, _, _) = goals();
    armed(&mut h, (TOOL, Some(System::NewClass)));
    let spot = rect_of(&h, "workspace.canvas").center();
    clicked(&mut h, spot, 1, [1, 1, 1]);
    typed(&mut h, "Lending Desk");
    let field = "workspace.new-class.name";
    let at = rect_of(&h, field).left_center() + vec2(20.0, 0.0);
    clicked(&mut h, at, 2, [1, 4, 1]);
    typed(&mut h, "Front");
    assert_eq!(super::new_actor::value(&h, field), "Front Desk");
}
