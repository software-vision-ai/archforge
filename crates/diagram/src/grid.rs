use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{Obj, Store, Value};

use crate::rules::{MAX_COORD, MAX_SIZE, real};
use crate::{DiagramView, LineRole, ProjectView, diagram, edge, node, node_tree, point};

pub const CELL: f64 = 256.0;
pub const EDGE_TOLERANCE: f64 = 4.0;
const MAX_STEPS: usize = 1024;
const MAX_VIEW_CELLS: i64 = 4096;
const LIMIT: f64 = 2.0 * MAX_COORD / CELL;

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

    fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, width: (self.x + self.width).max(o.x + o.width) - x, height: (self.y + self.height).max(o.y + o.height) - y }
    }

    fn is_finite(&self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.width.is_finite() && self.height.is_finite() && self.width >= 0.0 && self.height >= 0.0
    }

    fn span(&self) -> ((i64, i64), (i64, i64)) {
        ((cell(self.x), cell(self.y)), (cell(self.x + self.width), cell(self.y + self.height)))
    }

    fn node_cells(&self) -> impl Iterator<Item = (i64, i64)> {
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

#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    pub body: Rect,
    pub name: Vec<Rect>,
}

impl Outline {
    pub fn whole(rect: Rect) -> Outline {
        Outline { body: rect, name: Vec::new() }
    }

    pub fn contains(&self, px: f64, py: f64) -> bool {
        self.body.contains(px, py) || self.name.iter().any(|line| line.contains(px, py))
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
        left.map_or_else(|| exit_point(&self.body, toward), |share| (x + dx * share, y + dy * share))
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
    [source.exit(target.body.center()), target.exit(source.body.center())]
}

struct NodeItem {
    obj: Obj,
    rect: Rect,
    outline: Outline,
}

struct EdgeItem {
    obj: Obj,
    points: Vec<(f64, f64)>,
    bounds: Rect,
}

pub struct Grid {
    nodes: Vec<NodeItem>,
    index_of: BTreeMap<Obj, usize>,
    edges: Vec<EdgeItem>,
    node_cells: BTreeMap<(i64, i64), Vec<usize>>,
    edge_cells: BTreeMap<(i64, i64), Vec<usize>>,
    spreads: std::collections::HashMap<Obj, (f64, f64)>,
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
    let (right, cy) = (rect.x + rect.width, rect.y + rect.height / 2.0);
    vec![(right, cy - LOOP_HALF), (right + LOOP_REACH, cy - LOOP_HALF), (right + LOOP_REACH, cy + LOOP_HALF), (right, cy + LOOP_HALF)]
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

pub fn drawing_order(store: &Store, diagram: Obj, behind: impl Fn(Obj) -> bool) -> Vec<Obj> {
    let (mut back, front): (Vec<Obj>, Vec<Obj>) =
        store.list(diagram, diagram::NODE).unwrap_or_default().iter().filter_map(Value::as_ref).partition(|n| behind(*n));
    back.extend(front);
    back
}

impl Grid {
    pub fn build(store: &Store, diagram: Obj) -> Grid {
        Grid::build_with(store, diagram, |_| false)
    }

    pub fn build_with(store: &Store, diagram: Obj, behind: impl Fn(Obj) -> bool) -> Grid {
        Grid::build_by(store, diagram, behind, |_| LineRole::Own, |n| bounds_of(store, n))
    }

    pub fn build_by(store: &Store, diagram: Obj, behind: impl Fn(Obj) -> bool, role: impl Fn(Obj) -> LineRole, bounds: impl Fn(Obj) -> Rect) -> Grid {
        Grid::build_outlined(store, diagram, behind, role, bounds, |_, _| None)
    }

    pub fn build_drawn(store: &Store, view: &ProjectView, diagram: Obj) -> Grid {
        Grid::build_outlined(
            store,
            diagram,
            |n| view.node_drawn_behind(store, n),
            |e| view.line_role(store, e),
            |n| drawn_bounds(store, view, n),
            |n, at| view.node_outline(store, n, at),
        )
    }

    fn build_outlined(
        store: &Store,
        diagram: Obj,
        behind: impl Fn(Obj) -> bool,
        role: impl Fn(Obj) -> LineRole,
        bounds: impl Fn(Obj) -> Rect,
        outline: impl Fn(Obj, &Rect) -> Option<Outline>,
    ) -> Grid {
        let mut nodes = Vec::new();
        let mut node_cells: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
        let mut index_of: BTreeMap<Obj, usize> = BTreeMap::new();
        for top in drawing_order(store, diagram, behind) {
            for n in node_tree(store, top) {
                let rect = bounds(n);
                let i = nodes.len();
                index_of.insert(n, i);
                for c in rect.node_cells() {
                    node_cells.entry(c).or_default().push(i);
                }
                nodes.push(NodeItem { obj: n, rect, outline: outline(n, &rect).unwrap_or(Outline::whole(rect)) });
            }
        }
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
        let spreads = crate::route::spreads(store, diagram, |e| hidden.contains(&e), &bounds);
        for e in all.iter().filter(|e| !on_edge(e)).chain(all.iter().filter(|e| on_edge(e))).copied().filter(|e| !hidden.contains(e)) {
            let end_obj = |prop| store.get(e, prop).ok().and_then(|v| v.as_ref());
            let item_of = |o: Option<Obj>| o.and_then(|n| index_of.get(&n)).and_then(|i| nodes.get(*i));
            let (source, target) = (end_obj(edge::SOURCE), end_obj(edge::TARGET));
            let Some(from) = item_of(source) else { continue };
            let src = from.rect;
            let element = store.get(e, edge::ELEMENT).ok().and_then(|v| v.as_ref());
            let points = if element.is_none() {
                match (item_of(target), target.and_then(|t| middles.get(&t).copied())) {
                    (Some(to), _) => note_link(&from.outline, &to.outline).to_vec(),
                    (None, Some(middle)) => vec![from.outline.exit(middle), middle],
                    (None, None) => continue,
                }
            } else if source == target {
                self_loop(&src)
            } else {
                let Some(dst) = item_of(target).map(|n| n.rect) else { continue };
                let via: Vec<(f64, f64)> = store
                    .list(e, edge::WAYPOINT)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Value::as_ref)
                    .map(|w| (real(store, w, point::X), real(store, w, point::Y)))
                    .collect();
                let way = crate::route::way_of(store, e);
                let boxes: Vec<Rect> = if way == crate::Way::Avoiding {
                    nodes.iter().filter(|n| Some(n.obj) != source && Some(n.obj) != target).map(|n| n.rect).collect()
                } else {
                    Vec::new()
                };
                let at = spreads.get(&e).copied().unwrap_or((0.5, 0.5));
                let points = crate::route(way, &src, &dst, at, &via, &boxes);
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
        Grid { nodes, index_of, edges, node_cells, edge_cells, spreads, row_lines }
    }

    pub fn row_lines(&self) -> bool {
        self.row_lines
    }

    pub fn len(&self) -> (usize, usize) {
        (self.nodes.len(), self.edges.len())
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.edges.is_empty()
    }

    pub fn sort_drawn(&self, nodes: &mut [Obj]) {
        let at: BTreeMap<Obj, usize> = self.nodes.iter().enumerate().map(|(i, item)| (item.obj, i)).collect();
        nodes.sort_by_key(|n| at.get(n).copied().unwrap_or(usize::MAX));
    }

    pub fn drawn_at(&self, n: Obj) -> Option<usize> {
        self.index_of.get(&n).copied()
    }

    pub fn rect(&self, n: Obj) -> Option<Rect> {
        self.index_of.get(&n).and_then(|i| self.nodes.get(*i)).map(|item| item.rect)
    }

    pub fn outline(&self, n: Obj) -> Option<&Outline> {
        self.index_of.get(&n).and_then(|i| self.nodes.get(*i)).map(|item| &item.outline)
    }

    pub fn fills(&self, n: Obj) -> bool {
        self.index_of.get(&n).and_then(|i| self.nodes.get(*i)).is_none_or(|item| item.outline.body == item.rect)
    }

    pub fn spread(&self, e: Obj) -> Option<(f64, f64)> {
        self.spreads.get(&e).copied()
    }

    pub fn nodes(&self) -> impl Iterator<Item = (Obj, Rect)> + '_ {
        self.nodes.iter().map(|item| (item.obj, item.rect))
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
        let here = || self.node_cells.get(&(cell(x), cell(y))).into_iter().flatten().filter_map(|i| Some((i, self.nodes.get(*i)?)));
        let topmost = |holds: &dyn Fn(&NodeItem) -> bool| here().filter(|(_, n)| holds(n) && keep(n.obj)).max_by_key(|(i, _)| *i).map(|(_, n)| n.obj);
        topmost(&|n| n.outline.contains(x, y))
            .map(Hit::Node)
            .or_else(|| self.hit_edge(x, y, |_| true).map(Hit::Edge))
            .or_else(|| topmost(&|n| n.rect.contains(x, y)).map(Hit::Node))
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
            nodes.extend(self.nodes.iter().enumerate().filter(|(_, n)| n.rect.intersects(&view)).map(|(i, _)| i));
            edges.extend(self.edges.iter().enumerate().filter(|(_, e)| e.bounds.intersects(&view)).map(|(i, _)| i));
        } else {
            for c in (x0..=x1).flat_map(|cx| (y0..=y1).map(move |cy| (cx, cy))) {
                nodes.extend(
                    self.node_cells.get(&c).into_iter().flatten().filter(|i| self.nodes.get(**i).is_some_and(|n| n.rect.intersects(&view))).copied(),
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
            nodes: nodes.into_iter().filter_map(|i| self.nodes.get(i)).map(|n| n.obj).collect(),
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
