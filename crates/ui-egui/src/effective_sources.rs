//! What Properties shows while the active tab shows Effective contents (399-D, FigCraft E2): the
//! result selected there, read only, under its name and what it is, and its sources, each where it
//! comes from in words (Local, Imported, Merged), its path as the published result was resolved
//! with it, never as the live model has it now, beside Open editable source
//! ([`crate::effective_open`], 399-H), and what it contributes to the result, a row the result
//! leaves unsettled with what it alone gives it (399-E2). The notation answers all of it from the
//! published result ([`Arranged::inspect`]), a page of sources at a time, and Show more lists the
//! next page under them. With no result selected, Properties shows nothing of the authored diagram
//! to edit, only how to see a result's sources. Under either, while the result is not fully
//! verified, it lists each check that could not be evaluated, as the Problems section words it
//! (FigCraft E2). A source revealed from Models or an agent shows and edits as anywhere (399-B); one
//! revealed from Models takes a picked result's place, and a result picked takes its place back,
//! but one an agent selects never does (`crate::effective_view`).

use std::sync::Arc;

use archforge_mof::Uuid;
use archforge_shell_api::effective::{Arranged, Checks, Inspected, Inspection, Key, Showing, Source, Standing, Verification};
use archforge_shell_api::panels::PATH_SEP;
use egui::{Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

use crate::Shell;
use crate::home::control;
use crate::i18n::{fmt, tr};
use crate::panels::{FIELD, PAD, section};
use crate::settings::{Look, button, focus_ring};
use crate::ux::{self, Palette, icons, types};
use crate::widgets;

/// The automation id of the list of sources, and the stem of each source's.
const LIST: &str = "workspace.canvas.effective.sources";
const SOURCE: &str = "workspace.canvas.effective.source";
/// The automation id of the list of checks the result could not evaluate.
const UNRESOLVED: &str = "workspace.canvas.effective.unresolved";

/// What Properties shows in the selection's place while the active tab shows Effective contents.
pub(crate) enum Shown {
    /// The result selected on the tab `tab`, its sources listed to the end of the `pages`th page.
    Result { tab: Uuid, key: Key, pages: usize, inspection: Arc<Inspection> },
    /// No result: nothing of the authored diagram.
    Nothing,
}

/// What Properties shows in place of the selection's while the active tab shows Effective
/// contents and nothing is selected but the tab's own diagram; none otherwise, so the selection
/// shows as anywhere. Another result than the last, or one on another tab, lists its first page
/// from the top. The result is read from its scene only when the scene, the result, its pages or
/// the language changed since the last frame read it (`panels::State::inspected`).
pub(crate) fn shown(shell: &mut Shell) -> Option<Shown> {
    let side = side(shell);
    let Some(Some((tab, scene, key))) = side else {
        (shell.panels.sources, shell.panels.inspected, shell.source_rows) = (None, None, None);
        return side.map(|_| Shown::Nothing);
    };
    let pages = match &shell.panels.sources {
        Some((on, listed, pages)) if *on == tab && *listed == key => *pages,
        _ => {
            (shell.panels.sources, shell.panels.scroll) = (Some((tab, key.clone(), 1)), 0.0);
            1
        }
    };
    let language = &shell.state.language;
    let inspection = match &shell.panels.inspected {
        Some(read) if read.of(&scene, &key, pages, language) => read.inspection.clone(),
        _ => {
            let inspection = scene.inspect(&key, pages).map(Arc::new);
            let read =
                Inspected { scene: Arc::downgrade(&scene), key: key.clone(), pages, language: language.clone(), inspection: inspection.clone() };
            shell.panels.inspected = Some(read);
            inspection
        }
    };
    Some(inspection.map_or(Shown::Nothing, |inspection| Shown::Result { tab, key, pages, inspection }))
}

/// Whether Properties lists the sources of a result selected on the active tab: it is read only
/// even while a version shows.
pub(crate) fn lists(shell: &Shell) -> bool {
    matches!(side(shell), Some(Some(_)))
}

/// The active tab's side of Properties while it shows Effective contents and nothing but its own
/// diagram is selected: the tab, the scene published and the result selected in it, or none
/// selected, as while the tab updates, when nothing is; none while it shows the authored diagram or
/// something else is selected.
fn side(shell: &Shell) -> Option<Option<(Uuid, Arc<dyn Arranged>, Key)>> {
    let tab = shell.canvas.active?;
    let Some(Showing::Effective { reading, .. }) = shell.canvas.effective.get(&tab).map(|v| &v.showing) else { return None };
    let selected = || reading.scene().cloned().zip(reading.selected().cloned()).map(|(scene, key)| (tab, scene, key));
    (!crate::effective_view::selected_instead(shell, tab)).then(selected)
}

/// Draws the heading of what Properties shows at `y` in the panel `r`: the result's name and what
/// it is, or, with none selected, how to see a result's sources.
pub(crate) fn heading(ui: &egui::Ui, p: &Palette, r: Rect, y: f32, shown: &Shown) {
    let (paint, width) = (ui.painter(), (r.width() - 2.0 * PAD).max(0.0));
    match shown {
        Shown::Result { inspection, .. } => {
            ux::text(paint, r.min + vec2(PAD, y), &inspection.name, types::CARD_TITLE, p.text, Some(width));
            ux::text(paint, r.min + vec2(PAD, y + 26.0), &inspection.kind, types::CAPTION, p.text_secondary, Some(width));
        }
        Shown::Nothing => {
            let hint = ux::galley_rows(paint, &tr("Select a result to see its sources."), types::SMALL, p.text_secondary, Some(width), 3);
            paint.galley(r.min + vec2(PAD, y + 4.0), hint, p.text_secondary.into());
        }
    }
}

/// Draws what Properties shows under its heading, `shown`, from `y` in the panel `r`: the sources
/// of the result selected ([`sources`]), then the checks the result could not evaluate
/// ([`unresolved`]), which show with no result selected too.
pub(crate) fn body(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, shown: &Shown) {
    let below = match shown {
        Shown::Result { tab, key, pages, inspection } => sources(shell, ui, p, r, y, *tab, key, *pages, inspection),
        Shown::Nothing => y,
    };
    unresolved(shell, ui, p, r, below);
}

/// Draws the sources of the result `key` on the tab `tab`, listed to the end of its `pages`th page
/// as `inspection` holds them, from `y` in the panel `r`: the section with their count, then each
/// source, then Show more while a page follows, which lists it too. Gives where the next section
/// goes. Of the sources, it lays out only the rows in view, where [`Rows`] says they sit, and a row
/// past either edge, so that Tab and Shift+Tab reach it; the first and the last, which the keyboard
/// comes to from before and after the list; and the row holding the keyboard, which keeps it
/// however far the page keys scroll, with its neighbours (AR-910).
#[allow(clippy::too_many_arguments, reason = "the list is drawn at its place for its tab, result and pages")]
fn sources(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    r: Rect,
    y: f32,
    tab: Uuid,
    key: &Key,
    pages: usize,
    inspection: &Arc<Inspection>,
) -> f32 {
    let sources = &inspection.sources;
    let title = fmt(&tr("Sources · {n}"), &[("n", &sources.total.to_string())]);
    let top = section(shell, ui, p, r, y, &title, None).unwrap_or(y + 50.0);
    let rows = rows(shell, ui.painter(), p, (r.width() - 2.0 * PAD).max(0.0), inspection);
    let (n, clip) = (rows.spans.len(), ui.clip_rect());
    let shown = rows.spans.partition_point(|s| top + s.1 < clip.top())..rows.spans.partition_point(|s| top + s.0 <= clip.bottom());
    let held = ui.memory(|m| m.focused()).and_then(|id| rows.ids.get(&id).copied());
    let near = |at: std::ops::Range<usize>| at.start.saturating_sub(1)..(at.end + 1).min(n);
    let ends = [0, n.saturating_sub(1)].into_iter().filter(|_| n > 0);
    let mut drawn: Vec<usize> = near(shown).chain(held.map_or(0..0, |i| near(i..i + 1))).chain(ends).collect();
    drawn.sort_unstable();
    drawn.dedup();
    let mut opened = None;
    for i in drawn {
        let source = &sources.sources[i];
        opened = opened.or(row(shell, ui, p, r, top + rows.spans[i].0, source).then_some(source.id));
    }
    let below = rows.spans.last().map_or(top, |s| top + s.1);
    let list = Rect::from_min_max(pos2(r.left() + PAD, top), pos2(r.right() - PAD, below));
    widgets::record_visible(ui, &mut shell.registry, LIST, "panel", list);
    let more = pos2(r.left() + PAD, below + 24.0);
    let mut next = below + 24.0;
    if sources.more {
        let (area, resp) = button(shell, ui, p, &format!("{LIST}.more"), more, &tr("Show more"), Look::Secondary, true, None);
        if resp.clicked() {
            shell.panels.sources = Some((tab, key.clone(), pages + 1));
        }
        next = area.bottom() + 24.0;
    }
    if let Some(source) = opened {
        crate::effective_open::open(shell, source);
    }
    next
}

/// Draws, from `y` in the panel `r`, the checks the result the active tab published could not
/// evaluate, while it is not fully verified (FigCraft E2, design "Validation state and edit
/// contract"): the section with how many there are, then each as the notation words it, whole, and
/// how many more past those it words. A screen reader reads the list as one, named by its section.
/// Nothing for a result verified as far as its checks go, or one with known violations, which the
/// band says.
fn unresolved(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32) {
    let Some(tab) = shell.canvas.active else { return };
    let Some(Showing::Effective { reading: Standing::Published { verification, .. }, .. }) = shell.canvas.effective.get(&tab).map(|v| &v.showing)
    else {
        return;
    };
    let Verification { checks: Checks::NotFullyVerified { unresolved: n }, unresolved: said, .. } = verification else { return };
    let (n, said) = (*n, said.clone());
    let title = fmt(&tr("Unresolved checks · {n}"), &[("n", &n.to_string())]);
    let top = section(shell, ui, p, r, y, &title, None).unwrap_or(y + 50.0);
    let more = n.saturating_sub(u64::try_from(said.len()).unwrap_or(u64::MAX));
    let more = (more > 0).then(|| fmt(&tr("… and {n} more"), &[("n", &more.to_string())]));
    let paint = ui.painter();
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    let mut below = top;
    for (i, line) in said.iter().chain(&more).enumerate() {
        let g = ux::galley_rows(paint, line, types::SMALL, p.text, Some(width), usize::MAX);
        let at = pos2(left, below + if i == 0 { 0.0 } else { 8.0 });
        below = at.y + g.size().y;
        paint.galley(at, g, p.text.into());
    }
    let area = Rect::from_min_max(pos2(left, top), pos2(left + width, below));
    widgets::record_visible(ui, &mut shell.registry, UNRESOLVED, "panel", area);
    let list = ui.interact(area, widgets::egui_id(UNRESOLVED), Sense::hover());
    ui.ctx().accesskit_node_builder(list.id, |node| {
        node.set_role(egui::accesskit::Role::List);
        node.set_label(title);
        node.set_description(said.iter().chain(&more).map(String::as_str).collect::<Vec<_>>().join("\n"));
    });
}

/// Where the rows of the sources Properties lists sit ([`rows`]), each from its top to its foot,
/// from the top of the first, a row 44 points under the one before; and which row each row and
/// its Open editable source are, by their toolkit ids, so that the row holding the keyboard, or
/// given it by a screen reader, is laid out wherever it is. With what they were laid out for: the
/// sources read ([`Inspection`]), held weakly, by identity alone, and the width, fonts and scale
/// they were laid out at. A reading never changes; another page or language is another reading.
pub(crate) struct Rows {
    inspection: std::sync::Weak<Inspection>,
    width: f32,
    fonts: u64,
    scale: f32,
    spans: Vec<(f32, f32)>,
    ids: egui::IdMap<usize>,
}

/// Where the rows of the sources `inspection` lists sit at `width`, as `paint` lays them out
/// ([`Rows`]): laid out once for each reading, width, fonts and scale, and kept, so a frame with
/// none of them changed lays out no row it does not draw (AR-910).
fn rows(shell: &mut Shell, paint: &egui::Painter, p: &Palette, width: f32, inspection: &Arc<Inspection>) -> Arc<Rows> {
    let (fonts, scale) = (shell.fonts.drawn(), paint.ctx().pixels_per_point());
    let of = |k: &Rows| std::ptr::eq(k.inspection.as_ptr(), Arc::as_ptr(inspection)) && (k.width, k.fonts, k.scale) == (width, fonts, scale);
    if let Some(kept) = shell.source_rows.as_ref().filter(|k| of(k)) {
        return Arc::clone(kept);
    }
    let (mut spans, mut ids, mut below) = (Vec::new(), egui::IdMap::default(), 0.0);
    for (i, source) in inspection.sources.sources.iter().enumerate() {
        let top = if i == 0 { 0.0 } else { below + 44.0 };
        below = top + lay_out(paint, p, width, source).height;
        spans.push((top, below));
        let id = format!("{SOURCE}.{}", source.id);
        ids.extend([(widgets::egui_id(&id), i), (widgets::egui_id(&format!("{id}.open")), i)]);
    }
    let rows = Arc::new(Rows { inspection: Arc::downgrade(inspection), width, fonts, scale, spans, ids });
    shell.source_rows = Some(Arc::clone(&rows));
    rows
}

/// A source's row laid out at `width` by `paint` ([`row`]), each part where it goes from the row's
/// top: where it comes from, its path under it, the top of Open editable source beside the path's
/// first line, what it contributes under them, in turn, each in its colour, and the row's height.
struct Laid {
    origin: Arc<egui::Galley>,
    path: (f32, Arc<egui::Galley>),
    open: f32,
    given: Vec<(f32, Arc<egui::Galley>, ux::Colour)>,
    height: f32,
}

/// [`Laid`] of `source` at `width`, in `p`.
fn lay_out(paint: &egui::Painter, p: &Palette, width: f32, source: &Source) -> Laid {
    let origin = ux::galley(paint, &source.origin, types::SMALL, p.text_secondary, Some(width));
    let path = ux::galley_rows(paint, &source.path.join(PATH_SEP), types::SMALL, p.text, Some((width - FIELD - 12.0).max(0.0)), usize::MAX);
    let line = path.rows.first().map_or(0.0, |row| row.rect().height());
    let at = origin.size().y + 9.0;
    let open = at + line / 2.0 - FIELD / 2.0;
    let mut below = (at + path.size().y).max(open + FIELD);
    let mut given = Vec::new();
    for (i, contribution) in source.contributions.iter().enumerate() {
        let said = ux::galley_rows(paint, &contribution.text, types::SMALL, p.text, Some(width), usize::MAX);
        let at = below + if i == 0 { 22.0 } else { 0.0 };
        below = at + said.size().y;
        given.push((at, said, p.text));
        // What this source alone gives a row the result leaves unsettled, under it (399-E2).
        if let Some(alternative) = &contribution.alternative {
            let said = ux::galley_rows(paint, alternative, types::SMALL, p.text_secondary, Some(width), usize::MAX);
            let at = below;
            below = at + said.size().y;
            given.push((at, said, p.text_secondary));
        }
    }
    Laid { origin, path: (at, path), open, given, height: below }
}

/// Draws `source` from `y` in the panel `r`: where it comes from, its path, wrapped onto as many
/// lines as it takes, beside Open editable source (Open read-only source while a version shows), and
/// what it contributes, each whole, a row the result leaves unsettled with what this source alone
/// gives it under it (399-E2), as [`lay_out`] sets them. It is one row for a screen reader, named
/// by where it comes from and its path and described by its contributions; Open editable source,
/// which the keyboard reaches first, is described by where it comes from and its path too, so it
/// says which source it opens (399-L). Gives whether Open editable source was pressed.
fn row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, source: &Source) -> bool {
    let paint = ui.painter().clone();
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    let laid = lay_out(&paint, p, width, source);
    paint.galley(pos2(left, y), laid.origin, p.text_secondary.into());
    paint.galley(pos2(left, y + laid.path.0), laid.path.1, p.text.into());
    let named_as = fmt(&tr("{origin} · {path}"), &[("origin", &source.origin), ("path", &source.path.join(PATH_SEP))]);
    let id = format!("{SOURCE}.{}", source.id);
    let open = Rect::from_min_size(pos2(r.right() - PAD - FIELD, y + laid.open), Vec2::splat(FIELD));
    // A version's sources open in it, read only (399-J).
    let words = if shell.viewing().is_some() { tr("Open read-only source") } else { tr("Open editable source") };
    let resp = control(shell, ui, &format!("{id}.open"), "button", open, true).accessible_name(&words).on_hover_text(&words);
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_description(named_as.as_str()));
    if resp.hovered() {
        paint.rect_filled(open, 6.0, p.accent_tint);
    }
    paint.rect_stroke(open, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_in(&paint, Rect::from_center_size(open.center(), Vec2::splat(14.0)), &icons::ARROW, p.text_secondary);
    focus_ring(&paint, p, open, 6.0, &resp);
    for (at, said, colour) in laid.given {
        paint.galley(pos2(left, y + at), said, colour.into());
    }
    let area = Rect::from_min_size(pos2(left, y), vec2(width, laid.height));
    widgets::record_visible(ui, &mut shell.registry, &id, "row", area);
    let named = ui.interact(area, widgets::egui_id(&id), Sense::focusable_noninteractive());
    ui.ctx().accesskit_node_builder(named.id, |node| {
        node.set_role(egui::accesskit::Role::ListItem);
        node.set_label(named_as);
        let given = source.contributions.iter().flat_map(|c| std::iter::once(c.text.as_str()).chain(c.alternative.as_deref()));
        node.set_description(given.collect::<Vec<_>>().join("\n"));
    });
    resp.clicked()
}
