//! Home, the screen the application starts on: the design's launch screen for a returning user,
//! in Light and Dark. It fills the window on its own: the title strip on top (on macOS the
//! window's title bar, the traffic lights at its left), the bar under it, and the page below them
//! scrolling.
//!
//! The geometry is the design's, in its pixels: the strip is 28 px tall, the bar 48, the page keeps
//! 72 px margins and every position on it is measured from the bar's bottom edge. Where the window
//! is not the design's 1600 px wide, these rules apply: the start cards share the
//! width (four, two or one to a row) and what the design anchors right stays right.
//!
//! The colours are the palette of the shell's theme (Light or Dark); the strip's theme switch
//! changes it. The New project card opens its dialog. Controls whose screens are not built yet
//! are drawn as designed, do nothing when clicked and say so on hover.

use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use ux::Colour;

use crate::canvas::Refusal;
use crate::i18n::tr;
use crate::panels::MenuId;
use crate::state::{RecentSort, RecentView};
use crate::theme::ThemeKind;
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

/// The title strip's height: on macOS the strip is the title bar, and at 32 points the traffic
/// lights sit on its middle line.
pub(crate) const STRIP: f32 = 32.0;
/// Where the strip's controls start: clear of the traffic lights on macOS, and
/// elsewhere.
const STRIP_LEFT_MAC: f32 = 78.0;
const STRIP_LEFT: f32 = 10.0;
/// The bar's height, its bottom divider included.
pub(crate) const BAR: f32 = 48.0;
/// The page's side margins.
const MARGIN: f32 = 72.0;
/// The gap between start cards.
const GAP: f32 = 24.0;
const CARD: Vec2 = vec2(346.0, 170.0);
/// The content widths below which the start cards go two, then one, to a row.
const TWO_UP: f32 = 1100.0;
const ONE_UP: f32 = 560.0;
/// A recent project's row and the distance from one row's top to the next.
const ROW: f32 = 52.0;
const ROW_PITCH: f32 = 56.0;
/// A gallery card's height.
const CARD_HEIGHT: f32 = 200.0;
/// A button's height, padding and the gap between its icon and its label.
const BUTTON: f32 = 40.0;
const BUTTON_PAD: f32 = 16.0;
const BUTTON_GAP: f32 = 8.0;

/// How long ago `then` was at `now` (seconds since 1970), as a recent project's row says it.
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

/// The colours of a start card or a model thumbnail: its ink and its tint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hue {
    Blue,
    Green,
    Purple,
    Amber,
}

impl Hue {
    /// The hue's colour for text and icons in palette `p`.
    fn ink(self, p: &Palette) -> Colour {
        match self {
            Hue::Blue => p.accent,
            Hue::Green => p.green,
            Hue::Purple => p.purple,
            Hue::Amber => p.amber,
        }
    }

    /// The hue's light tint in palette `p`: the tile behind its icon or picture.
    fn tint(self, p: &Palette) -> Colour {
        match self {
            Hue::Blue => p.accent_tint,
            Hue::Green => p.green_tint,
            Hue::Purple => p.purple_tint,
            Hue::Amber => p.amber_tint,
        }
    }
}

/// Whether a start card leads anywhere yet: New project opens its dialog; the others open screens
/// not built so far, so they take no click and show no hover border. New project waits while a
/// folder pick does, as its menu item does; Open a project is live while Open can act.
fn start_live(shell: &Shell, id: &str) -> bool {
    (id == "new-project" && shell.tabs.len() < crate::MAX_TABS && shell.picking.is_none()) || (id == "open-project" && shell.can_open_project())
}

/// Whether this window can open projects at all: the host picks and opens them, and a tab is free.
/// [`Shell::can_open_project`] adds what must not be under way, and Home's ways to Open use that.
pub(crate) fn can_open(shell: &Shell) -> bool {
    shell.services.pick_project.is_some() && shell.services.projects.is_some() && shell.tabs.len() < crate::MAX_TABS
}

/// Whether a recent project can be asked to open: the host opens projects, and no folder pick
/// waits, whose answer would find another opening in its way (AR-749).
fn can_open_recent(shell: &Shell) -> bool {
    shell.services.projects.is_some() && shell.picking.is_none()
}

/// The four start cards: automation id, title, line, link, icon and colour.
const STARTS: [(&str, &str, &str, &str, &ux::Icon, Hue); 4] = [
    ("new-project", "New project", "A clean start for your next idea.", "Create project", &icons::PLUS, Hue::Blue),
    ("open-project", "Open a project", "Continue from a project on this device.", "Browse files", &icons::FOLDER, Hue::Green),
    ("example", "Explore an example", "Learn by navigating a connected model.", "Explore example", &icons::MAP, Hue::Purple),
    ("import", "Import a model", "Bring existing elements into a project.", "Choose a file", &icons::IMPORT, Hue::Amber),
];

/// The start cards left off Home while what they lead to cannot be done at all: exploring an
/// example and importing a model. Their texts stay in the catalogues for when they come back.
const HIDDEN_STARTS: [&str; 2] = ["example", "import"];

/// The start cards Home shows.
fn shown_starts() -> Vec<&'static (&'static str, &'static str, &'static str, &'static str, &'static ux::Icon, Hue)> {
    STARTS.iter().filter(|s| !HIDDEN_STARTS.contains(&s.0)).collect()
}

/// Every text of the start cards to translate: they reach `tr` through the table, where the
/// catalogue tests cannot find them as literals.
#[cfg(any(test, feature = "testing"))]
pub(crate) fn start_texts() -> impl Iterator<Item = &'static str> {
    STARTS.iter().flat_map(|(_, title, line, link, _, _)| [*title, *line, *link])
}

/// Draws Home over the whole window, on the page colour of the shell's appearance.
pub fn show(shell: &mut Shell, ui: &mut egui::Ui) {
    let p = *ux::palette(shell.state.theme.is_dark());
    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(p.page.into())).show(ui, |ui| {
        let full = ui.max_rect();
        // The design's faces are installed at the end of the first frame; until then the page is
        // drawn bare, as text in a family egui does not have yet would stop the program.
        if !ux::ready(ui.ctx()) {
            ui.ctx().request_repaint();
            return;
        }
        let strip = Rect::from_min_size(full.min, vec2(full.width(), STRIP));
        let bar = Rect::from_min_size(pos2(full.left(), strip.bottom()), vec2(full.width(), BAR));
        crate::home_search::open_if_asked(shell, ui.ctx());
        // The bar first, so the strip's drag area does not cover it; a tab clicked ends the frame.
        if !bar_row(shell, ui, &p, bar) {
            return;
        }
        title_strip(shell, ui, &p, strip, true);
        let body = Rect::from_min_max(pos2(full.left(), bar.bottom()), full.max);
        let mut page = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(body);
        // The design draws no scroll bar; a thin floating one shows while the page scrolls or the
        // pointer is near it.
        page.spacing_mut().scroll = egui::style::ScrollStyle::floating();
        // The page ends above the notice, so its last rows and its footer scroll clear of it.
        let notice = notice_words(shell).map(|words| Notice::laid_out(page.painter(), &p, words, body));
        let covered = notice.as_ref().map_or(0.0, |n| n.card.size.y + 2.0 * n.gap);
        // A menu of Home reads the Escape that closes it and leaves it in the input.
        let menu = shell.panels.menu.is_some();
        // Over a notice whose words scroll, the wheel is theirs.
        let taken = notice.as_ref().is_some_and(|n| n.scrolls() && page.rect_contains_pointer(n.inside()));
        let source = egui::scroll_area::ScrollSource { mouse_wheel: !taken, ..Default::default() };
        egui::ScrollArea::vertical().id_salt("home.page").auto_shrink([false, false]).scroll_source(source).show(&mut page, |ui| {
            let origin = ui.max_rect().min;
            let height = content(shell, ui, &p, origin, body.width(), body.height() - covered) + covered;
            ui.allocate_rect(Rect::from_min_size(origin, vec2(body.width(), height)), Sense::hover());
        });
        if let Some(notice) = notice {
            notice.show(shell, &mut page, &p, !menu);
        }
    });
}

/// The space at the right of the notice's words, for its close button.
const NOTICE_CLOSE: f32 = 40.0;

/// Home's card with what [`notice_words`] says, laid out over the page's foot.
struct Notice {
    card: Refusal,
    at: Pos2,
    /// The space over and under the card.
    gap: f32,
    words: String,
}

impl Notice {
    /// The card for `words` over the foot of `body`: as tall as they are, but no taller than a
    /// refusal's rows nor than the page, which is short in a small or zoomed-in window. Words that
    /// do not fit scroll in it, so none is left out. The space around it gives way before its last row.
    fn laid_out(paint: &egui::Painter, p: &Palette, words: String, body: Rect) -> Notice {
        let mut card = Refusal::laid_out(paint, p, &words, body.width() - 2.0 * GAP, usize::MAX, NOTICE_CLOSE);
        let gap = ((body.height() - Refusal::height(1)) / 2.0).floor().clamp(0.0, GAP);
        card.size.y = card.size.y.min(Refusal::height(Refusal::ROWS)).min(body.height() - 2.0 * gap).max(0.0);
        let at = pos2(body.center().x - card.size.x / 2.0, body.bottom() - gap - card.size.y);
        Notice { card, at, gap, words }
    }

    /// Whether the words are taller than the card has room for.
    fn scrolls(&self) -> bool {
        self.card.text.size().y > self.card.size.y - 2.0 * Refusal::PAD + 0.5
    }

    /// The card inside its border: where words that scroll are seen, and where the wheel is theirs.
    fn inside(&self) -> Rect {
        Rect::from_min_size(self.at, self.card.size).shrink(1.0)
    }

    /// Draws the card over `page` and says its words as a status. Its close button and Escape take it
    /// away, so it never keeps what is under it out of reach, however short the window. Page Up and
    /// Page Down scroll words that do not fit. `escapes` is false while a menu of Home has Escape;
    /// Home's search, drawn before the card, takes the one that closes it.
    fn show(self, shell: &mut Shell, page: &mut egui::Ui, p: &Palette, escapes: bool) {
        let (card, words) = self.card.frame(page.painter(), p, self.at, p.danger);
        // Home's cards have the same fill, so its border tells it apart from one under it.
        page.painter().rect_stroke(card, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        // A click on the card is not one on the project under it.
        let _ = page.interact(card, page.scope_id().with("home.notice.card"), Sense::CLICK);
        if self.scrolls() {
            let inside = self.inside();
            // The space around the words scrolls with them, so the whole card takes the wheel.
            let (text_at, height) = (words.min - inside.min, words.height() + 2.0 * (words.top() - inside.top()));
            let mut part = page.new_child(egui::UiBuilder::new().max_rect(inside).layout(egui::Layout::top_down(egui::Align::Min)));
            part.set_clip_rect(inside.intersect(page.clip_rect()));
            // Salted with the failure and the words, so each reason starts at its first row, the same
            // one said again too.
            let scroll = egui::ScrollArea::vertical().id_salt(("home.notice.words", shell.failures, &self.words));
            let (up, down) =
                page.input_mut(|i| (crate::actions::take_alone(i, egui::Key::PageUp), crate::actions::take_alone(i, egui::Key::PageDown)));
            // A page keeps the last row of the one before in sight.
            let by = (inside.height() - 2.0 * types::SMALL.line).max(types::SMALL.line) * (f32::from(up) - f32::from(down));
            scroll.min_scrolled_height(0.0).auto_shrink([false, false]).show(&mut part, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(inside.width(), height), Sense::hover());
                ui.painter().galley(r.min + text_at, self.card.text, p.text.into());
                if by != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, by));
                }
            });
        } else {
            page.painter().galley(words.min, self.card.text, p.text.into());
        }
        crate::widgets::announce(page, &mut shell.registry, "home.notice", card, &self.words);
        let close = Rect::from_center_size(pos2(card.right() - 22.0, card.top() + 20.0), Vec2::splat(24.0));
        let resp = control(shell, page, "home.notice.close", "button", close, true).on_hover_text(tr("Close"));
        let _ = resp.clone().accessible_name(tr("Close"));
        ux::icon_in(page.painter(), close, &icons::CLOSE, if resp.hovered() { p.text } else { p.text_muted });
        archforge_shell_api::panels::focus_ring(page.painter(), p, close, 6.0, &resp);
        if resp.clicked() || escapes && page.input_mut(|i| crate::actions::take_alone(i, egui::Key::Escape)) {
            shell.open_error = None;
            shell.picker_error = None;
        }
    }
}

/// Why the last opening failed, or why no folder picker appeared, in the host's words. Home says it
/// on a card at the window's foot, over the page and not in it: the project was often chosen far
/// down the page. Its close button, Escape, or the next opening or pick takes it away.
fn notice_words(shell: &Shell) -> Option<String> {
    match (&shell.open_error, &shell.picker_error) {
        (Some(why), _) => Some(crate::i18n::fmt(&tr("The project could not be opened: {why}"), &[("why", why)])),
        (None, why) => why.clone(),
    }
}

/// What a control that is off says ([`crate::panels::off_words_cx`]).
pub(crate) fn off_words(shell: &Shell) -> String {
    crate::panels::off_words_cx(&shell.cx_ref())
}

/// A control's hit area, recorded for automation, for the shell's own screens: the core over the
/// narrow context ([`crate::panels::control_cx`]) over the whole shell.
pub(crate) fn control(shell: &mut Shell, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool) -> egui::Response {
    shell.cx(|cx| crate::panels::control_cx(cx, ui, id, kind, rect, live))
}

/// [`control`] under its accessible name ([`crate::panels::named_control_cx`]).
pub(crate) fn named_control(shell: &mut Shell, ui: &egui::Ui, id: &str, kind: &'static str, rect: Rect, live: bool, name: &str) -> egui::Response {
    shell.cx(|cx| crate::panels::named_control_cx(cx, ui, id, kind, rect, live, name))
}

/// The title strip: the active Home button and Open project at the left, beside the traffic
/// lights on macOS, then the in-window menu bar where the app asks for it, and the theme switch at the right. On macOS the strip is the window's title
/// bar, so dragging it moves the window and a double click zooms it.
/// False when the Home button closed the project.
pub(crate) fn title_strip(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, home_active: bool) -> bool {
    let paint = ui.painter();
    paint.rect_filled(r, 0.0, p.title_strip);
    if shell.top_inset > 0.0 {
        // Moving the window is the window's own business, which a screen reader does by itself.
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
    // Every control is centred on the strip's middle line, 24-point hit boxes.
    let mid = r.center().y;
    // Home: the active place on the start screen, in the accent colour; in the workspace the way
    // back to it.
    let home = Rect::from_center_size(pos2(left + 12.0, mid), Vec2::splat(24.0));
    let home_resp = control(shell, ui, "strip.home", "tab", home, true).on_hover_text(tr("Home"));
    widgets::say_shown(&home_resp, home_active);
    if home_resp.hovered() && !home_active {
        paint.rect_filled(home, 6.0, p.border);
    }
    ux::icon_mid(paint, home.center(), &icons::HOME, if home_active { p.accent } else { p.text_secondary });
    if home_resp.clicked() && !home_active {
        // Home shows; the open projects stay open in their tabs.
        shell.go_home();
        return false;
    }
    // Open project, a ghost button beside it: the plus and its label on the same line, muted while
    // Open cannot act.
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
    // The theme switch: the moon in Light, the sun in Dark; a click changes the appearance.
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

/// The bar: the brand at the left, then the tabs while projects are open; the search field, help
/// and the avatar at the right. False when a tab was clicked (the frame ends).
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

/// The bar's middle line: everything on the bar is centred on it (its bottom divider excluded).
pub(crate) fn bar_mid(r: Rect) -> f32 {
    r.top() + (r.height() - 1.0) / 2.0
}

/// The brand at the bar's left: the app icon's beaver and the wordmark ArchForge, Arch in the
/// text colour and Forge in the icon's blue, on the bar's middle line; gives the wordmark's
/// rectangle. Without the picture the blue tile with the A stands in.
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

/// The narrowest the search field shows at; with less room it hides.
pub(crate) const SEARCH_MIN: f32 = 160.0;

/// Home's menus in the shell's one open-menu slot: the order of the recent projects, a recent
/// project's menu and a pinned folder's, each by its row.
pub(crate) const RECENT_SORT: MenuId = MenuId::shell("recent-sort");
pub(crate) const RECENT: MenuId = MenuId::shell("recent");
pub(crate) const PINNED: MenuId = MenuId::shell("pinned");

/// The bar's right: the search field from `start` at the earliest, help and the avatar, all on
/// the bar's middle line. The controls' ids start with `prefix`.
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
    // The avatar: the initials of the name entered in Settings, which it opens.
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
    // Help: About Archforge, and how to support it.
    let resp = control(shell, ui, &format!("{prefix}.help"), "button", help, true).on_hover_text(tr("About Archforge"));
    if resp.hovered() {
        paint.rect_filled(help, 8.0, p.border);
    }
    ux::icon_mid(paint, help.center(), &icons::HELP, p.text_secondary);
    if resp.clicked() {
        crate::support::open(shell);
    }
    // The search field keeps its distance from the left part when the window is narrow.
    let end = help.left() - 12.0;
    let start = if prefix == "workspace.header" { crate::version_chip::bar(shell, ui, p, mid, start, end) } else { (end - 300.0).max(start) };
    // Without room for the field the list, its keys with it, has nowhere to show: it closes, and Find… waits.
    shell.home_search.cramped = end - start < SEARCH_MIN;
    if shell.home_search.cramped && shell.home_search.open {
        crate::home_search::close(shell);
    }
    if end - start >= SEARCH_MIN {
        let field = Rect::from_min_max(pos2(start, mid - 15.0), pos2(end, mid + 15.0));
        // Home's field searches projects; a project's, its diagrams and elements.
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

/// Two letters for the avatar: the first of the first and the last name, or the first two of a
/// single name; none for a name with no letters.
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

/// A button as the design draws it, `BUTTON` tall at `at`: an optional icon,
/// then the label, `BUTTON_PAD` either side, hugging its content. Gives its rect.
fn button_rect(paint: &egui::Painter, at: Pos2, label: &str, icon: bool) -> (Rect, std::sync::Arc<egui::Galley>) {
    let g = ux::galley(paint, label, types::UI_STRONG, ux::PLACEHOLDER_INK, None);
    let icon_w = if icon { 18.0 + BUTTON_GAP } else { 0.0 };
    (Rect::from_min_size(at, vec2(BUTTON_PAD * 2.0 + icon_w + g.size().x, BUTTON)), g)
}

/// The page below the bar; gives its height.
fn content(shell: &mut Shell, ui: &egui::Ui, p: &Palette, origin: Pos2, width: f32, view_height: f32) -> f32 {
    let paint = ui.painter().clone();
    let left = origin.x + MARGIN;
    let right = origin.x + width - MARGIN;
    let inner = (right - left).max(0.0);
    let at = |x: f32, y: f32| pos2(left + x, origin.y + y);
    // The welcome. Opening a project is the start card's and the title strip's.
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
    // Without a Dolt there are no projects: that comes first, in the banner's place.
    if shell.dolt_missing.is_some() {
        dolt_notice(shell, ui, p, &paint, Rect::from_min_size(at(0.0, y), vec2(inner, 92.0)));
        y += 128.0;
    } else if !shell.state.home_banner_closed {
        banner(shell, ui, p, &paint, Rect::from_min_size(at(0.0, y), vec2(inner, 92.0)));
        y += 128.0;
    }
    // Start something.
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
    // The page's grid, as many columns as the width takes; the start cards fill a row of it, no
    // more columns than cards, and two cards line up with four columns below.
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
    // Pinned folders.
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
    // Recent projects: the heading at the left, sorting and the view switch on its line.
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
                // The cards stand in the page's grid, so they line up with the start cards.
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
    // The footer: a rule and two lines, after the page or at the window's bottom, whichever is
    // lower.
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

/// The dismissible community banner; its close button works and is remembered.
fn banner(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, r: Rect) {
    paint.rect_filled(r, 12.0, p.surface);
    paint.rect_stroke(r, 12.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let tile = Rect::from_min_size(r.min + vec2(20.0, 22.0), Vec2::splat(48.0));
    paint.rect_filled(tile, 12.0, p.accent_tint);
    ux::icon_in_tile(paint, tile, &icons::CHAT, p.accent);
    // The two buttons hug their labels; the second ends 68 px before the banner's right edge.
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

/// Where Dolt's own pages say how to install it on each system.
pub(crate) const DOLT_INSTALL: &str = "https://docs.dolthub.com/introduction/installation";

/// Home's card while Archforge finds no Dolt it can use: what is missing and why it matters, Install
/// Dolt (its installation page, in the browser) and Look again. It has no close: nothing works
/// without it.
fn dolt_notice(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, r: Rect) {
    paint.rect_filled(r, 12.0, p.surface);
    paint.rect_stroke(r, 12.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let tile = Rect::from_min_size(r.min + vec2(20.0, 22.0), Vec2::splat(48.0));
    paint.rect_filled(tile, 12.0, p.amber_tint);
    ux::icon_in_tile(paint, tile, &icons::SCHEMA, p.amber);
    // The two buttons hug their labels; Look again ends 26 px before the card's right edge.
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
        &tr("Archforge keeps every project in a Dolt database, and finds no Dolt 2.6 or later on this computer."),
        types::UI,
        p.text_secondary,
        room,
    );
    widgets::say(
        ui,
        "home.dolt.lead",
        shown,
        &tr("Archforge keeps every project in a Dolt database, and finds no Dolt 2.6 or later on this computer."),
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
            // The design's button icon: the link mark 16 wide in an 18 px square, on the middle line.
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

/// A pinned folder's tile: its name and the folder it is in. A click opens the project picker in
/// it; its menu opens a project there too, or unpins it.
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
    // A disk's root has no name of its own, so it goes by its place.
    let resp = widgets::name_control(resp, if name.is_empty() { &place } else { &name }, off.as_deref());
    // Its tooltip, the whole path, is said already where it can be opened.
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
        // Opening is offered only while a project can open; unpinning always.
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

/// The time now, in seconds since 1970, as the recent list records it.
pub(crate) fn now() -> u64 {
    crate::clock::now()
}

/// The recent projects in the order the user chose: the last opened first, or by name, A to Z
/// whatever the case, the last opened first among equal names.
fn sorted_recent(recent: &[crate::state::RecentProject], sort: RecentSort) -> Vec<crate::state::RecentProject> {
    let mut out = recent.to_vec();
    out.sort_by_key(|r| std::cmp::Reverse(r.opened));
    if sort == RecentSort::Name {
        out.sort_by_cached_key(|r| r.name.to_lowercase());
    }
    out
}

/// A recent project's model picture in `r`: the design's 82 by 48 thumbnail, scaled to fit `r`
/// and centred in it, four cards joined by links on the hue's tint.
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

/// A recent project's card in the gallery: its model picture, its name, where it lives and when
/// it was last opened; true when clicked.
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
    // Its tooltip, the whole path, is said already where it can be opened.
    widgets::describe(&resp, &widgets::row_name([if live { "" } else { place.as_str() }, when.as_str()]));
    ux::text(paint, r.min + vec2(16.0, 156.0), &place, types::CAPTION, p.text_secondary, Some(w));
    ux::text(paint, r.min + vec2(16.0, 176.0), &when, types::SMALL, p.text_secondary, Some(w));
    let more = Rect::from_center_size(pos2(r.right() - 26.0, r.bottom() - 26.0), Vec2::splat(28.0));
    let picked = recent_more(shell, ui, p, paint, r, more, i, project);
    picked || (live && resp.clicked() && !more_hit(ui, more))
}

/// Whether the pointer is on a recent project's More button, whose click is not the project's.
fn more_hit(ui: &egui::Ui, more: Rect) -> bool {
    ui.input(|i| i.pointer.interact_pos().is_some_and(|at| more.contains(at)))
}

/// A recent project's More button, shown while the pointer is on its row or card or its menu is
/// open, and the menu: Open, and Remove from recent projects, which leaves the project where it
/// is. True when Open was picked.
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
    // Opening is offered only while a project can open; removing from the list always.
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

/// A recent project's row: its name and where it lives, when it was last opened; true when clicked.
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
    // The design draws the row under the pointer on the surface, with a border, while it opens.
    if live && resp.hovered() {
        paint.rect_filled(r, 8.0, p.surface);
        paint.rect_stroke(r, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    model_thumb(p, paint, Rect::from_min_size(r.min + vec2(12.0, 2.0), vec2(82.0, 48.0)), [Hue::Blue, Hue::Green, Hue::Purple][i % 3]);
    let w = r.width();
    ux::text(paint, r.min + vec2(112.0, 6.0), &project.name, types::BODY_STRONG, p.text, Some(w * 0.674 - 136.0));
    // Where it is, and the diagram it was left showing.
    let view = project.view.as_ref().filter(|v| !v.label.is_empty());
    let last = view.map(|v| crate::i18n::fmt(&tr("Last view: {name}"), &[("name", &v.label)])).unwrap_or_default();
    let place = widgets::row_name([shell.location_of(&project.path).unwrap_or_default().as_str(), last.as_str()]);
    ux::text(paint, r.min + vec2(112.0, 30.0), &place, types::CAPTION, p.text_secondary, Some(w * 0.674 - 136.0));
    let when = ago(project.opened, now);
    // Its tooltip, the whole path, is said already where it can be opened.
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
