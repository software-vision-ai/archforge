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

const LIST: &str = "workspace.canvas.effective.sources";
const SOURCE: &str = "workspace.canvas.effective.source";
const UNRESOLVED: &str = "workspace.canvas.effective.unresolved";

pub(crate) enum Shown {
    Result { tab: Uuid, key: Key, pages: usize, inspection: Arc<Inspection> },
    Nothing,
}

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

pub(crate) fn lists(shell: &Shell) -> bool {
    matches!(side(shell), Some(Some(_)))
}

fn side(shell: &Shell) -> Option<Option<(Uuid, Arc<dyn Arranged>, Key)>> {
    let tab = shell.canvas.active?;
    let Some(Showing::Effective { reading, .. }) = shell.canvas.effective.get(&tab).map(|v| &v.showing) else { return None };
    let selected = || reading.scene().cloned().zip(reading.selected().cloned()).map(|(scene, key)| (tab, scene, key));
    (!crate::effective_view::selected_instead(shell, tab)).then(selected)
}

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

pub(crate) fn body(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, shown: &Shown) {
    let below = match shown {
        Shown::Result { tab, key, pages, inspection } => sources(shell, ui, p, r, y, *tab, key, *pages, inspection),
        Shown::Nothing => y,
    };
    unresolved(shell, ui, p, r, below);
}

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

pub(crate) struct Rows {
    inspection: std::sync::Weak<Inspection>,
    width: f32,
    fonts: u64,
    scale: f32,
    spans: Vec<(f32, f32)>,
    ids: egui::IdMap<usize>,
}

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

struct Laid {
    origin: Arc<egui::Galley>,
    path: (f32, Arc<egui::Galley>),
    open: f32,
    given: Vec<(f32, Arc<egui::Galley>, ux::Colour)>,
    height: f32,
}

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
        if let Some(alternative) = &contribution.alternative {
            let said = ux::galley_rows(paint, alternative, types::SMALL, p.text_secondary, Some(width), usize::MAX);
            let at = below;
            below = at + said.size().y;
            given.push((at, said, p.text_secondary));
        }
    }
    Laid { origin, path: (at, path), open, given, height: below }
}

fn row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, source: &Source) -> bool {
    let paint = ui.painter().clone();
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    let laid = lay_out(&paint, p, width, source);
    paint.galley(pos2(left, y), laid.origin, p.text_secondary.into());
    paint.galley(pos2(left, y + laid.path.0), laid.path.1, p.text.into());
    let named_as = fmt(&tr("{origin} · {path}"), &[("origin", &source.origin), ("path", &source.path.join(PATH_SEP))]);
    let id = format!("{SOURCE}.{}", source.id);
    let open = Rect::from_min_size(pos2(r.right() - PAD - FIELD, y + laid.open), Vec2::splat(FIELD));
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
