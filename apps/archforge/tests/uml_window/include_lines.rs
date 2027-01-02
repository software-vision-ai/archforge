use super::actor_figures::{Window, added_goal, node_id, note, notice, open, place, redo, selected, undo_label};
use super::actors::{added, agent, row};
use super::canvas::text_ink;
use super::line_ends::{off, shown};
use super::participation_lines::{LONG, Lending, edges, end_handle, middle, painted_paths, text};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, reopened, run, select, undo, with_store};
use super::*;
use archforge_mof::{Obj, Store, Value};
use archforge_shell_api::editing::Gesture;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::ux::palette;
use archforge_uml as u;
use egui::{Color32, Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};
use serde_json::json;

pub(super) const WORD: &str = "«include»";

const PLACED: [(&str, i32, i32); 6] = [
    ("Reserve a book", 60, 40),
    ("Find a copy", 480, 60),
    ("Look up a shelf", 500, 300),
    ("Check availability", 60, 300),
    ("Renew a loan", 290, 420),
    ("Member", 330, 180),
];

pub(super) fn reserving(theme: ThemeKind, size: egui::Vec2) -> Lending {
    let (mut h, mut made) = library(theme, size);
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    h.state_mut().in_window_menu = true;
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    for (name, owner) in [
        ("Reserve a book", "Services"),
        ("Find a copy", "Desk"),
        ("Look up a shelf", "Rooms"),
        ("Check availability", "Services"),
        ("Renew a loan", "Services"),
    ] {
        made.insert(name, added_goal(&mut h, &made[owner], name));
    }
    made.insert("Member", added(&mut h, &made["Services"], "Member"));
    let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Reserving" }));
    open(&mut h, &d);
    let nodes = PLACED.map(|(name, x, y)| (name, place(&mut h, &d, &made[name], x, y))).into_iter().collect();
    h.run();
    Lending { h, made, nodes, d }
}

pub(super) fn included(l: &mut Lending, from: &str, to: &str) -> (String, String) {
    let line = run(&mut l.h, "uml.include.add", json!({ "including": l.made[from], "included": l.made[to] }));
    let edge = json!({ "diagram": l.d, "element": line, "source": l.nodes[from], "target": l.nodes[to] });
    let edge = text(&agent(&mut l.h, "diagram.connect", edge)["id"]);
    l.h.run();
    (line, edge)
}

pub(super) fn includes(h: &Window) -> usize {
    doc(h).alive().filter(|o| doc(h).class_of(*o).ok() == Some(u::INCLUDE)).count()
}

fn figure(h: &Window, d: &str, node: &str) -> Rect {
    let s = h.state().session.as_ref().unwrap();
    let of = |of: &str| s.doc().by_uuid(archforge_mof::Uuid::parse(of).unwrap()).unwrap();
    let at = archforge_shell_api::canvas::grid(s.doc(), s.view(), of(d)).rect(of(node)).unwrap();
    let canvas = &h.state().canvas;
    let origin = rect_of(h, "workspace.canvas").min + canvas.pan;
    let corner = |x: f64, y: f64| origin + vec2(x as f32, y as f32) * canvas.zoom;
    Rect::from_min_max(corner(at.x, at.y), corner(at.x + at.width, at.y + at.height))
}

fn within(goal: Rect, p: Pos2) -> f32 {
    let from = p - goal.center();
    vec2(from.x / goal.width() * 2.0, from.y / goal.height() * 2.0).length()
}

fn covered(goal: Rect, at: Rect) -> bool {
    within(goal, goal.center().clamp(at.min, at.max)) < 1.0
}

pub(super) fn drawn_include(h: &Window, d: &str, edge: &str) -> (Vec<Pos2>, f32, Color32) {
    let (line, ends) = shown(h, d, edge);
    let on = |p: Pos2| line.windows(2).any(|leg| off((leg[0], leg[1]), p) < 0.6);
    let strokes: Vec<_> = painted_paths(h).into_iter().filter(|(points, width, _)| points.len() == 2 && *width <= 6.0).collect();
    let (from, tip) = (line[0], line[line.len() - 1]);
    let arrow: Vec<_> = strokes.iter().filter(|(p, ..)| (p[0].distance(tip) < 0.1 || p[1].distance(tip) < 0.1) && !(on(p[0]) && on(p[1]))).collect();
    let [one, other] = &arrow[..] else { panic!("{line:?}: one open arrow at the included goal: {arrow:?}") };
    assert_eq!((one.1, one.2), (other.1, other.2), "{line:?}");
    let dashes: f32 = strokes.iter().filter(|(p, _, ink)| *ink == one.2 && on(p[0]) && on(p[1])).map(|(p, ..)| p[0].distance(p[1])).sum();
    let whole: f32 = line.windows(2).map(|leg| leg[0].distance(leg[1])).sum();
    assert!(dashes < whole * 0.95 || whole < 12.0, "{line:?}: dashed, {dashes} of {whole}");
    let clip = rect_of(h, "workspace.canvas");
    assert!(dashes > whole * 0.3 || !clip.contains(from) || !clip.contains(tip), "{line:?}: along the whole line, {dashes} of {whole}");
    for (node, end) in ends.iter().zip([from, tip]) {
        let goal = figure(h, d, node);
        assert!((within(goal, end) - 1.0).abs() * goal.size().min_elem() < 2.0, "{line:?} ends at the curve of {goal:?}");
    }
    (line, one.1, one.2)
}

pub(super) fn word_at(h: &Window, edge: &str) -> Rect {
    rect_of(h, &format!("workspace.canvas.edge.{edge}.stereotypes"))
}

pub(super) fn struck(at: Rect, line: &[Pos2]) -> bool {
    line.windows(2).any(|leg| {
        let steps = leg[0].distance(leg[1]).ceil().max(1.0);
        (0..=steps as u32).any(|i| at.contains(leg[0] + (leg[1] - leg[0]) * (i as f32 / steps)))
    })
}

fn centred(h: &mut Window, zoom: f32, (x, y): (f64, f64)) {
    let canvas = rect_of(h, "workspace.canvas");
    h.state_mut().canvas.zoom = zoom;
    h.state_mut().canvas.pan = canvas.size() / 2.0 - vec2(x as f32, y as f32) * zoom;
    h.run();
}

#[test]
fn an_include_is_a_dashed_arrow_with_its_word_beside_the_middle_wherever_the_goals_stand() {
    let places = [
        (330, 0),
        (210, 0),
        (330, 60),
        (300, 200),
        (90, 200),
        (0, 200),
        (0, 110),
        (-90, 200),
        (-300, 200),
        (-330, -60),
        (-300, -200),
        (0, -200),
        (200, -260),
    ];
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (_, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, nodes, d, .. } = l;
        let others: Vec<&String> = ["Look up a shelf", "Check availability", "Renew a loan", "Member"].iter().map(|n| &nodes[n]).collect();
        agent(&mut h, "diagram.unplace", json!({ "nodes": others }));
        select(&mut h, &[]);
        let ink = Color32::from(palette(theme.is_dark()).text_secondary);
        let (start, goal) = (node_bounds(&h, &nodes["Reserve a book"]), &nodes["Find a copy"]);
        for routing in ["straight", "right-angled", "curved"] {
            agent(&mut h, "diagram.style", json!({ "ids": [d], "routing": routing, "avoid": false }));
            for (dx, dy) in places {
                let at = node_bounds(&h, goal);
                let to = (start.x + f64::from(dx) - at.x, start.y + f64::from(dy) - at.y);
                agent(&mut h, "diagram.move", json!({ "nodes": [goal], "dx": to.0, "dy": to.1 }));
                let middle = (start.x + start.width / 2.0 + f64::from(dx) / 2.0, start.y + start.height / 2.0 + f64::from(dy) / 2.0);
                for zoom in [0.5, 1.0, 3.0] {
                    centred(&mut h, zoom, middle);
                    let how = format!("{theme:?} {routing} {dx} {dy} at {zoom}");
                    let (line, _, stroke) = drawn_include(&h, &d, &edge);
                    assert_eq!(stroke, ink, "{how}");
                    let word = word_at(&h, &edge);
                    assert_eq!(painted(&h).iter().filter(|t| *t == WORD).count(), 1, "{how}: its word once");
                    assert_eq!(text_ink(&h, WORD), Some(ink), "{how}");
                    assert!(!struck(word, &line), "{how}: {word:?} is struck through by {line:?}");
                    let goals = ["Reserve a book", "Find a copy"].map(|name| figure(&h, &d, &nodes[name]));
                    assert!(!goals.iter().any(|goal| covered(*goal, word)), "{how}: {word:?} lies under {goals:?}");
                    let off = line.windows(2).map(|leg| off((leg[0], leg[1]), word.center())).fold(f32::INFINITY, f32::min);
                    assert!(off < 60.0 * zoom, "{how}: beside its line, {off} away");
                }
            }
        }
    });
}

#[test]
fn an_includes_word_keeps_off_a_goal_over_its_line_and_off_a_line_across_it() {
    let mut l = reserving(ThemeKind::Light, SIZE);
    let (_, edge) = included(&mut l, "Reserve a book", "Look up a shelf");
    let (_, other) = included(&mut l, "Check availability", "Find a copy");
    let Lending { mut h, nodes, d, .. } = l;
    for over in ["an actor", "a goal", "the other line alone"] {
        if over == "a goal" {
            let (at, middle) = (node_bounds(&h, &nodes["Renew a loan"]), (370.0, 215.0));
            let by = json!({ "nodes": [nodes["Renew a loan"]], "dx": middle.0 - at.x - at.width / 2.0, "dy": middle.1 - at.y - at.height / 2.0 });
            agent(&mut h, "diagram.move", by);
            agent(&mut h, "diagram.unplace", json!({ "nodes": [nodes["Member"]] }));
            h.run();
        } else if over != "an actor" {
            agent(&mut h, "diagram.unplace", json!({ "nodes": [nodes["Renew a loan"]] }));
            h.run();
        }
        let lines = [&edge, &other].map(|e| (drawn_include(&h, &d, e).0, word_at(&h, e)));
        for (_, word) in &lines {
            assert!(!lines.iter().any(|(line, _)| struck(*word, line)), "{over}: {word:?} of {lines:?}");
            assert!(over != "a goal" || !covered(figure(&h, &d, &nodes["Renew a loan"]), *word), "{over}: {word:?}");
        }
        assert!(!lines[0].1.intersects(lines[1].1), "{over}: {lines:?}");
    }
}

#[test]
fn an_includes_word_stands_in_sight_where_goals_stand_close_together() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (_, edge) = included(&mut l, "Reserve a book", "Check availability");
        let Lending { mut h, nodes, d, .. } = l;
        let away = ["Look up a shelf", "Renew a loan", "Member"].map(|name| &nodes[name]);
        agent(&mut h, "diagram.unplace", json!({ "nodes": away }));
        select(&mut h, &[]);
        let names = ["Reserve a book", "Find a copy", "Check availability"];
        let column = |gap: i32| [(400, 20), (400, 112 + gap), (400, 204 + 2 * gap)];
        let places = [20, 26, 28, 36, 44].map(column).into_iter().chain([[(420, 20), (900, 400), (470, 122)], [(420, 20), (900, 400), (640, 122)]]);
        for at in places {
            for (name, (x, y)) in names.into_iter().zip(at) {
                let was = node_bounds(&h, &nodes[name]);
                agent(&mut h, "diagram.move", json!({ "nodes": [nodes[name]], "dx": f64::from(x) - was.x, "dy": f64::from(y) - was.y }));
            }
            h.run();
            let (word, line) = (word_at(&h, &edge), drawn_include(&h, &d, &edge).0);
            let goals = names.map(|name| figure(&h, &d, &nodes[name]));
            assert!(!goals.iter().any(|goal| covered(*goal, word)), "{theme:?} {at:?}: {word:?} lies under {goals:?}");
            assert!(!struck(word, &line), "{theme:?} {at:?}: {word:?} is struck through by {line:?}");
            let steps = (0..=100).map(|i| line[0] + (line[line.len() - 1] - line[0]) * (i as f32 / 100.0));
            let seen = steps.filter(|p| !goals.iter().any(|goal| within(*goal, *p) < 1.0));
            let off = seen.map(|p| word.distance_to_pos(p)).fold(f32::INFINITY, f32::min);
            assert!(off < 90.0, "{theme:?} {at:?}: {word:?} is {off} away from what is seen of {line:?}");
        }
    });
}

#[test]
fn an_includes_word_gives_way_to_a_name_whichever_line_was_drawn_first() {
    const NAME: &str = "reserves a book online";
    in_both_appearances(|theme| {
        let found = ["the include", "the association"].map(|first| {
            let mut l = reserving(theme, SIZE);
            for (name, (x, y)) in [("Reserve a book", (350, 0)), ("Check availability", (350, 455)), ("Member", (230, 452))] {
                let was = node_bounds(&l.h, &l.nodes[name]);
                let by = json!({ "nodes": [l.nodes[name]], "dx": f64::from(x) - was.x, "dy": f64::from(y) - was.y });
                agent(&mut l.h, "diagram.move", by);
            }
            let away = ["Look up a shelf", "Renew a loan", "Find a copy"].map(|name| &l.nodes[name]);
            agent(&mut l.h, "diagram.unplace", json!({ "nodes": away }));
            let joined = run(&mut l.h, "uml.association.add", json!({ "from": l.made["Member"], "to": l.made["Reserve a book"], "name": NAME }));
            let ends = json!({ "diagram": l.d, "element": joined, "source": l.nodes["Member"], "target": l.nodes["Reserve a book"] });
            let mut edge = (first == "the include").then(|| included(&mut l, "Reserve a book", "Check availability").1);
            let plain = text(&agent(&mut l.h, "diagram.connect", ends)["id"]);
            agent(&mut l.h, "diagram.label", json!({ "edge": plain, "kind": "name", "at": "middle" }));
            let edge = edge.take().unwrap_or_else(|| included(&mut l, "Reserve a book", "Check availability").1);
            select(&mut l.h, &[]);
            let (word, line) = (word_at(&l.h, &edge), drawn_include(&l.h, &l.d, &edge).0);
            let (_, name) = text_boxes(&l.h).into_iter().find(|(t, _)| t == NAME).unwrap();
            assert!(!word.intersects(name) && !struck(word, &line), "{theme:?}, {first} first: {word:?} on {name:?}");
            let alone = egui::pos2(middle(&line).x + 8.0 + word.width() / 2.0, middle(&line).y);
            assert!(name.contains(alone), "{theme:?}, {first} first: {name:?} lies where the word would stand, {alone:?}");
            (word, name)
        });
        assert_eq!(found[0], found[1], "{theme:?}: whichever was drawn first");
    });
}

#[test]
fn an_includes_word_is_not_pushed_by_a_line_that_is_being_dragged_away() {
    let mut l = reserving(ThemeKind::Light, SIZE);
    let (_, edge) = included(&mut l, "Reserve a book", "Look up a shelf");
    included(&mut l, "Check availability", "Find a copy");
    let Lending { mut h, nodes, .. } = l;
    agent(&mut h, "diagram.unplace", json!({ "nodes": [nodes["Renew a loan"], nodes["Member"]] }));
    select(&mut h, &[]);
    let crossed = word_at(&h, &edge);
    let goal = rect_of(&h, &node_id(&nodes["Find a copy"])).center();
    let mut seen = Vec::new();
    super::actor_figures::held(&mut h, goal, &[goal + vec2(0.0, 40.0), goal + vec2(-120.0, 400.0)], |h| seen.push(word_at(h, &edge)));
    let free = word_at(&h, &edge);
    assert!(free != crossed && seen[1] == free, "{crossed:?} while they crossed, {seen:?} while it is dragged, {free:?} after");
}

#[test]
fn an_includes_word_keeps_off_a_figure_while_it_is_dragged_and_returns_where_one_has_left() {
    let mut l = reserving(ThemeKind::Light, SIZE);
    let (_, edge) = included(&mut l, "Reserve a book", "Find a copy");
    let Lending { mut h, nodes, .. } = l;
    agent(&mut h, "diagram.unplace", json!({ "nodes": [nodes["Look up a shelf"], nodes["Check availability"]] }));
    select(&mut h, &[]);
    let free = word_at(&h, &edge);
    for name in ["Renew a loan", "Member"] {
        let canvas = rect_of(&h, "workspace.canvas");
        let named = |h: &Window| text_boxes(h).into_iter().find(|(t, at)| t == name && canvas.contains_rect(*at)).unwrap().1;
        let (from, away) = (named(&h).center(), named(&h).center() + vec2(-30.0, 60.0));
        let mut seen = Vec::new();
        super::actor_figures::held(&mut h, from, &[free.center(), away, free.center()], |h| seen.push((word_at(h, &edge), named(h))));
        for (word, name) in [seen[0], seen[2], (word_at(&h, &edge), named(&h))] {
            assert!(name.intersects(free) && !word.intersects(name), "{name:?} lies where the word stood, {free:?}, and the word at {word:?}");
        }
        assert_eq!(seen[1].0, free, "{name}: dragged past, it pushes the word no more");
        super::actor_figures::held(&mut h, free.center(), &[free.center() + vec2(0.0, 40.0), away], |h| seen.push((word_at(h, &edge), named(h))));
        assert_eq!((seen[4].0, word_at(&h, &edge)), (free, free), "{name}: dragged away, its old place is free");
    }
}

fn crowd(goals: usize) -> (Window, Vec<String>, usize) {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let package = &made["Shop"];
    (h.state_mut().state.explorer_collapsed, h.state_mut().state.panel_collapsed) = (true, true);
    h.state_mut().canvas.minimap_open = false;
    let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": package, "name": "Crowd" }));
    open(&mut h, &d);
    let (mut nodes, mut before, mut lines) = (Vec::new(), Vec::<String>::new(), 0);
    let filled = h.state_mut().session.as_mut().unwrap().batch("Fill", |b| {
        for i in 0..goals {
            let goal = text(&b.execute("uml.use-case.add", &json!({ "name": format!("Goal {i}"), "owner": package }))?["id"]);
            nodes.push(text(&b.execute("diagram.place", &json!({ "diagram": d, "element": goal, "x": i % 10 * 330, "y": i / 10 * 230 }))?["id"]));
            for back in [1, 10].into_iter().filter(|back| i >= *back) {
                b.execute("uml.include.add", &json!({ "including": before[i - back], "included": goal }))?;
                lines += 1;
            }
            before.push(goal);
        }
        b.execute("diagram.connect-all", &json!({ "diagram": d }))?;
        Ok(())
    });
    filled.unwrap();
    (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (0.3, vec2(20.0, 20.0));
    h.run();
    (h, nodes, lines)
}

#[test]
fn a_frame_of_a_drag_works_out_each_figure_a_few_times_however_many_are_dragged() {
    let outlined = archforge_uml::testing::outlined;
    for goals in [40, 120] {
        let (mut h, nodes, lines) = crowd(goals);
        assert_eq!(painted(&h).iter().filter(|t| *t == WORD).count(), lines, "every word is in sight");
        agent(&mut h, "view.select", json!({ "ids": nodes }));
        let from = rect_of(&h, &node_id(&nodes[0])).center();
        h.event(Event::PointerMoved(from));
        h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
        h.run();
        h.event(Event::PointerMoved(from + vec2(30.0, 20.0)));
        h.run();
        assert!(matches!(&h.state().canvas.gesture, Some(Gesture::Move { nodes, .. }) if nodes.len() == goals), "all of them are dragged");
        let before = outlined();
        h.step();
        let counted = outlined() - before;
        assert!(counted > 0 && counted <= 3 * (goals + lines), "{goals} goals and {lines} lines dragged: {counted} outlines worked out in a frame");
    }
}

#[test]
fn an_include_between_goals_that_touch_or_cover_each_other_breaks_nothing() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (line, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, nodes, d, .. } = l;
        let away = ["Look up a shelf", "Check availability", "Renew a loan", "Member"].map(|name| &nodes[name]);
        agent(&mut h, "diagram.unplace", json!({ "nodes": away }));
        let start = node_bounds(&h, &nodes["Reserve a book"]);
        for routing in ["straight", "right-angled", "curved"] {
            agent(&mut h, "diagram.style", json!({ "ids": [d], "routing": routing, "avoid": false }));
            for (dx, dy) in [(1.02, 0.0), (1.0, 0.0), (0.0, 1.0), (0.9, 0.4), (0.5, 0.2), (0.0, 0.3), (0.0, 0.0)] {
                let at = node_bounds(&h, &nodes["Find a copy"]);
                let (x, y) = (start.x + start.width * dx - at.x, start.y + start.height * dy - at.y);
                agent(&mut h, "diagram.move", json!({ "nodes": [nodes["Find a copy"]], "dx": x, "dy": y }));
                select(&mut h, &[]);
                let how = format!("{theme:?} {routing} {dx} {dy}");
                let area = rect_of(&h, "workspace.canvas");
                for (points, ..) in painted_paths(&h) {
                    assert!(points.iter().all(|p| p.is_finite()), "{how}: {points:?}");
                }
                if painted(&h).iter().any(|t| t == WORD) {
                    let word = word_at(&h, &edge);
                    let goals = ["Reserve a book", "Find a copy"].map(|name| figure(&h, &d, &nodes[name]));
                    assert!(area.contains_rect(word) && !goals.iter().any(|goal| covered(*goal, word)), "{how}: {word:?} under {goals:?}");
                }
                select(&mut h, &[&line]);
                assert_eq!(selected(&h), std::slice::from_ref(&line), "{how}");
            }
        }
    });
}

pub(super) fn with_lines(l: Lending, theme: ThemeKind, pairs: &[[&'static str; 2]]) -> (Lending, Vec<String>) {
    let Lending { h, made, nodes, d } = l;
    let mut lines = Vec::new();
    let mut h = with_store(&h, theme, SIZE, |st: &mut Store| {
        let of = |st: &Store, name: &str| st.by_uuid(archforge_mof::Uuid::parse(&made[name]).unwrap()).unwrap();
        for [from, to] in pairs {
            let (from, to): (Obj, Obj) = (of(st, from), of(st, to));
            let i = st.create(u::INCLUDE).unwrap();
            st.set(i, u::include::ADDITION, Value::Ref(to)).unwrap();
            st.push(from, u::use_case::INCLUDE, Value::Ref(i)).unwrap();
            lines.push(st.uuid(i).unwrap().to_string());
        }
    });
    h.state_mut().in_window_menu = true;
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    open(&mut h, &d);
    (Lending { h, made, nodes, d }, lines)
}

#[test]
fn several_lines_between_two_goals_are_drawn_apart_and_each_takes_its_own_press() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let pair = ["Reserve a book", "Check availability"];
        let (first, _) = included(&mut l, pair[0], pair[1]);
        let (l, more) = with_lines(l, theme, &[pair, [pair[1], pair[0]]]);
        let Lending { mut h, nodes, d, .. } = l;
        assert_eq!(agent(&mut h, "diagram.connect-all", json!({ "diagram": d }))["added"], json!(2), "{theme:?}");
        let away = ["Find a copy", "Look up a shelf", "Renew a loan", "Member"].map(|name| &nodes[name]);
        agent(&mut h, "diagram.unplace", json!({ "nodes": away }));
        let lines = [&first, &more[0], &more[1]];
        let edge_of = |h: &mut Window, line: &str| edges(h, &d).iter().find(|e| e["element"] == json!(line)).map(|e| text(&e["id"])).unwrap();
        for (x, y) in [(0, 0), (0, -160), (160, 0), (160, 0), (60, 200)] {
            agent(&mut h, "diagram.move", json!({ "nodes": [nodes[pair[1]]], "dx": x, "dy": y }));
            for zoom in [0.5, 1.0] {
                centred(&mut h, zoom, (330.0, 280.0));
                let drawn =
                    lines.map(|line| (line, edge_of(&mut h, line))).map(|(line, edge)| (line, drawn_include(&h, &d, &edge).0, word_at(&h, &edge)));
                for (i, (line, points, word)) in drawn.iter().enumerate() {
                    let how = format!("{theme:?} {x} {y} at {zoom}: {points:?} of {drawn:?}");
                    assert!(!struck(*word, points), "{how}");
                    assert!(drawn[i + 1..].iter().all(|(_, _, other)| !other.intersects(*word)), "{how}");
                    select(&mut h, &[]);
                    click(&mut h, middle(points));
                    assert_eq!(selected(&h), [line.to_string()], "{how}");
                }
            }
        }
    });
}

#[test]
fn an_association_between_the_same_two_goals_keeps_its_own_line_and_name() {
    let mut l = reserving(ThemeKind::Light, SIZE);
    let pair = ["Reserve a book", "Find a copy"];
    let (include, edge) = included(&mut l, pair[0], pair[1]);
    let Lending { h, made, nodes, d } = l;
    let mut joined = String::new();
    let mut h = with_store(&h, ThemeKind::Light, SIZE, |st: &mut Store| {
        let of = |st: &Store, name: &str| st.by_uuid(archforge_mof::Uuid::parse(&made[name]).unwrap()).unwrap();
        let (a, services) = (st.create(u::ASSOCIATION).unwrap(), of(st, "Services"));
        st.set(a, u::named_element::NAME, Value::str("goes with")).unwrap();
        st.push(services, u::package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
        for name in pair {
            let (end, ty) = (st.create(u::PROPERTY).unwrap(), of(st, name));
            st.set(end, u::typed_element::TYPE, Value::Ref(ty)).unwrap();
            st.push(a, u::association::MEMBER_END, Value::Ref(end)).unwrap();
            st.push(a, u::association::OWNED_END, Value::Ref(end)).unwrap();
        }
        joined = st.uuid(a).unwrap().to_string();
    });
    open(&mut h, &d);
    let ends = json!({ "diagram": d, "element": joined, "source": nodes[pair[0]], "target": nodes[pair[1]] });
    let plain = text(&agent(&mut h, "diagram.connect", ends)["id"]);
    agent(&mut h, "diagram.label", json!({ "edge": plain, "kind": "name", "at": "middle" }));
    for (x, y) in [(0, 0), (-60, 180), (-180, 60), (-180, 0)] {
        agent(&mut h, "diagram.move", json!({ "nodes": [nodes[pair[1]]], "dx": x, "dy": y }));
        h.run();
        let (dashed, word) = (drawn_include(&h, &d, &edge).0, word_at(&h, &edge));
        let line = shown(&h, &d, &plain).0;
        let (_, name) = text_boxes(&h).into_iter().find(|(t, _)| t == "goes with").unwrap();
        assert!(
            !struck(word, &line) && !struck(word, &dashed) && !struck(name, &dashed) && !word.intersects(name),
            "{x} {y}: {word:?} {name:?} {dashed:?} {line:?}"
        );
        for (line, points) in [(&include, &dashed), (&joined, &line)] {
            select(&mut h, &[]);
            click(&mut h, middle(points));
            assert_eq!(selected(&h), std::slice::from_ref(line), "{x} {y}");
        }
    }
}

#[test]
fn an_include_is_used_as_an_association_line() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (line, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let Lending { mut h, d, nodes, .. } = l;
        let accent = Color32::from(palette(theme.is_dark()).accent);
        let at = middle(&drawn_include(&h, &d, &edge).0);
        h.event(egui::Event::PointerMoved(at));
        h.run();
        assert_eq!(drawn_include(&h, &d, &edge).2, accent, "{theme:?}: hovered");
        click(&mut h, at);
        assert_eq!((selected(&h), drawn_include(&h, &d, &edge).2), (vec![line.clone()], accent), "{theme:?}: selected by a click");
        for end in ["source", "target"] {
            end_handle(&h, end);
        }
        let was = rows_now(&h);
        agent(&mut h, "diagram.style", json!({ "ids": [edge], "stroke": "#C25E0A", "line": 4 }));
        h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
        select(&mut h, &[]);
        let styled = drawn_include(&h, &d, &edge);
        assert_eq!((styled.1, styled.2), (4.0, Color32::from_rgb(0xC2, 0x5E, 0x0A)), "{theme:?}: its own look");
        undo(&mut h);

        agent(&mut h, "diagram.style", json!({ "ids": [edge], "routing": "right-angled" }));
        select(&mut h, &[&line]);
        let (segment, before) = (middle(&drawn_include(&h, &d, &edge).0), rows_now(&h));
        drag(&mut h, segment, segment + vec2(24.0, 40.0));
        assert_ne!(rows_now(&h), before, "{theme:?}: it bends");
        assert!(drawn_include(&h, &d, &edge).0.len() > 2, "{theme:?}");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one undo step");
        undo(&mut h);

        let paper = note(&mut h, &d, (300, 260));
        press(&mut h, "workspace.tools.link");
        let (from, to) = (rect_of(&h, &node_id(&paper)).center(), middle(&drawn_include(&h, &d, &edge).0));
        drag(&mut h, from, to);
        let all = edges(&mut h, &d);
        let link = all.iter().find(|e| e["element"].is_null()).unwrap_or_else(|| panic!("{theme:?}: a link of {all:?}, {:?}", notice(&h)));
        assert!([&link["source"], &link["target"]].contains(&&json!(edge)), "{theme:?}: the note is linked to the line: {link:?}");
        undo(&mut h);
        undo(&mut h);
        select(&mut h, &[]);
        assert_eq!(rows_now(&h), was, "{theme:?}");

        agent(&mut h, "diagram.disconnect", json!({ "edge": edge }));
        assert_eq!((edges(&mut h, &d).len(), includes(&h)), (0, 1), "{theme:?}: off the diagram alone");
        undo(&mut h);
        let figures = nodes.len();
        for way in ["the key", "the included goal"] {
            if way == "the key" {
                click(&mut h, at);
                tap_key(&mut h, Key::Delete);
            } else {
                let goal = agent(&mut h, "diagram.get", json!({ "diagram": d }))["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|n| n["id"] == json!(nodes["Find a copy"]))
                    .unwrap()["element"]
                    .clone();
                agent(&mut h, "element.remove", json!({ "ids": [goal] }));
            }
            assert_eq!((edges(&mut h, &d).len(), includes(&h)), (0, 0), "{theme:?}: {way}");
            let left = agent(&mut h, "diagram.get", json!({ "diagram": d }))["nodes"].as_array().unwrap().len();
            assert_eq!(left, figures - usize::from(way != "the key"), "{theme:?}: {way}");
            undo(&mut h);
            select(&mut h, &[]);
            assert_eq!(rows_now(&h), was, "{theme:?}: {way}: one undo step");
        }
    });
}

fn tap_key(h: &mut Window, key: Key) {
    super::use_case_contexts::tap(h, key);
}

#[test]
fn a_goal_placed_brings_its_includes_to_the_goals_on_the_diagram() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, .. } = reserving(theme, SIZE);
        for (from, to) in
            [("Reserve a book", "Check availability"), ("Renew a loan", "Check availability"), ("Check availability", "Look up a shelf")]
        {
            run(&mut h, "uml.include.add", json!({ "including": made[from], "included": made[to] }));
        }
        let d = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Fresh" }));
        let root = u::commands::root_package(doc(&h)).and_then(|root| doc(&h).uuid(root).ok()).unwrap();
        h.state_mut().explorer.expanded.extend([root, archforge_mof::Uuid::parse(&made["Services"]).unwrap()]);
        open(&mut h, &d);
        let mut spot = rect_of(&h, "workspace.canvas").min + vec2(130.0, 90.0);
        for (i, (name, lines)) in [("Reserve a book", 0), ("Renew a loan", 0), ("Check availability", 2)].into_iter().enumerate() {
            let before = rows_now(&h);
            let from = rect_of(&h, &row(&made[name])).center();
            drag(&mut h, from, spot);
            assert_eq!((notice(&h), undo_label(&h).is_some()), (None, true), "{theme:?} {name}");
            assert_eq!(edges(&mut h, &d).len(), lines, "{theme:?} {name}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?} {name}: one undo step");
            redo(&mut h);
            spot += if i == 0 { vec2(0.0, 200.0) } else { vec2(280.0, -100.0) };
        }
        select(&mut h, &[]);
        for edge in edges(&mut h, &d) {
            drawn_include(&h, &d, &text(&edge["id"]));
        }
        place(&mut h, &d, &made["Look up a shelf"], 420, 420);
        assert_eq!(edges(&mut h, &d).len(), 2, "{theme:?}: an agent places the goal alone");
        assert_eq!(agent(&mut h, "diagram.connect-all", json!({ "diagram": d }))["added"], json!(1), "{theme:?}: and asks for the lines");
    });
}

#[test]
fn includes_are_kept_arranged_and_shown_in_an_older_version() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (_, edge) = included(&mut l, "Reserve a book", "Find a copy");
        let (_, second) = included(&mut l, "Check availability", "Look up a shelf");
        let Lending { mut h, nodes, d, made } = l;
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": made["Find a copy"], "name": LONG }));
        agent(&mut h, "diagram.style", json!({ "ids": [second], "stroke": "#C25E0A", "line": 4, "routing": "straight" }));
        select(&mut h, &[]);
        let both = |h: &Window| [&edge, &second].map(|e| drawn_include(h, &d, e));
        let was = both(&h);
        let all = edges(&mut h, &d);
        let mut again = reopened(&h);
        assert_eq!(edges(&mut again, &d), all, "{theme:?}: opened again");
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let earlier = rows_now(&h);
        press(&mut h, "workspace.tools.arrange");
        select(&mut h, &[]);
        assert_ne!(both(&h), was, "{theme:?}: arranged");
        let boxes = nodes.values().map(|n| rect_of(&h, &node_id(n))).collect::<Vec<_>>();
        assert!(boxes.iter().enumerate().all(|(i, a)| boxes[i + 1..].iter().all(|b| !a.intersects(*b))), "{theme:?}");
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        open(&mut h, &d);
        let look = |drawn: &[(Vec<Pos2>, f32, Color32); 2]| drawn.each_ref().map(|(_, width, ink)| (*width, *ink));
        assert_eq!(look(&both(&h)), look(&was), "{theme:?}");
        let (held, at) = (rows_now(&h), middle(&both(&h)[1].0));
        click(&mut h, at);
        assert_eq!(selected(&h).len(), 1, "{theme:?}: to look at");
        assert!(!ids(&h).iter().any(|i| i.starts_with("workspace.canvas.line-end.")), "{theme:?}: no handle moves an end");
        tap_key(&mut h, Key::Delete);
        assert_eq!(rows_now(&h), held, "{theme:?}: nothing is changed");
    });
}
