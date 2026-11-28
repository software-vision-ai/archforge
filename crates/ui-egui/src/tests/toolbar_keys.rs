//! A tool picked in the toolbar gives the canvas the keys, as a press on the canvas does: Escape
//! puts it down at once, with nothing clicked on the canvas before and after a Models row had the
//! keys, so the next click on the canvas places nothing.

use super::*;
use crate::canvas::Tool;

/// The toolbar's tools on the sketch's diagram, the shared ones and the kind's, with what each
/// arms.
const TOOLS: [(&str, Tool); 6] = [
    ("select", Tool::Select),
    ("pan", Tool::Pan),
    ("note", Tool::Note),
    ("link", Tool::Link),
    ("class", Tool::Place("class")),
    ("inherit", Tool::Connect("inherit")),
];

/// What a put-down tool must leave as it was: the model's revision, its elements alive, whether
/// undo and redo can run, and the nodes the canvas draws.
fn model_and_history(h: &Harness<'static, Shell>) -> (u64, usize, bool, bool, usize) {
    let s = h.state().session.as_ref().unwrap();
    let nodes = ids(h).iter().filter(|i| i.starts_with("workspace.canvas.node.")).count();
    (s.revision(), s.doc().alive().count(), s.can_undo(), s.can_redo(), nodes)
}

/// Picks `tool` in the toolbar of a fresh sketch diagram (after a click on a Models row, with
/// `row_first`), presses Escape and clicks the canvas's empty corner: the tool is down, nothing is
/// placed or opened, and the model and its history are as they were.
fn put_down_by_escape(key_: &str, armed: Tool, row_first: bool) {
    let (mut h, ..) = sketch_harness();
    SKETCH_CALLS.with_borrow_mut(Vec::clear);
    assert!(!h.state().canvas.focused, "{key_}: nothing has given the canvas the keys yet");
    if row_first {
        let row = ids(&h).into_iter().find(|i| i.starts_with("workspace.explorer.row.") && !i.ends_with(".fold") && !i.ends_with(".drag"));
        let at = rect_of(&h, &row.expect("a Models row")).center();
        click(&mut h, at);
        assert!(h.state().explorer.focused && !h.state().canvas.focused, "{key_}: the Models row has the keys");
    }
    let before = model_and_history(&h);
    let at = rect_of(&h, &format!("workspace.tools.{key_}")).center();
    click(&mut h, at);
    let s = h.state();
    assert_eq!(s.canvas.tool, armed, "{key_}: the toolbar armed it");
    assert!(s.canvas.focused && !s.explorer.focused, "{key_}: the canvas has the keys, Models no longer");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(h.state().canvas.tool, Tool::Select, "{key_}: Escape put the tool down");
    let canvas = rect_of(&h, "workspace.canvas");
    click(&mut h, canvas.left_top() + egui::vec2(40.0, 40.0));
    let s = h.state();
    assert_eq!(s.canvas.tool, Tool::Select, "{key_}");
    assert!(s.canvas.rename.is_none() && s.canvas.note_edit.is_none() && s.canvas.gesture.is_none(), "{key_}: nothing opened");
    assert_eq!(model_and_history(&h), before, "{key_}: nothing placed, the model and its history untouched");
    assert!(sketch_calls().is_empty(), "{key_}: the kind was asked to place or connect nothing: {:?}", sketch_calls());
}

/// Every tool of the toolbar, picked on a diagram whose canvas was never clicked, is put down by
/// the next Escape, and the click after it places nothing.
#[test]
fn escape_puts_a_tool_picked_in_the_toolbar_down_at_once() {
    for (key_, armed) in TOOLS {
        put_down_by_escape(key_, armed, false);
    }
}

/// The same after a Models row had the keys: the toolbar's press takes them from Models and gives
/// them to the canvas.
#[test]
fn escape_puts_a_toolbar_tool_down_after_a_models_row_had_the_keys() {
    for (key_, armed) in TOOLS {
        put_down_by_escape(key_, armed, true);
    }
}
