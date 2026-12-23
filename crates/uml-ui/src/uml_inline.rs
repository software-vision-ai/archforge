//! A class's attribute or operation typed in place on its card: a row in its compartment,
//! ringed in the accent while it is a draft, holding the name and the type (an attribute's type,
//! an operation's return type) with the type menu beside it. Tab moves between the two; Enter
//! writes the member as one undo step through the same command as Properties' editor, a new one
//! growing its cards to show it, and opens the next draft in the same compartment;
//! Escape drops the draft; a click away writes a draft that has a name and drops an empty one,
//! as the multiplicity field writes on leaving it. A refusal stays under the row with the text
//! as typed, the model untouched. The row's ⋯ takes it to Properties' editor for the rest
//! (visibility, multiplicity, static, abstract, parameters). A selected class shows a + at the
//! right of each compartment; ⌘↩ adds an attribute, ⇧⌘↩ an operation. An enumeration's literal
//! is typed the same way (AR-122): a name-only row, the + of its Literals compartment, its adorner
//! and ⌘↩ opening a new one at the end, a double click one in place; a name another literal of
//! the enumeration has, whatever the case, is refused under the row. Below the zoom at which a
//! card shows its rows, or without the class's card on the open diagram, Properties' editor opens
//! instead.

use archforge_mof::{Obj, Store, Uuid};
use egui::{Rect, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use crate::uml_panel::{MemberEdit, MemberKind};
use crate::uml_state::menus;
use crate::uml_state::{uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::canvas::{CARD_ROW, DETAIL_ZOOM, View};
use archforge_shell_api::cx::{Ctx, Request};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::panels::control_cx;
use archforge_shell_api::widgets;

/// Which field of the row has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineField {
    Name,
    Type,
}

/// A member being typed on its class's card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineMember {
    /// The member as Properties' editor holds it: what the row does not show is kept as it is.
    pub edit: MemberEdit,
    /// The type as typed: a type's name, a built-in one or the model's own, or empty for none.
    pub ty: String,
    pub field: InlineField,
    /// The field takes the keyboard on the next frame.
    pub focus: bool,
    pub refused: Option<String>,
}

const NAME_ID: &str = "workspace.canvas.member.name";
const TYPE_ID: &str = "workspace.canvas.member.type";
/// The ring's height, a row's pitch, so a draft takes its row's place and no more and stays clear
/// of the row over it; its fields' inset in it; and its details button and type chevron, in units.
const ROW_HEIGHT: f32 = CARD_ROW;
const INSET: f32 = 2.0;
const BUTTON: f32 = 18.0;

/// The compartment of its card a member of `kind` is listed in: an enumeration's literals are its
/// one compartment.
fn compartment(kind: MemberKind) -> usize {
    match kind {
        MemberKind::Attribute | MemberKind::Literal => 0,
        MemberKind::Operation => 1,
    }
}

/// The node of class `class` on the open diagram, when it has one.
fn card_node(cx: &Ctx, store: &Store, class: Obj) -> Option<Obj> {
    let d = store.by_uuid(cx.canvas.active?)?;
    archforge_diagram::views_of(store, class).2.into_iter().find(|n| archforge_diagram::diagram_of(store, *n) == Some(d))
}

/// A type as the row shows it: its name, or nothing for none.
fn type_text(store: &Store, ty: &str) -> String {
    if ty.is_empty() { String::new() } else { crate::uml_panel::type_label(store, ty) }
}

/// The row's type as the commands take it. The type it holds (the member's, or the one picked
/// from the menu) is kept while the text still shows its name, so two types of one name in
/// different packages stay apart; text typed over it names a type: none for empty, a built-in
/// type or one of the model's; a name no type has, or that several have (a built-in type's and one
/// of the model's own among them), is refused, naming it.
fn resolve(store: &Store, inline: &InlineMember) -> Result<String, String> {
    // A literal has no type.
    if inline.edit.kind == MemberKind::Literal {
        return Ok(String::new());
    }
    let text = inline.ty.trim();
    if text == type_text(store, &inline.edit.ty) {
        return Ok(inline.edit.ty.clone());
    }
    if text.is_empty() {
        return Ok(String::new());
    }
    match crate::uml_panel::types_named(store, text, store.by_uuid(inline.edit.class)).as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(fmt(&tr("There is no type named {name}."), &[("name", text)])),
        _ => Err(fmt(&tr("Several types are named {name}; pick one from the menu."), &[("name", text)])),
    }
}

/// Opens a row on `class`'s card on the open diagram: a new member of `kind`, or `target`. Gives
/// false when the card cannot hold one (no card of the class on the diagram, the diagram drawn
/// below the zoom at which cards show their rows, or, for a new member, a card that lists only
/// some of its rows, whose end is not the members' end); the caller opens Properties' editor then.
pub fn open(cx: &mut Ctx, class: Uuid, kind: MemberKind, target: Option<Uuid>) -> bool {
    if cx.canvas.zoom < DETAIL_ZOOM {
        return false;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return false };
    let Some(c) = store.by_uuid(class) else { return false };
    let Some(n) = card_node(cx, store, c) else { return false };
    // A card that leaves rows out has its draft's place among them, not at the members' end.
    let capped = || {
        let card = cx.session.as_ref().and_then(|s| s.view().of_element(store, c)?.card(store, c, archforge_diagram::diagram_of(store, n)?));
        card.is_some_and(|card| card.hidden > 0)
    };
    if target.is_none() && capped() {
        return false;
    }
    let edit = crate::uml_panel::edit_of(Some(store), class, kind, target);
    let ty = type_text(store, &edit.ty);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.inline = Some(InlineMember { edit, ty, field: InlineField::Name, focus: true, refused: None });
    }
    // One draft at a time: Properties' editor closes.
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.member = None;
    }
    cx.panels.menu = None;
    if let Err(e) = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [class.to_string()] })) {
        cx.canvas.notice = Some(e);
    }
    true
}

/// The row `inline` typed on a card, as the canvas draws it: the class, its compartment, and the
/// row counted across the compartments (none for a new one); none once its class or member is gone.
pub(crate) fn draft(inline: &InlineMember, store: &Store) -> Option<(Obj, usize, Option<usize>)> {
    let c = store.by_uuid(inline.edit.class)?;
    let row = match inline.edit.target {
        None => None,
        Some(t) => {
            let o = store.by_uuid(t)?;
            let attributes = archforge_uml::members::attributes(store, c);
            match inline.edit.kind {
                MemberKind::Attribute => Some(attributes.iter().position(|a| *a == o)?),
                MemberKind::Operation => Some(attributes.len() + archforge_uml::members::operations(store, c).iter().position(|op| *op == o)?),
                MemberKind::Literal => Some(archforge_uml::commands::literals(store, c).iter().position(|l| *l == o)?),
            }
        }
    };
    Some((c, compartment(inline.edit.kind), row))
}

/// Drops the row whose class or member is gone.
pub(crate) fn retain_valid(inline: &mut Option<InlineMember>, store: &Store) {
    if inline.as_ref().is_some_and(|i| store.by_uuid(i.edit.class).is_none() || i.edit.target.is_some_and(|t| store.by_uuid(t).is_none())) {
        *inline = None;
    }
}

/// The card of class `c` on the open diagram, as drawn with the row typed: its screen rectangle
/// and the top of the row in units below the card's.
fn row_place(cx: &Ctx, store: &Store, view: View, c: Obj) -> Option<(Rect, f32)> {
    let n = card_node(cx, store, c)?;
    let d = archforge_diagram::diagram_of(store, n)?;
    let mut card = cx.session.as_ref()?.view().of_element(store, c)?.card(store, c, d)?;
    let (_, compartment, row) = draft(uml(cx.notation_states)?.inline.as_ref()?, store)?;
    archforge_shell_api::canvas::with_draft(&mut card, compartment, row);
    let index = match row {
        Some(i) => i,
        None => card.compartments.iter().take(compartment + 1).map(Vec::len).sum::<usize>().checked_sub(1)?,
    };
    let mut rect = view.rect(&archforge_diagram::grid::drawn_bounds(store, cx.session.as_ref()?.view(), n));
    if row.is_none() {
        rect.max.y = rect.max.y.max(rect.top() + archforge_shell_api::canvas::card_height(&card) * view.zoom);
    }
    Some((rect, archforge_shell_api::canvas::row_top(&card, index)?))
}

/// The row over its card, when one is typed: its fields, the type menu, the details button, the
/// refusal under it, and the keys. A literal's row holds its name alone, from where a row's text
/// starts to the details button.
pub(crate) fn row(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, view: View) {
    let Some(mut inline) = uml(cx.notation_states).and_then(|uml| uml.inline.clone()) else { return };
    let place = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        let c = store.by_uuid(inline.edit.class)?;
        row_place(cx, store, view, c)
    });
    let Some((card, top)) = place else {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.inline = None;
        }
        return;
    };
    let z = view.zoom;
    let paint = ui.painter().clone();
    // Centred on the line a row's text takes, so the typed text sits where the row's will, a pitch
    // under the row over it, whatever the kind of member.
    let row = Rect::from_center_size(
        pos2(card.center().x, card.top() + (top + types::UI.line / 2.0) * z),
        vec2((card.width() - 16.0 * z).max(0.0), ROW_HEIGHT * z),
    );
    paint.rect_filled(row, 4.0 * z, p.accent_tint);
    paint.rect_stroke(row, 4.0 * z, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    let font = types::UI.scaled(z);
    let inner_top = row.top() + INSET * z;
    let field_h = (ROW_HEIGHT - 2.0 * INSET) * z;
    let details = Rect::from_min_size(pos2(row.right() - (BUTTON + INSET) * z, inner_top), vec2(BUTTON * z, field_h));
    // The name where a row's text starts, so the draft reads as the row it becomes.
    let left = card.left() + archforge_shell_api::canvas::CARD_TEXT * z;
    let usable = (details.left() - 4.0 * z - left).max(0.0);
    let operation = inline.edit.kind == MemberKind::Operation;
    let literal = inline.edit.kind == MemberKind::Literal;
    let suffix = if operation { "()" } else { "" };
    let suffix_w = if operation { ux::galley(&paint, suffix, font, p.text_muted, None).size().x } else { 0.0 };
    let type_w = (usable * 0.45).max(0.0);
    let name_w = if literal { usable } else { (usable - type_w - suffix_w - 14.0 * z).max(0.0) };
    let name_rect = Rect::from_min_size(pos2(left, inner_top), vec2(name_w, field_h));
    let colon_x = name_rect.right() + suffix_w + 3.0 * z;
    let type_rect = Rect::from_min_size(pos2(colon_x + 10.0 * z, inner_top), vec2((details.left() - 4.0 * z - colon_x - 10.0 * z).max(0.0), field_h));
    let chevron = Rect::from_min_size(pos2(type_rect.right() - BUTTON * z, inner_top), vec2(BUTTON * z, field_h));
    if operation {
        ux::text(&paint, pos2(name_rect.right(), inner_top), suffix, font, p.text_muted, None);
    }
    if !literal {
        ux::text(&paint, pos2(colon_x, inner_top), ":", font, p.text_muted, None);
        paint.rect_filled(type_rect, 3.0 * z, p.surface);
    }
    // Tab moves between the two fields, the keys taken before the fields see them.
    let (name_eid, type_eid) = (widgets::egui_id(NAME_ID), widgets::egui_id(TYPE_ID));
    let focused = ui.memory(|m| m.focused());
    let mut switched = false;
    if literal {
        // One field: Tab stays in it.
    } else if focused == Some(name_eid) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)) {
        inline.field = InlineField::Type;
        inline.focus = true;
        switched = true;
    } else if focused == Some(type_eid)
        && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab) || i.consume_key(egui::Modifiers::NONE, egui::Key::Tab))
    {
        inline.field = InlineField::Name;
        inline.focus = true;
        switched = true;
    }
    widgets::record_visible(ui, cx.registry, NAME_ID, "field", name_rect);
    if !literal {
        widgets::record_visible(ui, cx.registry, TYPE_ID, "field", type_rect);
    }
    let field = |ui: &mut egui::Ui, text: &mut String, id: egui::Id, rect: Rect, hint: String, limit: usize| {
        let edit = egui::TextEdit::singleline(text)
            .id(id)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .font(font.font())
            .text_color(p.text.into())
            .hint_text(egui::RichText::new(hint.clone()).color(p.text_muted))
            .char_limit(limit)
            // Tab stays in the row: it moves between its two fields, read before they are shown.
            .lock_focus(true)
            .desired_width(rect.width());
        let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(rect)));
        let _ = (*out.response).clone().accessible_name(hint);
        out.response
    };
    let type_hint = if operation { tr("Return type") } else { tr("Type") };
    let name_resp = field(ui, &mut inline.edit.name, name_eid, name_rect, tr("Name"), archforge_uml::commands::MAX_NAME);
    let type_text_rect = Rect::from_min_max(pos2(type_rect.left() + 4.0 * z, type_rect.top()), pos2(chevron.left(), type_rect.bottom()));
    let type_resp = (!literal).then(|| field(ui, &mut inline.ty, type_eid, type_text_rect, type_hint, archforge_uml::commands::MAX_NAME));
    if inline.focus {
        match (inline.field, &type_resp) {
            (InlineField::Type, Some(t)) => t.request_focus(),
            _ => name_resp.request_focus(),
        }
        inline.focus = false;
    }
    if !literal {
        ux::icon_in(&paint, chevron.shrink(3.0 * z), &icons::CHEVRON_SMALL, p.text_secondary);
        let menu_open = cx.panels.menu == Some(menus::INLINE_TYPE);
        if control_cx(cx, ui, "workspace.canvas.member.type.menu", "button", chevron, true).on_hover_text(type_hint_of(operation)).clicked() {
            cx.panels.menu = if menu_open { None } else { Some(menus::INLINE_TYPE) };
        }
    }
    // The details button on the surface, as the type field is, so its ⋯ reads on every row.
    paint.rect_filled(details, 3.0 * z, p.surface);
    ux::icon_in(&paint, details, &icons::MORE, details_ink(p));
    let to_details =
        control_cx(cx, ui, "workspace.canvas.member.details", "button", details, true).on_hover_text(tr("More details in Properties")).clicked();
    if let Some(refused) = inline.refused.clone() {
        let g = ux::galley(&paint, &refused, types::CAPTION, p.danger, Some(row.width().max(0.0) - 8.0));
        let back = Rect::from_min_size(pos2(row.left(), row.bottom() + 2.0), g.size() + vec2(8.0, 4.0));
        paint.rect_filled(back, 4.0, p.surface);
        paint.galley(back.min + vec2(4.0, 2.0), g, p.danger.into());
    }
    // The type menu, under the type field: a pick sets the type and gives the field the keyboard.
    let mut picked = false;
    if cx.panels.menu == Some(menus::INLINE_TYPE) && !literal {
        let choices = crate::uml_panel::choices_for_menu(cx, Some(inline.edit.class));
        let chosen = archforge_shell_api::panels::menu_noted_cx(cx, ui, p, type_rect, TYPE_ID, &choices.labels, &choices.notes, &choices.note_parts);
        let value = chosen.map(|i| choices.values.get(i).cloned().unwrap_or_default());
        crate::uml_panel::keep_choices(cx, choices);
        if let Some(value) = value {
            // The pick is kept by what it is, its name shown.
            inline.ty = cx.session.as_ref().map(|s| type_text(s.doc(), &value)).unwrap_or_default();
            inline.edit.ty = value;
            inline.field = InlineField::Type;
            inline.focus = true;
            picked = true;
        }
    }
    let menu_open = cx.panels.menu == Some(menus::INLINE_TYPE);
    // A press on the row itself (its chevron, its details) is no click away.
    let pressed = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    let pressed_on_row = pressed.is_some_and(|pos| row.contains(pos));
    // A press elsewhere is a click away whether or not a field had the keyboard: the chevron takes
    // it from them, and the menu's closing on that press gives it back to neither.
    let pressed_away = pressed.is_some() && !pressed_on_row && !picked;
    let has_focus = name_resp.has_focus() || type_resp.as_ref().is_some_and(|t| t.has_focus());
    let lost = name_resp.lost_focus() || type_resp.as_ref().is_some_and(|t| t.lost_focus());
    let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    // Escape in a field elsewhere is that field's: a refused row stays open without the keyboard (AR-1018).
    let own = archforge_shell_api::panels::keys_at_start(ui).is_none_or(|f| {
        let row = [NAME_ID, TYPE_ID, "workspace.canvas.member.type.menu", "workspace.canvas.member.details"];
        row.iter().any(|id| f == archforge_shell_api::widgets::egui_id(id))
    });
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.inline = Some(inline);
    }
    // The in-window Edit menu takes a field's keyboard, by a press away, for its rows to act on it:
    // neither its leaving nor the press commits while the bar holds the field.
    let left = archforge_shell_api::menu_bar::ends_cx(cx, ui.ctx(), name_eid, name_resp.lost_focus(), name_resp.has_focus())
        | type_resp.as_ref().is_some_and(|t| archforge_shell_api::menu_bar::ends_cx(cx, ui.ctx(), type_eid, t.lost_focus(), t.has_focus()));
    let held = cx.menu_bar.held.is_some_and(|h| h == name_eid || h == type_eid);
    if to_details {
        to_properties(cx);
    } else if escape && !menu_open && own {
        cancel(cx);
    } else if enter && (has_focus || lost) && !menu_open {
        commit(cx, true);
    } else if ((left && !switched && !pressed_on_row) || (pressed_away && !held)) && !has_focus && !menu_open && !enter {
        commit(cx, false);
    }
}

/// The ink of a draft row's ⋯, one for every kind of member: an attribute's, an operation's and a
/// literal's rows read alike.
pub fn details_ink(p: &Palette) -> ux::Colour {
    p.text_secondary
}

fn type_hint_of(operation: bool) -> String {
    if operation { tr("Return type") } else { tr("Type") }
}

/// Drops the row; the class stays selected and the canvas takes the keys again.
fn cancel(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.inline = None;
    }
    cx.panels.menu = None;
    cx.canvas.focused = true;
}

/// Writes the row's member. With `next`, a new member's row opens again empty in the same
/// compartment; a row without a name or a type is only dropped, and a refusal keeps the row with
/// what was typed, with the keyboard only after Enter (`next`): left another way, it would take what is
/// typed where the keyboard went, such as in a dialog (AR-1018).
fn commit(cx: &mut Ctx, next: bool) {
    let Some(mut inline) = uml(cx.notation_states).and_then(|uml| uml.inline.clone()) else { return };
    if inline.edit.target.is_none() && inline.edit.name.trim().is_empty() && inline.ty.trim().is_empty() {
        cancel(cx);
        return;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    match resolve(store, &inline) {
        Ok(ty) => inline.edit.ty = ty,
        Err(e) => {
            inline.refused = Some(e);
            inline.field = InlineField::Type;
            inline.focus = next;
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.inline = Some(inline);
            }
            return;
        }
    }
    let (cmd, params) = crate::uml_panel::command_of(&inline.edit);
    match crate::uml_panel::write_in_sight(cx, &inline.edit, cmd, params) {
        Ok(_) => {
            cx.canvas.notice = None;
            if next && inline.edit.target.is_none() {
                let (class, kind) = (inline.edit.class, inline.edit.kind);
                if !open(cx, class, kind, None) {
                    cancel(cx);
                }
            } else {
                cancel(cx);
            }
        }
        Err(e) => {
            inline.refused = Some(e);
            inline.field = InlineField::Name;
            inline.focus = next;
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.inline = Some(inline);
            }
        }
    }
}

/// Takes the row to Properties' editor, with what was typed, for what the row does not show; a
/// type that does not resolve keeps the row, its reason under it, rather than going over as
/// another type.
fn to_properties(cx: &mut Ctx) {
    let Some(mut inline) = uml(cx.notation_states).and_then(|uml| uml.inline.clone()) else { return };
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    match resolve(store, &inline) {
        Ok(ty) => inline.edit.ty = ty,
        Err(e) => {
            inline.refused = Some(e);
            inline.field = InlineField::Type;
            inline.focus = true;
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.inline = Some(inline);
            }
            return;
        }
    }
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.inline = None;
    }
    let mut edit = inline.edit;
    edit.refused = None;
    edit.opened = true;
    cx.panels.menu = None;
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.member = Some(edit);
    }
    cx.requests.push(Request::ShowPanel(archforge_shell_api::state::Panel::Properties));
}

/// The + at the right of each compartment of a selected class's card, which opens a new row there;
/// an enumeration's one + is its Literals compartment's, shown while it has none too.
pub(crate) fn add_buttons(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, clip: Rect, rect: Rect, class: Uuid) {
    let z = cx.canvas.zoom;
    // While a row is typed on the card, its own keys add the next.
    if z < DETAIL_ZOOM || uml(cx.notation_states).and_then(|uml| uml.inline.as_ref()).is_some_and(|i| i.edit.class == class) {
        return;
    }
    let card = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        let c = store.by_uuid(class).filter(|c| !crate::uml_objects::is_object(store, *c))?;
        let n = card_node(cx, store, c)?;
        let card = s.view().of_element(store, c)?.card(store, c, archforge_diagram::diagram_of(store, n)?)?;
        Some((card, store.class_of(c).ok() == Some(archforge_uml::ENUMERATION)))
    });
    // A card without a compartment (a primitive type's) has no + to add a member.
    let Some((card, enumeration)) = card.filter(|(card, _)| !card.compartments.is_empty()) else { return };
    let paint = ui.painter().with_clip_rect(clip);
    let adds: &[(MemberKind, &str, &str)] = if enumeration {
        &[(MemberKind::Literal, "enumeration.add-literal", "Add literal")]
    } else {
        &[(MemberKind::Attribute, "class.add-attribute", "Add attribute"), (MemberKind::Operation, "class.add-operation", "Add operation")]
    };
    for &(kind, key, hint) in adds {
        // A card of one compartment with no row yet (an enumeration without literals) has its
        // first row's place under the header.
        let first = (card.compartments.len() == 1).then_some(archforge_shell_api::canvas::CARD_FIRST_ROW);
        let Some(top) = archforge_shell_api::canvas::compartment_top(&card, compartment(kind)).or(first) else { continue };
        // A compartment past the card's foot (a card made short) takes its member from the keys.
        if (top + CARD_ROW) * z > rect.height() + z {
            continue;
        }
        // As tall as a row at the card's zoom, never too small to hit.
        let size = (CARD_ROW * z).max(14.0);
        let b = Rect::from_min_size(
            pos2(rect.right() - size - 6.0 * z, rect.top() + (top - 3.0) * z + (CARD_ROW * z - size) / 2.0),
            egui::Vec2::splat(size),
        );
        if !clip.intersects(b) {
            continue;
        }
        let resp = control_cx(cx, ui, &format!("workspace.canvas.{key}"), "button", b, true).on_hover_text(tr(hint)).accessible_name(tr(hint));
        if resp.hovered() {
            paint.rect_filled(b, 4.0, p.field);
        }
        ux::icon_in(&paint, b.shrink(3.0), &icons::PLUS, p.text_secondary);
        if resp.clicked() && !open(cx, class, kind, None) {
            crate::uml_panel::open(cx, class, kind, None);
            cx.requests.push(Request::ShowPanel(archforge_shell_api::state::Panel::Properties));
        }
    }
}
