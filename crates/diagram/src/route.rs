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
        if o.shape != Shape::Stick {
            return self.along(&o.body);
        }
        let limbs = limbs(&o.body, stick_scale(&o.body));
        match self {
            Side::Left | Side::Right => (limbs.hands[0].1, 0.0),
            Side::Top => (limbs.neck.0, 0.0),
            Side::Bottom => o.name.last().map_or((limbs.feet[0].0, limbs.feet[1].0 - limbs.feet[0].0), |line| self.along(line)),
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

pub fn spreads(store: &Store, d: Obj, hidden: impl Fn(Obj) -> bool, rect: impl Fn(Obj) -> Rect) -> HashMap<Obj, (f64, f64)> {
    let ends = |x: Obj| {
        let at = |p| store.get(x, p).ok().and_then(|v| v.as_ref());
        at(edge::SOURCE).zip(at(edge::TARGET)).filter(|(a, b)| a != b && at(edge::ELEMENT).is_some())
    };
    let mut groups: HashMap<(Obj, Side), Vec<(f64, Obj, usize)>> = HashMap::new();
    let mut rects: HashMap<Obj, Rect> = HashMap::new();
    let mut rect_of = |n: Obj| *rects.entry(n).or_insert_with(|| rect(n));
    for e in store.list(d, diagram::EDGE).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|e| !hidden(*e)) {
        let Some((s, t)) = ends(e) else { continue };
        let (rs, rt) = (rect_of(s), rect_of(t));
        for (end, own, other) in [(0, (s, rs), rt), (1, (t, rt), rs)] {
            if let Some((side, _)) = facing(&own.1, &other) {
                let (cx, cy) = centre(&other);
                let along = if matches!(side, Side::Top | Side::Bottom) { cx } else { cy };
                groups.entry((own.0, side)).or_default().push((along, e, end));
            }
        }
    }
    let mut out: HashMap<Obj, (f64, f64)> = HashMap::new();
    for mut group in groups.into_values() {
        group.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.cmp(&q.1)).then(p.2.cmp(&q.2)));
        let n = group.len();
        for (k, (_, e, end)) in group.into_iter().enumerate() {
            let at = if n > 1 { 0.2 + 0.6 * k as f64 / (n - 1) as f64 } else { 0.5 };
            let slot = out.entry(e).or_insert((0.5, 0.5));
            if end == 0 {
                slot.0 = at;
            } else {
                slot.1 = at;
            }
        }
    }
    out
}

pub fn route(way: Way, from: &Rect, to: &Rect, at: (f64, f64), via: &[P], boxes: &[Rect]) -> Vec<P> {
    between(way, &Outline::whole(*from), &Outline::whole(*to), at, via, boxes)
}

pub fn between(way: Way, from: &Outline, to: &Outline, at: (f64, f64), via: &[P], boxes: &[Rect]) -> Vec<P> {
    let at = (if at.0.is_finite() { at.0.clamp(0.0, 1.0) } else { 0.5 }, if at.1.is_finite() { at.1.clamp(0.0, 1.0) } else { 0.5 });
    let fine = |o: &Outline| o.name.iter().chain([&o.body]).all(|r| [r.x, r.y, r.width, r.height].iter().all(|v| v.is_finite()));
    if !fine(from) || !fine(to) || via.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return Vec::new();
    }
    let points = match way {
        Way::Straight => straight(from, to, via),
        _ if !via.is_empty() => through(from, to, via),
        Way::RightAngled => right_angled(from, to, at),
        Way::Avoiding => avoiding(from, to, at, boxes).unwrap_or_else(|| right_angled(from, to, at)),
        Way::Curved => curved(from, to, at),
    };
    let mut points = ended(points, to);
    points.reverse();
    let mut points = ended(points, from);
    points.reverse();
    points
}

fn ended(mut points: Vec<P>, o: &Outline) -> Vec<P> {
    if o.is_card() {
        return points;
    }
    let met = points.windows(2).enumerate().find_map(|(i, leg)| Some((i, o.first_met(leg[0], leg[1])?)));
    if let Some((i, at)) = met.filter(|(_, at)| !same(*at, points[0])) {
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

fn right_angled(from: &Outline, to: &Outline, at: (f64, f64)) -> Vec<P> {
    let (room, far) = (from.extent(), to.extent());
    let Some((out, into)) = facing(&room, &far) else { return straight(from, to, &[]) };
    let (a, b) = (out.port(from, at.0), into.port(to, at.1));
    let (edge, other) = (out.mid(&room, 0.5), into.mid(&far, 0.5));
    let points = if let Some(along) = shared(out.span(from), into.span(to)) {
        vec![out.meets(from, along), into.meets(to, along)]
    } else if out.flat() {
        let mx = (edge.0 + other.0) / 2.0;
        vec![a, (mx, a.1), (mx, b.1), b]
    } else {
        let my = (edge.1 + other.1) / 2.0;
        vec![a, (a.0, my), (b.0, my), b]
    };
    simplify(points)
}

fn shared(a: (f64, f64), b: (f64, f64)) -> Option<f64> {
    let wide = |(from, long): (f64, f64)| if long > 0.0 { (from, from + long) } else { (from - SHARED / 2.0, from + SHARED / 2.0) };
    let (one, other) = (wide(a), wide(b));
    let (low, high) = (one.0.max(other.0), one.1.min(other.1));
    let least = if a.1.min(b.1) > 0.0 { SHARED } else { SHARED - 1e-6 };
    (high - low >= least).then_some((low + high) / 2.0)
}

fn through(from: &Outline, to: &Outline, via: &[P]) -> Vec<P> {
    let mut bends = vec![via[0]];
    for &q in &via[1..] {
        bends.push((q.0, bends[bends.len() - 1].1));
        bends.push(q);
    }
    let last = bends[bends.len() - 1];
    let mut points = if from.is_card() {
        let start = facing_point(&from.body, via[0]);
        vec![start, (via[0].0, start.1)]
    } else {
        arriving(from, via[0], bends.iter().copied().find(|q| !same(*q, via[0])))
    };
    let end = if to.is_card() {
        entering(&to.body, last)
    } else {
        let mut way = arriving(to, last, bends.iter().rev().copied().find(|q| !same(*q, last)));
        way.reverse();
        way
    };
    points.extend(bends);
    points.extend(end);
    simplify(points)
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

fn arriving(o: &Outline, q: P, before: Option<P>) -> Vec<P> {
    let beside = |reach: Option<(f64, f64)>, at: f64| reach.and_then(|(low, high)| if at <= low { Some(low) } else { (at >= high).then_some(high) });
    let level = beside(o.across(q.1), q.0).map(|x| vec![q, (x, q.1)]);
    let upright = beside(o.down(q.0), q.1).map(|y| vec![q, (q.0, y)]);
    let to_side = |side: Side| {
        let end = side.port(o, 0.5);
        vec![q, if side.flat() { (q.0, end.1) } else { (end.0, q.1) }, end]
    };
    let ways = level.into_iter().chain(upright).chain(SIDES.map(to_side)).map(|way| ended(way, o));
    let worth = |way: &Vec<P>| {
        let all: Vec<P> = before.into_iter().chain(way.iter().copied()).collect();
        let legs: Vec<P> = all.windows(2).map(|w| (w[1].0 - w[0].0, w[1].1 - w[0].1)).filter(|leg| !same(*leg, (0.0, 0.0))).collect();
        let (mut back, mut turns) = (0usize, 0usize);
        for w in legs.windows(2) {
            let (along, across) = (w[0].0 * w[1].0 + w[0].1 * w[1].1, w[0].0 * w[1].1 - w[0].1 * w[1].0);
            back += usize::from(across.abs() <= 1e-9 && along < 0.0);
            turns += usize::from(across.abs() > 1e-9);
        }
        (back, turns, legs.iter().map(|leg| leg.0.abs() + leg.1.abs()).sum::<f64>())
    };
    let best = ways.min_by(|a, b| {
        let (a, b) = (worth(a), worth(b));
        (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2))
    });
    let mut way = best.unwrap_or_default();
    way.reverse();
    way
}

fn same(a: P, b: P) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

fn curved(from: &Outline, to: &Outline, at: (f64, f64)) -> Vec<P> {
    let Some((out, into)) = facing(&from.extent(), &to.extent()) else { return straight(from, to, &[]) };
    let (a, b) = (out.port(from, at.0), into.port(to, at.1));
    let span = ((b.0 - a.0).abs() + (b.1 - a.1).abs()) * 0.4;
    let k = span.max(40.0);
    let (o, i) = (out.out(), into.out());
    let c1 = (a.0 + o.0 * k, a.1 + o.1 * k);
    let c2 = (b.0 + i.0 * k, b.1 + i.1 * k);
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

fn avoiding(source: &Outline, target: &Outline, at: (f64, f64), boxes: &[Rect]) -> Option<Vec<P>> {
    let (from, to) = (&source.extent(), &target.extent());
    facing(from, to)?;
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
    let starts: Vec<(Side, P)> = SIDES.iter().map(|s| (*s, s.stub(source, at.0))).collect();
    let ends: Vec<(Side, P)> = SIDES.iter().map(|s| (*s, s.stub(target, at.1))).collect();
    let mut walls: Vec<Rect> = boxes
        .iter()
        .filter(|r| near(r) && !far(r))
        .map(|r| grown(r, MARGIN - 1.0))
        .filter(|w| !starts.iter().chain(&ends).any(|(_, q)| inside(w, q.0, q.1)))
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
    let key = {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        at.0.to_bits().hash(&mut h);
        at.1.to_bits().hash(&mut h);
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
    let found = search(source, target, at, &walls, &starts, &ends, window);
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

#[derive(Default)]
struct Memory {
    routes: HashMap<u64, Option<Vec<P>>>,
    points: usize,
}

static MEMORY: OnceLock<Mutex<Memory>> = OnceLock::new();
static GAVE_UP: AtomicBool = AtomicBool::new(false);

fn search(
    source: &Outline,
    target: &Outline,
    at: (f64, f64),
    walls: &[Rect],
    starts: &[(Side, P)],
    ends: &[(Side, P)],
    window: Rect,
) -> Option<Vec<P>> {
    let (from, to) = (&source.extent(), &target.extent());
    let (left, top, right, bottom) = (window.x, window.y, window.x + window.width, window.y + window.height);
    let mut xs = vec![left, right];
    let mut ys = vec![top, bottom];
    for w in walls.iter().chain([&grown(from, MARGIN), &grown(to, MARGIN)]) {
        xs.extend([w.x, w.x + w.width]);
        ys.extend([w.y, w.y + w.height]);
    }
    for (_, q) in starts.iter().chain(ends) {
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
    let goal: HashMap<(usize, usize), Side> = ends.iter().filter_map(|(s, q)| Some(((index(q.0, &xs)?, index(q.1, &ys)?), *s))).collect();
    let (gx, gy) = centre(to);
    let guess = |c: (usize, usize)| cost((xs[c.0] - gx).abs() + (ys[c.1] - gy).abs());
    let mut best: HashMap<((usize, usize), u8), i64> = HashMap::new();
    let mut came: HashMap<((usize, usize), u8), ((usize, usize), u8)> = HashMap::new();
    let mut queue = BinaryHeap::new();
    for (side, q) in starts {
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
        if let Some(side) = goal.get(&c)
            && !blocked(xs[c.0], ys[c.1])
        {
            let inward = opposite(side_dir(*side));
            if d == inward {
                found = Some((c, d, *side));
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
    let (mut c, mut d, side) = found?;
    let mut path = vec![side.port(target, at.1)];
    loop {
        path.push((xs[c.0], ys[c.1]));
        match came.get(&(c, d)) {
            Some(&(pc, pd)) => (c, d) = (pc, pd),
            None => break,
        }
    }
    let start_side = starts.iter().find(|(_, q)| index(q.0, &xs) == Some(c.0) && index(q.1, &ys) == Some(c.1)).map(|(s, _)| *s)?;
    path.push(start_side.port(source, at.0));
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
    fn waypoints_are_kept_and_nothing_breaks_on_odd_input() {
        let line = route(Way::Avoiding, &r(0.0, 0.0, 100.0, 50.0), &r(300.0, 200.0, 100.0, 50.0), (0.5, 0.5), &[(200.0, 100.0)], &[]);
        assert!(right_angles(&line) && line.contains(&(200.0, 100.0)), "{line:?}");
        assert!(route(Way::RightAngled, &r(f64::NAN, 0.0, 1.0, 1.0), &r(0.0, 0.0, 1.0, 1.0), (0.5, 0.5), &[], &[]).is_empty());
        let overlap = route(Way::Avoiding, &r(0.0, 0.0, 100.0, 100.0), &r(50.0, 50.0, 100.0, 100.0), (0.5, 0.5), &[], &[]);
        assert_eq!(overlap.len(), 2);
    }
}
