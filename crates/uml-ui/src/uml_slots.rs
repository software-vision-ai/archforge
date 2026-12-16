//! An object's Slots in its Properties (AR-954): every attribute its classifiers have or inherit, a
//! line each in the order of [`archforge_uml::slots::listed`], filled or left out one by one, so the
//! object shows only what matters about it. A line says the attribute's name, `^` before an
//! inherited one as its card writes it, and its type, then holds the control that gives its value: a
//! select for a Boolean or an enumeration's literal, a field for any other, one of them for each of
//! several values. What the object has is one of five states ([`State`]), told apart where the value stands
//! and in what assistive technology says: left out, `not shown`; null, which has a control of its
//! own, as no text says it; a value; a value no text gives back, read only until it is replaced; and
//! a slot that can only be cleared, left over for an attribute its classifiers no longer have, or one
//! of two a merge gave it. While a diagram that shows the object is open, a check for each slot has
//! the object's card there write the attribute's type.
//!
//! Each change is one undo step of `uml.slot.set`, `uml.slot.clear` or `uml.slot.show-type`. What is
//! typed ([`SlotEdit`]) is written by Enter or as the keyboard leaves its field, given up by Escape,
//! and kept in its field with the reason under it when it is refused. Text typed under a selection
//! that moved on is written where it was typed ([`finish`]), never on the object shown next.

use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::slots::Listed;
use archforge_uml::values::{Held, ReadOnly, ValueForm};
use egui::accesskit::{Role, Toggled};
use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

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
/// `.type`.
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

/// A value typed and not yet written: the object and the attribute it is typed for, the values the object
/// had then, the selection it was typed under, and why it was refused, when it was.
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
    pub selection: Option<Uuid>,
    pub text: String,
    pub refused: Option<String>,
}

/// What an object has for an attribute as an edit compares it: its values, the metaclass each is kept as,
/// and the attribute's type, as the same text is another value of another type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Had {
    pub of_type: Option<Uuid>,
    pub values: Vec<Held>,
    pub kept_as: Vec<Option<archforge_mof::ClassId>>,
}

/// Drops what is typed for an object the store no longer has; for an attribute it no longer has, the
/// object's panel says what was not written.
pub(crate) fn retain_valid(edits: &mut Vec<SlotEdit>, store: &Store) {
    edits.retain(|e| store.by_uuid(e.object).is_some());
}

/// What an object has for an attribute.
#[derive(Clone, PartialEq)]
enum State {
    /// No slot: the attribute is left out.
    NotShown,
    Null,
    /// Values given again as they are typed, each with how a card writes it.
    Given(Vec<(String, String)>),
    /// Values of which one at least no text gives back: they are replaced whole.
    ReadOnly(Vec<String>),
    /// A slot, or several, that can only be cleared, and why.
    Stuck(Vec<String>, String),
}

impl State {
    fn of(store: &Store, l: &Listed) -> State {
        let most = archforge_uml::values::MAX_TEXT;
        let shown = |v: Obj| archforge_uml::values::show_within(store, v, most);
        let held: Vec<(Held, String)> = l.values.iter().map(|v| (archforge_uml::values::held_within(store, *v, most), shown(*v))).collect();
        let whole = |(held, shown): &(Held, String)| match held {
            Held::ReadOnly(ReadOnly { kind, text }) if text.is_empty() => kind.clone(),
            Held::ReadOnly(ReadOnly { kind, text }) => format!("{kind} · {text}"),
            Held::Null | Held::Text(_) => shown.clone(),
        };
        let cut = |v: String| v.chars().take(most).collect::<String>();
        let said = || held.iter().map(|v| cut(whole(v))).collect();
        if !l.slottable {
            return State::Stuck(said(), tr(LEFT_OVER));
        }
        match (l.slots.len(), held.as_slice()) {
            (0, _) => State::NotShown,
            (1, [(Held::Null, _)]) => State::Null,
            (1, _) if held.iter().any(|(v, _)| matches!(v, Held::ReadOnly(_))) => State::ReadOnly(said()),
            (1, _) => {
                let typed = |v| if let Held::Text(text) = v { text } else { String::new() };
                State::Given(held.into_iter().map(|(v, shown)| (typed(v), shown)).collect())
            }
            (n, _) => State::Stuck(said(), fmt(&tr(SEVERAL), &[("n", &n.to_string())])),
        }
    }

    /// The state in words, as a screen reader says it of the whole attribute.
    fn said(&self) -> String {
        match self {
            State::NotShown => tr("not shown"),
            State::Null => tr("explicitly null"),
            State::Given(values) if values.is_empty() => tr("No value"),
            State::Given(values) => values.iter().map(|(_, shown)| shown.as_str()).collect::<Vec<_>>().join(", "),
            State::ReadOnly(values) => fmt(&tr("read only, {value}"), &[("value", &values.join(", "))]),
            State::Stuck(values, why) => format!("{}. {why}", values.join(", ")),
        }
    }
}

/// An attribute as its line shows it.
#[derive(Clone, PartialEq)]
struct Line {
    feature: Uuid,
    /// The number of the attribute's menus ([`Line::menu`]), its own wherever its line is.
    menus: usize,
    name: String,
    /// Its name and its type as a card writes them: `^age`, ` : Integer`.
    label: String,
    of_type: String,
    type_id: Option<Uuid>,
    state: State,
    /// What each of its values is picked from, when it is ([`crate::uml_values::choices`]).
    choices: Option<Vec<String>>,
    /// Whether it may have several values, and whether it may have one more.
    several: bool,
    more: bool,
    /// Whether its values are Strings, whose quotes are part of them.
    quoted: bool,
    /// Whether its slot is the element selected.
    marked: bool,
    /// Whether the open diagram shows its type, while one shows the object.
    type_shown: Option<bool>,
}

impl Line {
    /// The menu the value at `place` is picked from.
    fn menu(&self, place: usize) -> MenuId {
        menus::SLOT_VALUE.at(pair(self.menus, place))
    }
}

/// The lines of the object `o`, read for `diagram` when one that shows the object is open.
fn lines(store: &Store, o: Obj, diagram: Option<Obj>, selected: Option<Obj>) -> Vec<Line> {
    let line = |l: Listed| {
        let f = l.feature;
        let name = archforge_core::name_of(store, f);
        let ty = store.get(f, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()).filter(|t| store.is_alive(*t));
        let of_type = ty.map(|t| format!(" : {}", archforge_core::name_of(store, t))).unwrap_or_default();
        let upper = archforge_uml::modifiers::bounds(store, f).1;
        let held = l.values.len();
        let state = State::of(store, &l);
        Some(Line {
            feature: store.uuid(f).ok()?,
            menus: usize::try_from(f.0).ok()?,
            label: format!("{}{name}", if l.inherited { "^" } else { "" }),
            name,
            choices: crate::uml_values::choices(store, f),
            several: upper != Some(1) || held > 1,
            more: held < archforge_uml::applications::MAX_VALUES && upper.is_none_or(|u| u64::try_from(held).is_ok_and(|n| n < u)),
            quoted: archforge_uml::values::form_of(store, f) == ValueForm::String,
            marked: selected.is_some_and(|s| l.slots.contains(&s)),
            type_shown: diagram
                .filter(|_| !of_type.is_empty() && !matches!(state, State::NotShown | State::Stuck(..)))
                .map(|d| !archforge_uml::slot_types::shown_among(store, d, &l.slots).is_empty()),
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
    /// Has the value picked at a place, or as one more where there is none.
    Pick(usize, String),
    /// Takes the value at a place away.
    Remove(usize),
    /// Opens a field for one more value, or for what replaces a read-only one.
    Open,
    ShowType(bool),
}

/// What the section's controls leave and ask this frame. It is done once they are all drawn, so each
/// was drawn for the values the others show: what was typed is written first, then the click that
/// took the keyboard from it is done.
struct Frame {
    object: Uuid,
    selection: Option<Uuid>,
    /// What was being typed as the frame began, each taken by the field that shows it.
    was: Vec<SlotEdit>,
    /// What is still being typed, or was refused.
    open: Vec<SlotEdit>,
    written: Vec<SlotEdit>,
    asked: Vec<(Uuid, Act)>,
    /// The attribute whose line the pointer is on, or whose menu is open.
    under: Option<Uuid>,
}

/// The Slots section of the object `o` at `y`, titled `Slots · n`, `n` the slots it has; gives the y
/// under it.
pub(crate) fn section(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, object: Uuid) -> f32 {
    let selection = selected_id_cx(&cx.cx_ref());
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let diagram = open.filter(|(_, d)| archforge_uml::figures::shows(store, *d, o));
    let lines = lines(store, o, diagram.map(|(_, d)| d), selection.and_then(|id| store.by_uuid(id)));
    let title = fmt(&tr("Slots · {n}"), &[("n", &archforge_uml::objects::slots(store, o).len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    if lines.is_empty() {
        y = words(ui, p, (left, width), y + 4.0, &tr("No classifier gives the object an attribute yet.")) + 10.0;
    }
    let was = uml_mut(cx.notation_states).map(|uml| std::mem::take(&mut uml.slots)).unwrap_or_default();
    if cx.panels.menu.is_none_or(|m| m.index_in(menus::SLOT_VALUE).is_none()) {
        ui.memory_mut(|m| m.data.remove::<Opened>(egui_id(OPENED)));
    }
    let mut frame = Frame { object, selection, was, open: Vec::new(), written: Vec::new(), asked: Vec::new(), under: None };
    for line in &lines {
        let top = y;
        y = attribute(cx, ui, p, (left, width), y, line, &mut frame);
        let on = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), y));
        if frame.under.is_none() && ui.input(|i| i.pointer.interact_pos().is_some_and(|at| on.contains(at))) {
            frame.under = Some(line.feature);
        }
    }
    unpressed(cx, ui, &mut frame, (object, diagram.map(|(id, _)| id)), lines);
    // What no field shows any more, as its attribute takes no typed value now: the panel says it.
    let lost = frame.was.drain(..).find(|e| !e.text.is_empty()).filter(|_| !cx.looking_only);
    let open = done(cx, ui, frame, diagram.map(|(id, _)| id));
    if let Some(edit) = lost {
        cx.panels.notice = Some(fmt(&tr(LOST), &[("text", &edit.text)]));
    }
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.slots = open;
    }
    cx.registry.reach_past(y);
    y
}

/// A muted line of words at `y`, wrapped; gives the y under it.
fn words(ui: &egui::Ui, p: &Palette, (left, width): (f32, f32), y: f32, text: &str) -> f32 {
    let g = ux::galley_rows(ui.painter(), text, types::CAPTION, p.text_muted, Some(width), 6);
    let tall = g.size().y;
    ui.painter().galley(pos2(left, y), g, p.text_muted.into());
    y + tall + 4.0
}

/// The id of the value at `place` of `feature`.
fn value_id(feature: Uuid, place: usize) -> String {
    format!("{SLOT_ID}.{feature}.value.{place}")
}

/// An attribute's line at `y`: its name and type with its null and clear controls, then its value's
/// control, on the accent's tint while its slot is selected. Gives the y under it.
fn attribute(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, (left, width): (f32, f32), top: f32, line: &Line, frame: &mut Frame) -> f32 {
    let back = ui.painter().add(egui::Shape::Noop);
    let id = format!("{SLOT_ID}.{}", line.feature);
    heading(cx, ui, p, Rect::from_min_size(pos2(left, top), vec2(width, LABEL)), &id, line, frame);
    let mut y = top + LABEL;
    let at = |y: f32| Rect::from_min_size(pos2(left, y), vec2(width, FIELD));
    let menu = line.menu(0);
    // What is typed as the attribute becomes one that is picked keeps its field until it is entered or
    // given up, and the select comes after it.
    let typing = frame.was.iter().any(|e| e.feature == line.feature);
    match (&line.state, &line.choices) {
        (State::Stuck(values, why), _) => {
            y = kept(cx, ui, p, at(y), &id, line, values, false).0;
            ux::icon_in(ui.painter(), Rect::from_min_size(pos2(left, y + 2.0), vec2(12.0, 12.0)), &icons::WARNING, p.warning);
            y = words(ui, p, (left + 18.0, (width - 18.0).max(0.0)), y, why) + 2.0;
        }
        (State::ReadOnly(values), choices) => {
            let picking = choices.is_some() && cx.panels.menu == Some(menu);
            let (under, replace) = kept(cx, ui, p, at(y), &id, line, values, !typing && !picking);
            y = under;
            match choices {
                Some(choices) if picking => y = picked(cx, ui, p, at(y), line, choices, 0, frame),
                Some(_) if replace => cx.panels.menu = Some(menu),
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
            follow(ui, &mut frame.was, line.feature, 0);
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
        archforge_shell_api::panels::check_cx(cx, ui, p, pos2(left, y + 2.0), &check, &tr("Show type on this diagram"), &mut on);
        ui.ctx().accesskit_node_builder(egui_id(&check), |node| {
            node.set_role(Role::CheckBox);
            node.set_toggled(if was { Toggled::True } else { Toggled::False });
            node.set_label(fmt(&tr("Show the type of {name} on this diagram"), &[("name", &line.name)]));
        });
        if on != was {
            frame.asked.push((line.feature, Act::ShowType(on)));
        }
        y += 24.0;
    }
    if line.marked {
        let tint = Rect::from_min_max(pos2(left - 8.0, top), pos2(left + width + 8.0, y));
        ui.painter().set(back, egui::epaint::RectShape::filled(tint, 6.0, p.accent_tint));
    }
    y + 8.0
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
        let resp = control_cx(cx, ui, &key, "toggle", chip.expand2(vec2(2.0, 3.0)), true).on_hover_text(said.as_str()).accessible_name(said);
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_toggled(if on { Toggled::True } else { Toggled::False }));
        if resp.clicked() {
            frame.asked.push((line.feature, if on { Act::Clear } else { Act::Null }));
        }
    }
    if !matches!(line.state, State::NotShown) {
        let hint = fmt(&tr("Clear the slot of {name}"), &[("name", &line.name)]);
        if icon_button(cx, ui, p, pos2(r.right() - 12.0, mid), &format!("{id}.clear"), &icons::TRASH, &hint) {
            frame.asked.push((line.feature, Act::Clear));
        }
    }
}

/// A quiet button of `icon` alone, centred on `at`; gives whether it was clicked.
fn icon_button(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, icon: &Icon, hint: &str) -> bool {
    let b = Rect::from_center_size(at, vec2(24.0, 24.0));
    ux::icon_in(ui.painter(), Rect::from_center_size(at, vec2(13.0, 13.0)), icon, p.text_secondary);
    control_cx(cx, ui, id, "button", b, true).on_hover_text(hint).accessible_name(hint).clicked()
}

/// The select of the value at `place` in `field`. Of an attribute's one value, `not shown` is the first
/// of its rows, which clears the slot; none while what is picked replaces a read-only value. Gives the
/// y under it.
#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place for its line, its choices and its value")]
fn picked(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, line: &Line, choices: &[String], place: usize, frame: &mut Frame) -> f32 {
    ui.painter().rect_filled(field, 6.0, p.field);
    let id = value_id(line.feature, place);
    let one = |text: &str, shown: &str| (shown.to_string(), if text.is_empty() { p.text_muted } else { p.text });
    let (shown, ink) = match &line.state {
        State::Given(values) => values.get(place).map_or_else(|| (tr("No value"), p.text_muted), |(text, shown)| one(text, shown)),
        State::Null => ("null".to_string(), p.text_muted),
        State::NotShown => (tr("not shown"), p.text_muted),
        State::ReadOnly(_) | State::Stuck(..) => (String::new(), p.text_muted),
    };
    let among = matches!(&line.state, State::Given(values) if values.len() > 1);
    let said = if among { format!("{}: {shown}", nth(line, place)) } else { format!("{}: {}", line.name, line.state.said()) };
    let resp = crate::uml_values::select(cx, ui, p, field, field.right() - 28.0, &id, (&shown, ink), said);
    archforge_shell_api::panels::focus_ring(ui.painter(), p, field, 6.0, &resp);
    archforge_shell_api::panels::select_pressed(cx, ui, &resp, line.menu(place));
    let leaves = !among && !matches!(line.state, State::ReadOnly(_));
    pick_from(cx, ui, p, field, &id, line, choices, place, leaves, frame);
    field.bottom() + 6.0
}

/// The menu a value is picked from while it is open: the object's, and what the attribute had as
/// it opened. Choices that change meanwhile need no such check: the menu keeps the row the keys reached by
/// its text, and drops one that is gone, and a click is done only on the line it was pressed on.
#[derive(Clone)]
struct Opened {
    object: Uuid,
    menu: MenuId,
    over: State,
    of_type: Option<Uuid>,
}

/// Where the memory keeps [`Opened`].
const OPENED: &str = "workspace.properties.slot.opened";

/// The open menu of `choices` the value at `place` is picked from, under `anchor`, whose control is `id`,
/// `not shown` before them where it `leaves` the slot out. It closes where the object's values change under
/// it, as the place may be another value's then.
#[allow(clippy::too_many_arguments, reason = "a menu is drawn at its control for its line, its choices and its value")]
fn pick_from(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    anchor: Rect,
    id: &str,
    line: &Line,
    choices: &[String],
    place: usize,
    leaves: bool,
    frame: &mut Frame,
) {
    let menu = line.menu(place);
    if cx.panels.menu != Some(menu) {
        return;
    }
    let opened = ui.memory(|m| m.data.get_temp::<Opened>(egui_id(OPENED)));
    match opened.filter(|o| (o.object, o.menu) == (frame.object, menu)) {
        Some(opened) if opened.over != line.state || opened.of_type != line.type_id => {
            cx.panels.menu = None;
            return;
        }
        Some(_) => {}
        None => {
            let opened = Opened { object: frame.object, menu, over: line.state.clone(), of_type: line.type_id };
            ui.memory_mut(|m| m.data.insert_temp(egui_id(OPENED), opened));
        }
    }
    frame.under = Some(line.feature);
    let first = usize::from(leaves);
    let items: Vec<String> = leaves.then(|| tr("not shown")).into_iter().chain(choices.iter().cloned()).collect();
    if let Some(i) = archforge_shell_api::panels::menu_cx(cx, ui, p, anchor, id, &items) {
        match i.checked_sub(first).and_then(|i| choices.get(i)) {
            Some(choice) => frame.asked.push((line.feature, Act::Pick(place, choice.clone()))),
            None if !matches!(line.state, State::NotShown) => frame.asked.push((line.feature, Act::Clear)),
            None => {}
        }
    }
}

/// Gives each thing typed for `feature` that none of the `held` values it has now is under, one more value
/// or one typed over a value that went, a field of its own after theirs, the keyboard going with it: an
/// agent may have added or taken some meanwhile. With none left, they start at the one field there is.
fn follow(ui: &egui::Ui, was: &mut [SlotEdit], feature: Uuid, held: usize) {
    let focused = ui.memory(egui::Memory::focused);
    let mut edits: Vec<&mut SlotEdit> = was.iter_mut().filter(|e| e.feature == feature).collect();
    // One whose value is back goes back to it, unless another is typed over that value by now.
    edits.sort_by_key(|e| (e.place != e.over, e.place));
    let (mut taken, mut after) = (Vec::new(), held..);
    for e in edits {
        let place = if e.adds || e.over >= held || taken.contains(&e.over) { after.next().unwrap_or(held) } else { e.over };
        taken.push(place);
        if e.place != place && focused == Some(egui_id(&value_id(feature, e.place))) {
            ui.memory_mut(|m| m.request_focus(egui_id(&value_id(feature, place))));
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

/// What a frame drew: the object and the diagram the lines are for, and the lines.
type Drawn = ((Uuid, Option<Uuid>), Vec<Line>);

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
/// was pressed. What is typed is no such change, as a field gives up the keyboard only as the pointer
/// comes up, and is written after this.
fn unpressed(cx: &Ctx, ui: &egui::Ui, frame: &mut Frame, shown: (Uuid, Option<Uuid>), lines: Vec<Line>) {
    let key = egui_id(&format!("{SLOT_ID}.pressed"));
    let drawn = egui_id(&format!("{SLOT_ID}.drawn"));
    let now = |feature: Uuid| {
        let line = lines.iter().find(|l| l.feature == feature)?.clone();
        Some(Pressed { shown, line, had: held(cx, shown.0, feature) })
    };
    if ui.input(|i| i.pointer.any_pressed()) {
        // The pointer went down on what the frame before drew, which an agent may have changed since.
        let seen = ui.memory(|m| m.data.get_temp::<std::sync::Arc<Drawn>>(drawn));
        let same = |feature: &Uuid| {
            let line = |lines: &[Line]| lines.iter().find(|l| l.feature == *feature).cloned();
            seen.is_some_and(|seen| seen.0 == shown && line(&seen.1) == line(&lines))
        };
        let pressed = frame.under.filter(same).and_then(now).map(std::sync::Arc::new);
        ui.memory_mut(|m| m.data.insert_temp(key, pressed));
    }
    if !frame.asked.is_empty() && ui.input(|i| i.pointer.any_released()) {
        let over = ui.memory(|m| m.data.get_temp::<Option<std::sync::Arc<Pressed>>>(key)).flatten();
        frame.asked.retain(|(feature, _)| over.as_ref().is_some_and(|over| now(*feature).is_some_and(|now| now == **over)));
    }
    ui.memory_mut(|m| m.data.insert_temp(drawn, std::sync::Arc::new((shown, lines))));
}

/// The fields of the values an attribute has, each with what takes it away when there may be several,
/// then the field of one being added, or the control that adds it. Gives the y under them.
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
    follow(ui, &mut frame.was, line.feature, values.len());
    for (place, (text, shown)) in values.iter().enumerate() {
        if line.several {
            let n = (place + 1).to_string();
            let hint = fmt(&tr("Remove value {n} of {name}"), &[("n", &n), ("name", &line.name)]);
            let middle = pos2(left + width - 12.0, y + FIELD / 2.0);
            if icon_button(cx, ui, p, middle, &format!("{}.remove", value_id(line.feature, place)), &icons::CLOSE, &hint) {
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
    } else if line.more {
        let add = format!("{id}.add");
        let resp = quiet_button(cx, ui, p, pos2(left - 6.0, y - 2.0), &add, &icons::PLUS, &tr("Add value"), &said);
        if let Some(choices) = &line.choices {
            archforge_shell_api::panels::select_pressed(cx, ui, &resp, line.menu(values.len()));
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
fn kept(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, id: &str, line: &Line, values: &[String], replaces: bool) -> (f32, bool) {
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
        clicked = quiet_button(cx, ui, p, from, &format!("{id}.replace"), &icons::EDIT, &label, &said).clicked();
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
    let id = value_id(line.feature, place);
    let edit = frame.was.iter().position(|e| e.feature == line.feature && e.place == place).map(|i| frame.was.swap_remove(i));
    let mut text = edit.as_ref().map_or(current, |e| e.text.as_str()).to_string();
    let before = text.clone();
    let refused = edit.as_ref().and_then(|e| e.refused.clone());
    ui.painter().rect_filled(at, 6.0, p.field);
    let look = Field { id: &id, at, right: at.right() - 8.0, hint, refused: refused.is_some(), said, escapes: true };
    let left = crate::uml_values::field(cx, ui, p, look, &mut text);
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
    let unchanged = text == current && place < of && refused.is_none();
    let (over, adds, was) = edit.map_or_else(|| (place, false, held(cx, frame.object, line.feature)), |e| (e.over, e.adds, e.was));
    let next = SlotEdit { object: frame.object, feature: line.feature, place, over, adds, was, selection: frame.selection, text, refused };
    if !stays {
        frame.written.push(next);
    } else if !unchanged {
        frame.open.push(next);
    }
    under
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
    let values = line.values.iter().map(|v| archforge_uml::values::held(store, *v)).collect();
    Had { of_type, values, kept_as: line.values.iter().map(|v| store.class_of(*v).ok()).collect() }
}

/// `held` as `uml.slot.set` takes values; none for no slot, for null alone and for a read-only value,
/// which what is typed replaces whole.
fn given(held: &[Held]) -> Vec<Option<String>> {
    if held == [Held::Null] {
        return Vec::new();
    }
    let text = |v: &Held| match v {
        Held::Text(text) => Some(Some(text.clone())),
        Held::Null => Some(None),
        Held::ReadOnly(_) => None,
    };
    held.iter().map(text).collect::<Option<_>>().unwrap_or_default()
}

/// Gives `object` the values `values` of `feature`, or clears its slot when there are none. A slot
/// that goes while it is the selection leaves the selection on its object, whose panel this is.
fn write(cx: &mut Ctx, object: Uuid, feature: Uuid, values: &[Option<String>]) -> Result<(), String> {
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

/// Writes what was typed: in its place among the values, after those there are now when it is one more,
/// and emptied, taking its value away. What the object has already is no change. Where its values no
/// longer say what they did as it was typed, as an agent may have changed them meanwhile, nothing is
/// written: which of them it was for is not known any more. Gives whether a value went.
fn commit(cx: &mut Ctx, edit: &SlotEdit) -> Result<bool, String> {
    let now = held(cx, edit.object, edit.feature);
    let mut values = given(&now.values);
    let had = values.len();
    // One more goes after whatever there is, but for an attribute of another type it is another value.
    let follows = edit.adds && now.of_type == edit.was.of_type && (had > 0 || now.values.is_empty());
    let place = if follows { had } else { edit.over };
    let typed = (!edit.text.is_empty()).then(|| Some(edit.text.clone()));
    // An empty text, and null, read as an empty field: left so, they stay.
    if typed.is_none() && values.get(place).is_some_and(|v| v.as_deref().unwrap_or_default().is_empty()) {
        return Ok(false);
    }
    if values.get(place) == typed.as_ref() && !converts(cx, edit.object, edit.feature, |at| at == place) {
        return Ok(false);
    }
    if !follows && now != edit.was {
        return Err(tr(if edit.over < now.values.len() || now.of_type != edit.was.of_type { CHANGED } else { GONE }));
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
/// refused or not: only a change made elsewhere is one it was not typed over.
fn written_over<'a>(cx: &Ctx, edits: impl Iterator<Item = &'a mut SlotEdit>, object: Uuid, feature: Uuid, before: &Had) {
    let now = held(cx, object, feature);
    edits.filter(|e| e.feature == feature && e.was == *before).for_each(|e| e.was.clone_from(&now));
}

/// Follows a value of `feature` that went from `place`: what is typed for one after it, and the
/// keyboard in its field, move up with it. One typed over other values than those it had `before` keeps
/// the place it is for, as that is among those.
fn moved_up<'a>(ui: &egui::Ui, edits: impl Iterator<Item = &'a mut SlotEdit>, feature: Uuid, place: usize, before: &Had) {
    for e in edits.filter(|e| e.feature == feature) {
        e.place -= usize::from(e.place > place);
        e.over -= usize::from(e.over > place && (e.adds || e.was == *before));
    }
    let held = ui.memory(egui::Memory::focused);
    let after = (place + 1..=archforge_uml::applications::MAX_VALUES).find(|at| held == Some(egui_id(&value_id(feature, *at))));
    if let Some(at) = after {
        ui.memory_mut(|m| m.request_focus(egui_id(&value_id(feature, at - 1))));
    }
}

/// Does what `frame` left and asked; gives what is still being typed. `diagram` is the open one that
/// shows the object.
fn done(cx: &mut Ctx, ui: &egui::Ui, frame: Frame, diagram: Option<Uuid>) -> Vec<SlotEdit> {
    let Frame { object, selection, mut open, written, asked, .. } = frame;
    let mut went = None;
    let mut written = std::collections::VecDeque::from(written);
    while let Some(edit) = written.pop_front() {
        let before = held(cx, object, edit.feature);
        match commit(cx, &edit) {
            Ok(gone) => {
                cx.panels.notice = None;
                if gone {
                    moved_up(ui, open.iter_mut().chain(&mut written), edit.feature, edit.over, &before);
                    went = Some((edit.feature, edit.over));
                }
                written_over(cx, open.iter_mut().chain(&mut written), object, edit.feature, &before);
            }
            // Entered again, it replaces what it was refused over, or is one more where nothing is there.
            Err(why) => {
                let was = held(cx, edit.object, edit.feature);
                let over = if edit.over < was.values.len() { edit.over } else { edit.place };
                let adds = over > 0 && over >= was.values.len();
                open.push(SlotEdit { refused: Some(why), was, over, adds, ..edit });
            }
        }
    }
    for (feature, act) in asked {
        // What was typed may have cleared the slot, emptied as the click took the keyboard.
        let emptied = |cx: &Ctx| went.is_some_and(|(of, _)| of == feature) && held(cx, object, feature).values.is_empty();
        let out = match act {
            Act::Open => {
                let was = held(cx, object, feature);
                let place = given(&was.values).len();
                open.retain(|e| e.feature != feature || e.place != place);
                open.push(SlotEdit { object, feature, place, over: place, adds: place > 0, was, selection, text: String::new(), refused: None });
                ui.memory_mut(|m| m.request_focus(egui_id(&value_id(feature, place))));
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
                let mut values = given(&before.values);
                if place >= values.len() {
                    continue;
                }
                values.remove(place);
                let out = others_stay(cx, object, feature, place).and_then(|()| write(cx, object, feature, &values));
                if out.is_ok() {
                    open.retain(|e| e.feature != feature || e.place != place);
                    moved_up(ui, open.iter_mut(), feature, place, &before);
                    written_over(cx, open.iter_mut(), object, feature, &before);
                }
                out
            }
            Act::ShowType(on) => {
                let Some(diagram) = diagram.filter(|_| !emptied(cx)) else { continue };
                let params = json!({ "diagram": diagram.to_string(), "object": object.to_string(), "feature": feature.to_string(), "show": on });
                run_cx(cx, "uml.slot.show-type", params).map(|_| ())
            }
            Act::Clear | Act::Null | Act::Pick(..) => {
                // Once done, it takes the place of what is typed for the value picked, or for the whole
                // attribute; refused, it takes nothing.
                let before = held(cx, object, feature);
                let (mut stay, mut picked) = (Ok(()), None);
                let values: Vec<Option<String>> = match act {
                    Act::Pick(place, choice) => {
                        picked = Some(place);
                        let mut values = given(&before.values);
                        if !values.is_empty() {
                            stay = others_stay(cx, object, feature, place);
                        }
                        let end = (place + 1).min(values.len());
                        values.splice(place.min(end)..end, [Some(choice)]);
                        values
                    }
                    Act::Null => vec![None],
                    _ if emptied(cx) => {
                        open.retain(|e| e.feature != feature);
                        continue;
                    }
                    _ => Vec::new(),
                };
                let out = stay.and_then(|()| write(cx, object, feature, &values));
                if out.is_ok() {
                    open.retain(|e| e.feature != feature || picked.is_some_and(|place| e.place != place));
                    written_over(cx, open.iter_mut(), object, feature, &before);
                }
                out
            }
        };
        cx.panels.notice = out.err();
    }
    open
}

/// Ends what is typed under a selection that is no longer `subject`: written where it was typed, as
/// leaving its field would, for the click that moves the selection draws the next object before the
/// field can see it lose the keyboard. What was refused goes; what is refused now is said in the
/// panel's notice, with the object's name. A version shown takes nothing typed for the model.
pub(crate) fn finish(cx: &mut Ctx, subject: Option<Uuid>) {
    let Some(uml) = uml_mut(cx.notation_states) else { return };
    let (left, stay) = std::mem::take(&mut uml.slots).into_iter().partition::<Vec<_>, _>(|e| e.selection != subject);
    uml.slots = stay;
    let writes = !cx.looking_only;
    for edit in left.into_iter().filter(|e| writes && e.refused.is_none()) {
        if let Err(why) = commit(cx, &edit) {
            cx.panels.notice = Some(archforge_shell_api::panels::refused_on_cx(&cx.cx_ref(), edit.object, why));
        }
    }
}

/// The words this module hands to `tr` by a name rather than a literal, for the catalogue's coverage
/// test.
#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    [QUOTES, LEFT_OVER, SEVERAL, GONE, OTHER, LOST, CHANGED].into_iter()
}
