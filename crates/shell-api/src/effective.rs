//! Effective contents on a diagram's tab (Decision 7, "Effective-mode interaction contract"), which
//! name no notation: what a diagram kind answers about the effective contents its diagrams show
//! ([`EffectiveContents`], asked through [`crate::kinds::DiagramKind::effective`]), how a request
//! for them stands ([`Reading`]), the temporary scene a published result is drawn from
//! ([`Arranged`]), and what the canvas keeps for each tab that has shown them ([`EffectiveView`], in
//! [`crate::canvas::State::effective`], so it is parked and set aside with the tabs). The shell
//! draws the toggle, the band and the scene's cards from these (`archforge_ui_egui::effective_view`);
//! the results, the worker that resolves and arranges them and their words stay the notation's.

use std::sync::Arc;

use archforge_diagram::figure::Card;
use archforge_mof::{Obj, Store, Uuid};
use egui::Vec2;

use crate::cx::Ctx;

/// What a diagram kind answers about the effective contents its diagrams show: the context a
/// diagram shows them for, and its requests for them, which only read.
pub trait EffectiveContents: Sync {
    /// The context whose effective contents the diagram `d` shows, by its element's id (a UML
    /// structure diagram's owning package); none: `d` shows none, and the canvas offers no toggle.
    fn context(&self, store: &Store, d: Obj) -> Option<Uuid>;
    /// Asks for the effective contents of `context` as the project shows them now, its working
    /// revision or the version shown; gives the request's number, none without a project. The same
    /// context asked again while it is pending gives the same request.
    fn request(&self, cx: &mut Ctx, egui: &egui::Context, context: Uuid) -> Option<u64>;
    /// Where `request` stands, once what finished is published.
    fn read(&self, cx: &mut Ctx, egui: &egui::Context, request: u64) -> Reading;
    /// Cancels `request` while it is pending; nothing for one answered or not held.
    fn cancel(&self, cx: &mut Ctx, request: u64);
    /// The authored source path of `touched`, a live object a step of the history changed, in the
    /// words of the band's path (UML's `Model::Sales::Order`), a diagram's node or line taken as
    /// the element it shows; none for what has none, and the shell tries the next thing the step
    /// changed (399-B: an Undo or a Redo on the tab names what it touched).
    fn source_path(&self, store: &Store, touched: Obj) -> Option<String>;
}

/// Where a request for effective contents stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// Still being worked out.
    Updating,
    /// Published: the context's path as the result read it, never as the live model has it now, and
    /// the scene the notation arranged for the result, none past the canvas's limits.
    Published { path: String, scene: Option<Arc<dyn Arranged>> },
    /// It gave no result.
    Failed,
    /// No longer held: replaced by another request, or answered and followed by another.
    Gone,
}

/// A published result's temporary scene as the notation arranged and keeps it (Decision 8): its
/// cards in drawing order, each described as an authored card is and placed in diagram units, which
/// no store holds. The notation names a card by its place in that order, for that one result.
pub trait Arranged: Send + Sync {
    /// Its cards, each with its place.
    fn cards(&self) -> Vec<(&Card, archforge_diagram::Rect)>;
}

impl std::fmt::Debug for dyn Arranged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Arranged({} cards)", self.cards().len())
    }
}

/// Two scenes are equal when they are the one the notation published.
impl PartialEq for dyn Arranged {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

impl Eq for dyn Arranged {}

/// What a diagram's tab keeps once it has shown Effective contents: the view showing, with the
/// other kept for the way back, and the context and path of the last result published to it, which
/// the band shows while a newer one is updating.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveView {
    pub showing: Showing,
    pub published: Option<(Uuid, String)>,
}

/// Which of a tab's views shows. The canvas's pan and zoom are always the one showing.
#[derive(Debug, Clone, PartialEq)]
pub enum Showing {
    /// The authored diagram, with the effective pan and zoom as last left, for the next entry; none
    /// until an entry has fitted a scene into view, so the next one fits the first published to it.
    Authored { effective: Option<(Vec2, f32)> },
    /// The effective contents of `context`, asked for by `request` (none while the notation gave
    /// no number), with the authored view set aside; the scene of the last result published to
    /// this entry, none before one is or for one past the canvas's limits; and whether the view is
    /// still to be fitted to the next scene published, as on the tab's first entry or after View ▸
    /// Whole diagram.
    Effective { context: Uuid, request: Option<u64>, authored: Aside, scene: Option<Arc<dyn Arranged>>, fit: bool },
}

/// The authored view set aside while a tab shows Effective contents: its pan, zoom and selection,
/// the selection by ids, so what an edit made meanwhile removed is left out on the way back.
#[derive(Debug, Clone, PartialEq)]
pub struct Aside {
    pub pan: Vec2,
    pub zoom: f32,
    pub selection: Vec<Uuid>,
}
