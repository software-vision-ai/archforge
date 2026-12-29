//! The canvas's geometry and state, which name no shell: the view's mapping between diagram units
//! and the screen, where a line leaves a card, the loop of a line from a card back to itself and
//! the line that ties a nested card to its owner's, a point along a line, the outline of a line's
//! end mark, where a selected line's end handles and its end texts sit; and what the centre keeps
//! between frames (`State`: the tabs, the view, the tool, the toggles, the editing under way and
//! what the last frame drew that takes a press), and what one frame's drawing reads (`Drawing`),
//! from which a diagram's kind draws its own figures. Beside them: a card's geometry and where its
//! rows sit, what a node's or a line's store holds (its element, its look, its references), the
//! drawing helpers a kind's figures share with the canvas (a card's colours, its title on one line, a
//! dashed outline, a line's end mark and its points on screen, an eyebrow's case, a text a notation
//! describes), the zoom and the fit of the view, and opening a diagram through the narrow context
//! (`open_cx`). The shell draws the canvas with it (`archforge_ui_egui::canvas` re-exports it under
//! its old paths), and so will a notation's screens, without the shell.

use std::collections::HashMap;
use std::sync::Arc;

use archforge_diagram::figure::{CardTitle, EndMark, Line, VALUE_GAP, VALUE_LEAD};
use archforge_diagram::grid::{Outline, bounds_of};
use archforge_diagram::{Grid, edge, node, point, style};
use archforge_mof::{Obj, Store, Uuid, Value};
use egui::{Pos2, Rect, Stroke, Vec2, pos2, vec2};
use serde_json::json;

use crate::cx::{Ctx, Request, Session};
use crate::i18n::{fmt, tr};
use crate::kinds::ExtraLabel;
use crate::ux::{self, Palette, Run, Type, types};

/// The view's mapping between diagram units and the screen.
#[derive(Debug, Clone, Copy)]
pub struct View {
    pub origin: Pos2,
    pub pan: Vec2,
    pub zoom: f32,
}

impl View {
    /// The point on the screen of the diagram point (`x`, `y`).
    pub fn to_screen(self, x: f64, y: f64) -> Pos2 {
        self.origin + self.pan + vec2(x as f32, y as f32) * self.zoom
    }
    /// The rectangle on the screen of the diagram rectangle `b`.
    pub fn rect(self, b: &archforge_diagram::Rect) -> Rect {
        Rect::from_min_size(self.to_screen(b.x, b.y), vec2(b.width as f32, b.height as f32) * self.zoom)
    }
    /// The diagram point under the screen point `at`.
    pub fn to_canvas(self, at: Pos2) -> (f64, f64) {
        let v = (at - self.origin - self.pan) / self.zoom;
        (v.x as f64, v.y as f64)
    }
}

/// The route of the line that ties a nested card `nested` to its owner's card
/// `owner` (AR-132): straight where the cards face each other across a gap, else leaving the owner
/// at its side and turning once into the nested card, the elbow crossing fewer of the `others`
/// cards. Gives the points from the
/// ⊕'s rim to the nested card, and the ⊕'s centre, `radius` out from the owner's side; None when
/// the cards overlap, since a card over another is no ownership of its own and draws no line.
pub fn nesting_route(owner: Rect, nested: Rect, radius: f32, others: &[Rect]) -> Option<(Vec<Pos2>, Pos2)> {
    if owner.intersects(nested) || !owner.is_finite() || !nested.is_finite() {
        return None;
    }
    let (x_lo, x_hi) = (owner.left().max(nested.left()), owner.right().min(nested.right()));
    let (y_lo, y_hi) = (owner.top().max(nested.top()), owner.bottom().min(nested.bottom()));
    let below = nested.top() >= owner.bottom();
    let right = nested.left() >= owner.right();
    // Leaves the owner at `at` going `dir`: the ⊕ sits just outside, the line starts at its rim.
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
    // Apart both ways: an elbow, out of the owner's side then down or up into the nested card, or
    // out of its top or bottom then across into the nested card's side; the one crossing fewer
    // other cards.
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

/// Whether the level or upright segment from `a` to `b` passes through `r`, shrunk a little so a
/// segment along its edge does not count.
fn segment_crosses(r: Rect, a: Pos2, b: Pos2) -> bool {
    let inner = r.shrink(2.0);
    let seg = Rect::from_two_pos(a, b);
    inner.intersects(seg.expand(0.5))
}

/// Where a line from a rectangle's centre towards `toward` leaves the rectangle.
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

/// How far the loop of a line from a card back to itself reaches out of the card.
/// The diagram's self-loop, on screen (the grid hit-tests the same shape).
const LOOP_REACH: f32 = archforge_diagram::grid::LOOP_REACH as f32;
const LOOP_HALF: f32 = archforge_diagram::grid::LOOP_HALF as f32;
/// The points of the loop of a line from a card back to itself, on the card's right side.
pub fn self_loop(rect: Rect, z: f32) -> Vec<Pos2> {
    let cy = rect.center().y;
    vec![
        pos2(rect.right(), cy - LOOP_HALF * z),
        pos2(rect.right() + LOOP_REACH * z, cy - LOOP_HALF * z),
        pos2(rect.right() + LOOP_REACH * z, cy + LOOP_HALF * z),
        pos2(rect.right(), cy + LOOP_HALF * z),
    ]
}

/// A point along a polyline at `t` of its length, 0 at its start and 1 at its end.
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

/// Where a mark the line stops short of sits at `tip`, coming from `back`: the line's direction,
/// the mark's base, half its width across, and its length; a triangle stops the line at its base,
/// a diamond at its far corner.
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

/// The corners of a line's mark as it is drawn at `tip`, coming from `back`: a triangle's tip and
/// base corners, a diamond's four corners, an open arrow's tip and the ends of its two strokes;
/// none for any other mark.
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

/// The radius of a selected line's end handle, and the room between it and the end's mark.
pub const END_HANDLE: f32 = 5.0;
const END_HANDLE_GAP: f32 = 3.0;

/// A selected line's end handle's hit box across, which two handles must not share.
pub(crate) const END_HANDLE_HIT: f32 = 16.0;
/// The step a handle's place is looked for in along the line, and the most steps taken.
const END_HANDLE_STEP: f32 = 0.5;
const END_HANDLE_STEPS: usize = 4096;

/// Where a selected line's end handle sits when its end's mark (an arrowhead, a triangle, a
/// diamond) would hide under it, `points` running from that end along the line: the first place
/// along the line a few points clear of the mark as drawn ([`mark_outline`]), measured from the
/// mark itself, so a bend close to the end never brings the handle onto it. It goes no further
/// than half a hit box short of the line's middle, so the two ends' handles stay apart and both
/// take a press on a short line. None, the handle on the end itself, for an end without such a
/// mark or a line of no length.
pub(crate) fn end_handle_at(points: &[Pos2], mark: EndMark, z: f32) -> Option<Pos2> {
    let (&tip, &next) = (points.first()?, points.get(1)?);
    let outline = mark_outline(mark, tip, next, z);
    let total: f32 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if outline.is_empty() || total <= 0.0 || !total.is_finite() {
        return None;
    }
    let limit = (total / 2.0 - END_HANDLE_HIT / 2.0).max(0.0);
    let clear = END_HANDLE + END_HANDLE_GAP;
    // The steps short of `limit`, at most END_HANDLE_STEPS of them, then `limit` itself once, so
    // the farthest place is looked at too and none is looked at twice.
    let steps = (limit / END_HANDLE_STEP).ceil().clamp(0.0, END_HANDLE_STEPS as f32) as usize;
    let at = (0..steps)
        .map(|i| i as f32 * END_HANDLE_STEP)
        .filter(|d| *d < limit)
        .chain(std::iter::once(limit))
        .map(|d| at_length(points, d))
        .find(|at| outside_by(&outline, *at) >= clear);
    Some(at.unwrap_or_else(|| at_length(points, limit)))
}

/// The most places along each half of a line the two end handles are tried at together.
const END_HANDLE_TRIES: usize = 64;

/// Where a selected line's two end handles sit, `points` running from its first end to its
/// second, `marks` its ends' marks: each as `end_handle_at` places it (None, on its end), unless
/// the two hit boxes would meet on screen, as on a short line bent back on itself. Then the pair
/// is chosen together, each on its own half of the line, so the boxes stay apart: one that clears
/// both marks if there is one, else one that keeps both pressable, falling short of the marks'
/// clearance by as little as it can; the nearest to where they were placed alone. Where no two
/// places are apart, the pair furthest apart is taken.
pub fn end_handles_at(points: &[Pos2], marks: [EndMark; 2], z: f32) -> [Option<Pos2>; 2] {
    let backwards: Vec<Pos2> = points.iter().rev().copied().collect();
    let alone = [end_handle_at(points, marks[0], z), end_handle_at(&backwards, marks[1], z)];
    let (Some(&start), Some(&end)) = (points.first(), points.last()) else { return alone };
    let placed = [alone[0].unwrap_or(start), alone[1].unwrap_or(end)];
    let total: f32 = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    if handles_apart(placed[0], placed[1]) || points.len() < 2 || total <= 0.0 || !total.is_finite() {
        return alone;
    }
    // Each end's places on its own half, with how far each falls short of clearing its mark.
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
                // Falling short of a mark's clearance weighs far more than moving a handle.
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

/// Whether two end handles at `a` and `b` keep their hit boxes apart on screen, with a point
/// between them.
fn handles_apart(a: Pos2, b: Pos2) -> bool {
    (a.x - b.x).abs().max((a.y - b.y).abs()) >= END_HANDLE_HIT + 1.0
}

/// The point `d` along the polyline `points` from its start; its end when it is shorter.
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

/// How far `at` is outside the convex `outline`: its distance to the nearest edge, none inside.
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

/// How far a line's end mark reaches back along the line from its tip, and how far it spreads to
/// either side, at zoom `z`: a triangle, a diamond or an open arrow; nothing for any other mark.
fn mark_extent(mark: EndMark, z: f32) -> (f32, f32) {
    let s = z.max(0.6);
    match mark {
        EndMark::Triangle | EndMark::FilledTriangle => (12.0 * s, 7.5 * s),
        EndMark::HollowDiamond | EndMark::FilledDiamond => (20.0 * s, 6.0 * s),
        EndMark::OpenArrow => (12.0 * s, 6.0 * s),
        _ => (0.0, 0.0),
    }
}

/// Where a cardinality text sits by default: a little along the line from its end, and further
/// for a text longer than that reach, beside the line rather than on it: under a level line (a
/// line's name sits above it), right of an upright one, off a slanted one along its true normal;
/// clear of the end's `mark` (an arrowhead, a diamond or a triangle), along the line and to its
/// side.
pub fn beside(end: Pos2, towards: Pos2, size: Vec2, z: f32, mark: EndMark) -> Pos2 {
    match beside_parts(end, towards, size, z, mark) {
        Some((d, n, along, reach)) => end + d * along + n * reach,
        None => end,
    }
}

/// [`beside`]'s parts: the line's direction from the end, the unit normal the text sits on, how
/// far along and how far off the line its centre goes. None for an end with no direction.
fn beside_parts(end: Pos2, towards: Pos2, size: Vec2, z: f32, mark: EndMark) -> Option<(Vec2, Vec2, f32, f32)> {
    let d = towards - end;
    if d.length() <= f32::EPSILON || !d.is_finite() {
        return None;
    }
    let d = d.normalized();
    // The true normal, on the side a level line's text has (below) or an upright one's (right).
    let normal = vec2(-d.y, d.x);
    let n = if d.x.abs() >= d.y.abs() {
        if normal.y >= 0.0 { normal } else { -normal }
    } else if normal.x >= 0.0 {
        normal
    } else {
        -normal
    };
    let (mark_len, mark_half) = mark_extent(mark, z);
    // Far enough off the line that the text's box, projected on the normal, clears it, and the
    // mark's wings, whichever way the line runs.
    let reach = n.x.abs() * size.x / 2.0 + n.y.abs() * size.y / 2.0 + (6.0 * z).max(mark_half + 4.0 * z);
    // And far enough along it that a long text, such as an end's modifiers (AR-126), clears the
    // card the line leaves and the mark at its end; a short one keeps its usual place.
    let along = (d.x.abs() * size.x / 2.0 + d.y.abs() * size.y / 2.0 + mark_len + 8.0 * z).max(30.0 * z);
    Some((d, n, along, reach))
}

/// The default centres of a line's two end texts, `ends` each its end, the point the line leaves
/// it towards, the text's size and the end's mark, as [`beside`] places them; when the two would
/// overlap (a short line, a long text, a diamond's reach), each keeps to its own half of the span
/// between the ends, and if they still meet the second goes to the other side of the line.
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

/// Moves each end of `line` that holds qualifiers out to its qualifier box (AR-127) in `points`, on
/// screen from its source to its target, and gives the boxes to paint over the line, with where
/// each end was and its box, none for an end without one: a box sits against the side of its end's
/// node, `nodes`, where the line leaves it, centred on the line, its rows in model order, framed in
/// the line's `ink`, and the line's end moves to the box's outer side, so the end's mark, role and
/// text sit there. An end with no node has none. UML's diagram kind draws an authored line's boxes
/// through it, and the canvas those of a line of Effective contents.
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

/// Where a qualifier box of `size` sits against `node` for a line leaving it at `tip`: on the side
/// `tip` is nearest, centred on it, and the point on its outer side the line starts from.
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

/// Writes a line's keywords `keyword` (AR-135, F3), its stereotypes after the keyword its kind
/// generates, `«import, Reference»` (AR-591), in the caption style: just above its name, `name`,
/// where it shows one, else at the middle of `points` where a name would sit. Gives where they are.
/// UML's diagram kind writes an authored line's through it, and the canvas those of a line of
/// Effective contents.
pub fn line_keyword(paint: &egui::Painter, p: &Palette, keyword: &str, points: &[Pos2], name: Option<Rect>, z: f32) -> Rect {
    let g = ux::galley(paint, keyword, types::CAPTION.scaled(z), p.text_secondary, None);
    let at = match name {
        Some(r) => pos2(r.center().x - g.size().x / 2.0, r.top() - g.size().y - 1.0 * z),
        None => {
            let upright = {
                let v = along(points, 0.51) - along(points, 0.49);
                v.y.abs() > v.x.abs()
            };
            let offset = if upright { vec2(8.0 * z, -g.size().y / 2.0) } else { vec2(-g.size().x / 2.0, -g.size().y - 6.0 * z) };
            along(points, 0.5) + offset
        }
    };
    let rect = Rect::from_min_size(at, g.size());
    paint.galley(at, g, p.text_secondary.into());
    rect
}

/// The canvas tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Select,
    Pan,
    /// A diagram kind's tool that places an element where the canvas is clicked, by its key.
    Place(&'static str),
    /// A diagram kind's tool that drags a line from one element to another, by its key.
    Connect(&'static str),
    /// Places a note where the canvas is clicked (slice E4).
    Note,
    /// Drags a link from a note to a card or a line.
    Link,
}

/// A drag of the minimap's viewport: the minimap's mapping frozen as the drag began (the part of
/// the diagram it shows, its scale and where that sits on screen), so the box does not rescale under
/// the pointer, and where on the viewport the pointer took hold of it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapDrag {
    pub shown: Rect,
    pub scale: f32,
    pub origin: Pos2,
    pub grab: Vec2,
}

/// A line of text at the canvas's foot for a while, with Undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub text: String,
    pub until: u64,
    /// The undo step the toast speaks of: once another step tops the history, the toast goes.
    pub undo_label: Option<String>,
}

/// What the centre keeps between frames: the open tabs, the view and the toggles.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// The diagrams with a tab, in tab order.
    pub tabs: Vec<Uuid>,
    /// The tab whose diagram the canvas draws.
    pub active: Option<Uuid>,
    /// The tabs left, the latest first: every way of leaving a tab puts it in front
    /// ([`keep_left_view`]). After the active tab, they order the tabs by recency
    /// ([`State::tabs_by_recency`]), which passes over one closed since.
    pub left: Vec<Uuid>,
    pub tool: Tool,
    /// Where diagram unit (0, 0) is, in logical pixels from the canvas's top left.
    pub pan: Vec2,
    pub zoom: f32,
    /// The canvas's size as last drawn, which the View menu's zooms keep their centre in.
    pub size: Vec2,
    /// The zoom Whole diagram shows the diagram last drawn at, from its extent as drawn, where
    /// that is below the zoom's range; else the range's least ([`whole_diagram_floor`]). The zoom
    /// steps out to it and no further.
    pub whole_floor: f32,
    /// True until the diagram just opened has been fitted into the canvas once.
    pub fit_pending: bool,
    /// A node, or a line, the next frame brings to the canvas's centre (what the search found).
    pub centre_on: Option<Uuid>,
    /// True when the active tab changed without the view: the next frame opens it through the
    /// engine, so the view's open diagram and the canvas agree.
    pub reopen_pending: bool,
    pub minimap_open: bool,
    /// The minimap's viewport being dragged: its mapping as it was when the drag began.
    pub minimap_drag: Option<MinimapDrag>,
    pub grid: bool,
    pub key_status: bool,
    /// The last refusal, shown at the top left of the centre, whatever it holds, until the next
    /// action; a refused step of versions shows as the toast instead (`refused_step`).
    pub notice: Option<String>,
    /// The words of `notice` when they say why a step between versions or a way out of current
    /// work did not go, or what a step passed. Only ever read against `notice`, so whatever
    /// clears or replaces that ends the toast as well.
    pub refused_step: Option<String>,
    /// Counts the steps said so, so the toast says each anew, from its first row, though its words are
    /// those of the one before.
    pub refused_steps: u64,
    /// Editing (slice E1): a name typed in a node, the pointer gesture under way, the element menu,
    /// and whether the canvas has the keyboard. What a notation types, draws and opens on the
    /// canvas is its own (the shell's `notation_ui::NotationState`).
    pub rename: Option<crate::editing::NodeRename>,
    pub gesture: Option<crate::editing::Gesture>,
    pub menu: Option<crate::editing::ElementMenu>,
    pub focused: bool,
    /// The chevron whose popover is open (a choice a tool makes before it draws, a menu of kinds),
    /// or the toolbar's More showing the tools a narrow canvas has no room for on the bar (AR-907),
    /// and the toast with Undo; what a notation gives a new line and offers after it is the
    /// notation's own (`notation_ui::NotationState`).
    pub popover: Option<&'static str>,
    /// The row of the open popover's menu the arrow keys are on, when they have moved.
    pub menu_focus: Option<usize>,
    /// A press closed a tool's menu of kinds: the canvas ignores that press until the
    /// button lets go, so it places, selects and drags nothing.
    pub dismissing: bool,
    /// The chooser among the relationships that join two elements already, while it is open over
    /// the canvas ([`crate::relationship_reuse`]).
    pub reuse: Option<crate::relationship_reuse::Chooser>,
    pub toast: Option<Toast>,
    /// A note's text being typed in place (slice E4).
    pub note_edit: Option<crate::editing::NoteEdit>,
    /// The texts of the skills with a tab, as typed.
    pub skills: Vec<crate::skill_tab::Doc>,
    /// The cardinality texts the last frame drew, where a press grabs one.
    pub ends: Vec<EndText>,
    /// The parts of cards their diagram's kind drew outside them in the last frame, which take a
    /// press as their cards do.
    pub card_parts: Vec<CardPart>,
    /// The labels the last frame's diagram kind drew with its cards, which a screen reader and the
    /// pointer read.
    pub card_labels: Vec<CardLabel>,
    /// The nodes whose cards a diagram kind drew itself in the last frame
    /// ([`crate::kinds::DiagramKind::draw_card`]), each with that kind (its
    /// [`crate::kinds::DiagramKind::kind`]): a name typed in place on one goes where that kind says
    /// ([`crate::kinds::DiagramKind::name_field`]).
    pub kind_cards: Vec<(Uuid, &'static str)>,
    /// The labels of the figures of no one node or line the last frame drew, which take a press
    /// (a figure drawn across several lines).
    pub extra_labels: Vec<ExtraLabel>,
    /// The line ends a kind moved off their nodes' borders in the last frame
    /// ([`crate::kinds::DiagramKind::line_ends`]): where the route ended on its node, and where the
    /// line now starts, on screen; a selected line's end handle follows.
    pub moved_ends: Vec<(Pos2, Pos2)>,
    /// The view each diagram was last left with, by diagram, kept for some ways back to it, not
    /// for every one: a diagram's kind may restore it as it moves between diagrams (into an
    /// element's own diagram and back), and an open tab taking over shows it, as does a new one
    /// before the view of the tab left was drawn (the shell's `canvas::settle_view`).
    pub views: HashMap<Uuid, (Vec2, f32)>,
    /// What each tab that has shown Effective contents keeps of them, by its diagram (399-A): which
    /// view shows, the other set aside, and the last path published to it.
    pub effective: HashMap<Uuid, crate::effective::EffectiveView>,
    /// The tabs an editable source was opened on from Effective contents (399-H, Decision 22),
    /// each with the tab it was opened from, which Return to Effective contents goes back to while
    /// that tab still shows them.
    pub returns: HashMap<Uuid, Uuid>,
    /// A tab showing Effective contents whose own diagram alone shows the source revealed from it,
    /// with that source: Leave Effective contents is offered on it while the source stays selected
    /// (Decision 23, "Originating tab").
    pub leave_offer: Option<(Uuid, Uuid)>,
    /// The choice among the diagrams that show a source opened from Effective contents, while it is
    /// open over the tab it was opened on (399-I, Decision 23).
    pub source_choice: Option<crate::source_destination::Choice>,
    /// The tab whose view the canvas has drawn since it was opened: none while the view is still
    /// the one of the tab before, to be fitted or centred on the next frame.
    pub shown: Option<Uuid>,
    /// How many times a tab has taken the active one's place (the shell's `canvas::settle_view`):
    /// what a diagram's kind sets up for the tab it opened holds only until the next (where a
    /// switch of diagram lands).
    pub settled: u64,
    /// The zoom the user made since the diagram's kind last ran before the canvas drew, as a
    /// factor; zero for none. The kind follows it there (the shell's
    /// `kinds::DiagramKind::before_draw`: a switch of diagram once the zoom crosses a threshold),
    /// and the canvas clears it right after, so a zoom made later in a frame (the minimap's
    /// buttons) reaches the next one.
    pub zoom_intent: f32,
    /// When a diagram's kind last marked a switch: the canvas fades in from then over the shell's
    /// `canvas::SWITCH_FADE`. Not proof that the diagram shown changed: a kind may mark one when a
    /// zoom out at the top goes no further, so the gesture rests and the canvas fades on the same
    /// diagram.
    pub switched: Option<f64>,
    /// The index the last frame was drawn from ([`kept_grid`]).
    pub kept_grid: Option<KeptGrid>,
}

/// A cardinality text as drawn: its line, which end (0 the line's start, 1 its end), where it
/// was and the end of the line it belongs to, on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct EndText {
    pub edge: Uuid,
    pub end: u8,
    pub rect: Rect,
    pub anchor: Pos2,
}

/// A part of a card that its diagram's kind drew outside the card's rectangle and that takes a
/// press as the card does ([`crate::kinds::DiagramKind::draw_card`]): where it was on screen, its
/// node, and what the pointer on it shows, when anything (the whole of a text the part shows only
/// cut). Of a card and a part over each other, the one drawn later takes the press. A figure without a
/// card, whose rectangle is empty around it ([`archforge_diagram::grid::Outline`]), is seen by its parts
/// alone, so its kind hands over everything it draws as parts, within the rectangle too.
#[derive(Debug, Clone, PartialEq)]
pub struct CardPart {
    pub rect: Rect,
    pub node: Uuid,
    pub hover: Option<String>,
}

/// A label that a diagram's kind drew with a card ([`crate::kinds::DiagramKind::draw_card`]):
/// where it was on screen, its node, its automation id, the text shown, which may be cut to the
/// room it has, and the whole sentence, which a screen reader says as the label's value and the
/// pointer on it shows while no gesture runs, unless `hover` is false, as where the label is whole and
/// large enough to read.
#[derive(Debug, Clone, PartialEq)]
pub struct CardLabel {
    pub rect: Rect,
    pub node: Uuid,
    pub id: String,
    pub shown: String,
    pub whole: String,
    pub hover: bool,
}

impl Default for State {
    /// A canvas with no diagram open: Select, the grid and minimap on, no menu open.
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
            rename: None,
            gesture: None,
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
    /// `notice` becomes why a step between versions or a way out of current work did not go, or
    /// what a step passed, which the centre says as the toast, or none, which ends what was said
    /// before.
    pub fn say_refused_step(&mut self, words: Option<String>) {
        self.notice.clone_from(&words);
        self.refused_steps += u64::from(words.is_some());
        self.refused_step = words;
    }

    /// Whether `notice` is still the words of a refused step, rather than something said since.
    pub fn notice_is_refused_step(&self) -> bool {
        self.notice.is_some() && self.notice == self.refused_step
    }

    /// The open tabs, the most recently active first: the active one, then those left, the latest
    /// first, then those not shown since the project opened with them, in tab order.
    pub fn tabs_by_recency(&self) -> Vec<Uuid> {
        let mut order: Vec<Uuid> = Vec::with_capacity(self.tabs.len());
        for t in self.active.iter().chain(&self.left).chain(&self.tabs) {
            if self.tabs.contains(t) && !order.contains(t) {
                order.push(*t);
            }
        }
        order
    }

    /// Whether the active tab shows Effective contents (399-A), so what its canvas or the result
    /// selected there would change is refused (399-B, Decision 7): what any gesture, key, menu or
    /// drop on the canvas targets is the result shown in the diagram's place. A source revealed in
    /// Models or Properties still edits.
    pub fn inspecting_effective(&self) -> bool {
        let shown = self.active.and_then(|tab| self.effective.get(&tab));
        shown.is_some_and(|v| matches!(v.showing, crate::effective::Showing::Effective { .. }))
    }
}

/// A colour as `#rrggbb`.
pub fn hex(c: ux::Colour) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// What one frame's drawing reads: the palette, the store, the view, the selection, the rectangles
/// a gesture previews, the key status toggle and the node whose name is being typed. A diagram's
/// kind draws its own figures and cards from it ([`crate::kinds::DiagramKind::draw_extras`],
/// [`crate::kinds::DiagramKind::draw_card`]).
pub struct Drawing<'a> {
    pub p: &'a Palette,
    pub store: &'a Store,
    pub view: &'a View,
    pub selection: &'a [Obj],
    pub overrides: &'a std::collections::BTreeMap<Uuid, Rect>,
    pub key_status: bool,
    pub looking_only: bool,
    pub renaming: Option<Uuid>,
    /// The problems the rules find, by the element they sit on.
    pub problems: &'a std::collections::BTreeMap<Obj, Vec<String>>,
    /// The diagram drawn, the notations that describe its nodes and lines, and its kind.
    pub diagram: Obj,
    pub notations: &'a archforge_diagram::ProjectView,
    pub kind: Option<&'static dyn crate::kinds::DiagramKind>,
    /// Every kind the shell knows: after the diagram's own, each is asked in turn what it draws
    /// ([`Drawing::kinds_asked`]: the links between nodes, a card it draws itself, what goes over a
    /// card, a line's ends and what goes over its labels), so a figure is drawn as the kind that
    /// draws its element says whatever diagram shows it.
    pub kinds: &'a [&'static dyn crate::kinds::DiagramKind],
    /// The index of the diagram at the store's state ([`grid`], [`kept_grid`]), which holds each card
    /// and note where it is drawn and where each line's ends sit along their sides: what a frame reads
    /// of every node a gesture does not preview, measuring none (AR-946).
    pub grid: &'a Grid,
    /// Where each line's ends sit along their sides while a gesture previews a node, worked out once
    /// a frame from the previews; none while no node is previewed, when the grid's are read
    /// ([`Drawing::spread`]).
    pub spreads: Option<std::collections::HashMap<Obj, (f64, f64)>>,
    /// Each node a gesture previews, where it is drawn in diagram coordinates and on screen
    /// ([`drawn_node`]), worked out once a frame; every other node is read from `grid`. What
    /// [`Drawing::node_rect`], [`Drawing::model_rect`] and [`Drawing::boxes`] read, so no node is
    /// measured again and none but a previewed one is worked out each frame (AR-946).
    pub drawn: std::collections::HashMap<Obj, (archforge_diagram::Rect, Rect)>,
    /// The line under the pointer, drawn with a halo so its route reads.
    pub hovered: Option<Obj>,
    /// A drag under way: a cardinality text's line, end and centre, or a line's route with a
    /// segment moved.
    pub end_drag: Option<(Uuid, u8, Pos2)>,
    pub segment_drag: Option<(Uuid, Vec<(f64, f64)>)>,
    /// The cardinality texts drawn this frame, for the next frame's press.
    pub ends: std::cell::RefCell<Vec<EndText>>,
    /// The line ends the kinds moved off their nodes' borders this frame
    /// ([`crate::kinds::DiagramKind::line_ends`]), each where the route ended and where the line
    /// starts now, for the next frame's end handles.
    pub moved_ends: std::cell::RefCell<Vec<(Pos2, Pos2)>>,
    /// A row typed in place on a card: its element, compartment and row (none for a new one).
    pub draft: Option<(Obj, usize, Option<usize>)>,
    /// The name being typed in place on the node `renaming`, as typed when the frame began, which
    /// a card its kind draws may follow as it is typed.
    pub rename_text: Option<&'a str>,
    /// The parts of cards their kind drew outside them this frame, for the next press and hover.
    pub parts: std::cell::RefCell<Vec<CardPart>>,
    /// The labels their kind drew with cards this frame, for their tooltips and screen readers.
    pub labels: std::cell::RefCell<Vec<CardLabel>>,
    /// The nodes whose cards a kind drew itself this frame, each with that kind, written down by
    /// the canvas.
    pub kind_cards: std::cell::RefCell<Vec<(Uuid, &'static str)>>,
    /// A label of the figures of no one node or line being dragged where no node holds it yet: the
    /// element it stands for and how far it moved.
    pub label_drag: Option<(Uuid, Vec2)>,
}

impl Drawing<'_> {
    /// Where the node `n` is drawn on screen ([`node_rect`]): the one rect its card is painted, hit
    /// and ringed in, and what the kinds draw on it, a line's tie to it and a title beside it take.
    /// Read from [`Drawing::drawn`] for a previewed node, else from [`Drawing::grid`]; a node neither
    /// holds is measured.
    pub fn node_rect(&self, n: Obj) -> Rect {
        match (self.drawn.get(&n), self.grid.rect(n)) {
            (Some((_, on_screen)), _) => *on_screen,
            (None, Some(at)) => self.view.rect(&at),
            (None, None) => node_rect(self.store, self.notations, self.view, self.overrides, n),
        }
    }

    /// Where the node `n` is drawn in diagram coordinates ([`model_rect`]), which its lines are
    /// routed from. Read as [`Drawing::node_rect`] reads it.
    pub fn model_rect(&self, n: Obj) -> archforge_diagram::Rect {
        match (self.drawn.get(&n), self.grid.rect(n)) {
            (Some((at, _)), _) => *at,
            (None, Some(at)) => at,
            (None, None) => model_rect(self.store, self.notations, self.view, self.overrides, n),
        }
    }

    /// What the drawing of the node `n` fills of where it is drawn, in diagram coordinates: a note's link
    /// ends on it. The grid's, and worked out anew for a node a gesture previews.
    pub fn outline(&self, n: Obj) -> Outline {
        self.grid.outline(n).filter(|_| !self.drawn.contains_key(&n)).cloned().unwrap_or_else(|| {
            let at = self.model_rect(n);
            self.notations.node_outline(self.store, n, &at).unwrap_or(Outline::whole(at))
        })
    }

    /// The diagram's cards and notes, nested ones included, in drawing order, in diagram coordinates
    /// where they are drawn, a gesture's preview where it has one: what an avoiding line goes around,
    /// as the grid's routes do, read from [`Drawing::grid`] as the frame goes, never gathered.
    pub fn boxes(&self) -> impl Iterator<Item = (Obj, archforge_diagram::Rect)> + '_ {
        self.grid.nodes().map(|(n, at)| (n, self.drawn.get(&n).map_or(at, |(previewed, _)| *previewed)))
    }

    /// Where the ends of the line `e` sit along their sides: the frame's own while a gesture previews
    /// a node ([`Drawing::spreads`]), else the grid's; the middle of each side for a line neither holds.
    pub fn spread(&self, e: Obj) -> (f64, f64) {
        match &self.spreads {
            Some(spreads) => spreads.get(&e).copied(),
            None => self.grid.spread(e),
        }
        .unwrap_or((0.5, 0.5))
    }

    /// The kinds asked in turn what they draw of a card or a line, and the links between nodes: the
    /// diagram's own first, then every other kind the shell knows, each once.
    pub fn kinds_asked(&self) -> impl Iterator<Item = &'static dyn crate::kinds::DiagramKind> + '_ {
        let own = self.kind;
        own.into_iter().chain(self.kinds.iter().copied().filter(move |k| own.is_none_or(|o| o.kind() != k.kind())))
    }
}

/// The zoom's range and a step of the zoom buttons.
pub const ZOOM_RANGE: (f32, f32) = (0.1, 4.0);
pub const ZOOM_STEP: f32 = 1.25;
/// The least zoom Whole diagram goes to ([`fit_whole`]), below the zoom's range when a diagram
/// needs it.
pub const FIT_LEAST: f32 = 0.01;
/// The margin "Whole diagram" leaves around the nodes.
const FIT_MARGIN: f32 = 48.0;
/// How many frames a toast stays.
pub const TOAST_FRAMES: u64 = 300;
/// A card: its header's height, its first row's baseline, the pitch between rows, the text inset
/// and the badge column.
pub const CARD_HEADER: f32 = archforge_diagram::figure::CARD_HEADER;
pub const CARD_FIRST_ROW: f32 = archforge_diagram::figure::CARD_FIRST_ROW;
pub const CARD_ROW: f32 = archforge_diagram::figure::CARD_ROW;
/// The pitches between the last row of a card's compartment and the first of the next: the
/// compartment's foot, as far as a card's last row is from its foot, and the next one's head.
pub const COMPARTMENT_GAP: f32 = archforge_diagram::figure::COMPARTMENT_GAP;
/// How far a compartment's first row is under the line over it: as far as a card's first row is
/// under its header's line.
const COMPARTMENT_TOP: f32 = CARD_FIRST_ROW - CARD_HEADER;
pub const CARD_INSET: f32 = archforge_diagram::figure::CARD_INSET;
/// Where a row's text starts when the row keeps room for a mark before it
/// ([`archforge_diagram::figure::Lead`]).
pub const CARD_TEXT: f32 = archforge_diagram::figure::CARD_TEXT;
/// How strongly the card of an element of another scope shows: the design's 60 %.
const FOREIGN_ALPHA: f32 = 0.6;
/// Below this zoom a node shows its name only.
pub const DETAIL_ZOOM: f32 = 0.5;

/// Keeps the active tab's pan and zoom as the view it was left with, for the tab and a diagram's
/// kind to restore ([`State::views`]), and puts it first among the tabs left ([`State::left`]),
/// which keeps only open ones. Every way of leaving a tab comes here first, so the view kept is
/// always the last (AR-666). Only a view drawn for that tab counts: one still to be fitted or
/// centred belongs to the tab before, so the tab's entry stays.
pub fn keep_left_view(state: &mut State) {
    let Some(from) = state.active else { return };
    state.left.retain(|t| *t != from && state.tabs.contains(t));
    state.left.insert(0, from);
    if state.shown == Some(from) {
        state.views.insert(from, (state.pan, state.zoom));
    }
}

/// The view `next` opens with when it takes the active tab's place; the view is not drawn for it
/// yet, so a tab chosen after it in the same frame never inherits it. A landing or a fit still
/// pending was for the tab left, which navigation sets after opening, so it goes: the count of tabs
/// opened moves on ([`State::settled`]). A tab already open shows as it was last left
/// ([`State::views`]), never at the view of the tab left (AR-746); so does a new tab when the
/// canvas never drew the view of the tab left, which is half made (AR-758). A new tab otherwise,
/// and any tab with no view kept, is fitted.
pub fn settle_view(state: &mut State, next: Option<Uuid>) {
    let drawn = state.active.is_some() && state.shown == state.active;
    state.shown = None;
    if state.active == next {
        return;
    }
    let new = next.is_some_and(|n| !state.tabs.contains(&n));
    state.settled = state.settled.wrapping_add(1);
    match next.and_then(|n| state.views.get(&n).copied()) {
        Some((pan, zoom)) if !new || !drawn => (state.pan, state.zoom, state.fit_pending) = (pan, zoom, false),
        _ => state.fit_pending = true,
    }
}

/// Opens a diagram in the centre through the narrow context: its tab, added when it has none,
/// becomes the active one, the view's open diagram follows, and the diagram is selected so
/// Properties shows it. A skill opens in its own tab the same way, with its text in place of the
/// canvas. The view of the tab left is kept first; a landing or fit still pending for it never
/// places the diagram opened. The centre's half runs at once; the centre stops showing a version's
/// details once the call returns ([`Request::HideVersionDetails`]).
pub fn open_cx(cx: &mut Ctx, id: Uuid) {
    keep_left_view(cx.canvas);
    // What is opened shows in the centre, where a version's details or a changed element would hide it.
    cx.requests.push(Request::HideVersionDetails);
    if cx.session.as_ref().is_some_and(|s| crate::skill_tab::is_skill(s.doc(), id)) {
        crate::skill_tab::open_cx(cx, id);
        return;
    }
    cx.canvas.notice = None;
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

/// The number `o` holds in `prop`, or 0 when it holds none or one that isn't finite.
pub fn real(store: &Store, o: Obj, prop: archforge_mof::PropId) -> f64 {
    match store.get(o, prop) {
        Ok(Value::Real(v)) if v.is_finite() => v,
        _ => 0.0,
    }
}

/// The text `o` holds in `prop`, or an empty one when it holds none.
pub fn string(store: &Store, o: Obj, prop: archforge_mof::PropId) -> String {
    store.get(o, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// The live objects the list `prop` of `o` refers to.
pub fn refs(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|r| store.is_alive(*r)).collect()
}

/// A node's or an edge's own look on this diagram (the Appearance panel): its colours and width,
/// each none when the diagram's look holds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    pub fill: Option<ux::Colour>,
    pub stroke: Option<ux::Colour>,
    pub text: Option<ux::Colour>,
    /// The border's or the line's width; none for the diagram's.
    pub width: Option<f32>,
}

/// A colour `#rrggbb` as drawn, or none for anything else.
pub fn colour(hex: &str) -> Option<ux::Colour> {
    let h = hex.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    Some(crate::ux::data_colour(byte(0)?, byte(2)?, byte(4)?))
}

/// The palette whose text reads on `fill`: Light's dark text on a light fill, Dark's light text on
/// a dark one, so a node's own fill never hides its words.
pub fn ink_for(fill: ux::Colour) -> &'static Palette {
    let luma = 0.2126 * fill.r() as f32 + 0.7152 * fill.g() as f32 + 0.0722 * fill.b() as f32;
    ux::palette(luma < 140.0)
}

/// The look a node (`node::STYLE`) or an edge (`edge::STYLE`) carries.
pub fn look_of(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Look {
    let Some(s) = element_of(store, o, prop) else { return Look::default() };
    let c = |p| colour(&string(store, s, p));
    let width = real(store, s, style::LINE) as f32;
    Look { fill: c(style::FILL), stroke: c(style::STROKE), text: c(style::TEXT), width: (width > 0.0 && width.is_finite()).then_some(width) }
}

/// The element the node or line `o` shows, through its property `prop`, when it has one.
pub fn element_of(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|e| store.is_alive(*e))
}

/// The rectangle around every node of the diagram where it is drawn, nested ones included, as a card
/// drawn taller may reach past its parent ([`archforge_diagram::grid::drawn_nodes`]), in diagram
/// units, or none when it has none.
pub fn diagram_bounds(store: &Store, notations: &archforge_diagram::ProjectView, d: Obj) -> Option<Rect> {
    diagram_cards(store, notations, d).reduce(Rect::union)
}

/// [`diagram_bounds`] read from `grid`, the index of the diagram a frame draws from ([`kept_grid`]),
/// which holds each node where it is drawn: what a frame reads, measuring no node again (AR-946).
pub fn grid_bounds(grid: &Grid) -> Option<Rect> {
    grid_cards(grid).reduce(Rect::union)
}

/// The nodes of `grid` where they are drawn, in diagram units, for [`fit`] and [`fit_whole`]; those
/// not finite left out.
pub fn grid_cards(grid: &Grid) -> impl Iterator<Item = Rect> + '_ {
    finite(grid.nodes().map(|(_, b)| b))
}

/// [`grid_cards`] read from the store, for a diagram no index is kept of.
pub fn diagram_cards<'a>(store: &'a Store, notations: &'a archforge_diagram::ProjectView, d: Obj) -> impl Iterator<Item = Rect> + 'a {
    finite(archforge_diagram::grid::drawn_nodes(store, notations, d).map(|(_, b)| b))
}

fn finite(boxes: impl Iterator<Item = archforge_diagram::Rect>) -> impl Iterator<Item = Rect> {
    boxes.map(|b| Rect::from_min_size(pos2(b.x as f32, b.y as f32), vec2(b.width as f32, b.height as f32))).filter(Rect::is_finite)
}

/// The least zoom a zoom out reaches from the view of `state`: the zoom's range's least, or Whole
/// diagram's zoom where that is lower ([`State::whole_floor`]), never above the view.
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

/// A zoom the user makes by `factor` about `at`: the canvas zooms, and the diagram's kind hears of
/// it before the canvas next draws ([`State::zoom_intent`]).
pub fn zoom_by(state: &mut State, factor: f32, at: Vec2) {
    zoom_about(state, factor, at);
    state.zoom_intent = if state.zoom_intent == 0.0 { factor } else { state.zoom_intent * factor };
}

fn whole_zoom(size: Vec2, bounds: Option<Rect>) -> Option<f32> {
    let b = bounds.filter(|b| b.width() > 0.0 && b.height() > 0.0)?;
    let room = (size - Vec2::splat(2.0 * FIT_MARGIN)).max(Vec2::splat(1.0));
    Some((room.x / b.width()).min(room.y / b.height()).min(1.0))
}

/// Fits the whole diagram into the canvas, zoomed out no further than `least`, its middle in the
/// middle, or shows an empty one at 100 % from its top left. Wider or taller than the canvas even at
/// `least`, it shows that way from the one of its `cards` nearest its middle, never the empty space
/// that may lie between them (AR-762).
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

/// The point of a diagram of bounds `b` a fit puts at the centre of a canvas that shows `room` of it:
/// its middle, or, along a side longer than `room`, the centre of the one of `cards` nearest the
/// middle along such sides. A card longer than `room` itself, such as a package around the others, is
/// passed over, as its centre may be as empty.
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

/// The zoom Whole diagram shows a diagram of `bounds` at in a canvas of `size`, where that is
/// below the zoom's range, at least [`FIT_LEAST`]; else the range's least.
pub fn whole_diagram_floor(size: Vec2, bounds: Option<Rect>) -> f32 {
    whole_zoom(size, bounds).map_or(ZOOM_RANGE.0, |z| z.max(FIT_LEAST).min(ZOOM_RANGE.0))
}

/// Whole diagram on the authored canvas: [`fit`] down to [`FIT_LEAST`], below the zoom's range
/// when the diagram needs it. A diagram too large to show whole even there shows what is nearest its
/// middle, and the canvas's notice says why.
pub fn fit_whole(state: &mut State, size: Vec2, bounds: Option<Rect>, cards: impl IntoIterator<Item = Rect>) {
    state.whole_floor = whole_diagram_floor(size, bounds);
    fit(state, size, bounds, cards, FIT_LEAST);
    if whole_zoom(size, bounds).is_some_and(|z| z < FIT_LEAST) {
        let least = format!("{}", (FIT_LEAST * 100.0).round());
        state.notice =
            Some(fmt(&tr("This diagram is too large to show whole even at {n} %, so what is nearest its middle is shown."), &[("n", &least)]));
    }
}

/// The index of diagram `d` as the canvas draws and hits it: the nodes their notations draw behind
/// (a card that stands behind others) under the other figures, each group in stored order, so a
/// card or a note placed over such a card stays in sight and takes the press (AR-570); the lines
/// their notations hide left out (AR-951). The store's order is untouched. Each node is where it is
/// drawn ([`archforge_diagram::grid::drawn_bounds`]) with what its drawing fills there
/// ([`archforge_diagram::grid::Outline`]), so a press, a line's end and a route meet the card, or the
/// figure, as it is painted; of the name under a figure, the room it is reckoned to take, which its words
/// may not all need.
pub fn grid(store: &Store, notations: &archforge_diagram::ProjectView, d: Obj) -> Grid {
    Grid::build_drawn(store, notations, d)
}

/// Where the node `n` is drawn on screen, the one rect the interface reads for a node: a gesture's
/// preview of its stored rect when it has one, else its stored rect, taller by the rows its lines give
/// back ([`archforge_diagram::grid::drawn_bounds`]). A gesture that writes a node's geometry reads the
/// stored rect ([`crate::editing::unit_rect`]).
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

/// What [`grid`] reads: the session's store, told from another session's by the session's undo
/// history and from its own earlier states by how many changes it has applied, and the diagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridKey {
    history: u64,
    changes: u64,
    diagram: Obj,
}

/// The index the canvas drew its last frame from, with the key it was built at.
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

/// The index of diagram `d` as the canvas draws and hits it ([`grid`]), built only when its
/// [`GridKey`] differs from the one `state` keeps.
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

/// The index of diagram `d` for what reads its lines over the canvas each frame, a selected line's
/// handles or the card under the pointer: the one [`kept_grid`] holds while its key still matches, as
/// it does once the frame has drawn `d`, else one built now and not kept.
pub fn current_grid(state: &State, session: &Session, d: Obj) -> Arc<Grid> {
    match &state.kept_grid {
        Some(kept) if kept.key == grid_key(session, d) => Arc::clone(&kept.grid),
        _ => Arc::new(grid(session.doc(), &archforge_diagram::ProjectView::new(session.view().notations()), d)),
    }
}

/// What [`grid`] reads of `session` for diagram `d` ([`GridKey`]).
fn grid_key(session: &Session, d: Obj) -> GridKey {
    GridKey { history: session.history(), changes: session.doc().changes(), diagram: d }
}

/// Where the node `n` is drawn in a frame, measured once ([`Drawing::drawn`]): in diagram coordinates
/// ([`model_rect`]) and on screen ([`node_rect`]). A node no gesture previews is read from `grid`, the
/// index of the diagram at the store's state ([`grid`], [`kept_grid`]), which holds it where it is
/// drawn, so it is measured only when the index is built; one a gesture previews, whose preview is
/// the frame's own, is measured once a frame.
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
            // The preview itself, taller only where the rows its lines give back draw past it.
            let mut on_screen = preview;
            if at.height > f64::from(preview.height() / view.zoom) {
                on_screen.max.y = preview.top() + (at.height * f64::from(view.zoom)) as f32;
            }
            (at, on_screen)
        }
    }
}

/// A node's rectangle in diagram coordinates where it is drawn ([`node_rect`]), turned back from the
/// screen. Lines are routed from these, so panning and zooming route nothing anew.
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

/// The palette a card of the node `n` is drawn in, and its border's width at zoom `z`: a `plain`
/// card takes the surface, the border and the muted eyebrow, any other the palette's tint;
/// the node's own look on its diagram goes over either, its own fill bringing the text that reads
/// on it unless it has its own text colour too; an element of another scope (`elsewhere`) is
/// dimmed.
pub fn card_palette(p: &Palette, store: &Store, n: Obj, elsewhere: bool, plain: bool, z: f32) -> (Palette, f32) {
    look_palette(p, look_of(store, n, node::STYLE), elsewhere, plain, z)
}

/// The palette a card in the `look` is drawn in, and its border's width at zoom `z`, as
/// [`card_palette`] gives it for a node's: a card no node holds, as a temporary scene's, takes the
/// default look.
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

/// A package's tab: its height, the room either side of its name and its least width (AR-113).
pub const PACKAGE_TAB_HEIGHT: f32 = 22.0;
pub const PACKAGE_TAB_PAD: f32 = 12.0;
const PACKAGE_TAB_MIN: f32 = 56.0;
/// The width of the empty tab of a package shown by its name alone, its name in the body (FigCraft
/// P3 128110).
pub const PACKAGE_TAB_EMPTY: f32 = 32.0;

/// The tab over the top left of the package card at `rect` (AR-113): as wide as `name` and its
/// padding, never narrower than `PACKAGE_TAB_MIN` nor wider than the card, with the name laid out to
/// fit it (cut with an ellipsis where the card is narrower than the name), and whether it was cut.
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

/// A package's card at `rect` with its `tab` ([`package_tab`]) joined to it, as a folder's, in the
/// card palette `p` with a border `border` wide, the tab's outline in `tab_edge`: the card's outline
/// dashed for a package of another scope (`elsewhere`).
pub fn package_frame(paint: &egui::Painter, p: &Palette, rect: Rect, tab: Rect, z: f32, border: f32, tab_edge: ux::Colour, elsewhere: bool) {
    paint.rect_filled(tab, 5.0 * z, p.card);
    paint.rect_stroke(tab, 5.0 * z, Stroke::new(border, tab_edge), egui::StrokeKind::Inside);
    paint.rect_filled(rect, 6.0 * z, p.card);
    if elsewhere {
        dashed_rect(paint, rect, Stroke::new(border, p.card_edge), 4.0 * z, 3.0 * z);
    } else {
        paint.rect_stroke(rect, 6.0 * z, Stroke::new(border, p.card_edge), egui::StrokeKind::Inside);
    }
    // The tab joins the card: no border between them.
    paint.rect_filled(Rect::from_min_max(pos2(tab.left() + border, rect.top() - z), pos2(tab.right() - border, rect.top() + border)), 0.0, p.card);
}

/// A card's title set on one line, as [`title_line`] lays it out.
pub struct TitleLine {
    galley: std::sync::Arc<egui::Galley>,
    /// Whether it was cut to its room, its value too (AR-926).
    pub cut: bool,
    ty: Type,
    inks: [ux::Colour; 2],
    /// Where the underline turns from the name's ink to the rest's, from the line's start; none for
    /// a title that has no underline.
    split: Option<f32>,
    /// An instance's value after the title, with where its box starts from the line's (AR-926).
    value: Option<(std::sync::Arc<egui::Galley>, Vec2)>,
}

/// The title of an instance drawn as the line `edge`, written at the middle of `points` where a line's
/// name goes: above a level stretch, or right of an upright one. It is cut, as a card's title is, to
/// the room the cards at the line's ends leave it there ([`room_beside`]), and left out where that room
/// holds only an ellipsis. Gives where it was drawn.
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

/// How wide a text from `top` to `bottom` may be without coming within `gap` of the cards at the ends of
/// the line `edge`: one that starts at `x` runs right to the first card it would reach; one `centred` at
/// `x` gets twice the way to the nearer card beside it. A card above or below the text leaves it all
/// the room there is, and one already where it starts or is centred none.
pub fn room_beside(d: &Drawing<'_>, edge: Obj, x: f32, (top, bottom): (f32, f32), gap: f32, centred: bool) -> f32 {
    let mut room = f32::INFINITY;
    for end in [archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET] {
        let Some(node) = d.store.get(edge, end).ok().and_then(|v| v.as_ref()) else { continue };
        // Where the card is drawn, taller than its node for rows a line gives back.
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

/// Lays `title` out on one line in `ty` and the card palette `p`, to be no wider than `room`. An
/// element's name is in the text's ink, slanted when `slanted` (an abstract class), and cut at its
/// end. An instance's title is its name in `ty`, then what it is an instance of in the same size,
/// regular and in the secondary ink, an abstract classifier slanted, all of it underlined. Where
/// that is too wide the name is cut, and what it is an instance of stays whole; only where that
/// leaves no room for an ellipsis is the whole line cut at its end. An instance's value follows
/// after a gap, `= "S. Crown Street"`, small, regular, in the secondary ink and not underlined, on
/// the title's baseline (AR-926): the name is cut before it, then the value at its end,
/// and only then what the instance is an instance of; with no room for the value's ellipsis it is
/// left out.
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
    // egui lets a text cut at a width run half a point over it, so the whole point below is tried too.
    let mut cuts = std::iter::once(whole).chain([left, (left - 0.5).floor()].into_iter().map(set));
    let Some(shown) = cuts.find(|g| glyphs_end(g) <= left && shows_past_lead(g)) else {
        return TitleLine { cut: true, ..title_alone(painter, title, ty, p, slanted, room) };
    };
    let baseline = |g: &egui::Galley| g.rows.first().and_then(|r| r.glyphs.first().map(|glyph| r.pos.y + glyph.pos.y)).unwrap_or(0.0);
    let at = vec2(glyphs_end(&line.galley) + gap, baseline(&line.galley) - baseline(&shown));
    TitleLine { cut: line.cut || shown.elided, value: Some((shown, at)), ..line }
}

/// Where the last glyph of `g`'s first row ends, from its start.
fn glyphs_end(g: &egui::Galley) -> f32 {
    g.rows.first().and_then(|r| r.glyphs.last()).map_or(0.0, |glyph| glyph.max_x())
}

/// How wide `title` is at its least before what it is an instance of is cut: an ellipsis for its
/// name, then the rest whole ([`title_alone`]).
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

/// [`title_line`] without an instance's value: the title alone, as a card shows it from afar too.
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
        // All of it in one ink.
        return line(whole, cut, Some(if rest.is_empty() { f32::INFINITY } else { 0.0 }));
    };
    if cut {
        let left = room - end(&lay(rest, None));
        // egui wraps at a whole point and lets a text run half a point over it, and a name set again
        // with the rest may take a fraction more than alone, so the name is cut at each of the whole
        // points below too, the first whose line fits taken; an ellipsis is the least of it.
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
    // Cut inside the name, the line ends in the name's ink.
    let split = end(&lay(name, None));
    let glyphs = |g: &egui::Galley| g.rows.first().map_or(0, |r| r.glyphs.len());
    let in_name = whole.elided && glyphs(&whole) <= glyphs(&lay(name, None));
    line(whole, cut, Some(if in_name { f32::INFINITY } else { split }))
}

impl TitleLine {
    /// The size of the box the title takes ([`TitleLine::paint`]), its value's among it.
    pub fn size(&self) -> Vec2 {
        let own = self.galley.size();
        self.value.as_ref().map_or(own, |(g, at)| vec2(at.x + g.size().x, own.y.max(at.y + g.size().y)))
    }

    /// Draws the title with its line box's top-left corner at `at`, and gives the box it took: its
    /// value first, then the title over its underline.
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

/// A card's title as a card at `rect` shows it below [`DETAIL_ZOOM`]: alone, in the middle of the
/// card, in the card palette `p`, in the section style no smaller than at that zoom, cut to the
/// card's inset ([`title_line`]), an element's name never slanted. Where it was drawn, and whether
/// it was cut, for the card to show it whole on hover.
pub fn name_from_afar(inner: &egui::Painter, title: &CardTitle, rect: Rect, z: f32, p: &Palette) -> (Rect, bool) {
    let room = (rect.width() - 2.0 * CARD_INSET * z).max(0.0);
    let line = title_alone(inner, title, types::SECTION.scaled(z.max(DETAIL_ZOOM)), p, false, room);
    let (at, cut) = (Rect::from_center_size(rect.center(), line.size()), line.cut);
    (line.paint(inner, at.min), cut)
}

/// The row of `card` at `y` units below its top, counted across its compartments as
/// the canvas lays them out: a row takes its pitch from a little over its top; none on a
/// compartment's padding or past the last row.
pub fn row_at(card: &archforge_diagram::figure::Card, y: f32) -> Option<usize> {
    slots(card).into_iter().filter(|(_, s, _)| matches!(s, Slot::Row(_))).position(|(top, _, _)| (top - 4.0..top - 4.0 + CARD_ROW).contains(&y))
}

/// A card's places under its header, each with its top in units below the card's and the
/// compartment it is in: a row a pitch apart, an empty compartment of several still a row. Each
/// compartment is padded as the card's first and last are: its rows start as far under its
/// dividing line as the first row under the header's, and end as far over the next line as the
/// last row over the card's foot, so a pitch and a dividing line part two compartments.
pub fn slots(card: &archforge_diagram::figure::Card) -> Vec<(f32, Slot<'_>, usize)> {
    let mut out = Vec::new();
    // Where the next row sits, in pitches below the first.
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

/// The top of row `index` of `card`, counted across its compartments, in units below the card's.
pub fn row_top(card: &archforge_diagram::figure::Card, index: usize) -> Option<f32> {
    slots(card).into_iter().filter(|(_, s, _)| matches!(s, Slot::Row(_))).nth(index).map(|(top, _, _)| top)
}

/// The top of compartment `c`'s first place (its first row, or the row an empty one takes).
pub fn compartment_top(card: &archforge_diagram::figure::Card, c: usize) -> Option<f32> {
    slots(card).into_iter().find(|(_, s, at)| *at == c && !matches!(s, Slot::Line)).map(|(top, _, _)| top)
}

/// How tall `card` is to show every place it has: [`archforge_diagram::figure::Card::height`],
/// the height a command grows a node to, which lays the places out as [`slots`] does.
pub fn card_height(card: &archforge_diagram::figure::Card) -> f32 {
    card.height()
}

/// `card` with a row being typed in place: a new, blank one at the end of compartment
/// `compartment`, or row `row` (counted across the compartments) blanked under its field.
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

/// One place in a card's compartments, at its top in units below the card's.
pub enum Slot<'a> {
    Row(&'a archforge_diagram::figure::Row),
    /// The row an empty compartment of several still takes, so the line between them shows.
    Empty,
    Line,
}

/// An eyebrow as drawn: in capitals, but for a keyword between guillemets, which keeps its case
/// (`«keyword» · BILLING`).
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

/// A text a notation describes, in the user's language.
pub fn say(t: &archforge_diagram::figure::Text) -> String {
    match t {
        archforge_diagram::figure::Text::Said(template, args) => {
            let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            fmt(&tr(template), &args)
        }
        archforge_diagram::figure::Text::Plain(s) => s.clone(),
    }
}

/// A rectangle's outline in dashes of `dash` with gaps of `gap`, as the design draws the card of an
/// element of another scope.
pub fn dashed_rect(paint: &egui::Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    let r = rect.shrink(stroke.width / 2.0);
    let path = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    paint.extend(egui::Shape::dashed_line(&path, stroke, dash.max(1.0), gap.max(1.0)));
}

/// Draws a line's triangle, diamond or open arrow at `tip`, coming from `back`, a hollow one filled
/// with `bg`, at its [`mark_outline`].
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

/// A line, solid for an identifying relationship and dashed for the rest.
pub fn line(paint: &egui::Painter, points: &[Pos2], stroke: Stroke, identifying: bool, z: f32) {
    if identifying {
        paint.add(egui::Shape::line(points.to_vec(), stroke));
    } else {
        paint.add(egui::Shape::dashed_line(points, stroke, 6.0 * z.max(0.5), 4.0 * z.max(0.5)));
    }
}

/// A line's end mark at `end`, the line coming from `from`. Crow's foot: the outer mark is the
/// most (a bar for one, a crow's foot for many), the inner mark the fewest (a circle for zero, a
/// bar for one), so exactly one is two bars and one or more a bar and a crow's foot; the
/// cardinality is written under the line. A triangle is drawn with its line.
#[allow(clippy::too_many_arguments, reason = "an end is drawn from its line, its mark and the view")]
pub fn end_glyph(paint: &egui::Painter, p: &Palette, end: Pos2, from: Pos2, mark: EndMark, stroke: Stroke, z: f32, with_text: bool) {
    end_glyph_on(paint, p, end, from, mark, stroke, z, with_text, p.canvas);
}

/// [`end_glyph`] over a background `fill`, which the circle for zero is filled with.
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
    // The inner mark: a circle for zero, a bar for one.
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

/// A line's points on screen, from its source's edge to its target's, run as its style or its
/// diagram's says (straight, at right angles, around the other cards, or curved) through its
/// waypoints; a line from a card back to itself loops out of its right side. Routed in diagram
/// coordinates from the rectangles drawn, so a card being dragged takes its lines along. None
/// when an end is missing.
pub fn edge_points(d: &Drawing<'_>, e: Obj) -> Option<Vec<Pos2>> {
    let (store, view) = (d.store, d.view);
    let (Some(source), Some(target)) = (element_of(store, e, edge::SOURCE), element_of(store, e, edge::TARGET)) else { return None };
    let dragged = store.uuid(e).ok().and_then(|id| d.segment_drag.as_ref().filter(|(s, _)| *s == id)).map(|(_, route)| route);
    let points: Vec<Pos2> = if source == target {
        self_loop(d.node_rect(source), view.zoom)
    } else if let Some(route) = dragged {
        route.iter().map(|(x, y)| view.to_screen(*x, *y)).collect()
    } else {
        let rect_of = |n: Obj| d.model_rect(n);
        let via: Vec<(f64, f64)> = refs(store, e, edge::WAYPOINT).into_iter().map(|w| (real(store, w, point::X), real(store, w, point::Y))).collect();
        let way = archforge_diagram::route::way_of(store, e);
        // The other cards and notes on the diagram, which an avoiding line goes around.
        let boxes: Vec<archforge_diagram::Rect> = if way == archforge_diagram::Way::Avoiding {
            d.boxes().filter(|(n, _)| *n != source && *n != target).map(|(_, r)| r).collect()
        } else {
            Vec::new()
        };
        let at = d.spread(e);
        archforge_diagram::route(way, &rect_of(source), &rect_of(target), at, &via, &boxes).into_iter().map(|(x, y)| view.to_screen(x, y)).collect()
    };
    if points.len() < 2 || points.iter().any(|q| !q.is_finite()) {
        return None;
    }
    Some(points)
}

/// A short end text, four characters at zoom 1, sits 30 points along a level or an upright line
/// from its end, as it always has, where the end has no mark; a long one goes further, clear of the
/// card and of an arrowhead, beside the line clear of the arrowhead's wings (AR-126).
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

/// On a straight slanted route, direction (0.8, 0.6), an end text sits off the line along its true
/// normal: no corner of its box crosses the route, short or long, with or without a mark.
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

/// A short line's two end texts never overlap, a diamond at one end included: each keeps to its
/// half of the line, or the second goes to the other side; texts that clear each other keep their
/// usual places.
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
    // Far apart, each stays where it alone would be.
    let far =
        [(Pos2::ZERO, pos2(600.0, 0.0), vec2(40.0, 14.0), EndMark::FilledDiamond), (pos2(600.0, 0.0), Pos2::ZERO, vec2(40.0, 14.0), EndMark::None)];
    let c = beside_pair(far, 1.0);
    assert_eq!(c, far.map(|(e, t, s, m)| beside(e, t, s, 1.0, m)));
}

/// The loop of a line from a card back to itself leaves the card's right side and comes back to
/// it, around the card's centre.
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

/// An end handle is placed by its mark as drawn (AR-191): on a long straight line a few points past
/// the triangle's base, the arrow's strokes and the diamond's far corner, as before; where the line
/// bends close to the end it stays as clear of the mark; on a short line the two ends' handles stay
/// a hit box apart, never meeting in the middle; an end without such a mark keeps its handle.
#[cfg(test)]
#[test]
fn an_end_handle_is_placed_by_its_marks_drawn_outline_and_two_never_meet() {
    use crate::canvas::{END_HANDLE, END_HANDLE_HIT, end_handle_at, mark_outline};
    use archforge_diagram::figure::EndMark;
    // How far `at` is from the mark drawn at the route's start: from its nearest corner or edge.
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
    // A bend 13 points from the end, inside the triangle's reach: the handle turns the corner and
    // goes on until it is as clear of the triangle's base corner as on a straight line.
    let bent = [egui::pos2(0.0, 0.0), egui::pos2(13.0, 0.0), egui::pos2(13.0, 300.0)];
    for mark in [EndMark::Triangle, EndMark::FilledDiamond, EndMark::OpenArrow] {
        let at = end_handle_at(&bent, mark, 1.0).unwrap();
        assert!(clear_of(&bent, mark, at) >= END_HANDLE + 2.5, "{mark:?} at {at:?} is clear of its mark");
        assert!(at.x == 13.0 && at.y > 0.0, "{mark:?}: on the line past the bend, {at:?}");
    }
    // A short line: each handle stops half a hit box short of the middle, so they never meet and
    // both take a press; a long one is placed as before.
    for length in [10.0, 30.0, 40.0, 60.0] {
        let line = [egui::pos2(0.0, 0.0), egui::pos2(length, 0.0)];
        let back = [line[1], line[0]];
        let (a, b) = (end_handle_at(&line, EndMark::Triangle, 1.0).unwrap(), end_handle_at(&back, EndMark::FilledDiamond, 1.0).unwrap());
        let apart = (b - a).length();
        assert!(apart >= END_HANDLE_HIT.min(length) - 0.01, "{length}: the handles {apart} apart");
        assert!(a.x <= b.x, "{length}: each on its own half");
    }
}

/// The two end handles of a line bent back on itself are placed together so their hit boxes never
/// meet on screen: a short U whose ends come back close, a diamond at one and an arrow at the
/// other, gets two handles apart, falling short of the marks' clearance only as far as it must;
/// a line whose handles are apart already keeps the places each takes alone (AR-191).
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
    // A long straight line keeps the places each end takes alone.
    let straight = [egui::pos2(0.0, 0.0), egui::pos2(400.0, 0.0)];
    let backwards = [straight[1], straight[0]];
    assert_eq!(
        end_handles_at(&straight, [EndMark::Triangle, EndMark::FilledDiamond], 1.0),
        [end_handle_at(&straight, EndMark::Triangle, 1.0), end_handle_at(&backwards, EndMark::FilledDiamond, 1.0)]
    );
}

/// The line that ties a nested card to its owner's (AR-132): straight where the cards face each
/// other, its ⊕ just outside the owner's side; an elbow where they are apart both ways, the one
/// crossing fewer other cards; none where the cards overlap, which is no ownership (D4).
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
    // A card in the way of the first elbow sends the line the other way.
    let blocker = Rect::from_min_size(pos2(300.0, 20.0), egui::vec2(60.0, 60.0));
    let (points, centre) = nesting_route(owner, apart, 7.0, &[blocker]).unwrap();
    assert_eq!(centre, pos2(100.0, 107.0), "out of the owner's foot instead");
    assert_eq!(points.last().copied(), Some(pos2(400.0, 330.0)));
    let over = Rect::from_min_size(pos2(150.0, 60.0), egui::vec2(100.0, 80.0));
    assert!(nesting_route(owner, over, 7.0, &[]).is_none(), "overlapping cards draw no line");
}

/// Every crow's-foot end draws its two marks: the outer the most (a bar, or a crow's foot of two
/// lines), the inner the fewest (a circle for zero, a bar for one).
#[cfg(test)]
#[test]
fn every_relationship_end_draws_its_two_crows_foot_marks() {
    use crate::canvas::end_glyph;
    use archforge_diagram::figure::EndMark;
    // The shapes an end draws: its line segments and its circles.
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
    // Its cards lie at both ends and a quarter of the way in: the middle is empty (AR-762). The way it
    // fits, it stays in the middle.
    let cards = [card(0.0, 0.0), card(100_000.0, 480.0), card(399_800.0, 0.0)];
    fit_whole(&mut state, size, Some(wide), cards);
    assert_eq!(state.zoom, FIT_LEAST);
    centred(&state, pos2(100_100.0, 300.0));
    assert_eq!(state.notice.as_deref(), Some("This diagram is too large to show whole even at 1 %, so what is nearest its middle is shown."));
    // Too tall as well, both ways count; a package around them all is no card to show.
    let vast = Rect::from_min_size(Pos2::ZERO, vec2(400_000.0, 400_000.0));
    fit_whole(&mut state, size, Some(vast), [vast, card(0.0, 0.0), card(210_000.0, 0.0), card(300_000.0, 180_000.0)]);
    centred(&state, card(300_000.0, 180_000.0).center());
    // Nothing smaller to show: the middle.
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
