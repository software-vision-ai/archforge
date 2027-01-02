use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use archforge_mof::{Obj, Store, Value};

use crate::figure::{limbs, stick_scale};
use crate::grid::{Outline, Shape, exit_point};
use crate::{Rect, Routing, diagram, edge, style};

pub const MARGIN: f64 = 16.0;
const BEND: f64 = 48.0;
const REACH: f64 = 240.0;
const SHARED: f64 = 8.0;
const MAX_LINES: usize = 400;
const CURVE_STEPS: usize = 24;
const APART: f64 = 24.0;
const WORDS: f64 = 64.0;
const ROOM: f64 = 0.65;
const CLEAR: f64 = 12.0;
const JOG: f64 = 0.4;
const REMEMBERED: usize = 4096;
const REMEMBERED_POINTS: usize = 250_000;
const MAX_WALLS: usize = 64;
const MAX_STEPS: usize = 20_000;
const FAR: f64 = 1.0e7;

pub type P = (f64, f64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Straight,
    RightAngled,
    Avoiding,
    Curved,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lane {
    pub ends: (f64, f64),
    pub beside: f64,
    pub widest: f64,
}

impl Default for Lane {
    fn default() -> Lane {
        Lane::from((0.5, 0.5))
    }
}

impl Lane {
    fn sound(self) -> Lane {
        let share = |at: f64| if at.is_finite() { at.clamp(0.0, 1.0) } else { 0.5 };
        let (beside, widest) = if self.beside.is_finite() && self.widest.is_finite() { (self.beside, self.widest) } else { (0.0, 0.0) };
        Lane { ends: (share(self.ends.0), share(self.ends.1)), beside, widest }
    }

    fn shift(self, from: &Rect, to: &Rect) -> P {
        let ((ax, ay), (bx, by)) = (centre(from), centre(to));
        (if by < ay { self.beside } else { -self.beside }, if bx < ax { -self.beside } else { self.beside })
    }

    fn within(self, shift: f64, most: f64) -> f64 {
        if self.widest > 0.0 { shift * (most.abs() / self.widest).min(1.0) } else { 0.0 }
    }

    fn passing(leg: f64) -> f64 {
        ((leg.abs() - CLEAR) / CLEAR).clamp(0.0, 1.0)
    }
}

impl From<(f64, f64)> for Lane {
    fn from(ends: (f64, f64)) -> Lane {
        Lane { ends, beside: 0.0, widest: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

impl Side {
    fn out(self) -> (f64, f64) {
        match self {
            Side::Left => (-1.0, 0.0),
            Side::Right => (1.0, 0.0),
            Side::Top => (0.0, -1.0),
            Side::Bottom => (0.0, 1.0),
        }
    }

    fn mid(self, r: &Rect, at: f64) -> P {
        let (x, y) = (r.x + r.width * at, r.y + r.height * at);
        match self {
            Side::Left => (r.x, y),
            Side::Right => (r.x + r.width, y),
            Side::Top => (x, r.y),
            Side::Bottom => (x, r.y + r.height),
        }
    }

    fn flat(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }

    fn along(self, r: &Rect) -> (f64, f64) {
        if self.flat() { (r.y, r.height) } else { (r.x, r.width) }
    }

    fn span(self, o: &Outline) -> (f64, f64) {
        let (start, long) = self.along(&o.body);
        let limbs = match o.shape {
            Shape::Box => return (start, long),
            Shape::Ellipse => return (start + long / 6.0, long * 2.0 / 3.0),
            Shape::Stick => limbs(&o.body, stick_scale(&o.body)),
        };
        match self {
            Side::Left | Side::Right => (limbs.hands[0].1, 0.0),
            Side::Top => (limbs.neck.0, 0.0),
            Side::Bottom => {
                let lowest = o.name.iter().max_by(|a, b| a.y.total_cmp(&b.y));
                lowest.map_or((limbs.feet[0].0, limbs.feet[1].0 - limbs.feet[0].0), |line| self.along(line))
            }
        }
    }

    fn meets(self, o: &Outline, along: f64) -> P {
        let reach = if self.flat() { o.across(along) } else { o.down(along) };
        let Some((low, high)) = reach else { return self.mid(&o.body, 0.5) };
        match self {
            Side::Left => (low, along),
            Side::Right => (high, along),
            Side::Top => (along, low),
            Side::Bottom => (along, high),
        }
    }

    fn port(self, o: &Outline, at: f64) -> P {
        let (from, long) = self.span(o);
        self.meets(o, from + long * at)
    }

    fn stub(self, o: &Outline, at: f64) -> P {
        let ((x, y), (ex, ey)) = (self.port(o, at), self.mid(&o.extent(), at));
        let (dx, dy) = self.out();
        if self.flat() { (ex + dx * MARGIN, y) } else { (x, ey + dy * MARGIN) }
    }
}

fn centre(r: &Rect) -> P {
    (r.x + r.width / 2.0, r.y + r.height / 2.0)
}

pub fn way_of(store: &Store, e: Obj) -> Way {
    let routing = |owner: Obj, prop| -> Option<(Routing, bool)> {
        let s = store.get(owner, prop).ok()?.as_ref()?;
        let r = match store.get(s, style::ROUTING).ok()? {
            Value::Enum(i) => Routing::from_index(i)?,
            _ => return None,
        };
        (r != Routing::AsDiagram).then(|| (r, matches!(store.get(s, style::AVOID), Ok(Value::Bool(true)))))
    };
    let own = routing(e, edge::STYLE);
    let of_diagram = || store.container(e).ok().flatten().and_then(|(d, _)| routing(d, diagram::STYLE));
    match own.or_else(of_diagram) {
        Some((Routing::RightAngled, true)) => Way::Avoiding,
        Some((Routing::RightAngled, false)) => Way::RightAngled,
        Some((Routing::Curved, _)) => Way::Curved,
        _ => Way::Straight,
    }
}

pub fn spreads(store: &Store, d: Obj, hidden: impl Fn(Obj) -> bool, rect: impl Fn(Obj) -> Rect) -> HashMap<Obj, Lane> {
    let ends = |x: Obj| {
        let at = |p| store.get(x, p).ok().and_then(|v| v.as_ref());
        at(edge::SOURCE).zip(at(edge::TARGET)).filter(|(a, b)| a != b && at(edge::ELEMENT).is_some())
    };
    let mut rects: HashMap<Obj, Rect> = HashMap::new();
    let mut rect_of = |n: Obj| *rects.entry(n).or_insert_with(|| rect(n));
    let mut lines: Vec<(Obj, [(Obj, Rect); 2])> = Vec::new();
    let mut joining: HashMap<(Obj, Obj), Vec<usize>> = HashMap::new();
    for e in store.list(d, diagram::EDGE).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|e| !hidden(*e)) {
        let Some((s, t)) = ends(e) else { continue };
        joining.entry((s.min(t), s.max(t))).or_default().push(lines.len());
        lines.push((e, [(s, rect_of(s)), (t, rect_of(t))]));
    }
    let mut lanes = vec![Lane::default(); lines.len()];
    for ((first, _), same) in joining.into_iter().filter(|(_, same)| same.len() > 1) {
        let (apart, steps) = (spacing(&lines[same[0]].1.map(|(_, r)| r), same.len() - 1), (same.len() - 1) as f64);
        for (k, i) in same.into_iter().enumerate() {
            let far = (k as f64 - steps / 2.0) * apart;
            lanes[i] = Lane { beside: if lines[i].1[0].0 == first { far } else { -far }, widest: steps / 2.0 * apart, ..Lane::default() };
        }
    }
    let mut groups: HashMap<(Obj, Side), Vec<Place>> = HashMap::new();
    for ((e, [(s, rs), (t, rt)]), lane) in lines.iter().zip(&lanes) {
        let (x, y) = lane.shift(rs, rt);
        for (end, own, of, to, other) in [(0, *s, rs, *t, rt), (1, *t, rt, *s, rs)] {
            if let Some((side, _)) = facing(of, other) {
                let (cx, cy) = centre(other);
                let (along, beside) = if side.flat() { (cy, y) } else { (cx, x) };
                groups.entry((own, side)).or_default().push(Place { line: *e, end, to, along, beside });
            }
        }
    }
    let mut out: HashMap<Obj, Lane> = HashMap::new();
    for mut group in groups.into_values() {
        group.sort_by(|p, q| p.along.total_cmp(&q.along).then(p.line.cmp(&q.line)).then(p.end.cmp(&q.end)));
        let n = group.len();
        for (k, place) in side_by_side(group).into_iter().enumerate() {
            let at = if n > 1 { 0.2 + 0.6 * k as f64 / (n - 1) as f64 } else { 0.5 };
            let slot = &mut out.entry(place.line).or_default().ends;
            if place.end == 0 {
                slot.0 = at;
            } else {
                slot.1 = at;
            }
        }
    }
    for ((e, _), lane) in lines.iter().zip(lanes).filter(|(_, lane)| lane.widest > 0.0) {
        let ends = out.get(e).map_or(lane.ends, |placed| placed.ends);
        out.insert(*e, Lane { ends, ..lane });
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct Place {
    line: Obj,
    end: usize,
    to: Obj,
    along: f64,
    beside: f64,
}

fn side_by_side(mut group: Vec<Place>) -> Vec<Place> {
    let mut joining: HashMap<Obj, Vec<usize>> = HashMap::new();
    for (k, place) in group.iter().enumerate() {
        joining.entry(place.to).or_default().push(k);
    }
    for slots in joining.into_values().filter(|slots| slots.len() > 1) {
        let mut same: Vec<Place> = slots.iter().map(|k| group[*k]).collect();
        same.sort_by(|p, q| p.beside.total_cmp(&q.beside));
        for (k, place) in slots.into_iter().zip(same) {
            group[k] = place;
        }
    }
    group
}

fn spacing([from, to]: &[Rect; 2], steps: usize) -> f64 {
    let wide = |r: &Rect, (x, y): P| 1.0 / (x / r.width).hypot(y / r.height);
    let wanted = |(x, y): P| if steps > 1 { x.abs() * WORDS + y.abs() * APART } else { APART };
    let apart = normal(centre(from), centre(to)).map(|n| wanted(n).min(ROOM * wide(from, n).min(wide(to, n)) / steps as f64));
    apart.filter(|apart| apart.is_finite()).unwrap_or(0.0)
}

fn normal(from: P, to: P) -> Option<P> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dy);
    (long > 1e-6).then(|| (-dy / long, dx / long))
}

pub fn route(way: Way, from: &Rect, to: &Rect, at: (f64, f64), via: &[P], boxes: &[Rect]) -> Vec<P> {
    between(way, &Outline::whole(*from), &Outline::whole(*to), at, via, boxes)
}

pub fn between(way: Way, from: &Outline, to: &Outline, lane: impl Into<Lane>, via: &[P], boxes: &[Rect]) -> Vec<P> {
    let lane = lane.into().sound();
    let fine = |o: &Outline| o.name.iter().chain([&o.body]).all(|r| [r.x, r.y, r.width, r.height].iter().all(|v| v.is_finite()));
    if !fine(from) || !fine(to) || via.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return Vec::new();
    }
    let points = match way {
        Way::Straight if via.is_empty() => apart(from, to, lane.beside),
        Way::Straight => straight(from, to, via),
        _ if !via.is_empty() => through(from, to, via),
        Way::RightAngled => right_angled(from, to, lane),
        Way::Avoiding => avoiding(from, to, lane, boxes).map_or_else(|| right_angled(from, to, lane), |way| aside(way, lane)),
        Way::Curved => curved(from, to, lane),
    };
    let mut points = ended(points, to);
    points.reverse();
    let mut points = ended(points, from);
    points.reverse();
    points
}

fn ended(mut points: Vec<P>, o: &Outline) -> Vec<P> {
    let met = points.windows(2).enumerate().find_map(|(i, leg)| Some((i, o.cut(leg[0], leg[1])?)));
    if let Some((i, at)) = met {
        points.truncate(i + 1);
        if !same(at, points[i]) {
            points.push(at);
        }
    }
    points
}

fn straight(from: &Outline, to: &Outline, via: &[P]) -> Vec<P> {
    let free = |o: &Outline, q: &P| o.is_card() || !o.holds(*q);
    let ends = via.iter().position(|q| free(from, q)).zip(via.iter().rposition(|q| free(to, q)));
    let via = ends.and_then(|(first, last)| via.get(first..=last)).unwrap_or_default();
    let aim = |o: &Outline, toward: P| if o.shape == Shape::Stick { o.exit(toward) } else { centre(&o.body) };
    let mut points = vec![aim(from, via.first().copied().unwrap_or(centre(&to.body)))];
    points.extend_from_slice(via);
    points.push(aim(to, via.last().copied().unwrap_or(centre(&from.body))));
    let n = points.len();
    points[0] = from.exit(points[1]);
    points[n - 1] = to.exit(points[n - 2]);
    points
}

fn apart(from: &Outline, to: &Outline, beside: f64) -> Vec<P> {
    let (a, b) = (centre(&from.body), centre(&to.body));
    let Some((x, y)) = normal(a, b).filter(|_| beside != 0.0) else { return straight(from, to, &[]) };
    let aim = |o: &Outline, (px, py): P, toward: P| match o.shape {
        Shape::Stick => o.exit(toward),
        Shape::Box | Shape::Ellipse => (px + x * beside, py + y * beside),
    };
    let (a, b) = (aim(from, a, b), aim(to, b, a));
    let by = (b.0 - a.0, b.1 - a.1);
    let at = |share: f64| (a.0 + by.0 * share, a.1 + by.1 * share);
    let leaves = if from.shape == Shape::Stick { Some(0.0) } else { from.along(a, by).map(|(_, leaves)| leaves) };
    let enters = if to.shape == Shape::Stick { Some(1.0) } else { to.along(a, by).map(|(enters, _)| enters) };
    leaves.zip(enters).map_or_else(|| straight(from, to, &[]), |(leaves, enters)| vec![at(leaves), at(enters)])
}

fn facing(from: &Rect, to: &Rect) -> Option<(Side, Side)> {
    let gap_x = (to.x - (from.x + from.width)).max(from.x - (to.x + to.width));
    let gap_y = (to.y - (from.y + from.height)).max(from.y - (to.y + to.height));
    if gap_x <= 0.0 && gap_y <= 0.0 {
        return None;
    }
    let (fc, tc) = (centre(from), centre(to));
    Some(if gap_x >= gap_y {
        if tc.0 >= fc.0 { (Side::Right, Side::Left) } else { (Side::Left, Side::Right) }
    } else if tc.1 >= fc.1 {
        (Side::Bottom, Side::Top)
    } else {
        (Side::Top, Side::Bottom)
    })
}

fn right_angled(from: &Outline, to: &Outline, lane: Lane) -> Vec<P> {
    let (room, far) = (from.extent(), to.extent());
    let Some((out, into)) = facing(&room, &far) else { return apart(from, to, lane.beside) };
    let (x, y) = lane.shift(&room, &far);
    if let Some(line) = unbroken((out, from), (into, to), lane) {
        return simplify(line.to_vec());
    }
    let (a, b) = (out.port(from, lane.ends.0), into.port(to, lane.ends.1));
    let (edge, other) = (out.mid(&room, 0.5), into.mid(&far, 0.5));
    simplify(if out.flat() {
        let mx = (edge.0 + other.0) / 2.0 + lane.within(x, (other.0 - edge.0) * JOG) * Lane::passing(b.1 - a.1);
        vec![a, (mx, a.1), (mx, b.1), b]
    } else {
        let my = (edge.1 + other.1) / 2.0 + lane.within(y, (other.1 - edge.1) * JOG) * Lane::passing(b.0 - a.0);
        vec![a, (a.0, my), (b.0, my), b]
    })
}

fn unbroken((out, from): (Side, &Outline), (into, to): (Side, &Outline), lane: Lane) -> Option<[P; 2]> {
    let ((a, long), (b, far)) = (out.span(from), into.span(to));
    let (low, high) = (a.max(b), (a + long).min(b + far));
    let (x, y) = lane.shift(&from.extent(), &to.extent());
    let beside = if out.flat() { y } else { x };
    let along = (high - low >= SHARED.min(long).min(far).max(2.0 * lane.widest)).then_some((low + high) / 2.0 + beside)?;
    Some([out.meets(from, along), into.meets(to, along)])
}

fn through(from: &Outline, to: &Outline, via: &[P]) -> Vec<P> {
    let mut bends = vec![via[0]];
    for &q in &via[1..] {
        bends.push((q.0, bends[bends.len() - 1].1));
        bends.push(q);
    }
    let (first, last) = (bends[0], bends[bends.len() - 1]);
    let starts = if from.is_card() {
        let start = facing_point(&from.body, first);
        vec![Arrival { way: vec![(first.0, start.1), start], flaws: 0 }]
    } else {
        arrivals(from, first)
    };
    let ends = if to.is_card() { vec![Arrival { way: entering(&to.body, last), flaws: 0 }] } else { arrivals(to, last) };
    let mut ways: Vec<Joined> = starts.iter().flat_map(|start| ends.iter().map(|end| joined(start, &bends, end))).collect();
    ways.sort_by(|a, b| (a.back, a.turns).cmp(&(b.back, b.turns)).then(a.long.total_cmp(&b.long)));
    let least = ways.first().map_or(0, |way| way.back);
    let best = ways.iter().position(|way| way.back == least && way.reaches(from, to)).unwrap_or(0);
    simplify(ways.into_iter().nth(best).map(|way| way.points).unwrap_or_default())
}

fn entering(r: &Rect, last: P) -> Vec<P> {
    let end = facing_point(r, last);
    if (end.0 - last.0).abs() <= 1e-9 || (end.1 - last.1).abs() <= 1e-9 {
        return vec![end];
    }
    let flank = (end.0 - r.x).abs() < 1e-9 || (end.0 - (r.x + r.width)).abs() < 1e-9;
    vec![if flank { (last.0, end.1) } else { (end.0, last.1) }, end]
}

fn facing_point(r: &Rect, q: P) -> P {
    let inside_x = q.0 > r.x && q.0 < r.x + r.width;
    let inside_y = q.1 > r.y && q.1 < r.y + r.height;
    match (inside_x, inside_y) {
        (true, false) => (q.0, if q.1 <= r.y { r.y } else { r.y + r.height }),
        (false, true) => (if q.0 <= r.x { r.x } else { r.x + r.width }, q.1),
        _ => exit_point(r, q),
    }
}

struct Arrival {
    way: Vec<P>,
    flaws: usize,
}

struct Joined {
    points: Vec<P>,
    back: usize,
    turns: usize,
    long: f64,
}

impl Joined {
    fn reaches(&self, from: &Outline, to: &Outline) -> bool {
        let meets = |o: &Outline, points: &[P]| {
            let met = points.windows(2).position(|leg| o.cut(leg[0], leg[1]).is_some());
            met.is_none_or(|leg| leg + 2 == points.len())
        };
        let back: Vec<P> = self.points.iter().rev().copied().collect();
        meets(to, &self.points) && meets(from, &back)
    }
}

fn joined(start: &Arrival, bends: &[P], end: &Arrival) -> Joined {
    let points: Vec<P> = start.way.iter().rev().chain(bends).chain(&end.way).copied().collect();
    let legs: Vec<P> = points.windows(2).map(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1)).filter(|leg| !same(*leg, (0.0, 0.0))).collect();
    let (mut back, mut turns) = (0usize, 0usize);
    for w in legs.windows(2) {
        let along = w[0].0 * w[1].0 + w[0].1 * w[1].1;
        back += usize::from(parallel(w[0], w[1]) && along < 0.0);
        turns += usize::from(!parallel(w[0], w[1]));
    }
    let (first, last) = (bends[0], bends[bends.len() - 1]);
    let unbent = usize::from(start.unbends(first, bends[1..].iter().chain(&end.way)))
        + usize::from(end.unbends(last, bends[..bends.len() - 1].iter().rev().chain(&start.way)));
    Joined { points, back, turns: turns + unbent + start.flaws + end.flaws, long: legs.iter().map(|leg| leg.0.abs() + leg.1.abs()).sum() }
}

impl Arrival {
    fn unbends<'a>(&self, q: P, mut beyond: impl Iterator<Item = &'a P>) -> bool {
        let (near, far) = (self.way.iter().find(|p| !same(**p, q)), beyond.find(|p| !same(**p, q)));
        self.way.len() > 1 && near.zip(far).is_some_and(|(near, far)| parallel((near.0 - q.0, near.1 - q.1), (q.0 - far.0, q.1 - far.1)))
    }
}

fn parallel(a: P, b: P) -> bool {
    (a.0 * b.1 - a.1 * b.0).abs() <= 1e-9
}

fn arrivals(o: &Outline, q: P) -> Vec<Arrival> {
    let mut ways = if o.covers(q) { leaving(o, q) } else { straight_on(o, q) };
    ways.extend(turning(o, q));
    if ways.is_empty() {
        ways.push(Arrival { way: vec![o.exit(q)], flaws: 0 });
    }
    ways
}

fn leaving(o: &Outline, q: P) -> Vec<Arrival> {
    let level = o.across(q.1).map(|(left, right)| [(left, q.1), (right, q.1)]);
    let upright = o.down(q.0).map(|(top, bottom)| [(q.0, top), (q.0, bottom)]);
    level.into_iter().chain(upright).flatten().map(|end| Arrival { way: vec![end], flaws: 0 }).collect()
}

fn straight_on(o: &Outline, q: P) -> Vec<Arrival> {
    let (all, (cx, cy)) = (o.extent(), centre(&o.body));
    let under = if o.shape == Shape::Stick { o.body.y + o.body.height } else { all.y + all.height };
    let across = (if q.0 < cx { all.x + all.width } else { all.x }, q.1);
    let down = (q.0, if q.1 < cy { under } else { all.y });
    let named = name_of(o).is_some_and(|name| [name.y, name.y + name.height].iter().any(|edge| (edge - q.1).abs() < 1e-9));
    let met = |end: P, by: P| {
        let grazes =
            o.shape == Shape::Ellipse && [-1.0, 1.0].iter().any(|side| o.first_met(shifted(q, by, *side), shifted(end, by, *side)).is_none());
        Some(Arrival { way: vec![o.first_met(q, end)?], flaws: if grazes { 2 } else { 0 } })
    };
    let level = (!named).then(|| met(across, (0.0, SHARED / 2.0))).flatten();
    level.into_iter().chain(met(down, (SHARED / 2.0, 0.0))).collect()
}

fn turning(o: &Outline, q: P) -> impl Iterator<Item = Arrival> {
    let name = name_of(o).map(|name| [Side::Left, Side::Right].map(|side| (side, side.meets(o, centre(&name).1))));
    let ports: Vec<(Side, P)> = SIDES.iter().map(|side| (*side, side.port(o, 0.5))).chain(name.into_iter().flatten()).collect();
    let open = o.shape == Shape::Stick;
    ports.into_iter().filter_map(move |(side, end)| {
        let (corner, (dx, dy)) = (if side.flat() { (q.0, end.1) } else { (end.0, q.1) }, side.out());
        let room = (corner.0 - end.0) * dx + (corner.1 - end.1) * dy;
        let flaws = match () {
            () if room <= 1e-6 => 2,
            () if open && side.flat() => 0,
            () => usize::from(room < MARGIN),
        };
        (room > -1e-6).then(|| Arrival { way: vec![corner, end], flaws })
    })
}

fn name_of(o: &Outline) -> Option<Rect> {
    o.name.iter().copied().reduce(|all, line| all.union(&line))
}

fn shifted(at: P, by: P, times: f64) -> P {
    (at.0 + by.0 * times, at.1 + by.1 * times)
}

pub(crate) fn same(a: P, b: P) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

fn curved(from: &Outline, to: &Outline, lane: Lane) -> Vec<P> {
    let (room, far) = (from.extent(), to.extent());
    let Some((out, into)) = facing(&room, &far) else { return apart(from, to, lane.beside) };
    let (a, b) = (out.port(from, lane.ends.0), into.port(to, lane.ends.1));
    let (wide, high) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
    let span = (wide + high) * 0.4;
    let gap = if out.flat() { wide } else { high };
    let k = if lane.widest > 0.0 { span.min(gap) } else { span }.max(40.0);
    let (o, i) = (out.out(), into.out());
    let (x, y) = lane.shift(&room, &far);
    let aside = |shift: f64, leg: f64| lane.within(shift, k / 2.0) * Lane::passing(leg);
    let (x, y) = if out.flat() { (aside(x, b.1 - a.1), 0.0) } else { (0.0, aside(y, b.0 - a.0)) };
    let c1 = (a.0 + o.0 * k + x, a.1 + o.1 * k + y);
    let c2 = (b.0 + i.0 * k + x, b.1 + i.1 * k + y);
    (0..=CURVE_STEPS)
        .map(|s| {
            let t = s as f64 / CURVE_STEPS as f64;
            let u = 1.0 - t;
            let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (w0 * a.0 + w1 * c1.0 + w2 * c2.0 + w3 * b.0, w0 * a.1 + w1 * c1.1 + w2 * c2.1 + w3 * b.1)
        })
        .collect()
}

fn simplify(points: Vec<P>) -> Vec<P> {
    let mut out: Vec<P> = Vec::with_capacity(points.len());
    for q in points {
        if out.last().is_some_and(|l| same(*l, q)) {
            continue;
        }
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let collinear = ((a.0 - b.0).abs() < 1e-9 && (b.0 - q.0).abs() < 1e-9) || ((a.1 - b.1).abs() < 1e-9 && (b.1 - q.1).abs() < 1e-9);
            if collinear {
                out.pop();
            }
        }
        out.push(q);
    }
    out
}

fn grown(r: &Rect, m: f64) -> Rect {
    Rect::new(r.x - m, r.y - m, r.width + 2.0 * m, r.height + 2.0 * m)
}

fn inside(r: &Rect, x: f64, y: f64) -> bool {
    x > r.x + 1e-9 && x < r.x + r.width - 1e-9 && y > r.y + 1e-9 && y < r.y + r.height - 1e-9
}

fn lines(mut at: Vec<f64>) -> Vec<f64> {
    at.retain(|v| v.is_finite());
    at.sort_by(f64::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    let mut out = Vec::with_capacity(at.len() * 2);
    for w in at.windows(2) {
        out.push(w[0]);
        out.push((w[0] + w[1]) / 2.0);
    }
    out.extend(at.last());
    if out.len() > MAX_LINES {
        out = at;
        if out.len() > MAX_LINES {
            let middle = (out[0] + out[out.len() - 1]) / 2.0;
            out.sort_by(|p, q| (p - middle).abs().total_cmp(&(q - middle).abs()));
            out.truncate(MAX_LINES);
            out.sort_by(f64::total_cmp);
        }
    }
    out
}

fn avoiding(source: &Outline, target: &Outline, lane: Lane, boxes: &[Rect]) -> Option<Vec<P>> {
    let (from, to) = (&source.extent(), &target.extent());
    let (out, into) = facing(from, to)?;
    let far = |r: &Rect| [r.x, r.y, r.x + r.width, r.y + r.height].iter().any(|v| v.abs() > FAR);
    if far(from) || far(to) {
        return None;
    }
    let left = from.x.min(to.x) - REACH;
    let top = from.y.min(to.y) - REACH;
    let right = (from.x + from.width).max(to.x + to.width) + REACH;
    let bottom = (from.y + from.height).max(to.y + to.height) + REACH;
    let window = Rect::new(left, top, right - left, bottom - top);
    let near = |r: &Rect| r.x < window.x + window.width && r.x + r.width > window.x && r.y < window.y + window.height && r.y + r.height > window.y;
    let (starts, ends) = (ports(source, out, lane.ends.0, lane), ports(target, into, lane.ends.1, lane));
    let mut walls: Vec<Rect> = boxes
        .iter()
        .filter(|r| near(r) && !far(r))
        .map(|r| grown(r, MARGIN - 1.0))
        .filter(|w| !starts.iter().chain(&ends).any(|port| inside(w, port.stub.0, port.stub.1)))
        .collect();
    if walls.len() > MAX_WALLS {
        let ((ax, ay), (bx, by)) = (centre(from), centre(to));
        let (mx, my) = ((ax + bx) / 2.0, (ay + by) / 2.0);
        let distance = |w: &Rect| {
            let (cx, cy) = centre(w);
            (cx - mx).abs() + (cy - my).abs()
        };
        walls.sort_by(|p, q| distance(p).total_cmp(&distance(q)));
        walls.truncate(MAX_WALLS);
    }
    let clear = |[a, b]: &[P; 2]| {
        let run = Rect::new(a.0.min(b.0), a.1.min(b.1), (b.0 - a.0).abs(), (b.1 - a.1).abs());
        !walls.iter().chain(boxes).any(|w| w.x < run.x + run.width && run.x < w.x + w.width && w.y < run.y + run.height && run.y < w.y + w.height)
    };
    if !(source.is_card() && target.is_card())
        && let Some(line) = unbroken((out, source), (into, target), lane).filter(clear)
    {
        return Some(line.to_vec());
    }
    let key = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for port in starts.iter().chain(&ends) {
            port.share.to_bits().hash(&mut h);
        }
        for o in [source, target] {
            (o.shape as u8, o.name.len()).hash(&mut h);
        }
        for r in [&source.body, &target.body].into_iter().chain(&source.name).chain(&target.name).chain(&walls) {
            for v in [r.x, r.y, r.width, r.height] {
                v.to_bits().hash(&mut h);
            }
        }
        h.finish()
    };
    let memory = MEMORY.get_or_init(|| Mutex::new(Memory::default()));
    if let Some(known) = memory.lock().unwrap_or_else(PoisonError::into_inner).routes.get(&key).cloned() {
        return known;
    }
    let found = search(source, target, &walls, &starts, &ends, window);
    let mut m = memory.lock().unwrap_or_else(PoisonError::into_inner);
    let points = found.as_ref().map_or(0, Vec::len);
    if m.routes.len() >= REMEMBERED || m.points + points > REMEMBERED_POINTS {
        m.routes.clear();
        m.points = 0;
    }
    m.points += points;
    m.routes.insert(key, found.clone());
    found
}

#[derive(Debug, Clone, Copy)]
struct Port {
    side: Side,
    share: f64,
    stub: P,
}

fn ports(o: &Outline, facing: Side, at: f64, lane: Lane) -> [Port; 4] {
    let turned = |side: Side| matches!(side, Side::Right | Side::Top);
    SIDES.map(|side| {
        let share = if lane.widest > 0.0 && turned(side) != turned(facing) { 1.0 - at } else { at };
        Port { side, share, stub: side.stub(o, share) }
    })
}

fn aside(mut way: Vec<P>, lane: Lane) -> Vec<P> {
    let legs = way.len().saturating_sub(1);
    if legs < 3 || lane.widest <= 0.0 {
        return way;
    }
    let by = lane.beside * (CLEAR / lane.widest).min(1.0);
    let moves: Vec<P> = way[1..legs]
        .windows(2)
        .map(|leg| {
            let far = by * Lane::passing((leg[1].0 - leg[0].0).hypot(leg[1].1 - leg[0].1));
            normal(leg[0], leg[1]).map_or((0.0, 0.0), |(x, y)| (x * far, y * far))
        })
        .collect();
    for (k, (x, y)) in moves.into_iter().enumerate() {
        for corner in &mut way[k + 1..=k + 2] {
            *corner = (corner.0 + x, corner.1 + y);
        }
    }
    way
}

#[derive(Default)]
struct Memory {
    routes: HashMap<u64, Option<Vec<P>>>,
    points: usize,
}

static MEMORY: OnceLock<Mutex<Memory>> = OnceLock::new();
static GAVE_UP: AtomicBool = AtomicBool::new(false);

fn search(source: &Outline, target: &Outline, walls: &[Rect], starts: &[Port], ends: &[Port], window: Rect) -> Option<Vec<P>> {
    let (from, to) = (&source.extent(), &target.extent());
    let (left, top, right, bottom) = (window.x, window.y, window.x + window.width, window.y + window.height);
    let mut xs = vec![left, right];
    let mut ys = vec![top, bottom];
    for w in walls.iter().chain([&grown(from, MARGIN), &grown(to, MARGIN)]) {
        xs.extend([w.x, w.x + w.width]);
        ys.extend([w.y, w.y + w.height]);
    }
    for Port { stub: q, .. } in starts.iter().chain(ends) {
        xs.push(q.0);
        ys.push(q.1);
    }
    let (xs, ys) = (lines(xs), lines(ys));
    let index = |v: f64, along: &[f64]| along.iter().position(|a| (a - v).abs() < 1e-6);
    let own = [grown(from, MARGIN - 1.0), grown(to, MARGIN - 1.0)];
    let blocked = |x: f64, y: f64| walls.iter().chain(&own).any(|w| inside(w, x, y));
    let open = |a: (usize, usize), b: (usize, usize)| {
        let (x, y) = ((xs[a.0] + xs[b.0]) / 2.0, (ys[a.1] + ys[b.1]) / 2.0);
        !blocked(xs[b.0], ys[b.1]) && !blocked(x, y)
    };
    let cost = |v: f64| (v * 100.0).round() as i64;
    let goal: HashMap<(usize, usize), Port> =
        ends.iter().filter_map(|port| Some(((index(port.stub.0, &xs)?, index(port.stub.1, &ys)?), *port))).collect();
    let (gx, gy) = centre(to);
    let guess = |c: (usize, usize)| cost((xs[c.0] - gx).abs() + (ys[c.1] - gy).abs());
    let mut best: HashMap<((usize, usize), u8), i64> = HashMap::new();
    let mut came: HashMap<((usize, usize), u8), ((usize, usize), u8)> = HashMap::new();
    let mut queue = BinaryHeap::new();
    for Port { side, stub: q, .. } in starts {
        let Some(c) = index(q.0, &xs).zip(index(q.1, &ys)) else { continue };
        if blocked(q.0, q.1) {
            continue;
        }
        let d = side_dir(*side);
        best.insert((c, d), cost(MARGIN));
        queue.push(Reverse((cost(MARGIN).saturating_add(guess(c)), cost(MARGIN), c, d)));
    }
    let mut found = None;
    let mut steps = 0usize;
    while let Some(Reverse((_, g, c, d))) = queue.pop() {
        steps += 1;
        if steps > MAX_STEPS {
            if !GAVE_UP.swap(true, Ordering::Relaxed) {
                log::info!("a line's way around the tables took too long to find; it is drawn plain");
            }
            return None;
        }
        if best.get(&(c, d)).is_some_and(|b| *b < g) {
            continue;
        }
        if let Some(port) = goal.get(&c)
            && !blocked(xs[c.0], ys[c.1])
        {
            let inward = opposite(side_dir(port.side));
            if d == inward {
                found = Some((c, d, *port));
                break;
            }
        }
        for nd in 0..4u8 {
            let next = match nd {
                0 if c.0 > 0 => (c.0 - 1, c.1),
                1 if c.0 + 1 < xs.len() => (c.0 + 1, c.1),
                2 if c.1 > 0 => (c.0, c.1 - 1),
                3 if c.1 + 1 < ys.len() => (c.0, c.1 + 1),
                _ => continue,
            };
            if nd == opposite(d) || !open(c, next) {
                continue;
            }
            let step = (xs[next.0] - xs[c.0]).abs() + (ys[next.1] - ys[c.1]).abs();
            let ng = g.saturating_add(cost(step)).saturating_add(if nd == d { 0 } else { cost(BEND) });
            if best.get(&(next, nd)).is_none_or(|b| ng < *b) {
                best.insert((next, nd), ng);
                came.insert((next, nd), (c, d));
                queue.push(Reverse((ng.saturating_add(guess(next)), ng, next, nd)));
            }
        }
    }
    let (mut c, mut d, end) = found?;
    let mut path = vec![end.side.port(target, end.share)];
    loop {
        path.push((xs[c.0], ys[c.1]));
        match came.get(&(c, d)) {
            Some(&(pc, pd)) => (c, d) = (pc, pd),
            None => break,
        }
    }
    let start = starts.iter().find(|port| index(port.stub.0, &xs) == Some(c.0) && index(port.stub.1, &ys) == Some(c.1))?;
    path.push(start.side.port(source, start.share));
    path.reverse();
    Some(simplify(path))
}

fn side_dir(side: Side) -> u8 {
    match side {
        Side::Left => 0,
        Side::Right => 1,
        Side::Top => 2,
        Side::Bottom => 3,
    }
}

fn opposite(d: u8) -> u8 {
    match d {
        0 => 1,
        1 => 0,
        2 => 3,
        _ => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect::new(x, y, w, h)
    }

    fn right_angles(points: &[P]) -> bool {
        points.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 1e-6 || (w[0].1 - w[1].1).abs() < 1e-6)
    }

    fn crosses(points: &[P], b: &Rect) -> bool {
        points.windows(2).any(|w| {
            (0..=50).any(|s| {
                let t = s as f64 / 50.0;
                inside(b, w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t)
            })
        })
    }

    #[test]
    fn a_straight_line_runs_from_border_to_border() {
        let line = route(Way::Straight, &r(0.0, 0.0, 100.0, 50.0), &r(300.0, 0.0, 100.0, 50.0), (0.5, 0.5), &[], &[]);
        assert_eq!(line, vec![(100.0, 25.0), (300.0, 25.0)]);
    }

    #[test]
    fn a_right_angled_line_goes_straight_across_a_shared_band_and_bends_twice_otherwise() {
        let across = route(Way::RightAngled, &r(0.0, 0.0, 100.0, 100.0), &r(300.0, 50.0, 100.0, 100.0), (0.5, 0.5), &[], &[]);
        assert_eq!(across, vec![(100.0, 75.0), (300.0, 75.0)]);
        let bent = route(Way::RightAngled, &r(0.0, 0.0, 100.0, 50.0), &r(300.0, 200.0, 100.0, 50.0), (0.5, 0.5), &[], &[]);
        assert!(right_angles(&bent) && bent.len() == 4, "{bent:?}");
        assert_eq!((bent[0], bent[3]), ((100.0, 25.0), (300.0, 225.0)));
        let down = route(Way::RightAngled, &r(0.0, 0.0, 100.0, 50.0), &r(0.0, 300.0, 100.0, 50.0), (0.5, 0.5), &[], &[]);
        assert_eq!(down, vec![(50.0, 50.0), (50.0, 300.0)]);
    }

    #[test]
    fn an_avoiding_line_goes_around_the_box_in_its_way() {
        let (a, b) = (r(0.0, 0.0, 100.0, 60.0), r(500.0, 0.0, 100.0, 60.0));
        let wall = r(220.0, -40.0, 120.0, 140.0);
        let plain = route(Way::RightAngled, &a, &b, (0.5, 0.5), &[], &[wall]);
        assert!(crosses(&plain, &wall), "the plain route runs through it");
        let around = route(Way::Avoiding, &a, &b, (0.5, 0.5), &[], &[wall]);
        assert!(right_angles(&around), "{around:?}");
        assert!(!crosses(&around, &grown(&wall, MARGIN - 2.0)), "{around:?}");
        assert!(!crosses(&around, &a) && !crosses(&around, &b), "{around:?}");
        assert!(SIDES.iter().any(|s| around.first() == Some(&s.mid(&a, 0.5))), "it starts on a side's middle: {around:?}");
        assert!(SIDES.iter().any(|s| around.last() == Some(&s.mid(&b, 0.5))), "it ends on a side's middle: {around:?}");
        assert_eq!(route(Way::Avoiding, &a, &b, (0.5, 0.5), &[], &[]), route(Way::RightAngled, &a, &b, (0.5, 0.5), &[], &[]));
    }

    #[test]
    fn an_avoiding_line_is_level_between_figures_and_keeps_its_places_between_cards() {
        let (a, b) = (r(0.0, 0.0, 200.0, 100.0), r(500.0, 40.0, 200.0, 100.0));
        let figures = between(Way::Avoiding, &Outline::ellipse(a), &Outline::ellipse(b), (0.5, 0.5), &[], &[]);
        assert!(figures.len() == 2 && figures[0].1 == figures[1].1, "{figures:?}");
        let cards = route(Way::Avoiding, &a, &b, (0.5, 0.5), &[], &[]);
        assert!(right_angles(&cards) && cards.len() == 4, "{cards:?}");
        assert_eq!((cards[0], cards[3]), ((200.0, 50.0), (500.0, 90.0)), "each end at its own card's middle");
        let wall = r(330.0, 0.0, 40.0, 140.0);
        let around = between(Way::Avoiding, &Outline::ellipse(a), &Outline::ellipse(b), (0.5, 0.5), &[], &[wall]);
        assert!(right_angles(&around) && !crosses(&around, &wall), "{around:?}");
    }

    #[test]
    fn a_bend_right_on_a_cards_border_ends_the_line_there() {
        let card = r(300.0, 0.0, 100.0, 50.0);
        for (q, other) in
            [((350.0, 0.0), (300.0, -300.0)), ((350.0, 50.0), (300.0, 300.0)), ((300.0, 25.0), (0.0, 0.0)), ((400.0, 25.0), (600.0, 0.0))]
        {
            let other = r(other.0, other.1, 100.0, 50.0);
            for way in [Way::RightAngled, Way::Avoiding, Way::Curved] {
                let (to, from) = (route(way, &other, &card, (0.5, 0.5), &[q], &[]), route(way, &card, &other, (0.5, 0.5), &[q], &[]));
                assert_eq!((to.last(), from.first()), (Some(&q), Some(&q)), "{way:?}: {to:?}, {from:?}");
                assert!(!crosses(&to, &card) && !crosses(&from, &card), "{way:?} {q:?} behind the card: {to:?}, {from:?}");
            }
        }
    }

    #[test]
    fn the_lines_along_a_use_cases_side_end_within_two_thirds_of_it() {
        let (at, other) = (r(500.0, 0.0, 240.0, 90.0), r(0.0, 300.0, 100.0, 50.0));
        let goal = Outline::ellipse(at);
        for way in [Way::RightAngled, Way::Curved] {
            for share in [0.0, 0.1, 0.5, 0.9, 1.0] {
                let line = between(way, &Outline::whole(other), &goal, (0.5, share), &[], &[]);
                let (x, y) = line[line.len() - 1];
                assert!((15.0 - 1e-6..=75.0 + 1e-6).contains(&y), "{way:?} at {share}: {line:?}");
                assert!((x - goal.across(y).unwrap().0).abs() < 1e-6, "{way:?} at {share} ends on the curve: {line:?}");
            }
        }
    }

    #[test]
    fn a_way_found_for_a_card_is_not_taken_for_an_ellipse_of_its_size() {
        let (a, b) = (r(3.0, 7.0, 200.0, 90.0), r(503.0, 307.0, 240.0, 90.0));
        let line = |from: &Outline, to: &Outline| between(Way::Avoiding, from, to, (0.2, 0.2), &[], &[]);
        let (card, goal) = (line(&Outline::whole(a), &Outline::whole(b)), line(&Outline::whole(a), &Outline::ellipse(b)));
        assert_eq!(card[card.len() - 1].1, b.y, "on the card's border: {card:?}");
        let ((x, y), (cx, cy)) = (goal[goal.len() - 1], b.center());
        assert!((((x - cx) / 120.0).hypot((y - cy) / 45.0) - 1.0).abs() < 1e-9, "on the curve: {goal:?}");
    }

    #[test]
    fn a_bend_under_a_figure_turns_no_straight_line() {
        let (actor, goal) = (Outline::stick(r(0.0, 0.0, 44.0, 74.0), Vec::new()), Outline::ellipse(r(300.0, 100.0, 240.0, 92.0)));
        let line = |via: &[P]| between(Way::Straight, &actor, &goal, (0.5, 0.5), via, &[]);
        for under in [(30.0, 60.0), (360.0, 130.0)] {
            assert_eq!(line(&[under]), line(&[]), "{under:?}");
        }
        assert_eq!(line(&[(30.0, 60.0), (200.0, 0.0), (360.0, 130.0)]), line(&[(200.0, 0.0)]));
    }

    #[test]
    fn a_box_with_no_way_around_leaves_the_plain_route() {
        let (a, b) = (r(0.0, 0.0, 100.0, 60.0), r(500.0, 0.0, 100.0, 60.0));
        let walls = [
            r(-400.0, -400.0, 1400.0, 300.0),
            r(-400.0, 160.0, 1400.0, 300.0),
            r(-400.0, -100.0, 300.0, 260.0),
            r(700.0, -100.0, 300.0, 260.0),
            r(250.0, -100.0, 100.0, 260.0),
        ];
        let line = route(Way::Avoiding, &a, &b, (0.5, 0.5), &[], &walls);
        assert_eq!(line, route(Way::RightAngled, &a, &b, (0.5, 0.5), &[], &[]));
    }

    #[test]
    fn a_crowded_or_far_off_diagram_gives_the_plain_route_quickly() {
        let (a, b) = (r(0.0, 0.0, 100.0, 60.0), r(4000.0, 3000.0, 100.0, 60.0));
        let crowd: Vec<Rect> = (0..900).map(|i| r(200.0 + (i % 30) as f64 * 130.0, 100.0 + (i / 30) as f64 * 95.0, 60.0, 40.0)).collect();
        let started = std::time::Instant::now();
        let line = route(Way::Avoiding, &a, &b, (0.5, 0.5), &[], &crowd);
        assert!(line.len() >= 2 && started.elapsed() < std::time::Duration::from_secs(2), "{:?}", started.elapsed());
        let far = r(1.0e12, 0.0, 100.0, 60.0);
        assert_eq!(route(Way::Avoiding, &a, &far, (0.5, 0.5), &[], &[]), route(Way::RightAngled, &a, &far, (0.5, 0.5), &[], &[]));
    }

    #[test]
    fn a_curve_leaves_and_enters_along_the_sides_normals() {
        let line = route(Way::Curved, &r(0.0, 0.0, 100.0, 50.0), &r(300.0, 200.0, 100.0, 50.0), (0.5, 0.5), &[], &[]);
        assert_eq!(line.len(), CURVE_STEPS + 1);
        assert_eq!((line[0], line[CURVE_STEPS]), ((100.0, 25.0), (300.0, 225.0)));
        assert!(line[1].0 > line[0].0 && (line[1].1 - line[0].1).abs() < (line[1].0 - line[0].0), "leaves to the right");
    }

    #[test]
    fn a_bend_stays_on_the_line_between_an_actor_and_a_use_case() {
        let actor = Outline::stick(r(64.0, 0.0, 44.0, 74.0), vec![r(56.0, 87.5, 60.0, 18.0)]);
        for (x, y) in [(-330.0, 130.0), (-330.0, -230.0), (280.0, 180.0), (260.0, -150.0)] {
            let goal = Outline::ellipse(r(x, y, 240.0, 92.0));
            for q in (0..130 * 90).map(|i| (f64::from(i % 130) * 7.0 - 390.0, f64::from(i / 130) * 7.0 - 300.0)) {
                if actor.extent().contains(q.0, q.1) || goal.extent().contains(q.0, q.1) {
                    continue;
                }
                for (from, to) in [(&actor, &goal), (&goal, &actor)] {
                    let line = between(Way::RightAngled, from, to, (0.5, 0.5), &[q], &[]);
                    let on = |w: &[P]| {
                        let (low, high) = ((w[0].0.min(w[1].0), w[0].1.min(w[1].1)), (w[0].0.max(w[1].0), w[0].1.max(w[1].1)));
                        q.0 > low.0 - 1e-6 && q.0 < high.0 + 1e-6 && q.1 > low.1 - 1e-6 && q.1 < high.1 + 1e-6
                    };
                    assert!(right_angles(&line) && line.windows(2).any(on), "{q:?} to ({x}, {y}): {line:?}");
                }
            }
        }
    }

    #[test]
    fn waypoints_are_kept_and_nothing_breaks_on_odd_input() {
        let line = route(Way::Avoiding, &r(0.0, 0.0, 100.0, 50.0), &r(300.0, 200.0, 100.0, 50.0), (0.5, 0.5), &[(200.0, 100.0)], &[]);
        assert!(right_angles(&line) && line.contains(&(200.0, 100.0)), "{line:?}");
        assert!(route(Way::RightAngled, &r(f64::NAN, 0.0, 1.0, 1.0), &r(0.0, 0.0, 1.0, 1.0), (0.5, 0.5), &[], &[]).is_empty());
        let overlap = route(Way::Avoiding, &r(0.0, 0.0, 100.0, 100.0), &r(50.0, 50.0, 100.0, 100.0), (0.5, 0.5), &[], &[]);
        assert_eq!(overlap.len(), 2);
    }
}
