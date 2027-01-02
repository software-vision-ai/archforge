use super::actor_figures::{Window, added_goal, held, id, name_id, node_id, note, notice, open, place, redo, revision, selected, undo_label};
use super::actors::{added, agent, row};
use super::effective::cut_short;
use super::line_ends::drawn;
use super::participation_properties::{ACTOR, APPLY, GO_ACTOR, GO_GOAL, GOAL, SAID, called, pick, there};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, reopened, run, select, tap, undo, with_store};
use super::*;
use archforge_diagram::figure::EndMark;
use archforge_mof::{Obj, Store, Value};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::unnamed;
use archforge_ui_egui::ux::palette;
use archforge_uml as u;
use egui::{Key, Pos2, Rect, vec2};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

pub(super) const TOOL: &str = "workspace.tools.relationship";
pub(super) const KINDS: &str = "workspace.tools.relationship-kinds";
pub(super) const HINT: &str = "workspace.canvas.gestureHint";
const ALREADY: &str = "These two are associated already";
const TO_GOAL: &str = "Drop the line on a use case";
const TO_ACTOR: &str = "Drop the line on an actor";
pub(super) const LONG: &str = "Member of the reading club for the children of the northern district who has paid the fee for this year";

pub(super) type Names = BTreeMap<&'static str, String>;

pub(super) struct Lending {
    pub(super) h: Window,
    pub(super) made: Names,
    pub(super) nodes: Names,
    pub(super) d: String,
}

const PLACED: [(&str, i32, i32); 6] =
    [("Member", 60, 60), ("Clerk", 60, 320), ("Lend a book", 360, 40), ("Reserve", 420, 200), ("Renew", 360, 340), ("Guest", 240, 400)];

pub(super) fn lending(theme: ThemeKind, size: egui::Vec2) -> Lending {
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

pub(super) fn edges(h: &mut Window, d: &str) -> Vec<Json> {
    agent(h, "diagram.get", json!({ "diagram": d }))["edges"].as_array().unwrap().clone()
}

fn associations(h: &Window) -> Vec<Obj> {
    let st = doc(h);
    st.alive().filter(|o| st.class_of(*o).ok() == Some(u::ASSOCIATION)).collect()
}

pub(super) fn joined(h: &Window, a: &str) -> (String, String) {
    let st = doc(h);
    let (from, to) = u::figures::ends(st, st.by_uuid(id(a)).unwrap()).unwrap();
    (archforge_core::name_of(st, from), archforge_core::name_of(st, to))
}

pub(super) fn text(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_string()
}

pub(super) fn on(h: &Window, node: &str) -> Pos2 {
    let card = rect_of(h, &node_id(node));
    if ids(h).contains(&name_id(node)) { egui::pos2(card.center().x, card.top() + card.height() * 0.45) } else { card.center() }
}

pub(super) fn arm(h: &mut Window) {
    press(h, TOOL);
    assert_eq!(h.state().canvas.tool, Tool::Connect("relationship"));
}

#[test]
fn the_tool_and_its_menus_offer_the_association_and_the_include() {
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
        assert_eq!(sections[..2], [vec!["model.actor", "model.use-case"], vec!["model.relate.association", "model.relate.include"]], "{theme:?}");
        for way in 0..3 {
            armed_by(&mut h, way);
            assert_eq!((h.state().canvas.tool, h.state().canvas.popover), (Tool::Connect("relationship"), None), "{theme:?} {way}");
        }
        press(&mut h, KINDS);
        assert_eq!(named(&h, "workspace.relate."), ["association", "include"], "{theme:?}");
        let rows = ["association", "include"].map(|kind| rect_of(&h, &format!("workspace.relate.{kind}")));
        assert!(
            rows.iter().all(|row| rect_of(&h, "workspace.canvas").contains_rect(*row)) && rows[0].bottom() <= rows[1].top(),
            "{theme:?}: {rows:?}"
        );
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
        tap(&mut h, Key::Escape);
        assert!(named(&h, "workspace.relate.").is_empty(), "{theme:?}");

        let face = |h: &Window| {
            let at = rect_of(h, TOOL);
            let lines: Vec<_> = painted_paths(h).into_iter().filter(|(points, ..)| points.iter().all(|p| at.contains(*p))).collect();
            (called(h, TOOL), lines)
        };
        let was = face(&h);
        open(&mut h, &classes);
        press(&mut h, KINDS);
        press(&mut h, "workspace.relate.composition");
        assert_ne!(face(&h), was, "{theme:?}: a composition there");
        open(&mut h, &d);
        assert_eq!(face(&h), was, "{theme:?}: the association here");
        relate(&mut h, &nodes["Member"], &nodes["Reserve"]);
        assert_eq!((notice(&h), associations(&h).len()), (None, 1), "{theme:?}: what structure diagrams draw next changes nothing here");
        armed_by(&mut h, 1);
        assert_eq!(uml_of(h.state()).relation, Relate::Composition, "{theme:?}: and the other way round");
    });
}

#[test]
fn the_tool_is_taken_by_keys_alone() {
    let Lending { mut h, .. } = lending(ThemeKind::Light, SIZE);
    use uml_relate::Relate;
    let kinds = [(None, Relate::Association), (Some("include"), Relate::Include), (Some("association"), Relate::Association)];
    for (row, kind) in kinds {
        h.state_mut().canvas.tool = Tool::Select;
        h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(if row.is_some() { KINDS } else { TOOL })));
        h.run();
        tap(&mut h, Key::Enter);
        if let Some(row) = row {
            let row = archforge_ui_egui::widgets::egui_id(&format!("workspace.relate.{row}"));
            let reached = (0..80).any(|_| {
                tap(&mut h, Key::Tab);
                h.ctx.memory(|m| m.has_focus(row))
            });
            assert!(reached, "the row of {kind:?} is reached by Tab");
            tap(&mut h, Key::Enter);
        }
        assert_eq!(h.state().canvas.tool, Tool::Connect("relationship"), "{kind:?}");
        assert_eq!(uml_of(h.state()).use_case_relation, kind);
    }
}

pub(super) fn relate(h: &mut Window, from: &str, to: &str) {
    arm(h);
    let (from, to) = (on(h, from), on(h, to));
    drag(h, from, to);
}

pub(super) fn painted_paths(h: &Window) -> Vec<(Vec<Pos2>, f32, egui::Color32)> {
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

pub(super) fn armed_by(h: &mut Window, way: usize) {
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
fn a_line_is_drawn_from_the_handle_beside_a_selected_figure() {
    const HANDLE: &str = "workspace.canvas.adorn.connect";
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, d } = lending(theme, SIZE);
        for (from, to, elsewhere) in [("Member", "Lend a book", TO_GOAL), ("Renew", "Clerk", TO_ACTOR)] {
            let before = edges(&mut h, &d).len();
            select(&mut h, &[&made[from]]);
            let (handle, empty) = (rect_of(&h, HANDLE).center(), rect_of(&h, "workspace.canvas").min + vec2(20.0, 20.0));
            drag(&mut h, handle, empty);
            assert_eq!((notice(&h).as_deref(), edges(&mut h, &d).len()), (Some(elsewhere), before), "{theme:?} {from}");
            select(&mut h, &[&made[from]]);
            let (handle, onto) = (rect_of(&h, HANDLE).center(), on(&h, &nodes[to]));
            drag(&mut h, handle, onto);
            let lines = edges(&mut h, &d);
            assert_eq!((notice(&h), lines.len()), (None, before + 1), "{theme:?} {from}");
            assert!(lines.iter().any(|l| selected(&h) == [text(&l["element"])]), "{theme:?} {from}: the line is selected");
        }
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

pub(super) fn associated(h: &mut Window, d: &str, (from, to): (&str, &str), nodes: [&str; 2]) -> (String, String) {
    let line = run(h, "uml.association.add", json!({ "from": from, "to": to }));
    let edge = json!({ "diagram": d, "element": line, "source": nodes[0], "target": nodes[1] });
    let edge = agent(h, "diagram.connect", edge)["id"].as_str().unwrap().to_string();
    h.run();
    (line, edge)
}

pub(super) fn lent(l: &mut Lending) -> (String, String) {
    let (made, nodes, d) = (&l.made, &l.nodes, l.d.clone());
    associated(&mut l.h, &d, (&made["Member"], &made["Lend a book"]), [&nodes["Member"], &nodes["Lend a book"]])
}

pub(super) fn end_handle(h: &Window, end: &str) -> Pos2 {
    rect_of(h, &format!("workspace.canvas.line-end.{end}")).center()
}

pub(super) fn middle(points: &[Pos2]) -> Pos2 {
    let (a, b) = points.windows(2).map(|w| (w[0], w[1])).max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1))).unwrap();
    a + (b - a) / 2.0
}

#[test]
fn an_end_dragged_onto_another_figure_moves_it() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (line, edge) = lent(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        let other = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Shop"], "name": "Other" }));
        let there =
            ["Member", "Lend a book", "Clerk"].map(|name| (name, place(&mut h, &other, &made[name], 60, if name == "Clerk" { 400 } else { 60 })));
        agent(&mut h, "diagram.move", json!({ "nodes": [there[1].1], "dx": 400, "dy": 0 }));
        agent(&mut h, "diagram.connect-all", json!({ "diagram": other }));
        agent(&mut h, "diagram.route", json!({ "edge": edge, "points": [{ "x": 300, "y": 30 }] }));
        agent(&mut h, "diagram.style", json!({ "ids": [edge], "stroke": "#C25E0A", "line": 3, "routing": "straight" }));
        agent(&mut h, "uml.relationship.rename", json!({ "relationship": line, "name": "borrows" }));
        h.run();
        let shown = |h: &mut Window, d: &str| edges(h, d).into_iter().map(|e| (text(&e["source"]), text(&e["target"]))).collect::<Vec<_>>();
        let kept = |h: &mut Window| {
            let e = edges(h, &d).remove(0);
            (e["id"].clone(), e["element"].clone(), e["style"].clone(), e["title"].clone())
        };
        let before = (kept(&mut h), rows_now(&h));
        for (end, onto, ends) in [("source", "Clerk", ("Clerk", "Lend a book")), ("target", "Reserve", ("Member", "Reserve"))] {
            select(&mut h, &[&line]);
            let source = text(&edges(&mut h, &d)[0]["source"]);
            let handle = end_handle(&h, if source == nodes["Member"] { end } else { if end == "source" { "target" } else { "source" } });
            let to = on(&h, &nodes[onto]);
            let mut said = false;
            held(&mut h, handle, &[to], |h| said = painted_has(h, "Let go to move this end here"));
            assert!(said, "{theme:?} {end}");
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Reconnect relationship")), "{theme:?} {end}");
            assert_eq!(joined(&h, &line), (ends.0.to_string(), ends.1.to_string()), "{theme:?} {end}");
            let pair = [(nodes[ends.0].clone(), nodes[ends.1].clone())];
            assert!(shown(&mut h, &d) == pair || shown(&mut h, &d) == [(pair[0].1.clone(), pair[0].0.clone())], "{theme:?} {end}");
            assert_eq!(kept(&mut h), before.0, "{theme:?} {end}: the same line in the same look");
            assert_eq!(shown(&mut h, &other).len(), usize::from(onto == "Clerk"), "{theme:?} {end}: it follows where both ends are shown");
            assert_eq!(selected(&h), std::slice::from_ref(&line), "{theme:?} {end}");
            select(&mut h, &[]);
            drawn(&h, &d, &edge);
            undo(&mut h);
            assert_eq!(rows_now(&h), before.1, "{theme:?} {end}: one undo step");
        }
    });
}

#[test]
fn the_hint_of_a_drag_stands_alone_after_a_refusal() {
    const NEW: &str = "Let go to associate this actor and this use case";
    in_both_appearances(|theme| {
        for (way, first) in [("the tool", NEW), ("the handle beside a figure", NEW), ("a line's end", "Let go to move this end here")] {
            let mut l = lending(theme, SIZE);
            let (line, _) = lent(&mut l);
            let Lending { mut h, made, nodes, .. } = l;
            relate(&mut h, &nodes["Renew"], &nodes["Lend a book"]);
            let refused = notice(&h).unwrap_or_else(|| panic!("{theme:?}: two goals are refused"));
            let from = match way {
                "the tool" => {
                    arm(&mut h);
                    on(&h, &nodes["Member"])
                }
                "the handle beside a figure" => {
                    select(&mut h, &[&made["Member"]]);
                    rect_of(&h, "workspace.canvas.adorn.connect").center()
                }
                _ => {
                    select(&mut h, &[&line]);
                    end_handle(&h, "target")
                }
            };
            assert!(painted_has(&h, &refused), "{theme:?} {way}: said until the drag begins");
            let (onto, mut hint) = (on(&h, &nodes["Reserve"]), Vec::new());
            held(&mut h, from, &[onto], |h| {
                let bar = rect_of(h, HINT);
                hint = text_boxes(h).into_iter().filter(|(_, at)| bar.intersects(*at)).map(|(t, _)| t).collect();
                assert_eq!((notice(h), painted_has(h, &refused)), (None, false), "{theme:?} {way}");
            });
            assert_eq!(hint, [first, "Esc cancels"], "{theme:?} {way}");
        }
    });
}

#[test]
fn the_hint_is_whole_in_a_small_window() {
    in_both_appearances(|theme| {
        let Lending { mut h, nodes, .. } = lending(theme, egui::vec2(1000.0, 600.0));
        (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (0.4, vec2(20.0, 100.0));
        h.run();
        arm(&mut h);
        let (from, onto) = (on(&h, &nodes["Renew"]), on(&h, &nodes["Lend a book"]));
        held(&mut h, from, &[onto], |h| {
            let bar = rect_of(h, HINT);
            assert!(rect_of(h, "workspace.canvas").contains_rect(bar), "{theme:?}: {bar:?}");
            let shown: Vec<_> = text_boxes(h).into_iter().filter(|(_, at)| bar.intersects(*at)).collect();
            assert!(shown.len() == 2 && shown.iter().all(|(_, at)| bar.contains_rect(*at)), "{theme:?}: {shown:?} in {bar:?}");
            assert_eq!(shown[1].0, TO_ACTOR, "{theme:?}");
            let cut = cut_short(h);
            assert!(!cut.iter().any(|t| shown.iter().any(|(s, _)| s == t)), "{theme:?}: {cut:?}");
        });
    });
}

#[test]
fn a_press_with_the_tool_starts_a_new_line_where_another_ends() {
    for (zoom, pan) in [(1.0, vec2(30.0, 30.0)), (0.3, vec2(200.0, 200.0)), (1.6, vec2(0.0, 0.0))] {
        for (shown, from, onto) in [
            ("the line", "Member", "Reserve"),
            ("the line", "Lend a book", "Clerk"),
            ("a figure", "Member", "Reserve"),
            ("a note", "Member", "Reserve"),
        ] {
            let mut l = lending(ThemeKind::Light, egui::vec2(1900.0, 1200.0));
            (l.h.state_mut().canvas.zoom, l.h.state_mut().canvas.pan) = (zoom, pan);
            let (line, edge) = lent(&mut l);
            let Lending { mut h, made, nodes, d } = l;
            let what = format!("from {from} at {zoom}, {shown} selected");
            let note = text(&agent(&mut h, "diagram.note", json!({ "diagram": d, "text": "Asks", "x": 60, "y": 470 }))["id"]);
            select(
                &mut h,
                &[if shown == "the line" {
                    &line
                } else if shown == "a note" {
                    &note
                } else {
                    &made["Clerk"]
                }],
            );
            let ends = drawn_ends(&h, &d, &edge);
            let handles =
                |h: &Window| ids(h).into_iter().filter(|i| ["line-end.", "adorn.connect", "adorn.link"].iter().any(|of| i.contains(of))).count();
            assert!(handles(&h) > 0, "{what}: with Select");
            arm(&mut h);
            assert_eq!(handles(&h), 0, "{what}");
            let (at, end) = (ends[usize::from(from != "Member")], on(&h, &nodes[onto]));
            let start = at + (rect_of(&h, &node_id(&nodes[from])).center() - at).normalized() * 2.0;
            drag(&mut h, start, end);
            assert_eq!((notice(&h), associations(&h).len()), (None, 2), "{what}");
            assert_eq!(joined(&h, &line), ("Member".into(), "Lend a book".into()), "{what}: the first line stays");
            let [new] = &selected(&h)[..] else { panic!("{what}: the new line is selected") };
            let both = if from == "Member" { ("Member".to_string(), onto.to_string()) } else { (onto.to_string(), from.to_string()) };
            assert_eq!(joined(&h, new), both, "{what}");
        }
    }
}

fn drawn_ends(h: &Window, d: &str, edge: &str) -> [Pos2; 2] {
    let s = h.state().session.as_ref().unwrap();
    let of = |of: &str| s.doc().by_uuid(id(of)).unwrap();
    let grid = archforge_shell_api::canvas::grid(s.doc(), s.view(), of(d));
    let canvas = &h.state().canvas;
    let at = |(x, y): (f64, f64)| rect_of(h, "workspace.canvas").min + canvas.pan + vec2(x as f32, y as f32) * canvas.zoom;
    let line = grid.line(of(edge)).unwrap();
    [at(line[0]), at(line[line.len() - 1])]
}

#[test]
fn a_press_where_lines_meet_takes_the_selected_lines_end_or_the_figure() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (first, edge) = lent(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        let (second, other) = associated(&mut h, &d, (&made["Member"], &made["Reserve"]), [&nodes["Member"], &nodes["Reserve"]]);
        select(&mut h, &[]);
        let meet = drawn_ends(&h, &d, &edge)[0];
        assert!(meet.distance(drawn_ends(&h, &d, &other)[0]) < 1.0, "{theme:?}: both end at one hand");
        let (before, clerk) = (rows_now(&h), on(&h, &nodes["Clerk"]));
        for (line, kept) in [(&first, &second), (&second, &first)] {
            let goals = [line, kept].map(|l| joined(&h, l).1);
            select(&mut h, &[line]);
            drag(&mut h, meet, clerk);
            assert_eq!(notice(&h), None, "{theme:?}");
            assert_eq!(joined(&h, line), ("Clerk".into(), goals[0].clone()), "{theme:?}: the selected line's end");
            assert_eq!(joined(&h, kept), ("Member".into(), goals[1].clone()), "{theme:?}: the other stays");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}: one undo step");
        }
        select(&mut h, &[]);
        let at = node_bounds(&h, &nodes["Member"]);
        drag(&mut h, meet + vec2(-3.0, 0.0), meet + vec2(37.0, 50.0));
        let now = node_bounds(&h, &nodes["Member"]);
        assert_eq!((now.x - at.x, now.y - at.y), (40.0, 50.0), "{theme:?}: the figure moves");
        assert_eq!([&first, &second].map(|l| joined(&h, l).0), ["Member", "Member"], "{theme:?}");
    });
}

#[test]
fn another_diagram_puts_the_tool_down() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, nodes, d } = lending(theme, SIZE);
        let more = [(u::STRUCTURE_DIAGRAM, "Classes"), (u::USE_CASE_DIAGRAM, "Goals")]
            .map(|(kind, name)| run(&mut h, "diagram.add", json!({ "kind": kind, "element": made["Services"], "name": name })));
        for other in &more {
            open(&mut h, other);
            open(&mut h, &d);
            arm(&mut h);
            let tab = rect_of(&h, &format!("workspace.tabs.{d}")).center();
            click(&mut h, tab);
            assert_eq!(h.state().canvas.tool, Tool::Connect("relationship"), "{theme:?}: its own tab keeps it");
            let tab = rect_of(&h, &format!("workspace.tabs.{other}")).center();
            click(&mut h, tab);
            assert_eq!((h.state().canvas.active, h.state().canvas.tool), (Some(id(other)), Tool::Select), "{theme:?}: a click on a tab");
            arm(&mut h);
            open(&mut h, &d);
            assert_eq!(h.state().canvas.tool, Tool::Select, "{theme:?}: opened another way");
            arm(&mut h);
            agent(&mut h, "diagram.remove", json!({ "diagram": d }));
            h.run_steps(3);
            assert_eq!(h.state().canvas.tool, Tool::Select, "{theme:?}: the diagram is removed");
            undo(&mut h);
            open(&mut h, &d);
        }
        relate(&mut h, &nodes["Member"], &nodes["Reserve"]);
        assert_eq!(associations(&h).len(), 1, "{theme:?}: taken again, it draws");
    });
}

const MOVES: &str = "Drag a line end onto another actor or use case.";

fn path_of(made: &Names, name: &str) -> String {
    let owner = if made[name] == made["Reserve"] { "Services › Desk" } else { "Services" };
    format!("Commerce platform › {owner} › {name}")
}

#[test]
fn a_line_taken_on_the_canvas_shows_its_two_ends_and_that_they_can_be_dragged() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (line, edge) = lent(&mut l);
        let Lending { mut h, made, d, .. } = l;
        let at = middle(&drawn(&h, &d, &edge).0);
        click(&mut h, at);
        assert_eq!(selected(&h), std::slice::from_ref(&line), "{theme:?}");
        assert_eq!(called(&h, ACTOR), format!("Actor: {}", path_of(&made, "Member")), "{theme:?}");
        assert_eq!(called(&h, GOAL), format!("Use case: {}", path_of(&made, "Lend a book")), "{theme:?}");
        assert_eq!(called(&h, SAID), "Member participates in Lend a book.", "{theme:?}");
        let words = text_boxes(&h);
        let said = words.iter().find(|(t, _)| t == MOVES).unwrap_or_else(|| panic!("{theme:?}: {words:?}")).1;
        assert!(said.top() > rect_of(&h, APPLY).bottom(), "{theme:?}: {said:?}");
        for part in ["role", "multiplicity", "modifiers", "navigable", "aggregation", "relationship.from", "relationship.to"] {
            assert!(!ids(&h).iter().any(|id| id.starts_with("workspace.properties.") && id.ends_with(part)), "{theme:?}: no {part}");
        }
    });
}

#[test]
fn an_end_picked_in_properties_takes_the_line_along() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (line, edge) = lent(&mut l);
        let Lending { mut h, mut made, nodes, d } = l;
        made.insert("Away", added_goal(&mut h, &made["Services"], "Away"));
        agent(&mut h, "diagram.route", json!({ "edge": edge, "points": [{ "x": 300, "y": 30 }] }));
        let cases = [vec![(GOAL, "Reserve")], vec![(ACTOR, "Clerk")], vec![(ACTOR, "Clerk"), (GOAL, "Renew")], vec![(GOAL, "Away")]];
        for picks in cases {
            let what = format!("{theme:?} {picks:?}");
            select(&mut h, &[&line]);
            let before = rows_now(&h);
            for (select, name) in &picks {
                pick(&mut h, select, &path_of(&made, name));
            }
            assert_eq!(rows_now(&h), before, "{what}: a pick moves no line");
            press(&mut h, APPLY);
            let now = |select, was| picks.iter().find(|(s, _)| *s == select).map_or(was, |(_, name)| *name);
            let (actor, goal) = (now(ACTOR, "Member"), now(GOAL, "Lend a book"));
            assert_eq!(joined(&h, &line), (actor.to_string(), goal.to_string()), "{what}");
            let shown = edges(&mut h, &d);
            match nodes.get(goal) {
                Some(goal) => {
                    assert_eq!((text(&shown[0]["id"]), shown.len()), (edge.clone(), 1), "{what}: the same line");
                    assert_eq!((text(&shown[0]["source"]), text(&shown[0]["target"])), (nodes[actor].clone(), goal.clone()), "{what}");
                    for (go, node) in [(GO_ACTOR, &nodes[actor]), (GO_GOAL, goal)] {
                        select(&mut h, &[&line]);
                        h.state_mut().canvas.pan = vec2(-9000.0, 0.0);
                        h.run();
                        assert!(!there(&h, &node_id(node)), "{what}: out of sight");
                        press(&mut h, go);
                        h.run_steps(3);
                        let off = rect_of(&h, &node_id(node)).center() - rect_of(&h, "workspace.canvas").center();
                        assert!(off.length() < 2.0, "{what}: {go} {off:?}");
                    }
                }
                None => assert!(shown.is_empty(), "{what}: this diagram does not show it"),
            }
            let after = rows_now(&h);
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{what}: one undo step");
            let given = if picks.len() == 2 {
                json!({ "relationship": line, "end": "source", "class": made[actor], "other": made[goal] })
            } else if picks[0].0 == ACTOR {
                json!({ "relationship": line, "end": "source", "class": made[actor] })
            } else {
                json!({ "relationship": line, "end": "target", "class": made[goal] })
            };
            agent(&mut h, "uml.relationship.reconnect", given);
            assert_eq!(rows_now(&h), after, "{what}: an agent's edit does the same");
            undo(&mut h);
        }
    });
}

#[test]
fn an_end_dragged_beside_an_open_edit_moves_and_leaves_the_edit_open() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (line, _) = lent(&mut l);
        let Lending { mut h, made, nodes, .. } = l;
        let to = |h: &mut Window, end: &str, onto: &str| {
            let (from, to) = (end_handle(h, end), on(h, &nodes[onto]));
            drag(h, from, to);
        };
        select(&mut h, &[&line]);
        pick(&mut h, GOAL, &path_of(&made, "Renew"));
        to(&mut h, "source", "Clerk");
        assert_eq!(joined(&h, &line), ("Clerk".into(), "Lend a book".into()), "{theme:?}: the drag alone is written");
        assert_eq!(called(&h, ACTOR), format!("Actor: {}", path_of(&made, "Clerk")), "{theme:?}");
        assert_eq!(called(&h, SAID), "After Apply, Clerk participates in Renew.", "{theme:?}: the pick stays");
        to(&mut h, "target", "Reserve");
        assert_eq!(joined(&h, &line), ("Clerk".into(), "Reserve".into()), "{theme:?}");
        assert_eq!(called(&h, SAID), "After Apply, Clerk participates in Renew.", "{theme:?}: on the end that it is for too");
        press(&mut h, APPLY);
        assert_eq!(joined(&h, &line), ("Clerk".into(), "Renew".into()), "{theme:?}");
        for before in ["Reserve", "Lend a book"] {
            undo(&mut h);
            assert_eq!(joined(&h, &line), ("Clerk".into(), before.into()), "{theme:?}: a step each");
        }
        pick(&mut h, GOAL, &path_of(&made, "Renew"));
        to(&mut h, "target", "Renew");
        assert_eq!(called(&h, SAID), "Clerk participates in Renew.", "{theme:?}: nothing is left to apply");

        let classes = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Classes" }));
        let [a, b, c] = ["A", "B", "C"].map(|name| run(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": name })));
        let cards = [(&a, 40, 40), (&b, 400, 40), (&c, 400, 320)].map(|(class, x, y)| place(&mut h, &classes, class, x, y));
        let (between, _) = associated(&mut h, &classes, (&a, &b), [&cards[0], &cards[1]]);
        open(&mut h, &classes);
        select(&mut h, &[&between]);
        for id in ["modifiers", "read-only"] {
            let at = reached_in_properties(&mut h, &format!("workspace.properties.end.1.{id}"));
            click(&mut h, at);
        }
        let (from, onto) = (end_handle(&h, "target"), rect_of(&h, &node_id(&cards[2])).center());
        drag(&mut h, from, onto);
        assert_eq!(joined(&h, &between), ("A".into(), "C".into()), "{theme:?}");
        let open = uml_of(h.state()).ends.as_ref().is_some_and(|e| e.modifiers_open[1] && e.modifiers != e.written_modifiers);
        assert!(open, "{theme:?}: an edit of a class line's end stays open as well");
    });
}

#[test]
fn an_end_dropped_where_it_may_not_end_stays() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (line, edge) = lent(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        associated(&mut h, &d, (&made["Clerk"], &made["Lend a book"]), [&nodes["Clerk"], &nodes["Lend a book"]]);
        let paper = note(&mut h, &d, (560, 330));
        agent(&mut h, "diagram.route", json!({ "edge": edge, "points": [{ "x": 300, "y": 30 }] }));
        h.run();
        let (rows, was) = (rows_now(&h), drawn(&h, &d, &edge).0);
        let gap = on(&h, &nodes["Member"]) + vec2(110.0, 110.0);
        let taken = "Member is associated with Lend a book already";
        let (goal, actor) = ("Drop this end on another use case", "Drop this end on another actor");
        let cases = [
            ("source", "the pair of Clerk", on(&h, &nodes["Clerk"]), actor, true),
            ("source", "a goal", on(&h, &nodes["Renew"]), actor, true),
            ("target", "an actor", on(&h, &nodes["Guest"]), goal, true),
            ("source", "a note", on(&h, &paper), actor, false),
            ("target", "a note", on(&h, &paper), goal, false),
            ("target", "the canvas", gap, goal, false),
            ("source", "its own figure", on(&h, &nodes["Member"]), "", false),
            ("target", "its own figure", on(&h, &nodes["Lend a book"]), "", false),
        ];
        for (end, what, to, next, refused) in cases {
            select(&mut h, &[&line]);
            let earlier = Some("an earlier refusal".to_string());
            h.state_mut().canvas.notice = earlier.clone();
            let before = revision(&h);
            let mut said = Vec::new();
            let handle = end_handle(&h, end);
            held(&mut h, handle, &[to], |h| said = painted(h));
            assert!(next.is_empty() || said.iter().any(|t| t.contains(next)), "{theme:?} {end} on {what}: {said:?}");
            assert_eq!(notice(&h).is_some(), refused, "{theme:?} {end} on {what}: {:?}, {said:?}", notice(&h));
            let whole = |now: &String| now.split('\n').all(|part| said.iter().any(|t| t == part));
            assert!(notice(&h).as_ref().is_none_or(whole), "{theme:?} {end} on {what}: what the drag said: {:?}, {said:?}", notice(&h));
            assert!(notice(&h).is_none_or(|all| all.ends_with(next)), "{theme:?} {end} on {what}: where it may end is said too");
            assert_ne!(notice(&h), earlier, "{theme:?} {end} on {what}");
            assert_eq!((rows_now(&h), revision(&h)), (rows.clone(), before), "{theme:?} {end} on {what}: nothing is changed");
            select(&mut h, &[]);
            assert_eq!(drawn(&h, &d, &edge).0, was, "{theme:?} {end} on {what}: the line is back where it was");
        }
        assert!(!painted(&h).iter().any(|t| t == taken), "{theme:?}");
    });
}

#[test]
fn a_line_follows_its_figures_wherever_it_is_shown() {
    let mut l = lending(ThemeKind::Light, SIZE);
    let (_, edge) = lent(&mut l);
    let Lending { mut h, made, nodes, d } = l;
    let other = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Shop"], "name": "Other" }));
    for (name, x) in [("Member", 60), ("Lend a book", 420)] {
        place(&mut h, &other, &made[name], x, 200);
    }
    agent(&mut h, "diagram.connect-all", json!({ "diagram": other }));
    let second = text(&edges(&mut h, &other)[0]["id"]);
    let both = |h: &mut Window, what: &str| {
        for (d, edge) in [(&other, &second), (&d, &edge)] {
            open(h, d);
            select(h, &[]);
            let line = drawn(h, d, edge).0;
            assert!(line.len() > 1, "{what}");
        }
    };
    both(&mut h, "as made");
    let was = drawn(&h, &d, &edge).0;
    let (from, by) = (on(&h, &nodes["Member"]), vec2(30.0, 180.0));
    drag(&mut h, from, from + by);
    both(&mut h, "moved by hand");
    assert_ne!(drawn(&h, &d, &edge).0, was);
    let corner = rect_of(&h, &node_id(&nodes["Lend a book"])).right_bottom();
    select(&mut h, &[&made["Lend a book"]]);
    drag(&mut h, corner, corner + vec2(120.0, 60.0));
    both(&mut h, "resized by hand");
    for (command, what, name) in [
        ("uml.actor.rename", json!({ "actor": made["Member"], "name": LONG }), LONG),
        ("uml.use-case.rename", json!({ "use_case": made["Lend a book"], "name": LONG }), LONG),
        ("uml.use-case.move", json!({ "use_case": made["Lend a book"], "owner": made["Desk"] }), "moved into a class"),
        ("uml.actor.move", json!({ "actor": made["Member"], "package": made["Rooms"] }), "moved into another package"),
    ] {
        agent(&mut h, command, what);
        both(&mut h, name);
        assert_eq!((edges(&mut h, &d).len(), edges(&mut h, &other).len()), (1, 1), "{name}");
    }
}

#[test]
fn a_line_is_used_as_a_line_between_classes() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (line, edge) = lent(&mut l);
        let Lending { mut h, d, nodes, .. } = l;
        let p = palette(theme.is_dark());
        let accent = egui::Color32::from(p.accent);
        let plain = drawn(&h, &d, &edge);
        let at = middle(&plain.0);
        h.event(egui::Event::PointerMoved(at));
        h.run();
        assert_eq!(drawn(&h, &d, &edge).2, accent, "{theme:?}: hovered");
        click(&mut h, at);
        assert_eq!(selected(&h), std::slice::from_ref(&line), "{theme:?}: selected by a click");

        agent(&mut h, "diagram.style", json!({ "ids": [edge], "stroke": "#C25E0A", "line": 4 }));
        h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
        select(&mut h, &[]);
        let styled = drawn(&h, &d, &edge);
        assert_eq!((styled.1, styled.2), (4.0, egui::Color32::from_rgb(0xC2, 0x5E, 0x0A)), "{theme:?}: its own look");
        undo(&mut h);

        agent(&mut h, "diagram.label", json!({ "edge": edge, "kind": "name", "at": "middle" }));
        for name in ["borrows", "本を借りる", LONG] {
            agent(&mut h, "uml.relationship.rename", json!({ "relationship": line, "name": name }));
            let called = |t: &str| t == name || t.strip_suffix('…').is_some_and(|start| name.starts_with(start) && !start.is_empty());
            let labels: Vec<Rect> = text_boxes(&h).into_iter().filter(|(t, _)| called(t)).map(|(_, at)| at).collect();
            assert!(labels.iter().any(|label| label.expand(30.0).contains(at)), "{theme:?}: {name} at {labels:?} by {at:?}");
            undo(&mut h);
        }

        let segment = middle(&drawn(&h, &d, &edge).0);
        select(&mut h, &[&line]);
        let before = rows_now(&h);
        drag(&mut h, segment, segment + vec2(24.0, 40.0));
        assert_eq!(rows_now(&h), before, "{theme:?}: a straight line keeps straight");
        agent(&mut h, "diagram.style", json!({ "ids": [edge], "routing": "right-angled" }));
        let segment = middle(&drawn(&h, &d, &edge).0);
        let before = rows_now(&h);
        drag(&mut h, segment, segment + vec2(24.0, 40.0));
        assert_ne!(rows_now(&h), before, "{theme:?}: it bends");
        drawn_again(&mut h, &d, &edge);
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one undo step");
        undo(&mut h);

        let paper = note(&mut h, &d, (300, 260));
        press(&mut h, "workspace.tools.link");
        let (from, to) = (on(&h, &paper), middle(&drawn(&h, &d, &edge).0));
        drag(&mut h, from, to);
        let all = edges(&mut h, &d);
        let link = all.iter().find(|e| e["element"].is_null()).unwrap_or_else(|| panic!("{theme:?}: a link of {all:?}, {:?}", notice(&h)));
        assert!([&link["source"], &link["target"]].contains(&&json!(edge)), "{theme:?}: the note is linked to the line: {link:?}");
        let (from, before) = (on(&h, &nodes["Member"]), rows_now(&h));
        drag(&mut h, from, from + vec2(0.0, 90.0));
        assert_eq!(edges(&mut h, &d).len(), 2, "{theme:?}: and follows it");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}");
    });
}

pub(super) fn drawn_again(h: &mut Window, d: &str, edge: &str) {
    select(h, &[]);
    drawn(h, d, edge);
}

#[test]
fn a_line_is_taken_off_the_diagram_or_out_of_the_model() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (line, edge) = lent(&mut l);
        let Lending { mut h, d, nodes, made, .. } = l;
        let figures = nodes.len();
        let before = rows_now(&h);
        agent(&mut h, "diagram.disconnect", json!({ "edge": edge }));
        assert_eq!((edges(&mut h, &d).len(), associations(&h).len()), (0, 1), "{theme:?}: off the diagram alone");
        undo(&mut h);
        for way in ["the key", "an agent", "an end"] {
            let at = middle(&drawn(&h, &d, &edge).0);
            match way {
                "the key" => {
                    click(&mut h, at);
                    tap(&mut h, Key::Delete);
                }
                "an agent" => drop(agent(&mut h, "element.remove", json!({ "ids": [line] }))),
                _ => drop(agent(&mut h, "element.remove", json!({ "ids": [made["Member"]] }))),
            }
            assert_eq!((edges(&mut h, &d).len(), associations(&h).len()), (0, 0), "{theme:?}: {way}");
            let left = agent(&mut h, "diagram.get", json!({ "diagram": d }))["nodes"].as_array().unwrap().len();
            assert_eq!(left, figures - usize::from(way == "an end"), "{theme:?}: {way}: the figures stay");
            assert!(!painted_has(&h, "Element removed"), "{theme:?}: {way}: {:?}", painted(&h));
            undo(&mut h);
            select(&mut h, &[]);
            assert_eq!(rows_now(&h), before, "{theme:?}: {way}: one undo step");
        }
    });
}

fn kept(h: &Window, theme: ThemeKind, made: &Names, pairs: &[[&str; 2]]) -> (Window, Vec<String>) {
    let mut lines = Vec::new();
    let mut h = with_store(h, theme, SIZE, |st: &mut Store| {
        let of = |st: &Store, name: &str| st.by_uuid(id(&made[name])).unwrap();
        for pair in pairs {
            let a = st.create(u::ASSOCIATION).unwrap();
            let services = of(st, "Services");
            st.push(services, u::package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
            for name in pair {
                let (end, ty) = (st.create(u::PROPERTY).unwrap(), of(st, name));
                st.set(end, u::typed_element::TYPE, Value::Ref(ty)).unwrap();
                st.push(a, u::association::MEMBER_END, Value::Ref(end)).unwrap();
                st.push(a, u::association::OWNED_END, Value::Ref(end)).unwrap();
            }
            lines.push(st.uuid(a).unwrap().to_string());
        }
    });
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    let root = u::commands::root_package(doc(&h)).and_then(|root| doc(&h).uuid(root).ok()).unwrap();
    h.state_mut().explorer.expanded.extend([root, id(&made["Services"])]);
    h.run();
    (h, lines)
}

#[test]
fn a_figure_placed_brings_the_lines_to_those_on_the_diagram() {
    in_both_appearances(|theme| {
        let (mut h, made) = {
            let Lending { h, made, .. } = lending(theme, SIZE);
            (h, made)
        };
        for (actor, goal) in [("Member", "Lend a book"), ("Member", "Reserve"), ("Clerk", "Lend a book"), ("Guest", "Renew")] {
            run(&mut h, "uml.association.add", json!({ "from": made[actor], "to": made[goal] }));
        }
        let (mut h, _) = kept(&h, theme, &made, &[["Lend a book", "Renew"], ["Renew", "Member"], ["Member", "Desk"], ["Lend a book", "Desk"]]);
        let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Fresh" }));
        open(&mut h, &d);
        let canvas = rect_of(&h, "workspace.canvas");
        let mut spot = canvas.min + vec2(120.0, 130.0);
        let steps = [("Member", 0), ("Lend a book", 1), ("Renew", 3), ("Clerk", 4)];
        for (i, (name, lines)) in steps.into_iter().enumerate() {
            let before = rows_now(&h);
            if i == 3 {
                place(&mut h, &d, &made[name], 40, 420);
                agent(&mut h, "diagram.connect-all", json!({ "diagram": d }));
            } else {
                let from = rect_of(&h, &row(&made[name])).center();
                drag(&mut h, from, spot);
            }
            assert_eq!(notice(&h), None, "{theme:?} {name}");
            let all = edges(&mut h, &d);
            assert_eq!(all.len(), lines, "{theme:?} {name}: {all:?}");
            select(&mut h, &[]);
            for edge in &all {
                drawn(&h, &d, &text(&edge["id"]));
            }
            if i < 3 {
                undo(&mut h);
                assert_eq!(rows_now(&h), before, "{theme:?} {name}: one undo step");
                redo(&mut h);
            }
            spot += vec2(200.0, 110.0);
        }
        let of_class = associations(&h).into_iter().filter(|a| archforge_diagram::views_of(doc(&h), *a).1.is_empty()).count();
        assert_eq!(of_class, 4, "{theme:?}: those of Desk, and those whose other end is not shown");
    });
}

#[test]
fn an_association_with_a_component_is_drawn_by_no_hand() {
    in_both_appearances(|theme| {
        let Lending { mut h, mut made, d, .. } = lending(theme, SIZE);
        made.insert("Kiosk", run(&mut h, "uml.component.add", json!({ "package": made["Services"], "name": "Kiosk" })));
        made.insert("Pay", added_goal(&mut h, &made["Kiosk"], "Pay"));
        run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Pay"] }));
        let pairs = [["Member", "Kiosk"], ["Kiosk", "Lend a book"], ["Pay", "Kiosk"], ["Member", "Desk"]];
        let (mut h, lines) = kept(&h, theme, &made, &pairs);
        open(&mut h, &d);
        h.state_mut().explorer.expanded.insert(id(&made["Kiosk"]));
        h.run();
        let middle = rect_of(&h, "workspace.canvas").center();
        for other in ["Kiosk", "Desk"] {
            let from = rect_of(&h, &row(&made[other])).center();
            drag(&mut h, from, middle);
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Place system boundary")), "{theme:?}: {other}");
            assert_eq!(edges(&mut h, &d).len(), 0, "{theme:?}: {other} stands as a boundary, where no line ends");
        }
        let (from, spot) = (rect_of(&h, &row(&made["Pay"])).center(), rect_of(&h, "workspace.canvas").min + vec2(470.0, 60.0));
        drag(&mut h, from, spot);
        assert_eq!(edges(&mut h, &d).len(), 1, "{theme:?}: Pay brings its line to Member, and none to Kiosk");
        assert_eq!(agent(&mut h, "diagram.connect-all", json!({ "diagram": d }))["added"], json!(0), "{theme:?}");
        let mut h = reopened(&h);
        open(&mut h, &d);
        assert_eq!(edges(&mut h, &d).len(), 1, "{theme:?}: as it was left");
        for line in &lines {
            agent(&mut h, "view.select", json!({ "ids": [line] }));
            h.run();
            assert!(!painted_has(&h, "Drag a line end"), "{theme:?}: {:?}", painted(&h));
            assert!(archforge_diagram::views_of(doc(&h), doc(&h).by_uuid(id(line)).unwrap()).1.is_empty(), "{theme:?}");
        }
    });
}

#[test]
fn a_kept_association_of_two_goals_is_drawn_again_by_hand() {
    let Lending { h, made, .. } = lending(ThemeKind::Light, SIZE);
    let d = h.state().canvas.active.unwrap().to_string();
    let (mut h, lines) = kept(&h, ThemeKind::Light, &made, &[["Lend a book", "Renew"]]);
    open(&mut h, &d);
    let nodes = agent(&mut h, "diagram.get", json!({ "diagram": d }))["nodes"].as_array().unwrap().clone();
    let node = |name: &str| text(&nodes.iter().find(|n| n["element"] == json!(made[name])).unwrap()["id"]);
    for (from, to, line) in [("Renew", "Lend a book", true), ("Renew", "Reserve", false)] {
        let before = rows_now(&h);
        relate(&mut h, &node(from), &node(to));
        if line {
            assert_eq!((edges(&mut h, &d).len(), selected(&h)), (1, lines.clone()));
            undo(&mut h);
        }
        assert_eq!((rows_now(&h), associations(&h).len()), (before, 1), "{from} {to}");
    }
}

#[test]
fn lines_are_kept_arranged_and_shown_in_an_older_version() {
    in_both_appearances(|theme| {
        let mut l = lending(theme, SIZE);
        let (_, edge) = lent(&mut l);
        let Lending { mut h, made, nodes, d } = l;
        let (_, second) = associated(&mut h, &d, (&made["Clerk"], &made["Reserve"]), [&nodes["Clerk"], &nodes["Reserve"]]);
        agent(&mut h, "diagram.route", json!({ "edge": edge, "points": [{ "x": 300, "y": 30 }] }));
        agent(&mut h, "diagram.style", json!({ "ids": [second], "stroke": "#C25E0A", "line": 4, "routing": "straight" }));
        select(&mut h, &[]);
        let both = |h: &Window| [&edge, &second].map(|e| drawn(h, &d, e));
        let look = |h: &Window| both(h).map(|(_, width, ink)| (width, ink));
        let was = both(&h);
        let all = edges(&mut h, &d);
        let mut again = reopened(&h);
        assert_eq!(edges(&mut again, &d), all, "{theme:?}: opened again");

        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let (earlier, before) = (rows_now(&h), rows_now(&h));
        press(&mut h, "workspace.tools.arrange");
        select(&mut h, &[]);
        assert_eq!(undo_label(&h).as_deref(), Some("Arrange diagram"), "{theme:?}");
        let arranged = both(&h);
        assert_ne!(arranged, was, "{theme:?}");
        let boxes = nodes.values().map(|n| rect_of(&h, &node_id(n))).collect::<Vec<_>>();
        assert!(boxes.iter().enumerate().all(|(i, a)| boxes[i + 1..].iter().all(|b| !a.intersects(*b))), "{theme:?}");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one undo step");
        redo(&mut h);

        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        open(&mut h, &d);
        assert_eq!(look(&h), was.each_ref().map(|(_, width, ink)| (*width, *ink)), "{theme:?}");
        let held_rows = rows_now(&h);
        let at = middle(&both(&h)[1].0);
        click(&mut h, at);
        assert_eq!(selected(&h).len(), 1, "{theme:?}: to look at");
        assert!(!ids(&h).iter().any(|i| i.starts_with("workspace.canvas.line-end.")), "{theme:?}: no handle moves an end");
        drag(&mut h, at, at + vec2(0.0, 40.0));
        tap(&mut h, Key::Delete);
        assert!(!archforge_ui_egui::actions::available(h.state(), "model.relate.association"), "{theme:?}");
        let (from, to) = (on(&h, &nodes["Member"]), on(&h, &nodes["Reserve"]));
        h.state_mut().canvas.tool = Tool::Connect("relationship");
        drag(&mut h, from, to);
        assert_eq!(rows_now(&h), held_rows, "{theme:?}: nothing is changed");
    });
}

#[test]
fn a_comparison_draws_the_lines_of_both_sides() {
    for (theme, include) in [(ThemeKind::Light, false), (ThemeKind::Light, true), (ThemeKind::Dark, false), (ThemeKind::Dark, true)] {
        let (mut h, host) = versions_panel(theme);
        let library = run(&mut h, "uml.package.add", json!({ "name": "Library" }));
        let member = added(&mut h, &library, "Member");
        let [lend, renew] = ["Lend a book", "Renew"].map(|name| added_goal(&mut h, &library, name));
        let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": library, "name": "Lending" }));
        let actor = place(&mut h, &d, &member, 60, 60);
        let goals = [(&lend, 40), (&renew, 200)].map(|(goal, y)| place(&mut h, &d, goal, 360, y));
        associated(&mut h, &d, (&member, &lend), [&actor, &goals[0]]);
        let mut newest = version_row("c2", Some("Lending"), (Some("Dejan"), false), "2026-11-07T16:15:00Z");
        newest.previous = Some("c1".into());
        let versions = vec![newest, version_row("c1", None, (None, false), "2026-11-06T15:05:00Z")];
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions, more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        compared(&mut h);
        let edge = if include {
            let line = run(&mut h, "uml.include.add", json!({ "including": lend, "included": renew }));
            let ends = json!({ "diagram": d, "element": line, "source": goals[0], "target": goals[1] });
            text(&agent(&mut h, "diagram.connect", ends)["id"])
        } else {
            associated(&mut h, &d, (&member, &renew), [&actor, &goals[1]]).1
        };
        h.run();
        compared(&mut h);
        let changes = archforge_ui_egui::testing::changes(h.state());
        let row = changes.iter().find(|c| c.id.to_string() == edge).unwrap_or_else(|| panic!("{theme:?}: {changes:?}"));
        let row = format!("workspace.versions.change.{}.{}", row.id, row.class.0);
        press(&mut h, &row);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while archforge_ui_egui::testing::reading_element(h.state()) || !has_id(&h, "workspace.change-view.before") {
            assert!(std::time::Instant::now() < until, "{theme:?}: still reading");
            h.run_steps(1);
        }
        h.run_steps(2);
        let sides = ["before", "after"].map(|side| format!("workspace.change-view.{side}.edge."));
        let line = |id: &str, side: &str| id.strip_prefix(side).is_some_and(|rest| !rest.contains('.'));
        let shown = sides.each_ref().map(|side| ids(&h).iter().filter(|i| line(i, side)).count());
        assert_eq!(shown, [1, 2], "{theme:?}: the line there was, and the new one beside it");
        assert!(has_id(&h, &format!("workspace.change-view.after.mark.{edge}")), "{theme:?}: marked as new");
        let words = painted(&h).iter().filter(|t| *t == super::include_lines::WORD).count();
        assert_eq!(words, usize::from(include), "{theme:?}: an include has its word");
    }
}

fn two_thousand(goals: bool) -> (Window, String) {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let kind = if goals { u::USE_CASE_DIAGRAM } else { u::STRUCTURE_DIAGRAM };
    let services = made["Services"].clone();
    let d = run(&mut h, "diagram.add", json!({ "kind": kind, "element": services, "name": "Many" }));
    let filled = h.state_mut().session.as_mut().unwrap().batch("Fill", |b| {
        let mut sides = [Vec::new(), Vec::new()];
        for i in 0..45 {
            for (side, all) in sides.iter_mut().enumerate() {
                let name = format!("{} {i}", ["Role", "Goal"][side]);
                let made = match (goals, side) {
                    (true, 0) => b.execute("uml.actor.add", &json!({ "package": services, "name": name }))?,
                    (true, _) => b.execute("uml.use-case.add", &json!({ "owner": services, "name": name }))?,
                    (false, _) => b.execute("uml.class.add", &json!({ "package": services, "name": name }))?,
                };
                let at = json!({ "diagram": d, "element": made["id"], "x": 60 + i % 5 * 220 + side * 1400, "y": 60 + i / 5 * 180 });
                b.execute("diagram.place", &at)?;
                all.push(made["id"].clone());
            }
        }
        for from in &sides[0] {
            for to in &sides[1] {
                b.execute("uml.association.add", &json!({ "from": from, "to": to }))?;
            }
        }
        Ok(())
    });
    filled.unwrap();
    assert_eq!(agent(&mut h, "diagram.connect-all", json!({ "diagram": d }))["added"], 2025);
    open(&mut h, &d);
    press(&mut h, "workspace.minimap.fit");
    (h, d)
}

#[test]
fn two_thousand_lines_are_drawn_taken_and_moved() {
    let (mut h, d) = two_thousand(true);
    let all = edges(&mut h, &d);
    assert_eq!(all.len(), 2025);
    let edge = &all[1012];
    let line = text(&edge["element"]);
    select(&mut h, &[&line]);
    drawn(&h, &d, &text(&edge["id"]));
    select(&mut h, &[]);
    let before = rows_now(&h);
    let from = on(&h, edge["source"].as_str().unwrap());
    drag(&mut h, from, from + vec2(0.0, 40.0));
    assert_ne!(rows_now(&h), before);
    undo(&mut h);
    assert_eq!(rows_now(&h), before);
}

#[test]
#[ignore = "a measurement, in release"]
fn two_thousand_lines_take_no_longer_than_between_classes() {
    let median = |mut all: Vec<f64>| {
        all.sort_by(f64::total_cmp);
        (all[all.len() / 2], all[all.len() - 1])
    };
    for goals in [false, true] {
        let (mut h, d) = two_thousand(goals);
        let nodes = agent(&mut h, "diagram.get", json!({ "diagram": d }))["nodes"].as_array().unwrap().clone();
        let [from, to] = [&nodes[0], &nodes[3]].map(|n| rect_of(&h, &node_id(n["id"].as_str().unwrap())).center());
        let mut said = Vec::new();
        for what in ["still", "the pointer moves", "a figure is dragged", "a line is dragged"] {
            let pressed = |h: &mut Window, pressed| {
                h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.step();
            };
            if what == "a line is dragged" {
                arm(&mut h);
            }
            h.event(egui::Event::PointerMoved(from));
            h.step();
            if what.ends_with("dragged") {
                pressed(&mut h, true);
            }
            let times = (0..30)
                .map(|i| {
                    if what != "still" {
                        h.event(egui::Event::PointerMoved(from + (to - from) * (i as f32 / 30.0)));
                    }
                    super::use_case_contexts::slowest(&mut h)
                })
                .collect();
            tap(&mut h, Key::Escape);
            if what.ends_with("dragged") {
                pressed(&mut h, false);
            }
            let (middle, worst) = median(times);
            said.push(format!("{what} {middle:.1} ms, at worst {worst:.1}"));
        }
        println!("2,025 LINES, {}: {}", if goals { "actors and goals" } else { "classes" }, said.join("; "));
    }
}
