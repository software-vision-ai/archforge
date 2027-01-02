use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{Obj, Store, Value};

use crate::figure::{Limbs, limbs, stick_scale};
use crate::route::{P, same};
use crate::rules::{MAX_COORD, MAX_SIZE, real};
use crate::{DiagramView, LineRole, ProjectView, diagram, edge, node, node_tree, point};

pub const CELL: f64 = 256.0;
pub const EDGE_TOLERANCE: f64 = 4.0;
const MAX_STEPS: usize = 1024;
const MAX_VIEW_CELLS: i64 = 4096;
const LIMIT: f64 = 2.0 * MAX_COORD / CELL;
const HAND: f64 = 3.0;
const CLOSE: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect { x, y, width, height }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }

    pub fn intersects(&self, o: &Rect) -> bool {
        self.x <= o.x + o.width && o.x <= self.x + self.width && self.y <= o.y + o.height && o.y <= self.y + self.height
    }

    pub fn center(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub(crate) fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, width: (self.x + self.width).max(o.x + o.width) - x, height: (self.y + self.height).max(o.y + o.height) - y }
    }

    fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.width.is_finite() && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
    }

    fn span(&self) -> ((i64, i64), (i64, i64)) {
        ((cell(self.x), cell(self.y)), (cell(self.x + self.width), cell(self.y + self.height)))
    }

    fn node_cells(&self) -> impl Iterator<Item = (i64, i64)> + use<> {
        let capped = Rect::new(self.x, self.y, self.width.clamp(0.0, MAX_SIZE), self.height.clamp(0.0, MAX_SIZE));
        let ((x0, y0), (x1, y1)) = capped.span();
        (x0..=x1).flat_map(move |cx| (y0..=y1).map(move |cy| (cx, cy)))
    }
}

fn cell(v: f64) -> i64 {
    let c = (v / CELL).floor();
    if c.is_finite() { c.clamp(-LIMIT, LIMIT) as i64 } else { 0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Node(Obj),
    Edge(Obj),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Visible {
    pub nodes: Vec<Obj>,
    pub edges: Vec<Obj>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Depth {
    Ground,
    Behind,
    #[default]
    Front,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Box,
    Ellipse,
    Stick,
}

impl Shape {
    pub fn contains(self, at: &Rect, px: f64, py: f64) -> bool {
        match self {
            Shape::Box | Shape::Stick => at.contains(px, py),
            Shape::Ellipse => chord(at, py).is_some_and(|wide| (px - at.center().0).abs() <= wide / 2.0),
        }
    }

    pub fn meets(self, at: &Rect, area: &Rect) -> bool {
        match self {
            Shape::Box | Shape::Stick => at.intersects(area),
            Shape::Ellipse => {
                let (x, y) = at.center();
                self.contains(at, x.max(area.x).min(area.x + area.width), y.max(area.y).min(area.y + area.height))
            }
        }
    }

    pub fn exit(self, at: &Rect, toward: (f64, f64)) -> (f64, f64) {
        match self {
            Shape::Box => exit_point(at, toward),
            Shape::Stick => {
                let limbs = limbs(at, stick_scale(at));
                let ((x, y), right) = (at.center(), usize::from(toward.0 >= at.center().0));
                let (dx, dy) = ((toward.0 - x).abs(), toward.1 - y);
                match () {
                    () if dx * at.height >= dy.abs() * at.width => limbs.hands[right],
                    () if dy < 0.0 => Shape::Ellipse.exit(&limbs.head, toward),
                    () => limbs.feet[right],
                }
            }
            Shape::Ellipse => {
                let (x, y) = at.center();
                let (dx, dy) = (toward.0 - x, toward.1 - y);
                let share = (2.0 * dx / at.width).hypot(2.0 * dy / at.height).recip();
                if share.is_finite() { (x + dx * share, y + dy * share) } else { (x, y) }
            }
        }
    }
}

pub fn chord(at: &Rect, y: f64) -> Option<f64> {
    let up = (y - at.center().1) / (at.height / 2.0);
    (up.abs() <= 1.0).then(|| at.width * (1.0 - up * up).sqrt())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub body: Rect,
    pub shape: Shape,
    pub name: Vec<Rect>,
}

#[derive(Debug, Clone, Copy)]
enum Part {
    Area(Rect),
    Oval(Rect),
    Stroke(P, P),
}

impl Part {
    fn met(self, (x, y): P, (dx, dy): P) -> Option<(f64, f64)> {
        let (enters, leaves) = match self {
            Part::Area(r) => {
                let (left, right) = crossed(x, dx, r.x, r.x + r.width)?;
                let (top, bottom) = crossed(y, dy, r.y, r.y + r.height)?;
                (left.max(top), right.min(bottom))
            }
            Part::Oval(r) => {
                let ((cx, cy), (wide, high)) = (r.center(), (r.width / 2.0, r.height / 2.0));
                let ((u, v), (du, dv)) = (((x - cx) / wide, (y - cy) / high), (dx / wide, dy / high));
                let (long, along) = (du * du + dv * dv, u * du + v * dv);
                let square = along * along - long * (u * u + v * v - 1.0);
                let half = (square > CLOSE * long).then(|| square.sqrt())?;
                ((-along - half) / long, (-along + half) / long)
            }
            Part::Stroke(a, b) => {
                let ((ax, ay), (bx, by)) = ((a.0 - x, a.1 - y), (b.0 - a.0, b.1 - a.1));
                let (turn, off, long) = (dx * by - dy * bx, ax * dy - ay * dx, dx.hypot(dy));
                if turn.abs() <= CLOSE * long * bx.hypot(by) {
                    let share = |p: P| ((p.0 - x) * dx + (p.1 - y) * dy) / (long * long);
                    (off.abs() <= CLOSE * long).then(|| (share(a).min(share(b)), share(a).max(share(b))))?
                } else {
                    (-CLOSE..=1.0 + CLOSE).contains(&(off / turn)).then_some(((ax * by - ay * bx) / turn, (ax * by - ay * bx) / turn))?
                }
            }
        };
        (enters <= leaves).then_some((enters, leaves))
    }
}

impl Outline {
    pub fn whole(rect: Rect) -> Outline {
        Outline { body: rect, shape: Shape::Box, name: Vec::new() }
    }

    pub fn stick(figure: Rect, name: Vec<Rect>) -> Outline {
        Outline { shape: Shape::Stick, name, ..Outline::whole(figure) }
    }

    pub fn is_card(&self) -> bool {
        self.shape == Shape::Box && self.name.is_empty()
    }

    pub fn ellipse(rect: Rect) -> Outline {
        Outline { shape: Shape::Ellipse, ..Outline::whole(rect) }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        self.shape.contains(&self.body, px, py) || self.name.iter().any(|line| line.contains(px, py))
    }

    pub fn meets(&self, area: &Rect) -> bool {
        self.shape.meets(&self.body, area) || self.name.iter().any(|line| line.intersects(area))
    }

    pub fn holds(&self, (px, py): P) -> bool {
        let under = Rect { height: self.extent().y + self.extent().height - self.body.y, ..self.body };
        self.contains(px, py) || (self.shape == Shape::Stick && under.contains(px, py))
    }

    pub fn extent(&self) -> Rect {
        self.name.iter().fold(self.body, |all, line| all.union(line))
    }

    pub fn across(&self, y: f64) -> Option<(f64, f64)> {
        self.along((0.0, y), (1.0, 0.0))
    }

    pub fn down(&self, x: f64) -> Option<(f64, f64)> {
        self.along((x, 0.0), (0.0, 1.0))
    }

    pub(crate) fn along(&self, from: P, by: P) -> Option<(f64, f64)> {
        self.parts().into_iter().filter_map(|part| part.met(from, by)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    pub fn first_met(&self, from: P, to: P) -> Option<P> {
        let by = (to.0 - from.0, to.1 - from.1);
        let ahead = |(enters, leaves): (f64, f64)| (leaves >= 0.0 && enters <= 1.0 + CLOSE).then_some(enters.clamp(0.0, 1.0));
        let share = self.parts().into_iter().filter_map(|part| part.met(from, by).and_then(ahead)).reduce(f64::min)?;
        Some((from.0 + by.0 * share, from.1 + by.1 * share))
    }

    pub fn covers(&self, (px, py): P) -> bool {
        self.parts().into_iter().any(|part| match part {
            Part::Area(r) => r.contains(px, py),
            Part::Oval(r) => Shape::Ellipse.contains(&r, px, py),
            Part::Stroke(..) => false,
        })
    }

    pub fn cut(&self, from: P, to: P) -> Option<P> {
        if self.is_card() {
            return None;
        }
        self.first_met(from, to).filter(|at| !same(*at, from))
    }

    fn parts(&self) -> Vec<Part> {
        let mut parts: Vec<Part> = self.name.iter().map(|line| Part::Area(*line)).collect();
        match self.shape {
            Shape::Box => parts.push(Part::Area(self.body)),
            Shape::Ellipse => parts.push(Part::Oval(self.body)),
            Shape::Stick => {
                let scale = stick_scale(&self.body);
                let Limbs { head, neck, hip, hands, feet } = limbs(&self.body, scale);
                let near = HAND * scale.min(1.0);
                let hand = |(x, y): P| Part::Stroke((x, y - near), (x, y + near));
                parts.extend([Part::Oval(head), Part::Stroke(neck, hip), Part::Stroke(hands[0], hands[1])]);
                parts.extend(feet.map(|foot| Part::Stroke(hip, foot)).into_iter().chain(hands.map(hand)));
            }
        }
        parts
    }

    pub fn exit(&self, toward: (f64, f64)) -> (f64, f64) {
        let (x, y) = self.body.center();
        let (dx, dy) = (toward.0 - x, toward.1 - y);
        let way = |line: &Rect| {
            let (left, right) = crossed(x, dx, line.x, line.x + line.width)?;
            let (top, bottom) = crossed(y, dy, line.y, line.y + line.height)?;
            let (enters, leaves) = (left.max(top), right.min(bottom));
            (enters <= leaves && leaves > 0.0 && enters <= 1.0).then_some((enters, leaves))
        };
        let mut ways: Vec<(f64, f64)> = self.name.iter().filter_map(way).collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut before, mut last) = (None, None);
        for (enters, leaves) in ways {
            if last.is_none_or(|left: f64| enters > left + 1e-9) {
                before = last;
            }
            last = Some(last.map_or(leaves, |left| leaves.max(left)));
        }
        let left = last.filter(|share| *share <= 1.0).or(before);
        left.map_or_else(|| self.shape.exit(&self.body, toward), |share| (x + dx * share, y + dy * share))
    }
}

fn crossed(from: f64, by: f64, low: f64, high: f64) -> Option<(f64, f64)> {
    if by.abs() <= f64::EPSILON {
        return (from >= low && from <= high).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let (a, b) = ((low - from) / by, (high - from) / by);
    Some((a.min(b), a.max(b)))
}

pub fn note_link(source: &Outline, target: &Outline) -> [(f64, f64); 2] {
    let (from, to) = (source.exit(target.body.center()), target.exit(source.body.center()));
    let to = target.cut(from, to).unwrap_or(to);
    [source.cut(to, from).unwrap_or(from), to]
}

struct NodeItem {
    obj: Obj,
    depth: Depth,
    rect: Rect,
    outline: Outline,
}

impl NodeItem {
    fn room(&self) -> Rect {
        match self.outline.shape {
            Shape::Box | Shape::Stick => self.rect,
            Shape::Ellipse => self.outline.body,
        }
    }

    fn reaches(&self, x: f64, y: f64) -> bool {
        self.outline.shape.contains(&self.room(), x, y)
    }
}

struct EdgeItem {
    obj: Obj,
    points: Vec<(f64, f64)>,
    bounds: Rect,
}

#[derive(Default)]
pub struct Figures {
    items: Vec<NodeItem>,
    cells: BTreeMap<(i64, i64), Vec<usize>>,
}

impl Figures {
    pub fn placed(figures: impl IntoIterator<Item = (Obj, Depth, Rect, Outline)>) -> Figures {
        let mut placed = Figures::default();
        for (obj, depth, rect, outline) in figures {
            let room = rect.union(&outline.extent());
            placed.add(NodeItem { obj, depth, rect, outline }, &room);
        }
        placed
    }

    fn add(&mut self, item: NodeItem, room: &Rect) {
        for c in room.node_cells() {
            self.cells.entry(c).or_default().push(self.items.len());
        }
        self.items.push(item);
    }

    pub fn any_in(&self, area: &Rect, counts: impl Fn(Obj, &Rect) -> bool) -> bool {
        let mut here = cells(area).filter_map(|c| self.cells.get(&c)).flatten().filter_map(|i| self.items.get(*i));
        here.any(|item| item.outline.meets(area) && counts(item.obj, &item.rect))
    }
}

fn cells(area: &Rect) -> impl Iterator<Item = (i64, i64)> + use<> {
    let capped = area.is_finite().then(|| area.node_cells());
    capped.into_iter().flatten()
}

pub struct Grid {
    figures: Figures,
    index_of: BTreeMap<Obj, usize>,
    edges: Vec<EdgeItem>,
    edge_cells: BTreeMap<(i64, i64), Vec<usize>>,
    spreads: std::collections::HashMap<Obj, crate::route::Lane>,
    row_lines: bool,
}

pub const LOOP_REACH: f64 = 40.0;
pub const LOOP_HALF: f64 = 20.0;

pub fn exit_point(rect: &Rect, toward: (f64, f64)) -> (f64, f64) {
    let c = rect.center();
    let (dx, dy) = (toward.0 - c.0, toward.1 - c.1);
    if (dx == 0.0 && dy == 0.0) || !dx.is_finite() || !dy.is_finite() {
        return c;
    }
    let tx = if dx.abs() > f64::EPSILON { (rect.width / 2.0) / dx.abs() } else { f64::INFINITY };
    let ty = if dy.abs() > f64::EPSILON { (rect.height / 2.0) / dy.abs() } else { f64::INFINITY };
    let t = tx.min(ty);
    if t.is_finite() { (c.0 + dx * t, c.1 + dy * t) } else { c }
}

pub fn self_loop(rect: &Rect) -> Vec<(f64, f64)> {
    outlined_loop(&Outline::whole(*rect))
}

pub fn outlined_loop(outline: &Outline) -> Vec<(f64, f64)> {
    let (right, cy) = (outline.body.x + outline.body.width, outline.body.center().1);
    let half = match outline.shape {
        Shape::Box => LOOP_HALF,
        Shape::Ellipse | Shape::Stick => LOOP_HALF.min(outline.body.height / 4.0),
    };
    let from = |y: f64| outline.across(y).map_or(right, |(_, right)| right);
    let (above, below) = (cy - half, cy + half);
    vec![(from(above), above), (right + LOOP_REACH, above), (right + LOOP_REACH, below), (from(below), below)]
}

pub fn middle_of(points: &[(f64, f64)]) -> (f64, f64) {
    let len = |a: (f64, f64), b: (f64, f64)| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let total: f64 = points.windows(2).map(|s| len(s[0], s[1])).sum();
    let mut left = total / 2.0;
    for s in points.windows(2) {
        let l = len(s[0], s[1]);
        if l > 0.0 && left <= l {
            let t = left / l;
            return (s[0].0 + (s[1].0 - s[0].0) * t, s[0].1 + (s[1].1 - s[0].1) * t);
        }
        left -= l;
    }
    points.first().copied().unwrap_or((0.0, 0.0))
}

pub fn bounds_of(store: &Store, n: Obj) -> Rect {
    Rect::new(real(store, n, node::X), real(store, n, node::Y), real(store, n, node::WIDTH), real(store, n, node::HEIGHT))
}

pub fn drawn_bounds<V: DiagramView>(store: &Store, view: &V, n: Obj) -> Rect {
    let mut b = bounds_of(store, n);
    b.height = drawn_height(store, view, n, b.height, 1.0);
    b
}

pub fn drawn_height<V: DiagramView>(store: &Store, view: &V, n: Obj, height: f64, scale: f64) -> f64 {
    let Some(e) = store.get(n, node::ELEMENT).ok().and_then(|v| v.as_ref()) else { return height };
    let Some(d) = crate::diagram_of(store, n) else { return height };
    let back = view.card_rows_given_back(store, e, d);
    if back <= 0.0 {
        return height;
    }
    view.card(store, e, d).map_or(height, |card| card.drawn_height(height, f64::from(back), scale))
}

pub fn stored_height<V: DiagramView>(store: &Store, view: &V, n: Obj, drawn: f64, scale: f64) -> f64 {
    let Some(e) = store.get(n, node::ELEMENT).ok().and_then(|v| v.as_ref()) else { return drawn };
    let Some(d) = crate::diagram_of(store, n) else { return drawn };
    let back = view.card_rows_given_back(store, e, d);
    if back <= 0.0 {
        return drawn;
    }
    view.card(store, e, d).map_or(drawn, |card| card.stored_height(drawn, f64::from(back), scale))
}

pub fn drawn_nodes<'a, V: DiagramView>(store: &'a Store, view: &'a V, d: Obj) -> impl Iterator<Item = (Obj, Rect)> + 'a {
    let tops = store.list(d, diagram::NODE).unwrap_or_default();
    tops.into_iter().filter_map(|v| v.as_ref()).flat_map(move |top| node_tree(store, top)).map(move |n| (n, drawn_bounds(store, view, n)))
}

pub fn larger_first(a: &Rect, b: &Rect) -> Ordering {
    (b.width * b.height).total_cmp(&(a.width * a.height))
}

pub fn drawing_order(store: &Store, diagram: Obj, depth: impl Fn(Obj) -> Depth, bounds: impl Fn(Obj) -> Rect) -> Vec<(Obj, Depth, Rect)> {
    let mut tops: Vec<Obj> = store.list(diagram, diagram::NODE).unwrap_or_default().iter().filter_map(Value::as_ref).collect();
    tops.sort_by_cached_key(|n| depth(*n));
    let all = tops.into_iter().flat_map(|top| node_tree(store, top)).map(|n| (n, depth(n), bounds(n)));
    let (mut all, others): (Vec<_>, Vec<_>) = all.partition(|(_, depth, _)| *depth == Depth::Ground);
    all.sort_by(|(_, _, a), (_, _, b)| larger_first(a, b));
    all.extend(others);
    all
}

impl Grid {
    pub fn build(store: &Store, diagram: Obj) -> Grid {
        Grid::build_with(store, diagram, |_| Depth::Front)
    }

    pub fn build_with(store: &Store, diagram: Obj, depth: impl Fn(Obj) -> Depth) -> Grid {
        Grid::build_by(store, diagram, depth, |_| LineRole::Own, |n| bounds_of(store, n))
    }

    pub fn build_by(store: &Store, diagram: Obj, depth: impl Fn(Obj) -> Depth, role: impl Fn(Obj) -> LineRole, bounds: impl Fn(Obj) -> Rect) -> Grid {
        Grid::build_outlined(store, diagram, depth, role, bounds, |_, _| None)
    }

    pub fn build_drawn(store: &Store, view: &ProjectView, diagram: Obj) -> Grid {
        Grid::build_outlined(
            store,
            diagram,
            |n| view.node_depth(store, n),
            |e| view.line_role(store, e),
            |n| drawn_bounds(store, view, n),
            |n, at| view.node_outline(store, n, at),
        )
    }

    fn build_outlined(
        store: &Store,
        diagram: Obj,
        depth: impl Fn(Obj) -> Depth,
        role: impl Fn(Obj) -> LineRole,
        bounds: impl Fn(Obj) -> Rect,
        outline: impl Fn(Obj, &Rect) -> Option<Outline>,
    ) -> Grid {
        let mut figures = Figures::default();
        let mut index_of: BTreeMap<Obj, usize> = BTreeMap::new();
        for (n, depth, rect) in drawing_order(store, diagram, depth, &bounds) {
            index_of.insert(n, figures.items.len());
            figures.add(NodeItem { obj: n, depth, rect, outline: outline(n, &rect).unwrap_or(Outline::whole(rect)) }, &rect);
        }
        let nodes = &figures.items;
        let mut edges = Vec::new();
        let mut edge_cells: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
        let all: Vec<Obj> = store.list(diagram, diagram::EDGE).unwrap_or_default().iter().filter_map(Value::as_ref).collect();
        let on_edge =
            |e: &Obj| store.get(*e, edge::TARGET).ok().and_then(|v| v.as_ref()).is_some_and(|t| store.class_of(t).ok() == Some(crate::EDGE));
        let (mut hidden, mut row_lines) = (BTreeSet::new(), false);
        for e in &all {
            match role(*e) {
                LineRole::Own => {}
                LineRole::Row => row_lines = true,
                LineRole::Hidden => drop(hidden.insert(*e)),
            }
        }
        let mut middles: BTreeMap<Obj, (f64, f64)> = BTreeMap::new();
        let drawn = |n: Obj| index_of.get(&n).and_then(|i| nodes.get(*i)).map_or_else(|| bounds(n), |item| item.outline.extent());
        let spreads = crate::route::spreads(store, diagram, |e| hidden.contains(&e), drawn);
        for e in all.iter().filter(|e| !on_edge(e)).chain(all.iter().filter(|e| on_edge(e))).copied().filter(|e| !hidden.contains(e)) {
            let end_obj = |prop| store.get(e, prop).ok().and_then(|v| v.as_ref());
            let item_of = |o: Option<Obj>| o.and_then(|n| index_of.get(&n)).and_then(|i| nodes.get(*i));
            let (source, target) = (end_obj(edge::SOURCE), end_obj(edge::TARGET));
            let Some(from) = item_of(source) else { continue };
            let element = store.get(e, edge::ELEMENT).ok().and_then(|v| v.as_ref());
            let points = if element.is_none() {
                match (item_of(target), target.and_then(|t| middles.get(&t).copied())) {
                    (Some(to), _) => note_link(&from.outline, &to.outline).to_vec(),
                    (None, Some(middle)) => vec![from.outline.exit(middle), middle],
                    (None, None) => continue,
                }
            } else if source == target {
                outlined_loop(&from.outline)
            } else {
                let Some(to) = item_of(target) else { continue };
                let via: Vec<(f64, f64)> = store
                    .list(e, edge::WAYPOINT)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Value::as_ref)
                    .map(|w| (real(store, w, point::X), real(store, w, point::Y)))
                    .collect();
                let way = crate::route::way_of(store, e);
                let boxes: Vec<Rect> = if way == crate::Way::Avoiding {
                    let around = |n: &&NodeItem| n.depth != Depth::Ground && Some(n.obj) != source && Some(n.obj) != target;
                    nodes.iter().filter(around).map(|n| n.rect).collect()
                } else {
                    Vec::new()
                };
                let lane = spreads.get(&e).copied().unwrap_or_default();
                let points = crate::route::between(way, &from.outline, &to.outline, lane, &via, &boxes);
                if points.len() < 2 {
                    continue;
                }
                points
            };
            if points.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
                continue;
            }
            middles.insert(e, middle_of(&points));
            let first = points[0];
            let mut bounds = Rect::new(first.0, first.1, 0.0, 0.0);
            for p in &points {
                bounds = bounds.union(&Rect::new(p.0, p.1, 0.0, 0.0));
            }
            let i = edges.len();
            let mut cells = BTreeSet::new();
            for seg in points.windows(2) {
                if let [a, b] = seg {
                    walk(*a, *b, &mut cells);
                }
            }
            for c in cells {
                edge_cells.entry(c).or_default().push(i);
            }
            edges.push(EdgeItem { obj: e, points, bounds });
        }
        Grid { figures, index_of, edges, edge_cells, spreads, row_lines }
    }

    pub fn row_lines(&self) -> bool {
        self.row_lines
    }

    pub fn len(&self) -> (usize, usize) {
        (self.figures.items.len(), self.edges.len())
    }

    pub fn is_empty(&self) -> bool {
        self.figures.items.is_empty() && self.edges.is_empty()
    }

    pub fn sort_drawn(&self, nodes: &mut [Obj]) {
        let at: BTreeMap<Obj, usize> = self.figures.items.iter().enumerate().map(|(i, item)| (item.obj, i)).collect();
        nodes.sort_by_key(|n| at.get(n).copied().unwrap_or(usize::MAX));
    }

    pub fn drawn_at(&self, n: Obj) -> Option<usize> {
        self.index_of.get(&n).copied()
    }

    fn item(&self, n: Obj) -> Option<&NodeItem> {
        self.index_of.get(&n).and_then(|i| self.figures.items.get(*i))
    }

    pub fn rect(&self, n: Obj) -> Option<Rect> {
        self.item(n).map(|item| item.rect)
    }

    pub fn depth(&self, n: Obj) -> Depth {
        self.item(n).map(|item| item.depth).unwrap_or_default()
    }

    pub fn outline(&self, n: Obj) -> Option<&Outline> {
        self.item(n).map(|item| &item.outline)
    }

    pub fn fills(&self, n: Obj) -> bool {
        let whole = |item: &NodeItem| item.outline.shape == Shape::Box && item.outline.body == item.rect;
        self.item(n).is_none_or(whole)
    }

    pub fn reaches(&self, n: Obj, x: f64, y: f64) -> bool {
        self.item(n).is_some_and(|item| item.reaches(x, y))
    }

    pub fn meets(&self, n: Obj, area: &Rect) -> bool {
        self.item(n).is_some_and(|item| item.outline.shape.meets(&item.room(), area))
    }

    pub fn any_figure_in(&self, area: &Rect, counts: impl Fn(Obj, &Rect) -> bool) -> bool {
        self.figures.any_in(area, counts)
    }

    pub fn any_line_in(&self, area: &Rect, counts: impl Fn(Obj) -> bool) -> bool {
        let whole = Outline::whole(*area);
        let met = |item: &EdgeItem| item.bounds.intersects(area) && item.points.windows(2).any(|leg| whole.first_met(leg[0], leg[1]).is_some());
        let mut here = cells(area).filter_map(|c| self.edge_cells.get(&c)).flatten().filter_map(|i| self.edges.get(*i));
        here.any(|item| met(item) && counts(item.obj))
    }

    pub fn spread(&self, e: Obj) -> Option<crate::route::Lane> {
        self.spreads.get(&e).copied()
    }

    pub fn nodes(&self) -> impl Iterator<Item = (Obj, Rect)> + '_ {
        self.figures.items.iter().map(|item| (item.obj, item.rect))
    }

    pub fn lines(&self) -> impl Iterator<Item = (Obj, &[(f64, f64)])> {
        self.edges.iter().map(|item| (item.obj, item.points.as_slice()))
    }

    pub fn line(&self, e: Obj) -> Option<&[(f64, f64)]> {
        self.edges.iter().find(|item| item.obj == e).map(|item| item.points.as_slice())
    }

    pub fn hit_edge(&self, x: f64, y: f64, keep: impl Fn(Obj) -> bool) -> Option<Obj> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let mut best: Option<(f64, usize)> = None;
        for i in self.edge_cells.get(&(cell(x), cell(y))).into_iter().flatten() {
            let Some(e) = self.edges.get(*i).filter(|e| keep(e.obj)) else { continue };
            let d = e.points.windows(2).map(|s| if let [a, b] = s { distance(*a, *b, (x, y)) } else { f64::INFINITY }).fold(f64::INFINITY, f64::min);
            if d <= EDGE_TOLERANCE && best.is_none_or(|(bd, bi)| d < bd || (d == bd && *i > bi)) {
                best = Some((d, *i));
            }
        }
        best.and_then(|(_, i)| self.edges.get(i)).map(|e| e.obj)
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Hit> {
        self.hit_keeping(x, y, |_| true)
    }

    pub fn hit_keeping(&self, x: f64, y: f64, keep: impl Fn(Obj) -> bool) -> Option<Hit> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }
        let here = || self.figures.cells.get(&(cell(x), cell(y))).into_iter().flatten().filter_map(|i| Some((i, self.figures.items.get(*i)?)));
        let topmost = |holds: &dyn Fn(&NodeItem) -> bool| here().filter(|(_, n)| holds(n) && keep(n.obj)).max_by_key(|(i, _)| *i).map(|(_, n)| n.obj);
        topmost(&|n| n.depth != Depth::Ground && n.outline.contains(x, y))
            .map(Hit::Node)
            .or_else(|| self.hit_edge(x, y, |_| true).map(Hit::Edge))
            .or_else(|| topmost(&|n| n.depth == Depth::Ground && n.outline.contains(x, y)).map(Hit::Node))
            .or_else(|| topmost(&|n| n.reaches(x, y)).map(Hit::Node))
    }

    pub fn visible(&self, view: Rect) -> Visible {
        if !view.is_finite() {
            return Visible::default();
        }
        let mut nodes: BTreeSet<usize> = BTreeSet::new();
        let mut edges: BTreeSet<usize> = BTreeSet::new();
        let ((x0, y0), (x1, y1)) = view.span();
        let wide = (x1 - x0).saturating_add(1).saturating_mul((y1 - y0).saturating_add(1)) > MAX_VIEW_CELLS;
        if wide {
            nodes.extend(self.figures.items.iter().enumerate().filter(|(_, n)| n.rect.intersects(&view)).map(|(i, _)| i));
            edges.extend(self.edges.iter().enumerate().filter(|(_, e)| e.bounds.intersects(&view)).map(|(i, _)| i));
        } else {
            for c in (x0..=x1).flat_map(|cx| (y0..=y1).map(move |cy| (cx, cy))) {
                nodes.extend(
                    self.figures
                        .cells
                        .get(&c)
                        .into_iter()
                        .flatten()
                        .filter(|i| self.figures.items.get(**i).is_some_and(|n| n.rect.intersects(&view)))
                        .copied(),
                );
                edges.extend(
                    self.edge_cells
                        .get(&c)
                        .into_iter()
                        .flatten()
                        .filter(|i| self.edges.get(**i).is_some_and(|e| e.bounds.intersects(&view)))
                        .copied(),
                );
            }
        }
        Visible {
            nodes: nodes.into_iter().filter_map(|i| self.figures.items.get(i)).map(|n| n.obj).collect(),
            edges: edges.into_iter().filter_map(|i| self.edges.get(i)).map(|e| e.obj).collect(),
        }
    }
}

fn walk(a: (f64, f64), b: (f64, f64), cells: &mut BTreeSet<(i64, i64)>) {
    let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let steps = if len.is_finite() { (len / (CELL / 2.0)).ceil().clamp(1.0, MAX_STEPS as f64) as usize } else { 1 };
    for s in 0..=steps {
        let t = s as f64 / steps as f64;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let (cx, cy) = (cell(x), cell(y));
        for dx in -1..=1 {
            for dy in -1..=1 {
                cells.insert((cx.saturating_add(dx), cy.saturating_add(dy)));
            }
        }
    }
}

pub fn distance(a: (f64, f64), b: (f64, f64), p: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (cx, cy) = (a.0 + t * dx, a.1 + t * dy);
    ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ellipse_ends_a_line_on_its_curve_at_any_angle_and_size() {
        for (width, height) in [(240.0, 92.0), (20.0, 20.0), (20.0, 10_000.0), (10_000.0, 20.0), (37.5, 411.25)] {
            let at = Rect::new(-31.0, 17.5, width, height);
            let ((x, y), (rx, ry)) = (at.center(), (width / 2.0, height / 2.0));
            for i in 0..720 {
                let turn = f64::from(i) * std::f64::consts::PI / 360.0;
                for far in [0.01, 1.0, 40.0, 1e6] {
                    let toward = (x + turn.cos() * far, y + turn.sin() * far);
                    let end = Shape::Ellipse.exit(&at, toward);
                    let (dx, dy) = (end.0 - x, end.1 - y);
                    assert!((((dx / rx).powi(2) + (dy / ry).powi(2)).sqrt() - 1.0).abs() < 1e-9, "{at:?} at {turn}: {end:?} on the curve");
                    let (off, along) = (dx * turn.sin() - dy * turn.cos(), dx * turn.cos() + dy * turn.sin());
                    assert!(off.abs() < 1e-6 && along > 0.0, "{at:?} at {turn}: {end:?} straight toward {toward:?}");
                    let by = |share: f64| (x + dx * share, y + dy * share);
                    let (inside, outside) = (by(1.0 - 1e-6), by(1.0 + 1e-6));
                    assert!(
                        Shape::Ellipse.contains(&at, inside.0, inside.1) && !Shape::Ellipse.contains(&at, outside.0, outside.1),
                        "{at:?}: {end:?}"
                    );
                }
            }
            assert_eq!(Shape::Ellipse.exit(&at, at.center()), at.center(), "nowhere to go");
        }
        let at = Rect::new(0.0, 0.0, 240.0, 92.0);
        assert_eq!(Shape::Ellipse.exit(&at, (500.0, 46.0)), (240.0, 46.0));
        assert_eq!(Shape::Box.exit(&at, (240.0, 92.0)), (240.0, 92.0));
        assert_eq!(chord(&at, 46.0), Some(240.0));
        assert_eq!((chord(&at, 0.0), chord(&at, -0.1), chord(&at, 92.1)), (Some(0.0), None, None));
    }

    #[test]
    fn a_line_of_a_low_ellipse_to_itself_ends_on_its_curve() {
        for height in [20.0, 30.0, 92.0] {
            let outline = Outline::ellipse(Rect::new(100.0, 50.0, 240.0, height));
            let line = outlined_loop(&outline);
            for (x, y) in [line[0], line[3]] {
                assert!(outline.across(y).is_some_and(|(_, right)| (right - x).abs() < 1e-9), "{height} high: {line:?}");
            }
        }
    }

    #[test]
    fn an_ellipse_leaves_the_corners_of_its_box_out() {
        let at = Rect::new(100.0, 50.0, 240.0, 92.0);
        for (px, py) in [(100.0, 50.0), (340.0, 50.0), (100.0, 142.0), (340.0, 142.0), (120.0, 60.0), (220.0, 49.9), (99.9, 96.0)] {
            assert!(!Shape::Ellipse.contains(&at, px, py), "{px}, {py}");
        }
        for (px, py) in [(220.0, 96.0), (100.0, 96.0), (340.0, 96.0), (220.0, 50.0), (220.0, 142.0), (150.0, 80.0)] {
            assert!(Shape::Ellipse.contains(&at, px, py), "{px}, {py}");
        }
        let meets = |x: f64, y: f64, w: f64, h: f64| [Shape::Box, Shape::Ellipse].map(|s| s.meets(&at, &Rect::new(x, y, w, h)));
        assert_eq!(meets(90.0, 40.0, 25.0, 20.0), [true, false], "a corner of the box alone");
        assert_eq!(meets(90.0, 40.0, 60.0, 40.0), [true, true], "over the curve");
        assert_eq!(meets(210.0, 90.0, 5.0, 5.0), [true, true], "inside the curve");
        assert_eq!(meets(0.0, 0.0, 900.0, 900.0), [true, true], "all of it");
        assert_eq!(meets(90.0, 145.0, 260.0, 9.0), [false, false], "below it");
    }
}
