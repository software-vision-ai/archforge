use std::sync::Arc;

use archforge_diagram::{Depth, Grid};
use serde_json::json;

use super::*;

fn kept(h: &Harness<'static, Shell>) -> Arc<Grid> {
    Arc::clone(h.state().canvas.kept_grid.as_ref().expect("a frame drew the diagram").grid())
}

fn obj(h: &Harness<'static, Shell>, id: &str) -> archforge_mof::Obj {
    h.state().session.as_ref().unwrap().doc().by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap()
}

fn run(h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value) {
    h.state_mut().session.as_mut().unwrap().execute(command, &params).unwrap();
    h.run();
}

#[test]
fn the_canvas_builds_its_index_again_only_when_the_diagram_changes() {
    let (mut h, _, a, _, e) = sketch_harness();
    let (first, edge, card) = (kept(&h), obj(&h, &e), obj(&h, &a));
    let line = |grid: &Grid| grid.line(edge).expect("the line is indexed").to_vec();
    let before = line(&first);
    h.state_mut().canvas.pan += egui::vec2(-40.0, -25.0);
    h.run();
    h.state_mut().canvas.zoom = 0.5;
    h.run();
    run(&mut h, "view.select", json!({ "ids": [a] }));
    assert_eq!(h.state().session.as_ref().unwrap().view().selection, [card], "the card is selected");
    assert!(Arc::ptr_eq(&first, &kept(&h)), "panned, zoomed and selected: the same index");
    run(&mut h, "diagram.move", json!({ "nodes": [a], "dx": 0, "dy": 300 }));
    let moved = kept(&h);
    let after = line(&moved);
    assert!(!Arc::ptr_eq(&first, &moved), "moved: a new index");
    assert_ne!(after, before, "the line follows the card");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    let undone = kept(&h);
    assert!(!Arc::ptr_eq(&moved, &undone), "undone: a new index");
    assert_eq!(line(&undone), before, "undone: the line as it was");
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
    let redone = kept(&h);
    assert!(!Arc::ptr_eq(&undone, &redone), "redone: a new index");
    assert_eq!(line(&redone), after, "redone: the line moved again");
    h.state_mut().canvas.pan += egui::vec2(15.0, 10.0);
    h.run();
    assert!(Arc::ptr_eq(&redone, &kept(&h)), "panned again: the same index");
}

#[test]
fn another_diagram_shown_is_drawn_from_an_index_of_its_own() {
    let (mut h, [a, b, _]) = three_sketch_diagrams(ThemeKind::Light);
    let cards = |h: &Harness<'static, Shell>, d: archforge_mof::Uuid| {
        let store = h.state().session.as_ref().unwrap().doc();
        crate::canvas::refs(store, store.by_uuid(d).unwrap(), archforge_diagram::diagram::NODE)
    };
    let indexed = |grid: &Grid| grid.visible(archforge_diagram::Rect::new(-1.0e9, -1.0e9, 2.0e9, 2.0e9)).nodes;
    let mut last: Option<Arc<Grid>> = None;
    for d in [a, b, a] {
        crate::canvas::open(h.state_mut(), d);
        h.run();
        let now = kept(&h);
        assert_eq!(indexed(&now), cards(&h, d), "{d}: its own cards");
        assert!(last.is_none_or(|l| !Arc::ptr_eq(&l, &now)), "{d}: a new index");
        last = Some(now);
    }
}

#[test]
fn another_session_shown_is_drawn_from_an_index_of_its_own() {
    let (mut h, d, a, _, e) = sketch_harness();
    let rows = rows_now(&h);
    let moved = |dx: i32, dy: i32| {
        let ids = test_ids();
        let mut s = NOTATIONS.session_from_rows(&rows, Box::new(move || ids())).unwrap();
        s.execute("diagram.move", &json!({ "nodes": [a], "dx": dx, "dy": dy })).unwrap();
        s
    };
    let (down, right) = (moved(0, 300), moved(300, 0));
    let at = |s: &archforge_notations::Session, id: &str| s.doc().by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    assert_eq!((down.doc().changes(), at(&down, &d), at(&down, &e)), (right.doc().changes(), at(&right, &d), at(&right, &e)));
    let routed = |s: &archforge_notations::Session| crate::canvas::grid(s.doc(), s.view(), at(s, &d)).line(at(s, &e)).unwrap().to_vec();
    let mut lines = Vec::new();
    for s in [down, right] {
        let expected = routed(&s);
        h.state_mut().session = Some(s);
        h.run();
        let line = kept(&h).line(obj(&h, &e)).unwrap().to_vec();
        assert_eq!(line, expected, "the line where this session has the card");
        lines.push(line);
    }
    assert_ne!(lines[0], lines[1]);
}

#[test]
fn the_overlays_read_the_index_the_canvas_drew_from_while_the_diagram_is_as_it_was() {
    let (mut h, d, a, _, _) = sketch_harness();
    let current = |h: &Harness<'static, Shell>| {
        let s = h.state().session.as_ref().unwrap();
        archforge_shell_api::canvas::current_grid(&h.state().canvas, s, obj(h, &d))
    };
    let drawn = kept(&h);
    assert!(Arc::ptr_eq(&drawn, &current(&h)), "the index the frame drew from");
    h.state_mut().session.as_mut().unwrap().execute("diagram.move", &json!({ "nodes": [a], "dx": 0, "dy": 300 })).unwrap();
    let now = current(&h);
    assert!(!Arc::ptr_eq(&drawn, &now), "moved: an index of its own");
    assert!(Arc::ptr_eq(&drawn, &kept(&h)), "moved: the canvas keeps the one it drew from");
    h.run();
    let redrawn = kept(&h);
    assert!(!Arc::ptr_eq(&drawn, &redrawn) && Arc::ptr_eq(&redrawn, &current(&h)), "drawn again: the new index it keeps");
}

type Cards = Vec<(archforge_mof::Uuid, Option<egui::Rect>)>;

fn scene_drawn(
    session: &archforge_notations::Session,
    (diagram, grid): (archforge_mof::Obj, &Grid),
    view: &crate::canvas::View,
    overrides: &std::collections::BTreeMap<archforge_mof::Uuid, egui::Rect>,
) -> (Cards, Vec<egui::Shape>) {
    crate::i18n::set_language("en");
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 900.0));
    let none = std::collections::BTreeMap::new();
    let painted = std::cell::RefCell::new(Vec::new());
    let mut h = Harness::builder().with_size(area.size()).build_ui(|ui| {
        if !ui.ctx().fonts(|f| f.definitions().families.contains_key(&egui::FontFamily::Name("ux-regular".into()))) {
            ui.ctx().set_fonts(crate::fonts::definitions());
            return;
        }
        let scene = crate::canvas::Scene {
            p: crate::ux::palette(false),
            store: session.doc(),
            notations: session.view(),
            kind: Some(&SketchKind(SKETCH)),
            kinds: SKETCH_KINDS,
            diagram,
            view,
            grid,
            area,
        };
        let live = crate::canvas::Live {
            selection: &[],
            overrides,
            key_status: false,
            looking_only: false,
            renaming: None,
            problems: &none,
            hovered: None,
            end_drag: None,
            segment_drag: None,
            draft: None,
            rename_text: None,
            label_drag: None,
        };
        let mut registry = crate::widgets::Registry::default();
        registry.begin_frame();
        let drawn = crate::canvas::draw_scene(ui, &ui.painter().with_clip_rect(area), &scene, live, &mut registry);
        *painted.borrow_mut() = drawn.cards;
    });
    h.run();
    let shapes = h.output().shapes.iter().map(|c| c.shape.clone()).collect();
    drop(h);
    (painted.into_inner(), shapes)
}

fn plain_view() -> crate::canvas::View {
    crate::canvas::View { origin: egui::Pos2::ZERO, pan: egui::Vec2::ZERO, zoom: 1.0 }
}

#[test]
fn a_frame_paints_each_card_where_the_index_it_draws_from_holds_it() {
    let (mut h, d, a, b, _) = sketch_harness();
    let session = h.state_mut().session.take().unwrap();
    drop(h);
    let store = session.doc();
    let at = |id: &str| store.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let elsewhere = |n: archforge_mof::Obj| {
        let r = archforge_diagram::grid::bounds_of(store, n);
        archforge_diagram::Rect::new(r.x, r.y + 40.0, r.width, r.height + 30.0)
    };
    let grid = Grid::build_by(store, at(&d), |_| Depth::Front, |_| archforge_diagram::LineRole::Own, elsewhere);
    let view = plain_view();
    let preview = egui::Rect::from_min_size(egui::pos2(700.0, 500.0), egui::vec2(240.0, 166.0));
    let overrides = [(archforge_mof::Uuid::parse(&b).unwrap(), preview)].into_iter().collect();
    let (cards, _) = scene_drawn(&session, (at(&d), &grid), &view, &overrides);
    let card = |id: &str| cards.iter().find(|(c, _)| c.to_string() == id).and_then(|(_, r)| *r);
    assert_eq!(card(&a), Some(view.rect(&elsewhere(at(&a)))), "the card where the index holds it");
    assert_eq!(card(&b), Some(preview), "the card a drag previews, at its preview");
    let stored = view.rect(&archforge_diagram::grid::bounds_of(store, at(&a)));
    assert_ne!(card(&a), Some(stored), "not where the store holds it");
}

#[test]
fn a_line_that_avoids_figures_is_painted_over_one_on_the_ground() {
    let (mut h, d, _, _, _) = sketch_harness();
    let mut session = h.state_mut().session.take().unwrap();
    drop(h);
    let mut run = |cmd: &str, p: serde_json::Value| session.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let package = run("sketch.package.add", json!({ "name": "stock" }));
    let class = run("sketch.class.add", json!({ "package": package, "name": "Shelf" }));
    let between = run("diagram.place", json!({ "diagram": d, "element": class, "x": 420, "y": 60, "width": 100, "height": 240 }));
    run("diagram.style", json!({ "ids": [d], "routing": "right-angled", "avoid": true }));
    let store = session.doc();
    let [diagram, between] = [&d, &between].map(|id| store.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap());
    let over = plain_view().rect(&archforge_diagram::grid::bounds_of(store, between));
    let crossed = |line: &[egui::Pos2]| line.windows(2).any(|s| over.intersects(egui::Rect::from_two_pos(s[0], s[1])));
    for (depth, crosses) in [(Depth::Front, false), (Depth::Behind, false), (Depth::Ground, true)] {
        let grid = Grid::build_with(store, diagram, |n| if n == between { depth } else { Depth::Front });
        let (_, shapes) = scene_drawn(&session, (diagram, &grid), &plain_view(), &std::collections::BTreeMap::new());
        let line = shapes.iter().position(|s| matches!(s, egui::Shape::Path(p) if !p.closed)).unwrap();
        let card = shapes.iter().position(|s| matches!(s, egui::Shape::Rect(r) if r.rect == over)).unwrap();
        let egui::Shape::Path(path) = &shapes[line] else { panic!("{depth:?}") };
        assert_eq!((crossed(&path.points), card < line), (crosses, crosses), "{depth:?}: {:?}", path.points);
    }
}

#[test]
fn a_frame_of_a_diagram_as_it_was_measures_no_card_again() {
    let (mut h, _, a, _, _) = sketch_harness();
    assert!(h.state().widgets().iter().any(|w| w.id == "workspace.minimap"), "the minimap is drawn");
    let measured = archforge_notations::fake::measured;
    let unchanged = |h: &mut Harness<'static, Shell>, said: &str| {
        let before = measured();
        h.state_mut().canvas.pan += egui::vec2(-40.0, -25.0);
        h.run();
        h.state_mut().canvas.zoom = 0.5;
        h.run();
        assert_eq!(measured() - before, 0, "{said}: panned and zoomed, no card measured");
    };
    unchanged(&mut h, "opened");
    let before = measured();
    run(&mut h, "view.select", json!({ "ids": [a] }));
    assert_eq!(measured() - before, 0, "selected, no card measured");
    let before = measured();
    run(&mut h, "diagram.move", json!({ "nodes": [a], "dx": 0, "dy": 300 }));
    assert!(measured() > before, "moved: the index built again measures the cards");
    unchanged(&mut h, "moved");
}

#[test]
fn a_frame_of_a_drag_of_several_cards_measures_each_once() {
    let (mut h, _, a, b, _) = sketch_harness();
    run(&mut h, "view.select", json!({ "ids": [a, b] }));
    let (from, button) = (card(&h, &a), egui::PointerButton::Primary);
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    let to = from + egui::vec2(60.0, 40.0);
    h.event(egui::Event::PointerMoved(to));
    h.run();
    let dragged = match &h.state().canvas.gesture {
        Some(archforge_shell_api::editing::Gesture::Move { nodes, .. }) => nodes.len(),
        other => panic!("a move under way, not {other:?}"),
    };
    assert_eq!(dragged, 2, "the two cards selected are dragged");
    let measured = archforge_notations::fake::measured;
    for frame in 1..=3 {
        let before = measured();
        h.step();
        assert_eq!(measured() - before, dragged, "frame {frame}: each card dragged measured once");
    }
    h.event(egui::Event::PointerButton { pos: to, button, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
    assert!(h.state().canvas.gesture.is_none(), "dropped");
}

#[test]
fn a_frame_works_out_only_the_cards_a_gesture_previews() {
    let (mut h, _, a, _, _) = sketch_harness();
    let measured = archforge_notations::fake::measured;
    for frame in 1..=3 {
        let before = measured();
        h.step();
        assert_eq!((crate::canvas::worked_out(), measured() - before), (0, 0), "frame {frame} with nothing dragged");
    }
    run(&mut h, "view.select", json!({ "ids": [a] }));
    let (from, button) = (card(&h, &a), egui::PointerButton::Primary);
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    let to = from + egui::vec2(60.0, 40.0);
    h.event(egui::Event::PointerMoved(to));
    h.run();
    assert!(matches!(&h.state().canvas.gesture, Some(archforge_shell_api::editing::Gesture::Move { nodes, .. }) if nodes.len() == 1), "a drag");
    h.step();
    assert_eq!(crate::canvas::worked_out(), 1, "the card dragged alone");
    h.event(egui::Event::PointerButton { pos: to, button, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
    assert_eq!(crate::canvas::worked_out(), 0, "dropped");
}
