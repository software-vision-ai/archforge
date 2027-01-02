use std::collections::HashMap;

use archforge_mof::{Obj, Store, Value};

use super::{GAP_X, SNAP};
use crate::grid::{Outline, Rect, bounds_of, drawn_bounds, note_link};
use crate::route::{P, Way, between, spreads, way_of};
use crate::{Depth, DiagramView, diagram, edge, node_tree};

const ROUNDS: usize = 12;
const CLEAR: f64 = GAP_X / 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Behind {
    figure: usize,
    low: f64,
    high: f64,
}

struct Node {
    obj: Obj,
    top: usize,
    at: Rect,
}

struct Line {
    edge: Obj,
    way: Option<Way>,
    ends: [usize; 2],
}

pub(crate) fn off_the_lines<V: DiagramView>(store: &Store, view: &V, d: Obj, tops: &[Obj], places: Vec<P>) -> Vec<P> {
    let corner = |r: &Rect| (r.x, r.y);
    let stored: Vec<Rect> = tops.iter().map(|top| bounds_of(store, *top)).collect();
    let nodes: Vec<Node> = tops
        .iter()
        .enumerate()
        .flat_map(|(top, n)| node_tree(store, *n).into_iter().map(move |obj| Node { obj, top, at: drawn_bounds(store, view, obj) }))
        .collect();
    let index: HashMap<Obj, usize> = nodes.iter().enumerate().map(|(i, n)| (n.obj, i)).collect();
    let end = |e: Obj, of| store.get(e, of).ok().and_then(|v| v.as_ref()).and_then(|n| index.get(&n).copied());
    let drawn = |e: Obj| {
        let way = store.get(e, edge::ELEMENT).ok().and_then(|v| v.as_ref()).map(|_| way_of(store, e));
        let ends = [end(e, edge::SOURCE)?, end(e, edge::TARGET)?];
        (way != Some(Way::Avoiding) && !view.line_hidden(store, e) && nodes[ends[0]].top != nodes[ends[1]].top).then_some(Line { edge: e, way, ends })
    };
    let edges = store.list(d, diagram::EDGE).unwrap_or_default();
    let lines: Vec<Line> = edges.iter().filter_map(Value::as_ref).filter_map(drawn).collect();
    if lines.is_empty() {
        return places;
    }
    let covering: Vec<usize> = (0..tops.len()).filter(|top| view.node_depth(store, tops[*top]) != Depth::Ground).collect();
    let behind = |tops_at: &[Rect]| {
        let outlined = |n: &Node| {
            let (was, now) = (&stored[n.top], &tops_at[n.top]);
            let at = Rect { x: n.at.x + now.x - was.x, y: n.at.y + now.y - was.y, ..n.at };
            view.node_outline(store, n.obj, &at).unwrap_or(Outline::whole(at))
        };
        let outlines: Vec<Outline> = nodes.iter().map(outlined).collect();
        let extent = |n: Obj| index.get(&n).map_or_else(|| bounds_of(store, n), |i| outlines[*i].extent());
        let lanes = spreads(store, d, |e| view.line_hidden(store, e), extent);
        let covers: Vec<(usize, &Outline, Rect)> =
            covering.iter().filter_map(|top| Some((*top, &outlines[*index.get(&tops[*top])?]))).map(|(top, o)| (top, o, o.extent())).collect();
        let mut out = Vec::new();
        for line in &lines {
            let [from, to] = line.ends.map(|i| &outlines[i]);
            let points = match line.way {
                None => note_link(from, to).to_vec(),
                Some(way) => between(way, from, to, lanes.get(&line.edge).copied().unwrap_or_default(), &[], &[]),
            };
            let own = line.ends.map(|i| nodes[i].top);
            out.extend(covers.iter().filter(|(top, ..)| !own.contains(top)).filter_map(|(top, o, room)| {
                let (low, high) = crossing(&points, o, room)?;
                Some(Behind { figure: *top, low, high })
            }));
        }
        out
    };
    let at = places.iter().zip(&stored).map(|((x, y), r)| Rect { x: *x, y: *y, ..*r }).collect();
    aside(at, behind).iter().map(corner).collect()
}

fn crossing(points: &[P], figure: &Outline, room: &Rect) -> Option<P> {
    let met = points.windows(2).filter(|leg| bounds(leg).intersects(room) && figure.first_met(leg[0], leg[1]).is_some());
    let span = |leg: &[P]| {
        let ((ax, ay), (bx, by)) = (leg[0], leg[1]);
        let at = |y: f64| if ay == by { ax } else { ax + (bx - ax) * ((y - ay) / (by - ay)).clamp(0.0, 1.0) };
        let (p, q) = (at(room.y), if ay == by { bx } else { at(room.y + room.height) });
        (p.min(q), p.max(q))
    };
    met.map(span).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

fn bounds(leg: &[P]) -> Rect {
    Rect::new(leg[0].0, leg[0].1, 0.0, 0.0).union(&Rect::new(leg[1].0, leg[1].1, 0.0, 0.0))
}

fn aside(places: Vec<Rect>, behind: impl Fn(&[Rect]) -> Vec<Behind>) -> Vec<Rect> {
    let start = places.iter().map(|at| at.x).fold(f64::INFINITY, f64::min);
    let mut hidden = behind(&places);
    let (mut best, mut fewest) = (places.clone(), hidden.len());
    let mut now = places;
    for _ in 0..ROUNDS {
        if hidden.is_empty() {
            break;
        }
        let steps = steps(&now, &hidden);
        sweep(&mut now, &steps, 1.0);
        sweep(&mut now, &steps, -1.0);
        hidden = behind(&now);
        if hidden.len() < fewest {
            (best, fewest) = (now.clone(), hidden.len());
        }
    }
    let left = |places: &[Rect]| places.iter().map(|at| at.x).fold(f64::INFINITY, f64::min);
    let by = left(&best) - start;
    best.iter_mut().for_each(|at| at.x -= by);
    best
}

fn steps(places: &[Rect], hidden: &[Behind]) -> Vec<f64> {
    let mut spans: Vec<Option<(f64, f64)>> = vec![None; places.len()];
    for line in hidden {
        let (low, high) = spans[line.figure].unwrap_or((line.low, line.high));
        spans[line.figure] = Some((low.min(line.low), high.max(line.high)));
    }
    let step = |(at, span): (&Rect, Option<(f64, f64)>)| {
        let Some((low, high)) = span else { return 0.0 };
        let (right, left) = (high + CLEAR - at.x, at.x + at.width - low + CLEAR);
        let whole = |by: f64| (by / SNAP).ceil() * SNAP;
        if right <= left { whole(right) } else { -whole(left) }
    };
    places.iter().zip(spans).map(step).collect()
}

fn sweep(places: &mut [Rect], steps: &[f64], way: f64) {
    let near = |at: &Rect| if way > 0.0 { at.x } else { -at.x - at.width };
    let mut order: Vec<usize> = (0..places.len()).collect();
    order.sort_by(|a, b| near(&places[*a]).total_cmp(&near(&places[*b])));
    let mut moved: Vec<(Rect, f64)> = Vec::new();
    for i in order {
        let at = places[i];
        let level = |other: &Rect| other.y < at.y + at.height && at.y < other.y + other.height;
        let pushed = moved.iter().filter(|(other, _)| level(other)).map(|(other, by)| by - (near(&at) - near(other) - other.width - GAP_X).max(0.0));
        let by = pushed.fold((steps[i] * way).max(0.0), f64::max);
        if by > 0.0 {
            places[i].x += by * way;
            moved.push((at, by));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arrange::Layout;

    const GOAL: (f64, f64) = (240.0, 92.0);

    fn straight(lines: &[(usize, usize)], places: &[Rect]) -> Vec<Behind> {
        let lines = lines.iter().map(|(a, b)| (a, b, [places[*a].center(), places[*b].center()]));
        let others = |a: usize, b: usize| places.iter().enumerate().filter(move |(i, _)| *i != a && *i != b);
        lines
            .flat_map(|(a, b, line)| {
                others(*a, *b)
                    .filter_map(move |(figure, at)| crossing(&line, &Outline::ellipse(*at), at).map(|(low, high)| Behind { figure, low, high }))
            })
            .collect()
    }

    fn arranged(layout: Layout, count: usize, lines: &[(usize, usize)]) -> [Vec<Rect>; 2] {
        let places = layout.arrange(&vec![GOAL; count], lines).into_iter().map(|(x, y)| Rect::new(x, y, GOAL.0, GOAL.1)).collect::<Vec<_>>();
        [places.clone(), aside(places, |places| straight(lines, places))]
    }

    #[test]
    fn a_figure_steps_off_a_line_that_passes_it_and_the_others_stay() {
        let [before, now] = arranged(Layout::Layers, 3, &[(0, 1), (1, 2), (0, 2)]);
        assert_eq!(before.iter().map(|at| at.x).collect::<Vec<_>>(), [0.0; 3], "one column hides the line from the first to the last");
        assert_eq!((now[0], now[2]), (before[0], before[2]));
        assert_eq!((now[1].x, now[1].y), (GOAL.0 / 2.0 + CLEAR, before[1].y), "beside the line, in its row");
        let row = [(0, 1), (0, 2), (0, 3), (1, 4), (2, 4), (3, 4), (0, 4)];
        let [before, now] = arranged(Layout::Layers, 5, &row);
        assert_eq!(before[2].x - before[1].x, GOAL.0 + GAP_X);
        assert!(now[2].x > before[2].x && now[3].x - now[2].x == GOAL.0 + GAP_X, "those beside it make room: {now:?}");
    }

    #[test]
    fn an_arrangement_that_hides_no_line_stays_and_any_other_hides_fewer_and_covers_no_figure() {
        let mut seed = 88_172_645_463_325_252_u64;
        let mut next = move |below: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % below as u64) as usize
        };
        let (mut hiding, mut shown) = (0, 0);
        for round in 0..1200 {
            let (layout, count) = (if round % 4 == 0 { Layout::Graph } else { Layout::Layers }, 3 + next(8));
            let lines: Vec<(usize, usize)> = (0..count * 5 / 2).map(|_| (next(count), next(count))).filter(|(a, b)| a < b).collect();
            let [before, now] = arranged(layout, count, &lines);
            let [was, is] = [&before, &now].map(|places| straight(&lines, places).len());
            assert!(if was == 0 { now == before } else { is < was || now == before }, "{layout:?} {lines:?}: {before:?} then {now:?}");
            assert!(now.iter().enumerate().all(|(i, at)| now[i + 1..].iter().all(|other| !at.intersects(other))), "{lines:?}: {now:?}");
            assert!(now.iter().zip(&before).all(|(at, was)| at.y == was.y && at.x % SNAP == 0.0), "in its row and on the grid: {now:?}");
            hiding += usize::from(was > 0);
            shown += usize::from(was > 0 && is == 0);
        }
        assert!(hiding > 500 && shown * 10 >= hiding * 8, "{shown} of {hiding} show every line");
    }
}
