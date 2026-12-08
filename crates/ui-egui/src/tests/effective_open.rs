//! Open editable source on a result read at a revision the window no longer shows (399-H). With
//! 399-F the tab's canvas asks again before Properties draws in each frame, so only a change made
//! between the two in one frame comes to it: it goes nowhere, says why, and the tab asks again.

use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::effective::{
    Arranged, Aside, Checks, Drawing, EffectiveContents, EffectiveView, Fit, Inspection, Key, Reading, ResultCard, ResultLine, Showing, Standing,
    Verification,
};
use archforge_shell_api::source_destination::SourceAt;

use super::*;

/// A published scene whose result read its sources at a revision the window no longer shows.
struct Stale;

impl Arranged for Stale {
    fn cards(&self) -> Vec<ResultCard<'_>> {
        Vec::new()
    }

    fn lines(&self) -> Vec<ResultLine<'_>> {
        Vec::new()
    }

    fn inspect(&self, _: &Key, _: usize) -> Option<Inspection> {
        None
    }

    fn counterpart(&self, _: &Key) -> Option<Key> {
        None
    }

    fn source_at(&self, _: &CtxRef<'_>, _: Uuid) -> SourceAt {
        SourceAt { current: false, ..SourceAt::default() }
    }
}

/// Effective contents nobody asks for: the tab only needs to show a scene published.
struct Unasked;

impl EffectiveContents for Unasked {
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

/// 399-H: Open editable source on a result read at another revision opens no tab, says the result
/// is updating, and forgets the tab's request, so it asks again.
#[test]
fn a_source_read_at_another_revision_goes_nowhere_and_the_tab_asks_again() {
    let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    let [tab, source] = ["01900000-0000-7000-8000-000000000001", "01900000-0000-7000-8000-000000000002"].map(|u| Uuid::parse(u).unwrap());
    let authored = Aside { pan: egui::Vec2::ZERO, zoom: 1.0, selection: Vec::new() };
    let verification = Verification { checks: Checks::NoViolations, unresolved: Vec::new(), unsettled: Vec::new(), unsettled_total: 0 };
    let reading = Standing::Published { drawing: Drawing::Scene(Arc::new(Stale)), verification, selected: Some(Key::new(Arc::new("Order"))) };
    let revision = archforge_engine::Revision { history: 1, revision: 0 };
    let showing =
        Showing::Effective { by: &Unasked, context: tab, request: Some(7), revision, reading, held: None, authored, fit: Fit::Kept, changes: 0 };
    shell.canvas.effective.insert(tab, EffectiveView { showing, published: None });
    (shell.canvas.tabs, shell.canvas.active) = (vec![tab], Some(tab));
    crate::effective_open::open(&mut shell, source);
    assert_eq!((shell.canvas.active, shell.canvas.tabs.clone()), (Some(tab), vec![tab]), "no tab opens");
    let said = "This result was worked out before the latest change. It is updating; open the source again once it shows.";
    assert_eq!(shell.canvas.notice.as_deref(), Some(said));
    assert!(matches!(shell.canvas.effective[&tab].showing, Showing::Effective { request: None, .. }), "the tab asks again");
}
