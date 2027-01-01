use super::actor_figures::{Window, added_goal, held, id, name_id, node_id, note, notice, open, place, redo, revision, selected, undo_label};
use super::actors::{added, agent};
use super::effective::cut_short;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, run, select, tap, undo};
use super::*;
use archforge_diagram::figure::EndMark;
use archforge_mof::Obj;
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::unnamed;
use archforge_ui_egui::ux::palette;
use archforge_uml as u;
use egui::{Key, Pos2, vec2};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const TOOL: &str = "workspace.tools.relationship";
const KINDS: &str = "workspace.tools.relationship-kinds";
const HINT: &str = "workspace.canvas.gestureHint";
const ALREADY: &str = "These two are associated already";
const TO_GOAL: &str = "Drop the line on a use case";
const TO_ACTOR: &str = "Drop the line on an actor";
const LONG: &str = "Member of the reading club for the children of the northern district who has paid the fee for this year";

type Names = BTreeMap<&'static str, String>;

struct Lending {
    h: Window,
    made: Names,
    nodes: Names,
    d: String,
}

const PLACED: [(&str, i32, i32); 6] =
    [("Member", 60, 60), ("Clerk", 60, 320), ("Lend a book", 360, 40), ("Reserve", 420, 200), ("Renew", 360, 340), ("Guest", 240, 400)];

fn lending(theme: ThemeKind, size: egui::Vec2) -> Lending {
    let (mut h, mut made) = library(theme, size);
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    h.state_mut().in_window_menu = true;
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    for name in ["Member", "Clerk", "Guest"] {
        made.insert(name, added(&mut h, &made["Services"], name));
    }
    for (name, owner) in [("Lend a book", "Services"), ("Reserve", "Desk"), ("Renew", "Services")] {
        made.insert(name, added_goal(&mut h, &made[owner], name));
    }
    let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Lending" }));
    open(&mut h, &d);
    let nodes = PLACED.map(|(name, x, y)| (name, place(&mut h, &d, &made[name], x, y))).into_iter().collect();
    h.run();
    Lending { h, made, nodes, d }
}

fn edges(h: &mut Window, d: &str) -> Vec<Json> {
    agent(h, "diagram.get", json!({ "diagram": d }))["edges"].as_array().unwrap().clone()
}

fn associations(h: &Window) -> Vec<Obj> {
    let st = doc(h);
    st.alive().filter(|o| st.class_of(*o).ok() == Some(u::ASSOCIATION)).collect()
}

fn joined(h: &Window, a: &str) -> (String, String) {
    let st = doc(h);
    let (from, to) = u::figures::ends(st, st.by_uuid(id(a)).unwrap()).unwrap();
    (archforge_core::name_of(st, from), archforge_core::name_of(st, to))
}

fn text(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn on(h: &Window, node: &str) -> Pos2 {
    let card = rect_of(h, &node_id(node));
    if ids(h).contains(&name_id(node)) { egui::pos2(card.center().x, card.top() + card.height() * 0.45) } else { card.center() }
}

fn arm(h: &mut Window) {
    h.state_mut().canvas.notice = None;
    press(h, TOOL);
    assert_eq!(h.state().canvas.tool, Tool::Connect("relationship"));
}

#[test]
fn the_tool_and_its_menus_offer_the_association_alone() {
    use uml_relate::Relate;
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, d } = lending(theme, SIZE);
        let classes = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Classes" }));
        h.run();
        let named = |h: &Window, prefix: &str| -> Vec<String> {
            h.state().widgets().iter().filter_map(|w| w.id.strip_prefix(prefix)).map(str::to_string).collect()
        };
        let bar = named(&h, "workspace.tools.");
        assert_eq!(bar[..8], ["select", "pan", "note", "link", "actor", "use-case", "relationship", "relationship-kinds"], "{theme:?}");
        assert!(rect_of(&h, TOOL).left() > rect_of(&h, "workspace.tools.use-case").right(), "{theme:?}: after Use case");
        let sections = archforge_ui_egui::model_menu::sections(h.state());
        assert_eq!(sections[..2], [vec!["model.actor", "model.use-case"], vec!["model.relate.association"]], "{theme:?}");
        for way in 0..3 {
            armed_by(&mut h, way);
            assert_eq!((h.state().canvas.tool, h.state().canvas.popover), (Tool::Connect("relationship"), None), "{theme:?} {way}");
        }
        press(&mut h, KINDS);
        assert_eq!(named(&h, "workspace.relate."), ["association"], "{theme:?}");
        assert!(rect_of(&h, "workspace.canvas").contains_rect(rect_of(&h, "workspace.relate.association")), "{theme:?}");
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
        tap(&mut h, Key::Escape);
        assert!(named(&h, "workspace.relate.").is_empty(), "{theme:?}");

        open(&mut h, &classes);
        press(&mut h, KINDS);
        press(&mut h, "workspace.relate.composition");
        open(&mut h, &d);
        relate(&mut h, &nodes["Member"], &nodes["Reserve"]);
        assert_eq!((notice(&h), associations(&h).len()), (None, 1), "{theme:?}: what structure diagrams draw next changes nothing here");
        armed_by(&mut h, 1);
        assert_eq!(uml_of(h.state()).relation, Relate::Composition, "{theme:?}: and the other way round");
    });
}

#[test]
fn the_tool_is_taken_by_keys_alone() {
    let Lending { mut h, .. } = lending(ThemeKind::Light, SIZE);
    for (from, rows) in [(TOOL, 0), (KINDS, 1)] {
        h.state_mut().canvas.tool = Tool::Select;
        h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(from)));
        h.run();
        tap(&mut h, Key::Enter);
        if rows == 1 {
            assert!(ids(&h).contains(&"workspace.relate.association".to_string()));
            let row = archforge_ui_egui::widgets::egui_id("workspace.relate.association");
            let reached = (0..80).any(|_| {
                tap(&mut h, Key::Tab);
                h.ctx.memory(|m| m.has_focus(row))
            });
            assert!(reached, "the row is reached by Tab");
            tap(&mut h, Key::Enter);
        }
        assert_eq!(h.state().canvas.tool, Tool::Connect("relationship"), "{from}");
    }
}

fn relate(h: &mut Window, from: &str, to: &str) {
    arm(h);
    let (from, to) = (on(h, from), on(h, to));
    drag(h, from, to);
}

fn painted_paths(h: &Window) -> Vec<(Vec<Pos2>, f32, egui::Color32)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(Vec<Pos2>, f32, egui::Color32)>) {
        match s {
            egui::Shape::LineSegment { points, stroke } => out.push((points.to_vec(), stroke.width, stroke.color)),
            egui::Shape::Path(p) if !p.closed => {
                if let egui::epaint::ColorMode::Solid(ink) = p.stroke.color {
                    out.push((p.points.clone(), p.stroke.width, ink));
                }
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

fn drawn(h: &Window, d: &str, edge: &str) -> (Vec<Pos2>, f32, egui::Color32) {
    let s = h.state().session.as_ref().unwrap();
    let (store, canvas) = (s.doc(), &h.state().canvas);
    let of = |id: &str| store.by_uuid(super::actor_figures::id(id)).unwrap();
    let grid = archforge_shell_api::canvas::grid(store, s.view(), of(d));
    let origin = rect_of(h, "workspace.canvas").min + canvas.pan;
    let line: Vec<Pos2> = grid.line(of(edge)).unwrap().iter().map(|(x, y)| origin + vec2(*x as f32, *y as f32) * canvas.zoom).collect();
    let (source, target) = archforge_diagram::drawable(store, of(edge)).unwrap();
    for (node, end) in [(source, line[0]), (target, line[line.len() - 1])] {
        let (at, outline) = ((end - origin) / canvas.zoom, grid.outline(node).unwrap());
        let (x, y) = (f64::from(at.x), f64::from(at.y));
        let inside = |by: f64| {
            let (cx, cy) = outline.body.center();
            let (dx, dy) = (cx - x, cy - y);
            let far = dx.hypot(dy).max(1e-9);
            outline.contains(x + dx / far * by, y + dy / far * by)
        };
        assert!(inside(0.05) && !inside(-0.05), "{end:?} is on the outline {outline:?}");
    }
    let same = |points: &[Pos2]| points.len() == line.len() && points.iter().zip(&line).all(|(a, b)| a.distance(*b) < 0.1);
    let mine: Vec<_> = painted_paths(h).into_iter().filter(|(points, width, _)| *width <= 6.0 && same(points)).collect();
    let [one] = &mine[..] else { panic!("{line:?} is painted once as one whole line: {mine:?}") };
    one.clone()
}

fn armed_by(h: &mut Window, way: usize) {
    h.state_mut().canvas.tool = Tool::Select;
    h.run();
    match way {
        0 => press(h, TOOL),
        1 => {
            press(h, KINDS);
            press(h, "workspace.relate.association");
        }
        _ => {
            click_menu(h, "strip.menu.model");
            click_menu(h, "strip.menu.row.model.relate.association");
        }
    }
}

#[test]
fn an_association_is_drawn_from_either_figure() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, d } = lending(theme, SIZE);
        let before = rows_now(&h);
        let p = palette(theme.is_dark());
        for (from, to) in [("Member", "Lend a book"), ("Lend a book", "Member"), ("Reserve", "Clerk")] {
            let steps = revision(&h);
            relate(&mut h, &nodes[from], &nodes[to]);
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Add association")), "{theme:?} {from} {to}");
            assert!(revision(&h) > steps, "{theme:?}");
            let [edge] = &edges(&mut h, &d)[..] else { panic!("one line") };
            let (edge, line) = (text(&edge["id"]), text(&edge["element"]));
            assert_eq!(associations(&h).len(), 1, "{theme:?}");
            let (actor, goal) = if made[from] == made["Lend a book"] || from == "Reserve" { (to, from) } else { (from, to) };
            assert_eq!(joined(&h, &line), (actor.to_string(), goal.to_string()), "{theme:?}: the same association from either side");
            assert_eq!(selected(&h), std::slice::from_ref(&line), "{theme:?}: the line is selected");
            assert_eq!(h.state().canvas.tool, Tool::Select, "{theme:?}");
            assert_eq!(drawn(&h, &d, &edge).2, egui::Color32::from(p.accent), "{theme:?}: selected");
            select(&mut h, &[]);
            let (_, width, ink) = drawn(&h, &d, &edge);
            assert_eq!((width, ink), (1.5, egui::Color32::from(p.text_secondary)), "{theme:?}: as a line between classes");
            let figure = u::UmlNotation;
            let marks = archforge_diagram::Notation::line(&figure, doc(&h), doc(&h).by_uuid(id(&line)).unwrap()).unwrap().ends.map(|e| e.mark);
            assert_eq!(marks, [EndMark::None; 2], "{theme:?}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}: the association and its line are one undo step");
            redo(&mut h);
            assert_eq!(edges(&mut h, &d).len(), 1, "{theme:?}");
            undo(&mut h);
        }
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
    });
}

#[test]
fn a_line_is_drawn_at_every_zoom_between_figures_of_every_size() {
    let sizes: [(&str, [f64; 4], [f64; 4]); 6] = [
        ("as made", [60.0, 60.0, 74.0, 107.0], [360.0, 40.0, 170.0, 70.0]),
        ("touching", [60.0, 60.0, 74.0, 107.0], [134.0, 80.0, 170.0, 70.0]),
        ("small", [60.0, 60.0, 20.0, 30.0], [300.0, 200.0, 20.0, 20.0]),
        ("wide and flat", [60.0, 300.0, 172.0, 149.0], [100.0, 40.0, 900.0, 24.0]),
        ("tall", [700.0, 60.0, 74.0, 400.0], [60.0, 40.0, 60.0, 700.0]),
        ("one over the other", [200.0, 420.0, 74.0, 107.0], [180.0, 40.0, 170.0, 70.0]),
    ];
    let mut drawn_at = std::collections::BTreeSet::new();
    for name in ["Member", LONG] {
        for (size, actor, goal) in sizes {
            for (zoom, pan) in [(1.0, vec2(40.0, 30.0)), (0.35, vec2(210.0, 90.0)), (1.7, vec2(-40.0, -30.0))] {
                let Lending { mut h, made, nodes, d } = lending(ThemeKind::Light, egui::vec2(1900.0, 1300.0));
                agent(&mut h, "uml.actor.rename", json!({ "actor": made["Member"], "name": name }));
                let others: Vec<&String> = ["Clerk", "Reserve", "Renew", "Guest"].iter().map(|n| &nodes[n]).collect();
                agent(&mut h, "diagram.unplace", json!({ "nodes": others }));
                for (node, [x, y, width, height]) in [(&nodes["Member"], actor), (&nodes["Lend a book"], goal)] {
                    let at = node_bounds(&h, node);
                    agent(&mut h, "diagram.move", json!({ "nodes": [node], "dx": x - at.x, "dy": y - at.y }));
                    agent(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": height }));
                }
                h.state_mut().canvas.zoom = zoom;
                h.state_mut().canvas.pan = pan;
                h.run();
                let how = format!("{name}, {size}, at {zoom}");
                let canvas = rect_of(&h, "workspace.canvas");
                let both = [&nodes["Member"], &nodes["Lend a book"]];
                if !both.iter().all(|n| has_id(&h, &node_id(n)) && canvas.shrink(30.0).contains(on(&h, n))) {
                    continue;
                }
                drawn_at.insert((name, size, (zoom * 100.0) as u32));
                relate(&mut h, &nodes["Member"], &nodes["Lend a book"]);
                assert_eq!(notice(&h), None, "{how}");
                let [edge] = &edges(&mut h, &d)[..] else { panic!("{how}: one line") };
                let edge = text(&edge["id"]);
                for routing in ["straight", "right-angled", "curved"] {
                    agent(&mut h, "diagram.style", json!({ "ids": [d], "routing": routing }));
                    if routing != "curved" {
                        drawn(&h, &d, &edge);
                    }
                }
            }
        }
    }
    assert!(drawn_at.len() > 30, "{drawn_at:?}");
}

#[test]
fn a_pair_that_is_associated_is_never_associated_again() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, d } = lending(theme, SIZE);
        let other = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Shop"], "name": "Other" }));
        relate(&mut h, &nodes["Member"], &nodes["Lend a book"]);
        let line = selected(&h);
        for (from, to) in [("Member", "Lend a book"), ("Lend a book", "Member")] {
            select(&mut h, &[]);
            let before = (rows_now(&h), revision(&h));
            relate(&mut h, &nodes[from], &nodes[to]);
            assert_eq!((notice(&h).as_deref(), selected(&h)), (Some(ALREADY), line.clone()), "{theme:?}: its line is selected");
            assert_eq!((rows_now(&h), revision(&h)), before, "{theme:?}: nothing was changed");
            assert!(painted(&h).iter().any(|t| t == ALREADY), "{theme:?}: said on the canvas");
        }
        let edge = text(&edges(&mut h, &d)[0]["id"]);
        agent(&mut h, "diagram.disconnect", json!({ "edge": edge }));
        for (from, to) in [("Member", "Lend a book"), ("Lend a book", "Member")] {
            relate(&mut h, &nodes[from], &nodes[to]);
            assert_eq!((undo_label(&h).as_deref(), selected(&h)), (Some("Draw association"), line.clone()), "{theme:?}");
            assert_eq!(associations(&h).len(), 1, "{theme:?}: never a second association");
            let edge = text(&edges(&mut h, &d)[0]["id"]);
            drawn(&h, &d, &edge);
            undo(&mut h);
            assert_eq!((edges(&mut h, &d).len(), associations(&h).len()), (0, 1), "{theme:?}: one undo step");
        }
        let there = ["Member", "Lend a book"].map(|name| place(&mut h, &other, &made[name], 100 + 300 * i32::from(name != "Member"), 100));
        open(&mut h, &other);
        relate(&mut h, &there[0], &there[1]);
        assert_eq!((edges(&mut h, &other).len(), edges(&mut h, &d).len(), associations(&h).len()), (1, 0, 1), "{theme:?}: where it was drawn");
    });
}

#[test]
fn a_line_let_go_after_an_agent_associated_the_two_draws_that_association() {
    for shown in [false, true] {
        let Lending { mut h, made, nodes, d } = lending(ThemeKind::Light, SIZE);
        arm(&mut h);
        let (from, to) = (on(&h, &nodes["Member"]), on(&h, &nodes["Reserve"]));
        let button = |h: &mut Window, pos, pressed| {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run();
        };
        h.event(egui::Event::PointerMoved(from));
        button(&mut h, from, true);
        h.event(egui::Event::PointerMoved(to));
        h.run();
        assert!(painted_has(&h, "Let go to associate this actor and this use case"), "{:?}", painted(&h));
        let line = run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Reserve"] }));
        if shown {
            let ends = json!({ "diagram": d, "element": line, "source": nodes["Member"], "target": nodes["Reserve"] });
            agent(&mut h, "diagram.connect", ends);
        }
        for words in [ALREADY, if shown { "Let go to select their line" } else { "Let go to draw their line" }] {
            assert!(painted_has(&h, words), "{words} in {:?}", painted(&h));
        }
        button(&mut h, to, false);
        assert_eq!((notice(&h).as_deref(), selected(&h)), (Some(ALREADY), vec![line]), "{shown}");
        assert_eq!((associations(&h).len(), edges(&mut h, &d).len()), (1, 1), "{shown}");
    }
}

#[test]
fn a_line_let_go_elsewhere_makes_nothing_and_says_where_it_ends() {
    in_both_appearances(|theme| {
        let Lending { mut h, nodes, d, .. } = lending(theme, SIZE);
        let paper = note(&mut h, &d, (560, 330));
        h.run();
        let canvas = rect_of(&h, "workspace.canvas");
        let empty = egui::pos2(on(&h, &nodes["Member"]).x + 110.0, on(&h, &nodes["Member"]).y + 110.0);
        assert!(canvas.contains(empty));
        let partner = "UML associates an actor only with a use case, a component or a class";
        let scope = "UML allows this association, but Archforge associates an actor only with a use case and a use case only with an actor";
        let subject = "{goal} is associated with itself, or would be";
        let before = (rows_now(&h), revision(&h));
        let cases: Vec<(&str, &str, Option<String>, Option<&str>, &str)> = vec![
            ("another actor", "Member", Some(nodes["Clerk"].clone()), Some(partner), TO_GOAL),
            ("itself", "Member", Some(nodes["Member"].clone()), Some(partner), TO_GOAL),
            ("another goal", "Lend a book", Some(nodes["Renew"].clone()), Some(scope), TO_ACTOR),
            ("itself", "Lend a book", Some(nodes["Lend a book"].clone()), Some(scope), TO_ACTOR),
            ("a note", "Member", Some(paper.clone()), None, TO_GOAL),
            ("the canvas", "Member", None, None, TO_GOAL),
            ("a note", "Reserve", Some(paper.clone()), None, TO_ACTOR),
            ("the canvas", "Reserve", None, None, TO_ACTOR),
        ];
        for (what, from, to, why, next) in cases {
            arm(&mut h);
            let start = on(&h, &nodes[from]);
            let end = to.as_ref().map_or(empty, |n| on(&h, n) + vec2(0.0, if *n == nodes[from] { 9.0 } else { 0.0 }));
            let mut hints = Vec::new();
            held(&mut h, start, &[start + vec2(4.0, 9.0), end], |h| {
                hints = [why, Some(next)].into_iter().flatten().filter(|words| !painted_has(h, words)).map(str::to_string).collect();
                assert!(ids(h).contains(&HINT.to_string()), "{theme:?} {from} to {what}");
            });
            assert_eq!(hints, Vec::<String>::new(), "{theme:?} {from} to {what}: said while it is dragged");
            let said = [why, Some(next)].into_iter().flatten().collect::<Vec<_>>().join("\n");
            assert_eq!(notice(&h), Some(said), "{theme:?} {from} to {what}");
            assert_eq!((rows_now(&h), revision(&h)), before, "{theme:?} {from} to {what}: nothing is made");
            assert_eq!((h.state().canvas.tool, h.state().canvas.over), (Tool::Select, None), "{theme:?}");
        }
        assert!(!painted(&h).iter().any(|t| t.contains(subject)), "{theme:?}");
        assert_eq!(cut_short(&h).iter().filter(|t| t.contains(TO_ACTOR)).count(), 0, "{theme:?}");
    });
}

#[test]
fn a_line_whose_end_an_agent_takes_away_makes_nothing() {
    for (gone, said) in [("Member", None), ("Reserve", Some(TO_GOAL))] {
        for way in ["diagram.unplace", "element.remove"] {
            let Lending { mut h, made, nodes, d } = lending(ThemeKind::Light, SIZE);
            arm(&mut h);
            let (from, to) = (on(&h, &nodes["Member"]), on(&h, &nodes["Reserve"]));
            let mut after = None;
            h.event(egui::Event::PointerMoved(from));
            for (pos, pressed) in [(from, true), (to, false)] {
                if !pressed {
                    h.event(egui::Event::PointerMoved(to));
                    h.run();
                    let what = if way == "diagram.unplace" { json!({ "nodes": [nodes[gone]] }) } else { json!({ "ids": [made[gone]] }) };
                    agent(&mut h, way, what);
                    after = Some(rows_now(&h));
                    assert_eq!(ids(&h).contains(&HINT.to_string()), said.is_some(), "{way} {gone}: a start that is gone ends the drag");
                    assert!(said.is_none_or(|said| painted_has(&h, said)), "{way} {gone}: {:?}", painted(&h));
                }
                h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.run();
            }
            assert_eq!((notice(&h).as_deref(), Some(rows_now(&h))), (said, after), "{way} {gone}");
            assert_eq!((associations(&h).len(), edges(&mut h, &d).len()), (0, 0), "{way} {gone}");
        }
    }
}

#[test]
fn escape_gives_a_dragged_line_up() {
    let Lending { mut h, nodes, .. } = lending(ThemeKind::Light, SIZE);
    let before = rows_now(&h);
    arm(&mut h);
    let (from, to) = (on(&h, &nodes["Member"]), on(&h, &nodes["Reserve"]));
    held(&mut h, from, &[to], |h| assert!(painted_has(h, "Esc cancels")));
    undo(&mut h);
    arm(&mut h);
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    h.event(egui::Event::PointerMoved(to));
    h.run();
    tap(&mut h, Key::Escape);
    assert!(!ids(&h).contains(&HINT.to_string()));
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
    assert_eq!((rows_now(&h), notice(&h), h.state().canvas.tool), (before, None, Tool::Select));
}
