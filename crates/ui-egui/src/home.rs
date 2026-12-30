use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use ux::Colour;

use crate::canvas::Refusal;
use crate::i18n::tr;
use crate::panels::MenuId;
use crate::state::{RecentSort, RecentView};
use crate::theme::ThemeKind;
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, whole, widgets};

pub(crate) const STRIP: f32 = 32.0;
const STRIP_LEFT_MAC: f32 = 78.0;
const STRIP_LEFT: f32 = 10.0;
pub(crate) const BAR: f32 = 48.0;
const MARGIN: f32 = 72.0;
pub(crate) const GAP: f32 = 24.0;
const CARD: Vec2 = vec2(346.0, 170.0);
const TWO_UP: f32 = 1100.0;
const ONE_UP: f32 = 560.0;
const ROW: f32 = 52.0;
const ROW_PITCH: f32 = 56.0;
const CARD_HEIGHT: f32 = 200.0;
const BUTTON: f32 = 40.0;
const BUTTON_PAD: f32 = 16.0;
const BUTTON_GAP: f32 = 8.0;

pub(crate) fn ago(then: u64, now: u64) -> String {
    let s = now.saturating_sub(then);
    match s {
        0..60 => tr("Just now"),
        60..3_600 => crate::i18n::trn("{n} minute ago", "{n} minutes ago", s / 60),
        3_600..86_400 => crate::i18n::trn("{n} hour ago", "{n} hours ago", s / 3_600),
        86_400..172_800 => tr("Yesterday"),
        _ => crate::i18n::trn("{n} day ago", "{n} days ago", s / 86_400),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hue {
    Blue,
    Green,
    Purple,
    Amber,
}

impl Hue {
    fn ink(self, p: &Palette) -> Colour {
        match self {
            Hue::Blue => p.accent,
            Hue::Green => p.green,
            Hue::Purple => p.purple,
            Hue::Amber => p.amber,
        }
    }

    fn tint(self, p: &Palette) -> Colour {
        match self {
            Hue::Blue => p.accent_tint,
            Hue::Green => p.green_tint,
            Hue::Purple => p.purple_tint,
            Hue::Amber => p.amber_tint,
        }
    }
}

fn start_live(shell: &Shell, id: &str) -> bool {
    (id == "new-project" && shell.tabs.len() < crate::MAX_TABS && shell.picking.is_none()) || (id == "open-project" && shell.can_open_project())
}

pub(crate) fn can_open(shell: &Shell) -> bool {
    shell.services.pick_project.is_some() && shell.services.projects.is_some() && shell.tabs.len() < crate::MAX_TABS
}

fn can_open_recent(shell: &Shell) -> bool {
    shell.services.projects.is_some() && shell.picking.is_none()
}

const STARTS: [(&str, &str, &str, &str, &ux::Icon, Hue); 4] = [
    ("new-project", "New project", "A clean start for your next idea.", "Create project", &icons::PLUS, Hue::Blue),
    ("open-project", "Open a project", "Continue from a project on this device.", "Browse files", &icons::FOLDER, Hue::Green),
    ("example", "Explore an example", "Learn by navigating a connected model.", "Explore example", &icons::MAP, Hue::Purple),
    ("import", "Import a model", "Bring existing elements into a project.", "Choose a file", &icons::IMPORT, Hue::Amber),
];

const HIDDEN_STARTS: [&str; 2] = ["example", "import"];

fn shown_starts() -> Vec<&'static (&'static str, &'static str, &'static str, &'static str, &'static ux::Icon, Hue)> {
    STARTS.iter().filter(|s| !HIDDEN_STARTS.contains(&s.0)).collect()
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn start_texts() -> impl Iterator<Item = &'static str> {
    STARTS.iter().flat_map(|(_, title, line, link, _, _)| [*title, *line, *link])
}

pub fn show(shell: &mut Shell, ui: &mut egui::Ui) {
    let p = *ux::palette(shell.state.theme.is_dark());
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.page.into())).show(ui, |ui| {
        let full = ui.max_rect();
        if !ux::ready(ui.ctx()) {
            ui.ctx().request_repaint();
            return;
        }
        let strip = Rect::from_min_size(full.min, vec2(full.width(), STRIP));
        let bar = Rect::from_min_size(pos2(full.left(), strip.bottom()), vec2(full.width(), BAR));
        crate::home_search::open_if_asked(shell, ui.ctx());
        if !bar_row(shell, ui, &p, bar) {
            return;
        }
        title_strip(shell, ui, &p, strip, true);
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(body);
        page.spacing_mut().scroll = egui::style::ScrollStyle::floating();
        let notice = notice_words(shell).map(|words| Notice::laid_out(page.painter(), &p, words, body));
        let covered = notice.as_ref().map_or(0.0, |n| n.card.size.y + 2.0 * n.gap);
        let menu = shell.panels.menu.is_some();
        let taken = notice.as_ref().is_some_and(|n| n.scrolls() && page.rect_contains_pointer(n.inside()));
        let source = egui::scroll_area::ScrollSource { mouse_wheel: !taken, ..Default::default() };
        egui::ScrollArea::vertical().id_salt("home.page").auto_shrink([false, false]).scroll_source(source).show(&mut page, |ui| {
            let origin = ui.max_rect().min;
            let height = content(shell, ui, &p, origin, body.width(), body.height() - covered) + covered;
            ui.allocate_rect(Rect::from_min_size(origin, vec2(body.width(), height)), Sense::hover());
        });
        if let Some(notice) = notice
            && notice.show(shell, &mut page, &p, ["home.notice", "home.notice.close"], (true, !menu))
        {
            shell.open_error = None;
            shell.picker_error = None;
        }
    });
}

const NOTICE_CLOSE: f32 = 40.0;

pub(crate) struct Notice {
    card: Refusal,
    at: Pos2,
    gap: f32,
    words: String,
}

impl Notice {
    pub(crate) fn laid_out(paint: &egui::Painter, p: &Palette, words: String, body: Rect) -> Notice {
        let gap = ((body.height() - Refusal::height(1)) / 2.0).floor().clamp(0.0, GAP);
        let card = Refusal::laid_out(paint, p, &words, vec2(body.width() - 2.0 * GAP, body.height() - 2.0 * gap), NOTICE_CLOSE);
        let at = pos2(body.center().x - card.size.x / 2.0, body.bottom() - gap - card.size.y);
        Notice { card, at, gap, words }
    }

    pub(crate) fn scrolls(&self) -> bool {
        self.card.scrolls()
    }

    pub(crate) fn inside(&self) -> Rect {
        Rect::from_min_size(self.at, self.card.size).shrink(1.0)
    }

    pub(crate) fn show(self, shell: &mut Shell, page: &mut egui::Ui, p: &Palette, [id, close_id]: [&str; 2], (keys, escapes): (bool, bool)) -> bool {
        let (card, words) = self.card.frame(page.painter(), p, self.at, p.danger);
        page.painter().rect_stroke(card, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        let _ = page.interact(card, page.scope_id().with((id, "card")), Sense::CLICK | Sense::DRAG);
        if self.scrolls() {
            whole::scrolled(page, self.inside(), (words.min, self.card.text, p.text), (id, shell.failures, &self.words), keys);
        } else {
            whole::selectable(page, (words.min, self.card.text, p.text), id);
        }
        crate::widgets::announce(page, &mut shell.registry, id, card, &self.words);
        let close = Rect::from_center_size(pos2(card.right() - 22.0, card.top() + 20.0), Vec2::splat(24.0));
        let resp = control(shell, page, close_id, "button", close, true).on_hover_text(tr("Close"));
        let _ = resp.clone().accessible_name(tr("Close"));
        ux::icon_in(page.painter(), close, &icons::CLOSE, if resp.hovered() { p.text } else { p.text_muted });
        archforge_shell_api::panels::focus_ring(page.painter(), p, close, 6.0, &resp);
        resp.clicked() || escapes && page.input_mut(|i| crate::actions::take_alone(i, egui::Key::Escape))
    }
}

pub(crate) fn notice_words(shell: &Shell) -> Option<String> {
    match (&shell.open_error, &shell.picker_error) {
        (Some(why), _) => Some(crate::i18n::fmt(&tr("The project could not be opened: {why}"), &[("why", why)])),
        (None, why) => why.clone(),
    }
}

pub(crate) fn off_words(shell: &Shell) -> String {
    crate::panels::off_words_cx(&shell.cx_ref())
}

pub(crate) fn control(shell: &mut Shell, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool) -> egui::Response {
    shell.cx(|cx| crate::panels::control_cx(cx, ui, id, kind, rect, live))
}

pub(crate) fn named_control(shell: &mut Shell, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool, name: &str) -> egui::Response {
    shell.cx(|cx| crate::panels::named_control_cx(cx, ui, id, kind, rect, live, name))
}

pub(crate) fn title_strip(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, home_active: bool) -> bool {
    let paint = ui.painter();
    paint.rect_filled(r, 0.0, p.title_strip);
    if shell.top_inset > 0.0 {
        let drag = widgets::catch(ui, r, ui.scope_id().with("home.title-drag"));
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let zoomed = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!zoomed));
        }
    }
    let left = r.left() + if shell.top_inset > 0.0 { STRIP_LEFT_MAC } else { STRIP_LEFT };
    let mid = r.center().y;
    let home = Rect::from_center_size(pos2(left + 12.0, mid), Vec2::splat(24.0));
    let home_resp = control(shell, ui, "strip.home", "tab", home, true).on_hover_text(tr("Home"));
    widgets::say_shown(&home_resp, home_active);
    if home_resp.hovered() && !home_active {
        paint.rect_filled(home, 6.0, p.border);
    }
    ux::icon_mid(paint, home.center(), &icons::HOME, if home_active { p.accent } else { p.text_secondary });
    if home_resp.clicked() && !home_active {
        shell.go_home();
        return false;
    }
    let ghost = home.right() + 6.0;
    let live = shell.can_open_project();
    ux::icon_mid(paint, pos2(ghost + 13.0, mid), &icons::PLUS, if live { p.text_secondary } else { p.text_muted });
    let words = tr("Open project…");
    let label = ux::text_mid(paint, ghost + 24.0, mid, &words, types::UI, if live { p.text } else { p.text_muted }, None);
    let ghost_rect = Rect::from_min_max(pos2(ghost, mid - 12.0), pos2(label.right() + 8.0, mid + 12.0));
    if named_control(shell, ui, "strip.open-project", "button", ghost_rect, live, &words).clicked() && live {
        shell.open_from_picker();
    }
    crate::menu_bar::show(shell, ui, p, r, ghost_rect.right() + 8.0);
    let dark = shell.state.theme.is_dark();
    let switch = Rect::from_center_size(pos2(r.right() - 24.0, mid), Vec2::splat(24.0));
    let hint = if dark { tr("Switch to the light appearance") } else { tr("Switch to the dark appearance") };
    let resp = control(shell, ui, "strip.theme", "button", switch, true).on_hover_text(hint);
    if resp.hovered() {
        paint.rect_filled(switch, 6.0, p.border);
    }
    ux::icon_mid(paint, switch.center(), if dark { &icons::SUN } else { &icons::MOON }, p.text_secondary);
    if resp.clicked() {
        shell.state.theme = if dark { ThemeKind::Light } else { ThemeKind::Dark };
    }
    true
}

fn bar_row(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) -> bool {
    let paint = ui.painter();
    paint.rect_filled(r, 0.0, p.surface);
    paint.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 1.0), r.max), 0.0, p.border);
    let wordmark = brand(paint, p, r);
    let mut end = wordmark.right();
    if !shell.tabs.is_empty() {
        let (tabs_end, changed) = crate::workspace::project_tabs(shell, ui, p, r, wordmark.right());
        if changed {
            return false;
        }
        end = tabs_end;
    }
    bar_tail(shell, ui, p, r, end + 24.0, "home.header", &tr("Search projects and actions"), "field");
    true
}

pub(crate) fn bar_mid(r: Rect) -> f32 {
    r.top() + (r.height() - 1.0) / 2.0
}

pub(crate) fn brand(paint: &egui::Painter, p: &Palette, r: Rect) -> Rect {
    let mid = bar_mid(r);
    let mark = Rect::from_center_size(pos2(r.left() + 28.0, mid), Vec2::splat(28.0));
    let side = (mark.width() * paint.ctx().pixels_per_point()).round().max(1.0) as usize;
    match ux::app_icon(paint.ctx(), side) {
        Some(icon) => {
            paint.image(icon.id(), mark, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), ux::UNTINTED.into());
        }
        None => {
            paint.rect_filled(mark, 6.0, p.accent_fill);
            ux::icon_exact(paint, mark.center() - vec2(11.33, 10.67) / 2.0, &icons::MARK_A, 11.33, 1.6, p.on_accent);
        }
    }
    let arch = ux::text_mid(paint, mark.right() + 10.0, mid, "Arch", types::LEAD_STRONG, p.text, None);
    let forge = ux::text_mid(paint, arch.right(), mid, "Forge", types::LEAD_STRONG, p.brand, None);
    arch.union(forge)
}

pub(crate) const SEARCH_MIN: f32 = 160.0;

pub(crate) const RECENT_SORT: MenuId = MenuId::shell("recent-sort");
pub(crate) const RECENT: MenuId = MenuId::shell("recent");
pub(crate) const PINNED: MenuId = MenuId::shell("pinned");

#[allow(clippy::too_many_arguments, reason = "the bar's two screens differ in their ids, placeholder and search kind")]
pub(crate) fn bar_tail(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    r: Rect,
    start: f32,
    prefix: &str,
    placeholder: &str,
    search_kind: &'static str,
) {
    let paint = ui.painter().clone();
    let paint = &paint;
    let mid = bar_mid(r);
    let right = r.right();
    {
        let avatar = Rect::from_center_size(pos2(right - 30.0, mid), Vec2::splat(28.0));
        let resp = control(shell, ui, &format!("{prefix}.account"), "button", avatar, true).on_hover_text(tr("Settings"));
        paint.rect_filled(avatar, 14.0, if resp.hovered() { p.accent_tint.gamma_multiply(0.85) } else { p.accent_tint });
        let g = ux::galley(paint, &crate::settings::avatar_initials(shell), types::CAPTION_STRONG, p.accent, None);
        paint.galley(avatar.center() - g.size() / 2.0, g, p.accent.into());
        if resp.clicked() {
            crate::settings::open(shell);
        }
    }
    let help = Rect::from_center_size(pos2(right - 68.0, mid), Vec2::splat(28.0));
    let resp = control(shell, ui, &format!("{prefix}.help"), "button", help, true).on_hover_text(tr("About Archforge"));
    if resp.hovered() {
        paint.rect_filled(help, 8.0, p.border);
    }
    ux::icon_mid(paint, help.center(), &icons::HELP, p.text_secondary);
    if resp.clicked() {
        crate::support::open(shell);
    }
    let end = help.left() - 12.0;
    let start = if prefix == "workspace.header" { crate::version_chip::bar(shell, ui, p, mid, start, end) } else { (end - 300.0).max(start) };
    shell.home_search.cramped = end - start < SEARCH_MIN;
    if shell.home_search.cramped && shell.home_search.open {
        crate::home_search::close(shell);
    }
    if end - start >= SEARCH_MIN {
        let field = Rect::from_min_max(pos2(start, mid - 15.0), pos2(end, mid + 15.0));
        if prefix == "home.header" || prefix == "workspace.header" {
            crate::home_search::field(shell, ui, p, field, placeholder, prefix);
            return;
        }
        paint.rect_filled(field, 15.0, p.page);
        paint.rect_stroke(field, 15.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        ux::icon_mid(paint, pos2(field.left() + 18.0, mid), &icons::SEARCH, p.text_secondary);
        let chord = if ui.ctx().os() == egui::os::OperatingSystem::Mac { "⌘K" } else { "Ctrl K" };
        let key = ux::galley(paint, chord, types::CAPTION, p.text_muted, None);
        let key_at = pos2(field.right() - 14.0 - key.size().x, mid - key.size().y / 2.0);
        let room = (key_at.x - 8.0 - (field.left() + 32.0)).max(0.0);
        ux::text_mid(paint, field.left() + 32.0, mid, placeholder, types::UI, p.text_secondary, Some(room));
        paint.galley(key_at, key, p.text_muted.into());
        named_control(shell, ui, &format!("{prefix}.search"), search_kind, field, false, placeholder);
    }
}

pub(crate) fn initials(name: &str) -> Option<String> {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let first = |w: &str| w.chars().next();
    let out: String = match words.as_slice() {
        [] => return None,
        [one] => one.chars().take(2).collect(),
        [a, .., z] => first(a).into_iter().chain(first(z)).collect(),
    };
    Some(out.to_uppercase())
}

fn button_rect(paint: &egui::Painter, at: Pos2, label: &str, icon: bool) -> (Rect, std::sync::Arc<egui::Galley>) {
    let g = ux::galley(paint, label, types::UI_STRONG, ux::PLACEHOLDER_INK, None);
    let icon_w = if icon { 18.0 + BUTTON_GAP } else { 0.0 };
    (Rect::from_min_size(at, vec2(BUTTON_PAD * 2.0 + icon_w + g.size().x, BUTTON)), g)
}

fn content(shell: &mut Shell, ui: &egui::Ui, p: &Palette, origin: Pos2, width: f32, view_height: f32) -> f32 {
    let paint = ui.painter().clone();
    let left = origin.x + MARGIN;
    let right = origin.x + width - MARGIN;
    let inner = (right - left).max(0.0);
    let at = |x: f32, y: f32| pos2(left + x, origin.y + y);
    let shown = ux::text(&paint, at(0.0, 39.0), &tr("Welcome home").to_uppercase(), types::EYEBROW, p.accent, None);
    widgets::say(ui, "home.eyebrow", shown, &tr("Welcome home"), None);
    let shown = ux::text(&paint, at(0.0, 67.0), &tr("Welcome to Archforge"), types::DISPLAY, p.text, Some(inner));
    widgets::say(ui, "home.title", shown, &tr("Welcome to Archforge"), Some(1));
    let shown = ux::text(
        &paint,
        at(0.0, 124.0),
        &tr("Start with the big picture. Or with one detail. Bring it all together."),
        types::LEAD,
        p.text_secondary,
        Some(inner),
    );
    widgets::say(ui, "home.lead", shown, &tr("Start with the big picture. Or with one detail. Bring it all together."), None);
    let mut y = 175.0;
    if shell.dolt_missing.is_some() {
        dolt_notice(shell, ui, p, &paint, Rect::from_min_size(at(0.0, y), vec2(inner, 92.0)));
        y += 128.0;
    } else if !shell.state.home_banner_closed {
        banner(shell, ui, p, &paint, Rect::from_min_size(at(0.0, y), vec2(inner, 92.0)));
        y += 128.0;
    }
    let shown = ux::text(&paint, at(0.0, y), &tr("Start something"), types::SECTION, p.text, Some(inner));
    widgets::say(ui, "home.start.title", shown, &tr("Start something"), Some(2));
    let shown = ux::text(
        &paint,
        at(0.0, y + 33.0),
        &tr("Choose a starting point. You can change direction at any time."),
        types::UI,
        p.text_secondary,
        Some(inner),
    );
    widgets::say(ui, "home.start.lead", shown, &tr("Choose a starting point. You can change direction at any time."), None);
    let starts = shown_starts();
    let columns_for_width: usize = if inner >= TWO_UP {
        4
    } else if inner >= ONE_UP {
        2
    } else {
        1
    };
    let per_row = columns_for_width.min(starts.len().max(1));
    let card_w = (inner - GAP * (per_row as f32 - 1.0)) / per_row as f32;
    let cards_top = y + 72.0;
    for (i, start) in starts.iter().enumerate() {
        let (row, col) = (i / per_row, i % per_row);
        let r = Rect::from_min_size(at(col as f32 * (card_w + GAP), cards_top + row as f32 * (CARD.y + GAP)), vec2(card_w, CARD.y));
        start_card(shell, ui, p, &paint, r, start);
    }
    let rows = starts.len().div_ceil(per_row);
    y = cards_top + rows as f32 * CARD.y + (rows as f32 - 1.0) * GAP + 38.0;
    let shown = ux::text(&paint, at(0.0, y), &tr("Pinned folders"), types::SUBSECTION, p.text, Some(inner));
    widgets::say(ui, "home.pinned.title", shown, &tr("Pinned folders"), Some(2));
    let shown = ux::text(&paint, at(0.0, y + 30.0), &tr("Keep your project locations close."), types::UI, p.text_secondary, Some(inner));
    widgets::say(ui, "home.pinned.lead", shown, &tr("Keep your project locations close."), None);
    let mut x = 0.0;
    let mut tiles_top = y + 70.0;
    for (i, folder) in shell.state.pinned.clone().iter().enumerate() {
        if x > 0.0 && x + 328.0 > inner {
            x = 0.0;
            tiles_top += 86.0;
        }
        pinned_tile(shell, ui, p, &paint, Rect::from_min_size(at(x, tiles_top), vec2(328.0f32.min(inner), 66.0)), i, folder);
        x += 348.0;
    }
    if x > 0.0 && x + 234.0 > inner {
        x = 0.0;
        tiles_top += 86.0;
    }
    if shell.state.pinned.len() < crate::state::MAX_PINNED {
        let pin = Rect::from_min_size(at(x, tiles_top), vec2(234.0f32.min(inner), 66.0));
        let live = crate::actions::available(shell, "home.pin-folder");
        let label = tr("Pin a folder");
        let resp = named_control(shell, ui, "home.pin-folder", "button", pin, live, &label);
        paint.rect_stroke(pin, 10.0, Stroke::new(1.0, if live && resp.hovered() { p.border_hover } else { p.border }), StrokeKind::Inside);
        ux::icon(&paint, pin.min + vec2(20.0, 24.0), &icons::PLUS, 18.0, p.text_secondary);
        ux::text(&paint, pin.min + vec2(52.0, 23.0), &label, types::BODY, p.text_secondary, Some(pin.width() - 62.0));
        if live && resp.clicked() {
            shell.pin_from_picker();
        }
    }
    y = tiles_top + 106.0;
    let shown = ux::text(&paint, at(0.0, y), &tr("Recent projects"), types::SECTION, p.text, Some(inner - 280.0));
    widgets::say(ui, "home.recent.title", shown, &tr("Recent projects"), Some(2));
    let shown = ux::text(&paint, at(0.0, y + 32.0), &tr("Pick up in the exact view you left."), types::UI, p.text_secondary, Some(inner - 280.0));
    widgets::say(ui, "home.recent.lead", shown, &tr("Pick up in the exact view you left."), None);
    let line = origin.y + y + 14.5;
    let switch = Rect::from_min_size(pos2(right - 118.0, line - 19.0), vec2(118.0, 38.0));
    let chevron = Rect::from_min_size(pos2(switch.left() - 43.5, line - 8.0), Vec2::splat(16.0));
    let sort_word = match shell.state.recent_sort {
        RecentSort::LastOpened => tr("Last opened"),
        RecentSort::Name => tr("Name"),
    };
    let sort_label = ux::galley(&paint, &sort_word, types::SMALL, p.text_secondary, None);
    let sort_at = pos2(chevron.left() - 20.5 - sort_label.size().x, line - 8.5);
    let sort = Rect::from_min_max(pos2(sort_at.x - 8.0, switch.top()), pos2(chevron.right() + 8.0, switch.bottom()));
    let sort_open = shell.panels.menu == Some(RECENT_SORT);
    let sort_resp = control(shell, ui, "home.recent.sort", "button", sort, true)
        .on_hover_text(tr("Sort"))
        .accessible_name(format!("{}: {sort_word}", tr("Sort")));
    if sort_resp.hovered() || sort_open {
        paint.rect_filled(sort, 8.0, p.surface);
    }
    paint.galley(sort_at, sort_label, p.text_secondary.into());
    ux::icon(&paint, chevron.min + vec2(4.0, 6.0), &icons::CHEVRON_DOWN, 8.0, p.text_secondary);
    if sort_resp.clicked() {
        shell.panels.menu = if sort_open { None } else { Some(RECENT_SORT) };
    }
    paint.rect_filled(switch, 8.0, p.surface);
    paint.rect_stroke(switch, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let list = Rect::from_min_size(switch.min + vec2(4.0, 4.0), vec2(51.0, 30.0));
    let grid = Rect::from_min_size(switch.min + vec2(63.0, 4.0), vec2(51.0, 30.0));
    for (b, view, icon, key, hint) in
        [(list, RecentView::List, &icons::LIST, "list", tr("List")), (grid, RecentView::Gallery, &icons::GRID, "grid", tr("Gallery"))]
    {
        let on = shell.state.recent_view == view;
        if on {
            paint.rect_filled(b, 5.0, p.accent_tint);
        }
        ux::icon_in(&paint, b, icon, if on { p.accent } else { p.text_secondary });
        let resp = control(shell, ui, &format!("home.recent.{key}"), "radio", b, true).on_hover_text(hint);
        widgets::say_on(&resp, on);
        if resp.clicked() {
            shell.state.recent_view = view;
        }
    }
    let mut row_top = y + 75.0;
    if shell.state.recent.is_empty() {
        let shown = ux::text(&paint, at(0.0, row_top), &tr("No recent projects yet"), types::UI, p.text_secondary, Some(inner));
        widgets::say(ui, "home.recent.empty", shown, &tr("No recent projects yet"), None);
        let shown = ux::text(
            &paint,
            at(0.0, row_top + 28.0),
            &tr("Projects you create or open will appear here."),
            types::SMALL,
            p.text_secondary,
            Some(inner),
        );
        widgets::say(ui, "home.recent.empty.lead", shown, &tr("Projects you create or open will appear here."), None);
        row_top += 45.0 + 11.0;
    } else {
        let now = now();
        let projects = sorted_recent(&shell.state.recent, shell.state.recent_sort);
        match shell.state.recent_view {
            RecentView::List => {
                for (i, project) in projects.iter().enumerate() {
                    let row = Rect::from_min_size(at(0.0, row_top), vec2(inner, ROW));
                    if recent_row(shell, ui, p, &paint, row, i, project, now) {
                        shell.open_path(&project.path);
                    }
                    row_top += ROW_PITCH;
                }
                row_top += ROW - ROW_PITCH + 11.0;
            }
            RecentView::Gallery => {
                let columns = columns_for_width as f32;
                let width = ((inner - (columns - 1.0) * GAP) / columns).max(0.0);
                for (i, project) in projects.iter().enumerate() {
                    let (row, column) = ((i as f32 / columns).floor(), i as f32 % columns);
                    let card = Rect::from_min_size(at(column * (width + GAP), row_top + row * (CARD_HEIGHT + GAP)), vec2(width, CARD_HEIGHT));
                    if recent_card(shell, ui, p, &paint, card, i, project, now) {
                        shell.open_path(&project.path);
                    }
                }
                let rows = (projects.len() as f32 / columns).ceil();
                row_top += rows * (CARD_HEIGHT + GAP) - GAP + 11.0;
            }
        }
    }
    if shell.panels.menu == Some(RECENT_SORT) {
        let anchor = Rect::from_min_max(pos2((sort.right() - 160.0).min(sort.left()), sort.top()), sort.max);
        let items = [tr("Last opened"), tr("Name")];
        match crate::panels::menu(shell, ui, p, anchor, "home.recent.sort", &items) {
            Some(0) => shell.state.recent_sort = RecentSort::LastOpened,
            Some(_) => shell.state.recent_sort = RecentSort::Name,
            None => {}
        }
    }
    let rule = row_top.max(view_height - 31.0);
    paint.rect_filled(Rect::from_min_size(at(0.0, rule), vec2(inner, 1.0)), 0.0, p.border);
    let shown = ux::text(&paint, at(0.0, rule + 10.0), &tr("Your models, your workspace."), types::TINY, p.text_secondary, Some(inner / 2.0));
    widgets::say(ui, "home.footer", shown, &tr("Your models, your workspace."), None);
    let words = tr("Help & shortcuts");
    let help = ux::galley(&paint, &words, types::TINY, p.text_secondary, None);
    let help_at = pos2(right - help.size().x, origin.y + rule + 10.0);
    let help_rect = Rect::from_min_size(help_at, help.size());
    paint.galley(help_at, help, p.text_secondary.into());
    named_control(shell, ui, "home.footer.help", "link", help_rect.expand(4.0), false, &words);
    rule + 31.0
}

fn banner(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, r: Rect) {
    paint.rect_filled(r, 12.0, p.surface);
    paint.rect_stroke(r, 12.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let tile = Rect::from_min_size(r.min + vec2(20.0, 22.0), Vec2::splat(48.0));
    paint.rect_filled(tile, 12.0, p.accent_tint);
    ux::icon_in_tile(paint, tile, &icons::CHAT, p.accent);
    let (whats_new, new_label) = button_rect(paint, Pos2::ZERO, &tr("What’s new"), false);
    let whats_new = whats_new.translate(vec2(r.right() - 68.0 - whats_new.width(), r.top() + 26.0));
    let (community, community_label) = button_rect(paint, Pos2::ZERO, &tr("Community"), true);
    let community = community.translate(vec2(whats_new.left() - 12.0 - community.width(), r.top() + 26.0));
    let room = Some((community.left() - r.left() - 86.0 - 24.0).max(0.0));
    let shown = ux::text(paint, r.min + vec2(86.0, 21.5), &tr("Build better, together."), types::LEAD_STRONG, p.text, room);
    widgets::say(ui, "home.banner.title", shown, &tr("Build better, together."), Some(2));
    let shown = ux::text(
        paint,
        r.min + vec2(86.0, 51.5),
        &tr("Get help, share ideas, and help shape the future of Archforge."),
        types::UI,
        p.text_secondary,
        room,
    );
    widgets::say(ui, "home.banner.lead", shown, &tr("Get help, share ideas, and help shape the future of Archforge."), None);
    for (id, b, label, chat) in [("community", community, community_label, true), ("whats-new", whats_new, new_label, false)] {
        paint.rect_filled(b, 8.0, p.surface);
        paint.rect_stroke(b, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        let mut x = b.left() + BUTTON_PAD;
        if chat {
            ux::icon(paint, pos2(x, b.top() + 11.0), &icons::CHAT, 18.0, p.text);
            x += 18.0 + BUTTON_GAP;
        }
        named_control(shell, ui, &format!("home.banner.{id}"), "button", b, false, label.text());
        paint.galley(pos2(x, b.top() + 10.5), label, p.text.into());
    }
    let close = Rect::from_min_size(pos2(r.right() - 34.0, r.top() + 20.0), Vec2::splat(14.0));
    let resp = control(shell, ui, "home.banner.close", "button", close.expand(8.0), true).on_hover_text(tr("Close"));
    ux::icon(paint, close.min, &icons::CLOSE, 14.0, if resp.hovered() { p.text } else { p.text_muted });
    if resp.clicked() {
        shell.state.home_banner_closed = true;
    }
}

pub(crate) const DOLT_INSTALL: &str = "https://docs.dolthub.com/introduction/installation";

fn dolt_notice(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, r: Rect) {
    paint.rect_filled(r, 12.0, p.surface);
    paint.rect_stroke(r, 12.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let tile = Rect::from_min_size(r.min + vec2(20.0, 22.0), Vec2::splat(48.0));
    paint.rect_filled(tile, 12.0, p.amber_tint);
    ux::icon_in_tile(paint, tile, &icons::SCHEMA, p.amber);
    let (again, again_label) = button_rect(paint, Pos2::ZERO, &tr("Look again"), false);
    let again = again.translate(vec2(r.right() - 26.0 - again.width(), r.top() + 26.0));
    let (install, install_label) = button_rect(paint, Pos2::ZERO, &tr("Install Dolt"), true);
    let install = install.translate(vec2(again.left() - 12.0 - install.width(), r.top() + 26.0));
    let room = Some((install.left() - r.left() - 86.0 - 24.0).max(0.0));
    let shown = ux::text(paint, r.min + vec2(86.0, 21.5), &tr("Install Dolt to keep your projects"), types::LEAD_STRONG, p.text, room);
    widgets::say(ui, "home.dolt.title", shown, &tr("Install Dolt to keep your projects"), Some(2));
    let shown = ux::text(
        paint,
        r.min + vec2(86.0, 51.5),
        &tr("Archforge keeps every project in a Dolt database, and finds no Dolt 2.9 or later on this computer."),
        types::UI,
        p.text_secondary,
        room,
    );
    widgets::say(
        ui,
        "home.dolt.lead",
        shown,
        &tr("Archforge keeps every project in a Dolt database, and finds no Dolt 2.9 or later on this computer."),
        None,
    );
    let looking = shell.looking_for_dolt();
    for (id, b, label, link, live) in [("install", install, install_label, true, true), ("look-again", again, again_label, false, !looking)] {
        let resp = named_control(shell, ui, &format!("home.dolt.{id}"), "button", b, live, label.text());
        paint.rect_filled(b, 8.0, if live && resp.hovered() { p.page } else { p.surface });
        paint.rect_stroke(b, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        let ink = if live { p.text } else { p.text_muted };
        let mut x = b.left() + BUTTON_PAD;
        if link {
            ux::icon(paint, pos2(x + 1.0, b.center().y - 4.0), &icons::LINK, 16.0, ink);
            x += 18.0 + BUTTON_GAP;
        }
        paint.galley(pos2(x, b.top() + 10.5), label, ink.into());
        if live && resp.clicked() {
            if link {
                ui.ctx().open_url(egui::OpenUrl::new_tab(DOLT_INSTALL));
            } else {
                shell.look_for_dolt();
            }
        }
    }
}

fn start_card(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    r: Rect,
    (id, title, line, link, icon, hue): &(&str, &str, &str, &str, &ux::Icon, Hue),
) {
    let live = start_live(shell, id);
    let title = tr(title);
    let resp = named_control(shell, ui, &format!("home.start.{id}"), "card", r, live, &title);
    widgets::describe(&resp, &widgets::row_name([tr(line).as_str(), tr(link).as_str()]));
    let border = if live && resp.hovered() { p.border_hover } else { p.border };
    if live && resp.clicked() {
        if *id == "open-project" {
            shell.open_from_picker();
        } else {
            crate::new_project::open(shell);
        }
    }
    paint.rect_filled(r, 12.0, p.surface);
    paint.rect_stroke(r, 12.0, Stroke::new(1.0, border), StrokeKind::Inside);
    let tile = Rect::from_min_size(r.min + vec2(20.0, 20.0), Vec2::splat(36.0));
    paint.rect_filled(tile, 9.0, hue.tint(p));
    ux::icon_in_tile(paint, tile, icon, hue.ink(p));
    ux::text(paint, r.min + vec2(70.0, 25.5), &title, types::CARD_TITLE, p.text, Some(r.width() - 90.0));
    let g = ux::galley_rows(paint, &tr(line), types::BODY, p.text_secondary, Some(r.width() - 40.0), 2);
    paint.galley(r.min + vec2(20.0, 76.0), g, p.text_secondary.into());
    ux::text(paint, r.min + vec2(20.0, 131.0), &tr(link), types::UI_STRONG, hue.ink(p), Some(r.width() - 76.0));
    ux::icon(paint, pos2(r.right() - 36.0, r.top() + 132.5), &icons::ARROW, 16.0, hue.ink(p));
}

fn pinned_tile(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, r: Rect, i: usize, folder: &std::path::Path) {
    let live = shell.can_open_project();
    let resp = control(shell, ui, &format!("home.pinned.{i}"), "card", r, live).on_hover_text(folder.display().to_string());
    let off = (!live).then(|| off_words(shell));
    paint.rect_filled(r, 10.0, p.surface);
    paint.rect_stroke(r, 10.0, Stroke::new(1.0, if live && resp.hovered() { p.border_hover } else { p.border }), StrokeKind::Inside);
    ux::icon(paint, r.min + vec2(20.0, 21.5), &icons::FOLDER, 23.0, p.text_secondary);
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let place = match folder.parent().and_then(|p| p.file_name()) {
        Some(parent) => format!("{} / {name}", parent.to_string_lossy()),
        None => folder.display().to_string(),
    };
    let resp = widgets::name_control(resp, if name.is_empty() { &place } else { &name }, off.as_deref());
    if !live && !name.is_empty() {
        widgets::describe(&resp, &place);
    }
    ux::text(paint, r.min + vec2(57.0, 13.0), &name, types::BODY_STRONG, p.text, Some(r.width() - 106.0));
    ux::text(paint, r.min + vec2(57.0, 37.0), &place, types::CAPTION, p.text_secondary, Some(r.width() - 106.0));
    let more = Rect::from_center_size(pos2(r.right() - 24.5, r.center().y), Vec2::splat(28.0));
    let menu = PINNED.at(i);
    let open = shell.panels.menu == Some(menu);
    let more_resp = control(shell, ui, &format!("home.pinned.{i}.more"), "button", more, true).on_hover_text(tr("More"));
    if more_resp.hovered() || open {
        paint.rect_filled(more, 6.0, p.page);
    }
    ux::icon_mid(paint, more.center(), &icons::MORE, if more_resp.hovered() || open { p.text_secondary } else { p.text_muted });
    if more_resp.clicked() {
        shell.panels.menu = if open { None } else { Some(menu) };
    } else if live && resp.clicked() {
        shell.open_from_picker_in(Some(folder));
    }
    if shell.panels.menu == Some(menu) {
        let anchor = Rect::from_min_max(pos2(more.right() - 180.0, more.top()), more.max);
        let items: Vec<String> = if live { vec![tr("Open a project here"), tr("Unpin")] } else { vec![tr("Unpin")] };
        if let Some(k) = crate::panels::menu(shell, ui, p, anchor, &format!("home.pinned.{i}.menu"), &items) {
            if live && k == 0 {
                shell.open_from_picker_in(Some(folder));
            } else {
                shell.state.unpin(folder);
            }
        }
    }
}

pub(crate) fn now() -> u64 {
    crate::clock::now()
}

fn sorted_recent(recent: &[crate::state::RecentProject], sort: RecentSort) -> Vec<crate::state::RecentProject> {
    let mut out = recent.to_vec();
    out.sort_by_key(|r| std::cmp::Reverse(r.opened));
    if sort == RecentSort::Name {
        out.sort_by_cached_key(|r| r.name.to_lowercase());
    }
    out
}

fn model_thumb(p: &Palette, paint: &egui::Painter, r: Rect, hue: Hue) {
    let k = (r.width() / 82.0).min(r.height() / 48.0);
    let art = Rect::from_center_size(r.center(), vec2(82.0, 48.0) * k);
    paint.rect_filled(r, 6.0, hue.tint(p));
    ux::icon(paint, art.min + vec2(23.0, 14.0) * k, &icons::MODEL_LINKS, 36.0 * k, hue.ink(p));
    for (x, y) in [(11.0, 7.0), (48.0, 7.0), (11.0, 28.0), (48.0, 28.0)] {
        let e = Rect::from_min_size(art.min + vec2(x, y) * k, vec2(23.0, 13.0) * k);
        paint.rect_filled(e, 2.0, p.surface);
        paint.rect_stroke(e, 2.0, Stroke::new(1.0, hue.ink(p)), StrokeKind::Inside);
    }
}

#[allow(clippy::too_many_arguments, reason = "a card takes its place in the gallery and the time it is read at")]
fn recent_card(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    r: Rect,
    i: usize,
    project: &crate::state::RecentProject,
    now: u64,
) -> bool {
    let live = can_open_recent(shell);
    let mut resp = named_control(shell, ui, &format!("home.recent.{i}"), "card", r, live, &project.name);
    if live {
        resp = resp.on_hover_text(project.path.display().to_string());
    }
    paint.rect_filled(r, 12.0, p.surface);
    paint.rect_stroke(r, 12.0, Stroke::new(1.0, if live && resp.hovered() { p.border_hover } else { p.border }), StrokeKind::Inside);
    let thumb = Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2((r.width() - 16.0).max(0.0), 112.0));
    model_thumb(p, paint, thumb, [Hue::Blue, Hue::Green, Hue::Purple][i % 3]);
    let w = (r.width() - 32.0).max(0.0);
    ux::text(paint, r.min + vec2(16.0, 132.0), &project.name, types::BODY_STRONG, p.text, Some(w));
    let place = shell.location_of(&project.path).unwrap_or_default();
    let when = ago(project.opened, now);
    widgets::describe(&resp, &widgets::row_name([if live { "" } else { place.as_str() }, when.as_str()]));
    ux::text(paint, r.min + vec2(16.0, 156.0), &place, types::CAPTION, p.text_secondary, Some(w));
    ux::text(paint, r.min + vec2(16.0, 176.0), &when, types::SMALL, p.text_secondary, Some(w));
    let more = Rect::from_center_size(pos2(r.right() - 26.0, r.bottom() - 26.0), Vec2::splat(28.0));
    let picked = recent_more(shell, ui, p, paint, r, more, i, project);
    picked || (live && resp.clicked() && !more_hit(ui, more))
}

fn more_hit(ui: &egui::Ui, more: Rect) -> bool {
    ui.input(|i| i.pointer.interact_pos().is_some_and(|at| more.contains(at)))
}

#[allow(clippy::too_many_arguments, reason = "the button sits on the row or card that owns it")]
fn recent_more(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    owner: Rect,
    more: Rect,
    i: usize,
    project: &crate::state::RecentProject,
) -> bool {
    let menu = RECENT.at(i);
    let open = shell.panels.menu == Some(menu);
    let over = ui.input(|inp| inp.pointer.hover_pos().is_some_and(|at| owner.contains(at)));
    let resp = control(shell, ui, &format!("home.recent.{i}.more"), "button", more, over || open).on_hover_text(tr("More"));
    if over || open {
        if resp.hovered() || open {
            paint.rect_filled(more, 6.0, p.page);
        }
        ux::icon_mid(paint, more.center(), &icons::MORE, if resp.hovered() || open { p.text_secondary } else { p.text_muted });
    }
    if resp.clicked() {
        shell.panels.menu = if open { None } else { Some(menu) };
    }
    if shell.panels.menu != Some(menu) {
        return false;
    }
    let anchor = Rect::from_min_max(pos2(more.right() - 220.0, more.top()), more.max);
    let live = can_open_recent(shell);
    let items: Vec<String> = if live { vec![tr("Open"), tr("Remove from recent projects")] } else { vec![tr("Remove from recent projects")] };
    match crate::panels::menu(shell, ui, p, anchor, &format!("home.recent.{i}.menu"), &items) {
        Some(0) if live => true,
        Some(_) => {
            shell.state.forget(&project.path);
            false
        }
        None => false,
    }
}

#[allow(clippy::too_many_arguments, reason = "a row takes its place in the list and the time it is read at")]
fn recent_row(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    r: Rect,
    i: usize,
    project: &crate::state::RecentProject,
    now: u64,
) -> bool {
    let live = can_open_recent(shell);
    let mut resp = named_control(shell, ui, &format!("home.recent.{i}"), "row", r, live, &project.name);
    if live {
        resp = resp.on_hover_text(project.path.display().to_string());
    }
    if live && resp.hovered() {
        paint.rect_filled(r, 8.0, p.surface);
        paint.rect_stroke(r, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    model_thumb(p, paint, Rect::from_min_size(r.min + vec2(12.0, 2.0), vec2(82.0, 48.0)), [Hue::Blue, Hue::Green, Hue::Purple][i % 3]);
    let w = r.width();
    ux::text(paint, r.min + vec2(112.0, 6.0), &project.name, types::BODY_STRONG, p.text, Some(w * 0.674 - 136.0));
    let view = project.view.as_ref().filter(|v| !v.label.is_empty());
    let last = view.map(|v| crate::i18n::fmt(&tr("Last view: {name}"), &[("name", &v.label)])).unwrap_or_default();
    let place = widgets::row_name([shell.location_of(&project.path).unwrap_or_default().as_str(), last.as_str()]);
    ux::text(paint, r.min + vec2(112.0, 30.0), &place, types::CAPTION, p.text_secondary, Some(w * 0.674 - 136.0));
    let when = ago(project.opened, now);
    widgets::describe(&resp, &widgets::row_name([if live { last.as_str() } else { place.as_str() }, when.as_str()]));
    ux::text(paint, r.min + vec2(w * 0.801, 17.5), &when, types::SMALL, p.text_secondary, Some(w * 0.12));
    ux::icon(paint, pos2(r.right() - 32.0, r.top() + 18.0), &icons::ARROW, 16.0, p.accent);
    let more = Rect::from_center_size(pos2(r.right() - 64.0, r.center().y), Vec2::splat(28.0));
    let picked = recent_more(shell, ui, p, paint, r, more, i, project);
    picked || (live && resp.clicked() && !more_hit(ui, more))
}

#[cfg(test)]
mod tests {
    use super::initials;

    #[test]
    fn initials_take_the_first_and_last_names_first_letters() {
        assert_eq!(initials("Robin Meyer").as_deref(), Some("RM"));
        assert_eq!(initials("Ana María de la Cruz").as_deref(), Some("AC"));
        assert_eq!(initials("robin").as_deref(), Some("RO"));
        assert_eq!(initials("  ").as_deref(), None);
        assert_eq!(initials("José").as_deref(), Some("JO"));
    }
}
