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
//! `uml.slot.show-path` draws a slot's values as paths on one diagram, or takes them away: every
//! value, or the one given with the others' paths kept as they are. As a slot's values change, each
//! value's paths follow that value alone, never the slot: a value kept, the one given by its own id
//! or else the first that says the same wherever it is given, keeps the paths it had, on the
//! diagrams that drew it and no other, so a path taken off stays off;
//! a value that names another object now moves each of its paths onto that object's card, the edge
//! keeping its id, labels and style and dropping its bends, or loses it where the diagram does not
//! show that object; a value replaced by one of another kind, or taken away, takes its paths along.
//! A value added after another is drawn as a path on each diagram that draws the value before it as
//! one, where that diagram shows the object it names. An object taken off a diagram takes the paths
//! at its card with it, and the slot's row comes back.
//!
//! An edge of a value is its path only while it runs from a card of the object holding the slot to
//! one of the object the value names. One a merge left at another card ([`stale_paths`]) hides no
//! row and joins nothing, as a link's line left so does not ([`crate::links`]), and the canvas
//! neither draws nor hits it ([`is_stale`]), until the next `uml.slot.set` or `uml.slot.show-path` on
//! the slot runs it between the cards its value names again, or takes it away where the diagram does
//! not show both.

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

/// The name the card's row of the slot holding `v` writes its feature by where the feature's own name
/// does not tell it from another of the object's, `Framed::size`, so that its path says the same; none
/// where the own name does, and for anything but a value a path may be drawn for.
pub fn named_apart(store: &Store, v: Obj) -> Option<String> {
    let s = slot_of(store, v)?;
    let o = crate::objects::object_of(store, s)?;
    let chars = crate::figures::MAX_ROW.saturating_add(1);
    crate::objects::named_apart(store, &crate::objects::slots(store, o), chars).remove(&s)
}

/// What the path of the value `v` is called where it is listed apart, as a comparison lists it: its
/// slot's feature, by the name its card's row writes, and `v` alone, `panes = small`, never the slot's
/// other values; none for anything but a value a path may be drawn for.
pub fn path_text(store: &Store, v: Obj) -> Option<String> {
    let s = slot_of(store, v)?;
    let named = named_apart(store, v);
    Some(crate::objects::slot_words(store, s, named.as_deref(), false, false, usize::MAX, &|other| other != v).0)
}

/// Whether `diagram` draws a path between the objects `a` and `b`, from either to the other: a link
/// between them then writes its name (AR-920, L3). Every line of a link asks it each frame, so the
/// lines at the cards of both are walked side by side and the shorter walk ends it: an object of many
/// links costs each of them no more than what is at its other end.
pub fn joins(store: &Store, diagram: Obj, a: Obj, b: Obj) -> bool {
    let joined = |e: Obj| {
        let path = element_of(store, e).and_then(|v| ends(store, v));
        (path == Some((a, b)) || path == Some((b, a))) && joins_its_ends(store, e)
    };
    lines_at(store, diagram, a).zip(lines_at(store, diagram, b)).flat_map(|(x, y)| [x, y]).flatten().any(joined)
}

/// The lines at the cards of `o` on `diagram`, one step for each thing read to find them, a line or
/// not, so that a reader that stops early has paid for no more.
fn lines_at(store: &Store, diagram: Obj, o: Obj) -> impl Iterator<Item = Option<Obj>> + '_ {
    use archforge_diagram::{edge, node};
    store.referring(o).flat_map(move |(n, prop)| {
        let card = prop == node::ELEMENT && archforge_diagram::diagram_of(store, n) == Some(diagram);
        let lines = card.then(|| store.referring(n).map(|(e, side)| (side == edge::SOURCE || side == edge::TARGET).then_some(e)));
        std::iter::once(None).chain(lines.into_iter().flatten())
    })
}

/// The element the edge `e` shows.
fn element_of(store: &Store, e: Obj) -> Option<Obj> {
    store.get(e, archforge_diagram::edge::ELEMENT).ok()?.as_ref()
}

/// Whether `diagram` draws the value `v` as a path: an edge of it there runs from a card of the
/// object holding its slot to one of the object it names.
pub fn is_drawn(store: &Store, diagram: Obj, v: Obj) -> bool {
    edges_showing(store, diagram, v).into_iter().any(|e| joins_its_ends(store, e))
}

/// Whether `diagram` draws a value of the slot `s` as a path.
pub fn any_drawn(store: &Store, diagram: Obj, s: Obj) -> bool {
    values_of(store, s).any(|v| is_drawn(store, diagram, v))
}

/// Whether the slot `s` has values and `diagram` draws every one as a path, so a card there has no
/// row for it; its values are read up to the first that is not.
pub fn all_drawn(store: &Store, diagram: Obj, s: Obj) -> bool {
    let mut values = values_of(store, s).peekable();
    values.peek().is_some() && values.all(|v| is_drawn(store, diagram, v))
}

/// The paths `diagram` draws for the slot `s`, in the order of its values; an edge of a value left at
/// another card is none of them ([`stale_paths`]).
pub fn paths(store: &Store, diagram: Obj, s: Obj) -> Vec<Obj> {
    values_of(store, s).flat_map(|v| edges_showing(store, diagram, v)).filter(|e| joins_its_ends(store, *e)).collect()
}

/// The edges of the values of the slot `s`, on every diagram, that end at a card of another object
/// than the one holding `s` or the one their value names, or whose value names no object any more, as
/// a merge may leave them: none of them is the value's path ([`is_drawn`]).
pub fn stale_paths(store: &Store, s: Obj) -> Vec<Obj> {
    let edges = values_of(store, s).flat_map(|v| archforge_diagram::views_of(store, v).1);
    edges.filter(|e| !joins_its_ends(store, *e)).collect()
}

/// Whether the edge `e` is one of [`stale_paths`]: an edge of a slot's value that is not its path.
/// The canvas neither draws nor hits it, the card's row saying the value, until the next
/// `uml.slot.set` or `uml.slot.show-path` on the slot mends it, its id kept.
pub fn is_stale(store: &Store, e: Obj) -> bool {
    let in_slot = element_of(store, e).and_then(|v| store.container(v).ok().flatten()).is_some_and(|(_, prop)| prop == slot::VALUE);
    in_slot && !joins_its_ends(store, e)
}

/// Whether `diagram` could draw the value `v` as a path: it names an object, and the diagram shows
/// both that object and the one holding its slot.
pub fn can_draw(store: &Store, diagram: Obj, v: Obj) -> bool {
    ends(store, v).is_some_and(|(owner, named)| shown(store, diagram, owner) && shown(store, diagram, named))
}

/// Whether `diagram` could draw a value of the slot `s` as a path and does not.
pub fn any_undrawn(store: &Store, diagram: Obj, s: Obj) -> bool {
    values_of(store, s).any(|v| can_draw(store, diagram, v) && !is_drawn(store, diagram, v))
}

fn shown(store: &Store, diagram: Obj, o: Obj) -> bool {
    crate::nary::node_in(store, diagram, o).is_some()
}

/// Draws the value `v` as a path on `diagram`, or takes its paths there away, any edge of it left at
/// another card with them, the slot's other values and their paths as they are. A value that names
/// an object the diagram shows gets a path from the card of the object holding its slot, one drawn
/// already kept and one left at another card run between the cards it names again ([`mend`]).
pub(crate) fn show(store: &mut Store, diagram: Obj, v: Obj, on: bool) -> Result<(), CommandError> {
    let edges = edges_showing(store, diagram, v);
    if !on {
        for e in edges {
            archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
        }
        return Ok(());
    }
    let stale: Vec<Obj> = edges.into_iter().filter(|e| !joins_its_ends(store, *e)).collect();
    for e in stale {
        mend(store, e)?;
    }
    let Some((owner, named)) = ends(store, v) else { return Ok(()) };
    if !edges_showing(store, diagram, v).is_empty() {
        return Ok(());
    }
    let card = |o: Obj| crate::nary::node_in(store, diagram, o);
    if let (Some(from), Some(to)) = (card(owner), card(named)) {
        crate::nary::new_edge(store, diagram, v, from, to)?;
    }
    Ok(())
}

/// The paths of the value `v` after it changed: each runs on from the card of the object holding its
/// slot to that of the object it names now on the same diagram, keeping its id, labels and style
/// and dropping the bends made for its old ends, and goes where the diagram does not show both, or
/// where `v` names no object any more.
pub(crate) fn follow(store: &mut Store, v: Obj) -> Result<(), CommandError> {
    for e in archforge_diagram::views_of(store, v).1 {
        if !joins_its_ends(store, e) {
            mend(store, e)?;
        }
    }
    Ok(())
}

/// The edges of the slot `s`'s values left at another card than their value names ([`stale_paths`]),
/// each run between the cards it names again, or taken away ([`mend`]).
pub(crate) fn mend_stale(store: &mut Store, s: Obj) -> Result<(), CommandError> {
    for e in stale_paths(store, s) {
        mend(store, e)?;
    }
    Ok(())
}

/// The edge `e` of a value run from the card of the object holding its slot to that of the object
/// the value names on its diagram, keeping its id, labels and style and dropping its bends; taken
/// away where the diagram does not show both, or where the value names no object.
fn mend(store: &mut Store, e: Obj) -> Result<(), CommandError> {
    use archforge_diagram::edge;
    let d = archforge_diagram::diagram_of(store, e);
    let cards = element_of(store, e)
        .and_then(|v| ends(store, v))
        .zip(d)
        .map(|((owner, named), d)| (crate::nary::node_in(store, d, owner), crate::nary::node_in(store, d, named)));
    let Some((Some(from), Some(to))) = cards else {
        archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
        return Ok(());
    };
    store.set(e, edge::SOURCE, archforge_mof::Value::Ref(from)).map_err(fail)?;
    store.set(e, edge::TARGET, archforge_mof::Value::Ref(to)).map_err(fail)?;
    for w in store.list(e, edge::WAYPOINT).map_err(fail)?.iter().filter_map(archforge_mof::Value::as_ref).collect::<Vec<_>>() {
        store.destroy(w).map_err(fail)?;
    }
    Ok(())
}

/// Draws the value `v`, just added after the value `before` in its slot, as a path on each diagram
/// that draws `before` as one and shows the object `v` names.
pub(crate) fn draw_after(store: &mut Store, before: Obj, v: Obj) -> Result<(), CommandError> {
    let Some((owner, named)) = ends(store, v) else { return Ok(()) };
    let edges = archforge_diagram::views_of(store, before).1;
    let diagrams: BTreeSet<Obj> = edges.into_iter().filter_map(|e| archforge_diagram::diagram_of(store, e)).collect();
    for d in diagrams {
        let card = |o: Obj| crate::nary::node_in(store, d, o);
        if let (Some(from), Some(to), true) = (card(owner), card(named), edges_showing(store, d, v).is_empty()) {
            crate::nary::new_edge(store, d, v, from, to)?;
        }
    }
    Ok(())
}

/// Whether the edge `e` of a value runs from a card of the object holding its slot to one of the
/// object the value names, the source and the target as `uml.slot.show-path` draws them, each side
/// read as a link's line is ([`crate::links::stale_lines`]).
fn joins_its_ends(store: &Store, e: Obj) -> bool {
    use archforge_diagram::edge;
    let Some((owner, named)) = element_of(store, e).and_then(|v| ends(store, v)) else { return false };
    let shown = |side| crate::links::drawn_showing(store, e, side);
    shown(edge::SOURCE) == Some(owner) && shown(edge::TARGET) == Some(named)
}
