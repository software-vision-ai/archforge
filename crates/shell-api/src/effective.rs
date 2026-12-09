//! Effective contents on a diagram's tab (Decision 7, "Effective-mode interaction contract"), which
//! name no notation: what a diagram kind answers about the effective contents its diagrams show
//! ([`EffectiveContents`], asked through [`crate::kinds::DiagramKind::effective`]), how a request
//! for them stands ([`Reading`]) and what the canvas can draw of it ([`Drawing`]), the temporary
//! scene a published result is drawn from ([`Arranged`]), each of its results by the notation's own
//! [`Key`], what Properties shows of the result selected there ([`Inspection`]), and what the
//! canvas keeps for each tab that has shown them ([`EffectiveView`], how its request stands among
//! it, [`Standing`], with the result selected in a published scene, in
//! [`crate::canvas::State::effective`], so it is parked and set aside with the tabs). A tab follows
//! the project's revision (399-F): it keeps the revision its request was asked at and asks again
//! once the project shows another, and the result selected in one scene is kept in the next only by
//! its counterpart there ([`Arranged::counterpart`]). The shell draws the toggle, the band and the
//! scene's cards and lines from these and selects among them (`archforge_ui_egui::effective_view`),
//! and lists the selected result's sources in Properties (`archforge_ui_egui::effective_sources`);
//! the results, the worker that resolves and arranges them and their words stay the notation's.

use std::any::Any;
use std::fmt::{Debug, Display};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

use archforge_diagram::figure::{Card, Line};
use archforge_engine::Revision;
use archforge_mof::{ClassId, Obj, Store, Uuid};
use egui::Vec2;

use crate::cx::{Ctx, CtxRef};
use crate::source_destination::SourceAt;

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
    /// Where `request` stands, once what finished is published. A tab reads its request while it
    /// updates and never once it is answered, so what a reading works out from a result, how far it
    /// is verified, is worked out once for each result the tab shows.
    fn read(&self, cx: &mut Ctx, egui: &egui::Context, request: u64) -> Reading;
    /// Cancels `request` while it is pending; nothing for one answered or not held.
    fn cancel(&self, cx: &mut Ctx, request: u64);
    /// The authored source path of `touched`, a live object a step of the history changed, read as
    /// the band's path is: its names, outermost first (UML's `Model`, `Sales`, `Order`), which the
    /// shell joins as every path ([`crate::panels::PATH_SEP`]); a diagram's node or line taken as
    /// the element it shows; none for what has none, and the shell tries the next thing the step
    /// changed (399-B: an Undo or a Redo on the tab names what it touched).
    fn source_path(&self, store: &Store, touched: Obj) -> Option<Vec<String>>;
}

impl Debug for dyn EffectiveContents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EffectiveContents")
    }
}

/// Two are equal when they are the one a diagram kind gave.
impl PartialEq for dyn EffectiveContents {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

/// Where a request for effective contents stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// Still being worked out.
    Updating,
    /// Published: the context's path as the result read it, never as the live model has it now, by
    /// its names, outermost first, so a name is never split however it is written; what the canvas
    /// can draw of it, and how far it is verified.
    Published { path: Vec<String>, drawing: Drawing, verification: Verification },
    /// It gave no result, and why.
    Failed(Failed),
    /// No longer held: replaced by another request, or answered and followed by another.
    Gone,
}

/// A published result's temporary scene as the notation arranged and keeps it (Decision 8): its
/// cards in drawing order, each described as an authored card is and placed in diagram units, which
/// no store holds, and its lines between them. The canvas reads its cards and lines once for each
/// width of the canvas and language shown, and keeps them, never in each frame (AR-910).
pub trait Arranged: Send + Sync {
    /// Its cards, in drawing order.
    fn cards(&self) -> Vec<ResultCard>;
    /// Its lines, drawn under the cards.
    fn lines(&self) -> Vec<ResultLine>;
    /// The card or line drawn here that shows what `old`, the key of a result in an earlier scene
    /// published for the same context, showed, by the notation's own rule for a result's
    /// counterpart across revisions (Decision 13, 399-F); none when nothing drawn here is, or when
    /// more than one could be.
    fn counterpart(&self, old: &Key) -> Option<Key>;
    /// The card drawn here whose result holds the authored element `source`, having it among its
    /// sources or holding a result that has (a member's card), else such a line, each the first in
    /// drawing order; none when no result drawn here does. What the search finds goes there. A
    /// scene that does not say holds nothing the search finds.
    fn holding(&self, source: Uuid) -> Option<Key> {
        let _ = source;
        None
    }
    /// What Properties shows of its card's or line's result `key` (399-D), read from the published
    /// result alone, never from the live model, which it is not given: the paths are those the
    /// result was resolved with. Lists the result's first `pages` pages of sources, at least the
    /// first, each the most the notation pages (UML's 100); none for a key the scene does not show.
    fn inspect(&self, key: &Key, pages: usize) -> Option<Inspection>;
    /// Where the authored source `source`, one this result lists ([`Source::id`]), shows in the
    /// model as the window `cx` shows it now, read as Open editable source is taken on it (399-H):
    /// unlike the rest, read from the live model, and whether that is where the result read it. A
    /// scene that does not say shows its sources in Models and Properties alone.
    fn source_at(&self, cx: &CtxRef<'_>, source: Uuid) -> SourceAt {
        let _ = (cx, source);
        SourceAt { current: true, ..SourceAt::default() }
    }
}

/// What Properties shows of a result selected in a published scene (399-D, FigCraft E2), all in
/// the notation's words: its name, what it is under the name, and its sources as far as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub name: String,
    /// What it is, read only (UML's "Effective result · Read only", after the metatype of a result
    /// shown generically).
    pub kind: String,
    pub sources: Sources,
}

/// A result's sources as far as listed, a page at a time: each authored source once, however
/// many ways it comes by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    /// The result's authored sources, listed or not.
    pub total: usize,
    /// Whether sources follow the last listed.
    pub more: bool,
    pub sources: Vec<Source>,
}

/// What Properties last read of a result ([`Arranged::inspect`]), with what it was read for: the
/// scene, the result, the pages and the language its words are in. It is read again only when one
/// of them changes; a scene never changes, and another result published is another scene (399-D).
/// The scene is held weakly, by identity alone, so a scene no tab shows any more is not kept.
#[derive(Debug, Clone)]
pub struct Inspected {
    pub scene: Weak<dyn Arranged>,
    pub key: Key,
    pub pages: usize,
    pub language: String,
    pub inspection: Option<Arc<Inspection>>,
}

impl Inspected {
    /// Whether it was read for `scene`, the very one, `key`, `pages` and `language`.
    pub fn of(&self, scene: &Arc<dyn Arranged>, key: &Key, pages: usize, language: &str) -> bool {
        std::ptr::addr_eq(self.scene.as_ptr(), Arc::as_ptr(scene)) && self.key == *key && self.pages == pages && self.language == language
    }
}

impl PartialEq for Inspected {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.scene, &other.scene)
            && (&self.key, self.pages, &self.language, &self.inspection) == (&other.key, other.pages, &other.language, &other.inspection)
    }
}

/// One authored source of a result: its element's id, which names its row, where it comes from
/// in words (UML's "Local", "Merged"), its path as the result was resolved with it, by its names,
/// outermost first, and what it contributes to the result, one each, as the result's card lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: Uuid,
    pub origin: String,
    pub path: Vec<String>,
    pub contributions: Vec<Contribution>,
}

/// What a source contributes to a result: a row of the result's card, as the card lists it, and,
/// where the result leaves that row unsettled (UML's "Type unresolved"), what this source alone
/// gives it, in the notation's words (399-E2); none where the row is settled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub text: String,
    pub alternative: Option<String>,
}

/// A card of a published scene: the result it shows, the metaclass of that result, which the shell
/// says the card's kind by in the words Models uses, never by its eyebrow, described as an authored
/// card is and placed in diagram units, and where that result comes from in the notation's words in
/// the language shown, which the shell writes over the card and says with it (FigCraft E2: "Local +
/// Merged"); none for no origin. A copy of the scene's own, which the canvas keeps.
#[derive(Clone)]
pub struct ResultCard {
    pub key: Key,
    pub class: ClassId,
    pub card: Card,
    pub place: archforge_diagram::Rect,
    pub origin: Option<String>,
}

/// A line of a published scene: the result it shows, described as an authored line is, its
/// keywords and its ends' qualifiers among it, and the cards it runs between, from its source to
/// its target, by their places in the same scene's [`Arranged::cards`], which join it to them
/// within that scene and name nothing past it. Beside it what an authored line takes from its
/// diagram and its element instead: the name written at its middle, as an authored line's name
/// label is, none when it has none; and, in the notation's words in the language shown, what kind
/// of relationship it is and where its result comes from, as a card's origin is, which the shell
/// says with it ("Association", "Local"), none for what the notation does not say. A copy of the
/// scene's own, which the canvas keeps.
#[derive(Clone)]
pub struct ResultLine {
    pub key: Key,
    pub line: Line,
    pub ends: [usize; 2],
    pub name: Option<String>,
    pub kind: Option<String>,
    pub origin: Option<String>,
}

/// A result as the notation that published it keys it (Decision 13), opaque to the shell, which
/// only tells two apart and hashes one as the notation does: never a model element's id, and equal
/// for the same result in each result published for one context, never for another, so a selection
/// or the keyboard's stop made by it names the same result in the next (399-F) where a place in the
/// drawing order would not. The notation reads its own key back ([`Key::of`]). Written, it is the
/// result's word in the automation id of its card or line on the canvas (AR-889).
#[derive(Clone)]
pub struct Key(Arc<dyn Keyed>);

impl Key {
    /// The notation's own key `key`, shared, not copied. Written ([`Display`]), it is one word, the
    /// same for equal keys and another for any other, with no space.
    pub fn new<K: Eq + Hash + Debug + Display + Send + Sync + 'static>(key: Arc<K>) -> Key {
        Key(key)
    }

    /// The notation's own key, when it is a `K`.
    pub fn of<K: 'static>(&self) -> Option<&K> {
        self.0.as_any().downcast_ref()
    }
}

/// Two keys are equal when they are one notation's keys of one kind, and equal as that notation's.
impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        self.0.is(other.0.as_any())
    }
}

impl Eq for Key {}

/// A key hashes as the notation's own key does, so equal keys hash alike.
impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash_into(state);
    }
}

impl Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&*self.0, f)
    }
}

/// A key is written as the notation writes its own.
impl Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&*self.0, f)
    }
}

/// What a notation's key is to the shell: one it can tell from another, and write.
trait Keyed: Any + Debug + Display + Send + Sync {
    fn as_any(&self) -> &dyn Any;
    /// Whether `other` is this key.
    fn is(&self, other: &dyn Any) -> bool;
    /// Feeds this key to `state` as the notation hashes it.
    fn hash_into(&self, state: &mut dyn Hasher);
}

impl<K: Eq + Hash + Debug + Display + Send + Sync + 'static> Keyed for K {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn is(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<K>() == Some(self)
    }

    fn hash_into(&self, mut state: &mut dyn Hasher) {
        self.hash(&mut state);
    }
}

impl std::fmt::Debug for dyn Arranged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Arranged({} cards, {} lines)", self.cards().len(), self.lines().len())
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
    /// Its cards and lines, as the notation arranged them for the result.
    Scene(Arc<dyn Arranged>),
    /// Nothing: the context has no effective contents.
    Empty,
    /// No cards: drawing them would pass the cap of `cap` of what `counted` names, in the
    /// notation's words in the language shown, after a number. `counts` are the result's cards and
    /// lines, none when drawing stopped before counting them. The result itself is whole.
    CanvasLimit { counts: Option<(u64, u64)>, counted: String, cap: u64 },
}

/// How far a published result is verified (Decision 6, "Validation state and edit contract"): what
/// its rule checks found, with the first of the checks it could not evaluate, and the first of what
/// it leaves unsettled, each in the notation's words in the language shown (a type no rule gives,
/// with what each source gives), with how many there are in all. Part of the result it is
/// published with, so a newer request updating or failed never shows it as current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verification {
    /// What the rule checks found.
    pub checks: Checks,
    /// The first of the checks counted by [`Checks::NotFullyVerified`], at most
    /// [`Verification::CHECKS`], as the notation words its findings elsewhere; Properties lists them
    /// (FigCraft E2). None while the checks found anything else.
    pub unresolved: Vec<String>,
    /// The first of what the result leaves unsettled, at most [`Verification::LISTED`].
    pub unsettled: Vec<String>,
    /// How many things it leaves unsettled in all.
    pub unsettled_total: u64,
}

impl Verification {
    /// The most of what a result leaves unsettled that a reading says; the band says how many more.
    pub const LISTED: usize = 3;
    /// The most of its unresolved checks that a reading words; Properties says how many more.
    pub const CHECKS: usize = 100;
}

/// What a result's rule checks found. Known violations dominate unresolved checks: a result with
/// both has [`Checks::Violations`], never [`Checks::NotFullyVerified`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checks {
    /// Its rules are not checked.
    NotChecked,
    /// No violation and no unresolved check in the scope checked.
    NoViolations,
    /// No known violation, but `unresolved` checks could not be evaluated.
    NotFullyVerified { unresolved: u64 },
    /// `violations` known violations.
    Violations { violations: u64 },
}

/// Why a request gave no result, as far as it decides what the user can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    /// It stopped before it finished: past its deadline, cancelled, or for the moment's reasons
    /// rather than the model's. Asking again may finish.
    Transient,
    /// It would reach `attempted` of what `counted` names, in the notation's words in the language
    /// shown, after a number, past the cap of `cap`, a limit `of` what it names. Asking again
    /// unchanged reaches it again.
    Limit { of: Bounded, counted: String, attempted: u64, cap: u64 },
    /// The model as it is gives the context no effective contents. Asking again unchanged gives
    /// none either.
    Unresolvable,
    /// The model as it is could not be read for the calculation: what it holds, or the history of
    /// the version shown, does not build again. The cause is the model, not the moment, so asking
    /// again unchanged fails the same way.
    Unbuildable,
    /// The session was opened on a model that breaks, as stored, rules no edit can break, and it
    /// still does: `found` says what, in the notation's words in the language shown, as the
    /// invalid model's banner says it. None until the model is corrected; the authored contents
    /// remain.
    InvalidModel { found: String },
    /// The notation cannot settle the context's effective contents to one stable answer from the
    /// model as it is, a case it does not decide rather than a fault found in the model: `said`
    /// says what it leaves unsettled, in its words in the language shown. Asking again unchanged
    /// gives none either.
    Undecided { said: String },
}

/// What a limit a request reached bounds, which the canvas says reached it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bounded {
    /// Reading the model for the request: how much of it is read.
    Read,
    /// How deep the model's ownership or nesting goes.
    Depth,
    /// The work the calculation spends.
    Work,
    /// The result: how much it holds.
    Result,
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
    /// Published: what the canvas can draw of it, as [`Reading::Published`] read (its path is
    /// kept apart, [`EffectiveView::published`], for the band to show while a newer request
    /// updates), and how far it is verified (399-E2), with the result `selected` in its scene by
    /// its key, never the authored selection (399-C2); none for a drawing with no scene. Only a
    /// published scene is picked in, so nothing is selected while the tab updates or after a
    /// failure; what was selected before is held meanwhile ([`Showing::Effective`]'s `held`) and
    /// selected in the next result published only as its counterpart there (399-F).
    Published { drawing: Drawing, verification: Verification, selected: Option<Key> },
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

    /// The result selected in the scene published; none while updating, whose last scene is never
    /// current, after a failure, and for a published result with no scene.
    pub fn selected(&self) -> Option<&Key> {
        match self {
            Standing::Published { drawing: Drawing::Scene(_), selected, .. } => selected.as_ref(),
            Standing::Published { .. } | Standing::Updating { .. } | Standing::Failed(_) => None,
        }
    }

    /// Updating from here: the scene drawn now stays drawn until the next result is published, with
    /// nothing selected in it (what was is the tab's to hold, [`Showing::Effective`]'s `held`).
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
    pub published: Option<(Uuid, Vec<String>)>,
}

/// Which of a tab's views shows. The canvas's pan and zoom are always the one showing.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::large_enum_variant,
    reason = "one per tab that has shown Effective contents, kept in place; boxing how it stands would only add an allocation each time that changes"
)]
pub enum Showing {
    /// The authored diagram, with the effective pan and zoom as last left, for the next entry; none
    /// until an entry has fitted a scene into view, so the next one fits the first published to it.
    Authored { effective: Option<(Vec2, f32)> },
    /// The effective contents of `context`, which `by`, what the diagram's kind answers about them,
    /// resolves, kept so that a request is cancelled even once the diagram is gone; asked for by
    /// `request` (none while the notation gave no number) at the project's `revision`, the session's
    /// token, with its store at `changes` ([`Store::changes`]), and asked for again once the project
    /// shows another (399-F) or its store has changed since, as after an edit and its Undo, which
    /// bring the revision's number back (399-K); as it stands (`reading`), the scene drawn and the
    /// result selected in it read from it. A request answered and since followed by another at the
    /// same revision keeps how it read. `held` is the result selected in
    /// the last scene published while no scene published shows, as the tab updates or after a
    /// failure, for the next result published to select only as its counterpart there; none while
    /// one shows, whose selection is its own. With the authored view set aside, and how the view
    /// stands to the scenes drawn ([`Fit`]).
    Effective {
        by: &'static dyn EffectiveContents,
        context: Uuid,
        request: Option<u64>,
        revision: Revision,
        reading: Standing,
        held: Option<Key>,
        authored: Aside,
        fit: Fit,
        changes: u64,
    },
}

/// How the view of a tab showing Effective contents stands to the scenes it draws.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    /// The view is the user's: a scene was fitted into it, or it was the view last left.
    Kept,
    /// The next scene drawn is fitted into view first, as on the tab's first entry or after View ▸
    /// Whole diagram.
    Next,
    /// The last scene was fitted into view while a newer request updated, leaving it at `pan` and
    /// `zoom`: the next scene published is fitted again, unless the view has moved from there.
    Stale { pan: Vec2, zoom: f32 },
}

impl Showing {
    /// The result selected in Effective contents, apart from the authored selection
    /// ([`Standing::selected`]); none on the authored diagram, with nothing selected, or with no
    /// published scene.
    pub fn selected(&self) -> Option<&Key> {
        match self {
            Showing::Effective { reading, .. } => reading.selected(),
            Showing::Authored { .. } => None,
        }
    }
}

/// The authored view set aside while a tab shows Effective contents: its pan, zoom and selection,
/// the selection by ids, so what an edit made meanwhile removed is left out on the way back.
#[derive(Debug, Clone, PartialEq)]
pub struct Aside {
    pub pan: Vec2,
    pub zoom: f32,
    pub selection: Vec<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene with nothing in it.
    struct Bare;

    impl Arranged for Bare {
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
    }

    /// Effective contents nobody asks for.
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

    /// 399-C2: a result is selected only in a scene published. A result published with no scene,
    /// empty or past the canvas's limits, selects nothing even when given a key; a scene published
    /// gives the key it was given, until it starts to update, when its scene stays drawn with
    /// nothing selected in it, as after a failure; and the authored diagram has none.
    #[test]
    fn a_result_is_selected_only_in_a_scene_published() {
        let key = Key::new(Arc::new(7_u32));
        let scene: Arc<dyn Arranged> = Arc::new(Bare);
        let verification = Verification { checks: Checks::NoViolations, unresolved: Vec::new(), unsettled: Vec::new(), unsettled_total: 0 };
        let published = |drawing| Standing::Published { drawing, verification: verification.clone(), selected: Some(key.clone()) };
        let limit = Drawing::CanvasLimit { counts: None, counted: "cards in one view".into(), cap: 5000 };
        assert_eq!(published(Drawing::Empty).selected(), None, "empty");
        assert_eq!(published(limit).selected(), None, "past the canvas's limits");
        let shown = published(Drawing::Scene(Arc::clone(&scene)));
        assert_eq!(shown.selected(), Some(&key), "a scene published");
        let updating = shown.updating();
        assert_eq!((updating.scene(), updating.selected()), (Some(&scene), None), "updating: drawn, nothing selected");
        assert_eq!(Standing::Failed(Failed::Transient).selected(), None, "failed");
        let aside = Aside { pan: Vec2::ZERO, zoom: 1.0, selection: Vec::new() };
        let (by, context, revision) = (&Unasked as &'static dyn EffectiveContents, Uuid::v7(0, [1; 10]), Revision { history: 1, revision: 0 });
        let effective =
            Showing::Effective { by, context, request: None, revision, reading: shown, held: None, authored: aside, fit: Fit::Kept, changes: 0 };
        assert_eq!(effective.selected(), Some(&key), "the tab gives its scene's");
        assert_eq!(Showing::Authored { effective: None }.selected(), None, "the authored diagram");
    }
}
