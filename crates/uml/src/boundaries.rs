use std::collections::BTreeSet;

use archforge_diagram::grid::{drawing_order, drawn_bounds};
use archforge_diagram::{Depth, ProjectView, Rect, diagram, diagram_of, node, views_of};
use archforge_engine::{CommandError, Reason, SubjectDepicted};
use archforge_mof::{Obj, Store, name_key, same_name};

use crate::applications::name_or_id;
use crate::commands::{refuse, uuid_of};
use crate::contexts::is_use_case_diagram;
use crate::figures::boundary_word;
use crate::nesting::owners;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boundary {
    pub system: Obj,
    pub node: Obj,
    pub at: Rect,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Boundaries(Vec<Boundary>);

impl Boundaries {
    pub fn drawn(store: &Store, view: &ProjectView, diagram: Obj) -> Boundaries {
        if !is_use_case_diagram(store, diagram) {
            return Boundaries::default();
        }
        let system = |n: Obj| {
            let shown = store.get(n, node::ELEMENT).ok()?.as_ref().filter(|e| store.is_alive(*e))?;
            boundary_word(store, shown).map(|_| shown)
        };
        let depth = |n: Obj| if system(n).is_some() { Depth::Ground } else { Depth::Front };
        let bounds = |n: Obj| system(n).map(|_| drawn_bounds(store, view, n)).unwrap_or_default();
        let boundary = |(node, _, at): (Obj, Depth, Rect)| system(node).map(|system| Boundary { system, node, at });
        Boundaries(drawing_order(store, diagram, depth, bounds).into_iter().filter_map(boundary).collect())
    }

    pub fn around(&self, figure: &Rect) -> Option<&Boundary> {
        let (x, y) = figure.center();
        self.0.iter().rev().find(|boundary| boundary.at.contains(x, y))
    }

    pub fn settled(&self, figure: Rect) -> Rect {
        let around = self.around(&figure);
        let whole = Rect { x: figure.x.round(), y: figure.y.round(), ..figure };
        let shifted = |b: &Boundary| {
            let x = held(whole.x, whole.width, b.at.x, b.at.width);
            let y = held(whole.y, whole.height, b.at.y, b.at.height);
            let (across, down) = (Rect { x, ..whole }, Rect { y, ..whole });
            let (longer, shorter) = if (y - whole.y).abs() > (x - whole.x).abs() { (down, across) } else { (across, down) };
            [Rect { x, y, ..whole }, longer, shorter]
        };
        let same = |place: &Rect| self.around(place).map(|b| b.node) == around.map(|b| b.node);
        around.into_iter().flat_map(shifted).chain([whole]).find(same).unwrap_or(figure)
    }
}

fn held(at: f64, long: f64, from: f64, room: f64) -> f64 {
    if long <= room { at.min(from + room - long).max(from) } else { at }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appearance {
    pub diagram: Obj,
    pub figure: Obj,
    pub name: String,
    pub path: Vec<String>,
}

pub fn drawn_inside(store: &Store, view: &ProjectView, goal: Obj, system: Obj) -> Vec<Appearance> {
    let on = |element: Obj| views_of(store, element).2.into_iter().filter_map(|n| Some((diagram_of(store, n)?, n)));
    let shown: BTreeSet<Obj> = on(system).map(|(diagram, _)| diagram).collect();
    let inside = |(diagram, figure): &(Obj, Obj)| {
        let drawn = Boundaries::drawn(store, view, *diagram);
        drawn.around(&drawn_bounds(store, view, *figure)).is_some_and(|b| b.system == system)
    };
    let path = |d: Obj| {
        let of = store.get(d, diagram::ELEMENT).ok().and_then(|v| v.as_ref());
        of.map(|of| owners(store, of).into_iter().chain([of]).map(|o| name_or_id(store, o)).collect()).unwrap_or_default()
    };
    let found = on(goal).filter(|(d, _)| shown.contains(d)).filter(inside);
    let mut found: Vec<Appearance> = found.map(|(d, figure)| Appearance { diagram: d, figure, name: name_or_id(store, d), path: path(d) }).collect();
    found.sort_by_cached_key(|a| (name_key(&a.name), a.path.clone(), store.uuid(a.diagram).ok()));
    number_the_twins(&mut found);
    found
}

fn number_the_twins(found: &mut [Appearance]) {
    for twins in found.chunk_by_mut(|a, b| same_name(&a.name, &b.name) && a.path == b.path).filter(|twins| twins.len() > 1) {
        twins.iter_mut().zip(1..).for_each(|(twin, n)| twin.name = format!("{} ({n})", twin.name));
    }
}

const NAMED: usize = 10;

pub(crate) fn depicted_refusal(store: &Store, view: &ProjectView, goal: Obj, subject: Obj) -> Option<CommandError> {
    let found = drawn_inside(store, view, goal, subject);
    if found.is_empty() {
        return None;
    }
    let shared = |a: &Appearance| found.iter().filter(|b| same_name(&a.name, &b.name)).count() > 1;
    let told = |a: &Appearance| if shared(a) { format!("{} ({})", a.name, a.path.join("::")) } else { a.name.clone() };
    let diagrams: Box<[String]> = found.iter().take(NAMED).map(told).collect();
    let omitted = found.len() - diagrams.len();
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let each = |(a, name): (&Appearance, &String)| format!("{name} ({}) as the node {}", id(a.diagram), id(a.figure));
    let mut on: Vec<String> = found.iter().zip(&diagrams).map(each).collect();
    on.extend((omitted > 0).then(|| format!("{omitted} more")));
    let (goal_name, subject_name) = (name_or_id(store, goal), name_or_id(store, subject));
    let why = format!(
        "{goal_name} is drawn inside {subject_name} on {}, and a system stays a subject of the use cases drawn inside it: move each node out of the boundary with diagram.move, or take it off its diagram with diagram.unplace, first or in the same batch",
        on.join(", ")
    );
    let reason = SubjectDepicted { goal: goal_name.into(), subject: subject_name.into(), diagrams, omitted };
    Some(refuse("subject", why).because(Reason::SubjectDepicted(Box::new(reason))))
}
