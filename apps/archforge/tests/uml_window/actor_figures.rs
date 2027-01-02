use super::actors::{added, agent, row};
use super::effective::cut_short;
use super::participation_lines::KINDS;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at as object, doc, library, reopened, run, select, tap, typed, undo};
use super::*;
use archforge_mof::Uuid;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::{description_now, said, unnamed};
use archforge_ui_egui::ux::palette;
use archforge_uml::{ACTOR_SIZE, USE_CASE_DIAGRAM};
use egui::{Color32, Key, Modifiers};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const NAME: &str = "workspace.properties.name";
pub(super) const RENAME: &str = "workspace.canvas.rename";
pub(super) const ALREADY: &str = "Already on this diagram";
const LONG: &str = "Member of the reading club for the children of the northern district who has paid the fee for this year";

pub(super) type Window = Harness<'static, Shell>;

pub(super) struct Actors {
    pub(super) h: Window,
    pub(super) made: BTreeMap<&'static str, String>,
    pub(super) member: String,
    pub(super) lending: String,
    pub(super) returns: String,
}

pub(super) fn actors(theme: ThemeKind) -> Actors {
    let (mut h, made) = library(theme, SIZE);
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    h.state_mut().explorer.expanded.insert(id(&made["Services"]));
    let member = added(&mut h, &made["Services"], "Member");
    let [lending, returns] =
        ["Lending", "Returns"].map(|name| run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Services"], "name": name })));
    open(&mut h, &lending);
    Actors { h, made, member, lending, returns }
}

pub(super) fn figures(theme: ThemeKind) -> (Actors, [String; 2]) {
    let mut a = actors(theme);
    let nodes = [a.lending.clone(), a.returns.clone()].map(|d| place(&mut a.h, &d, &a.member, 300, 200));
    a.h.run();
    (a, nodes)
}

pub(super) fn added_goal(h: &mut Window, owner: &str, name: &str) -> String {
    agent(h, "uml.use-case.add", json!({ "owner": owner, "name": name }))["id"].as_str().unwrap().to_string()
}

pub(super) fn id(text: &str) -> Uuid {
    Uuid::parse(text).unwrap()
}

pub(super) fn open(h: &mut Window, d: &str) {
    archforge_ui_egui::canvas::open(h.state_mut(), id(d));
    h.run_steps(3);
}

pub(super) fn place(h: &mut Window, d: &str, actor: &str, x: i32, y: i32) -> String {
    agent(h, "diagram.place", json!({ "diagram": d, "element": actor, "x": x, "y": y }))["id"].as_str().unwrap().to_string()
}

pub(super) fn node_id(node: &str) -> String {
    format!("workspace.canvas.node.{node}")
}

pub(super) fn name_id(node: &str) -> String {
    format!("workspace.canvas.node.{node}.name")
}

pub(super) fn head(h: &Window, node: &str) -> (egui::Rect, Color32, Color32, f32) {
    fn walk(s: &egui::Shape, circles: &mut Vec<egui::epaint::CircleShape>, lines: &mut Vec<(Vec<egui::Pos2>, f32, Color32)>) {
        match s {
            egui::Shape::Circle(c) => circles.push(*c),
            egui::Shape::LineSegment { points, stroke } => lines.push((points.to_vec(), stroke.width, stroke.color)),
            egui::Shape::Path(p) if !p.closed => {
                if let egui::epaint::ColorMode::Solid(ink) = p.stroke.color {
                    lines.push((p.points.clone(), p.stroke.width, ink));
                }
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, circles, lines)),
            _ => {}
        }
    }
    let (mut circles, mut lines) = (Vec::new(), Vec::new());
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut circles, &mut lines));
    let of = rect_of(h, &node_id(node));
    let mine: Vec<_> = circles.iter().filter(|c| c.stroke.width > 0.0 && of.contains(c.center)).collect();
    let [one] = mine[..] else { panic!("one head in {of:?}: {circles:?}") };
    let (ink, width) = (one.stroke.color, one.stroke.width);
    let at = |x: f32, y: f32| one.center + egui::vec2(x - 22.0, y - 12.0) * (one.radius / 9.0);
    let (hands, hip, feet) = ([at(3.0, 32.0), at(41.0, 32.0)], at(22.0, 48.0), [at(6.0, 72.0), at(38.0, 72.0)]);
    let near = |a: &egui::Pos2, b: &egui::Pos2| a.distance(*b) < 0.05;
    for (what, points) in [("arms", hands.to_vec()), ("body", vec![at(22.0, 21.0), hip]), ("legs", vec![feet[0], hip, feet[1]])] {
        let same = |line: &[egui::Pos2]| line.len() == points.len() && line.iter().zip(&points).all(|(a, b)| near(a, b));
        assert!(lines.iter().any(|(line, w, of)| same(line) && (*w, *of) == (width, ink)), "no {what} at {points:?} in {of:?}");
    }
    for end in hands.iter().chain(&feet) {
        assert!(circles.iter().any(|c| near(&c.center, end) && (c.radius, c.fill) == (width / 2.0, ink)), "no round end at {end:?} in {of:?}");
    }
    (egui::Rect::from_center_size(one.center, egui::Vec2::splat(2.0 * one.radius)), ink, one.fill, width)
}

pub(super) fn name_ink(h: &Window, node: &str) -> Color32 {
    fn walk(s: &egui::Shape, at: egui::Rect, out: &mut Vec<Color32>) {
        match s {
            egui::Shape::Text(t) if at.contains(egui::Rect::from_min_size(t.pos, t.galley.size()).center()) => {
                let laid_out =
                    t.galley.job.sections.iter().map(|s| if s.format.color == Color32::PLACEHOLDER { t.fallback_color } else { s.format.color });
                out.extend(laid_out.map(|ink| t.override_text_color.unwrap_or(ink)));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, at, out)),
            _ => {}
        }
    }
    let (at, mut inks) = (rect_of(h, &name_id(node)).expand(1.0), Vec::new());
    h.output().shapes.iter().for_each(|c| walk(&c.shape, at, &mut inks));
    inks.dedup();
    let [ink] = inks[..] else { panic!("one colour of the name in {at:?}: {inks:?}") };
    ink
}

pub(super) fn shown(h: &Window, node: &str) -> String {
    let at = rect_of(h, &name_id(node)).expand(1.0);
    let mut rows: Vec<(egui::Rect, String)> = text_boxes(h).into_iter().filter(|(_, r)| at.contains(r.center())).map(|(t, r)| (r, t)).collect();
    rows.sort_by(|a, b| a.0.top().total_cmp(&b.0.top()));
    rows.into_iter().map(|(_, t)| t).collect::<Vec<_>>().join(" ")
}

pub(super) fn notice(h: &Window) -> Option<String> {
    h.state().canvas.notice.clone()
}

pub(super) fn revision(h: &Window) -> u64 {
    h.state().session.as_ref().unwrap().revision()
}

pub(super) fn redo(h: &mut Window) {
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
}

pub(super) fn undo_label(h: &Window) -> Option<String> {
    h.state().session.as_ref().unwrap().undo_label().map(str::to_string)
}

pub(super) fn selected(h: &Window) -> Vec<String> {
    let s = h.state().session.as_ref().unwrap();
    s.view().selection.iter().map(|o| s.doc().uuid(*o).unwrap().to_string()).collect()
}

fn listed(h: &mut Window) -> Vec<(String, String, String)> {
    let all = agent(h, "uml.actor.list", json!({}));
    let word = |a: &Json, key: &str| a[key].as_str().unwrap().to_string();
    let path = |a: &Json| a["path"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join(" › ");
    all["actors"].as_array().unwrap().iter().map(|a| (word(a, "id"), path(a), word(a, "name"))).collect()
}

pub(super) fn read(h: &mut Window, d: &str) -> Vec<Json> {
    agent(h, "diagram.get", json!({ "diagram": d }))["nodes"].as_array().unwrap().clone()
}

pub(super) fn wheel(h: &mut Window, by: egui::Vec2) {
    let at = rect_of(h, "workspace.canvas").center();
    wheel_at(h, at, by);
}

pub(super) fn wheel_at(h: &mut Window, at: egui::Pos2, by: egui::Vec2) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: by,
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run();
}

pub(super) fn in_sight(h: &Window, id: &str) -> bool {
    has_id(h, id) && rect_of(h, "workspace.canvas").expand(0.1).contains_rect(rect_of(h, id))
}

pub(super) fn retype(h: &mut Window, text: &str) {
    key(h, Key::A, Modifiers::COMMAND);
    tap(h, Key::Backspace);
    typed(h, text);
}

#[test]
fn an_actor_dragged_onto_diagrams_is_drawn_on_each() {
    in_both_appearances(|theme| {
        let Actors { mut h, made, member, lending, returns } = actors(theme);
        let of_class = run(&mut h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": made["Loan"], "name": "Of a class" }));
        let one = listed(&mut h);
        let p = palette(theme.is_dark());
        for d in [&lending, &returns, &of_class] {
            open(&mut h, d);
            let to = rect_of(&h, "workspace.canvas").center() + egui::vec2(-90.0, 40.0);
            let from = rect_of(&h, &row(&member)).center();
            drag(&mut h, from, to);
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Place actor")), "{theme:?}");
            let [node] = &read(&mut h, d)[..] else { panic!("one node") };
            assert_eq!((node["element"].as_str(), node["title"].as_str()), (Some(member.as_str()), Some("Member")), "{theme:?}");
            let node = node["id"].as_str().unwrap().to_string();
            let (card, name) = (rect_of(&h, &node_id(&node)), rect_of(&h, &name_id(&node)));
            assert!(card.center().distance(to) < 1.0, "{theme:?}: {card:?} where it was let go, {to:?}");
            assert_eq!((card.width(), card.height()), (ACTOR_SIZE.0 as f32, ACTOR_SIZE.1 as f32), "{theme:?}: the design's size");
            let (head, ink, fill, width) = head(&h, &node);
            assert_eq!((ink, fill, width), (Color32::from(p.text), Color32::from(p.surface), 2.0), "{theme:?}");
            assert_eq!(name_ink(&h, &node), Color32::from(p.text), "{theme:?}");
            assert!((head.width() - 18.0).abs() < 0.1 && head.bottom() < name.top() && card.contains_rect(name), "{theme:?}: {head:?}, {name:?}");
            assert!((head.center().x - name.center().x).abs() < 0.6, "{theme:?}: the name is under the figure");
            assert_eq!(shown(&h, &node), "Member", "{theme:?}");
            assert_eq!(listed(&mut h), one, "{theme:?}: one actor, where it was");
            assert_eq!(ids(&h).iter().filter(|i| **i == row(&member)).count(), 1, "{theme:?}: one row");
            undo(&mut h);
            assert!(read(&mut h, d).is_empty(), "{theme:?}: one undo step");
            redo(&mut h);
            assert_eq!(read(&mut h, d).len(), 1, "{theme:?}");
        }
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
    });
}

#[test]
fn an_agent_adds_and_places_an_actor_in_one_step() {
    let Actors { mut h, made, lending, .. } = actors(ThemeKind::Light);
    let classes = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Classes" });
    let classes = run(&mut h, "diagram.add", classes);
    let place = |d: &str| json!({ "command": "diagram.place", "params": { "diagram": d, "element": "$0.id", "x": 300, "y": 200 } });
    let batch = |h: &mut Window, places: &[Json]| {
        let mut steps = vec![json!({ "command": "uml.actor.add", "params": { "package": made["Services"], "name": "Clerk" } })];
        steps.extend_from_slice(places);
        let answer = archforge_ui_egui::control::answer(h.state_mut(), "engine.batch", &json!({ "label": "Add a clerk", "steps": steps }));
        h.run();
        answer
    };
    let before = rows_now(&h);
    for (places, why) in [(vec![place(&classes)], "does not show an actor"), (vec![place(&lending), place(&lending)], "shows this element already")] {
        let refused = batch(&mut h, &places).unwrap_err();
        assert!(refused.contains(why), "{refused}");
        assert_eq!(rows_now(&h), before, "neither the actor nor a figure");
    }
    batch(&mut h, &[place(&lending)]).unwrap();
    let [node] = &read(&mut h, &lending)[..] else { panic!("one figure") };
    assert_eq!(shown(&h, node["id"].as_str().unwrap()), "Clerk");
    assert!(has_id(&h, &row(node["element"].as_str().unwrap())), "its row in Models");
    undo(&mut h);
    assert_eq!(rows_now(&h), before, "one undo step");
}

#[test]
fn an_actor_dropped_again_is_shown_where_it_is() {
    in_both_appearances(|theme| {
        let (Actors { mut h, member, .. }, [node, _]) = figures(theme);
        for away in [egui::Vec2::ZERO, egui::vec2(0.0, -4000.0), egui::vec2(9000.0, 700.0)] {
            select(&mut h, &[]);
            wheel(&mut h, away);
            assert_eq!(in_sight(&h, &name_id(&node)), away == egui::Vec2::ZERO, "{theme:?}: {away:?}");
            let before = revision(&h);
            let (from, to) = (rect_of(&h, &row(&member)).center(), rect_of(&h, "workspace.canvas").center() + egui::vec2(200.0, 150.0));
            drag(&mut h, from, to);
            h.run_steps(2);
            assert_eq!((notice(&h).as_deref(), revision(&h)), (Some(ALREADY), before), "{theme:?}: {away:?}");
            assert!(painted(&h).iter().any(|t| t == ALREADY), "{theme:?}: said on the canvas");
            assert_eq!(selected(&h), std::slice::from_ref(&member), "{theme:?}: {away:?}");
            assert!(in_sight(&h, &node_id(&node)), "{theme:?}: {away:?}");
        }
    });
}

#[test]
fn a_new_name_shows_wherever_the_actor_does() {
    let (Actors { mut h, member, lending, returns, .. }, nodes) = figures(ThemeKind::Light);
    let by_canvas = |h: &mut Window, name: &str| {
        let at = rect_of(h, &name_id(&nodes[0])).center();
        double_click(h, at);
        retype(h, name);
        tap(h, Key::Enter);
    };
    let by_models = |h: &mut Window, name: &str| {
        select(h, &[&member]);
        press(h, &row(&member));
        tap(h, Key::F2);
        assert!(has_id(h, "workspace.explorer.rename") && !has_id(h, RENAME), "in Models alone");
        retype(h, name);
        tap(h, Key::Enter);
    };
    let by_properties = |h: &mut Window, name: &str| {
        select(h, &[&member]);
        press(h, NAME);
        retype(h, name);
        tap(h, Key::Enter);
    };
    let by_agent = |h: &mut Window, name: &str| _ = agent(h, "uml.actor.rename", json!({ "actor": member, "name": name }));
    let mut last = "Member".to_string();
    type Way<'a> = (&'a str, &'a dyn Fn(&mut Window, &str));
    let ways: [Way; 4] = [("Reader", &by_canvas), ("Borrower", &by_models), ("会員", &by_properties), ("Club member", &by_agent)];
    for (name, way) in ways {
        let at_first = rows_now(&h);
        way(&mut h, name);
        assert_eq!(undo_label(&h).as_deref(), Some("Rename actor"), "{name}");
        for (d, node) in [(&returns, &nodes[1]), (&lending, &nodes[0])] {
            open(&mut h, d);
            assert_eq!(shown(&h, node), name);
        }
        select(&mut h, &[&member]);
        let texts = painted(&h);
        assert!(texts.iter().filter(|t| *t == name).count() >= 3, "{name} on the canvas, in Models and in Properties: {texts:?}");
        assert!(!texts.contains(&last), "{last} is gone: {texts:?}");
        assert!(super::models::search_found(&h, name).iter().any(|(label, _)| label == name), "{name} is found");
        undo(&mut h);
        assert_eq!(rows_now(&h), at_first, "{name}: one undo step");
        redo(&mut h);
        last = name.into();
    }
}

#[test]
fn a_name_typed_below_the_figure_is_refused_there() {
    in_both_appearances(|theme| {
        let (Actors { mut h, made, member, .. }, [node, _]) = figures(theme);
        added(&mut h, &made["Services"], "Notification service of the municipal library");
        for refused in ["", "   ", "Notification service of the municipal library"] {
            let (on, name) = (head(&h, &node).0, rect_of(&h, &name_id(&node)));
            let at = if refused.is_empty() { name.center() } else { on.center() };
            double_click(&mut h, at);
            let field = rect_of(&h, RENAME);
            assert!(field.top() > on.bottom() && field.contains(name.center()), "{theme:?}: {field:?} below {on:?}");
            let before = revision(&h);
            retype(&mut h, refused);
            tap(&mut h, Key::Enter);
            let why = h.state().canvas.rename.as_ref().and_then(|r| r.refused.clone()).unwrap_or_else(|| panic!("{theme:?}: {refused:?} is taken"));
            assert_eq!(revision(&h), before, "{theme:?}");
            assert!(painted(&h).contains(&why) && !cut_short(&h).contains(&why), "{theme:?}: {why} is whole");
            assert!(h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(RENAME))), "{theme:?}: to be corrected");
            tap(&mut h, Key::Escape);
            assert!(!has_id(&h, RENAME), "{theme:?}");
            assert_eq!((shown(&h, &node).as_str(), revision(&h)), ("Member", before), "{theme:?}: the old name");
        }
        let at = rect_of(&h, &name_id(&node)).center();
        double_click(&mut h, at);
        retype(&mut h, "Notification service of the municipal library");
        tap(&mut h, Key::Enter);
        retype(&mut h, "Guest");
        tap(&mut h, Key::Enter);
        assert_eq!((shown(&h, &node).as_str(), listed(&mut h)[0].clone().0), ("Guest", member.clone()), "{theme:?}: corrected");
    });
}

#[test]
fn the_field_of_a_name_goes_with_its_figure() {
    let corner = |x: f32, y: f32| Some(egui::vec2(x, y));
    let drags = [
        (corner(1.0, 1.0), egui::vec2(0.0, 120.0)),
        (corner(0.0, 1.0), egui::vec2(-60.0, 90.0)),
        (corner(1.0, 1.0), egui::vec2(-90.0, 30.0)),
        (corner(1.0, 1.0), egui::vec2(130.0, 0.0)),
        (corner(1.0, 0.0), egui::vec2(20.0, -80.0)),
        (corner(0.0, 0.0), egui::vec2(40.0, 30.0)),
        (None, egui::vec2(70.0, 50.0)),
    ];
    for (name, height) in [("Member", 107), ("Regional Administrator HR", 128), (LONG, 149)] {
        for (zoom, refused) in [(1.0, true), (0.7, false), (1.6, true)] {
            for (corner, by) in drags {
                let how = format!("{name:?} at {zoom}, refused {refused}, {corner:?} dragged by {by:?}");
                let (Actors { mut h, made, member, .. }, [node, _]) = figures(ThemeKind::Light);
                added(&mut h, &made["Services"], "Guest");
                agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
                agent(&mut h, "diagram.resize", json!({ "node": node, "width": 172, "height": height }));
                h.state_mut().canvas.zoom = zoom;
                h.state_mut().canvas.pan = egui::vec2(-300.0, -200.0) * zoom + egui::vec2(180.0, 180.0);
                h.run();
                let on = rect_of(&h, &name_id(&node)).center();
                double_click(&mut h, on);
                if refused {
                    retype(&mut h, "Guest");
                    tap(&mut h, Key::Enter);
                }
                let field = |h: &Window| {
                    assert!(has_id(h, RENAME), "{how}: the field is open");
                    let (field, (head, ..), card) = (rect_of(h, RENAME), head(h, &node), rect_of(h, &node_id(&node)));
                    let feet = head.center().y + 62.0 * head.width() / 18.0;
                    let gap = 12.0 * (card.height() / zoom / 107.0).min(1.0) * zoom;
                    assert!((field.center().x - card.center().x).abs() < 0.6, "{how}: {field:?} in the middle of {card:?}");
                    (field, field.top() + 2.0 * zoom - feet - gap)
                };
                let apart = |a: egui::Rect, b: egui::Rect| a.min.distance(b.min).max(a.max.distance(b.max));
                let (rest, off) = field(&h);
                assert!(off.abs() < 1.0, "{how}: at rest {off} off");
                let card = rect_of(&h, &node_id(&node));
                let from = corner.map_or(head(&h, &node).0.center(), |c| card.min + card.size() * c);
                let steps: Vec<egui::Pos2> = (1..=6).map(|i| from + by * zoom * i as f32 / 6.0).collect();
                let mut last = rest;
                held(&mut h, from, &steps, |h| {
                    let (at, off) = field(h);
                    assert!(off.abs() < 1.0, "{how}: {off} off, {at:?} was {last:?}");
                    last = at;
                });
                assert!(apart(last, rest) > 5.0, "{how}: it went along, {rest:?} to {last:?}");
                let (end, _) = field(&h);
                assert!(apart(end, last) < 0.6, "{how}: let go, it jumps from {last:?} to {end:?}");
            }
        }
    }
}

#[test]
fn a_name_open_when_the_figure_goes_closes() {
    let ways: [fn(&Actors, &str) -> (&'static str, Json); 3] = [
        |_, node| ("diagram.unplace", json!({ "nodes": [node] })),
        |a, _| ("element.remove", json!({ "ids": [a.member] })),
        |a, _| ("diagram.remove", json!({ "diagram": a.lending })),
    ];
    for way in ways {
        let (mut a, [node, _]) = figures(ThemeKind::Light);
        let other = added(&mut a.h, &a.made["Services"], "Courier");
        let beside = place(&mut a.h, &a.lending, &other, 300, 420);
        let at = rect_of(&a.h, &name_id(&node)).center();
        double_click(&mut a.h, at);
        retype(&mut a.h, "Reader");
        let (cmd, p) = way(&a, &node);
        agent(&mut a.h, cmd, p);
        assert!(a.h.state().canvas.rename.is_none() && !has_id(&a.h, RENAME), "{cmd}");
        let before = rows_now(&a.h);
        typed(&mut a.h, "s");
        tap(&mut a.h, Key::Enter);
        a.h.run();
        assert_eq!(rows_now(&a.h), before, "{cmd}: nothing else gets the name");
        if cmd != "diagram.remove" {
            assert_eq!(shown(&a.h, &beside), "Courier", "{cmd}");
        }
    }
}

#[test]
fn a_text_open_when_another_diagram_shows_ends_there() {
    let cases = ["actor", "use case", "class", "note"].into_iter().flat_map(|what| ["tab", "opened", "closed"].map(|way| (what, way)));
    for (what, way, entered) in cases.flat_map(|(what, way)| [true, false].map(|entered| (what, way, entered))) {
        for typed_text in ["Reader", " "] {
            let (Actors { mut h, made, lending, returns, .. }, [figure, _]) = figures(ThemeKind::Light);
            let [here, there] = if what == "class" {
                let mut d = |name: &str| {
                    let p = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": name });
                    run(&mut h, "diagram.add", p)
                };
                [d("One"), d("Two")]
            } else {
                [lending, returns]
            };
            let node = match what {
                "actor" => figure,
                "use case" => {
                    let lend = added_goal(&mut h, &made["Desk"], "Lend a book");
                    place(&mut h, &here, &lend, 560, 200)
                }
                "class" => place(&mut h, &here, &made["Loan"], 300, 200),
                _ => {
                    let p = json!({ "diagram": here, "text": "Asks", "x": 560, "y": 420 });
                    agent(&mut h, "diagram.note", p)["id"].as_str().unwrap().to_string()
                }
            };
            open(&mut h, &there);
            open(&mut h, &here);
            let case = format!("{what}, {way}, entered {entered}, {typed_text:?}");
            let at = rect_of(&h, &node_id(&node)).center();
            if what == "note" {
                double_click(&mut h, at);
            } else {
                click(&mut h, at);
                tap(&mut h, Key::F2);
            }
            let open_now = |h: &Window| h.state().canvas.rename.is_some() || h.state().canvas.note_edit.is_some();
            assert!(open_now(&h), "{case}");
            let before = revision(&h);
            retype(&mut h, typed_text);
            if entered {
                key(&mut h, Key::Enter, if what == "note" { Modifiers::COMMAND } else { Modifiers::NONE });
            }
            match way {
                "tab" => press(&mut h, &format!("workspace.tabs.{there}")),
                "closed" => press(&mut h, &format!("workspace.tabs.{here}.close")),
                _ => open(&mut h, &there),
            }
            h.run_steps(3);
            assert_eq!(h.state().canvas.active, Some(id(&there)), "{case}");
            assert!(!open_now(&h) && !has_id(&h, RENAME) && !has_id(&h, "workspace.canvas.note"), "{case}: closed");
            let refused = typed_text == " ";
            assert_eq!(revision(&h), before + u64::from(!refused), "{case}: {:?}", undo_label(&h));
            assert_eq!(notice(&h).is_some(), refused, "{case}: {:?}", notice(&h));
            let after = rows_now(&h);
            typed(&mut h, "s");
            tap(&mut h, Key::Enter);
            tap(&mut h, Key::Escape);
            assert_eq!(rows_now(&h), after, "{case}: nothing gets what is typed here");
            open(&mut h, &here);
            assert!(!open_now(&h), "{case}: nor opens again");
        }
    }
}

#[test]
fn a_figure_clicked_shows_its_actor_in_properties() {
    in_both_appearances(|theme| {
        let (Actors { mut h, member, lending, .. }, [node, _]) = figures(theme);
        let panel = |h: &Window| -> Vec<String> {
            let left = rect_of(h, NAME).left() - 40.0;
            text_boxes(h).into_iter().filter(|(_, r)| r.left() >= left).map(|(t, _)| t).collect()
        };
        press(&mut h, &row(&member));
        let from_models = panel(&h);
        select(&mut h, &[]);
        let on = head(&h, &node).0.center();
        click(&mut h, on);
        assert_eq!(selected(&h), std::slice::from_ref(&member), "{theme:?}");
        assert_eq!(panel(&h), from_models, "{theme:?}");
        press(&mut h, NAME);
        retype(&mut h, "Reader");
        tap(&mut h, Key::Enter);
        press(&mut h, "workspace.properties.description");
        typed(&mut h, "Borrows books.");
        tap(&mut h, Key::Enter);
        press(&mut h, "workspace.properties.actor.owner");
        let there = rect_of(&h, "workspace.properties.actor.owner.0").center();
        click(&mut h, there);
        let [one] = &listed(&mut h)[..] else { panic!("one actor") };
        assert_eq!((one.0.as_str(), one.2.as_str()), (member.as_str(), "Reader"), "{theme:?}");
        assert_ne!(one.1, "Commerce platform › Services", "{theme:?}: moved");
        assert_eq!(description_now(h.state(), object(doc(&h), &member)), "Borrows books.", "{theme:?}");
        assert_eq!(shown(&h, &node), "Reader", "{theme:?}");
        assert_eq!(read(&mut h, &lending).len(), 1, "{theme:?}: its figure stays");
    });
}

#[test]
fn a_figure_is_moved_and_resized_on_its_own_diagram() {
    in_both_appearances(|theme| {
        let (Actors { mut h, member, lending, returns, .. }, nodes) = figures(theme);
        let (one, other) = (listed(&mut h), read(&mut h, &returns));
        for by_name in [false, true] {
            let from = if by_name { rect_of(&h, &name_id(&nodes[0])).center() } else { head(&h, &nodes[0]).0.center() };
            let before = node_bounds(&h, &nodes[0]);
            drag(&mut h, from, from + egui::vec2(60.0, -30.0));
            let after = node_bounds(&h, &nodes[0]);
            assert_eq!((after.x - before.x, after.y - before.y), (60.0, -30.0), "{theme:?}: by its name: {by_name}");
        }
        assert_eq!(selected(&h), std::slice::from_ref(&member), "{theme:?}");
        let before = node_bounds(&h, &nodes[0]);
        tap(&mut h, Key::ArrowRight);
        assert_eq!(node_bounds(&h, &nodes[0]).x, before.x + 1.0, "{theme:?}: nudged");
        for to in [egui::vec2(330.0, 107.0), egui::vec2(90.0, 420.0), egui::vec2(2.0, 2.0), egui::vec2(300.0, 260.0)] {
            let card = rect_of(&h, &node_id(&nodes[0]));
            let was = node_bounds(&h, &nodes[0]);
            drag(&mut h, card.right_bottom(), card.left_top() + to);
            let card = rect_of(&h, &node_id(&nodes[0]));
            assert!((card.width() - to.x.max(20.0)).abs() < 9.0 && (card.height() - to.y.max(20.0)).abs() < 9.0, "{theme:?}: {card:?} for {to:?}");
            let (head, _, _, width) = head(&h, &nodes[0]);
            let name = rect_of(&h, &name_id(&nodes[0]));
            assert!(head.width() >= 1.5 && width >= 1.0, "{theme:?}: {head:?} for {to:?}");
            assert!(name.top() >= head.bottom() && card.expand(0.6).contains_rect(name) && name.height() > 2.0, "{theme:?}: {name:?} in {card:?}");
            let is = node_bounds(&h, &nodes[0]);
            undo(&mut h);
            assert_eq!(node_bounds(&h, &nodes[0]), was, "{theme:?}: one undo step");
            redo(&mut h);
            assert_eq!(node_bounds(&h, &nodes[0]), is, "{theme:?}");
        }
        assert_eq!((listed(&mut h), read(&mut h, &returns)), (one, other), "{theme:?}: neither the actor nor the other diagram");
        let kept = read(&mut h, &lending);
        assert_eq!(read(&mut reopened(&h), &lending), kept, "{theme:?}: opened again");
    });
}

#[test]
fn a_figure_takes_colours_and_a_width_of_its_own() {
    in_both_appearances(|theme| {
        let (Actors { mut h, member, lending, returns, .. }, nodes) = figures(theme);
        let other = read(&mut h, &returns);
        h.state_mut().state.show_panel(Panel::Appearance);
        select(&mut h, &[&member]);
        let marked = |h: &Window| {
            let tint = Color32::from(palette(theme.is_dark()).accent_tint);
            let on = |i: &usize| filled(h, rect_of(h, &format!("workspace.appearance.border-width.{i}"))) == Some(tint);
            (0..4).filter(on).collect::<Vec<_>>()
        };
        let look = |h: &Window, node: &str| {
            let (_, ink, fill, width) = head(h, node);
            (ink, fill, name_ink(h, node), width)
        };
        let colour = |hex: &str| Color32::from_hex(hex).unwrap();
        let (lines, fill, name) = (colour("#A9D3C2"), colour("#EBF0FE"), colour("#C25E0A"));
        let p = palette(theme.is_dark());
        let (text, surface) = (Color32::from(p.text), Color32::from(p.surface));
        assert_eq!((marked(&h), look(&h, &nodes[0])), (vec![2], (text, surface, text, 2.0)), "{theme:?}: two wide until it is given a width");
        let looks = [(text, fill, text, 2.0), (lines, fill, text, 2.0), (lines, fill, name, 2.0), (lines, fill, name, 3.0)];
        for (swatch, is) in ["fill.2", "border.2", "text.1", "border-width.3"].into_iter().zip(looks) {
            press(&mut h, &format!("workspace.appearance.{swatch}"));
            assert_eq!((notice(&h), look(&h, &nodes[0])), (None, is), "{theme:?}: {swatch}");
        }
        assert_eq!(marked(&h), [3], "{theme:?}");
        assert_eq!(read(&mut h, &returns), other, "{theme:?}: the other diagram stays");
        for was in [looks[2], looks[1], looks[0], (text, surface, text, 2.0)] {
            undo(&mut h);
            assert_eq!(look(&h, &nodes[0]), was, "{theme:?}: undone");
        }
        for is in looks {
            redo(&mut h);
            assert_eq!(look(&h, &nodes[0]), is, "{theme:?}: redone");
        }
        agent(&mut h, "diagram.style", json!({ "ids": [nodes[1]], "fill": "#EBF0FE", "stroke": "#A9D3C2", "text": "#C25E0A", "line": 3 }));
        open(&mut h, &returns);
        assert_eq!(look(&h, &nodes[1]), looks[3], "{theme:?}: by an agent");
        undo(&mut h);
        assert_eq!(look(&h, &nodes[1]), (text, surface, text, 2.0), "{theme:?}: undone in one step");
        redo(&mut h);
        let mut again = reopened(&h);
        for (d, node) in [&lending, &returns].into_iter().zip(&nodes) {
            open(&mut again, d);
            assert_eq!(look(&again, node), looks[3], "{theme:?}: opened again");
        }
    });
}

fn filled(h: &Window, at: egui::Rect) -> Option<Color32> {
    rect_shapes(h)
        .into_iter()
        .find(|(r, fill, _)| r.min.distance(at.min) < 0.5 && r.max.distance(at.max) < 0.5 && fill.a() > 0)
        .map(|(_, fill, _)| fill)
}

#[test]
fn a_long_name_ends_in_an_ellipsis_and_is_read_whole() {
    in_both_appearances(|theme| {
        let Actors { mut h, made, member, lending, .. } = actors(theme);
        let japanese = "図書館の読書会に登録している北地区の子どもたちとその保護者のうち今年の会費をすでに支払った会員とその家族、およびボランティアとして手伝っている高校生".to_string();
        let long = [LONG.to_string(), japanese];
        for (i, name) in long.iter().enumerate() {
            let actor = added(&mut h, &made["Services"], name);
            let node = place(&mut h, &lending, &actor, 200 + 300 * i as i32, 200);
            let (card, at) = (rect_of(&h, &node_id(&node)), rect_of(&h, &name_id(&node)));
            assert!((at.height() - 63.0).abs() < 0.1 && card.expand(0.1).contains_rect(at), "{theme:?}: three lines, {at:?} in {card:?}");
            let (head, ..) = head(&h, &node);
            assert!((head.width() - 18.0).abs() < 0.1, "{theme:?}: the figure keeps its size, {head:?}");
            let drawn = shown(&h, &node);
            let start = drawn.strip_suffix('…').unwrap_or_else(|| panic!("{theme:?}: {drawn} ends in no ellipsis"));
            let bare = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            assert!(bare(name).starts_with(&bare(start)) && bare(start).chars().count() > 15, "{theme:?}: {drawn}");
            assert_eq!(said(&h, &name_id(&node)).map(|s| s.0), Some(name.clone()), "{theme:?}: a screen reader reads it whole");
            let away = empty(&h);
            let mut whole = |at| hovered(&mut h, at).iter().filter(|t| *t == name).count();
            let beside = whole(away);
            assert_eq!([whole(head.center()), whole(at.center())], [beside + 1; 2], "{theme:?}: on the figure and on the name");
        }
        let node = place(&mut h, &lending, &member, 200, 500);
        let on = rect_of(&h, &name_id(&node)).center();
        assert_eq!(hovered(&mut h, on).iter().filter(|t| *t == "Member").count(), 2, "{theme:?}: Models and the figure, no hover");
        h.state_mut().canvas.zoom = 0.3;
        h.run_steps(3);
        let on = rect_of(&h, &name_id(&node)).center();
        assert_eq!(hovered(&mut h, on).iter().filter(|t| *t == "Member").count(), 3, "{theme:?}: from afar the hover says it");
    });
}

const SQUARES: [(&str, &str); 1] = [("cjk", "noto-sans-cjk-sc/NotoSansCJKsc-Regular.otf")];
const OTHERS: [(&str, &str); 4] = [
    ("arabic", "noto-sans-arabic/NotoSansArabic.ttf"),
    ("hebrew", "noto-sans-hebrew/NotoSansHebrew-Regular.ttf"),
    ("thai", "noto-sans-thai/NotoSansThai.ttf"),
    ("hindi", "noto-sans-devanagari/NotoSansDevanagari-Regular.ttf"),
];

fn face(file: &str) -> Result<Vec<u8>, String> {
    let dir = std::env::var_os("CRAFT_FONTS_DIR").ok_or("CRAFT_FONTS_DIR is not set")?;
    let path = std::path::PathBuf::from(dir).join("fonts").join(file);
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}

fn with_faces(h: &mut Window, faces: &[(&str, &str)]) {
    for (key, file) in faces {
        let Ok(face) = face(file) else { continue };
        let family = |family| egui::epaint::text::InsertFontFamily { family, priority: egui::epaint::text::FontPriority::Lowest };
        let families = [egui::FontFamily::Proportional, archforge_shell_api::ux::regular(), archforge_shell_api::ux::semibold()].map(family);
        h.ctx.add_font(egui::epaint::text::FontInsert::new(key, egui::FontData::from_owned(face), families.to_vec()));
        h.run();
    }
}

pub(super) fn with_japanese_and_chinese(h: &mut Window) {
    with_faces(h, &SQUARES);
}

pub(super) fn with_many_scripts(h: &mut Window) {
    with_japanese_and_chinese(h);
    with_faces(h, &OTHERS);
}

pub(super) fn name_lines(h: &Window, node: &str) -> Vec<(String, egui::Rect)> {
    let at = rect_of(h, &name_id(node)).expand(1.0);
    let mut lines: Vec<(String, egui::Rect)> = text_boxes(h).into_iter().filter(|(_, r)| at.contains(r.center())).collect();
    lines.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    lines
}

pub(super) fn wrong_with(name: &str, lines: &[(String, egui::Rect)], card: egui::Rect) -> Option<&'static str> {
    let bare = |text: &str| text.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let said = bare(&lines.iter().map(|(text, _)| text.as_str()).collect::<String>());
    if !said.strip_suffix('…').map_or(bare(name) == said, |start| bare(name).starts_with(start)) {
        return Some("not the name");
    }
    if lines.iter().any(|(text, r)| r.width() <= 0.0 || bare(text).trim_end_matches('…').is_empty()) {
        return Some("a line without a letter");
    }
    let one = |text: &str| archforge_diagram::figure::stick_lines(text.trim_end_matches('…'), 0.0, usize::MAX, |_| 1.0).0.len() == 1;
    let across = |r: &egui::Rect| r.left() > card.left() - 0.5 && r.right() < card.right() + 0.5;
    let down = |r: &egui::Rect| r.top() > card.top() - 0.5 && r.bottom() < card.bottom() + 0.501;
    if !lines.iter().all(|(text, r)| down(r) && (across(r) || one(text))) {
        return Some("out of the node");
    }
    None
}

#[test]
fn appearance_says_whole_what_can_be_selected() {
    let Actors { mut h, lending, .. } = actors(ThemeKind::Light);
    with_japanese_and_chinese(&mut h);
    agent(&mut h, "diagram.style", json!({ "ids": [lending], "routing": "right-angled" }));
    h.state_mut().state.show_panel(Panel::Appearance);
    select(&mut h, &[]);
    let mut cut = Vec::new();
    for language in archforge_ui_egui::i18n::LANGUAGES.iter().map(|l| l.code) {
        h.state_mut().state.language = language.into();
        for width in [280.0, 240.0] {
            h.state_mut().state.panel_width = width;
            h.run_steps(3);
            let [select, around] = ["Select an element or a line on the diagram", "Route around elements"].map(archforge_ui_egui::i18n::tr);
            let shown = painted(&h);
            assert!(shown.contains(&select) && shown.contains(&around), "{language}: {select}, {around} in {shown:?}");
            let short = cut_short(&h);
            cut.extend([select, around].into_iter().filter(|t| short.contains(t)).map(|t| (language, width, t)));
        }
    }
    archforge_ui_egui::i18n::set_language("en");
    assert!(cut.is_empty(), "cut short: {cut:?}");
}

#[test]
fn a_new_figure_keeps_its_size_over_any_name_in_the_real_fonts() {
    let Actors { mut h, made, lending, .. } = actors(ThemeKind::Light);
    with_japanese_and_chinese(&mut h);
    let words = [
        "Member",
        "of",
        "the",
        "Notification",
        "service",
        "WWWWMMMM",
        "illicit",
        "Bibliotheksbenutzungsordnung",
        "Ärztin",
        "read-only",
        "a/b",
        "図書館",
        "会員",
        "サービス",
        "（図書館、北）",
        "회원",
        "Клиент",
        "Γλώσσα",
        "(external)",
        "İSTANBUL",
    ];
    let mut n = super::beside_an_agent::Numbers(1073);
    for i in 0..300 {
        let name = (0..1 + n.under(6)).map(|_| words[n.under(words.len())]).collect::<Vec<_>>().join([" ", "", " "][n.under(3)]);
        let actor = added(&mut h, &made["Services"], &format!("{name} {i}"));
        let node = place(&mut h, &lending, &actor, 200, 200);
        let (drawn, at, card) = (head(&h, &node).0, rect_of(&h, &name_id(&node)), rect_of(&h, &node_id(&node)));
        assert!((drawn.width() - 18.0).abs() < 0.1, "{name} {i}: {drawn:?} over a name of {at:?}");
        assert!(card.expand(0.1).contains_rect(at), "{name} {i}: {at:?} in {card:?}");
        agent(&mut h, "element.remove", json!({ "ids": [actor] }));
    }
}

pub(super) fn hovered(h: &mut Window, at: egui::Pos2) -> Vec<String> {
    h.event(egui::Event::PointerMoved(at));
    (0..90).for_each(|_| h.step());
    let texts = painted(h);
    h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
    h.run();
    texts
}

#[test]
fn a_note_is_linked_to_a_figure() {
    in_both_appearances(|theme| {
        let (Actors { mut h, member, lending, returns, .. }, nodes) = figures(theme);
        assert!(has_id(&h, "workspace.tools.link"), "{theme:?}");
        assert!(archforge_ui_egui::model_menu::sections(h.state()).concat().contains(&"model.link"), "{theme:?}");
        let note = agent(&mut h, "diagram.note", json!({ "diagram": lending, "text": "Asks first", "x": 600, "y": 60 }));
        let note = note["id"].as_str().unwrap().to_string();
        select(&mut h, &[&note]);
        let (handle, on) = (rect_of(&h, "workspace.canvas.adorn.link").center(), head(&h, &nodes[0]).0.center());
        drag(&mut h, handle, on);
        assert_eq!(notice(&h), None, "{theme:?}");
        let edges = |h: &mut Window| agent(h, "diagram.get", json!({ "diagram": lending }))["edges"].as_array().unwrap().clone();
        let [link] = &edges(&mut h)[..] else { panic!("one link") };
        assert_eq!(link["target"].as_str().or(link["source"].as_str()).map(|e| e == nodes[0] || e == note), Some(true), "{theme:?}");
        let before = node_bounds(&h, &nodes[0]);
        drag(&mut h, on, on + egui::vec2(0.0, 160.0));
        assert_eq!(node_bounds(&h, &nodes[0]).y, before.y + 160.0, "{theme:?}: it moves with its link");
        assert_eq!(edges(&mut h).len(), 1, "{theme:?}");
        select(&mut h, &[&member]);
        h.state_mut().canvas.focused = true;
        h.state_mut().explorer.focused = false;
        tap(&mut h, Key::Delete);
        let left = read(&mut h, &lending);
        assert_eq!((left.len(), left[0]["id"].as_str(), edges(&mut h).len()), (1, Some(note.as_str()), 0), "{theme:?}: the note stays");
        assert_eq!((listed(&mut h).len(), read(&mut h, &returns).len()), (1, 1), "{theme:?}: and so do the actor and its other figure");
        undo(&mut h);
        assert_eq!((read(&mut h, &lending).len(), edges(&mut h).len()), (2, 1), "{theme:?}: one undo step");
    });
}

pub(super) fn link_drawn(h: &Window, d: &str, link: &str) -> [egui::Pos2; 2] {
    fn walk(s: &egui::Shape, out: &mut Vec<[egui::Pos2; 2]>) {
        match s {
            egui::Shape::LineSegment { points, stroke } if stroke.width < 1.9 => out.push(*points),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let s = h.state().session.as_ref().unwrap();
    let (store, canvas) = (s.doc(), &h.state().canvas);
    let grid = archforge_shell_api::canvas::grid(store, s.view(), store.by_uuid(id(d)).unwrap());
    let origin = rect_of(h, "workspace.canvas").min + canvas.pan;
    let line = grid.line(store.by_uuid(id(link)).unwrap()).unwrap();
    let ends: [egui::Pos2; 2] = [line[0], line[1]].map(|(x, y)| origin + egui::vec2(x as f32, y as f32) * canvas.zoom);
    let recorded = rect_of(h, &format!("workspace.canvas.edge.{link}")).shrink(6.0);
    let indexed = egui::Rect::from_two_pos(ends[0], ends[1]);
    assert!(recorded.min.distance(indexed.min) < 0.1 && recorded.max.distance(indexed.max) < 0.1, "drawn {recorded:?}, taken at {indexed:?}");
    let (mut dashes, along) = (Vec::new(), ends[1] - ends[0]);
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut dashes));
    let far = |p: &egui::Pos2| (*p - ends[0]).dot(along.normalized());
    let on = |p: &egui::Pos2| (*p - ends[0] - along.normalized() * far(p)).length() < 0.1 && (-0.1..along.length() + 0.1).contains(&far(p));
    let mine: Vec<f32> = dashes.iter().filter(|d| d.iter().all(on)).flatten().map(far).collect();
    let (first, last) = (mine.iter().copied().fold(f32::MAX, f32::min), mine.iter().copied().fold(0.0, f32::max));
    assert!(first < 0.1 && last > along.length() - 4.1, "dashes from {first} to {last} of {}", along.length());
    ends
}

pub(super) fn along(ends: [egui::Pos2; 2], share: f32) -> egui::Pos2 {
    ends[0] + (ends[1] - ends[0]) * share
}

pub(super) fn note(h: &mut Window, d: &str, at: (i32, i32)) -> String {
    agent(h, "diagram.note", json!({ "diagram": d, "text": "Asks first", "x": at.0, "y": at.1 }))["id"].as_str().unwrap().to_string()
}

pub(super) fn linked(h: &mut Window, d: &str, ends: [&str; 2]) -> String {
    agent(h, "diagram.connect", json!({ "diagram": d, "source": ends[0], "target": ends[1] }))["id"].as_str().unwrap().to_string()
}

pub(super) fn lines(h: &mut Window, d: &str) -> Vec<String> {
    let edges = agent(h, "diagram.get", json!({ "diagram": d }))["edges"].as_array().unwrap().clone();
    edges.iter().map(|e| e["id"].as_str().unwrap().to_string()).collect()
}

pub(super) fn empty(h: &Window) -> egui::Pos2 {
    rect_of(h, "workspace.canvas").max - egui::vec2(30.0, 220.0)
}

#[test]
fn a_notes_link_is_taken_all_along_up_to_the_figure() {
    for name in ["Member", "Notification service", LONG] {
        let Actors { mut h, member, lending, .. } = actors(ThemeKind::Light);
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
        let node = place(&mut h, &lending, &member, 300, 200);
        for at in [(600, 60), (474, 200), (420, 220), (310, 20), (300, 600), (20, 210)] {
            let note = note(&mut h, &lending, at);
            let mut drawn = Vec::new();
            for ends in [[&note, &node], [&node, &note]] {
                let link = linked(&mut h, &lending, ends.map(String::as_str));
                h.run();
                let on = link_drawn(&h, &lending, &link);
                let figure = head(&h, &node).0;
                let figure = egui::Rect::from_min_size(figure.min - egui::vec2(13.0, 3.0), egui::vec2(44.0, 74.0));
                let missed: Vec<(f32, Vec<String>)> = (0..=10)
                    .map(|i| 0.02 + 0.096 * i as f32)
                    .filter(|share| !figure.expand(0.5).contains(along(on, *share)))
                    .filter_map(|share| {
                        let away = empty(&h);
                        click(&mut h, away);
                        click(&mut h, along(on, share));
                        (selected(&h) != std::slice::from_ref(&link)).then(|| (share, selected(&h)))
                    })
                    .collect();
                assert_eq!(missed, [], "{name}, a note at {at:?}: the link {link} from {on:?}, the actor {member}");
                tap(&mut h, Key::Delete);
                assert_eq!((lines(&mut h, &lending), read(&mut h, &lending).len()), (vec![], 2), "{name}, {at:?}: the link alone goes");
                drawn.push(on);
            }
            assert_eq!(drawn[0], [drawn[1][1], drawn[1][0]], "{name}, {at:?}: the same line both ways");
            let (head, label) = (head(&h, &node).0.center(), rect_of(&h, &name_id(&node)));
            let end = drawn[0][1];
            if at.1 == 600 {
                assert!((end.y - label.bottom()).abs() < 1.6 && label.expand(1.0).contains(end), "{name}: {end:?} at the name {label:?}");
            } else {
                let gap = super::line_ends::off_the_figure(head, 1.0, end);
                assert!(gap < 0.5, "{name}, {at:?}: {end:?} is {gap} px from the figure of the head at {head:?}");
            }
            agent(&mut h, "diagram.unplace", json!({ "nodes": [note] }));
        }
    }
}

#[test]
fn what_shows_through_a_figures_margin_is_taken_there() {
    let Actors { mut h, made, member, lending, .. } = actors(ThemeKind::Light);
    let librarian = added(&mut h, &made["Services"], "Librarian");
    let under = note(&mut h, &lending, (60, 200));
    let (a, b) = (place(&mut h, &lending, &member, 180, 200), place(&mut h, &lending, &librarian, 280, 200));
    let far = note(&mut h, &lending, (300, 500));
    h.run();
    let (cards, name) = ([&a, &b, &under].map(|n| rect_of(&h, &node_id(n))), rect_of(&h, &name_id(&a)));
    let hand = egui::pos2(cards[0].center().x + 18.0, head(&h, &a).0.center().y + 20.0);
    let end = egui::pos2(name.right() - 2.0, name.center().y);
    let of_note = egui::pos2(cards[2].right() - 10.0, cards[2].center().y);
    assert!(cards[1].contains(hand) && cards[1].contains(end) && cards[0].contains(of_note), "all three under a margin: {cards:?}");
    let on_b = [head(&h, &b).0.center(), rect_of(&h, &name_id(&b)).center(), egui::pos2(cards[1].right() - 5.0, cards[1].center().y)];
    let all = [
        (hand, &a, &member),
        (end, &a, &member),
        (of_note, &under, &under),
        (on_b[0], &b, &librarian),
        (on_b[1], &b, &librarian),
        (on_b[2], &b, &librarian),
    ];
    for (at, node, element) in all {
        let away = empty(&h);
        click(&mut h, away);
        click(&mut h, at);
        assert_eq!(selected(&h), std::slice::from_ref(element), "at {at:?}");
        click(&mut h, away);
        right_click(&mut h, at);
        let menu = h.state().canvas.menu.as_ref().map(|m| m.node.to_string());
        assert_eq!(menu, (node != &under).then(|| node.clone()), "a figure's menu at {at:?}, and none of a note");
        h.state_mut().canvas.menu = None;
        click(&mut h, away);
        let nodes = [&a, &b, &under, &far];
        let before = nodes.map(|n| node_bounds(&h, n));
        drag(&mut h, at, at + egui::vec2(0.0, 40.0));
        let moved = nodes.map(|n| node_bounds(&h, n).y);
        assert_eq!(moved, std::array::from_fn(|i| before[i].y + if nodes[i] == node { 40.0 } else { 0.0 }), "dragged at {at:?}");
        undo(&mut h);
        if node != &under {
            select(&mut h, &[&far]);
            let handle = rect_of(&h, "workspace.canvas.adorn.link").center();
            drag(&mut h, handle, at);
            let [edge] = &agent(&mut h, "diagram.get", json!({ "diagram": lending }))["edges"].as_array().unwrap().clone()[..] else {
                panic!("one link")
            };
            assert!([&edge["source"], &edge["target"]].contains(&&json!(node)), "a link let go at {at:?}: {edge}");
            undo(&mut h);
        }
    }
}

#[test]
fn a_drag_on_a_link_in_a_figures_margin_moves_nothing() {
    let (arms, middle, toward) = (232.0, 237.0, 80.0 / 294.0);
    let at_the_arms = (arms - middle * toward) / (1.0 - toward) - 40.0;
    for (slanted, y) in [(false, at_the_arms), (true, 300.0)] {
        for actor_first in [false, true] {
            let Actors { mut h, member, lending, .. } = actors(ThemeKind::Light);
            agent(&mut h, "diagram.style", json!({ "ids": [lending], "routing": "right-angled" }));
            let node = place(&mut h, &lending, &member, 300, 200);
            let note = agent(&mut h, "diagram.note", json!({ "diagram": lending, "text": "Asks", "x": 600, "y": y, "width": 160, "height": 80 }));
            let note = note["id"].as_str().unwrap().to_string();
            let link = linked(&mut h, &lending, if actor_first { [&node, &note] } else { [&note, &node] });
            h.run();
            let mut ends = link_drawn(&h, &lending, &link);
            ends.sort_by(|a, b| a.x.total_cmp(&b.x));
            assert_eq!((ends[0].y - ends[1].y).abs() > 1.0, slanted, "{ends:?}");
            let card = rect_of(&h, &node_id(&node));
            let before = rows_now(&h);
            for (at, inside) in [(along(ends, 0.15), true), (along(ends, 0.8), false)] {
                assert_eq!(card.contains(at), inside);
                h.state_mut().canvas.notice = None;
                drag(&mut h, at, at + egui::vec2(0.0, 40.0));
                assert_eq!(rows_now(&h), before, "slanted {slanted}, inside {inside}");
                let says = (!slanted).then(|| "A note's link is a straight line and does not bend.".to_string());
                assert_eq!(notice(&h), says, "slanted {slanted}, inside {inside}");
            }
            let beside = along(ends, 0.15) - egui::vec2(0.0, 12.0);
            assert!(card.contains(beside));
            let was = node_bounds(&h, &node).y;
            drag(&mut h, beside, beside + egui::vec2(0.0, 40.0));
            assert_eq!(node_bounds(&h, &node).y, was + 40.0, "beside the link the figure is dragged");
        }
    }
}

#[test]
fn a_notes_link_follows_a_drag_a_resize_and_a_rename() {
    let button = |h: &mut Window, pos, pressed| {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run();
    };
    for actor_first in [false, true] {
        let Actors { mut h, member, lending, .. } = actors(ThemeKind::Light);
        let node = place(&mut h, &lending, &member, 300, 200);
        let note = note(&mut h, &lending, (640, 120));
        let link = linked(&mut h, &lending, if actor_first { [&node, &note] } else { [&note, &node] });
        h.run();
        let edge = format!("workspace.canvas.edge.{link}");
        let grabbed = |h: &mut Window, what: &str, node: &str| {
            let away = empty(h);
            click(h, away);
            if what == "corner" {
                let on = rect_of(h, &node_id(node)).center() - egui::vec2(0.0, 20.0);
                click(h, on);
                rect_of(h, &node_id(node)).right_bottom()
            } else {
                rect_of(h, &node_id(node)).center() - egui::vec2(0.0, 20.0)
            }
        };
        let to = [
            ("move", &node, egui::vec2(20.0, 230.0)),
            ("move", &note, egui::vec2(-300.0, -100.0)),
            ("corner", &node, egui::vec2(180.0, 0.0)),
            ("corner", &node, egui::vec2(-250.0, 160.0)),
            ("corner", &node, egui::vec2(-400.0, -400.0)),
            ("corner", &note, egui::vec2(60.0, 50.0)),
        ];
        for (what, node_of, by) in to {
            let from = grabbed(&mut h, what, node_of);
            let before = rect_of(&h, &edge);
            h.event(egui::Event::PointerMoved(from));
            button(&mut h, from, true);
            h.event(egui::Event::PointerMoved(from + by));
            h.run();
            let held = rect_of(&h, &edge);
            assert!(held.min.distance(before.min) > 2.0 || held.max.distance(before.max) > 2.0, "{what} by {by:?}: the link follows: {held:?}");
            button(&mut h, from + by, false);
            let ends = link_drawn(&h, &lending, &link);
            let let_go = rect_of(&h, &edge);
            assert!(held.min.distance(let_go.min) < 1.1 && held.max.distance(let_go.max) < 1.1, "{what} by {by:?}: {held:?} jumps to {let_go:?}");
            for share in [0.03, 0.5, 0.97] {
                let away = empty(&h);
                click(&mut h, away);
                click(&mut h, along(ends, share));
                assert_eq!(selected(&h), std::slice::from_ref(&link), "{what} by {by:?} at {share}");
            }
            let on = head(&h, &node).0.center();
            click(&mut h, on);
            assert_eq!(selected(&h), std::slice::from_ref(&member), "{what} by {by:?}: the figure is taken as before");
            if what == "corner" {
                undo(&mut h);
            }
        }
        let (x, y) = (node_bounds(&h, &node).x as i32, node_bounds(&h, &node).y as i32);
        let is = node_bounds(&h, &note);
        agent(&mut h, "diagram.move", json!({ "nodes": [note], "dx": f64::from(x) - is.x, "dy": f64::from(y) + 260.0 - is.y }));
        h.run();
        let named = |h: &Window| (link_drawn(h, &lending, &link), rect_of(h, &name_id(&node)));
        let was = named(&h);
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": LONG }));
        h.run();
        let is = named(&h);
        assert!(is.1.height() > was.1.height() + 10.0 && is.0 != was.0, "{was:?} {is:?}");
        undo(&mut h);
        assert_eq!(named(&h), was, "taken back");
        redo(&mut h);
        assert_eq!(named(&h), is, "brought back");
    }
}

const WORDS: [&str; 26] = [
    "Member",
    "Loans",
    "Operator",
    "Desk",
    "Notification",
    "Coordinator",
    "service",
    "External",
    "system",
    "Library",
    "of",
    "the",
    "Reading",
    "club",
    "Payment",
    "Provider",
    "Customer",
    "Bank",
    "Clerk",
    "Regional",
    "Administrator",
    "Warehouse",
    "Admin",
    "HR",
    "Audit",
    "and",
];

fn ordinary_names(count: usize) -> Vec<String> {
    let mut n = super::beside_an_agent::Numbers(1073);
    (0..count).map(|_| (0..2 + n.under(5)).map(|_| WORDS[n.under(WORDS.len())]).collect::<Vec<_>>().join(" ")).collect()
}

#[test]
fn a_figure_is_drawn_where_it_is_reckoned_to_stand() {
    let Actors { mut h, member, lending, .. } = actors(ThemeKind::Light);
    with_japanese_and_chinese(&mut h);
    let node = place(&mut h, &lending, &member, 300, 100);
    let sizes = [(172, 107), (172, 149), (20, 20), (400, 300), (60, 200), (400, 40), (30, 90)];
    let names = [
        "I",
        "Memher",
        "Notification service",
        "Notification Coordinator",
        "Regional Administrator HR",
        "a b c d e f g h i j k l m n o p q r s t u v w x y z a b c d e f g h i",
        "A          B",
        "Member-of-the-reading-club",
        "Bibliotheksbenutzungsordnungsbeauftragter",
        "図書館の会員図書館の会員図書館",
        "Клиент северного района",
        "The reader’s “own” desk – for €5…",
        "AVAVAV To. LTA Yo, VAVA",
        LONG,
        "HR Verträge Warehouse",
        "in provider External Regional System Library",
        "Μέλος της λέσχης ανάγνωσης",
        "Μέλος λέσχης αγορών",
    ];
    let all = names.iter().flat_map(|name| sizes.map(|size| (name.to_string(), size, vec![1.0_f32, 0.7])));
    let ordinary = ordinary_names(300).into_iter().enumerate().map(|(i, name)| (name, [(172, 149), (172, 107), (120, 149)][i % 3], vec![1.0]));
    let mut wrong = Vec::new();
    for (name, (width, height), zooms) in all.chain(ordinary) {
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
        agent(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": height }));
        for zoom in zooms {
            h.state_mut().canvas.zoom = zoom;
            h.run();
            let s = h.state().session.as_ref().unwrap();
            let (d, n) = (s.doc().by_uuid(id(&lending)).unwrap(), s.doc().by_uuid(id(&node)).unwrap());
            let grid = archforge_shell_api::canvas::grid(s.doc(), s.view(), d);
            let (at, outline) = (grid.rect(n).unwrap(), grid.outline(n).unwrap());
            let card = rect_of(&h, &node_id(&node));
            let on_screen = |r: &archforge_diagram::Rect| {
                let min = card.min + egui::vec2((r.x - at.x) as f32, (r.y - at.y) as f32) * zoom;
                egui::Rect::from_min_size(min, egui::vec2(r.width as f32, r.height as f32) * zoom)
            };
            let (body, boxes) = (on_screen(&outline.body), outline.name.iter().map(on_screen).collect::<Vec<_>>());
            let lines = name_lines(&h, &node);
            let head = head(&h, &node).0;
            let off = (head.center() - egui::pos2(body.center().x, body.top() + body.height() * 12.0 / 74.0)).length();
            let half = 0.5 * zoom + 0.5;
            let within = |inner: egui::Rangef, outer: egui::Rangef| inner.min > outer.min - half && inner.max < outer.max + half;
            let one = |text: &str| text.trim_end_matches('…').chars().count() == 1;
            let stand = lines.iter().zip(&boxes).all(|((text, line), of)| {
                let middle = (line.center().x - of.center().x).abs() < half;
                middle && of.y_range().contains(line.center().y) && (one(text) || within(line.x_range(), card.x_range()))
            });
            let boxed = [body].iter().chain(&boxes).all(|r| card.expand(half).contains_rect(*r));
            if off > half || !(1..=boxes.len()).contains(&lines.len()) || !stand || !boxed {
                wrong.push(format!("{name} in {width} by {height} at {zoom}: head off {off}, {lines:?} in {boxes:?}, {body:?} in {card:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

const SCRIPTS: [&str; 34] = [
    "مدير",
    "النظام",
    "المكتبة",
    "الْعَرَبِيَّة",
    "מנהל",
    "מערכת",
    "הספרייה",
    "ผู้ดูแลระบบห้องสมุด",
    "ग्राहक",
    "प्रबंधक",
    "か\u{3099}か\u{3099}",
    "図書館の会員、",
    "担当者",
    "客户服务经理",
    "Notification",
    "Coordinator",
    "of",
    "l’accueil",
    "q\u{301}ΑΒΓΔ",
    "βιβλιοθήκης",
    "Клиент",
    "E*E*E*E*E*",
    "–>–>–>",
    "To.LTAYoVAVA",
    "(R&D)",
    "a/b_c",
    "read-only",
    "🙂",
    "🇩🇪",
    "👍🏽",
    "관리자",
    "Quản",
    "Bibliotheksbenutzungsordnung",
    "﷽",
];

type Rounds = (u64, u64, usize);

pub(super) fn names_at_random_in(
    h: &mut Window,
    node: &str,
    (first, rounds, zooms): Rounds,
    rename: &dyn Fn(&mut Window, &str),
    also: &dyn Fn(&Window) -> Option<&'static str>,
) {
    let mut faults = 0;
    for seed in first..first + rounds {
        let _again = super::beside_an_agent::Seed(seed);
        let mut n = super::beside_an_agent::Numbers(seed);
        let words = 1 + n.under(6);
        let name = (0..words).map(|_| SCRIPTS[n.under(SCRIPTS.len())]).collect::<Vec<_>>().join([" ", "", "   "][n.under(3)]);
        let name = name.chars().take(128).collect::<String>().trim_end().to_string();
        let whole = |i: usize| i as f64;
        let widths = [172.0, 15.0 * whole(2 + n.under(20)), 15.3 * whole(4 + n.under(12)), whole(20 + n.under(380))];
        let width = widths[n.under(4)];
        let height = [107, 128, 149, 20 + n.under(280)][n.under(4)];
        rename(h, &name);
        agent(h, "diagram.resize", json!({ "node": node, "width": width, "height": height }));
        let mut at = vec![(1.0, egui::Vec2::ZERO)];
        let room = rect_of(h, "workspace.canvas").size() - egui::vec2(120.0, 120.0);
        let most = (room / egui::vec2(width as f32, height as f32)).min_elem().clamp(0.31, 3.0);
        at.extend((0..zooms).map(|_| {
            let zoom = 0.3 + (most - 0.3) * n.under(1000) as f32 / 1000.0;
            let aside = room - egui::vec2(width as f32, height as f32) * zoom;
            (zoom, aside * egui::vec2(n.under(1000) as f32, n.under(1000) as f32) / 1000.0)
        }));
        let mut said: Option<Vec<String>> = None;
        let mut check = |h: &Window, how: String| {
            let lines = name_lines(h, node);
            let texts: Vec<String> = lines.iter().map(|(text, _)| text.clone()).collect();
            let why = wrong_with(&name, &lines, rect_of(h, &node_id(node))).or_else(|| also(h));
            let why = why.or_else(|| said.as_ref().is_some_and(|said| *said != texts).then_some("on other lines"));
            if let Some(why) = why {
                println!("FAULT {why}: {name:?} in {width} by {height} {how}, again with LONG_SEED={seed} LONG_ROUNDS=1: {texts:?}, first {said:?}");
                faults += 1;
            }
            said.get_or_insert(texts);
        };
        for (zoom, pan) in at {
            h.state_mut().canvas.zoom = zoom;
            h.state_mut().canvas.pan = egui::vec2(-300.0, -200.0) * zoom + pan;
            h.run();
            check(h, format!("at {zoom}, moved by {pan:?}"));
        }
        if zooms > 0 {
            let from = rect_of(h, &name_id(node)).center();
            let to = from + egui::vec2(3.0 + n.under(200) as f32, 3.0 + n.under(100) as f32) / 3.0;
            held(h, from, &[to], |h| check(h, format!("dragged to {to:?} at {}", h.state().canvas.zoom)));
            undo(h);
        }
    }
    assert_eq!(faults, 0, "FAULTS {faults}, each on a line of its own");
}

fn names_at_random(first: u64, rounds: u64, zooms: usize) {
    let (Actors { mut h, member, .. }, [node, _]) = figures(ThemeKind::Light);
    with_many_scripts(&mut h);
    h.state_mut().canvas.minimap_open = false;
    let rename = |h: &mut Window, name: &str| _ = agent(h, "uml.actor.rename", json!({ "actor": member, "name": name }));
    names_at_random_in(&mut h, &node, (first, rounds, zooms), &rename, &|_| None);
}

pub(super) fn held(h: &mut Window, from: egui::Pos2, to: &[egui::Pos2], mut look: impl FnMut(&Window)) {
    let button = |h: &mut Window, pos, pressed| {
        h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run();
    };
    h.event(egui::Event::PointerMoved(from));
    button(h, from, true);
    for at in to {
        h.event(egui::Event::PointerMoved(*at));
        h.run();
        look(h);
    }
    button(h, *to.last().unwrap_or(&from), false);
}

#[test]
fn a_name_in_any_script_is_drawn_as_it_is_written() {
    names_at_random(1073, 1200, 0);
    names_at_random(5073, 300, 3);
}

#[test]
#[ignore = "a long run"]
fn long_run_names_in_any_script() {
    let missing: Vec<String> = SQUARES.iter().chain(&OTHERS).filter_map(|(_, file)| face(file).err()).collect();
    assert!(missing.is_empty(), "no fonts to draw the names in, {missing:?}: CRAFT_FONTS_DIR names a checkout of craft-fonts");
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    names_at_random(given("LONG_SEED").unwrap_or(1073), given("LONG_ROUNDS").unwrap_or(20_000), 5);
}

#[test]
fn a_name_that_just_fits_stays_on_its_lines() {
    let (Actors { mut h, member, lending, .. }, [node, _]) = figures(ThemeKind::Light);
    with_many_scripts(&mut h);
    h.state_mut().canvas.minimap_open = false;
    let below = note(&mut h, &lending, (300, 520));
    let link = linked(&mut h, &lending, [&below, &node]);
    let edge = format!("workspace.canvas.edge.{link}");
    for name in ["図書館の会員サービス担当者", "客户服务经理和仓库管理员"] {
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
        for width in [76.5_f64, 90.0, 105.0, 107.1, 120.0, 122.4, 150.0, 153.0, 180.0, 119.992_187_5] {
            agent(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": 149 }));
            h.state_mut().canvas.zoom = 1.0;
            h.state_mut().canvas.pan = egui::vec2(-260.0, -160.0);
            h.run();
            let said = |h: &Window| name_lines(h, &node).into_iter().map(|(text, _)| text).collect::<Vec<_>>();
            let first = said(&h);
            let on = rect_of(&h, &node_id(&node)).center() + egui::vec2(-37.0, 21.0);
            h.event(egui::Event::PointerMoved(on));
            for step in 0..40 {
                h.event(egui::Event::Zoom(if step < 14 { 0.97 } else { 1.03 }));
                h.run();
                assert_eq!(said(&h), first, "{name} in {width} at {}", h.state().canvas.zoom);
            }
            for zoom in if (width * 64.0).fract() == 0.5 { Vec::new() } else { vec![1.0, 0.64, 1.3] } {
                h.state_mut().canvas.zoom = zoom;
                h.state_mut().canvas.pan = egui::vec2(-260.0, -160.0) * zoom;
                h.run();
                let card = rect_of(&h, &node_id(&node));
                let stands = |h: &Window| {
                    let (name, card) = (rect_of(h, &name_id(&node)), rect_of(h, &node_id(&node)));
                    (name.size(), name.center() - card.center())
                };
                let before = stands(&h);
                let from = head(&h, &node).0.center();
                let by: Vec<egui::Pos2> = (1..=12).map(|i| from + egui::vec2(4.7, 2.3) * i as f32).collect();
                let mut line = egui::Rect::NOTHING;
                held(&mut h, from, &by, |h| {
                    assert_eq!(said(h), first, "{name} in {width}, dragged at {zoom}");
                    let now = stands(h);
                    assert!((now.0 - before.0).length() < 0.1 && (now.1 - before.1).length() < 0.1, "{name} in {width}: {now:?}, was {before:?}");
                    line = rect_of(h, &edge);
                });
                let let_go = rect_of(&h, &edge);
                let still = line.min.distance(let_go.min) < 1.1 && line.max.distance(let_go.max) < 1.1;
                assert!(still, "{name} in {width}, the link of the figure dragged at {zoom}: {line:?} jumps to {let_go:?}");
                undo(&mut h);
                let on = head(&h, &node).0.center();
                click(&mut h, on);
                let corner = card.right_bottom();
                let by: Vec<egui::Pos2> = (1..=6).map(|i| corner + egui::vec2(0.0, 3.1) * i as f32).collect();
                held(&mut h, corner, &by, |h| assert_eq!(said(h), first, "{name} in {width}, its lower edge dragged at {zoom}"));
                assert_eq!(said(&h), first, "{name} in {width}, let go at {zoom}");
                undo(&mut h);
            }
        }
    }
}

#[test]
fn the_letters_of_a_name_come_before_another_figures_empty_room() {
    for (name, later, by) in [
        ("Notification Coordinator", "HR", (125, 0)),
        ("Notification Coordinator HR", "HR", (110, 0)),
        (LONG, "HR", (125, 0)),
        ("HR", "Notification Coordinator", (40, -21)),
        (LONG, "Regional Administrator HR", (70, 21)),
    ] {
        let Actors { mut h, made, member, lending, .. } = actors(ThemeKind::Light);
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
        let other = added(&mut h, &made["Services"], later);
        let (a, b) = (place(&mut h, &lending, &member, 180, 200), place(&mut h, &lending, &other, 180 + by.0, 200 + by.1));
        let far = note(&mut h, &lending, (300, 520));
        h.run();
        let (own, over) = (name_lines(&h, &a), rect_of(&h, &node_id(&b)));
        let zoom = h.state().canvas.zoom;
        let drawn = figure_box(&h, &lending, &b).expand(2.0 * zoom);
        let label = rect_of(&h, &name_id(&b));
        let words = text_boxes(&h).into_iter().filter(|(text, r)| later.contains(text.as_str()) && label.expand(1.0).contains_rect(*r));
        let words: Vec<egui::Rect> = words.map(|(_, r)| r.expand(1.0)).collect();
        assert!(!words.is_empty());
        let on_b = |at: egui::Pos2| drawn.contains(at) || words.iter().any(|r| r.contains(at));
        let own: Vec<_> = own.into_iter().filter(|(text, _)| name.contains(text.trim_end_matches('…')) && !later.contains(text.as_str())).collect();
        let mut tried: Vec<egui::Pos2> = Vec::new();
        for (_, line) in &own {
            let along = (0..).map(|i| line.left() + 2.0 + 5.0 * i as f32).take_while(|x| *x < line.right() - 1.0);
            tried.extend(along.map(|x| egui::pos2(x, line.center().y)).filter(|at| over.contains(*at) && !on_b(*at)));
        }
        assert!(tried.len() > 1, "{name:?} under {later:?}: {tried:?} of {own:?} under {over:?}");
        let (first, last) = (tried[0], tried[tried.len() - 1]);
        for at in tried {
            let away = empty(&h);
            click(&mut h, away);
            click(&mut h, at);
            assert_eq!(selected(&h), std::slice::from_ref(&member), "{name:?} under {later:?}: a click at {at:?}");
        }
        for at in [first, last] {
            let away = empty(&h);
            click(&mut h, away);
            right_click(&mut h, at);
            assert_eq!(h.state().canvas.menu.as_ref().map(|m| m.node.to_string()), Some(a.clone()), "{name:?} under {later:?}: the menu at {at:?}");
            h.state_mut().canvas.menu = None;
            click(&mut h, away);
            double_click(&mut h, at);
            assert_eq!(h.state().canvas.rename.as_ref().map(|r| r.node.to_string()), Some(a.clone()), "{name:?} under {later:?}: renamed at {at:?}");
            tap(&mut h, Key::Escape);
            let before = [&a, &b].map(|n| node_bounds(&h, n).y);
            drag(&mut h, at, at + egui::vec2(0.0, 40.0));
            assert_eq!([&a, &b].map(|n| node_bounds(&h, n).y), [before[0] + 40.0, before[1]], "{name:?} under {later:?}: dragged at {at:?}");
            undo(&mut h);
            select(&mut h, &[&far]);
            let handle = rect_of(&h, "workspace.canvas.adorn.link").center();
            drag(&mut h, handle, at);
            let edge = &agent(&mut h, "diagram.get", json!({ "diagram": lending }))["edges"][0];
            assert!([&edge["source"], &edge["target"]].contains(&&json!(a)), "{name:?} under {later:?}: a link let go at {at:?}: {edge}");
            undo(&mut h);
            let away = empty(&h);
            let whole = |h: &mut Window, at| hovered(h, at).iter().filter(|t| *t == name).count();
            let beside = whole(&mut h, away);
            assert_eq!(whole(&mut h, at), beside + usize::from(name == LONG), "{name:?} under {later:?}: the pointer at {at:?}");
        }
        let bounds = node_bounds(&h, &a);
        let cover = note(&mut h, &lending, (bounds.x as i32, bounds.y as i32));
        agent(&mut h, "diagram.resize", json!({ "node": cover, "width": 400, "height": 200 }));
        h.run();
        let away = empty(&h);
        click(&mut h, away);
        click(&mut h, last);
        assert_eq!(selected(&h), std::slice::from_ref(&cover), "{name:?}: the note over the letters");
    }
}

#[test]
fn what_hides_letters_takes_the_pointer_there() {
    let Actors { mut h, made, member, lending, .. } = actors(ThemeKind::Light);
    agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": "Notification Manager" }));
    let other = added(&mut h, &made["Services"], "Υπεύθυνος δανεισμού");
    let under = place(&mut h, &lending, &member, 200, 200);
    let cover = note(&mut h, &lending, (200, 200));
    agent(&mut h, "diagram.resize", json!({ "node": cover, "width": 172, "height": 140 }));
    let over = place(&mut h, &lending, &other, 200, 180);
    h.run();
    let s = h.state().session.as_ref().unwrap();
    let grid = archforge_shell_api::canvas::grid(s.doc(), s.view(), s.doc().by_uuid(id(&lending)).unwrap());
    let reckoned = &grid.outline(s.doc().by_uuid(id(&over)).unwrap()).unwrap().name;
    assert!(reckoned.len() > 1, "reckoned on several lines: {reckoned:?}");
    assert_eq!(name_lines(&h, &over).len(), 1, "drawn on one");
    let letters: Vec<egui::Rect> =
        name_lines(&h, &under).into_iter().filter(|(text, _)| "Notification Manager".contains(text.as_str())).map(|(_, r)| r).collect();
    let words = name_lines(&h, &over).into_iter().find(|(text, _)| text == "Υπεύθυνος δανεισμού").unwrap().1;
    let at = letters.iter().map(|r| r.center()).find(|at| !words.expand(1.0).contains(*at)).unwrap();
    click(&mut h, at);
    assert_eq!(selected(&h), std::slice::from_ref(&cover), "the note between them at {at:?}, letters {letters:?}, words {words:?}");

    agent(&mut h, "diagram.unplace", json!({ "nodes": [cover] }));
    agent(&mut h, "diagram.move", json!({ "nodes": [over], "dx": 0, "dy": 60 }));
    h.run();
    let body = figure_box(&h, &lending, &over);
    let at = letters.iter().map(|r| r.center()).find(|at| body.contains(*at)).unwrap();
    let away = empty(&h);
    click(&mut h, away);
    click(&mut h, at);
    assert_eq!(selected(&h), std::slice::from_ref(&other), "the later figure over the letters");
    tap(&mut h, Key::F2);
    assert!(has_id(&h, RENAME));
    drag(&mut h, at, at + egui::vec2(0.0, 50.0));
    let y = |h: &Window, n: &String| node_bounds(h, n).y;
    assert_eq!((y(&h, &under), y(&h, &over) > 270.0), (200.0, true), "the figure whose name is typed is the one that is dragged");
}

fn figure_box(h: &Window, d: &str, node: &str) -> egui::Rect {
    let s = h.state().session.as_ref().unwrap();
    let grid = archforge_shell_api::canvas::grid(s.doc(), s.view(), s.doc().by_uuid(id(d)).unwrap());
    let n = s.doc().by_uuid(id(node)).unwrap();
    let (at, body, zoom) = (grid.rect(n).unwrap(), grid.outline(n).unwrap().body, h.state().canvas.zoom);
    let min = rect_of(h, &node_id(node)).min + egui::vec2((body.x - at.x) as f32, (body.y - at.y) as f32) * zoom;
    egui::Rect::from_min_size(min, egui::vec2(body.width as f32, body.height as f32) * zoom)
}

#[test]
fn a_name_breaks_where_it_is_written_to() {
    let (Actors { mut h, member, .. }, [node, _]) = figures(ThemeKind::Light);
    with_many_scripts(&mut h);
    for (name, width, said) in [
        ("أمين المكتبة العامة", 90, vec!["أمين المكتبة", "العامة"]),
        ("מנהל הספרייה הציבורית", 100, vec!["מנהל הספרייה", "הציבורית"]),
        ("مدير النظام", 172, vec!["مدير النظام"]),
        ("Member of the مكتبة العامة", 172, vec!["Member of the مكتبة", "العامة"]),
        ("ผู้ดูแลระบบห้องสมุด", 60, vec!["ผู้ดูแลระบ", "บห้องสมุ", "ด"]),
        ("ग्राहक सेवा प्रबंधक", 60, vec!["ग्राहक सेवा", "प्रबंधक"]),
        ("か\u{3099}か\u{3099}か\u{3099}", 40, vec!["か\u{3099}か\u{3099}", "か\u{3099}"]),
        ("q\u{301}ΑΒΓ", 24, vec!["q\u{301}ΑΒ", "Γ"]),
        ("顧客、サービス担当者", 100, vec!["顧客、サービ", "ス担当者"]),
        ("Bibliotheksbenutzungsordnungsbeauftragter", 172, vec!["Bibliotheksbenutzungso", "rdnungsbeauftragter"]),
        ("Member-of-the-reading-club", 172, vec!["Member-of-the-", "reading-club"]),
        ("Member Payment", 64, vec!["Member", "Payment"]),
        ("Notification Coordinator", 172, vec!["Notification Coordinator"]),
        ("The reader’s “own” desk", 172, vec!["The reader’s “own”", "desk"]),
        ("AVAVAV To. LTA Yo, VAVA", 172, vec!["AVAVAV To. LTA Yo,", "VAVA"]),
    ] {
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
        agent(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": 149 }));
        for zoom in [1.0, 0.6, 1.7] {
            h.state_mut().canvas.zoom = zoom;
            h.run();
            let lines: Vec<String> = name_lines(&h, &node).into_iter().map(|(text, _)| text).collect();
            assert_eq!(lines, said, "{name} in {width} at {zoom}");
        }
        assert_eq!(archforge_ui_egui::testing::said(&h, &name_id(&node)).map(|s| s.0), Some(name.to_string()), "a screen reader reads it whole");
    }
}

#[test]
fn a_name_is_drawn_right_at_every_width() {
    let (Actors { mut h, member, .. }, [node, _]) = figures(ThemeKind::Light);
    with_many_scripts(&mut h);
    let mut wrong = Vec::new();
    for name in ["Member Payment", "Regional Administrator HR", "مدير المكتبة العامة", "図書館の会員サービス", "Rechnungsprüfungsstelle Nord"]
    {
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
        for width in 20..=400 {
            agent(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": 149 }));
            h.state_mut().canvas.zoom = 1.0;
            h.run();
            let lines = name_lines(&h, &node);
            if let Some(why) = wrong_with(name, &lines, rect_of(&h, &node_id(&node))) {
                wrong.push(format!("{why}: {name:?} in {width}: {lines:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn the_room_beside_a_name_is_not_the_figures() {
    for (name, height) in [
        ("HR", 107),
        ("Notification Coordinator", 128),
        ("Notification Manager", 128),
        ("Regional Administrator HR", 128),
        ("The reader's \"own\" desk of", 128),
        ("Administrator of the Library and the Warehouse Customer Desk", 107),
    ] {
        let Actors { mut h, member, lending, .. } = actors(ThemeKind::Light);
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": name }));
        let under = note(&mut h, &lending, (300, 200));
        agent(&mut h, "diagram.resize", json!({ "node": under, "width": 172, "height": 180 }));
        let figure = place(&mut h, &lending, &member, 300, 200);
        agent(&mut h, "diagram.resize", json!({ "node": figure, "width": 172, "height": height }));
        h.run();
        let card = rect_of(&h, &node_id(&figure));
        let label = rect_of(&h, &name_id(&figure));
        let lines: Vec<egui::Rect> =
            text_boxes(&h).into_iter().map(|(_, r)| r).filter(|r| r.width() > 0.0 && label.expand(1.0).contains(r.center())).collect();
        assert!(!lines.is_empty(), "{name}");
        for line in &lines {
            for (x, by) in [(line.left(), -6.0), (line.right(), 6.0)] {
                let at = egui::pos2(x + by, line.center().y);
                if card.shrink(1.0).contains(at) {
                    let away = empty(&h);
                    click(&mut h, away);
                    click(&mut h, at);
                    assert_eq!(selected(&h), std::slice::from_ref(&under), "{name}: at {at:?} beside {line:?}");
                }
                let on = egui::pos2(x - by, line.center().y);
                click(&mut h, on);
                assert_eq!(selected(&h), std::slice::from_ref(&member), "{name}: at {on:?} on {line:?}");
            }
        }
        let zoom = h.state().canvas.zoom;
        let aside = note(&mut h, &lending, (640, 400));
        let link = linked(&mut h, &lending, [&aside, &figure]);
        for (dx, dy) in [(0, 20), (0, -60), (0, -120), (-120, 60), (-560, 0), (-560, -60), (-500, 40)] {
            agent(&mut h, "diagram.move", json!({ "nodes": [aside], "dx": dx, "dy": dy }));
            h.run();
            let end = link_drawn(&h, &lending, &link)[1];
            let label = rect_of(&h, &name_id(&figure));
            let near = lines.iter().map(|l| l.distance_to_pos(end)).fold(f32::MAX, f32::min);
            assert!(end.y < label.top() || near < 5.0 * zoom, "{name}, a note moved by {dx}, {dy}: {end:?} is {near} from {lines:?}");
            undo(&mut h);
        }
    }
}

pub(super) fn asked(h: &Window) -> (String, Vec<String>, bool) {
    let lines = painted(h).into_iter().filter(|t| t.contains("disappear")).collect();
    (delete_title(h), lines, has_id(h, "workspace.explorer.delete.unplace"))
}

#[test]
fn deleting_an_actor_on_diagrams_asks_first() {
    in_both_appearances(|theme| {
        let (Actors { mut h, member, .. }, nodes) = figures(theme);
        let by_menu = |h: &mut Window| {
            let at = head(h, &nodes[0]).0.center();
            right_click(h, at);
            for (key, label) in
                [("open", "Open in Models"), ("generate", "Generate…"), ("remove", "Remove from this diagram"), ("delete", "Delete from the model…")]
            {
                assert_eq!(said(h, &format!("workspace.canvas.menu.{key}")).map(|s| (s.0, s.1)), Some((label.into(), false)), "{theme:?}");
            }
            assert_eq!(ids(h).iter().filter(|i| i.starts_with("workspace.canvas.menu.")).count(), 4, "{theme:?}: no row of a class's own");
            press(h, "workspace.canvas.menu.delete");
        };
        let by_keys = |h: &mut Window| {
            let at = head(h, &nodes[0]).0.center();
            click(h, at);
            key(h, Key::Delete, Modifiers::SHIFT);
        };
        let by_models = |h: &mut Window| delete_in_models(h, id(&member));
        let by_row = |h: &mut Window| {
            let at = rect_of(h, &row(&member)).center();
            right_click(h, at);
            press(h, "workspace.explorer.contextMenu.delete");
        };
        let before = rows_now(&h);
        let ways: [(&dyn Fn(&mut Window), bool); 4] = [(&by_menu, true), (&by_keys, true), (&by_models, false), (&by_row, false)];
        for (i, (way, from_canvas)) in ways.into_iter().enumerate() {
            way(&mut h);
            let says = vec!["It disappears from 2 diagrams.".to_string()];
            assert_eq!(asked(&h), ("Delete Member from the model?".into(), says, from_canvas), "{theme:?}: way {i}");
            press(&mut h, "workspace.explorer.delete.cancel");
            assert_eq!(rows_now(&h), before, "{theme:?}: way {i} called off");
            way(&mut h);
            press(&mut h, "workspace.explorer.delete.confirm");
            assert!(listed(&mut h).is_empty() && node_ids(&h).is_empty() && !has_id(&h, &row(&member)), "{theme:?}: way {i}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}: way {i} taken back in one step");
        }
    });
}

#[test]
fn several_figures_go_in_one_step() {
    let (Actors { mut h, made, member, lending, .. }, _) = figures(ThemeKind::Light);
    let courier = added(&mut h, &made["Services"], "Courier");
    place(&mut h, &lending, &courier, 600, 200);
    let note = agent(&mut h, "diagram.note", json!({ "diagram": lending, "text": "Ask", "x": 300, "y": 500 }))["id"].as_str().unwrap().to_string();
    let before = rows_now(&h);
    let on_canvas = |h: &mut Window| {
        select(h, &[&member, &courier, &note]);
        h.state_mut().canvas.focused = true;
        h.state_mut().explorer.focused = false;
        h.run();
    };
    on_canvas(&mut h);
    key(&mut h, Key::Delete, Modifiers::SHIFT);
    let (title, lines, _) = asked(&h);
    assert_eq!((title.as_str(), lines), ("Delete 2 elements from the model?", vec!["They disappear from 2 diagrams.".to_string()]));
    press(&mut h, "workspace.explorer.delete.confirm");
    let left = read(&mut h, &lending);
    assert_eq!((listed(&mut h).len(), left.len(), left[0]["id"].as_str()), (0, 1, Some(note.as_str())), "the note stays");
    undo(&mut h);
    assert_eq!(rows_now(&h), before, "one undo step");
    on_canvas(&mut h);
    tap(&mut h, Key::Delete);
    assert_eq!((read(&mut h, &lending).len(), listed(&mut h).len()), (0, 2), "taken off this diagram alone");
    undo(&mut h);
    assert_eq!(rows_now(&h), before, "in one step too");
}

#[test]
fn a_diagram_deleted_keeps_its_actors() {
    let (Actors { mut h, member, lending, returns, .. }, _) = figures(ThemeKind::Light);
    let one = listed(&mut h);
    let before = rows_now(&h);
    h.state_mut().state.show_explorer(Explorer::Diagrams);
    h.run();
    let at = rect_of(&h, &format!("workspace.diagrams.row.{lending}")).center();
    right_click(&mut h, at);
    press(&mut h, "workspace.diagrams.contextMenu.delete");
    h.run();
    assert!(!doc(&h).by_uuid(id(&lending)).is_some_and(|d| doc(&h).is_alive(d)), "the diagram went");
    assert_eq!((listed(&mut h), read(&mut h, &returns).len()), (one, 1));
    h.state_mut().state.show_explorer(Explorer::Models);
    h.run();
    assert!(has_id(&h, &row(&member)));
    undo(&mut h);
    assert_eq!(rows_now(&h), before);
}

#[test]
fn the_keys_reach_a_figure_out_of_sight() {
    for what in ["actor", "use case", "class"] {
        let (Actors { mut h, made, member, lending, .. }, [node, _]) = figures(ThemeKind::Light);
        let (element, node, d) = match what {
            "actor" => (member, node, lending),
            "use case" => {
                agent(&mut h, "diagram.unplace", json!({ "nodes": [node] }));
                let lend = added_goal(&mut h, &made["Desk"], "Lend a book");
                let node = place(&mut h, &lending, &lend, 300, 200);
                (lend, node, lending)
            }
            _ => {
                let d = structure(&mut h, &made["Services"], "Classes");
                (made["Loan"].clone(), place(&mut h, &d, &made["Loan"], 300, 200), d)
            }
        };
        open(&mut h, &d);
        let whole = node_id(&node);
        for away in [egui::vec2(0.0, -5000.0), egui::vec2(0.0, 5000.0), egui::vec2(-5000.0, 0.0)] {
            h.state_mut().canvas.pan = egui::Vec2::ZERO;
            h.run();
            let at = rect_of(&h, &whole);
            click(&mut h, at.center_top() + egui::vec2(0.0, 20.0));
            assert_eq!(selected(&h), std::slice::from_ref(&element), "{what}");
            wheel(&mut h, away);
            assert!(!has_id(&h, &whole), "{what}: out of sight");
            let was = node_bounds(&h, &node);
            tap(&mut h, Key::ArrowDown);
            key(&mut h, Key::ArrowRight, Modifiers::SHIFT);
            let is = node_bounds(&h, &node);
            assert_eq!((is.x - was.x, is.y - was.y), (10.0, 1.0), "{what}");
            assert!(!has_id(&h, &whole), "{what}: the arrows leave the view");
            tap(&mut h, Key::F2);
            h.run_steps(2);
            assert!(in_sight(&h, RENAME) && has_id(&h, &whole), "{what}: F2 brings its name back");
            typed(&mut h, "Reader");
            tap(&mut h, Key::Enter);
            assert_eq!(archforge_core::name_of(doc(&h), object(doc(&h), &element)), "Reader", "{what}");
            undo(&mut h);
            wheel(&mut h, away);
            assert!(!has_id(&h, &whole), "{what}: away again");
            key(&mut h, Key::Delete, Modifiers::SHIFT);
            assert!(delete_title(&h).starts_with("Delete "), "{what}");
            press(&mut h, "workspace.explorer.delete.cancel");
            let before = rows_now(&h);
            tap(&mut h, Key::Delete);
            assert!(read(&mut h, &d).is_empty(), "{what}: off the diagram");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{what}");
        }
    }
}

#[test]
fn keys_pressed_in_models_leave_the_diagram_as_it_is() {
    let menu_open = |h: &Window| ids(h).iter().any(|i| i.starts_with("workspace.explorer.contextMenu") || i.starts_with("workspace.explorer.add."));
    let held = [Modifiers::NONE, Modifiers::SHIFT, Modifiers::CTRL, Modifiers::ALT, Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT];
    for what in ["Member", "Lend a book", "Loan", "Desk"] {
        for start in ["row", "right click", "Shift+F10", "+", "folded"] {
            let (Actors { mut h, made, member, lending, .. }, [figure, _]) = figures(ThemeKind::Light);
            let (element, d, card) = if what == "Member" {
                (member, lending, figure)
            } else if what == "Lend a book" {
                let lend = added_goal(&mut h, &made["Services"], what);
                let card = place(&mut h, &lending, &lend, 560, 200);
                (lend, lending, card)
            } else {
                let of = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Classes" });
                let d = run(&mut h, "diagram.add", of);
                let element = match made.get(what) {
                    Some(id) => id.clone(),
                    None => run(&mut h, "uml.package.add", json!({ "name": what, "parent": made["Services"] })),
                };
                let card = place(&mut h, &d, &element, 300, 200);
                open(&mut h, &d);
                (element, d, card)
            };
            let was = (revision(&h), read(&mut h, &d));
            let unfolded = h.state().explorer.expanded.clone();
            for (pressed, held) in
                held.into_iter().flat_map(|held| [Key::F2, Key::Delete, Key::Backspace, Key::Enter, Key::ArrowDown].map(|k| (k, held)))
            {
                let at = format!("{what}, {start}: {pressed:?} with {held:?}");
                let side = rect_of(&h, "workspace.canvas").right_bottom() - egui::vec2(20.0, 260.0);
                click(&mut h, side);
                h.state_mut().explorer.expanded.clone_from(&unfolded);
                h.run_steps(2);
                let at_row = rect_of(&h, &row(&element)).center();
                click(&mut h, at_row);
                assert_eq!(selected(&h), vec![element.clone()], "{at}");
                match start {
                    "right click" => right_click(&mut h, at_row),
                    "Shift+F10" => key(&mut h, Key::F10, Modifiers::SHIFT),
                    "+" => {
                        click(&mut h, side);
                        select(&mut h, &[&element]);
                        press(&mut h, "workspace.explorer.add");
                    }
                    "folded" => press(&mut h, "workspace.explorer.fold-all"),
                    _ => {}
                }
                h.run_steps(2);
                let menu = !["row", "folded"].contains(&start);
                assert_eq!((menu_open(&h), h.state().canvas.focused), (menu, true), "{at}");
                key(&mut h, pressed, held);
                h.run_steps(2);
                assert!(h.state().canvas.rename.is_none() && !has_id(&h, RENAME), "{at}: no name opens on the canvas");
                assert_eq!((revision(&h), read(&mut h, &d)), was, "{at}: nothing changed");
                let (names, asks) = (h.state().explorer.rename.is_some(), h.state().explorer.delete.is_some());
                match pressed {
                    Key::F2 => assert_eq!((names, asks), (start == "row", false), "{at}"),
                    Key::Delete | Key::Backspace => assert_eq!((names, asks), (false, start == "row"), "{at}"),
                    _ => assert!(!asks, "{at}"),
                }
                let explorer = &mut h.state_mut().explorer;
                (explorer.rename, explorer.delete, explorer.menu) = (None, None, None);
                h.run_steps(2);
            }
            let on_card = rect_of(&h, &node_id(&card)).center();
            click(&mut h, on_card);
            tap(&mut h, Key::F2);
            assert!(has_id(&h, RENAME), "{what}, {start}: the canvas has the keys again");
        }
    }
}

#[test]
fn models_out_of_sight_leaves_its_keys_to_the_canvas() {
    use archforge_ui_egui::{actions, view_menu};
    let ways: [(&str, fn(&mut Window)); 7] = [
        ("folded by its icon", |h| press(h, "workspace.explorers.models")),
        ("the icon of Diagrams", |h| press(h, "workspace.explorers.diagrams")),
        ("the icon of Versions", |h| press(h, "workspace.explorers.source-control")),
        ("folded by the View menu", |h| actions::run(h.state_mut(), view_menu::MODELS)),
        ("Diagrams by the View menu", |h| actions::run(h.state_mut(), view_menu::DIAGRAMS)),
        ("Versions by the View menu", |h| actions::run(h.state_mut(), view_menu::VERSIONS)),
        ("no room", |h| _ = h.set_size(egui::vec2(640.0, SIZE.y))),
    ];
    for (way, hide) in ways {
        for menu in [false, true] {
            let (Actors { mut h, member, lending, .. }, [node, _]) = figures(ThemeKind::Light);
            for pressed in [Key::F2, Key::ArrowRight, Key::Delete, Key::Backspace] {
                let at = format!("{way}, a menu open: {menu}, {pressed:?}");
                let side = rect_of(&h, "workspace.canvas").right_bottom() - egui::vec2(20.0, 260.0);
                click(&mut h, side);
                let on_row = rect_of(&h, &row(&member)).center();
                click(&mut h, on_row);
                if menu {
                    key(&mut h, Key::F10, Modifiers::SHIFT);
                }
                let models = &h.state().explorer;
                assert_eq!((models.focused, models.menu.is_some()), (true, menu), "{at}: Models has the keys");
                hide(&mut h);
                h.run_steps(2);
                assert!(!has_id(&h, &row(&member)), "{at}: out of sight");
                assert_eq!(selected(&h), std::slice::from_ref(&member), "{at}");
                let was = (rows_now(&h), node_bounds(&h, &node).x);
                tap(&mut h, pressed);
                match pressed {
                    Key::F2 => {
                        assert!(has_id(&h, RENAME), "{at}: the name opens on the canvas");
                        tap(&mut h, Key::Escape);
                    }
                    Key::ArrowRight => assert_eq!(node_bounds(&h, &node).x, was.1 + 1.0, "{at}: moved"),
                    _ => assert!(read(&mut h, &lending).is_empty(), "{at}: off the diagram"),
                }
                if pressed != Key::F2 {
                    undo(&mut h);
                }
                assert_eq!(rows_now(&h), was.0, "{at}: that alone");
                h.set_size(SIZE);
                h.state_mut().state.show_explorer(Explorer::Models);
                h.run_steps(2);
            }
        }
    }
}

#[test]
fn what_models_does_not_list_keeps_its_keys_on_the_canvas() {
    let keys = [
        (Key::Delete, Modifiers::NONE),
        (Key::Backspace, Modifiers::NONE),
        (Key::Delete, Modifiers::SHIFT),
        (Key::F2, Modifiers::NONE),
        (Key::Enter, Modifiers::COMMAND),
        (Key::Enter, Modifiers::COMMAND | Modifiers::SHIFT),
        (Key::G, Modifiers::COMMAND | Modifiers::ALT),
    ];
    let what = ["note", "found note", "link", "line", "two lines", "several", "hidden actor", "hidden class"];
    for (what, (pressed, held)) in what.into_iter().flat_map(|what| keys.map(|k| (what, k))) {
        let outcome = |models_last: bool| {
            let (Actors { mut h, made, member, lending, .. }, [figure, _]) = figures(ThemeKind::Light);
            let classes = matches!(what, "line" | "two lines" | "hidden class");
            let d = if classes {
                let of = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Classes" });
                run(&mut h, "diagram.add", of)
            } else {
                lending
            };
            let selection = if classes {
                let mut kinds =
                    ["Book", "Film", "Paper"].map(|n| run(&mut h, "uml.class.add", json!({ "name": n, "package": made["Services"] }))).to_vec();
                kinds.insert(0, made["Loan"].clone());
                for (i, class) in kinds.iter().enumerate() {
                    place(&mut h, &d, class, 100 + 260 * (i as i32 % 2), 100 + 200 * (i as i32 / 2));
                }
                let mut line = |special: &str| {
                    let g = run(&mut h, "uml.generalization.add", json!({ "specific": special, "general": kinds[0] }));
                    agent(&mut h, "diagram.connect-all", json!({ "diagram": d }));
                    g
                };
                match what {
                    "line" => vec![line(&kinds[1])],
                    "two lines" => vec![line(&kinds[1]), line(&kinds[2])],
                    _ => vec![kinds[1].clone()],
                }
            } else {
                let the_note = note(&mut h, &d, (560, 420));
                match what {
                    "link" => vec![linked(&mut h, &d, [&the_note, &figure])],
                    "several" => vec![the_note, member.clone()],
                    "hidden actor" => vec![member.clone()],
                    _ => vec![the_note],
                }
            };
            open(&mut h, &d);
            let side = rect_of(&h, "workspace.canvas").right_bottom() - egui::vec2(20.0, 260.0);
            click(&mut h, side);
            if models_last {
                let at = rect_of(&h, &row(&made["Loan"])).center();
                click(&mut h, at);
                assert!(h.state().explorer.focused && h.state().canvas.focused, "{what}");
            }
            if what.starts_with("hidden") {
                h.state_mut().explorer.filter = "Loan".into();
                h.run_steps(2);
            }
            if what == "found note" {
                key(&mut h, Key::K, Modifiers::COMMAND);
                h.run_steps(2);
                typed(&mut h, "Asks first");
                h.run_steps(3);
                tap(&mut h, Key::Enter);
                h.run_steps(4);
            } else {
                select(&mut h, &selection.iter().map(String::as_str).collect::<Vec<_>>());
                h.run_steps(2);
            }
            assert_eq!(selected(&h), selection, "{what}: selected");
            assert_eq!(h.state().explorer.focused, models_last, "{what}: Models clicked last");
            let was = revision(&h);
            key(&mut h, pressed, held);
            h.run_steps(3);
            let after = agent(&mut h, "diagram.get", json!({ "diagram": d }));
            let count = |key: &str| after[key].as_array().unwrap().len();
            let open_now = (h.state().canvas.rename.is_some(), h.state().canvas.note_edit.is_some(), uml_of(h.state()).inline.is_some());
            let asks = h.state().explorer.delete.is_some();
            (revision(&h) - was, undo_label(&h), count("nodes"), count("edges"), selected(&h).len(), open_now, asks, notice(&h))
        };
        let (on_canvas, after_models) = (outcome(false), outcome(true));
        assert_eq!(after_models, on_canvas, "{what}: {pressed:?} with {held:?}");
        if held == Modifiers::NONE && pressed != Key::F2 {
            assert_eq!(after_models.0, 1, "{what}: {pressed:?} does something: {after_models:?}");
        }
    }
}

#[test]
fn an_actor_found_by_the_search_has_its_keys_where_it_shows() {
    for (filter, first) in [("", false), ("Loan", true), ("Loan", false)] {
        let (Actors { mut h, made, member, lending, .. }, _) = figures(ThemeKind::Light);
        let side = rect_of(&h, "workspace.canvas").right_bottom() - egui::vec2(20.0, 260.0);
        click(&mut h, side);
        if first {
            h.state_mut().explorer.filter = filter.into();
            h.run_steps(2);
        }
        let clicked = if first { &made["Loan"] } else { &member };
        let at = rect_of(&h, &row(clicked)).center();
        click(&mut h, at);
        h.state_mut().explorer.filter = filter.into();
        h.run_steps(2);
        if filter.is_empty() {
            press(&mut h, "workspace.explorer.fold-all");
            assert!(!has_id(&h, &row(&member)));
        }
        key(&mut h, Key::K, Modifiers::COMMAND);
        h.run_steps(2);
        typed(&mut h, "Member");
        h.run_steps(3);
        tap(&mut h, Key::Enter);
        h.run_steps(4);
        assert_eq!((selected(&h), h.state().explorer.focused), (vec![member.clone()], true), "{filter:?}");
        assert_eq!(has_id(&h, &row(&member)), filter.is_empty(), "{filter:?}: its row");
        tap(&mut h, Key::Delete);
        h.run_steps(2);
        let after = (h.state().explorer.delete.is_some(), read(&mut h, &lending).len());
        assert_eq!(after, if filter.is_empty() { (true, 1) } else { (false, 0) }, "{filter:?}");
    }
}

pub(super) fn ends(h: &Window) -> usize {
    match uml_of(h.state()).nary.as_ref() {
        Some(uml_nary::Nary::Draft { ends, .. }) => ends.len(),
        _ => 0,
    }
}

pub(super) fn drawing(clicked: usize) -> (Window, BTreeMap<&'static str, String>, String) {
    let Actors { mut h, made, .. } = actors(ThemeKind::Light);
    let d = structure(&mut h, &made["Services"], "Classes");
    let [book, film] = ["Book", "Film"].map(|name| run(&mut h, "uml.class.add", json!({ "name": name, "package": made["Services"] })));
    let cards = [(&made["Loan"], 100, 100), (&book, 400, 100), (&film, 100, 400)].map(|(class, x, y)| place(&mut h, &d, class, x, y));
    open(&mut h, &d);
    draws(&mut h, &cards[..clicked]);
    (h, made, book)
}

pub(super) fn draws(h: &mut Window, cards: &[String]) {
    uml_of_mut(h.state_mut()).relation = uml_relate::Relate::NAry;
    h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Connect("relationship");
    h.run();
    for card in cards {
        press(h, &node_id(card));
    }
    assert_eq!(ends(h), cards.len());
}

pub(super) fn structure(h: &mut Window, element: &str, name: &str) -> String {
    run(h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": element, "name": name }))
}

#[test]
fn a_drawing_gives_its_last_end_back_after_a_click_beside_the_rows_of_models() {
    for pressed in [Key::Backspace, Key::Delete] {
        let (mut h, made, book) = drawing(2);
        let tree = rect_of(&h, &row(&made["Loan"]));
        let below = egui::pos2(tree.center().x, rect_of(&h, "workspace.canvas").bottom() - 30.0);
        click(&mut h, below);
        assert!(h.state().explorer.focused && selected(&h).is_empty(), "the empty part of Models has the keys");
        let was = revision(&h);
        tap(&mut h, pressed);
        assert_eq!((ends(&h), revision(&h), h.state().explorer.delete.is_some()), (1, was, false), "{pressed:?}");
        let on_row = rect_of(&h, &row(&book)).center();
        click(&mut h, on_row);
        tap(&mut h, pressed);
        assert_eq!((ends(&h), h.state().explorer.delete.is_some()), (1, true), "{pressed:?} on a row asks about it, and leaves the drawing");
    }
}

#[test]
fn a_drawing_waits_for_an_enter_of_its_own() {
    const MADE: &str = "Add n-ary association";
    for what in ["a name kept", "the menu of kinds"] {
        let (mut h, made, _) = drawing(3);
        select(&mut h, &[&made["Loan"]]);
        if what == "a name kept" {
            tap(&mut h, Key::F2);
            retype(&mut h, "Loan of a book");
        } else {
            press(&mut h, KINDS);
        }
        tap(&mut h, Key::Enter);
        assert!(ends(&h) == 3 && undo_label(&h).as_deref() != Some(MADE), "{what}: {:?}", undo_label(&h));
        if what == "the menu of kinds" {
            press(&mut h, KINDS);
        }
        tap(&mut h, Key::Enter);
        assert_eq!((ends(&h), undo_label(&h).as_deref()), (0, Some(MADE)), "{what}");
    }
}

#[test]
fn a_key_right_behind_a_click_in_models_leaves_the_diagram_as_it_is() {
    for (pressed, noted) in [Key::Delete, Key::Backspace, Key::F2].into_iter().flat_map(|k| [(k, false), (k, true)]) {
        let (Actors { mut h, member, lending, .. }, _) = figures(ThemeKind::Light);
        let the_note = note(&mut h, &lending, (560, 420));
        let side = rect_of(&h, "workspace.canvas").right_bottom() - egui::vec2(20.0, 260.0);
        click(&mut h, side);
        if noted {
            select(&mut h, &[&the_note]);
        }
        let before = read(&mut h, &lending);
        let at = rect_of(&h, &row(&member)).center();
        h.event(egui::Event::PointerMoved(at));
        h.step();
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let typed = egui::Event::Key { key: pressed, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        h.input_mut().events.extend([button(true), button(false), typed]);
        h.step();
        h.event(egui::Event::Key { key: pressed, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(3);
        assert_eq!(selected(&h), std::slice::from_ref(&member), "{pressed:?}: the row is clicked");
        assert_eq!(read(&mut h, &lending), before, "{pressed:?}, a note selected before: {noted}");
        assert!(h.state().canvas.rename.is_none(), "{pressed:?}");
    }
}

#[test]
fn escape_after_a_click_in_models_puts_the_tool_down() {
    let (Actors { mut h, member, .. }, _) = figures(ThemeKind::Light);
    press(&mut h, "workspace.tools.note");
    let at = rect_of(&h, &row(&member)).center();
    click(&mut h, at);
    assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Note);
    tap(&mut h, Key::Escape);
    assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Select);
}

#[test]
fn arrange_lays_the_figures_out() {
    let (Actors { mut h, made, lending, returns, .. }, nodes) = figures(ThemeKind::Light);
    for name in [LONG, "Courier", "会員", "Notification service", "Guest"] {
        let actor = added(&mut h, &made["Services"], name);
        let small = place(&mut h, &lending, &actor, 310, 210);
        if name == "Guest" {
            agent(&mut h, "diagram.resize", json!({ "node": small, "width": 30, "height": 40 }));
        }
    }
    agent(&mut h, "diagram.resize", json!({ "node": nodes[0], "width": 420, "height": 300 }));
    let (before, other) = (rows_now(&h), read(&mut h, &returns));
    press(&mut h, "workspace.tools.arrange");
    assert_eq!(undo_label(&h).as_deref(), Some("Arrange diagram"));
    let laid = read(&mut h, &lending);
    let boxes: Vec<archforge_diagram::Rect> = laid.iter().map(|n| node_bounds(&h, n["id"].as_str().unwrap())).collect();
    for (i, a) in boxes.iter().enumerate() {
        for b in &boxes[i + 1..] {
            assert!(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y, "{a:?} and {b:?}");
        }
    }
    assert_eq!(read(&mut h, &returns), other, "this diagram alone");
    undo(&mut h);
    assert_eq!(rows_now(&h), before, "one undo step");
}

#[test]
fn an_older_version_shows_its_figures_to_look_at() {
    in_both_appearances(|theme| {
        let (Actors { mut h, member, lending, .. }, [node, _]) = figures(theme);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let (earlier, drawn) = (rows_now(&h), head(&h, &node));
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": "Reader" }));
        agent(&mut h, "diagram.move", json!({ "nodes": [node], "dx": 50, "dy": 0 }));
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}");
        open(&mut h, &lending);
        let now = head(&h, &node);
        assert_eq!((now.0.size(), now.1, now.2, now.3), (drawn.0.size(), drawn.1, drawn.2, drawn.3), "{theme:?}: drawn as current work is");
        assert_eq!(shown(&h, &node), "Member", "{theme:?}: as it was then");
        let held = rows_now(&h);
        let card = rect_of(&h, &node_id(&node));
        let on = now.0.center();
        click(&mut h, on);
        for pressed in [Key::ArrowLeft, Key::Delete, Key::F2] {
            tap(&mut h, pressed);
        }
        key(&mut h, Key::Delete, Modifiers::SHIFT);
        drag(&mut h, on, on + egui::vec2(40.0, 40.0));
        drag(&mut h, card.right_bottom(), card.right_bottom() + egui::vec2(60.0, 60.0));
        double_click(&mut h, on);
        assert!(h.state().canvas.rename.is_none() && !has_id(&h, RENAME), "{theme:?}: no name opens");
        right_click(&mut h, on);
        for i in ids(&h).into_iter().filter(|i| i.starts_with("workspace.canvas.menu.") && !i.ends_with(".open")) {
            press(&mut h, &i);
        }
        tap(&mut h, Key::Escape);
        h.state_mut().state.show_panel(Panel::Appearance);
        h.run();
        for i in ids(&h).into_iter().filter(|i| i.starts_with("workspace.appearance.border.")) {
            press(&mut h, &i);
        }
        assert_eq!((rows_now(&h), notice(&h)), (held, None), "{theme:?}");
        assert!(h.state().explorer.delete.is_none(), "{theme:?}: nothing asks to delete");
    });
}

#[test]
fn figures_speak_every_language() {
    for language in archforge_ui_egui::i18n::LANGUAGES.iter().map(|l| l.code) {
        let (Actors { mut h, made, member, .. }, _) = figures(ThemeKind::Light);
        let courier = added(&mut h, &made["Services"], "Courier");
        h.state_mut().state.language = language.into();
        h.run();
        let (from, to) = (rect_of(&h, &row(&member)).center(), rect_of(&h, "workspace.canvas").center());
        drag(&mut h, from, to);
        let says = notice(&h).unwrap();
        assert_eq!(says == ALREADY, language == "en", "{language}: {says}");
        let from = rect_of(&h, &row(&courier)).center();
        drag(&mut h, from, to);
        let step = undo_label(&h).unwrap();
        assert_eq!((notice(&h), step == "Place actor"), (None, language == "en"), "{language}: {step}");
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{language}");
    }
    archforge_ui_egui::i18n::set_language("en");
}
