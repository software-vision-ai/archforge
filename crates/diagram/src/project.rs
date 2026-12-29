//! One view for a project of several notations: the selection and the open
//! diagram, and the notations the project holds, each a [`Notation`] that answers for its own
//! diagram kinds and for the elements of its metamodel. The diagram commands and the skill
//! commands ask the view; the view asks the notation that owns a diagram's kind or an element's
//! class. The shared commands here select, remove and describe elements of any notation. The view
//! also keeps the preview tokens of this session ([`PreviewTokens`]), never saved.

use std::any::Any;
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use archforge_core::skills::{SkillHost, TypeNames};
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Params, Reason, always, cmd};
use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Uuid};
use serde_json::{Value as Json, json};

use crate::figure::{Card, Line};
use crate::grid::{Outline, Rect};
use crate::{DiagramView, LineRole};

/// A node's width and height when its notation names none.
pub const DEFAULT_SIZE: (f64, f64) = (160.0, 100.0);

/// Why a diagram of `kind` cannot be of `element` by its class alone, as `notation` says of it
/// ([`Notation::is_of`]); none when it can.
pub fn of_class_problem<N: Notation + ?Sized>(notation: &N, store: &Store, kind: &str, element: Obj) -> Option<String> {
    let class = store.class_of(element).ok();
    let named = class.map(|c| store.universe().class_name(c).to_lowercase()).unwrap_or_default();
    (!class.is_some_and(|c| notation.is_of(kind, c))).then(|| format!("{} is not of {}", a_diagram(kind), with_article(&named)))
}

/// A kind of element, in lower case, with its article, as a refusal names it: a class, an actor, a
/// use case.
pub fn with_article(what: &str) -> String {
    // A u that is spoken as in use, or by its letter's name as in uml, takes no n.
    let vowel = what.starts_with(['a', 'e', 'i', 'o', 'u']) && !["us", "uml"].iter().any(|u| what.starts_with(u));
    let article = if vowel { "an" } else { "a" };
    format!("{article} {what}")
}

/// A diagram of `kind` with its article, as a refusal names it by the kind's own word: an er diagram.
pub fn a_diagram(kind: &str) -> String {
    with_article(&format!("{kind} diagram"))
}

/// What a notation brings to a project's view: its diagram kinds and what they show, where its
/// elements may carry skills, and how its elements are removed and described. Every answer is about
/// the notation's own kinds and the classes of its own metamodel; the view asks no other.
pub trait Notation: Send + Sync + 'static {
    /// The notation's name, for messages.
    fn name(&self) -> &'static str;
    /// The index of the metamodel whose classes are the notation's elements.
    fn metamodel(&self) -> u16;
    /// Its diagram kinds, such as `er`.
    fn kinds(&self) -> &'static [&'static str] {
        &[]
    }
    /// The types a diagram of `kind`, one of its kinds, may have, the default first: a UML
    /// structure diagram's class, package and object (AR-956). None by default: a kind without
    /// types. A diagram's type is kept in core tags ([`crate::types`]).
    fn types(&self, kind: &str) -> &'static [&'static str] {
        let _ = kind;
        &[]
    }
    /// How `diagram.arrange` places the boxes of a diagram of `kind`, one of its kinds, and of type
    /// `ty`, one of the kind's types, none for a kind without types: in layers along their lines by
    /// default.
    fn layout(&self, kind: &str, ty: Option<&str>) -> crate::arrange::Layout {
        let _ = (kind, ty);
        crate::arrange::Layout::Layers
    }
    /// Whether a diagram of `kind` must be of an element.
    fn needs_element(&self, kind: &str) -> bool {
        let _ = kind;
        false
    }
    /// Whether a diagram of `kind` may be of an element of `class`.
    fn is_of(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    /// Why a diagram of `kind` cannot be of `element`, in words for an agent, none when it can: by
    /// default as [`Notation::is_of`] says of its class ([`of_class_problem`]). A notation that asks
    /// more of an element than its class answers here.
    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String> {
        of_class_problem(self, store, kind, element)
    }
    /// Whether the first diagram of `kind` of an element of `class` becomes that element's default
    /// as it is made, a binding naming it (Decision 10, AR-579). None does by default.
    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    /// Whether a diagram of `kind` shows elements of `class` as nodes.
    fn shows(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    /// Whether `diagram`, of one of its kinds, may show `element`, beyond its class.
    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        let _ = (store, diagram, element);
        true
    }
    /// Whether a diagram of `kind` shows elements of `class` as edges.
    fn connects(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    /// The two ends of one of its relationship elements, source first.
    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        let _ = (store, element);
        None
    }
    /// The text slots a label of an element of `class` may show.
    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        let _ = class;
        &[]
    }
    /// A node's width and height for an element of `class` when the user names none.
    fn default_size(&self, class: ClassId) -> (f64, f64) {
        let _ = class;
        DEFAULT_SIZE
    }
    /// The width and height a new node of `element` takes on `diagram` when the user names none:
    /// its class's by default; a notation whose card is as wide as what the element says answers
    /// here. A node placed already keeps its size.
    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        let _ = diagram;
        store.class_of(element).map_or(DEFAULT_SIZE, |class| self.default_size(class))
    }
    /// The card a node of `element` shows on `diagram`, when the notation draws one; None draws a
    /// plain box with the element's name.
    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Card> {
        let _ = (store, element, diagram);
        None
    }
    /// [`Notation::card`] asked by what draws or reads a whole diagram, which has told once whether one
    /// of its lines says a card's row, `row_lines` ([`LineRole::Row`], [`crate::Grid::row_lines`]): on a
    /// diagram without such a line a notation looks for none card by card. The card itself by default.
    fn card_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Card> {
        let _ = row_lines;
        self.card(store, element, diagram)
    }
    /// How much taller than its node the canvas draws `element`'s card on `diagram`, in the card's
    /// units: the height of the rows the card lists that a line of `element` there would say in their
    /// place but, as a merge or a file leaves it, does not say. The node keeps the height it was given
    /// while the line said them; the card is drawn no taller than its rows need. None by default.
    fn card_rows_given_back(&self, store: &Store, element: Obj, diagram: Obj) -> f32 {
        let _ = (store, element, diagram);
        0.0
    }
    /// The card a node of `element` on `diagram` is sized for: its [`card`](Self::card) with the rows
    /// its lines there give back ([`card_rows_given_back`](Self::card_rows_given_back)) left out, as
    /// the canvas draws those past the node. The card itself by default.
    fn own_card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Card> {
        self.card(store, element, diagram)
    }
    /// The width and height a node of `element` on `diagram` is stored at to show its own rows
    /// ([`own_card`](Self::own_card)) whole, where the notation sizes a node by them: it is placed at
    /// that size, and as the rows change, a node at it follows them and one made larger by hand keeps
    /// the room it was given beyond them ([`crate::commands::fit`]). None by default, the node keeping
    /// the size it has.
    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        let _ = (store, element, diagram);
        None
    }
    /// The element that owns `element` as a nested member, its node tied to `element`'s by a line
    /// ending in ⊕ at it where a diagram shows both, worked out from the model, never stored: a
    /// nested classifier's owner (AR-132). None for an element nested in nothing.
    fn nested_in(&self, store: &Store, element: Obj) -> Option<Obj> {
        let _ = (store, element);
        None
    }
    /// The line an edge of `element` draws; None draws a plain solid line.
    fn line(&self, store: &Store, element: Obj) -> Option<Line> {
        let _ = (store, element);
        None
    }
    /// The line an edge of `element` draws on `diagram`, where what else the diagram draws may
    /// change it, `row_lines` whether one of its lines says a card's row, as [`Notation::card_on`] is
    /// told: [`Notation::line`] by default.
    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
        let _ = (diagram, row_lines);
        self.line(store, element)
    }
    /// The text of `element`'s slot a label shows, such as its name.
    fn slot_text(&self, store: &Store, element: Obj, slot: &str) -> String {
        let _ = (store, element, slot);
        String::new()
    }
    /// What a click on a figure of `element` selects: an n-ary association's end, whose leg was
    /// clicked, its association, the diamond and every leg being the one element (AR-128). The
    /// element itself by default.
    fn selects_as(&self, store: &Store, element: Obj) -> Obj {
        let _ = store;
        element
    }
    /// The element whose figures draw selected while `element` is selected, beside `element`'s own:
    /// a qualifier's association, the qualifier sitting in its line's box, so it marks the line
    /// (AR-127) and, for an association class, its card too, the class being one element (AR-803).
    /// Only the drawing: the gestures take the selection alone. None by default.
    fn drawn_selected_with(&self, store: &Store, element: Obj) -> Option<Obj> {
        let _ = (store, element);
        None
    }
    /// Whether a selected line of `element` shows the two end handles that move its ends: by
    /// default when no node shows the element, a card's element having no line of its own.
    fn line_handles(&self, store: &Store, element: Obj) -> bool {
        no_node_shows(store, element)
    }
    /// Whether the notation draws `element` as a card on a diagram of one of its kinds, whether or
    /// not one shows it now: by default when one of its kinds shows the element's class as nodes.
    fn drawn_as_card(&self, store: &Store, element: Obj) -> bool {
        store.class_of(element).is_ok_and(|class| self.kinds().iter().any(|k| self.shows(k, class)))
    }
    /// Whether a node of `element` is drawn, and hit, under the diagram's other figures, such as a
    /// card its preview fills, so the figures placed over it stay in sight. None is by default.
    fn drawn_behind(&self, store: &Store, element: Obj) -> bool {
        let _ = (store, element);
        false
    }
    /// What the drawing of `element` in a node at `at` fills of it, when that is less than the node: a
    /// figure without a card and the name under it. What a point hits there and where a note's link ends go
    /// by it ([`crate::Grid::outline`]), so it is worked out without a font, and it lies within `at`. The
    /// words drawn are the font's and may need less room than it gives. So a kind that draws such a figure
    /// also hands over each part it drew, by which the pointer takes what it sees. None by default: the card
    /// fills its node.
    fn outline(&self, store: &Store, element: Obj, at: &Rect) -> Option<Outline> {
        let _ = (store, element, at);
        None
    }
    /// Whether a node of `element` holds a label drawn with the lines it names rather than a card
    /// of its own, which a press looks through where it draws nothing. None does by default.
    fn is_label(&self, store: &Store, element: Obj) -> bool {
        let _ = (store, element);
        false
    }
    /// What the line of the diagram edge `edge`, which shows an element of the notation's, is to the
    /// cards there: a line of its own, as by default, one that says a card's row, or one kept but not
    /// drawn.
    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        let _ = (store, edge);
        LineRole::Own
    }
    /// The classes whose elements may be a skill's subject.
    fn skill_subjects(&self) -> &'static [ClassId] {
        &[]
    }
    /// The classes a skill may aim at, each with the word the user sees.
    fn skill_kinds(&self) -> &'static [(ClassId, &'static str)] {
        &[]
    }
    /// Classes that are kinds of their own when a skill is aimed, though no skill may name them
    /// yet: an element of one is not reached by a skill for a broader kind it conforms to. UML
    /// names none now that a primitive type is a skill kind of its own (AR-124).
    fn aim_only_kinds(&self) -> &'static [ClassId] {
        &[]
    }
    /// The class whose elements have a type a skill's pattern can match.
    fn typed_class(&self) -> Option<ClassId> {
        None
    }
    /// The type of `element`, of that class, as a skill's pattern reads it.
    fn type_of(&self, store: &Store, element: Obj) -> TypeNames {
        let _ = (store, element);
        TypeNames::default()
    }
    /// Why `element`, of a skill subject or kind class, still carries no skill and is aimed at by
    /// none, when it does not.
    fn skill_problem(&self, store: &Store, element: Obj) -> Option<&'static str> {
        let _ = (store, element);
        None
    }
    /// Removes `objs`, live elements of its metamodel, with everything that goes with them; what
    /// went and what a removed package handed up ([`Removed`]). Refused, changing nothing the
    /// command keeps, when one of them cannot go; by default every one, the reason typed.
    fn remove(&self, store: &mut Store, objs: &[Obj]) -> Result<Removed, CommandError> {
        let _ = (store, objs);
        let notation = self.name();
        Err(CommandError::about("ids", format!("{notation} elements cannot be removed yet")).because(Reason::NotRemovable { notation }))
    }
    /// Whether `obj`, an element of its metamodel, is of a kind that takes a description: one that
    /// takes none is refused by [`Notation::describe`] whatever the text, so nothing offers to type
    /// one for it. None does by default.
    fn takes_description(&self, store: &Store, obj: Obj) -> bool {
        let _ = (store, obj);
        false
    }
    /// Sets the description of `obj`, an element of its metamodel; an empty text clears it. By
    /// default refused, the reason typed.
    fn describe(&self, store: &mut Store, obj: Obj, text: &str) -> Result<(), CommandError> {
        let _ = (store, obj, text);
        let notation = self.name();
        Err(CommandError::about("element", format!("{notation} elements cannot be described yet")).because(Reason::NotDescribable { notation }))
    }
    /// The description of `obj`, an element of its metamodel, as [`Notation::describe`] set it;
    /// nothing when it has none or the notation keeps none.
    fn description(&self, store: &Store, obj: Obj) -> String {
        let _ = (store, obj);
        String::new()
    }
    /// What is wrong in `store` with the notation's own elements as a project opens: reported,
    /// never repaired, so the model opens as it was stored, in an order of the notation's choosing
    /// that does not change with the handles. None by default.
    fn open_problems(&self, store: &Store) -> Vec<OpenProblem> {
        let _ = store;
        Vec::new()
    }
    /// The change the notation makes to `store`, its project's model just opened, to bring a shape
    /// an earlier version saved up to date ([`OpenStep`]): a command of its own, which the shell
    /// runs as one step that is written and can be undone. None when the model needs none; none
    /// by default, for a notation whose saved shape every version reads as it is.
    fn open_step(&self, store: &Store) -> Option<OpenStep> {
        let _ = store;
        None
    }
}

/// Whether no diagram node shows `element`: whether a selected line of it shows its end handles,
/// unless its notation says otherwise ([`Notation::line_handles`]).
fn no_node_shows(store: &Store, element: Obj) -> bool {
    crate::views_of(store, element).2.is_empty()
}

/// Something wrong in a project's model that a notation reports as the project opens
/// ([`Notation::open_problems`]), told the same way by every notation: which one, the element it
/// concerns, a code for it, the objects it names and what it is in English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenProblem {
    /// The name of the notation that reports it, as [`Notation::name`] gives it.
    pub notation: &'static str,
    /// The element the problem concerns; none when it concerns no live element.
    pub owner: Option<Obj>,
    /// The problem's kind, in the notation's own words, the same in every version: `snake_case`.
    pub code: &'static str,
    /// The other objects the problem names, in the notation's order.
    pub objects: Vec<Obj>,
    /// The problem in English, for the command line; an interface says it in its own words.
    pub message: String,
}

/// A change a notation makes to a project's model as it opens ([`Notation::open_step`]): the
/// command, its parameters, and what it does, in English, for the log when it is refused.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenStep {
    /// The id of one of the notation's commands.
    pub command: &'static str,
    pub params: Json,
    /// What could not be done when the command is refused, such as "the model's packages could
    /// not be put under its root package".
    pub failed: &'static str,
}

/// What a notation's removal took away and handed up (AR-675), which `element.remove` answers
/// beside `removed`: how many objects went in all, how many elements and diagrams a removed package
/// handed up are still in the model once it is done, and how many default-diagram bindings and
/// relationships went. A notation counts its relationships by its own metamodel, every kind in one
/// field, so a kind removed with a package later lands there without a field of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    /// How many objects went, the bindings and the relationships among them.
    pub gone: usize,
    /// How many elements a removed package handed up are still in the model once the removal is done.
    pub moved_elements: usize,
    /// How many diagrams a removed package handed up are still in the model once the removal is done.
    pub moved_diagrams: usize,
    /// How many default-diagram bindings went.
    pub bindings: usize,
    /// How many relationships went, of every kind the notation has, each once.
    pub relationships: usize,
}

impl std::ops::AddAssign for Removed {
    /// Adds what another notation's removal in the same call took and handed up.
    fn add_assign(&mut self, other: Removed) {
        self.gone = self.gone.saturating_add(other.gone);
        self.moved_elements = self.moved_elements.saturating_add(other.moved_elements);
        self.moved_diagrams = self.moved_diagrams.saturating_add(other.moved_diagrams);
        self.bindings = self.bindings.saturating_add(other.bindings);
        self.relationships = self.relationships.saturating_add(other.relationships);
    }
}

/// The default-diagram bindings and the relationships that stand before a removal starts, for
/// [`Standing::removed`] to count those it took once it is done, whatever step of it took them. It
/// looks at every live object once: a removal's own steps, and those later kinds add, need not
/// count what they take.
pub struct Standing {
    bindings: Vec<Obj>,
    relationships: Vec<Obj>,
}

impl Standing {
    /// What stands in `store` now: its live bindings, and its live objects of a class `relationship`
    /// holds for, the notation's relationships.
    pub fn before(store: &Store, relationship: impl Fn(ClassId) -> bool) -> Standing {
        let (mut bindings, mut relationships) = (Vec::new(), Vec::new());
        for o in store.alive() {
            match store.class_of(o) {
                Ok(c) if c == crate::DEFAULT_DIAGRAM_BINDING => bindings.push(o),
                Ok(c) if relationship(c) => relationships.push(o),
                _ => {}
            }
        }
        Standing { bindings, relationships }
    }

    /// What the removal took, `gone` objects in all: the bindings and the relationships that stood
    /// before it and are gone from `store` now. It hands nothing up; a notation whose removal does
    /// sets the moved counts itself.
    pub fn removed(&self, store: &Store, gone: usize) -> Removed {
        let went = |objs: &[Obj]| objs.iter().filter(|o| !store.is_alive(**o)).count();
        Removed { gone, bindings: went(&self.bindings), relationships: went(&self.relationships), ..Removed::default() }
    }
}

/// How many preview numbers a session keeps as given, and how many tokens as applied
/// ([`PreviewTokens`]): the 65th forgets the earliest.
pub const TOKENS_KEPT: usize = 64;

/// A preview token an apply used, by its preview's number and digest, with the ids its result
/// mapped: the element it replaced and the one it made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpentToken {
    /// The number of the preview whose token it is.
    pub number: u64,
    /// The digest of that preview.
    pub digest: Box<str>,
    /// The id of the element the apply replaced.
    pub old: Box<str>,
    /// The id of the element it made in its place.
    pub new: Box<str>,
}

/// The preview tokens of a session, each usable once (AR-713): the numbers its previews gave, each
/// with the digest it was given for, the last [`TOKENS_KEPT`]; and the tokens applied, the last
/// [`TOKENS_KEPT`], so a retry is answered with the earlier result instead of applied twice, with
/// the highest number forgotten from them, at or below which whether a token was applied can no
/// longer be told. Kept with the view, which undo never touches, so undoing an apply leaves its
/// token spent; a project opened again starts with none, and none is ever saved.
#[derive(Debug, Clone, Default)]
pub struct PreviewTokens {
    last: u64,
    given: VecDeque<(u64, Box<str>)>,
    spent: VecDeque<SpentToken>,
    forgotten: u64,
}

impl PreviewTokens {
    /// Gives the next preview's number, for the preview whose digest is `digest`, forgetting the
    /// earliest given once [`TOKENS_KEPT`] are kept. Numbers count up from 1 and are never given
    /// twice in a session.
    pub fn give(&mut self, digest: &str) -> u64 {
        self.last = self.last.saturating_add(1);
        if self.given.len() >= TOKENS_KEPT {
            self.given.pop_front();
        }
        self.given.push_back((self.last, digest.into()));
        self.last
    }

    /// Whether the preview numbered `number` is one of those kept as given, for the digest `digest`,
    /// and above the highest number forgotten as applied, so that whether it was applied is known.
    pub fn vouches_for(&self, number: u64, digest: &str) -> bool {
        number > self.forgotten && self.given.iter().any(|(n, d)| *n == number && &**d == digest)
    }

    /// Keeps `spent` as applied, forgetting the earliest once [`TOKENS_KEPT`] are kept and raising
    /// the highest number forgotten to its.
    pub fn spend(&mut self, spent: SpentToken) {
        if self.spent.len() >= TOKENS_KEPT
            && let Some(gone) = self.spent.pop_front()
        {
            self.forgotten = self.forgotten.max(gone.number);
        }
        self.spent.push_back(spent);
    }

    /// The apply that used the token of the preview numbered `number` with the digest `digest`,
    /// when one of those kept did; none for that number with another digest.
    pub fn spent(&self, number: u64, digest: &str) -> Option<&SpentToken> {
        self.spent.iter().find(|s| s.number == number && &*s.digest == digest)
    }
}

/// How many results a [`KeptResult`] keeps for one model: the ninth forgets the earliest.
pub const RESULTS_KEPT: usize = 8;

/// What queries worked out from the model, as merges' checked findings, kept so their next pages
/// on the same model read them instead of working them out again (AR-628): for one model alone,
/// the session's history and the store's change count ([`Store::changes`]), one result for each
/// element it is about, the last [`RESULTS_KEPT`]. A result kept for another model forgets them
/// all, so a change of the model never answers one. Kept with the view, never compared, never saved.
#[derive(Clone, Default)]
pub struct KeptResult {
    model: (u64, u64),
    results: VecDeque<(Obj, Arc<dyn Any + Send + Sync>)>,
}

impl KeptResult {
    /// The result kept under `key`, the model's history and change count and the element it is
    /// about, when one of type `T` is.
    pub fn get<T: Any + Send + Sync>(&self, (history, changes, about): (u64, u64, Obj)) -> Option<Arc<T>> {
        let (_, value) = self.results.iter().find(|(o, _)| *o == about).filter(|_| self.model == (history, changes))?;
        Arc::clone(value).downcast::<T>().ok()
    }

    /// Keeps `value` under `key`, where [`KeptResult::get`] gave none, beside the others of its
    /// model; those of another model are forgotten, and the earliest once [`RESULTS_KEPT`] are kept.
    pub fn keep<T: Any + Send + Sync>(&mut self, (history, changes, about): (u64, u64, Obj), value: Arc<T>) {
        if self.model != (history, changes) {
            self.results.clear();
            self.model = (history, changes);
        }
        if self.results.len() >= RESULTS_KEPT {
            self.results.pop_front();
        }
        self.results.push_back((about, value));
    }
}

/// The view of a project: the selection and the open diagram, which undo never touches, the
/// preview tokens of this session, the result a query kept, and the notations the project holds,
/// which answer for their diagrams and elements.
#[derive(Clone, Default)]
pub struct ProjectView {
    pub selection: Vec<Obj>,
    pub open_diagram: Option<Obj>,
    /// The preview tokens of this session, each usable once.
    pub previews: PreviewTokens,
    /// The results queries worked out last, for their next pages.
    pub kept: KeptResult,
    notations: &'static [&'static dyn Notation],
}

impl ProjectView {
    /// A view of a project holding `notations`, with no preview token given.
    pub fn new(notations: &'static [&'static dyn Notation]) -> ProjectView {
        ProjectView { selection: Vec::new(), open_diagram: None, previews: PreviewTokens::default(), kept: KeptResult::default(), notations }
    }

    /// The notations the project holds.
    pub fn notations(&self) -> &'static [&'static dyn Notation] {
        self.notations
    }

    /// The notation whose diagrams are of `kind`.
    pub fn of_kind(&self, kind: &str) -> Option<&'static dyn Notation> {
        self.notations.iter().copied().find(|n| n.kinds().contains(&kind))
    }

    /// The notation whose metamodel has `class`.
    pub fn of_class(&self, class: ClassId) -> Option<&'static dyn Notation> {
        self.notations.iter().copied().find(|n| n.metamodel() == class.metamodel())
    }

    /// The notation of the element `obj`.
    pub fn of_element(&self, store: &Store, obj: Obj) -> Option<&'static dyn Notation> {
        store.class_of(obj).ok().and_then(|c| self.of_class(c))
    }

    /// What a click on a figure of `element` selects, as its notation answers
    /// ([`Notation::selects_as`]); the element itself when no notation holds it.
    pub fn selects_as(&self, store: &Store, element: Obj) -> Obj {
        self.of_element(store, element).map_or(element, |n| n.selects_as(store, element))
    }

    /// The element whose figures draw selected while `element` is selected, as its notation
    /// answers ([`Notation::drawn_selected_with`]); none when no notation holds it.
    pub fn drawn_selected_with(&self, store: &Store, element: Obj) -> Option<Obj> {
        self.of_element(store, element)?.drawn_selected_with(store, element)
    }

    /// Whether a selected line of `element` shows its end handles, as its notation answers
    /// ([`Notation::line_handles`]); by the default rule, when no node shows it, where no notation
    /// holds it.
    pub fn line_handles(&self, store: &Store, element: Obj) -> bool {
        self.of_element(store, element).map_or_else(|| no_node_shows(store, element), |n| n.line_handles(store, element))
    }

    /// Whether `element`'s notation draws it as a card ([`Notation::drawn_as_card`]); not when no
    /// notation holds it.
    pub fn drawn_as_card(&self, store: &Store, element: Obj) -> bool {
        self.of_element(store, element).is_some_and(|n| n.drawn_as_card(store, element))
    }

    /// Whether diagram node `node` is drawn, and hit, under the diagram's other figures, as the
    /// notation of the live element it shows answers ([`Notation::drawn_behind`]); not when it
    /// shows none.
    pub fn node_drawn_behind(&self, store: &Store, node: Obj) -> bool {
        self.node_element(store, node).is_some_and(|(n, e)| n.drawn_behind(store, e))
    }

    /// What the drawing of diagram node `node` fills of `at`, where it is drawn, as the notation of the
    /// live element it shows answers ([`Notation::outline`]); none where it fills all of it.
    pub fn node_outline(&self, store: &Store, node: Obj, at: &Rect) -> Option<Outline> {
        self.node_element(store, node).and_then(|(n, e)| n.outline(store, e, at))
    }

    /// Whether diagram node `node` holds a label, as the notation of the live element it shows
    /// answers ([`Notation::is_label`]); not when it shows none.
    pub fn node_is_label(&self, store: &Store, node: Obj) -> bool {
        self.node_element(store, node).is_some_and(|(n, e)| n.is_label(store, e))
    }

    /// The live element diagram node `node` shows, with its notation, when one holds it.
    fn node_element(&self, store: &Store, node: Obj) -> Option<(&'static dyn Notation, Obj)> {
        let element = store.get(node, crate::node::ELEMENT).ok().and_then(|v| v.as_ref())?;
        Some((self.of_element(store, element)?, element))
    }
}

impl PartialEq for ProjectView {
    /// Equal when the selection, the open diagram and the notations are. The preview tokens and the
    /// kept result are not compared: a preview or a page, a query, keeps them, and the engine
    /// refuses a query that changes what the view compares.
    fn eq(&self, other: &ProjectView) -> bool {
        self.selection == other.selection && self.open_diagram == other.open_diagram && std::ptr::eq(self.notations, other.notations)
    }
}

impl std::fmt::Debug for ProjectView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.notations.iter().map(|n| n.name()).collect();
        f.debug_struct("ProjectView")
            .field("selection", &self.selection)
            .field("open_diagram", &self.open_diagram)
            .field("previews", &self.previews)
            .field("notations", &names)
            .finish()
    }
}

impl archforge_engine::View<Store> for ProjectView {
    fn retain_valid(&mut self, doc: &Store) {
        self.selection.retain(|o| doc.is_alive(*o));
        if self.open_diagram.is_some_and(|d| !doc.is_alive(d)) {
            self.open_diagram = None;
        }
    }
}

impl DiagramView for ProjectView {
    fn open_diagram(&self) -> Option<Obj> {
        self.open_diagram
    }

    fn set_open_diagram(&mut self, diagram: Option<Obj>) {
        self.open_diagram = diagram;
    }

    fn selection_mut(&mut self) -> &mut Vec<Obj> {
        &mut self.selection
    }

    fn kinds(&self) -> Vec<&'static str> {
        self.notations.iter().flat_map(|n| n.kinds().iter().copied()).collect()
    }

    /// As the notation whose diagrams are of `kind` says; none for a kind no notation has.
    fn types(&self, kind: &str) -> &'static [&'static str] {
        self.of_kind(kind).map_or(&[], |n| n.types(kind))
    }

    fn layout(&self, kind: &str, ty: Option<&str>) -> crate::arrange::Layout {
        self.of_kind(kind).map_or(crate::arrange::Layout::Layers, |n| n.layout(kind, ty))
    }

    /// Diagrams are members of the project's Model, beside what they show.
    fn home(&self, store: &Store) -> Result<Option<(Obj, PropId)>, String> {
        store
            .alive()
            .find(|o| store.class_of(*o).ok() == Some(archforge_core::MODEL))
            .map(|m| Some((m, archforge_core::model::MEMBER)))
            .ok_or_else(|| "the project has no model root".to_string())
    }

    /// As the notation whose diagrams are of `kind` says; a kind no notation has is of nothing.
    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String> {
        self.of_kind(kind).map_or_else(|| Some(format!("no notation draws {kind} diagrams")), |n| n.of_problem(store, kind, element))
    }

    fn needs_element(&self, kind: &str) -> bool {
        self.of_kind(kind).is_some_and(|n| n.needs_element(kind))
    }

    /// As the notation whose diagrams are of `kind` says; none for a kind no notation has.
    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        self.of_kind(kind).is_some_and(|n| n.binds_default(kind, class))
    }

    fn shows(&self, kind: &str, class: ClassId) -> bool {
        self.of_kind(kind).is_some_and(|n| n.shows(kind, class))
    }

    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        let kind = store.get(diagram, crate::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        self.of_kind(&kind).is_some_and(|n| n.may_show(store, diagram, element))
    }

    fn connects(&self, kind: &str, class: ClassId) -> bool {
        self.of_kind(kind).is_some_and(|n| n.connects(kind, class))
    }

    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        self.of_element(store, element)?.ends(store, element)
    }

    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        self.of_class(class).map(|n| n.text_slots(class)).unwrap_or(&[])
    }

    fn default_size(&self, class: ClassId) -> (f64, f64) {
        self.of_class(class).map(|n| n.default_size(class)).unwrap_or(DEFAULT_SIZE)
    }

    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        self.of_element(store, element).map_or(DEFAULT_SIZE, |n| n.new_size(store, element, diagram))
    }

    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<crate::figure::Card> {
        self.of_element(store, element)?.card(store, element, diagram)
    }

    fn card_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<crate::figure::Card> {
        self.of_element(store, element)?.card_on(store, element, diagram, row_lines)
    }

    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
        self.of_element(store, element)?.line_on(store, element, diagram, row_lines)
    }

    /// As the notation of the live element the edge shows answers; a line of its own when it shows none.
    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        let element = store.get(edge, crate::edge::ELEMENT).ok().and_then(|v| v.as_ref());
        element.and_then(|e| self.of_element(store, e)).map(|n| n.line_role(store, edge)).unwrap_or_default()
    }

    fn card_rows_given_back(&self, store: &Store, element: Obj, diagram: Obj) -> f32 {
        self.of_element(store, element).map_or(0.0, |n| n.card_rows_given_back(store, element, diagram))
    }

    fn own_card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<crate::figure::Card> {
        self.of_element(store, element)?.own_card(store, element, diagram)
    }

    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        self.of_element(store, element)?.fitted_size(store, element, diagram)
    }
}

impl SkillHost for ProjectView {
    fn selection_mut(&mut self) -> &mut Vec<Obj> {
        &mut self.selection
    }

    /// Every notation's subjects, and a diagram (owner decision).
    fn skill_subjects(&self) -> Vec<ClassId> {
        self.notations.iter().flat_map(|n| n.skill_subjects().iter().copied()).chain([crate::DIAGRAM]).collect()
    }

    /// Every notation's kinds a skill may name.
    fn skill_kinds(&self) -> Vec<(ClassId, &'static str)> {
        self.notations.iter().flat_map(|n| n.skill_kinds().iter().copied()).collect()
    }

    /// Every notation's kinds that count when a skill is aimed but that no skill names.
    fn aim_only_kinds(&self) -> Vec<ClassId> {
        self.notations.iter().flat_map(|n| n.aim_only_kinds().iter().copied()).collect()
    }

    fn typed_classes(&self) -> Vec<ClassId> {
        self.notations.iter().filter_map(|n| n.typed_class()).collect()
    }

    fn type_of(&self, store: &Store, element: Obj) -> TypeNames {
        self.of_element(store, element).map(|n| n.type_of(store, element)).unwrap_or_default()
    }

    fn skill_problem(&self, store: &Store, element: Obj) -> Option<&'static str> {
        self.of_element(store, element)?.skill_problem(store, element)
    }

    /// A diagram inherits the skills of the element it shows (owner decision); one that shows
    /// none, or a diagram or something inside itself (a crafted file), those of what holds it.
    fn level_above(&self, store: &Store, element: Obj) -> Option<Obj> {
        if store.class_of(element).ok() != Some(crate::DIAGRAM) {
            return None;
        }
        store
            .get(element, crate::diagram::ELEMENT)
            .ok()
            .and_then(|v| v.as_ref())
            .filter(|o| store.is_alive(*o) && store.class_of(*o).ok() != Some(crate::DIAGRAM) && !store.contains(element, *o))
    }
}

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

fn refuse(key: &str, why: impl Into<String>) -> CommandError {
    CommandError::about(key, why)
}

fn fail(e: Invalid) -> CommandError {
    CommandError::new(e.to_string())
}

fn short(s: &str) -> String {
    s.chars().take(40).collect()
}

/// The kind the shared commands' refusals of an id name: an element of any kind.
pub const ELEMENT: &str = "element";
/// The kind a [`Reason::NotA`] names for an element of no notation the project holds, as a diagram.
pub const NOTATION_ELEMENT: &str = "element of a notation";

/// The live element `id` names, given under `key`; refused with its reason typed: no id, or one
/// malformed or of no element.
fn element_in(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let refused =
        |said: String| refuse(key, said).because(if id.is_empty() { Reason::IdEmpty { kind: ELEMENT } } else { Reason::NoElement { id: short(id) } });
    let uuid = Uuid::parse(id).ok_or_else(|| refused(format!("{:?} is not an id", short(id))))?;
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| refused(format!("there is no element {}", short(id))))
}

/// The refusal under `key` of `o`, an element of no notation the project holds, said as `said`.
fn of_no_notation(store: &Store, key: &str, o: Obj, said: String) -> CommandError {
    refuse(key, said).because(Reason::NotA { kind: NOTATION_ELEMENT, name: crate::commands::name_or_id(store, o) })
}

/// The elements the ids under `key` name, each once; every refusal typed: an item that is no
/// string, no id, of no element, or given twice. A list over the store's limit is refused untyped,
/// as the engine's limit on a call's size refuses one that long first.
fn id_list(store: &Store, p: &Params, key: &str) -> Result<Vec<Obj>, CommandError> {
    let items = p.get(key).and_then(Json::as_array).map(Vec::as_slice).unwrap_or_default();
    if items.len() > archforge_mof::store::MAX_LIST {
        return Err(refuse(key, format!("at most {} ids", archforge_mof::store::MAX_LIST)));
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for v in items {
        let id = v.as_str().ok_or_else(|| refuse(key, "every id must be a string").because(Reason::IdsExpected { kind: ELEMENT }))?;
        let obj = element_in(store, key, id)?;
        if !seen.insert(obj) {
            return Err(refuse(key, format!("{id} is listed twice")).because(Reason::NamedTwice { kind: ELEMENT, name: short(id) }));
        }
        out.push(obj);
    }
    Ok(out)
}

fn uuid_of(store: &Store, obj: Obj) -> Result<String, CommandError> {
    store.uuid(obj).map(|u| u.to_string()).map_err(fail)
}

/// Whether the project holds an element of one of its notations.
fn has_elements(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.view.of_element(f.doc, o).is_some()) { Ok(()) } else { Err(NO_ELEMENTS) }
}

/// Why removing and describing are not available.
pub const NO_ELEMENTS: &str = "There is nothing to remove or describe yet.";

fn view_select(ctx: &mut C<'_>, p: &Params) -> R {
    let ids = id_list(ctx.doc, p, "ids")?;
    ctx.view.selection = ids;
    Ok(Json::Null)
}

/// Removes elements of any notation at once (the selection's delete): each notation removes its
/// own, in the order the project holds them. It answers how many objects went (`removed`) and, added
/// up over the notations ([`Removed`]), how many elements and diagrams a removed package handed up
/// (`moved_elements`, `moved_diagrams`) and how many bindings and relationships went (AR-675). An
/// empty list, and an element of no notation, refused with the reason typed.
fn element_remove(ctx: &mut C<'_>, p: &Params) -> R {
    let ids = id_list(ctx.doc, p, "ids")?;
    if ids.is_empty() {
        return Err(refuse("ids", "nothing to remove").because(Reason::TooFew { kind: ELEMENT, min: 1 }));
    }
    let mut by_notation: Vec<Vec<Obj>> = vec![Vec::new(); ctx.view.notations.len()];
    for o in &ids {
        let class = ctx.doc.class_of(*o).map_err(fail)?;
        let Some(at) = ctx.view.notations.iter().position(|n| n.metamodel() == class.metamodel()) else {
            return Err(of_no_notation(ctx.doc, "ids", *o, format!("{} is not an element of a notation", uuid_of(ctx.doc, *o)?)));
        };
        by_notation[at].push(*o);
    }
    let mut removed = Removed::default();
    for (n, objs) in ctx.view.notations.iter().zip(by_notation) {
        // What an earlier notation's removal took along is gone already.
        let objs: Vec<Obj> = objs.into_iter().filter(|o| ctx.doc.is_alive(*o)).collect();
        if !objs.is_empty() {
            removed += n.remove(ctx.doc, &objs)?;
        }
    }
    Ok(json!({
        "removed": removed.gone,
        "moved_elements": removed.moved_elements,
        "moved_diagrams": removed.moved_diagrams,
        "bindings": removed.bindings,
        "relationships": removed.relationships,
    }))
}

/// `element.describe`: sets an element's description through its notation, or clears it. No id,
/// one of no element and an element of no notation refused with the reason typed.
fn element_describe(ctx: &mut C<'_>, p: &Params) -> R {
    let id = p.str("element").unwrap_or_default();
    let o = element_in(ctx.doc, "element", id)?;
    let n = ctx.view.of_element(ctx.doc, o).ok_or_else(|| of_no_notation(ctx.doc, "element", o, format!("{id} is not an element of a notation")))?;
    n.describe(ctx.doc, o, p.str("text").unwrap_or_default())?;
    Ok(json!({ "id": uuid_of(ctx.doc, o)? }))
}

/// The shared commands: select, remove and describe elements of any notation.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(noundo "view.select", "Select", &["View"], None, "ids: array = []; the ids selected", always, view_select),
        cmd!("element.remove", "Remove", &["Edit"], Some("Delete"), "ids: array; the ids of what goes", has_elements, element_remove),
        cmd!(
            "element.describe",
            "Describe",
            &["Edit"],
            None,
            "element: string; the id of an ER element, or of a UML package, classifier, actor, attribute, operation, literal or relationship\ntext: string = \"\"; its description, or nothing to clear it",
            has_elements,
            element_describe
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::{a_diagram, with_article};

    /// A refusal names a kind of element or of diagram with the article it is spoken with.
    #[test]
    fn a_kind_has_the_article_it_is_spoken_with() {
        for (what, said) in [("class", "a class"), ("actor", "an actor"), ("interface", "an interface"), ("use case", "a use case")] {
            assert_eq!(with_article(what), said);
        }
        assert_eq!(["entity", "uml.toy", "toy.class"].map(a_diagram), ["an entity diagram", "a uml.toy diagram", "a toy.class diagram"]);
    }
}
