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
use archforge_shell_api::notation_ui::EndedText;
use archforge_shell_api::panels::control_cx;
use archforge_shell_api::widgets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineField {
    Name,
    Type,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineMember {
    pub diagram: Uuid,
    pub edit: MemberEdit,
    pub ty: String,
    pub field: InlineField,
    pub focus: bool,
    pub refused: Option<String>,
}

const NAME_ID: &str = "workspace.canvas.member.name";
const TYPE_ID: &str = "workspace.canvas.member.type";
const ROW_HEIGHT: f32 = CARD_ROW;
const INSET: f32 = 2.0;
const BUTTON: f32 = 18.0;

fn compartment(kind: MemberKind) -> usize {
    match kind {
        MemberKind::Attribute | MemberKind::Literal => 0,
        MemberKind::Operation => 1,
    }
}

fn card_node(cx: &Ctx, store: &Store, class: Obj) -> Option<Obj> {
    let d = store.by_uuid(cx.canvas.active?).filter(|d| !archforge_uml::figures::is_boundary(store, class, *d))?;
    archforge_diagram::views_of(store, class).2.into_iter().find(|n| archforge_diagram::diagram_of(store, *n) == Some(d))
}

fn type_text(store: &Store, ty: &str) -> String {
    if ty.is_empty() { String::new() } else { crate::uml_panel::type_label(store, ty) }
}

fn resolve(store: &Store, inline: &InlineMember) -> Result<String, String> {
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

pub fn open(cx: &mut Ctx, class: Uuid, kind: MemberKind, target: Option<Uuid>) -> bool {
    if cx.canvas.zoom < DETAIL_ZOOM {
        return false;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return false };
    let Some(c) = store.by_uuid(class) else { return false };
    let Some(diagram) = cx.canvas.active else { return false };
    let Some(n) = card_node(cx, store, c) else { return false };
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
        uml.inline = Some(InlineMember { diagram, edit, ty, field: InlineField::Name, focus: true, refused: None });
    }
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.member = None;
    }
    (cx.panels.menu, cx.canvas.notice) = (None, None);
    if let Err(e) = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [class.to_string()] })) {
        cx.canvas.notice = Some(e);
    }
    true
}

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

pub(crate) fn retain_valid(inline: &mut Option<InlineMember>, store: &Store) {
    if inline.as_ref().is_some_and(|i| store.by_uuid(i.edit.class).is_none() || i.edit.target.is_some_and(|t| store.by_uuid(t).is_none())) {
        *inline = None;
    }
}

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
    let (name_eid, type_eid) = (widgets::egui_id(NAME_ID), widgets::egui_id(TYPE_ID));
    if std::mem::take(&mut inline.edit.opened) {
        for field in [name_eid, type_eid] {
            widgets::forget_typing(ui.ctx(), field);
        }
    }
    let focused = ui.memory(|m| m.focused());
    let mut switched = false;
    if literal {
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
    let mut picked = false;
    if cx.panels.menu == Some(menus::INLINE_TYPE) && !literal {
        let choices = crate::uml_panel::choices_for_menu(cx, Some(inline.edit.class));
        let chosen = archforge_shell_api::panels::menu_noted_cx(cx, ui, p, type_rect, TYPE_ID, &choices.labels, &choices.notes, &choices.note_parts);
        let value = chosen.map(|i| choices.values.get(i).cloned().unwrap_or_default());
        crate::uml_panel::keep_choices(cx, choices);
        if let Some(value) = value {
            inline.ty = cx.session.as_ref().map(|s| type_text(s.doc(), &value)).unwrap_or_default();
            inline.edit.ty = value;
            inline.field = InlineField::Type;
            inline.focus = true;
            picked = true;
        }
    }
    let menu_open = cx.panels.menu == Some(menus::INLINE_TYPE);
    let pressed = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
    let pressed_on_row = pressed.is_some_and(|pos| row.contains(pos));
    let pressed_away = pressed.is_some() && !pressed_on_row && !picked;
    let has_focus = name_resp.has_focus() || type_resp.as_ref().is_some_and(|t| t.has_focus());
    let lost = name_resp.lost_focus() || type_resp.as_ref().is_some_and(|t| t.lost_focus());
    let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    let own = archforge_shell_api::panels::keys_at_start(ui).is_none_or(|f| {
        let row = [NAME_ID, TYPE_ID, "workspace.canvas.member.type.menu", "workspace.canvas.member.details"];
        row.iter().any(|id| f == archforge_shell_api::widgets::egui_id(id))
    });
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.inline = Some(inline);
    }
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

pub fn details_ink(p: &Palette) -> ux::Colour {
    p.text_secondary
}

fn type_hint_of(operation: bool) -> String {
    if operation { tr("Return type") } else { tr("Type") }
}

fn cancel(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.inline = None;
    }
    cx.panels.menu = None;
    cx.canvas.focused = true;
}

fn commit(cx: &mut Ctx, next: bool) {
    let Some(mut inline) = uml(cx.notation_states).and_then(|uml| uml.inline.clone()) else { return };
    if blank(&inline) {
        cancel(cx);
        return;
    }
    match write(cx, &mut inline) {
        Ok(()) => {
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
        Err((field, why)) => {
            inline.refused = Some(why);
            inline.field = field;
            inline.focus = next;
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.inline = Some(inline);
            }
        }
    }
}

fn blank(inline: &InlineMember) -> bool {
    inline.edit.target.is_none() && inline.edit.name.trim().is_empty() && inline.ty.trim().is_empty()
}

fn write(cx: &mut Ctx, inline: &mut InlineMember) -> Result<(), (InlineField, String)> {
    if let Some(session) = cx.session.as_ref() {
        inline.edit.ty = resolve(session.doc(), inline).map_err(|why| (InlineField::Type, why))?;
    }
    let (cmd, params) = crate::uml_panel::command_of(&inline.edit);
    crate::uml_panel::write_in_sight(cx, &inline.edit, cmd, params).map(|_| ()).map_err(|why| (InlineField::Name, why))
}

fn on_its_card(cx: &Ctx, inline: &InlineMember, shown: Option<Uuid>) -> bool {
    let drawn = |store: &Store| draft(inline, store).and_then(|(class, ..)| card_node(cx, store, class)).is_some();
    shown == Some(inline.diagram) && cx.session.as_ref().is_some_and(|s| drawn(s.doc()))
}

pub(crate) fn end_away_from(cx: &mut Ctx, shown: Option<Uuid>) -> Option<EndedText> {
    let away = uml(cx.notation_states).and_then(|uml| uml.inline.as_ref()).is_some_and(|inline| !on_its_card(cx, inline, shown));
    end(cx, away)
}

pub(crate) fn end(cx: &mut Ctx, ends: bool) -> Option<EndedText> {
    let ended = uml_mut(cx.notation_states).and_then(|uml| uml.inline.take_if(|_| ends));
    if cx.panels.menu == Some(menus::INLINE_TYPE) && uml(cx.notation_states).is_none_or(|uml| uml.inline.is_none()) {
        cx.panels.menu = None;
    }
    let mut inline = ended.filter(|inline| !blank(inline))?;
    let typed = [&inline.edit.name, &inline.ty].map(|text| text.trim()).into_iter().filter(|text| !text.is_empty());
    let text = typed.collect::<Vec<_>>().join(": ");
    Some(EndedText { text, take: Box::new(move |cx| write(cx, &mut inline).map_err(|(_, why)| why)) })
}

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

pub(crate) fn add_buttons(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, clip: Rect, rect: Rect, class: Uuid) {
    let z = cx.canvas.zoom;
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
    let Some((card, enumeration)) = card.filter(|(card, _)| !card.compartments.is_empty()) else { return };
    let paint = ui.painter().with_clip_rect(clip);
    let adds: &[(MemberKind, &str, &str)] = if enumeration {
        &[(MemberKind::Literal, "enumeration.add-literal", "Add literal")]
    } else {
        &[(MemberKind::Attribute, "class.add-attribute", "Add attribute"), (MemberKind::Operation, "class.add-operation", "Add operation")]
    };
    for &(kind, key, hint) in adds {
        let first = (card.compartments.len() == 1).then_some(archforge_shell_api::canvas::CARD_FIRST_ROW);
        let Some(top) = archforge_shell_api::canvas::compartment_top(&card, compartment(kind)).or(first) else { continue };
        if (top + CARD_ROW) * z > rect.height() + z {
            continue;
        }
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
