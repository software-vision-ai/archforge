#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_diagram::grid::{Outline, Shape, middle_of, outlined_loop};
use archforge_diagram::route::{P, between, spreads};
use archforge_diagram::{DIAGRAM, EDGE, NODE, Rect, Way, diagram, edge};
use archforge_mof::toy::{self, CLASS, ToySlabs};
use archforge_mof::{CompositeSlabs, Obj, Store, Value};

struct Drawn {
    store: Store,
    diagram: Obj,
    figures: Vec<Obj>,
    lines: Vec<Obj>,
}

fn drawn(figures: usize, lines: &[(usize, usize)]) -> Drawn {
    let universe = archforge_diagram::universe_with(vec![toy::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new().with(toy::INDEX, Box::new(ToySlabs::default())).unwrap();
    let mut store = Store::new(universe, Box::new(archforge_diagram::with_slabs(slabs).unwrap()), toy::counter_ids());
    let diagram = store.create(DIAGRAM).unwrap();
    let figures: Vec<Obj> = (0..figures)
        .map(|_| {
            let node = store.create(NODE).unwrap();
            store.push(diagram, diagram::NODE, Value::Ref(node)).unwrap();
            node
        })
        .collect();
    let lines = lines
        .iter()
        .map(|(from, to)| {
            let (line, element) = (store.create(EDGE).unwrap(), store.create(CLASS).unwrap());
            for (end, value) in [(edge::SOURCE, figures[*from]), (edge::TARGET, figures[*to]), (edge::ELEMENT, element)] {
                store.set(line, end, Value::Ref(value)).unwrap();
            }
            store.push(diagram, diagram::EDGE, Value::Ref(line)).unwrap();
            line
        })
        .collect();
    Drawn { store, diagram, figures, lines }
}

impl Drawn {
    fn routes(&self, way: Way, at: &[Outline]) -> Vec<(Vec<P>, [usize; 2])> {
        let index = |n: Obj| self.figures.iter().position(|o| *o == n).unwrap();
        let lanes = spreads(&self.store, self.diagram, |_| false, |n| at[index(n)].extent());
        let routed = |line: &Obj| {
            let ends = [edge::SOURCE, edge::TARGET].map(|end| index(self.store.get(*line, end).unwrap().as_ref().unwrap()));
            let [from, to] = ends.map(|i| &at[i]);
            let route = if ends[0] == ends[1] { outlined_loop(from) } else { between(way, from, to, lanes[line], &[], &[]) };
            (route, ends)
        };
        self.lines.iter().map(routed).collect()
    }
}

type Figure = (&'static str, fn(f64, f64) -> Outline);

const FIGURES: [Figure; 4] = [
    ("card", |x, y| Outline::whole(Rect::new(x, y, 200.0, 110.0))),
    ("table", |x, y| Outline::whole(Rect::new(x, y, 160.0, 260.0))),
    ("use case", |x, y| Outline::ellipse(Rect::new(x, y, 240.0, 92.0))),
    ("actor", |x, y| Outline::stick(Rect::new(x + 50.0, y, 44.0, 74.0), vec![Rect::new(x + 20.0, y + 80.0, 104.0, 18.0)])),
];

fn points_in(tip: P, back: P, figure: &Outline) -> bool {
    let long = (tip.0 - back.0).hypot(tip.1 - back.1);
    let by = ((tip.0 - back.0) / long, (tip.1 - back.1) / long);
    let on = |far: f64| (tip.0 + by.0 * far, tip.1 + by.1 * far);
    let (ahead, behind) = (on(1.0), on(-1.0));
    match figure.shape {
        Shape::Stick => {
            let (x, y) = figure.body.center();
            by.0 * (x - tip.0) + by.1 * (y - tip.1) > 0.0 || figure.name.iter().any(|line| line.contains(ahead.0, ahead.1))
        }
        Shape::Box | Shape::Ellipse => figure.contains(ahead.0, ahead.1) && !figure.contains(behind.0, behind.1),
    }
}

#[test]
fn every_end_of_every_line_points_into_its_figure_from_outside() {
    let pairs = |count: usize| (0..count).map(|i| if i % 3 == 1 { (1, 0) } else { (0, 1) }).collect::<Vec<_>>();
    let bundles = [1, 2, 3, 5].map(|count| (count, drawn(2, &pairs(count))));
    let mut wrong = Vec::new();
    for ((first, a), (second, b)) in FIGURES.iter().flat_map(|a| FIGURES.iter().map(move |b| (a, b))) {
        let from = a(0.0, 0.0);
        let (room, size) = (from.extent(), b(0.0, 0.0).extent());
        for gap in (4..420).step_by(13).map(f64::from) {
            for aside in [-310.0, -150.0, -60.0, -12.0, 0.0, 12.0, 60.0, 150.0, 310.0] {
                let places = [
                    (room.x + aside, room.y + room.height + gap),
                    (room.x + aside, room.y - gap - size.height),
                    (room.x + room.width + gap, room.y + aside),
                    (room.x - gap - size.width, room.y + aside),
                ];
                for (x, y) in places {
                    let at = [from.clone(), b(x - size.x, y - size.y)];
                    for (count, bundle) in &bundles {
                        for way in [Way::Straight, Way::RightAngled, Way::Avoiding, Way::Curved] {
                            for (line, ends) in bundle.routes(way, &at) {
                                let [.., back, tip] = line[..] else { panic!("{line:?}") };
                                if !points_in(line[0], line[1], &at[ends[0]]) || !points_in(tip, back, &at[ends[1]]) {
                                    wrong.push(format!("{count} {way:?} {first} to {second}, {gap} away and {aside} aside: {line:?}"));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} ends: {:#?}", wrong.len(), &wrong[..wrong.len().min(5)]);
}

#[test]
fn lines_to_figures_in_a_row_sit_in_the_order_they_were_drawn_whichever_way_they_point_and_however_many_join_two_of_them() {
    let orders: [&[(usize, usize)]; 6] = [
        &[(1, 0), (0, 2)],
        &[(0, 1), (2, 0)],
        &[(0, 2), (1, 0), (0, 1)],
        &[(0, 2), (0, 1), (1, 0)],
        &[(0, 1), (0, 2), (1, 0)],
        &[(0, 1), (1, 0), (2, 0)],
    ];
    for (upright, lines) in [true, false].into_iter().flat_map(|upright| orders.map(|lines| (upright, lines))) {
        let at = |far: f64| Outline::whole(if upright { Rect::new(0.0, far, 200.0, 80.0) } else { Rect::new(far, 0.0, 80.0, 200.0) });
        let (drawn, places) = (drawn(3, lines), [0.0, 200.0, 400.0].map(at));
        let index = |n: Obj| drawn.figures.iter().position(|o| *o == n).unwrap();
        let lanes = spreads(&drawn.store, drawn.diagram, |_| false, |n| places[index(n)].extent());
        let single = lines.iter().position(|line| line.0 == 2 || line.1 == 2).unwrap();
        let ends = lanes[&drawn.lines[single]].ends;
        let wanted = 0.2 + 0.6 * single as f64 / (lines.len() - 1) as f64;
        assert_eq!(if lines[single].0 == 0 { ends.0 } else { ends.1 }, wanted, "{upright} {lines:?}");
    }
}

fn off(p: P, line: &[P]) -> f64 {
    let to_leg = |a: P, b: P| {
        let by = (b.0 - a.0, b.1 - a.1);
        let share = ((p.0 - a.0) * by.0 + (p.1 - a.1) * by.1) / by.0.mul_add(by.0, by.1 * by.1).max(1e-9);
        let on = share.clamp(0.0, 1.0);
        (p.0 - a.0 - by.0 * on).hypot(p.1 - a.1 - by.1 * on)
    };
    line.windows(2).map(|leg| to_leg(leg[0], leg[1])).fold(f64::INFINITY, f64::min)
}

fn shared(line: &[P], other: &[P]) -> usize {
    let steps = |leg: &[P]| {
        let (a, b) = (leg[0], leg[1]);
        let long = (b.0 - a.0).hypot(b.1 - a.1).ceil().max(1.0);
        (0..long as usize).map(move |i| (a.0 + (b.0 - a.0) * i as f64 / long, a.1 + (b.1 - a.1) * i as f64 / long)).collect::<Vec<P>>()
    };
    let along = line.windows(2).flat_map(steps);
    along.fold((0, 0), |(run, longest), p| if off(p, other) < 2.0 { (run + 1, longest.max(run + 1)) } else { (0, longest) }).1
}

#[test]
fn lines_between_the_same_two_figures_run_side_by_side_on_every_routing() {
    let bundles = [2, 3].map(|count| drawn(2, &[(0, 1), (1, 0), (0, 1)][..count]));
    for (name, figure) in &FIGURES[..3] {
        let size = figure(0.0, 0.0).extent();
        for gap in [40.0, 90.0, 160.0, 300.0] {
            for aside in [-400.0, -150.0, -30.0, 0.0, 30.0, 150.0, 400.0] {
                for (x, y) in [(aside, size.height + gap), (size.width + gap, aside), (aside, -size.height - gap), (-size.width - gap, aside)] {
                    for way in [Way::Straight, Way::RightAngled, Way::Avoiding, Way::Curved] {
                        for bundle in &bundles {
                            let routes = bundle.routes(way, &[figure(0.0, 0.0), figure(x, y)]);
                            for (i, j) in (0..routes.len()).flat_map(|i| (0..routes.len()).map(move |j| (i, j))).filter(|(i, j)| i != j) {
                                let (line, other) = (&routes[i].0, &routes[j].0);
                                let how = format!("{way:?} {name} {gap} away at {x}, {y}: {line:?} and {other:?}");
                                assert!(shared(line, other) < 20, "a stretch of both, {how}");
                                assert!(way == Way::Avoiding || off(middle_of(line), other) > 10.0, "close at the middle, {how}");
                            }
                        }
                    }
                }
            }
        }
    }
}
