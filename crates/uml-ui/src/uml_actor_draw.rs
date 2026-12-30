use archforge_diagram::figure::{STICK_LINE, STICK_NAME_LINE, STICK_NAME_SIZE, STICK_SIZE, stick, stick_lines};
use archforge_diagram::node;
use archforge_mof::{Obj, Store};
use egui::{Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::sync::Arc;

use crate::ux::{self, Colour, Type, types};
use archforge_shell_api::canvas::{CardLabel, CardPart, DETAIL_ZOOM, Drawing, element_of, look_of};
use archforge_shell_api::kinds::CardDrawn;
use archforge_shell_api::widgets::{self, Registry};

pub(crate) fn is_actor(store: &Store, e: Obj) -> bool {
    store.class_of(e).ok() == Some(archforge_uml::ACTOR)
}

struct Placed {
    figure: Rect,
    rows: Vec<(Arc<egui::Galley>, Rect)>,
    name: Rect,
    cut: bool,
}

fn place(paint: &egui::Painter, name: &str, ink: Colour, node: &archforge_diagram::Rect, rect: Rect, z: f32) -> Placed {
    let z = if z.is_finite() { z.max(0.001) } else { 1.0 };
    let at = stick(name, &archforge_diagram::Rect::new(0.0, 0.0, node.width, node.height));
    let on_screen =
        |r: &archforge_diagram::Rect| Rect::from_min_size(rect.min + vec2(r.x as f32, r.y as f32) * z, vec2(r.width as f32, r.height as f32) * z);
    let laid_out = |text: &str, zoom: f32| ux::galley(paint, text, types::FIGURE_NAME.scaled(at.scale * zoom), ink, None);
    let (lines, cut) = stick_lines(name, at.width, at.name.len(), |text| laid_out(text, 1.0).size().x);
    let top = at.name.first().map_or(rect.center(), |line| on_screen(line).center_top());
    let rows: Vec<(Arc<egui::Galley>, Rect)> = lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let g = laid_out(line, z);
            let size = vec2(g.size().x, STICK_NAME_LINE * at.scale * z);
            (g, Rect::from_min_size(pos2(top.x - size.x / 2.0, top.y + size.y * i as f32), size))
        })
        .collect();
    let name = rows.iter().map(|(_, r)| *r).reduce(Rect::union).unwrap_or(Rect::from_min_size(top, Vec2::ZERO));
    Placed { figure: on_screen(&at.figure), rows, name, cut }
}

fn draw_figure(paint: &egui::Painter, at: Rect, stroke: Stroke, fill: Colour) {
    let design = at.height() / STICK_SIZE.1;
    let scale = design.min((at.height() - stroke.width) / 70.0).min((at.width() - stroke.width) / 38.0).max(0.0);
    let q = |x: f32, y: f32| at.center() + (vec2(x, y) - vec2(STICK_SIZE.0, STICK_SIZE.1) / 2.0) * scale;
    let (hip, hands, feet) = (q(22.0, 48.0), [q(3.0, 32.0), q(41.0, 32.0)], [q(6.0, 72.0), q(38.0, 72.0)]);
    paint.line_segment([q(22.0, 21.0), hip], stroke);
    paint.line_segment(hands, stroke);
    paint.add(egui::Shape::line(vec![feet[0], hip, feet[1]], stroke));
    for end in hands.into_iter().chain(feet) {
        paint.circle_filled(end, stroke.width / 2.0, stroke.color);
    }
    paint.circle(q(22.0, 12.0), 9.0 * scale, fill, stroke);
}

pub(crate) fn draw_card(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
    if !is_actor(d.store, c.element) {
        return false;
    }
    let (p, z, look) = (d.p, d.view.zoom, look_of(d.store, c.node, node::STYLE));
    let name = c.card.title.text();
    let ink = look.text.unwrap_or(p.text);
    let at = place(paint, &name, ink, &d.model_rect(c.node), c.rect, z);
    let width = (look.width.unwrap_or(STICK_LINE) * z).min(at.figure.height() / 10.0).max(1.0);
    draw_figure(paint, at.figure, Stroke::new(width, look.stroke.unwrap_or(p.text)), look.fill.unwrap_or(p.surface));
    let Ok(id) = d.store.uuid(c.node) else { return true };
    if d.renaming == Some(id) {
        d.parts.borrow_mut().push(CardPart { rect: at.figure, node: id, hover: None });
        return true;
    }
    for (line, r) in &at.rows {
        paint.galley(r.min, line.clone(), ink.into());
    }
    let label = format!("workspace.canvas.node.{id}.name");
    widgets::record_visible(ui, registry, &label, "label", at.name);
    let unread = at.cut || z < DETAIL_ZOOM;
    let shown = if at.cut { at.rows.iter().map(|(line, _)| line.text()).collect::<Vec<_>>().join(" ") } else { name.to_string() };
    let parts = at.rows.iter().map(|(_, r)| *r).chain([at.figure]);
    d.parts.borrow_mut().extend(parts.map(|rect| CardPart { rect, node: id, hover: unread.then(|| name.to_string()) }));
    d.labels.borrow_mut().push(CardLabel { rect: at.name, node: id, id: label, shown, whole: name.to_string() });
    true
}

pub(crate) fn name_field(paint: &egui::Painter, store: &Store, n: Obj, rect: Rect, z: f32) -> Option<(Rect, Type)> {
    let actor = element_of(store, n, node::ELEMENT).filter(|e| is_actor(store, *e))?;
    let drawn = rect.size() / z.max(0.001);
    let node = archforge_diagram::Rect::new(0.0, 0.0, f64::from(drawn.x), f64::from(drawn.y));
    let at = place(paint, &archforge_core::name_of(store, actor), ux::CLEAR, &node, rect, z);
    let size = vec2(rect.width().max(archforge_uml::ACTOR_SIZE.0 as f32 * z), (STICK_NAME_LINE + 4.0) * z);
    let top = Pos2::new(rect.center().x - size.x / 2.0, at.name.top() - 2.0 * z);
    Some((Rect::from_min_size(top, size), types::FIGURE_NAME.scaled(z)))
}

const _: () = assert!(types::FIGURE_NAME.size == STICK_NAME_SIZE && types::FIGURE_NAME.line == STICK_NAME_LINE);
