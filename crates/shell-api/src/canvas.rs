use std::collections::HashMap;
use std::sync::Arc;

use archforge_diagram::figure::{CardTitle, EndMark, Line, VALUE_GAP, VALUE_LEAD};
use archforge_diagram::grid::{Outline, Shape, bounds_of};
use archforge_diagram::{Depth, DiagramView, Grid, edge, node, point, style};
use archforge_mof::{Obj, Store, Uuid, Value};
use egui::{Pos2, Rect, Stroke, Vec2, pos2, vec2};
use serde_json::json;

use crate::cx::{Ctx, Request, Session};
use crate::i18n::{fmt, tr};
use crate::kinds::ExtraLabel;
use crate::ux::{self, Palette, Run, Type, types};

#[derive(Debug, Clone, Copy)]
pub struct View {
    pub origin: Pos2,
    pub pan: Vec2,
    pub zoom: f32,
}

impl View {
    pub fn to_screen(self, x: f64, y: f64) -> Pos2 {
        self.origin + self.pan + vec2(x as f32, y as f32) * self.zoom
    }
    pub fn rect(self, b: &archforge_diagram::Rect) -> Rect {
        Rect::from_min_size(self.to_screen(b.x, b.y), vec2(b.width as f32, b.height as f32) * self.zoom)
    }
    pub fn to_canvas(self, at: Pos2) -> (f64, f64) {
        let v = (at - self.origin - self.pan) / self.zoom;
        (v.x as f64, v.y as f64)
    }
}

pub fn nesting_route(owner: Rect, nested: Rect, radius: f32, others: &[Rect]) -> Option<(Vec<Pos2>, Pos2)> {
    if owner.intersects(nested) || !owner.is_finite() || !nested.is_finite() {
        return None;
    }
    let (x_lo, x_hi) = (owner.left().max(nested.left()), owner.right().min(nested.right()));
    let (y_lo, y_hi) = (owner.top().max(nested.top()), owner.bottom().min(nested.bottom()));
    let below = nested.top() >= owner.bottom();
    let right = nested.left() >= owner.right();
    let ring = |at: Pos2, dir: Vec2| (at + dir * radius, at + dir * 2.0 * radius);
    if x_hi - x_lo >= 2.0 * radius {
        let x = (x_lo + x_hi) / 2.0;
        let (from, to, dir) = if below {
            (pos2(x, owner.bottom()), pos2(x, nested.top()), vec2(0.0, 1.0))
        } else {
            (pos2(x, owner.top()), pos2(x, nested.bottom()), vec2(0.0, -1.0))
        };
        let (centre, start) = ring(from, dir);
        return Some((vec![start, to], centre));
    }
    if y_hi - y_lo >= 2.0 * radius {
        let y = (y_lo + y_hi) / 2.0;
        let (from, to, dir) = if right {
            (pos2(owner.right(), y), pos2(nested.left(), y), vec2(1.0, 0.0))
        } else {
            (pos2(owner.left(), y), pos2(nested.right(), y), vec2(-1.0, 0.0))
        };
        let (centre, start) = ring(from, dir);
        return Some((vec![start, to], centre));
    }
    let (x, y) = (nested.center().x, nested.center().y);
    let toward_x = if x >= owner.center().x { 1.0 } else { -1.0 };
    let toward_y = if y >= owner.center().y { 1.0 } else { -1.0 };
    let side = pos2(if toward_x > 0.0 { owner.right() } else { owner.left() }, owner.center().y);
    let end_v = pos2(x, if toward_y > 0.0 { nested.top() } else { nested.bottom() });
    let (c1, s1) = ring(side, vec2(toward_x, 0.0));
    let across_first = vec![s1, pos2(x, side.y), end_v];
    let foot = pos2(owner.center().x, if toward_y > 0.0 { owner.bottom() } else { owner.top() });
    let end_h = pos2(if toward_x > 0.0 { nested.left() } else { nested.right() }, y);
    let (c2, s2) = ring(foot, vec2(0.0, toward_y));
    let down_first = vec![s2, pos2(foot.x, y), end_h];
    let crossings = |points: &[Pos2]| points.windows(2).map(|w| others.iter().filter(|o| segment_crosses(**o, w[0], w[1])).count()).sum::<usize>();
    if crossings(&down_first) < crossings(&across_first) { Some((down_first, c2)) } else { Some((across_first, c1)) }
}

fn segment_crosses(r: Rect, a: Pos2, b: Pos2) -> bool {
    let inner = r.shrink(2.0);
    let seg = Rect::from_two_pos(a, b);
    inner.intersects(seg.expand(0.5))
}

pub fn exit_point(rect: Rect, toward: Pos2) -> Pos2 {
    let c = rect.center();
    let d = toward - c;
    if d == Vec2::ZERO || !d.is_finite() {
        return c;
    }
    let tx = if d.x.abs() > f32::EPSILON { (rect.width() / 2.0) / d.x.abs() } else { f32::INFINITY };
    let ty = if d.y.abs() > f32::EPSILON { (rect.height() / 2.0) / d.y.abs() } else { f32::INFINITY };
    let t = tx.min(ty);
    if t.is_finite() { c + d * t } else { c }
}

const LOOP_REACH: f32 = archforge_diagram::grid::LOOP_REACH as f32;
const LOOP_HALF: f32 = archforge_diagram::grid::LOOP_HALF as f32;
pub fn self_loop(rect: Rect, z: f32) -> Vec<Pos2> {
    let cy = rect.center().y;
    vec![
        pos2(rect.right(), cy - LOOP_HALF * z),
        pos2(rect.right() + LOOP_REACH * z, cy - LOOP_HALF * z),
        pos2(rect.right() + LOOP_REACH * z, cy + LOOP_HALF * z),
        pos2(rect.right(), cy + LOOP_HALF * z),
    ]
}

pub fn along(points: &[Pos2], t: f32) -> Pos2 {
    let total: f32 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if points.is_empty() {
        return Pos2::ZERO;
    }
    if total <= 0.0 || points.len() == 1 {
        return points[0];
    }
    let mut left = (total * t.clamp(0.0, 1.0)).max(0.0);
    for w in points.windows(2) {
        let len = (w[1] - w[0]).length();
        if left <= len {
            return w[0] + (w[1] - w[0]) * if len > 0.0 { left / len } else { 0.0 };
        }
        left -= len;
    }
    points[points.len() - 1]
}

pub fn mark_shape(mark: EndMark, tip: Pos2, back: Pos2, z: f32) -> (Vec2, Pos2, Vec2, f32) {
    let dir = if (tip - back).length() > f32::EPSILON { (tip - back).normalized() } else { vec2(0.0, -1.0) };
    let s = z.max(0.6);
    let (len, half) = match mark {
        EndMark::Triangle | EndMark::FilledTriangle => (12.0 * s, 7.5 * s),
        EndMark::HollowDiamond | EndMark::FilledDiamond => (20.0 * s, 6.0 * s),
        _ => (0.0, 6.0 * s),
    };
    (dir, tip - dir * len, vec2(-dir.y, dir.x) * half, len)
}

pub fn mark_outline(mark: EndMark, tip: Pos2, back: Pos2, z: f32) -> Vec<Pos2> {
    let (dir, base, side, len) = mark_shape(mark, tip, back, z);
    match mark {
        EndMark::Triangle | EndMark::FilledTriangle => vec![tip, base + side, base - side],
        EndMark::HollowDiamond | EndMark::FilledDiamond => {
            let middle = tip - dir * (len / 2.0);
            vec![tip, middle + side, base, middle - side]
        }
        EndMark::OpenArrow => {
            let back = tip - dir * 12.0 * z.max(0.6);
            vec![tip, back + side, back - side]
        }
        _ => Vec::new(),
    }
}

pub const END_HANDLE: f32 = 5.0;
const END_HANDLE_GAP: f32 = 3.0;

pub(crate) const END_HANDLE_HIT: f32 = 16.0;
const END_HANDLE_STEP: f32 = 0.5;
const END_HANDLE_STEPS: usize = 4096;

pub(crate) fn end_handle_at(points: &[Pos2], mark: EndMark, z: f32) -> Option<Pos2> {
    let (&tip, &next) = (points.first()?, points.get(1)?);
    let outline = mark_outline(mark, tip, next, z);
    let total: f32 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if outline.is_empty() || total <= 0.0 || !total.is_finite() {
        return None;
    }
    let limit = (total / 2.0 - END_HANDLE_HIT / 2.0).max(0.0);
    let clear = END_HANDLE + END_HANDLE_GAP;
    let steps = (limit / END_HANDLE_STEP).ceil().clamp(0.0, END_HANDLE_STEPS as f32) as usize;
    let at = (0..steps)
        .map(|i| i as f32 * END_HANDLE_STEP)
        .filter(|d| *d < limit)
        .chain(std::iter::once(limit))
        .map(|d| at_length(points, d))
        .find(|at| outside_by(&outline, *at) >= clear);
    Some(at.unwrap_or_else(|| at_length(points, limit)))
}

const END_HANDLE_TRIES: usize = 64;

pub fn end_handles_at(points: &[Pos2], marks: [EndMark; 2], z: f32) -> [Option<Pos2>; 2] {
    let backwards: Vec<Pos2> = points.iter().rev().copied().collect();
    let alone = [end_handle_at(points, marks[0], z), end_handle_at(&backwards, marks[1], z)];
    let (Some(&start), Some(&end)) = (points.first(), points.last()) else { return alone };
    let placed = [alone[0].unwrap_or(start), alone[1].unwrap_or(end)];
    let total: f32 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if handles_apart(placed[0], placed[1]) || points.len() < 2 || total <= 0.0 || !total.is_finite() {
        return alone;
    }
    let half = total / 2.0;
    let step = half / END_HANDLE_TRIES as f32;
    let clear = END_HANDLE + END_HANDLE_GAP;
    let places = |route: &[Pos2], mark: EndMark| -> Vec<(f32, Pos2, f32)> {
        let outline = route.get(1).map(|next| mark_outline(mark, route[0], *next, z)).unwrap_or_default();
        (0..=END_HANDLE_TRIES)
            .map(|i| {
                let d = i as f32 * step;
                let at = at_length(route, d);
                let short = if outline.is_empty() { 0.0 } else { (clear - outside_by(&outline, at)).max(0.0) };
                (d, at, short)
            })
            .collect()
    };
    let (first, second) = (places(points, marks[0]), places(&backwards, marks[1]));
    let mut best: Option<(f32, [(f32, Pos2); 2])> = None;
    let mut widest: Option<(f32, [(f32, Pos2); 2])> = None;
    for &(da, a, sa) in &first {
        for &(db, b, sb) in &second {
            let gap = (a.x - b.x).abs().max((a.y - b.y).abs());
            if widest.is_none_or(|(w, _)| gap > w) {
                widest = Some((gap, [(da, a), (db, b)]));
            }
            if handles_apart(a, b) {
                let cost = (sa + sb) * 1000.0 + (a - placed[0]).length() + (b - placed[1]).length();
                if best.is_none_or(|(c, _)| cost < c) {
                    best = Some((cost, [(da, a), (db, b)]));
                }
            }
        }
    }
    match best.or(widest) {
        Some((_, pair)) => pair.map(|(d, at)| (d > 0.0).then_some(at)),
        None => alone,
    }
}

fn handles_apart(a: Pos2, b: Pos2) -> bool {
    (a.x - b.x).abs().max((a.y - b.y).abs()) >= END_HANDLE_HIT + 1.0
}

fn at_length(points: &[Pos2], d: f32) -> Pos2 {
    let mut left = d.max(0.0);
    for w in points.windows(2) {
        let len = (w[1] - w[0]).length();
        if left <= len {
            return w[0] + (w[1] - w[0]) * if len > 0.0 { left / len } else { 0.0 };
        }
        left -= len;
    }
    points.last().copied().unwrap_or(Pos2::ZERO)
}

fn outside_by(outline: &[Pos2], at: Pos2) -> f32 {
    let n = outline.len();
    let edges = || (0..n).filter_map(|i| Some((*outline.get(i)?, *outline.get((i + 1) % n)?)));
    let cross = |(a, b): (Pos2, Pos2)| (b - a).x * (at - a).y - (b - a).y * (at - a).x;
    let inside = n >= 3 && (edges().all(|e| cross(e) >= 0.0) || edges().all(|e| cross(e) <= 0.0));
    if inside {
        return 0.0;
    }
    edges()
        .map(|(a, b)| {
            let ab = b - a;
            let t = if ab.length_sq() > 0.0 { ((at - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
            (at - (a + ab * t)).length()
        })
        .fold(f32::INFINITY, f32::min)
}

fn mark_extent(mark: EndMark, z: f32) -> (f32, f32) {
    let s = z.max(0.6);
    match mark {
        EndMark::Triangle | EndMark::FilledTriangle => (12.0 * s, 7.5 * s),
        EndMark::HollowDiamond | EndMark::FilledDiamond => (20.0 * s, 6.0 * s),
        EndMark::OpenArrow => (12.0 * s, 6.0 * s),
        _ => (0.0, 0.0),
    }
}

pub fn beside(end: Pos2, towards: Pos2, size: Vec2, z: f32, mark: EndMark) -> Pos2 {
    match beside_parts(end, towards, size, z, mark) {
        Some((d, n, along, reach)) => end + d * along + n * reach,
        None => end,
    }
}

fn beside_parts(end: Pos2, towards: Pos2, size: Vec2, z: f32, mark: EndMark) -> Option<(Vec2, Vec2, f32, f32)> {
    let d = towards - end;
    if d.length() <= f32::EPSILON || !d.is_finite() {
        return None;
    }
    let d = d.normalized();
    let normal = vec2(-d.y, d.x);
    let n = if d.x.abs() >= d.y.abs() {
        if normal.y >= 0.0 { normal } else { -normal }
    } else if normal.x >= 0.0 {
        normal
    } else {
        -normal
    };
    let (mark_len, mark_half) = mark_extent(mark, z);
    let reach = n.x.abs() * size.x / 2.0 + n.y.abs() * size.y / 2.0 + (6.0 * z).max(mark_half + 4.0 * z);
    let along = (d.x.abs() * size.x / 2.0 + d.y.abs() * size.y / 2.0 + mark_len + 8.0 * z).max(30.0 * z);
    Some((d, n, along, reach))
}

pub fn beside_pair(ends: [(Pos2, Pos2, Vec2, EndMark); 2], z: f32) -> [Pos2; 2] {
    let centres = ends.map(|(end, towards, size, mark)| beside(end, towards, size, z, mark));
    let rect = |c: Pos2, size: Vec2| Rect::from_center_size(c, size).expand(2.0 * z);
    let meet = |c: [Pos2; 2]| rect(c[0], ends[0].2).intersects(rect(c[1], ends[1].2));
    if !meet(centres) {
        return centres;
    }
    let span = (ends[1].0 - ends[0].0).length();
    let capped = ends.map(|(end, towards, size, mark)| match beside_parts(end, towards, size, z, mark) {
        Some((d, n, along, reach)) => {
            let half = d.x.abs() * size.x / 2.0 + d.y.abs() * size.y / 2.0;
            let room = (span / 2.0 - half - 4.0 * z).max(half);
            (end + d * along.min(room) + n * reach, end + d * along.min(room) - n * reach)
        }
        None => (end, end),
    });
    let first = [capped[0].0, capped[1].0];
    if !meet(first) {
        return first;
    }
    [capped[0].0, capped[1].1]
}

pub fn qualifier_boxes(
    paint: &egui::Painter,
    p: &Palette,
    line: &Line,
    nodes: [Option<Rect>; 2],
    points: &mut [Pos2],
    ink: egui::Color32,
    z: f32,
) -> (Vec<egui::Shape>, [Option<(Pos2, Rect)>; 2]) {
    let n = points.len();
    let (mut shapes, mut boxes) = (Vec::new(), [None, None]);
    if n < 2 {
        return (shapes, boxes);
    }
    let stroke = Stroke::new((1.0 * z).clamp(1.0, 2.0), ink);
    for (i, end) in line.ends.iter().enumerate() {
        let (Some(node), false) = (nodes[i], end.qualifiers.is_empty()) else { continue };
        let k = if i == 0 { 0 } else { n - 1 };
        let rows: Vec<_> = end.qualifiers.iter().map(|t| ux::galley(paint, t, types::SMALL.scaled(z), p.text, None)).collect();
        let width = rows.iter().map(|g| g.size().x).fold(0.0_f32, f32::max) + 16.0 * z;
        let height = rows.iter().map(|g| g.size().y).sum::<f32>() + 8.0 * z;
        let (rect, outer) = qualifier_place(node, points[k], vec2(width, height));
        boxes[i] = Some((points[k], rect));
        points[k] = outer;
        shapes.push(egui::Shape::rect_filled(rect, 1.0, p.surface));
        shapes.push(egui::Shape::rect_stroke(rect, 1.0, stroke, egui::StrokeKind::Inside));
        let mut y = rect.top() + 4.0 * z;
        for g in rows {
            let h = g.size().y;
            if !g.is_empty() {
                shapes.push(egui::Shape::galley(pos2(rect.left() + 8.0 * z, y), g, p.text.into()));
            }
            y += h;
        }
    }
    (shapes, boxes)
}

fn qualifier_place(node: Rect, tip: Pos2, size: Vec2) -> (Rect, Pos2) {
    let gaps = [(tip.x - node.left()).abs(), (tip.x - node.right()).abs(), (tip.y - node.top()).abs(), (tip.y - node.bottom()).abs()];
    let side = (0..4).min_by(|a, b| gaps[*a].total_cmp(&gaps[*b])).unwrap_or(1);
    let (w, h) = (size.x, size.y);
    match side {
        0 => (Rect::from_min_size(pos2(node.left() - w, tip.y - h / 2.0), size), pos2(node.left() - w, tip.y)),
        1 => (Rect::from_min_size(pos2(node.right(), tip.y - h / 2.0), size), pos2(node.right() + w, tip.y)),
        2 => (Rect::from_min_size(pos2(tip.x - w / 2.0, node.top() - h), size), pos2(tip.x, node.top() - h)),
        _ => (Rect::from_min_size(pos2(tip.x - w / 2.0, node.bottom()), size), pos2(tip.x, node.bottom() + h)),
    }
}

pub struct Surroundings<'a> {
    pub beside: f64,
    pub covered: &'a dyn Fn(Rect) -> bool,
    pub crossed: &'a dyn Fn(Rect) -> bool,
    pub words: &'a [Rect],
}

impl Surroundings<'_> {
    pub const ALONE: Surroundings<'static> = Surroundings { beside: 0.0, covered: &|_| false, crossed: &|_| false, words: &[] };
}

pub fn line_keyword(
    paint: &egui::Painter,
    p: &Palette,
    keyword: &str,
    points: &[Pos2],
    name: Option<Rect>,
    z: f32,
    around: &Surroundings<'_>,
) -> Rect {
    let g = ux::galley(paint, keyword, types::CAPTION.scaled(z), p.text_secondary, None);
    let rect = match name {
        Some(r) => Rect::from_min_size(pos2(r.center().x - g.size().x / 2.0, r.top() - g.size().y - 1.0 * z), g.size()),
        None => keyword_place(points, g.size(), z, around),
    };
    paint.galley(rect.min, g, p.text_secondary.into());
    rect
}

const KEYWORD_AT: [f32; 7] = [0.5, 0.4, 0.6, 0.3, 0.7, 0.2, 0.8];
const KEYWORD_STEPS: u8 = 12;
const KEYWORD_STEP: f32 = 8.0;
const BORDER: f64 = 4.0;

fn keyword_place(points: &[Pos2], size: Vec2, z: f32, around: &Surroundings<'_>) -> Rect {
    let place = |t: f32, far: f32| keyword_beside(points, size, z, (t, far), around.beside);
    let near: Vec<Rect> = KEYWORD_AT.into_iter().flat_map(|t| place(t, 0.0).take(2)).collect();
    let struck = |at: &Rect| points.windows(2).any(|leg| crosses(at.expand(2.0 * z), leg[0], leg[1]));
    let shown = |at: &Rect| !struck(at) && !(around.covered)(*at);
    let alone = |at: &Rect| !around.words.iter().any(|other| other.intersects(*at));
    if let Some(free) = near.iter().find(|at| shown(at) && alone(at) && !(around.crossed)(**at)) {
        return *free;
    }
    let seen: Vec<Rect> = near.iter().copied().filter(&shown).collect();
    if let Some(at) = seen.iter().find(|at| alone(at)) {
        return *at;
    }
    let mut over = seen.first().copied();
    let open = in_sight(points, z, around.covered);
    for far in (0..=KEYWORD_STEPS).map(|k| f32::from(k) * KEYWORD_STEP * z) {
        let mut crossed = None;
        for at in open.iter().flat_map(|t| place(*t, far)).filter(&shown) {
            if !alone(&at) {
                over.get_or_insert(at);
            } else if (around.crossed)(at) {
                crossed.get_or_insert(at);
            } else {
                return at;
            }
        }
        if let Some(at) = crossed {
            return at;
        }
    }
    over.unwrap_or(near[0])
}

fn in_sight(points: &[Pos2], z: f32, covered: &dyn Fn(Rect) -> bool) -> Vec<f32> {
    let length: f32 = points.windows(2).map(|leg| (leg[1] - leg[0]).length()).sum();
    let parts = (length / (4.0 * z)).clamp(2.0, 64.0) as u8;
    let share = |part: u8| f32::from(part) / f32::from(parts);
    let apart = (24.0 * z / length.max(f32::EPSILON)).max(0.05);
    let (mut open, mut first) = (Vec::new(), None);
    for part in 1..=parts {
        let seen = part < parts && !covered(Rect::from_center_size(along(points, share(part)), Vec2::splat(1.0)));
        if seen {
            first = first.or(Some(part));
        } else if let Some(from) = first.take() {
            let (middle, half) = ((share(from) + share(part - 1)) / 2.0, (share(part - 1) - share(from)) / 2.0);
            open.push(middle);
            let offs = (1_u8..).map(|k| f32::from(k) * apart).take_while(|off| *off <= half);
            open.extend(offs.flat_map(|off| [middle - off, middle + off]));
        }
    }
    open.sort_by(|a, b| (a - 0.5).abs().total_cmp(&(b - 0.5).abs()));
    if open.is_empty() { vec![0.5] } else { open }
}

fn keyword_beside(points: &[Pos2], size: Vec2, z: f32, (t, far): (f32, f32), beside: f64) -> impl Iterator<Item = Rect> + use<> {
    let run = along(points, t + 0.01) - along(points, t - 0.01);
    let d = if run.length() > f32::EPSILON { run.normalized() } else { vec2(1.0, 0.0) };
    let right = vec2(-d.y, d.x);
    let steep = d.y.abs() > d.x.abs();
    let usual = if steep { right.x > 0.0 } else { right.y < 0.0 };
    let outer = if beside == 0.0 { usual } else { beside > 0.0 };
    let n = if outer { right } else { -right };
    let level = if steep { vec2(n.x.signum(), 0.0) } else { vec2(0.0, n.y.signum()) };
    let (at, ways) = (along(points, t), if level == n { 2 } else { 4 });
    [n, -n, level, -level].into_iter().take(ways).map(move |n| {
        let reach = n.x.abs() * size.x / 2.0 + n.y.abs() * size.y / 2.0 + (6.0 + 2.0 * n.x.abs()) * z + far;
        Rect::from_center_size(at + n * reach, size)
    })
}

fn crosses(r: Rect, a: Pos2, b: Pos2) -> bool {
    let corner = |q: Pos2| (f64::from(q.x), f64::from(q.y));
    let area = archforge_diagram::Rect::new(f64::from(r.min.x), f64::from(r.min.y), f64::from(r.width()), f64::from(r.height()));
    Outline::whole(area).first_met(corner(a), corner(b)).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Pan,
    Place(&'static str),
    Connect(&'static str),
    Note,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapDrag {
    pub shown: Rect,
    pub scale: f32,
    pub origin: Pos2,
    pub grab: Vec2,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub text: String,
    pub until: u64,
    pub undo_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub tabs: Vec<Uuid>,
    pub active: Option<Uuid>,
    pub left: Vec<Uuid>,
    pub tool: Tool,
    pub pan: Vec2,
    pub zoom: f32,
    pub size: Vec2,
    pub whole_floor: f32,
    pub fit_pending: bool,
    pub centre_on: Option<Uuid>,
    pub reopen_pending: bool,
    pub minimap_open: bool,
    pub minimap_drag: Option<MinimapDrag>,
    pub grid: bool,
    pub key_status: bool,
    pub notice: Option<String>,
    pub refused_step: Option<String>,
    pub refused_steps: u64,
    pub refused_by_edit: bool,
    pub refused_edit_seen: bool,
    pub rename: Option<crate::editing::NodeRename>,
    pub gesture: Option<crate::editing::Gesture>,
    pub over: Option<Uuid>,
    pub menu: Option<crate::editing::ElementMenu>,
    pub focused: bool,
    pub popover: Option<&'static str>,
    pub menu_focus: Option<usize>,
    pub dismissing: bool,
    pub reuse: Option<crate::relationship_reuse::Chooser>,
    pub toast: Option<Toast>,
    pub note_edit: Option<crate::editing::NoteEdit>,
    pub skills: Vec<crate::skill_tab::Doc>,
    pub ends: Vec<EndText>,
    pub card_parts: Vec<CardPart>,
    pub card_labels: Vec<CardLabel>,
    pub kind_cards: Vec<(Uuid, &'static str)>,
    pub extra_labels: Vec<ExtraLabel>,
    pub moved_ends: Vec<(Pos2, Pos2)>,
    pub views: HashMap<Uuid, (Vec2, f32)>,
    pub effective: HashMap<Uuid, crate::effective::EffectiveView>,
    pub returns: HashMap<Uuid, Uuid>,
    pub leave_offer: Option<(Uuid, Uuid)>,
    pub source_choice: Option<crate::source_destination::Choice>,
    pub shown: Option<Uuid>,
    pub settled: u64,
    pub zoom_intent: f32,
    pub switched: Option<f64>,
    pub kept_grid: Option<KeptGrid>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EndText {
    pub edge: Uuid,
    pub end: u8,
    pub rect: Rect,
    pub anchor: Pos2,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardPart {
    pub rect: Rect,
    pub shape: Shape,
    pub node: Uuid,
    pub hover: Option<String>,
}

impl CardPart {
    pub fn contains(&self, at: Pos2) -> bool {
        let [left, top, right, bottom, x, y] = [self.rect.left(), self.rect.top(), self.rect.right(), self.rect.bottom(), at.x, at.y].map(f64::from);
        self.shape.contains(&archforge_diagram::Rect::new(left, top, right - left, bottom - top), x, y)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardLabel {
    pub rect: Rect,
    pub node: Uuid,
    pub id: String,
    pub shown: String,
    pub whole: String,
    pub hovers: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: None,
            left: Vec::new(),
            tool: Tool::Select,
            pan: Vec2::ZERO,
            zoom: 1.0,
            size: Vec2::ZERO,
            whole_floor: ZOOM_RANGE.0,
            fit_pending: false,
            centre_on: None,
            reopen_pending: false,
            minimap_open: true,
            minimap_drag: None,
            grid: true,
            key_status: true,
            notice: None,
            refused_step: None,
            refused_steps: 0,
            refused_by_edit: false,
            refused_edit_seen: false,
            rename: None,
            gesture: None,
            over: None,
            menu: None,
            focused: false,
            popover: None,
            menu_focus: None,
            dismissing: false,
            reuse: None,
            toast: None,
            note_edit: None,
            skills: Vec::new(),
            ends: Vec::new(),
            card_parts: Vec::new(),
            card_labels: Vec::new(),
            kind_cards: Vec::new(),
            extra_labels: Vec::new(),
            moved_ends: Vec::new(),
            views: HashMap::new(),
            effective: HashMap::new(),
            returns: HashMap::new(),
            leave_offer: None,
            source_choice: None,
            shown: None,
            settled: 0,
            zoom_intent: 0.0,
            switched: None,
            kept_grid: None,
        }
    }
}

impl State {
    pub fn say_refused_step(&mut self, words: Option<String>) {
        self.notice.clone_from(&words);
        self.refused_steps += u64::from(words.is_some());
        self.refused_step = words;
        (self.refused_by_edit, self.refused_edit_seen) = (false, false);
    }

    pub fn notice_is_refused_step(&self) -> bool {
        self.notice.is_some() && self.notice == self.refused_step
    }

    pub fn tabs_by_recency(&self) -> Vec<Uuid> {
        let mut order: Vec<Uuid> = Vec::with_capacity(self.tabs.len());
        for t in self.active.iter().chain(&self.left).chain(&self.tabs) {
            if self.tabs.contains(t) && !order.contains(t) {
                order.push(*t);
            }
        }
        order
    }

    pub fn connecting(&self) -> bool {
        matches!(self.tool, Tool::Connect(_))
    }

    pub fn start_line(&mut self, gesture: crate::editing::Gesture) {
        (self.notice, self.gesture) = (None, Some(gesture));
    }

    pub fn inspecting_effective(&self) -> bool {
        let shown = self.active.and_then(|tab| self.effective.get(&tab));
        shown.is_some_and(|v| matches!(v.showing, crate::effective::Showing::Effective { .. }))
    }
}

pub fn hex(c: ux::Colour) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

pub struct Drawing<'a> {
    pub p: &'a Palette,
    pub store: &'a Store,
    pub view: &'a View,
    pub selection: &'a [Obj],
    pub overrides: &'a std::collections::BTreeMap<Uuid, Rect>,
    pub key_status: bool,
    pub looking_only: bool,
    pub renaming: Option<Uuid>,
    pub problems: &'a std::collections::BTreeMap<Obj, Vec<String>>,
    pub diagram: Obj,
    pub notations: &'a archforge_diagram::ProjectView,
    pub kind: Option<&'static dyn crate::kinds::DiagramKind>,
    pub kinds: &'a [&'static dyn crate::kinds::DiagramKind],
    pub grid: &'a Grid,
    pub spreads: Option<std::collections::HashMap<Obj, archforge_diagram::route::Lane>>,
    pub drawn: std::collections::HashMap<Obj, (archforge_diagram::Rect, Rect)>,
    pub moved: archforge_diagram::grid::Figures,
    pub hovered: Option<Obj>,
    pub end_drag: Option<(Uuid, u8, Pos2)>,
    pub segment_drag: Option<(Uuid, Vec<(f64, f64)>)>,
    pub ends: std::cell::RefCell<Vec<EndText>>,
    pub moved_ends: std::cell::RefCell<Vec<(Pos2, Pos2)>>,
    pub draft: Option<(Obj, usize, Option<usize>)>,
    pub rename_text: Option<&'a str>,
    pub parts: std::cell::RefCell<Vec<CardPart>>,
    pub labels: std::cell::RefCell<Vec<CardLabel>>,
    pub kind_cards: std::cell::RefCell<Vec<(Uuid, &'static str)>>,
    pub label_drag: Option<(Uuid, Vec2)>,
    pub words: std::cell::RefCell<Vec<Rect>>,
}

impl Drawing<'_> {
    pub fn node_rect(&self, n: Obj) -> Rect {
        match (self.drawn.get(&n), self.grid.rect(n)) {
            (Some((_, on_screen)), _) => *on_screen,
            (None, Some(at)) => self.view.rect(&at),
            (None, None) => node_rect(self.store, self.notations, self.view, self.overrides, n),
        }
    }

    pub fn model_rect(&self, n: Obj) -> archforge_diagram::Rect {
        match (self.drawn.get(&n), self.grid.rect(n)) {
            (Some((at, _)), _) => *at,
            (None, Some(at)) => at,
            (None, None) => model_rect(self.store, self.notations, self.view, self.overrides, n),
        }
    }

    pub fn outline(&self, n: Obj) -> Outline {
        self.grid.outline(n).filter(|_| !self.drawn.contains_key(&n)).cloned().unwrap_or_else(|| {
            let at = self.model_rect(n);
            self.notations.node_outline(self.store, n, &at).unwrap_or(Outline::whole(at))
        })
    }

    pub fn boxes(&self) -> impl Iterator<Item = (Obj, archforge_diagram::Rect)> + '_ {
        self.grid.nodes().map(|(n, at)| (n, self.drawn.get(&n).map_or(at, |(previewed, _)| *previewed)))
    }

    pub fn spread(&self, e: Obj) -> archforge_diagram::route::Lane {
        match &self.spreads {
            Some(spreads) => spreads.get(&e).copied(),
            None => self.grid.spread(e),
        }
        .unwrap_or_default()
    }

    fn on_canvas(&self, area: Rect) -> archforge_diagram::Rect {
        let ((x, y), (right, bottom)) = (self.view.to_canvas(area.min), self.view.to_canvas(area.max));
        archforge_diagram::Rect::new(x, y, right - x, bottom - y)
    }

    pub fn covered(&self, e: Obj) -> impl Fn(Rect) -> bool + '_ {
        let ends = [edge::SOURCE, edge::TARGET].map(|end| element_of(self.store, e, end));
        let around = move |n: Obj, at: &archforge_diagram::Rect, area: &archforge_diagram::Rect| {
            if self.grid.depth(n) == Depth::Ground {
                let corners = [(area.x - BORDER, area.y - BORDER), (area.x + area.width + BORDER, area.y + area.height + BORDER)];
                return corners.iter().all(|(x, y)| at.contains(*x, *y));
            }
            let holds = |(x, y): (f64, f64)| at.contains(x, y);
            !ends.contains(&Some(n)) && ends.iter().flatten().all(|end| holds(self.model_rect(*end).center()))
        };
        move |area| {
            let area = self.on_canvas(area);
            self.grid.any_figure_in(&area, |n, at| !self.drawn.contains_key(&n) && !around(n, at, &area))
                || self.moved.any_in(&area, |n, at| !around(n, at, &area))
        }
    }

    pub fn crossed(&self, e: Obj, area: Rect) -> bool {
        let moved = |line: Obj| {
            [edge::SOURCE, edge::TARGET].iter().any(|end| element_of(self.store, line, *end).is_some_and(|n| self.drawn.contains_key(&n)))
        };
        self.grid.any_line_in(&self.on_canvas(area), |line| line != e && !moved(line))
    }

    pub fn kinds_asked(&self) -> impl Iterator<Item = &'static dyn crate::kinds::DiagramKind> + '_ {
        let own = self.kind;
        own.into_iter().chain(self.kinds.iter().copied().filter(move |k| own.is_none_or(|o| o.kind() != k.kind())))
    }
}

pub const ZOOM_RANGE: (f32, f32) = (0.1, 4.0);
pub const ZOOM_STEP: f32 = 1.25;
pub const FIT_LEAST: f32 = 0.01;
const FIT_MARGIN: f32 = 48.0;
pub const TOAST_FRAMES: u64 = 300;
pub const CARD_HEADER: f32 = archforge_diagram::figure::CARD_HEADER;
pub const CARD_FIRST_ROW: f32 = archforge_diagram::figure::CARD_FIRST_ROW;
pub const CARD_ROW: f32 = archforge_diagram::figure::CARD_ROW;
pub const COMPARTMENT_GAP: f32 = archforge_diagram::figure::COMPARTMENT_GAP;
const COMPARTMENT_TOP: f32 = CARD_FIRST_ROW - CARD_HEADER;
pub const CARD_INSET: f32 = archforge_diagram::figure::CARD_INSET;
pub const CARD_TEXT: f32 = archforge_diagram::figure::CARD_TEXT;
const FOREIGN_ALPHA: f32 = 0.6;
pub const DETAIL_ZOOM: f32 = 0.5;

pub fn keep_left_view(state: &mut State) {
    let Some(from) = state.active else { return };
    state.left.retain(|t| *t != from && state.tabs.contains(t));
    state.left.insert(0, from);
    if state.shown == Some(from) {
        state.views.insert(from, (state.pan, state.zoom));
    }
}

pub fn settle_view(state: &mut State, next: Option<Uuid>) {
    let drawn = state.active.is_some() && state.shown == state.active;
    state.shown = None;
    if state.active == next {
        return;
    }
    if state.connecting() {
        state.tool = Tool::Select;
    }
    let new = next.is_some_and(|n| !state.tabs.contains(&n));
    state.settled = state.settled.wrapping_add(1);
    match next.and_then(|n| state.views.get(&n).copied()) {
        Some((pan, zoom)) if !new || !drawn => (state.pan, state.zoom, state.fit_pending) = (pan, zoom, false),
        _ => state.fit_pending = true,
    }
}

pub fn open_cx(cx: &mut Ctx, id: Uuid) {
    keep_left_view(cx.canvas);
    cx.requests.push(Request::HideVersionDetails);
    if cx.session.as_ref().is_some_and(|s| crate::skill_tab::is_skill(s.doc(), id)) {
        crate::skill_tab::open_cx(cx, id);
        return;
    }
    if cx.canvas.active != Some(id) {
        cx.canvas.notice = None;
    }
    if let Err(e) = crate::panels::run_cx(cx, "view.open-diagram", json!({ "diagram": id.to_string() })) {
        cx.canvas.notice = Some(e);
        return;
    }
    crate::editing::select_cx(cx, vec![id]);
    settle_view(cx.canvas, Some(id));
    if !cx.canvas.tabs.contains(&id) {
        cx.canvas.tabs.push(id);
    }
    cx.canvas.active = Some(id);
}

pub fn real(store: &Store, o: Obj, prop: archforge_mof::PropId) -> f64 {
    match store.get(o, prop) {
        Ok(Value::Real(v)) if v.is_finite() => v,
        _ => 0.0,
    }
}

pub fn string(store: &Store, o: Obj, prop: archforge_mof::PropId) -> String {
    store.get(o, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

pub fn refs(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|r| store.is_alive(*r)).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    pub fill: Option<ux::Colour>,
    pub stroke: Option<ux::Colour>,
    pub text: Option<ux::Colour>,
    pub width: Option<f32>,
}

pub fn colour(hex: &str) -> Option<ux::Colour> {
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    Some(crate::ux::data_colour(byte(0)?, byte(2)?, byte(4)?))
}

pub fn ink_for(fill: ux::Colour) -> &'static Palette {
    let luma = 0.2126 * fill.r() as f32 + 0.7152 * fill.g() as f32 + 0.0722 * fill.b() as f32;
    ux::palette(luma < 140.0)
}

pub fn look_of(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Look {
    let Some(s) = element_of(store, o, prop) else { return Look::default() };
    let c = |p| colour(&string(store, s, p));
    let width = real(store, s, style::LINE) as f32;
    Look { fill: c(style::FILL), stroke: c(style::STROKE), text: c(style::TEXT), width: (width > 0.0 && width.is_finite()).then_some(width) }
}

pub fn element_of(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|e| store.is_alive(*e))
}

pub fn diagram_bounds(store: &Store, notations: &archforge_diagram::ProjectView, d: Obj) -> Option<Rect> {
    diagram_cards(store, notations, d).reduce(Rect::union)
}

pub fn grid_bounds(grid: &Grid) -> Option<Rect> {
    grid_cards(grid).reduce(Rect::union)
}

pub fn grid_cards(grid: &Grid) -> impl Iterator<Item = Rect> + '_ {
    finite(grid.nodes().map(|(_, b)| b))
}

pub fn diagram_cards<'a>(store: &'a Store, notations: &'a archforge_diagram::ProjectView, d: Obj) -> impl Iterator<Item = Rect> + 'a {
    finite(archforge_diagram::grid::drawn_nodes(store, notations, d).map(|(_, b)| b))
}

fn finite(boxes: impl Iterator<Item = archforge_diagram::Rect>) -> impl Iterator<Item = Rect> {
    boxes.map(|b| Rect::from_min_size(pos2(b.x as f32, b.y as f32), vec2(b.width as f32, b.height as f32))).filter(Rect::is_finite)
}

pub fn zoom_out_floor(state: &State) -> f32 {
    state.whole_floor.min(ZOOM_RANGE.0).min(state.zoom)
}

fn zoom_about(state: &mut State, factor: f32, at: Vec2) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let new = (state.zoom * factor).clamp(zoom_out_floor(state), ZOOM_RANGE.1);
    let ratio = new / state.zoom;
    state.pan = at - (at - state.pan) * ratio;
    state.zoom = new;
}

pub fn zoom_by(state: &mut State, factor: f32, at: Vec2) {
    zoom_about(state, factor, at);
    state.zoom_intent = if state.zoom_intent == 0.0 { factor } else { state.zoom_intent * factor };
}

fn whole_zoom(size: Vec2, bounds: Option<Rect>) -> Option<f32> {
    let b = bounds.filter(|b| b.width() > 0.0 && b.height() > 0.0)?;
    let room = (size - Vec2::splat(2.0 * FIT_MARGIN)).max(Vec2::splat(1.0));
    Some((room.x / b.width()).min(room.y / b.height()).min(1.0))
}

pub fn fit(state: &mut State, size: Vec2, bounds: Option<Rect>, cards: impl IntoIterator<Item = Rect>, least: f32) {
    match (bounds, whole_zoom(size, bounds)) {
        (Some(b), Some(z)) => {
            let z = z.max(least);
            state.zoom = z;
            state.pan = size / 2.0 - shown_at_centre(size / z, b, cards).to_vec2() * z;
        }
        _ => {
            state.zoom = 1.0;
            state.pan = Vec2::ZERO;
        }
    }
    if !state.pan.is_finite() {
        state.pan = Vec2::ZERO;
    }
}

fn shown_at_centre(room: Vec2, b: Rect, cards: impl IntoIterator<Item = Rect>) -> Pos2 {
    let (middle, wide, tall) = (b.center(), b.width() > room.x, b.height() > room.y);
    if !wide && !tall {
        return middle;
    }
    let away = |c: &Rect| {
        let d = c.center() - middle;
        vec2(if wide { d.x } else { 0.0 }, if tall { d.y } else { 0.0 }).length_sq()
    };
    let fits = |c: &Rect| c.width() <= room.x && c.height() <= room.y;
    let nearest = cards.into_iter().filter(fits).min_by(|a, b| away(a).total_cmp(&away(b))).map_or(middle, |c| c.center());
    pos2(if wide { nearest.x } else { middle.x }, if tall { nearest.y } else { middle.y })
}

pub fn whole_diagram_floor(size: Vec2, bounds: Option<Rect>) -> f32 {
    whole_zoom(size, bounds).map_or(ZOOM_RANGE.0, |z| z.max(FIT_LEAST).min(ZOOM_RANGE.0))
}

pub fn fit_whole(state: &mut State, size: Vec2, bounds: Option<Rect>, cards: impl IntoIterator<Item = Rect>) {
    state.whole_floor = whole_diagram_floor(size, bounds);
    fit(state, size, bounds, cards, FIT_LEAST);
    if whole_zoom(size, bounds).is_some_and(|z| z < FIT_LEAST) {
        let least = format!("{}", (FIT_LEAST * 100.0).round());
        state.notice =
            Some(fmt(&tr("This diagram is too large to show whole even at {n} %, so what is nearest its middle is shown."), &[("n", &least)]));
    }
}

pub fn grid(store: &Store, notations: &archforge_diagram::ProjectView, d: Obj) -> Grid {
    Grid::build_drawn(store, notations, d)
}

pub fn node_rect(
    store: &Store,
    notations: &archforge_diagram::ProjectView,
    view: &View,
    overrides: &std::collections::BTreeMap<Uuid, Rect>,
    n: Obj,
) -> Rect {
    let mut rect = store.uuid(n).ok().and_then(|id| overrides.get(&id).copied()).unwrap_or_else(|| view.rect(&bounds_of(store, n)));
    let drawn = archforge_diagram::grid::drawn_height(store, notations, n, f64::from(rect.height()), f64::from(view.zoom));
    rect.max.y = rect.top() + drawn as f32;
    rect
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridKey {
    history: u64,
    changes: u64,
    diagram: Obj,
}

#[derive(Clone)]
pub struct KeptGrid {
    key: GridKey,
    grid: Arc<Grid>,
}

impl KeptGrid {
    pub fn grid(&self) -> &Arc<Grid> {
        &self.grid
    }
}

impl std::fmt::Debug for KeptGrid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeptGrid").field("key", &self.key).finish_non_exhaustive()
    }
}

impl PartialEq for KeptGrid {
    fn eq(&self, other: &KeptGrid) -> bool {
        self.key == other.key && Arc::ptr_eq(&self.grid, &other.grid)
    }
}

pub fn kept_grid(state: &mut State, session: &Session, d: Obj) -> Arc<Grid> {
    let key = grid_key(session, d);
    match &state.kept_grid {
        Some(kept) if kept.key == key => Arc::clone(&kept.grid),
        _ => {
            let notations = archforge_diagram::ProjectView::new(session.view().notations());
            let built = Arc::new(grid(session.doc(), &notations, d));
            state.kept_grid = Some(KeptGrid { key, grid: Arc::clone(&built) });
            built
        }
    }
}

pub fn current_grid(state: &State, session: &Session, d: Obj) -> Arc<Grid> {
    match &state.kept_grid {
        Some(kept) if kept.key == grid_key(session, d) => Arc::clone(&kept.grid),
        _ => Arc::new(grid(session.doc(), &archforge_diagram::ProjectView::new(session.view().notations()), d)),
    }
}

fn grid_key(session: &Session, d: Obj) -> GridKey {
    GridKey { history: session.history(), changes: session.doc().changes(), diagram: d }
}

pub fn drawn_node(
    store: &Store,
    notations: &archforge_diagram::ProjectView,
    view: &View,
    overrides: &std::collections::BTreeMap<Uuid, Rect>,
    grid: &Grid,
    n: Obj,
) -> (archforge_diagram::Rect, Rect) {
    match store.uuid(n).ok().and_then(|id| overrides.get(&id).copied()) {
        None => {
            let at = grid.rect(n).unwrap_or_else(|| archforge_diagram::grid::drawn_bounds(store, notations, n));
            (at, view.rect(&at))
        }
        Some(preview) => {
            let at = model_rect(store, notations, view, overrides, n);
            let mut on_screen = preview;
            if at.height > f64::from(preview.height() / view.zoom) {
                on_screen.max.y = preview.top() + (at.height * f64::from(view.zoom)) as f32;
            }
            (at, on_screen)
        }
    }
}

pub fn model_rect(
    store: &Store,
    notations: &archforge_diagram::ProjectView,
    view: &View,
    overrides: &std::collections::BTreeMap<Uuid, Rect>,
    n: Obj,
) -> archforge_diagram::Rect {
    match store.uuid(n).ok().and_then(|id| overrides.get(&id)) {
        Some(r) => {
            let (x, y) = view.to_canvas(r.min);
            let height = archforge_diagram::grid::drawn_height(store, notations, n, f64::from(r.height() / view.zoom), 1.0);
            archforge_diagram::Rect::new(x, y, f64::from(r.width() / view.zoom), height)
        }
        None => archforge_diagram::grid::drawn_bounds(store, notations, n),
    }
}

pub fn card_palette(p: &Palette, store: &Store, n: Obj, elsewhere: bool, plain: bool, z: f32) -> (Palette, f32) {
    look_palette(p, look_of(store, n, node::STYLE), elsewhere, plain, z)
}

pub fn look_palette(p: &Palette, look: Look, elsewhere: bool, plain: bool, z: f32) -> (Palette, f32) {
    let dim = |c: ux::Colour| if elsewhere { c.gamma_multiply(FOREIGN_ALPHA) } else { c };
    let ink: &Palette = match look.fill {
        Some(f) => ink_for(f),
        None => p,
    };
    let (fill, edge, eyebrow, line) =
        if plain { (p.surface, p.border, ink.text_secondary, p.border) } else { (p.card, p.card_edge, ink.card_ink, p.card_line) };
    let palette = Palette {
        card: dim(look.fill.unwrap_or(fill)),
        card_edge: dim(look.stroke.unwrap_or(edge)),
        card_ink: dim(eyebrow),
        card_line: dim(look.stroke.map_or(line, |c| c.gamma_multiply(0.5))),
        text: dim(look.text.unwrap_or(ink.text)),
        text_muted: dim(ink.text_muted),
        text_secondary: dim(ink.text_secondary),
        ..*p
    };
    (palette, look.width.map_or(1.0, |w| (w * z).max(1.0)))
}

pub const PACKAGE_TAB_HEIGHT: f32 = 22.0;
pub const PACKAGE_TAB_PAD: f32 = 12.0;
const PACKAGE_TAB_MIN: f32 = 56.0;
pub const PACKAGE_TAB_EMPTY: f32 = 32.0;

pub fn package_tab(paint: &egui::Painter, rect: Rect, name: &str, z: f32, ink: ux::Colour) -> (Rect, std::sync::Arc<egui::Galley>, bool) {
    let ty = types::SMALL_STRONG.scaled(z);
    let pad = PACKAGE_TAB_PAD * z;
    let whole = ux::galley(paint, name, ty, ink, None);
    let room = (rect.width() - 2.0 * pad).max(0.0);
    let cut = whole.size().x > room;
    let shown = if cut { ux::galley(paint, name, ty, ink, Some(room)) } else { whole };
    let width = (shown.size().x + 2.0 * pad).max(PACKAGE_TAB_MIN * z).min(rect.width().max(0.0));
    let tab = Rect::from_min_size(pos2(rect.left(), rect.top() - (PACKAGE_TAB_HEIGHT - 1.0) * z), vec2(width, PACKAGE_TAB_HEIGHT * z));
    (tab, shown, cut)
}

pub fn package_frame(paint: &egui::Painter, p: &Palette, rect: Rect, tab: Rect, z: f32, border: f32, tab_edge: ux::Colour, elsewhere: bool) {
    paint.rect_filled(tab, 5.0 * z, p.card);
    paint.rect_stroke(tab, 5.0 * z, Stroke::new(border, tab_edge), egui::StrokeKind::Inside);
    paint.rect_filled(rect, 6.0 * z, p.card);
    if elsewhere {
        dashed_rect(paint, rect, Stroke::new(border, p.card_edge), 4.0 * z, 3.0 * z);
    } else {
        paint.rect_stroke(rect, 6.0 * z, Stroke::new(border, p.card_edge), egui::StrokeKind::Inside);
    }
    paint.rect_filled(Rect::from_min_max(pos2(tab.left() + border, rect.top() - z), pos2(tab.right() - border, rect.top() + border)), 0.0, p.card);
}

pub struct TitleLine {
    galley: std::sync::Arc<egui::Galley>,
    pub cut: bool,
    ty: Type,
    inks: [ux::Colour; 2],
    split: Option<f32>,
    value: Option<(std::sync::Arc<egui::Galley>, Vec2)>,
}

pub fn line_title(paint: &egui::Painter, d: &Drawing<'_>, edge: Obj, points: &[Pos2], title: &CardTitle) -> Option<Rect> {
    let (p, z) = (d.p, d.view.zoom);
    let lay = |room| title_line(paint, title, types::SMALL.scaled(z), p, false, room);
    let whole = lay(f32::INFINITY);
    let (middle, height) = (along(points, 0.5), whole.size().y);
    let upright = {
        let v = along(points, 0.51) - along(points, 0.49);
        v.y.abs() > v.x.abs()
    };
    let room = if upright {
        let start = middle.x + 8.0 * z;
        room_beside(d, edge, start, (middle.y - height / 2.0, middle.y + height / 2.0), 6.0 * z, false)
    } else {
        room_beside(d, edge, middle.x, (middle.y - height - 6.0 * z, middle.y - 6.0 * z), 6.0 * z, true)
    };
    let fitted = if whole.size().x <= room { whole } else { lay(room) };
    if fitted.cut && room < 3.0 * types::SMALL.scaled(z).size {
        return None;
    }
    let size = fitted.size();
    let offset = if upright { vec2(8.0 * z, -size.y / 2.0) } else { vec2(-size.x / 2.0, -size.y - 6.0 * z) };
    Some(fitted.paint(paint, middle + offset))
}

pub fn room_beside(d: &Drawing<'_>, edge: Obj, x: f32, (top, bottom): (f32, f32), gap: f32, centred: bool) -> f32 {
    let mut room = f32::INFINITY;
    for end in [archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET] {
        let Some(node) = d.store.get(edge, end).ok().and_then(|v| v.as_ref()) else { continue };
        let card = d.node_rect(node).expand(gap);
        if card.bottom() < top || card.top() > bottom {
            continue;
        }
        let behind = card.max.x <= x;
        let way = if behind { x - card.max.x } else { (card.min.x - x).max(0.0) };
        room = room.min(match (centred, behind) {
            (false, true) => f32::INFINITY,
            (false, false) => way,
            (true, _) => 2.0 * way,
        });
    }
    room
}

pub fn title_line(painter: &egui::Painter, title: &CardTitle, ty: Type, p: &Palette, slanted: bool, room: f32) -> TitleLine {
    let Some(value) = title.value() else { return title_alone(painter, title, ty, p, slanted, room) };
    let small = Type { semibold: false, ..types::SMALL.scaled(ty.size / types::SECTION.size) };
    let gap = VALUE_GAP * ty.size;
    let written = format!("{VALUE_LEAD}{value}");
    let set = |width: f32| ux::galley(painter, &written, small, p.text_secondary, Some(width.max(0.0)));
    let whole = ux::galley(painter, &written, small, p.text_secondary, None);
    let title_room = (room - gap - glyphs_end(&whole)).max(least_title(painter, title, ty, p, slanted));
    let line = title_alone(painter, title, ty, p, slanted, title_room);
    let left = room - gap - glyphs_end(&line.galley);
    let shows_past_lead =
        |g: &egui::Galley| g.rows.first().is_some_and(|r| r.glyphs.iter().filter(|glyph| glyph.chr != '…').count() > VALUE_LEAD.chars().count());
    let mut cuts = std::iter::once(whole).chain([left, (left - 0.5).floor()].into_iter().map(set));
    let Some(shown) = cuts.find(|g| glyphs_end(g) <= left && shows_past_lead(g)) else {
        return TitleLine { cut: true, ..title_alone(painter, title, ty, p, slanted, room) };
    };
    let baseline = |g: &egui::Galley| g.rows.first().and_then(|r| r.glyphs.first().map(|glyph| r.pos.y + glyph.pos.y)).unwrap_or(0.0);
    let at = vec2(glyphs_end(&line.galley) + gap, baseline(&line.galley) - baseline(&shown));
    TitleLine { cut: line.cut || shown.elided, value: Some((shown, at)), ..line }
}

fn glyphs_end(g: &egui::Galley) -> f32 {
    g.rows.first().and_then(|r| r.glyphs.last()).map_or(0.0, |glyph| glyph.max_x())
}

fn least_title(painter: &egui::Painter, title: &CardTitle, ty: Type, p: &Palette, slanted: bool) -> f32 {
    let parts = title.parts();
    let own = parts.iter().take_while(|part| part.own).count();
    let run = |text, own: bool, part_slanted: bool| Run {
        text,
        ty: Type { semibold: own && ty.semibold, ..ty },
        color: if own { p.text } else { p.text_secondary },
        slanted: slanted || part_slanted,
    };
    let runs: Vec<Run<'_>> =
        (own > 0).then(|| run("…", true, false)).into_iter().chain(parts.iter().skip(own).map(|part| run(part.text, false, part.slanted))).collect();
    glyphs_end(&ux::laid_out(painter, &runs, None, 1, true))
}

fn title_alone(painter: &egui::Painter, title: &CardTitle, ty: Type, p: &Palette, slanted: bool, room: f32) -> TitleLine {
    let inks = [p.text, p.text_secondary];
    let parts = title.parts();
    let runs: Vec<Run<'_>> = parts
        .iter()
        .map(|part| Run {
            text: part.text,
            ty: Type { semibold: part.own && ty.semibold, ..ty },
            color: inks[usize::from(!part.own)],
            slanted: slanted || part.slanted,
        })
        .collect();
    let instance = matches!(title, CardTitle::Instance { .. });
    let lay = |runs: &[Run<'_>], width: Option<f32>| ux::laid_out(painter, runs, width, 1, instance);
    let whole = lay(&runs, Some(room));
    let cut = whole.elided || whole.size().x > room;
    let line = |galley, cut, split| TitleLine { galley, cut, ty, inks, split, value: None };
    if !instance {
        return line(whole, cut, None);
    }
    let end = glyphs_end;
    let own = parts.iter().take_while(|part| part.own).count();
    let (name, rest) = runs.split_at(own);
    let (Some(named), false) = (name.first(), rest.is_empty()) else {
        return line(whole, cut, Some(if rest.is_empty() { f32::INFINITY } else { 0.0 }));
    };
    if cut {
        let left = room - end(&lay(rest, None));
        let shorter = [left, (left - 0.5).floor(), (left - 1.5).floor()]
            .into_iter()
            .map(|width| lay(name, Some(width)))
            .chain(std::iter::once_with(|| lay(&[Run { text: "…", ..*named }], None)));
        let set_again = shorter.map(|short| {
            let text: String = short.rows.iter().flat_map(|r| &r.glyphs).map(|glyph| glyph.chr).collect();
            let joined: Vec<Run<'_>> = std::iter::once(Run { text: &text, ..*named }).chain(rest.iter().copied()).collect();
            (lay(&joined, None), text != named.text, end(&short))
        });
        if let Some((joined, cut, split)) = set_again.into_iter().find(|(joined, ..)| end(joined) <= room) {
            return line(joined, cut, Some(split));
        }
    }
    let split = end(&lay(name, None));
    let glyphs = |g: &egui::Galley| g.rows.first().map_or(0, |r| r.glyphs.len());
    let in_name = whole.elided && glyphs(&whole) <= glyphs(&lay(name, None));
    line(whole, cut, Some(if in_name { f32::INFINITY } else { split }))
}

impl TitleLine {
    pub fn size(&self) -> Vec2 {
        let own = self.galley.size();
        self.value.as_ref().map_or(own, |(g, at)| vec2(at.x + g.size().x, own.y.max(at.y + g.size().y)))
    }

    pub fn paint(self, painter: &egui::Painter, at: Pos2) -> Rect {
        let rect = Rect::from_min_size(at, self.size());
        let [own, rest] = self.inks;
        if let Some((value, from)) = self.value {
            painter.galley(at + from, value, rest.into());
        }
        if let Some(split) = self.split {
            ux::underline_split(painter, at, &self.galley, self.ty, split, own, rest);
        }
        painter.galley(at, self.galley, own.into());
        rect
    }
}

pub fn name_from_afar(inner: &egui::Painter, title: &CardTitle, rect: Rect, z: f32, p: &Palette) -> (Rect, bool) {
    let room = (rect.width() - 2.0 * CARD_INSET * z).max(0.0);
    let line = title_alone(inner, title, types::SECTION.scaled(z.max(DETAIL_ZOOM)), p, false, room);
    let (at, cut) = (Rect::from_center_size(rect.center(), line.size()), line.cut);
    (line.paint(inner, at.min), cut)
}

pub fn row_at(card: &archforge_diagram::figure::Card, y: f32) -> Option<usize> {
    slots(card).into_iter().filter(|(_, s, _)| matches!(s, Slot::Row(_))).position(|(top, _, _)| (top - 4.0..top - 4.0 + CARD_ROW).contains(&y))
}

pub fn slots(card: &archforge_diagram::figure::Card) -> Vec<(f32, Slot<'_>, usize)> {
    let mut out = Vec::new();
    let mut at = 0.0_f32;
    for (c, rows) in card.compartments.iter().enumerate() {
        if c > 0 {
            at += COMPARTMENT_GAP;
            out.push((CARD_FIRST_ROW + at * CARD_ROW - COMPARTMENT_TOP, Slot::Line, c));
        }
        if rows.is_empty() && card.compartments.len() > 1 {
            out.push((CARD_FIRST_ROW + at * CARD_ROW, Slot::Empty, c));
            at += 1.0;
        }
        for row in rows {
            out.push((CARD_FIRST_ROW + at * CARD_ROW, Slot::Row(row), c));
            at += 1.0;
        }
    }
    out
}

pub fn row_top(card: &archforge_diagram::figure::Card, index: usize) -> Option<f32> {
    slots(card).into_iter().filter(|(_, s, _)| matches!(s, Slot::Row(_))).nth(index).map(|(top, _, _)| top)
}

pub fn compartment_top(card: &archforge_diagram::figure::Card, c: usize) -> Option<f32> {
    slots(card).into_iter().find(|(_, s, at)| *at == c && !matches!(s, Slot::Line)).map(|(top, _, _)| top)
}

pub fn card_height(card: &archforge_diagram::figure::Card) -> f32 {
    card.height()
}

pub fn with_draft(card: &mut archforge_diagram::figure::Card, compartment: usize, row: Option<usize>) {
    match row {
        None => {
            if let Some(rows) = card.compartments.get_mut(compartment) {
                rows.push(archforge_diagram::figure::Row::plain(String::new()));
            }
        }
        Some(index) => {
            if let Some(r) = card.compartments.iter_mut().flatten().nth(index) {
                r.text.clear();
            }
        }
    }
}

pub enum Slot<'a> {
    Row(&'a archforge_diagram::figure::Row),
    Empty,
    Line,
}

pub fn eyebrow_case(text: &str) -> String {
    let mut keyword = false;
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '«' => keyword = true,
            '»' => keyword = false,
            _ => {}
        }
        if keyword || c == '»' { out.push(c) } else { out.extend(c.to_uppercase()) }
    }
    out
}

pub fn say(t: &archforge_diagram::figure::Text) -> String {
    match t {
        archforge_diagram::figure::Text::Said(template, args) => {
            let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            fmt(&tr(template), &args)
        }
        archforge_diagram::figure::Text::Plain(s) => s.clone(),
    }
}

pub fn dashed_rect(paint: &egui::Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    let r = rect.shrink(stroke.width / 2.0);
    let path = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    paint.extend(egui::Shape::dashed_line(&path, stroke, dash.max(1.0), gap.max(1.0)));
}

#[allow(clippy::too_many_arguments, reason = "a mark is drawn at its end, in its stroke and over what it is drawn on")]
pub fn line_mark(paint: &egui::Painter, mark: EndMark, tip: Pos2, back: Pos2, stroke: Stroke, z: f32, bg: ux::Colour) {
    let outline = mark_outline(mark, tip, back, z);
    match (mark, outline.as_slice()) {
        (EndMark::Triangle | EndMark::HollowDiamond, [_, ..]) => {
            paint.add(egui::Shape::convex_polygon(outline, bg, stroke));
        }
        (EndMark::FilledDiamond | EndMark::FilledTriangle, [_, ..]) => {
            paint.add(egui::Shape::convex_polygon(outline, stroke.color, stroke));
        }
        (EndMark::OpenArrow, [tip, left, right]) => {
            paint.line_segment([*tip, *left], stroke);
            paint.line_segment([*tip, *right], stroke);
        }
        _ => {}
    }
}

pub fn line(paint: &egui::Painter, points: &[Pos2], stroke: Stroke, identifying: bool, z: f32) {
    if identifying {
        paint.add(egui::Shape::line(points.to_vec(), stroke));
    } else {
        paint.add(egui::Shape::dashed_line(points, stroke, 6.0 * z.max(0.5), 4.0 * z.max(0.5)));
    }
}

#[allow(clippy::too_many_arguments, reason = "an end is drawn from its line, its mark and the view")]
pub fn end_glyph(paint: &egui::Painter, p: &Palette, end: Pos2, from: Pos2, mark: EndMark, stroke: Stroke, z: f32, with_text: bool) {
    end_glyph_on(paint, p, end, from, mark, stroke, z, with_text, p.canvas);
}

#[allow(clippy::too_many_arguments, reason = "an end is drawn from its line, its mark, the view and what it is drawn on")]
pub fn end_glyph_on(
    paint: &egui::Painter,
    p: &Palette,
    end: Pos2,
    from: Pos2,
    mark: EndMark,
    stroke: Stroke,
    z: f32,
    with_text: bool,
    fill: ux::Colour,
) {
    let (many, zero, text) = match mark {
        EndMark::ExactlyOne => (false, false, "1"),
        EndMark::ZeroOrOne => (false, true, "0..1"),
        EndMark::ZeroOrMore => (true, true, "0..*"),
        EndMark::OneOrMore => (true, false, "1..*"),
        _ => return,
    };
    let d = from - end;
    if d.length() <= f32::EPSILON || !d.is_finite() {
        return;
    }
    let d = d.normalized();
    let n = vec2(-d.y, d.x);
    if many {
        let base = end + d * 14.0 * z;
        paint.line_segment([base, end + n * 7.0 * z], stroke);
        paint.line_segment([base, end - n * 7.0 * z], stroke);
    } else {
        let bar = end + d * 10.0 * z;
        paint.line_segment([bar + n * 7.0 * z, bar - n * 7.0 * z], stroke);
    }
    let inner = end + d * (if many { 20.0 } else { 18.0 }) * z;
    if zero {
        paint.circle_filled(inner, 4.0 * z, fill);
        paint.circle_stroke(inner, 4.0 * z, stroke);
    } else {
        paint.line_segment([inner + n * 7.0 * z, inner - n * 7.0 * z], stroke);
    }
    if !with_text {
        return;
    }
    let g = ux::galley(paint, text, types::SMALL.scaled(z), p.text_secondary, None);
    let at = end + d * 26.0 * z + vec2(0.0, 6.0 * z);
    paint.galley(at - vec2(g.size().x / 2.0, 0.0), g, p.text_secondary.into());
}

pub fn edge_points(d: &Drawing<'_>, e: Obj) -> Option<Vec<Pos2>> {
    let (store, view) = (d.store, d.view);
    let (Some(source), Some(target)) = (element_of(store, e, edge::SOURCE), element_of(store, e, edge::TARGET)) else { return None };
    let dragged = store.uuid(e).ok().and_then(|id| d.segment_drag.as_ref().filter(|(s, _)| *s == id)).map(|(_, bends)| bends);
    let points: Vec<Pos2> = if source == target {
        archforge_diagram::grid::outlined_loop(&d.outline(source)).into_iter().map(|(x, y)| view.to_screen(x, y)).collect()
    } else {
        let stored = || refs(store, e, edge::WAYPOINT).into_iter().map(|w| (real(store, w, point::X), real(store, w, point::Y))).collect();
        let via: Vec<(f64, f64)> = dragged.cloned().unwrap_or_else(stored);
        let way = archforge_diagram::route::way_of(store, e);
        let boxes: Vec<archforge_diagram::Rect> = if way == archforge_diagram::Way::Avoiding {
            d.boxes().filter(|(n, _)| *n != source && *n != target && d.grid.depth(*n) != Depth::Ground).map(|(_, r)| r).collect()
        } else {
            Vec::new()
        };
        let at = d.spread(e);
        let points = archforge_diagram::route::between(way, &d.outline(source), &d.outline(target), at, &via, &boxes);
        points.into_iter().map(|(x, y)| view.to_screen(x, y)).collect()
    };
    if points.len() < 2 || points.iter().any(|q| !q.is_finite()) {
        return None;
    }
    Some(points)
}

#[cfg(test)]
#[test]
fn an_end_text_sits_thirty_along_its_line_and_a_long_one_clears_the_mark() {
    let four = vec2(26.0, 14.0);
    for (towards, d, n) in [(pos2(200.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0)), (pos2(0.0, 200.0), vec2(0.0, 1.0), vec2(1.0, 0.0))] {
        let at = beside(Pos2::ZERO, towards, four, 1.0, EndMark::None);
        assert_eq!((at.to_vec2() - n * (at.to_vec2().dot(n))).length(), 30.0, "{towards:?}: {at:?}");
        assert!((at.to_vec2().dot(d) - 30.0).abs() < f32::EPSILON);
    }
    let long = vec2(120.0, 14.0);
    let at = beside(Pos2::ZERO, pos2(400.0, 0.0), long, 1.0, EndMark::OpenArrow);
    let (len, half) = mark_extent(EndMark::OpenArrow, 1.0);
    assert!(at.x - long.x / 2.0 >= len + 8.0, "its near edge clears the arrowhead: {at:?}");
    assert!(at.y - long.y / 2.0 >= half + 4.0, "and its wings: {at:?}");
}

#[cfg(test)]
#[test]
fn a_keyword_stands_beside_its_line_at_every_angle_and_length() {
    let size = vec2(52.0, 14.0);
    for (z, turn, length) in [0.5_f32, 1.0, 3.0].into_iter().flat_map(|z| (0..72).flat_map(move |k| [12.0, 60.0, 400.0].map(|length| (z, k, length))))
    {
        let (way, middle) = (egui::Vec2::angled((turn as f32 * 5.0).to_radians()), pos2(300.0, 200.0));
        let line = [middle - way * length * z / 2.0, middle + way * length * z / 2.0];
        let at = keyword_place(&line, size * z, z, &Surroundings::ALONE);
        assert!(!crosses(at.expand(2.0 * z), line[0], line[1]), "{turn} {length} at {z}: {at:?}");
        assert!(at.distance_to_pos(middle) <= 16.0 * z, "beside the middle, {turn} {length} at {z}: {at:?}");
    }
    let level = keyword_place(&[pos2(0.0, 50.0), pos2(200.0, 50.0)], size, 1.0, &Surroundings::ALONE);
    assert_eq!(level, Rect::from_min_size(pos2(74.0, 30.0), size), "above the middle of a level one");
    let upright = keyword_place(&[pos2(50.0, 200.0), pos2(50.0, 0.0)], size, 1.0, &Surroundings::ALONE);
    assert_eq!(upright, Rect::from_min_size(pos2(58.0, 93.0), size), "to the right of an upright one");
}

#[cfg(test)]
#[test]
fn a_keyword_keeps_clear_of_bends_figures_and_other_lines_and_to_the_outer_side_of_two_lines() {
    let size = vec2(52.0, 14.0);
    let place = |points: &[Pos2], beside: f64, covered: &dyn Fn(Rect) -> bool, crossed: &dyn Fn(Rect) -> bool| {
        keyword_place(points, size, 1.0, &Surroundings { beside, covered, crossed, words: &[] })
    };
    let no = |_: Rect| false;
    for step in [4.0, 10.0, 24.0, 60.0] {
        let bent = [pos2(0.0, 50.0), pos2(100.0, 50.0), pos2(100.0, 50.0 + step), pos2(200.0, 50.0 + step)];
        let at = place(&bent, 0.0, &no, &no);
        assert!(!bent.windows(2).any(|leg| crosses(at, leg[0], leg[1])), "a step of {step}: {at:?}");
    }
    let line = [pos2(0.0, 50.0), pos2(40.0, 50.0)];
    let goals = [Rect::from_center_size(pos2(-60.0, 50.0), vec2(120.0, 60.0)), Rect::from_center_size(pos2(100.0, 50.0), vec2(120.0, 60.0))];
    let covered = |at: Rect| goals.iter().any(|goal| goal.intersects(at));
    let at = place(&line, 0.0, &covered, &no);
    assert!(!covered(at) && (at.center().x - 20.0).abs() < 0.1 && at.bottom() > 0.0, "just above two goals close together: {at:?}");
    let long = [pos2(0.0, 50.0), pos2(400.0, 50.0)];
    let crossing = |at: Rect| crosses(at, pos2(100.0, -50.0), pos2(300.0, 150.0));
    let at = place(&long, 0.0, &no, &crossing);
    assert!(
        !crossing(at) && ((at.bottom() - 44.0).abs() < 0.1 || (at.top() - 56.0).abs() < 0.1),
        "along its line, off the one that crosses it: {at:?}"
    );
    for (beside, below) in [(12.0, true), (-12.0, false)] {
        let at = place(&long, beside, &no, &no);
        assert_eq!((at.center().y > 50.0, at.center().x), (below, 200.0), "{beside}: {at:?}");
    }
    let taken = place(&long, 0.0, &no, &no);
    let other = keyword_place(&long, size, 1.0, &Surroundings { words: &[taken], ..Surroundings::ALONE });
    assert!(!other.intersects(taken) && other.center().x == taken.center().x, "on the other side of a word that stands there: {other:?}");
    let buried = place(&long, 0.0, &|_| true, &no);
    assert_eq!(buried.center().x, 200.0, "where it always stood when nothing is free");
}

#[cfg(test)]
#[test]
fn a_keyword_stands_by_what_is_in_sight_of_its_line() {
    let (size, line) = (vec2(52.0, 14.0), [pos2(0.0, 0.0), pos2(0.0, 400.0)]);
    let over = Rect::from_min_max(pos2(-100.0, 40.0), pos2(100.0, 372.0));
    let covered = |at: Rect| over.intersects(at);
    let at = keyword_place(&line, size, 1.0, &Surroundings { covered: &covered, ..Surroundings::ALONE });
    assert!(!covered(at) && at.bottom() < 40.0 && at.left() == 8.0, "beside the longer end that shows, not beside the figure: {at:?}");
    let name = at.expand(2.0);
    let at = keyword_place(&line, size, 1.0, &Surroundings { covered: &covered, words: &[name], ..Surroundings::ALONE });
    assert!(!covered(at) && at.bottom() < 40.0 && at.right() == -8.0, "on its other side where a name stands: {at:?}");
    let crossed = |at: Rect| crosses(at, pos2(0.0, 10.0), pos2(60.0, 40.0));
    let at = keyword_place(&line, size, 1.0, &Surroundings { covered: &covered, crossed: &crossed, ..Surroundings::ALONE });
    assert!(!covered(at) && at.bottom() < 40.0 && at.right() == -8.0, "and where another line runs: {at:?}");
}

#[cfg(test)]
#[test]
fn an_end_text_on_a_slanted_line_keeps_its_box_off_the_route() {
    let towards = pos2(400.0, 300.0);
    let normal = vec2(-0.6, 0.8);
    for (size, mark) in [(vec2(26.0, 14.0), EndMark::None), (vec2(140.0, 14.0), EndMark::OpenArrow), (vec2(80.0, 14.0), EndMark::FilledDiamond)] {
        for z in [0.5, 1.0, 2.0] {
            let c = beside(Pos2::ZERO, towards, size * z, z, mark);
            let r = Rect::from_center_size(c, size * z);
            let sides: Vec<f32> = [r.left_top(), r.right_top(), r.left_bottom(), r.right_bottom()].iter().map(|p| p.to_vec2().dot(normal)).collect();
            assert!(sides.iter().all(|s| *s > 0.0) || sides.iter().all(|s| *s < 0.0), "{size:?} {mark:?} at {z}: {r:?} crosses the route");
        }
    }
}

#[cfg(test)]
#[test]
fn a_short_line_s_two_end_texts_keep_clear_of_each_other() {
    let gap = |c: [Pos2; 2], a: Vec2, b: Vec2| !Rect::from_center_size(c[0], a).intersects(Rect::from_center_size(c[1], b));
    for (len, a, b, marks) in [
        (110.0, vec2(70.0, 14.0), vec2(70.0, 14.0), [EndMark::FilledDiamond, EndMark::None]),
        (110.0, vec2(70.0, 14.0), vec2(70.0, 14.0), [EndMark::None, EndMark::HollowDiamond]),
        (60.0, vec2(90.0, 14.0), vec2(90.0, 14.0), [EndMark::FilledDiamond, EndMark::OpenArrow]),
    ] {
        let c = beside_pair([(Pos2::ZERO, pos2(len, 0.0), a, marks[0]), (pos2(len, 0.0), Pos2::ZERO, b, marks[1])], 1.0);
        assert!(gap(c, a, b), "{len} {marks:?}: {c:?}");
    }
    let far =
        [(Pos2::ZERO, pos2(600.0, 0.0), vec2(40.0, 14.0), EndMark::FilledDiamond), (pos2(600.0, 0.0), Pos2::ZERO, vec2(40.0, 14.0), EndMark::None)];
    let c = beside_pair(far, 1.0);
    assert_eq!(c, far.map(|(e, t, s, m)| beside(e, t, s, 1.0, m)));
}

#[cfg(test)]
#[test]
fn a_self_loop_leaves_and_returns_on_the_right_side_around_the_centre() {
    let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(240.0, 166.0));
    let points = self_loop(rect, 1.0);
    assert_eq!(points.len(), 4);
    assert!(points.iter().all(|p| p.is_finite()));
    assert_eq!(points[0].x, rect.right());
    assert_eq!(points[3].x, rect.right());
    assert_eq!(points[1].x, rect.right() + LOOP_REACH);
    assert!((points[0].y + points[3].y) / 2.0 - rect.center().y < 0.001);
}

#[cfg(test)]
#[test]
fn an_end_handle_is_placed_by_its_marks_drawn_outline_and_two_never_meet() {
    use crate::canvas::{END_HANDLE, END_HANDLE_HIT, end_handle_at, mark_outline};
    use archforge_diagram::figure::EndMark;
    let clear_of = |route: &[egui::Pos2], mark: EndMark, at: egui::Pos2| {
        let outline = mark_outline(mark, route[0], route[1], 1.0);
        (0..outline.len())
            .map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                let t = ((at - a).dot(b - a) / (b - a).length_sq()).clamp(0.0, 1.0);
                (at - (a + (b - a) * t)).length()
            })
            .fold(f32::INFINITY, f32::min)
    };
    let straight = [egui::pos2(0.0, 0.0), egui::pos2(400.0, 0.0)];
    for (mark, reach) in [(EndMark::Triangle, 12.0), (EndMark::OpenArrow, 12.0), (EndMark::FilledDiamond, 20.0), (EndMark::HollowDiamond, 20.0)] {
        let at = end_handle_at(&straight, mark, 1.0).expect("moved past its mark");
        assert!((at.x - (reach + 8.0)).abs() <= 0.5 && at.y == 0.0, "{mark:?}: {at:?}");
        assert!(clear_of(&straight, mark, at) >= END_HANDLE + 2.5, "{mark:?}");
    }
    for mark in [EndMark::None, EndMark::ExactlyOne, EndMark::ZeroOrMore] {
        assert_eq!(end_handle_at(&straight, mark, 1.0), None, "{mark:?} keeps its handle at the end");
    }
    let bent = [egui::pos2(0.0, 0.0), egui::pos2(13.0, 0.0), egui::pos2(13.0, 300.0)];
    for mark in [EndMark::Triangle, EndMark::FilledDiamond, EndMark::OpenArrow] {
        let at = end_handle_at(&bent, mark, 1.0).unwrap();
        assert!(clear_of(&bent, mark, at) >= END_HANDLE + 2.5, "{mark:?} at {at:?} is clear of its mark");
        assert!(at.x == 13.0 && at.y > 0.0, "{mark:?}: on the line past the bend, {at:?}");
    }
    for length in [10.0, 30.0, 40.0, 60.0] {
        let line = [egui::pos2(0.0, 0.0), egui::pos2(length, 0.0)];
        let back = [line[1], line[0]];
        let (a, b) = (end_handle_at(&line, EndMark::Triangle, 1.0).unwrap(), end_handle_at(&back, EndMark::FilledDiamond, 1.0).unwrap());
        let apart = (b - a).length();
        assert!(apart >= END_HANDLE_HIT.min(length) - 0.01, "{length}: the handles {apart} apart");
        assert!(a.x <= b.x, "{length}: each on its own half");
    }
}

#[cfg(test)]
#[test]
fn a_bent_lines_two_end_handles_are_placed_together_so_their_hit_boxes_never_meet() {
    use crate::canvas::{END_HANDLE_HIT, end_handle_at, end_handles_at};
    use archforge_diagram::figure::EndMark;
    let hit = |at: egui::Pos2| egui::Rect::from_center_size(at, egui::Vec2::splat(END_HANDLE_HIT));
    let u = [egui::pos2(0.0, 0.0), egui::pos2(30.0, 0.0), egui::pos2(30.0, 12.0), egui::pos2(0.0, 12.0)];
    let back: Vec<egui::Pos2> = u.iter().rev().copied().collect();
    let marks = [EndMark::FilledDiamond, EndMark::OpenArrow];
    let alone = [end_handle_at(&u, marks[0], 0.5).unwrap(), end_handle_at(&back, marks[1], 0.5).unwrap()];
    assert!(hit(alone[0]).intersects(hit(alone[1])), "placed alone, their boxes meet: {alone:?}");
    let [a, b] = end_handles_at(&u, marks, 0.5);
    let (a, b) = (a.unwrap_or(u[0]), b.unwrap_or(u[3]));
    assert!(!hit(a).intersects(hit(b)), "placed together, apart: {a:?} {b:?}");
    let straight = [egui::pos2(0.0, 0.0), egui::pos2(400.0, 0.0)];
    let backwards = [straight[1], straight[0]];
    assert_eq!(
        end_handles_at(&straight, [EndMark::Triangle, EndMark::FilledDiamond], 1.0),
        [end_handle_at(&straight, EndMark::Triangle, 1.0), end_handle_at(&backwards, EndMark::FilledDiamond, 1.0)]
    );
}

#[cfg(test)]
#[test]
fn the_nesting_line_runs_from_the_owners_side_and_none_joins_overlapping_cards() {
    use crate::canvas::nesting_route;
    use egui::{Rect, pos2};
    let owner = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(200.0, 100.0));
    let below = Rect::from_min_size(pos2(50.0, 200.0), egui::vec2(200.0, 80.0));
    let (points, centre) = nesting_route(owner, below, 7.0, &[]).unwrap();
    assert_eq!(centre, pos2(125.0, 107.0), "the ⊕ under the owner's foot, in the overlap's middle");
    assert_eq!(points, [pos2(125.0, 114.0), pos2(125.0, 200.0)]);
    let right = Rect::from_min_size(pos2(400.0, 20.0), egui::vec2(100.0, 60.0));
    let (points, centre) = nesting_route(owner, right, 7.0, &[]).unwrap();
    assert_eq!((centre, points.len()), (pos2(207.0, 50.0), 2), "straight across from the owner's right side");
    let apart = Rect::from_min_size(pos2(400.0, 300.0), egui::vec2(100.0, 60.0));
    let (points, _) = nesting_route(owner, apart, 7.0, &[]).unwrap();
    assert_eq!(points.len(), 3, "one bend");
    let blocker = Rect::from_min_size(pos2(300.0, 20.0), egui::vec2(60.0, 60.0));
    let (points, centre) = nesting_route(owner, apart, 7.0, &[blocker]).unwrap();
    assert_eq!(centre, pos2(100.0, 107.0), "out of the owner's foot instead");
    assert_eq!(points.last().copied(), Some(pos2(400.0, 330.0)));
    let over = Rect::from_min_size(pos2(150.0, 60.0), egui::vec2(100.0, 80.0));
    assert!(nesting_route(owner, over, 7.0, &[]).is_none(), "overlapping cards draw no line");
}

#[cfg(test)]
#[test]
fn every_relationship_end_draws_its_two_crows_foot_marks() {
    use crate::canvas::end_glyph;
    use archforge_diagram::figure::EndMark;
    let marks = |mark: EndMark| {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let p = crate::ux::palette(false);
            let stroke = egui::Stroke::new(1.2, p.text);
            end_glyph(ui.painter(), p, egui::pos2(100.0, 100.0), egui::pos2(200.0, 100.0), mark, stroke, 1.0, false);
        });
        out.textures_delta.clear();
        let shapes: Vec<egui::Shape> = out.shapes.into_iter().map(|s| s.shape).collect();
        let lines = shapes.iter().filter(|s| matches!(s, egui::Shape::LineSegment { .. })).count();
        let circles = shapes.iter().filter(|s| matches!(s, egui::Shape::Circle(c) if c.stroke.width > 0.0)).count();
        (lines, circles)
    };
    assert_eq!(marks(EndMark::ZeroOrOne), (1, 1));
    assert_eq!(marks(EndMark::ExactlyOne), (2, 0), "exactly one is two bars");
    assert_eq!(marks(EndMark::ZeroOrMore), (2, 1));
    assert_eq!(marks(EndMark::OneOrMore), (3, 0), "one or more is a bar and a crow's foot");
}

#[cfg(test)]
#[test]
fn whole_diagram_reaches_a_diagram_larger_than_ten_percent_shows() {
    let size = vec2(1200.0, 800.0);
    let mut state = State::default();
    let tall = Rect::from_min_size(pos2(-260.0, 40.0), vec2(6720.0, 52_000.0));
    fit_whole(&mut state, size, Some(tall), []);
    assert!(state.zoom < ZOOM_RANGE.0 && state.zoom >= FIT_LEAST, "{}", state.zoom);
    for corner in [tall.left_top(), tall.right_bottom()] {
        let on = corner.to_vec2() * state.zoom + state.pan;
        assert!((0.0..=size.x).contains(&on.x) && (0.0..=size.y).contains(&on.y), "{corner:?} at {on:?}");
    }
    assert_eq!(state.notice, None);
    let fitted = state.zoom;
    zoom_by(&mut state, 1.0 / ZOOM_STEP, size / 2.0);
    assert_eq!(state.zoom, fitted, "no further out");
    zoom_by(&mut state, ZOOM_STEP, size / 2.0);
    assert!((state.zoom - fitted * ZOOM_STEP).abs() < 1e-6, "in a step: {}", state.zoom);
    fit_whole(&mut state, size, Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))), []);
    assert_eq!(state.zoom, 1.0);
}

#[cfg(test)]
#[test]
fn a_diagram_too_large_for_the_least_zoom_shows_the_card_nearest_its_middle_and_says_why() {
    let size = vec2(1200.0, 800.0);
    let mut state = State::default();
    let wide = Rect::from_min_size(pos2(0.0, 0.0), vec2(400_000.0, 600.0));
    let card = |x: f32, y: f32| Rect::from_min_size(pos2(x, y), vec2(200.0, 120.0));
    let centred = |state: &State, on: Pos2| {
        let at = on.to_vec2() * state.zoom + state.pan;
        assert!((at - size / 2.0).length() < 1e-1, "{on:?} at the centre: {at:?}");
    };
    let cards = [card(0.0, 0.0), card(100_000.0, 480.0), card(399_800.0, 0.0)];
    fit_whole(&mut state, size, Some(wide), cards);
    assert_eq!(state.zoom, FIT_LEAST);
    centred(&state, pos2(100_100.0, 300.0));
    assert_eq!(state.notice.as_deref(), Some("This diagram is too large to show whole even at 1 %, so what is nearest its middle is shown."));
    let vast = Rect::from_min_size(Pos2::ZERO, vec2(400_000.0, 400_000.0));
    fit_whole(&mut state, size, Some(vast), [vast, card(0.0, 0.0), card(210_000.0, 0.0), card(300_000.0, 180_000.0)]);
    centred(&state, card(300_000.0, 180_000.0).center());
    fit_whole(&mut state, size, Some(vast), [vast]);
    centred(&state, vast.center());
}

#[cfg(test)]
#[test]
fn zooming_out_after_whole_diagram_steps_back_to_the_fitted_zoom_and_no_further() {
    let size = vec2(1200.0, 800.0);
    let mut state = State::default();
    fit_whole(&mut state, size, Some(Rect::from_min_size(Pos2::ZERO, vec2(6720.0, 14_000.0))), []);
    let fitted = state.zoom;
    assert!(fitted < ZOOM_RANGE.0 / 1.25 / 1.25, "{fitted}");
    zoom_by(&mut state, ZOOM_STEP, size / 2.0);
    zoom_by(&mut state, ZOOM_STEP, size / 2.0);
    zoom_by(&mut state, 1.0 / ZOOM_STEP, size / 2.0);
    zoom_by(&mut state, 1.0 / ZOOM_STEP, size / 2.0);
    assert!((state.zoom - fitted).abs() < 1e-6, "back on the fitted zoom {fitted}: {}", state.zoom);
    zoom_by(&mut state, 1.0 / ZOOM_STEP, size / 2.0);
    assert!((state.zoom - fitted).abs() < 1e-6, "and no further: {}", state.zoom);
}

#[cfg(test)]
#[test]
fn a_step_in_from_a_fit_just_under_ten_percent_steps_back_out_to_it() {
    let size = vec2(1200.0, 800.0);
    let mut state = State::default();
    fit_whole(&mut state, size, Some(Rect::from_min_size(Pos2::ZERO, vec2(6720.0, 7_800.0))), []);
    let fitted = state.zoom;
    assert!(fitted < ZOOM_RANGE.0 && fitted * ZOOM_STEP > ZOOM_RANGE.0, "{fitted}");
    zoom_by(&mut state, ZOOM_STEP, size / 2.0);
    zoom_by(&mut state, 1.0 / ZOOM_STEP, size / 2.0);
    assert!((state.zoom - fitted).abs() < 1e-6, "back on the fitted zoom {fitted}: {}", state.zoom);
    zoom_by(&mut state, 1.0 / ZOOM_STEP, size / 2.0);
    assert!((state.zoom - fitted).abs() < 1e-6, "and no further: {}", state.zoom);
}
