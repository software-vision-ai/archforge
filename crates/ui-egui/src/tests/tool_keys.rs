//! A tool picked in the toolbar or the Model menu gives the canvas the keys, as a press on the
//! canvas does: Escape puts it down at once, with nothing clicked on the canvas before and after a
//! Models row had the keys, so the next click on the canvas places nothing.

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

/// The Model menu's rows on the sketch's diagram, the kind's and the shared ones, with what each
/// arms.
const ROWS: [(&str, Tool); 4] = [
    ("model.sketch-class", Tool::Place("class")),
    ("model.sketch-inherit", Tool::Connect("inherit")),
    ("model.note", Tool::Note),
    ("model.link", Tool::Link),
];

/// How a tool is picked.
#[derive(Clone, Copy, Debug)]
enum Pick {
    /// A click on its toolbar button, `workspace.tools.<key>`.
    Toolbar,
    /// A click on its row of the in-window Model menu, `strip.menu.row.<key>`.
    MenuBar,
    /// Its row run as the native menu runs it, with no press in the window.
    NativeMenu,
}

/// What a put-down tool must leave as it was: the model's revision, its elements alive, whether
/// undo and redo can run, and the nodes the canvas draws.
fn model_and_history(h: &Harness<'static, Shell>) -> (u64, usize, bool, bool, usize) {
    let s = h.state().session.as_ref().unwrap();
    let nodes = ids(h).iter().filter(|i| i.starts_with("workspace.canvas.node.")).count();
    (s.revision(), s.doc().alive().count(), s.can_undo(), s.can_redo(), nodes)
}

/// Picks the tool `key_` the way `pick` says on a fresh sketch diagram (after a click on a Models
/// row, with `row_first`), presses Escape and clicks the canvas's empty corner: the tool is down,
/// nothing is placed or opened, and the model and its history are as they were.
fn put_down_by_escape(pick: Pick, key_: &str, armed: Tool, row_first: bool) {
    let (mut h, ..) = sketch_harness();
    h.state_mut().in_window_menu = matches!(pick, Pick::MenuBar);
    h.run();
    SKETCH_CALLS.with_borrow_mut(Vec::clear);
    assert!(!h.state().canvas.focused, "{key_}: nothing has given the canvas the keys yet");
    if row_first {
        let row = ids(&h).into_iter().find(|i| i.starts_with("workspace.explorer.row.") && !i.ends_with(".fold") && !i.ends_with(".drag"));
        let at = rect_of(&h, &row.expect("a Models row")).center();
        click(&mut h, at);
        assert!(h.state().explorer.focused && !h.state().canvas.focused, "{key_}: the Models row has the keys");
    }
    let before = model_and_history(&h);
    match pick {
        Pick::Toolbar => {
            let at = rect_of(&h, &format!("workspace.tools.{key_}")).center();
            click(&mut h, at);
        }
        Pick::MenuBar => {
            click_menu(&mut h, "strip.menu.model");
            click_menu(&mut h, &format!("strip.menu.row.{key_}"));
            assert_eq!(h.state().menu_bar.open, None, "{key_}: the row closed the menu");
        }
        Pick::NativeMenu => {
            crate::actions::run(h.state_mut(), key_);
            h.run();
        }
    }
    let s = h.state();
    assert_eq!(s.canvas.tool, armed, "{pick:?} {key_}: armed");
    assert!(s.canvas.focused && !s.explorer.focused, "{pick:?} {key_}: the canvas has the keys, Models no longer");
    assert!(crate::edit_menu::can_select_all(s), "{pick:?} {key_}: Select all goes to the canvas, not to Models");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(h.state().canvas.tool, Tool::Select, "{pick:?} {key_}: Escape put the tool down");
    let canvas = rect_of(&h, "workspace.canvas");
    click(&mut h, canvas.left_top() + egui::vec2(40.0, 40.0));
    let s = h.state();
    assert_eq!(s.canvas.tool, Tool::Select, "{pick:?} {key_}");
    assert!(s.canvas.rename.is_none() && s.canvas.note_edit.is_none() && s.canvas.gesture.is_none(), "{pick:?} {key_}: nothing opened");
    assert_eq!(model_and_history(&h), before, "{pick:?} {key_}: nothing placed, the model and its history untouched");
    assert!(sketch_calls().is_empty(), "{pick:?} {key_}: the kind was asked to place or connect nothing: {:?}", sketch_calls());
}

/// Every tool of the toolbar, picked on a diagram whose canvas was never clicked, is put down by
/// the next Escape, and the click after it places nothing.
#[test]
fn escape_puts_a_tool_picked_in_the_toolbar_down_at_once() {
    for (key_, armed) in TOOLS {
        put_down_by_escape(Pick::Toolbar, key_, armed, false);
    }
}

/// The same after a Models row had the keys: the toolbar's press takes them from Models and gives
/// them to the canvas.
#[test]
fn escape_puts_a_toolbar_tool_down_after_a_models_row_had_the_keys() {
    for (key_, armed) in TOOLS {
        put_down_by_escape(Pick::Toolbar, key_, armed, true);
    }
}

/// Every row of the Model menu, in the window's menu bar or as the native menu runs it, on a
/// diagram whose canvas was never clicked and after a Models row had the keys, arms a tool the next
/// Escape puts down, and the click after it places nothing. The native menu presses nothing in the
/// window, so only the pick itself takes the keys from Models.
#[test]
fn escape_puts_a_tool_picked_in_the_model_menu_down_at_once() {
    for pick in [Pick::MenuBar, Pick::NativeMenu] {
        for row_first in [false, true] {
            for (key_, armed) in ROWS {
                put_down_by_escape(pick, key_, armed, row_first);
            }
        }
    }
}
