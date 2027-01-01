use archforge_diagram::figure::{ELLIPSE_LINE, STICK_LINE, STICK_NAME_LINE, STICK_NAME_SIZE, STICK_SIZE, inscribed, limbs, stick, stick_lines};
use archforge_diagram::grid::{Shape, chord};
use archforge_diagram::node;
use archforge_mof::{Obj, Store};
use egui::epaint::{PathShape, PathStroke};
use egui::{Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::sync::Arc;

use crate::ux::{self, Colour, Palette, Type, types};
use archforge_shell_api::canvas::{CardLabel, CardPart, DETAIL_ZOOM, Drawing, Look, element_of, ink_for, look_of};
use archforge_shell_api::i18n::tr;
use archforge_shell_api::kinds::CardDrawn;
use archforge_shell_api::widgets::{self, Registry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Figure {
    Actor,
    UseCase,
}

struct Placed {
    figure: Rect,
    rows: Vec<(Arc<egui::Galley>, Rect)>,
    name: Rect,
    cut: bool,
}

impl Figure {
    pub(crate) fn of(store: &Store, e: Obj) -> Option<Figure> {
        match store.class_of(e).ok()? {
            c if c == archforge_uml::ACTOR => Some(Figure::Actor),
            c if c == archforge_uml::USE_CASE => Some(Figure::UseCase),
            _ => None,
        }
    }

    pub(crate) fn place_step(self) -> String {
        match self {
            Figure::Actor => tr("Place actor"),
            Figure::UseCase => tr("Place use case"),
        }
    }

    fn shape(self) -> Shape {
        match self {
            Figure::Actor => Shape::Box,
            Figure::UseCase => Shape::Ellipse,
        }
    }

    fn ink(self, look: &Look, p: &Palette) -> Colour {
        look.text.unwrap_or_else(|| match (self, look.fill) {
            (Figure::UseCase, Some(fill)) => ink_for(fill).text,
            _ => p.text,
        })
    }

    fn place(self, paint: &egui::Painter, name: &str, ink: Colour, look: &Look, node: &archforge_diagram::Rect, rect: Rect, z: f32) -> Placed {
        let z = if z.is_finite() { z.max(0.001) } else { 1.0 };
        let laid_out = |text: &str, scale: f32| ux::galley(paint, text, types::FIGURE_NAME.scaled(scale), ink, None);
        let wide = |scale: f32| move |text: &str| laid_out(text, scale).size().x;
        let (figure, lines, cut, top, scale) = match self {
            Figure::Actor => {
                let at = stick(name, &archforge_diagram::Rect::new(0.0, 0.0, node.width, node.height));
                let (lines, cut) = stick_lines(name, at.width, at.name.len(), wide(at.scale));
                let (body, top) = (at.figure, at.name.first().map_or(0.0, |line| line.y as f32));
                let figure = Rect::from_min_size(rect.min + vec2(body.x as f32, body.y as f32) * z, vec2(body.width as f32, body.height as f32) * z);
                (figure, lines, cut, rect.top() + top * z, at.scale)
            }
            Figure::UseCase => {
                let border = look.width.unwrap_or(ELLIPSE_LINE).min(node.width.min(node.height) as f32 / 10.0);
                let at = inscribed(name, node, border, wide(1.0));
                (rect, at.lines, at.cut, rect.center().y + at.top * z, at.scale)
            }
        };
        let rows: Vec<(Arc<egui::Galley>, Rect)> = lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let g = laid_out(line, scale * z);
                let size = vec2(g.size().x, STICK_NAME_LINE * scale * z);
                (g, Rect::from_min_size(pos2(rect.center().x - size.x / 2.0, top + size.y * i as f32), size))
            })
            .collect();
        let name = rows.iter().map(|(_, r)| *r).reduce(Rect::union).unwrap_or(Rect::from_min_size(pos2(rect.center().x, top), Vec2::ZERO));
        Placed { figure, rows, name, cut }
    }

    fn draw(self, paint: &egui::Painter, at: Rect, look: &Look, p: &Palette, selected: bool, z: f32) {
        let fill = look.fill.unwrap_or(p.surface);
        let line =
            |width: f32, most: f32, ink: Colour| Stroke::new((look.width.unwrap_or(width) * z).min(most / 10.0).max(1.0), look.stroke.unwrap_or(ink));
        match self {
            Figure::Actor => draw_stick(paint, at, line(STICK_LINE, at.height(), p.text), fill),
            Figure::UseCase => {
                let ink = if selected { p.accent } else { p.text_secondary };
                draw_ellipse(paint, at, line(ELLIPSE_LINE, at.size().min_elem(), ink), fill);
            }
        }
    }
}

fn draw_stick(paint: &egui::Painter, at: Rect, stroke: Stroke, fill: Colour) {
    let design = at.height() / STICK_SIZE.1;
    let scale = design.min((at.height() - stroke.width) / 70.0).min((at.width() - stroke.width) / 38.0).max(0.0);
    let [left, top, wide, high] = [at.left(), at.top(), at.width(), at.height()].map(f64::from);
    let drawn = limbs(&archforge_diagram::Rect::new(left, top, wide, high), f64::from(scale));
    let on = |(x, y): (f64, f64)| pos2(x as f32, y as f32);
    let (hip, hands, feet, head) = (on(drawn.hip), drawn.hands.map(on), drawn.feet.map(on), drawn.head);
    paint.line_segment([on(drawn.neck), hip], stroke);
    paint.line_segment(hands, stroke);
    paint.add(egui::Shape::line(vec![feet[0], hip, feet[1]], stroke));
    for end in hands.into_iter().chain(feet) {
        paint.circle_filled(end, stroke.width / 2.0, stroke.color);
    }
    paint.circle(on(head.center()), head.width as f32 / 2.0, fill, stroke);
}

fn draw_ellipse(paint: &egui::Painter, at: Rect, stroke: Stroke, fill: Colour) {
    let (centre, radius) = (at.center(), at.size() / 2.0);
    let corners = (16.0 + 7.0 * radius.max_elem().sqrt()).ceil();
    let on_curve = |i: u32| centre + Vec2::angled(std::f32::consts::TAU * i as f32 / corners) * radius;
    let points = (0..corners as u32).map(on_curve).collect();
    paint.add(PathShape { points, closed: true, fill: fill.into(), stroke: PathStroke::from(stroke).inside() });
}

pub(crate) fn draw_card(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
    let Some(figure) = Figure::of(d.store, c.element) else { return false };
    let (z, look) = (d.view.zoom, look_of(d.store, c.node, node::STYLE));
    let name = c.card.title.text();
    let ink = figure.ink(&look, d.p);
    let at = figure.place(paint, &name, ink, &look, &d.model_rect(c.node), c.rect, z);
    figure.draw(paint, at.figure, &look, d.p, c.selected, z);
    let Ok(id) = d.store.uuid(c.node) else { return true };
    let body = |hover| CardPart { rect: at.figure, shape: figure.shape(), node: id, hover };
    if d.renaming == Some(id) {
        d.parts.borrow_mut().push(body(None));
        return true;
    }
    for (line, r) in &at.rows {
        paint.galley(r.min, line.clone(), ink.into());
    }
    let label = format!("workspace.canvas.node.{id}.name");
    widgets::record_visible(ui, registry, &label, "label", at.name);
    let unread = at.cut || z < DETAIL_ZOOM;
    let hover = || unread.then(|| name.to_string());
    let shown = if at.cut { at.rows.iter().map(|(line, _)| line.text()).collect::<Vec<_>>().join(" ") } else { name.to_string() };
    let lines = at.rows.iter().map(|(_, r)| CardPart { rect: *r, shape: Shape::Box, node: id, hover: hover() });
    d.parts.borrow_mut().extend(lines.chain([body(hover())]));
    d.labels.borrow_mut().push(CardLabel { rect: at.name, node: id, id: label, shown, whole: name.to_string() });
    true
}

pub(crate) fn name_field(paint: &egui::Painter, store: &Store, n: Obj, rect: Rect, z: f32) -> Option<(Rect, Type)> {
    let element = element_of(store, n, node::ELEMENT)?;
    let height = (STICK_NAME_LINE + 4.0) * z;
    let (width, top) = match Figure::of(store, element)? {
        figure @ Figure::Actor => {
            let drawn = rect.size() / z.max(0.001);
            let node = archforge_diagram::Rect::new(0.0, 0.0, f64::from(drawn.x), f64::from(drawn.y));
            let at = figure.place(paint, &archforge_core::name_of(store, element), ux::CLEAR, &Look::default(), &node, rect, z);
            (rect.width().max(archforge_uml::ACTOR_SIZE.0 as f32 * z), at.name.top() - 2.0 * z)
        }
        Figure::UseCase => {
            let (w, h) = archforge_uml::USE_CASE_SIZE;
            let [w, h, tall] = [rect.width().max(w as f32 * z), rect.height().max(h as f32 * z), height].map(f64::from);
            let room = chord(&archforge_diagram::Rect::new(0.0, 0.0, w, h), (h + tall) / 2.0).unwrap_or(w) as f32;
            (room - 16.0 * z, rect.center().y - height / 2.0)
        }
    };
    let top = Pos2::new(rect.center().x - width / 2.0, top);
    Some((Rect::from_min_size(top, vec2(width, height)), types::FIGURE_NAME.scaled(z)))
}

const _: () = assert!(types::FIGURE_NAME.size == STICK_NAME_SIZE && types::FIGURE_NAME.line == STICK_NAME_LINE);
