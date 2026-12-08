//! UML's adornments of the canvas's lines and cards, which UML's diagram kind draws through the
//! kind's hooks while the canvas draws only its lines and cards: an association end's qualifier
//! box against its class, the line starting from the box's outer side (AR-127,
//! `DiagramKind::line_ends`); a line's stereotypes above its name (AR-135,
//! `DiagramKind::line_caption`); and a template's signature over its card's top-right corner
//! (AR-130, `DiagramKind::card_extras`).

use archforge_diagram::edge;
use archforge_diagram::figure::Tone;
use egui::{Pos2, Rect, Stroke, Vec2, pos2, vec2};

use crate::ux::{self, Palette, types};
use archforge_shell_api::canvas::{self, DETAIL_ZOOM, Drawing, dashed_rect, element_of};
use archforge_shell_api::kinds::{CardDrawn, LineDrawn, LineEnds};
use archforge_shell_api::widgets::{self, Registry};

/// Moves each end of `line` that holds qualifiers out to its qualifier box (AR-127) in `points`,
/// writing it in `Drawing::moved_ends`, and gives the boxes to draw over the line, placed against
/// the nodes of its ends as the canvas places them ([`canvas::qualifier_boxes`]). Records each box
/// in `registry`. A line from a node to itself has none.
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

/// Draws a line's stereotypes after the keyword its kind generates as the canvas writes them
/// ([`canvas::line_keyword`]), above its name `name` where it shows one. Records them in `registry`;
/// nothing for a line with none.
pub(crate) fn stereotypes(paint: &egui::Painter, d: &Drawing<'_>, line: &LineDrawn<'_>, name: Option<Rect>, registry: &mut Registry, ui: &egui::Ui) {
    let Some(keyword) = line.figure.keyword.as_deref() else { return };
    let at = canvas::line_keyword(paint, d.p, keyword, line.points, name, d.view.zoom);
    if let Ok(id) = d.store.uuid(line.line) {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}.stereotypes"), "label", at);
    }
}

/// How far a template's signature box reaches past its card's right side and above its top, in
/// diagram units, as the design draws it (page 08, C1).
const SIGNATURE_OUT: Vec2 = vec2(28.0, 24.0);

/// Draws a template's signature over its card `c` (AR-130) from [`DETAIL_ZOOM`] on, recording it in
/// `registry`; nothing for a card that is no template, nor for a constraint's.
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

/// A template's signature `rows`: a dashed box on the surface over the card's top-right corner, one
/// parameter a row in their order; gives its rectangle.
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

/// Where a template signature box of `size` sits on `card`: over its top-right corner, reaching
/// [`SIGNATURE_OUT`] past it, scaled by `z`.
fn signature_place(card: Rect, size: Vec2, z: f32) -> Rect {
    Rect::from_min_size(pos2(card.right() + SIGNATURE_OUT.x * z - size.x, card.top() - SIGNATURE_OUT.y * z), size)
}
