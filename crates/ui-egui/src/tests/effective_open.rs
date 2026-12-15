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
    fn cards(&self) -> Vec<ResultCard> {
        Vec::new()
    }

    fn lines(&self) -> Vec<ResultLine> {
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

/// A published scene of plain cards at `places`, which no line joins.
struct Placed {
    card: archforge_diagram::figure::Card,
    places: Vec<archforge_diagram::Rect>,
}

impl Placed {
    fn new(places: Vec<archforge_diagram::Rect>) -> Placed {
        let card = archforge_diagram::figure::Card {
            eyebrow: archforge_diagram::figure::Text::said("Class"),
            title: archforge_diagram::figure::CardTitle::Named("Order".to_string()),
            compartments: Vec::new(),
            more: ("", ""),
            hidden: 0,
            elsewhere: false,
            tone: archforge_diagram::figure::Tone::Plain,
            slanted: false,
            braces: None,
            template: Vec::new(),
            owner_path: Vec::new(),
        };
        Placed { card, places }
    }
}

impl Arranged for Placed {
    fn cards(&self) -> Vec<ResultCard> {
        let class = archforge_mof::ClassId::new(0, 0);
        self.places
            .iter()
            .enumerate()
            .map(|(i, &place)| ResultCard { key: Key::new(Arc::new(i)), class, card: self.card.clone(), place, origin: None })
            .collect()
    }

    fn lines(&self) -> Vec<ResultLine> {
        Vec::new()
    }

    fn inspect(&self, _: &Key, _: usize) -> Option<Inspection> {
        None
    }

    fn counterpart(&self, _: &Key) -> Option<Key> {
        None
    }
}

/// A shell whose active tab shows `scene` published at `pan` and `zoom`; gives the tab.
fn showing_placed(scene: Placed, pan: egui::Vec2, zoom: f32) -> (Shell, Uuid) {
    let mut shell = Shell::new(Services::default(), NOTATIONS, &SCREENS);
    let tab = Uuid::parse("01900000-0000-7000-8000-000000000001").unwrap();
    let authored = Aside { pan: egui::Vec2::ZERO, zoom: 1.0, selection: Vec::new() };
    let verification = Verification { checks: Checks::NoViolations, unresolved: Vec::new(), unsettled: Vec::new(), unsettled_total: 0 };
    let reading = Standing::Published { drawing: Drawing::Scene(Arc::new(scene)), verification, selected: None };
    let revision = archforge_engine::Revision { history: 1, revision: 0 };
    let showing =
        Showing::Effective { by: &Unasked, context: tab, request: None, revision, reading, held: None, authored, fit: Fit::Kept, changes: 0 };
    shell.canvas.effective.insert(tab, EffectiveView { showing, published: None });
    (shell.canvas.tabs, shell.canvas.active) = (vec![tab], Some(tab));
    (shell.canvas.pan, shell.canvas.zoom) = (pan, zoom);
    (shell, tab)
}

/// AR-892: on a canvas too short to hold anything between the Leave offer and the toolbar, the
/// scene under the offer stays as it was: it neither moves behind the toolbar nor shrinks to the
/// least zoom.
#[test]
fn a_scene_with_no_room_under_the_leave_offer_stays_as_it_was() {
    let (pan, zoom) = (egui::vec2(20.0, 60.0), 1.0);
    let (mut shell, tab) = showing_placed(Placed::new(vec![archforge_diagram::Rect::new(0.0, 0.0, 240.0, 160.0)]), pan, zoom);
    // A canvas 200 tall, the offer's foot 150 down it: what is left above the toolbar starts
    // under it.
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 200.0));
    crate::effective_view::make_room(&mut shell, tab, canvas, 150.0);
    assert_eq!((shell.canvas.pan, shell.canvas.zoom), (pan, zoom));
}

/// AR-892: a scene wider than the canvas even at the least zoom keeps its place across when it
/// moves from under the Leave offer: the card's right end, in view at the canvas's middle, stays
/// in view rather than the scene's left end snapping to the canvas's left.
#[test]
fn a_scene_too_wide_for_the_canvas_keeps_its_place_across_under_the_leave_offer() {
    let least = crate::canvas::ZOOM_RANGE.0;
    // A card 20000 wide, 2000 on the screen at the least zoom, its right end 300 across.
    let (mut shell, tab) =
        showing_placed(Placed::new(vec![archforge_diagram::Rect::new(0.0, 0.0, 20000.0, 160.0)]), egui::vec2(-1700.0, 60.0), least);
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(600.0, 800.0));
    crate::effective_view::make_room(&mut shell, tab, canvas, 150.0);
    let end = shell.canvas.pan.x + 20000.0 * shell.canvas.zoom;
    assert!((0.0..=600.0).contains(&end), "the card's right end in view: {end}");
    assert!(shell.canvas.pan.y > 60.0, "moved down from under the offer: {:?}", shell.canvas.pan);
}

/// AR-892: a scene shrunk to the canvas's width as it moves from under the Leave offer lies between
/// the canvas's sides wherever the canvas starts, its edges at fractions of a point included, and
/// moving it never fails.
#[test]
fn a_scene_shrunk_to_the_canvas_width_lies_between_its_sides() {
    let (pan, zoom) = (egui::vec2(-120.0, 60.0), 2.0);
    let (mut shell, tab) = showing_placed(Placed::new(vec![archforge_diagram::Rect::new(0.0, 0.0, 400.0, 100.0)]), pan, zoom);
    for i in 0..4096_u16 {
        let at = egui::pos2(f32::from(i) * 0.37, 0.0);
        let canvas = egui::Rect::from_min_size(at, egui::vec2(500.0 + f32::from(i % 97) * 0.29, 800.0));
        (shell.canvas.pan, shell.canvas.zoom) = (pan, zoom);
        crate::effective_view::make_room(&mut shell, tab, canvas, 150.0);
        let left = at.x + shell.canvas.pan.x;
        let right = left + 400.0 * shell.canvas.zoom;
        assert!(shell.canvas.zoom < zoom, "{canvas:?}: shrunk to the width: {}", shell.canvas.zoom);
        assert!(canvas.left() <= left && right <= canvas.right() + 0.01, "{canvas:?}: between the sides: {left} to {right}");
    }
}
