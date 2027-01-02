use archforge_diagram::figure::{
    BOUNDARY_LINE, ELLIPSE_LINE, STICK_LINE, STICK_NAME_LINE, STICK_NAME_SIZE, STICK_SIZE, Tone, inscribed, limbs, stick, stick_lines,
};
use archforge_diagram::grid::{Shape, chord, larger_first};
use archforge_diagram::{Depth, node};
use archforge_mof::{Obj, Store};
use egui::epaint::{PathShape, PathStroke};
use egui::{Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use std::sync::Arc;

use crate::ux::{self, Colour, Palette, Type, types};
use archforge_shell_api::canvas::{CardLabel, CardPart, DETAIL_ZOOM, Drawing, Look, element_of, ink_for, look_of, say};
use archforge_shell_api::i18n::tr;
use archforge_shell_api::kinds::CardDrawn;
use archforge_shell_api::widgets::{self, Registry};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Figure {
    Actor,
    UseCase,
    Boundary,
}

const KEYWORD_TOP: f32 = 20.0;
const NAME_AT: Vec2 = vec2(24.0, 41.0);
const LEAST_FIELD: f32 = 160.0;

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
            c if c == archforge_uml::CLASS || c == archforge_uml::COMPONENT => Some(Figure::Boundary),
            _ => None,
        }
    }

    fn drawn_as(tone: Tone) -> Option<Figure> {
        match tone {
            Tone::Stick => Some(Figure::Actor),
            Tone::Ellipse => Some(Figure::UseCase),
            Tone::Boundary => Some(Figure::Boundary),
            _ => None,
        }
    }

    pub(crate) fn place_step(self) -> String {
        match self {
            Figure::Actor => tr("Place actor"),
            Figure::UseCase => tr("Place use case"),
            Figure::Boundary => tr("Place system boundary"),
        }
    }

    fn shape(self) -> Shape {
        match self {
            Figure::Actor | Figure::Boundary => Shape::Box,
            Figure::UseCase => Shape::Ellipse,
        }
    }

    fn ink(self, look: &Look, p: &Palette) -> Colour {
        look.text.unwrap_or_else(|| match (self, look.fill) {
            (Figure::UseCase | Figure::Boundary, Some(fill)) => ink_for(fill).text,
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
            Figure::Boundary => {
                let g = ux::galley(paint, name, types::BOUNDARY_NAME.scaled(z), ink, Some((rect.width() - 2.0 * NAME_AT.x * z).max(0.0)));
                let at = Rect::from_min_size(rect.min + NAME_AT * z, g.size());
                let cut = g.elided || !rect.contains_rect(at);
                let seen = at.intersect(rect);
                return Placed { figure: rect, rows: vec![(g, at)], name: if seen.is_positive() { seen } else { rect }, cut };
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
        let edge = if selected { p.accent } else { p.text_secondary };
        match self {
            Figure::Actor => draw_stick(paint, at, line(STICK_LINE, at.height(), p.text), fill),
            Figure::UseCase => draw_ellipse(paint, at, line(ELLIPSE_LINE, at.size().min_elem(), edge), fill),
            Figure::Boundary => {
                if let Some(fill) = look.fill {
                    paint.rect_filled(at, 0.0, fill);
                }
                paint.rect_stroke(at, 0.0, line(BOUNDARY_LINE, at.size().min_elem(), edge), StrokeKind::Inside);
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

fn palette_on_ground<'a>(d: &Drawing<'a>, node: Obj, at: Pos2) -> &'a Palette {
    let grounds = d.grid.nodes().map(|(n, _)| n).take_while(|n| *n != node && d.grid.depth(*n) == Depth::Ground);
    let filled = grounds.filter(|n| d.node_rect(*n).contains(at)).filter_map(|n| Some((d.model_rect(n), look_of(d.store, n, node::STYLE).fill?)));
    filled.max_by(|(a, _), (b, _)| larger_first(a, b)).map_or(d.p, |(_, fill)| ink_for(fill))
}

pub(crate) fn draw_card(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
    let Some(figure) = Figure::drawn_as(c.card.tone) else { return false };
    let (z, look) = (d.view.zoom, look_of(d.store, c.node, node::STYLE));
    let name = c.card.title.text();
    let p = match figure {
        Figure::Actor => palette_on_ground(d, c.node, c.rect.center()),
        Figure::Boundary if look.fill.is_none() => palette_on_ground(d, c.node, c.rect.min + NAME_AT * z),
        _ => d.p,
    };
    let ink = figure.ink(&look, p);
    let at = figure.place(paint, &name, ink, &look, &d.model_rect(c.node), c.rect, z);
    figure.draw(paint, at.figure, &look, p, c.selected, z);
    let inner = paint.with_clip_rect(c.rect.intersect(paint.clip_rect()));
    let paint = if figure == Figure::Boundary { &inner } else { paint };
    if figure == Figure::Boundary {
        let (ink, room) = (look.fill.map_or(p.text_secondary, |f| ink_for(f).text_secondary), c.rect.width() - 2.0 * NAME_AT.x * z);
        let keyword =
            ux::text(paint, c.rect.min + vec2(NAME_AT.x, KEYWORD_TOP) * z, &say(&c.card.eyebrow), types::UI.scaled(z), ink, Some(room.max(0.0)));
        let texts = at.rows.iter().map(|(_, name)| *name).chain([keyword]);
        d.words.borrow_mut().extend(texts.map(|text| text.intersect(c.rect)).filter(|text| text.is_positive()));
    }
    let Ok(id) = d.store.uuid(c.node) else { return true };
    let body = |hover| CardPart { rect: at.figure, shape: figure.shape(), node: id, hover };
    let parts = |parts: Vec<CardPart>| {
        if figure != Figure::Boundary {
            d.parts.borrow_mut().extend(parts);
        }
    };
    if d.renaming == Some(id) {
        parts(vec![body(None)]);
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
    parts(lines.chain([body(hover())]).collect());
    d.labels.borrow_mut().push(CardLabel { rect: at.name, node: id, id: label, shown, whole: name.to_string(), hovers: unread });
    true
}

pub(crate) fn name_field(paint: &egui::Painter, store: &Store, n: Obj, rect: Rect, z: f32) -> Option<(Rect, Type)> {
    let element = element_of(store, n, node::ELEMENT)?;
    let height = (STICK_NAME_LINE + 4.0) * z;
    let (width, top) = match Figure::of(store, element)? {
        Figure::Boundary => {
            let at = rect.min + (NAME_AT - vec2(4.0, 2.0)) * z;
            let size = vec2((rect.width() - 2.0 * (NAME_AT.x - 4.0) * z).max(LEAST_FIELD * z), (types::BOUNDARY_NAME.line + 4.0) * z);
            return Some((Rect::from_min_size(at, size), types::BOUNDARY_NAME.scaled(z)));
        }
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
