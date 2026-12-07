//! Open editable source from Effective contents, and the way back (399-H, Decisions 22 and 23). A
//! source's button in Properties ([`crate::effective_sources`]) goes where the agreed rule says,
//! read as it is pressed ([`source_destination`]). The tab it is pressed on keeps showing the
//! result. The most recently active tab whose diagram shows the source is focused, back on its
//! authored diagram first when it shows Effective contents itself; otherwise the diagram opens in a
//! tab of its own. The source is selected there, the element or its member's row, and its card is
//! brought to the centre. With no diagram to go to, the source is selected in Models and
//! Properties and nothing is made for it. When only the tab's own diagram shows it, Leave Effective
//! contents is offered as well, which shows it there. Until 399-I's chooser, a source that several
//! diagrams show is shown in Models and Properties, and the canvas says why. A result read in
//! another revision than the window shows goes nowhere and updates first.
//!
//! A tab a source went to keeps the way back while the tab it came from shows Effective contents:
//! Return to Effective contents at the canvas's top right, named for that tab, and a sentence under
//! the path that says it is still open (FigCraft E7). That tab's own header is a way back too.
//! Either shows the result at the pan and zoom it was left with (`canvas::State::views`). Nothing
//! here makes an undo step or changes the revision: diagrams open and the source is selected by
//! `view.open-diagram` and `view.select`.

use archforge_diagram::NODE;
use archforge_mof::{Obj, Uuid};
use archforge_shell_api::effective::{Drawing, EffectiveView, Showing, Standing};
use archforge_shell_api::source_destination::{Destination, Origin, source_destination};
use egui::{Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

use crate::home::control;
use crate::i18n::{fmt, tr};
use crate::settings::{Look, button, focus_ring};
use crate::state::{Explorer, Panel};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

/// Return to Effective contents' id, the sentence's beside it, and Leave Effective contents' when
/// it is offered.
const RETURN: &str = "workspace.canvas.effective.return";
const RETAINED: &str = "workspace.canvas.effective.retained";
const LEAVE: &str = "workspace.canvas.effective.leave";
/// Return to Effective contents' side, as tall as the toggle beside it.
const SIDE: f32 = 30.0;
/// The widest the offer's words run, so it stays narrower than the band above it.
const OFFER_MAX: f32 = 440.0;

/// Opens the editable source `source` of the result selected on the active tab, which shows a
/// published scene: where the rule says, with that tab never a destination. A source removed since
/// was removed by a change since the result was read, so it goes nowhere.
pub(crate) fn open(shell: &mut Shell, source: Uuid) {
    shell.canvas.leave_offer = None;
    let Some(tab) = shell.canvas.active else { return };
    let Some(EffectiveView { showing: Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(scene), .. }, .. }, .. }) =
        shell.canvas.effective.get(&tab)
    else {
        return;
    };
    let at = std::sync::Arc::clone(scene).source_at(&shell.cx_ref(), source);
    // The notation compares where its result read the source with where the window is now.
    let origin = Origin { tab, read: at.current, shown: true };
    match source_destination(&origin, &shell.canvas.tabs_by_recency(), at.default, &at.appearances) {
        Destination::Focus(d) | Destination::Open(d) => {
            crate::canvas::open(shell, d);
            if shell.canvas.active != Some(d) {
                return;
            }
            if shell.canvas.inspecting_effective()
                && let Some(o) = crate::canvas::active_diagram(shell)
            {
                crate::effective_view::leave(shell, d, o);
            }
            show_on(shell, d, source);
            shell.canvas.returns.insert(d, tab);
        }
        // 399-I's chooser picks one of them; until then the source shows as with none.
        Destination::Choose(_) => reveal(shell, source, Some(tr("Several diagrams show this source, so it is shown in Models and Properties."))),
        Destination::Reveal { leave: false } => {
            reveal(shell, source, Some(tr("No diagram shows this source, so it is shown in Models and Properties.")))
        }
        Destination::Reveal { leave: true } => {
            reveal(shell, source, None);
            shell.canvas.leave_offer = Some((tab, source));
        }
        Destination::OtherRevision => {
            if let Some(EffectiveView { showing: Showing::Effective { request, .. }, .. }) = shell.canvas.effective.get_mut(&tab) {
                *request = None;
            }
            shell.canvas.notice =
                Some(tr("This result was worked out before the latest change. It is updating; open the source again once it shows."));
        }
    }
}

/// Selects `source` on the active tab, diagram `d`'s, and brings the card that shows it there to
/// the canvas's centre, as the search brings an element (none for a line).
fn show_on(shell: &mut Shell, d: Uuid, source: Uuid) {
    crate::editing::select(shell, vec![source]);
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let Some(o) = store.by_uuid(source) else { return };
    let nodes = match crate::notation_ui::of(shell.notation_uis, store, o).map_or(Some(o), |ui| ui.shown(store, o)) {
        Some(n) if store.class_of(n).ok() == Some(NODE) => vec![n],
        Some(card) => archforge_diagram::views_of(store, card).2,
        None => Vec::new(),
    };
    let on_d = |n: &Obj| store.is_alive(*n) && archforge_diagram::diagram_of(store, *n).and_then(|on| store.uuid(on).ok()) == Some(d);
    shell.canvas.centre_on = nodes.into_iter().find(on_d).and_then(|n| store.uuid(n).ok());
}

/// Shows `source` in Models and Properties with nothing made for it: selected, the rows above it in
/// Models open, both shown; the canvas says `why` no diagram did.
fn reveal(shell: &mut Shell, source: Uuid, why: Option<String>) {
    crate::editing::select(shell, vec![source]);
    shell.state.show_explorer(Explorer::Models);
    shell.state.show_panel(Panel::Properties);
    shell.canvas.notice = why;
}

/// The tab the active one was opened on from, by Open editable source, while it is open and still
/// shows Effective contents, with its diagram's name: where Return to Effective contents goes.
fn origin(shell: &Shell) -> Option<(Uuid, String)> {
    let from = *shell.canvas.returns.get(&shell.canvas.active?)?;
    let shows = shell.canvas.effective.get(&from).is_some_and(|v| matches!(v.showing, Showing::Effective { .. }));
    let store = shell.session.as_ref()?.doc();
    let name = crate::diagrams::diagram_name(store, store.by_uuid(from)?);
    (shows && shell.canvas.tabs.contains(&from)).then_some((from, name))
}

/// Return to Effective contents at the canvas `r`'s top right, left of `right` (the toggle's left
/// edge, the canvas's right without one), on a tab a source was opened on ([`origin`]): an icon,
/// named in its tooltip and for a screen reader by the tab it goes back to, which a press shows.
pub(crate) fn return_action(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, right: f32) {
    let Some((from, name)) = origin(shell) else { return };
    let gap = if right < r.right() { 8.0 } else { 16.0 };
    let b = Rect::from_min_size(pos2(right - gap - SIDE, r.top() + 14.0), Vec2::splat(SIDE));
    let words = fmt(&tr("Return to Effective contents · {diagram}"), &[("diagram", &name)]);
    let resp = control(shell, ui, RETURN, "button", b, true).accessible_name(&words).on_hover_text(&words);
    let paint = ui.painter().with_clip_rect(r);
    paint.rect_filled(b, 8.0, if resp.hovered() { p.accent_tint } else { p.surface });
    paint.rect_stroke(b, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_in(&paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), &icons::ARROW, p.text_secondary);
    focus_ring(&paint, p, b, 8.0, &resp);
    if resp.clicked() {
        crate::canvas::open(shell, from);
    }
}

/// Under the path at the canvas `r`'s top left, `below` its top, on a tab a source was opened on:
/// that the authored source is edited here while the tab it came from still shows Effective
/// contents (FigCraft E7). Gives the room it takes, with the gap under it.
pub(crate) fn retained(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) -> f32 {
    let Some((_, name)) = origin(shell) else { return 0.0 };
    let words = fmt(&tr("Editing the authored source. {diagram} remains open in Effective contents."), &[("diagram", &name)]);
    let at = r.min + vec2(16.0, below.max(0.0) + 12.0);
    let g = ux::galley_rows(ui.painter(), &words, types::SMALL, p.text_secondary, Some((r.width() - 32.0).max(0.0)), 3);
    let area = Rect::from_min_size(at, g.size());
    ui.painter().with_clip_rect(r).galley(at, g, p.text_secondary.into());
    widgets::record_visible(ui, &mut shell.registry, RETAINED, "text", area);
    12.0 + area.height()
}

/// Under the band of the active tab, `below` the canvas `r`'s top, while the tab shows its scene
/// published and the source revealed from it, which only its own diagram shows, is still all that
/// is selected: what happened, and Leave Effective contents, which takes the tab back to its
/// authored diagram with the source selected there. The offer goes once any of that changes. Gives
/// the room it takes, with the gap above it.
pub(crate) fn offer(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) -> f32 {
    let Some((tab, source)) = shell.canvas.leave_offer else { return 0.0 };
    let alone = shell.session.as_ref().is_some_and(|s| s.view().selection.iter().map(|o| s.doc().uuid(*o).ok()).eq([Some(source)]));
    let published = matches!(
        shell.canvas.effective.get(&tab).map(|v| &v.showing),
        Some(Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(_), .. }, .. })
    );
    if shell.canvas.active != Some(tab) || !alone || !published {
        shell.canvas.leave_offer = None;
        return 0.0;
    }
    let paint = ui.painter().with_clip_rect(r);
    let words = tr("Only this diagram shows this source, so it is shown in Models and Properties.");
    let room = (r.width() - 2.0 * 16.0 - 24.0).clamp(0.0, OFFER_MAX);
    let g = ux::galley_rows(&paint, &words, types::UI, p.text, Some(room), 3);
    let panel = Rect::from_min_size(r.min + vec2(16.0, below.max(0.0) + 10.0), vec2(g.size().x + 24.0, 12.0 + g.size().y + 10.0 + 28.0 + 12.0));
    ux::shadow(&paint, panel, 8.0, p.shadow);
    paint.rect_filled(panel, 8.0, p.surface);
    paint.rect_stroke(panel, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let said = Rect::from_min_size(panel.min + vec2(12.0, 12.0), g.size());
    paint.galley(said.min, g, p.text.into());
    widgets::announce(ui, &mut shell.registry, "workspace.canvas.effective.leave.said", said, &words);
    let at = pos2(said.left(), said.bottom() + 10.0);
    if button(shell, ui, p, LEAVE, at, &tr("Leave Effective contents"), Look::Secondary, true, None).1.clicked() {
        shell.canvas.leave_offer = None;
        if let Some(d) = crate::canvas::active_diagram(shell) {
            crate::effective_view::leave(shell, tab, d);
            show_on(shell, tab, source);
        }
    }
    panel.bottom() - r.top() - below.max(0.0)
}
