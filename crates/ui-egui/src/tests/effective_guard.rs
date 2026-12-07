//! A tab that shows Effective contents (399-B): the canvas's one door to the engine refuses a
//! command that changes anything, whatever gesture asked, and still lets a query read.

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::effective::{Aside, EffectiveContents, EffectiveView, Fit, Reading, Showing, Standing};
use serde_json::json;

use super::*;

/// Effective contents that never resolve: the tab only needs to show them.
struct Unresolved;

impl EffectiveContents for Unresolved {
    fn context(&self, _: &Store, _: Obj) -> Option<Uuid> {
        None
    }

    fn request(&self, _: &mut Ctx, _: &egui::Context, _: Uuid) -> Option<u64> {
        None
    }

    fn read(&self, _: &mut Ctx, _: &egui::Context, _: u64) -> Reading {
        Reading::Gone
    }

    fn cancel(&self, _: &mut Ctx, _: u64) {}

    fn source_path(&self, _: &Store, _: Obj) -> Option<Vec<String>> {
        None
    }
}

/// 399-B: while the active tab shows Effective contents, a canvas command that would move a node is
/// refused in one sentence before the engine sees it, the revision unchanged; a query still reads.
#[test]
fn the_canvas_runs_no_change_while_effective_contents_show() {
    let (mut h, _, diagram) = diagram_harness();
    let tab = Uuid::parse(&diagram).unwrap();
    let node = {
        let st = h.state().session.as_ref().unwrap().doc();
        let d = st.by_uuid(tab).unwrap();
        st.uuid(st.list(d, archforge_diagram::diagram::NODE).unwrap()[0].as_ref().unwrap()).unwrap()
    };
    let shell = h.state_mut();
    let authored = Aside { pan: egui::Vec2::ZERO, zoom: 1.0, selection: Vec::new() };
    let (revision, reading) = (shell.session.as_ref().unwrap().token(), Standing::Updating { last: None });
    let showing =
        Showing::Effective { by: &Unresolved, context: tab, request: None, revision, reading, held: None, authored, fit: Fit::Kept, changes: 0 };
    shell.canvas.effective.insert(tab, EffectiveView { showing, published: None });
    let at = shell.session.as_ref().unwrap().revision();
    let moved = crate::editing::run(shell, "diagram.move", json!({ "nodes": [node.to_string()], "dx": 40.0, "dy": 0.0 }));
    assert_eq!(moved, Err("Effective contents are read only; nothing was changed.".to_string()));
    assert_eq!(shell.session.as_ref().unwrap().revision(), at, "nothing moved");
    assert!(crate::editing::run(shell, "diagram.get", json!({ "diagram": diagram })).is_ok(), "a query reads");
}
