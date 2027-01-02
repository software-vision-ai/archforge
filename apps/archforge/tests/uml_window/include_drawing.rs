use super::actor_figures::{Window, held, node_id, note, notice, open, place, redo, revision, selected, undo_label, with_japanese_and_chinese};
use super::actors::{agent, row};
use super::include_lines::{drawn_include, included, includes, reserving, with_lines};
use super::line_ends::{off, shown};
use super::move_use_case::{has_keyboard, words};
use super::new_diagram::keyboard;
use super::participation_lines::{HINT, LONG, Lending, arm, edges, end_handle, joined, on, painted_paths, text};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, run, select, tap, undo};
use super::*;
use archforge_shell_api::canvas::Tool;
use archforge_ui_egui::testing::unnamed;
use archforge_ui_egui::ux::palette;
use archforge_uml as u;
use egui::{Color32, Event, Key, Modifiers, PointerButton, Pos2, vec2};
use serde_json::json;
use uml_relate::Relate;

pub(super) const START: &str = "Draw an include from a use case to the use case it includes";
pub(super) const NEXT: &str = "Drop the line on the use case to include";
const OFFER: &str = "Let go to include this use case";
pub(super) const NEXT_END: &str = "Drop this end on another use case";
const PAIR: &str = "workspace.include-cycle.pair";
const SAID: &str = "workspace.include-cycle.said";
const LEFT: &str = "workspace.include-cycle.left";
const CLOSE: &str = "workspace.include-cycle.close";
const TITLE: &str = "workspace.include-cycle.title";
const NOT_MADE: &str = "No relationship was created.";
const AS_IT_WAS: &str = "The relationship was not changed.";

pub(super) fn take_include(h: &mut Window) {
    uml_of_mut(h.state_mut()).use_case_relation = Relate::Include;
}

pub(super) fn include(h: &mut Window, from: &str, to: &str) {
    take_include(h);
    arm(h);
    let (from, to) = (on(h, from), on(h, to));
    drag(h, from, to);
}

pub(super) fn button(h: &mut Window, pos: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run();
}

pub(super) fn drag_begun(h: &mut Window, from: Pos2, to: Pos2) {
    h.event(Event::PointerMoved(from));
    button(h, from, true);
    h.event(Event::PointerMoved(to));
    h.run();
}

fn asks(h: &Window) -> bool {
    ids(h).iter().any(|id| id == CLOSE)
}

#[test]
fn an_include_is_drawn_from_the_including_goal_to_the_included_one() {
    in_both_appearances(|theme| {
        let Lending { mut h, nodes, d, .. } = reserving(theme, SIZE);
        let (before, accent) = (rows_now(&h), Color32::from(palette(theme.is_dark()).accent));
        let middle = rect_of(&h, "workspace.canvas").size() / 2.0;
        for (from, to, zoom) in [
            ("Reserve a book", "Find a copy", 1.0),
            ("Look up a shelf", "Check availability", 0.5),
            ("Renew a loan", "Reserve a book", 0.8),
            ("Reserve a book", "Check availability", 2.0),
        ] {
            let [a, b] = [from, to].map(|name| node_bounds(&h, &nodes[name]));
            let between = vec2((a.x + b.x + a.width) as f32, (a.y + b.y + a.height) as f32) / 2.0;
            (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (zoom, middle - between * zoom);
            h.run();
            take_include(&mut h);
            arm(&mut h);
            let (start, end) = (on(&h, &nodes[from]), on(&h, &nodes[to]));
            held(&mut h, start, &[start + vec2(6.0, 90.0) * zoom, end], |h| {
                let over = h.state().canvas.over.is_some();
                assert!(painted_has(h, if over { OFFER } else { NEXT }), "{theme:?} {from}: {:?}", painted(h));
                let lines: Vec<_> = painted_paths(h).into_iter().filter(|(p, _, ink)| p.len() == 2 && *ink == accent).map(|(p, ..)| p).collect();
                let pointer = h.ctx.input(|i| i.pointer.hover_pos()).unwrap();
                let tips: Vec<Pos2> =
                    lines.iter().flat_map(|p| [p[0], p[1]]).filter(|p| lines.iter().filter(|l| l.contains(p)).count() >= 2).collect();
                let goal = rect_of(h, &node_id(&nodes[to]));
                let arrow = tips.iter().any(|tip| if over { goal.expand(3.0).contains(*tip) } else { tip.distance(pointer) < 0.5 });
                assert!(lines.len() > 6 && arrow, "{theme:?} {from} over {over}: dashed with an arrow at {tips:?}");
            });
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Add include")), "{theme:?} {from}");
            let [edge] = &edges(&mut h, &d)[..] else { panic!("one line") };
            let (edge, line, ends) = (text(&edge["id"]), text(&edge["element"]), (text(&edge["source"]), text(&edge["target"])));
            assert_eq!((includes(&h), joined(&h, &line)), (1, (from.to_string(), to.to_string())), "{theme:?}");
            assert_eq!(ends, (nodes[from].clone(), nodes[to].clone()), "{theme:?}");
            assert_eq!((selected(&h), h.state().canvas.tool), (vec![line], Tool::Select), "{theme:?}: the line is selected");
            assert_eq!(drawn_include(&h, &d, &edge).2, accent, "{theme:?}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}: the include and its line are one undo step");
            redo(&mut h);
            assert_eq!(edges(&mut h, &d).len(), 1, "{theme:?}");
            undo(&mut h);
        }
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
    });
}

#[test]
fn the_kind_taken_on_use_case_diagrams_stays_and_changes_no_other_diagram() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, d } = reserving(theme, SIZE);
        let classes = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Classes" }));
        let goals = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Goals" }));
        press(&mut h, "workspace.tools.relationship-kinds");
        press(&mut h, "workspace.relate.include");
        assert_eq!(h.state().canvas.tool, Tool::Connect("relationship"), "{theme:?}");
        for other in [&classes, &goals, &d] {
            open(&mut h, other);
            let taken = uml_of(h.state());
            assert_eq!((taken.use_case_relation, taken.relation), (Relate::Include, Relate::Association), "{theme:?}");
        }
        for _ in 0..2 {
            arm(&mut h);
            let (from, to) = (on(&h, &nodes["Reserve a book"]), on(&h, &nodes["Find a copy"]));
            drag(&mut h, from, to);
            assert_eq!((notice(&h), includes(&h)), (None, 1), "{theme:?}: still an include");
            undo(&mut h);
        }
        open(&mut h, &classes);
        press(&mut h, "workspace.tools.relationship-kinds");
        let rows: Vec<String> = ids(&h).into_iter().filter_map(|id| id.strip_prefix("workspace.relate.").map(str::to_string)).collect();
        assert!(rows.len() == Relate::ON_STRUCTURE.len() + 1 && !rows.contains(&"include".to_string()), "{theme:?}: {rows:?}");
        press(&mut h, "workspace.relate.composition");
        assert_eq!(uml_of(h.state()).use_case_relation, Relate::Include, "{theme:?}");
    });
}

#[test]
fn a_pair_that_includes_is_never_included_again() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let other = run(&mut l.h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": l.made["Shop"], "name": "Other" }));
        let (line, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, made, nodes, d } = l;
        let already = "Reserve a book includes Find a copy already";
        let before = (rows_now(&h), revision(&h));
        select(&mut h, &[]);
        include(&mut h, &nodes["Reserve a book"], &nodes["Find a copy"]);
        assert_eq!((notice(&h).as_deref(), selected(&h)), (Some(already), vec![line.clone()]), "{theme:?}: its line is selected");
        assert_eq!((rows_now(&h), revision(&h)), before, "{theme:?}: nothing was changed");
        assert!(painted_has(&h, already), "{theme:?}: said on the canvas");

        agent(&mut h, "diagram.disconnect", json!({ "edge": edge }));
        include(&mut h, &nodes["Reserve a book"], &nodes["Find a copy"]);
        assert_eq!((undo_label(&h).as_deref(), selected(&h)), (Some("Draw include"), vec![line.clone()]), "{theme:?}");
        assert_eq!((notice(&h).as_deref(), includes(&h)), (Some(already), 1), "{theme:?}: never a second include");
        let edge = text(&edges(&mut h, &d)[0]["id"]);
        drawn_include(&h, &d, &edge);
        undo(&mut h);
        assert_eq!((edges(&mut h, &d).len(), includes(&h)), (0, 1), "{theme:?}: one undo step");

        let there =
            ["Reserve a book", "Find a copy"].map(|name| place(&mut h, &other, &made[name], 60 + 340 * i32::from(name != "Reserve a book"), 90));
        open(&mut h, &other);
        include(&mut h, &there[0], &there[1]);
        assert_eq!((edges(&mut h, &other).len(), edges(&mut h, &d).len(), includes(&h)), (1, 0, 1), "{theme:?}: where it was drawn");
    });
}

#[test]
fn of_two_includes_of_a_file_the_one_that_is_drawn_is_shown() {
    for shown in 0..2 {
        let (l, lines) = with_lines(reserving(ThemeKind::Light, SIZE), ThemeKind::Light, &[["Reserve a book", "Find a copy"]; 2]);
        let Lending { mut h, nodes, d, .. } = l;
        let drawn = json!({ "diagram": d, "element": lines[shown], "source": nodes["Reserve a book"], "target": nodes["Find a copy"] });
        agent(&mut h, "diagram.connect", drawn);
        h.run();
        include(&mut h, &nodes["Reserve a book"], &nodes["Find a copy"]);
        assert_eq!((selected(&h), edges(&mut h, &d).len(), includes(&h)), (vec![lines[shown].clone()], 1, 2), "{shown}");
    }
}

#[test]
fn what_an_agent_includes_during_the_drag_is_what_letting_go_meets() {
    for (by_agent, shown) in [("the same", true), ("the same", false), ("the other way", false)] {
        let Lending { mut h, made, nodes, d } = reserving(ThemeKind::Light, SIZE);
        take_include(&mut h);
        arm(&mut h);
        let (from, to) = (on(&h, &nodes["Reserve a book"]), on(&h, &nodes["Find a copy"]));
        drag_begun(&mut h, from, to);
        assert!(painted_has(&h, OFFER), "{:?}", painted(&h));
        let [including, by] = if by_agent == "the same" { ["Reserve a book", "Find a copy"] } else { ["Find a copy", "Reserve a book"] };
        let line = run(&mut h, "uml.include.add", json!({ "including": made[including], "included": made[by] }));
        if shown {
            let ends = json!({ "diagram": d, "element": line, "source": nodes[including], "target": nodes[by] });
            agent(&mut h, "diagram.connect", ends);
        }
        h.run();
        let (said, then) = match (by_agent, shown) {
            ("the same", true) => ("Reserve a book includes Find a copy already", "Let go to select their line"),
            ("the same", false) => ("Reserve a book includes Find a copy already", "Let go to draw their line"),
            _ => ("Find a copy already includes Reserve a book. A use case cannot include itself, even through another use case.", NEXT),
        };
        for words in [said, then] {
            assert!(painted_has(&h, words), "{words} in {:?}", painted(&h));
        }
        button(&mut h, to, false);
        assert_eq!(includes(&h), 1, "{by_agent}");
        if by_agent == "the same" {
            assert_eq!((notice(&h).as_deref(), selected(&h), edges(&mut h, &d).len()), (Some(said), vec![line], 1), "{shown}");
        } else {
            assert_eq!((words(&h, SAID).as_deref(), edges(&mut h, &d).len()), (Some(said), 0), "{by_agent}");
        }
    }
}

#[test]
fn an_include_let_go_elsewhere_makes_nothing_and_says_where_it_ends() {
    in_both_appearances(|theme| {
        let Lending { mut h, nodes, d, .. } = reserving(theme, SIZE);
        let paper = note(&mut h, &d, (560, 430));
        h.run();
        let goal = on(&h, &nodes["Reserve a book"]);
        let empty = goal + vec2(150.0, 90.0);
        let before = (rows_now(&h), revision(&h));
        let cases = [
            ("itself", on(&h, &nodes["Reserve a book"]) + vec2(12.0, 9.0)),
            ("an actor", on(&h, &nodes["Member"])),
            ("a note", on(&h, &paper)),
            ("the canvas", empty),
        ];
        for (what, end) in cases {
            take_include(&mut h);
            arm(&mut h);
            held(&mut h, goal, &[goal + vec2(4.0, 9.0), end], |h| {
                assert!(painted_has(h, NEXT) && ids(h).contains(&HINT.to_string()), "{theme:?} {what}: {:?}", painted(h));
            });
            assert_eq!(notice(&h).as_deref(), Some(NEXT), "{theme:?} {what}");
            assert_eq!((rows_now(&h), revision(&h)), before, "{theme:?} {what}: nothing is made");
            assert_eq!((h.state().canvas.tool, h.state().canvas.over, asks(&h)), (Tool::Select, None, false), "{theme:?} {what}");
        }
    });
}

#[test]
fn a_press_on_anything_but_a_goal_says_at_once_where_an_include_begins() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (_, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, made, nodes, d } = l;
        let paper = note(&mut h, &d, (560, 430));
        h.run();
        let line = shown(&h, &d, &edge).0;
        let middle = line[0] + (line[line.len() - 1] - line[0]) * 0.7;
        let empty = on(&h, &nodes["Reserve a book"]) + vec2(150.0, 90.0);
        let goal = on(&h, &nodes["Renew a loan"]);
        let cases = [
            ("an actor", on(&h, &nodes["Member"]), Some(&made["Member"])),
            ("a note", on(&h, &paper), Some(&paper)),
            ("a line", middle, None),
            ("the canvas", empty, None),
        ];
        for (what, at, pressed) in cases {
            for way in ["a click", "a drag"] {
                select(&mut h, &[&made["Look up a shelf"]]);
                take_include(&mut h);
                arm(&mut h);
                h.state_mut().canvas.notice = None;
                let before = (rows_now(&h), revision(&h));
                if way == "a click" {
                    click(&mut h, at);
                    let now = pressed.unwrap_or(&made["Look up a shelf"]);
                    assert_eq!(selected(&h), std::slice::from_ref(now), "{theme:?} {way} on {what}");
                } else {
                    drag_begun(&mut h, at, at + vec2(12.0, 9.0));
                }
                assert_eq!(notice(&h).as_deref(), Some(START), "{theme:?} {way} on {what}");
                assert!(!ids(&h).contains(&HINT.to_string()), "{theme:?} {way} on {what}: no line begins");
                if way == "a drag" {
                    h.event(Event::PointerMoved(goal));
                    h.run();
                    button(&mut h, goal, false);
                }
                assert_eq!((rows_now(&h), revision(&h)), before, "{theme:?} {way} on {what}");
                assert_eq!(h.state().canvas.tool, Tool::Connect("relationship"), "{theme:?} {way} on {what}: the tool stays");
            }
        }
        take_include(&mut h);
        arm(&mut h);
        h.state_mut().canvas.notice = None;
        click(&mut h, goal);
        assert_eq!((notice(&h), selected(&h)), (None, vec![made["Renew a loan"].clone()]), "{theme:?}: a goal is only selected");
    });
}

#[test]
fn an_include_is_drawn_from_the_handle_beside_a_goal_and_not_beside_an_actor() {
    const HANDLE: &str = "workspace.canvas.adorn.connect";
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, .. } = reserving(theme, SIZE);
        take_include(&mut h);
        select(&mut h, &[&made["Member"]]);
        let (handle, goal) = (rect_of(&h, HANDLE).center(), on(&h, &nodes["Find a copy"]));
        drag(&mut h, handle, goal);
        assert_eq!((notice(&h).as_deref(), includes(&h)), (Some(START), 0), "{theme:?}");
        select(&mut h, &[&made["Reserve a book"]]);
        let handle = rect_of(&h, HANDLE).center();
        drag(&mut h, handle, goal);
        assert_eq!((notice(&h), includes(&h)), (None, 1), "{theme:?}");
        assert_eq!(joined(&h, &selected(&h)[0]), ("Reserve a book".into(), "Find a copy".into()), "{theme:?}");
    });
}

#[test]
fn an_include_whose_goal_an_agent_takes_away_makes_nothing() {
    for (gone, said) in [("Reserve a book", None), ("Find a copy", Some(NEXT))] {
        for way in ["diagram.unplace", "element.remove"] {
            let Lending { mut h, made, nodes, d } = reserving(ThemeKind::Light, SIZE);
            take_include(&mut h);
            arm(&mut h);
            let (from, to) = (on(&h, &nodes["Reserve a book"]), on(&h, &nodes["Find a copy"]));
            drag_begun(&mut h, from, to);
            let what = if way == "diagram.unplace" { json!({ "nodes": [nodes[gone]] }) } else { json!({ "ids": [made[gone]] }) };
            agent(&mut h, way, what);
            h.run();
            assert_eq!(ids(&h).contains(&HINT.to_string()), said.is_some(), "{way} {gone}: a start that is gone ends the drag");
            let after = rows_now(&h);
            button(&mut h, to, false);
            assert_eq!((notice(&h).as_deref(), rows_now(&h)), (said, after), "{way} {gone}");
            assert_eq!((includes(&h), edges(&mut h, &d).len()), (0, 0), "{way} {gone}");
        }
    }
}

#[test]
fn a_drag_given_up_leaves_no_line_behind() {
    for end in [false, true] {
        for way in ["Escape", "another tool", "another diagram", "the other diagram's tab"] {
            let mut l = reserving(ThemeKind::Light, SIZE);
            let other = run(&mut l.h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": l.made["Services"], "name": "Other" }));
            open(&mut l.h, &other);
            let d = l.d.clone();
            open(&mut l.h, &d);
            let (line, _) = included(&mut l, "Reserve a book", "Find a copy");
            let Lending { mut h, nodes, .. } = l;
            let what = format!("{way}, {}", if end { "an end" } else { "a new line" });
            let from = if end {
                select(&mut h, &[&line]);
                end_handle(&h, "target")
            } else {
                take_include(&mut h);
                arm(&mut h);
                on(&h, &nodes["Renew a loan"])
            };
            let to = on(&h, &nodes["Look up a shelf"]);
            let before = (rows_now(&h), revision(&h), edges(&mut h, &d));
            drag_begun(&mut h, from, to);
            assert!(ids(&h).contains(&HINT.to_string()), "{what}");
            match way {
                "Escape" => tap(&mut h, Key::Escape),
                "another tool" => {
                    h.state_mut().canvas.tool = Tool::Pan;
                    h.state_mut().canvas.gesture = None;
                }
                "another diagram" => open(&mut h, &other),
                _ => archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&other).unwrap()),
            }
            h.run();
            assert!(!ids(&h).contains(&HINT.to_string()), "{what}");
            button(&mut h, to, false);
            assert_eq!((rows_now(&h), revision(&h), edges(&mut h, &d)), before, "{what}");
            assert_eq!((notice(&h), asks(&h)), (None, false), "{what}");
        }
    }
}

#[test]
fn an_older_version_read_during_the_drag_leaves_no_line_behind() {
    for end in [false, true] {
        let mut l = reserving(ThemeKind::Light, SIZE);
        let (line, _) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, nodes, d, .. } = l;
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        select(&mut h, &[&line]);
        let (before, lines) = (rows_now(&h), edges(&mut h, &d));
        let from = if end { end_handle(&h, "target") } else { on(&h, &nodes["Renew a loan"]) };
        if !end {
            take_include(&mut h);
            arm(&mut h);
        }
        let to = on(&h, &nodes["Look up a shelf"]);
        start_viewing(&mut h, "c1");
        drag_begun(&mut h, from, to);
        assert!(ids(&h).contains(&HINT.to_string()), "{end}: the drag goes on while the version is read");
        answer_read(&mut h, &host, Ok(before.clone()));
        open(&mut h, &d);
        assert!(!ids(&h).contains(&HINT.to_string()), "{end}");
        button(&mut h, to, false);
        assert_eq!((rows_now(&h), edges(&mut h, &d), notice(&h), asks(&h)), (before, lines, None, false), "{end}");
    }
}

fn circle(theme: ThemeKind, size: egui::Vec2) -> (Lending, String) {
    let mut l = reserving(theme, size);
    let line = included(&mut l, "Reserve a book", "Check availability").0;
    (l, line)
}

#[test]
fn an_include_that_would_close_a_circle_is_explained_and_not_made() {
    let two = "Reserve a book already includes Check availability. A use case cannot include itself, even through another use case.";
    let three =
        "Find a copy already includes Check availability through Reserve a book. A use case cannot include itself, even through another use case.";
    in_both_appearances(|theme| {
        for (to, said) in [("Reserve a book", two), ("Find a copy", three)] {
            for way in ["Close", "Enter", "Space", "Escape"] {
                let (mut l, _) = circle(theme, SIZE);
                included(&mut l, "Find a copy", "Reserve a book");
                let Lending { mut h, made, nodes, d } = l;
                let what = format!("{theme:?} {to} {way}");
                select(&mut h, &[&made["Renew a loan"]]);
                let before = (rows_now(&h), revision(&h), edges(&mut h, &d), selected(&h));
                take_include(&mut h);
                arm(&mut h);
                let (from, onto) = (on(&h, &nodes["Check availability"]), on(&h, &nodes[to]));
                let inks = palette(theme.is_dark());
                let (accent, muted) = (Color32::from(inks.accent), Color32::from(inks.text_muted));
                held(&mut h, from, &[onto], |h| {
                    assert!(painted_has(h, said) && painted_has(h, NEXT), "{what}: {:?}", painted(h));
                    let strokes = painted_paths(h);
                    let there = |p: &Pos2| off((from, onto), *p) < 10.0;
                    let in_ink = |ink: Color32| strokes.iter().filter(|(line, _, of)| *of == ink && line.iter().all(there)).count();
                    assert!(in_ink(muted) > 6 && in_ink(accent) == 0, "{what}: the line is drawn as one that is not taken: {strokes:?}");
                });
                assert!(asks(&h), "{what}");
                assert_eq!(words(&h, TITLE).as_deref(), Some("This would create an include cycle"), "{what}");
                assert_eq!(words(&h, PAIR), Some(format!("Check availability → {to}")), "{what}");
                assert_eq!((words(&h, SAID).as_deref(), words(&h, LEFT).as_deref()), (Some(said), Some(NOT_MADE)), "{what}");
                assert!(painted_has(&h, said) && painted_has(&h, NOT_MADE), "{what}: {:?}", painted(&h));
                assert_eq!((notice(&h), unnamed(&h)), (None, Vec::new()), "{what}");
                assert!(has_keyboard(&h, CLOSE), "{what}: {:?}", keyboard(&h));
                match way {
                    "Close" => press(&mut h, CLOSE),
                    "Enter" => tap(&mut h, Key::Enter),
                    "Space" => tap(&mut h, Key::Space),
                    _ => tap(&mut h, Key::Escape),
                }
                assert!(!asks(&h), "{what}");
                assert_eq!((rows_now(&h), revision(&h), edges(&mut h, &d), selected(&h)), before, "{what}: nothing was made");
                assert_eq!((keyboard(&h), h.state().canvas.focused, h.state().canvas.tool), (None, true, Tool::Select), "{what}");
                let at = node_bounds(&h, &nodes["Renew a loan"]);
                tap(&mut h, Key::ArrowRight);
                assert!(node_bounds(&h, &nodes["Renew a loan"]).x > at.x, "{what}: the keys are the canvas's again");
            }
        }
    });
}

#[test]
fn nothing_behind_the_circles_dialog_is_reached() {
    in_both_appearances(|theme| {
        let (l, _) = circle(theme, SIZE);
        let Lending { mut h, made, nodes, d } = l;
        select(&mut h, &[&made["Renew a loan"]]);
        include(&mut h, &nodes["Check availability"], &nodes["Reserve a book"]);
        assert!(asks(&h), "{theme:?}");
        let before = (rows_now(&h), revision(&h), edges(&mut h, &d), selected(&h));
        for spot in [on(&h, &nodes["Member"]), rect_of(&h, "workspace.canvas").min + vec2(30.0, 60.0), rect_of(&h, "workspace.tools.actor").center()]
        {
            click(&mut h, spot);
            assert!(asks(&h) && has_keyboard(&h, CLOSE), "{theme:?}: a click at {spot:?}");
        }
        for (pressed, modifiers) in [
            (Key::Z, Modifiers::COMMAND),
            (Key::Delete, Modifiers::NONE),
            (Key::ArrowDown, Modifiers::NONE),
            (Key::A, Modifiers::COMMAND),
            (Key::K, Modifiers::COMMAND),
            (Key::Tab, Modifiers::NONE),
            (Key::Tab, Modifiers::SHIFT),
        ] {
            key(&mut h, pressed, modifiers);
            assert!(asks(&h) && has_keyboard(&h, CLOSE), "{theme:?}: {modifiers:?} {pressed:?}");
        }
        assert_eq!((rows_now(&h), revision(&h), edges(&mut h, &d), selected(&h)), before, "{theme:?}");
        agent(&mut h, "element.remove", json!({ "ids": [made["Reserve a book"]] }));
        h.run();
        assert_eq!(words(&h, PAIR).as_deref(), Some("Check availability → Reserve a book"), "{theme:?}: what was tried stays said");
        tap(&mut h, Key::Escape);
        assert!(!asks(&h), "{theme:?}");
    });
}

#[test]
fn the_circles_dialog_does_not_come_back_with_its_project() {
    let (l, _) = circle(ThemeKind::Light, SIZE);
    let Lending { mut h, nodes, .. } = l;
    let shown = h.state().active.unwrap();
    include(&mut h, &nodes["Check availability"], &nodes["Reserve a book"]);
    assert!(asks(&h));
    h.state_mut().open_project(archforge_ui_egui::Opened { name: "Second".into(), path: "/tmp/Second.archforge".into(), ..Default::default() });
    h.run();
    assert!(!asks(&h), "not over the other project");
    h.state_mut().activate(shown);
    h.run();
    assert!(!asks(&h) && ids(&h).contains(&node_id(&nodes["Reserve a book"])), "nor over its diagram again");
}

#[test]
fn a_cut_name_under_the_pointer_shows_no_tooltip_over_the_circles_dialog() {
    let (l, _) = circle(ThemeKind::Light, SIZE);
    let Lending { mut h, made, nodes, .. } = l;
    run(&mut h, "uml.use-case.rename", json!({ "use_case": made["Reserve a book"], "name": LONG }));
    h.run();
    let tooltip = |h: &Window| h.ctx.memory(|m| m.areas().visible_layer_ids().iter().any(|l| l.order == egui::Order::Tooltip));
    let (from, to) = (on(&h, &nodes["Check availability"]), on(&h, &nodes["Reserve a book"]));
    h.event(Event::PointerMoved(to));
    rest(&mut h);
    assert!(tooltip(&h), "the name cut in the ellipse is read by resting on it");
    take_include(&mut h);
    arm(&mut h);
    drag_begun(&mut h, from, to);
    rest(&mut h);
    button(&mut h, to, false);
    for spot in [to, rect_of(&h, CLOSE).center()] {
        h.event(Event::PointerMoved(spot));
        rest(&mut h);
        assert!(asks(&h) && !tooltip(&h), "{spot:?}");
    }
}

#[test]
fn the_circles_dialog_keeps_its_parts_together_in_every_language_and_window() {
    for lang in ["en", "de", "es", "fr", "ja", "pt-PT", "zh-Hans"] {
        for (size, named) in [(SIZE, false), (SIZE, true), (vec2(480.0, 420.0), false), (vec2(480.0, 420.0), true), (vec2(480.0, 240.0), true)] {
            let mut l = reserving(ThemeKind::Light, SIZE);
            for (from, to) in [("Reserve a book", "Find a copy"), ("Find a copy", "Look up a shelf"), ("Look up a shelf", "Check availability")] {
                included(&mut l, from, to);
            }
            let Lending { mut h, made, nodes, .. } = l;
            if named {
                for name in ["Reserve a book", "Check availability", "Find a copy"] {
                    run(&mut h, "uml.use-case.rename", json!({ "use_case": made[name], "name": format!("{LONG} {name}") }));
                }
            }
            with_japanese_and_chinese(&mut h);
            h.state_mut().state.language = lang.to_string();
            h.run();
            include(&mut h, &nodes["Check availability"], &nodes["Reserve a book"]);
            h.set_size(size);
            h.run();
            let what = format!("{lang} {size:?}, long names {named}");
            assert_eq!(unnamed(&h), Vec::<String>::new(), "{what}");
            let window = h.ctx.content_rect();
            let parts = [TITLE, PAIR, SAID, LEFT, CLOSE].map(|id| (id, rect_of(&h, if id == TITLE { PAIR } else { id })));
            for pair in parts[1..].windows(2) {
                assert!(pair[0].1.bottom() <= pair[1].1.top() + 0.5, "{what}: {pair:?}");
            }
            assert!(parts.iter().all(|(_, at)| window.contains_rect(*at)), "{what}: {parts:?} in {window:?}");
            let (pair, said) = (words(&h, PAIR).unwrap(), words(&h, SAID).unwrap());
            assert!(pair.contains("Check availability") && said.contains("Reserve a book"), "{what}: {pair}, {said}");
            assert!(named || painted_has(&h, &said), "{what}: {said} in {:?}", painted(&h));
            tap(&mut h, Key::Enter);
            assert!(!asks(&h), "{what}");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn an_end_of_an_include_dragged_onto_another_goal_moves_it() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (line, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, nodes, d, .. } = l;
        agent(&mut h, "diagram.route", json!({ "edge": edge, "points": [{ "x": 380, "y": 30 }] }));
        agent(&mut h, "diagram.style", json!({ "ids": [edge], "stroke": "#C25E0A", "line": 3, "routing": "right-angled" }));
        agent(&mut h, "element.describe", json!({ "element": line, "text": "Only for members" }));
        h.run();
        let kept = |h: &mut Window| {
            let e = edges(h, &d).remove(0);
            (e["id"].clone(), e["element"].clone(), e["style"].clone())
        };
        let before = (kept(&mut h), rows_now(&h));
        for (end, onto, ends) in
            [("source", "Renew a loan", ("Renew a loan", "Find a copy")), ("target", "Check availability", ("Reserve a book", "Check availability"))]
        {
            select(&mut h, &[&line]);
            let (handle, to) = (end_handle(&h, end), on(&h, &nodes[onto]));
            let mut said = false;
            held(&mut h, handle, &[to], |h| said = painted_has(h, "Let go to move this end here"));
            assert!(said, "{theme:?} {end}");
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Reconnect relationship")), "{theme:?} {end}");
            assert_eq!(joined(&h, &line), (ends.0.to_string(), ends.1.to_string()), "{theme:?} {end}");
            assert_eq!(kept(&mut h), before.0, "{theme:?} {end}: the same line in the same look");
            assert_eq!(selected(&h), std::slice::from_ref(&line), "{theme:?} {end}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before.1, "{theme:?} {end}: one undo step");
        }
    });
}

#[test]
fn an_end_of_an_include_that_may_not_move_stays_and_says_why() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (line, edge) = included(&mut l, "Reserve a book", "Find a copy");
        included(&mut l, "Reserve a book", "Check availability");
        included(&mut l, "Look up a shelf", "Reserve a book");
        let Lending { mut h, nodes, d, .. } = l;
        let paper = note(&mut h, &d, (330, 60));
        h.run();
        let was = shown(&h, &d, &edge).0;
        let circle = "Look up a shelf already includes Reserve a book. A use case cannot include itself, even through another use case.";
        let itself = "A use case cannot include itself\nDrop this end on another use case";
        let again = "Reserve a book includes Check availability already\nDrop this end on another use case";
        let cases = [
            ("target", "Look up a shelf", Some(circle), true),
            ("target", "Reserve a book", Some(itself), false),
            ("source", "Find a copy", Some(itself), false),
            ("target", "Check availability", Some(again), false),
            ("target", "Member", Some(NEXT_END), false),
            ("target", "a note", None, false),
            ("target", "the canvas", None, false),
            ("target", "Find a copy", None, false),
            ("source", "Reserve a book", None, false),
        ];
        for (end, onto, said, asked) in cases {
            let what = format!("{theme:?} {end} onto {onto}");
            select(&mut h, &[&line]);
            let before = (rows_now(&h), revision(&h));
            let to = match onto {
                "a note" => on(&h, &paper),
                "the canvas" => on(&h, &nodes["Check availability"]) + vec2(0.0, 110.0),
                goal => on(&h, &nodes[goal]),
            };
            let (handle, mut hints) = (end_handle(&h, end), Vec::new());
            held(&mut h, handle, &[to], |h| hints = painted(h));
            for part in said.unwrap_or(NEXT_END).split('\n').chain(asked.then_some(NEXT_END)) {
                assert!(hints.iter().any(|t| t == part), "{what}: {part} is said while it is dragged: {hints:?}");
            }
            assert_eq!(asks(&h), asked, "{what}");
            if asked {
                assert_eq!((words(&h, SAID).as_deref(), words(&h, LEFT).as_deref()), (said, Some(AS_IT_WAS)), "{what}");
                assert_eq!(words(&h, PAIR).as_deref(), Some("Reserve a book → Look up a shelf"), "{what}");
                tap(&mut h, Key::Escape);
            }
            assert_eq!(notice(&h).as_deref(), said.filter(|_| !asked), "{what}");
            assert_eq!((rows_now(&h), revision(&h)), before, "{what}: nothing is changed");
            assert_eq!(selected(&h), std::slice::from_ref(&line), "{what}");
            assert_eq!(shown(&h, &d, &edge).0, was, "{what}: the line is where it was");
        }
    });
}

#[test]
fn an_ends_handle_says_that_it_moves_onto_another_goal() {
    let mut l = reserving(ThemeKind::Light, SIZE);
    let (line, _) = included(&mut l, "Reserve a book", "Find a copy");
    let Lending { mut h, .. } = l;
    select(&mut h, &[&line]);
    let at = end_handle(&h, "target");
    h.event(Event::PointerMoved(at));
    rest(&mut h);
    assert!(painted_has(&h, "Drag onto another use case to move this end"), "{:?}", painted(&h));
}

pub(super) fn a_thousand(chained: bool) -> (Window, String, Vec<String>) {
    let Lending { mut h, made, .. } = reserving(ThemeKind::Light, SIZE);
    let services = made["Services"].clone();
    let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": services, "name": "Many" }));
    let mut nodes = Vec::new();
    let filled = h.state_mut().session.as_mut().unwrap().batch("Fill", |b| {
        let mut before: Option<serde_json::Value> = None;
        for i in 0..1000 {
            let goal = b.execute("uml.use-case.add", &json!({ "owner": services, "name": format!("Goal {i}") }))?["id"].clone();
            let at = json!({ "diagram": d, "element": goal, "x": 60 + i % 25 * 200, "y": 60 + i / 25 * 100 });
            nodes.push(text(&b.execute("diagram.place", &at)?["id"]));
            if let Some(before) = before.filter(|_| chained) {
                b.execute("uml.include.add", &json!({ "including": before, "included": goal }))?;
            }
            before = Some(goal);
        }
        Ok(())
    });
    filled.unwrap();
    open(&mut h, &d);
    press(&mut h, "workspace.minimap.fit");
    h.state_mut().canvas.minimap_open = false;
    h.run();
    (h, d, nodes)
}

#[test]
fn one_of_a_thousand_goals_in_a_row_is_judged_while_the_line_is_dragged() {
    let (mut h, d, nodes) = a_thousand(true);
    take_include(&mut h);
    arm(&mut h);
    let [last, first, next] = [999, 0, 1].map(|i: usize| rect_of(&h, &node_id(&nodes[i])).center());
    drag_begun(&mut h, last, first);
    let said = "Goal 0 already includes Goal 999 through Goal 1, Goal 2, 995 more use cases and Goal 998. ";
    assert!(painted(&h).iter().any(|t| t.starts_with(said)), "{:?}", painted(&h).iter().filter(|t| t.contains("already")).collect::<Vec<_>>());
    h.event(Event::PointerMoved(next));
    h.run();
    assert!(painted_has(&h, "Goal 1 already includes Goal 999 through Goal 2, Goal 3, 994 more use cases and Goal 998. "));
    button(&mut h, next, false);
    assert!(asks(&h));
    tap(&mut h, Key::Enter);
    assert!(edges(&mut h, &d).is_empty());
}

#[test]
#[ignore = "a measurement, in release"]
fn a_drag_over_a_thousand_goals_in_a_row_is_as_fast_as_over_a_thousand_apart() {
    for chained in [false, true] {
        let (mut h, _, nodes) = a_thousand(chained);
        take_include(&mut h);
        arm(&mut h);
        let at = |h: &Window, i: usize| rect_of(h, &node_id(&nodes[i])).center();
        let last = at(&h, 999);
        drag_begun(&mut h, last, last + vec2(3.0, 9.0));
        let mut times: Vec<f64> = (0..60)
            .map(|i| {
                let over = at(&h, i * 16);
                h.event(Event::PointerMoved(over));
                super::use_case_contexts::slowest(&mut h)
            })
            .collect();
        let first = times[0];
        times.sort_by(f64::total_cmp);
        println!(
            "1,000 GOALS, {}: first {first:.1} ms, middle {:.1}, at worst {:.1}",
            if chained { "in a row" } else { "apart" },
            times[30],
            times[59]
        );
    }
}

fn in_hand(h: &mut Window, tool: Tool, kind: Relate) {
    uml_of_mut(h.state_mut()).use_case_relation = kind;
    h.state_mut().canvas.tool = tool;
    h.run_steps(2);
}

const TOOLS: [(Tool, Relate); 8] = [
    (Tool::Select, Relate::Include),
    (Tool::Pan, Relate::Include),
    (Tool::Note, Relate::Include),
    (Tool::Link, Relate::Include),
    (Tool::Place("actor"), Relate::Include),
    (Tool::Place("use-case"), Relate::Include),
    (Tool::Connect("relationship"), Relate::Association),
    (Tool::Connect("relationship"), Relate::Include),
];

#[test]
fn enter_on_the_canvas_of_a_use_case_diagram_does_nothing_except_with_include_and_one_goal() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (include, edge) = included(&mut l, "Reserve a book", "Check availability");
        let Lending { mut h, made, nodes, d } = l;
        let takes_part = run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Renew a loan"] }));
        let joined = json!({ "diagram": d, "element": takes_part, "source": nodes["Member"], "target": nodes["Renew a loan"] });
        agent(&mut h, "diagram.connect", joined);
        let desk = place(&mut h, &d, &made["Desk"], 800, 40);
        let asks = note(&mut h, &d, (800, 600));
        let (goal, other, actor) = (&made["Reserve a book"], &made["Find a copy"], &made["Member"]);
        let several = [goal.as_str(), actor, &include, &asks];
        let selections: [&[&str]; 11] =
            [&[], &[goal], &[other], &[goal, other], &[actor], &[&include], &[&edge], &[&takes_part], &[&made["Desk"]], &[&asks], &several];
        assert!(has_id(&h, &node_id(&desk)), "{theme:?}");
        for (tool, kind) in TOOLS {
            for chosen in selections {
                let side = rect_of(&h, "workspace.canvas").right_bottom() - vec2(20.0, 260.0);
                in_hand(&mut h, Tool::Select, kind);
                click(&mut h, side);
                select(&mut h, chosen);
                in_hand(&mut h, tool, kind);
                let all = |h: &Window| (revision(h), selected(h), h.state().canvas.tool, notice(h), ids(h), painted(h));
                let before = all(&h);
                assert!(before.1.len() == chosen.len() && before.2 == tool, "{theme:?} {tool:?} {chosen:?}: {before:?}");
                for held in [Modifiers::NONE, Modifiers::SHIFT] {
                    key(&mut h, Key::Enter, held);
                    h.run_steps(2);
                    let lists = (tool, kind) == TOOLS[7] && [&[goal.as_str()][..], &[other]].contains(&chosen) && held.is_none();
                    assert_eq!(has_id(&h, "workspace.choose-target.search"), lists, "{theme:?} {tool:?} {kind:?} {chosen:?} {held:?}");
                    if lists {
                        tap(&mut h, Key::Escape);
                        h.run_steps(2);
                    }
                    assert_eq!(all(&h), before, "{theme:?} {tool:?} {kind:?} {chosen:?} {held:?}");
                }
            }
        }
    });
}

#[test]
fn a_tools_button_and_a_row_of_models_take_enter_themselves_with_any_tool_in_hand() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, .. } = reserving(theme, SIZE);
        let before = revision(&h);
        for ((tool, kind), goal) in TOOLS.into_iter().zip(["Reserve a book", "Renew a loan"].into_iter().cycle()) {
            let goal = &made[goal];
            in_hand(&mut h, tool, kind);
            press(&mut h, &row(goal));
            assert_eq!((selected(&h), h.state().canvas.tool), (vec![goal.clone()], tool), "{theme:?}");
            tap(&mut h, Key::Enter);
            assert!(has_id(&h, "workspace.explorer.rename"), "{theme:?} {tool:?}: the row opens its name");
            tap(&mut h, Key::Escape);
        }
        in_hand(&mut h, Tool::Select, Relate::Include);
        select(&mut h, &[]);
        h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id("workspace.tools.relationship")));
        h.run_steps(2);
        tap(&mut h, Key::Enter);
        let taken = (Tool::Connect("relationship"), true);
        assert_eq!((h.state().canvas.tool, has_keyboard(&h, "workspace.tools.relationship")), taken, "{theme:?}");
        tap(&mut h, Key::Enter);
        assert_eq!((h.state().canvas.tool, revision(&h)), (taken.0, before), "{theme:?}");
        tap(&mut h, Key::Escape);
        assert_eq!((h.state().canvas.tool, keyboard(&h)), (Tool::Select, None), "{theme:?}");
    });
}
