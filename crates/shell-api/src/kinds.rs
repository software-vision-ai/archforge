//! The interface `DiagramKind`, what a diagram kind does with the canvas's tools and gestures and
//! what it draws, with the data types it hands between the shell's canvas and a kind: what a kind's
//! tool does, the tool itself, a press on the canvas as the kind reads it, a line as the canvas is
//! about to draw it and as it drew it, a card the kind may draw itself, a label the kind drew of no one node or line, a row a kind
//! adds to its elements' menu, a row it gives the Model menu and a type of diagram within it; and
//! the kind and the type of a diagram, the kind of the diagram the canvas shows and whether the
//! open popover takes the keys, each asked of the kinds it is handed. The shell takes its kinds from the screens parts it is given
//! ([`ScreensRegistry::kinds`](crate::screens::ScreensRegistry::kinds)) and re-exports these under
//! their old paths (`archforge_ui_egui::kinds` and `canvas`).

use archforge_diagram::ProjectView;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, Stroke};

use crate::canvas::{self, Drawing, Tool, View};
use crate::cx::{Ctx, CtxRef};
use crate::editing::{Action, ElementMenu};
use crate::ux::{Icon, Palette};
use crate::widgets::Registry;

/// What a kind's tool does on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolUse {
    /// A click on empty canvas places a new element there.
    Place,
    /// A drag from an element's node to another's connects them.
    Connect,
}

/// A tool a diagram kind brings to the toolbar, after Select and Pan.
pub struct KindTool {
    /// Its automation key (`workspace.tools.{key}`).
    pub key: &'static str,
    pub icon: &'static Icon,
    /// Its hover text, in the catalogue.
    pub hint: &'static str,
    pub use_: ToolUse,
    /// A chevron beside it that opens the kind's popover, with its key and hover text.
    pub chevron: Option<(&'static str, &'static str)>,
    /// The kind's other tools that the chevron's popover arms. While one of them is armed, this
    /// button has that tool's face and hover text and arms it.
    pub also: &'static [KindTool],
    /// Twice as wide, so a face that draws what the tool makes reads (a line); an
    /// icon's face is as wide as any tool's.
    pub wide: bool,
}

impl KindTool {
    /// The canvas's tool it arms.
    pub fn arms(&self) -> Tool {
        match self.use_ {
            ToolUse::Place => Tool::Place(self.key),
            ToolUse::Connect => Tool::Connect(self.key),
        }
    }

    /// Whether its button or its chevron's popover ([`KindTool::also`]) arms `tool`.
    pub fn reaches(&self, tool: Tool) -> bool {
        self.arms() == tool || self.also.iter().any(|t| t.arms() == tool)
    }
}

/// A press on the canvas as a diagram kind reads it (`DiagramKind::pointer`,
/// `DiagramKind::secondary_click`): the shared gestures' own view of it, read once.
pub struct Press<'a> {
    /// Where the pointer is on screen, when it is on the canvas.
    pub at: Option<Pos2>,
    /// Whether the primary button clicked, and whether as a double click (a third click in a row
    /// counts, as egui counts it a triple).
    pub clicked: bool,
    pub double: bool,
    pub store: &'a Store,
    pub notations: &'a ProjectView,
    /// The diagram the canvas shows, and what is selected.
    pub d: Obj,
    pub selection: &'a [Obj],
    /// The node under a screen point that takes the press: a card, or a part of one its kind drew
    /// outside it ([`DiagramKind::draw_card`]), the one drawn on top.
    pub node_at: &'a dyn Fn(Pos2) -> Option<Obj>,
    /// The line under a screen point, nodes aside.
    pub line_at: &'a dyn Fn(Pos2) -> Option<Obj>,
}

/// A label of the figures of no one node or line as its diagram's kind drew it
/// (`DiagramKind::draw_extras`; the label of a figure drawn across several lines): the element it
/// stands for, where it was on screen, the node that holds where it was moved to on this diagram,
/// when it was moved, and what it says while the pointer is on it, its whole text in its
/// notation's words.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtraLabel {
    pub element: Uuid,
    pub rect: Rect,
    pub node: Option<Uuid>,
    pub hover: String,
}

/// A line as drawn this frame, for a kind to draw what goes with it
/// ([`DiagramKind::line_extras`], [`DiagramKind::line_caption`]): the line, its element, its points
/// on screen from its source to its target, whether it is drawn selected, and the figure its
/// notation describes for it.
pub struct LineDrawn<'a> {
    pub line: Obj,
    pub element: Obj,
    pub points: &'a [Pos2],
    pub selected: bool,
    pub figure: &'a archforge_diagram::figure::Line,
}

/// A line the canvas is about to draw this frame, for a kind to move its ends and give what goes
/// over it there ([`DiagramKind::line_ends`]): the line, its element, the figure its notation
/// describes for it, and the stroke it is drawn with (its width and its ink, which says whether it
/// is selected, under the pointer or complete).
pub struct LineEnds<'a> {
    pub line: Obj,
    pub element: Obj,
    pub figure: &'a archforge_diagram::figure::Line,
    pub stroke: Stroke,
}

/// A node's card as the canvas is about to draw it this frame, for its diagram's kind to draw it
/// itself ([`DiagramKind::draw_card`]): the node, its element, the card its notation describes (a
/// row typed in place already in it), its rectangle on screen (grown to hold that row), and whether
/// it is drawn selected.
pub struct CardDrawn<'a> {
    pub node: Obj,
    pub element: Obj,
    pub card: &'a archforge_diagram::figure::Card,
    pub rect: Rect,
    pub selected: bool,
}

/// A row a diagram kind adds to its elements' menu ([`DiagramKind::menu`]), with what it does when
/// picked.
pub struct MenuRow {
    /// Its automation key (`workspace.canvas.menu.{key}`).
    pub key: &'static str,
    /// Its name, in the catalogue.
    pub label: &'static str,
    /// The keys it shows at its right, empty for none.
    pub keys: &'static str,
    /// Whether it acts: a row that does not is drawn muted and takes no click.
    pub live: bool,
    /// Whether it goes first, in a section of its own above Open in Models; otherwise it follows
    /// Open in Models, before Generate….
    pub first: bool,
    /// What it does when picked, on the menu's node and element.
    pub run: fn(&mut Ctx, &ElementMenu),
}

/// A row a diagram kind gives the Model menu ([`DiagramKind::menu_rows`]), as data: the shell makes
/// the menu's entry from it (`archforge_ui_egui::model_menu`), which arms the tool as the kind's
/// toolbar button and popover do.
pub struct ModelRow {
    /// Its id, in the menu and the table of actions.
    pub key: &'static str,
    /// Its name, in the language in use when asked.
    pub word: fn() -> String,
    /// The tool it arms.
    pub tool: Tool,
    /// The choice of the tool's popover it makes before arming the tool, in the notation's own state
    /// (which of several kinds of element the tool makes); none for a tool with no such choice.
    pub choice: Option<fn(&mut crate::notation_ui::NotationStates)>,
}

/// A type of diagram within a kind, as the New diagram dialog, the Diagrams explorer and a diagram's
/// Properties show it (AR-957): a UML structure diagram's class, package or object diagram.
pub struct DiagramType {
    /// Its key, as its kind's notation names it ([`archforge_diagram::Notation::types`]) and
    /// `diagram.add` and `diagram.set-type` take it: `package`.
    pub key: &'static str,
    /// Its name, in the language in use when asked: "Package diagram".
    pub word: fn() -> String,
    /// What its diagrams show, in a sentence: its card on the New diagram dialog's type step.
    pub description: fn() -> String,
    /// The New diagram dialog's title once it is chosen, which names it: "New package diagram".
    pub new_word: fn() -> String,
    /// A small picture of one of its diagrams in the rectangle, for its card.
    pub sketch: fn(&egui::Painter, &Palette, Rect),
}

/// The element a kind's diagrams are of by default ([`DiagramKind::home`]), as UML's are of the project's
/// own package, which the first of them makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    /// Still to be made: a new owner is it.
    ToMake,
    Made(Obj),
}

/// What New diagram shows of an element a diagram may be of, beside its path
/// ([`DiagramKind::owner_face`]): its icon and the word for its kind, in the language in use.
pub struct OwnerFace {
    pub icon: &'static Icon,
    pub word: String,
}

/// What New diagram says once the element its diagram was to be of is removed while it is open
/// ([`DiagramKind::owner_gone`]), in the language in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerGone {
    /// In the field, which is empty then: "Choose a context".
    pub ask: String,
    /// What was removed, and what to do: "Desk was removed. Choose another context."
    pub why: String,
}

/// What a diagram kind does with the canvas's tools and gestures.
pub trait DiagramKind: Sync {
    /// The diagram kind it serves, as the diagram metamodel keeps it.
    fn kind(&self) -> &'static str;
    /// The types its diagrams may have, the default first, with the keys its notation gives them in
    /// the same order: the New diagram dialog asks for one after the kind, and the Diagrams
    /// explorer and Properties show a diagram's. None by default: a kind without types, whose
    /// dialog goes from the kind to the name.
    fn types(&self) -> &'static [DiagramType] {
        &[]
    }
    /// Its tools, in toolbar order: every one its diagrams take, on their toolbar, in the popover
    /// of a chevron there ([`KindTool::also`]) or in its More.
    fn tools(&self) -> &'static [KindTool];
    /// Its tools on the toolbar of a diagram of the type `ty` (none: a kind without types), in
    /// toolbar order; the toolbar's More opens the rows of the Model menu whose tools neither they
    /// nor their chevrons arm ([`more_rows`]). By default every tool, which leaves More out.
    fn tools_for(&self, ty: Option<&DiagramType>) -> &'static [KindTool] {
        let _ = ty;
        self.tools()
    }
    /// Its rows of the Model menu while one of its diagrams shows, by section, in the menu's order:
    /// one for each thing its tools make, as data ([`ModelRow`]): the shell makes each entry, which
    /// arms the tool as its toolbar button and popover do. The menu adds Note after them, and Link
    /// note where a diagram of the kind can show something to link a note to. Every kind answers, as
    /// it answers its tools: a kind with tools and no rows would leave the menu without them.
    fn menu_rows(&self) -> &'static [&'static [ModelRow]];
    /// Its name in the New diagram dialog.
    fn word(&self) -> String;
    /// The name of its group in the Diagrams explorer, which holds its diagrams; the New project
    /// dialog's line on diagrams lists it among the other kinds' (`archforge_ui_egui::new_project`).
    fn group_word(&self) -> String;
    /// What its diagrams show, in a sentence: the New diagram dialog's card for it.
    fn description(&self) -> String;
    /// The New diagram dialog's title once it is chosen, which names the kind.
    fn new_word(&self) -> String;
    /// A small picture of one of its diagrams in `r`, for its card in the New diagram dialog.
    fn sketch(&self, paint: &egui::Painter, p: &Palette, r: Rect) {
        let _ = (paint, p, r);
    }
    /// The icon its diagrams show in their tabs, the Diagrams explorer and the search.
    fn icon(&self) -> &'static Icon {
        &crate::ux::icons::ER_DIAGRAM
    }
    /// What its diagrams are of: the word for it, as the New diagram dialog labels its choice, and
    /// as Properties labels what one of its diagrams is of when that element's notation gives it
    /// no word of its own, or when the kind tells its elements apart
    /// ([`owner_face`](DiagramKind::owner_face)).
    fn owner_word(&self) -> String;
    /// The choice that makes a new one of what its diagrams are of, in the New diagram dialog.
    fn new_owner(&self) -> String;
    /// The words for "a new one" in the New diagram dialog, as `store` stands: by default
    /// `new_owner`; a kind with a default home names that home while it is still to be made.
    fn new_owner_in(&self, _store: &Store) -> String {
        self.new_owner()
    }
    /// The kind's default home, as `store` stands: one thing to the person before it is made and after, so
    /// New diagram keeps it chosen, and marked in its list, where an agent makes it meanwhile. None, and by
    /// default: a new owner is always one more.
    fn home(&self, store: &Store) -> Option<Home> {
        let _ = store;
        None
    }
    /// The elements its diagrams may be of, in the model's order.
    fn owners(&self, store: &Store) -> Vec<Obj>;
    /// How New diagram tells the elements of [`owners`](DiagramKind::owners) apart where they are of
    /// several kinds ([`OwnerFace`]): its list then shows each with its icon, its whole path and its
    /// kind's word, and is typed into to narrow it. The Properties of a diagram then show its element by
    /// the same path and word, under the kind's own [`word`](DiagramKind::word), and the way to it in
    /// Models. None, and by default: they are all of one kind, and the list and Properties show their
    /// names alone.
    fn owner_face(&self) -> Option<fn(&Store, Obj) -> OwnerFace> {
        None
    }
    /// What New diagram says where the element chosen, which it calls `called`, is removed while it is open
    /// ([`OwnerGone`]): its diagram is then of nothing, and Create makes none, until the person chooses
    /// again. None, and by default: a new one takes its place.
    fn owner_gone(&self, called: &str) -> Option<OwnerGone> {
        let _ = called;
        None
    }
    /// The element a diagram of it would be of, from the selection.
    fn owner_of(&self, store: &Store, selected: Obj) -> Option<Obj>;
    /// Makes a new element for a diagram to be of, named `name`; its id.
    fn add_owner(&self, cx: &mut Ctx, name: &str) -> Result<String, String>;
    /// The command that makes a new element for a diagram to be of, named `name`, as `store`
    /// stands, with its params; it answers the element's `id`. New diagram's Create runs it and
    /// `diagram.add` as one undo step, so one undo takes both back and a refusal leaves neither.
    /// None, and by default: Create makes the element with
    /// [`add_owner`](DiagramKind::add_owner), a step of its own before the diagram's.
    fn new_owner_command(&self, store: &Store, name: &str) -> Option<(&'static str, serde_json::Value)> {
        let _ = (store, name);
        None
    }
    /// Whether the name New diagram gives follows what the diagram is of: until the user types one,
    /// choosing another element names the diagram after it. False, and by default: the name stays
    /// as the dialog opened with it.
    fn name_follows_owner(&self) -> bool {
        false
    }
    /// The name a new one of what its diagrams are of takes by itself, as `store` stands, which New
    /// diagram gives a diagram of it. None, and by default: the dialog gives a free "Diagram" name.
    fn new_owner_name(&self, store: &Store) -> Option<String> {
        let _ = store;
        None
    }
    /// The hover text of the toolbar's status marks toggle, in its own words in the language in use
    /// when asked, where its cards mark a status; none: the toolbar shows no such toggle.
    fn status_marks(&self) -> Option<String> {
        None
    }
    /// What its diagrams show as Effective contents, where any of them shows them (Decision 7):
    /// asked by the canvas for its toggle and its band. None, and by default: the canvas offers no
    /// toggle on its diagrams.
    fn effective(&self) -> Option<&'static dyn crate::effective::EffectiveContents> {
        None
    }
    /// Draws a tool's face itself; false draws its icon.
    #[allow(clippy::too_many_arguments, reason = "a face is drawn from the tool, its button, its ink and its state")]
    fn tool_face(&self, cx: &CtxRef, paint: &egui::Painter, p: &Palette, key: &str, b: Rect, ink: crate::ux::Colour, active: bool) -> bool {
        let _ = (cx, paint, p, key, b, ink, active);
        false
    }
    /// Draws the face of the Model menu's row `key` ([`ModelRow::key`]) from `at`, the middle of its
    /// left edge, in the toolbar's More: what it makes, an icon or a line; gives how wide it drew,
    /// which sets where the rows' words begin. None, and by default: no face.
    fn row_face(&self, paint: &egui::Painter, p: &Palette, key: &str, at: Pos2, ink: crate::ux::Colour) -> Option<f32> {
        let _ = (paint, p, key, at, ink);
        None
    }
    /// A tool's hover text when it names what the tool makes now; none takes its `hint`.
    fn tool_hint(&self, cx: &CtxRef, key: &str) -> Option<String> {
        let _ = (cx, key);
        None
    }
    /// The popover the chevron `key` opens, drawn while it is open.
    fn popover(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, chevron: Rect, key: &str) {
        let _ = (cx, ui, p, r, chevron, key);
    }
    /// Whether the element a node shows takes part in the kind's gestures: connecting from and to
    /// it, its adorners, renaming it in place, its menu and opening its editor.
    fn takes_part(&self, store: &Store, element: Obj) -> bool;
    /// Why a line of the tool `tool` starts nowhere at `element`, when it does not: the tool then
    /// draws nothing and the reason is said at the canvas's top. By default every element that
    /// takes part starts one.
    fn line_start_problem(&self, cx: &CtxRef, store: &Store, tool: &'static str, element: Obj) -> Option<String> {
        let _ = (cx, store, tool, element);
        None
    }
    /// Places a new element at `(x, y)` on diagram `d` with the tool `tool`.
    fn place(&self, cx: &mut Ctx, tool: &'static str, d: Obj, x: f64, y: f64);
    /// Connects the elements of two nodes with the tool `tool`.
    fn connect(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, to_node: Uuid);
    /// A line of the tool `tool` dropped on empty canvas at `(x, y)`: a new element there, joined
    /// to the node's.
    fn connect_to_new(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, x: f64, y: f64);
    /// Whether ⇧⌫ deletes the element of a selected node from the model: by default those that take
    /// part in the gestures.
    fn deletes(&self, store: &Store, element: Obj) -> bool {
        self.takes_part(store, element)
    }
    /// Whether an element that takes no part in the gestures still renames in place with a double
    /// click on its card.
    fn renames_in_place(&self, store: &Store, element: Obj) -> bool {
        let _ = (store, element);
        false
    }
    /// Renames the element as typed in place.
    fn rename(&self, cx: &mut Ctx, element: Uuid, name: &str) -> Result<(), String>;
    /// Whether a double click anywhere on the card of `element` opens its editor with no row, where
    /// the canvas's own cards rename in their header and open the editor at the row under the
    /// pointer (a card that is one text, with no rows). Every kind the shell knows is asked, so
    /// the kind that draws the element answers whatever diagram shows it; false by default.
    fn opens_on_double_click(&self, store: &Store, element: Obj) -> bool {
        let _ = (store, element);
        false
    }
    /// Where the name typed in place on the node `node`, whose card the kind drew itself in the last
    /// frame ([`DiagramKind::draw_card`]), goes on its card at `rect` at zoom `z` while it reads
    /// `text`, and in which text style, laid out with `paint` (a name in a tab on top of the card,
    /// which grows with it). Asked as the field is drawn, so it follows a rename opened after the
    /// card was drawn. None, and by default: in the card's header, where the canvas's own cards
    /// hold it.
    fn name_field(&self, paint: &egui::Painter, store: &Store, node: Obj, rect: Rect, text: &str, z: f32) -> Option<(Rect, crate::ux::Type)> {
        let _ = (paint, store, node, rect, text, z);
        None
    }
    /// Opens the element's editor, at the row of its card under a double click (None: the editor's
    /// new row, as the second adorner asks).
    fn open(&self, cx: &mut Ctx, element: Uuid, row: Option<usize>);
    /// What the two end handles of the selected line of `element` say on hover, in its own words in
    /// the language in use when asked, where that line reconnects: each end drags onto another
    /// element to move there; none: the line shows no end handles.
    fn reconnects(&self, store: &Store, element: Obj) -> Option<String> {
        let _ = (store, element);
        None
    }
    /// Runs the choice of `chosen` in `chooser`, the chooser among the relationships that join two
    /// elements already ([`crate::relationship_reuse`]), which a line the kind drew on diagram
    /// `chooser.diagram` opened: checks it again, reuses the relationship chosen, or opens the
    /// chooser anew with its list refreshed and the reason ([`crate::canvas::State::reuse`]).
    /// Nothing by default: the chooser closes, nothing added.
    fn reuse(&self, cx: &mut Ctx, chooser: crate::relationship_reuse::Chooser, chosen: Uuid) {
        let _ = (cx, chooser, chosen);
    }
    /// The lines of detail the row of `id` shows in the chooser among the relationships of `kind`
    /// (the chooser's own key for them) that join two elements already, as `store` has them now:
    /// the chooser reads them each frame as it draws, as it reads each row's action
    /// ([`crate::relationship_reuse::draw`]). None, and by default: the row keeps the lines it
    /// opened with.
    fn reuse_detail(&self, store: &Store, kind: &'static str, id: Uuid) -> Option<Vec<String>> {
        let _ = (store, kind, id);
        None
    }
    /// Moves the source or target end of the line element `element` to the element of `to_node`,
    /// only while the model is at `at`, the revision the drag began on, where the command checks one.
    fn reconnect(&self, cx: &mut Ctx, element: Uuid, source: bool, to_node: Uuid, at: archforge_engine::Revision) {
        let _ = (cx, element, source, to_node, at);
    }
    /// Places an element dragged from the Models explorer on diagram `d`, centred on `at`: one of a class
    /// the kind shows, as the canvas refuses any other itself.
    fn drop(&self, cx: &mut Ctx, d: Obj, element: Uuid, at: (f64, f64)) {
        let _ = (cx, d, element, at);
    }
    /// The second adorner of the selected `element`, beside Connect: its key and hover text; it
    /// opens the editor's new row, as its menu's row and ⌘↩ do. None: the card takes no new row
    /// from the canvas.
    fn adorner(&self, store: &Store, element: Obj) -> Option<(&'static str, &'static str)> {
        let _ = (store, element);
        None
    }
    /// The other new row a selected element takes, with Shift added to the adorner's keys (a
    /// class's operation, beside its attribute); none by default.
    fn open_second(&self, cx: &mut Ctx, element: Uuid) {
        let _ = (cx, element);
    }
    /// Controls a selected element's card holds on it (a class's + for each compartment), drawn
    /// with its adorners; none by default.
    fn card_controls(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, clip: Rect, rect: Rect, element: Uuid) {
        let _ = (cx, ui, p, clip, rect, element);
    }
    /// The rows a right click's menu on `element` adds to the shared ones (Open in Models, Generate…,
    /// Remove from this diagram, Delete from the model…), in order, each with what it does when
    /// picked; `mac` spells their keys as the Mac does. None: a right click opens no menu on it.
    /// Every kind answers: whether its elements take a menu and what that menu does is the kind's
    /// own, and a kind left without an answer would have no menu with no word of it.
    fn menu(&self, store: &Store, element: Obj, mac: bool) -> Option<Vec<MenuRow>>;
    /// What a press of the primary button on diagram `press.d` means to the kind before the shared
    /// gestures read it: with a Connect tool before any line starts, with Select once a gesture
    /// under way had its chance to end and before a drag starts one. Some takes the press, even as
    /// [`Action::Nothing`] (a figure drawn click by click, or a step waiting for the element it
    /// needs); none by default, leaving it to the shared gestures.
    fn pointer(&self, cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        let _ = (cx, press);
        None
    }
    /// What a right click with Select at `press.at` means to the kind, before its element menu
    /// opens (a menu of its own for a figure, or for several lines at once); none by default,
    /// leaving the element menu to open where [`DiagramKind::menu`] says.
    fn secondary_click(&self, cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        let _ = (cx, press);
        None
    }
    /// Reads the keys a drawing under way on diagram `d` takes before the canvas's own (Enter,
    /// Backspace and Escape while a figure is drawn click by click); true when it took them this
    /// frame, false by default.
    fn keys(&self, cx: &mut Ctx, ui: &egui::Ui, d: Obj) -> bool {
        let _ = (cx, ui, d);
        false
    }
    /// Whether the popover of its chevron `key` is a menu the arrow keys, Enter and Escape walk
    /// while the canvas keeps the focus (a menu of kinds of element); false for any other key,
    /// another kind's included, and by default.
    fn popover_takes_keys(&self, key: &str) -> bool {
        let _ = key;
        false
    }
    /// What Select all takes in beside each box and line it draws, from the elements the lines of
    /// the diagram stand for, `lines` (the elements whose figures span those lines, whose labels
    /// are drawn whether a node holds them or not); none by default.
    fn also_selects(&self, store: &Store, lines: &[Obj]) -> Vec<Obj> {
        let _ = (store, lines);
        Vec::new()
    }
    /// Runs before the canvas `r` draws diagram `d`: may take keys, follow the zoom made since the
    /// last drawing ([`crate::canvas::State::zoom_intent`]) and set the view, or open another
    /// diagram (a way into an element's own diagram, and back out, by zooming); nothing by default.
    fn before_draw(&self, cx: &mut Ctx, ui: &egui::Ui, r: Rect, d: Obj) {
        let _ = (cx, ui, r, d);
    }
    /// Draws over the canvas `r` once diagram `d` and its gestures are drawn, under the toast, the
    /// minimap and the toolbar (a bar with the path to the diagram shown, a button over a selected
    /// card). `corner` is what the canvas puts at its top right (the Effective contents toggle and
    /// Return to Effective contents), which what it draws at the top goes beside or, without room
    /// there, under; none with nothing there. Gives how much room it takes at the canvas's top, for
    /// the hint bar to go below; none by default, drawing nothing.
    fn after_draw(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj, corner: Option<Rect>) -> f32 {
        let _ = (cx, ui, p, r, d, corner);
        0.0
    }
    /// Where a line of the drawing `d` leaving the node `source` starts when not where its route
    /// meets the node's border, at `tip`, heading for `next` (a line that starts at the outline of
    /// a figure drawn on its node); none by default, the line starting at `tip`.
    fn line_start(&self, d: &Drawing<'_>, source: Obj, tip: Pos2, next: Pos2) -> Option<Pos2> {
        let _ = (d, source, tip, next);
        None
    }
    /// Moves the ends of the line `line` off its nodes' borders before the canvas draws it, in
    /// `points` (on screen, from its source to its target, where the diagram's kind already started
    /// it, [`DiagramKind::line_start`]), writing each end it moved in `Drawing::moved_ends`, and
    /// gives what goes over the line there, recording each in `registry` (a box at an end, which
    /// the line leaves from): the canvas paints it right after the line, under its marks and texts,
    /// which sit at the ends as moved. The canvas asks the diagram's own kind first, then every
    /// other kind it knows in turn, each after the one before, so a line is drawn as the kind that
    /// draws its element says whatever diagram shows it. Nothing by default: the ends stay where
    /// they are.
    fn line_ends(
        &self,
        paint: &egui::Painter,
        d: &Drawing<'_>,
        line: &LineEnds<'_>,
        points: &mut [Pos2],
        registry: &mut Registry,
        ui: &egui::Ui,
    ) -> Vec<egui::Shape> {
        let _ = (paint, d, line, points, registry, ui);
        Vec::new()
    }
    /// Draws what goes with a line beyond what its notation's figure for it says, over the line,
    /// recording each in `registry` (a dashed tie from the line to a card, or a name standing in
    /// for that card while it is not on the diagram). Gives where it drew the line's name, for what
    /// the kinds draw by the name ([`DiagramKind::line_caption`]) where the canvas draws no name
    /// label; none by default, drawing nothing.
    fn line_extras(&self, paint: &egui::Painter, d: &Drawing<'_>, line: &LineDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> Option<Rect> {
        let _ = (paint, d, line, registry, ui);
        None
    }
    /// Draws what goes with a line over its labels, once the canvas drew them, recording each in
    /// `registry`: `name` is where the line's name sits when it shows one, the label the canvas drew
    /// or else the name the diagram's kind drew with it ([`DiagramKind::line_extras`]) (a text
    /// above the name). The canvas asks the diagram's own kind first, then every other kind it
    /// knows in turn. Nothing by default.
    fn line_caption(&self, paint: &egui::Painter, d: &Drawing<'_>, line: &LineDrawn<'_>, name: Option<Rect>, registry: &mut Registry, ui: &egui::Ui) {
        let _ = (paint, d, line, name, registry, ui);
    }
    /// Draws the links the diagram's nodes are tied by, worked out from the model and never stored,
    /// over the lines and under the diagram's other figures and its cards (a note's dashed links to
    /// the elements it names). The canvas asks the diagram's own kind first, then every other kind
    /// it knows in turn, each once a frame. Nothing by default.
    fn draw_links(&self, paint: &egui::Painter, d: &Drawing<'_>, registry: &mut Registry, ui: &egui::Ui) {
        let _ = (paint, d, registry, ui);
    }
    /// Draws the figures of the diagram that belong to no one node or line, over the lines and
    /// under the cards, recording each in `registry` (a figure drawn across the lines of several
    /// elements). Gives their labels, which take a press on the next frame and say their
    /// hover text; none by default, drawing nothing.
    fn draw_extras(&self, paint: &egui::Painter, d: &Drawing<'_>, registry: &mut Registry, ui: &egui::Ui) -> Vec<ExtraLabel> {
        let _ = (paint, d, registry, ui);
        Vec::new()
    }
    /// Draws the card `card` itself in place of the canvas's own figure for it, over the lines and
    /// the cards drawn before it, recording each part in `registry`, and in `d` the parts outside
    /// the card that take a press as it does (`Drawing::parts`) and the labels a screen reader and
    /// the pointer read (`Drawing::labels`) (a card's tab, the path of its owners under it and a
    /// thumbnail of its own diagram). The canvas asks the diagram's own kind first, then every
    /// other kind it knows in turn, so a card is drawn by the kind that draws its element whatever
    /// diagram shows it. True when it drew the card; the canvas then draws only what goes over any
    /// card: the selection ring, what the kinds draw over it ([`DiagramKind::card_extras`]) and the
    /// problem badge. False, and by default: the next kind is asked, and when none draws it, the
    /// canvas does.
    fn draw_card(&self, paint: &egui::Painter, d: &Drawing<'_>, card: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
        let _ = (paint, d, card, registry, ui);
        false
    }
    /// Where the figure of the node `node` stands on screen, where it is drawn smaller than its node's
    /// rectangle and with no card around it (a figure with its name below), so that a note's link ends at
    /// the figure and not beside it. The canvas asks the diagram's own kind first, then every other kind
    /// it knows in turn. None, and by default: the figure fills its node.
    fn outline(&self, paint: &egui::Painter, d: &Drawing<'_>, node: Obj) -> Option<Rect> {
        let _ = (paint, d, node);
        None
    }
    /// Draws what goes with the card `card` over it and its selection ring, recording each in
    /// `registry` (a box over its top-right corner). Asked for every card,
    /// the canvas's own and those a kind drew itself, of the diagram's own kind first, then every
    /// other kind it knows in turn, so what goes with a card is drawn whatever diagram shows it.
    /// Nothing by default.
    fn card_extras(&self, paint: &egui::Painter, d: &Drawing<'_>, card: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) {
        let _ = (paint, d, card, registry, ui);
    }
    /// Places a label of those figures that no node holds yet on diagram `d` alone, its top left
    /// corner at `(x, y)`, as a drag lets it go there: `element` is the element the label stands
    /// for (a kind may give the label a node there). A refusal is said at the
    /// canvas's top. Nothing by default.
    fn place_label(&self, cx: &mut Ctx, d: Obj, element: Uuid, x: f64, y: f64) {
        let _ = (cx, d, element, x, y);
    }
    /// Draws the hint bar at the canvas `r`'s top, `below` the room the canvas's top already
    /// takes: what a drawing under way has so far and what the keys do (a figure drawn click by
    /// click, or the element a step waits for); none by default.
    fn hint_bar(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
        let _ = (cx, ui, p, r, below);
    }
    /// The line drawn from a node to the pointer while connecting; a plain line by default.
    #[allow(clippy::too_many_arguments, reason = "a live line is drawn from its node to the pointer over the view")]
    fn live_line(&self, cx: &CtxRef, paint: &egui::Painter, p: &Palette, view: View, from_node: Uuid, pointer: Pos2, target: Option<Rect>) {
        let Some(rect) = cx
            .session
            .as_ref()
            .and_then(|s| s.doc().by_uuid(from_node).map(|n| view.rect(&archforge_diagram::grid::drawn_bounds(s.doc(), s.view(), n))))
        else {
            return;
        };
        let end = target.map_or(pointer, |t| crate::canvas::exit_point(t, rect.center()));
        let start = crate::canvas::exit_point(rect, end);
        paint.line_segment([start, end], Stroke::new(1.5, p.accent));
        if let Some(t) = target {
            paint.rect_stroke(t.expand(4.0), 4.0, Stroke::new(1.5, p.accent), egui::StrokeKind::Inside);
        }
    }
}

/// The kind of the diagram `d`, when it is one of `kinds` (the shell's, `Shell::kinds`).
pub fn kind_of(kinds: &[&'static dyn DiagramKind], store: &Store, d: Obj) -> Option<&'static dyn DiagramKind> {
    let kind = store.get(d, archforge_diagram::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string))?;
    kinds.iter().copied().find(|k| k.kind() == kind)
}

/// The type of the diagram `d` among the types its kind of `kinds` gives ([`DiagramKind::types`]):
/// the one a type tag of the Model lists it under ([`archforge_diagram::types::type_of`]), else
/// its kind's default. None for a diagram of a kind without types, or of a kind `kinds` lacks.
pub fn diagram_type(kinds: &[&'static dyn DiagramKind], store: &Store, d: Obj) -> Option<&'static DiagramType> {
    let types = kind_of(kinds, store, d)?.types();
    let keys: Vec<&'static str> = types.iter().map(|t| t.key).collect();
    let key = archforge_diagram::types::type_of(store, d, &keys)?;
    types.iter().find(|t| t.key == key)
}

/// The rows of `kind`'s Model menu that arm a tool its toolbar for a diagram of the type `ty`
/// leaves out ([`DiagramKind::tools_for`]), by section, empty sections dropped: what the toolbar's
/// More opens. A tool a chevron of the bar arms ([`KindTool::also`]) is not left out. Empty: no More.
pub fn more_rows(kind: &dyn DiagramKind, ty: Option<&DiagramType>) -> Vec<Vec<&'static ModelRow>> {
    let shown = kind.tools_for(ty);
    let left_out = |row: &&'static ModelRow| matches!(row.tool, Tool::Place(_) | Tool::Connect(_)) && !shown.iter().any(|t| t.reaches(row.tool));
    kind.menu_rows().iter().map(|section| section.iter().filter(left_out).collect::<Vec<_>>()).filter(|rows| !rows.is_empty()).collect()
}

/// The icon of the diagram `d`: its kind's.
pub fn diagram_icon(kinds: &[&'static dyn DiagramKind], store: &Store, d: Obj) -> &'static Icon {
    let kind = store.get(d, archforge_diagram::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    kinds.iter().find(|k| k.kind() == kind).map_or(&crate::ux::icons::ER_DIAGRAM, |k| k.icon())
}

/// Whether the open popover of `canvas` is a menu the keys walk, as the kind whose chevron it is
/// answers ([`DiagramKind::popover_takes_keys`]): every kind of `kinds` is asked, so one left open
/// from a diagram of another kind still holds the keys until the toolbar closes it.
pub fn popover_takes_keys(kinds: &[&'static dyn DiagramKind], canvas: &canvas::State) -> bool {
    canvas.popover.is_some_and(|key| kinds.iter().any(|k| k.popover_takes_keys(key)))
}

/// The type of the diagram `canvas` shows in the open project's `session`, among the types of its
/// kind of `kinds` ([`diagram_type`]).
pub fn active_type(
    kinds: &[&'static dyn DiagramKind],
    canvas: &canvas::State,
    session: Option<&archforge_engine::Session<Store, ProjectView>>,
) -> Option<&'static DiagramType> {
    let session = session?;
    let d = session.doc().by_uuid(canvas.active?)?;
    diagram_type(kinds, session.doc(), d)
}

/// The kind of the diagram `canvas` shows in the open project's `session`, among `kinds`.
pub fn active_kind(
    kinds: &[&'static dyn DiagramKind],
    canvas: &canvas::State,
    session: Option<&archforge_engine::Session<Store, ProjectView>>,
) -> Option<&'static dyn DiagramKind> {
    let session = session?;
    let d = session.doc().by_uuid(canvas.active?)?;
    kind_of(kinds, session.doc(), d)
}
