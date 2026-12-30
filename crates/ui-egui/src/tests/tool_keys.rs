use super::*;
use crate::canvas::Tool;

const TOOLS: [(&str, Tool); 6] = [
    ("select", Tool::Select),
    ("pan", Tool::Pan),
    ("note", Tool::Note),
    ("link", Tool::Link),
    ("class", Tool::Place("class")),
    ("inherit", Tool::Connect("inherit")),
];

const ROWS: [(&str, Tool); 4] = [
    ("model.sketch-class", Tool::Place("class")),
    ("model.sketch-inherit", Tool::Connect("inherit")),
    ("model.note", Tool::Note),
    ("model.link", Tool::Link),
];

#[derive(Clone, Copy, Debug)]
enum Pick {
    Toolbar,
    MenuBar,
    NativeMenu,
}

fn model_and_history(h: &Harness<'static, Shell>) -> (u64, usize, bool, bool, usize) {
    let s = h.state().session.as_ref().unwrap();
    let nodes = ids(h).iter().filter(|i| i.starts_with("workspace.canvas.node.")).count();
    (s.revision(), s.doc().alive().count(), s.can_undo(), s.can_redo(), nodes)
}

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

#[test]
fn escape_puts_a_tool_picked_in_the_toolbar_down_at_once() {
    for (key_, armed) in TOOLS {
        put_down_by_escape(Pick::Toolbar, key_, armed, false);
    }
}

#[test]
fn escape_puts_a_toolbar_tool_down_after_a_models_row_had_the_keys() {
    for (key_, armed) in TOOLS {
        put_down_by_escape(Pick::Toolbar, key_, armed, true);
    }
}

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
