//! Effective contents on a diagram's tab (Decision 7, "Effective-mode interaction contract"), which
//! name no notation: what a diagram kind answers about the effective contents its diagrams show
//! ([`EffectiveContents`], asked through [`crate::kinds::DiagramKind::effective`]), how a request
//! for them stands ([`Reading`]) and what the canvas can draw of it ([`Drawing`]), the temporary
//! scene a published result is drawn from ([`Arranged`]), and what the canvas keeps for each tab
//! that has shown them ([`EffectiveView`], how its request stands among it, [`Standing`], in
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
    /// Published: the context's path as the result read it, never as the live model has it now,
    /// and what the canvas can draw of it.
    Published { path: String, drawing: Drawing },
    /// It gave no result, and why.
    Failed(Failed),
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

/// What the canvas can draw of a published result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawing {
    /// Its cards, as the notation arranged them for the result.
    Scene(Arc<dyn Arranged>),
    /// Nothing: the context has no effective contents.
    Empty,
    /// No cards: drawing them would pass the cap of `cap` of what `counted` names, in the
    /// notation's words in the language shown, after a number. `counts` are the result's cards and
    /// lines, none when drawing stopped before counting them. The result itself is whole.
    CanvasLimit { counts: Option<(u64, u64)>, counted: String, cap: u64 },
}

/// Why a request gave no result, as far as it decides what the user can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    /// It stopped before it finished: past its deadline, cancelled, or for the moment's reasons
    /// rather than the model's. Asking again may finish.
    Transient,
    /// It would reach `attempted` of what `counted` names, in the notation's words in the language
    /// shown, after a number, past the cap of `cap`. Asking again unchanged reaches it again.
    Limit { counted: String, attempted: u64, cap: u64 },
    /// The model as it is gives the context no effective contents (a model invalid as stored, or
    /// a resolution that cannot be made). Asking again unchanged gives none either.
    Unresolvable,
}

/// How the request of a tab showing Effective contents stands, as the tab keeps it from frame to
/// frame and draws it: a [`Reading`] that is never gone, since a request no longer held is asked
/// for again while the tab updates and one answered keeps how it read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Still being worked out. `last` is the scene the tab drew when it began to update, kept drawn
    /// under words that say it is updating, so it never reads as current; none after a failure, an
    /// empty result or one past the canvas's limits, or on entering.
    Updating { last: Option<Arc<dyn Arranged>> },
    /// Published, as [`Reading::Published`] read.
    Published { path: String, drawing: Drawing },
    /// It gave no result, and why.
    Failed(Failed),
}

impl Standing {
    /// The scene the canvas draws: a published result's, or the last one while updating.
    pub fn scene(&self) -> Option<&Arc<dyn Arranged>> {
        match self {
            Standing::Updating { last } => last.as_ref(),
            Standing::Published { drawing: Drawing::Scene(scene), .. } => Some(scene),
            Standing::Published { .. } | Standing::Failed(_) => None,
        }
    }

    /// Updating from here: the scene drawn now stays drawn until the next result is published.
    pub fn updating(&self) -> Standing {
        Standing::Updating { last: self.scene().cloned() }
    }
}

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
    /// no number), as it stands (`reading`), the scene drawn read from it; with the authored view
    /// set aside, and whether the view is still to be fitted to the next scene drawn, as on the
    /// tab's first entry or after View ▸ Whole diagram. A request answered and since followed by
    /// another keeps how it read.
    Effective { context: Uuid, request: Option<u64>, reading: Standing, authored: Aside, fit: bool },
}

/// The authored view set aside while a tab shows Effective contents: its pan, zoom and selection,
/// the selection by ids, so what an edit made meanwhile removed is left out on the way back.
#[derive(Debug, Clone, PartialEq)]
pub struct Aside {
    pub pan: Vec2,
    pub zoom: f32,
    pub selection: Vec<Uuid>,
}
