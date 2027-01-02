use super::actor_figures::{Window, added_goal, held, id, node_id, open, place};
use super::actors::{added, agent};
use super::participation_lines::{Lending, associated, lending, lent, on, painted_paths};
use super::use_case_contexts::{SIZE, library, run, select};
use super::*;
use archforge_uml as u;
use egui::{Pos2, Rect, vec2};
use serde_json::json;

const REACH: f32 = 4.0;
const LONG: &str = "Interlibrary loan coordinator for the partner libraries of the region and their reading rooms";

#[derive(Debug)]
enum Ink {
    Stroke(Vec<Pos2>),
    Ring(Pos2, f32),
    Words(Rect),
}

fn cross((a, b): (Pos2, Pos2), (c, d): (Pos2, Pos2)) -> bool {
    let turn = |o: Pos2, p: Pos2, q: Pos2| (p.x - o.x) * (q.y - o.y) - (p.y - o.y) * (q.x - o.x);
    turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0
}

pub(super) fn off((a, b): (Pos2, Pos2), p: Pos2) -> f32 {
    let along = b - a;
    let share = if along.length_sq() > 0.0 { ((p - a).dot(along) / along.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    p.distance(a + along * share)
}

pub(super) fn off_the_figure(head: Pos2, scale: f32, p: Pos2) -> f32 {
    let [neck, hip, left, right, one, other] =
        [(0.0, 9.0), (0.0, 36.0), (-19.0, 20.0), (19.0, 20.0), (-16.0, 60.0), (16.0, 60.0)].map(|(x, y)| head + vec2(x, y) * scale);
    let strokes = [(neck, hip), (left, right), (hip, one), (hip, other)].map(|stroke| off(stroke, p));
    strokes.into_iter().fold((head.distance(p) - 9.0 * scale).abs(), f32::min)
}

fn legs(points: &[Pos2]) -> impl Iterator<Item = (Pos2, Pos2)> + '_ {
    points.windows(2).map(|w| (w[0], w[1]))
}

fn same(points: &[Pos2], line: &[Pos2]) -> bool {
    points.len() == line.len() && points.iter().zip(line).all(|(a, b)| a.distance(*b) < 0.1)
}

impl Ink {
    fn gap(&self, p: Pos2) -> f32 {
        match self {
            Ink::Stroke(points) => legs(points).map(|leg| off(leg, p)).fold(f32::INFINITY, f32::min),
            Ink::Ring(centre, radius) => (centre.distance(p) - radius).abs(),
            Ink::Words(at) => at.distance_to_pos(p),
        }
    }

    fn crossed(&self, leg: (Pos2, Pos2)) -> bool {
        match self {
            Ink::Stroke(points) => legs(points).any(|stroke| cross(stroke, leg)),
            Ink::Ring(centre, radius) => off(leg, *centre) < radius - 0.5,
            Ink::Words(at) => {
                let corners = [at.left_top(), at.right_top(), at.right_bottom(), at.left_bottom(), at.left_top()];
                legs(&corners).any(|side| cross(side, leg)) || at.contains(leg.0)
            }
        }
    }
}

fn inks(h: &Window, node: &str, line: &[Pos2]) -> Vec<Ink> {
    fn words(h: &Window, t: &egui::epaint::TextShape) -> Rect {
        let at = t.galley.mesh_bounds.translate(t.pos.to_vec2());
        let without_letters = t.galley.job.sections.iter().map(|section| {
            let font = &section.format.font_id;
            let text = &t.galley.job.text[section.byte_range.start.0..section.byte_range.end.0];
            text.chars().filter(|c| !h.ctx.fonts_mut(|f| f.has_glyph(font, *c))).count() as f32 * font.size
        });
        Rect::from_center_size(at.center(), vec2(at.width().max(without_letters.sum()), at.height()))
    }
    fn walk(h: &Window, s: &egui::Shape, out: &mut Vec<(Rect, Ink)>) {
        let stroke = |points: Vec<Pos2>| (Rect::from_points(&points), Ink::Stroke(points));
        match s {
            egui::Shape::LineSegment { points, .. } => out.push(stroke(points.to_vec())),
            egui::Shape::Path(p) => out.push(stroke(p.points.iter().chain(p.points.first().filter(|_| p.closed)).copied().collect())),
            egui::Shape::Circle(c) if c.stroke.width > 0.0 => {
                out.push((Rect::from_center_size(c.center, egui::Vec2::splat(2.0 * c.radius)), Ink::Ring(c.center, c.radius)));
            }
            egui::Shape::Text(t) => {
                let at = words(h, t);
                out.push((at, Ink::Words(at)));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(h, s, out)),
            _ => {}
        }
    }
    let (card, mut all) = (rect_of(h, &node_id(node)).expand(1.0), Vec::new());
    h.output().shapes.iter().for_each(|c| walk(h, &c.shape, &mut all));
    let handles = h.state().widgets().iter().filter(|w| w.id.starts_with("workspace.canvas.line-end.")).map(|w| w.id.clone());
    let held_by: Vec<Pos2> = handles.map(|handle| rect_of(h, &handle).center()).chain(line.iter().copied()).collect();
    let not_the_figure = |ink: &Ink| match ink {
        Ink::Stroke(points) => same(points, line),
        Ink::Ring(centre, _) => held_by.iter().any(|p| p.distance(*centre) < 0.5),
        Ink::Words(_) => false,
    };
    all.into_iter().filter(|(at, ink)| card.contains_rect(*at) && !not_the_figure(ink)).map(|(_, ink)| ink).collect()
}

pub(super) fn meets(h: &Window, line: &[Pos2], ends: [&str; 2], what: &str) {
    let zoom = h.state().canvas.zoom;
    let back: Vec<Pos2> = line.iter().rev().copied().collect();
    for (node, way) in ends.into_iter().zip([line, &back]) {
        let inks = inks(h, node, line);
        let gap = inks.iter().map(|ink| ink.gap(way[0])).fold(f32::INFINITY, f32::min);
        assert!(gap <= REACH * zoom.max(0.5), "{what}: {:?} ends {gap} px from {inks:?}", way[0]);
        let mut clear = way.to_vec();
        let first = way[1] - way[0];
        clear[0] += first.normalized() * first.length().min(1.0 + zoom);
        let through = inks.iter().find(|ink| legs(&clear).any(|leg| ink.crossed(leg)));
        assert!(through.is_none(), "{what}: {line:?} runs through {through:?}");
    }
}

pub(super) fn shown(h: &Window, d: &str, edge: &str) -> (Vec<Pos2>, [String; 2]) {
    let s = h.state().session.as_ref().unwrap();
    let (store, canvas) = (s.doc(), &h.state().canvas);
    let of = |of: &str| store.by_uuid(id(of)).unwrap();
    let grid = archforge_shell_api::canvas::grid(store, s.view(), of(d));
    let origin = rect_of(h, "workspace.canvas").min + canvas.pan;
    let line = grid.line(of(edge)).unwrap().iter().map(|(x, y)| origin + vec2(*x as f32, *y as f32) * canvas.zoom).collect();
    let (source, target) = archforge_diagram::drawable(store, of(edge)).unwrap();
    (line, [source, target].map(|node| store.uuid(node).unwrap().to_string()))
}

pub(super) fn drawn(h: &Window, d: &str, edge: &str) -> (Vec<Pos2>, f32, egui::Color32) {
    let (line, [source, target]) = shown(h, d, edge);
    let mine: Vec<_> = painted_paths(h).into_iter().filter(|(points, width, _)| *width <= 6.0 && same(points, &line)).collect();
    let [one] = &mine[..] else { panic!("{line:?} is painted once as one whole line: {mine:?}") };
    meets(h, &one.0, [&source, &target], edge);
    one.clone()
}

fn around(side: usize, i: usize, actor: [f64; 2], goal: [f64; 2]) -> (f64, f64) {
    let turn = std::f64::consts::FRAC_PI_4 * side as f64;
    let (dx, dy) = (turn.cos().round(), turn.sin().round());
    let (row, step) = (i as f64 - 3.5, i as f64);
    match (dx == 0.0, dy == 0.0) {
        (true, _) => (row * (goal[0] + 20.0), dy * ((actor[1] + goal[1]) / 2.0 + 110.0)),
        (_, true) => (dx * ((actor[0] + goal[0]) / 2.0 + 120.0), row * (goal[1] + 20.0)),
        _ => (
            dx * ((actor[0] + goal[0]) / 2.0 + 40.0 + step * (goal[0] / 2.0 + 20.0)),
            dy * ((actor[1] + goal[1]) / 2.0 + 30.0 + (7.0 - step) * (goal[1] + 12.0)),
        ),
    }
}

fn every_end_is_at_the_figure_of(actor: [f64; 2], goal: [f64; 2], name: &str) {
    let (mut h, made) = library(ThemeKind::Light, egui::vec2(5400.0, 4200.0));
    let services = made["Services"].clone();
    let member = added(&mut h, &services, name);
    let goals: Vec<String> = (0..8).map(|i| added_goal(&mut h, &services, &format!("Goal {i}"))).collect();
    let lines: Vec<String> = goals.iter().map(|goal| run(&mut h, "uml.association.add", json!({ "from": member, "to": goal }))).collect();
    let mut looked_at = 0;
    for side in 0..8 {
        let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": services, "name": format!("Side {side}") }));
        open(&mut h, &d);
        let put = |h: &mut Window, element: &str, [width, height]: [f64; 2], (x, y): (f64, f64)| {
            let at = json!({ "diagram": d, "element": element, "x": x - width / 2.0, "y": y - height / 2.0, "width": width, "height": height });
            agent(h, "diagram.place", at)["id"].as_str().unwrap().to_string()
        };
        let from = put(&mut h, &member, actor, (0.0, 0.0));
        let nodes: Vec<String> = (0..8).map(|i| put(&mut h, &goals[i], goal, around(side, i, actor, goal))).collect();
        let canvas = rect_of(&h, "workspace.canvas");
        (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (1.0, canvas.size() / 2.0);
        let mut drawn_so_far = Vec::new();
        for (i, (line, node)) in lines.iter().zip(&nodes).enumerate() {
            let edge = json!({ "diagram": d, "element": line, "source": from, "target": node });
            drawn_so_far.push(agent(&mut h, "diagram.connect", edge)["id"].as_str().unwrap().to_string());
            for (routing, avoid) in [("straight", false), ("right-angled", false), ("right-angled", true), ("curved", false)] {
                agent(&mut h, "diagram.style", json!({ "ids": [d], "routing": routing, "avoid": avoid }));
                select(&mut h, &[]);
                for edge in &drawn_so_far {
                    let what = format!("{name}, {} lines toward side {side}, {routing}, avoiding {avoid}, {actor:?} to {goal:?}", i + 1);
                    let (line, [source, target]) = shown(&h, &d, edge);
                    meets(&h, &line, [&source, &target], &what);
                    if routing != "curved" {
                        drawn(&h, &d, edge);
                    }
                    looked_at += 1;
                }
            }
        }
    }
    assert_eq!(looked_at, 8 * 4 * 36);
}

#[test]
fn every_line_ends_at_the_figure_or_its_name_as_first_placed() {
    every_end_is_at_the_figure_of([172.0, 107.0], [240.0, 92.0], "Member");
}

#[test]
fn every_line_ends_at_the_figure_or_its_name_when_small() {
    every_end_is_at_the_figure_of([44.0, 60.0], [60.0, 30.0], "Member");
}

#[test]
fn every_line_ends_at_the_figure_or_its_name_when_large() {
    every_end_is_at_the_figure_of([320.0, 300.0], [300.0, 150.0], "Member of the reading club for the children of the northern district");
}

#[test]
fn every_line_ends_at_the_figure_or_its_name_on_several_rows() {
    every_end_is_at_the_figure_of([172.0, 107.0], [240.0, 92.0], LONG);
    every_end_is_at_the_figure_of([172.0, 180.0], [200.0, 60.0], LONG);
}

#[test]
fn every_line_ends_at_the_figure_or_its_name_when_wide_or_tall() {
    every_end_is_at_the_figure_of([400.0, 60.0], [40.0, 160.0], "Clerk");
}

pub(super) fn pulled(h: &mut Window, d: &str, edge: &str, by: egui::Vec2) -> (Vec<Pos2>, Vec<Pos2>) {
    select(h, &[]);
    let was = drawn(h, d, edge).0;
    let (a, b) = legs(&was).max_by(|a, b| a.0.distance(a.1).total_cmp(&b.0.distance(b.1))).unwrap();
    let (from, mut held_at) = (a + (b - a) / 2.0, Vec::new());
    held(h, from, &[from + by], |h| held_at = painted_paths(h));
    select(h, &[]);
    let now = drawn(h, d, edge).0;
    assert!(held_at.iter().any(|(points, ..)| same(points, &now)), "{by:?}: {now:?} is drawn before letting go too: {held_at:?}");
    (was, now)
}

#[test]
fn a_line_bent_by_hand_keeps_to_the_near_side_of_both_figures() {
    let sideways = [vec2(-40.0, 0.0), vec2(-12.0, 0.0), vec2(12.0, 0.0), vec2(40.0, 0.0)];
    let level = [vec2(0.0, -30.0), vec2(0.0, -12.0), vec2(0.0, 12.0), vec2(0.0, 20.0), vec2(0.0, 30.0)];
    for (name, actor, goal, by) in [
        ("Member", (300, 400), (266, 60), &sideways[..]),
        ("User", (300, 400), (266, 60), &sideways[..]),
        ("Member", (300, 60), (266, 420), &sideways[..]),
        ("Member", (60, 60), (360, 40), &level[..]),
        ("Member", (560, 60), (60, 40), &level[..]),
        ("User", (560, 60), (60, 40), &level[..]),
    ] {
        for by in by {
            let what = format!("{name} at {actor:?}, the goal at {goal:?}, bent by {by:?}");
            let (mut h, made) = library(ThemeKind::Light, SIZE);
            let member = added(&mut h, &made["Services"], name);
            let lend = added_goal(&mut h, &made["Services"], "Lend a book");
            let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Lending" }));
            open(&mut h, &d);
            let nodes = [(&member, actor), (&lend, goal)].map(|(element, (x, y))| place(&mut h, &d, element, x, y));
            agent(&mut h, "diagram.style", json!({ "ids": [d], "routing": "right-angled", "avoid": true }));
            let (_, edge) = associated(&mut h, &d, (&member, &lend), [&nodes[0], &nodes[1]]);
            let (was, now) = pulled(&mut h, &d, &edge, *by);
            assert_eq!(was.len(), 2, "{what}: one leg at first: {was:?}");
            let upright = by.y == 0.0;
            let put = |p: Pos2| if upright { p.x } else { p.y };
            let moved = put(was[0]) + by.x + by.y;
            assert!(legs(&now).any(|(a, b)| [a, b].iter().all(|p| (put(*p) - moved).abs() < 0.6)), "{what}: where it was put: {now:?}");
            let short: Vec<_> = legs(&now).filter(|(a, b)| a.distance(*b) < 9.0).collect();
            assert_eq!(short, [], "{what}: no hook: {now:?}");
            pulled(&mut h, &d, &edge, egui::Vec2::splat(by.x + by.y));
        }
    }
}

fn whole(h: &Window, ink: egui::Color32) -> Vec<Pos2> {
    let mine: Vec<_> = painted_paths(h).into_iter().filter(|(_, width, of)| (*width, *of) == (3.0, ink)).collect();
    let [(line, ..)] = &mine[..] else { panic!("one line of its own look: {mine:?}") };
    line.clone()
}

#[test]
fn a_line_is_drawn_during_a_drag_where_letting_go_leaves_it() {
    let mut l = lending(ThemeKind::Light, SIZE);
    let (_, edge) = lent(&mut l);
    let Lending { mut h, made, nodes, d } = l;
    associated(&mut h, &d, (&made["Clerk"], &made["Lend a book"]), [&nodes["Clerk"], &nodes["Lend a book"]]);
    agent(&mut h, "diagram.style", json!({ "ids": [d], "routing": "right-angled" }));
    agent(&mut h, "diagram.style", json!({ "ids": [edge], "stroke": "#C25E0A", "line": 3 }));
    let look = egui::Color32::from_rgb(0xC2, 0x5E, 0x0A);
    for by in [vec2(-10.0, 40.0), vec2(-10.0, 20.0), vec2(40.0, 60.0), vec2(-60.0, -90.0)] {
        select(&mut h, &[]);
        let start = on(&h, &nodes["Lend a book"]);
        let mut dragged = Vec::new();
        held(&mut h, start, &[start + by], |h| dragged = whole(h, look));
        assert!(same(&dragged, &whole(&h, look)), "{by:?}: {dragged:?}, then {:?}", whole(&h, look));
    }
}

#[test]
fn a_line_ends_at_its_figures_while_they_are_dragged_and_sized() {
    for routing in ["straight", "right-angled"] {
        let mut l = lending(ThemeKind::Light, SIZE);
        let ends = [&l.nodes["Member"], &l.nodes["Lend a book"]].map(Clone::clone);
        let (_, edge) = lent(&mut l);
        let Lending { mut h, made, d, .. } = l;
        agent(&mut h, "diagram.style", json!({ "ids": [d], "routing": routing }));
        agent(&mut h, "diagram.style", json!({ "ids": [edge], "stroke": "#C25E0A", "line": 3 }));
        let look = egui::Color32::from_rgb(0xC2, 0x5E, 0x0A);
        for (k, name) in ["Member", "Lend a book"].into_iter().enumerate() {
            select(&mut h, &[]);
            let start = on(&h, &ends[k]);
            let was = whole(&h, look);
            let mut seen = 0;
            held(&mut h, start, &[vec2(30.0, 60.0), vec2(40.0, 170.0), vec2(-20.0, 90.0)].map(|by| start + by), |h| {
                let now = whole(h, look);
                assert_ne!(now, was, "{routing} {name}: it follows");
                meets(h, &now, [&ends[0], &ends[1]], &format!("{routing}, {name} dragged"));
                seen += 1;
            });
            assert_eq!(seen, 3);
            select(&mut h, &[&made[name]]);
            let corner = rect_of(&h, &node_id(&ends[k])).right_bottom() + vec2(2.0, 2.0);
            held(&mut h, corner, &[corner + vec2(60.0, 50.0), corner + vec2(-20.0, -30.0)], |h| {
                assert!(matches!(h.state().canvas.gesture, Some(archforge_shell_api::editing::Gesture::Resize { .. })), "{name}");
                meets(h, &whole(h, look), [&ends[0], &ends[1]], &format!("{routing}, {name} sized"));
            });
        }
    }
}
