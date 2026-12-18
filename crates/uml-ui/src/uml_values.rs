//! The controls a value is given with in Properties, by its feature's type: a select of true and
//! false or of an enumeration's literals, or a field for any other value, a refusal under it. What
//! states a value has, and what is written when, is the own matter of what shows them: a
//! stereotype's values ([`crate::uml_stereotypes`]) and an object's slots ([`crate::uml_slots`]).

use archforge_mof::{Obj, Store};
use archforge_uml::values::ValueForm;
use egui::{Rect, Stroke, StrokeKind, pos2, vec2};

use crate::ux::{self, Colour, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::panels::control_cx;
use archforge_shell_api::widgets;

/// What a value of `feature` is picked from: true and false, or its enumeration's literals; none
/// for a value that is typed.
pub(crate) fn choices(store: &Store, feature: Obj) -> Option<Vec<String>> {
    match archforge_uml::values::form_of(store, feature) {
        ValueForm::Boolean => Some(vec!["true".into(), "false".into()]),
        ValueForm::Enumeration(e) => {
            Some(archforge_uml::commands::literals(store, e).into_iter().map(|l| archforge_core::name_of(store, l)).collect())
        }
        _ => None,
    }
}

/// The select `id` at `field`, filled by its caller: `shown` in `ink`, a dash when it is empty, cut
/// at `right`, its chevron after it, and `said` for assistive technology.
#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place with its id, its value and its words")]
pub(crate) fn select(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    field: Rect,
    right: f32,
    id: &str,
    (shown, ink): (&str, Colour),
    said: String,
) -> egui::Response {
    let paint = ui.painter();
    let (left, mid) = (field.left() + 8.0, field.center().y);
    if shown.is_empty() {
        ux::text_mid(paint, left, mid, "—", types::SMALL, p.text_muted, None);
    } else {
        ux::text_mid(paint, left, mid, shown, types::SMALL, ink, Some((right - left).max(0.0)));
    }
    ux::icon_mid(paint, pos2(field.right() - 14.0, mid), &icons::CHEVRON_DOWN, p.text_secondary);
    let resp = control_cx(cx, ui, id, "select", field, true).accessible_name(said);
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_role(egui::accesskit::Role::ComboBox));
    resp
}

/// How the field a value is typed into is drawn.
pub(crate) struct Field<'a> {
    pub id: &'a str,
    /// Its box, filled by its caller, and where its text ends in it.
    pub at: Rect,
    pub right: f32,
    /// What it shows, muted, while it is empty.
    pub hint: &'a str,
    /// Why its text was refused, when it was: it is ringed in the danger's colour, and assistive technology
    /// says why.
    pub refused: Option<&'a str>,
    /// What assistive technology says it is.
    pub said: String,
    /// The most characters it takes; more typed or pasted are dropped.
    pub most: usize,
}

/// What a field its value is typed into saw this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Typed {
    /// Nothing: the keyboard is elsewhere.
    Away,
    /// The keyboard is in it, also while another app's window is in front.
    Within,
    /// Enter, or the keyboard left it.
    Left { enter: bool },
    /// Escape, which gives the typing up.
    Cancelled,
}

/// Forgets the cursor and undo of the field `id` while the keyboard is not in it: one field id holds
/// what each value, and each object, it is drawn for is typed, and theirs are not its.
pub(crate) fn forget_edit_unless_focused(ui: &egui::Ui, id: egui::Id) {
    if !ui.memory(|m| m.has_focus(id)) {
        ui.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
    }
}

/// The field `f` holding `text`, ringed while the keyboard is in it or its text was refused.
pub(crate) fn field(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, f: Field<'_>, text: &mut String) -> Typed {
    let paint = ui.painter().clone();
    let eid = widgets::egui_id(f.id);
    widgets::record_visible(ui, cx.registry, f.id, "field", f.at);
    let inner = archforge_shell_api::panels::field_inner(ui, f.at);
    let inner = Rect::from_min_max(inner.min, pos2(f.right.max(inner.left()), inner.bottom()));
    let cancelled = ui.memory(|m| m.has_focus(eid)) && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if cancelled {
        ui.memory_mut(|m| m.surrender_focus(eid));
    }
    let edit = egui::TextEdit::singleline(text)
        .id(eid)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(f.hint).color(p.text_muted).font(types::SMALL.font()))
        .char_limit(f.most)
        .event_filter(egui::EventFilter { escape: true, horizontal_arrows: true, vertical_arrows: true, tab: false })
        .desired_width(inner.width());
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let resp = &out.response;
    let _ = (**resp).clone().accessible_name(f.said);
    if let Some(why) = f.refused {
        ui.ctx().accesskit_node_builder(eid, |node| {
            node.set_description(why);
            node.set_invalid(egui::accesskit::Invalid::True);
        });
        paint.rect_stroke(f.at, 6.0, Stroke::new(1.0, p.danger), StrokeKind::Inside);
    } else if resp.has_focus() {
        paint.rect_stroke(f.at, 6.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
    }
    let (within, left) = (ui.memory(|m| m.has_focus(eid)), resp.lost_focus());
    let enter = (within || left) && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if cancelled {
        Typed::Cancelled
    } else if enter || left {
        Typed::Left { enter }
    } else if within {
        Typed::Within
    } else {
        Typed::Away
    }
}

/// Why the value of the control `id` was refused, under its box `field`; gives the y under it.
pub(crate) fn refusal_under(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str, why: &str) -> f32 {
    let paint = ui.painter();
    let g = ux::galley_rows(paint, why, types::CAPTION, p.danger, Some(field.width()), 4);
    let said = Rect::from_min_size(pos2(field.left(), field.bottom() + 4.0), vec2(field.width(), g.size().y));
    paint.galley(said.min, g, p.danger.into());
    widgets::record_visible(ui, cx.registry, &format!("{id}.refusal"), "text", said);
    said.bottom() + 6.0
}
