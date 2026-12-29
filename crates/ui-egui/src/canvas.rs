//! The centre of the workspace (slice W4 of the workspace chrome, from the design's frames
//! "Workspace · First diagram open" and "ER · Properties · Entity selected"): the diagram tab
//! strip with the new-diagram `+`, the canvas that draws the open diagram's nodes and edges from
//! the diagram metamodel in the design's style, the minimap with the zoom control at the canvas's
//! bottom right, and the floating canvas toolbar at its bottom centre. Select and Pan work; the
//! drawing tools wait for their slice and say so on hover. A click selects what it hits through
//! `view.select`, so Properties follows the canvas; nothing on the canvas is moved or made yet.
//!
//! The geometry is the design's: the tab strip 36 tall with tabs 32 tall from x 44, a card's
//! header 66 units with the name at 20 pt, its rows 20 units apart from 77, the minimap
//! 200 by 156 at 16 px from the right and 14 px above the status bar, the toolbar 342 by 50 at
//! the bottom centre. The grid dots sit 32 units apart and thin out as the zoom falls.

use archforge_diagram::figure::{EndMark, LINK_ROOM, Lead, Tone};
use archforge_diagram::{DIAGRAM, DiagramView, Grid, LabelPlace, edge, label, node};
use archforge_mof::{Obj, Store, Uuid, Value};
use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

pub(crate) use archforge_shell_api::canvas::{
    CARD_FIRST_ROW, CARD_HEADER, CARD_INSET, CARD_ROW, CARD_TEXT, DETAIL_ZOOM, FIT_LEAST, Look, TOAST_FRAMES, ZOOM_RANGE, ZOOM_STEP, card_height,
    card_palette, colour, dashed_rect, edge_points, element_of, eyebrow_case, fit, fit_whole, grid, grid_bounds, grid_cards, ink_for, kept_grid,
    line_mark, look_of, name_from_afar, open_cx, real, refs, row_at, say, title_line, whole_diagram_floor, with_draft, zoom_by,
};
pub use archforge_shell_api::canvas::{CardLabel, CardPart, EndText, MinimapDrag, State, Toast, Tool, line, self_loop};
pub(crate) use archforge_shell_api::canvas::{Drawing, END_HANDLE, View, along, end_glyph, end_handles_at, exit_point, nesting_route};
use archforge_shell_api::canvas::{PACKAGE_TAB_EMPTY, PACKAGE_TAB_HEIGHT, look_palette, package_frame, package_tab};
use archforge_shell_api::canvas::{Slot, beside, beside_pair, keep_left_view, mark_shape, model_rect, settle_view, slots, string};
use archforge_shell_api::effective::{Key, ResultCard, ResultLine, Showing};
pub use archforge_shell_api::kinds::ExtraLabel;
pub(crate) use archforge_shell_api::kinds::{CardDrawn, LineDrawn, LineEnds};

use crate::home::{control, off_words};
use crate::i18n::{fmt, tr, trn};
use crate::notation_ui::{Layer, Overlaid};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, whole, widgets};

/// The tab strip's height, a tab's height and the first tab's x.
pub(crate) const TABS: f32 = 36.0;
const TAB_HEIGHT: f32 = 32.0;
const FIRST_TAB: f32 = 44.0;
const TAB_TEXT_MAX: f32 = 160.0;
/// The grid's pitch in diagram units, the least pitch on screen and the most dots drawn.
const GRID_STEP: f32 = 32.0;
const GRID_MIN: f32 = 12.0;
const GRID_MAX_DOTS: f32 = 6000.0;
/// The minimap's box and the toolbar's pill.
const MINIMAP: Vec2 = vec2(200.0, 156.0);
const MINIMAP_GAP: Vec2 = vec2(16.0, 14.0);
/// The toolbar's height (its width comes from the open diagram kind's tools).
const TOOLBAR_HEIGHT: f32 = 50.0;
const TOOLBAR_GAP: f32 = 14.0;
/// How much of the canvas's foot the toolbar takes, with its gap.
pub(crate) const TOOLBAR_ROOM: f32 = TOOLBAR_HEIGHT + TOOLBAR_GAP;
/// The refused step's toast in frame V2.4: its width and least height, how far its foot is above
/// the canvas's foot, and where its words start after the dot.
const REFUSED_TOAST: Vec2 = vec2(440.0, 40.0);
const REFUSED_TOAST_FOOT: f32 = 80.0;
const REFUSED_TOAST_TEXT: f32 = 30.0;
/// How much higher it stands over a toast with Undo at that place, three rows at the most.
const OVER_UNDO_TOAST: f32 = 3.0 * types::SMALL.line + 22.0 + 8.0;
/// A toast's size and how many frames it stays.
const TOAST: Vec2 = vec2(440.0, 40.0);
/// The narrowest toast beside the minimap; with less room it moves above the minimap.
const TOAST_MIN: f32 = 300.0;
/// The most lines a toast's text wraps to.
const TOAST_ROWS: usize = 3;

/// Opens a diagram in the centre: its tab, added when it has none, becomes the active one, the
/// view's open diagram follows, and the diagram is selected so Properties shows it. A skill opens
/// in its own tab the same way, with its text in place of the canvas. The view of the tab left is
/// kept first; a landing or fit still pending for it never places the diagram opened.
pub fn open(shell: &mut Shell, id: Uuid) {
    shell.cx(|cx| open_cx(cx, id));
}

/// Closes a tab; when it was the active one, the tab before it (else after it) takes over and
/// what was said about it ends, and the notations drop what of theirs belonged to the tab. A
/// skill's tab whose text the store refused stays open on it, showing why, so nothing typed is lost.
pub fn close_tab(shell: &mut Shell, id: Uuid) {
    let Some(i) = shell.canvas.tabs.iter().position(|t| *t == id) else { return };
    keep_left_view(&mut shell.canvas);
    crate::skill_tab::sync(shell, 0.0, true, Some(id));
    if shell.canvas.skills.iter().any(|d| d.skill == id && d.text != d.saved) {
        crate::skill_tab::open(shell, id);
        return;
    }
    shell.canvas.tabs.remove(i);
    crate::effective_view::tab_closed(shell, id);
    shell.canvas.returns.retain(|d, from| *d != id && *from != id);
    shell.notation_states.tab_closed(id);
    if shell.canvas.active == Some(id) {
        let next = shell.canvas.tabs.get(i.saturating_sub(1)).or_else(|| shell.canvas.tabs.get(i)).copied();
        shell.canvas.active = None;
        shell.canvas.notice = None;
        if let Some(n) = next {
            open(shell, n);
        }
    }
}

/// Opens the diagram `id` in place of the tab of `old`, a default deleted for it (AR-654): one
/// already open is shown in its own tab, where it is; one not open takes `old`'s place in the strip,
/// not the end, and starts as any tab opened anew, with no way back. `old`'s tab goes at once, with
/// what it kept of Effective contents, its request cancelled as when a tab closes, and what the
/// notations kept for it. Nothing changes when opening `id` is refused.
pub(crate) fn open_in_place_of(shell: &mut Shell, old: Uuid, id: Uuid) {
    let was_open = shell.canvas.tabs.contains(&id);
    open(shell, id);
    if shell.canvas.active != Some(id) {
        return;
    }
    let tabs = &mut shell.canvas.tabs;
    match tabs.iter().position(|t| *t == old).filter(|_| !was_open) {
        Some(i) => {
            tabs.retain(|t| *t != id);
            tabs[i] = id;
        }
        None => tabs.retain(|t| *t != old),
    }
    crate::effective_view::tab_closed(shell, old);
    shell.notation_states.tab_closed(old);
}

/// Drops the tabs of diagrams the store no longer has; what was said about the one showing goes
/// with it. What they kept of Effective contents went first, with their requests
/// (`effective_view::retain_valid`).
pub fn retain_valid(state: &mut State, store: &Store) {
    state.tabs.retain(|id| store.by_uuid(*id).is_some_and(|o| store.is_alive(o)));
    state.returns.retain(|d, from| state.tabs.contains(d) && state.tabs.contains(from));
    if state.active.is_some_and(|a| !state.tabs.contains(&a)) {
        settle_view(state, state.tabs.last().copied());
        state.active = state.tabs.last().copied();
        state.reopen_pending = state.active.is_some();
        state.notice = None;
    }
    crate::editing::retain_valid(state, store);
}

/// The active diagram, when the store still has it.
pub(crate) fn active_diagram(shell: &Shell) -> Option<Obj> {
    let store = shell.session.as_ref()?.doc();
    let d = store.by_uuid(shell.canvas.active?)?;
    (store.is_alive(d) && store.class_of(d).ok() == Some(DIAGRAM)).then_some(d)
}

/// Draws the centre: the tab strip over the canvas or a skill, and over either the last refusal,
/// a refused step of versions as the toast and anything else as the caption. `held` is the keys
/// `workspace::show` holds for a dialog; what a dialog opened since then is to have joins them.
pub(crate) fn centre(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, held: &mut Vec<egui::Event>) {
    if std::mem::take(&mut shell.canvas.reopen_pending)
        && let Some(id) = shell.canvas.active
    {
        open(shell, id);
    }
    let tabs = Rect::from_min_size(r.min, vec2(r.width(), TABS));
    let canvas_rect = Rect::from_min_max(pos2(r.left(), tabs.bottom()), r.max);
    tab_strip(shell, ui, p, tabs);
    // The strip's + opens New diagram: a key of this very frame is the canvas's no more.
    if !crate::actions::free(shell) {
        held.extend(crate::hold_keys(ui.ctx()));
    }
    let below_path = match shell.canvas.active.filter(|id| shell.session.as_ref().is_some_and(|s| crate::skill_tab::is_skill(s.doc(), *id))) {
        Some(skill) => {
            ui.scope(|ui| {
                ui.add_enabled_ui(!shell.looking_only(), |ui| crate::skill_tab::draw(shell, ui, p, canvas_rect, skill));
            });
            0.0
        }
        None => canvas(shell, ui, p, canvas_rect),
    };
    // The choice among the diagrams that show a source, over the canvas of the tab it was opened on.
    crate::effective_open::chooser(shell, ui, p, canvas_rect, below_path);
    // With no diagram showing, as after the last open one was deleted, the toast and its Undo
    // show over the empty centre all the same (AR-644).
    if active_diagram(shell).is_none() {
        toast(shell, ui, p, canvas_rect);
    }
    if canvas_rect.width() > 0.0 && canvas_rect.height() > 0.0 {
        if shell.canvas.notice_is_refused_step() {
            refused_toast(shell, ui, p, canvas_rect);
        } else {
            notice(shell, ui, p, canvas_rect.min + vec2(16.0, 12.0 + below_path), (canvas_rect.width() - 32.0).max(0.0));
        }
    }
}

/// Says `canvas.notice`, if there is one, at `at` within `width`: wrapped to eight rows at most,
/// and whole to a screen reader as a status. Gives the height it took.
pub(crate) fn notice(shell: &mut Shell, ui: &egui::Ui, p: &Palette, at: Pos2, width: f32) -> f32 {
    let Some(notice) = shell.canvas.notice.clone() else { return 0.0 };
    let g = ux::galley_rows(ui.painter(), &notice, types::CAPTION, p.amber, Some(width), 8);
    let area = Rect::from_min_size(at, g.size());
    ui.painter().galley(at, g, p.amber.into());
    widgets::announce(ui, &mut shell.registry, "workspace.canvas.notice", area, &notice);
    area.height()
}

/// Says the refused step in `canvas.notice` as frame V2.4 draws it: a raised card centred over the
/// toolbar of the canvas `r`, clear of the minimap and of a toast with Undo, with an amber dot.
/// Long words wrap and the card grows upwards to eight rows at most, where the rest scrolls into
/// sight. It takes no clicks but over words that scroll, as nothing but the next action ends it, and
/// is read whole as a status.
fn refused_toast(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) {
    let Some(words) = shell.canvas.notice.clone() else { return };
    let edge = 16.0;
    let minimap = crate::kinds::active_kind(shell).and_then(|_| minimap_box(shell, r));
    let right = minimap.map_or(r.right() - edge, |m| m.left() - edge);
    let (top, foot) = (r.top() + 8.0, r.bottom() - refused_foot(shell));
    let refusal = Refusal::laid_out(ui.painter(), p, &words, vec2(right - r.left() - edge, (foot - top).max(Refusal::height(1))), 8.0);
    let Vec2 { x: width, y: height } = refusal.size;
    let left = (r.center().x - width / 2.0).min(right - width).max(r.left() + edge);
    let (card, at) = refusal.frame(ui.painter(), p, pos2(left, (foot - height).max(top)), p.amber);
    if refusal.scrolls() {
        // Page Up and Page Down belong to what has the keyboard, when something has.
        let keys = ui.memory(|m| m.focused().is_none());
        whole::scrolled(ui, card.shrink(1.0), (at.min, refusal.text, p.text), ("workspace.canvas.notice", shell.canvas.refused_steps, &words), keys);
    } else {
        ui.painter().galley(at.min, refusal.text, p.text.into());
    }
    widgets::announce(ui, &mut shell.registry, "workspace.canvas.notice", card, &words);
}

/// How far over the foot of the centre a card that says why something did not happen stands: clear of
/// the toolbar, and of a toast with Undo.
pub(crate) fn refused_foot(shell: &Shell) -> f32 {
    let other_toast = shell.canvas.toast.is_some() || crate::chat_delete::toast_up(shell);
    REFUSED_TOAST_FOOT + if other_toast { OVER_UNDO_TOAST } else { 0.0 }
}

/// The raised card that says why something did not happen, laid out and not yet drawn: the canvas's
/// refused step, and on Home an opening that failed. A dot, then the words.
pub(crate) struct Refusal {
    pub(crate) text: std::sync::Arc<egui::Galley>,
    pub(crate) size: Vec2,
}

impl Refusal {
    /// The rows a card shows at most at once.
    pub(crate) const ROWS: usize = 8;
    /// The least space over and under its words.
    pub(crate) const PAD: f32 = 11.0;

    /// The card for `words`, no larger than `room` and no taller than its rows, its words kept
    /// `aside` from its right edge. Words that do not fit scroll in it, so none is left out.
    pub(crate) fn laid_out(paint: &egui::Painter, p: &Palette, words: &str, room: Vec2, aside: f32) -> Refusal {
        let width = REFUSED_TOAST.x.min(room.x).max(0.0);
        let text = ux::galley_rows(paint, words, types::SMALL, p.text, Some((width - REFUSED_TOAST_TEXT - aside).max(0.0)), usize::MAX);
        let height = (text.size().y + 2.0 * Refusal::PAD).max(REFUSED_TOAST.y);
        Refusal { text, size: vec2(width, height.min(Refusal::height(Refusal::ROWS)).min(room.y).max(0.0)) }
    }

    /// Whether the words are taller than the card has room for.
    pub(crate) fn scrolls(&self) -> bool {
        whole::scrolls(self.text.size().y, self.size.y - 2.0 * Refusal::PAD)
    }

    /// The height that takes `rows` rows of words.
    pub(crate) fn height(rows: usize) -> f32 {
        rows as f32 * types::SMALL.line + 2.0 * Refusal::PAD
    }

    /// Draws the card with its top left corner at `at` and its dot in `dot`, without the words; gives
    /// its rect and the place of its words, which reach past it when the card is not as tall as they are.
    pub(crate) fn frame(&self, paint: &egui::Painter, p: &Palette, at: Pos2, dot: ux::Colour) -> (Rect, Rect) {
        let card = Rect::from_min_size(at, self.size);
        ux::shadow(paint, card, 8.0, p.shadow);
        paint.rect_filled(card, 8.0, p.surface);
        let top = (card.center().y - self.text.size().y / 2.0).max(card.top() + Refusal::PAD);
        let words = Rect::from_min_size(pos2(card.left() + REFUSED_TOAST_TEXT, top), self.text.size());
        paint.circle_filled(pos2(card.left() + 17.0, words.top() + types::SMALL.line / 2.0), 3.0, dot);
        (card, words)
    }
}

/// The toast at the canvas's foot: the text and Undo, gone after its frames or on Undo.
pub(crate) fn toast(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect) {
    let Some(t) = shell.canvas.toast.clone() else { return };
    let top = shell.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
    if shell.frames > t.until || top != t.undo_label {
        shell.canvas.toast = None;
        return;
    }
    let paint = ui.painter().clone();
    // Clear of the minimap: at the canvas's foot, left of the minimap while there is room
    // beside it, else above it; the text wraps rather than running under Undo.
    let edge = 16.0;
    let minimap = minimap_box(shell, r);
    let right = minimap.map_or(r.right() - edge, |m| m.left() - edge);
    let beside = right - (r.left() + edge) >= TOAST_MIN;
    let width = if beside { TOAST.x.min(right - r.left() - edge) } else { TOAST.x.min(r.width() - 2.0 * edge) }.max(0.0);
    let label = tr("Undo");
    let undo = ux::galley(&paint, &label, types::SMALL, p.accent_tint, None);
    let undo_w = undo.size().x + 16.0;
    let text = ux::galley_rows(&paint, &t.text, types::SMALL, p.surface, Some((width - 16.0 - 12.0 - undo_w - 8.0).max(0.0)), TOAST_ROWS);
    let height = (text.size().y + 22.0).max(TOAST.y);
    let bottom = match (beside, minimap) {
        (false, Some(mm)) => mm.top() - 12.0,
        _ => r.bottom() - 78.0,
    };
    let left = if beside { (r.center().x - width / 2.0).min(right - width) } else { r.center().x - width / 2.0 };
    let left = left.min(r.right() - edge - width).max(r.left() + edge);
    let m = Rect::from_min_size(pos2(left, bottom - height), vec2(width, height));
    ux::shadow(&paint, m, 8.0, p.shadow);
    paint.rect_filled(m, 8.0, p.text);
    let b = Rect::from_min_size(pos2(m.right() - 8.0 - undo_w, m.center().y - 14.0), vec2(undo_w, 28.0));
    paint.galley(pos2(m.left() + 16.0, m.center().y - text.size().y / 2.0), text, p.surface.into());
    paint.galley(b.min + vec2(8.0, (b.height() - undo.size().y) / 2.0), undo, p.accent_tint.into());
    widgets::record_visible(ui, &mut shell.registry, "workspace.toast", "toast", m);
    if control(shell, ui, "workspace.toast.undo", "button", b, true).accessible_name(label).clicked() {
        shell.canvas.toast = None;
        crate::edit_menu::model_step(shell, true);
    }
}

/// The tab strip: the new-diagram `+` at the left, then a tab per open diagram or skill, which a
/// screen reader names by the diagram's or the skill's name, a diagram whose tab shows Effective
/// contents saying so after its name ([`tab_label`]), and one named as another tab is saying what
/// diagram it is, which its icon tells the eye (AR-1051).
fn tab_strip(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(r, 0.0, p.page);
    paint.rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 1.0), r.max), 0.0, p.border);
    let add = Rect::from_min_size(pos2(r.left() + 8.0, r.top() + 4.0), Vec2::splat(28.0));
    ux::icon_in(&paint, Rect::from_center_size(add.center(), Vec2::splat(16.0)), &icons::PLUS, p.text_secondary);
    let live = shell.session.is_some() && !shell.looking_only();
    if control(shell, ui, "workspace.tabs.add", "button", add, live).on_hover_text(tr("New diagram")).clicked() {
        crate::diagrams::open_new(shell);
    }
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let tabs: Vec<(Uuid, String, Option<String>, &ux::Icon, bool)> = shell
        .canvas
        .tabs
        .iter()
        .filter_map(|id| {
            let d = store.by_uuid(*id)?;
            if crate::skill_tab::is_skill(store, *id) {
                return Some((*id, archforge_core::skills::name_of(store, d), None, &icons::SKILL, false));
            }
            let (name, word) = (crate::diagrams::subject_name(store, d), crate::kinds::diagram_word(shell.kinds, store, d));
            let effective = shell.canvas.effective.get(id).is_some_and(|v| matches!(v.showing, Showing::Effective { .. }));
            Some((*id, name, word, crate::kinds::diagram_icon(shell.kinds, store, d), effective))
        })
        .collect();
    let active = shell.canvas.active;
    let strip = Rect::from_min_max(pos2(r.left() + FIRST_TAB, r.top()), r.max);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(strip));
    clip.set_clip_rect(strip);
    let mut x = strip.left();
    let mut action: Option<(Uuid, bool)> = None;
    for (id, plain, word, icon, effective) in &tabs {
        let (name, label) = tab_label(&paint, p, plain, *effective);
        let width = 34.0 + label.iter().map(|g| g.size().x).sum::<f32>() + 29.0;
        let tab = Rect::from_min_size(pos2(x, r.top() + 3.0), vec2(width, TAB_HEIGHT));
        if tab.left() > strip.right() {
            break;
        }
        let is_active = active == Some(*id);
        let tab_id = format!("workspace.tabs.{id}");
        let word = word.as_deref().filter(|_| tabs.iter().any(|(other, named, ..)| other != id && named == plain));
        let said = crate::widgets::row_name([name.as_str(), word.unwrap_or_default()]);
        let resp = control(shell, &clip, &tab_id, "tab", tab, true).accessible_name(said);
        crate::widgets::say_shown(&resp, is_active);
        if is_active {
            paint.rect_filled(tab, 6.0, p.surface);
            paint.rect_stroke(tab, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        } else if resp.hovered() {
            paint.rect_filled(tab, 6.0, p.surface);
        }
        let ink = if is_active { p.text } else { p.text_secondary };
        ux::icon_in(&paint, Rect::from_min_size(pos2(tab.left() + 11.0, tab.top() + 9.0), Vec2::splat(15.0)), icon, p.text_secondary);
        let mut at = tab.left() + 34.0;
        for g in label {
            let next = at + g.size().x;
            paint.galley(pos2(at, tab.top() + (TAB_HEIGHT - g.size().y) / 2.0), g, ink.into());
            at = next;
        }
        let close = Rect::from_center_size(pos2(tab.right() - 15.0, tab.center().y), Vec2::splat(16.0));
        let close_resp = control(shell, &clip, &format!("{tab_id}.close"), "button", close, true).on_hover_text(tr("Close"));
        ux::icon_in(
            &paint,
            Rect::from_center_size(close.center(), Vec2::splat(8.0)),
            &icons::CLOSE,
            if close_resp.hovered() { p.text } else { p.text_muted },
        );
        if close_resp.clicked() {
            action = Some((*id, true));
        } else if resp.clicked() {
            action = Some((*id, false));
        }
        x += width + 2.0;
    }
    match action {
        Some((id, true)) => close_tab(shell, id),
        Some((id, false)) => open(shell, id),
        None => {}
    }
}

/// A tab's label, its diagram's `plain` name cut short past [`TAB_TEXT_MAX`] and, while the tab
/// shows Effective contents, the words around it that say so, which are never cut (FigCraft E7):
/// the name keeps the room it has on any tab and the words add theirs. Gives the label's words
/// whole, as a screen reader says them, and its pieces in the order they are drawn.
fn tab_label(paint: &egui::Painter, p: &Palette, plain: &str, effective: bool) -> (String, Vec<std::sync::Arc<egui::Galley>>) {
    let name = ux::galley(paint, plain, types::UI, p.text, Some(TAB_TEXT_MAX));
    if !effective {
        return (plain.to_string(), vec![name]);
    }
    let words = tr("{diagram} · Effective");
    let (before, after) = words.split_once("{diagram}").unwrap_or(("", &words));
    let around = |t: &str| ux::galley(paint, t, types::UI, p.text, None);
    (fmt(&words, &[("diagram", plain)]), vec![around(before), name, around(after)])
}

/// Where the canvas centres the figure `o` it brings into view, in diagram units, read from the
/// index the canvas draws from while it is current ([`archforge_shell_api::canvas::current_grid`]):
/// a node's middle where it is drawn; a line's point halfway along its route as the canvas draws it
/// ([`archforge_diagram::grid::middle_of`]), which lies on the line however it bends, where the middle
/// of the box around it may not, as a U-shaped route's does (AR-946). None for a line the canvas
/// cannot draw. The search, a finding and Models' *Show in diagram* all come here (`centre_on`).
fn figure_centre(state: &State, session: &archforge_notations::Session, o: Obj) -> Option<(f64, f64)> {
    let store = session.doc();
    let d = archforge_diagram::diagram_of(store, o)?;
    let grid = archforge_shell_api::canvas::current_grid(state, session, d);
    if store.class_of(o).ok() != Some(archforge_diagram::EDGE) {
        return Some(grid.rect(o).unwrap_or_else(|| archforge_diagram::grid::drawn_bounds(store, session.view(), o)).center());
    }
    grid.line(o).map(archforge_diagram::grid::middle_of)
}

/// What a screen reader calls the canvas while it shows the diagram `d`, of `kind`: the kind's word,
/// then the diagram's name.
fn canvas_name(shell: &Shell, d: Obj, kind: Option<&dyn crate::kinds::DiagramKind>) -> String {
    let name = shell.session.as_ref().map(|s| crate::diagrams::subject_name(s.doc(), d)).unwrap_or_default();
    match kind {
        Some(kind) => fmt(&tr("{kind} · {name}"), &[("kind", &kind.word()), ("name", &name)]),
        None => name,
    }
}

/// The canvas: plain when no diagram is open; else the grid, the diagram, the minimap and the
/// toolbar, with the pointer panning, zooming and selecting. Gives the room the path bar takes at
/// its top.
fn canvas(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) -> f32 {
    let paint = ui.painter().clone();
    paint.rect_filled(r, 0.0, p.canvas);
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return 0.0;
    }
    let Some(d) = active_diagram(shell) else {
        return 0.0;
    };
    shell.canvas.size = r.size();
    widgets::record_visible(ui, &mut shell.registry, "workspace.canvas", "canvas", r);
    // Effective contents fit their own scene (`effective_view::canvas`) and draw no authored node.
    let effective = shell.canvas.inspecting_effective();
    // The diagram's extent, read from the index the frame draws from, which holds each node where it
    // is drawn, so no node is measured again each frame (AR-946).
    let kept = if effective { None } else { shell.session.as_ref().map(|s| kept_grid(&mut shell.canvas, s, d)) };
    let bounds = kept.as_deref().and_then(grid_bounds);
    shell.canvas.whole_floor = if effective { ZOOM_RANGE.0 } else { whole_diagram_floor(r.size(), bounds) };
    if shell.canvas.fit_pending && !effective {
        fit_whole(&mut shell.canvas, r.size(), bounds, kept.as_deref().into_iter().flat_map(grid_cards));
        shell.canvas.fit_pending = false;
    }
    // A node or a line the search found comes to the centre, readable, where the authored diagram
    // shows.
    if let Some(n) = shell.canvas.centre_on.take().filter(|_| !effective)
        && let Some((x, y)) = shell.session.as_ref().and_then(|s| s.doc().by_uuid(n).and_then(|o| figure_centre(&shell.canvas, s, o)))
    {
        shell.canvas.zoom = shell.canvas.zoom.max(0.75);
        let centre = vec2(x as f32, y as f32);
        let pan = r.size() / 2.0 - centre * shell.canvas.zoom;
        if pan.is_finite() {
            shell.canvas.pan = pan;
        }
    }
    // The pointer: the pan tool or the middle button drag the view, the wheel scrolls it, a pinch
    // or the wheel with the command key zoom it about the pointer, a click selects what it hits.
    // While Effective contents show, the canvas is no stop of its own for Tab, which goes from
    // their toggle to their band and then to the results in the scene (399-L). A screen reader finds
    // no canvas then, so it takes no name.
    let sense = if effective { Sense::CLICK | Sense::DRAG } else { Sense::click_and_drag() };
    let resp = ui.interact(r, widgets::egui_id("workspace.canvas"), sense);
    let kind = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d));
    if !effective {
        let _ = resp.clone().accessible_name(canvas_name(shell, d, kind));
    }
    match shell.canvas.tool {
        Tool::Pan => {
            resp.clone().on_hover_cursor(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        Tool::Place(_) | Tool::Connect(_) | Tool::Note | Tool::Link => {
            resp.clone().on_hover_cursor(egui::CursorIcon::Crosshair);
        }
        Tool::Select => {}
    }
    if (resp.dragged_by(egui::PointerButton::Primary) && shell.canvas.tool == Tool::Pan) || resp.dragged_by(egui::PointerButton::Middle) {
        shell.canvas.pan += resp.drag_delta();
    }
    if resp.hovered() {
        let (scroll, pinch, pointer) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        let at = pointer.map_or(r.center(), |pos| pos - r.min.to_vec2()).to_vec2();
        if (pinch - 1.0).abs() > f32::EPSILON {
            zoom_by(&mut shell.canvas, pinch, at);
        } else if scroll != Vec2::ZERO {
            shell.canvas.pan += scroll;
        }
    }
    if !shell.canvas.pan.is_finite() {
        shell.canvas.pan = Vec2::ZERO;
    }
    // The view is this diagram's once the diagram's kind has run before it draws: a kind may place
    // a pending landing first, or move to another diagram on a zoom across a threshold or on a key
    // of its own. The zoom made since the last frame was the kind's to follow; it ends here.
    shell.canvas.shown = shell.canvas.active;
    // Effective contents show in the diagram's place, which its kind then neither moves nor draws.
    if effective {
        shell.canvas.zoom_intent = 0.0;
        let below = crate::effective_view::canvas(shell, ui, p, r, &resp, d);
        return below + crate::effective_open::offer(shell, ui, p, r, below);
    }
    crate::editing::end_elsewhere(shell, d);
    if let Some(kind) = kind {
        // It reads the canvas's keys, which are nobody's behind a dialog (`workspace::show`).
        shell.cx(|cx| kind.before_draw(cx, ui, r, d));
    }
    shell.canvas.zoom_intent = 0.0;
    let view = View { origin: r.min, pan: shell.canvas.pan, zoom: shell.canvas.zoom };
    // An element dragged from the Models explorer lands where it was let go (slice S7), as the
    // diagram's kind places it, or is refused aloud.
    if let Some((element, at)) = shell.explorer.dropped.take()
        && r.contains(at)
        && let Some(kind) = kind
    {
        shell.cx(|cx| {
            if !refuse_unshown(cx, kind.kind(), d, element, view.to_canvas(at)) {
                kind.drop(cx, d, element, view.to_canvas(at));
            }
            say_as_models(cx, element);
        });
    }
    let clip = paint.with_clip_rect(r);
    if shell.canvas.grid {
        grid_dots(&clip, p, r, &view);
    }
    let selection: Vec<Obj> = shell.session.as_ref().map(|s| s.view().selection.clone()).unwrap_or_default();
    // A gesture under way is previewed: its nodes draw where the pointer has them.
    let pointer = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.hover_pos()));
    let overrides = crate::editing::preview_rects(shell, view, pointer);
    let renaming = shell.canvas.rename.as_ref().map(|rn| rn.node).or_else(|| shell.canvas.note_edit.as_ref().map(|ne| ne.node));
    let grid = shell.session.as_ref().map(|s| kept_grid(&mut shell.canvas, s, d));
    let grid = grid.as_deref();
    let mut pending_badges: Vec<(Pos2, Uuid, Uuid, Obj, bool)> = Vec::new();
    let mut painted: Option<Painted> = None;
    if let (Some(session), Some(grid)) = (shell.session.as_ref(), grid) {
        let store = session.doc();
        let live = Live {
            selection: &selection,
            overrides: &overrides,
            key_status: shell.canvas.key_status,
            looking_only: shell.looking_only(),
            renaming,
            problems: shell.problems.by_element(),
            // A line under the pointer, while no gesture runs and the pointer is on the canvas.
            hovered: ui
                .input(|i| i.pointer.hover_pos())
                .filter(|at| r.contains(*at) && shell.canvas.gesture.is_none() && ui.rect_contains_pointer(r))
                .and_then(|at| {
                    let (x, y) = view.to_canvas(at);
                    match crate::editing::hit(store, session.view(), grid, x, y) {
                        Some(archforge_diagram::Hit::Edge(e)) => Some(e),
                        _ => None,
                    }
                }),
            end_drag: crate::editing::end_preview(shell, pointer),
            segment_drag: crate::editing::segment_preview(shell, view, pointer),
            draft: shell.notation_states.card_draft(store),
            rename_text: shell.canvas.rename.as_ref().map(|rn| rn.text.as_str()),
            label_drag: crate::editing::label_preview(shell, pointer),
        };
        let scene = Scene { p, store, notations: session.view(), kind, kinds: shell.kinds, diagram: d, view: &view, grid, area: r };
        let drawn = draw_scene(ui, &clip, &scene, live, &mut shell.registry);
        shell.canvas.ends = drawn.ends;
        shell.canvas.moved_ends = drawn.moved_ends;
        shell.canvas.extra_labels = drawn.extra_labels;
        shell.canvas.card_parts = drawn.card_parts;
        shell.canvas.card_labels = drawn.card_labels;
        shell.canvas.kind_cards = drawn.kind_cards;
        // A label drawn with a card says its whole sentence to a screen reader, as a label's value.
        for b in shell.canvas.card_labels.iter().filter(|b| b.rect.intersects(r)) {
            ui.ctx().accesskit_node_builder(widgets::egui_id(&b.id), |node| {
                node.set_role(egui::accesskit::Role::Label);
                node.set_value(b.whole.as_str());
            });
        }
        // The pointer shows the words of what is drawn on top under it, nothing that lies hidden:
        // a part of a card says them a gesture under way or not (the whole of a text the part shows
        // cut), a label drawn with a card, where its kind says so, and a label of a line only while no
        // gesture runs.
        let idle = shell.canvas.gesture.is_none();
        let words =
            ui.input(|i| i.pointer.hover_pos()).and_then(|at| match on_top(at, &drawn.cards, &shell.canvas.card_parts, &shell.canvas.card_labels) {
                Some(OnTop::Part(t)) => t.hover.clone(),
                Some(OnTop::Label(b)) => (idle && b.hover).then(|| b.whole.clone()),
                Some(OnTop::Card) => None,
                None => shell.canvas.extra_labels.iter().rev().find(|l| idle && l.rect.contains(at)).map(|l| l.hover.clone()),
            });
        if let Some(words) = words {
            let _ = resp.clone().on_hover_text_at_pointer(words);
        }
        pending_badges = drawn.badges;
        painted = Some(Painted { session: (session.history(), store.changes()), at: drawn.placed });
    }
    for (at, control_id, element, element_obj, many) in pending_badges {
        let texts = shell.problems.by_element().get(&element_obj).cloned().unwrap_or_default();
        badge(shell, ui, p, at, control_id, element, &texts, many);
    }
    if let Some(grid) = grid {
        crate::editing::pointer(shell, ui, &resp, view, grid, d);
    }
    crate::editing::overlays(shell, ui, p, r, view, d, &overrides, painted.as_ref());
    // What the diagram's kind draws over the canvas (a path bar, a button over a selected card),
    // beside or under the toggle and Return to Effective contents at its top right, and the fade of
    // a switch over that.
    let toggle_at = crate::effective_view::toggle_rect(shell, ui, p, r, d);
    let return_at = crate::effective_open::return_rect(shell, r, toggle_at.map_or(r.right(), |t| t.left()));
    let corner = toggle_at.into_iter().chain(return_at).reduce(Rect::union);
    let below_path = kind.map_or(0.0, |k| shell.cx(|cx| k.after_draw(cx, ui, p, r, d, corner)));
    // On a tab an editable source was opened on from Effective contents, that the tab it came from
    // still shows them, under the path.
    let below_path = below_path + crate::effective_open::retained(shell, ui, p, r, below_path);
    fade(shell, ui, p, r);
    // What the notations offer over the canvas (a way out of a problem), under the toast.
    crate::notation_ui::overlays(shell, ui, Layer::Offers, &Overlaid { p, r, view, d, overrides: &overrides });
    toast(shell, ui, p, r);
    if minimap_shown(shell, r) {
        minimap(shell, ui, p, r, (bounds, grid), &view);
    } else if r.width() >= 16.0 + layout(shell).width + 16.0 + 28.0 + MINIMAP_GAP.x {
        // Its button, where the toolbar leaves room for it: live when the user folded the minimap,
        // not available when the canvas is too small for it.
        let b = Rect::from_min_size(pos2(r.right() - MINIMAP_GAP.x - 28.0, r.bottom() - MINIMAP_GAP.y - 26.0), vec2(28.0, 26.0));
        let folded = !shell.canvas.minimap_open;
        paint.rect_filled(b, 7.0, p.surface);
        paint.rect_stroke(b, 7.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        ux::icon_in(&paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), &icons::MAP, if folded { p.text_secondary } else { p.text_muted });
        let resp = control(shell, ui, "workspace.minimap.toggle", "button", b, true);
        let hint = if folded { tr("Show minimap") } else { tr("Make the canvas larger to show the minimap") };
        if widgets::name_control(resp.on_hover_text(hint.as_str()), &hint, (!folded).then_some("")).clicked() && folded {
            shell.canvas.minimap_open = true;
        }
    }
    toolbar(shell, ui, p, r);
    let toggle_left = crate::effective_view::toggle(shell, ui, p, r, d);
    crate::effective_open::return_action(shell, ui, p, r, toggle_left);
    // The chooser among the relationships that join two elements already, over the rest; a choice
    // goes to the diagram's kind.
    if let Some((chooser, chosen)) = shell.cx(|cx| archforge_shell_api::relationship_reuse::draw(cx, ui, p, r, view, kind))
        && let Some(kind) = kind
    {
        shell.cx(|cx| kind.reuse(cx, chooser, chosen));
    }
    // What a drawing under way has so far, as the diagram's kind says (a figure drawn click by
    // click).
    if let Some(kind) = kind {
        shell.cx(|cx| kind.hint_bar(cx, ui, p, r, below_path));
    }
    below_path
}

/// How long the canvas fades in after a diagram's kind marked a switch, in seconds.
pub(crate) const SWITCH_FADE: f64 = 0.2;

/// The fade of a switch ([`State::switched`]): the canvas's colour over `r`, thinning out over
/// [`SWITCH_FADE`].
fn fade(shell: &Shell, ui: &egui::Ui, p: &Palette, r: Rect) {
    let Some(t) = shell.canvas.switched else { return };
    let k = ((ui.input(|i| i.time) - t) / SWITCH_FADE) as f32;
    if k < 1.0 {
        ui.painter().rect_filled(r, 0.0, p.canvas.gamma_multiply(1.0 - k.max(0.0)));
        ui.ctx().request_repaint();
    }
}

/// A problem badge on the canvas: the problems on hover; one whose figure offers a way out of the
/// problem (`resolvable`) shows a plus, says the way out and takes a click, as the element's
/// notation answers ([`crate::notation_ui::NotationUi::resolve_hint`], and a click offers the
/// notation's way out). Where the notation offers none, the badge stays a plain one: its problems
/// on hover, no click.
#[allow(clippy::too_many_arguments, reason = "a badge is drawn from its place, its control id, its element and its texts")]
pub(crate) fn badge(shell: &mut Shell, ui: &egui::Ui, p: &Palette, at: Pos2, control_id: Uuid, element: Uuid, texts: &[String], resolvable: bool) {
    let paint = ui.painter().clone();
    let b = Rect::from_center_size(at, Vec2::splat(18.0));
    paint.circle_filled(b.center(), 9.0, p.surface);
    paint.circle_stroke(b.center(), 9.0, Stroke::new(1.2, p.warning));
    let way_out = shell
        .session
        .as_ref()
        .filter(|_| resolvable)
        .and_then(|s| crate::notation_ui::of(shell.notation_uis, s.doc(), s.doc().by_uuid(element)?))
        .and_then(|notation| Some((notation, notation.resolve_hint()?)));
    if way_out.is_some() {
        ux::icon_in(&paint, Rect::from_center_size(b.center(), Vec2::splat(10.0)), &icons::PLUS, p.warning);
    } else {
        let g = ux::galley(&paint, "!", types::CAPTION, p.warning, None);
        paint.galley(b.center() - g.size() / 2.0, g, p.warning.into());
    }
    let (resolver, hint) = match way_out {
        Some((notation, hint)) => (Some(notation), hint),
        None => (None, texts.join("\n")),
    };
    // Live for its hover; only a badge that offers a way out acts on a click.
    if control(shell, ui, &format!("workspace.canvas.problem.{control_id}"), "badge", b, true).on_hover_text(hint).clicked()
        && let Some(notation) = resolver
    {
        shell.cx(|cx| notation.resolve(cx, element));
    }
}

/// A diagram to draw: its store, the notations that describe it, its kind, which draws its own
/// figures beyond them, and where it goes on screen.
#[derive(Clone, Copy)]
pub(crate) struct Scene<'a> {
    pub(crate) p: &'a Palette,
    pub(crate) store: &'a Store,
    pub(crate) notations: &'a archforge_diagram::ProjectView,
    pub(crate) kind: Option<&'static dyn crate::kinds::DiagramKind>,
    /// Every kind the shell knows, asked in turn after `kind` for a card it draws itself.
    pub(crate) kinds: &'a [&'static dyn crate::kinds::DiagramKind],
    pub(crate) diagram: Obj,
    pub(crate) view: &'a View,
    pub(crate) grid: &'a Grid,
    pub(crate) area: Rect,
}

/// What a diagram shows beyond its store: the selection, a gesture under way, what is being typed
/// and what the rules found. Everything is handed in, none of it read from elsewhere.
pub(crate) struct Live<'a> {
    pub(crate) selection: &'a [Obj],
    pub(crate) overrides: &'a std::collections::BTreeMap<Uuid, Rect>,
    pub(crate) key_status: bool,
    /// A version shows: the corner handles, which resize, are not drawn.
    pub(crate) looking_only: bool,
    pub(crate) renaming: Option<Uuid>,
    pub(crate) problems: &'a std::collections::BTreeMap<Obj, Vec<String>>,
    pub(crate) hovered: Option<Obj>,
    pub(crate) end_drag: Option<(Uuid, u8, Pos2)>,
    pub(crate) segment_drag: Option<(Uuid, Vec<(f64, f64)>)>,
    pub(crate) draft: Option<(Obj, usize, Option<usize>)>,
    pub(crate) rename_text: Option<&'a str>,
    pub(crate) label_drag: Option<(Uuid, Vec2)>,
}

/// What drawing a diagram leaves behind: the places the next frame's press looks at, and the
/// problem badges to draw over everything (their place, ids, element and whether there are many).
pub(crate) struct Drawn {
    pub(crate) ends: Vec<EndText>,
    pub(crate) moved_ends: Vec<(Pos2, Pos2)>,
    pub(crate) extra_labels: Vec<ExtraLabel>,
    pub(crate) card_parts: Vec<CardPart>,
    pub(crate) card_labels: Vec<CardLabel>,
    pub(crate) kind_cards: Vec<(Uuid, &'static str)>,
    /// Each card drawn, its node and where it was on screen, in the order they were drawn; without a place for a
    /// figure without a card, which its parts say ([`CardPart`]).
    pub(crate) cards: Vec<(Uuid, Option<Rect>)>,
    pub(crate) badges: Vec<(Pos2, Uuid, Uuid, Obj, bool)>,
    /// Each card and note a gesture previews, nested ones included, by its node, where the frame drew
    /// it in diagram coordinates and on screen, each measured once
    /// ([`archforge_shell_api::canvas::Drawing::drawn`]); every other is where the index holds it.
    pub(crate) placed: std::collections::HashMap<Obj, (archforge_diagram::Rect, Rect)>,
}

/// Where a frame drew each card and note of its diagram a gesture previews ([`Drawn::placed`]), with
/// the session's undo history and the count of changes its store had then: what draws over the
/// diagram reads a card there while the store is as it was, so a dragged card is measured once a
/// frame (AR-946), and every other from the index the frame drew from.
pub(crate) struct Painted {
    pub(crate) session: (u64, u64),
    pub(crate) at: std::collections::HashMap<Obj, (archforge_diagram::Rect, Rect)>,
}

/// What lies on top at a point among the cards a frame drew and the parts and labels their kinds
/// drew with them ([`on_top`]).
#[derive(Debug, PartialEq)]
pub(crate) enum OnTop<'a> {
    Card,
    Part(&'a CardPart),
    Label(&'a CardLabel),
}

/// What is drawn on top at `at` of the cards drawn in the order of `cards`, and the `parts` and
/// `labels` drawn with them: a card's parts and labels lie over it and under every card drawn
/// after it, and of two of one card, the one drawn later lies on top. A figure without a card, which has no
/// rectangle in `cards`, is seen by its parts alone, not by the box around its label. None where none of
/// them is.
pub(crate) fn on_top<'a>(at: Pos2, cards: &[(Uuid, Option<Rect>)], parts: &'a [CardPart], labels: &'a [CardLabel]) -> Option<OnTop<'a>> {
    // A part or label of a card not drawn, which no kind gives, counts as drawn last.
    let rank = |node: Uuid| cards.iter().position(|(n, _)| *n == node).unwrap_or(usize::MAX);
    let bare = |node: Uuid| cards.iter().any(|(n, r)| *n == node && r.is_none());
    let under = cards.iter().enumerate().filter(|(_, (_, r))| r.is_some_and(|r| r.contains(at))).map(|(i, _)| ((i, 0), OnTop::Card));
    let parts = parts.iter().filter(|t| t.rect.contains(at)).map(|t| ((rank(t.node), 1), OnTop::Part(t)));
    let labels = labels.iter().filter(|b| b.rect.contains(at) && !bare(b.node)).map(|b| ((rank(b.node), 2), OnTop::Label(b)));
    // `max_by_key` keeps the last of equals: the one drawn later.
    under.chain(parts).chain(labels).max_by_key(|(order, _)| *order).map(|(_, top)| top)
}

#[cfg(test)]
thread_local! {
    /// How many nodes the last frame drawn on this thread worked out itself, those a gesture previews
    /// ([`Drawing::drawn`]).
    static WORKED_OUT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many nodes the last frame drawn on this thread worked out itself rather than read from the
/// index ([`Drawing::drawn`]).
#[cfg(test)]
pub(crate) fn worked_out() -> usize {
    WORKED_OUT.get()
}

/// Draws the part of the diagram in view, lines under cards, from what it is handed: no window
/// state is read, so any store can be drawn, in a context that has the window's fonts. Each thing
/// drawn is recorded in `registry`.
pub(crate) fn draw_scene(ui: &egui::Ui, clip: &egui::Painter, scene: &Scene<'_>, live: Live<'_>, registry: &mut widgets::Registry) -> Drawn {
    let Scene { p, store, notations, kind, kinds, diagram: d, view, grid, area: r } = *scene;
    let overrides = live.overrides;
    let (x0, y0) = view.to_canvas(r.min);
    let (x1, y1) = view.to_canvas(r.max);
    let mut visible = grid.visible(archforge_diagram::Rect::new(x0, y0, x1 - x0, y1 - y0));
    // The nodes a gesture previews, nested ones too, each where it is drawn, worked out once a frame;
    // every other node is read from the index as the frame goes (AR-946).
    let previewed: Vec<Obj> =
        overrides.keys().filter_map(|id| store.by_uuid(*id)).filter(|n| store.is_alive(*n) && grid.drawn_at(*n).is_some()).collect();
    // Nodes dragged into view draw too, in the drawing order: a card drawn behind others stays
    // under the other figures when dragged in (AR-570).
    let shown = visible.nodes.len();
    for n in &previewed {
        if !visible.nodes.contains(n) {
            visible.nodes.push(*n);
        }
    }
    if visible.nodes.len() > shown {
        grid.sort_drawn(&mut visible.nodes);
    }
    let drawn: std::collections::HashMap<Obj, (archforge_diagram::Rect, Rect)> =
        previewed.iter().map(|n| (*n, archforge_shell_api::canvas::drawn_node(store, notations, view, overrides, grid, *n))).collect();
    #[cfg(test)]
    WORKED_OUT.set(drawn.len());
    // Where each line's ends sit: the index's, unless a preview moves a node.
    let at = |n: Obj| match drawn.get(&n) {
        Some((at, _)) => *at,
        None => grid.rect(n).unwrap_or_else(|| model_rect(store, notations, view, overrides, n)),
    };
    let spreads = (!drawn.is_empty()).then(|| archforge_diagram::route::spreads(store, d, |e| notations.line_hidden(store, e), at));
    let draw = Drawing {
        p,
        store,
        view,
        selection: live.selection,
        overrides,
        key_status: live.key_status,
        looking_only: live.looking_only,
        renaming: live.renaming,
        problems: live.problems,
        diagram: d,
        notations,
        kind,
        kinds,
        grid,
        spreads,
        drawn,
        hovered: live.hovered,
        end_drag: live.end_drag,
        segment_drag: live.segment_drag,
        ends: std::cell::RefCell::new(Vec::new()),
        moved_ends: std::cell::RefCell::new(Vec::new()),
        draft: live.draft,
        rename_text: live.rename_text,
        parts: std::cell::RefCell::new(Vec::new()),
        labels: std::cell::RefCell::new(Vec::new()),
        kind_cards: std::cell::RefCell::new(Vec::new()),
        label_drag: live.label_drag,
    };
    let mut badges = Vec::new();
    for e in &visible.edges {
        badges.extend(draw_edge(clip, &draw, *e, registry, ui));
    }
    // The links between nodes the kinds work out from the model, over the lines, each kind asked
    // in turn.
    for k in draw.kinds_asked() {
        k.draw_links(clip, &draw, registry, ui);
    }
    draw_nesting_lines(clip, &draw);
    let extra_labels = draw.kind.map(|k| k.draw_extras(clip, &draw, registry, ui)).unwrap_or_default();
    let mut cards = Vec::new();
    for n in &visible.nodes {
        badges.extend(draw_node(clip, &draw, *n, registry, ui, &mut cards));
    }
    Drawn {
        ends: draw.ends.take(),
        moved_ends: draw.moved_ends.take(),
        extra_labels,
        card_parts: draw.parts.take(),
        card_labels: draw.labels.take(),
        kind_cards: draw.kind_cards.take(),
        cards,
        badges,
        placed: draw.drawn,
    }
}

/// Refuses the element `dropped` at `(x, y)` on diagram `d` of `kind`, whose notation shows none of its
/// class there, an actor on a structure diagram or a class on an ER diagram: `diagram.place` refuses it
/// and the canvas says why, on every kind of diagram alike (AR-1073). False for an element the kind
/// may place itself, and for one gone meanwhile, which nothing is said of.
fn refuse_unshown(cx: &mut crate::cx::Ctx, kind: &str, d: Obj, dropped: Uuid, (x, y): (f64, f64)) -> bool {
    let Some(session) = cx.session.as_ref() else { return false };
    let class = session.doc().by_uuid(dropped).and_then(|e| session.doc().class_of(e).ok());
    let (Some(class), Ok(diagram)) = (class, session.doc().uuid(d)) else { return false };
    if archforge_diagram::DiagramView::shows(session.view(), kind, class) {
        return false;
    }
    let params = serde_json::json!({ "diagram": diagram.to_string(), "element": dropped.to_string(), "x": x.round(), "y": y.round() });
    cx.canvas.notice = crate::panels::run_cx(cx, "diagram.place", params).err();
    true
}

/// Says the element `dropped`, in the notice its drop left, as Models shows it: a refusal calls an
/// element without a name by its id, which the person never sees.
fn say_as_models(cx: &mut crate::cx::Ctx, dropped: Uuid) {
    let uis = cx.notation_uis;
    let (Some(notice), Some(store)) = (cx.canvas.notice.as_mut(), cx.session.as_ref().map(|s| s.doc())) else { return };
    let shown = store.by_uuid(dropped).map(|element| crate::notation_ui::label(uis, store, element));
    if let Some(shown) = shown.filter(|s| !s.is_empty()) {
        *notice = notice.replace(&dropped.to_string(), &shown);
    }
}

/// The grid: a dot every `GRID_STEP` units, doubled until the dots are at least `GRID_MIN` px
/// apart and few enough to draw.
pub(crate) fn grid_dots(paint: &egui::Painter, p: &Palette, r: Rect, view: &View) {
    let mut step = GRID_STEP * view.zoom;
    if !step.is_finite() || step <= 0.0 {
        return;
    }
    while step < GRID_MIN || (r.width() / step) * (r.height() / step) > GRID_MAX_DOTS {
        step *= 2.0;
        if step > r.width().max(r.height()) {
            return;
        }
    }
    let start = |origin: f32, offset: f32| origin + offset.rem_euclid(step);
    let mut x = start(r.left(), view.pan.x);
    while x < r.right() {
        let mut y = start(r.top(), view.pan.y);
        while y < r.bottom() {
            paint.circle_filled(pos2(x, y), 1.0, p.border);
            y += step;
        }
        x += step;
    }
}

/// One node: a card with its eyebrow, name and rows, a note, or a plain card, written down in
/// `cards` with where it was drawn.
/// Gives the problem badge to draw at the node's corner, when its element has problems.
fn draw_node(
    paint: &egui::Painter,
    d: &Drawing<'_>,
    n: Obj,
    registry: &mut widgets::Registry,
    ui: &egui::Ui,
    cards: &mut Vec<(Uuid, Option<Rect>)>,
) -> Option<(Pos2, Uuid, Uuid, Obj, bool)> {
    let (p, store, view, selection, key_status) = (d.p, d.store, d.view, d.selection, d.key_status);
    let rect = d.node_rect(n);
    if !rect.is_finite() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let z = view.zoom;
    // A label (of a figure drawn across several lines) is drawn with its lines, not as a card.
    if d.notations.node_is_label(store, n) {
        return None;
    }
    let id = store.uuid(n).ok();
    let renaming = id.is_some() && id == d.renaming;
    let element = element_of(store, n, node::ELEMENT);
    // As the gestures take it: a card draws selected with what a click on it selects, as a line does.
    let selected = crate::editing::is_selected(store, d.notations, selection, n);
    // A card its notation draws selected with a selected element, an association class's with its
    // qualifier, draws its ring without the handles the gestures would not take (AR-803).
    let with = !selected && element.is_some_and(|e| drawn_selected_with(d, e));
    // The card the element's notation describes, when it describes one.
    let mut card = element.and_then(|e| d.notations.of_element(store, e)?.card_on(store, e, d.diagram, d.grid.row_lines()));
    let mut rect = rect;
    if let Some(id) = id {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.node.{id}"), "node", rect);
    }
    // A row typed in place: its place is kept blank under the field, and a new one's card grows to
    // hold it while it is typed.
    if let (Some(c), Some((of, compartment, row))) = (card.as_mut(), d.draft)
        && element == Some(of)
    {
        with_draft(c, compartment, row);
        if row.is_none() {
            rect.max.y = rect.max.y.max(rect.top() + card_height(c) * z);
        }
    }
    if let Some(id) = id {
        cards.push((id, d.grid.fills(n).then_some(rect)));
    }
    // Clipped to the card as drawn, so a draft's growing keeps the rows it moved down in sight.
    let inner = paint.with_clip_rect(rect.intersect(paint.clip_rect()));
    // The card as the kinds are handed it, to draw it themselves or what goes over it.
    let handed = match (element, card.as_ref()) {
        (Some(element), Some(card)) => Some(CardDrawn { node: n, element, card, rect, selected: selected || with }),
        _ => None,
    };
    // A card a kind draws itself takes the place of the canvas's own figure for it: the diagram's
    // own kind is asked first, then every other the shell knows, so the kind that draws the
    // element draws it whatever diagram shows it.
    let drawn_by = handed.as_ref().and_then(|c| d.kinds_asked().find(|k| k.draw_card(paint, d, c, registry, ui)));
    if let (Some(kind), Some(id)) = (drawn_by, id) {
        d.kind_cards.borrow_mut().push((id, kind.kind()));
    }
    let by_kind = drawn_by.is_some();
    match element {
        _ if by_kind => {}
        Some(_) if let Some(card) = card.as_ref() => {
            // A tinted card takes the palette's tint; any other, the surface, the border and the
            // muted eyebrow.
            let (p, border) = card_palette(p, store, n, card.elsewhere, card.tone != Tone::Tinted, z);
            paint_card(paint, &p, border, card, rect, z, key_status, renaming);
        }
        Some(e) => {
            let look = look_of(store, n, node::STYLE);
            let border = look.width.map_or(1.0, |w| (w * z).max(1.0));
            paint.rect_filled(rect, 6.0 * z, look.fill.unwrap_or(p.surface));
            paint.rect_stroke(rect, 6.0 * z, Stroke::new(border, look.stroke.unwrap_or(p.border)), StrokeKind::Inside);
            let name = archforge_core::name_of(store, e);
            ux::text(
                &inner,
                rect.min + vec2(CARD_INSET, 12.0) * z,
                &name,
                types::UI.scaled(z),
                look.text.unwrap_or_else(|| look.fill.map_or(p.text, |f| ink_for(f).text)),
                Some((rect.width() - 2.0 * CARD_INSET * z).max(0.0)),
            );
        }
        None => {
            // A note: its own text on the amber tint, or in its own look.
            let look = look_of(store, n, node::STYLE);
            let border = look.width.map_or(1.0, |w| (w * z).max(1.0));
            paint.rect_filled(rect, 4.0 * z, look.fill.unwrap_or(p.amber_tint));
            paint.rect_stroke(rect, 4.0 * z, Stroke::new(border, look.stroke.unwrap_or(p.amber)), StrokeKind::Inside);
            if !renaming {
                let ink = look.text.unwrap_or_else(|| look.fill.map_or(p.text, |f| ink_for(f).text));
                let text = string(store, n, node::TEXT);
                let g = ux::galley_rows(&inner, &text, types::UI.scaled(z), ink, Some((rect.width() - 24.0 * z).max(0.0)), 8);
                inner.galley(rect.min + vec2(12.0, 10.0) * z, g, ink.into());
            }
        }
    }
    if selected || with {
        selection_ring(paint, p, rect, d.looking_only || with);
    }
    // What the kinds draw over the card and its ring, each kind asked in turn.
    if let Some(c) = handed.as_ref() {
        for k in d.kinds_asked() {
            k.card_extras(paint, d, c, registry, ui);
        }
    }
    let e = element.filter(|e| d.problems.contains_key(e))?;
    Some((rect.right_top() + vec2(-2.0, 2.0), id?, store.uuid(e).ok()?, e, false))
}

/// A card as its notation describes it, at `rect` and zoom `z`, in its card palette `p` with a
/// border `border` wide ([`card_palette`]): its fill and its outline, dashed for an element of
/// another scope; from [`DETAIL_ZOOM`] its eyebrow, its title and braces (none while `renaming`, its
/// field over them), the line between the header and its rows ([`draw_rows`]), which a card of no
/// compartment goes without, and its title alone below it.
/// The authored canvas and the temporary scene of Effective contents draw their cards through it.
pub(crate) fn paint_card(
    paint: &egui::Painter,
    p: &Palette,
    border: f32,
    card: &archforge_diagram::figure::Card,
    rect: Rect,
    z: f32,
    key_status: bool,
    renaming: bool,
) {
    // Clipped to the card as drawn.
    let inner = paint.with_clip_rect(rect.intersect(paint.clip_rect()));
    paint.rect_filled(rect, 6.0 * z, p.card);
    if card.elsewhere {
        dashed_rect(paint, rect, Stroke::new(border, p.card_edge), 4.0 * z, 3.0 * z);
    } else {
        paint.rect_stroke(rect, 6.0 * z, Stroke::new(border, p.card_edge), StrokeKind::Inside);
    }
    if z < DETAIL_ZOOM {
        name_from_afar(&inner, &card.title, rect, z, p);
        return;
    }
    let room = (rect.width() - 2.0 * CARD_INSET * z).max(0.0);
    let eyebrow = eyebrow_case(&say(&card.eyebrow));
    ux::text(&inner, rect.min + vec2(CARD_INSET, 12.0) * z, &eyebrow, types::EYEBROW.scaled(z), p.card_ink, Some(room));
    if !renaming {
        // Braces after the name (`{final}`) in the smaller keyword style, on its baseline; the name
        // gives up room so they always show.
        let braces = card.braces.as_deref().map(|b| ux::galley(&inner, b, types::SMALL.scaled(z), p.text_secondary, None));
        let gap = 5.0 * z;
        let room = (room - braces.as_ref().map_or(0.0, |b| b.size().x + gap)).max(0.0);
        let line = title_line(&inner, &card.title, types::SECTION.scaled(z), p, card.slanted, room);
        let at = line.paint(&inner, rect.min + vec2(CARD_INSET, 30.0) * z);
        if let Some(b) = braces {
            inner.galley(pos2(at.right() + gap, at.top() + 9.0 * z), b, p.text_secondary.into());
        }
    }
    let line_y = rect.top() + CARD_HEADER * z;
    if !card.compartments.is_empty() && line_y < rect.bottom() {
        inner.rect_filled(Rect::from_min_size(pos2(rect.left(), line_y), vec2(rect.width(), 1.0)), 0.0, p.card_line);
    }
    draw_rows(&inner, p, card, rect, z, key_status, Some(room));
}

/// How far over a result card's top, or its package tab's, its origin is written, in diagram units
/// (FigCraft E2).
pub(crate) const ORIGIN_ABOVE: f32 = 30.0;

/// Draws a temporary scene at `view` (399-C1, 399-C2), as the canvas keeps it (`drawn`,
/// [`crate::effective_view::Flowed`]): the result Effective contents show, which no store holds, so
/// no node's look applies. Its lines go under its cards, each in view drawn as an authored line is
/// along its route ([`result_route`]), through the same painting: its qualifier
/// boxes against its cards, which its ends move out to, its marks and its ends' words, its name at
/// its middle as an authored line's name label sits by default, and its keywords above it. Each card
/// is drawn as an authored card is, in their order, with where its result comes from written over
/// it. A tabbed card is a package's, a nested scope never opened here: its name in its body under
/// the short empty tab of a package shown by its name alone, as an authored package without its
/// preview is. The result `selected` there is drawn as an authored selection is, but for the
/// handles: nothing in the scene moves or resizes.
pub(crate) fn draw_result(
    paint: &egui::Painter,
    p: &Palette,
    view: &View,
    drawn: &crate::effective_view::Flowed,
    selected: Option<&Key>,
    key_status: bool,
) {
    let (z, cards) = (view.zoom, &drawn.cards);
    for (l, route) in drawn.lines.iter().zip(&drawn.routes) {
        let Some(route) = route else { continue };
        // Its ends' words reach past its bounds.
        if !view.rect(&route.bounds).expand(60.0 * z).intersects(paint.clip_rect()) {
            continue;
        }
        let mut points: Vec<Pos2> = route.points.iter().map(|&(x, y)| view.to_screen(x, y)).collect();
        if points.iter().any(|q| !q.is_finite()) {
            continue;
        }
        let stroke = line_stroke(p, &l.line, Look::default(), selected == Some(&l.key), false, key_status, z);
        // A line from a card to itself has no qualifier box, as an authored one has none.
        let nodes = l.ends.map(|at| cards.get(at).filter(|_| l.ends[0] != l.ends[1]).map(|c| view.rect(&c.place)));
        let (boxes, _) = archforge_shell_api::canvas::qualifier_boxes(paint, p, &l.line, nodes, &mut points, stroke.color, z);
        paint_route(paint, &l.line, &points, stroke, z);
        paint.extend(boxes);
        paint_ends(paint, p, &l.line, &points, stroke, z);
        paint_end_words(paint, p, &l.line, &points, z, |_, _, _| None);
        let name = l.name.as_deref().filter(|_| l.line.styled).map(|name| line_label(paint, p, &points, name, 0.5, Vec2::ZERO, z));
        if let Some(keyword) = l.line.keyword.as_deref() {
            archforge_shell_api::canvas::line_keyword(paint, p, keyword, &points, name, z);
        }
    }
    for c in cards {
        let (card, rect, drawn) = (&c.card, view.rect(&c.place), view.rect(&result_drawn(c)));
        if !rect.is_finite()
            || rect.width() <= 0.0
            || rect.height() <= 0.0
            || !drawn.with_min_y(drawn.top() - ORIGIN_ABOVE * z).intersects(paint.clip_rect())
        {
            continue;
        }
        let (look, border) = look_palette(p, Look::default(), card.elsewhere, card.tone != Tone::Tinted, z);
        if card.tone == Tone::Tabbed {
            let (mut tab, _, _) = package_tab(paint, rect, &card.title.text(), z, look.text);
            tab.set_width((PACKAGE_TAB_EMPTY * z).min(tab.width()));
            package_frame(paint, &look, rect, tab, z, border, look.card_edge, card.elsewhere);
            name_from_afar(&paint.with_clip_rect(rect.intersect(paint.clip_rect())), &card.title, rect, z, &look);
        } else {
            paint_card(paint, &look, border, card, rect, z, key_status, false);
        }
        if let Some((at, origin)) = origin_written(paint, view, c, look.text) {
            paint.galley(at, origin, look.text.into());
        }
        if selected == Some(&c.key) {
            selection_ring(paint, p, drawn, true);
        }
    }
}

/// Where a scene's card is drawn, in diagram units: its place, with a package's tab over its top.
pub(crate) fn result_drawn(c: &ResultCard) -> archforge_diagram::Rect {
    let tab = if c.card.tone == Tone::Tabbed { f64::from(PACKAGE_TAB_HEIGHT) } else { 0.0 };
    archforge_diagram::Rect::new(c.place.x, c.place.y - tab, c.place.width, c.place.height + tab)
}

/// The words over a scene's card `c` that say where its result comes from: where they are written
/// on the screen at `view`, and their layout by `paint` in `colour` (FigCraft E2), `ORIGIN_ABOVE`
/// over the card's top, its tab's included, on one line no wider than the card; none for no origin.
fn origin_written(paint: &egui::Painter, view: &View, c: &ResultCard, colour: ux::Colour) -> Option<(Pos2, std::sync::Arc<egui::Galley>)> {
    let origin = c.origin.as_ref()?;
    let (drawn, z) = (view.rect(&result_drawn(c)), view.zoom);
    Some((pos2(drawn.left(), drawn.top() - ORIGIN_ABOVE * z), ux::galley(paint, origin, types::SMALL.scaled(z), colour, Some(drawn.width()))))
}

/// The route of a scene's line `l` between the `cards` at its ends, in diagram units: straight from
/// border to border, as an authored line goes by default, or a loop out of its card's right side
/// and back for a line from a card to itself; none for an end with no card.
pub(crate) fn result_route(cards: &[ResultCard], l: &ResultLine) -> Option<Vec<(f64, f64)>> {
    let (from, to) = (&cards.get(l.ends[0])?.place, &cards.get(l.ends[1])?.place);
    let route = if l.ends[0] == l.ends[1] {
        archforge_diagram::grid::self_loop(from)
    } else {
        archforge_diagram::route(archforge_diagram::Way::Straight, from, to, (0.5, 0.5), &[], &[])
    };
    (route.len() >= 2).then_some(route)
}

/// The card of a scene's `cards` drawn on top at the diagram point (`x`, `y`), its package tab
/// included.
pub(crate) fn result_card_at(cards: &[ResultCard], (x, y): (f64, f64)) -> Option<&ResultCard> {
    cards.iter().rev().find(|c| result_drawn(c).contains(x, y))
}

/// What of a scene, as the canvas keeps it (`drawn`), lies at the screen point `at`, drawn at
/// `view` by `paint` in `p`, as a press on the authored canvas finds a node or a line
/// ([`Grid::hit`]): the card drawn on top there, its package tab and the words written over it
/// included, else the nearest line within reach.
pub(crate) fn result_at(paint: &egui::Painter, p: &Palette, view: &View, drawn: &crate::effective_view::Flowed, at: Pos2) -> Option<Key> {
    let (x, y) = view.to_canvas(at);
    let origin_at = |c: &ResultCard| origin_written(paint, view, c, p.text).is_some_and(|(min, g)| Rect::from_min_size(min, g.size()).contains(at));
    if let Some(c) = drawn.cards.iter().rev().find(|c| result_drawn(c).contains(x, y) || origin_at(c)) {
        return Some(c.key.clone());
    }
    let off = |route: &crate::effective_view::Route| {
        let near =
            route.points.windows(2).filter_map(|s| if let [a, b] = s { Some(archforge_diagram::grid::distance(*a, *b, (x, y))) } else { None });
        Some(near.fold(f64::INFINITY, f64::min)).filter(|d| *d <= archforge_diagram::grid::EDGE_TOLERANCE)
    };
    let lines = drawn.lines.iter().zip(&drawn.routes);
    lines.filter_map(|(l, route)| Some((off(route.as_ref()?)?, l))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, l)| l.key.clone())
}

/// The radius of the ⊕ at an owner's end of a nesting line, in diagram units (AR-132).
const CONTAINMENT_RADIUS: f32 = 7.0;

/// The lines that tie each nested classifier's card to its owner's card where the diagram shows
/// both (AR-132): solid in the muted ink, the accent while either is selected, ending in ⊕ at the
/// owner. Worked out from the model each frame, never stored; overlapping cards draw none.
fn draw_nesting_lines(paint: &egui::Painter, d: &Drawing<'_>) {
    let (p, store, z) = (d.p, d.store, d.view.zoom);
    let mut node_of: std::collections::HashMap<Obj, Obj> = std::collections::HashMap::new();
    for (n, _) in d.boxes() {
        if let Some(e) = element_of(store, n, node::ELEMENT) {
            node_of.entry(e).or_insert(n);
        }
    }
    for (n, _) in d.boxes() {
        let Some(e) = element_of(store, n, node::ELEMENT) else { continue };
        let Some(notation) = d.notations.of_element(store, e) else { continue };
        let Some(owner) = notation.nested_in(store, e) else { continue };
        let Some(on) = node_of.get(&owner).copied() else { continue };
        let others: Vec<Rect> = d.boxes().filter(|(b, _)| *b != on && *b != n).map(|(b, _)| d.node_rect(b)).collect();
        let Some((points, centre)) = nesting_route(d.node_rect(on), d.node_rect(n), CONTAINMENT_RADIUS * z, &others) else { continue };
        let selected = [n, e, on, owner].iter().any(|o| d.selection.contains(o));
        let ink = if selected { p.accent } else { p.text_secondary };
        let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), ink);
        paint.add(egui::Shape::line(points, stroke));
        let r = CONTAINMENT_RADIUS * z;
        paint.circle(centre, r, p.surface, stroke);
        let arm = r * 0.62;
        paint.line_segment([centre - vec2(arm, 0.0), centre + vec2(arm, 0.0)], stroke);
        paint.line_segment([centre - vec2(0.0, arm), centre + vec2(0.0, arm)], stroke);
    }
}

/// Where the text of `row` starts, in units from its card's left: at the inset, or past the room its
/// [`Lead`] keeps for a mark.
fn text_start(row: &archforge_diagram::figure::Row) -> f32 {
    match row.lead {
        Lead::Flush => CARD_INSET,
        Lead::Mark(_) | Lead::Room => CARD_TEXT,
    }
}

/// A card's compartments under its header: a row a pitch apart, half a pitch and a dividing line
/// between compartments. When a row does not fit the card's height, the rows from the last place
/// that fits are said in one muted row there, whichever compartment they are in, or at the card's
/// foot or beside its eyebrow when no row's place fits, so a card made short never looks empty.
fn draw_rows(inner: &egui::Painter, p: &Palette, card: &archforge_diagram::figure::Card, rect: Rect, z: f32, key_status: bool, room: Option<f32>) {
    let slots: Vec<(f32, Slot<'_>)> = slots(card).into_iter().map(|(top, slot, _)| (top, slot)).collect();
    // A row fits when it ends within the card, a unit of slack for rounding.
    let height = rect.height() / z;
    let fits = |top: f32| top + CARD_ROW <= height + 1.0;
    // Where the rows stop: the first that does not fit, and the place before it the rest is said in.
    // Rows the notation left out count as not fitting: the last place that fits says them.
    let first = slots.iter().position(|(top, s)| matches!(s, Slot::Row(_)) && !fits(*top)).or((card.hidden > 0).then_some(slots.len()));
    let cue = first.and_then(|f| slots.iter().take(f).rposition(|(top, s)| !matches!(s, Slot::Line) && fits(*top)));
    // Without such a place (not even a row fits under the header) only what is above the first is drawn.
    let end = cue.or(first).unwrap_or(slots.len());
    let labels: Vec<&str> = card.compartments.iter().flatten().filter_map(|row| row.text.get(..row.value_at?)).collect();
    let mut shown = 0;
    for (top, slot) in slots.iter().take(end) {
        let y = rect.top() + top * z;
        match slot {
            Slot::Line if y < rect.bottom() => {
                inner.rect_filled(Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 1.0)), 0.0, p.card_line);
            }
            Slot::Row(row) => {
                if key_status && let Lead::Mark(b) = row.lead {
                    ux::text(inner, pos2(rect.left() + CARD_INSET * z, y + z), b, types::CAPTION.scaled(z), p.card_ink, None);
                }
                let text_x = rect.left() + text_start(row) * z;
                let room_x = (rect.right() - CARD_INSET * z - text_x - if row.linked { LINK_ROOM * z } else { 0.0 }).max(0.0);
                // An abstract operation slanted, a static member underlined, a value kept in sight.
                let marks = ux::Marks { slanted: row.slanted, underlined: row.underlined, value_at: row.value_at, beside: &labels };
                let drawn = ux::text_marked(inner, pos2(text_x, y), &row.text, types::UI.scaled(z), p.text, Some(room_x), marks);
                if row.linked {
                    ux::icon(inner, pos2(drawn.right() + 6.0 * z, y + 6.0 * z), &icons::LINK, 12.0 * z, p.text_secondary);
                }
                shown += 1;
            }
            _ => {}
        }
    }
    if first.is_none() {
        return;
    }
    let total: usize = card.compartments.iter().map(Vec::len).sum::<usize>() + card.hidden;
    let text = trn(card.more.0, card.more.1, total.saturating_sub(shown) as u64);
    // In the last place that fits; with none, a row's height above the card's foot while that is
    // still under the header; on a card shorter still, at the right of its eyebrow's line.
    let place = cue.and_then(|i| slots.get(i)).map(|(top, _)| *top).or(Some(height - CARD_ROW).filter(|top| *top >= CARD_HEADER - 4.0));
    // It starts where the row whose place it takes would, so it lines up with those above it.
    let start = match cue.or(first).and_then(|i| slots.get(i)) {
        Some((_, Slot::Row(row))) => text_start(row),
        _ => CARD_TEXT,
    };
    match place {
        Some(top) => {
            ux::text(inner, pos2(rect.left() + start * z, rect.top() + top * z), &text, types::UI.scaled(z), p.text_muted, room);
        }
        None => {
            let style = types::CAPTION.scaled(z);
            let width = ux::galley(inner, &text, style, p.text_muted, room).size().x;
            let x = (rect.right() - CARD_INSET * z - width).max(rect.left() + CARD_INSET * z);
            ux::text(inner, pos2(x, rect.top() + 11.0 * z), &text, style, p.text_muted, room);
        }
    }
}

/// Whether `element` draws selected with a selected element, as the latter's notation answers
/// ([`archforge_diagram::ProjectView::drawn_selected_with`]).
fn drawn_selected_with(d: &Drawing<'_>, element: Obj) -> bool {
    d.selection.iter().any(|o| d.notations.drawn_selected_with(d.store, *o) == Some(element))
}

/// The accent ring of a selected node and its four corner handles, none while only `looking`: a
/// read-only view, or a card drawn selected with another element.
fn selection_ring(paint: &egui::Painter, p: &Palette, rect: Rect, looking: bool) {
    let ring = rect.expand(4.0);
    paint.rect_stroke(ring, 4.0, Stroke::new(1.5, p.accent), StrokeKind::Inside);
    if looking {
        return;
    }
    for corner in [ring.left_top(), ring.right_top(), ring.left_bottom(), ring.right_bottom()] {
        let h = Rect::from_center_size(corner, Vec2::splat(6.0));
        paint.rect_filled(h, 1.0, p.surface);
        paint.rect_stroke(h, 1.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    }
}

/// One edge: the line between its nodes' borders through its waypoints, as its element's notation
/// describes it (its ends' marks and texts, its roles, its dashes, its status), and its labels.
/// Gives the point and element of a problem badge to draw, when the line shows one.
fn draw_edge(
    paint: &egui::Painter,
    d: &Drawing<'_>,
    e: Obj,
    registry: &mut widgets::Registry,
    ui: &egui::Ui,
) -> Option<(Pos2, Uuid, Uuid, Obj, bool)> {
    let (p, store, view, selection) = (d.p, d.store, d.view, d.selection);
    let z = view.zoom;
    let Some(element) = element_of(store, e, edge::ELEMENT) else {
        draw_link(paint, d, e, registry, ui);
        return None;
    };
    let notation = d.notations.of_element(store, element);
    let line = notation.and_then(|nt| nt.line_on(store, element, d.diagram, d.grid.row_lines())).unwrap_or_default();
    let mut points = edge_points(d, e)?;
    let n = points.len();
    // A selected element marks the line its notation draws selected with it, as a selected member
    // marks its card, and a line draws selected with what a click on it selects.
    let selected = selection.contains(&e)
        || selection.contains(&element)
        || drawn_selected_with(d, element)
        || selection.contains(&d.notations.selects_as(store, element));
    // A line starts where the diagram's kind says, when not at its source node's border.
    if let Some(kind) = d.kind
        && let Some(source) = element_of(store, e, edge::SOURCE)
        && let (Some(tip), Some(next)) = (points.first().copied(), points.get(1).copied())
        && let Some(on) = kind.line_start(d, source, tip, next)
    {
        points[0] = on;
    }
    let hovered = d.hovered == Some(e);
    let stroke = line_stroke(p, &line, look_of(store, e, edge::STYLE), selected, hovered, d.key_status, z);
    // The kinds move the line's ends off its nodes where they draw something there, each asked in
    // turn, and give what goes over the line there, painted right after it.
    let ends = LineEnds { line: e, element, figure: &line, stroke };
    let mut over = Vec::new();
    for k in d.kinds_asked() {
        over.extend(k.line_ends(paint, d, &ends, &mut points, registry, ui));
    }
    // The line under the pointer: a soft halo under it.
    if hovered {
        halo(paint, &points, stroke, p);
    }
    paint_route(paint, &line, &points, stroke, z);
    for shape in over {
        paint.add(shape);
    }
    let shown = LineDrawn { line: e, element, points: &points, selected, figure: &line };
    // What the diagram's kind draws with the line beyond its figure.
    let named = d.kind.and_then(|k| k.line_extras(paint, d, &shown, registry, ui));
    // Where the line's name sits, when it shows one, for what the kinds draw by it.
    let mut name_at: Option<Rect> = named;
    paint_ends(paint, p, &line, &points, stroke, z);
    let mut badge = None;
    if line.badge
        && d.problems.contains_key(&element)
        && let (Ok(id), Ok(edge_id)) = (store.uuid(element), store.uuid(e))
    {
        // Over the line's middle, or under it when its keywords are written over it (400-10b).
        let side = if line.keyword.is_some() { 14.0 } else { -14.0 };
        badge = Some((along(&points, 0.5) + vec2(0.0, side * z.max(0.5)), edge_id, id, element, line.resolvable));
    }
    let edge_id = store.uuid(e).ok();
    if let Some(id) = edge_id {
        let bounds = Rect::from_points(&points).expand(6.0);
        widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}"), "edge", bounds);
    }
    // The ends' texts where a drag under way has them, or where the user put them, each written
    // down for the next frame's press.
    let placed = |i: u8, end: &archforge_diagram::figure::End, at: Pos2| {
        let dragged = d.end_drag.filter(|(id, k, _)| Some(*id) == edge_id && *k == i).map(|(_, _, centre)| centre);
        let own = || refs(store, e, edge::LABEL).into_iter().find(|l| string(store, *l, label::KIND) == end.slot);
        dragged.or_else(|| own().map(|l| at + vec2(real(store, l, label::DX) as f32, real(store, l, label::DY) as f32) * z))
    };
    for (end, rect, anchor) in paint_end_words(paint, p, &line, &points, z, placed) {
        if let Some(edge) = edge_id {
            d.ends.borrow_mut().push(EndText { edge, end, rect: rect.expand(3.0), anchor });
        }
    }
    if let Some(title) = &line.title
        && let Some(at) = archforge_shell_api::canvas::line_title(paint, d, e, &points, title)
    {
        name_at = Some(at);
        if let Some(id) = edge_id {
            widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}.title"), "label", at);
        }
    }
    if line.styled {
        for l in refs(store, e, edge::LABEL) {
            let kind = string(store, l, label::KIND);
            // The ends' texts draw above, with the ends.
            if line.ends.iter().any(|end| !end.slot.is_empty() && end.slot == kind) {
                continue;
            }
            let text = notation.map(|nt| nt.slot_text(store, element, &kind)).unwrap_or_default();
            if text.is_empty() {
                continue;
            }
            let t = match store.get(l, label::AT) {
                Ok(Value::Enum(i)) => match LabelPlace::from_index(i) {
                    Some(LabelPlace::Source) => 0.0,
                    Some(LabelPlace::Target) => 1.0,
                    _ => 0.5,
                },
                _ => 0.5,
            };
            let moved = vec2(real(store, l, label::DX) as f32, real(store, l, label::DY) as f32) * z;
            let at = line_label(paint, p, &points, &text, t, moved, z);
            if kind == "name" {
                name_at = Some(at);
            }
        }
        if selected {
            // A square at each end, but where the end's round handle moved past its mark: the
            // handle marks that end, and a square at the tip would sit on the mark.
            let moved = end_handles_at(&points, [line.ends[0].mark, line.ends[1].mark], z);
            for (q, _) in [(points[0], moved[0]), (points[n - 1], moved[1])].into_iter().filter(|(_, at)| at.is_none()) {
                let h = Rect::from_center_size(q, Vec2::splat(6.0));
                paint.rect_filled(h, 1.0, p.surface);
                paint.rect_stroke(h, 1.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
            }
        }
    }
    // What the kinds draw over the line's labels, by its name, each asked in turn.
    for k in d.kinds_asked() {
        k.line_caption(paint, d, &shown, name_at, registry, ui);
    }
    badge
}

/// The stroke `line` is drawn with at zoom `z`, in its own `look`: a relationship's says its
/// status while the marks are on (`key_status`), green when complete and orange when not, else its
/// own colour, always in its own width; any other is thin in the muted ink. Selected, or under the
/// pointer, it turns to the accent.
fn line_stroke(p: &Palette, line: &archforge_diagram::figure::Line, look: Look, selected: bool, hovered: bool, key_status: bool, z: f32) -> Stroke {
    if !line.styled {
        return Stroke::new((1.3 * z).clamp(1.0, 3.0), if selected || hovered { p.accent } else { p.text_secondary });
    }
    let own = look.stroke.unwrap_or(p.text_secondary);
    let ink = match (selected, key_status, line.status) {
        (true, _, _) => p.accent,
        (false, false, _) | (false, true, None) => own,
        (false, true, Some(true)) => p.green,
        (false, true, Some(false)) => p.warning,
    };
    let width = look.width.map_or((1.5 * z).clamp(1.0, 3.0), |w| (w * z).clamp(1.0, 6.0));
    Stroke::new(width, if hovered && !selected { p.accent } else { ink })
}

/// `line` along `points`, on screen from its source to its target, in `stroke` at zoom `z`: solid
/// or dashed as it says, stopped short of an end whose mark it sits back from. The authored canvas
/// ([`draw_edge`]) and the temporary scene of Effective contents ([`draw_result`]) draw their lines
/// through it, [`paint_ends`] and [`paint_end_words`].
fn paint_route(paint: &egui::Painter, line: &archforge_diagram::figure::Line, points: &[Pos2], stroke: Stroke, z: f32) {
    let n = points.len();
    let mut drawn = points.to_vec();
    if line.ends[0].mark.set_back() > 0.0 {
        drawn[0] = mark_shape(line.ends[0].mark, points[0], points[1], z).1;
    }
    if line.ends[1].mark.set_back() > 0.0 {
        drawn[n - 1] = mark_shape(line.ends[1].mark, points[n - 1], points[n - 2], z).1;
    }
    self::line(paint, &drawn, stroke, !line.dashed, z);
}

/// The ends of `line` along `points`: each end's mark, the note beside its target's triangle (the
/// facts of a figure the line belongs to) and the crow's foot of an end that has one.
fn paint_ends(paint: &egui::Painter, p: &Palette, line: &archforge_diagram::figure::Line, points: &[Pos2], stroke: Stroke, z: f32) {
    let n = points.len();
    let sides = [(&line.ends[0], points[0], points[1]), (&line.ends[1], points[n - 1], points[n - 2])];
    for (end, tip, back) in sides {
        let (dir, base, _, _) = mark_shape(end.mark, tip, back, z);
        line_mark(paint, end.mark, tip, back, stroke, z, p.canvas);
        if end.mark == EndMark::Triangle
            && let Some(note) = line.note.as_ref().filter(|_| std::ptr::eq(end, &line.ends[1]))
        {
            let text = note.iter().map(say).collect::<Vec<_>>().join(" · ");
            let gal = ux::galley(paint, &text, types::SMALL.scaled(z), p.text_secondary, None);
            paint.galley(base + vec2(10.0 * z, -gal.size().y / 2.0) - dir * 14.0 * z, gal, p.text_secondary.into());
        }
    }
    for (end, tip, back) in sides {
        end_glyph(paint, p, tip, back, end.mark, stroke, z, false);
    }
}

/// The texts at the two ends of `line` along `points`: each where `placed` puts its centre, given
/// its end, the end's description and tip, else beside the line near its end, two left there
/// keeping clear of each other; then the roles near their ends, above a level line and left of an
/// upright one, so neither sits on the line or its mark. Gives each end text drawn: its end, its
/// box and its end's tip.
fn paint_end_words(
    paint: &egui::Painter,
    p: &Palette,
    line: &archforge_diagram::figure::Line,
    points: &[Pos2],
    z: f32,
    placed: impl Fn(u8, &archforge_diagram::figure::End, Pos2) -> Option<Pos2>,
) -> Vec<(u8, Rect, Pos2)> {
    let n = points.len();
    let sides = [(&line.ends[0], points[0], points[1]), (&line.ends[1], points[n - 1], points[n - 2])];
    let galleys = sides.map(|(end, _, _)| end.text.as_deref().map(|t| ux::galley(paint, t, types::SMALL.scaled(z), p.text_secondary, None)));
    let own = [placed(0, sides[0].0, sides[0].1), placed(1, sides[1].0, sides[1].1)];
    let pair = match (&galleys[0], &galleys[1], own) {
        (Some(a), Some(b), [None, None]) => {
            Some(beside_pair([(sides[0].1, sides[0].2, a.size(), sides[0].0.mark), (sides[1].1, sides[1].2, b.size(), sides[1].0.mark)], z))
        }
        _ => None,
    };
    let mut drawn = Vec::new();
    for (i, (((end, at, towards), g), own)) in sides.into_iter().zip(galleys).zip(own).enumerate() {
        let Some(g) = g else { continue };
        let centre = own.unwrap_or_else(|| pair.map_or_else(|| beside(at, towards, g.size(), z, end.mark), |c| c[i]));
        let rect = Rect::from_center_size(centre, g.size());
        paint.galley(rect.min, g, p.text_secondary.into());
        drawn.push((i as u8, rect, at));
    }
    for (end, at, towards) in sides {
        let Some(text) = end.role.as_deref() else { continue };
        if text.is_empty() || (towards - at).length() <= f32::EPSILON {
            continue;
        }
        let dir = (towards - at).normalized();
        let g = ux::galley(paint, text, types::SMALL.scaled(z), p.text_secondary, None);
        let near = at + dir * 44.0 * z;
        let at = if dir.y.abs() > dir.x.abs() {
            near - vec2(g.size().x + 8.0 * z, g.size().y / 2.0)
        } else {
            near - vec2(g.size().x / 2.0, g.size().y + 8.0 * z)
        };
        paint.galley(at, g, p.text_secondary.into());
    }
    drawn
}

/// Writes a line's label `text` at `t` along `points`, its route on screen, `moved` from there as
/// the user put it, at zoom `z`: one at the middle (½) above a level stretch of the line and right
/// of an upright one, one at an end under it. Gives where it is. The authored canvas
/// ([`draw_edge`]) writes each label of a line through it, and the temporary scene of Effective
/// contents ([`draw_result`]) its line's name.
fn line_label(paint: &egui::Painter, p: &Palette, points: &[Pos2], text: &str, t: f32, moved: Vec2, z: f32) -> Rect {
    let g = ux::galley(paint, text, types::SMALL.scaled(z), p.text_secondary, None);
    let rect = label_place(points, g.size(), t, z).translate(moved);
    paint.galley(rect.min, g, p.text_secondary.into());
    rect
}

fn label_place(points: &[Pos2], size: Vec2, t: f32, z: f32) -> Rect {
    let upright = {
        let d = along(points, 0.51) - along(points, 0.49);
        d.y.abs() > d.x.abs()
    };
    let offset = match (t == 0.5, upright) {
        (true, true) => vec2(8.0 * z, -size.y / 2.0),
        (true, false) => vec2(-size.x / 2.0, -size.y - 6.0 * z),
        (false, _) => vec2(-size.x / 2.0, 6.0 * z),
    };
    Rect::from_min_size(along(points, t) + offset, size)
}

/// A soft band under a line's whole route, so the line under the pointer stands out.
fn halo(paint: &egui::Painter, points: &[Pos2], stroke: Stroke, p: &Palette) {
    let band = Stroke::new(stroke.width + 6.0, p.accent.gamma_multiply(0.18));
    paint.add(egui::Shape::line(points.to_vec(), band));
}

/// A note link (owner decision): dashed and straight, from the note's edge to the
/// edge of the card it points at, of the figure drawn without one or its name, or to the middle of the
/// line, where the grid holds it for a press ([`archforge_diagram::grid::note_link`]).
fn draw_link(paint: &egui::Painter, d: &Drawing<'_>, e: Obj, registry: &mut widgets::Registry, ui: &egui::Ui) {
    let (p, store, z) = (d.p, d.store, d.view.zoom);
    let (Some(source), Some(target)) = (element_of(store, e, edge::SOURCE), element_of(store, e, edge::TARGET)) else { return };
    let on_screen = |(x, y): (f64, f64)| d.view.to_screen(x, y);
    let (from, to) = if store.class_of(target).ok() == Some(archforge_diagram::EDGE) {
        let Some(line) = edge_points(d, target) else { return };
        let middle = along(&line, 0.5);
        (on_screen(d.outline(source).exit(d.view.to_canvas(middle))), middle)
    } else {
        archforge_diagram::grid::note_link(&d.outline(source), &d.outline(target)).map(on_screen).into()
    };
    if !from.is_finite() || !to.is_finite() {
        return;
    }
    let selected = d.selection.contains(&e);
    let ink = if selected { p.accent } else { p.text_secondary };
    let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), ink);
    paint.extend(egui::Shape::dashed_line(&[from, to], stroke, 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
    // Where it meets a line, a dot says it points at the line.
    if store.class_of(target).ok() == Some(archforge_diagram::EDGE) {
        paint.circle_filled(to, 2.5 * z.max(0.6), ink);
    }
    if selected {
        for q in [from, to] {
            let h = Rect::from_center_size(q, Vec2::splat(6.0));
            paint.rect_filled(h, 1.0, p.surface);
            paint.rect_stroke(h, 1.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
    }
    if let Ok(id) = store.uuid(e) {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}"), "edge", Rect::from_two_pos(from, to).expand(6.0));
    }
}

/// The minimap: the whole diagram small, the viewport over it, and the zoom control. Its nodes and
/// `bounds` are read from `grid`, the index the frame drew from, measuring no node again (AR-946).
fn minimap(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, (bounds, grid): (Option<Rect>, Option<&Grid>), view: &View) {
    let paint = ui.painter().clone();
    let m = Rect::from_min_size(pos2(r.right() - MINIMAP_GAP.x - MINIMAP.x, r.bottom() - MINIMAP_GAP.y - MINIMAP.y), MINIMAP);
    if m.left() < r.left() || m.top() < r.top() {
        return;
    }
    ux::shadow(&paint, m, 8.0, p.shadow);
    paint.rect_filled(m, 8.0, p.surface);
    paint.rect_stroke(m, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    widgets::record_visible(ui, &mut shell.registry, "workspace.minimap", "panel", m);
    let title = tr("Minimap");
    ux::text(&paint, m.min + vec2(12.0, 11.0), &title.to_uppercase(), types::EYEBROW, p.text_secondary, Some(120.0));
    let hide = Rect::from_min_size(pos2(m.right() - 12.0 - 28.0, m.top() + 3.0), vec2(28.0, 26.0));
    paint.rect_filled(hide, 7.0, p.page);
    ux::icon_in(&paint, Rect::from_center_size(hide.center(), vec2(6.0, 1.0)), &icons::MINUS, p.text_secondary);
    if control(shell, ui, "workspace.minimap.toggle", "button", hide, true).on_hover_text(tr("Hide minimap")).clicked() {
        shell.canvas.minimap_open = false;
    }
    // The overview: the nodes and the viewport, scaled into the box.
    let bx = Rect::from_min_size(m.min + vec2(8.0, 34.0), vec2(MINIMAP.x - 16.0, 88.0));
    paint.rect_filled(bx, 6.0, p.page);
    let viewport = Rect::from_min_max(pos2_of(view.to_canvas(r.min)), pos2_of(view.to_canvas(r.max)));
    let shown = match bounds {
        Some(b) => b.union(viewport),
        None => viewport,
    };
    let inner = bx.shrink(6.0);
    let scale = (inner.width() / shown.width().max(1.0)).min(inner.height() / shown.height().max(1.0));
    let map = |q: Pos2| inner.min + (q - shown.min) * scale + (inner.size() - shown.size() * scale) / 2.0;
    let boxed = paint.with_clip_rect(bx);
    for (_, b) in grid.into_iter().flat_map(Grid::nodes) {
        let nr = Rect::from_min_size(pos2(b.x as f32, b.y as f32), vec2(b.width as f32, b.height as f32));
        if !nr.is_finite() {
            continue;
        }
        let small = Rect::from_min_max(map(nr.min), map(nr.max));
        boxed.rect_filled(Rect::from_min_size(small.min, small.size().max(Vec2::splat(2.0))), 1.0, p.accent);
    }
    if bounds.is_none() {
        let g = ux::galley(&paint, &tr("Empty diagram"), types::SMALL, p.text_muted, Some(inner.width()));
        boxed.galley(bx.center() - g.size() / 2.0, g, p.text_muted.into());
    }
    let vp = Rect::from_min_max(map(viewport.min), map(viewport.max));
    boxed.rect_stroke(vp, 2.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    // Dragging the viewport moves the view; a press elsewhere in the box centres the view there
    // first and goes on from there. The box keeps its scale while the drag lasts.
    widgets::record_visible(ui, &mut shell.registry, "workspace.minimap.view", "map", bx);
    let resp = ui.interact(bx, widgets::egui_id("workspace.minimap.view"), Sense::click_and_drag()).accessible_name(title);
    let usable = scale > 0.0 && scale.is_finite();
    let press = ui.input(|i| i.pointer.press_origin());
    if usable
        && (resp.drag_started() || resp.clicked())
        && let Some(at) = press.or(resp.interact_pointer_pos())
    {
        let grab = if vp.contains(at) { at - vp.center() } else { Vec2::ZERO };
        let origin = inner.min + (inner.size() - shown.size() * scale) / 2.0;
        shell.canvas.minimap_drag = Some(MinimapDrag { shown, scale, origin, grab });
    }
    if let Some(d) = shell.canvas.minimap_drag
        && (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let target = d.shown.min + (pos - d.grab - d.origin) / d.scale;
        let pan = r.size() / 2.0 - target.to_vec2() * shell.canvas.zoom;
        if pan.is_finite() {
            shell.canvas.pan = pan;
        }
    }
    if resp.drag_stopped() || resp.clicked() || !(resp.dragged() || resp.is_pointer_button_down_on()) {
        shell.canvas.minimap_drag = None;
    }
    if shell.canvas.minimap_drag.is_some() && resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    } else if resp.hover_pos().is_some_and(|q| vp.contains(q)) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    } else if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // The footer: Whole diagram, then − 100 % +.
    let label = tr("Whole diagram");
    let fit_text = ux::text(&paint, m.min + vec2(12.0, 134.0), &label, types::SMALL, p.text_secondary, Some(90.0));
    if control(shell, ui, "workspace.minimap.fit", "button", fit_text.expand(4.0), true).accessible_name(label).clicked() {
        fit_whole(&mut shell.canvas, r.size(), bounds, grid.into_iter().flat_map(grid_cards));
    }
    let plus = Rect::from_center_size(pos2(m.right() - 20.0, m.top() + 142.0), Vec2::splat(20.0));
    let minus = Rect::from_center_size(pos2(m.right() - 76.0, m.top() + 142.0), Vec2::splat(20.0));
    ux::icon(&paint, plus.center() - Vec2::splat(5.0), &icons::PLUS, 10.0, p.text_secondary);
    ux::icon_in(&paint, Rect::from_center_size(minus.center(), vec2(8.0, 1.0)), &icons::MINUS, p.text_secondary);
    let percent = fmt(&tr("{n} %"), &[("n", &format!("{}", (shell.canvas.zoom * 100.0).round() as i32))]);
    let g = ux::galley(&paint, &percent, types::SMALL, p.text, None);
    paint.galley(pos2(m.right() - 48.0 - g.size().x / 2.0, m.top() + 142.0 - g.size().y / 2.0), g, p.text.into());
    let centre = r.size() / 2.0;
    if control(shell, ui, "workspace.zoom.in", "button", plus, true).on_hover_text(tr("Zoom in")).clicked() {
        zoom_by(&mut shell.canvas, ZOOM_STEP, centre);
    }
    if control(shell, ui, "workspace.zoom.out", "button", minus, true).on_hover_text(tr("Zoom out")).clicked() {
        zoom_by(&mut shell.canvas, 1.0 / ZOOM_STEP, centre);
    }
}

fn pos2_of((x, y): (f64, f64)) -> Pos2 {
    pos2(x as f32, y as f32)
}

/// The shared tools of the toolbar: automation id, icon, hover text. Select and Pan come first, a
/// diagram kind's own tools after them, then Note and Link note.
const TOOLS: [(&str, &ux::Icon, &str); 4] = [
    ("select", &icons::TOOL_SELECT, "Select"),
    ("pan", &icons::TOOL_PAN, "Pan"),
    ("note", &icons::TOOL_NOTE, "Note"),
    ("link", &icons::TOOL_LINK_NOTE, "Link note"),
];

/// Where the toolbar's parts sit, from its left, for the tools of the open diagram's kind and type:
/// Select and Pan, a divider, the type's tools (each with a chevron followed by it, a wide one twice
/// as wide) and More where the type leaves some of the kind's out, Note and, where a diagram of the
/// kind has something to link one to ([`crate::model_menu::offered`]), Link note, a divider,
/// the view group (the status marks where the kind has them, and the grid), a divider and Arrange.
struct Layout {
    /// The type's tools, each with its x; More's x where it shows, with the rows it opens by
    /// section; and the x after them, where Note goes.
    kind_tools: Vec<(&'static archforge_shell_api::kinds::KindTool, f32)>,
    more: Option<(f32, Vec<Vec<&'static crate::kinds::ModelRow>>)>,
    note: f32,
    link: Option<f32>,
    /// The view group's x and its toggles, each with its hover text.
    group: f32,
    toggles: Vec<(&'static str, String)>,
    arrange: f32,
    width: f32,
}

/// The toolbar's layout for the tools of the open diagram's kind and type: where each sits and how
/// wide the bar is.
fn layout(shell: &Shell) -> Layout {
    let kind = crate::kinds::active_kind(shell);
    let ty = crate::kinds::active_type(shell);
    let mut x = 86.0;
    let mut kind_tools = Vec::new();
    for t in kind.map(|k| k.tools_for(ty)).unwrap_or(&[]) {
        kind_tools.push((t, x));
        x += match (t.chevron.is_some(), t.wide) {
            (true, true) => 82.0,
            (true, false) => 50.0,
            (false, _) => 34.0,
        };
    }
    let more = kind.map(|k| archforge_shell_api::kinds::more_rows(k, ty)).filter(|rows| !rows.is_empty()).map(|rows| (x, rows));
    if more.is_some() {
        x += MORE_TOOLS_WIDTH + 2.0;
    }
    let mut toggles = Vec::new();
    if let Some(hint) = kind.and_then(|k| k.status_marks()) {
        toggles.push(("key-status", hint));
    }
    toggles.push(("grid", tr("Grid")));
    let link = crate::model_menu::offered(shell, Tool::Link).then_some(x + 34.0);
    let group = link.unwrap_or(x) + 45.0;
    let arrange = group + 2.0 + 34.0 * toggles.len() as f32 + 6.0 + 8.0;
    Layout { kind_tools, more, note: x, link, group, toggles, arrange, width: arrange + 32.0 + 7.0 }
}

/// Whether the minimap is drawn open: when the user has it open and the canvas has room for it
/// beside the toolbar; otherwise its button stands in, so the tools are never hidden. Effective
/// contents show neither.
fn minimap_shown(shell: &Shell, r: Rect) -> bool {
    shell.canvas.minimap_open && minimap_room(shell, r) && !shell.canvas.inspecting_effective()
}

/// Whether the canvas `r` has room for the minimap, open or folded: wide enough beside the toolbar
/// and tall enough for its box above the margin.
pub(crate) fn minimap_room(shell: &Shell, r: Rect) -> bool {
    let wide = r.width() >= 16.0 + layout(shell).width + 16.0 + MINIMAP.x + MINIMAP_GAP.x;
    wide && r.height() >= MINIMAP.y + MINIMAP_GAP.y
}

/// The minimap's box on the canvas `r` while it shows, for what must keep clear of it (the
/// toast with Undo).
pub(crate) fn minimap_box(shell: &Shell, r: Rect) -> Option<Rect> {
    let m = Rect::from_min_size(pos2(r.right() - MINIMAP_GAP.x - MINIMAP.x, r.bottom() - MINIMAP_GAP.y - MINIMAP.y), MINIMAP);
    (minimap_shown(shell, r) && m.left() >= r.left() && m.top() >= r.top()).then_some(m)
}

/// Arms `tool`, picked in the toolbar or the Model menu, and gives the canvas the keys as a press
/// on the canvas does (`editing::pointer`), Models' with them, so Escape puts the tool down at once.
/// A pick in a kind's popover keeps them: its chevron, the only way the popover opens, armed the
/// tool first.
pub(crate) fn arm(shell: &mut Shell, tool: Tool) {
    shell.canvas.tool = tool;
    shell.canvas.focused = true;
    shell.explorer.focused = false;
}

/// What [`State::popover`](archforge_shell_api::canvas::State::popover) holds while the toolbar's
/// More shows the parts the canvas has no room for (AR-907).
const MORE: &str = "toolbar.more";

/// What [`State::popover`](archforge_shell_api::canvas::State::popover) holds while the toolbar's
/// More tools shows the rows of the kind's tools the diagram's type leaves off the bar (AR-961).
pub const MORE_TOOLS: &str = "toolbar.more-tools";

/// How wide the More tools button is: its mark, as wide as a tool, and its chevron.
const MORE_TOOLS_WIDTH: f32 = 46.0;

/// The control id of the More tools button.
const MORE_TOOLS_BUTTON: &str = "workspace.tools.more-tools";

/// The control id of `row` in More tools.
fn more_tools_row(row: &crate::kinds::ModelRow) -> String {
    format!("{MORE_TOOLS_BUTTON}.{}", row.key)
}

/// The start of the id More tools keeps its scroll by, among the menus'
/// (`panels::State::menu_scroll`), followed by the type it opened on.
const MORE_TOOLS_SCROLL: &str = "workspace.tools.more-tools";

/// The floating toolbar at the canvas's bottom centre: Select and Pan, the open diagram kind's
/// tools for its type with More tools where the type leaves some out (AR-961), Note, Link note where
/// there can be something to link one to (AR-991), the status marks and grid toggles, and Arrange
/// diagram; those that change the model are off while a version or Effective contents show. On a
/// canvas too narrow for all of them between its margins, the bar ends after the kind's tools in
/// More, which opens the rest in a bar of their own above its end, as they sit on the whole bar; a
/// pick there, a press elsewhere or Escape closes it (AR-907).
pub(crate) fn toolbar(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect) {
    let kind = crate::kinds::active_kind(shell);
    let read_only = shell.looking_only() || shell.canvas.inspecting_effective();
    // A tool of another kind, from the diagram shown before, hands back to Select.
    if let Tool::Place(key) | Tool::Connect(key) = shell.canvas.tool
        && !kind.is_some_and(|k| k.tools().iter().any(|t| t.key == key))
    {
        shell.canvas.tool = Tool::Select;
        shell.canvas.popover = None;
    }
    // So does Link note where the diagram shown now has nothing to link a note to.
    if !crate::model_menu::offered(shell, shell.canvas.tool) {
        shell.canvas.tool = Tool::Select;
    }
    // A popover of a chevron the bar no longer shows, from the diagram shown before or its type
    // before, closes: hidden, it would still hold the keys its menu takes.
    let ty = crate::kinds::active_type(shell);
    if let Some(open) = shell.canvas.popover
        && open != MORE
        && open != MORE_TOOLS
        && !kind.is_some_and(|k| k.tools_for(ty).iter().any(|t| t.chevron.is_some_and(|(key, _)| key == open)))
    {
        shell.canvas.popover = None;
        shell.canvas.menu_focus = None;
    }
    let at = layout(shell);
    if shell.canvas.popover == Some(MORE_TOOLS) && at.more.is_none() {
        shell.canvas.popover = None;
    }
    let fits = 16.0 + at.width + 16.0 <= r.width();
    if fits && shell.canvas.popover == Some(MORE) {
        shell.canvas.popover = None;
    }
    // Ended in More, the bar has it where Note goes.
    let size = vec2(if fits { at.width } else { at.note + 32.0 + 7.0 }, TOOLBAR_HEIGHT);
    let paint = ui.painter().with_clip_rect(r);
    // Centred under the canvas; moved left of the minimap, or of its button; never hidden. Ended in
    // More it is centred alone: neither the minimap nor its button shows beside it.
    let minimap_left = if minimap_shown(shell, r) { r.right() - MINIMAP_GAP.x - MINIMAP.x } else { r.right() - MINIMAP_GAP.x - 28.0 };
    let centred = r.center().x - size.x / 2.0;
    let x = if fits { centred.min(minimap_left - 16.0 - size.x).max(r.left() + 16.0) } else { centred };
    let t = Rect::from_min_size(pos2(x, r.bottom() - TOOLBAR_GAP - size.y), size);
    if t.top() < r.top() {
        return;
    }
    let pill = |t: Rect| {
        ux::shadow(&paint, t, 12.0, p.shadow);
        paint.rect_filled(t, 12.0, p.surface);
        paint.rect_stroke(t, 12.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    };
    pill(t);
    // More, where the bar ends in it, and the bar it opens above the bar's end.
    let more = (!fits).then(|| Rect::from_min_size(pos2(t.left() + at.note, t.top() + 9.0), Vec2::splat(32.0)));
    let rest = more.filter(|_| shell.canvas.popover == Some(MORE)).map(|_| {
        let width = at.width - at.note + 7.0;
        Rect::from_min_size(pos2(t.right() - width, t.top() - 8.0 - TOOLBAR_HEIGHT), vec2(width, TOOLBAR_HEIGHT))
    });
    if let Some(rest) = rest {
        pill(rest);
    }
    // The left of the whole bar that Note and what follows it are placed from: this bar's, or,
    // while More is open, where it would be for them to sit in More's bar; none while it is closed.
    let tail = if fits { Some(t.min) } else { rest.map(|rest| rest.min - vec2(at.note - 7.0, 0.0)) };
    let button = |o: Pos2, x: f32| Rect::from_min_size(pos2(o.x + x, o.y + 9.0), Vec2::splat(32.0));
    let divider = |o: Pos2, x: f32| Rect::from_min_size(pos2(o.x + x, o.y + 15.0), vec2(1.0, 20.0));
    // Whether one of the parts More shows was picked, which closes it.
    let mut picked = false;
    // The shared tools.
    let places = [(Some(t.min), Some(7.0)), (Some(t.min), Some(41.0)), (tail, Some(at.note)), (tail, at.link)];
    for ((key, icon, hint), (o, x)) in TOOLS.iter().zip(places) {
        let (Some(o), Some(x)) = (o, x) else { continue };
        let b = button(o, x);
        let tool = match *key {
            "select" => Tool::Select,
            "pan" => Tool::Pan,
            "note" => Tool::Note,
            _ => Tool::Link,
        };
        let active = shell.canvas.tool == tool;
        if active {
            paint.rect_filled(b, 8.0, p.accent_tint);
        }
        let looks = matches!(tool, Tool::Select | Tool::Pan) || !read_only;
        ux::icon_in(
            &paint,
            b,
            icon,
            if active {
                p.accent
            } else if looks {
                p.text_secondary
            } else {
                p.text_muted
            },
        );
        let resp = control(shell, ui, &format!("workspace.tools.{key}"), "button", b, looks).on_hover_text(tr(hint));
        widgets::say_on(&resp, active);
        if widgets::name_control(resp, &tr(hint), (!looks).then(|| off_words(shell)).as_deref()).clicked() {
            arm(shell, tool);
            picked |= matches!(tool, Tool::Note | Tool::Link);
        }
    }
    // The kind's own tools; a wide one is twice as wide, so what it draws reads.
    let mut chevrons = Vec::new();
    for (tool, x) in at.kind_tools.iter().copied() {
        let b = if tool.wide { Rect::from_min_size(pos2(t.left() + x, t.top() + 9.0), vec2(64.0, 32.0)) } else { button(t.min, x) };
        let shown = tool.also.iter().find(|t| t.arms() == shell.canvas.tool).unwrap_or(tool);
        let picked = shown.arms();
        let active = shell.canvas.tool == picked;
        if active {
            paint.rect_filled(b, 8.0, p.accent_tint);
        }
        let ink = if active {
            p.accent
        } else if read_only {
            p.text_muted
        } else {
            p.text_secondary
        };
        if !kind.is_some_and(|k| k.tool_face(&shell.cx_ref(), &paint, p, shown.key, b, ink, active)) {
            ux::icon_in(&paint, b, shown.icon, ink);
        }
        let hint = kind.and_then(|k| k.tool_hint(&shell.cx_ref(), shown.key)).unwrap_or_else(|| tr(shown.hint));
        // Its name for assistive technology is its tooltip: what it makes now, and which way.
        let live = !read_only;
        let resp = control(shell, ui, &format!("workspace.tools.{}", tool.key), "button", b, live).on_hover_text(hint.as_str());
        widgets::say_on(&resp, active);
        if widgets::name_control(resp, &hint, read_only.then(|| off_words(shell)).as_deref()).clicked() {
            arm(shell, picked);
        }
        if let Some(chevron) = tool.chevron {
            let at = t.left() + x + b.width() + 2.0;
            chevrons.push((chevron, picked, Rect::from_min_size(pos2(at, t.top() + 9.0), vec2(14.0, 32.0))));
        }
    }
    // More tools, where the type leaves some of its kind's tools off the bar: a menu of them above
    // it, as their tools' chevrons open theirs; in the accent while it is open or one is armed.
    let more_tools = at.more.as_ref().map(|(x, rows)| (Rect::from_min_size(pos2(t.left() + x, t.top() + 9.0), vec2(MORE_TOOLS_WIDTH, 32.0)), rows));
    if let Some((b, _)) = more_tools {
        let open = shell.canvas.popover == Some(MORE_TOOLS);
        let armed =
            matches!(shell.canvas.tool, Tool::Place(_) | Tool::Connect(_)) && !at.kind_tools.iter().any(|(tool, _)| tool.reaches(shell.canvas.tool));
        if armed {
            paint.rect_filled(b, 8.0, p.accent_tint);
        }
        let ink = if open || armed {
            p.accent
        } else if read_only {
            p.text_muted
        } else {
            p.text_secondary
        };
        // Three round dots, the mark for more, then the chevron of a menu.
        for dx in [-6.0, 0.0, 6.0] {
            paint.circle_filled(pos2(b.left() + 16.0 + dx, b.center().y), 1.75, ink);
        }
        ux::icon_in(&paint, Rect::from_min_size(pos2(b.right() - 14.0, b.top()), vec2(14.0, 32.0)), &icons::CHEVRON_SMALL, ink);
        let hint = tr("More tools");
        let resp = control(shell, ui, MORE_TOOLS_BUTTON, "button", b, !read_only).on_hover_text(hint.as_str());
        let resp = widgets::name_control(resp, &hint, read_only.then(|| off_words(shell)).as_deref());
        if resp.clicked() {
            shell.canvas.popover = if open { None } else { Some(MORE_TOOLS) };
            // Opening, the button lets the focus go, so the next Enter reaches the menu and does
            // not press the button again; opened from the keyboard, the menu gives its first row the
            // focus once the key that opened it is let go.
            if !open {
                resp.surrender_focus();
                let keys = ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
                ui.data_mut(|d| d.insert_temp(resp.id, keys));
            }
        }
    }
    paint.rect_filled(divider(t.min, 75.0), 0.0, p.border);
    if let Some(o) = tail {
        paint.rect_filled(divider(o, at.group - 11.0), 0.0, p.border);
    }
    // More, in the accent while it is open or a tool it shows is armed.
    if let Some(b) = more {
        let open = shell.canvas.popover == Some(MORE);
        let armed = matches!(shell.canvas.tool, Tool::Note | Tool::Link);
        if armed {
            paint.rect_filled(b, 8.0, p.accent_tint);
        }
        ux::icon_mid(&paint, b.center(), &icons::MORE, if open || armed { p.accent } else { p.text_secondary });
        if control(shell, ui, "workspace.tools.more", "button", b, true).on_hover_text(tr("More")).clicked() {
            shell.canvas.popover = if open { None } else { Some(MORE) };
            shell.canvas.menu_focus = None;
        }
    }
    // A tool's chevron opens the kind's popover for it; another chevron's closes.
    let mut open_at = None;
    for ((key, hint), picked, chevron) in chevrons {
        let open = shell.canvas.popover == Some(key);
        ux::icon_in(&paint, chevron, &icons::CHEVRON_SMALL, if open { p.accent } else { p.text_secondary });
        let live = !read_only;
        if control(shell, ui, &format!("workspace.tools.{key}"), "button", chevron, live).on_hover_text(tr(hint)).clicked() {
            shell.canvas.popover = if open { None } else { Some(key) };
            shell.canvas.menu_focus = None;
            if !open {
                arm(shell, picked);
            }
        }
        if shell.canvas.popover == Some(key) {
            open_at = Some((key, chevron));
        }
    }
    if let Some(o) = tail {
        // The view group: the status marks and the grid.
        let group = Rect::from_min_size(pos2(o.x + at.group, o.y + 7.0), vec2(2.0 + 34.0 * at.toggles.len() as f32, 36.0));
        paint.rect_filled(group, 8.0, p.page);
        for (i, (key, hint)) in at.toggles.iter().enumerate() {
            let b = button(o, at.group + 2.0 + 34.0 * i as f32);
            let on = if *key == "grid" { shell.canvas.grid } else { shell.canvas.key_status };
            if on {
                paint.rect_filled(b, 8.0, p.accent_tint);
            }
            let ink = if on { p.accent } else { p.text_secondary };
            if *key == "grid" {
                ux::icon_in(&paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), &icons::GRID, ink);
            } else {
                let box_ = Rect::from_center_size(b.center(), vec2(14.0, 12.0));
                ux::icon_in(&paint, box_, &icons::KEY_STATUS, ink);
                paint.circle_filled(box_.min + vec2(2.5, 2.5), 2.5, p.green);
                paint.circle_filled(box_.min + vec2(11.5, 9.5), 2.5, p.warning);
            }
            let resp = control(shell, ui, &format!("workspace.tools.{key}"), "toggle", b, true).on_hover_text(hint.as_str());
            crate::widgets::say_on(&resp, on);
            if resp.clicked() {
                match *key {
                    "grid" => shell.canvas.grid = !shell.canvas.grid,
                    _ => shell.canvas.key_status = !shell.canvas.key_status,
                }
                picked = true;
            }
        }
        // Arrange diagram: the boxes laid out along their lines, one undo step, then the whole
        // diagram shown.
        paint.rect_filled(divider(o, at.arrange - 8.0), 0.0, p.border);
        let arrange = button(o, at.arrange);
        let live = shell.canvas.active.is_some() && !read_only;
        let resp = control(shell, ui, "workspace.tools.arrange", "button", arrange, live).on_hover_text(tr("Arrange diagram"));
        if resp.hovered() && live {
            paint.rect_filled(arrange, 8.0, p.page);
        }
        ux::icon_in(
            &paint,
            Rect::from_center_size(arrange.center(), Vec2::splat(16.0)),
            &icons::ARRANGE_DIAGRAM,
            if live { p.text_secondary } else { p.text_muted },
        );
        picked |= resp.clicked();
        if resp.clicked()
            && let Some(d) = shell.canvas.active
            && let Some(session) = shell.session.as_mut()
        {
            match session.execute("diagram.arrange", &json!({ "diagram": d.to_string() })) {
                Ok(_) => shell.canvas.fit_pending = true,
                Err(e) => shell.canvas.notice = Some(crate::panels::refusal(shell.notation_uis, &e)),
            }
        }
    }
    // More's bar closes on a pick in it, a press outside it and More, or Escape. The press that
    // closed it only closes it for the canvas, which takes nothing from it, as a tool's menu of
    // kinds has it: a press on another tool of the bar still picks that tool.
    if let (Some(b), Some(rest)) = (more, rest) {
        let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|at| b.contains(at) || rest.contains(at)));
        if picked || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            shell.canvas.popover = None;
        }
        shell.canvas.dismissing |= outside;
    }
    if let (Some(kind), Some((key, chevron))) = (kind, open_at) {
        shell.cx(|cx| kind.popover(cx, ui, p, r, chevron, key));
    }
    if let (Some(kind), Some((b, rows))) = (kind, more_tools)
        && shell.canvas.popover == Some(MORE_TOOLS)
    {
        more_tools_menu(shell, ui, p, r, b, kind, rows);
    } else if shell.panels.menu_scroll.as_ref().is_some_and(|(of, _)| of.starts_with(MORE_TOOLS_SCROLL)) {
        // Closed, it opens again at its top.
        shell.panels.menu_scroll = None;
    }
    // Escape from a row of More tools, whichever key handler closed the menu, hands the keyboard's
    // focus back to its button; egui has let the row's focus go already, so the row is the one
    // that had it the frame before.
    if let Some((_, rows)) = more_tools
        && ui.input(|i| i.key_pressed(egui::Key::Escape))
        && ui.memory(|m| rows.iter().flatten().any(|row| m.had_focus_last_frame(archforge_shell_api::widgets::egui_id(&more_tools_row(row)))))
    {
        ui.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id(MORE_TOOLS_BUTTON)));
    }
}

/// The menu More tools opens above its button `anchor` on the canvas `r`: the rows of `kind`'s
/// Model menu that arm the tools the diagram's type leaves off the bar, by section with a hairline
/// between, each with what it makes as the kind draws it ([`DiagramKind::row_face`]) and its word.
/// Rows that do not fit between the canvas's top and the button go on in a column beside, as many
/// columns as fit across the canvas; past those the rows scroll with the wheel over the menu, so a
/// small canvas never puts one out of reach. The arrow keys move the keyboard's focus along the
/// rows, scrolling the one they reach into sight, and Enter presses the row that has it.
/// A pick arms its tool with its choice, as the Model menu's row does, and closes the menu; a press
/// elsewhere or Escape closes it, and the canvas takes nothing from that press.
///
/// [`DiagramKind::row_face`]: crate::kinds::DiagramKind::row_face
fn more_tools_menu(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    r: Rect,
    anchor: Rect,
    kind: &'static dyn crate::kinds::DiagramKind,
    rows: &[Vec<&'static crate::kinds::ModelRow>],
) {
    const ROW: f32 = 36.0;
    const SEPARATOR: f32 = 13.0;
    // Its scroll is kept under the type it opened on: another type's, the diagram retyped or
    // another opened while it was open, belongs to a list no longer shown, so it closes.
    let scroll = format!("{MORE_TOOLS_SCROLL}:{}", crate::kinds::active_type(shell).map_or("", |t| t.key));
    if shell.panels.menu_scroll.as_ref().is_some_and(|(of, _)| of.starts_with(MORE_TOOLS_SCROLL) && *of != scroll) {
        shell.canvas.popover = None;
        shell.panels.menu_scroll = None;
        return;
    }
    let paint = ui.painter().clone();
    let column = 248.0_f32.min(r.width() - 16.0).max(ROW);
    let columns = ((r.width() - 16.0) / column).floor().max(1.0) as usize;
    // Under the band of the path and Effective contents at the canvas's top, which it never covers.
    let ceiling = r.top() + 52.0;
    let room = (anchor.top() - 8.0 - ceiling - 40.0 - 12.0).max(ROW);
    // Each row's column and top in the list under the eyebrow, and each hairline's; a row that would
    // go past the room above the button starts the next column while one more fits across.
    let (mut at_column, mut top, mut tallest) = (0_usize, 0.0_f32, 0.0_f32);
    let (mut laid, mut hairlines) = (Vec::new(), Vec::new());
    for section in rows {
        for (j, row) in section.iter().enumerate() {
            let rule = j == 0 && top > 0.0;
            if top > 0.0 && top + if rule { SEPARATOR } else { 0.0 } + ROW > room && at_column + 1 < columns {
                (at_column, top) = (at_column + 1, 0.0);
            } else if rule {
                hairlines.push((at_column, top + SEPARATOR / 2.0 - 1.0));
                top += SEPARATOR;
            }
            laid.push((*row, at_column, top));
            top += ROW;
            tallest = tallest.max(top);
        }
    }
    let shown = tallest.min(room);
    let size = vec2(column * (at_column + 1) as f32, 40.0 + shown + 12.0);
    let x = (anchor.center().x - size.x / 2.0).clamp(r.left() + 8.0, (r.right() - size.x - 8.0).max(r.left() + 8.0));
    let y = (anchor.top() - 8.0 - size.y).max(ceiling);
    let m = Rect::from_min_size(pos2(x, y), size);
    let list = Rect::from_min_size(pos2(m.left(), m.top() + 40.0), vec2(size.x, shown));
    // The keys walk the rows by egui's keyboard focus, the one thing they keep: an arrow gives it
    // to the next or the previous row, down each column in turn, and Enter presses the row that has
    // it, as it presses any control. A row out of sight is no control, so it holds no focus and Enter
    // picks nothing hidden; focus moved elsewhere leaves no row behind.
    let row_id = more_tools_row;
    let focused = ui.memory(|m| m.focused());
    let at_focus = focused.and_then(|f| laid.iter().position(|(row, _, _)| archforge_shell_api::widgets::egui_id(&row_id(row)) == f));
    // The arrows are the menu's while the focus is on a row, on its button or nowhere; focus Tab
    // took to another control keeps them.
    let button = archforge_shell_api::widgets::egui_id(MORE_TOOLS_BUTTON);
    let owns = focused.is_none_or(|f| f == button) || at_focus.is_some();
    let (down, up) = if owns {
        ui.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)))
    } else {
        (false, false)
    };
    let last = laid.len().saturating_sub(1);
    // Opened from the keyboard, its first row takes the focus, a frame after the key that opened
    // it, which would press that row too.
    let first = ui.input(|i| !i.key_pressed(egui::Key::Enter) && !i.key_pressed(egui::Key::Space))
        && ui.data_mut(|d| d.remove_temp::<bool>(button)).unwrap_or(false);
    let reach = match (down, up) {
        (true, _) => Some(at_focus.map_or(0, |f| (f + 1).min(last))),
        (_, true) => Some(at_focus.map_or(0, |f| f.saturating_sub(1))),
        _ if first => Some(0),
        _ => None,
    };
    // The menu walks its rows itself: egui moves the focus by the arrows no further.
    if reach.is_some() {
        ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    }
    // Taller than its room, the list scrolls with the wheel over the menu, and keeps the row with
    // the focus wholly in sight, however it came there: the arrows, Tab, a smaller window. The
    // wheel is the pointer's way through the list, so it lets that row's focus go.
    let mut offset = shell.panels.menu_scroll.as_ref().filter(|(of, _)| *of == scroll).map_or(0.0, |(_, o)| *o);
    let wheel = if ui.input(|i| i.pointer.hover_pos().is_some_and(|at| m.contains(at))) { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
    let mut kept = reach.or(at_focus);
    let most = (tallest - shown).max(0.0);
    let wheeled = (offset - wheel).clamp(0.0, most);
    // Every bit of a wheel scrolls, however slow the gesture; one that moves nothing, the list all
    // in sight or at its end, keeps the row's focus.
    let moved = (wheeled - offset.clamp(0.0, most)).abs() > f32::EPSILON;
    offset = wheeled;
    if moved && let Some((row, _, _)) = at_focus.filter(|_| reach.is_none()).and_then(|f| laid.get(f)) {
        ui.memory_mut(|m| m.surrender_focus(archforge_shell_api::widgets::egui_id(&row_id(row))));
        kept = None;
    }
    if let Some((_, _, top)) = kept.and_then(|f| laid.get(f)) {
        if *top < offset {
            offset = *top;
        } else if top + ROW > offset + shown {
            offset = top + ROW - shown;
        }
    }
    let offset = offset.clamp(0.0, (tallest - shown).max(0.0));
    shell.panels.menu_scroll = Some((scroll, offset));
    ux::shadow(&paint, m, 10.0, p.shadow);
    paint.rect_filled(m, 10.0, p.surface);
    paint.rect_stroke(m, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::text(&paint, m.min + vec2(16.0, 14.0), &tr("More tools").to_uppercase(), types::EYEBROW, p.text_secondary, Some(size.x - 32.0));
    let paint = paint.with_clip_rect(list);
    for (c, y) in hairlines {
        let (left, y) = (list.left() + column * c as f32, list.top() + y - offset);
        paint.line_segment([pos2(left + 16.0, y), pos2(left + column - 16.0, y)], Stroke::new(1.0, p.border));
    }
    // Each row in sight, its place and its face, then its word in a column after the widest face.
    let placed: Vec<_> = laid
        .into_iter()
        .enumerate()
        .map(|(i, (row, c, top))| {
            let at = Rect::from_min_size(pos2(list.left() + column * c as f32 + 8.0, list.top() + top - offset), vec2(column - 16.0, ROW - 2.0));
            (i, row, at)
        })
        .filter(|(_, _, at)| list.intersects(*at))
        .collect();
    let mut face = 0.0_f32;
    let mut picked = None;
    for (i, row, at) in &placed {
        let word = (row.word)();
        let resp = control(shell, ui, &row_id(row), "menu-item", at.intersect(list), true).accessible_name(word.as_str());
        if reach == Some(*i) {
            resp.request_focus();
        }
        if resp.hovered() || resp.has_focus() || reach == Some(*i) {
            paint.rect_filled(*at, 6.0, p.page);
        }
        face = face.max(kind.row_face(&paint, p, row.key, at.left_center() + vec2(10.0, 0.0), p.text_secondary).unwrap_or(0.0));
        if resp.clicked() {
            picked = Some(*row);
        }
    }
    let words = 10.0 + face + if face > 0.0 { 14.0 } else { 0.0 };
    for (_, row, at) in &placed {
        ux::text_mid(&paint, at.left() + words, at.center().y, &(row.word)(), types::UI, p.text, Some(at.width() - words - 16.0));
    }
    if let Some(row) = picked {
        shell.panels.menu_scroll = None;
        crate::model_menu::pick(shell, Some(kind.kind()), row);
        return;
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos) || anchor.contains(pos)));
    if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        shell.canvas.popover = None;
        shell.panels.menu_scroll = None;
    }
    shell.canvas.dismissing |= outside;
}

/// The height a command grows a node to, [`archforge_diagram::figure::Card::height`], is the one the
/// canvas lays a card's places out by: the last place's top, a row and the foot, or the header for
/// a card with none, whether its compartments are empty, full or both (AR-241).
#[cfg(test)]
#[test]
fn a_cards_height_is_where_the_canvas_ends_its_last_place() {
    use archforge_diagram::figure::{Card, Row, Text};
    let row = || Row::plain("x".into());
    let card = |compartments: Vec<Vec<Row>>| Card {
        eyebrow: Text::said("Class"),
        title: archforge_diagram::figure::CardTitle::Named("C".into()),
        compartments,
        more: ("", ""),
        hidden: 0,
        elsewhere: false,
        tone: Tone::Plain,
        slanted: false,
        braces: None,
        template: Vec::new(),
        owner_path: Vec::new(),
    };
    for compartments in [vec![], vec![vec![]], vec![vec![row()]], vec![vec![], vec![]], vec![vec![row(), row()], vec![], vec![row(); 3]]] {
        let c = card(compartments);
        let laid = slots(&c).last().map_or(CARD_HEADER, |(top, _, _)| top + CARD_ROW + archforge_diagram::figure::CARD_FOOT);
        assert_eq!(card_height(&c), laid, "{:?}", c.compartments.iter().map(Vec::len).collect::<Vec<_>>());
    }
}

/// Every hover text of the toolbar's own tables, for the catalogue tests: a diagram kind's tools
/// say their own words, which the scan reads from each kind (`kinds::DiagramKind::tools`).
#[cfg(any(test, feature = "testing"))]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    TOOLS.iter().map(|(_, _, hint)| *hint).chain(["Grid", "Arrange diagram", "More tools"])
}
