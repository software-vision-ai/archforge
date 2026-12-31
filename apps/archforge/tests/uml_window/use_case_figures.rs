use super::actor_figures::{
    ALREADY, added_goal as goal, along, asked, empty, held, hovered, id, in_sight, lines, link_drawn, linked, name_id, name_ink, name_lines,
    names_at_random_in, node_id, note, notice, open, place, read, redo, retype, revision, selected, shown, undo_label, wheel,
    with_japanese_and_chinese, with_many_scripts, wrong_with,
};
use super::actors::{added, agent, row};
use super::effective::cut_short;
use super::models::search_found;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, library, reopened, run, select, tap, undo};
use super::*;
use archforge_diagram::figure::ELLIPSE_LINE;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::{said, unnamed};
use archforge_ui_egui::ux::palette;
use archforge_uml::{STRUCTURE_DIAGRAM, USE_CASE_DIAGRAM, USE_CASE_SIZE};
use egui::{Color32, Key, Modifiers};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const RENAME: &str = super::actor_figures::RENAME;
const LONG: &str = "Remind every member of the reading club for the children of the northern district about the books that are due back this week";
const JAPANESE: &str =
    "図書館の読書会に登録している北地区の子どもたちとその保護者に、今週返却期限を迎える本と延滞している本を知らせて、返却日と返却場所を確認する";
const CHINESE: &str = "提醒北区儿童读书会的每一位会员及其监护人本周到期需要归还的图书以及已经逾期的图书，并确认归还的日期和地点，然后记录会员的答复";

type Window = Harness<'static, Shell>;

struct Goals {
    h: Window,
    made: BTreeMap<&'static str, String>,
    lend: String,
    lending: String,
    returns: String,
}

fn renamed(h: &mut Window, goal: &str, name: &str) {
    agent(h, "uml.use-case.rename", json!({ "use_case": goal, "name": name }));
}

fn resized(h: &mut Window, node: &str, width: f64, height: f64) {
    agent(h, "diagram.resize", json!({ "node": node, "width": width, "height": height }));
}

fn diagram(h: &mut Window, kind: &str, element: &str, name: &str) -> String {
    run(h, "diagram.add", json!({ "kind": kind, "element": element, "name": name }))
}

fn goals(theme: ThemeKind) -> Goals {
    let (mut h, made) = library(theme, SIZE);
    h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    h.state_mut().explorer.expanded.insert(id(&made["Services"]));
    let lend = goal(&mut h, &made["Services"], "Lend a book");
    let [lending, returns] = ["Lending", "Returns"].map(|name| diagram(&mut h, USE_CASE_DIAGRAM, &made["Services"], name));
    open(&mut h, &lending);
    Goals { h, made, lend, lending, returns }
}

fn ellipses(theme: ThemeKind) -> (Goals, [String; 2]) {
    let mut g = goals(theme);
    let nodes = [g.lending.clone(), g.returns.clone()].map(|d| place(&mut g.h, &d, &g.lend, 300, 200));
    g.h.run();
    (g, nodes)
}

fn listed(h: &mut Window) -> Vec<Json> {
    agent(h, "uml.use-case.list", json!({}))["use_cases"].as_array().unwrap().clone()
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    ink: Color32,
    fill: Color32,
    width: f32,
}

fn curve(h: &Window, node: &str) -> Look {
    fn walk(s: &egui::Shape, out: &mut Vec<egui::epaint::PathShape>) {
        match s {
            egui::Shape::Path(p) if p.closed && p.points.len() > 8 => out.push(p.clone()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let (mut paths, at) = (Vec::new(), rect_of(h, &node_id(node)));
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut paths));
    let on_curve = |p: &egui::Pos2| ((*p - at.center()) / (at.size() / 2.0)).length();
    let mine: Vec<_> = paths.into_iter().filter(|path| path.points.iter().all(|p| (on_curve(p) - 1.0).abs() < 0.02)).collect();
    let [one] = &mine[..] else { panic!("one ellipse that fills {at:?}, not {}", mine.len()) };
    assert_eq!(one.stroke.kind, egui::StrokeKind::Inside, "its border stays inside the node");
    let sides = one.points.iter().zip(one.points.iter().cycle().skip(1));
    let flat = sides.map(|(a, b)| 1.0 - on_curve(&(*a + (*b - *a) / 2.0))).fold(0.0, f32::max) * at.width().max(at.height()) / 2.0;
    assert!(flat < 0.35, "a side leaves the curve by {flat} in {at:?}");
    let egui::epaint::ColorMode::Solid(ink) = one.stroke.color else { panic!("one colour") };
    Look { ink, fill: one.fill, width: one.stroke.width }
}

fn inside(at: egui::Rect, p: egui::Pos2) -> bool {
    ((p - at.center()) / (at.size() / 2.0)).length() <= 1.0
}

fn strays(h: &Window, node: &str) -> Vec<(String, egui::Rect)> {
    let at = rect_of(h, &node_id(node)).expand(0.6);
    let one = |text: &str| archforge_diagram::figure::stick_lines(text.trim_end_matches('…'), 0.0, usize::MAX, |_| 1.0).0.len() == 1;
    let out = |r: &egui::Rect| [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].iter().any(|p| !inside(at, *p));
    name_lines(h, node).into_iter().filter(|(text, r)| out(r) && !one(text)).collect()
}

fn on_canvas(h: &mut Window) {
    h.state_mut().canvas.focused = true;
    h.state_mut().explorer.focused = false;
}

#[test]
fn a_use_case_dragged_onto_diagrams_is_an_ellipse_on_each() {
    in_both_appearances(|theme| {
        let Goals { mut h, made, lend, lending, returns } = goals(theme);
        let scan = goal(&mut h, &made["Desk"], "Scan the book");
        let inner = goal(&mut h, &scan, "Read the code");
        let member = added(&mut h, &made["Services"], "Member");
        let ask = goal(&mut h, &member, "Ask");
        agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": made["Shop.Desk"] }));
        for owner in [&made["Desk"], &scan, &member] {
            h.state_mut().explorer.expanded.insert(id(owner));
        }
        let of_class = diagram(&mut h, USE_CASE_DIAGRAM, &made["Loan"], "Of a class");
        let all = listed(&mut h);
        let p = palette(theme.is_dark());
        for (d, goal, name) in [
            (&lending, &lend, "Lend a book"),
            (&returns, &lend, "Lend a book"),
            (&of_class, &lend, "Lend a book"),
            (&lending, &scan, "Scan the book"),
            (&returns, &inner, "Read the code"),
            (&of_class, &ask, "Ask"),
        ] {
            open(&mut h, d);
            let before = read(&mut h, d);
            let to = rect_of(&h, "workspace.canvas").center() + egui::vec2(-90.0, 40.0 - 130.0 * before.len() as f32);
            let from = rect_of(&h, &row(goal)).center();
            drag(&mut h, from, to);
            assert_eq!((notice(&h), undo_label(&h).as_deref()), (None, Some("Place use case")), "{theme:?}: {name}");
            let now = read(&mut h, d);
            let node = now.iter().find(|n| n["element"] == json!(goal)).unwrap_or_else(|| panic!("{theme:?}: {name} in {now:?}"));
            assert_eq!((now.len(), node["title"].as_str()), (before.len() + 1, Some(name)), "{theme:?}");
            let node = node["id"].as_str().unwrap().to_string();
            select(&mut h, &[]);
            let (card, label) = (rect_of(&h, &node_id(&node)), rect_of(&h, &name_id(&node)));
            assert!(card.center().distance(to) < 1.0, "{theme:?}: {card:?} where it was let go, {to:?}");
            assert_eq!((card.width(), card.height()), (USE_CASE_SIZE.0 as f32, USE_CASE_SIZE.1 as f32), "{theme:?}: the design's size");
            let plain = Look { ink: p.text_secondary.into(), fill: p.surface.into(), width: ELLIPSE_LINE };
            assert_eq!((curve(&h, &node), name_ink(&h, &node)), (plain, p.text.into()), "{theme:?}: {name}");
            assert!(label.center().distance(card.center()) < 0.6, "{theme:?}: {label:?} in the middle of {card:?}");
            assert_eq!(shown(&h, &node), name, "{theme:?}");
            assert_eq!(listed(&mut h), all, "{theme:?}: {name}: its owner and its subjects stay");
            assert_eq!(ids(&h).iter().filter(|i| **i == row(goal)).count(), 1, "{theme:?}: one row");
            undo(&mut h);
            assert_eq!(read(&mut h, d), before, "{theme:?}: one undo step");
            redo(&mut h);
            assert_eq!(read(&mut h, d), now, "{theme:?}");
        }
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
        let mut again = reopened(&h);
        for d in [&lending, &returns, &of_class] {
            let kept = read(&mut h, d);
            assert_eq!(read(&mut again, d), kept, "{theme:?}: opened again");
        }
    });
}

#[test]
fn an_agent_adds_and_places_a_use_case_in_one_step() {
    let Goals { mut h, made, lending, .. } = goals(ThemeKind::Light);
    let classes = diagram(&mut h, STRUCTURE_DIAGRAM, &made["Services"], "Classes");
    let place = |d: &str| json!({ "command": "diagram.place", "params": { "diagram": d, "element": "$0.id", "x": 300, "y": 200 } });
    let batch = |h: &mut Window, places: &[Json]| {
        let mut steps = vec![json!({ "command": "uml.use-case.add", "params": { "owner": made["Desk"], "name": "Pay a fine" } })];
        steps.extend_from_slice(places);
        let answer = archforge_ui_egui::control::answer(h.state_mut(), "engine.batch", &json!({ "label": "Add a goal", "steps": steps }));
        h.run();
        answer
    };
    let before = rows_now(&h);
    for (places, why) in [(vec![place(&classes)], "does not show a use case"), (vec![place(&lending), place(&lending)], "shows this element already")]
    {
        let refused = batch(&mut h, &places).unwrap_err();
        assert!(refused.contains(why), "{refused}");
        assert_eq!(rows_now(&h), before, "neither the use case nor a figure");
    }
    batch(&mut h, &[place(&lending)]).unwrap();
    let [node] = &read(&mut h, &lending)[..] else { panic!("one figure") };
    assert_eq!(shown(&h, node["id"].as_str().unwrap()), "Pay a fine");
    undo(&mut h);
    assert_eq!(rows_now(&h), before, "one undo step");
}

#[test]
fn a_structure_diagram_takes_no_use_case_from_models() {
    in_both_appearances(|theme| {
        let Goals { mut h, made, lend, .. } = goals(theme);
        let scan = goal(&mut h, &made["Desk"], "Scan the book");
        h.state_mut().explorer.expanded.insert(id(&made["Desk"]));
        for of in ["Services", "Desk"] {
            let classes = if of == "Desk" { diagram(&mut h, USE_CASE_DIAGRAM, &made["Desk"], "Goals") } else { String::new() };
            let on = diagram(&mut h, STRUCTURE_DIAGRAM, &made["Services"], &format!("Classes {of}"));
            open(&mut h, &on);
            for (goal, name) in [(&lend, "Lend a book"), (&scan, "Scan the book")] {
                let before = rows_now(&h);
                let (from, to) = (rect_of(&h, &row(goal)).center(), rect_of(&h, "workspace.canvas").center());
                drag(&mut h, from, to);
                let says = format!("A diagram of this kind does not show {name}.");
                assert_eq!((notice(&h).as_ref(), rows_now(&h)), (Some(&says), before), "{theme:?}: {name}");
                assert!(painted(&h).contains(&says), "{theme:?}: said on the canvas");
            }
            if !classes.is_empty() {
                open(&mut h, &classes);
                let (from, to) = (rect_of(&h, &row(&scan)).center(), rect_of(&h, "workspace.canvas").center());
                drag(&mut h, from, to);
                assert_eq!((notice(&h), read(&mut h, &classes).len()), (None, 1), "{theme:?}: a use case diagram of its owner shows it");
            }
        }
    });
}

#[test]
fn a_use_case_dropped_again_is_shown_where_it_is() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lend, .. }, [node, _]) = ellipses(theme);
        for away in [egui::Vec2::ZERO, egui::vec2(0.0, -4000.0), egui::vec2(9000.0, 700.0)] {
            select(&mut h, &[]);
            wheel(&mut h, away);
            assert_eq!(in_sight(&h, &name_id(&node)), away == egui::Vec2::ZERO, "{theme:?}: {away:?}");
            let before = revision(&h);
            let (from, to) = (rect_of(&h, &row(&lend)).center(), rect_of(&h, "workspace.canvas").center() + egui::vec2(200.0, 150.0));
            drag(&mut h, from, to);
            h.run_steps(2);
            assert_eq!((notice(&h).as_deref(), revision(&h)), (Some(ALREADY), before), "{theme:?}: {away:?}");
            assert_eq!(selected(&h), std::slice::from_ref(&lend), "{theme:?}: {away:?}");
            assert!(in_sight(&h, &node_id(&node)), "{theme:?}: {away:?}");
        }
    });
}

#[test]
fn a_new_name_shows_wherever_the_use_case_does() {
    let (Goals { mut h, lend, lending, returns, .. }, nodes) = ellipses(ThemeKind::Light);
    let by_canvas = |h: &mut Window, name: &str| {
        let at = rect_of(h, &name_id(&nodes[0])).center();
        double_click(h, at);
        retype(h, name);
        tap(h, Key::Enter);
    };
    let by_models = |h: &mut Window, name: &str| {
        select(h, &[&lend]);
        press(h, &row(&lend));
        tap(h, Key::F2);
        assert!(has_id(h, "workspace.explorer.rename") && !has_id(h, RENAME), "in Models alone");
        retype(h, name);
        tap(h, Key::Enter);
    };
    let by_properties = |h: &mut Window, name: &str| {
        select(h, &[&lend]);
        press(h, "workspace.properties.name");
        retype(h, name);
        tap(h, Key::Enter);
    };
    let by_agent = |h: &mut Window, name: &str| renamed(h, &lend, name);
    let mut last = "Lend a book".to_string();
    type Way<'a> = (&'a str, &'a dyn Fn(&mut Window, &str));
    let ways: [Way; 4] = [("Reserve a book", &by_canvas), ("Renew a loan", &by_models), ("本を貸す", &by_properties), ("Lend it", &by_agent)];
    for (name, way) in ways {
        let at_first = rows_now(&h);
        way(&mut h, name);
        assert_eq!(undo_label(&h).as_deref(), Some("Rename use case"), "{name}");
        for (d, node) in [(&returns, &nodes[1]), (&lending, &nodes[0])] {
            open(&mut h, d);
            assert_eq!(shown(&h, node), name);
        }
        select(&mut h, &[&lend]);
        let texts = painted(&h);
        assert!(texts.iter().filter(|t| *t == name).count() >= 3, "{name} on the canvas, in Models and in Properties: {texts:?}");
        assert!(!texts.contains(&last), "{last} is gone: {texts:?}");
        assert!(search_found(&h, name).iter().any(|(label, _)| label == name), "{name} is found");
        undo(&mut h);
        assert_eq!(rows_now(&h), at_first, "{name}: one undo step");
        redo(&mut h);
        last = name.into();
    }
}

#[test]
fn a_name_typed_in_the_ellipse_is_refused_there() {
    in_both_appearances(|theme| {
        let (Goals { mut h, made, lend, .. }, [node, _]) = ellipses(theme);
        goal(&mut h, &made["Services"], "Reserve a book for the reading club");
        goal(&mut h, &made["Desk"], "Pay a fine");
        for (i, refused) in ["", "   ", "Reserve a book for the reading club", "RESERVE a book for the reading club"].into_iter().enumerate() {
            let card = rect_of(&h, &node_id(&node));
            if i % 2 == 0 {
                double_click(&mut h, card.center() + egui::vec2(0.0, 30.0));
            } else {
                click(&mut h, card.center() + egui::vec2(-90.0, 0.0));
                tap(&mut h, Key::F2);
            }
            let field = rect_of(&h, RENAME);
            assert!(field.center().distance(card.center()) < 0.6, "{theme:?}: {field:?} in the middle of {card:?}");
            assert!([field.left_top(), field.right_bottom()].iter().all(|p| inside(card, *p)), "{theme:?}: {field:?} inside {card:?}");
            let before = revision(&h);
            retype(&mut h, refused);
            tap(&mut h, Key::Enter);
            let why = h.state().canvas.rename.as_ref().and_then(|r| r.refused.clone()).unwrap_or_else(|| panic!("{theme:?}: {refused:?} is taken"));
            assert_eq!(revision(&h), before, "{theme:?}");
            assert!(painted(&h).contains(&why) && !cut_short(&h).contains(&why), "{theme:?}: {why} is whole");
            assert!(h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(RENAME))), "{theme:?}: to be corrected");
            tap(&mut h, Key::Escape);
            assert!(!has_id(&h, RENAME), "{theme:?}");
            assert_eq!((shown(&h, &node).as_str(), revision(&h)), ("Lend a book", before), "{theme:?}: the old name");
        }
        let at = rect_of(&h, &name_id(&node)).center();
        double_click(&mut h, at);
        retype(&mut h, "Reserve a book for the reading club");
        tap(&mut h, Key::Enter);
        retype(&mut h, "Pay a fine");
        tap(&mut h, Key::Enter);
        assert_eq!(shown(&h, &node), "Pay a fine", "{theme:?}: corrected, to a name another owner's use case has");
        let named = listed(&mut h).into_iter().find(|g| g["id"] == json!(lend)).unwrap();
        assert_eq!(named["name"], json!("Pay a fine"), "{theme:?}");
    });
}

fn reason(h: &Window) -> (egui::Rect, Option<egui::Rect>) {
    fn flat<'a>(s: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| flat(s, out)),
            s => out.push(s),
        }
    }
    let why = h.state().canvas.rename.as_ref().and_then(|r| r.refused.clone()).expect("a reason");
    let mut all = Vec::new();
    h.output().shapes.iter().for_each(|c| flat(&c.shape, &mut all));
    let text = |s: &egui::Shape| match s {
        egui::Shape::Text(t) if t.galley.text() == why => Some(t.galley.rect.translate(t.pos.to_vec2())),
        _ => None,
    };
    let (i, at) = all.iter().enumerate().find_map(|(i, s)| Some((i, text(s)?))).expect("the reason is drawn");
    let tint = Color32::from(palette(h.state().state.theme.is_dark()).amber_tint);
    let card = all[i.saturating_sub(2)..i].iter().find_map(|s| match s {
        egui::Shape::Rect(r) if r.fill == tint => Some(r.rect),
        _ => None,
    });
    (at, card)
}

fn moved_under(h: &mut Window, node: &str, to: egui::Pos2) {
    let by = to - rect_of(h, &node_id(node)).center();
    h.state_mut().canvas.pan += by;
    h.run();
}

#[test]
fn a_reason_in_the_ellipse_reads_on_a_card_of_its_own() {
    in_both_appearances(|theme| {
        let (Goals { mut h, made, .. }, [node, _]) = ellipses(theme);
        goal(&mut h, &made["Services"], "Reserve a book for the reading club");
        agent(&mut h, "diagram.style", json!({ "ids": [node], "fill": "#1F2A45" }));
        let canvas = rect_of(&h, "workspace.canvas");
        let [tools, map] = [rect_of(&h, "workspace.tools.select"), rect_of(&h, "workspace.minimap")];
        let places = [
            ("in the middle", canvas.center(), false, 5.0),
            ("at the lower edge", egui::pos2(canvas.left() + 200.0, canvas.bottom() - 30.0), true, 40.0),
            ("over the toolbar", egui::pos2(tools.left() + 100.0, tools.top() - 40.0), true, 5.0),
            ("over the minimap", egui::pos2(map.center().x, map.top() - 30.0), true, 5.0),
            ("at the right edge", egui::pos2(canvas.right() - 60.0, canvas.top() + 200.0), false, 5.0),
            ("at the left edge", egui::pos2(canvas.left() + 60.0, canvas.top() + 200.0), false, 5.0),
            ("at the upper edge", egui::pos2(canvas.center().x, canvas.top() + 30.0), false, 5.0),
        ];
        for zoom in [0.5, 1.0, 2.0] {
            for (place, to, above, near) in places {
                let how = format!("{theme:?} at {zoom}, {place}");
                h.state_mut().canvas.zoom = zoom;
                h.run();
                moved_under(&mut h, &node, to);
                double_click(&mut h, to);
                retype(&mut h, "Reserve a book for the reading club");
                tap(&mut h, Key::Enter);
                moved_under(&mut h, &node, to);
                let ((text, card), field) = (reason(&h), rect_of(&h, RENAME));
                let card = card.unwrap_or_else(|| panic!("{how}: no ground under {text:?}"));
                assert!(card.contains_rect(text), "{how}: {text:?} on {card:?}");
                assert!(canvas.contains_rect(card), "{how}: {card:?} in {canvas:?}");
                assert!(!card.intersects(field), "{how}: {card:?} leaves {field:?} free");
                assert!(card.top() - field.bottom() < near && field.top() - card.bottom() < near, "{how}: {card:?} beside {field:?}");
                assert_eq!(card.bottom() < field.top(), above, "{how}: {card:?}, {field:?}");
                let tools = ids_of(&h).into_iter().filter(|id| id.starts_with("workspace.tools."));
                let over: Vec<_> = tools.map(|id| rect_of(&h, &id)).chain([map]).filter(|r| r.intersects(card)).collect();
                assert!(over.is_empty(), "{how}: {card:?} behind {over:?}");
                tap(&mut h, Key::Escape);
            }
        }
    });
}

#[test]
fn a_reason_beside_a_shape_that_is_no_curve_stays_as_it_was() {
    in_both_appearances(|theme| {
        let Goals { mut h, made, lending, .. } = goals(theme);
        let class = |h: &mut Window, name: &str| run(h, "uml.class.add", json!({ "package": made["Services"], "name": name }));
        let (reader, shelf) = (added(&mut h, &made["Services"], "Reader"), class(&mut h, "Shelf"));
        added(&mut h, &made["Services"], "Taken");
        class(&mut h, "Taken");
        let classes = diagram(&mut h, STRUCTURE_DIAGRAM, &made["Services"], "Classes");
        for (d, element) in [(&lending, &reader), (&classes, &shelf)] {
            open(&mut h, d);
            let node = place(&mut h, d, element, 300, 200);
            h.run();
            let card = rect_of(&h, &node_id(&node));
            click(&mut h, card.center_top() + egui::vec2(0.0, 12.0));
            tap(&mut h, Key::F2);
            retype(&mut h, "Taken");
            tap(&mut h, Key::Enter);
            let ((text, ground), field) = (reason(&h), rect_of(&h, RENAME));
            let zoom = h.state().canvas.zoom;
            assert_eq!(ground, None, "{theme:?}");
            assert!(text.min.distance(field.left_bottom() + egui::vec2(0.0, 4.0 * zoom)) < 1.0, "{theme:?}: {text:?} under {field:?}");
            tap(&mut h, Key::Escape);
        }
    });
}

#[test]
fn a_name_open_when_the_ellipse_goes_closes() {
    type Way = fn(&Goals, &str) -> (&'static str, Json);
    let ways: [Way; 4] = [
        |_, node| ("diagram.unplace", json!({ "nodes": [node] })),
        |g, _| ("element.remove", json!({ "ids": [g.lend] })),
        |g, _| ("diagram.remove", json!({ "diagram": g.lending })),
        |g, _| ("element.remove", json!({ "ids": [g.made["Desk"]] })),
    ];
    for (i, way) in ways.into_iter().enumerate() {
        let (mut g, [node, _]) = ellipses(ThemeKind::Light);
        let owner = g.made["Desk"].clone();
        agent(&mut g.h, "uml.use-case.move", json!({ "use_case": g.lend, "owner": owner }));
        let other = goal(&mut g.h, &g.made["Services"], "Pay a fine");
        let beside = place(&mut g.h, &g.lending, &other, 300, 420);
        let at = rect_of(&g.h, &name_id(&node)).center();
        double_click(&mut g.h, at);
        retype(&mut g.h, "Reserve a book");
        let (cmd, p) = way(&g, &node);
        agent(&mut g.h, cmd, p);
        assert!(g.h.state().canvas.rename.is_none() && !has_id(&g.h, RENAME), "{i} {cmd}");
        let before = rows_now(&g.h);
        super::use_case_contexts::typed(&mut g.h, "s");
        tap(&mut g.h, Key::Enter);
        g.h.run();
        assert_eq!(rows_now(&g.h), before, "{i} {cmd}: nothing else gets the name");
        if cmd != "diagram.remove" {
            assert_eq!(shown(&g.h, &beside), "Pay a fine", "{i} {cmd}");
        }
    }
}

#[test]
fn a_name_open_follows_what_an_agent_does_meanwhile() {
    let (Goals { mut h, made, lend, lending, .. }, [node, _]) = ellipses(ThemeKind::Light);
    let at = rect_of(&h, &name_id(&node)).center();
    double_click(&mut h, at);
    retype(&mut h, "Reserve a book");
    renamed(&mut h, &lend, "Renew a loan");
    agent(&mut h, "uml.use-case.move", json!({ "use_case": lend, "owner": made["Desk"] }));
    agent(&mut h, "diagram.move", json!({ "nodes": [node], "dx": 60, "dy": 45 }));
    resized(&mut h, &node, 300.0, 140.0);
    h.run();
    let (field, card) = (rect_of(&h, RENAME), rect_of(&h, &node_id(&node)));
    assert!(field.center().distance(card.center()) < 0.6, "{field:?} goes along with {card:?}");
    tap(&mut h, Key::Enter);
    assert_eq!((shown(&h, &node).as_str(), read(&mut h, &lending).len()), ("Reserve a book", 1));
    assert_eq!(listed(&mut h)[0]["owner"]["id"], json!(made["Desk"]), "where the agent moved it");
}

#[test]
fn the_field_of_a_name_goes_with_its_ellipse() {
    let corner = |x: f32, y: f32| Some(egui::vec2(x, y));
    let drags = [
        (corner(1.0, 1.0), egui::vec2(0.0, 120.0)),
        (corner(0.0, 1.0), egui::vec2(-60.0, 90.0)),
        (corner(1.0, 1.0), egui::vec2(-150.0, -50.0)),
        (corner(1.0, 0.0), egui::vec2(20.0, -80.0)),
        (None, egui::vec2(70.0, 50.0)),
    ];
    for (name, zoom) in [("Lend a book", 1.0), (LONG, 0.7), (LONG, 1.6)] {
        for (corner, by) in drags {
            let how = format!("{name:?} at {zoom}, {corner:?} dragged by {by:?}");
            let (Goals { mut h, lend, .. }, [node, _]) = ellipses(ThemeKind::Light);
            renamed(&mut h, &lend, name);
            h.state_mut().canvas.zoom = zoom;
            h.state_mut().canvas.pan = egui::vec2(-300.0, -200.0) * zoom + egui::vec2(180.0, 180.0);
            h.run();
            let on = rect_of(&h, &node_id(&node)).center();
            double_click(&mut h, on);
            let stands = |h: &Window| {
                assert!(has_id(h, RENAME), "{how}: the field is open");
                let (field, card) = (rect_of(h, RENAME), rect_of(h, &node_id(&node)));
                assert!(field.center().distance(card.center()) < 0.7, "{how}: {field:?} in the middle of {card:?}");
                assert!(field.width() > 150.0 * zoom, "{how}: {field:?} has room to type");
                field
            };
            let rest = stands(&h);
            let card = rect_of(&h, &node_id(&node));
            let from = corner.map_or(card.center() + egui::vec2(0.0, 34.0) * zoom, |c| card.min + card.size() * c);
            let steps: Vec<egui::Pos2> = (1..=6).map(|i| from + by * zoom * i as f32 / 6.0).collect();
            let mut last = rest;
            held(&mut h, from, &steps, |h| last = stands(h));
            let end = stands(&h);
            assert!(last.center().distance(rest.center()) > 5.0, "{how}: it went along, {rest:?} to {last:?}");
            assert!(end.center().distance(last.center()) < 0.7, "{how}: let go, it jumps from {last:?} to {end:?}");
        }
    }
}

#[test]
fn an_ellipse_clicked_shows_its_use_case_in_models_and_properties() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lend, lending, .. }, [node, _]) = ellipses(theme);
        let panel = |h: &Window| -> Vec<String> {
            let left = rect_of(h, "workspace.properties.name").left() - 40.0;
            text_boxes(h).into_iter().filter(|(_, r)| r.left() >= left).map(|(t, _)| t).collect()
        };
        press(&mut h, &row(&lend));
        let from_models = panel(&h);
        select(&mut h, &[]);
        let at = rect_of(&h, &node_id(&node)).center() + egui::vec2(100.0, 0.0);
        click(&mut h, at);
        assert_eq!(selected(&h), std::slice::from_ref(&lend), "{theme:?}");
        assert_eq!(panel(&h), from_models, "{theme:?}");
        right_click(&mut h, at);
        let menu: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.canvas.menu.")).collect();
        for (key, label) in
            [("open", "Open in Models"), ("generate", "Generate…"), ("remove", "Remove from this diagram"), ("delete", "Delete from the model…")]
        {
            assert_eq!(said(&h, &format!("workspace.canvas.menu.{key}")).map(|s| (s.0, s.1)), Some((label.into(), false)), "{theme:?}");
        }
        assert_eq!(menu.len(), 4, "{theme:?}: no row of a class's own: {menu:?}");
        press(&mut h, "workspace.canvas.menu.remove");
        assert_eq!((read(&mut h, &lending).len(), listed(&mut h).len()), (0, 1), "{theme:?}: off this diagram alone");
    });
}

#[test]
fn an_ellipse_is_moved_and_resized_on_its_own_diagram() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lend, lending, returns, .. }, nodes) = ellipses(theme);
        renamed(&mut h, &lend, "Remind a member of a book that is due back");
        let (all, other) = (listed(&mut h), read(&mut h, &returns));
        for at in [egui::Vec2::ZERO, egui::vec2(-110.0, 0.0), egui::vec2(0.0, 42.0)] {
            let from = rect_of(&h, &node_id(&nodes[0])).center() + at;
            let before = node_bounds(&h, &nodes[0]);
            drag(&mut h, from, from + egui::vec2(40.0, -20.0));
            let after = node_bounds(&h, &nodes[0]);
            assert_eq!((after.x - before.x, after.y - before.y), (40.0, -20.0), "{theme:?}: taken {at:?} from its middle");
        }
        assert_eq!(selected(&h), std::slice::from_ref(&lend), "{theme:?}");
        let before = node_bounds(&h, &nodes[0]);
        tap(&mut h, Key::ArrowRight);
        assert_eq!(node_bounds(&h, &nodes[0]).x, before.x + 1.0, "{theme:?}: nudged");
        let mut wraps = Vec::new();
        for to in [egui::vec2(420.0, 92.0), egui::vec2(130.0, 320.0), egui::vec2(2.0, 2.0), egui::vec2(60.0, 40.0), egui::vec2(300.0, 260.0)] {
            let card = rect_of(&h, &node_id(&nodes[0]));
            let was = node_bounds(&h, &nodes[0]);
            drag(&mut h, card.right_bottom(), card.left_top() + to);
            let card = rect_of(&h, &node_id(&nodes[0]));
            assert!((card.width() - to.x.max(20.0)).abs() < 9.0 && (card.height() - to.y.max(20.0)).abs() < 9.0, "{theme:?}: {card:?} for {to:?}");
            let (look, label) = (curve(&h, &nodes[0]), rect_of(&h, &name_id(&nodes[0])));
            assert!(look.width >= 1.0 && label.height() > 2.0 && !shown(&h, &nodes[0]).is_empty(), "{theme:?}: {look:?}, {label:?} for {to:?}");
            assert_eq!(strays(&h, &nodes[0]), [], "{theme:?}: in {card:?}");
            wraps.push(name_lines(&h, &nodes[0]).into_iter().map(|(text, _)| text).collect::<Vec<_>>());
            let is = node_bounds(&h, &nodes[0]);
            undo(&mut h);
            assert_eq!(node_bounds(&h, &nodes[0]), was, "{theme:?}: one undo step");
            redo(&mut h);
            assert_eq!(node_bounds(&h, &nodes[0]), is, "{theme:?}");
        }
        assert_eq!(wraps[0].len(), 1, "{theme:?}: a wide ellipse holds it on one line: {wraps:?}");
        assert!(wraps[1].len() >= 4 && wraps[1].concat().len() > 30, "{theme:?}: a tall one wraps it anew: {wraps:?}");
        assert_eq!((listed(&mut h), read(&mut h, &returns)), (all, other), "{theme:?}: neither the use case nor the other diagram");
        let kept = read(&mut h, &lending);
        assert_eq!(read(&mut reopened(&h), &lending), kept, "{theme:?}: opened again");
    });
}

fn marked(h: &Window, theme: ThemeKind) -> Vec<usize> {
    let tint = Color32::from(palette(theme.is_dark()).accent_tint);
    let at = |i: usize| rect_of(h, &format!("workspace.appearance.border-width.{i}"));
    let near = |a: egui::Rect, b: egui::Rect| a.min.distance(b.min) < 0.5 && a.max.distance(b.max) < 0.5;
    (0..4).filter(|i| rect_shapes(h).iter().any(|(r, fill, _)| near(*r, at(*i)) && *fill == tint)).collect()
}

#[test]
fn an_ellipse_takes_colours_and_a_width_of_its_own() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lend, lending, returns, .. }, nodes) = ellipses(theme);
        let other = read(&mut h, &returns);
        h.state_mut().state.show_panel(Panel::Appearance);
        let look = |h: &mut Window, node: &str| {
            select(h, &[]);
            let found = (curve(h, node), name_ink(h, node));
            select(h, &[&lend]);
            found
        };
        let colour = |hex: &str| Color32::from_hex(hex).unwrap();
        let (lines, fill, name) = (colour("#A9D3C2"), colour("#EBF0FE"), colour("#C25E0A"));
        let p = palette(theme.is_dark());
        let plain = (Look { ink: p.text_secondary.into(), fill: p.surface.into(), width: 1.5 }, Color32::from(p.text));
        assert_eq!(look(&mut h, &nodes[0]), plain, "{theme:?}");
        assert_eq!(marked(&h, theme), [1], "{theme:?}: one and a half wide until it is given a width");
        assert_eq!(curve(&h, &nodes[0]).ink, Color32::from(p.accent), "{theme:?}: selected");
        let on_fill = Color32::from(palette(false).text);
        let mut looks = vec![plain];
        for swatch in ["fill.2", "border.2", "text.1", "border-width.3"] {
            let (Look { ink, fill: under, width }, text) = looks[looks.len() - 1];
            let is = match swatch {
                "fill.2" => (Look { ink, fill, width }, on_fill),
                "border.2" => (Look { ink: lines, fill: under, width }, text),
                "text.1" => (Look { ink, fill: under, width }, name),
                _ => (Look { ink, fill: under, width: 3.0 }, text),
            };
            press(&mut h, &format!("workspace.appearance.{swatch}"));
            assert_eq!((notice(&h), look(&mut h, &nodes[0])), (None, is), "{theme:?}: {swatch}");
            looks.push(is);
        }
        assert_eq!(marked(&h, theme), [3], "{theme:?}");
        assert_eq!(curve(&h, &nodes[0]).ink, lines, "{theme:?}: a colour of its own stays while it is selected");
        assert_eq!(read(&mut h, &returns), other, "{theme:?}: the other diagram stays");
        for was in looks[..4].iter().rev() {
            undo(&mut h);
            assert_eq!(look(&mut h, &nodes[0]), *was, "{theme:?}: undone");
        }
        for is in &looks[1..] {
            redo(&mut h);
            assert_eq!(look(&mut h, &nodes[0]), *is, "{theme:?}: redone");
        }
        agent(&mut h, "diagram.style", json!({ "ids": [nodes[1]], "fill": "#EBF0FE", "stroke": "#A9D3C2", "text": "#C25E0A", "line": 3 }));
        open(&mut h, &returns);
        assert_eq!(look(&mut h, &nodes[1]), looks[4], "{theme:?}: by an agent");
        undo(&mut h);
        assert_eq!(look(&mut h, &nodes[1]), plain, "{theme:?}: undone in one step");
        redo(&mut h);
        let mut again = reopened(&h);
        for (d, node) in [&lending, &returns].into_iter().zip(&nodes) {
            open(&mut again, d);
            assert_eq!(look(&mut again, node), looks[4], "{theme:?}: opened again");
        }
    });
}

#[test]
fn a_long_name_ends_in_an_ellipsis_inside_the_curve() {
    in_both_appearances(|theme| {
        let Goals { mut h, made, lend, lending, .. } = goals(theme);
        with_japanese_and_chinese(&mut h);
        for (i, name) in [LONG, JAPANESE, CHINESE].into_iter().enumerate() {
            let long = goal(&mut h, &made["Services"], name);
            let node = place(&mut h, &lending, &long, 40, 40 + 120 * i as i32);
            let (card, lines) = (rect_of(&h, &node_id(&node)), name_lines(&h, &node));
            assert_eq!((lines.len(), strays(&h, &node)), (3, vec![]), "{theme:?}: {lines:?} in {card:?}");
            assert!(lines[1].1.width() > lines[0].1.width(), "{theme:?}: the middle of the curve is the widest: {lines:?}");
            assert_eq!(wrong_with(name, &lines, card), None, "{theme:?}: {lines:?}");
            assert!(lines[2].0.ends_with('…'), "{theme:?}: {lines:?}");
            assert_eq!(said(&h, &name_id(&node)).map(|s| s.0), Some(name.to_string()), "{theme:?}: a screen reader reads it whole");
            let away = empty(&h);
            let mut whole = |at| hovered(&mut h, at).iter().filter(|t| *t == name).count();
            let beside = whole(away);
            let on = [card.center(), card.center() + egui::vec2(-114.0, 0.0), card.left_top() + egui::vec2(6.0, 6.0)];
            assert_eq!(on.map(&mut whole), [beside + 1, beside + 1, beside], "{theme:?}: on the name and in the ellipse, not beside the curve");
        }
        let node = place(&mut h, &lending, &lend, 40, 480);
        let on = rect_of(&h, &name_id(&node)).center();
        assert_eq!(hovered(&mut h, on).iter().filter(|t| *t == "Lend a book").count(), 2, "{theme:?}: Models and the figure, no hover");
        h.state_mut().canvas.zoom = 0.3;
        h.run_steps(3);
        let on = rect_of(&h, &node_id(&node)).center();
        assert_eq!(hovered(&mut h, on).iter().filter(|t| *t == "Lend a book").count(), 3, "{theme:?}: from afar the hover says it");
    });
}

#[test]
fn a_name_stays_inside_the_curve_at_every_size() {
    let (Goals { mut h, lend, .. }, [node, _]) = ellipses(ThemeKind::Light);
    with_many_scripts(&mut h);
    h.state_mut().canvas.minimap_open = false;
    let mut wrong = Vec::new();
    for name in [
        "Lend a book",
        "Remind a member of a book that is due back",
        JAPANESE,
        "تذكير العضو بموعد إرجاع الكتاب",
        "Rechnungsprüfungsstelle benachrichtigen",
    ] {
        renamed(&mut h, &lend, name);
        for (width, height) in (20..=400).step_by(7).flat_map(|w| [30, 64, 92, 220].map(|h| (w, h))) {
            resized(&mut h, &node, width.into(), height.into());
            h.state_mut().canvas.zoom = 1.0;
            h.state_mut().canvas.pan = egui::vec2(-240.0, -160.0);
            h.run();
            let first = name_lines(&h, &node);
            let why = wrong_with(name, &first, rect_of(&h, &node_id(&node)));
            let out = strays(&h, &node);
            if why.is_some() || !out.is_empty() {
                wrong.push(format!("{why:?}: {name:?} in {width} by {height}: {first:?}, out {out:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} wrong\n{}", wrong.len(), wrong.join("\n"));
}

fn names_in_an_ellipse(rounds: (u64, u64, usize)) {
    let (Goals { mut h, lend, .. }, [node, _]) = ellipses(ThemeKind::Light);
    with_many_scripts(&mut h);
    h.state_mut().canvas.minimap_open = false;
    let name = |h: &mut Window, name: &str| renamed(h, &lend, name);
    names_at_random_in(&mut h, &node, rounds, &name, &|h| strays(h, &node).first().map(|_| "out of the curve"));
}

#[test]
fn an_ellipse_holds_a_name_in_any_script_the_same_at_any_zoom() {
    names_in_an_ellipse((4096, 500, 3));
}

#[test]
#[ignore = "a long run"]
fn long_run_names_in_an_ellipse() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    names_in_an_ellipse((given("LONG_SEED").unwrap_or(4096), given("LONG_ROUNDS").unwrap_or(20_000), 5));
}

#[test]
fn what_lies_beside_the_curve_is_not_the_ellipses() {
    let (Goals { mut h, lend, lending, .. }, [node, _]) = ellipses(ThemeKind::Light);
    let far = note(&mut h, &lending, (300, 520));
    h.run();
    for zoom in [1.0, 0.6, 1.7] {
        h.state_mut().canvas.zoom = zoom;
        h.state_mut().canvas.pan = egui::vec2(-240.0, -160.0) * zoom;
        h.run();
        let card = rect_of(&h, &node_id(&node));
        for turn in 0..16 {
            let way = egui::Vec2::angled(std::f32::consts::TAU * (turn as f32 + 0.5) / 16.0);
            let on_curve = card.center() + way * card.size() / 2.0;
            for (by, on) in [(-7.0, true), (7.0, false)] {
                let at = on_curve + way * by;
                let how = format!("at {zoom}, {at:?} beside {card:?}");
                let away = empty(&h);
                click(&mut h, away);
                click(&mut h, at);
                assert_eq!(selected(&h), [if on { &lend } else { &lending }.clone()], "a click {how}");
                click(&mut h, away);
                right_click(&mut h, at);
                let menu = h.state().canvas.menu.as_ref().map(|m| m.node.to_string());
                assert_eq!(menu, on.then(|| node.clone()), "the menu {how}");
                h.state_mut().canvas.menu = None;
                click(&mut h, away);
                double_click(&mut h, at);
                assert_eq!(has_id(&h, RENAME), on, "renamed {how}");
                tap(&mut h, Key::Escape);
                click(&mut h, away);
                let before = node_bounds(&h, &node);
                drag(&mut h, at, at + egui::vec2(30.0, 20.0) * zoom);
                let moved = node_bounds(&h, &node) != before;
                assert_eq!(moved, on, "dragged {how}");
                if moved {
                    undo(&mut h);
                }
                if turn % 4 == 0 && zoom == 1.0 {
                    select(&mut h, &[&far]);
                    let handle = rect_of(&h, "workspace.canvas.adorn.link").center();
                    let steps = undo_label(&h);
                    drag(&mut h, handle, at);
                    assert_eq!(lines(&mut h, &lending).len(), usize::from(on), "a link let go {how}");
                    if on {
                        undo(&mut h);
                    }
                    assert_eq!(undo_label(&h), steps, "{how}");
                }
            }
        }
    }
}

#[test]
fn what_shows_beside_the_curve_is_taken_there() {
    let Goals { mut h, made, lend, lending, .. } = goals(ThemeKind::Light);
    let pay = goal(&mut h, &made["Services"], "Pay a fine");
    let member = added(&mut h, &made["Services"], "Member");
    let under = note(&mut h, &lending, (250, 150));
    let (a, b) = (place(&mut h, &lending, &lend, 300, 200), place(&mut h, &lending, &pay, 500, 252));
    let stick = place(&mut h, &lending, &member, 520, 130);
    h.run();
    let cards = [&a, &b, &under, &stick].map(|n| rect_of(&h, &node_id(n)));
    let of_note = cards[0].left_top() + egui::vec2(8.0, 8.0);
    let of_first = egui::pos2(cards[1].left() + 4.0, cards[0].center().y + 14.0);
    let of_stick = rect_of(&h, &name_id(&stick)).center();
    assert!(cards[2].contains(of_note) && cards[1].contains(of_first), "both under a corner: {cards:?}");
    for (at, node, element) in [(of_note, &under, &under), (of_first, &a, &lend), (cards[1].center(), &b, &pay), (of_stick, &stick, &member)] {
        let away = empty(&h);
        click(&mut h, away);
        click(&mut h, at);
        assert_eq!(selected(&h), std::slice::from_ref(element), "at {at:?}");
        click(&mut h, away);
        let nodes = [&a, &b, &under, &stick];
        let before = nodes.map(|n| node_bounds(&h, n).y);
        drag(&mut h, at, at + egui::vec2(0.0, 40.0));
        let moved = nodes.map(|n| node_bounds(&h, n).y);
        assert_eq!(moved, std::array::from_fn(|i| before[i] + if nodes[i] == node { 40.0 } else { 0.0 }), "dragged at {at:?}");
        undo(&mut h);
    }
}

#[test]
fn a_frame_drawn_beside_the_curve_selects_nothing() {
    let (Goals { mut h, lend, lending, .. }, [node, _]) = ellipses(ThemeKind::Light);
    for zoom in [1.0, 0.7] {
        h.state_mut().canvas.zoom = zoom;
        h.state_mut().canvas.pan = egui::vec2(-240.0, -100.0) * zoom;
        h.run();
        let card = rect_of(&h, &node_id(&node));
        for (corner, out) in [
            (card.left_top(), egui::vec2(-1.0, -1.0)),
            (card.right_top(), egui::vec2(1.0, -1.0)),
            (card.left_bottom(), egui::vec2(-1.0, 1.0)),
            (card.right_bottom(), egui::vec2(1.0, 1.0)),
        ] {
            for (reach, takes) in [(8.0, false), (45.0, true)] {
                let away = empty(&h);
                click(&mut h, away);
                drag(&mut h, corner + out * 14.0, corner - out * egui::vec2(reach, reach / 2.0) * zoom);
                assert_eq!(selected(&h), [if takes { &lend } else { &lending }.clone()], "at {zoom}, {reach} into {card:?} from {corner:?}");
            }
        }
    }
}

#[test]
fn a_notes_link_ends_on_the_curve_and_follows_it() {
    let (Goals { mut h, lend, lending, .. }, [node, _]) = ellipses(ThemeKind::Light);
    for at in [(700, 60), (600, 230), (310, 20), (330, 420), (20, 60), (40, 210), (620, 400)] {
        let note = note(&mut h, &lending, at);
        let mut drawn = Vec::new();
        for ends in [[&note, &node], [&node, &note]] {
            let link = linked(&mut h, &lending, ends.map(String::as_str));
            h.run();
            let on = link_drawn(&h, &lending, &link);
            for share in (0..=10).map(|i| 0.02 + 0.096 * i as f32) {
                let away = empty(&h);
                click(&mut h, away);
                click(&mut h, along(on, share));
                assert_eq!(selected(&h), std::slice::from_ref(&link), "a note at {at:?}, taken at {share}");
            }
            drawn.push(on);
            agent(&mut h, "diagram.disconnect", json!({ "edge": link }));
        }
        assert_eq!(drawn[0], [drawn[1][1], drawn[1][0]], "{at:?}: the same line both ways");
        let link = linked(&mut h, &lending, [&note, &node]);
        let meets = |h: &Window, how: &str| {
            let (end, card) = (link_drawn(h, &lending, &link)[1], rect_of(h, &node_id(&node)));
            let off = ((end - card.center()) / (card.size() / 2.0)).length();
            assert!((off - 1.0).abs() < 0.01, "{at:?}, {how}: {end:?} on the curve of {card:?}, {off}");
        };
        meets(&h, "linked");
        let before = undo_label(&h);
        for (width, height) in [(20.0, 20.0), (480.0, 60.0), (90.0, 330.0)] {
            resized(&mut h, &node, width, height);
            meets(&h, "resized");
            undo(&mut h);
        }
        let from = rect_of(&h, &node_id(&node)).center();
        let steps: Vec<egui::Pos2> = (1..=5).map(|i| from + egui::vec2(9.0, 14.0) * i as f32).collect();
        held(&mut h, from, &steps, |h| assert!(rect_of(h, &format!("workspace.canvas.edge.{link}")).is_positive()));
        meets(&h, "dragged");
        undo(&mut h);
        assert_eq!(undo_label(&h), before, "{at:?}");
        agent(&mut h, "diagram.unplace", json!({ "nodes": [note] }));
    }
    assert_eq!(listed(&mut h).len(), 1, "{lend}");
}

#[test]
fn a_note_is_linked_to_an_ellipse() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lend, lending, returns, .. }, nodes) = ellipses(theme);
        let note = note(&mut h, &lending, (600, 60));
        select(&mut h, &[&note]);
        let (handle, on) = (rect_of(&h, "workspace.canvas.adorn.link").center(), rect_of(&h, &node_id(&nodes[0])).center() + egui::vec2(-90.0, 0.0));
        drag(&mut h, handle, on);
        assert_eq!((notice(&h), lines(&mut h, &lending).len()), (None, 1), "{theme:?}");
        let before = node_bounds(&h, &nodes[0]);
        drag(&mut h, on, on + egui::vec2(0.0, 160.0));
        assert_eq!((node_bounds(&h, &nodes[0]).y, lines(&mut h, &lending).len()), (before.y + 160.0, 1), "{theme:?}: it moves with its link");
        select(&mut h, &[&lend]);
        on_canvas(&mut h);
        tap(&mut h, Key::Delete);
        let left = read(&mut h, &lending);
        assert_eq!((left.len(), left[0]["id"].as_str(), lines(&mut h, &lending).len()), (1, Some(note.as_str()), 0), "{theme:?}: the note stays");
        assert_eq!((listed(&mut h).len(), read(&mut h, &returns).len()), (1, 1), "{theme:?}: and so do the use case and its other figure");
        undo(&mut h);
        assert_eq!((read(&mut h, &lending).len(), lines(&mut h, &lending).len()), (2, 1), "{theme:?}: one undo step");
    });
}

#[test]
fn a_link_let_go_beside_the_curve_joins_nothing() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lending, .. }, [node, _]) = ellipses(theme);
        let note = note(&mut h, &lending, (320, 340));
        let middle = rect_of(&h, "workspace.canvas").center();
        for zoom in [0.6, 1.0, 1.5] {
            h.state_mut().canvas.zoom = zoom;
            h.run();
            moved_under(&mut h, &node, middle);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                for (part, joins) in [(0.88, false), (0.72, false), (0.69, true)] {
                    let how = format!("{theme:?} at {zoom}, {part} of the way to the corner {x}, {y}");
                    h.state_mut().canvas.notice = None;
                    select(&mut h, &[&note]);
                    let (handle, card) = (rect_of(&h, "workspace.canvas.adorn.link").center(), rect_of(&h, &node_id(&node)));
                    drag(&mut h, handle, card.center() + card.size() / 2.0 * part * egui::vec2(x, y));
                    let (says, made) = (notice(&h), lines(&mut h, &lending));
                    if joins {
                        assert_eq!((says, made.len()), (None, 1), "{how}");
                        undo(&mut h);
                    } else {
                        let nowhere = "Drop the link on an element or a relationship's line".to_string();
                        assert_eq!((says, made), (Some(nowhere), vec![]), "{how}");
                    }
                }
            }
        }
    });
}

#[test]
fn a_wide_border_leaves_room_in_a_small_ellipse() {
    in_both_appearances(|theme| {
        let (Goals { mut h, .. }, [node, _]) = ellipses(theme);
        agent(&mut h, "diagram.style", json!({ "ids": [node], "line": 8 }));
        for (width, height, zoom, drawn) in [
            (240.0, 92.0, 1.0, 8.0),
            (240.0, 92.0, 0.5, 4.0),
            (240.0, 50.0, 1.0, 5.0),
            (30.0, 240.0, 1.0, 3.0),
            (20.0, 20.0, 1.0, 2.0),
            (20.0, 20.0, 2.0, 4.0),
            (20.0, 20.0, 0.4, 1.0),
        ] {
            resized(&mut h, &node, width, height);
            h.state_mut().canvas.zoom = zoom;
            h.run();
            let is = curve(&h, &node).width;
            assert!((is - drawn).abs() < 0.01, "{theme:?}: {width} by {height} at {zoom} has a border of {is}, not {drawn}");
        }
    });
}

#[test]
fn deleting_a_use_case_on_diagrams_asks_first() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lend, .. }, nodes) = ellipses(theme);
        let by_menu = |h: &mut Window| {
            let at = rect_of(h, &node_id(&nodes[0])).center();
            right_click(h, at);
            press(h, "workspace.canvas.menu.delete");
        };
        let by_keys = |h: &mut Window| {
            let at = rect_of(h, &node_id(&nodes[0])).center();
            click(h, at);
            key(h, Key::Delete, Modifiers::SHIFT);
        };
        let by_models = |h: &mut Window| delete_in_models(h, id(&lend));
        let by_row = |h: &mut Window| {
            let at = rect_of(h, &row(&lend)).center();
            right_click(h, at);
            press(h, "workspace.explorer.contextMenu.delete");
        };
        let before = rows_now(&h);
        let ways: [(&dyn Fn(&mut Window), bool); 4] = [(&by_menu, true), (&by_keys, true), (&by_models, false), (&by_row, false)];
        for (i, (way, from_canvas)) in ways.into_iter().enumerate() {
            way(&mut h);
            let says = vec!["It disappears from 2 diagrams.".to_string()];
            assert_eq!(asked(&h), ("Delete Lend a book from the model?".into(), says, from_canvas), "{theme:?}: way {i}");
            press(&mut h, "workspace.explorer.delete.cancel");
            assert_eq!(rows_now(&h), before, "{theme:?}: way {i} called off");
            way(&mut h);
            press(&mut h, "workspace.explorer.delete.confirm");
            assert!(listed(&mut h).is_empty() && node_ids(&h).is_empty() && !has_id(&h, &row(&lend)), "{theme:?}: way {i}");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}: way {i} taken back in one step");
        }
    });
}

#[test]
fn an_owner_deleted_takes_the_ellipses_of_its_use_cases_along() {
    let Goals { mut h, made, lending, returns, .. } = goals(ThemeKind::Light);
    let scan = goal(&mut h, &made["Desk"], "Scan the book");
    let inner = goal(&mut h, &scan, "Read the code");
    place(&mut h, &lending, &scan, 100, 100);
    place(&mut h, &lending, &inner, 400, 100);
    place(&mut h, &returns, &inner, 100, 100);
    let before = rows_now(&h);
    for (of, title, says) in [
        (&made["Desk"], "Desk", "2 use cases go with it: Desk::Scan the book, Desk::Scan the book::Read the code."),
        (&scan, "Scan the book", "1 use case goes with it: Desk::Scan the book::Read the code."),
    ] {
        delete_in_models(&mut h, id(of));
        assert_eq!(delete_title(&h), format!("Delete {title} from the model?"));
        assert!(painted(&h).iter().any(|t| t == says), "{title}: {says}, said {:?}", painted(&h));
        press(&mut h, "workspace.explorer.delete.confirm");
        assert_eq!((read(&mut h, &lending).len(), read(&mut h, &returns).len()), (0, 0), "{title}");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{title}: one undo step");
    }
}

#[test]
fn ellipses_and_what_stands_beside_them_go_in_one_step() {
    let (Goals { mut h, made, lend, lending, .. }, _) = ellipses(ThemeKind::Light);
    let member = added(&mut h, &made["Services"], "Member");
    place(&mut h, &lending, &member, 700, 200);
    let note = note(&mut h, &lending, (300, 500));
    let before = rows_now(&h);
    for (held, left) in [(Modifiers::NONE, (0, 1)), (Modifiers::SHIFT, (1, 0))] {
        select(&mut h, &[&lend, &member, &note]);
        on_canvas(&mut h);
        h.run();
        key(&mut h, Key::Delete, held);
        if held.shift {
            let (title, lines, _) = asked(&h);
            assert_eq!((title.as_str(), lines), ("Delete 2 elements from the model?", vec!["They disappear from 2 diagrams.".to_string()]));
            press(&mut h, "workspace.explorer.delete.confirm");
        }
        assert_eq!((read(&mut h, &lending).len(), listed(&mut h).len()), left);
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "one undo step");
    }
}

#[test]
fn a_diagram_deleted_keeps_its_use_cases() {
    let (Goals { mut h, lend, lending, returns, .. }, _) = ellipses(ThemeKind::Light);
    let (all, before) = (listed(&mut h), rows_now(&h));
    h.state_mut().state.show_explorer(Explorer::Diagrams);
    h.run();
    let at = rect_of(&h, &format!("workspace.diagrams.row.{lending}")).center();
    right_click(&mut h, at);
    press(&mut h, "workspace.diagrams.contextMenu.delete");
    h.run();
    assert_eq!((listed(&mut h), read(&mut h, &returns).len()), (all, 1));
    h.state_mut().state.show_explorer(Explorer::Models);
    h.run();
    assert!(has_id(&h, &row(&lend)));
    undo(&mut h);
    assert_eq!(rows_now(&h), before);
}

#[test]
fn arrange_lays_the_ellipses_out() {
    let (Goals { mut h, made, lending, returns, .. }, nodes) = ellipses(ThemeKind::Light);
    for (i, name) in [LONG, "Pay a fine", "本を返す", "Reserve"].into_iter().enumerate() {
        let new = goal(&mut h, &made[["Services", "Desk"][i % 2]], name);
        place(&mut h, &lending, &new, 310, 210);
        let member = added(&mut h, &made["Services"], &format!("Member {i}"));
        place(&mut h, &lending, &member, 305, 205);
    }
    resized(&mut h, &nodes[0], 420.0, 300.0);
    let (before, other) = (rows_now(&h), read(&mut h, &returns));
    press(&mut h, "workspace.tools.arrange");
    assert_eq!(undo_label(&h).as_deref(), Some("Arrange diagram"));
    let laid = read(&mut h, &lending);
    let boxes: Vec<archforge_diagram::Rect> = laid.iter().map(|n| node_bounds(&h, n["id"].as_str().unwrap())).collect();
    assert_eq!(boxes.len(), 9);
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
fn a_use_case_moved_keeps_its_ellipses() {
    let (Goals { mut h, made, lend, lending, returns, .. }, nodes) = ellipses(ThemeKind::Light);
    resized(&mut h, &nodes[1], 310.0, 130.0);
    agent(&mut h, "diagram.style", json!({ "ids": [nodes[0]], "fill": "#EBF0FE", "stroke": "#A9D3C2", "text": "#C25E0A", "line": 3 }));
    let note = note(&mut h, &lending, (700, 60));
    let link = linked(&mut h, &lending, [&note, &nodes[0]]);
    let scan = goal(&mut h, &made["Desk"], "Scan the book");
    let member = added(&mut h, &made["Services"], "Member");
    h.run();
    let figures = |h: &mut Window| {
        let on = [&lending, &returns].map(|d| (read(h, d), lines(h, d)));
        (on, curve(h, &nodes[0]), rect_of(h, &node_id(&nodes[0])), link_drawn(h, &lending, &link))
    };
    let kept = figures(&mut h);
    for owner in [&made["Desk"], &scan, &member, &made["Rooms"], &made["Services"]] {
        let before = rows_now(&h);
        agent(&mut h, "uml.use-case.move", json!({ "use_case": lend, "owner": owner }));
        assert_eq!(listed(&mut h).into_iter().find(|g| g["id"] == json!(lend)).unwrap()["owner"]["id"], json!(owner));
        assert_eq!(figures(&mut h), kept, "moved to {owner}");
        undo(&mut h);
        assert_eq!((rows_now(&h), figures(&mut h)), (before, kept.clone()), "taken back");
        redo(&mut h);
        assert_eq!(figures(&mut h), kept, "brought back");
    }
    let mut again = reopened(&h);
    open(&mut again, &lending);
    assert_eq!(figures(&mut again).0, kept.0, "opened again");
}

#[test]
fn an_older_version_shows_its_ellipses_to_look_at() {
    in_both_appearances(|theme| {
        let (Goals { mut h, lend, lending, .. }, [node, _]) = ellipses(theme);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let (earlier, drawn) = (rows_now(&h), curve(&h, &node));
        renamed(&mut h, &lend, "Reserve a book");
        agent(&mut h, "diagram.move", json!({ "nodes": [node], "dx": 50, "dy": 0 }));
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}");
        open(&mut h, &lending);
        assert_eq!((curve(&h, &node), shown(&h, &node).as_str()), (drawn, "Lend a book"), "{theme:?}: as it was then");
        let held = rows_now(&h);
        let card = rect_of(&h, &node_id(&node));
        let on = card.center();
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
        assert_eq!((rows_now(&h), notice(&h)), (held, None), "{theme:?}");
        assert!(h.state().explorer.delete.is_none(), "{theme:?}: nothing asks to delete");
    });
}

#[test]
fn ellipses_speak_every_language() {
    for language in archforge_ui_egui::i18n::LANGUAGES.iter().map(|l| l.code) {
        let (Goals { mut h, made, lend, .. }, _) = ellipses(ThemeKind::Light);
        let pay = goal(&mut h, &made["Services"], "Pay a fine");
        h.state_mut().state.language = language.into();
        h.run();
        let (from, to) = (rect_of(&h, &row(&lend)).center(), rect_of(&h, "workspace.canvas").center());
        drag(&mut h, from, to);
        let says = notice(&h).unwrap();
        assert_eq!(says == ALREADY, language == "en", "{language}: {says}");
        let from = rect_of(&h, &row(&pay)).center();
        drag(&mut h, from, to);
        let step = undo_label(&h).unwrap();
        assert_eq!((notice(&h), step == "Place use case"), (None, language == "en"), "{language}: {step}");
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{language}");
    }
    archforge_ui_egui::i18n::set_language("en");
}
