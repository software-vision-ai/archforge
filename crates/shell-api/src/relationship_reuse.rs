//! The chooser among the relationships that already join two elements: a relationship drawn again
//! between two elements that several of its kind join already, as a project of an earlier version
//! may hold, adds none, and the canvas lists each beside the line's end for the user to choose one.
//! A row shows the candidate's name, its two ends and what else tells it apart, all in its
//! notation's words, and what choosing it does: Select, where the diagram shows it, else Add to
//! diagram, which its accessible name says too. Each text keeps to one line, a name cut at its end
//! and a path from its front so the element it names shows, the whole row its tooltip and its
//! accessible name, as a read-only path field does (`crate::panels::path_field_cx`). The chooser
//! keeps inside the canvas, its rows scrolling with the wheel as a menu's do
//! (`crate::panels::State::menu_scroll`). A choice goes to the diagram's kind
//! ([`crate::kinds::DiagramKind::reuse`]), which checks it again and may open the chooser anew, its
//! list refreshed with the reason. Escape or a press outside it closes it, nothing added and the
//! selection as it was when it opened.
//!
//! It names no notation: the kind that opens it gives its title and rows, so every kind of
//! relationship the notations reuse this way opens the same one.

use archforge_mof::Uuid;
use egui::{Rect, Stroke, StrokeKind, pos2, vec2};

use crate::canvas::View;
use crate::cx::Ctx;
use crate::i18n::{fmt, tr, tr_ctx};
use crate::ux::{self, Palette, types};
use crate::widgets;

/// The automation id of the chooser; each row's is this, `.row.` and the candidate's id.
pub const ID: &str = "workspace.canvas.relationship.reuse";

/// A relationship that joins the two ends already, as a row of the chooser shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// The relationship's id.
    pub id: Uuid,
    /// Its name, or the notation's words for one without a name, which tell it apart.
    pub name: String,
    /// Its two ends, from and to.
    pub ends: [End; 2],
    /// What else of its kind tells it apart, a line each in the notation's words; none for a kind
    /// with nothing more.
    pub detail: Vec<String>,
    /// Whether the diagram shows it: choosing it selects it, else adds its line.
    pub shown: bool,
}

/// An end of a candidate: what the notation calls it, such as `Client`, and the names on its owning
/// path from the top, its own last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End {
    pub label: String,
    pub parts: Vec<String>,
}

impl End {
    /// The end said whole: `Client: Commerce platform › Order`.
    pub fn whole(&self) -> String {
        fmt(&tr("{end}: {path}"), &[("end", &self.label), ("path", &self.parts.join(crate::panels::PATH_SEP))])
    }
}

impl Candidate {
    /// What choosing it does: Select, where the diagram shows it, else Add to diagram.
    pub fn action(&self) -> String {
        if self.shown { tr_ctx("relationship reuse", "Select") } else { tr("Add to diagram") }
    }

    /// Its row's texts whole: its name, its ends and its detail.
    fn lines(&self) -> Vec<String> {
        [self.name.clone()].into_iter().chain(self.ends.iter().map(End::whole)).chain(self.detail.iter().cloned()).collect()
    }

    /// Its row's accessible name: what choosing it does, then its name, its ends and its detail.
    pub fn accessible_name(&self) -> String {
        fmt(&tr("{action}: {what}"), &[("action", &self.action()), ("what", &self.lines().join(" · "))])
    }
}

/// The chooser while it is open, over diagram `diagram` for a line from the node `source` to the
/// node `target`, beside which it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chooser {
    /// Its title in the notation's words, such as `Choose existing dependency`.
    pub title: String,
    /// The relationships that join the two ends, a row each, in the order given.
    pub candidates: Vec<Candidate>,
    /// Why the list was refreshed, when a choice no longer held.
    pub reason: Option<String>,
    /// The selection when it opened, which closing it restores.
    pub restore: Vec<Uuid>,
    pub diagram: Uuid,
    pub source: Uuid,
    pub target: Uuid,
}

/// How wide the chooser is.
const WIDTH: f32 = 380.0;

/// The room above the first row: the title.
const HEAD: f32 = 40.0;

/// A line of a row under its name: an end or a line of detail.
const LINE: f32 = 17.0;

/// The most lines the reason for a refreshed list takes, the last cut with an ellipsis.
const REASON_ROWS: usize = 4;

/// The widest an end's label is drawn, in its column before the path.
const LABEL_MOST: f32 = 110.0;

/// The height of a row showing `c`: its name, its ends and its detail, each on one line, with the
/// row's padding.
fn row_height(c: &Candidate) -> f32 {
    let lines = c.ends.len().saturating_add(c.detail.len());
    8.0 + 19.0 + LINE * lines as f32 + 8.0
}

/// Draws the open chooser of `cx.canvas` over the canvas `r` seen through `view`, beside its target
/// node and inside the canvas, and reads it: the wheel over it scrolls its rows; a row clicked takes
/// the chooser out and gives it with that row's candidate, for the diagram's kind to choose; Escape
/// or a press outside it closes it and restores the selection it opened over, the press then taking
/// nothing on the canvas. It closes as well, with no selection restored, once the canvas shows
/// another diagram or either node is off it.
pub fn draw(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, view: View) -> Option<(Chooser, Uuid)> {
    let c = cx.canvas.reuse.as_ref()?;
    // Both nodes still on the diagram the canvas shows; the chooser stands beside the target's.
    let node = cx.session.as_ref().filter(|_| cx.canvas.active == Some(c.diagram)).and_then(|s| {
        let st = s.doc();
        let d = st.by_uuid(c.diagram)?;
        let on = |id: Uuid| {
            st.by_uuid(id).filter(|n| {
                st.is_alive(*n) && st.class_of(*n).ok() == Some(archforge_diagram::NODE) && archforge_diagram::diagram_of(st, *n) == Some(d)
            })
        };
        on(c.source).and(on(c.target)).map(|n| view.rect(&archforge_diagram::grid::bounds_of(st, n)))
    });
    let Some(node) = node else {
        end(cx);
        return None;
    };
    let paint = ui.painter().clone();
    let reason = c.reason.as_ref().map(|why| ux::galley_rows(&paint, why, types::SMALL, p.warning, Some(WIDTH - 32.0), REASON_ROWS));
    let reason_height = reason.as_ref().map_or(0.0, |g| g.size().y + 8.0);
    let full: f32 = c.candidates.iter().map(row_height).sum();
    // Kept inside the canvas: a list longer than it has room for scrolls.
    let head = HEAD + reason_height;
    let size = vec2(WIDTH, (head + full + 8.0).min((r.height() - 16.0).max(head + 8.0)));
    // Beside the target node, on its right where the canvas has room, else on its left.
    let right = node.right() + 12.0;
    let x = if right + size.x <= r.right() - 8.0 { right } else { node.left() - 12.0 - size.x };
    let x = x.clamp(r.left() + 8.0, (r.right() - size.x - 8.0).max(r.left() + 8.0));
    let y = node.top().clamp(r.top() + 8.0, (r.bottom() - size.y - 8.0).max(r.top() + 8.0));
    let m = Rect::from_min_size(pos2(x, y), size);
    widgets::record_visible(ui, cx.registry, ID, "menu", m);
    // The chooser takes the presses on it, so none reaches the canvas under it.
    let _ = ui.interact(m, widgets::egui_id(ID), egui::Sense::click());
    ux::shadow(&paint, m, 10.0, p.shadow);
    paint.rect_filled(m, 10.0, p.surface);
    paint.rect_stroke(m, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::text(&paint, m.min + vec2(16.0, 12.0), &c.title, types::UI_STRONG, p.text, Some(WIDTH - 32.0));
    if let Some(g) = reason {
        paint.galley(pos2(m.left() + 16.0, m.top() + HEAD), g, p.warning.into());
    }
    // The rows' area, as far as they scroll: the wheel over the chooser moves them.
    let area = Rect::from_min_max(pos2(m.left(), m.top() + head), pos2(m.right(), m.bottom() - 8.0));
    let most = (full - area.height()).max(0.0);
    let mut offset = cx.panels.menu_scroll.as_ref().filter(|(of, _)| of == ID).map_or(0.0, |(_, o)| *o);
    if ui.input(|i| i.pointer.hover_pos().is_some_and(|at| m.contains(at))) {
        offset -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    let offset = offset.clamp(0.0, most);
    cx.panels.menu_scroll = Some((ID.to_string(), offset));
    let rows_paint = paint.with_clip_rect(area);
    let label_width = c
        .candidates
        .iter()
        .flat_map(|c| &c.ends)
        .map(|e| ux::galley(&paint, &e.label, types::SMALL, p.text_secondary, None).size().x)
        .fold(0.0, f32::max)
        .min(LABEL_MOST);
    let mut chosen = None;
    let mut top = area.top() - offset;
    for candidate in &c.candidates {
        let row = Rect::from_min_size(pos2(m.left() + 8.0, top), vec2(WIDTH - 16.0, row_height(candidate)));
        top = row.bottom();
        // Only a row in sight is listed and takes a press, and only where it shows.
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
        let action = ux::galley(&rows_paint, &candidate.action(), types::SMALL_STRONG, p.accent, None);
        let name_width = (row.width() - 16.0 - action.size().x - 12.0).max(0.0);
        ux::text(&rows_paint, row.min + vec2(8.0, 8.0), &candidate.name, types::UI_STRONG, p.text, Some(name_width));
        rows_paint.galley(pos2(row.right() - 8.0 - action.size().x, row.top() + 9.0), action, p.accent.into());
        let mut line = row.top() + 8.0 + 19.0 + LINE / 2.0;
        let path_left = row.left() + 8.0 + label_width + 8.0;
        for end in &candidate.ends {
            ux::text_mid(&rows_paint, row.left() + 8.0, line, &end.label, types::SMALL, p.text_secondary, Some(label_width));
            let sep = crate::panels::PATH_SEP;
            ux::text_mid_front(&rows_paint, path_left, line, &end.parts, sep, types::SMALL, p.text_secondary, row.right() - 8.0 - path_left);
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
        let taken = cx.canvas.reuse.clone().map(|c| (c, id));
        end(cx);
        return taken;
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|at| m.contains(at)));
    if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        close(cx);
        // The press that closed it only closes it: the canvas takes nothing from it.
        cx.canvas.dismissing |= outside;
    }
    None
}

/// Ends the open chooser of `cx.canvas` and its rows' scrolling, so the next opens at its top.
fn end(cx: &mut Ctx) {
    cx.canvas.reuse = None;
    if cx.panels.menu_scroll.as_ref().is_some_and(|(of, _)| of == ID) {
        cx.panels.menu_scroll = None;
    }
}

/// Closes the open chooser of `cx.canvas`, nothing added, and selects again what was selected when
/// it opened, those of it still in the model.
fn close(cx: &mut Ctx) {
    let Some(c) = cx.canvas.reuse.clone() else { return };
    end(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let restore: Vec<Uuid> = c.restore.into_iter().filter(|id| store.by_uuid(*id).is_some_and(|o| store.is_alive(o))).collect();
    crate::editing::select_cx(cx, restore);
}
