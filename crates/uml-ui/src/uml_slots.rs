//! An object's Slots in its Properties (AR-954): every attribute its classifiers have or inherit, a
//! line each in the order of [`archforge_uml::slots::listed`], filled or left out one by one, so the
//! object shows only what matters about it. A line says the attribute's name, `^` before an
//! inherited one as its card writes it, and its type, then holds the control that gives its value: a
//! select for a Boolean or an enumeration's literal, one that lists objects for an attribute whose
//! values are objects ([`crate::uml_object_pick`], AR-963), a field for any other, one of them for each of
//! several values. What the object has is one of five states ([`State`]), told apart where the value stands
//! and in what assistive technology says: left out, `not shown`; null, which has a control of its
//! own, as no text says it; a value; a value no text gives back, read only until it is replaced; and
//! a slot that can only be cleared, left over for an attribute its classifiers no longer have, or one
//! of two a merge gave it. While a diagram that shows the object is open, a check for each slot has
//! the object's card there write the attribute's type, and, for a slot whose value names an object that
//! diagram shows, a second draws it as a path (AR-951).
//!
//! A value of a data type with attributes is a data value (AR-949), edited field by field: under its
//! line, each data value it holds lists a line for each field, indented, as the object lists its own,
//! the controls of each `{SLOT_ID}.{data value}.{field}…`, and `Add value` gives the attribute one more,
//! with no field given yet. Each field's change is one undo step of `uml.slot.set` on the data value.
//!
//! Each change is one undo step of `uml.slot.set`, `uml.slot.clear`, `uml.slot.show-type` or
//! `uml.slot.show-path`. What is typed ([`SlotEdit`]) is written by Enter or as the keyboard leaves
//! its field, given up by Escape, and kept in its field with the reason under it when it is refused.
//! Text typed under a selection that moved to another object is written where it was typed
//! ([`finish`]), never on the object shown next.
//!
//! An agent may change the model between two frames, so a click, a key and a pick are done only on what they
//! were made on: the line as the pointer went down ([`unpressed`]), the values as the keyboard came ([`Keyed`])
//! or the list opened ([`Opened`]), an object among them by its id. On anything else they write nothing.

use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::slots::{Listed, ReadBack};
use archforge_uml::values::{ReadOnly, ValueForm};
use egui::accesskit::{Role, Toggled};
use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_object_pick::{Pick, Picked};
use crate::uml_state::{menus, uml_mut};
use crate::uml_values::{Field, Typed};
use crate::ux::{self, Icon, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::MenuId;
use archforge_shell_api::panels::{FIELD, PAD, control_cx, run_cx, section_cx, selected_id_cx};
use archforge_shell_api::widgets::{egui_id, record_visible};

/// The start of the ids of an attribute's line, `{SLOT_ID}.{attribute}`: the line's own row, then
/// `.null`, `.clear`, `.value.{i}` with `.remove` and `.refusal`, `.add`, `.kept`, `.replace` and
/// `.type`. A value picked from a list adds its rows, `.value.{i}.{row}`; a list of objects has the
/// objects' ids and `not-shown` for them, and adds `.value.{i}.filter` and `.value.{i}.none`.
pub const SLOT_ID: &str = "workspace.properties.slot";

/// The height of an attribute's name over its control.
const LABEL: f32 = 24.0;
/// The room a value of several leaves at its right for what takes it away.
const REMOVE: f32 = 28.0;
/// The most lines a read-only value takes.
const READ_ONLY_LINES: usize = 4;

/// What the field of a String says of quotes while it is typed in.
const QUOTES: &str = "Quotes are part of the text. A double quote in it is written \\\"; typed without the backslash, it reads the same.";
/// Why a slot can only be cleared.
const LEFT_OVER: &str = "No classifier gives the object this attribute any more. Its slot can only be cleared.";
const SEVERAL: &str = "The object has {n} slots for this attribute, not one. Clear them to give it a value.";
const GONE: &str = "The value you typed over is gone, so yours was not written. Enter it again to add it.";
const OTHER: &str = "Another value here is not of the attribute's type, and this edit would change it. Correct that one first, or clear the slot.";
const LOST: &str = "The attribute changed while you typed, so “{text}” was not written.";
const CHANGED: &str = "The value changed while you typed, so yours was not written. Enter it again to replace the value there now.";
const ALL_CHANGED: &str = "The values changed while you typed, so yours was not written. Enter it again to replace all of them.";
const RETYPED: &str = "The attribute's type changed while you typed, so yours was not written. Enter it again to add it.";
/// Why an act that gives the values again wrote nothing, as one of them is only read.
const UNGIVEN: &str = "A value here is only read, so it cannot be given again with the others. Nothing was written.";
const PASTE_TOO_LONG: &str = "The text pasted is too long and was left out. A value has at most {n} characters.";
const OBJECT_GONE: &str = "The object is gone, so “{text}” was not written.";
pub(crate) const MEANWHILE: &str = "This changed while you were choosing, so nothing was written. Choose again.";

/// A value typed and not yet written: the object and the attribute it is typed for, the values the object
/// had as the keyboard came to its field, and why it was refused, when it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotEdit {
    pub object: Uuid,
    pub feature: Uuid,
    /// The place of the field that shows it, after the values while the one it was typed over is gone.
    pub place: usize,
    /// The place of the value it was typed over, or where it is one more, its field's.
    pub over: usize,
    /// Whether it is one more value, for an attribute that has some, rather than in the place of one.
    pub adds: bool,
    pub was: Had,
    pub text: String,
    pub refused: Option<String>,
}

/// What an object has for an attribute as an edit compares it: its values, the metaclass each is kept as,
/// and the attribute's type, as the same text is another value of another type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Had {
    pub of_type: Option<Uuid>,
    pub values: Vec<ReadBack>,
    pub kept_as: Vec<Option<archforge_mof::ClassId>>,
}

/// What an object has for an attribute.
#[derive(Clone, PartialEq)]
enum State {
    /// No slot: the attribute is left out.
    NotShown,
    Null,
    /// Values given again, each as it is typed or by its object's id, with how a card writes it.
    Given(Vec<(String, String)>),
    /// Values of which one at least no text gives back: they are replaced whole.
    ReadOnly(Vec<String>),
    /// Data values, each by its id with how a card writes it, edited field by field under the line.
    Data(Vec<(Uuid, String)>),
    /// A slot, or several, that can only be cleared, and why.
    Stuck(Vec<String>, String),
}

impl State {
    /// The state of `l`'s attribute; `data` whether a data type with attributes types it, whose slot,
    /// empty too, holds data values ([`Line::data`]).
    fn of(store: &Store, l: &Listed, data: bool) -> State {
        let most = archforge_uml::values::MAX_TEXT;
        let shown = |v: Obj| archforge_uml::values::show_within(store, v, most);
        // Of more than any command takes, as a file may give, the first are read and the rest counted.
        let many = too_many(l);
        let read = if many { READ_ONLY_LINES - 1 } else { l.values.len() };
        let held: Vec<(ReadBack, String)> =
            l.values.iter().take(read).map(|v| (archforge_uml::slots::read_back_within(store, l.feature, *v, most), shown(*v))).collect();
        let whole = |(held, shown): &(ReadBack, String)| match held {
            ReadBack::ReadOnly(ReadOnly { kind, text }) if text.is_empty() => kind.clone(),
            ReadBack::ReadOnly(ReadOnly { kind, text }) => format!("{kind} · {text}"),
            ReadBack::Null | ReadBack::Text(_) | ReadBack::Object(_) | ReadBack::Data(_) => shown.clone(),
        };
        let cut = |v: String| v.chars().take(most).collect::<String>();
        let rest = many.then(|| fmt(&tr("+ {n} more values"), &[("n", &(l.values.len() - read).to_string())]));
        let said = || held.iter().map(|v| cut(whole(v))).chain(rest.clone()).collect();
        if !l.slottable {
            return State::Stuck(said(), tr(LEFT_OVER));
        }
        match (l.slots.len(), held.as_slice()) {
            (0, _) => State::NotShown,
            (1, [(ReadBack::Null, _)]) => State::Null,
            (1, _) if data && !many && held.iter().all(|(v, _)| matches!(v, ReadBack::Data(_))) => {
                let data = |(v, shown): (ReadBack, String)| if let ReadBack::Data(id) = v { Some((id, shown)) } else { None };
                State::Data(held.into_iter().filter_map(data).collect())
            }
            (1, _) if many || held.iter().any(|(v, _)| matches!(v, ReadBack::ReadOnly(_) | ReadBack::Data(_))) => State::ReadOnly(said()),
            (1, _) => {
                let typed = |v| match v {
                    ReadBack::Text(text) => text,
                    ReadBack::Object(id) => id.to_string(),
                    ReadBack::Null | ReadBack::ReadOnly(_) | ReadBack::Data(_) => String::new(),
                };
                State::Given(held.into_iter().map(|(v, shown)| (typed(v), shown)).collect())
            }
            (n, _) => State::Stuck(said(), fmt(&tr(SEVERAL), &[("n", &n.to_string())])),
        }
    }

    /// Whether a value it shows may be longer than it shows ([`Line::is_cut`]).
    fn is_cut(&self) -> bool {
        let (State::ReadOnly(values) | State::Stuck(values, _)) = self else { return false };
        values.iter().any(|v| v.chars().nth(archforge_uml::values::MAX_TEXT - 1).is_some())
    }

    /// The state in words, as a screen reader says it of the whole attribute.
    fn said(&self) -> String {
        match self {
            State::NotShown => tr("not shown"),
            State::Null => tr("explicitly null"),
            State::Given(values) if values.is_empty() => tr("No value"),
            State::Given(values) => values.iter().map(|(_, shown)| shown.as_str()).collect::<Vec<_>>().join(", "),
            State::ReadOnly(values) => fmt(&tr("read only, {value}"), &[("value", &values.join(", "))]),
            State::Data(values) if values.is_empty() => tr("No value"),
            State::Data(values) => values.iter().map(|(_, shown)| shown.as_str()).collect::<Vec<_>>().join(", "),
            State::Stuck(values, why) => format!("{}. {why}", values.join(", ")),
        }
    }
}

/// What the values of an attribute are picked from.
#[derive(Clone, PartialEq)]
enum Choices {
    /// True and false, or the literals of its enumeration ([`crate::uml_values::choices`]).
    Texts(Vec<String>),
    /// The objects that are instances of its type, by the type's name ([`crate::uml_object_pick`]).
    Objects(String),
}

/// An attribute as its line shows it.
#[derive(Clone, PartialEq)]
struct Line {
    feature: Uuid,
    /// The number of the attribute's menus ([`Line::menu`]), its own wherever its line is; a data
    /// value's field's of the data value and the field, as two data values have the same fields.
    menus: usize,
    name: String,
    /// Its name and its type as a card writes them: `^age`, ` : Integer`.
    label: String,
    of_type: String,
    type_id: Option<Uuid>,
    state: State,
    choices: Option<Choices>,
    /// Whether it may have several values, whether it may have one more, and whether it has each once.
    several: bool,
    more: bool,
    unique: bool,
    /// Whether it has more values than it shows ([`too_many`]).
    part: bool,
    /// Whether its values are Strings, whose quotes are part of them.
    quoted: bool,
    /// Whether its values are data values, edited field by field: a data type with attributes types it.
    data: bool,
    /// Whether its slot is the element selected.
    marked: bool,
    /// Whether the open diagram shows its type, while one shows the object.
    type_shown: Option<bool>,
    /// How many of its values the open diagram draws as paths of those it could, while one shows the
    /// object and a value naming an object it shows, or draws one so already (AR-951).
    path_shown: Option<Paths>,
}

/// How many of an attribute's values that name objects the open diagram shows it draws as paths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paths {
    No,
    Some,
    All,
}

impl Paths {
    /// What the values `drawn` and those `undrawn`, which the diagram could draw and does not, come
    /// to; none for no value of either.
    fn of(drawn: bool, undrawn: bool) -> Option<Paths> {
        match (drawn, undrawn) {
            (false, false) => None,
            (false, true) => Some(Paths::No),
            (true, true) => Some(Paths::Some),
            (true, false) => Some(Paths::All),
        }
    }
}

impl Line {
    /// The menu the value at `place` is picked from.
    fn menu(&self, place: usize) -> MenuId {
        let kind = if self.picks_objects() { menus::SLOT_OBJECT } else { menus::SLOT_VALUE };
        kind.at(pair(self.menus, place))
    }

    fn picks_objects(&self) -> bool {
        matches!(self.choices, Some(Choices::Objects(_)))
    }

    fn without_object_names(mut self) -> Line {
        if self.picks_objects()
            && let State::Given(values) = &mut self.state
        {
            values.iter_mut().for_each(|(_, shown)| shown.clear());
        }
        self
    }

    /// Whether it may have more than it shows, so that it may look as it did though its values changed.
    fn is_cut(&self) -> bool {
        self.part || self.state.is_cut()
    }
}

/// Whether a slot has more values than any command takes, as a file may give one: no edit of one of them
/// could be written, so they are replaced whole, and the panel draws no field for each.
fn too_many(l: &Listed) -> bool {
    l.values.len() > archforge_uml::applications::MAX_VALUES
}

/// The lines of the object `o`, read for `diagram` when one that shows the object is open, or of a data
/// value it holds, whose lines are `within` what holds it, named after it, `address, street`.
fn lines(store: &Store, o: Obj, diagram: Option<Obj>, selected: Option<Obj>, within: Option<&str>) -> Vec<Line> {
    // A link object's ends, labelled as its link's panel labels them, two of Person `Person, 1 of 2`.
    let ends = archforge_uml::links::association_of(store, o)
        .filter(|_| within.is_none() && archforge_uml::links::is_link_object(store, o))
        .map(|a| archforge_uml::nary::ends(store, a))
        .unwrap_or_default();
    let labels = crate::uml_links::end_labels(store, &ends);
    let line = |l: Listed| {
        let f = l.feature;
        let end = ends.iter().position(|e| *e == f);
        let own = end.and_then(|i| labels.get(i).cloned()).unwrap_or_else(|| archforge_core::name_of(store, f));
        let name = within.map_or_else(|| own.clone(), |within| format!("{within}, {own}"));
        let ty = store.get(f, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()).filter(|t| store.is_alive(*t));
        let of_type = ty.map(|t| format!(" : {}", archforge_core::name_of(store, t))).unwrap_or_default();
        // An end takes one object, whatever its multiplicity, which counts the links at an object
        // (AR-946): picked, never added to.
        let upper = if end.is_some() { Some(1) } else { archforge_uml::modifiers::bounds(store, f).1 };
        let held = l.values.len();
        let data =
            archforge_uml::data_values::data_type(store, f).is_some_and(|ty| !archforge_uml::slots::slottable_features(store, &[ty]).is_empty());
        let state = State::of(store, &l, data);
        let objects = archforge_uml::slots::object_type(store, f).map(|ty| Choices::Objects(archforge_core::name_of(store, ty)));
        Some(Line {
            feature: store.uuid(f).ok()?,
            menus: if within.is_some() { pair(usize::try_from(o.0).ok()?, usize::try_from(f.0).ok()?) } else { usize::try_from(f.0).ok()? },
            label: format!("{}{own}", if l.inherited { "^" } else { "" }),
            name,
            choices: objects.or_else(|| crate::uml_values::choices(store, f).map(Choices::Texts)),
            several: upper != Some(1) || held > 1,
            more: held < archforge_uml::applications::MAX_VALUES && upper.is_none_or(|u| u64::try_from(held).is_ok_and(|n| n < u)),
            unique: archforge_uml::modifiers::flags(store, f).3,
            part: too_many(&l),
            quoted: archforge_uml::values::form_of(store, f) == ValueForm::String,
            data,
            marked: selected.is_some_and(|s| l.slots.contains(&s)),
            type_shown: diagram
                .filter(|_| !of_type.is_empty() && !matches!(state, State::NotShown | State::Stuck(..)))
                .map(|d| !archforge_uml::slot_types::shown_among(store, d, &l.slots).is_empty()),
            path_shown: diagram.and_then(|d| {
                let drawn = l.slots.iter().any(|s| archforge_uml::slot_paths::any_drawn(store, d, *s));
                Paths::of(drawn, l.slots.iter().any(|s| archforge_uml::slot_paths::any_undrawn(store, d, *s)))
            }),
            of_type,
            type_id: type_id(store, f),
            state,
        })
    };
    archforge_uml::slots::listed(store, o).into_iter().filter_map(line).collect()
}

/// One number for `a` and `b` that no other two have (Cantor's pairing), however many values a file gives.
pub(crate) fn pair(a: usize, b: usize) -> usize {
    let sum = a.wrapping_add(b);
    let (even, odd) = if sum.is_multiple_of(2) { (sum / 2, sum.wrapping_add(1)) } else { (sum / 2 + 1, sum) };
    even.wrapping_mul(odd).wrapping_add(b)
}

/// What a click asks of an attribute.
enum Act {
    /// Takes its slot away, with every value.
    Clear,
    Null,
    /// Has the value picked at a place, as `uml.slot.set` takes it, or as one more where there is none.
    Pick(usize, String),
    /// Takes the value at a place away.
    Remove(usize),
    /// Opens a field for one more value, or for what replaces a read-only one.
    Open,
    /// Gives a data type's attribute one more data value, with no field given yet.
    AddData,
    /// Opens the menu the value at a place is picked from.
    OpenMenu(MenuId, usize),
    ShowType(bool),
    ShowPath(bool),
}

/// What the section's controls leave and ask this frame. It is done once they are all drawn, so each
/// was drawn for the values the others show: what was typed is written first, then the click that
/// took the keyboard from it is done.
struct Frame {
    /// The object, or a data value one of its slots holds at any depth ([`Subject`]).
    object: Uuid,
    /// The start of the ids of its lines' controls: [`SLOT_ID`], or the data value's own.
    scope: String,
    /// How many data values deep it is.
    depth: usize,
    /// What the frames of the section share.
    shared: Shared,
    /// The open diagram, when it shows the object.
    diagram: Option<Uuid>,
    /// What was being typed as the frame began, each taken by the field that shows it.
    was: Vec<SlotEdit>,
    /// What is still being typed, or was refused.
    open: Vec<SlotEdit>,
    written: Vec<SlotEdit>,
    asked: Vec<(Uuid, Act)>,
    /// The attribute whose line the pointer is on, or whose menu is open.
    under: Option<Uuid>,
    /// Whether the control of the menu that is open was drawn.
    menu_drawn: bool,
    keyed: Option<Keyed>,
    /// Whether a control got the keyboard in this frame.
    reached: bool,
}

/// What an object had for an attribute, and the point of the model it was read at: while that is the one
/// now, nothing is read again, however long the values are.
#[derive(Clone)]
struct Seen {
    at: Option<archforge_engine::Revision>,
    had: std::sync::Arc<Had>,
}

impl Seen {
    fn of(cx: &Ctx, object: Uuid, feature: Uuid) -> Seen {
        Seen { at: revision(cx), had: std::sync::Arc::new(held(cx, object, feature)) }
    }

    /// Whether `object` still has the same for `feature`.
    fn holds(&mut self, cx: &Ctx, object: Uuid, feature: Uuid) -> bool {
        let now = revision(cx);
        if self.at != now {
            if *self.had != held(cx, object, feature) {
                return false;
            }
            self.at = now;
        }
        true
    }
}

/// The point the model is at, in which history: one opened again counts its changes anew.
fn revision(cx: &Ctx) -> Option<archforge_engine::Revision> {
    cx.session.as_ref().map(|s| s.token())
}

/// The control of a line that has the keyboard, and what the object had for its attribute as the keyboard
/// came to it, followed by what the panel itself writes. The memory keeps it at `{scope}.keyed` of its
/// frame ([`Frame::scope`]). What it has more or less than that was changed
/// elsewhere, and may not have been seen.
#[derive(Clone)]
struct Keyed {
    id: egui::Id,
    object: Uuid,
    feature: Uuid,
    seen: Seen,
}

impl Frame {
    /// Notes that the control `id` of `feature` has the keyboard, once it does.
    fn note_keyed(&mut self, cx: &Ctx, ui: &egui::Ui, id: egui::Id, feature: Uuid) {
        if ui.memory(|m| m.has_focus(id)) && self.keyed.as_ref().is_none_or(|k| k.id != id) {
            self.keyed = Some(Keyed { id, object: self.object, feature, seen: Seen::of(cx, self.object, feature) });
            self.reached = true;
        }
    }

    /// Takes the keyboard from the control `id`, about to be drawn, where the values it would act on were
    /// changed elsewhere since the keyboard came to it.
    fn unkeyed(&mut self, cx: &Ctx, ui: &egui::Ui, id: egui::Id) {
        if self.keyed.as_mut().is_some_and(|k| k.id == id && !k.seen.holds(cx, k.object, k.feature)) {
            ui.memory_mut(|m| m.surrender_focus(id));
        }
    }
}

/// Moves the keyboard from the control `from` to `to`, with its place in the text and what it may undo.
fn refocus(ui: &egui::Ui, keyed: &mut Option<Keyed>, from: &str, to: &str) {
    let (from, to) = (egui_id(from), egui_id(to));
    if let Some(state) = egui::text_edit::TextEditState::load(ui.ctx(), from) {
        state.store(ui.ctx(), to);
    }
    ui.memory_mut(|m| m.request_focus(to));
    if let Some(keyed) = keyed.as_mut().filter(|k| k.id == from) {
        keyed.id = to;
    }
}

/// What the frames of a section share, the object's and those of the data values it holds: what is typed
/// for a frame not drawn yet, and what each drawn leaves.
#[derive(Default)]
struct Shared {
    /// What was being typed as the frame began, for frames not drawn yet.
    pool: Vec<SlotEdit>,
    /// What is still being typed, or was refused, of the frames done.
    open: Vec<SlotEdit>,
    /// What no field shows any more.
    lost: Vec<SlotEdit>,
    /// Whether the control of the menu that is open was drawn, and whether a frame opened one.
    menu_drawn: bool,
    opened_now: bool,
    /// Whether a click was taken back, as what it was on changed.
    meanwhile: bool,
    /// The object and the data values drawn.
    subjects: Vec<Uuid>,
}

/// What a frame lists the lines of: the object, or a data value one of its slots holds, `within` the line
/// that holds it, by its name, `depth` data values deep.
struct Subject {
    o: Obj,
    object: Uuid,
    scope: String,
    within: Option<String>,
    depth: usize,
}

/// How many data values deep the section lists lines; one deeper is written as its card writes it.
const DEEPEST: usize = 4;

/// How far the lines of a data value stand in from those of what holds it.
const INDENT: f32 = 14.0;

/// The Slots section of the object `o` at `y`, titled `Slots · n`, `n` the slots it has; gives the y
/// under it.
pub(crate) fn section(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, object: Uuid) -> f32 {
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let diagram = open.filter(|(_, d)| archforge_uml::figures::shows(store, *d, o));
    let none = archforge_uml::slots::listed(store, o).is_empty();
    let title = fmt(&tr("Slots · {n}"), &[("n", &archforge_uml::objects::slots(store, o).len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    if none {
        y = words(ui, p, (left, width), y + 4.0, &tr("No classifier gives the object an attribute yet.")) + 10.0;
    }
    let typed = uml_mut(cx.notation_states).map(|uml| std::mem::take(&mut uml.slots)).unwrap_or_default();
    let slot_menu = |cx: &Ctx| cx.panels.menu.is_some_and(menus::is_of_slot);
    if !slot_menu(cx) {
        ui.memory_mut(|m| m.data.remove::<Opened>(egui_id(OPENED)));
    }
    let subject = Subject { o, object, scope: SLOT_ID.to_string(), within: None, depth: 0 };
    let shared = Shared { pool: typed, ..Shared::default() };
    let (y, mut shared) = body(cx, ui, p, (r, (left, width)), y, diagram, subject, shared);
    // One whose values changed or whose control went is closed, or it would be there again as they come back.
    if slot_menu(cx) && !shared.menu_drawn && !shared.opened_now {
        cx.panels.menu = None;
        shared.meanwhile |= opened(ui).is_some_and(|o| shared.subjects.contains(&o.object)) && !cx.looking_only;
    }
    // What no field shows any more, as its attribute takes no typed value now, or its data value went: the
    // panel says it.
    shared.lost.append(&mut shared.pool);
    let lost: Vec<String> = shared.lost.into_iter().map(|e| e.text).filter(|text| !text.is_empty() && !cx.looking_only).collect();
    if shared.meanwhile {
        cx.panels.notice = Some(tr(MEANWHILE));
    }
    if !lost.is_empty() {
        cx.panels.notice = Some(fmt(&tr(LOST), &[("text", &lost.join(", "))]));
    }
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.slots = shared.open;
    }
    cx.registry.reach_past(y);
    y
}

/// The lines of `subject` from `y`, in `(left, width)` of the panel's `r`, each drawn and what they left
/// and asked done; gives the y under them, and what the frames share with what this one left.
#[allow(clippy::too_many_arguments, reason = "a frame is drawn at its place for its subject and what the section's frames share")]
fn body(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    (r, (left, width)): (Rect, (f32, f32)),
    mut y: f32,
    diagram: Option<(Uuid, Obj)>,
    subject: Subject,
    mut shared: Shared,
) -> (f32, Shared) {
    let selected = selected_id_cx(&cx.cx_ref());
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return (y, shared) };
    let on = diagram.filter(|_| subject.depth == 0).map(|(_, d)| d);
    let lines = lines(store, subject.o, on, selected.and_then(|id| store.by_uuid(id)), subject.within.as_deref());
    let (typed, rest): (Vec<SlotEdit>, Vec<SlotEdit>) = std::mem::take(&mut shared.pool).into_iter().partition(|e| e.object == subject.object);
    shared.pool = rest;
    let picks_objects = |e: &SlotEdit| lines.iter().any(|l| l.feature == e.feature && l.picks_objects());
    let (lost, was): (Vec<SlotEdit>, Vec<SlotEdit>) = typed.into_iter().partition(picks_objects);
    shared.lost.extend(lost);
    let focused = ui.memory(egui::Memory::focused);
    let key = egui_id(&format!("{}.keyed", subject.scope));
    let mut keyed = ui.memory_mut(|m| m.data.remove_temp::<Option<Keyed>>(key)).flatten().filter(|k| focused == Some(k.id));
    // The fields of every object have the same ids: what is typed on is for the object it was begun for.
    if let Some(other) = keyed.take_if(|k| k.object != subject.object) {
        ui.memory_mut(|m| m.surrender_focus(other.id));
    }
    let diagram = diagram.filter(|_| subject.depth == 0).map(|(id, _)| id);
    let mut frame = Frame {
        object: subject.object,
        scope: subject.scope,
        depth: subject.depth,
        shared,
        diagram,
        was,
        open: Vec::new(),
        written: Vec::new(),
        asked: Vec::new(),
        under: None,
        menu_drawn: false,
        keyed,
        reached: false,
    };
    for line in &lines {
        let top = y;
        y = attribute(cx, ui, p, (left, width), y, line, &mut frame);
        let on = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), y));
        if frame.under.is_none() && ui.input(|i| i.pointer.interact_pos().is_some_and(|at| on.contains(at))) {
            frame.under = Some(line.feature);
        }
    }
    let mut shared = std::mem::take(&mut frame.shared);
    shared.menu_drawn |= frame.menu_drawn;
    let lines = lines.into_iter().map(Line::without_object_names).collect();
    shared.meanwhile |= unpressed(cx, ui, &mut frame, (subject.object, diagram), lines);
    shared.lost.append(&mut frame.was);
    let (open, opened_now) = done(cx, ui, frame, diagram);
    shared.open.extend(open);
    shared.opened_now |= opened_now;
    shared.subjects.push(subject.object);
    (y, shared)
}

/// A muted line of words at `y`, wrapped; gives the y under it.
fn words(ui: &egui::Ui, p: &Palette, (left, width): (f32, f32), y: f32, text: &str) -> f32 {
    let g = ux::galley_rows(ui.painter(), text, types::CAPTION, p.text_muted, Some(width), 6);
    let tall = g.size().y;
    ui.painter().galley(pos2(left, y), g, p.text_muted.into());
    y + tall + 4.0
}

/// The id of the value at `place` of `feature`, in the frame of `scope` ([`Frame::scope`]).
fn value_id(scope: &str, feature: Uuid, place: usize) -> String {
    format!("{scope}.{feature}.value.{place}")
}

/// The id of what takes that value away.
fn remove_id(scope: &str, feature: Uuid, place: usize) -> String {
    format!("{}.remove", value_id(scope, feature, place))
}

/// An attribute's line at `y`: its name and type with its null and clear controls, then its value's
/// control, on the accent's tint while its slot is selected. Gives the y under it.
fn attribute(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, (left, width): (f32, f32), top: f32, line: &Line, frame: &mut Frame) -> f32 {
    let back = ui.painter().add(egui::Shape::Noop);
    let id = format!("{}.{}", frame.scope, line.feature);
    heading(cx, ui, p, Rect::from_min_size(pos2(left, top), vec2(width, LABEL)), &id, line, frame);
    let mut y = top + LABEL;
    let at = |y: f32| Rect::from_min_size(pos2(left, y), vec2(width, FIELD));
    let menu = line.menu(0);
    // What is typed as the attribute becomes one that is picked keeps its field until it is entered or
    // given up, and the select comes after it.
    let typing = frame.was.iter().any(|e| e.feature == line.feature);
    match (&line.state, &line.choices) {
        (State::Data(_), _) => y = data(cx, ui, p, (left, width), y, &id, line, frame),
        (State::NotShown | State::Null, _) if line.data && !typing => y = data(cx, ui, p, (left, width), y, &id, line, frame),
        (State::Stuck(values, why), _) => {
            y = kept(cx, ui, p, at(y), &id, line, values, false, frame).0;
            ux::icon_in(ui.painter(), Rect::from_min_size(pos2(left, y + 2.0), vec2(12.0, 12.0)), &icons::WARNING, p.warning);
            y = words(ui, p, (left + 18.0, (width - 18.0).max(0.0)), y, why) + 2.0;
        }
        (State::ReadOnly(values), choices) => {
            let picking = choices.is_some() && cx.panels.menu == Some(menu);
            let (under, replace) = kept(cx, ui, p, at(y), &id, line, values, !typing && !picking, frame);
            y = under;
            match choices {
                Some(choices) if picking => y = picked(cx, ui, p, at(y), line, choices, 0, frame),
                Some(_) if replace => frame.asked.push((line.feature, Act::OpenMenu(menu, 0))),
                _ if typing => {
                    let said = replacing(line, values).1;
                    y = past(cx, ui, p, at(y), line, 0, &said, frame);
                }
                None if replace => frame.asked.push((line.feature, Act::Open)),
                _ => {}
            }
        }
        (State::Given(values), choices) if !values.is_empty() && (line.several || choices.is_none() || typing) => {
            y = several(cx, ui, p, (left, width), y, &id, line, values, frame)
        }
        (_, Some(choices)) if !typing => y = picked(cx, ui, p, at(y), line, choices, 0, frame),
        (state, _) => {
            follow(ui, frame, line.feature, 0);
            let state = state.said();
            // One value is taken whatever the multiplicity asks for, as an object may be told in part.
            let hint = if matches!(line.state, State::Null) { "null" } else { &state };
            let said = format!("{}: {state}", line.name);
            y = typed(cx, ui, p, at(y), line, Value { place: 0, of: 1, text: "", hint, said }, frame);
            let said = fmt(&tr("Add a value of {name}"), &[("name", &line.name)]);
            y = past(cx, ui, p, at(y), line, 1, &said, frame);
        }
    }
    if let Some(was) = line.type_shown {
        let (mut on, check) = (was, format!("{id}.type"));
        // Changed elsewhere, or for another object or diagram, since the keyboard came to it: the key would
        // act on what the person did not see.
        let (eid, now) = (egui_id(&check), Some((frame.object, frame.diagram, was)));
        let reached = ui.memory_mut(|m| m.data.remove_temp::<Option<(Uuid, Option<Uuid>, bool)>>(eid)).flatten();
        if ui.memory(|m| m.has_focus(eid)) && reached.is_some() && reached != now {
            ui.memory_mut(|m| m.surrender_focus(eid));
        }
        archforge_shell_api::panels::check_cx(cx, ui, p, pos2(left, y + 2.0), &check, &tr("Show type on this diagram"), &mut on);
        ui.ctx().accesskit_node_builder(egui_id(&check), |node| {
            node.set_role(Role::CheckBox);
            node.set_toggled(if was { Toggled::True } else { Toggled::False });
            node.set_label(fmt(&tr("Show the type of {name} on this diagram"), &[("name", &line.name)]));
        });
        if on != was {
            frame.asked.push((line.feature, Act::ShowType(on)));
        } else if ui.memory(|m| m.has_focus(eid)) {
            ui.memory_mut(|m| m.data.insert_temp(eid, now));
        }
        y += 24.0;
    }
    if let Some(drawn) = line.path_shown {
        let (was, mixed, check) = (drawn == Paths::All, drawn == Paths::Some, format!("{id}.path"));
        let mut on = was;
        let (eid, now) = (egui_id(&check), Some((frame.object, frame.diagram, drawn)));
        let reached = ui.memory_mut(|m| m.data.remove_temp::<Option<(Uuid, Option<Uuid>, Paths)>>(eid)).flatten();
        if ui.memory(|m| m.has_focus(eid)) && reached.is_some() && reached != now {
            ui.memory_mut(|m| m.surrender_focus(eid));
        }
        let label = tr("Show as path on this diagram");
        archforge_shell_api::panels::check_mixed_cx(cx, ui, p, pos2(left, y + 2.0), &check, &label, &mut on, mixed);
        ui.ctx().accesskit_node_builder(egui_id(&check), |node| {
            node.set_role(Role::CheckBox);
            node.set_toggled(match drawn {
                Paths::No => Toggled::False,
                Paths::Some => Toggled::Mixed,
                Paths::All => Toggled::True,
            });
            node.set_label(fmt(&tr("Show {name} as a path on this diagram"), &[("name", &line.name)]));
        });
        if on != was {
            frame.asked.push((line.feature, Act::ShowPath(on)));
        } else if ui.memory(|m| m.has_focus(eid)) {
            ui.memory_mut(|m| m.data.insert_temp(eid, now));
        }
        y += 24.0;
    }
    if line.marked {
        let tint = Rect::from_min_max(pos2(left - 8.0, top), pos2(left + width + 8.0, y));
        ui.painter().set(back, egui::epaint::RectShape::filled(tint, 6.0, p.accent_tint));
    }
    y + 8.0
}

/// The data values of a line a data type with attributes types (AR-949), from `y`: each under the line,
/// stood in by [`INDENT`] behind a rule, with a line for each field, `Value n` and what takes it away
/// above each where it may have several; then `Add value`, where it may have one more, or has none or
/// null. A data value deeper than [`DEEPEST`] is written as the card writes it. Gives the y under them.
#[allow(clippy::too_many_arguments, reason = "the data values are drawn at their place for their line and the frame")]
fn data(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, (left, width): (f32, f32), mut y: f32, id: &str, line: &Line, frame: &mut Frame) -> f32 {
    let held = if let State::Data(held) = &line.state { held.clone() } else { Vec::new() };
    for (place, (n, shown)) in held.iter().enumerate() {
        let within = if line.several { nth(line, place) } else { line.name.clone() };
        if line.several {
            let g = ux::galley(ui.painter(), &fmt(&tr("Value {n}"), &[("n", &(place + 1).to_string())]), types::CAPTION, p.text_muted, None);
            ui.painter().galley(pos2(left, y + 12.0 - g.size().y / 2.0), g, p.text_muted.into());
            let hint = fmt(&tr("Remove value {n} of {name}"), &[("n", &(place + 1).to_string()), ("name", &line.name)]);
            let middle = pos2(left + width - 12.0, y + 12.0);
            if icon_button(cx, ui, p, middle, &remove_id(&frame.scope, line.feature, place), (&icons::CLOSE, &hint), line.feature, frame) {
                frame.asked.push((line.feature, Act::Remove(place)));
            }
            y += 26.0;
        }
        let o = cx.session.as_ref().and_then(|s| s.doc().by_uuid(*n));
        let top = y;
        match o.filter(|_| frame.depth < DEEPEST) {
            Some(o) => {
                let subject = Subject { o, object: *n, scope: format!("{SLOT_ID}.{n}"), within: Some(within), depth: frame.depth + 1 };
                let inner = (left + INDENT, (width - INDENT).max(0.0));
                let span = Rect::from_min_max(pos2(inner.0 - 8.0, y), pos2(inner.0 + inner.1 + 8.0, y));
                let shared = std::mem::take(&mut frame.shared);
                let (under, shared) = body(cx, ui, p, (span, inner), y, None, subject, shared);
                frame.shared = shared;
                y = under;
            }
            None => y = words(ui, p, (left + INDENT, (width - INDENT).max(0.0)), y, shown),
        }
        ui.painter().vline(left + 3.0, top..=(y - 8.0).max(top), Stroke::new(2.0, p.border));
    }
    if held.is_empty() || line.more {
        let add = format!("{id}.add");
        let said = fmt(&tr("Add a value of {name}"), &[("name", &line.name)]);
        frame.unkeyed(cx, ui, egui_id(&add));
        let resp = quiet_button(cx, ui, p, pos2(left - 6.0, y - 2.0), &add, &icons::PLUS, &tr("Add value"), &said);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        if resp.clicked() {
            frame.asked.push((line.feature, Act::AddData));
        }
        y += 26.0;
    }
    y
}

/// An attribute's name and type in `r`, the whole of them on hover where they are cut, then the
/// control that says it is null and, while it has a slot, the one that clears it.
fn heading(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, id: &str, line: &Line, frame: &mut Frame) {
    let paint = ui.painter().clone();
    let mid = r.center().y;
    // Typing in the field of a null says it is no longer one, before anything is written.
    let typing = frame.was.iter().any(|e| e.feature == line.feature && !e.text.trim().is_empty());
    let on = matches!(line.state, State::Null) && !typing;
    let (fill, edge, tint) = if on { (p.accent_tint, p.accent, p.accent) } else { (p.surface, p.border, p.text_muted) };
    let null = ux::galley(&paint, "null", types::CAPTION, tint, None);
    let chip = Rect::from_min_max(pos2(r.right() - 28.0 - null.size().x - 12.0, mid - 9.0), pos2(r.right() - 28.0, mid + 9.0));
    let named = Rect::from_min_max(r.min, pos2((chip.left() - 8.0).max(r.left()), r.bottom()));
    let ink = if matches!(line.state, State::NotShown) { p.text_secondary } else { p.text };
    let name = ux::text_mid(&paint, named.left(), mid, &line.label, types::SMALL, ink, Some(named.width()));
    let room = named.right() - name.right();
    if room > 24.0 {
        ux::text_mid(&paint, name.right(), mid, &line.of_type, types::SMALL, p.text_muted, Some(room));
    }
    let whole = format!("{}{}", line.label, line.of_type);
    record_visible(ui, cx.registry, id, "row", r);
    let resp = ui.interact(named, egui_id(id), Sense::hover());
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_role(Role::Row);
        node.set_label(format!("{whole}: {}", line.state.said()));
        if line.marked {
            node.set_selected(true);
        }
    });
    if ux::galley(&paint, &whole, types::SMALL, p.text, None).size().x > named.width() {
        resp.on_hover_text(whole);
    }
    if !matches!(line.state, State::Stuck(..)) {
        paint.rect_filled(chip, 4.0, fill);
        paint.rect_stroke(chip, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        paint.galley(pos2(chip.left() + 6.0, mid - null.size().y / 2.0), null, tint.into());
        let key = format!("{id}.null");
        let said = fmt(&tr("{name} is explicitly null"), &[("name", &line.name)]);
        frame.unkeyed(cx, ui, egui_id(&key));
        let resp = control_cx(cx, ui, &key, "toggle", chip.expand2(vec2(2.0, 3.0)), true).on_hover_text(said.as_str()).accessible_name(said);
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_toggled(if on { Toggled::True } else { Toggled::False }));
        archforge_shell_api::panels::focus_ring(&paint, p, chip, 4.0, &resp);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        if resp.clicked() {
            frame.asked.push((line.feature, if on { Act::Clear } else { Act::Null }));
        }
    }
    if !matches!(line.state, State::NotShown) {
        let hint = fmt(&tr("Clear the slot of {name}"), &[("name", &line.name)]);
        if icon_button(cx, ui, p, pos2(r.right() - 12.0, mid), &format!("{id}.clear"), (&icons::TRASH, &hint), line.feature, frame) {
            frame.asked.push((line.feature, Act::Clear));
        }
    }
}

/// A quiet button of an icon alone and its hint, centred on `at`, that changes what the object has for
/// `feature`; gives whether it was clicked.
#[allow(clippy::too_many_arguments, reason = "a button is drawn at its place for its attribute and the frame's edits")]
fn icon_button(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    id: &str,
    (icon, hint): (&Icon, &str),
    feature: Uuid,
    frame: &mut Frame,
) -> bool {
    let b = Rect::from_center_size(at, vec2(24.0, 24.0));
    ux::icon_in(ui.painter(), Rect::from_center_size(at, vec2(13.0, 13.0)), icon, p.text_secondary);
    frame.unkeyed(cx, ui, egui_id(id));
    let resp = control_cx(cx, ui, id, "button", b, true).on_hover_text(hint).accessible_name(hint);
    archforge_shell_api::panels::focus_ring(ui.painter(), p, b.shrink(2.0), 4.0, &resp);
    frame.note_keyed(cx, ui, resp.id, feature);
    resp.clicked()
}

/// The select of the value at `place` in `field`, or of one more past those there are. Of an attribute's
/// one value, `not shown` is the first of its rows, which clears the slot; none while what is picked
/// replaces a read-only value. Gives the y under it.
#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place for its line, its choices and its value")]
fn picked(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, line: &Line, choices: &Choices, place: usize, frame: &mut Frame) -> f32 {
    let menu = line.menu(place);
    if line.picks_objects() && cx.panels.menu == Some(menu) {
        crate::uml_object_pick::take_keys(cx, ui);
    }
    ui.painter().rect_filled(field, 6.0, p.field);
    let id = value_id(&frame.scope, line.feature, place);
    let values = if let State::Given(values) = &line.state { values.as_slice() } else { &[] };
    let (among, adds) = (values.len() > 1, place > 0 && place >= values.len());
    let (shown, ink) = match (&line.state, values.get(place)) {
        (State::Given(_), Some((text, shown))) => (shown.clone(), if text.is_empty() { p.text_muted } else { p.text }),
        (State::Given(_), None) if !adds => (tr("No value"), p.text_muted),
        (State::Null, _) => ("null".to_string(), p.text_muted),
        (State::NotShown, _) => (tr("not shown"), p.text_muted),
        (State::Given(_) | State::ReadOnly(_) | State::Stuck(..) | State::Data(_), _) => (String::new(), p.text_muted),
    };
    let said = match &line.state {
        _ if adds => fmt(&tr("Add a value of {name}"), &[("name", &line.name)]),
        State::ReadOnly(values) => replacing(line, values).1,
        _ if among => format!("{}: {shown}", nth(line, place)),
        state => format!("{}: {}", line.name, state.said()),
    };
    frame.unkeyed(cx, ui, egui_id(&id));
    let resp = crate::uml_values::select(cx, ui, p, field, field.right() - 28.0, &id, (&shown, ink), said);
    archforge_shell_api::panels::focus_ring(ui.painter(), p, field, 6.0, &resp);
    frame.note_keyed(cx, ui, resp.id, line.feature);
    asks_menu(cx, ui, &resp, line, place, frame);
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_expanded(cx.panels.menu == Some(menu)));
    let offers_not_shown = !among && !adds && !matches!(line.state, State::ReadOnly(_));
    pick_from(cx, ui, p, field, &id, line, choices, place, offers_not_shown, frame);
    field.bottom() + 6.0
}

/// A press of `resp`, the select of the value at `place`: it closes its menu at once, and asks for it to
/// open as any click asks, so that it opens only over the values it was pressed for.
fn asks_menu(cx: &mut Ctx, ui: &egui::Ui, resp: &egui::Response, line: &Line, place: usize, frame: &mut Frame) {
    let menu = line.menu(place);
    let open = cx.panels.menu == Some(menu);
    archforge_shell_api::panels::select_pressed(cx, ui, resp, menu);
    if !open && cx.panels.menu == Some(menu) {
        cx.panels.menu = None;
        if !cx.looking_only {
            frame.asked.push((line.feature, Act::OpenMenu(menu, place)));
        }
    }
}

/// The menu a value is picked from while it is open: the object's, and the whole of what it had as
/// it opened. Choices that change meanwhile need no such check: the menu keeps the row the keys reached by
/// its text, or an object's by its id, and drops one that is gone, and a click is done only on the row and
/// the line it was pressed on.
#[derive(Clone)]
struct Opened {
    menu: MenuId,
    object: Uuid,
    feature: Uuid,
    place: usize,
    over: Seen,
}

/// Where the memory keeps [`Opened`].
const OPENED: &str = "workspace.properties.slot.opened";

/// Notes what `object` has for `feature` as the `menu` of its value at `place` opens.
fn opens(cx: &Ctx, ui: &egui::Ui, menu: MenuId, object: Uuid, feature: Uuid, place: usize) {
    let opened = Opened { menu, object, feature, place, over: Seen::of(cx, object, feature) };
    ui.memory_mut(|m| m.data.insert_temp(egui_id(OPENED), opened));
}

fn opened(ui: &egui::Ui) -> Option<Opened> {
    ui.memory(|m| m.data.get_temp::<Opened>(egui_id(OPENED)))
}

/// The open menu of `choices` the value at `place` is picked from, under `anchor`, whose control is `id`,
/// `not shown` before them where it `offers_not_shown`. It is not drawn, and so closes ([`section`]),
/// where the object's values change under it, as the place may be another value's then.
#[allow(clippy::too_many_arguments, reason = "a menu is drawn at its control for its line, its choices and its value")]
fn pick_from(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    anchor: Rect,
    id: &str,
    line: &Line,
    choices: &Choices,
    place: usize,
    offers_not_shown: bool,
    frame: &mut Frame,
) {
    let menu = line.menu(place);
    if cx.panels.menu != Some(menu) || cx.looking_only {
        return;
    }
    // Noted as it was asked for. Another value's number is the same where a number has few digits, as in a
    // browser; another object's menu closes.
    let its = |o: &Opened| (o.menu, o.object, o.feature, o.place) == (menu, frame.object, line.feature, place);
    let Some(mut opened) = opened(ui).filter(its) else { return };
    if !opened.over.holds(cx, frame.object, line.feature) {
        return;
    }
    ui.memory_mut(|m| m.data.insert_temp(egui_id(OPENED), opened));
    frame.menu_drawn = true;
    frame.under = Some(line.feature);
    let act = match choices {
        Choices::Texts(choices) => {
            let items: Vec<String> = offers_not_shown.then(|| tr("not shown")).into_iter().chain(choices.iter().cloned()).collect();
            let picked = archforge_shell_api::panels::menu_cx(cx, ui, p, anchor, id, &items);
            let choice = |i: usize| i.checked_sub(usize::from(offers_not_shown)).and_then(|i| choices.get(i));
            picked.map(|i| choice(i).map_or(Act::Clear, |choice| Act::Pick(place, choice.clone())))
        }
        Choices::Objects(of) => {
            let values = if let State::Given(values) = &line.state { values.as_slice() } else { &[] };
            let object = |(id, _): &(String, String)| Uuid::parse(id);
            let others = values.iter().enumerate().filter(|(i, _)| line.unique && *i != place);
            let taken: Vec<Uuid> = others.filter_map(|(_, value)| object(value)).collect();
            let current = values.get(place).and_then(object);
            let takes = archforge_uml::slots::candidates;
            let pick = Pick { feature: line.feature, takes, of, id, at: anchor, current, taken: &taken, offers_not_shown };
            crate::uml_object_pick::list(cx, ui, p, &pick).map(|picked| match picked {
                Picked::NotShown => Act::Clear,
                Picked::Object(id) => Act::Pick(place, id.to_string()),
            })
        }
    };
    match act {
        Some(Act::Clear) if matches!(line.state, State::NotShown) => {}
        Some(act) => frame.asked.push((line.feature, act)),
        None => {}
    }
}

/// Gives each thing typed for `feature` that none of the `held` values it has now is under, one more value
/// or one typed over a value that went, a field of its own after theirs, the keyboard going with it: an
/// agent may have added or taken some meanwhile. With none left, they start at the one field there is.
fn follow(ui: &egui::Ui, frame: &mut Frame, feature: Uuid, held: usize) {
    let Frame { was, keyed, scope, .. } = frame;
    let focused = ui.memory(egui::Memory::focused);
    let mut edits: Vec<&mut SlotEdit> = was.iter_mut().filter(|e| e.feature == feature).collect();
    // One whose value is back goes back to it, unless another is typed over that value by now.
    edits.sort_by_key(|e| (e.place != e.over, e.place));
    let (mut taken, mut after) = (Vec::new(), held..);
    for e in edits {
        let place = if e.adds || e.over >= held || taken.contains(&e.over) { after.next().unwrap_or(held) } else { e.over };
        taken.push(place);
        if e.place != place && focused == Some(egui_id(&value_id(scope, feature, e.place))) {
            refocus(ui, keyed, &value_id(scope, feature, e.place), &value_id(scope, feature, place));
        }
        e.place = place;
        if e.adds {
            e.over = place;
        }
    }
}

/// The fields from `first` of what is typed for a line past the values it has ([`follow`]), the first of
/// them in `at` and each under the one before, all `said` the same. Gives the y under them.
#[allow(clippy::too_many_arguments, reason = "the fields are drawn at their place for their line")]
fn past(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: Rect, line: &Line, first: usize, said: &str, frame: &mut Frame) -> f32 {
    let mut y = at.top();
    let mut places: Vec<usize> = frame.was.iter().filter(|e| e.feature == line.feature && e.place >= first).map(|e| e.place).collect();
    places.sort_unstable();
    for place in places {
        let at = Rect::from_min_size(pos2(at.left(), y), at.size());
        y = typed(cx, ui, p, at, line, Value { place, of: first, text: "", hint: "", said: said.to_string() }, frame);
    }
    y
}

/// What a frame drew: the object and the diagram the lines are for, the revision of the model, and the
/// lines.
struct Drawn {
    shown: (Uuid, Option<Uuid>),
    revision: Option<archforge_engine::Revision>,
    lines: Vec<Line>,
}

/// What the pointer went down on: the object and the diagram the lines were drawn for, the line, and the
/// whole of what the object had for it, which the line may cut.
#[derive(PartialEq)]
struct Pressed {
    shown: (Uuid, Option<Uuid>),
    line: Line,
    had: Had,
}

/// Takes back what a click asks of a line that is not as it was when the pointer went down: an agent may
/// change the object, the selection or the diagram in between, and what a control says then is not what
/// was pressed. So does what the keyboard or assistive technology asks of a line that is not as the frame
/// before drew it. What is typed is no such change, as a field gives up the keyboard only as the pointer
/// comes up, and is written after this. Gives whether it took any back.
fn unpressed(cx: &Ctx, ui: &egui::Ui, frame: &mut Frame, shown: (Uuid, Option<Uuid>), lines: Vec<Line>) -> bool {
    let key = egui_id(&format!("{}.pressed", frame.scope));
    let drawn = egui_id(&format!("{}.drawn", frame.scope));
    let (revision, asked) = (revision(cx), frame.asked.len());
    let now = |feature: Uuid| {
        let line = lines.iter().find(|l| l.feature == feature)?.clone();
        Some(Pressed { shown, line, had: held(cx, shown.0, feature) })
    };
    // Whether a line is as the frame before drew it, which an agent may have changed since.
    let seen = ui.memory(|m| m.data.get_temp::<std::sync::Arc<Drawn>>(drawn));
    let same = |feature: &Uuid| {
        let line = |lines: &[Line]| lines.iter().find(|l| l.feature == *feature).cloned();
        let now = line(&lines);
        seen.as_ref().is_some_and(|seen| {
            let whole = seen.revision == revision || now.as_ref().is_some_and(|line| !line.is_cut());
            seen.shown == shown && whole && line(&seen.lines) == now
        })
    };
    if ui.input(|i| i.pointer.any_pressed()) {
        let pressed = frame.under.filter(same).and_then(now).map(std::sync::Arc::new);
        ui.memory_mut(|m| m.data.insert_temp(key, pressed));
    }
    if !frame.asked.is_empty() && ui.input(|i| i.pointer.any_released()) {
        let over = ui.memory(|m| m.data.get_temp::<Option<std::sync::Arc<Pressed>>>(key)).flatten();
        frame.asked.retain(|(feature, _)| over.as_ref().is_some_and(|over| now(*feature).is_some_and(|now| now == **over)));
    } else {
        // Asked by the keyboard, whose control has lost it already where its values changed ([`Keyed`]), or
        // by assistive technology, which presses what it last read.
        let keyed = frame.keyed.as_ref().filter(|k| ui.memory(|m| m.has_focus(k.id))).map(|k| k.feature);
        frame.asked.retain(|(feature, act)| same(feature) || (keyed == Some(*feature) && !matches!(act, Act::ShowType(_) | Act::ShowPath(_))));
    }
    // A field the pointer reached holds what was not pressed, once its line changed since.
    if frame.reached
        && ui.input(|i| i.pointer.any_pressed() || i.pointer.any_released())
        && let Some(keyed) = &frame.keyed
    {
        let over = ui.memory(|m| m.data.get_temp::<Option<std::sync::Arc<Pressed>>>(key)).flatten();
        if over.is_none_or(|over| now(keyed.feature).is_none_or(|now| now != *over)) {
            ui.memory_mut(|m| m.surrender_focus(keyed.id));
        }
    }
    ui.memory_mut(|m| m.data.insert_temp(drawn, std::sync::Arc::new(Drawn { shown, revision, lines })));
    frame.asked.len() < asked
}

/// The fields or the selects of the values an attribute has, each with what takes it away when there may
/// be several, then the one of a value being added, or the control that adds it. Gives the y under them.
#[allow(clippy::too_many_arguments, reason = "the values are drawn at their place for their line")]
fn several(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    (left, width): (f32, f32),
    mut y: f32,
    id: &str,
    line: &Line,
    values: &[(String, String)],
    frame: &mut Frame,
) -> f32 {
    let room = if line.several { width - REMOVE } else { width };
    let at = |y: f32| Rect::from_min_size(pos2(left, y), vec2(room.max(0.0), FIELD));
    follow(ui, frame, line.feature, values.len());
    for (place, (text, shown)) in values.iter().enumerate() {
        if line.several {
            let n = (place + 1).to_string();
            let hint = fmt(&tr("Remove value {n} of {name}"), &[("n", &n), ("name", &line.name)]);
            let middle = pos2(left + width - 12.0, y + FIELD / 2.0);
            if icon_button(cx, ui, p, middle, &remove_id(&frame.scope, line.feature, place), (&icons::CLOSE, &hint), line.feature, frame) {
                frame.asked.push((line.feature, Act::Remove(place)));
            }
        }
        if let Some(choices) = &line.choices
            && !frame.was.iter().any(|e| e.feature == line.feature && e.place == place)
        {
            y = picked(cx, ui, p, at(y), line, choices, place, frame);
            continue;
        }
        let name = if values.len() > 1 { nth(line, place) } else { line.name.clone() };
        let hint = if text.is_empty() { shown } else { "" };
        y = typed(cx, ui, p, at(y), line, Value { place, of: values.len(), text, hint, said: format!("{name}: {shown}") }, frame);
    }
    let said = fmt(&tr("Add a value of {name}"), &[("name", &line.name)]);
    if frame.was.iter().any(|e| e.feature == line.feature) {
        y = past(cx, ui, p, at(y), line, values.len(), &said, frame);
    } else if let Some(choices) =
        line.choices.as_ref().filter(|_| line.more && line.picks_objects() && cx.panels.menu == Some(line.menu(values.len())))
    {
        y = picked(cx, ui, p, at(y), line, choices, values.len(), frame);
    } else if line.more {
        let add = format!("{id}.add");
        // What it opens is for the object and the values it was reached over.
        frame.unkeyed(cx, ui, egui_id(&add));
        let resp = quiet_button(cx, ui, p, pos2(left - 6.0, y - 2.0), &add, &icons::PLUS, &tr("Add value"), &said);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        if let Some(choices) = &line.choices {
            asks_menu(cx, ui, &resp, line, values.len(), frame);
            pick_from(cx, ui, p, at(y - 4.0), &add, line, choices, values.len(), false, frame);
        } else if resp.clicked() {
            frame.asked.push((line.feature, Act::Open));
        }
        y += 26.0;
    }
    y
}

/// What the value at `place` of an attribute of several is called.
fn nth(line: &Line, place: usize) -> String {
    fmt(&tr("{name}, value {n}"), &[("name", &line.name), ("n", &(place + 1).to_string())])
}

/// A quiet button of a label after its `icon`, its top left at `at`.
#[allow(clippy::too_many_arguments, reason = "a button is drawn at its place with its id, its label and its words")]
fn quiet_button(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, icon: &Icon, label: &str, said: &str) -> egui::Response {
    let paint = ui.painter();
    let g = ux::galley(paint, label, types::SMALL, p.text_secondary, None);
    let b = Rect::from_min_size(at, vec2(24.0 + g.size().x + 8.0, 24.0));
    ux::icon_in(paint, Rect::from_center_size(pos2(b.left() + 12.0, b.center().y), vec2(12.0, 12.0)), icon, p.text_secondary);
    paint.galley(pos2(b.left() + 24.0, b.center().y - g.size().y / 2.0), g, p.text_secondary.into());
    let resp = control_cx(cx, ui, id, "button", b, true).accessible_name(said);
    if resp.hovered() {
        paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    archforge_shell_api::panels::focus_ring(paint, p, b.shrink(1.0), 6.0, &resp);
    resp
}

/// What replaces the read-only `values` of a line says, and what assistive technology says it is: they
/// go together, those a field could hold among them.
fn replacing(line: &Line, values: &[String]) -> (String, String) {
    let (label, said) = match values.len() {
        0 | 1 => (tr("Replace…"), tr("Replace the value of {name}")),
        _ => (tr("Replace all values…"), tr("Replace all values of {name}")),
    };
    (label, fmt(&said, &[("name", &line.name)]))
}

/// Values no field holds, in an outlined box from the top of `at`, each its kind and its text, with
/// `Replace…` at its end when they may be. Gives the y under it and whether that was clicked.
#[allow(clippy::too_many_arguments, reason = "the box is drawn at its place for its line and its values")]
fn kept(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: Rect,
    id: &str,
    line: &Line,
    values: &[String],
    replaces: bool,
    frame: &mut Frame,
) -> (f32, bool) {
    let paint = ui.painter().clone();
    let text = if values.is_empty() { "—".to_string() } else { values.join("\n") };
    let g = ux::galley_rows(&paint, &text, types::SMALL, p.text_secondary, Some((at.width() - 34.0).max(0.0)), READ_ONLY_LINES);
    let foot = if replaces { 24.0 } else { 0.0 };
    let b = Rect::from_min_size(at.min, vec2(at.width(), (g.size().y + 11.0).max(FIELD) + foot));
    paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_in(&paint, Rect::from_min_size(b.min + vec2(9.0, 8.0), vec2(11.0, 12.0)), &icons::LOCK, p.text_muted);
    paint.galley(b.min + vec2(26.0, 5.5), g, p.text_secondary.into());
    let key = format!("{id}.kept");
    record_visible(ui, cx.registry, &key, "text", b);
    let said = format!("{}: {}", line.name, line.state.said());
    ui.interact(b, egui_id(&key), Sense::hover()).on_hover_text(&text).accessible_name(said);
    let mut clicked = false;
    if replaces {
        let (label, said) = replacing(line, values);
        let from = pos2(b.left() + 2.0, b.bottom() - 26.0);
        // What it opens is for the values it was reached over.
        let key = format!("{id}.replace");
        frame.unkeyed(cx, ui, egui_id(&key));
        let resp = quiet_button(cx, ui, p, from, &key, &icons::EDIT, &label, &said);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        clicked = resp.clicked();
    }
    (b.bottom() + 6.0, clicked)
}

/// A value as its field shows it.
struct Value<'a> {
    /// Its place among the fields the attribute's values have, and how many those are: a new value's
    /// field is past them.
    place: usize,
    of: usize,
    /// As it is typed, and what the field shows, muted, while that is empty.
    text: &'a str,
    hint: &'a str,
    /// What assistive technology says the field is.
    said: String,
}

/// The field in `at` of an attribute's `value`. What it holds is written as it is left
/// ([`SlotEdit`]), a refusal staying under it, and under a String's the words on its quotes while it
/// is typed in. Gives the y under it.
#[allow(clippy::too_many_arguments, reason = "a field is drawn at its place for its line, its value and the frame's edits")]
fn typed(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: Rect, line: &Line, value: Value<'_>, frame: &mut Frame) -> f32 {
    let Value { place, of, text: current, hint, said } = value;
    let id = value_id(&frame.scope, line.feature, place);
    let edit = frame.was.iter().position(|e| e.feature == line.feature && e.place == place).map(|i| frame.was.swap_remove(i));
    let mut text = edit.as_ref().map_or(current, |e| e.text.as_str()).to_string();
    let before = text.clone();
    let refused = edit.as_ref().and_then(|e| e.refused.clone());
    ui.painter().rect_filled(at, 6.0, p.field);
    let look = Field { id: &id, at, right: at.right() - 8.0, hint, refused: refused.as_deref(), said, most: usize::MAX };
    let eid = egui_id(&id);
    crate::uml_values::forget_edit_unless_focused(ui, eid);
    refuse_long_paste(cx, ui, eid, &text);
    let left = crate::uml_values::field(cx, ui, p, look, &mut text);
    frame.note_keyed(cx, ui, eid, line.feature);
    let mut under = at.bottom() + 6.0;
    if let Some(why) = &refused {
        under = crate::uml_values::refusal_under(cx, ui, p, at, &id, why);
    }
    if line.quoted && (left == Typed::Within || refused.is_some()) {
        under = words(ui, p, (at.left(), at.width()), under - 2.0, &tr(QUOTES)) + 2.0;
    }
    // Entered as it stands, a value of another type than the attribute's becomes one of it.
    if edit.is_none() && text == current && left != (Typed::Left { enter: true }) {
        return under;
    }
    let refused = refused.filter(|_| text == before);
    // A value emptied among several goes and those after it move up, but never under a pointer that is
    // down: its press may be on one of them.
    let moves = text.is_empty() && of > 1 && ui.input(|i| i.pointer.any_down());
    let stays = match left {
        Typed::Cancelled => return under,
        Typed::Left { enter: true } => false,
        Typed::Within => true,
        Typed::Away | Typed::Left { enter: false } => refused.is_some() || moves || cx.looking_only,
    };
    // Typed over what there was as the keyboard came, which is what the person saw.
    let seen = || {
        let keyed = frame.keyed.as_ref().filter(|k| k.id == eid);
        keyed.map_or_else(|| held(cx, frame.object, line.feature), |k| Had::clone(&k.seen.had))
    };
    let (over, adds, was) = edit.map_or_else(|| (place, false, seen()), |e| (e.over, e.adds, e.was));
    // One on its way to another text may say what an agent has just written: it stays the same edit.
    let unchanged = text == current && place < of && refused.is_none() && was == held(cx, frame.object, line.feature);
    let next = SlotEdit { object: frame.object, feature: line.feature, place, over, adds, was, text, refused };
    if !stays {
        frame.written.push(next);
    } else if !unchanged {
        frame.open.push(next);
    }
    under
}

/// Takes a paste into the field `id`, which holds `text`, out of the frame's events where the two, without
/// what is selected and so replaced, are longer than any value as it is typed, each of whose characters may
/// take two: the panel says so, and the clipboard has it still. A shorter one is refused as it is entered,
/// and stays in the field.
fn refuse_long_paste(cx: &mut Ctx, ui: &egui::Ui, id: egui::Id, text: &str) {
    if !ui.memory(|m| m.has_focus(id)) || !ui.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Paste(_)))) {
        return;
    }
    let most = archforge_uml::values::MAX_TEXT;
    // Read before the events are, as egui holds one lock for both.
    let range = egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|state| state.cursor.char_range());
    let selected = range.map_or(0, |range| range.primary.index.0.abs_diff(range.secondary.index.0));
    let room = (most * 2).saturating_sub(text.chars().count().saturating_sub(selected));
    let long = |event: &egui::Event| matches!(event, egui::Event::Paste(pasted) if pasted.chars().nth(room).is_some());
    if ui.input(|i| i.events.iter().any(long)) {
        ui.input_mut(|i| i.events.retain(|event| !long(event)));
        cx.panels.notice = Some(fmt(&tr(PASTE_TOO_LONG), &[("n", &most.to_string())]));
    }
}

/// What the panel lists of `object` for `feature`.
fn listed(store: &Store, object: Uuid, feature: Uuid) -> Option<Listed> {
    let (o, f) = (store.by_uuid(object)?, store.by_uuid(feature)?);
    archforge_uml::slots::listed(store, o).into_iter().find(|l| l.feature == f)
}

/// The id of the type of `feature`, when it has one.
fn type_id(store: &Store, feature: Obj) -> Option<Uuid> {
    store.get(feature, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()).and_then(|t| store.uuid(t).ok())
}

/// What `object` has for `feature`.
fn held(cx: &Ctx, object: Uuid, feature: Uuid) -> Had {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return Had::default() };
    let Some(line) = listed(store, object, feature) else { return Had::default() };
    let of_type = type_id(store, line.feature);
    let values = line.values.iter().map(|v| archforge_uml::slots::read_back_within(store, line.feature, *v, usize::MAX)).collect();
    Had { of_type, values, kept_as: line.values.iter().map(|v| store.class_of(*v).ok()).collect() }
}

/// `held` as `uml.slot.set` takes values, a data value by its id alone, which keeps it as it is (AR-949);
/// none for no slot and for null alone. None where they cannot be given again: a value only read, or
/// more values than it takes.
fn given(held: &[ReadBack]) -> Option<Vec<Json>> {
    if held == [ReadBack::Null] {
        return Some(Vec::new());
    }
    if held.len() > archforge_uml::applications::MAX_VALUES {
        return None;
    }
    let text = |v: &ReadBack| match v {
        ReadBack::Text(text) => Some(json!(text)),
        ReadBack::Object(id) => Some(json!(id.to_string())),
        ReadBack::Null => Some(Json::Null),
        ReadBack::Data(id) => Some(json!({ "id": id.to_string() })),
        ReadBack::ReadOnly(_) => None,
    };
    held.iter().map(text).collect()
}

/// [`given`] for what is typed or picked over `held`: values that cannot be given again, which only
/// *Replace…* edits, it replaces whole (AR-954).
fn given_over(held: &[ReadBack]) -> Vec<Json> {
    given(held).unwrap_or_default()
}

/// [`given`] what `had`, read from `object` for `feature` just now, holds, each value that names an
/// object by its own id, so it stays that value, its path with it, before another that names the same
/// object (AR-951).
fn given_kept(cx: &Ctx, object: Uuid, feature: Uuid, had: &Had) -> Option<Vec<Json>> {
    let mut values = given(&had.values)?;
    let store = cx.session.as_ref().map(|s| s.doc());
    if let Some((store, line)) = store.and_then(|store| Some((store, listed(store, object, feature)?))) {
        for ((value, read), v) in values.iter_mut().zip(&had.values).zip(&line.values) {
            if let (ReadBack::Object(_), Ok(id)) = (read, store.uuid(*v)) {
                *value = json!({ "id": id.to_string() });
            }
        }
    }
    Some(values)
}

/// Gives `object` the values `values` of `feature`, or clears its slot when there are none. A slot
/// that goes while it is the selection leaves the selection on its object, whose panel this is.
fn write(cx: &mut Ctx, object: Uuid, feature: Uuid, values: &[Json]) -> Result<(), String> {
    let mut params = json!({ "object": object.to_string(), "feature": feature.to_string() });
    if !values.is_empty() {
        params["values"] = json!(values);
        return run_cx(cx, "uml.slot.set", params).map(|_| ());
    }
    let selected = selected_id_cx(&cx.cx_ref());
    let goes = cx.session.as_ref().map(|s| s.doc()).is_some_and(|store| {
        let slot = selected.and_then(|id| store.by_uuid(id));
        let defines = |s: Obj| store.get(s, archforge_uml::slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref());
        slot.is_some_and(|s| {
            archforge_uml::objects::object_of(store, s).is_some_and(|o| store.uuid(o) == Ok(object)) && defines(s) == store.by_uuid(feature)
        })
    });
    if goes {
        archforge_shell_api::panels::select_element_cx(cx, object);
    }
    run_cx(cx, "uml.slot.clear", params).map(|_| ())
}

/// Whether one of the values `object` has for `feature`, at a place `among` takes, becomes another as the
/// list is written, each read by the attribute's type, which one that a file or a merge gave may not be of.
fn converts(cx: &Ctx, object: Uuid, feature: Uuid, among: impl Fn(usize) -> bool) -> bool {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return false };
    let line = listed(store, object, feature);
    line.is_some_and(|l| l.values.iter().enumerate().any(|(at, v)| among(at) && archforge_uml::slots::converts(store, l.feature, *v)))
}

/// Refuses an edit of the value at `place` of `feature` that would change another one ([`converts`]).
fn others_stay(cx: &Ctx, object: Uuid, feature: Uuid, place: usize) -> Result<(), String> {
    if converts(cx, object, feature, |at| at != place) { Err(tr(OTHER)) } else { Ok(()) }
}

/// Why what was typed was not written.
enum Unwritten {
    /// What the object has changed meanwhile: what Enter does with the text now.
    Meanwhile(&'static str),
    Refused(String),
}

impl From<String> for Unwritten {
    fn from(why: String) -> Self {
        Self::Refused(why)
    }
}

/// Whether what `edit` holds is not what the object has in `store`, so entering it changes the model or
/// is refused. Asked as each frame draws: while the text differs from the value it was typed over, that
/// one value is all that is read.
pub(crate) fn unkept(store: &Store, edit: &SlotEdit) -> bool {
    let typed = !edit.text.is_empty();
    let Some(line) = listed(store, edit.object, edit.feature) else { return typed };
    // One more is no value the object has, but for an attribute of another type it is another value.
    if edit.adds && type_id(store, line.feature) == edit.was.of_type {
        return typed;
    }
    let Some(over) = line.values.get(edit.over) else { return typed };
    let read = |v: Obj| archforge_uml::slots::read_back_within(store, line.feature, v, 0);
    // An empty text, and null, read as an empty field, and one that replaces a read-only value starts as
    // one: left so, they stay.
    let there = match read(*over) {
        ReadBack::Text(text) => text,
        ReadBack::Object(id) => id.to_string(),
        ReadBack::Null | ReadBack::ReadOnly(_) | ReadBack::Data(_) => return typed,
    };
    // Where what is typed replaces the values whole ([`given`]), it is in the place of none of them.
    let replaces =
        || line.values.len() > archforge_uml::applications::MAX_VALUES || line.values.iter().any(|v| matches!(read(*v), ReadBack::ReadOnly(_)));
    if typed {
        edit.text != there || replaces() || archforge_uml::slots::converts(store, line.feature, *over)
    } else {
        !there.is_empty() && !replaces()
    }
}

/// Writes what was typed: in its place among the values, after those there are now when it is one more,
/// and emptied, taking its value away. What the object has already is no change. Where its values no
/// longer say what they did as it was typed, as an agent may have changed them meanwhile, nothing is
/// written: which of them it was for is not known any more. Gives whether a value went.
fn commit(cx: &mut Ctx, edit: &SlotEdit) -> Result<bool, Unwritten> {
    if !cx.session.as_ref().is_some_and(|s| unkept(s.doc(), edit)) {
        return Ok(false);
    }
    let now = held(cx, edit.object, edit.feature);
    let mut values = given_kept(cx, edit.object, edit.feature, &now).unwrap_or_default();
    let had = values.len();
    // One more goes after whatever there is, but for an attribute of another type it is another value.
    let follows = edit.adds && now.of_type == edit.was.of_type && (had > 0 || now.values.is_empty());
    let place = if follows { had } else { edit.over };
    let typed = (!edit.text.is_empty()).then(|| json!(edit.text));
    if !follows && now != edit.was {
        // Entered again, it goes where its field stands now ([`done`]).
        let whole = had == 0 && !now.values.is_empty();
        return Err(Unwritten::Meanwhile(match now.values.len() {
            2.. if whole => ALL_CHANGED,
            count if whole || edit.place < count => CHANGED,
            // Typed over a value, that one is gone, whatever the type is now.
            count if now.of_type != edit.was.of_type && (count > 0 || edit.was.values.is_empty()) => RETYPED,
            _ => GONE,
        }));
    }
    if had > 0 {
        others_stay(cx, edit.object, edit.feature, place)?;
    }
    let end = (place + 1).min(had);
    values.splice(place.min(end)..end, typed);
    write(cx, edit.object, edit.feature, &values)?;
    Ok(values.len() < had)
}

/// Has what is typed for `feature` over what it had `before` go on over what the panel has just written,
/// refused or not, and so the control that has the keyboard: only a change made elsewhere is one it was not
/// typed over.
fn written_over<'a>(cx: &Ctx, edits: impl Iterator<Item = &'a mut SlotEdit>, keyed: &mut Option<Keyed>, object: Uuid, feature: Uuid, before: &Had) {
    let now = held(cx, object, feature);
    edits.filter(|e| e.feature == feature && e.was == *before).for_each(|e| e.was.clone_from(&now));
    if let Some(keyed) = keyed.as_mut().filter(|k| k.feature == feature && *k.seen.had == *before) {
        keyed.seen = Seen { at: revision(cx), had: std::sync::Arc::new(now) };
    }
}

/// Follows a value of `feature` that went from `place`: what is typed for one after it, and the
/// keyboard in its field or on what takes it away, move up with it. One typed over other values than those
/// it had `before` keeps the place it is for, as that is among those. The keyboard on what took the value
/// away goes to the field there now, so the next Enter takes no other.
#[allow(clippy::too_many_arguments, reason = "the edits and the keyboard follow a value of a frame's line")]
fn moved_up<'a>(
    ui: &egui::Ui,
    scope: &str,
    edits: impl Iterator<Item = &'a mut SlotEdit>,
    keyed: &mut Option<Keyed>,
    feature: Uuid,
    place: usize,
    before: &Had,
) {
    for e in edits.filter(|e| e.feature == feature) {
        e.place -= usize::from(e.place > place);
        e.over -= usize::from(e.over > place && (e.adds || e.was == *before));
    }
    let Some(focused) = ui.memory(egui::Memory::focused) else { return };
    let last = before.values.len().saturating_sub(2);
    let at = |id: &String| focused == egui_id(id);
    let moved = (place..=archforge_uml::applications::MAX_VALUES).find_map(|from| {
        let (field, remove) = (value_id(scope, feature, from), remove_id(scope, feature, from));
        if from == place {
            at(&remove).then(|| (remove, value_id(scope, feature, place.min(last))))
        } else if at(&field) {
            Some((field, value_id(scope, feature, from - 1)))
        } else {
            at(&remove).then(|| (remove, remove_id(scope, feature, from - 1)))
        }
    });
    if let Some((from, to)) = moved {
        refocus(ui, keyed, &from, &to);
    }
}

/// Does what `frame` left and asked; gives what is still being typed, and whether a menu opened. `diagram`
/// is the open one that shows the object.
fn done(cx: &mut Ctx, ui: &egui::Ui, frame: Frame, diagram: Option<Uuid>) -> (Vec<SlotEdit>, bool) {
    let Frame { object, scope, mut open, written, asked, mut keyed, .. } = frame;
    let (mut went, mut opened_now) = (None, false);
    let mut written = std::collections::VecDeque::from(written);
    while let Some(edit) = written.pop_front() {
        let before = held(cx, object, edit.feature);
        match commit(cx, &edit) {
            Ok(gone) => {
                cx.panels.notice = None;
                if gone {
                    moved_up(ui, &scope, open.iter_mut().chain(&mut written), &mut keyed, edit.feature, edit.over, &before);
                    went = Some((edit.feature, edit.over));
                }
                written_over(cx, open.iter_mut().chain(&mut written), &mut keyed, object, edit.feature, &before);
            }
            // Entered again, it replaces the value its field shows it over, or is one more where none is.
            Err(why) => {
                let why = match why {
                    Unwritten::Meanwhile(words) => tr(words),
                    Unwritten::Refused(why) => why,
                };
                let was = held(cx, edit.object, edit.feature);
                let over = edit.place;
                let adds = over > 0 && over >= was.values.len();
                open.push(SlotEdit { refused: Some(why), was, over, adds, ..edit });
            }
        }
    }
    for (feature, act) in asked {
        // What was typed may have cleared the slot, emptied as the click took the keyboard.
        let emptied = |cx: &Ctx| went.is_some_and(|(of, _)| of == feature) && held(cx, object, feature).values.is_empty();
        let out = match act {
            Act::OpenMenu(menu, place) => {
                // With one before it gone as the click took the keyboard, the place is another value's.
                if went.is_none_or(|(of, gone)| of != feature || gone > place) {
                    cx.panels.menu = Some(menu);
                    opened_now = true;
                    opens(cx, ui, menu, object, feature, place);
                    if menu.index_in(menus::SLOT_OBJECT).is_some() {
                        crate::uml_object_pick::open(cx);
                        let id = egui_id(&value_id(&scope, feature, place));
                        ui.memory_mut(|m| m.request_focus(id));
                        keyed = Some(Keyed { id, object, feature, seen: Seen::of(cx, object, feature) });
                    }
                    ui.ctx().request_repaint();
                }
                continue;
            }
            Act::Open => {
                let was = held(cx, object, feature);
                let place = given_over(&was.values).len();
                open.retain(|e| e.feature != feature || e.place != place);
                open.push(SlotEdit { object, feature, place, over: place, adds: place > 0, was: was.clone(), text: String::new(), refused: None });
                let id = egui_id(&value_id(&scope, feature, place));
                ui.memory_mut(|m| m.request_focus(id));
                keyed = Some(Keyed { id, object, feature, seen: Seen { at: revision(cx), had: std::sync::Arc::new(was) } });
                continue;
            }
            Act::Remove(place) => {
                // The click was on the value as it was drawn, before what was typed was written.
                let place = match went {
                    Some((of, gone)) if of == feature && gone == place => continue,
                    Some((of, gone)) if of == feature && gone < place => place - 1,
                    _ => place,
                };
                let before = held(cx, object, feature);
                let Some(mut values) = given_kept(cx, object, feature, &before) else {
                    cx.panels.notice = Some(tr(UNGIVEN));
                    continue;
                };
                if place >= values.len() {
                    continue;
                }
                values.remove(place);
                let out = others_stay(cx, object, feature, place).and_then(|()| write(cx, object, feature, &values));
                if out.is_ok() {
                    open.retain(|e| e.feature != feature || e.place != place);
                    moved_up(ui, &scope, open.iter_mut(), &mut keyed, feature, place, &before);
                    written_over(cx, open.iter_mut(), &mut keyed, object, feature, &before);
                }
                out
            }
            Act::AddData => match given(&held(cx, object, feature).values) {
                Some(mut values) => {
                    values.push(json!({ "fields": {} }));
                    write(cx, object, feature, &values)
                }
                None => Err(tr(UNGIVEN)),
            },
            Act::ShowType(on) => {
                let Some(diagram) = diagram.filter(|_| !emptied(cx)) else { continue };
                let params = json!({ "diagram": diagram.to_string(), "object": object.to_string(), "feature": feature.to_string(), "show": on });
                run_cx(cx, "uml.slot.show-type", params).map(|_| ())
            }
            Act::ShowPath(on) => {
                let Some(diagram) = diagram.filter(|_| !emptied(cx)) else { continue };
                let params = json!({ "diagram": diagram.to_string(), "object": object.to_string(), "feature": feature.to_string(), "show": on });
                run_cx(cx, "uml.slot.show-path", params).map(|_| ())
            }
            Act::Clear | Act::Null | Act::Pick(..) => {
                // Once done, it takes the place of what is typed for the value picked, or for the whole
                // attribute; refused, it takes nothing.
                let before = held(cx, object, feature);
                let (mut stay, mut picked) = (Ok(()), None);
                let values: Vec<Json> = match act {
                    Act::Pick(place, choice) => {
                        picked = Some(place);
                        let mut values = given_kept(cx, object, feature, &before).unwrap_or_default();
                        if !values.is_empty() {
                            stay = others_stay(cx, object, feature, place);
                        }
                        let end = (place + 1).min(values.len());
                        values.splice(place.min(end)..end, [json!(choice)]);
                        values
                    }
                    Act::Null => vec![Json::Null],
                    _ if emptied(cx) => {
                        open.retain(|e| e.feature != feature);
                        continue;
                    }
                    _ => Vec::new(),
                };
                let out = stay.and_then(|()| write(cx, object, feature, &values));
                if out.is_ok() {
                    open.retain(|e| e.feature != feature || picked.is_some_and(|place| e.place != place));
                    written_over(cx, open.iter_mut(), &mut keyed, object, feature, &before);
                }
                out
            }
        };
        cx.panels.notice = out.err();
    }
    ui.memory_mut(|m| m.data.insert_temp(egui_id(&format!("{scope}.keyed")), keyed));
    (open, opened_now)
}

/// Ends what is typed for an object that is neither `subject`, the selection, nor holds it as one of its
/// slots, a data value's for the object that holds it (AR-949): written where it was typed, as leaving its
/// field would, for the click that moves the selection draws the next object before the field can see it
/// lose the keyboard. What was refused goes; what is not written now is said in the panel's notice, with
/// the object's name and the text, as its field is gone. A version shown takes nothing typed for the model.
pub(crate) fn finish(cx: &mut Ctx, subject: Option<Uuid>) {
    let Some(uml) = uml_mut(cx.notation_states).filter(|uml| !uml.slots.is_empty()) else { return };
    let typed = std::mem::take(&mut uml.slots);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let holds = |s: Obj| archforge_uml::objects::object_of(store, s).and_then(|o| store.uuid(o).ok());
    let object = subject.and_then(|id| store.by_uuid(id).and_then(holds).or(Some(id)));
    let gone = |e: &SlotEdit| store.by_uuid(e.object).is_none();
    let holder = |e: &SlotEdit| store.by_uuid(e.object).map(|o| archforge_uml::data_values::root(store, o)).and_then(|o| store.uuid(o).ok());
    let (stay, left): (Vec<_>, Vec<_>) = typed.into_iter().partition(|e| holder(e) == object && !gone(e));
    let left: Vec<(bool, SlotEdit)> = left.into_iter().map(|e| (gone(&e), e)).collect();
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.slots = stay;
    }
    let mut unwritten = Vec::new();
    let writes = !cx.looking_only;
    for (gone, edit) in left.into_iter().filter(|(_, e)| writes && e.refused.is_none()) {
        let text = [("text", edit.text.as_str())];
        if gone {
            unwritten.extend((!edit.text.is_empty()).then(|| fmt(&tr(OBJECT_GONE), &text)));
        } else if let Err(why) = commit(cx, &edit) {
            let why = match why {
                Unwritten::Meanwhile(_) => fmt(&tr(LOST), &text),
                Unwritten::Refused(why) => why,
            };
            unwritten.push(archforge_shell_api::panels::refused_on_cx(&cx.cx_ref(), edit.object, why));
        }
    }
    if !unwritten.is_empty() {
        cx.panels.notice = Some(unwritten.join(" "));
    }
}

/// The words this module hands to `tr` by a name rather than a literal, for the catalogue's coverage
/// test.
#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    [QUOTES, LEFT_OVER, SEVERAL, GONE, OTHER, LOST, CHANGED, ALL_CHANGED, RETYPED, OBJECT_GONE, UNGIVEN, PASTE_TOO_LONG, MEANWHILE].into_iter()
}
