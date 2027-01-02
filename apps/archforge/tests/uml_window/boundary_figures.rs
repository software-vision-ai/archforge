use super::actor_figures::{
    ALREADY, RENAME, added_goal as goal, along, empty, head, hovered, id, in_sight, lines, link_drawn, linked, name_id, name_ink, node_id, note,
    notice, open, place, read, redo, retype, revision, selected, shown, structure, undo_label, wheel, with_japanese_and_chinese,
};
use super::actors::{added, agent, row};
use super::effective::cut_short;
use super::models::search_found;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, library, reopened, run, select, tap, undo};
use super::*;
use archforge_diagram::figure::BOUNDARY_LINE;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::{said, unnamed};
use archforge_ui_egui::ux::palette;
use archforge_uml::{BOUNDARY_SIZE, USE_CASE_DIAGRAM};
use egui::{Color32, Key, Modifiers, Pos2, Rect, Vec2, vec2};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const LONG: &str = "Self-service kiosk for lending, returning and renewing the books of every branch of the city library of the northern district";
const JAPANESE: &str = "図書館のすべての分館で本の貸出と返却と延長を受け付けるための利用者向け自動受付端末およびその予備の端末";
const CHINESE: &str = "用于在市图书馆所有分馆办理图书借阅归还和续借手续的读者自助服务终端以及与之配套的备用终端设备";
const KEYWORD_AT: Vec2 = vec2(24.0, 20.0);
const NAME_AT: Vec2 = vec2(24.0, 41.0);

type Window = Harness<'static, Shell>;

struct Systems {
    h: Window,
    made: BTreeMap<&'static str, String>,
    desk: String,
    kiosk: String,
    lend: String,
    lending: String,
    returns: String,
    classes: String,
    card: String,
}

fn component(h: &mut Window, package: &str, name: &str) -> String {
    agent(h, "uml.component.add", json!({ "package": package, "name": name }))["id"].as_str().unwrap().to_string()
}

fn use_cases(h: &mut Window, element: &str, name: &str) -> String {
    run(h, "diagram.add", json!({ "kind": USE_CASE_DIAGRAM, "element": element, "name": name }))
}

fn systems(theme: ThemeKind) -> Systems {
    let (mut h, made) = library(theme, SIZE);
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    for open in ["Services", "Desk"] {
        h.state_mut().explorer.expanded.insert(id(&made[open]));
    }
    let kiosk = component(&mut h, &made["Services"], "Member services");
    let lend = goal(&mut h, &made["Services"], "Lend a book");
    let classes = structure(&mut h, &made["Services"], "Classes");
    let desk = made["Desk"].clone();
    let card = place(&mut h, &classes, &desk, 20, 20);
    let [lending, returns] = ["Lending", "Returns"].map(|name| use_cases(&mut h, &made["Services"], name));
    open(&mut h, &lending);
    Systems { h, made, desk, kiosk, lend, lending, returns, classes, card }
}

fn boundaries(theme: ThemeKind) -> (Systems, [String; 2]) {
    let mut s = systems(theme);
    let nodes = [s.lending.clone(), s.returns.clone()].map(|d| place(&mut s.h, &d, &s.desk, 60, 40));
    s.h.run();
    (s, nodes)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Look {
    ink: Color32,
    fill: Option<Color32>,
    width: f32,
}

pub(super) fn painted_in_order(h: &Window) -> Vec<egui::Shape> {
    fn flat(s: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| flat(s, out)),
            s => out.push(s.clone()),
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| flat(&c.shape, &mut out));
    out
}

fn same(a: Rect, b: Rect) -> bool {
    a.min.distance(b.min) < 0.05 && a.max.distance(b.max) < 0.05
}

pub(super) fn rectangle(h: &Window, node: &str) -> (usize, Look) {
    let at = rect_of(h, &node_id(node));
    let all = painted_in_order(h);
    let mine: Vec<(usize, &egui::epaint::RectShape)> =
        all.iter().enumerate().filter_map(|(i, s)| if let egui::Shape::Rect(r) = s { same(r.rect, at).then_some((i, r)) } else { None }).collect();
    assert!(mine.iter().all(|(_, r)| r.corner_radius == egui::CornerRadius::ZERO), "square corners: {mine:?}");
    let fills: Vec<(usize, Color32)> = mine.iter().filter(|(_, r)| r.fill.a() > 0).map(|(i, r)| (*i, r.fill)).collect();
    let strokes: Vec<&(usize, &egui::epaint::RectShape)> = mine.iter().filter(|(_, r)| r.stroke.width > 0.0).collect();
    let [(line, one)] = strokes[..] else { panic!("one rectangle at {at:?}: {mine:?}") };
    assert_eq!(one.stroke_kind, egui::StrokeKind::Inside, "its border stays inside the node");
    assert!(fills.len() < 2 && fills.iter().all(|(i, _)| i < line), "{fills:?}");
    (fills.first().map_or(*line, |(i, _)| *i), Look { ink: one.stroke.color, fill: fills.first().map(|(_, c)| *c), width: one.stroke.width })
}

fn look(h: &Window, node: &str) -> Look {
    rectangle(h, node).1
}

fn plain(theme: ThemeKind) -> Look {
    Look { ink: palette(theme.is_dark()).text_secondary.into(), fill: None, width: BOUNDARY_LINE }
}

fn written(h: &Window, text: &str, at: Pos2) -> Option<(Rect, Color32)> {
    painted_in_order(h).iter().find_map(|s| match s {
        egui::Shape::Text(t) if t.galley.text() == text && t.pos.distance(at) < 0.6 => {
            let section = &t.galley.job.sections[0].format;
            let ink = t.override_text_color.unwrap_or(if section.color == Color32::PLACEHOLDER { t.fallback_color } else { section.color });
            Some((Rect::from_min_size(t.pos, t.galley.size()), ink))
        }
        _ => None,
    })
}

fn on(h: &Window, node: &str, by: Vec2) -> Pos2 {
    rect_of(h, &node_id(node)).min + by * h.state().canvas.zoom
}

fn on_diagram(h: &Window) -> Vec<String> {
    let canvas = rect_of(h, "workspace.canvas");
    text_boxes(h).into_iter().filter(|(_, r)| canvas.contains_rect(*r)).map(|(t, _)| t).collect()
}

fn node_in(nodes: &[Json], element: &str) -> Json {
    let found: Vec<&Json> = nodes.iter().filter(|n| n["element"] == json!(element)).collect();
    let [one] = found[..] else { panic!("one figure of {element}: {nodes:?}") };
    one.clone()
}

fn on_canvas(h: &mut Window) {
    h.state_mut().canvas.focused = true;
    h.state_mut().explorer.focused = false;
}

fn name_of(h: &Window, element: &str) -> String {
    let store = h.state().session.as_ref().unwrap().doc();
    archforge_core::name_of(store, store.by_uuid(id(element)).unwrap())
}

#[test]
fn a_class_or_component_dragged_from_models_is_a_boundary_on_each_diagram() {
    in_both_appearances(|theme| {
        let Systems { mut h, made, desk, kiosk, lending, returns, classes, .. } = systems(theme);
        let of_class = use_cases(&mut h, &made["Loan"], "Of a class");
        for other in ["Drawer", "Loan"] {
            run(&mut h, "uml.association.add", json!({ "from": desk, "to": made[other] }));
        }
        let p = palette(theme.is_dark());
        let (on_classes, count) = (read(&mut h, &classes), h.state().session.as_ref().unwrap().doc().alive().count());
        for (d, element, name, keyword) in [
            (&lending, &desk, "Desk", "«class»"),
            (&returns, &desk, "Desk", "«class»"),
            (&lending, &made["Drawer"], "Drawer", "«class»"),
            (&returns, &kiosk, "Member services", "«component»"),
            (&of_class, &kiosk, "Member services", "«component»"),
            (&of_class, &made["Loan"], "Loan", "«class»"),
        ] {
            open(&mut h, d);
            let before = read(&mut h, d);
            let to = rect_of(&h, "workspace.canvas").center() + vec2(-90.0 - 40.0 * before.len() as f32, 10.0 - 50.0 * before.len() as f32);
            let from = rect_of(&h, &row(element)).center();
            drag(&mut h, from, to);
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Place system boundary")), "{theme:?}: {name}");
            let now = read(&mut h, d);
            let node = node_in(&now, element);
            assert_eq!((now.len(), node["title"].as_str()), (before.len() + 1, Some(name)), "{theme:?}");
            assert_eq!(lines(&mut h, d), Vec::<String>::new(), "{theme:?}: {name}: no line comes along");
            let node = node["id"].as_str().unwrap().to_string();
            select(&mut h, &[]);
            let at = rect_of(&h, &node_id(&node));
            assert!(at.center().distance(to) < 1.0, "{theme:?}: {at:?} where it was let go, {to:?}");
            assert_eq!((at.width(), at.height()), (BOUNDARY_SIZE.0 as f32, BOUNDARY_SIZE.1 as f32), "{theme:?}: the design's size");
            assert_eq!(look(&h, &node), plain(theme), "{theme:?}: {name}");
            let (_, grey) = written(&h, keyword, at.min + KEYWORD_AT).unwrap_or_else(|| panic!("{theme:?}: {keyword} of {name}"));
            let (words, ink) = written(&h, name, at.min + NAME_AT).unwrap_or_else(|| panic!("{theme:?}: {name}"));
            assert_eq!((grey, ink), (p.text_secondary.into(), p.text.into()), "{theme:?}: {name}");
            assert!((words.height() - 26.0).abs() < 1.0, "{theme:?}: {words:?}");
            assert_eq!(said(&h, &name_id(&node)).map(|s| s.0), Some(name.to_string()), "{theme:?}");
            assert_eq!(ids(&h).iter().filter(|i| **i == row(element)).count(), 1, "{theme:?}: one row");
            undo(&mut h);
            assert_eq!(read(&mut h, d), before, "{theme:?}: one undo step");
            redo(&mut h);
            assert_eq!(read(&mut h, d), now, "{theme:?}");
        }
        for d in [&lending, &returns, &of_class] {
            assert_eq!(agent(&mut h, "diagram.connect-all", json!({ "diagram": d }))["added"], json!(0), "{theme:?}: nor when all lines are drawn");
        }
        assert_eq!(read(&mut h, &classes), on_classes, "{theme:?}: the card of the class stays");
        assert_eq!(h.state().session.as_ref().unwrap().doc().alive().count(), count + 6, "{theme:?}: six figures and nothing else");
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
        let mut again = reopened(&h);
        for d in [&lending, &returns, &of_class, &classes] {
            let kept = read(&mut h, d);
            assert_eq!(read(&mut again, d), kept, "{theme:?}: opened again");
        }
    });
}

#[test]
fn what_is_no_system_is_refused_alike_to_a_person_and_an_agent() {
    in_both_appearances(|theme| {
        let Systems { mut h, made, desk, kiosk, lending, classes, .. } = systems(theme);
        let profile = run(&mut h, "uml.profile.add", json!({ "name": "Access" }));
        let system = run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "System", "extends": ["Class"] }));
        h.state_mut().explorer.expanded.insert(id(&profile));
        h.run();
        for (d, kind, element, name, word) in [
            (&lending, USE_CASE_DIAGRAM, &made["Booking"], "Booking", "an association class"),
            (&lending, USE_CASE_DIAGRAM, &made["Catalogue"], "Catalogue", "an interface"),
            (&lending, USE_CASE_DIAGRAM, &made["Rooms"], "Rooms", "a package"),
            (&lending, USE_CASE_DIAGRAM, &system, "System", "a stereotype"),
            (&classes, archforge_uml::STRUCTURE_DIAGRAM, &kiosk, "Member services", "a component"),
        ] {
            open(&mut h, d);
            let before = rows_now(&h);
            let (from, to) = (rect_of(&h, &row(element)).center(), rect_of(&h, "workspace.canvas").center());
            drag(&mut h, from, to);
            let says = format!("A diagram of this kind does not show {name}.");
            assert_eq!((notice(&h).as_ref(), painted(&h).contains(&says)), (Some(&says), true), "{theme:?}: {name}");
            let params = json!({ "command": "diagram.place", "params": { "diagram": d, "element": element } });
            let refused = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &params).unwrap_err();
            assert!(refused.contains(&format!("a {kind} diagram does not show {word}")), "{theme:?}: {refused}");
            assert_eq!(rows_now(&h), before, "{theme:?}: {name}");
        }
        open(&mut h, &classes);
        let drawer = made["Drawer"].clone();
        let (from, to) = (rect_of(&h, &row(&drawer)).center(), rect_of(&h, "workspace.canvas").center());
        drag(&mut h, from, to);
        let all = read(&mut h, &classes);
        assert_eq!((notice(&h), all.len()), (None, 2), "{theme:?}: a structure diagram shows a class as its card, as ever");
        assert!(node_bounds(&h, node_in(&all, &drawer)["id"].as_str().unwrap()).width < 300.0, "{theme:?}");
        assert!(on_diagram(&h).iter().any(|t| t.contains("number")) && node_in(&all, &desk)["id"].is_string(), "{theme:?}: with its rows");
    });
}

#[test]
fn a_system_dropped_again_is_shown_where_it_stands() {
    in_both_appearances(|theme| {
        let (Systems { mut h, desk, kiosk, lending, .. }, [node, _]) = boundaries(theme);
        let other = place(&mut h, &lending, &kiosk, 700, 300);
        for (element, node, name) in [(&desk, &node, "Desk"), (&kiosk, &other, "Member services")] {
            for away in [vec2(0.0, -4000.0), vec2(9000.0, 700.0)] {
                select(&mut h, &[]);
                wheel(&mut h, away);
                assert!(!has_id(&h, &node_id(node)), "{theme:?}: out of sight");
                let before = revision(&h);
                let (from, to) = (rect_of(&h, &row(element)).center(), rect_of(&h, "workspace.canvas").center());
                drag(&mut h, from, to);
                h.run_steps(2);
                assert_eq!((notice(&h).as_deref(), revision(&h)), (Some(ALREADY), before), "{theme:?}: {name}");
                assert_eq!(selected(&h), std::slice::from_ref(element), "{theme:?}: {name}");
                assert!(in_sight(&h, &node_id(node)), "{theme:?}: {name}");
            }
            let again = json!({ "command": "diagram.place", "params": { "diagram": lending, "element": element } });
            let refused = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &again).unwrap_err();
            assert!(refused.contains("the diagram shows this element already"), "{theme:?}: {refused}");
        }
    });
}

struct Full {
    s: Systems,
    frame: String,
    first: String,
    second: String,
    stick: String,
    note: String,
}

fn full(theme: ThemeKind) -> Full {
    let mut s = systems(theme);
    let pay = goal(&mut s.h, &s.made["Services"], "Pay a fine");
    let member = added(&mut s.h, &s.made["Services"], "Member");
    let (d, lend, desk) = (s.lending.clone(), s.lend.clone(), s.desk.clone());
    let first = place(&mut s.h, &d, &lend, 180, 140);
    let stick = place(&mut s.h, &d, &member, 90, 290);
    let frame = place(&mut s.h, &d, &desk, 60, 40);
    let second = place(&mut s.h, &d, &pay, 260, 280);
    let note = note(&mut s.h, &d, (700, 60));
    s.h.run();
    Full { s, frame, first, second, stick, note }
}

#[test]
fn a_boundary_lies_behind_what_stands_in_it_whenever_it_was_placed() {
    in_both_appearances(|theme| {
        let Full { s, frame, first, second, stick, note } = full(theme);
        let Systems { mut h, desk, lend, lending, .. } = s;
        let link = linked(&mut h, &lending, [&note, &second]);
        for fill in [None, Some("#EBF0FE")] {
            if let Some(fill) = fill {
                agent(&mut h, "diagram.style", json!({ "ids": [frame], "fill": fill }));
            }
            select(&mut h, &[]);
            let (behind, look) = rectangle(&h, &frame);
            assert_eq!(look.fill, fill.map(|f| Color32::from_hex(f).unwrap()), "{theme:?}");
            let all = painted_in_order(&h);
            let ends = link_drawn(&h, &lending, &link);
            let dash = all.iter().position(|s| matches!(s, egui::Shape::LineSegment { points, .. } if points[0].distance(ends[0]) < 1.0));
            let name = |node: &str| {
                let at = rect_of(&h, &name_id(node)).center();
                all.iter().position(|s| matches!(s, egui::Shape::Text(t) if Rect::from_min_size(t.pos, t.galley.size()).contains(at)))
            };
            for (what, at) in [("the link", dash), ("a goal", name(&first)), ("a goal", name(&second)), ("an actor", name(&stick))] {
                assert!(at.is_some_and(|i| i > behind), "{theme:?}, {fill:?}: {what} at {at:?} over the boundary at {behind}");
            }
            let away = empty(&h);
            for share in [0.3, 0.5, 0.9] {
                click(&mut h, away);
                click(&mut h, along(ends, share));
                assert_eq!(selected(&h), std::slice::from_ref(&link), "{theme:?}, {fill:?}: the link is taken at {share}");
            }
            click(&mut h, away);
            let inside = on(&h, &frame, vec2(420.0, 60.0));
            click(&mut h, inside);
            assert_eq!(selected(&h), std::slice::from_ref(&desk), "{theme:?}, {fill:?}: its empty inside");
            let at = rect_of(&h, &node_id(&first)).center() + vec2(-80.0, 0.0);
            click(&mut h, at);
            assert_eq!(selected(&h), std::slice::from_ref(&lend), "{theme:?}, {fill:?}: a goal in it");
            let corner = rect_of(&h, &node_id(&first)).left_top() + vec2(5.0, 5.0);
            click(&mut h, corner);
            assert_eq!(selected(&h), std::slice::from_ref(&desk), "{theme:?}, {fill:?}: beside the curve it shows through");
        }
        let places = |h: &Window| [&frame, &first, &second, &stick, &note].map(|n| node_bounds(h, n)).map(|b| (b.x, b.y));
        for (at, moves) in [
            (rect_of(&h, &node_id(&first)).center(), 1),
            (rect_of(&h, &name_id(&stick)).center(), 3),
            (on(&h, &frame, vec2(420.0, 60.0)), 0),
            (rect_of(&h, &name_id(&frame)).center(), 0),
        ] {
            let away = empty(&h);
            click(&mut h, away);
            let before = places(&h);
            drag(&mut h, at, at + vec2(30.0, 20.0));
            let mut is = before;
            is[moves] = (before[moves].0 + 30.0, before[moves].1 + 20.0);
            assert_eq!(places(&h), is, "{theme:?}: {moves} alone, dragged at {at:?}");
            undo(&mut h);
        }
        let at = rect_of(&h, &name_id(&first)).center();
        double_click(&mut h, at);
        retype(&mut h, "Reserve a book");
        tap(&mut h, Key::Enter);
        assert_eq!((name_of(&h, &lend).as_str(), name_of(&h, &desk).as_str()), ("Reserve a book", "Desk"), "{theme:?}");
    });
}

fn sized(h: &mut Window, d: &str, element: &str, at: (i32, i32), size: (i32, i32)) -> String {
    let node = place(h, d, element, at.0, at.1);
    agent(h, "diagram.resize", json!({ "node": node, "width": size.0, "height": size.1 }));
    node
}

#[test]
fn of_two_boundaries_the_larger_lies_behind_whichever_was_placed_first() {
    in_both_appearances(|theme| {
        for inner_first in [true, false] {
            let Systems { mut h, desk, kiosk, lending, .. } = systems(theme);
            h.state_mut().services.projects = Some(std::sync::Arc::new(SavingHost::default()));
            agent(&mut h, "uml.class.rename", json!({ "class": desk, "name": LONG }));
            let inner = (&desk, (120, 140), (300, 180));
            let outer = (&kiosk, (40, 40), (520, 440));
            let order = if inner_first { [inner, outer] } else { [outer, inner] };
            let placed = order.map(|(element, at, size)| sized(&mut h, &lending, element, at, size));
            let [first, second] = &placed;
            let (inner, outer) = if inner_first { (first, second) } else { (second, first) };
            let read_order: Vec<Json> = read(&mut h, &lending).iter().map(|n| n["id"].clone()).collect();
            assert_eq!(read_order, [first.as_str(), second.as_str()], "{theme:?}: an agent reads them in the order placed");
            agent(&mut h, "diagram.style", json!({ "ids": [outer], "fill": "#EBF0FE" }));
            let case = format!("{theme:?}, the inner one {}", if inner_first { "first" } else { "second" });
            let [inside, border, name] = [vec2(150.0, 120.0), vec2(150.0, 1.0), vec2(80.0, 50.0)];
            for zoom in [1.0, 0.5] {
                h.state_mut().canvas.zoom = zoom;
                select(&mut h, &[]);
                assert!(rectangle(&h, outer).0 < rectangle(&h, inner).0, "{case} at {zoom}: drawn over the larger and its fill");
                for at in [inside, border, name] {
                    let (at, around) = (on(&h, inner, at), on(&h, outer, vec2(40.0, 200.0)));
                    click(&mut h, at);
                    assert_eq!(selected(&h), std::slice::from_ref(&desk), "{case} at {zoom}: pressed at {at:?}");
                    click(&mut h, around);
                    assert_eq!(selected(&h), std::slice::from_ref(&kiosk), "{case} at {zoom}: around it");
                }
            }
            h.state_mut().canvas.zoom = 1.0;
            h.run();
            let whole = |texts: Vec<String>| texts.iter().filter(|t| *t == LONG).count();
            let (at, unread) = (on(&h, inner, name), whole(painted(&h)));
            assert_eq!(whole(hovered(&mut h, at)), unread + 1, "{case}: its name is whole on hover");
            let (was, held) = (node_bounds(&h, outer), rows_now(&h));
            for through_models in [false, true] {
                let from = on(&h, inner, inside);
                if through_models {
                    press(&mut h, &row(&desk));
                } else {
                    click(&mut h, from);
                }
                assert_eq!(selected(&h), std::slice::from_ref(&desk), "{case}");
                let before = node_bounds(&h, inner);
                drag(&mut h, from, from + vec2(20.0, 10.0));
                let after = node_bounds(&h, inner);
                assert_eq!((after.x - before.x, after.y - before.y), (20.0, 10.0), "{case}: dragged");
                assert_eq!(node_bounds(&h, outer), was, "{case}: alone");
                undo(&mut h);
            }
            let at = on(&h, inner, inside);
            double_click(&mut h, at);
            assert_eq!(h.state().canvas.rename.as_ref().map(|r| r.element), Some(id(&desk)), "{case}: its name opens");
            tap(&mut h, Key::Escape);
            for by_key in [false, true] {
                if by_key {
                    click(&mut h, at);
                    tap(&mut h, Key::Delete);
                } else {
                    right_click(&mut h, at);
                    press(&mut h, "workspace.canvas.menu.remove");
                }
                let left: Vec<Json> = read(&mut h, &lending).iter().map(|n| n["id"].clone()).collect();
                assert_eq!(left, [outer.as_str()], "{case}: it goes, the one around it stays");
                undo(&mut h);
            }
            assert_eq!(rows_now(&h), held, "{case}");
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            start_viewing(&mut h, "c1");
            answer_read(&mut h, &host, Ok(held));
            open(&mut h, &lending);
            assert!(h.state().viewing().is_some() && rectangle(&h, outer).0 < rectangle(&h, inner).0, "{case}: in an older version");
            let at = on(&h, inner, inside);
            click(&mut h, at);
            assert_eq!(selected(&h), std::slice::from_ref(&desk), "{case}: in an older version");
        }
    });
}

#[test]
fn a_boundary_goes_behind_another_as_it_is_made_the_larger_one() {
    in_both_appearances(|theme| {
        let Systems { mut h, made, desk, kiosk, lending, .. } = systems(theme);
        let small = sized(&mut h, &lending, &desk, (140, 140), (200, 160));
        let grows = sized(&mut h, &lending, &kiosk, (120, 120), (100, 100));
        agent(&mut h, "diagram.style", json!({ "ids": [grows], "fill": "#1F2937" }));
        agent(&mut h, "diagram.style", json!({ "ids": [small], "fill": "#EBF0FE" }));
        let member = added(&mut h, &made["Services"], "Member");
        let stick = place(&mut h, &lending, &member, 110, 130);
        select(&mut h, &[&kiosk]);
        let over = |h: &Window, top: &str, under: &str| rectangle(h, top).0 > rectangle(h, under).0;
        assert!(over(&h, &grows, &small), "{theme:?}: the smaller one on top");
        let corner = rect_of(&h, &node_id(&grows)).right_bottom() + vec2(4.0, 4.0);
        let steps = [vec2(60.0, 60.0), vec2(300.0, 260.0), vec2(70.0, 70.0), vec2(320.0, 300.0)].map(|by| corner + by);
        let mut seen = Vec::new();
        super::actor_figures::held(&mut h, corner, &steps, |h| seen.push((over(h, &small, &grows), name_ink(h, &stick))));
        let ink = |dark: bool| Color32::from(palette(dark).text);
        let [under, above] = [(false, ink(true)), (true, ink(false))];
        assert_eq!(seen, [under, above, under, above], "{theme:?}: while it is dragged, and an actor reads on the upper one");
        assert!(over(&h, &small, &grows), "{theme:?}: and once let go");
        assert_eq!(node_bounds(&h, &grows).width, 420.0, "{theme:?}");
        undo(&mut h);
        assert!(over(&h, &grows, &small), "{theme:?}: taken back");
        for (width, height) in [(200, 160), (160, 200)] {
            agent(&mut h, "diagram.resize", json!({ "node": grows, "width": width, "height": height }));
            select(&mut h, &[]);
            assert!(over(&h, &grows, &small), "{theme:?}: of one size, the one placed last lies on top");
        }
    });
}

#[test]
fn a_goal_an_agent_nests_in_a_boundary_is_taken_like_any_other_and_goes_along() {
    in_both_appearances(|theme| {
        let (Systems { mut h, desk, lend, lending, .. }, [frame, _]) = boundaries(theme);
        let nested = json!({ "diagram": lending, "element": lend, "parent": frame, "x": 200, "y": 160 });
        let goal = run(&mut h, "diagram.place", nested);
        select(&mut h, &[]);
        let (oval, away) = (rect_of(&h, &node_id(&goal)), empty(&h));
        click(&mut h, oval.center());
        assert_eq!(selected(&h), std::slice::from_ref(&lend), "{theme:?}");
        click(&mut h, away);
        let outside = vec2(rect_of(&h, &node_id(&frame)).right() + 20.0, oval.center().y).to_pos2();
        drag(&mut h, outside, oval.center());
        assert_eq!(selected(&h), [desk.clone(), lend.clone()], "{theme:?}: a marquee over both takes both");
        select(&mut h, &[&desk]);
        let before = node_bounds(&h, &goal);
        let at = on(&h, &frame, vec2(420.0, 60.0));
        drag(&mut h, at, at + vec2(30.0, 20.0));
        assert_eq!(node_bounds(&h, &goal).x, before.x + 30.0, "{theme:?}: nested in it, it goes along");
        tap(&mut h, Key::Delete);
        assert!(read(&mut h, &lending).is_empty() && alive(&h, &lend), "{theme:?}: and goes off the diagram with it");
    });
}

#[test]
fn tools_rows_and_notes_are_put_down_inside_a_boundary() {
    in_both_appearances(|theme| {
        let (Systems { mut h, made, desk, lend, lending, .. }, [frame, _]) = boundaries(theme);
        agent(&mut h, "diagram.style", json!({ "ids": [frame], "fill": "#EBF0FE" }));
        let member = added(&mut h, &made["Services"], "Member");
        for (makes, command, key) in [
            ("actor", "uml.actor.list", "actors"),
            ("use-case", "uml.use-case.list", "use_cases"),
            ("class", "uml.class.list", "classes"),
            ("component", "uml.component.list", "components"),
        ] {
            let of = if makes == "class" { json!({ "package": made["Services"] }) } else { json!({}) };
            let before = (read(&mut h, &lending).len(), agent(&mut h, command, of.clone())[key].as_array().unwrap().len());
            if matches!(makes, "class" | "component") {
                press(&mut h, "workspace.tools.system-boundary-kinds");
                press(&mut h, &format!("workspace.system-boundary.new-{makes}"));
            } else {
                press(&mut h, &format!("workspace.tools.{makes}"));
            }
            let at = on(&h, &frame, vec2(300.0, 200.0));
            click(&mut h, at);
            assert!(has_id(&h, &format!("workspace.new-{makes}.name")), "{theme:?}: {makes}: {:?}", ids_of(&h));
            retype(&mut h, "Made inside");
            press(&mut h, &format!("workspace.new-{makes}.create"));
            let after = (read(&mut h, &lending).len(), agent(&mut h, command, of)[key].as_array().unwrap().len());
            assert_eq!(after, (before.0 + 1, before.1 + 1), "{theme:?}: {makes}");
            undo(&mut h);
        }
        for element in [&lend, &member] {
            let (from, to) = (rect_of(&h, &row(element)).center(), on(&h, &frame, vec2(300.0, 200.0)));
            drag(&mut h, from, to);
            let node = node_in(&read(&mut h, &lending), element)["id"].as_str().unwrap().to_string();
            assert!(rect_of(&h, &node_id(&node)).center().distance(to) < 1.0, "{theme:?}");
            undo(&mut h);
        }
        press(&mut h, "workspace.tools.note");
        let at = on(&h, &frame, vec2(300.0, 200.0));
        click(&mut h, at);
        assert!(h.state().canvas.note_edit.is_some(), "{theme:?}: a note is made and written");
        tap(&mut h, Key::Escape);
        let notes: Vec<Json> = read(&mut h, &lending).into_iter().filter(|n| n["element"].is_null()).collect();
        let [note] = &notes[..] else { panic!("{theme:?}: one note in {notes:?}") };
        let note = note["id"].as_str().unwrap().to_string();
        assert!(rect_of(&h, &node_id(&frame)).contains_rect(rect_of(&h, &node_id(&note))), "{theme:?}");
        select(&mut h, &[&note]);
        let (handle, to) = (rect_of(&h, "workspace.canvas.adorn.link").center(), on(&h, &frame, vec2(60.0, 350.0)));
        drag(&mut h, handle, to);
        assert_eq!((notice(&h), lines(&mut h, &lending).len()), (None, 1), "{theme:?}: a note is linked to the boundary");
        assert_eq!(selected(&h).len(), 1, "{theme:?}: {desk}");
    });
}

#[test]
fn a_boundary_is_resized_by_every_handle_on_its_own_diagram() {
    in_both_appearances(|theme| {
        let (Systems { mut h, desk, kiosk, lending, returns, classes, .. }, [node, _]) = boundaries(theme);
        let other = place(&mut h, &returns, &kiosk, 600, 300);
        let elsewhere = |h: &mut Window| [&returns, &classes].map(|d| read(h, d));
        let others = elsewhere(&mut h);
        for (corner, by) in [
            (vec2(0.0, 0.0), vec2(40.0, 30.0)),
            (vec2(1.0, 0.0), vec2(150.0, -20.0)),
            (vec2(0.0, 1.0), vec2(-30.0, 60.0)),
            (vec2(1.0, 1.0), vec2(-200.0, -120.0)),
        ] {
            select(&mut h, &[&desk]);
            let (was, at) = (node_bounds(&h, &node), rect_of(&h, &node_id(&node)).expand(4.0));
            let from = at.min + at.size() * corner;
            drag(&mut h, from, from + by);
            let is = rect_of(&h, &node_id(&node)).expand(4.0);
            assert!((is.min + is.size() * corner).distance(from + by) < 9.0, "{theme:?}: {corner:?} by {by:?}: {at:?} to {is:?}");
            let opposite = vec2(1.0, 1.0) - corner;
            assert!((is.min + is.size() * opposite).distance(at.min + at.size() * opposite) < 0.1, "{theme:?}: {corner:?}: the other corner stays");
            assert_eq!(elsewhere(&mut h), others, "{theme:?}: this diagram alone");
            let now = node_bounds(&h, &node);
            undo(&mut h);
            assert_eq!(node_bounds(&h, &node), was, "{theme:?}: one undo step");
            redo(&mut h);
            assert_eq!(node_bounds(&h, &node), now, "{theme:?}");
        }
        for (width, height, zoom) in [(20, 20, 1.0), (20, 400, 2.0), (480, 20, 1.0), (60, 50, 1.0), (10_000, 10_000, 0.1), (10_000, 10_000, 4.0)] {
            agent(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": height }));
            h.state_mut().canvas.zoom = zoom;
            h.run();
            let (at, drawn) = (rect_of(&h, &node_id(&node)), look(&h, &node));
            let wanted = (BOUNDARY_LINE * zoom).min(width.min(height) as f32 * zoom / 10.0).max(1.0);
            assert!((drawn.width - wanted).abs() < 0.01, "{theme:?}: {width} by {height} at {zoom}: {drawn:?}, {wanted}");
            for (text, r) in text_boxes(&h).into_iter().filter(|(t, _)| t.starts_with("«cl") || t.starts_with('D')) {
                assert!(r.left() > at.left() || !at.intersects(r), "{theme:?}: {text} at {r:?} in {at:?}");
            }
            let kept = read(&mut h, &lending);
            assert_eq!(read(&mut reopened(&h), &lending), kept, "{theme:?}: opened again");
        }
        h.state_mut().canvas.zoom = 1.0;
        assert!(has_id(&h, &node_id(&node)) && !has_id(&h, &node_id(&other)), "{theme:?}");
    });
}

fn refits(h: &mut Window, made: &BTreeMap<&'static str, String>, desk: &str) -> Vec<(&'static str, Json)> {
    let profile = run(h, "uml.profile.add", json!({ "name": "Access" }));
    let system = run(h, "uml.stereotype.add", json!({ "profile": profile, "name": "System", "extends": ["Class"] }));
    let level = run(h, "uml.attribute.add", json!({ "class": system, "name": "level" }));
    agent(h, "uml.profile.apply", json!({ "package": made["Services"], "profile": profile }));
    let mut all = vec![
        ("uml.stereotype.apply", json!({ "element": desk, "stereotype": system })),
        ("uml.stereotype.set-value", json!({ "element": desk, "stereotype": system, "property": level, "values": ["high"] })),
        ("uml.template-parameter.add", json!({ "classifier": desk, "name": "T", "kind": "class" })),
        ("uml.class.rename", json!({ "class": desk, "name": "The desk at the entrance of the city library of Ljubljana" })),
    ];
    all.extend((0..14).map(|i| ("uml.attribute.add", json!({ "class": desk, "name": format!("shelf{i}") }))));
    all.extend((0..6).map(|i| ("uml.operation.add", json!({ "class": desk, "name": format!("open{i}") }))));
    all
}

#[test]
fn a_boundary_keeps_its_place_and_size_whatever_its_class_gains() {
    in_both_appearances(|theme| {
        let (Systems { mut h, made, desk, lending, returns, classes, .. }, nodes) = boundaries(theme);
        agent(&mut h, "diagram.resize", json!({ "node": nodes[0], "width": 90, "height": 30 }));
        let steps = refits(&mut h, &made, &desk);
        let bounds = |h: &Window| [&nodes[0], &nodes[1]].map(|n| node_bounds(h, n));
        let (kept, card) = (bounds(&h), node_in(&read(&mut h, &classes), &desk)["height"].as_f64().unwrap());
        for (cmd, params) in steps {
            agent(&mut h, cmd, params.clone());
            assert_eq!(bounds(&h), kept, "{theme:?}: {cmd} {params}");
            let drawn = rect_of(&h, &node_id(&nodes[0]));
            assert_eq!((drawn.width(), drawn.height()), (90.0, 30.0), "{theme:?}: {cmd}: drawn as it is kept");
        }
        for d in [&lending, &returns] {
            open(&mut h, d);
            let texts = on_diagram(&h);
            assert!(!texts.iter().any(|t| ["shelf", "open", "System", "number"].iter().any(|own| t.contains(own))), "{theme:?}: {texts:?}");
        }
        let grown = node_in(&read(&mut h, &classes), &desk)["height"].as_f64().unwrap();
        assert!(grown > card + 300.0, "{theme:?}: the card fits itself: {card}, {grown}");
        select(&mut h, &[&desk]);
        let add = reached_in_properties(&mut h, "workspace.properties.attributes.add");
        click(&mut h, add);
        retype(&mut h, "opens");
        tap(&mut h, Key::Enter);
        assert_eq!(bounds(&h), kept, "{theme:?}: added in Properties");
        assert!(uml_of(h.state()).inline.is_none(), "{theme:?}: no row is written in a boundary");
    });
}

#[test]
fn a_new_name_shows_wherever_the_system_does() {
    for what in ["class", "component"] {
        let Systems { mut h, desk, kiosk, lend, lending, returns, classes, card, .. } = systems(ThemeKind::Light);
        let (system, mut last) = if what == "class" { (desk, "Desk".to_string()) } else { (kiosk, "Member services".to_string()) };
        agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": system }));
        let nodes = [&lending, &returns].map(|d| place(&mut h, d, &system, 60, 40));
        h.run();
        let typed_in = |h: &mut Window, name: &str| {
            assert!(has_id(h, RENAME), "{what}: the field of its name");
            retype(h, name);
            tap(h, Key::Enter);
        };
        let by_double_click = |h: &mut Window, name: &str| {
            let at = rect_of(h, &name_id(&nodes[0])).center();
            double_click(h, at);
            typed_in(h, name);
        };
        let by_key = |h: &mut Window, name: &str| {
            let at = on(h, &nodes[0], vec2(300.0, 300.0));
            click(h, at);
            tap(h, Key::F2);
            typed_in(h, name);
        };
        let by_models = |h: &mut Window, name: &str| {
            press(h, &row(&system));
            tap(h, Key::F2);
            assert!(has_id(h, "workspace.explorer.rename") && !has_id(h, RENAME), "{what}: in Models alone");
            retype(h, name);
            tap(h, Key::Enter);
        };
        let by_properties = |h: &mut Window, name: &str| {
            select(h, &[&system]);
            press(h, "workspace.properties.name");
            retype(h, name);
            tap(h, Key::Enter);
        };
        let by_agent = |h: &mut Window, name: &str| _ = agent(h, &format!("uml.{what}.rename"), json!({ what: system, "name": name }));
        let by_card = |h: &mut Window, name: &str| {
            open(h, &classes);
            let at = rect_of(h, &node_id(&card)).min + vec2(60.0, 40.0);
            double_click(h, at);
            typed_in(h, name);
        };
        type Way<'a> = (&'a str, &'a dyn Fn(&mut Window, &str));
        let mut ways: Vec<Way> = vec![
            ("Front desk", &by_double_click),
            ("Counter", &by_key),
            ("Help point", &by_models),
            ("受付", &by_properties),
            ("Reception", &by_agent),
        ];
        if what == "class" {
            ways.push(("Lobby", &by_card));
        }
        let mut stored = Vec::new();
        for (name, way) in ways {
            let before = rows_now(&h);
            way(&mut h, name);
            assert_eq!(undo_label(&h), Some(format!("Rename {what}")), "{what}: {name}");
            stored.push((name_of(&h, &system), h.state().session.as_ref().unwrap().doc().alive().count()));
            for (d, node) in [(&returns, &nodes[1]), (&lending, &nodes[0])] {
                open(&mut h, d);
                assert_eq!(shown(&h, node), name, "{what}");
            }
            if what == "class" {
                assert_eq!(node_in(&read(&mut h, &classes), &system)["title"], json!(name));
            }
            select(&mut h, &[&system]);
            let texts = painted(&h);
            assert!(texts.iter().filter(|t| *t == name).count() >= 3, "{name} on the canvas, in Models and in Properties: {texts:?}");
            select(&mut h, &[&lend]);
            let texts = painted(&h);
            assert!(texts.iter().filter(|t| *t == name).count() >= 3, "{name} among the subjects of the goal: {texts:?}");
            let drawn = on_diagram(&h);
            assert!(drawn.iter().any(|t| t == name) && !drawn.contains(&last), "{last} is gone: {drawn:?}");
            assert!(search_found(&h, name).iter().any(|(label, _)| label == name), "{name} is found");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{name}: one undo step");
            redo(&mut h);
            last = name.into();
        }
        assert!(stored.iter().all(|(_, count)| *count == stored[0].1), "every way changes the name alone: {stored:?}");
    }
}

#[test]
fn a_name_typed_on_a_boundary_is_refused_there() {
    in_both_appearances(|theme| {
        let (Systems { mut h, made, desk, kiosk, lend, lending, .. }, [node, _]) = boundaries(theme);
        let other = place(&mut h, &lending, &kiosk, 60, 460);
        place(&mut h, &lending, &lend, 70, 110);
        h.state_mut().canvas.pan = vec2(0.0, -60.0);
        h.run();
        for (node, element, old) in [(&node, &desk, "Desk"), (&other, &kiosk, "Member services")] {
            for (i, refused) in ["", "   ", "Loan", "loan"].into_iter().enumerate() {
                if i % 2 == 0 {
                    let at = on(&h, node, vec2(430.0, 90.0));
                    double_click(&mut h, at);
                } else {
                    let at = on(&h, node, vec2(430.0, 20.0));
                    click(&mut h, at);
                    tap(&mut h, Key::F2);
                }
                let (field, at) = (rect_of(&h, RENAME), rect_of(&h, &node_id(node)));
                assert!(field.min.distance(at.min + NAME_AT - vec2(4.0, 2.0)) < 0.6 && at.contains_rect(field), "{theme:?}: {field:?} in {at:?}");
                let before = revision(&h);
                retype(&mut h, refused);
                tap(&mut h, Key::Enter);
                let why =
                    h.state().canvas.rename.as_ref().and_then(|r| r.refused.clone()).unwrap_or_else(|| panic!("{theme:?}: {refused:?} is taken"));
                assert_eq!(revision(&h), before, "{theme:?}");
                assert!(painted(&h).contains(&why) && !cut_short(&h).contains(&why), "{theme:?}: {why} is whole");
                let said = text_boxes(&h).into_iter().find(|(t, _)| *t == why).unwrap().1;
                let tint = Color32::from(palette(theme.is_dark()).amber_tint);
                let ground = rect_shapes(&h).into_iter().find(|(r, fill, _)| *fill == tint && r.contains_rect(said));
                assert!(ground.is_some_and(|(r, ..)| !r.intersects(field)), "{theme:?}: {why} reads over a goal under the name: {ground:?}");
                tap(&mut h, Key::Escape);
                assert_eq!((shown(&h, node).as_str(), revision(&h)), (old, before), "{theme:?}: the old name of {element}");
            }
        }
        assert_eq!(name_of(&h, &made["Loan"]), "Loan", "{theme:?}");
    });
}

#[test]
fn a_long_name_ends_in_an_ellipsis_inside_the_rectangle() {
    in_both_appearances(|theme| {
        let (Systems { mut h, desk, kiosk, lending, returns, .. }, [node, _]) = boundaries(theme);
        with_japanese_and_chinese(&mut h);
        let other = place(&mut h, &lending, &kiosk, 60, 460);
        for long in [LONG, JAPANESE, CHINESE] {
            let names = [long.to_string(), format!("{long}2")];
            agent(&mut h, "uml.class.rename", json!({ "class": desk, "name": names[0] }));
            agent(&mut h, "uml.component.rename", json!({ "component": kiosk, "name": names[1] }));
            for (node, name, width, height) in
                [(&node, &names[0], 480, 400), (&other, &names[1], 300, 120), (&other, &names[1], 20, 20), (&other, &names[1], 60, 45)]
            {
                agent(&mut h, "diagram.resize", json!({ "node": node, "width": width, "height": height }));
                select(&mut h, &[]);
                let (at, label) = (rect_of(&h, &node_id(node)), rect_of(&h, &name_id(node)));
                assert!(at.expand(0.1).contains_rect(label) && label.is_positive(), "{theme:?}: {label:?} in {at:?}");
                if width > 200 {
                    assert_eq!((shown(&h, node), cut_short(&h).contains(name)), (name.clone(), true), "{theme:?}: it ends in an ellipsis");
                    assert!((label.height() - 26.0).abs() < 2.0 && label.right() < at.right() - 20.0, "{theme:?}: one line: {label:?} in {at:?}");
                }
                assert_eq!(said(&h, &name_id(node)).map(|s| s.0), Some(name.clone()), "{theme:?}: a screen reader reads it whole");
                let written = painted(&h).iter().filter(|t| *t == name).count();
                let whole = hovered(&mut h, label.center()).iter().filter(|t| *t == name).count();
                assert_eq!(whole, written + 1, "{theme:?}: on hover, {width} by {height}");
            }
            agent(&mut h, "diagram.resize", json!({ "node": other, "width": 300, "height": 120 }));
            select(&mut h, &[]);
            let (beside, written) = (on(&h, &other, vec2(150.0, 100.0)), painted(&h).iter().filter(|t| **t == names[1]).count());
            let there = hovered(&mut h, beside).iter().filter(|t| **t == names[1]).count();
            assert_eq!(there, written, "{theme:?}: not in its empty inside");
        }
        agent(&mut h, "uml.class.rename", json!({ "class": desk, "name": "Front desk" }));
        let times = |h: &mut Window| {
            let at = rect_of(h, &name_id(&node)).center();
            hovered(h, at).iter().filter(|t| *t == "Front desk").count()
        };
        let count = times(&mut h);
        h.state_mut().canvas.zoom = 0.3;
        h.run_steps(3);
        assert_eq!(times(&mut h), count + 1, "{theme:?}: only from afar the hover says a name that is whole");
        open(&mut h, &returns);
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
    });
}

fn default_swatch(h: &Window, group: &str) -> Color32 {
    let at = rect_of(h, &format!("workspace.appearance.{group}.diagram")).center();
    let filled =
        |s: &egui::Shape| if let egui::Shape::Circle(c) = s { (c.fill.a() > 0 && c.center.distance(at) < 0.5).then_some(c.fill) } else { None };
    painted_in_order(h).iter().find_map(filled).unwrap()
}

fn marked(h: &Window, theme: ThemeKind) -> Vec<usize> {
    let tint = Color32::from(palette(theme.is_dark()).accent_tint);
    let at = |i: usize| rect_of(h, &format!("workspace.appearance.border-width.{i}"));
    (0..4).filter(|i| rect_shapes(h).iter().any(|(r, fill, _)| r.min.distance(at(*i).min) < 0.5 && *fill == tint)).collect()
}

#[test]
fn a_boundary_takes_colours_and_a_width_of_its_own() {
    in_both_appearances(|theme| {
        let (Systems { mut h, desk, lending, returns, classes, .. }, nodes) = boundaries(theme);
        let elsewhere = |h: &mut Window| [&returns, &classes].map(|d| read(h, d));
        let others = elsewhere(&mut h);
        h.state_mut().state.show_panel(Panel::Appearance);
        let seen = |h: &mut Window, node: &str| {
            select(h, &[]);
            let found = (look(h, node), name_ink(h, node));
            select(h, &[&desk]);
            found
        };
        let colour = |hex: &str| Color32::from_hex(hex).unwrap();
        let p = palette(theme.is_dark());
        let ink = Color32::from(p.text);
        assert_eq!(seen(&mut h, &nodes[0]), (plain(theme), ink), "{theme:?}: nothing behind it, the canvas shows through");
        assert_eq!(marked(&h, theme), Vec::<usize>::new(), "{theme:?}: none of the four until it is given one");
        assert_eq!(look(&h, &nodes[0]).ink, Color32::from(p.accent), "{theme:?}: selected");
        let defaults = ["fill", "border", "text"].map(|group| default_swatch(&h, group));
        assert_eq!(defaults, [p.canvas, p.text_secondary, p.text].map(Color32::from), "{theme:?}: the defaults are what it is drawn with");
        let on_fill = Color32::from(palette(false).text);
        let mut looks = vec![(plain(theme), ink)];
        for swatch in ["fill.2", "border.2", "text.1", "border-width.3"] {
            let (was, text) = looks[looks.len() - 1];
            let is = match swatch {
                "fill.2" => (Look { fill: Some(colour("#EBF0FE")), ..was }, on_fill),
                "border.2" => (Look { ink: colour("#A9D3C2"), ..was }, text),
                "text.1" => (was, colour("#C25E0A")),
                _ => (Look { width: 3.0, ..was }, text),
            };
            press(&mut h, &format!("workspace.appearance.{swatch}"));
            assert_eq!((notice(&h), seen(&mut h, &nodes[0])), (None, is), "{theme:?}: {swatch}");
            looks.push(is);
        }
        assert_eq!(marked(&h, theme), [3], "{theme:?}");
        let (_, grey) = written(&h, "«class»", rect_of(&h, &node_id(&nodes[0])).min + KEYWORD_AT).unwrap();
        assert_eq!(grey, Color32::from(palette(false).text_secondary), "{theme:?}: the keyword reads on a light ground");
        assert_eq!(elsewhere(&mut h), others, "{theme:?}: this diagram alone");
        for was in looks[..4].iter().rev() {
            undo(&mut h);
            assert_eq!(seen(&mut h, &nodes[0]), *was, "{theme:?}: undone");
        }
        for is in &looks[1..] {
            redo(&mut h);
            assert_eq!(seen(&mut h, &nodes[0]), *is, "{theme:?}: redone");
        }
        let kept = read(&mut h, &lending);
        let mut again = reopened(&h);
        open(&mut again, &lending);
        assert_eq!((read(&mut again, &lending), look(&again, &nodes[0])), (kept, looks[4].0), "{theme:?}: opened again");
    });
}

#[test]
fn a_boundary_without_a_fill_reads_on_the_fill_of_the_one_around_it() {
    in_both_appearances(|theme| {
        let Systems { mut h, lending, desk, kiosk, .. } = systems(theme);
        let inner = sized(&mut h, &lending, &desk, (100, 100), (300, 240));
        let outer = sized(&mut h, &lending, &kiosk, (40, 40), (560, 440));
        h.run();
        let drawn = |h: &Window| {
            let words = [("«class»", KEYWORD_AT), ("Desk", NAME_AT)].map(|(text, by)| written(h, text, on(h, &inner, by)).expect("its words").1);
            (look(h, &inner), words)
        };
        let inks = |dark: bool, fill: Option<Color32>| {
            let p = palette(dark);
            (Look { ink: p.text_secondary.into(), fill, width: BOUNDARY_LINE }, [p.text_secondary, p.text].map(Color32::from))
        };
        let fill = |h: &mut Window, node: &str, hex: &str| {
            agent(h, "diagram.style", json!({ "ids": [node], "fill": hex }));
            h.run();
        };
        assert_eq!(drawn(&h), inks(theme.is_dark(), None), "{theme:?}: neither has a fill");
        for (hex, dark) in [("#EBF0FE", false), ("#1B2430", true)] {
            fill(&mut h, &outer, hex);
            assert_eq!(drawn(&h), inks(dark, None), "{theme:?}: on {hex}");
        }
        fill(&mut h, &inner, "#EBF0FE");
        let (own, words) = drawn(&h);
        assert_eq!((own.fill, words), (Some(Color32::from_hex("#EBF0FE").unwrap()), inks(false, None).1), "{theme:?}: on its own fill");
    });
}

#[test]
fn a_boundary_without_a_fill_keeps_its_ink_under_a_filled_one_in_front() {
    in_both_appearances(|theme| {
        let Systems { mut h, lending, desk, kiosk, .. } = systems(theme);
        let under = sized(&mut h, &lending, &desk, (40, 40), (560, 440));
        let over = sized(&mut h, &lending, &kiosk, (50, 64), (300, 160));
        h.run();
        let drawn = |h: &Window| (look(h, &under), written(h, "Desk", on(h, &under, NAME_AT)).expect("its name").1);
        let plain = (plain(theme), Color32::from(palette(theme.is_dark()).text));
        assert_eq!(drawn(&h), plain, "{theme:?}: neither has a fill");
        for hex in ["#EBF0FE", "#1B2430"] {
            agent(&mut h, "diagram.style", json!({ "ids": [over], "fill": hex }));
            h.run();
            assert_eq!(drawn(&h), plain, "{theme:?}: {hex} in front of its name");
        }
    });
}

#[test]
fn an_actor_in_a_boundary_reads_on_the_fill_behind_it() {
    in_both_appearances(|theme| {
        let Full { s: Systems { mut h, lending, kiosk, .. }, frame, stick, .. } = full(theme);
        let own = palette(theme.is_dark());
        let drawn = |h: &Window| {
            let (_, limbs, face, _) = head(h, &stick);
            [limbs, face, name_ink(h, &stick)]
        };
        let inks = |p: &archforge_ui_egui::ux::Palette| [p.text, p.surface, p.text].map(Color32::from);
        let fill = |h: &mut Window, node: &str, hex: &str| {
            agent(h, "diagram.style", json!({ "ids": [node], "fill": hex }));
            h.run();
        };
        assert_eq!(drawn(&h), inks(own), "{theme:?}: nothing behind it");
        for (hex, dark) in [("#EBF0FE", false), ("#1B2430", true)] {
            fill(&mut h, &frame, hex);
            assert_eq!(drawn(&h), inks(palette(dark)), "{theme:?}: on {hex}");
        }
        let over = place(&mut h, &lending, &kiosk, 70, 200);
        h.run();
        assert_eq!(drawn(&h), inks(palette(true)), "{theme:?}: a boundary with no fill lets the one below through");
        fill(&mut h, &over, "#EBF0FE");
        assert_eq!(drawn(&h), inks(palette(false)), "{theme:?}: on the upper of two");
        agent(&mut h, "diagram.style", json!({ "ids": [stick], "text": "#C25E0A", "fill": "#FDEBD3" }));
        h.run();
        let [limbs, ..] = inks(palette(false));
        assert_eq!(
            drawn(&h),
            [limbs, Color32::from_hex("#FDEBD3").unwrap(), Color32::from_hex("#C25E0A").unwrap()],
            "{theme:?}: its own colours win"
        );
        undo(&mut h);
        agent(&mut h, "diagram.move", json!({ "nodes": [stick], "dx": 700, "dy": 200 }));
        h.run();
        assert_eq!(drawn(&h), inks(own), "{theme:?}: outside both");
    });
}

fn canvas_ids(h: &Window) -> Vec<String> {
    ids(h).into_iter().filter(|i| i.starts_with("workspace.canvas.") && !i.starts_with("workspace.canvas.status")).collect()
}

#[test]
fn a_boundary_selected_shows_its_system_and_no_control_of_a_class_card() {
    in_both_appearances(|theme| {
        let (Systems { mut h, made, desk, kiosk, lending, .. }, [node, _]) = boundaries(theme);
        for step in refits(&mut h, &made, &desk) {
            agent(&mut h, step.0, step.1);
        }
        agent(&mut h, "uml.class.rename", json!({ "class": desk, "name": "Desk" }));
        h.state_mut().explorer.expanded.remove(&id(&desk));
        let other = place(&mut h, &lending, &kiosk, 60, 460);
        h.state_mut().canvas.pan = vec2(0.0, -60.0);
        h.run();
        let panel = |h: &Window| -> Vec<String> {
            let left = rect_of(h, "workspace.properties.name").left() - 40.0;
            text_boxes(h).into_iter().filter(|(_, r)| r.left() >= left).map(|(t, _)| t).collect()
        };
        for (element, node, header) in [(&desk, &node, "Class"), (&kiosk, &other, "Component")] {
            let away = empty(&h);
            press(&mut h, &row(element));
            assert_eq!(look(&h, node).ink, Color32::from(palette(theme.is_dark()).accent), "{theme:?}: chosen in Models it is marked");
            let from_models = panel(&h);
            assert!(from_models.iter().any(|t| t == header), "{theme:?}: {from_models:?}");
            click(&mut h, away);
            let inside = on(&h, node, vec2(430.0, 200.0));
            click(&mut h, inside);
            assert_eq!((selected(&h), panel(&h)), (vec![element.clone()], from_models), "{theme:?}");
            let shown = canvas_ids(&h);
            let own = [format!("{}.", node_id(node)), node_id(node)];
            let controls: Vec<&String> = shown
                .iter()
                .filter(|i| !(i.starts_with("workspace.canvas.node.") || i.starts_with("workspace.canvas.edge.")))
                .filter(|i| !i.starts_with("workspace.canvas.resize.") && *i != "workspace.canvas.adorn.link")
                .collect();
            assert_eq!(controls, Vec::<&String>::new(), "{theme:?}: {shown:?}");
            let parts: Vec<&String> = shown.iter().filter(|i| own.iter().any(|o| i.starts_with(o))).collect();
            assert_eq!(parts.len(), 2, "{theme:?}: itself and its name: {parts:?}");
            right_click(&mut h, inside);
            for (key, label) in
                [("open", "Open in Models"), ("generate", "Generate…"), ("remove", "Remove from this diagram"), ("delete", "Delete from the model…")]
            {
                assert_eq!(said(&h, &format!("workspace.canvas.menu.{key}")).map(|s| (s.0, s.1)), Some((label.into(), false)), "{theme:?}");
            }
            let menu: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.canvas.menu.")).collect();
            assert_eq!(menu.len(), 4, "{theme:?}: no row of a class card's own: {menu:?}");
            tap(&mut h, Key::Escape);
            let before = rows_now(&h);
            select(&mut h, &[element]);
            on_canvas(&mut h);
            key(&mut h, Key::Enter, Modifiers::COMMAND);
            key(&mut h, Key::Enter, Modifiers::COMMAND | Modifiers::SHIFT);
            for pressed in [Key::Enter, Key::Space, Key::Tab] {
                on_canvas(&mut h);
                tap(&mut h, pressed);
            }
            assert!(uml_of(h.state()).inline.is_none() && h.state().canvas.rename.is_none(), "{theme:?}: nothing opens");
            assert_eq!(rows_now(&h), before, "{theme:?}");
        }
    });
}

fn alive(h: &Window, element: &str) -> bool {
    h.state().session.as_ref().unwrap().doc().by_uuid(id(element)).is_some()
}

#[test]
fn a_boundary_taken_off_keeps_its_system_and_what_stands_in_it() {
    in_both_appearances(|theme| {
        let Full { s, frame, first, second, stick, note } = full(theme);
        let Systems { mut h, desk, lending, classes, .. } = s;
        linked(&mut h, &lending, [&note, &frame]);
        let on_classes = read(&mut h, &classes);
        let before = rows_now(&h);
        let by_menu = |h: &mut Window| {
            let at = on(h, &frame, vec2(430.0, 60.0));
            right_click(h, at);
            press(h, "workspace.canvas.menu.remove");
        };
        let by_key = |h: &mut Window| {
            select(h, &[&desk]);
            on_canvas(h);
            tap(h, Key::Delete);
        };
        let by_agent = |h: &mut Window| _ = agent(h, "diagram.unplace", json!({ "nodes": [frame] }));
        let ways: [&dyn Fn(&mut Window); 3] = [&by_menu, &by_key, &by_agent];
        for (i, way) in ways.into_iter().enumerate() {
            way(&mut h);
            let left: Vec<String> = read(&mut h, &lending).iter().map(|n| n["id"].as_str().unwrap().to_string()).collect();
            assert!([&first, &second, &stick, &note].iter().all(|n| left.contains(n)) && left.len() == 4, "{theme:?}: way {i}: {left:?}");
            assert_eq!((lines(&mut h, &lending).len(), read(&mut h, &classes)), (0, on_classes.clone()), "{theme:?}: way {i}");
            assert!(alive(&h, &desk) && has_id(&h, &row(&desk)), "{theme:?}: way {i}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}: way {i}: one undo step");
        }
    });
}

#[test]
fn deleting_a_system_that_diagrams_show_asks_first() {
    in_both_appearances(|theme| {
        for what in ["class", "component"] {
            let Systems { mut h, made, desk, kiosk, lending, returns, .. } = systems(theme);
            let (system, name, diagrams) = if what == "class" { (desk, "Desk", 3) } else { (kiosk, "Member services", 2) };
            let nodes = [&lending, &returns].map(|d| place(&mut h, d, &system, 60, 40));
            let scan = goal(&mut h, &system, "Scan the book");
            place(&mut h, &lending, &scan, 120, 140);
            let by_menu = |h: &mut Window| {
                let at = on(h, &nodes[0], vec2(430.0, 60.0));
                right_click(h, at);
                press(h, "workspace.canvas.menu.delete");
            };
            let by_keys = |h: &mut Window| {
                let at = on(h, &nodes[0], vec2(430.0, 60.0));
                click(h, at);
                key(h, Key::Delete, Modifiers::SHIFT);
            };
            let by_models = |h: &mut Window| delete_in_models(h, id(&system));
            let before = rows_now(&h);
            let ways: [&dyn Fn(&mut Window); 3] = [&by_menu, &by_keys, &by_models];
            for (i, way) in ways.into_iter().enumerate() {
                way(&mut h);
                assert_eq!(delete_title(&h), format!("Delete {name} from the model?"), "{theme:?}: way {i}");
                let says = painted(&h);
                let counted = format!("{diagrams} diagrams");
                assert!(says.iter().any(|t| t.contains(&counted)), "{theme:?}: way {i}: {says:?}");
                assert!(says.iter().any(|t| t.contains("1 use case goes with it")), "{theme:?}: way {i}: {says:?}");
                press(&mut h, "workspace.explorer.delete.cancel");
                assert_eq!(rows_now(&h), before, "{theme:?}: way {i} called off");
                way(&mut h);
                press(&mut h, "workspace.explorer.delete.confirm");
                assert!(!alive(&h, &system) && read(&mut h, &lending).is_empty() && read(&mut h, &returns).is_empty(), "{theme:?}: way {i}");
                assert!(alive(&h, &made["Services"]), "{theme:?}: way {i}");
                undo(&mut h);
                assert_eq!(rows_now(&h), before, "{theme:?}: way {i} taken back in one step");
            }
        }
    });
}

#[test]
fn a_system_moved_to_another_owner_keeps_its_boundaries() {
    let (Systems { mut h, made, desk, kiosk, lend, lending, returns, classes, .. }, nodes) = boundaries(ThemeKind::Light);
    place(&mut h, &lending, &kiosk, 600, 40);
    agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": desk }));
    agent(&mut h, "diagram.style", json!({ "ids": [nodes[0]], "fill": "#EBF0FE", "stroke": "#A9D3C2", "text": "#C25E0A", "line": 3 }));
    agent(&mut h, "diagram.resize", json!({ "node": nodes[1], "width": 610, "height": 130 }));
    let figures = |h: &mut Window| {
        let on = [&lending, &returns, &classes].map(|d| (read(h, d), lines(h, d)));
        (on, look(h, &nodes[0]), rect_of(h, &node_id(&nodes[0])), rect_of(h, &name_id(&nodes[0])))
    };
    h.run();
    let kept = figures(&mut h);
    for (command, key, element, owners) in
        [("uml.class.move", "class", &desk, vec![&made["Rooms"]]), ("uml.component.move", "component", &kiosk, vec![&made["Shop"], &made["Rooms"]])]
    {
        for owner in owners {
            let before = rows_now(&h);
            agent(&mut h, command, json!({ key: element, "package": owner }));
            assert_ne!(rows_now(&h), before);
            assert_eq!(figures(&mut h), kept, "{command} to {owner}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before);
        }
    }
    let before = rows_now(&h);
    agent(&mut h, "uml.classifier.set-owner", json!({ "classifier": desk, "owner": made["Loan"] }));
    let nested = figures(&mut h);
    assert_eq!((&nested.0[..2], nested.1, nested.2, nested.3), (&kept.0[..2], kept.1, kept.2, kept.3), "nested in a class");
    undo(&mut h);
    assert_eq!(rows_now(&h), before);
}

#[test]
fn one_class_stands_as_a_card_and_as_a_boundary_apart() {
    in_both_appearances(|theme| {
        let (Systems { mut h, made, desk, lending, returns, classes, card, .. }, nodes) = boundaries(theme);
        agent(&mut h, "uml.association.add", json!({ "from": desk, "to": made["Loan"], "name": "keeps" }));
        place(&mut h, &classes, &made["Loan"], 500, 20);
        agent(&mut h, "diagram.connect-all", json!({ "diagram": classes }));
        let all = |h: &mut Window| [&lending, &returns, &classes].map(|d| (read(h, d), lines(h, d)));
        let steps = [
            (0, "diagram.move", json!({ "nodes": [nodes[0]], "dx": 40, "dy": 10 })),
            (0, "diagram.resize", json!({ "node": nodes[0], "width": 300, "height": 200 })),
            (0, "diagram.style", json!({ "ids": [nodes[0]], "fill": "#EBF0FE", "line": 3 })),
            (0, "diagram.connect-all", json!({ "diagram": lending })),
            (0, "diagram.unplace", json!({ "nodes": [nodes[0]] })),
            (2, "diagram.move", json!({ "nodes": [card], "dx": 0, "dy": 200 })),
            (2, "diagram.resize", json!({ "node": card, "width": 320, "height": 300 })),
            (2, "diagram.style", json!({ "ids": [card], "fill": "#EBF0FE", "line": 3 })),
            (2, "diagram.unplace", json!({ "nodes": [card] })),
        ];
        for (at, command, params) in steps {
            let was = all(&mut h);
            agent(&mut h, command, params);
            let is = all(&mut h);
            for (i, (was, is)) in was.iter().zip(&is).enumerate() {
                let same_all = command == "diagram.connect-all";
                assert_eq!(was == is, i != at || same_all, "{theme:?}: {command}: diagram {i}");
            }
            if command != "diagram.connect-all" {
                undo(&mut h);
            }
            assert_eq!(all(&mut h), was, "{theme:?}: {command}");
        }
        assert!(!all(&mut h)[2].1.is_empty(), "{theme:?}: the line stands on the structure diagram alone");
        assert!(all(&mut h)[..2].iter().all(|(_, lines)| lines.is_empty()), "{theme:?}");
        open(&mut h, &classes);
        assert!(painted(&h).iter().any(|t| t.contains("number")), "{theme:?}: the card has its attribute: {:?}", painted(&h));
        let found = |h: &mut Window, element: &str| {
            open(h, &lending);
            assert!(!on_diagram(h).iter().any(|t| t.contains("number")), "{theme:?}: the boundary has none");
            let at = rect_of(h, &row(element)).center();
            right_click(h, at);
            press(h, "workspace.explorer.contextMenu.show");
            h.run();
            (h.state().canvas.active.unwrap().to_string(), on_diagram(h).iter().any(|t| t.contains("number")))
        };
        assert_eq!(found(&mut h, &desk), (lending.clone(), false), "{theme:?}: Show in diagram stays at the class's boundary");
        assert_eq!(found(&mut h, &made["number"]), (classes.clone(), true), "{theme:?}: and goes to the card that shows its attribute");
        agent(&mut h, "diagram.unplace", json!({ "nodes": [card] }));
        assert_eq!(found(&mut h, &made["number"]), (lending.clone(), false), "{theme:?}: with no card, to the boundary");
    });
}

#[test]
fn a_boundary_on_the_minimap_hides_nothing_in_it() {
    in_both_appearances(|theme| {
        let Full { s, frame, .. } = full(theme);
        let Systems { mut h, .. } = s;
        select(&mut h, &[]);
        let map = rect_of(&h, "workspace.minimap");
        let accent = Color32::from(palette(theme.is_dark()).accent);
        let marks: Vec<egui::epaint::RectShape> = painted_in_order(&h)
            .into_iter()
            .filter_map(|s| if let egui::Shape::Rect(r) = s { (map.contains_rect(r.rect) && r.rect != map).then_some(r) } else { None })
            .collect();
        let size = node_bounds(&h, &frame);
        let shaped = |r: &egui::epaint::RectShape| (r.rect.width() / r.rect.height() - (size.width / size.height) as f32).abs() < 0.1;
        let outline: Vec<_> = marks.iter().filter(|r| r.stroke.width > 0.0 && r.fill.a() == 0 && r.stroke.color == accent && shaped(r)).collect();
        let [one] = outline[..] else { panic!("{theme:?}: one outline: {marks:?}") };
        let inside = marks.iter().filter(|r| r.fill.a() > 0 && one.rect.expand(0.5).contains_rect(r.rect) && r.rect != one.rect).count();
        assert!(inside >= 3, "{theme:?}: the goals and the actor show in it: {marks:?}");
        assert!(!marks.iter().any(|r| r.fill.a() > 0 && same(r.rect, one.rect)), "{theme:?}: {marks:?}");
    });
}

#[test]
fn an_older_version_shows_its_boundaries_to_look_at() {
    in_both_appearances(|theme| {
        let (Systems { mut h, desk, lending, .. }, [node, _]) = boundaries(theme);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let (earlier, drawn) = (rows_now(&h), rectangle(&h, &node).1);
        agent(&mut h, "uml.class.rename", json!({ "class": desk, "name": "Counter" }));
        agent(&mut h, "diagram.resize", json!({ "node": node, "width": 200, "height": 100 }));
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}");
        open(&mut h, &lending);
        assert_eq!((look(&h, &node), shown(&h, &node).as_str()), (drawn, "Desk"), "{theme:?}: as it was then");
        assert_eq!(rect_of(&h, &node_id(&node)).size(), vec2(480.0, 400.0), "{theme:?}");
        let held = rows_now(&h);
        let card = rect_of(&h, &node_id(&node));
        for at in [card.center(), rect_of(&h, &name_id(&node)).center()] {
            click(&mut h, at);
            for pressed in [Key::ArrowLeft, Key::Delete, Key::F2] {
                tap(&mut h, pressed);
            }
            key(&mut h, Key::Delete, Modifiers::SHIFT);
            drag(&mut h, at, at + vec2(40.0, 40.0));
            double_click(&mut h, at);
            assert!(h.state().canvas.rename.is_none() && !has_id(&h, RENAME), "{theme:?}: no name opens");
            right_click(&mut h, at);
            for i in ids(&h).into_iter().filter(|i| i.starts_with("workspace.canvas.menu.") && !i.ends_with(".open")) {
                press(&mut h, &i);
            }
            tap(&mut h, Key::Escape);
        }
        drag(&mut h, card.right_bottom(), card.right_bottom() + vec2(60.0, 60.0));
        assert_eq!((rows_now(&h), notice(&h)), (held, None), "{theme:?}");
        assert!(h.state().explorer.delete.is_none(), "{theme:?}: nothing asks to delete");
    });
}

#[test]
fn arrange_keeps_every_figure_of_a_diagram_with_boundaries() {
    let Full { s, frame, first, second, stick, note } = full(ThemeKind::Light);
    let Systems { mut h, kiosk, lending, returns, desk, .. } = s;
    let other = place(&mut h, &lending, &kiosk, 400, 300);
    place(&mut h, &returns, &desk, 10, 10);
    linked(&mut h, &lending, [&note, &second]);
    agent(&mut h, "diagram.resize", json!({ "node": other, "width": 700, "height": 90 }));
    let (before, elsewhere) = (rows_now(&h), read(&mut h, &returns));
    let sizes = |h: &Window| [&frame, &other, &first, &second, &stick, &note].map(|n| node_bounds(h, n)).map(|b| (b.width, b.height));
    let size = sizes(&h);
    for way in ["the tool", "an agent"] {
        if way == "the tool" {
            press(&mut h, "workspace.tools.arrange");
        } else {
            agent(&mut h, "diagram.arrange", json!({ "diagram": lending }));
        }
        assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Arrange diagram")), "{way}");
        assert_eq!((read(&mut h, &lending).len(), lines(&mut h, &lending).len()), (6, 1), "{way}: no shape is lost");
        assert_eq!((sizes(&h), read(&mut h, &returns)), (size, elsewhere.clone()), "{way}: each keeps its size, this diagram alone");
        for node in [&frame, &other, &first, &second, &stick, &note] {
            let b = node_bounds(&h, node);
            assert!(b.x.is_finite() && b.y.is_finite(), "{way}: {b:?}");
        }
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{way}: one undo step");
    }
}

#[test]
fn the_keys_reach_a_boundary_out_of_sight() {
    let (Systems { mut h, desk, lending, .. }, [node, _]) = boundaries(ThemeKind::Light);
    let whole = node_id(&node);
    for away in [vec2(0.0, -5000.0), vec2(0.0, 5000.0), vec2(-5000.0, 0.0)] {
        h.state_mut().canvas.pan = Vec2::ZERO;
        h.run();
        let inside = on(&h, &node, vec2(300.0, 300.0));
        click(&mut h, inside);
        assert_eq!(selected(&h), std::slice::from_ref(&desk));
        wheel(&mut h, away);
        assert!(!has_id(&h, &whole), "out of sight");
        let was = node_bounds(&h, &node);
        tap(&mut h, Key::ArrowDown);
        key(&mut h, Key::ArrowRight, Modifiers::SHIFT);
        let is = node_bounds(&h, &node);
        assert_eq!((is.x - was.x, is.y - was.y), (10.0, 1.0));
        assert!(!has_id(&h, &whole), "the arrows leave the view");
        tap(&mut h, Key::F2);
        h.run_steps(2);
        assert!(in_sight(&h, RENAME), "F2 brings its name back");
        retype(&mut h, "Front desk");
        tap(&mut h, Key::Enter);
        assert_eq!(name_of(&h, &desk), "Front desk");
        undo(&mut h);
        wheel(&mut h, away);
        let before = rows_now(&h);
        tap(&mut h, Key::Delete);
        assert!(read(&mut h, &lending).is_empty(), "off the diagram");
        undo(&mut h);
        assert_eq!(rows_now(&h), before);
    }
}

#[test]
fn a_boundary_is_drawn_from_the_smallest_zoom_to_the_largest() {
    in_both_appearances(|theme| {
        let (Systems { mut h, desk, .. }, [node, _]) = boundaries(theme);
        select(&mut h, &[]);
        h.state_mut().canvas.minimap_open = false;
        let (least, most) = archforge_shell_api::canvas::ZOOM_RANGE;
        for zoom in [archforge_shell_api::canvas::FIT_LEAST, least, 0.3, 0.55, 1.0, 1.7, most] {
            h.state_mut().canvas.zoom = zoom;
            h.state_mut().canvas.pan = vec2(90.0, 90.0) - vec2(60.0, 40.0) * zoom;
            h.run();
            let (at, drawn) = (rect_of(&h, &node_id(&node)), look(&h, &node));
            let wanted = (BOUNDARY_LINE * zoom).max(1.0).min((400.0 * zoom / 10.0).max(1.0));
            assert!((drawn.width - wanted).abs() < 0.01 && drawn.fill.is_none(), "{theme:?} at {zoom}: {drawn:?}");
            assert!((at.width() - 480.0 * zoom).abs() < 0.6, "{theme:?} at {zoom}: {at:?}");
            let label = rect_of(&h, &name_id(&node));
            assert!(at.expand(0.6).contains_rect(label), "{theme:?} at {zoom}: {label:?} in {at:?}");
            assert_eq!(said(&h, &name_id(&node)).map(|s| s.0), Some("Desk".to_string()), "{theme:?} at {zoom}");
            let inside = at.intersect(rect_of(&h, "workspace.canvas").shrink(60.0)).center() + at.size().min(vec2(200.0, 200.0)) * 0.2;
            h.run_steps(40);
            click(&mut h, inside);
            assert_eq!(selected(&h), std::slice::from_ref(&desk), "{theme:?} at {zoom}: pressed inside");
            select(&mut h, &[]);
        }
    });
}

#[test]
fn a_boundary_of_a_diagram_an_agent_changes_follows_it() {
    let (Systems { mut h, desk, lending, .. }, [node, _]) = boundaries(ThemeKind::Light);
    let at = rect_of(&h, &name_id(&node)).center();
    double_click(&mut h, at);
    retype(&mut h, "Half typed");
    agent(&mut h, "diagram.move", json!({ "nodes": [node], "dx": 90, "dy": 30 }));
    agent(&mut h, "diagram.resize", json!({ "node": node, "width": 600, "height": 300 }));
    h.run();
    let (field, at) = (rect_of(&h, RENAME), rect_of(&h, &node_id(&node)));
    assert!(at.contains_rect(field) && (at.width(), at.height()) == (600.0, 300.0), "{field:?} in {at:?}");
    agent(&mut h, "diagram.unplace", json!({ "nodes": [node] }));
    h.run();
    assert!(!has_id(&h, RENAME) && h.state().canvas.rename.is_none(), "the field goes with its figure");
    assert_eq!((name_of(&h, &desk).as_str(), read(&mut h, &lending).len()), ("Half typed", 0), "and its text is taken, as for any figure");
}

#[test]
fn a_comparison_draws_both_sides_of_a_boundary() {
    use archforge_notations::differences::Area;
    in_both_appearances(|theme| {
        let (mut h, host) = versions_panel(theme);
        let library = run(&mut h, "uml.package.add", json!({ "name": "Library" }));
        let desk = run(&mut h, "uml.class.add", json!({ "package": library, "name": "Desk" }));
        let lend = goal(&mut h, &library, "Lend a book");
        let d = use_cases(&mut h, &library, "Lending");
        let [frame, first] =
            [(&desk, 0, 0), (&lend, 120, 110)].map(|(e, x, y)| run(&mut h, "diagram.place", json!({ "diagram": d, "element": e, "x": x, "y": y })));
        versions_answer(&mut h, &host, Ok(archforge_ui_egui::VersionsPage { versions: super::version_details::history(), more: false }));
        h.run_steps(2);
        let rows = rows_now(&h);
        answer_read(&mut h, &host, Ok(rows));
        super::compared(&mut h);
        agent(&mut h, "diagram.resize", json!({ "node": frame, "width": 420, "height": 300 }));
        super::version_details::list_still(&mut h);
        let change = archforge_ui_egui::testing::changes(h.state()).iter().find(|r| r.area == Area::Diagram && r.id.to_string() == frame).cloned();
        archforge_ui_egui::testing::open_change(h.state_mut(), change.unwrap());
        h.run_steps(2);
        super::version_details::frames_until(&mut h, |h| {
            !archforge_ui_egui::testing::reading_element(h.state()) && has_id(h, "workspace.change-view.before")
        });
        let grey = Color32::from(palette(theme.is_dark()).text_secondary);
        for (side, ratio) in [("before", 480.0 / 400.0), ("after", 420.0 / 300.0)] {
            let part = |node: &str| rect_of(&h, &format!("workspace.change-view.{side}.node.{node}"));
            let (at, goal) = (part(&frame), part(&first));
            assert!((at.width() / at.height() - ratio).abs() < 0.02 && at.contains_rect(goal), "{theme:?}: {side}: {at:?}, {goal:?}");
            let drawn = painted_in_order(&h).iter().any(
                |s| matches!(s, egui::Shape::Rect(r) if same(r.rect, at) && r.stroke.color == grey && r.corner_radius == egui::CornerRadius::ZERO && r.fill.a() == 0),
            );
            assert!(drawn, "{theme:?}: {side}: its rectangle, with nothing behind it");
        }
    });
}

#[test]
fn boundaries_speak_every_language() {
    for language in archforge_ui_egui::i18n::LANGUAGES.iter().map(|l| l.code) {
        let (Systems { mut h, desk, kiosk, .. }, [node, _]) = boundaries(ThemeKind::Light);
        h.state_mut().state.language = language.into();
        h.run();
        assert!(written(&h, "«class»", on(&h, &node, KEYWORD_AT)).is_some(), "{language}: the keyword is UML's in every language");
        let (from, to) = (rect_of(&h, &row(&desk)).center(), rect_of(&h, "workspace.canvas").center());
        drag(&mut h, from, to);
        let says = notice(&h).unwrap();
        assert_eq!(says == ALREADY, language == "en", "{language}: {says}");
        let from = rect_of(&h, &row(&kiosk)).center();
        drag(&mut h, from, to);
        let step = undo_label(&h).unwrap();
        assert_eq!((notice(&h), step == "Place system boundary"), (None, language == "en"), "{language}: {step}");
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{language}");
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
#[ignore = "a measurement, in release"]
fn boundaries_full_of_goals_draw_within_one_screen_refresh() {
    let (mut h, packages, classes) = super::use_case_contexts::elements_10_000();
    let d = use_cases(&mut h, &packages[0], "All of them");
    for (i, class) in classes.iter().take(20).enumerate() {
        let (x, y) = ((i as i32 % 5) * 560, (i as i32 / 5) * 460);
        place(&mut h, &d, class, x, y);
        for n in 0..8 {
            let goal = goal(&mut h, class, &format!("Goal {i:02}{n:02}"));
            let node = place(&mut h, &d, &goal, x + 20 + (n % 2) * 230, y + 90 + (n / 2) * 75);
            agent(&mut h, "diagram.resize", json!({ "node": node, "width": 210, "height": 60 }));
        }
    }
    open(&mut h, &d);
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    for zoom in [0.35, 1.0] {
        h.state_mut().canvas.zoom = zoom;
        h.run();
        let mut times: Vec<f64> = (0..120).map(|_| super::use_case_contexts::slowest(&mut h)).collect();
        times.sort_by(f64::total_cmp);
        let judged = times[times.len() * 95 / 100];
        println!(
            "20 BOUNDARIES, 160 GOALS at {zoom} ({build}), 10,000 elements: median {:.3} ms, judged {judged:.3} ms, the bar is 16 ms",
            times[60]
        );
        assert!(judged <= 16.0, "{judged:.3} ms, longer than one screen refresh");
    }
}
