use std::collections::BTreeSet;

use archforge_diagram::LineRole;
use archforge_diagram::commands::edges_showing;
use archforge_engine::CommandError;
use archforge_mof::{Obj, Store};

use crate::commands::fail;
use crate::objects::{is_object, values_of};
use crate::reads::Reads;
use crate::{INSTANCE_VALUE, instance_specification, instance_value, slot};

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

pub fn ends<S: Reads + ?Sized>(store: &S, v: Obj) -> Option<(Obj, Obj)> {
    path(store, v).map(|p| (p.owner, p.named))
}

pub fn feature<S: Reads + ?Sized>(store: &S, v: Obj) -> Option<Obj> {
    path(store, v).map(|p| p.feature)
}

pub fn slot_of<S: Reads + ?Sized>(store: &S, v: Obj) -> Option<Obj> {
    path(store, v)?;
    store.container(v).ok().flatten().map(|(s, _)| s)
}

pub fn path_text(store: &Store, v: Obj) -> Option<String> {
    let s = slot_of(store, v)?;
    Some(crate::objects::slot_words(store, s, Some(&crate::objects::row_name(store, s)), false, false, usize::MAX, &|other| other != v).0)
}

pub fn joins(store: &Store, diagram: Obj, a: Obj, b: Obj) -> bool {
    let joined = |e: Obj| {
        let path = element_of(store, e).and_then(|v| ends(store, v));
        (path == Some((a, b)) || path == Some((b, a))) && joins_its_ends(store, e)
    };
    lines_at(store, diagram, a).zip(lines_at(store, diagram, b)).flat_map(|(x, y)| [x, y]).flatten().any(joined)
}

fn lines_at(store: &Store, diagram: Obj, o: Obj) -> impl Iterator<Item = Option<Obj>> + '_ {
    use archforge_diagram::{edge, node};
    store.referring(o).flat_map(move |(n, prop)| {
        let card = prop == node::ELEMENT && archforge_diagram::diagram_of(store, n) == Some(diagram);
        let lines = card.then(|| store.referring(n).map(|(e, side)| (side == edge::SOURCE || side == edge::TARGET).then_some(e)));
        std::iter::once(None).chain(lines.into_iter().flatten())
    })
}

fn element_of(store: &Store, e: Obj) -> Option<Obj> {
    store.get(e, archforge_diagram::edge::ELEMENT).ok()?.as_ref()
}

pub fn is_drawn(store: &Store, diagram: Obj, v: Obj) -> bool {
    edges_showing(store, diagram, v).into_iter().any(|e| joins_its_ends(store, e))
}

pub(crate) fn row_of(store: &Store, e: Obj) -> Option<(Obj, Obj)> {
    let s = slot_of_edge(store, e)?;
    Some((archforge_diagram::diagram_of(store, e)?, crate::objects::object_of(store, s)?))
}

pub(crate) fn left_to_card(store: &Store, diagram: Obj, s: Obj) -> bool {
    use archforge_diagram::{diagram_of, edge};
    let has_edge = |v: Obj| store.referring(v).any(|(e, prop)| prop == edge::ELEMENT && diagram_of(store, e) == Some(diagram));
    let mut values = values_of(store, s).peekable();
    values.peek().is_some() && values.all(has_edge) && !all_drawn(store, diagram, s)
}

pub fn any_drawn(store: &Store, diagram: Obj, s: Obj) -> bool {
    values_of(store, s).any(|v| is_drawn(store, diagram, v))
}

pub fn all_drawn(store: &Store, diagram: Obj, s: Obj) -> bool {
    let mut values = values_of(store, s).peekable();
    values.peek().is_some() && values.all(|v| is_drawn(store, diagram, v))
}

pub fn paths(store: &Store, diagram: Obj, s: Obj) -> Vec<Obj> {
    values_of(store, s).flat_map(|v| edges_showing(store, diagram, v)).filter(|e| joins_its_ends(store, *e)).collect()
}

pub fn stale_paths(store: &Store, s: Obj) -> Vec<Obj> {
    let edges = values_of(store, s).flat_map(|v| archforge_diagram::views_of(store, v).1);
    edges.filter(|e| !joins_its_ends(store, *e)).collect()
}

pub fn role(store: &Store, e: Obj) -> LineRole {
    match slot_of_edge(store, e) {
        None => LineRole::Own,
        Some(_) if joins_its_ends(store, e) => LineRole::Row,
        Some(_) => LineRole::Hidden,
    }
}

fn slot_of_edge(store: &Store, e: Obj) -> Option<Obj> {
    store.container(element_of(store, e)?).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE).map(|(s, _)| s)
}

pub fn can_show(store: &Store, diagram: Obj, v: Obj) -> bool {
    ends(store, v).is_some_and(|(owner, named)| shown(store, diagram, owner) && shown(store, diagram, named))
        || edges_showing(store, diagram, v).into_iter().any(|e| !joins_its_ends(store, e))
}

pub fn any_undrawn(store: &Store, diagram: Obj, s: Obj) -> bool {
    values_of(store, s).any(|v| !is_drawn(store, diagram, v) && can_show(store, diagram, v))
}

fn shown(store: &Store, diagram: Obj, o: Obj) -> bool {
    crate::nary::node_in(store, diagram, o).is_some()
}

pub(crate) fn show(store: &mut Store, diagram: Obj, v: Obj, on: bool) -> Result<(), CommandError> {
    if !on {
        for e in edges_showing(store, diagram, v) {
            archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
        }
        return Ok(());
    }
    if settle(store, diagram, v)? {
        return Ok(());
    }
    let Some((owner, named)) = ends(store, v) else { return Ok(()) };
    let card = |o: Obj| crate::nary::node_in(store, diagram, o);
    if let (Some(from), Some(to)) = (card(owner), card(named)) {
        crate::nary::new_edge(store, diagram, v, from, to)?;
    }
    Ok(())
}

pub(crate) fn follow(store: &mut Store, v: Obj) -> Result<(), CommandError> {
    let edges = archforge_diagram::views_of(store, v).1;
    let diagrams: BTreeSet<Obj> = edges.into_iter().filter_map(|e| archforge_diagram::diagram_of(store, e)).collect();
    for d in diagrams {
        settle(store, d, v)?;
    }
    Ok(())
}

pub(crate) fn mend(store: &mut Store, s: Obj) -> Result<(), CommandError> {
    for v in values_of(store, s).collect::<Vec<_>>() {
        follow(store, v)?;
    }
    Ok(())
}

fn settle(store: &mut Store, diagram: Obj, v: Obj) -> Result<bool, CommandError> {
    use archforge_diagram::edge;
    let edges = edges_showing(store, diagram, v);
    let path = edges.iter().copied().find(|e| joins_its_ends(store, *e));
    let card = |o: Obj| crate::nary::node_in(store, diagram, o);
    let cards = ends(store, v).and_then(|(owner, named)| card(owner).zip(card(named)));
    let kept = path.or_else(|| cards.and(edges.first().copied()));
    if let (None, Some(e), Some((from, to))) = (path, kept, cards) {
        store.set(e, edge::SOURCE, archforge_mof::Value::Ref(from)).map_err(fail)?;
        store.set(e, edge::TARGET, archforge_mof::Value::Ref(to)).map_err(fail)?;
        for w in store.list(e, edge::WAYPOINT).map_err(fail)?.iter().filter_map(archforge_mof::Value::as_ref).collect::<Vec<_>>() {
            store.destroy(w).map_err(fail)?;
        }
    }
    for e in edges.into_iter().filter(|e| Some(*e) != kept) {
        if let Some(kept) = kept {
            relink_notes(store, e, kept)?;
        }
        archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
    }
    Ok(kept.is_some())
}

fn relink_notes(store: &mut Store, from: Obj, to: Obj) -> Result<(), CommandError> {
    use archforge_diagram::edge;
    let far = |side| if side == edge::SOURCE { edge::TARGET } else { edge::SOURCE };
    let links_at = |store: &Store, e: Obj| -> Vec<(Obj, archforge_mof::PropId, Option<Obj>)> {
        let at = store.referrers(e).into_iter().filter(|(_, side)| *side == edge::SOURCE || *side == edge::TARGET);
        at.map(|(link, side)| (link, side, store.get(link, far(side)).ok().and_then(|v| v.as_ref()))).collect()
    };
    let mut linked: BTreeSet<Option<Obj>> = links_at(store, to).into_iter().map(|(_, _, note)| note).collect();
    for (link, side, note) in links_at(store, from) {
        if linked.insert(note) {
            store.set(link, side, archforge_mof::Value::Ref(to)).map_err(fail)?;
        }
    }
    Ok(())
}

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

fn joins_its_ends(store: &Store, e: Obj) -> bool {
    use archforge_diagram::edge;
    let Some((owner, named)) = element_of(store, e).and_then(|v| ends(store, v)) else { return false };
    let shown = |side| crate::links::drawn_showing(store, e, side);
    shown(edge::SOURCE) == Some(owner) && shown(edge::TARGET) == Some(named)
}
