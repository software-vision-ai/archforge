//! Slots drawn as paths (AR-951): UML 2.5.1 §9.8.4 lets a slot's value that is an InstanceValue show
//! as a solid path from the instance that holds the slot to the instance the value names, the
//! attribute's name at the target, navigable only towards it (Fig 9.32).
//!
//! The path is the value's own appearance: an edge whose element is the InstanceValue, from a node
//! of the object that holds the slot to a node of the object the value names ([`ends`]). A slot is
//! drawn as a path on a diagram while its values have such edges there, one per value, so a slot of
//! several objects draws a path to each the diagram shows and its card's row lists the rest. That is
//! the diagram's layout alone: drawing or taking away a path changes no model element, and the value
//! stays whatever happens to the path.
//!
//! `uml.slot.show-path` draws a slot's values as paths on one diagram, or takes them away. As a
//! slot's values change, its paths follow on every diagram that drew it: a value
//! that names another object moves its path there, one more value gets a path where its object is
//! shown, and a value taken away takes its path along. An object taken off a diagram takes the paths
//! at its card with it, and the slot's row comes back.

use std::collections::BTreeSet;

use archforge_diagram::commands::edges_showing;
use archforge_engine::CommandError;
use archforge_mof::{Obj, Store};

use crate::commands::fail;
use crate::objects::{is_object, values_of};
use crate::reads::Reads;
use crate::{INSTANCE_VALUE, instance_specification, instance_value, slot};

/// What a path of the value `v` joins, when `v` is drawn as one: an InstanceValue in a slot of an
/// object, a link object's among them but never one for an end of its link, which the link's line
/// says, naming an object that is alive.
struct Path {
    owner: Obj,
    feature: Obj,
    named: Obj,
}

fn path<S: Reads + ?Sized>(store: &S, v: Obj) -> Option<Path> {
    if store.class_of(v).ok() != Some(INSTANCE_VALUE) {
        return None;
    }
    let held = |o: Obj, within| store.container(o).ok().flatten().filter(|(_, prop)| *prop == within).map(|(up, _)| up);
    let s = held(v, slot::VALUE)?;
    let owner = held(s, instance_specification::SLOT).filter(|o| is_object(store, *o))?;
    let feature = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?;
    if crate::links::is_end_of(store, owner, feature) {
        return None;
    }
    let named = store.get(v, instance_value::INSTANCE).ok()?.as_ref().filter(|o| store.is_alive(*o) && is_object(store, *o))?;
    Some(Path { owner, feature, named })
}

/// The object that holds the slot holding `v` and the object `v` names, when `v` is drawn as a path.
pub fn ends<S: Reads + ?Sized>(store: &S, v: Obj) -> Option<(Obj, Obj)> {
    path(store, v).map(|p| (p.owner, p.named))
}

/// The feature of the slot whose value `v` is drawn as a path, its name written at the target.
pub fn feature<S: Reads + ?Sized>(store: &S, v: Obj) -> Option<Obj> {
    path(store, v).map(|p| p.feature)
}

/// The slot whose value `v` is drawn as a path, none for anything else.
pub fn slot_of<S: Reads + ?Sized>(store: &S, v: Obj) -> Option<Obj> {
    path(store, v)?;
    store.container(v).ok().flatten().map(|(s, _)| s)
}

/// Whether `diagram` draws a path between the objects `a` and `b`, from either to the other: a link
/// between them then writes its name (AR-920, L3).
pub fn joins(store: &Store, diagram: Obj, a: Obj, b: Obj) -> bool {
    let from = |owner: Obj, named: Obj| {
        crate::objects::slots(store, owner)
            .into_iter()
            .flat_map(|s| values_of(store, s).collect::<Vec<_>>())
            .any(|v| ends(store, v) == Some((owner, named)) && !edges_showing(store, diagram, v).is_empty())
    };
    from(a, b) || from(b, a)
}

/// The values of the slot `s` that `diagram` draws as paths.
pub fn drawn(store: &Store, diagram: Obj, s: Obj) -> BTreeSet<Obj> {
    values_of(store, s).filter(|v| !edges_showing(store, diagram, *v).is_empty()).collect()
}

/// The paths `diagram` draws for the slot `s`, in the order of its values.
pub fn paths(store: &Store, diagram: Obj, s: Obj) -> Vec<Obj> {
    values_of(store, s).flat_map(|v| edges_showing(store, diagram, v)).collect()
}

/// Whether `diagram` could draw a value of the slot `s` as a path: one names an object, and the
/// diagram shows both it and the object holding `s`.
pub fn drawable(store: &Store, diagram: Obj, s: Obj) -> bool {
    values_of(store, s).any(|v| ends(store, v).is_some_and(|(owner, named)| shown(store, diagram, owner) && shown(store, diagram, named)))
}

fn shown(store: &Store, diagram: Obj, o: Obj) -> bool {
    crate::nary::node_in(store, diagram, o).is_some()
}

/// The diagrams that draw a value of the slot `s` as a path.
pub fn diagrams(store: &Store, s: Obj) -> BTreeSet<Obj> {
    let edges = values_of(store, s).flat_map(|v| archforge_diagram::views_of(store, v).1);
    edges.filter_map(|e| archforge_diagram::diagram_of(store, e)).collect()
}

/// Draws the values of the slot `s` as paths on `diagram`, or takes its paths there away. Each value
/// that names an object the diagram shows gets a path from the card of the object holding `s`, one
/// drawn already kept. Gives the paths the diagram draws for `s` then.
pub(crate) fn show(store: &mut Store, diagram: Obj, s: Obj, on: bool) -> Result<Vec<Obj>, CommandError> {
    if !on {
        for e in paths(store, diagram, s) {
            archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
        }
        return Ok(Vec::new());
    }
    let values: Vec<Obj> = values_of(store, s).collect();
    for v in values {
        let Some((owner, named)) = ends(store, v) else { continue };
        if !edges_showing(store, diagram, v).is_empty() {
            continue;
        }
        let card = |o: Obj| crate::nary::node_in(store, diagram, o);
        if let (Some(from), Some(to)) = (card(owner), card(named)) {
            crate::nary::new_edge(store, diagram, v, from, to)?;
        }
    }
    Ok(paths(store, diagram, s))
}

/// The paths of the slot `s` brought in line with its values on each of `diagrams`, those that drew
/// it before its values changed: a path whose value is gone or names another object than its card's
/// goes, and every value naming an object such a diagram shows has its path there.
pub(crate) fn follow(store: &mut Store, s: Obj, diagrams: &BTreeSet<Obj>) -> Result<(), CommandError> {
    if !store.is_alive(s) {
        return Ok(());
    }
    for d in diagrams {
        for e in paths(store, *d, s) {
            if !joins_its_ends(store, e) {
                archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
            }
        }
        show(store, *d, s, true)?;
    }
    Ok(())
}

/// Whether the path `e` runs from a card of the object holding its value's slot to one of the object
/// the value names.
fn joins_its_ends(store: &Store, e: Obj) -> bool {
    use archforge_diagram::{edge, node};
    let at = |prop| store.get(e, prop).ok().and_then(|v| v.as_ref());
    let shows = |n: Option<Obj>| n.and_then(|n| store.get(n, node::ELEMENT).ok().and_then(|v| v.as_ref()));
    let Some((owner, named)) = at(edge::ELEMENT).and_then(|v| ends(store, v)) else { return false };
    shows(at(edge::SOURCE)) == Some(owner) && shows(at(edge::TARGET)) == Some(named)
}
