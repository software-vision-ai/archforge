use egui::{Pos2, Rect, Response, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use ux::Colour;

use archforge_shell_api::panels::control_in;
pub(crate) use archforge_shell_api::panels::{Look, button_in, focus_ring, keyboard_last, note_keyboard};

use crate::i18n::tr;
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

const WIDTH: f32 = 880.0;
const HEADER: f32 = 72.0;
const FOOTER: f32 = 72.0;
const NAV: f32 = 200.0;
pub(crate) const CONTENT_LEFT: f32 = NAV + 32.0;
pub(crate) const CONTENT_RIGHT: f32 = 32.0;
const MIN_BODY: f32 = 296.0;
const EDGE: f32 = 16.0;
pub const MAX_NAME: usize = 80;
const NOBODY: &str = "John Doe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Profile,
    Agents,
}

#[derive(Debug, Default)]
pub struct Dialog {
    focused: bool,
    pub section: Section,
    body: f32,
    pub(crate) agents: crate::settings_agents::Page,
}

pub fn avatar_initials(shell: &Shell) -> String {
    let name = shell.state.user_name.trim();
    crate::home::initials(if name.is_empty() { NOBODY } else { name }).unwrap_or_else(|| "JD".into())
}

pub fn open(shell: &mut Shell) {
    open_at(shell, Section::Profile);
}

pub fn open_at(shell: &mut Shell, section: Section) {
    match shell.settings.as_mut() {
        Some(d) if d.section != section => {
            d.section = section;
            d.agents = crate::settings_agents::Page::default();
        }
        Some(_) => {}
        None => shell.settings = Some(Dialog { section, ..Dialog::default() }),
    }
}

pub(crate) fn control(shell: &mut Shell, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool) -> Response {
    control_in(&mut shell.registry, ui, id, kind, rect, live)
}

pub(crate) fn button(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    id: &str,
    at: Pos2,
    label: &str,
    look: Look,
    live: bool,
    hover: Option<&str>,
) -> (Rect, Response) {
    button_in(&mut shell.registry, ui, p, id, at, label, look, live, hover)
}

pub(crate) fn icon_button(shell: &mut Shell, ui: &egui::Ui, p: &Palette, id: &str, r: Rect, icon: &ux::Icon, words: &str) -> Response {
    let paint = ui.painter().clone();
    let resp = control(shell, ui, id, "button", r, true).on_hover_text(words);
    let _ = resp.clone().accessible_name(words);
    if resp.hovered() {
        paint.rect_filled(r, 6.0, p.border);
    }
    ux::icon_in(&paint, r, icon, p.text_secondary);
    focus_ring(&paint, p, r, 6.0, &resp);
    resp
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Good,
    Warn,
    Bad,
    Quiet,
}

pub(crate) fn badge(paint: &egui::Painter, p: &Palette, y: f32, left: Option<f32>, right: Option<f32>, text: &str, tone: Tone, room: f32) -> Rect {
    let (tint, ink) = match tone {
        Tone::Good => (p.green_tint, p.green),
        Tone::Warn => (p.amber_tint, p.amber),
        Tone::Bad => (p.danger_tint, p.danger),
        Tone::Quiet => (p.field, p.text_secondary),
    };
    let g = ux::galley(paint, text, types::CAPTION, ink, Some((room - 28.0).max(0.0)));
    let w = g.size().x + 30.0;
    let x = match (left, right) {
        (Some(l), _) => l,
        (None, Some(r)) => r - w,
        (None, None) => 0.0,
    };
    let r = Rect::from_min_size(pos2(x, y), vec2(w, 20.0));
    paint.rect_filled(r, 10.0, tint);
    paint.circle_filled(pos2(r.left() + 11.0, r.center().y), 3.0, ink);
    paint.galley(pos2(r.left() + 20.0, r.center().y - g.size().y / 2.0), g, ink.into());
    r
}

pub(crate) fn wrapped(paint: &egui::Painter, at: Pos2, width: f32, text: &str, ty: ux::Type, color: Colour, rows: usize) -> f32 {
    let g = ux::galley_rows(paint, text, ty, color, Some(width.max(0.0)), rows);
    let h = g.size().y;
    paint.galley(at, g, color.into());
    h
}

pub fn show(shell: &mut Shell, ui: &mut egui::Ui) {
    if shell.settings.is_none() || !ux::ready(ui.ctx()) {
        return;
    }
    let Some(mut dialog) = shell.settings.take() else { return };
    let p = *ux::palette(shell.state.theme.is_dark());
    let window = ui.max_rect();
    let mut close = false;
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        if dialog.agents.menu.is_some() {
            dialog.agents.menu = None;
        } else {
            close = true;
        }
    }
    let area = egui::Area::new(egui::Id::unique("settings")).role(egui::accesskit::Role::Dialog).accessible_name(tr("Settings"));
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_min_size(window.size());
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, ui.scope_id().with("settings.veil"));
        let body = dialog.body.max(MIN_BODY);
        let size = vec2(WIDTH.min(window.width() - 2.0 * EDGE).max(0.0), (HEADER + body + FOOTER).min(window.height() - 2.0 * EDGE).max(0.0));
        let frame = Rect::from_center_size(window.center(), size);
        let paint = ui.painter().clone();
        paint.add(egui::epaint::Shadow { offset: [0, 16], blur: 48, spread: 0, color: p.shadow.into() }.as_shape(frame, 16.0));
        paint.rect_filled(frame, 16.0, p.surface);
        paint.rect_stroke(frame, 16.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
        widgets::catch(ui, frame, ui.scope_id().with("settings.frame"));
        let at = |x: f32, y: f32| frame.min + vec2(x, y);
        ux::text(&paint, at(32.0, 22.0), &tr("Settings"), types::SECTION, p.text, Some((frame.width() - 120.0).max(0.0)));
        let x = Rect::from_min_size(at(frame.width() - 56.0, 20.0), Vec2::splat(32.0));
        let resp = control(shell, ui, "settings.close", "button", x, true).on_hover_text(tr("Close"));
        let _ = resp.clone().accessible_name(tr("Close"));
        if resp.hovered() {
            paint.rect_filled(x, 8.0, p.border);
        }
        ux::icon(&paint, x.min + vec2(9.0, 9.0), &icons::CLOSE, 14.0, p.text_secondary);
        focus_ring(&paint, &p, x, 8.0, &resp);
        close |= resp.clicked();
        let top = frame.top() + HEADER;
        let bottom = (frame.bottom() - FOOTER).max(top);
        paint.hline(frame.x_range(), top, Stroke::new(1.0, p.border));
        paint.hline(frame.x_range(), bottom, Stroke::new(1.0, p.border));
        paint.vline(frame.left() + NAV, top..=bottom, Stroke::new(1.0, p.border));
        let sections = [(Section::Profile, "profile", tr("Profile"), &icons::PERSON), (Section::Agents, "agents", tr("AI Agents"), &icons::AGENT)];
        for (i, (section, key, label, icon)) in sections.into_iter().enumerate() {
            let r = Rect::from_min_size(pos2(frame.left() + 16.0, top + 16.0 + 36.0 * i as f32), vec2(NAV - 32.0, 32.0));
            if r.bottom() > bottom {
                break;
            }
            let resp = control(shell, ui, &format!("settings.nav.{key}"), "tab", r, true);
            let _ = resp.clone().accessible_name(&label);
            let chosen = dialog.section == section;
            crate::widgets::say_shown(&resp, chosen);
            if chosen {
                paint.rect_filled(r, 6.0, p.accent_tint);
            } else if resp.hovered() {
                paint.rect_filled(r, 6.0, p.page);
            }
            let ink = if chosen { p.accent } else { p.text };
            ux::icon_in(
                &paint,
                Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), Vec2::splat(16.0)),
                icon,
                if chosen { p.accent } else { p.text_secondary },
            );
            ux::text_mid(&paint, r.left() + 34.0, r.center().y, &label, types::UI, ink, Some(r.width() - 44.0));
            focus_ring(&paint, &p, r, 6.0, &resp);
            if resp.clicked() && !chosen {
                dialog.section = section;
                dialog.agents.menu = None;
                crate::settings_agents::shown_again(&mut dialog.agents);
                crate::settings_agents::forget_drafts(ui.ctx(), &mut dialog.agents);
            }
        }
        let content = Rect::from_min_max(pos2(frame.left() + NAV + 1.0, top + 1.0), pos2(frame.right(), bottom - 1.0));
        let mut part = ui.new_child(egui::UiBuilder::new().max_rect(content));
        part.set_clip_rect(content);
        let reach = egui::ScrollArea::vertical()
            .id_salt(widgets::egui_id(match dialog.section {
                Section::Profile => "settings.body.profile",
                Section::Agents => "settings.body.agents",
            }))
            .auto_shrink([false, false])
            .max_height(content.height())
            .show(&mut part, |ui| {
                let (area, _) = ui.allocate_exact_size(vec2(content.width(), dialog.body.max(MIN_BODY) - 2.0), Sense::hover());
                let left = frame.left() + CONTENT_LEFT;
                let width = (frame.right() - CONTENT_RIGHT - left).max(0.0);
                match dialog.section {
                    Section::Profile => profile(shell, ui, &p, &mut dialog, &mut close, left, area.top(), width),
                    Section::Agents => crate::settings_agents::page(shell, ui, &p, &mut dialog.agents, left, area.top(), width),
                }
            })
            .inner;
        let wanted = (reach + 2.0).max(MIN_BODY);
        if (wanted - dialog.body).abs() > 0.5 {
            dialog.body = wanted;
            ui.ctx().request_repaint();
        }
        let g = ux::galley(&paint, &tr("Done"), types::UI, p.on_accent, None);
        let w = (g.size().x + 24.0).max(52.0);
        let done = Rect::from_min_size(pos2(frame.right() - 50.0 - w, bottom + 20.0), vec2(w, 32.0));
        let resp = control(shell, ui, "settings.done", "button", done, true);
        let _ = resp.clone().accessible_name(tr("Done"));
        paint.rect_filled(done, 6.0, if resp.hovered() { p.accent_fill.gamma_multiply(0.9) } else { p.accent_fill });
        paint.galley(done.center() - g.size() / 2.0, g, p.on_accent.into());
        focus_ring(&paint, &p, done, 6.0, &resp);
        close |= resp.clicked();
    });
    if close {
        shell.state.user_name = clean(&shell.state.user_name);
        crate::settings_agents::forget_drafts(ui.ctx(), &mut dialog.agents);
    } else {
        shell.settings = Some(dialog);
    }
}

fn profile(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, dialog: &mut Dialog, close: &mut bool, left: f32, top: f32, width: f32) -> f32 {
    let paint = ui.painter().clone();
    ux::text(&paint, pos2(left, top + 26.0), &tr("Profile"), types::LEAD, p.text, Some(width));
    #[rustfmt::skip]
    let about = tr("Your name shows as initials in the bar's avatar and is saved with each version, where anyone given a copy of the project can read it. Archforge never reads it from the computer's account.");
    let h = wrapped(&paint, pos2(left, top + 52.0), width, &about, types::UI, p.text_secondary, 3);
    let y = top + 52.0 + h + 28.0;
    ux::text(&paint, pos2(left, y), &tr("Your name"), types::SMALL, p.text_secondary, Some(width));
    let field = Rect::from_min_size(pos2(left, y + 22.0), vec2(300.0_f32.min(width - 40.0).max(0.0), 28.0));
    paint.rect_filled(field, 6.0, p.field);
    let font = types::UI.font();
    let row = ui.fonts_mut(|f| f.row_height(&font));
    let text_rect = Rect::from_min_size(pos2(field.left() + 8.0, field.center().y - row / 2.0), vec2((field.width() - 16.0).max(0.0), row));
    let hint = egui::RichText::new(NOBODY).font(font.clone()).color(p.text_muted);
    let edit = egui::TextEdit::singleline(&mut shell.state.user_name)
        .id(widgets::egui_id("settings.name"))
        .font(font)
        .text_color(p.text.into())
        .hint_text(hint)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .char_limit(MAX_NAME)
        .desired_width(text_rect.width());
    let resp = ui.put(text_rect, edit);
    let _ = resp.clone().accessible_name(tr("Your name"));
    widgets::record_visible(ui, &mut shell.registry, "settings.name", "field", field);
    if !dialog.focused {
        resp.request_focus();
        dialog.focused = true;
    }
    *close |= resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if resp.has_focus() {
        paint.rect_stroke(field, 6.0, Stroke::new(2.0, p.focus), StrokeKind::Inside);
    }
    let avatar = Rect::from_center_size(pos2(field.right() + 24.0, field.center().y), Vec2::splat(28.0));
    paint.rect_filled(avatar, 14.0, p.accent_tint);
    let g = ux::galley(&paint, &avatar_initials(shell), types::CAPTION, p.accent, None);
    paint.galley(avatar.center() - g.size() / 2.0, g, p.accent.into());
    field.bottom() + 24.0 - top
}

pub fn clean(name: &str) -> String {
    let one: String = name.chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
    one.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_kept_as_one_clean_line() {
        assert_eq!(clean("  Ada Lovelace \n"), "Ada Lovelace");
        assert_eq!(clean(&"x".repeat(200)).chars().count(), MAX_NAME);
        assert_eq!(clean("\u{7}"), "");
    }
}
