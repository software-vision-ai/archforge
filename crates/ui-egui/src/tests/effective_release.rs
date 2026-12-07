//! A tab that shows Effective contents and goes with its diagram (399-F, Q9): its request is
//! cancelled through what its diagram's kind answered, which the tab keeps, unless another tab
//! still shows the same context.

use std::sync::Mutex;

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::effective::{Aside, EffectiveContents, EffectiveView, Fit, Reading, Showing, Standing};
use serde_json::json;

use super::*;

/// Effective contents whose requests stay pending, noting each one cancelled.
struct Pending(Mutex<Vec<u64>>);

impl EffectiveContents for Pending {
    fn context(&self, _: &Store, _: Obj) -> Option<Uuid> {
        None
    }

    fn request(&self, _: &mut Ctx, _: &egui::Context, _: Uuid) -> Option<u64> {
        None
    }

    fn read(&self, _: &mut Ctx, _: &egui::Context, _: u64) -> Reading {
        Reading::Updating
    }

    fn cancel(&self, _: &mut Ctx, request: u64) {
        self.0.lock().unwrap().push(request);
    }

    fn source_path(&self, _: &Store, _: Obj) -> Option<Vec<String>> {
        None
    }
}

static PENDING: Pending = Pending(Mutex::new(Vec::new()));

/// 399-F (Q9): two tabs show Effective contents of one context, each with its request pending.
/// The first one's diagram removed, its tab goes and what it kept, its request not cancelled, as
/// the other tab still shows the context; the other's removed, its request is cancelled.
#[test]
fn a_tab_gone_with_its_diagram_cancels_its_request_unless_another_shows_its_context() {
    let (mut h, _, diagram) = diagram_harness();
    let shown = Uuid::parse(&diagram).unwrap();
    let [one, two] = ["One", "Two"].map(|name| {
        let s = h.state_mut().session.as_mut().unwrap();
        let st = s.doc();
        let schema = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_mof::toy::PACKAGE)).unwrap()).unwrap();
        let made = s.execute("diagram.add", &json!({ "kind": SKETCH, "element": schema.to_string(), "name": name })).unwrap();
        Uuid::parse(made.value["id"].as_str().unwrap()).unwrap()
    });
    for tab in [one, two, shown] {
        crate::canvas::open(h.state_mut(), tab);
    }
    h.run();
    let shell = h.state_mut();
    let (revision, changes) = (shell.session.as_ref().unwrap().token(), shell.session.as_ref().unwrap().doc().changes());
    for (tab, request) in [(one, 1), (two, 2)] {
        let authored = Aside { pan: egui::Vec2::ZERO, zoom: 1.0, selection: Vec::new() };
        let reading = Standing::Updating { last: None };
        let showing = Showing::Effective {
            by: &PENDING,
            context: shown,
            request: Some(request),
            revision,
            reading,
            held: None,
            authored,
            fit: Fit::Next,
            changes,
        };
        shell.canvas.effective.insert(tab, EffectiveView { showing, published: None });
    }
    let remove = |h: &mut Harness<'static, Shell>, d: Uuid| {
        h.state_mut().session.as_mut().unwrap().execute("diagram.remove", &json!({ "diagram": d.to_string() })).unwrap();
        h.run();
    };
    remove(&mut h, one);
    assert!(!h.state().canvas.tabs.contains(&one) && !h.state().canvas.effective.contains_key(&one), "its tab gone, and what it kept");
    assert_eq!(*PENDING.0.lock().unwrap(), Vec::<u64>::new(), "the other tab still shows the context");
    remove(&mut h, two);
    assert_eq!(*PENDING.0.lock().unwrap(), vec![2], "the last tab showing it gone: its request cancelled");
}
