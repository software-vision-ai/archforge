//! What Properties shows beside Effective contents (399-D) is read from the published scene once
//! for what it lists: the scene, the result, its pages and the language. A repaint with none of
//! them changed reads nothing.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use archforge_mof::{Obj, Store};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::effective::{
    Arranged, Aside, Checks, Drawing, EffectiveContents, EffectiveView, Fit, Inspection, Key, Reading, ResultCard, ResultLine, Showing, Sources,
    Standing, Verification,
};

use super::*;
use crate::effective_sources::{Shown, shown};

/// A published scene that answers any result with one of no sources, and counts the reads.
#[derive(Default)]
struct Counted(AtomicUsize);

impl Counted {
    fn reads(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Arranged for Counted {
    fn cards(&self) -> Vec<ResultCard<'_>> {
        Vec::new()
    }

    fn lines(&self) -> Vec<ResultLine<'_>> {
        Vec::new()
    }

    fn inspect(&self, _: &Key, _: usize) -> Option<Inspection> {
        self.0.fetch_add(1, Ordering::SeqCst);
        let sources = Sources { total: 0, more: false, sources: Vec::new() };
        Some(Inspection { name: "Order".to_string(), kind: "Effective result · Read only".to_string(), sources })
    }

    fn counterpart(&self, _: &Key) -> Option<Key> {
        None
    }
}

/// Effective contents nobody asks for: the tab only needs to show a scene published.
struct Unasked;

impl EffectiveContents for Unasked {
    fn context(&self, _: &Store, _: Obj) -> Option<archforge_mof::Uuid> {
        None
    }

    fn request(&self, _: &mut Ctx, _: &egui::Context, _: archforge_mof::Uuid) -> Option<u64> {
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

/// The tab `tab`, active, showing `scene` published with `selected` picked in it.
fn publish(shell: &mut Shell, tab: archforge_mof::Uuid, scene: &Arc<Counted>, selected: &Key) {
    let authored = Aside { pan: egui::Vec2::ZERO, zoom: 1.0, selection: Vec::new() };
    let drawing = Drawing::Scene(Arc::clone(scene) as Arc<dyn Arranged>);
    let verification = Verification { checks: Checks::NoViolations, unresolved: Vec::new(), unsettled: Vec::new(), unsettled_total: 0 };
    let reading = Standing::Published { drawing, verification, selected: Some(selected.clone()) };
    let revision = archforge_engine::Revision { history: 1, revision: 0 };
    let showing =
        Showing::Effective { by: &Unasked, context: tab, request: None, revision, reading, held: None, authored, fit: Fit::Kept, changes: 0 };
    shell.canvas.effective.insert(tab, EffectiveView { showing, published: None });
    shell.canvas.active = Some(tab);
}

/// `n` frames of Properties, each showing the result.
fn frames(shell: &mut Shell, n: usize) {
    for _ in 0..n {
        assert!(matches!(shown(shell), Some(Shown::Result { .. })), "a result shown");
    }
}

/// 399-D: repaints with nothing changed read the result once; another page, another result,
/// another language and another scene each read it once more.
#[test]
fn properties_reads_a_result_once_until_what_it_lists_changes() {
    let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    let tab = archforge_mof::Uuid::parse("01900000-0000-7000-8000-000000000001").unwrap();
    let (order, invoice) = (Key::new(Arc::new("Order")), Key::new(Arc::new("Invoice")));
    let scene = Arc::new(Counted::default());
    publish(&mut shell, tab, &scene, &order);
    frames(&mut shell, 10);
    assert_eq!(scene.reads(), 1, "read once over ten frames");
    shell.panels.sources = Some((tab, order.clone(), 2));
    frames(&mut shell, 10);
    assert_eq!(scene.reads(), 2, "another page");
    publish(&mut shell, tab, &scene, &invoice);
    frames(&mut shell, 10);
    assert_eq!((scene.reads(), shell.panels.sources.clone()), (3, Some((tab, invoice.clone(), 1))), "another result, from its first page");
    shell.state.language = "fr".to_string();
    frames(&mut shell, 10);
    assert_eq!(scene.reads(), 4, "another language");
    let again = Arc::new(Counted::default());
    publish(&mut shell, tab, &again, &invoice);
    frames(&mut shell, 10);
    assert_eq!((scene.reads(), again.reads()), (4, 1), "another scene");
}
