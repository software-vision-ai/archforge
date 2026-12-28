//! What the right panels keep between frames (`State`: a name or description being typed, the
//! open menu, the body's scroll and the last refusal), running a command through the narrow
//! context, the refusals in the user's words (an engine's refusal as the panels say it and a
//! typed refusal, asking the notations the shell registered for their own), and the shared
//! controls the shell's panels and a notation's screens draw through the narrow context: a
//! section, a text field, a select, an editable select, a menu, a check box, the buttons, the
//! name field and the Problems section, each registered for automation (`control_cx`); the compact
//! button (`button_in`), recorded in the automation registry alone, and the ring a control with the
//! keyboard shows while the keyboard was used last (`focus_ring`).
//!
//! The geometry is the design's: a section is 16 px in from the panel's edges with a full-width
//! line over it, a field is 28 px tall and filled, its label 11 px above, a row 36 px.

pub use archforge_diagram::figure::PATH_SEP;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

use crate::cx::{Ctx, CtxRef, Request};
use crate::i18n::{fmt, tr, tr_ctx};
use crate::menu_filter::input_method_at;
use crate::notation_ui::{Editor, MenuId, NotationUi, OpenEditor, Subject};
use crate::state::Panel;
use crate::ux::{self, Palette, icons, types};
use crate::widgets;

/// The row of the open menu the arrow keys reached and the rows drawn above and below it, each as
/// what it is known by: its text and note (empty for none), or alone its key where it has one, or the id
/// of what it is of where it has that ([`Filtered::ids`]). And that row's id to the toolkit while it is
/// drawn: none once the wheel took it out of sight ([`menu_active`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReachedRows {
    pub menu: String,
    pub row: (String, String),
    pub above: Option<(String, String)>,
    pub below: Option<(String, String)>,
    pub drawn: Option<egui::Id>,
}

/// A menu's rows numbered among the rows of their text and note, by the menu's id and a hash of
/// the rows they were numbered for, with the texts and notes more than one row shares.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuOrdinals {
    pub menu: String,
    pub rows: u64,
    pub nth: Vec<usize>,
    pub twins: Vec<(String, String)>,
}

/// What the panels keep of an open menu between frames, for a dialog whose own menu may open over one that
/// stays open behind it. Every menu is written there in each frame it is drawn, so the dialog keeps its own
/// apart and has it there only while it draws ([`State::swap_menu`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MenuKept {
    pub menu: Option<MenuId>,
    pub scroll: Option<(String, f32)>,
    pub reached: Option<(String, usize)>,
    pub reached_rows: Option<ReachedRows>,
    pub ordinals: Option<MenuOrdinals>,
    pub unsure: Option<(String, Vec<(String, String)>, f64)>,
}

/// What the panels keep between frames: a name or description being typed, the open menu, the
/// body's scroll and the last refusal. The notations' own editors are their own
/// ([`crate::notation_ui::NotationState`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// A name field being typed: the element and the text so far.
    pub name: Option<NameEdit>,
    /// The select menu that is open.
    pub menu: Option<MenuId>,
    /// Whether a menu was open as the frame began, whatever the frame's keys did to it since
    /// ([`State::begin_frame`]).
    pub menu_at_start: bool,
    /// The menu that was still open when an editor asked for an Escape: once the frame is over it is
    /// closed, or drawn nowhere ([`State::begin_frame`]).
    pub menu_unanswered: Option<MenuId>,
    /// Whether something else than an editor of the panels took this frame's Escape, as what took it
    /// says.
    pub escape_elsewhere: bool,
    /// Whether something else than the panels was open as the frame began that a key is for before
    /// it is for an editor of theirs: a menu of the canvas or of an explorer, a name being typed there.
    pub open_elsewhere: bool,
    /// How far the open menu's rows are scrolled, by the menu's id: a menu longer than the window
    /// has room for scrolls within it.
    pub menu_scroll: Option<(String, f32)>,
    /// The row of the open menu the arrow keys have reached, by the menu's id: Enter picks it, out of
    /// sight only in a select's menu that a dialog holds ([`menu_held_cx`]).
    pub menu_reached: Option<(String, usize)>,
    /// That row and its neighbours as last drawn, so the reach stays on its row when rows come or
    /// go, and an arrow with Enter in its frame runs only a row that was in sight.
    pub menu_reached_rows: Option<ReachedRows>,
    /// The open menu's rows numbered among the rows of their text and note, made once per set of
    /// rows, so a row's toolkit id never hangs on how far the menu is scrolled.
    pub menu_ordinals: Option<MenuOrdinals>,
    /// The texts and notes of twin rows whose rows changed lately, by the menu's id, with the time
    /// until which a click on one of them picks nothing (longer while the pointer is held).
    pub menu_unsure: Option<(String, Vec<(String, String)>, f64)>,
    /// The item of an editable select's open menu the arrow keys have reached.
    pub highlight: Option<usize>,
    /// The Appearance panel's colour picker, while it is open.
    pub picker: Option<crate::appearance::Picker>,
    /// The last refusal of a change, shown at the panel's foot until the next change or another
    /// selection, and the selection it was given under.
    pub notice: Option<String>,
    pub notice_for: Option<Uuid>,
    /// The selection the open editors belong to: selecting anything else closes them.
    pub editors_for: Option<Uuid>,
    /// A description being typed under the heading (slice S2).
    pub description: Option<DescriptionDraft>,
    /// The body's scroll: how far it is scrolled, how tall its content was last
    /// frame, what it was scrolled for (a new panel or selection starts at the top), the editors
    /// open last frame with the refusal each showed, the editors that just opened or were refused
    /// and are still to be brought into view (true for a refusal), the scroll the body is drawn at,
    /// the body's visible rectangle, and the control of the body that had the keyboard last frame.
    pub scroll: f32,
    pub content: f32,
    pub scrolled_for: Option<(Panel, Option<Uuid>)>,
    pub open_editors: Vec<(Editor, OpenEditor)>,
    pub reveal: Vec<(Editor, bool)>,
    pub drawn: f32,
    pub body: Option<Rect>,
    pub held: Option<egui::Id>,
    /// What had the keyboard when a hold locked the panel, to get it back (the shell's
    /// `panels::keyboard_through_hold`).
    pub put_down: Option<PutDown>,
    /// The tab and the result of Effective contents whose sources Properties lists, and how many
    /// of their pages it lists (399-D): none once another is picked, so each result picked lists
    /// its first, from the top, and so does a result with the same key on another tab.
    pub sources: Option<(Uuid, crate::effective::Key, usize)>,
    /// What Properties last read of the result it lists, so a frame that changes none of what it
    /// was read for draws it again without reading it (399-D).
    pub inspected: Option<crate::effective::Inspected>,
}

/// A control that gave the keyboard up as a hold locked the panel, with the panel, the selection and
/// the session generation it did so on, and what of its text was selected, for a field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PutDown {
    pub control: egui::Id,
    pub on: (Panel, Option<Uuid>, u64),
    pub selected: Option<egui::text::CCursorRange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameEdit {
    pub target: Uuid,
    pub text: String,
}

/// A description being typed under the heading for the element `target`, written through
/// `element.describe` on Enter, when the keyboard leaves the field, or when the selection moves on
/// to another element (the shell's `panels::flush_description`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptionDraft {
    pub target: Uuid,
    pub text: String,
    /// Its write was refused: it is kept, for the user to see again on `target` beside the
    /// refusal, and not written again until its text changes.
    pub refused: bool,
}

/// Runs a command on the open project's session; a refusal comes back as the panel says it
/// ([`refusal`]).
pub fn run_cx(cx: &mut Ctx, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let Some(session) = cx.session.as_mut() else { return Err(tr("The model could not be opened")) };
    session.execute(id, &params).map(|o| o.value).map_err(|e| refusal(cx.notation_uis, &e))
}

/// The string `prop` of `o`; empty when it has none.
pub fn string_of(store: &Store, o: Obj, prop: archforge_mof::PropId) -> String {
    store.get(o, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// An engine's refusal as the panel says it: the reason alone, without the command's id or the
/// parameter it is about, as a sentence. A typed reason, a reason a command is not available and
/// the engine's own errors are said in the user's language ([`crate::engine_said`]), the notations
/// of `uis` asked for their own; a handler's
/// refusal not typed yet, or a reason not available the catalogues don't hold, in the engine's
/// English.
pub fn refusal(uis: &[&'static dyn NotationUi], e: &archforge_engine::EngineError) -> String {
    let reason = match e {
        archforge_engine::EngineError::Failed { error, .. } => match error.reason.as_ref().and_then(|r| said(uis, r)) {
            Some(words) => return words,
            None => error.message.clone(),
        },
        archforge_engine::EngineError::Disabled { reason, .. } => match crate::engine_said::disabled(uis, reason) {
            Some(words) => return words,
            None => (*reason).to_string(),
        },
        archforge_engine::EngineError::ReadOnly => return tr("The model cannot be changed at the moment; nothing was changed."),
        other => return crate::engine_said::said(other),
    };
    let mut chars = reason.chars();
    let first: String = chars.next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    format!("{first}{}{}", chars.as_str(), if reason.ends_with(['.', '!', '?']) { "" } else { "." })
}

/// A typed refusal in the user's words: the shell's own, which the engine, the diagrams or both
/// notations give (a name or a text refused, elements nested too deep, an id of no element or none given, an item's key no
/// list takes, an expression or a description refused, a coordinate, a default that is none of an
/// enumeration's literals), then the one notation of `uis` whose commands give it
/// ([`NotationUi::said`]); none for a reason or a kind of
/// element the catalogues don't name, which the engine's sentence then says.
pub fn said(uis: &[&'static dyn NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
    use archforge_engine::{DefaultKind, Reason};
    Some(match reason {
        Reason::NameTaken { kind, name } => fmt(&tr("There is {what} named {name} already."), &[("what", &a_kind(uis, kind)?), ("name", name)]),
        Reason::NameEmpty => tr("A name can't be empty."),
        Reason::TextEmpty => tr("The text can't be empty."),
        Reason::TooLong { max } => fmt(&tr("It can't be longer than {max} characters."), &[("max", &max.to_string())]),
        Reason::ControlCharacter => tr("It can't hold a control or hidden character."),
        Reason::EdgeSpace => tr("It can't start or end with a space."),
        Reason::TooDeep { kind: archforge_mof::rows::NESTED, max } => {
            fmt(&tr("Elements nest at most {max} levels deep."), &[("max", &max.to_string())])
        }
        Reason::IdEmpty { kind: archforge_diagram::project::ELEMENT } => tr("No element is given. Give its id."),
        Reason::NoElement { id } => fmt(&tr("There is no element with the id {id}."), &[("id", id)]),
        Reason::UnknownKey { key, takes } => {
            let template = if key.is_empty() {
                tr("An item holds a key without a name. It takes {takes}.")
            } else {
                tr("An item takes no {key}. It takes {takes}.")
            };
            fmt(&template, &[("key", key), ("takes", &takes.join(", "))])
        }
        Reason::NoExpression => tr("Type an expression. A constraint without one states no rule."),
        Reason::TakesNoDescription => tr("This element takes no description."),
        Reason::CoordinateNotANumber { axis } => fmt(&tr("The {axis} is not a number."), &[("axis", axis)]),
        Reason::CoordinateTooFar { axis } => {
            let max = archforge_diagram::rules::MAX_COORD.to_string();
            fmt(&tr("The {axis} is farther than {max} from the origin."), &[("axis", axis), ("max", &max)])
        }
        Reason::DefaultUnread { value, kind: DefaultKind::Literal(en) } => {
            fmt(&tr("{value} is not a literal of {enumeration}."), &[("value", value), ("enumeration", en)])
        }
        other => {
            return diagram_said(other).or_else(|| crate::engine_said::reason(other)).or_else(|| uis.iter().find_map(|ui| ui.said(uis, other)));
        }
    })
}

/// A diagram command's refusal: an id or an element of the wrong kind where a diagram, a box, a line
/// or a label is taken, an element a diagram's kind cannot be of, a box's size, an element a diagram
/// does not show or shows already, a box on another diagram or nested too deep, a note's text or
/// link, too many bends, elements a notation does not remove yet and one element it does not, a
/// kind word that is no plain word, a diagram kind or a label's text none
/// takes, a list of boxes, or of what a style is set on, that is empty, no list of ids or names
/// one twice, a line connected against a relationship's rules, a note's link refused, a label on a
/// note's link or shown already, a style's colour not of the form #rrggbb, and a diagram arranged
/// that shows no box or would put one out of reach; and the shared commands' list of elements that
/// is empty, no list of ids or names one twice, an element of no notation, and a notation's elements
/// it does not describe yet; none for another reason. A coordinate, an id of no element and an
/// element not given are said with the shell's other own refusals ([`said`]).
fn diagram_said(reason: &archforge_engine::Reason) -> Option<String> {
    use archforge_diagram::commands::{ARRANGED, DIAGRAM_ELEMENT, NOTE, NOTE_LINK, STYLED};
    use archforge_diagram::project::{ELEMENT, NOTATION_ELEMENT};
    use archforge_diagram::rules::{MAX_COORD, MAX_SIZE, MIN_SIZE};
    use archforge_engine::{End, Reason};
    let between = |template: String| fmt(&template, &[("min", &MIN_SIZE.to_string()), ("max", &MAX_SIZE.to_string())]);
    Some(match reason {
        Reason::IdEmpty { kind: "diagram" } => tr("No diagram is given. Give its id."),
        Reason::IdEmpty { kind: "node" } => tr("No box is given. Give its id."),
        Reason::IdEmpty { kind: "edge" } => tr("No line is given. Give its id."),
        Reason::IdEmpty { kind: "label" } => tr("No label is given. Give its id."),
        Reason::IdEmpty { kind: STYLED } => tr("No diagram, box or line is given. Give its id."),
        Reason::NotA { kind: "diagram", name } => fmt(&tr("{name} is not a diagram."), &[("name", name)]),
        Reason::NotA { kind: "node", name } => fmt(&tr("{name} is not a box on a diagram."), &[("name", name)]),
        Reason::NotA { kind: "edge", name } => fmt(&tr("{name} is not a line on a diagram."), &[("name", name)]),
        Reason::NotA { kind: "label", name } => fmt(&tr("{name} is not a label on a line."), &[("name", name)]),
        Reason::NotA { kind: STYLED, name } => fmt(&tr("{name} is not a diagram, a box or a line."), &[("name", name)]),
        Reason::NotA { kind: DIAGRAM_ELEMENT, name } => fmt(&tr("{name} cannot have a diagram of this kind."), &[("name", name)]),
        Reason::SizeOutOfRange { side: "width" } => between(tr("The width is not between {min} and {max}.")),
        Reason::SizeOutOfRange { side: "height" } => between(tr("The height is not between {min} and {max}.")),
        Reason::NotShown { name } => fmt(&tr("A diagram of this kind does not show {name}."), &[("name", name)]),
        Reason::NotOnDiagram { name, diagram } => fmt(&tr("The diagram {diagram} does not show {name}."), &[("name", name), ("diagram", diagram)]),
        Reason::OutsideDiagram { name } => fmt(&tr("{name} is outside what this diagram shows."), &[("name", name)]),
        Reason::ShownAlready { name } => fmt(&tr("This diagram shows {name} already."), &[("name", name)]),
        Reason::OtherDiagram => tr("That box is on another diagram."),
        Reason::TooFew { kind: "node", min: 1 } => tr("Give at least one box."),
        Reason::TooFew { kind: STYLED, min: 1 } => tr("Give at least one diagram, box or line."),
        Reason::IdsExpected { kind: "node" } => tr("Give the boxes as a list of ids."),
        Reason::IdsExpected { kind: STYLED } => tr("Give the diagrams, boxes and lines as a list of ids."),
        Reason::NamedTwice { kind: "node" | STYLED, .. } => tr("An element is named twice. Name each element once."),
        Reason::TooMany { kind: "nesting level", max } => fmt(&tr("Boxes nest at most {max} deep."), &[("max", &max.to_string())]),
        Reason::ShowsElement => tr("This box shows an element and draws its text. Only a note takes a text of its own."),
        Reason::StraightLink => tr("A note's link is a straight line and does not bend."),
        Reason::NoRelationship => tr("A line between two elements shows a relationship. Name the relationship."),
        Reason::LacksEnd => tr("This element lacks an end, so no line shows it."),
        Reason::NotAtEnd { end: End::Source } => tr("The first box does not show the relationship's first end."),
        Reason::NotAtEnd { end: End::Target } => tr("The second box does not show the relationship's second end."),
        Reason::NotA { kind: NOTE, name } => fmt(&tr("This box shows {name}. Only a note links to a box or a line."), &[("name", name)]),
        Reason::Itself { relationship: NOTE_LINK, .. } => tr("A note does not link to itself."),
        Reason::NotLinkable => tr("A note links to a box that shows an element or to a relationship's line."),
        Reason::TargetOtherDiagram => tr("What the note links to is on another diagram."),
        Reason::Again { relationship: NOTE_LINK } => tr("The note is linked to it already."),
        Reason::LinkUnlabelled => tr("A note's link shows no element, so it takes no label."),
        Reason::Labelled { slot } => fmt(&tr("This line has the label text {slot} already."), &[("slot", slot)]),
        Reason::NotAColour { part: "fill" } => tr("Give the fill colour as #rrggbb, such as #3366cc."),
        Reason::NotAColour { part: "stroke" } => tr("Give the border or line colour as #rrggbb, such as #3366cc."),
        Reason::NotAColour { part: "text" } => tr("Give the text colour as #rrggbb, such as #3366cc."),
        Reason::TooFew { kind: ARRANGED, min: 1 } => tr("This diagram shows no box to arrange."),
        Reason::ArrangedTooFar => {
            let far = tr("Arranged, a box would land farther than {max} from the origin. Move the boxes nearer to it first.");
            fmt(&far, &[("max", &MAX_COORD.to_string())])
        }
        Reason::TooMany { kind: "waypoint", max } => fmt(&tr("A line bends at most {max} times."), &[("max", &max.to_string())]),
        Reason::NotRemovable { notation } => fmt(&tr("{notation} elements cannot be removed yet."), &[("notation", notation)]),
        Reason::ElementNotRemovable { name } => fmt(&tr("{name} cannot be removed yet."), &[("name", name)]),
        Reason::NotDescribable { notation } => fmt(&tr("{notation} elements cannot be described yet."), &[("notation", notation)]),
        Reason::TooFew { kind: ELEMENT, min: 1 } => tr("Give at least one element."),
        Reason::IdsExpected { kind: ELEMENT } => tr("Give the elements as a list of ids."),
        Reason::NamedTwice { kind: ELEMENT, .. } => tr("An element is named twice. Name each element once."),
        Reason::NotA { kind: NOTATION_ELEMENT, name } => fmt(&tr("{name} is not an element of any notation in this project."), &[("name", name)]),
        Reason::NotAPlainWord => tr("Use a plain word: lower case letters, digits, _, - and ., starting with a letter."),
        Reason::NotOneOf(no) => return not_one_of_said(no),
        _ => return None,
    })
}

/// A word none of its place's words: a diagram kind no notation knows, with the kinds there are,
/// and a label's text a line's element lacks, with those it has; none for another place.
fn not_one_of_said(no: &archforge_engine::NotOneOf) -> Option<String> {
    use archforge_engine::WordPlace;
    let known = no.known.join(", ");
    let args = [("word", no.word.as_str()), ("kinds", known.as_str()), ("slots", known.as_str())];
    Some(match (no.what, no.known.is_empty()) {
        (WordPlace::DiagramKind, false) => fmt(&tr("{word} is not a diagram kind. The kinds are {kinds}."), &args),
        (WordPlace::DiagramKind, true) => tr("This project holds no notation, so it knows no diagram kind."),
        (WordPlace::TextSlot, false) => fmt(&tr("This line has no label text {word}. It has {slots}."), &args),
        (WordPlace::TextSlot, true) => fmt(&tr("This line has no label text {word}. It has none."), &args),
        _ => return None,
    })
}

/// A kind of element as a refusal names it, with its article where the language has one: the
/// shell's own for the kinds the core, the diagrams or both notations name (an element, a
/// constraint, a skill), then the one notation of `uis` whose commands alone name it
/// ([`NotationUi::a_kind`]); none for a kind the
/// catalogues don't name.
pub fn a_kind(uis: &[&'static dyn NotationUi], kind: &str) -> Option<String> {
    Some(match kind {
        "element" => tr_ctx("refusal", "an element"),
        "constraint" => tr_ctx("refusal", "a constraint"),
        "skill" => tr_ctx("refusal", "a skill"),
        _ => return uis.iter().find_map(|ui| ui.a_kind(kind)),
    })
}

// Shared drawing.

pub const PAD: f32 = 16.0;
pub const FIELD: f32 = 28.0;
pub const ROW: f32 = 36.0;

/// Brings the card of `editor`, once drawn, into the body's view when the shell's `to_reveal` asks: an opened
/// card's foot if it fits, else its top; a refused card's foot, with its Apply, Cancel and refusal,
/// also when the card is taller than the body. A card drawn after another's reveal counts the scroll
/// that one moved, so the last reveal of a draw is the one in view.
pub fn reveal_cx(cx: &mut Ctx, ui: &egui::Ui, editor: Editor, card: Rect) {
    let Some(body) = cx.panels.body else { return };
    let Some(at) = cx.panels.reveal.iter().position(|(e, _)| *e == editor) else { return };
    let (_, refused) = cx.panels.reveal.remove(at);
    let part = if refused { Rect::from_min_max(pos2(card.left(), card.top().max(card.bottom() - body.height() + 16.0)), card.max) } else { card };
    cx.panels.scroll += into_view(body, part.translate(vec2(0.0, cx.panels.drawn - cx.panels.scroll)));
    ui.ctx().request_repaint();
}

/// How far a body showing `body` scrolls on to bring `part` into view: its foot if it fits, else
/// its top, each 8 points clear of the edge; nothing for a part already in view.
pub fn into_view(body: Rect, part: Rect) -> f32 {
    let down = (part.bottom() + 8.0 - body.bottom()).min(part.top() - 8.0 - body.top());
    let up = body.top() + 8.0 - part.top();
    if down > 0.0 { down } else { -up.max(0.0) }
}

/// A section's full-width top line and its title row with an optional `+`; gives the y under it,
/// or none when the `+` was clicked this frame.
pub fn section_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, title: &str, add: Option<(&str, &str)>) -> Option<f32> {
    let paint = ui.painter();
    paint.rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(r.width(), 1.0)), 0.0, p.border);
    ux::text(paint, pos2(r.left() + PAD, y + 17.0), title, types::UI, p.text, Some((r.width() - 2.0 * PAD - 40.0).max(0.0)));
    if let Some((id, hint)) = add {
        let b = Rect::from_min_size(pos2(r.right() - PAD - 28.0, y + 11.0), vec2(28.0, 28.0));
        ux::icon_in(paint, Rect::from_center_size(b.center(), Vec2::splat(16.0)), &icons::PLUS, p.text_secondary);
        if control_cx(cx, ui, id, "button", b, true).on_hover_text(tr(hint)).clicked() {
            return None;
        }
    }
    Some(y + 50.0)
}

/// What a text field that writes when it is left asked for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldOut {
    Idle,
    /// The text as typed is to be written: Enter, or the field left another way.
    Commit,
    /// Escape: the edit is given up and the value as last written comes back; nothing is written.
    Cancel,
}

/// A label over a filled text field that commits on Enter, and when it loses the keyboard if
/// `commit_on_blur`; gives whether it was committed this frame ([`edit_field_cx`] says more).
pub fn text_field_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    text: &mut String,
    limit: usize,
    take_focus: bool,
    commit_on_blur: bool,
) -> bool {
    edit_field_cx(cx, ui, p, at, width, id, label, text, limit, take_focus, commit_on_blur) == FieldOut::Commit
}

/// Records which widget held the keyboard as each frame begins, before the toolkit takes it away
/// on Escape from a field that does not keep Escape (AR-417).
struct KeysAtStart;

impl egui::Plugin for KeysAtStart {
    /// The recorder's name, for the toolkit's profiling.
    fn debug_name(&self) -> &'static str {
        "archforge.keys-at-start"
    }

    /// Runs before the frame's input reaches the toolkit's focus: the keyboard is still where it was.
    fn input_hook(&mut self, ctx: &egui::Context, _input: &mut egui::RawInput) {
        let held = ctx.memory(|m| m.focused());
        ctx.data_mut(|d| d.insert_temp(widgets::egui_id("archforge.keys-at-start"), held));
    }
}

/// The widget that held the keyboard as this frame began, so Escape goes to what the person was
/// in even when the toolkit has already let go of it; none when nothing held it. The recorder is
/// registered on first use (later calls are ignored) and answers from the next frame on.
pub fn keys_at_start(ui: &egui::Ui) -> Option<egui::Id> {
    ui.ctx().add_plugin(KeysAtStart);
    ui.data(|d| d.get_temp::<Option<egui::Id>>(widgets::egui_id("archforge.keys-at-start"))).flatten()
}

impl State {
    /// Notes, before anything of the frame is drawn, whether a menu is open, which takes Escape before
    /// an editor of the panels does ([`escape_gives_up`]). A menu that the last frame's Escape did not
    /// close is drawn nowhere, as its editor went without it, and ends here.
    pub fn begin_frame(&mut self) {
        if self.menu_unanswered.take().is_some_and(|menu| self.menu == Some(menu)) {
            self.close_menu();
        }
        self.menu_at_start = self.menu.is_some();
        self.escape_elsewhere = false;
        self.open_elsewhere = false;
    }

    /// Closes the open menu and forgets the row its keys reached, so Enter that opens one next picks
    /// nothing in it.
    pub fn close_menu(&mut self) {
        self.menu = None;
        self.menu_reached = None;
        self.menu_reached_rows = None;
        self.menu_unsure = None;
    }

    /// Exchanges what is kept of the open menu with `other`: before a dialog draws its own menu, and after.
    pub fn swap_menu(&mut self, other: &mut MenuKept) {
        std::mem::swap(&mut self.menu, &mut other.menu);
        std::mem::swap(&mut self.menu_scroll, &mut other.scroll);
        std::mem::swap(&mut self.menu_reached, &mut other.reached);
        std::mem::swap(&mut self.menu_reached_rows, &mut other.reached_rows);
        std::mem::swap(&mut self.menu_ordinals, &mut other.ordinals);
        std::mem::swap(&mut self.menu_unsure, &mut other.unsure);
    }
}

/// Whether Escape gives up the editor that drew its controls since `own`, what
/// [`widgets::Registry::drawn`] said before the first of them, so its draft goes. It does while one of
/// them holds the keyboard, or nothing does; a menu that is open, or was as the frame began, and
/// whatever else of the window took the key come first, and another field keeps its own.
/// The key is taken, so of two editors that are open one press gives up one, and a key held down
/// gives up nothing after what it was pressed for. Asked once the editor is drawn.
pub fn escape_gives_up(cx: &mut Ctx, ui: &egui::Ui, own: usize) -> bool {
    // Asked on every frame, for the recorder to be there when the key comes.
    let held = keys_at_start(ui);
    let pressed: Vec<egui::Modifiers> = ui.input(|i| {
        let escape = |e: &egui::Event| match e {
            egui::Event::Key { key: egui::Key::Escape, pressed: true, repeat: false, modifiers, .. } => Some(*modifiers),
            _ => None,
        };
        i.events.iter().filter_map(escape).collect()
    });
    if pressed.is_empty() {
        return false;
    }
    // A menu acts on the key pressed alone, and stays open on another chord.
    if pressed.iter().any(|held| held.is_none()) {
        cx.panels.menu_unanswered = cx.panels.menu;
    }
    let free = !cx.panels.escape_elsewhere && cx.panels.menu.is_none() && !cx.panels.menu_at_start;
    free && held.is_none_or(|id| cx.registry.drew_since(own, id)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

/// [`text_field_cx`], saying what it asked for. One that commits on blur is written in place, as in
/// Models: Enter or leaving it commits, Escape gives the edit up (AR-417); others leave Escape be.
pub fn edit_field_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    text: &mut String,
    limit: usize,
    take_focus: bool,
    commit_on_blur: bool,
) -> FieldOut {
    let paint = ui.painter().clone();
    ux::text(&paint, at, label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    widgets::record_visible(ui, cx.registry, id, "field", field);
    let inner = field_inner(ui, field);
    let eid = widgets::egui_id(id);
    // Escape stays with a field that commits on blur and cancels there (checklist 118).
    let cancel = commit_on_blur && ui.memory(|m| m.has_focus(eid)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    // The toolkit still reports the field as left on the frame after, which is no commit.
    let just_cancelled = ui.data_mut(|d| d.remove_temp::<bool>(eid.with("cancelled"))).unwrap_or(false);
    if cancel {
        ui.memory_mut(|m| m.surrender_focus(eid));
        ui.data_mut(|d| d.insert_temp(eid.with("cancelled"), true));
    }
    let filter = egui::EventFilter { escape: commit_on_blur, horizontal_arrows: true, vertical_arrows: true, tab: false };
    let edit = egui::TextEdit::singleline(text)
        .id(eid)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .char_limit(limit)
        .event_filter(filter)
        .desired_width(inner.width());
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let _ = (*out.response).clone().accessible_name(label);
    if take_focus {
        out.response.request_focus();
    }
    if out.response.has_focus() {
        paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
    }
    // A one-line field gives up the keyboard on Enter in the same frame.
    let enter = (out.response.has_focus() || out.response.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if cancel {
        FieldOut::Cancel
    } else if enter || (commit_on_blur && out.response.lost_focus() && !just_cancelled) {
        FieldOut::Commit
    } else {
        FieldOut::Idle
    }
}

/// Where a field's one line of text goes: 8 points in from the sides, its row centred on the
/// field's middle line, as a select's value is.
pub fn field_inner(ui: &egui::Ui, field: Rect) -> Rect {
    let row = ui.fonts_mut(|f| f.row_height(&types::SMALL.font()));
    Rect::from_min_max(
        pos2(field.left() + 8.0, field.center().y - row / 2.0),
        pos2((field.right() - 8.0).max(field.left() + 8.0), field.center().y + row / 2.0),
    )
}

/// A filled select showing `value`, ringed while it has the keyboard; a click, or Enter or Space on
/// it, opens or closes `menu`. While the menu is open the select keeps the keyboard and the keys are
/// the menu's: the arrows move its row, Enter picks it, Escape closes it.
pub fn select_field_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    value: &str,
    menu: MenuId,
) -> Rect {
    let paint = ui.painter();
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    ux::text_mid(paint, field.left() + 8.0, field.center().y, value, types::SMALL, p.text, Some((width - 36.0).max(0.0)));
    ux::icon_mid(paint, pos2(field.right() - 14.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    // Its label and what it shows, for assistive technology.
    let resp = control_cx(cx, ui, id, "select", field, true).accessible_name(format!("{label}: {value}"));
    focus_ring(paint, p, field, 6.0, &resp);
    select_pressed(cx, ui, &resp, menu);
    field
}

/// A select's press, `resp`: a click, or Enter or Space on it, opens or closes its `menu`, but for
/// Enter while the menu is open, which is the menu's and picks the row the arrows reached. While the
/// menu is open and the select holds the keyboard, the arrows and Escape stay with it: the arrows
/// move the menu's row and never walk the keyboard to another control, and Escape closes the menu
/// back onto the select. Once the menu is shut they move the keyboard again (AR-866).
pub fn select_pressed(cx: &mut Ctx, ui: &egui::Ui, resp: &egui::Response, menu: MenuId) {
    let open = cx.panels.menu == Some(menu);
    if resp.clicked() && !(open && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        cx.panels.menu = if open { None } else { Some(menu) };
    }
    // As the frame began: the toolkit draws the frame a press opens or closes the menu in again,
    // and the press's release brings one more, before the next key.
    let filter = egui::EventFilter { escape: open, horizontal_arrows: open, vertical_arrows: open, tab: false };
    ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
}

/// [`select_field_cx`] for a path of nested elements, its names from the top in `parts` (`Commerce
/// platform › Orders`): too long for the field, it is cut from its front, so the last element's own
/// name shows (`… › Orders`); the whole path is its tooltip and accessible name.
pub fn path_select_field_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    parts: &[String],
    menu: MenuId,
) -> Rect {
    let paint = ui.painter();
    let path = parts.join(PATH_SEP);
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    ux::text_mid_front(paint, field.left() + 8.0, field.center().y, parts, PATH_SEP, types::SMALL, p.text, (width - 36.0).max(0.0));
    ux::icon_mid(paint, pos2(field.right() - 14.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    let resp = control_cx(cx, ui, id, "select", field, true).accessible_name(format!("{label}: {path}"));
    let resp = if path.is_empty() { resp } else { resp.on_hover_text(&path) };
    focus_ring(paint, p, field, 6.0, &resp);
    select_pressed(cx, ui, &resp, menu);
    field
}

/// A read-only element at `at`, `width` wide, as a relationship's end shows it (R1): its `label`,
/// then the element's `kind` and name (`Package · Sales`), then its owning path, its names from the
/// top in `parts`, its own last (`Commerce platform › Sales`), cut from its front so its own name
/// shows. The whole path is its tooltip, and with the label and the kind its accessible name
/// (`Client: Package · Commerce platform › Sales`). Gives the box under the label.
pub fn path_field_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    kind: &str,
    parts: &[String],
) -> Rect {
    let paint = ui.painter();
    let width = width.max(0.0);
    let path = parts.join(PATH_SEP);
    let what = |name: &str| fmt(&tr("{kind} · {name}"), &[("kind", kind), ("name", name)]);
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width, 2.0 * PATH_LINE));
    let name = parts.last().map(String::as_str).unwrap_or_default();
    ux::text_mid(paint, field.left(), field.top() + PATH_LINE / 2.0, &what(name), types::SMALL, p.text, Some(width));
    ux::text_mid_front(paint, field.left(), field.bottom() - PATH_LINE / 2.0, parts, PATH_SEP, types::SMALL, p.text_secondary, width);
    widgets::record_visible(ui, cx.registry, id, "field", field);
    let resp = ui.interact(field, widgets::egui_id(id), Sense::hover()).accessible_name(format!("{label}: {}", what(&path)));
    if !path.is_empty() {
        let _ = resp.on_hover_text(&path);
    }
    field
}

/// The height of one line of a [`path_field_cx`]'s value.
const PATH_LINE: f32 = 16.0;

/// An editable select: what it shows and offers.
pub struct Combo<'a> {
    pub id: &'a str,
    pub label: &'a str,
    /// Its accessible name, which tells it from its namesakes.
    pub name: &'a str,
    /// Shown, muted, while the text is empty; never a value.
    pub placeholder: &'a str,
    pub options: &'a [&'a str],
    /// The option the model's value is, ticked in the menu.
    pub current: Option<usize>,
    /// The chevron's tooltip and its accessible name, which names the field too; the line under
    /// the options, and the last row, which empties it.
    pub pick: &'a str,
    pub pick_name: &'a str,
    pub hint: &'a str,
    pub clear: &'a str,
    /// Why the text was refused: ringed in the danger colour, and told to assistive technology;
    /// the caller draws it under the field.
    pub refused: Option<&'a str>,
    pub menu: MenuId,
    pub limit: usize,
}

/// What an editable select asked for this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComboOut {
    Idle,
    /// The text as typed is to be written: Enter, or the field left.
    Commit,
    /// A row of the menu was picked: an option's index, or the options' count for Clear.
    Pick(usize),
    /// Escape with the menu closed: the value as last written comes back.
    Cancel,
}

/// The editable select's menu width, its widest, and its height for `n` options: the options, the
/// hint under them and Clear.
const COMBO_W: f32 = 160.0;
const COMBO_MAX_W: f32 = 264.0;
/// The editable select's menu height for `n` options: the options, the hint under them and Clear.
fn combo_height(n: usize) -> f32 {
    n as f32 * 30.0 + 78.0
}

/// A label over a filled field that takes typing, with a chevron that opens its options above or
/// under it. The keys go to the menu while it is open (the arrows move, Enter picks, Escape
/// closes it) and to the field otherwise (Alt+Down opens the menu, Enter commits, Escape cancels).
/// A refused field is ringed in the danger colour and its reason is the field's description;
/// the caller draws the reason under it. Leaving the field closes its menu.
pub fn editable_select_cx(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, text: &mut String, c: &Combo) -> ComboOut {
    let paint = ui.painter().clone();
    ux::text(&paint, at, c.label, types::CAPTION, p.text_secondary, Some(width.max(0.0)));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width.max(0.0), FIELD));
    paint.rect_filled(field, 6.0, p.field);
    widgets::record_visible(ui, cx.registry, c.id, "field", field);
    let eid = widgets::egui_id(c.id);
    let rows = c.options.len() + 1;
    // The menu is as wide as the design's, or wider when its hint needs it (a longer language).
    let hint_w = ux::galley(&paint, c.hint, types::CAPTION, p.text_secondary, None).size().x;
    let list_w = (hint_w + 24.0).clamp(COMBO_W, COMBO_MAX_W);
    let list = ux::drop_rect(ui, field, field.right() - list_w, vec2(list_w, combo_height(c.options.len())));
    let was_open = cx.panels.menu == Some(c.menu);
    let focused = ui.memory(|m| m.has_focus(eid));
    let mut out = ComboOut::Idle;
    // The keys first, before the text field takes them. The open menu's arrows and Escape act pressed
    // alone: with a modifier they are the field's, as Shift with Down selects to its end. Its Enter
    // keeps Shift and Alt on purpose, as the field would end its input on them too.
    if was_open {
        if ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::ArrowDown)) {
            cx.panels.highlight = Some(cx.panels.highlight.map_or(0, |h| (h + 1).min(rows - 1)));
        }
        if ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::ArrowUp)) {
            cx.panels.highlight = Some(cx.panels.highlight.map_or(0, |h| h.saturating_sub(1)));
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            out = cx.panels.highlight.map_or(ComboOut::Commit, ComboOut::Pick);
            cx.panels.menu = None;
        }
        if ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::Escape)) {
            cx.panels.menu = None;
        }
    } else if focused {
        // Alt+Down exactly (`consume_key` lets Shift through): with Shift more the press stays
        // for the field, which selects to its end, as Shift with Down does.
        let open = crate::actions::Keys { modifiers: egui::Modifiers::ALT, key: egui::Key::ArrowDown };
        if ui.input_mut(|i| crate::actions::take(i, &open)) {
            cx.panels.menu = Some(c.menu);
            cx.panels.highlight = c.current;
        } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            out = ComboOut::Cancel;
            ui.memory_mut(|m| m.surrender_focus(eid));
        }
    }
    let chevron = Rect::from_min_size(pos2(field.right() - 28.0, field.top()), vec2(28.0, FIELD));
    let inner = field_inner(ui, field);
    let inner = Rect::from_min_max(inner.min, pos2((chevron.left() - 2.0).max(inner.left()), inner.bottom()));
    // Escape stays with the field, so the menu or the edit can take it.
    let filter = egui::EventFilter { escape: true, horizontal_arrows: true, vertical_arrows: true, tab: false };
    let edit = egui::TextEdit::singleline(text)
        .id(eid)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .char_limit(c.limit)
        .hint_text(egui::RichText::new(c.placeholder).color(p.text_muted).font(types::SMALL.font()))
        .event_filter(filter)
        .desired_width(inner.width());
    let resp = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner))).response;
    // Typing takes over from the row the keys reached: Enter then writes the typing.
    if resp.changed() && cx.panels.menu == Some(c.menu) {
        cx.panels.highlight = None;
    }
    // The row the keys reached is the field's active descendant, so a screen reader says which
    // one Enter picks as the arrows move.
    let open = cx.panels.menu == Some(c.menu);
    let reached = cx.panels.highlight.filter(|_| open).map(|h| {
        let row = if h < c.options.len() { format!("{}.menu.{h}", c.id) } else { format!("{}.menu.clear", c.id) };
        widgets::egui_id(&row).accesskit_id()
    });
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_label(c.name);
        node.set_expanded(open);
        if let Some(row) = reached {
            node.set_active_descendant(row);
        }
        if let Some(why) = c.refused {
            node.set_description(why);
            node.set_invalid(egui::accesskit::Invalid::True);
        }
    });
    // Leaving the field writes what was typed, unless the press that left it is on the field's own
    // chevron or its open menu: then the typing stays a draft and the field takes the keyboard back,
    // so a pick replaces the draft and Escape still brings the written value back.
    // The field gives the keyboard up on the press or on the click, so either edge counts.
    let pressed_in =
        |r: Rect| ui.input(|i| (i.pointer.any_pressed() || i.pointer.any_released()) && i.pointer.interact_pos().is_some_and(|o| r.contains(o)));
    let own = pressed_in(chevron) || (was_open && pressed_in(list));
    if out == ComboOut::Idle && resp.lost_focus() {
        if own {
            ui.memory_mut(|m| m.request_focus(eid));
        } else {
            // Left another way (a click elsewhere, Tab): its menu goes too, so its keys stop.
            out = ComboOut::Commit;
            if cx.panels.menu == Some(c.menu) {
                cx.panels.menu = None;
            }
        }
    }
    let ring = if c.refused.is_some() { Some(p.danger) } else { (resp.has_focus() || cx.panels.menu == Some(c.menu)).then_some(p.focus) };
    if let Some(ink) = ring {
        paint.rect_stroke(field, 6.0, Stroke::new(1.0, ink), StrokeKind::Inside);
    }
    ux::icon_mid(&paint, pos2(field.right() - 16.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    if control_cx(cx, ui, &format!("{}.menu", c.id), "button", chevron, true).on_hover_text(c.pick).accessible_name(c.pick_name).clicked() {
        if cx.panels.menu == Some(c.menu) {
            cx.panels.menu = None;
        } else {
            cx.panels.menu = Some(c.menu);
            cx.panels.highlight = c.current;
            // The field keeps the keyboard, so the keys reach the menu and not the canvas.
            ui.memory_mut(|m| m.request_focus(eid));
        }
    }
    if cx.panels.menu == Some(c.menu)
        && let Some(k) = ux::overlay(ui, widgets::egui_id(&format!("{}.menu.layer", c.id)), list, |ui| combo_menu(cx, ui, p, field, list, c))
    {
        out = ComboOut::Pick(k);
    }
    out
}

/// The editable select's open menu over `r`: its options, the current one ticked, the hint, then
/// Clear; gives the row picked and closes on a pick or a press elsewhere.
fn combo_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, r: Rect, c: &Combo) -> Option<usize> {
    let paint = ui.painter();
    ux::shadow(paint, r, 8.0, p.shadow);
    paint.rect_filled(r, 8.0, p.surface);
    paint.rect_stroke(r, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let n = c.options.len();
    let rows = c.options.iter().copied().enumerate().map(|(i, o)| (i, o.to_string(), 4.0 + i as f32 * 30.0, format!("{}.menu.{i}", c.id)));
    let clear = (n, c.clear.to_string(), 4.0 + n as f32 * 30.0 + 40.0, format!("{}.menu.clear", c.id));
    let mut picked = None;
    for (i, word, top, id) in rows.chain([clear]) {
        let row = Rect::from_min_size(pos2(r.left() + 4.0, r.top() + top), vec2(r.width() - 8.0, 30.0));
        let resp = control_cx(cx, ui, &id, "menu-item", row, true).accessible_name(word.as_str());
        let on = c.current == Some(i);
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_selected(on));
        if on {
            paint.rect_filled(row, 5.0, p.accent_tint);
        } else if resp.hovered() || cx.panels.highlight == Some(i) {
            paint.rect_filled(row, 5.0, p.page);
        }
        if on && cx.panels.highlight == Some(i) {
            paint.rect_stroke(row, 5.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
        }
        ux::text(paint, row.min + vec2(10.0, 7.5), &word, types::SMALL, p.text, Some((row.width() - 40.0).max(0.0)));
        if on {
            ux::icon_in(paint, Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), Vec2::splat(14.0)), &icons::TICK, p.accent);
        }
        if resp.clicked() {
            picked = Some(i);
        }
    }
    ux::text(paint, pos2(r.left() + 12.0, r.top() + 4.0 + n as f32 * 30.0 + 10.0), c.hint, types::CAPTION, p.text_secondary, Some(r.width() - 24.0));
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| r.contains(pos) || anchor.contains(pos)));
    if picked.is_some() || outside {
        cx.panels.menu = None;
    }
    picked
}

/// A menu under `anchor` with `items`; gives the index picked, closing the menu on a pick or a
/// click elsewhere.
pub fn menu_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, items: &[String]) -> Option<usize> {
    menu_frame(cx, ui, p, anchor, id, MenuRows { items, ..MenuRows::default() }, 0.0)
}

/// [`menu_cx`] with a muted note after an item's text where `notes` has one (empty for none), such as
/// the owner that tells two types of one name apart; the note joins the row's accessible name.
/// `note_parts` holds a note's parts when it is a path of nested elements: too long for its row, it
/// folds from its front (`… › Orders › EU`) and the row's tooltip says it whole.
pub fn menu_noted_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    anchor: Rect,
    id: &str,
    items: &[String],
    notes: &[String],
    note_parts: &[Vec<String>],
) -> Option<usize> {
    let width = noted_width(ui, p, items, notes);
    menu_frame(cx, ui, p, anchor, id, MenuRows { items, notes, note_parts, ..MenuRows::default() }, width)
}

/// [`menu_cx`] of paths of nested elements, each given by its names from the top (`paths`): as wide
/// as the longest needs, inside the window; a path still too long folds from its front, so the
/// names at its end, the ones that tell it apart, show (`… › Orders › EU`), and its row's tooltip
/// says it whole. Each row is of the element `of` names, and stays that one's while the menu is
/// open, whatever its path is by then and whichever other element comes to that path.
#[allow(clippy::too_many_arguments, reason = "a menu is drawn under its field with its id, its rows and what they are of")]
pub fn menu_paths_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, paths: &[Vec<String>], of: &[Uuid]) -> Option<usize> {
    let items: Vec<String> = paths.iter().map(|parts| parts.join(PATH_SEP)).collect();
    let ids: Vec<String> = of.iter().map(Uuid::to_string).collect();
    let width = widest(ui, p, items.iter());
    menu_frame(cx, ui, p, anchor, id, MenuRows { items: &items, item_parts: paths, ids: &ids, ..MenuRows::default() }, width)
}

/// How wide a menu is to show each of `texts` whole on a row of its own; only the first 256 are
/// measured, and a row longer than them is cut.
pub fn widest<T: AsRef<str>>(ui: &egui::Ui, p: &Palette, texts: impl Iterator<Item = T>) -> f32 {
    let measure = |t: T| 8.0 + 10.0 + ux::galley(ui.painter(), t.as_ref(), types::SMALL, p.text, None).size().x + 10.0;
    texts.take(MAX_MEASURED).map(measure).fold(0.0, f32::max)
}

/// The rows a filter leaves of a menu that is typed into ([`menu_filtered_cx`],
/// [`MenuFilter`](crate::menu_filter::MenuFilter)).
#[derive(Default)]
pub struct Filtered<'a> {
    /// The line over the rows, muted until something is `typed`: the filter, or that typing filters.
    /// Empty for no line.
    pub line: &'a str,
    pub typed: bool,
    /// The rows, each with its muted note and the note's parts, as [`menu_noted_cx`] has them, and
    /// its key in its automation id, `{id}.{key}`, its place where it has none.
    pub items: &'a [String],
    pub notes: &'a [String],
    pub note_parts: &'a [Vec<String>],
    pub keys: &'a [&'a str],
    /// What each row is of, by an id that stays its own whatever the row says and wherever it stands, for
    /// rows that change while the menu is open: the row reached and a press held stay with it then. None
    /// for rows known by their key, else by their text and note. Automation goes by the key or the place
    /// all the same.
    pub ids: &'a [String],
    /// Each row's icon, and its parts where it is a path of nested elements, as [`menu_paths_cx`] has
    /// them; none for rows of plain text. With `notes_kept` a row's note stands whole at its end, and
    /// the row's text folds before it.
    pub icons: &'a [&'static ux::Icon],
    pub item_parts: &'a [Vec<String>],
    pub notes_kept: bool,
    /// The row of what is picked already, ticked.
    pub current: Option<usize>,
    /// The width that shows every row whole, those the filter leaves out among them ([`widest`]), so
    /// the menu keeps its width as it is typed into.
    pub widest: f32,
    /// What is said in place of the rows while there are none.
    pub none: &'a str,
}

/// [`menu_noted_cx`] of the rows a filter leaves, under the line that says the filter, automation id
/// `{id}.filter`; with no row, what `menu` says in their place, `{id}.none`. The rows scroll under
/// the line.
pub fn menu_filtered_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, menu: &Filtered<'_>) -> Option<usize> {
    filtered(cx, ui, p, anchor, id, menu, false).0
}

/// [`menu_filtered_cx`] for a select of a dialog that keeps itself whether its menu is open: what the
/// menu did, for the dialog to close it. The row the keys reached is the select's active one to a
/// screen reader, and Enter picks it also once the wheel took it out of sight; the select, whose id is
/// `id`, is drawn before.
pub fn menu_held_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, menu: &Filtered<'_>) -> Headed {
    let (picked, card) = filtered(cx, ui, p, anchor, id, menu, true);
    if let Some(row) = menu_active(cx.panels, id) {
        ui.ctx().accesskit_node_builder(widgets::egui_id(id), |node| node.set_active_descendant(row.accesskit_id()));
    }
    menu_did(ui, picked, false, &[anchor, card])
}

/// The toolkit's id of the row the keys reached in the open menu `id`, as drawn this frame: what the control
/// the menu hangs from says is its active row. None while that row is out of sight, as a screen reader would
/// be sent to a row that is not there.
pub fn menu_active(panels: &State, id: &str) -> Option<egui::Id> {
    panels.menu_reached_rows.as_ref().filter(|reached| reached.menu == id)?.drawn
}

/// Has the open menu `id` drawn anew, as it opens or its rows are others: with the row at `reached`
/// reached and in sight, or none and from its first row.
pub fn menu_reach(panels: &mut State, id: &str, reached: Option<usize>) {
    panels.menu_reached = reached.map(|i| (id.to_string(), i));
    (panels.menu_reached_rows, panels.menu_scroll) = (None, None);
}

fn filtered(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, menu: &Filtered<'_>, unseen: bool) -> (Option<usize>, Rect) {
    let width = menu_width(ui, anchor, menu.widest + TICK);
    let head = if menu.line.is_empty() { 0.0 } else { FILTER_LINE };
    let none = (menu.items.is_empty() && !menu.none.is_empty())
        .then(|| ux::galley_rows(ui.painter(), menu.none, types::SMALL, p.text_muted, Some((width - 28.0).max(0.0)), 4));
    let body = none.as_ref().map_or(menu.items.len() as f32 * MENU_ROW, |g| g.size().y + 12.0);
    let m = menu_rect(ui, anchor, vec2(width, head + 8.0 + body), head + 8.0 + none.as_ref().map_or(MENU_ROW, |_| body));
    let rows = MenuRows {
        items: menu.items,
        notes: menu.notes,
        notes_at: if menu.notes_kept { NotesAt::EndKept } else { NotesAt::Text },
        icons: menu.icons,
        item_parts: menu.item_parts,
        note_parts: menu.note_parts,
        keys: menu.keys,
        ids: menu.ids,
        current: menu.current,
        unseen,
        ..MenuRows::default()
    };
    let picked = ux::overlay(ui, widgets::egui_id(&format!("{id}.layer")), m, |ui| {
        let paint = ui.painter().clone();
        menu_card(&paint, p, m);
        let under = Rect::from_min_max(pos2(m.left(), m.top() + head), m.max);
        if head > 0.0 {
            let line = Rect::from_min_max(m.min, pos2(m.right(), under.top()));
            let ink = if menu.typed { p.text_secondary } else { p.text_muted };
            let shown =
                ux::text_mid(&paint, line.left() + 14.0, line.center().y + 3.0, menu.line, types::CAPTION, ink, Some((width - 28.0).max(0.0)));
            input_method_at(ui, line, if menu.typed { shown.right() } else { shown.left() });
            widgets::record_visible(ui, cx.registry, &format!("{id}.filter"), "label", line);
            let _ = ui.interact(line, widgets::egui_id(&format!("{id}.filter")), Sense::hover()).accessible_name(menu.line);
        }
        if let Some(g) = none {
            paint.galley(under.min + vec2(14.0, 10.0), g, p.text_muted.into());
            widgets::announce(ui, cx.registry, &format!("{id}.none"), under, menu.none);
        }
        menu_body(cx, ui, p, &[anchor, m], under, id, rows)
    });
    (picked, m)
}

/// Where a menu row's note stands: after its text, or at the row's end, with the room the text leaves
/// or, kept, with its own, before which the text folds.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum NotesAt {
    #[default]
    Text,
    End,
    EndKept,
}

/// What a menu's rows show: each item, after its icon where `icons` has one, its muted note (empty for
/// none), where `notes_at` says, and, where the item or the note is a path of nested elements,
/// its parts, which fold from the front when the row is too narrow; each row's key in its
/// automation id, `{menu}.{key}`, where `keys` has one, else its place, `{menu}.{n}`; what each row is
/// of, where `ids` says it ([`Filtered::ids`]); the row that is picked already, `current`, ticked, if
/// one is; whether the rows are `off`, shown muted and picked by nothing; and whether Enter picks the
/// row reached also `unseen`, once the wheel took it out of sight.
#[derive(Clone, Copy, Default)]
struct MenuRows<'a> {
    items: &'a [String],
    icons: &'a [&'static ux::Icon],
    notes: &'a [String],
    notes_at: NotesAt,
    item_parts: &'a [Vec<String>],
    note_parts: &'a [Vec<String>],
    marks: &'a [Option<String>],
    keys: &'a [&'a str],
    ids: &'a [String],
    current: Option<usize>,
    off: bool,
    unseen: bool,
}

/// The open menu of `anchor`, at least `wanted` wide where the window has room ([`menu_width`]), under
/// the anchor or above it ([`menu_rect`]). Its rows scroll when they do not all fit there.
fn menu_frame(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, id: &str, rows: MenuRows<'_>, wanted: f32) -> Option<usize> {
    let r = menu_rect(ui, anchor, vec2(menu_width(ui, anchor, wanted), 8.0 + rows.items.len() as f32 * MENU_ROW), 8.0 + MENU_ROW);
    ux::overlay(ui, crate::widgets::egui_id(&format!("{id}.layer")), r, |ui| {
        menu_card(ui.painter(), p, r);
        menu_body(cx, ui, p, &[anchor, r], r, id, rows)
    })
}

fn menu_width(ui: &egui::Ui, anchor: Rect, wanted: f32) -> f32 {
    wanted.max(anchor.width()).min((ui.ctx().content_rect().width() - 16.0).max(anchor.width()))
}

/// Where a menu of `size` goes: under `anchor` where it fits, else above it, else on the side with
/// more room, as tall as that has room for and `least` at least.
fn menu_rect(ui: &egui::Ui, anchor: Rect, size: Vec2, least: f32) -> Rect {
    let window = ui.ctx().content_rect();
    let (below, above) = (window.bottom() - 8.0 - (anchor.bottom() + 4.0), anchor.top() - 4.0 - (window.top() + 8.0));
    let left = anchor.left().min(window.right() - 8.0 - size.x).max(window.left() + 8.0);
    if size.y <= below.max(0.0) || (size.y > above && below >= above) {
        Rect::from_min_size(pos2(left, anchor.bottom() + 4.0), vec2(size.x, size.y.min(below.max(least))))
    } else {
        let height = size.y.min(above.max(least));
        Rect::from_min_size(pos2(left, anchor.top() - 4.0 - height), vec2(size.x, height))
    }
}

/// A menu's card: its shadow, its surface and its border over `r`.
fn menu_card(paint: &egui::Painter, p: &Palette, r: Rect) {
    ux::shadow(paint, r, 8.0, p.shadow);
    paint.rect_filled(r, 8.0, p.surface);
    paint.rect_stroke(r, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
}

/// The heading of a menu opened at a point ([`menu_headed_cx`]): its title, and under it a line
/// naming a path, `line` with the path's `parts` in its `{path}`, automation id `line_id`, and a
/// `note` under that, if any; the `refusal` that turns its rows off, said under them, if any; and
/// Cancel's name, `cancel`, where the menu offers Cancel at its foot.
pub struct MenuHead<'a> {
    pub title: &'a str,
    pub line: &'a str,
    pub line_id: &'a str,
    pub parts: &'a [String],
    pub note: Option<&'a str>,
    pub refusal: Option<&'a str>,
    pub cancel: Option<&'a str>,
}

/// What a row of a menu opened at a point shows besides its text ([`menu_headed_cx`]): the path of
/// what it is of, after its text and folded from its front where it is too long, and a mark at the
/// row's end, such as that its diagram is already open; both join its accessible name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowDetail {
    pub path: Vec<String>,
    pub mark: Option<String>,
}

/// What an open menu did this frame, for a caller that keeps itself whether it is open
/// ([`menu_headed_cx`], [`menu_held_cx`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Headed {
    /// Still open.
    Open,
    /// The row at this place picked, by a click or by Enter on the row the arrows reached.
    Picked(usize),
    /// Closed with nothing picked: by Escape or Cancel, or by a press outside it (`outside`).
    Closed { outside: bool },
}

/// The menu `id` with its top-left corner at `at`, moved inside `bounds` where it would cross them,
/// as wide as the design's (380) where `bounds` has room, and never taller: its heading, `head` (a
/// title, then the line naming a path, folded from its front so the path's last names show, the
/// whole line its tooltip and accessible name, then its note, automation id `{id}.note`), over its
/// rows, `items`, each with its automation id `{id}.{key}` of `keys` and what `details` gives it, a
/// path at its end, which folds from its front, and a mark after that, and which scroll where
/// `bounds` is short.
/// Where `bounds` has no room for the heading and a row, it shows its rows alone, the card naming
/// the title and the whole line to a screen reader. Its rows are [`menu_cx`]'s and walked by the
/// same keys: the arrows reach a row, Enter or a click picks it; a release whose press began
/// elsewhere picks nothing. With a refusal in `head`, its rows are off, muted and picked by nothing,
/// and the refusal is said under them on the danger's tint with its icon, automation id
/// `{id}.refusal` (with the rows alone, it joins what the card says). Cancel, where `head` names it,
/// is an icon at the card's foot, automation id `{id}.cancel`. Escape, Cancel or a press outside it
/// closes it, which it says, with where its card was drawn.
#[allow(clippy::too_many_arguments, reason = "a menu is drawn at its point, inside its bounds, for its heading and rows")]
pub fn menu_headed_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    bounds: Rect,
    at: Pos2,
    id: &str,
    head: &MenuHead<'_>,
    items: &[String],
    keys: &[&str],
    details: &[RowDetail],
) -> (Headed, Rect) {
    let width = 380.0_f32.min((bounds.width() - 16.0).max(0.0));
    // The note goes 8 under the line, the rows 13 under it.
    let note = head.note.map(|n| ux::galley_rows(ui.painter(), n, types::SMALL, p.text_secondary, Some((width - 32.0).max(0.0)), 3));
    let head_height = note.as_ref().map_or(72.0, |g| 67.0 + g.size().y + 13.0);
    // A refusal's box goes 11 under the rows, 16 above the card's foot, its text inset 8 and 32;
    // Cancel 8 under them, 12 above the foot.
    let refusal = head.refusal.map(|why| ux::galley_rows(ui.painter(), why, types::SMALL, p.text, Some((width - 74.0).max(0.0)), 6));
    let refusal_height = refusal.as_ref().map_or(0.0, |g| 11.0 + g.size().y + 16.0 + 16.0);
    let below = refusal_height + if head.cancel.is_some() { 8.0 + FIELD + 12.0 } else { 0.0 };
    // Never taller than `bounds` has room for: a short canvas scrolls its rows.
    let height = (head_height + 8.0 + items.len() as f32 * MENU_ROW + below).min((bounds.height() - 16.0).max(0.0));
    let x = at.x.min(bounds.right() - 8.0 - width).max(bounds.left() + 8.0);
    let y = at.y.min(bounds.bottom() - 8.0 - height).max(bounds.top() + 8.0);
    let m = Rect::from_min_size(pos2(x, y), vec2(width, height));
    // Too short for its heading and a row, it shows its rows alone, so every choice stays in
    // reach, and the card says the heading to a screen reader.
    let headed = height >= head_height + 8.0 + MENU_ROW + below;
    let paths: Vec<Vec<String>> = details.iter().map(|d| d.path.clone()).collect();
    let notes: Vec<String> = paths.iter().map(|parts| parts.join(PATH_SEP)).collect();
    let marks: Vec<Option<String>> = details.iter().map(|d| d.mark.clone()).collect();
    let rows = MenuRows {
        items,
        notes: &notes,
        notes_at: NotesAt::End,
        note_parts: &paths,
        marks: &marks,
        keys,
        off: head.refusal.is_some(),
        ..MenuRows::default()
    };
    let mut cancelled = false;
    let picked = ux::overlay(ui, crate::widgets::egui_id(&format!("{id}.layer")), m, |ui| {
        let paint = ui.painter().clone();
        menu_card(&paint, p, m);
        let said = |path: &str| fmt(head.line, &[("path", path)]);
        let whole = said(&head.parts.join(PATH_SEP));
        if !headed {
            let mut both = fmt(&tr("{name} · {where}"), &[("name", head.title), ("where", &whole)]);
            if let Some(why) = head.refusal {
                both = fmt(&tr("{name} · {where}"), &[("name", &both), ("where", why)]);
            }
            widgets::name_text(ui.interact(m, widgets::egui_id(head.line_id), Sense::hover()), &both);
            return menu_body(cx, ui, p, &[m], m, id, rows);
        }
        let room = (width - 32.0).max(0.0);
        ux::text(&paint, m.min + vec2(16.0, 16.0), head.title, types::BODY, p.text, Some(room));
        let fits = |t: &str| ux::galley(&paint, &said(t), types::SMALL, p.text, None).size().x <= room;
        let (shown, _) = ux::cut_front(head.parts, PATH_SEP, fits);
        let line = ux::text(&paint, m.min + vec2(16.0, 43.0), &said(&shown), types::SMALL, p.text, Some(room));
        widgets::record_visible(ui, cx.registry, head.line_id, "label", line);
        let _ = ui.interact(line, widgets::egui_id(head.line_id), Sense::hover()).accessible_name(whole.as_str()).on_hover_text(whole);
        if let (Some(g), Some(said)) = (note, head.note) {
            let at = m.min + vec2(16.0, 67.0);
            let area = Rect::from_min_size(at, g.size());
            paint.galley(at, g, p.text_secondary.into());
            widgets::record_visible(ui, cx.registry, &format!("{id}.note"), "text", area);
            let _ = ui.interact(area, widgets::egui_id(&format!("{id}.note")), Sense::hover()).accessible_name(said);
        }
        if let Some(words) = head.cancel {
            let b = Rect::from_min_size(pos2(m.right() - 16.0 - FIELD, m.bottom() - 12.0 - FIELD), Vec2::splat(FIELD));
            let resp = control_cx(cx, ui, &format!("{id}.cancel"), "button", b, true).accessible_name(words).on_hover_text(words);
            paint.rect_filled(b, 6.0, if resp.hovered() { p.page } else { p.surface });
            paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
            ux::icon_in(&paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), &icons::CLOSE, p.text_secondary);
            focus_ring(&paint, p, b, 6.0, &resp);
            cancelled = resp.clicked();
        }
        let foot = m.bottom() - below;
        if let (Some(g), Some(why)) = (refusal, head.refusal) {
            let card = Rect::from_min_size(pos2(m.left() + 16.0, foot + 11.0), vec2(width - 32.0, g.size().y + 16.0));
            paint.rect_filled(card, 6.0, p.danger_tint);
            ux::icon_in(&paint, Rect::from_min_size(card.min + vec2(10.0, 9.0), Vec2::splat(14.0)), &icons::WARNING, p.danger);
            paint.galley(card.min + vec2(32.0, 8.0), g, p.text.into());
            widgets::record_visible(ui, cx.registry, &format!("{id}.refusal"), "text", card);
            let _ = ui.interact(card, widgets::egui_id(&format!("{id}.refusal")), Sense::hover()).accessible_name(why);
        }
        menu_body(cx, ui, p, &[m], Rect::from_min_max(pos2(m.left(), m.top() + head_height), pos2(m.right(), foot)), id, rows)
    });
    // Cancel ends the rows' reach as Escape does, so the menu opens anew with none.
    if cancelled {
        (cx.panels.menu_reached, cx.panels.menu_reached_rows, cx.panels.menu_unsure) = (None, None, None);
    }
    (menu_did(ui, picked, cancelled, &[m]), m)
}

/// What the open menu did, of which `picked` was picked: a press outside every one of `inside` and
/// Escape close it, as they end its rows ([`menu_body`]), and so does its Cancel, when it is
/// `cancelled`.
fn menu_did(ui: &egui::Ui, picked: Option<usize>, cancelled: bool, inside: &[Rect]) -> Headed {
    let outside = pressed_outside(ui, inside);
    match picked {
        Some(i) => Headed::Picked(i),
        None if cancelled || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) => Headed::Closed { outside },
        None => Headed::Open,
    }
}

/// Whether the pointer was pressed outside every one of `inside`.
fn pressed_outside(ui: &egui::Ui, inside: &[Rect]) -> bool {
    ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| inside.iter().any(|r| r.contains(pos))))
}

/// A menu row's height.
const MENU_ROW: f32 = 30.0;
/// The height of the line over a menu's rows that says its filter ([`menu_filtered_cx`]).
const FILTER_LINE: f32 = 24.0;
/// The room the tick of the row picked already takes at its end.
const TICK: f32 = 22.0;
/// The room a row's icon takes before its text.
const ROW_ICON: f32 = 24.0;

/// How far the open menu `id` is scrolled: as `panels` keeps it, nothing for another menu's, moved
/// by the wheel while the pointer is over its frame `r`. The caller keeps it within the menu's rows.
pub fn menu_offset(panels: &State, ui: &egui::Ui, id: &str, r: Rect) -> f32 {
    let kept = panels.menu_scroll.as_ref().filter(|(of, _)| of == id).map_or(0.0, |(_, o)| *o);
    let over = ui.input(|i| i.pointer.hover_pos().is_some_and(|at| r.contains(at)));
    if over { kept - ui.input(|i| i.smooth_scroll_delta.y) } else { kept }
}

/// A menu's `offset` moved only as far as it takes to bring its row from `top` to `bottom`, in
/// the menu's own height from its top edge, into its frame `height` tall, inside the frame's
/// `inset` at each end.
pub fn menu_into_sight(offset: f32, height: f32, inset: f32, (top, bottom): (f32, f32)) -> f32 {
    if top < offset + inset {
        top - inset
    } else if bottom > offset + height - inset {
        bottom - height + inset
    } else {
        offset
    }
}

/// How long, in seconds, a click on a twin row picks nothing after the menu's rows changed.
const TWIN_HOLD: f64 = 0.5;
/// The most noted rows a menu measures for its width: a note marks a name several types share,
/// which few do, and the rest fit or are cut as any row is.
const MAX_NOTED: usize = 64;
/// The most rows [`widest`] measures.
const MAX_MEASURED: usize = 256;

/// How wide a menu is to show its noted rows whole, each item, a gap and its muted note inside the
/// row's insets; nothing without a note. Only the first [`MAX_NOTED`] noted rows are measured.
fn noted_width(ui: &egui::Ui, p: &Palette, items: &[String], notes: &[String]) -> f32 {
    let paint = ui.painter();
    let measure = |t: &str| ux::galley(paint, t, types::SMALL, p.text, None).size().x;
    items
        .iter()
        .zip(notes)
        .filter(|(_, n)| !n.is_empty())
        .take(MAX_NOTED)
        .map(|(item, note)| 8.0 + 10.0 + measure(item) + 6.0 + measure(note) + 10.0)
        .fold(0.0, f32::max)
}

/// The open menu's rows inside `r`, on the card its caller drew ([`menu_card`]): those in sight
/// laid out, each with its note muted after its text where `notes` has one; the wheel and the
/// arrow keys scroll, Enter or a click picks, Escape or a press outside every one of `inside`
/// closes.
fn menu_body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, inside: &[Rect], r: Rect, id: &str, rows_of: MenuRows<'_>) -> Option<usize> {
    let MenuRows { items, icons, notes, notes_at, item_parts, note_parts, marks, keys, ids, current, off, unseen } = rows_of;
    let paint = ui.painter();
    // Its rows scroll with the wheel over it, as far as the last.
    let most = (8.0 + items.len() as f32 * MENU_ROW - r.height()).max(0.0);
    let mut offset = menu_offset(cx.panels, ui, id, r);
    // The arrow keys reach a row, scrolled into sight; Enter picks it. The row is kept by its text
    // and note too: rows that come or go before it (Open, while a folder pick waits) move the reach
    // with it, never onto another row, and a row gone, or there twice, is reached no more (AR-749). A
    // row with a key of its own is kept by that instead (AR-963), and one that says what it is of by
    // that before all, whatever it reads and is called to automation (AR-992).
    let key_of = |i: usize| match ids.get(i).map(String::as_str).or_else(|| keys.get(i).copied()) {
        Some(key) => Some((key, "")),
        None => items.get(i).map(|text| (text.as_str(), notes.get(i).map_or("", String::as_str))),
    };
    /// What a row is known by as kept, borrowed.
    fn as_key(k: &(String, String)) -> (&str, &str) {
        (k.0.as_str(), k.1.as_str())
    }
    let drawn = cx.panels.menu_reached_rows.clone().filter(|d| d.menu == id);
    let mut reached = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == id).map(|(_, i)| *i);
    // When the rows change, a reach whose text and note more than one row shares, before or after,
    // is dropped: a twin come in may stand where it was. Unchanged rows keep it, twins and all.
    let fingerprint = egui::Id::unique((id, items, notes, keys, ids)).value();
    let before = cx.panels.menu_ordinals.as_ref().filter(|o| o.menu == id && o.rows != fingerprint);
    if let (Some(before), Some(d)) = (before, &drawn) {
        let twin_before = before.twins.iter().any(|twin| as_key(twin) == as_key(&d.row));
        let twin_now = (0..items.len()).filter(|k| key_of(*k) == Some(as_key(&d.row))).nth(1).is_some();
        if twin_before || twin_now {
            reached = None;
        }
    }
    // A row scrolled into sight: the menu's offset moved only as far as it takes.
    let into_sight =
        |row: usize, offset: f32| menu_into_sight(offset, r.height(), 4.0, (4.0 + row as f32 * MENU_ROW, 4.0 + (row + 1) as f32 * MENU_ROW));
    if let Some(d) = &drawn
        && reached.is_some_and(|i| key_of(i) != Some(as_key(&d.row)))
    {
        let mut same = (0..items.len()).filter(|k| key_of(*k) == Some(as_key(&d.row)));
        reached = match (same.next(), same.next()) {
            (Some(i), None) => Some(i),
            _ => None,
        };
        // Moved by rows that came or went before it, it is kept in sight.
        if let Some(i) = reached {
            offset = into_sight(i, offset);
        }
    }
    if let Some(i) = reached.filter(|_| drawn.is_none()) {
        offset = into_sight(i, offset);
    }
    let from = reached;
    let (down, up, enter) = ui.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            reached.is_some() && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    if !items.is_empty() && (down || up) {
        let next = match reached {
            None => 0,
            Some(i) if down => (i + 1).min(items.len() - 1),
            Some(i) => i.saturating_sub(1),
        };
        reached = Some(next);
        offset = into_sight(next, offset);
    }
    // An arrow with Enter in its frame picks the row it moved to only if that row was drawn there
    // beside the row in sight: one that came with a change of the rows this frame is drawn first.
    let enter = enter
        && match (from, reached, &drawn) {
            (Some(from), Some(to), Some(d)) if to != from => (if to < from { &d.above } else { &d.below }).as_ref().map(as_key) == key_of(to),
            _ => true,
        };
    let owned = |(text, note): (&str, &str)| (text.to_string(), note.to_string());
    cx.panels.menu_reached = reached.map(|i| (id.to_string(), i));
    cx.panels.menu_reached_rows = reached.and_then(|i| {
        let (above, below) = (i.checked_sub(1).and_then(key_of).map(owned), i.checked_add(1).and_then(key_of).map(owned));
        Some(ReachedRows { menu: id.to_string(), row: owned(key_of(i)?), above, below, drawn: None })
    });
    let offset = offset.clamp(0.0, most);
    cx.panels.menu_scroll = Some((id.to_string(), offset));
    let rows = r.shrink2(vec2(0.0, 4.0));
    let paint = paint.with_clip_rect(rows);
    // Only the rows in sight are laid out, however many the menu holds.
    let first = ((offset / MENU_ROW).floor().max(0.0) as usize).min(items.len());
    let in_sight = ((r.height() / MENU_ROW).ceil().max(0.0) as usize).saturating_add(1);
    // Rows of one text and note (two template parameters `T`, say) are told apart by their order
    // in the whole menu, numbered once for each set of rows: never by the rows in sight, which
    // scrolling changes (AR-749).
    // For a moment after the rows change, a click or Enter on a row whose text and note another
    // row shares, before or after, runs nothing: it may have been meant for a twin that just went,
    // by a screen reader still reading the rows before, and the menu stays for a click on what now
    // shows. A press held over the change is released on such a row for nothing too.
    let (now, held, released) = ui.input(|i| (i.time, i.pointer.primary_down(), i.pointer.primary_released()));
    let kept = cx.panels.menu_unsure.take().filter(|(of, _, until)| of == id && (held || released || now < *until));
    let mut until = kept.as_ref().map_or(now, |(.., until)| *until);
    let mut unsure: Vec<(String, String)> = kept.map(|(_, twins, _)| twins).unwrap_or_default();
    if cx.panels.menu_ordinals.as_ref().is_none_or(|o| o.menu != id || o.rows != fingerprint) {
        let mut nth_of: std::collections::HashMap<(&str, &str), usize> = std::collections::HashMap::new();
        let nth = (0..items.len())
            .filter_map(key_of)
            .map(|key| {
                let seen = nth_of.entry(key).or_insert(0);
                *seen += 1;
                *seen - 1
            })
            .collect::<Vec<_>>();
        let twins: Vec<(String, String)> =
            nth_of.into_iter().filter(|(_, n)| *n > 1).map(|((text, note), _)| (text.to_string(), note.to_string())).collect();
        if let Some(before) = cx.panels.menu_ordinals.take().filter(|o| o.menu == id) {
            unsure.extend(before.twins.into_iter().chain(twins.iter().cloned()));
            until = now + TWIN_HOLD;
        }
        cx.panels.menu_ordinals = Some(MenuOrdinals { menu: id.to_string(), rows: fingerprint, nth, twins });
    }
    if !unsure.is_empty() && (held || now < until) {
        cx.panels.menu_unsure = Some((id.to_string(), unsure.clone(), until));
    }
    let sure = |key: (&str, &str)| !unsure.iter().any(|twin| as_key(twin) == key);
    let mut picked = reached.filter(|i| unseen && enter && !off && key_of(*i).is_some_and(sure));
    let shown = first..first.saturating_add(in_sight).min(items.len());
    let nths = cx.panels.menu_ordinals.as_ref().and_then(|o| o.nth.get(shown)).map(<[usize]>::to_vec).unwrap_or_default();
    for (i, item) in items.iter().enumerate().skip(first).take(in_sight) {
        let key = key_of(i).unwrap_or((item.as_str(), ""));
        let nth = nths.get(i.saturating_sub(first)).copied().unwrap_or(0);
        let row = Rect::from_min_size(pos2(r.left() + 4.0, r.top() + 4.0 + i as f32 * MENU_ROW - offset), vec2(r.width() - 8.0, MENU_ROW));
        // A row only touching the rows in sight, as the one beside a row scrolled to the edge does,
        // shows nothing and is neither drawn nor said.
        if rows.intersect(row).height() <= 0.0 {
            continue;
        }
        let note = notes.get(i).filter(|n| !n.is_empty());
        // Automation finds the row by its key or its place; the toolkit knows it by what it is of, its
        // key or its text, so a press, a release or a screen reader's click meant for a row that moved or
        // went (Open, as a folder pick ends or starts) never lands on the row now in its place (AR-749).
        let place = keys.get(i).map_or_else(|| i.to_string(), |k| (*k).to_string());
        widgets::record_visible(ui, cx.registry, &format!("{id}.{place}"), "menu-item", row.intersect(rows));
        // A row that is off is muted, said off and picked by nothing.
        let resp = ui.interact(row.intersect(rows), menu_row_id(id, key, nth), if off { egui::Sense::hover() } else { egui::Sense::click() });
        let resp = if off { resp } else { resp.on_hover_cursor(egui::CursorIcon::PointingHand) };
        let mark = marks.get(i).and_then(Option::as_ref);
        let said = note.into_iter().chain(mark).fold(item.clone(), |said, more| fmt(&tr("{name} · {where}"), &[("name", &said), ("where", more)]));
        let resp = widgets::name_control(resp, &said, off.then_some(""));
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_role(egui::accesskit::Role::MenuItem));
        if let Some(rows) = cx.panels.menu_reached_rows.as_mut().filter(|_| reached == Some(i)) {
            rows.drawn = Some(resp.id);
        }
        let ticked = current == Some(i);
        if !off && (resp.hovered() || reached == Some(i)) {
            paint.rect_filled(row, 5.0, p.page);
        }
        if ticked {
            ui.ctx().accesskit_node_builder(resp.id, |node| node.set_selected(true));
            ux::icon_mid(&paint, pos2(row.right() - 16.0, row.center().y), &icons::TICK, p.accent);
        }
        // A mark stands at the row's end, as a chooser's row says what choosing it does
        // (`relationship_reuse`), and the text and note have the rest.
        let ink = if off { p.text_muted } else { p.accent };
        let mark = mark.map(|m| ux::galley(&paint, m, types::SMALL_STRONG, ink, Some((row.width() - 20.0).max(0.0) / 2.0)));
        let taken = mark.as_ref().map_or(0.0, |g| g.size().x + 12.0) + if ticked { TICK } else { 0.0 };
        let icon = icons.get(i);
        if let Some(icon) = icon {
            ux::icon_mid(&paint, pos2(row.left() + 18.0, row.center().y), icon, p.text_secondary);
        }
        let text_at = row.left() + 10.0 + icon.map_or(0.0, |_| ROW_ICON);
        let whole = (row.right() - 10.0 - taken - text_at).max(0.0);
        // A note that is kept has its room before the text has its own.
        let kept = note.filter(|_| notes_at == NotesAt::EndKept).map(|n| ux::galley(&paint, n, types::SMALL, p.text_muted, Some(whole / 2.0)));
        let room = kept.as_ref().map_or(whole, |g| (whole - g.size().x - 12.0).max(0.0));
        if let Some(g) = mark {
            paint.galley(pos2(row.right() - 10.0 - g.size().x, row.center().y - g.size().y / 2.0), g, ink.into());
        }
        // A path too long for its room folds from its front, its end, the names that tell it
        // apart, kept; the row's tooltip says it whole.
        let fits = |t: &str, width: f32| ux::galley(&paint, t, types::SMALL, p.text, None).size().x <= width;
        let mut folded = false;
        let shown = match item_parts.get(i).filter(|parts| !parts.is_empty()) {
            Some(parts) => {
                let (shown, cut) = ux::cut_front(parts, PATH_SEP, |t| fits(t, room));
                folded |= cut;
                shown
            }
            None => item.clone(),
        };
        let drawn = ux::text(&paint, pos2(text_at, row.top() + 7.5), &shown, types::SMALL, if off { p.text_muted } else { p.text }, Some(room));
        if let Some(g) = kept {
            paint.galley(pos2(text_at + whole - g.size().x, row.top() + 7.5), g, p.text_muted.into());
        } else if let Some(n) = note {
            let left = drawn.right() + 6.0;
            let rest = (text_at + room - left).max(0.0);
            let n = match note_parts.get(i).filter(|parts| !parts.is_empty()) {
                Some(parts) => {
                    let (shown, cut) = ux::cut_front(parts, PATH_SEP, |t| fits(t, rest));
                    folded |= cut;
                    shown
                }
                None => n.clone(),
            };
            // A headed menu's path stands at the row's end, before its mark (FigCraft E12).
            let width = ux::galley(&paint, &n, types::SMALL, p.text_muted, Some(rest)).size().x;
            let at = if notes_at == NotesAt::End { (text_at + room - width).max(left) } else { left };
            ux::text(&paint, pos2(at, row.top() + 7.5), &n, types::SMALL, p.text_muted, Some(rest));
        }
        let resp = if folded {
            let whole = match note {
                Some(n) => fmt(&tr("{name} · {where}"), &[("name", item), ("where", n)]),
                None => item.clone(),
            };
            resp.on_hover_text(whole)
        } else {
            resp
        };
        if (resp.clicked() || (!off && enter && reached == Some(i))) && sure(key) {
            picked = Some(i);
        }
    }
    if picked.is_some() || pressed_outside(ui, inside) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        cx.panels.close_menu();
    }
    picked
}

/// The toolkit's id for the menu `id`'s row of `key`, its text and note (empty for none) or the key or id
/// of its own it was given and no note, the `nth` of the menu's rows with that key: never its place among
/// rows that can come and go.
pub fn menu_row_id(id: &str, key: (&str, &str), nth: usize) -> egui::Id {
    widgets::egui_id(id).with(("row", key, nth))
}

/// A control's hit area, recorded for automation. A control whose screen is not built yet says so
/// on hover and its click is never taken.
pub fn control_cx(cx: &mut Ctx, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool) -> egui::Response {
    widgets::record_visible(ui, cx.registry, id, kind, rect);
    let resp = ui.interact(rect, widgets::egui_id(id), if live { egui::Sense::click() } else { egui::Sense::hover() });
    if live { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp.on_hover_text(off_words_cx(&cx.cx_ref())) }
}

/// [`control_cx`] under the accessible name `name`; one that is off says so to a screen reader, in the
/// words its hover shows.
pub fn named_control_cx(cx: &mut Ctx, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool, name: &str) -> egui::Response {
    let resp = control_cx(cx, ui, id, kind, rect, live);
    let off = (!live).then(|| off_words_cx(&cx.cx_ref()));
    widgets::name_control(resp, name, off.as_deref())
}

/// What a control that is off says.
pub fn off_words_cx(cx: &CtxRef) -> String {
    if cx.looking_only { tr("Read only while viewing a version") } else { tr("Not available yet") }
}

/// A check box with its label; a click flips `on`.
pub fn check_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, label: &str, on: &mut bool) -> f32 {
    check_mixed_cx(cx, ui, p, at, id, label, on, false)
}

/// [`check_cx`] for what holds of some of what it is about and not of the rest while `mixed`: a dash
/// then in place of the tick, and a click ticks it.
#[allow(clippy::too_many_arguments, reason = "a check is drawn at its place, under its id, with its label and its state")]
pub fn check_mixed_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, label: &str, on: &mut bool, mixed: bool) -> f32 {
    let paint = ui.painter();
    let b = Rect::from_min_size(at, Vec2::splat(16.0));
    let filled = *on || mixed;
    paint.rect_filled(b, 4.0, if filled { p.accent_fill } else { p.surface });
    paint.rect_stroke(b, 4.0, Stroke::new(1.0, if filled { p.accent_fill } else { p.border }), StrokeKind::Inside);
    if mixed {
        ux::icon_in(paint, b.shrink(4.0), &icons::MINUS, p.on_accent);
    } else if *on {
        ux::icon_in(paint, b.shrink(3.0), &icons::TICK, p.on_accent);
    }
    let g = ux::text(paint, at + vec2(24.0, -1.0), label, types::SMALL, p.text, None);
    let hit = Rect::from_min_max(b.min, pos2(g.right(), b.bottom()));
    let resp = control_cx(cx, ui, id, "check", hit, true).accessible_name(label);
    widgets::say_on(&resp, *on);
    if mixed {
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_toggled(egui::accesskit::Toggled::Mixed));
    }
    if resp.clicked() {
        *on = mixed || !*on;
    }
    g.right() + 20.0
}

/// An icon button of 28 px: quiet, bordered or primary.
pub fn icon_button_cx(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    id: &str,
    icon: &ux::Icon,
    ink: ux::Colour,
    fill: Option<ux::Colour>,
    hint: &str,
) -> bool {
    let paint = ui.painter();
    let b = Rect::from_min_size(at, Vec2::splat(FIELD));
    match fill {
        Some(f) => {
            paint.rect_filled(b, 6.0, f);
        }
        None => {
            paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        }
    }
    ux::icon_in(paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), icon, ink);
    control_cx(cx, ui, id, "button", b, true).on_hover_text(tr(hint)).clicked()
}

/// A quiet button of an icon and a label (the design's Button / Ghost); gives whether it was clicked.
pub fn ghost_button_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, icon: &ux::Icon, label: &str) -> bool {
    let paint = ui.painter();
    let g = ux::galley(paint, label, types::UI, p.text, None);
    let b = Rect::from_min_size(at, vec2(6.0 + 14.0 + 7.0 + g.size().x + 8.0, 24.0));
    ux::icon_in(paint, Rect::from_min_size(b.min + vec2(6.0, 5.0), Vec2::splat(14.0)), icon, p.text);
    paint.galley(b.min + vec2(27.0, 2.5), g, p.text.into());
    let resp = control_cx(cx, ui, id, "button", b, true).accessible_name(label);
    if resp.hovered() {
        paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    focus_ring(paint, p, b, 6.0, &resp);
    resp.clicked()
}

/// A control recorded under `id` in `registry`, the one part of the shell it reaches; one that is
/// not `live` takes no click and shows only its tooltip.
pub fn control_in(registry: &mut widgets::Registry, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool) -> Response {
    widgets::record_visible(ui, registry, id, kind, rect);
    let resp = ui.interact(rect, widgets::egui_id(id), if live { Sense::click() } else { Sense::hover() });
    if live { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// How a compact button looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Primary,
    Secondary,
    Danger,
    /// Filled in the danger colour: the button that deletes, in a confirmation.
    DangerFill,
}

/// The design's compact button, 28 tall at `at`, hugging its label, recorded in `registry`, the one
/// part of the shell it reaches, for screens on the narrow context ([`crate::cx::Ctx::registry`]):
/// gives its rect and response. One that is not `live` is drawn faded and says `hover` on hover.
pub fn button_in(
    registry: &mut widgets::Registry,
    ui: &egui::Ui,
    p: &Palette,
    id: &str,
    at: Pos2,
    label: &str,
    look: Look,
    live: bool,
    hover: Option<&str>,
) -> (Rect, Response) {
    let paint = ui.painter().clone();
    let g = ux::galley(&paint, label, types::UI, p.text, None);
    let r = Rect::from_min_size(at, vec2((g.size().x + 20.0).ceil(), 28.0));
    let mut resp = control_in(registry, ui, id, "button", r, live);
    if let Some(h) = hover {
        resp = resp.on_hover_text(h);
    }
    let resp = widgets::name_control(resp, label, (!live).then(|| hover.unwrap_or_default()));
    let (fill, edge, ink) = match look {
        Look::Primary if live => (if resp.hovered() { p.accent_fill.gamma_multiply(0.9) } else { p.accent_fill }, None, p.on_accent),
        Look::Primary => (p.accent_fill.gamma_multiply(0.45), None, p.on_accent),
        Look::Secondary => (if live && resp.hovered() { p.page } else { p.surface }, Some(p.border), if live { p.text } else { p.text_muted }),
        Look::Danger => (if live && resp.hovered() { p.danger_tint } else { p.surface }, Some(p.border), if live { p.danger } else { p.text_muted }),
        Look::DangerFill if live => (if resp.hovered() { p.danger.gamma_multiply(0.9) } else { p.danger }, None, p.on_accent),
        Look::DangerFill => (p.danger.gamma_multiply(0.45), None, p.on_accent),
    };
    paint.rect_filled(r, 6.0, fill);
    if let Some(edge) = edge {
        paint.rect_stroke(r, 6.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    }
    let g = ux::galley(&paint, label, types::UI, ink, None);
    paint.galley(pos2(r.left() + 10.0, r.center().y - g.size().y / 2.0), g, ink.into());
    focus_ring(&paint, p, r, 6.0, &resp);
    (r, resp)
}

/// Where the window keeps whether the keyboard was used last.
fn keyboard_id() -> egui::Id {
    egui::Id::unique("archforge.keyboard-last")
}

/// Once per frame: notes whether the keyboard or the pointer was used last, so focus rings show
/// only while the keyboard leads (AR-217). A key pressed sets it, a pointer button pressed clears it.
pub fn note_keyboard(ctx: &egui::Context) {
    let last = ctx.input(|i| {
        i.events.iter().rev().find_map(|e| match e {
            egui::Event::Key { pressed: true, .. } => Some(true),
            egui::Event::PointerButton { pressed: true, .. } => Some(false),
            _ => None,
        })
    });
    if let Some(keyboard) = last {
        ctx.data_mut(|d| d.insert_temp(keyboard_id(), keyboard));
    }
}

/// Whether the keyboard was used last, since the pointer last pressed.
pub fn keyboard_last(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(keyboard_id())).unwrap_or(false)
}

/// The ring a control that has the keyboard shows, while the keyboard was used last.
pub fn focus_ring(paint: &egui::Painter, p: &Palette, r: Rect, radius: f32, resp: &Response) {
    if resp.has_focus() && keyboard_last(&resp.ctx) {
        paint.rect_stroke(r.expand(1.0), radius + 1.0, Stroke::new(2.0, p.focus), StrokeKind::Outside);
    }
}

/// The Problems section for a selection, when the rules find any; gives the y under it.
pub fn problems_section_cx(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: Obj) -> f32 {
    let problems: Vec<(Option<Uuid>, String)> = match cx.session.as_ref() {
        Some(s) => crate::problems::of(cx.notation_uis, s.doc(), cx.problems, subject)
            .into_iter()
            .map(|pr| (s.doc().uuid(pr.element).ok(), pr.text))
            .collect(),
        None => return y,
    };
    let own = cx.session.as_ref().and_then(|s| s.doc().uuid(subject).ok());
    problems_list_cx(cx, ui, p, r, y, "workspace.properties.problem", &problems, own)
}

/// A Problems section of `problems`, each the element a click selects and its words, as
/// [`problems_section_cx`] draws a selection's: nothing when there are none. Row `i` is the
/// control `{stem}.{i}`; a row of `own`, the selection itself, or of no element selects nothing.
/// A problem's words wrap onto as many lines as they take, up to `PROBLEM_LINES`. Gives the y
/// under it.
#[allow(clippy::too_many_arguments, reason = "the section is drawn at its place with its rows' ids")]
pub fn problems_list_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    r: Rect,
    mut y: f32,
    stem: &str,
    problems: &[(Option<Uuid>, String)],
    own: Option<Uuid>,
) -> f32 {
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if problems.is_empty() {
        return y;
    }
    let title = fmt(&tr("Problems · {n}"), &[("n", &problems.len().to_string())]);
    y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    for (i, (element, text)) in problems.iter().enumerate() {
        // A long problem wraps, so its words read whole; its mark stays by its first line, and a row
        // of one line keeps the section's 28.
        let said = ux::galley_rows(&paint, text, types::SMALL, p.text, Some((width - 30.0).max(0.0)), PROBLEM_LINES);
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, (said.size().y + 11.0).max(28.0)));
        let live = element.is_some() && *element != own;
        let resp = control_cx(cx, ui, &format!("{stem}.{i}"), "row", row, live);
        // A problem of the element itself leads nowhere, so it is read as a text.
        let resp = if live { resp.accessible_name(text.as_str()) } else { widgets::name_text(resp, text) };
        if resp.hovered() && live {
            paint.rect_filled(row, 6.0, p.page);
        }
        paint.circle_stroke(pos2(row.left() + 10.0, row.top() + 14.0), 6.0, Stroke::new(1.2, p.warning));
        ux::text(&paint, pos2(row.left() + 8.0, row.top() + 6.0), "!", types::TINY, p.warning, None);
        paint.galley(row.min + vec2(26.0, 6.0), said, p.text.into());
        if resp.clicked()
            && live
            && let Some(id) = element
            && let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id.to_string()] }))
        {
            cx.panels.notice = Some(e);
        }
        y = row.bottom();
    }
    y + 8.0
}

/// The most lines a problem's words take in a Problems section, the last cut with an ellipsis.
const PROBLEM_LINES: usize = 6;

/// Refuses a name of nothing but spaces for an element that needs one, before anything is sent:
/// the panel says so in plain words, and the name as written stays. A diagram may be left without a
/// name, as may what the rename command `cmd` of a notation the context holds leaves unnamed
/// ([`NotationUi::may_be_unnamed`]). Gives whether
/// it refused.
pub fn refuse_empty_name_cx(cx: &mut Ctx, cmd: &str, name: &str) -> bool {
    let may_be_unnamed = cmd == "diagram.rename" || cx.notation_uis.iter().any(|ui| ui.may_be_unnamed(cmd));
    let refused = name.trim().is_empty() && !may_be_unnamed;
    if refused {
        cx.panels.notice = Some(tr("A name can't be empty."));
    }
    refused
}

/// The name field of an element, committed through its rename command on Enter or when it is
/// left; Escape brings the name back, and an empty name is refused before it is sent.
pub fn name_field_cx(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, subject: &Subject, cmd: &str, key: &str) {
    name_field_as_cx(cx, ui, p, at, width, subject, cmd, key, "workspace.properties.name");
}

/// The name field of an element as [`name_field_cx`] draws it, under the automation id `field`
/// (a notation's own, as a dependency's `workspace.properties.dependency.name`, R1).
pub fn name_field_as_cx(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    subject: &Subject,
    cmd: &str,
    key: &str,
    field: &str,
) {
    let Some(id) = subject.id else { return };
    let mut text = match &cx.panels.name {
        Some(n) if n.target == id => n.text.clone(),
        _ => subject.name.clone(),
    };
    let limit = crate::notation_ui::name_limit_of_cx(&cx.cx_ref(), id);
    let out = edit_field_cx(cx, ui, p, at, width, field, &tr("Name"), &mut text, limit, false, true);
    if out == FieldOut::Cancel {
        cx.panels.name = None;
    } else if out == FieldOut::Commit {
        cx.panels.name = None;
        if text.trim() != subject.name && !refuse_empty_name_cx(cx, cmd, &text) {
            match run_cx(cx, cmd, json!({ key: id.to_string(), "name": text.trim() })) {
                Ok(_) => cx.panels.notice = None,
                Err(e) => cx.panels.notice = Some(e),
            }
        }
    } else if text != subject.name {
        cx.panels.name = Some(NameEdit { target: id, text });
    } else if cx.panels.name.as_ref().is_some_and(|n| n.target == id) {
        cx.panels.name = None;
    }
}

/// A refusal `why` of what was typed on `target`, as the panel's notice: when `target` is not the
/// element selected, as when its draft is written because the selection moved on, it names the
/// element, so it is not read as about the one shown (AR-417).
pub fn refused_on_cx(cx: &CtxRef, target: Uuid, why: String) -> String {
    let Some(s) = cx.session.as_ref() else { return why };
    let store = s.doc();
    let Some(o) = store.by_uuid(target).filter(|o| s.view().selection.first() != Some(o)) else { return why };
    match archforge_core::name_of(store, o) {
        name if name.is_empty() => fmt(&tr("Not kept on the element selected before: {why}"), &[("why", &why)]),
        name => fmt(&tr("Not kept on {name}: {why}"), &[("name", &name), ("why", &why)]),
    }
}

/// The first selected element's id, which a list in Properties marks.
pub fn selected_id_cx(cx: &CtxRef) -> Option<Uuid> {
    let s = cx.session.as_ref()?;
    s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok())
}

/// Selects an element a Properties row lists, so the Models tree and the canvas mark it as they
/// would for a click there; the rows it sits under open in the tree, as its notation says
/// ([`NotationUi::parents`]), so its row shows: the shell
/// opens them once the call returns ([`Request::ExpandRows`]).
pub fn select_element_cx(cx: &mut Ctx, id: Uuid) {
    if let Some(store) = cx.session.as_ref().map(|s| s.doc())
        && let Some(o) = store.by_uuid(id)
        && let Some(ui) = crate::notation_ui::of(cx.notation_uis, store, o)
    {
        cx.requests.push(Request::ExpandRows(ui.parents(store, o).into_iter().filter_map(|p| store.uuid(p).ok()).collect()));
    }
    if let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id.to_string()] })) {
        cx.panels.notice = Some(e);
    }
}

/// A list row's edit button at its right end. Only it, or a double click on the row, opens the
/// row's editor: selecting an element never does. True when it was pressed.
pub fn edit_button_cx(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, row: Rect, id: &str, row_hovered: bool) -> bool {
    let at = Rect::from_center_size(pos2(row.right() - 16.0, row.center().y), vec2(24.0, 24.0));
    let resp = control_cx(cx, ui, &format!("{id}.edit"), "button", at, true).on_hover_text(tr("Edit"));
    let paint = ui.painter();
    if resp.hovered() {
        paint.rect_filled(at, 6.0, p.border);
    }
    let ink = if resp.hovered() || row_hovered { p.text_secondary } else { p.text_muted };
    ux::icon_mid(paint, at.center(), &icons::EDIT, ink);
    resp.clicked()
}
