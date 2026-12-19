use std::sync::Arc;

use archforge_diagram::Grid;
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

/// What reads the diagram's lines over the canvas each frame, a selected line's handles or the card
/// under the pointer, reads the index the frame drew from while the diagram is as it was then; once a
/// command changed it, before a frame draws it again, an index of its own, which the canvas does not
/// keep.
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
