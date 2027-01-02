use archforge_diagram::edge;
use archforge_diagram::figure::Tone;
use egui::{Pos2, Rect, Stroke, Vec2, pos2, vec2};

use crate::ux::{self, Palette, types};
use archforge_shell_api::canvas::{self, DETAIL_ZOOM, Drawing, dashed_rect, element_of};
use archforge_shell_api::kinds::{CardDrawn, LineDrawn, LineEnds};
use archforge_shell_api::widgets::{self, Registry};

pub(crate) fn qualifier_boxes(
    paint: &egui::Painter,
    d: &Drawing<'_>,
    line: &LineEnds<'_>,
    points: &mut [Pos2],
    registry: &mut Registry,
    ui: &egui::Ui,
) -> Vec<egui::Shape> {
    let store = d.store;
    let nodes = [element_of(store, line.line, edge::SOURCE), element_of(store, line.line, edge::TARGET)];
    if nodes[0] == nodes[1] {
        return Vec::new();
    }
    let rects = nodes.map(|n| n.map(|n| d.node_rect(n)));
    let (shapes, boxes) = canvas::qualifier_boxes(paint, d.p, line.figure, rects, points, line.stroke.color, d.view.zoom);
    let last = points.len().saturating_sub(1);
    for (i, (was, rect)) in boxes.into_iter().enumerate().filter_map(|(i, b)| Some((i, b?))) {
        d.moved_ends.borrow_mut().push((was, points[if i == 0 { 0 } else { last }]));
        if let Ok(id) = store.uuid(line.line) {
            widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}.qualifiers.{i}"), "label", rect);
        }
    }
    shapes
}

pub(crate) fn stereotypes(paint: &egui::Painter, d: &Drawing<'_>, line: &LineDrawn<'_>, name: Option<Rect>, registry: &mut Registry, ui: &egui::Ui) {
    let Some(keyword) = line.figure.keyword.as_deref() else { return };
    let (covered, crossed) = (|at| d.covered(line.line, at), |at| d.crossed(line.line, at));
    let beside = d.spread(line.line).beside;
    let words = d.words.take();
    let around = canvas::Surroundings { beside, covered: &covered, crossed: &crossed, words: &words };
    let at = canvas::line_keyword(paint, d.p, keyword, line.points, name, d.view.zoom, &around);
    d.words.replace(words);
    d.words.borrow_mut().push(at);
    if let Ok(id) = d.store.uuid(line.line) {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}.stereotypes"), "label", at);
    }
}

const SIGNATURE_OUT: Vec2 = vec2(28.0, 24.0);

pub(crate) fn signature(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) {
    let (card, z) = (c.card, d.view.zoom);
    if matches!(card.tone, Tone::Constraint | Tone::Braces) || card.template.is_empty() || z < DETAIL_ZOOM {
        return;
    }
    let sig = signature_box(paint, d.p, &card.template, c.rect, z);
    if let Ok(id) = d.store.uuid(c.node) {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.node.{id}.signature"), "label", sig);
    }
}

fn signature_box(paint: &egui::Painter, p: &Palette, rows: &[String], card: Rect, z: f32) -> Rect {
    let galleys: Vec<_> = rows.iter().map(|t| ux::galley(paint, t, types::CAPTION.scaled(z), p.text, None)).collect();
    let width = galleys.iter().map(|g| g.size().x).fold(0.0_f32, f32::max) + 16.0 * z;
    let height = galleys.iter().map(|g| g.size().y).sum::<f32>() + 8.0 * z;
    let rect = signature_place(card, vec2(width, height), z);
    paint.rect_filled(rect, 0.0, p.surface);
    dashed_rect(paint, rect, Stroke::new(1.0, p.text_secondary), 4.0 * z, 3.0 * z);
    let mut y = rect.top() + 4.0 * z;
    for g in galleys {
        let h = g.size().y;
        paint.galley(pos2(rect.left() + 8.0 * z, y), g, p.text.into());
        y += h;
    }
    rect
}

fn signature_place(card: Rect, size: Vec2, z: f32) -> Rect {
    Rect::from_min_size(pos2(card.right() + SIGNATURE_OUT.x * z - size.x, card.top() - SIGNATURE_OUT.y * z), size)
}
