use super::actor_figures::{Window, held, node_id, note, notice, place, selected, undo_label};
use super::actors::agent;
use super::boundary_figures::{painted_in_order, rectangle};
use super::line_ends::{drawn, pulled};
use super::participation_lines::{HINT, Lending, arm, associated, edges, end_handle, lending, lent, on, relate, text};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, select, undo};
use super::*;
use archforge_shell_api::canvas::{EndText, Tool};
use egui::{CursorIcon, Pos2, Rect, vec2};
use serde_json::{Value as Json, json};

const FILLS: [Option<&str>; 2] = [None, Some("#EBF0FE")];

fn framed(h: &mut Window, d: &str, element: &str, fill: Option<&str>) -> String {
    let frame = place(h, d, element, 300, 10);
    agent(h, "diagram.resize", json!({ "node": frame, "width": 600, "height": 480 }));
    if let Some(fill) = fill {
        agent(h, "diagram.style", json!({ "ids": [frame], "fill": fill }));
    }
    select(h, &[]);
    frame
}

fn guest_beside_reserve(l: &mut Lending) {
    agent(&mut l.h, "diagram.move", json!({ "nodes": [l.nodes["Guest"]], "dx": 470, "dy": -210 }));
}

fn away(h: &mut Window) {
    h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
    h.run();
}

fn within(h: &Window, frame: &str, points: &[Pos2]) -> Pos2 {
    let (at, goal) = (rect_of(h, &node_id(frame)).shrink(8.0), points[points.len() - 1]);
    let back = points[points.len() - 2] - goal;
    let p = goal + back.normalized() * back.length().min(24.0);
    assert!(at.contains(p), "{p:?} in {at:?}");
    p
}

#[test]
fn a_line_is_drawn_and_taken_over_a_boundary_as_it_is_without_one() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        guest_beside_reserve(&mut l);
        let crossing = lent(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        let inside = associated(&mut h, &d, (&made["Guest"], &made["Reserve"]), [&nodes["Guest"], &nodes["Reserve"]]);
        let ways = [("straight", false), ("right-angled", false), ("right-angled", true)];
        let route = |h: &mut Window, (routing, avoid): (&str, bool)| {
            agent(h, "diagram.style", json!({ "ids": [d], "routing": routing, "avoid": avoid }));
            select(h, &[]);
            away(h);
            [&crossing.1, &inside.1].map(|edge| drawn(h, &d, edge))
        };
        let bare = ways.map(|way| route(&mut h, way));
        for fill in FILLS {
            let frame = framed(&mut h, &d, &made["Desk"], fill);
            for (way, bare) in ways.into_iter().zip(&bare) {
                let what = format!("{theme:?}, {fill:?}, {way:?}");
                let lines = route(&mut h, way);
                assert_eq!(&lines, bare, "{what}: no line goes around a boundary or ends at it");
                let (behind, _) = rectangle(&h, &frame);
                let all = painted_in_order(&h);
                for ((points, ..), (line, _)) in lines.iter().zip([&crossing, &inside]) {
                    let of_line = |s: &egui::Shape| matches!(s, egui::Shape::Path(p) if p.points == *points);
                    assert!(all.iter().position(of_line).is_some_and(|i| i > behind), "{what}: over the boundary");
                    let at = within(&h, &frame, points);
                    click(&mut h, at);
                    assert_eq!(selected(&h), std::slice::from_ref(line), "{what}: a press on it takes the line");
                    select(&mut h, &[]);
                }
            }
            let kept = node_bounds(&h, &frame);
            let (was, now) = pulled(&mut h, &d, &inside.1, vec2(0.0, 30.0));
            assert!(was != now && undo_label(&h).as_deref() != Some("Move element"), "{theme:?}, {fill:?}: {was:?} is bent in it");
            assert_eq!(node_bounds(&h, &frame), kept, "{theme:?}, {fill:?}: the boundary stays");
            undo(&mut h);
            agent(&mut h, "diagram.unplace", json!({ "nodes": [frame] }));
        }
    });
}

fn end_text(h: &Window, edge: &str, end: u8) -> EndText {
    let found = h.state().canvas.ends.iter().find(|t| t.edge.to_string() == edge && t.end == end);
    found.cloned().unwrap_or_else(|| panic!("the text of end {end}: {:?}", h.state().canvas.ends))
}

fn cursor(h: &mut Window, at: Pos2) -> CursorIcon {
    h.event(egui::Event::PointerMoved(at));
    h.run();
    h.output().platform_output.cursor_icon
}

#[test]
fn a_text_at_a_lines_end_is_dragged_and_put_back_inside_a_boundary() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        guest_beside_reserve(&mut l);
        let (line, edge) = lent(&mut l);
        let Lending { mut h, made, d, .. } = l;
        agent(&mut h, "uml.association.set-end", json!({ "association": line, "end": 1, "role": "title", "multiplicity": "1..3" }));
        for fill in FILLS {
            let what = format!("{theme:?}, {fill:?}");
            let frame = framed(&mut h, &d, &made["Desk"], fill);
            let (at, whole) = (end_text(&h, &edge, 1).rect, rect_of(&h, &node_id(&frame)));
            assert!(whole.contains(at.center()), "{what}: {at:?} in {whole:?}");
            assert_eq!(cursor(&mut h, at.center()), CursorIcon::Grab, "{what}: it can be taken");
            let free = whole.center_bottom() - vec2(0.0, 30.0);
            assert_ne!(cursor(&mut h, free), CursorIcon::Grab, "{what}: the empty inside can't");
            let kept = node_bounds(&h, &frame);
            drag(&mut h, at.center(), at.center() + vec2(30.0, 60.0));
            h.run();
            let moved = end_text(&h, &edge, 1).rect;
            assert!(moved.center().distance(at.center() + vec2(30.0, 60.0)) < 2.0, "{what}: {at:?} to {moved:?}");
            assert!(whole.contains(moved.center()), "{what}");
            assert_eq!(node_bounds(&h, &frame), kept, "{what}: the boundary stays");
            double_click(&mut h, moved.center());
            h.run();
            assert_eq!(end_text(&h, &edge, 1).rect, at, "{what}: a double click puts it back");
            assert!(h.state().canvas.rename.is_none(), "{what}: and opens no name");
            assert_eq!(node_bounds(&h, &frame), kept, "{what}");
            agent(&mut h, "diagram.unplace", json!({ "nodes": [frame] }));
        }
    });
}

#[test]
fn a_notes_link_ends_at_the_line_or_figure_it_is_dropped_on_before_the_boundary() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        guest_beside_reserve(&mut l);
        let (_, edge) = lent(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        let frame = framed(&mut h, &d, &made["Desk"], Some("#EBF0FE"));
        let paper = note(&mut h, &d, (640, 340));
        let line = drawn(&h, &d, &edge).0;
        let places = [("the line", within(&h, &frame, &line), &edge), ("a goal", on(&h, &nodes["Reserve"]), &nodes["Reserve"])];
        let places = places.into_iter().chain([("the empty inside", rect_of(&h, &node_id(&frame)).center_bottom() - vec2(0.0, 30.0), &frame)]);
        for (what, to, target) in places.collect::<Vec<_>>() {
            for way in ["the tool", "the handle"] {
                let from = if way == "the tool" {
                    press(&mut h, "workspace.tools.link");
                    on(&h, &paper)
                } else {
                    select(&mut h, &[&paper]);
                    rect_of(&h, "workspace.canvas.adorn.link").center()
                };
                drag(&mut h, from, to);
                let all = edges(&mut h, &d);
                let links: Vec<&Json> = all.iter().filter(|e| e["element"].is_null()).collect();
                let [link] = links[..] else { panic!("{theme:?}, {way} to {what}: one link in {all:?}, {:?}", notice(&h)) };
                assert_eq!([text(&link["source"]), text(&link["target"])], [paper.clone(), target.clone()], "{theme:?}, {way} to {what}");
                undo(&mut h);
            }
        }
    });
}

#[test]
fn the_relationship_tool_joins_an_actor_and_a_goal_in_or_over_a_boundary() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        guest_beside_reserve(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        let frame = framed(&mut h, &d, &made["Desk"], Some("#EBF0FE"));
        for (from, to) in [("Member", "Lend a book"), ("Lend a book", "Member"), ("Guest", "Reserve"), ("Reserve", "Guest")] {
            relate(&mut h, &nodes[from], &nodes[to]);
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Add association")), "{theme:?}: {from} to {to}");
            let [edge] = &edges(&mut h, &d)[..] else { panic!("{theme:?}: one line from {from} to {to}") };
            let mut ends = [text(&edge["source"]), text(&edge["target"])];
            let mut both = [nodes[from].clone(), nodes[to].clone()];
            (ends.sort(), both.sort());
            assert_eq!(ends, both, "{theme:?}: {from} to {to}, never at {frame}");
            undo(&mut h);
        }
    });
}

#[derive(Debug, PartialEq)]
struct Tried {
    said_while_held: Vec<Vec<String>>,
    marked: Vec<bool>,
    notice: Option<String>,
    selected: usize,
    changed: bool,
    lines: usize,
    tool: Tool,
    menu: bool,
}

fn tried(h: &mut Window, d: &str, from: Pos2, to: &[Pos2]) -> Tried {
    let before = rows_now(h);
    let (mut said_while_held, mut marked) = (Vec::new(), Vec::new());
    held(h, from, to, |h| {
        let bar = has_id(h, HINT).then(|| rect_of(h, HINT));
        let in_it = |(text, at): &(String, Rect)| bar.is_some_and(|bar| bar.intersects(*at)) && !text.starts_with('«');
        said_while_held.push(text_boxes(h).into_iter().filter(in_it).map(|(text, _)| text).collect());
        marked.push(h.state().canvas.over.is_some());
    });
    let changed = rows_now(h) != before;
    let lines = edges(h, d).len();
    let canvas = &h.state().canvas;
    let (tool, menu) = (canvas.tool, canvas.popover.is_some() || canvas.rename.is_some());
    let tried = Tried { said_while_held, marked, notice: notice(h), selected: selected(h).len(), changed, lines, tool, menu };
    if changed {
        undo(h);
        assert_eq!(rows_now(h), before, "one undo step");
    }
    tried
}

#[test]
fn the_empty_inside_of_a_boundary_is_the_empty_canvas_to_a_dragged_line() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        guest_beside_reserve(&mut l);
        let (line, _) = lent(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        let free = rect_of(&h, &node_id(&nodes["Reserve"])).center() + vec2(150.0, 140.0);
        let margin = rect_of(&h, &node_id(&nodes["Guest"])).left_top() + vec2(4.0, 4.0);
        let all = |h: &mut Window| -> Vec<(&'static str, Tried)> {
            let [member, reserve] = ["Member", "Reserve"].map(|name| on(h, &nodes[name]));
            let mut with_tool = |what, from, to: &[Pos2]| {
                select(h, &[]);
                arm(h);
                (what, tried(h, &d, from, to))
            };
            let mut all = vec![
                with_tool("an actor's line let go in it", member, &[free]),
                with_tool("a goal's line let go in it", reserve, &[free]),
                with_tool("an actor's line over it to a goal", member, &[free, reserve]),
                with_tool("a press in it", free, &[]),
                with_tool("a press dragged on in it", free, &[free + vec2(0.0, 40.0)]),
                with_tool("a press dragged to a goal", free, &[reserve]),
                with_tool("a press beside a figure's outline", margin, &[reserve]),
            ];
            select(h, &[&made["Member"]]);
            let handle = rect_of(h, "workspace.canvas.adorn.connect").center();
            all.push(("the handle beside an actor", tried(h, &d, handle, &[free])));
            for end in ["source", "target"] {
                select(h, &[&line]);
                let handle = end_handle(h, end);
                all.push((if end == "source" { "the actor's end" } else { "the goal's end" }, tried(h, &d, handle, &[free])));
            }
            all
        };
        let bare = all(&mut h);
        assert!(bare[0].1.notice.is_some() && bare[2].1.changed && !bare[3].1.changed && bare[6].1.changed, "{theme:?}: {bare:?}");
        for fill in FILLS {
            let frame = framed(&mut h, &d, &made["Desk"], fill);
            let whole = rect_of(&h, &node_id(&frame));
            assert!(whole.contains(free) && whole.contains(margin), "{theme:?}: {free:?} and {margin:?} in {whole:?}");
            for (now, bare) in all(&mut h).into_iter().zip(&bare) {
                assert_eq!(&now, bare, "{theme:?}, {fill:?}");
            }
            select(&mut h, &[&made["Desk"]]);
            assert!(!has_id(&h, "workspace.canvas.adorn.connect"), "{theme:?}: no handle draws a line from it");
            agent(&mut h, "diagram.unplace", json!({ "nodes": [frame] }));
        }
    });
}
