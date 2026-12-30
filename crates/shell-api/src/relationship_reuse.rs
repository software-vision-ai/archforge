use archforge_mof::Uuid;
use egui::{Rect, Stroke, StrokeKind, pos2, vec2};

use crate::canvas::View;
use crate::cx::Ctx;
use crate::i18n::{fmt, tr, tr_ctx};
use crate::ux::{self, Palette, types};
use crate::widgets;

pub const ID: &str = "workspace.canvas.relationship.reuse";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: Uuid,
    pub name: String,
    pub ends: [End; 2],
    pub detail: Vec<String>,
    pub shown: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    pub label: String,
    pub parts: Vec<String>,
}

impl End {
    pub fn whole(&self) -> String {
        fmt(&tr("{end}: {path}"), &[("end", &self.label), ("path", &self.parts.join(crate::panels::PATH_SEP))])
    }
}

impl Candidate {
    pub fn action(&self) -> String {
        if self.shown { tr_ctx("relationship reuse", "Select") } else { tr("Add to diagram") }
    }

    fn lines(&self) -> Vec<String> {
        [self.name.clone()].into_iter().chain(self.ends.iter().map(End::whole)).chain(self.detail.iter().cloned()).collect()
    }

    pub fn accessible_name(&self) -> String {
        fmt(&tr("{action}: {what}"), &[("action", &self.action()), ("what", &self.lines().join(" · "))])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chooser {
    pub title: String,
    pub kind: &'static str,
    pub candidates: Vec<Candidate>,
    pub reason: Option<String>,
    pub restore: Vec<Uuid>,
    pub diagram: Uuid,
    pub source: Uuid,
    pub target: Uuid,
}

const WIDTH: f32 = 380.0;

const HEAD: f32 = 40.0;

const LINE: f32 = 17.0;

const REASON_ROWS: usize = 4;

const LABEL_MOST: f32 = 110.0;

fn row_height(c: &Candidate) -> f32 {
    let lines = c.ends.len().saturating_add(c.detail.len());
    8.0 + 19.0 + LINE * lines as f32 + 8.0
}

pub fn draw(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, view: View, kind: Option<&dyn crate::kinds::DiagramKind>) -> Option<(Chooser, Uuid)> {
    let c = cx.canvas.reuse.as_ref()?;
    let now = cx.session.as_ref().filter(|_| cx.canvas.active == Some(c.diagram)).and_then(|s| {
        let st = s.doc();
        let d = st.by_uuid(c.diagram)?;
        let on = |id: Uuid| {
            st.by_uuid(id).filter(|n| {
                st.is_alive(*n) && st.class_of(*n).ok() == Some(archforge_diagram::NODE) && archforge_diagram::diagram_of(st, *n) == Some(d)
            })
        };
        let node = on(c.source).and(on(c.target)).map(|n| view.rect(&archforge_diagram::grid::drawn_bounds(st, s.view(), n)))?;
        let detail = |id| kind.and_then(|k| k.reuse_detail(st, c.kind, id));
        Some((node, c.candidates.iter().map(|c| (shows(st, d, c.id), detail(c.id))).collect::<Vec<_>>()))
    });
    let Some((node, rows)) = now else {
        end(cx);
        return None;
    };
    let seen = cx.canvas.reuse.clone();
    if let Some(open) = cx.canvas.reuse.as_mut() {
        for (c, (shown, detail)) in open.candidates.iter_mut().zip(rows) {
            c.shown = shown;
            if let Some(detail) = detail {
                c.detail = detail;
            }
        }
    }
    let c = cx.canvas.reuse.as_ref()?;
    let paint = ui.painter().clone();
    let width = WIDTH.min(r.width() - 16.0).max(0.0);
    let reason = c.reason.as_ref().map(|why| ux::galley_rows(&paint, why, types::SMALL, p.warning, Some((width - 32.0).max(0.0)), REASON_ROWS));
    let reason_height = reason.as_ref().map_or(0.0, |g| g.size().y + 8.0);
    let rows_height: f32 = c.candidates.iter().map(row_height).sum();
    let full = HEAD + reason_height + rows_height + 8.0;
    let size = vec2(width, full.min((r.height() - 16.0).max(0.0)));
    let right = node.right() + 12.0;
    let x = if right + size.x <= r.right() - 8.0 { right } else { node.left() - 12.0 - size.x };
    let x = x.clamp(r.left() + 8.0, (r.right() - size.x - 8.0).max(r.left() + 8.0));
    let y = node.top().clamp(r.top() + 8.0, (r.bottom() - size.y - 8.0).max(r.top() + 8.0));
    let m = Rect::from_min_size(pos2(x, y), size);
    widgets::record_visible(ui, cx.registry, ID, "menu", m);
    let _ = ui.interact(m, widgets::egui_id(ID), egui::Sense::click()).accessible_name(c.title.as_str());
    ux::shadow(&paint, m, 10.0, p.shadow);
    paint.rect_filled(m, 10.0, p.surface);
    paint.rect_stroke(m, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let most = (full - m.height()).max(0.0);
    let mut offset = cx.panels.menu_scroll.as_ref().filter(|(of, _)| of == ID).map_or(0.0, |(_, o)| *o);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|at| m.contains(at))) {
        offset -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let offset = offset.clamp(0.0, most);
    cx.panels.menu_scroll = Some((ID.to_string(), offset));
    let area = m;
    let rows_paint = paint.with_clip_rect(area);
    let top = m.top() - offset;
    ux::text(&rows_paint, pos2(m.left() + 16.0, top + 12.0), &c.title, types::UI_STRONG, p.text, Some((width - 32.0).max(0.0)));
    if let Some(g) = reason {
        rows_paint.galley(pos2(m.left() + 16.0, top + HEAD), g, p.warning.into());
    }
    let label_width = c
        .candidates
        .iter()
        .flat_map(|c| &c.ends)
        .map(|e| ux::galley(&paint, &e.label, types::SMALL, p.text_secondary, None).size().x)
        .fold(0.0, f32::max)
        .min(LABEL_MOST)
        .min((width - 32.0).max(0.0) / 3.0);
    let mut chosen = None;
    let mut top = top + HEAD + reason_height;
    for candidate in &c.candidates {
        let row = Rect::from_min_size(pos2(m.left() + 8.0, top), vec2((width - 16.0).max(0.0), row_height(candidate)));
        top = row.bottom();
        if !row.intersects(area) {
            continue;
        }
        let id = format!("{ID}.row.{}", candidate.id);
        let resp = crate::panels::control_in(cx.registry, ui, &id, "menu-item", row.intersect(area), true);
        let _ = resp.clone().accessible_name(candidate.accessible_name());
        let resp = resp.on_hover_text(candidate.lines().join("\n"));
        if resp.hovered() {
            rows_paint.rect_filled(row, 6.0, p.page);
        }
        let action = ux::galley(&rows_paint, &candidate.action(), types::SMALL_STRONG, p.accent, Some((row.width() - 16.0).max(0.0) / 2.0));
        let name_width = (row.width() - 16.0 - action.size().x - 12.0).max(0.0);
        ux::text(&rows_paint, row.min + vec2(8.0, 8.0), &candidate.name, types::UI_STRONG, p.text, Some(name_width));
        rows_paint.galley(pos2(row.right() - 8.0 - action.size().x, row.top() + 9.0), action, p.accent.into());
        let mut line = row.top() + 8.0 + 19.0 + LINE / 2.0;
        let path_left = row.left() + 8.0 + label_width + 8.0;
        for end in &candidate.ends {
            ux::text_mid(&rows_paint, row.left() + 8.0, line, &end.label, types::SMALL, p.text_secondary, Some(label_width));
            let sep = crate::panels::PATH_SEP;
            ux::text_mid_front(
                &rows_paint,
                path_left,
                line,
                &end.parts,
                sep,
                types::SMALL,
                p.text_secondary,
                (row.right() - 8.0 - path_left).max(0.0),
            );
            line += LINE;
        }
        for text in &candidate.detail {
            ux::text_mid(&rows_paint, row.left() + 8.0, line, text, types::SMALL, p.text_secondary, Some(row.width() - 16.0));
            line += LINE;
        }
        if resp.clicked() {
            chosen = Some(candidate.id);
        }
    }
    if let Some(id) = chosen {
        end(cx);
        return seen.map(|c| (c, id));
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|at| m.contains(at)));
    if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close(cx);
        cx.canvas.dismissing |= outside;
    }
    None
}

fn shows(store: &archforge_mof::Store, d: archforge_mof::Obj, id: Uuid) -> bool {
    store.by_uuid(id).is_some_and(|r| store.is_alive(r) && !archforge_diagram::commands::edges_showing(store, d, r).is_empty())
}

fn end(cx: &mut Ctx) {
    cx.canvas.reuse = None;
    if cx.panels.menu_scroll.as_ref().is_some_and(|(of, _)| of == ID) {
        cx.panels.menu_scroll = None;
    }
}

pub fn close(cx: &mut Ctx) {
    let Some(c) = cx.canvas.reuse.clone() else { return };
    end(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let restore: Vec<Uuid> = c.restore.into_iter().filter(|id| store.by_uuid(*id).is_some_and(|o| store.is_alive(o))).collect();
    crate::editing::select_cx(cx, restore);
}
