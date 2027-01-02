use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::sync::Arc;

use archforge_diagram::grid::bounds_of;
use archforge_diagram::marked::mended;
use archforge_diagram::{DIAGRAM, DiagramView, Grid, LABEL, POINT, ProjectView, STYLE, diagram, diagram_of, edge, node, node_tree, types};
use archforge_mof::compare::{CompareError, MAX_COMPARED, RowChange, compare};
use archforge_mof::rows::{Cell, MAX_NESTING, Rows, restore_into_empty, snapshot};
use archforge_mof::schema::{Junction, Table};
use archforge_mof::{ClassId, Invalid, Obj, PropId, Property, Store, TypeRef, Uuid, Value};
use archforge_uml::slot_types;

use crate::{Notations, labels};

mod related;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area {
    Model,
    Diagram,
    Skill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub id: Uuid,
    pub class: ClassId,
    pub area: Area,
    pub kind: ChangeKind,
    pub name: Option<String>,
    pub path: Vec<String>,
    pub converted: Option<Converted>,
    pub retyped: Option<Retyped>,
    pub value_types: Option<ValueTypes>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retyped {
    pub from: &'static str,
    pub to: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ValueTypes {
    pub shown: Vec<String>,
    pub hidden: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    pub from: Uuid,
    pub class: ClassId,
    pub worded_by: Option<(PropId, u32)>,
    pub now_worded_by: Option<(PropId, u32)>,
    pub keyword: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementCard {
    pub class: ClassId,
    pub name: Option<String>,
    pub own: Option<String>,
    pub worded_by: Option<(PropId, u32)>,
}

impl ElementCard {
    pub fn renamed_from(&self, other: &ElementCard) -> bool {
        self.own != other.own
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CardField {
    pub prop: PropId,
    pub before: Option<Value>,
    pub after: Option<Value>,
    pub changed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElementSides {
    pub id: Uuid,
    pub before: Option<ElementCard>,
    pub after: Option<ElementCard>,
    pub fields: Vec<CardField>,
    pub lists: Arc<CardLists>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListKind {
    Features(ClassId),
    Members,
    Relationships,
    Ownership,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Named {
    Said(String),
    Made(String),
    Unnamed,
    Nothing,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    pub id: Uuid,
    pub class: ClassId,
    pub name: Named,
    pub to: Option<(Option<Uuid>, Named)>,
    pub note: String,
    pub change: Option<ChangeKind>,
    pub worded_by: Option<(PropId, u32)>,
    pub incoming: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardList {
    pub kind: ListKind,
    pub rows: Vec<ListRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardLists {
    pub before: Vec<CardList>,
    pub after: Vec<CardList>,
    pub related: Vec<Uuid>,
    pub member_changes: usize,
    pub relationship_changes: usize,
    pub ends_moved: bool,
}

pub struct DiagramSide {
    pub store: Store,
    pub diagram: Obj,
    pub grid: Grid,
}

pub struct DiagramSides {
    pub id: Uuid,
    pub name: Option<String>,
    pub path: Vec<String>,
    pub before: Option<DiagramSide>,
    pub after: Option<DiagramSide>,
    pub marks: BTreeMap<Uuid, ChangeKind>,
    pub apart: Apart,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Apart {
    pub model: Vec<Placed<ChangeKind>>,
    pub layout: Vec<Placed<Placing>>,
    pub itself: bool,
    pub diagram: Option<ChangeKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<K> {
    pub id: Uuid,
    pub kind: K,
    pub name: Option<String>,
    pub line: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placing {
    Placed,
    Moved,
    Changed,
    TakenOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassifyError {
    Unreadable { side: &'static str, why: String },
    Compare(CompareError),
}

impl fmt::Display for ClassifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClassifyError::Unreadable { side, why } => write!(f, "the {side} side cannot be read: {why}"),
            ClassifyError::Compare(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ClassifyError {}

const MOVED_ALONE: [ClassId; 4] = [archforge_uml::ACTOR, archforge_uml::COMPONENT, archforge_uml::INCLUDE, archforge_uml::USE_CASE];

fn kinds_between(
    (old, old_rows): (&Store, &Rows),
    (new, new_rows): (&Store, &Rows),
    tables: &[Table],
    junctions: &[Junction],
) -> Result<BTreeMap<(Uuid, ClassId), ChangeKind>, ClassifyError> {
    let found = compare(old_rows, new_rows, tables, junctions, MAX_COMPARED).map_err(ClassifyError::Compare)?;
    let mut kinds: BTreeMap<(Uuid, ClassId), ChangeKind> = BTreeMap::new();
    let mut came_or_went = BTreeSet::new();
    for (table, changes) in tables.iter().zip(&found.tables) {
        for change in changes {
            let (id, kind) = match change {
                RowChange::Added(id) => (*id, ChangeKind::Added),
                RowChange::Removed(id) => (*id, ChangeKind::Removed),
                RowChange::Changed { id, .. } => (*id, ChangeKind::Changed),
            };
            if kind != ChangeKind::Changed {
                came_or_went.insert(id);
            }
            kinds.insert((id, table.class), kind);
        }
    }
    for (list, changes) in junctions.iter().zip(&found.lists).filter(|(list, _)| list.prop != archforge_uml::classifier::USE_CASE) {
        for change in changes {
            let mut own = false;
            for value in change.added.iter().chain(&change.removed) {
                match value {
                    Cell::Id(id) if came_or_went.contains(id) => {}
                    Cell::Id(id) => match moved(old, new, *id, list.prop) {
                        Some(class) => _ = kinds.entry((*id, class)).or_insert(ChangeKind::Changed),
                        None => own = true,
                    },
                    _ => own = true,
                }
            }
            if change.reordered || own {
                kinds.entry((change.owner, list.class)).or_insert(ChangeKind::Changed);
            }
        }
    }
    Ok(kinds)
}

fn moved(old: &Store, new: &Store, id: Uuid, held: PropId) -> Option<ClassId> {
    let home = |store: &Store| {
        let o = store.by_uuid(id)?;
        let class = store.class_of(o).ok().filter(|c| MOVED_ALONE.contains(c))?;
        let (up, list) = store.container(o).ok()??;
        Some((class, store.uuid(up).ok()?, list))
    };
    let ((class, was, from), (_, is, to)) = home(old).zip(home(new))?;
    (was != is && [from, to].contains(&held)).then_some(class)
}

pub fn classified(notations: &Notations, before: &Rows, after: &Rows, repair: impl Fn(&mut Store)) -> Result<Vec<Difference>, ClassifyError> {
    let (tables, junctions) = notations.storage();
    let (old, old_rows) = repaired(notations, "before", before, &tables, &junctions, &repair)?;
    let (new, new_rows) = repaired(notations, "after", after, &tables, &junctions, &repair)?;
    let mut kinds = kinds_between((&old, &old_rows), (&new, &new_rows), &tables, &junctions)?;
    let mut became = BTreeMap::new();
    for (was, is) in conversions(&old, &new, &kinds) {
        let (Some(from), Some(to)) = (old.by_uuid(was), new.by_uuid(is)) else { continue };
        let (Ok(class), Ok(now)) = (old.class_of(from), new.class_of(to)) else { continue };
        kinds.remove(&(was, class));
        kinds.insert((is, now), ChangeKind::Changed);
        let keyword = labels::keyword(&new, to);
        became.insert(is, Converted { from: was, class, worded_by: worded_by(&old, from, class), now_worded_by: worded_by(&new, to, now), keyword });
    }
    take_out_marked(&old, &new, &mut kinds);
    let mut retyped = retypes(&notations.view(), &old, &new, &mut kinds);
    let mut value_types = value_types(&old, &new, &mut kinds);
    fold_data_values(&old, &new, &mut kinds);
    fold_links(&old, &new, &mut kinds);
    let named = |((id, class), kind): ((Uuid, ClassId), ChangeKind)| {
        let (name, path) = name_and_path(if kind == ChangeKind::Removed { &old } else { &new }, id);
        let (converted, retyped, value_types) = (became.remove(&id), retyped.remove(&id), value_types.remove(&id));
        Difference { id, class, area: area_of(class), kind, name, path, converted, retyped, value_types }
    };
    Ok(kinds.into_iter().map(named).collect())
}

fn take_out_marked(old: &Store, new: &Store, kinds: &mut BTreeMap<(Uuid, ClassId), ChangeKind>) {
    let tag = |st: &Store, id: Uuid| st.by_uuid(id).filter(|t| st.class_of(*t).ok() == Some(archforge_core::TAG));
    let on = |st: &Store, id: Uuid| tag(st, id).map(|t| types::tag_key(st, t).is_some() || slot_types::is_tag(st, t));
    kinds.retain(|(id, class), kind| {
        if *class != archforge_core::TAG {
            return true;
        }
        match (on(old, *id), on(new, *id)) {
            (Some(true), Some(false)) => *kind = ChangeKind::Added,
            (Some(false), Some(true)) => *kind = ChangeKind::Removed,
            (Some(true), _) | (_, Some(true)) => return false,
            _ => {}
        }
        true
    });
}

fn retypes(view: &ProjectView, old: &Store, new: &Store, kinds: &mut BTreeMap<(Uuid, ClassId), ChangeKind>) -> BTreeMap<Uuid, Retyped> {
    let typed = |st: &Store| -> BTreeMap<Uuid, &'static str> {
        let diagrams = st.alive().filter(|o| st.class_of(*o).ok() == Some(DIAGRAM));
        diagrams.filter_map(|d| Some((st.uuid(d).ok()?, types::type_of(st, d, view.types(&text_of(st, d, diagram::KIND)))?))).collect()
    };
    let (had, has) = (typed(old), typed(new));
    let mut out = BTreeMap::new();
    for (id, to) in has {
        if let Some(from) = had.get(&id).copied().filter(|from| *from != to) {
            kinds.insert((id, DIAGRAM), ChangeKind::Changed);
            out.insert(id, Retyped { from, to });
        }
    }
    out
}

fn value_types(old: &Store, new: &Store, kinds: &mut BTreeMap<(Uuid, ClassId), ChangeKind>) -> BTreeMap<Uuid, ValueTypes> {
    let retyped = slots_retyped(old, new, None);
    let slots = retyped.values().flat_map(|(shown, hidden)| shown.iter().chain(hidden)).copied().collect();
    let on = |d: &Uuid| {
        let nodes = new.by_uuid(*d).and_then(|d| new.list(d, diagram::NODE).ok()).unwrap_or_default();
        let nodes = nodes.into_iter().filter_map(|n| n.as_ref()).flat_map(|n| node_tree(new, n));
        nodes.filter_map(|n| new.get(n, node::ELEMENT).ok()?.as_ref()).filter(|o| archforge_uml::objects::is_object(new, *o))
    };
    let names = archforge_uml::objects::slot_names(new, &slots, &retyped.keys().flat_map(on).collect());
    let named = |slots: Vec<Obj>| {
        let mut said: Vec<String> = slots.iter().filter_map(|s| names.get(s).cloned()).collect();
        said.sort();
        said
    };
    let mut out = BTreeMap::new();
    for (diagram, (shown, hidden)) in retyped {
        kinds.insert((diagram, DIAGRAM), ChangeKind::Changed);
        out.insert(diagram, ValueTypes { shown: named(shown), hidden: named(hidden) });
    }
    out
}

fn slots_retyped(old: &Store, new: &Store, only: Option<Uuid>) -> BTreeMap<Uuid, (Vec<Obj>, Vec<Obj>)> {
    let shown = |st: &Store| -> BTreeMap<Uuid, BTreeSet<Uuid>> {
        let ids = |slots: Vec<Obj>| slots.into_iter().filter_map(|s| st.uuid(s).ok()).collect();
        slot_types::by_diagram(st).into_iter().filter(|(d, _)| st.by_uuid(*d).is_some()).map(|(d, slots)| (d, ids(slots))).collect()
    };
    let (had, has) = (shown(old), shown(new));
    let none = BTreeSet::new();
    let cards = |st: &Store, o: Uuid| -> BTreeSet<(Uuid, Uuid)> {
        let nodes = st.by_uuid(o).map(|o| archforge_diagram::views_of(st, o).2).unwrap_or_default();
        nodes.into_iter().filter_map(|n| Some((st.uuid(n).ok()?, st.uuid(diagram_of(st, n)?).ok()?))).collect()
    };
    let mut kept_on: HashMap<Uuid, BTreeSet<Uuid>> = HashMap::new();
    let mut out = BTreeMap::new();
    for d in had.keys().chain(has.keys()).filter(|d| only.is_none_or(|o| o == **d)).filter(|d| [old, new].iter().all(|st| st.by_uuid(**d).is_some()))
    {
        let (was, is) = (had.get(d).unwrap_or(&none), has.get(d).unwrap_or(&none));
        let mut card_stays = |s: Obj| {
            let Some(o) = archforge_uml::objects::object_of(new, s).and_then(|o| new.uuid(o).ok()) else { return false };
            kept_on.entry(o).or_insert_with(|| cards(old, o).intersection(&cards(new, o)).map(|(_, d)| *d).collect::<BTreeSet<_>>()).contains(d)
        };
        let mut alone = |on: &Store, listed: &BTreeSet<Uuid>, other: &BTreeSet<Uuid>| -> Vec<Obj> {
            let set = |s: &Uuid| on.by_uuid(*s).is_some_and(|s| archforge_uml::slots::is_typed(on, s));
            listed.difference(other).filter(|s| set(s)).filter_map(|s| new.by_uuid(*s)).filter(|s| card_stays(*s)).collect()
        };
        let (came, went) = (alone(new, is, was), alone(old, was, is));
        if !came.is_empty() || !went.is_empty() {
            out.insert(*d, (came, went));
        }
    }
    out
}

fn text_of(store: &Store, obj: Obj, prop: PropId) -> String {
    store.get(obj, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

const CONVERTED: [ClassId; 3] = [archforge_uml::DEPENDENCY, archforge_uml::PACKAGE_IMPORT, archforge_uml::PACKAGE_MERGE];

fn converted_kind(store: &Store, obj: Obj) -> Option<(ClassId, [Uuid; 2])> {
    let class = store.class_of(obj).ok().filter(|c| CONVERTED.contains(c))?;
    let (from, to) = archforge_uml::figures::ends(store, obj)?;
    Some((class, [store.uuid(from).ok()?, store.uuid(to).ok()?]))
}

fn conversions(old: &Store, new: &Store, kinds: &BTreeMap<(Uuid, ClassId), ChangeKind>) -> Vec<(Uuid, Uuid)> {
    let on = |store: &Store, id: Uuid| store.by_uuid(id).and_then(|o| converted_kind(store, o));
    let mut added: BTreeMap<[Uuid; 2], Vec<Uuid>> = BTreeMap::new();
    for ((id, _), _) in kinds.iter().filter(|(_, k)| **k == ChangeKind::Added) {
        if let Some((_, ends)) = on(new, *id) {
            added.entry(ends).or_default().push(*id);
        }
    }
    let mut pairs = BTreeSet::new();
    for ((removed, _), _) in kinds.iter().filter(|(_, k)| **k == ChangeKind::Removed) {
        let Some((class, ends)) = on(old, *removed) else { continue };
        for is in added.get(&ends).into_iter().flatten().copied().chain(took_over(old, new, *removed)) {
            if on(new, is).is_some_and(|(now, joined)| now != class && joined == ends) {
                pairs.insert((*removed, is));
            }
        }
    }
    let alone = |pick: fn(&(Uuid, Uuid)) -> Uuid, id: Uuid| pairs.iter().filter(|p| pick(p) == id).count() == 1;
    pairs.iter().filter(|p| alone(|p| p.0, p.0) && alone(|p| p.1, p.1)).copied().collect()
}

fn took_over(old: &Store, new: &Store, id: Uuid) -> Vec<Uuid> {
    let Some(was) = old.by_uuid(id) else { return Vec::new() };
    let there = |o: Obj| old.uuid(o).ok().and_then(|id| new.by_uuid(id));
    let mut found = Vec::new();
    for (by, prop) in old.referrers(was) {
        let Some(now) = there(by) else { continue };
        let values = new.get(now, prop).map(|v| vec![v]).or_else(|_| new.list(now, prop)).unwrap_or_default();
        found.extend(values.iter().filter_map(Value::as_ref).filter_map(|o| new.uuid(o).ok()));
    }
    for part in old.owned_elements(was).unwrap_or_default() {
        found.extend(there(part).and_then(|p| new.container(p).ok().flatten()).and_then(|(up, _)| new.uuid(up).ok()));
    }
    found
}

fn fold_data_values(old: &Store, new: &Store, kinds: &mut BTreeMap<(Uuid, ClassId), ChangeKind>) {
    let mut slots = BTreeSet::new();
    let held = |store: &Store, id: Uuid| {
        let slot = archforge_uml::data_values::outermost_slot(store, store.by_uuid(id)?)?;
        store.uuid(slot).ok()
    };
    kinds.retain(|(id, _), kind| {
        let on: &[&Store] = match kind {
            ChangeKind::Added => &[new],
            ChangeKind::Removed => &[old],
            ChangeKind::Changed => &[old, new],
        };
        let found: Vec<Uuid> = on.iter().filter_map(|store| held(store, *id)).collect();
        slots.extend(&found);
        found.len() < on.len()
    });
    for slot in slots {
        kinds.entry((slot, archforge_uml::SLOT)).or_insert(ChangeKind::Changed);
    }
}

fn fold_links(old: &Store, new: &Store, kinds: &mut BTreeMap<(Uuid, ClassId), ChangeKind>) {
    let mut links = BTreeSet::new();
    kinds.retain(|(id, _), kind| {
        let on: &[&Store] = match kind {
            ChangeKind::Added => &[new],
            ChangeKind::Removed => &[old],
            ChangeKind::Changed => &[old, new],
        };
        let found: Vec<Uuid> = on.iter().filter_map(|store| link_with(store, *id)).collect();
        links.extend(&found);
        found.len() < on.len()
    });
    for link in links {
        kinds.entry((link, archforge_uml::INSTANCE_SPECIFICATION)).or_insert(ChangeKind::Changed);
    }
}

fn link_with(store: &Store, id: Uuid) -> Option<Uuid> {
    store.uuid(link_of(store, store.by_uuid(id)?)?).ok()
}

fn link_of(store: &Store, part: Obj) -> Option<Obj> {
    let holder = |o: Obj, within: PropId| store.container(o).ok().flatten().filter(|(_, prop)| *prop == within).map(|(up, _)| up);
    let slot = holder(part, archforge_uml::slot::VALUE).unwrap_or(part);
    holder(slot, archforge_uml::instance_specification::SLOT).filter(|link| archforge_uml::links::is_link(store, *link))
}

fn link_drawn_with(store: &Store, id: Uuid) -> Option<[Uuid; 2]> {
    let part = store.by_uuid(id)?;
    let link = link_of(store, part)?;
    let (up, _) = store.container(part).ok()??;
    let slot = if up == link { part } else { up };
    Some([store.uuid(link).ok()?, store.uuid(slot).ok()?])
}

fn area_of(class: ClassId) -> Area {
    match class {
        c if c == archforge_core::SKILL => Area::Skill,
        c if c.metamodel() == archforge_diagram::INDEX && c != archforge_diagram::DEFAULT_DIAGRAM_BINDING => Area::Diagram,
        _ => Area::Model,
    }
}

pub fn element_sides(
    notations: &Notations,
    before: &Rows,
    after: &Rows,
    id: Uuid,
    repair: impl Fn(&mut Store),
) -> Result<Option<ElementSides>, ClassifyError> {
    let (tables, junctions) = notations.storage();
    let (old, old_rows) = repaired(notations, "before", before, &tables, &junctions, &repair)?;
    let (new, new_rows) = repaired(notations, "after", after, &tables, &junctions, &repair)?;
    let (card_before, was) = read_side("before", &old, id)?.unzip();
    let (card_after, is) = read_side("after", &new, id)?.unzip();
    if card_before.is_none() && card_after.is_none() {
        return Ok(None);
    }
    let on_both = card_before.is_some() && card_after.is_some();
    let ((was, mut before_lists), (is, mut after_lists)) = (was.unwrap_or_default(), is.unwrap_or_default());
    if on_both {
        let mut changed: BTreeSet<Uuid> =
            kinds_between((&old, &old_rows), (&new, &new_rows), &tables, &junctions)?.into_keys().map(|(id, _)| id).collect();
        let holder = |store: &Store, id: Uuid| store.container(store.by_uuid(id)?).ok()?.and_then(|(up, _)| store.uuid(up).ok());
        let up = |store: &Store, id: Uuid| [holder(store, id), link_with(store, id)];
        let held: Vec<Uuid> = changed.iter().flat_map(|id| [up(&old, *id), up(&new, *id)]).flatten().flatten().collect();
        changed.extend(held);
        marked(&mut before_lists, &after_lists, ChangeKind::Removed, &changed);
        marked(&mut after_lists, &before_lists, ChangeKind::Added, &changed);
    }
    let count = |counted: fn(ListKind) -> bool| {
        let marks = |of: &[CardList], only: Option<ChangeKind>| {
            let rows = of.iter().filter(|l| counted(l.kind)).flat_map(|l| &l.rows);
            rows.filter(|r| r.change.is_some() && (only.is_none() || r.change == only)).count()
        };
        marks(&before_lists, None) + marks(&after_lists, Some(ChangeKind::Added))
    };
    let members = |kind| matches!(kind, ListKind::Features(_) | ListKind::Members);
    let (member_changes, relationship_changes) = (count(members), count(|kind| kind == ListKind::Relationships));
    let related = related::connected_to(id, [("after", &new), ("before", &old)])?;
    let joined = |store: &Store| store.by_uuid(id).and_then(|o| joined_directly(store, o));
    let ends_moved = joined(&old).zip(joined(&new)).is_some_and(|(was, is)| was != is);
    let lists = Arc::new(CardLists { before: before_lists, after: after_lists, related, member_changes, relationship_changes, ends_moved });
    Ok(Some(ElementSides { id, before: card_before, after: card_after, fields: aligned(&was, &is, on_both), lists }))
}

pub fn diagram_sides(
    notations: &Notations,
    before: &Rows,
    after: &Rows,
    id: Uuid,
    repair: impl Fn(&mut Store),
) -> Result<Option<DiagramSides>, ClassifyError> {
    let (tables, junctions) = notations.storage();
    let (old, old_rows) = repaired(notations, "before", before, &tables, &junctions, &repair)?;
    let (new, new_rows) = repaired(notations, "after", after, &tables, &junctions, &repair)?;
    let holder = |store: &Store| store.by_uuid(id).and_then(|o| diagram_of(store, o)).and_then(|d| store.uuid(d).ok());
    let Some(diagram) = holder(&new).or_else(|| holder(&old)) else { return Ok(None) };
    let mut changed: BTreeSet<Uuid> =
        kinds_between((&old, &old_rows), (&new, &new_rows), &tables, &junctions)?.into_keys().map(|(id, _)| id).collect();
    changed.extend(boxes_retyped(&old, &new, diagram));
    let links: Vec<Uuid> = changed.iter().flat_map(|id| [&old, &new].map(|store| link_drawn_with(store, *id))).flatten().flatten().collect();
    changed.extend(links);
    let (name, path) = name_and_path(if new.by_uuid(diagram).is_some() { &new } else { &old }, diagram);
    let (marks, mut apart) = marks_of(&changed, [("before", &old), ("after", &new)], diagram)?;
    let view = notations.view();
    let side = |store: Store| store.by_uuid(diagram).map(|d| DiagramSide { grid: Grid::build_drawn(&store, &view, d), diagram: d, store });
    let (before, after) = (side(old), side(new));
    apart.itself = before.is_some() && after.is_some() && changed.contains(&diagram);
    apart.diagram = match (&before, &after) {
        (None, _) => Some(ChangeKind::Added),
        (_, None) => Some(ChangeKind::Removed),
        _ => None,
    };
    Ok(Some(DiagramSides { id: diagram, name, path, before, after, marks, apart }))
}

fn boxes_retyped(old: &Store, new: &Store, diagram: Uuid) -> Vec<Uuid> {
    let Some((shown, hidden)) = slots_retyped(old, new, Some(diagram)).remove(&diagram) else { return Vec::new() };
    let Some(d) = new.by_uuid(diagram) else { return Vec::new() };
    let objects: BTreeSet<Obj> = shown.into_iter().chain(hidden).filter_map(|s| new.container(s).ok()?.map(|(o, _)| o)).collect();
    let shows = |(item, prop): &(Obj, PropId)| *prop == node::ELEMENT && diagram_of(new, *item) == Some(d);
    objects.into_iter().flat_map(|o| new.referrers(o)).filter(shows).filter_map(|(n, _)| new.uuid(n).ok()).collect()
}

struct Item {
    line: bool,
    own: bool,
    at: Option<(f64, f64)>,
    element: Option<(Uuid, bool, Option<String>)>,
    name: Option<String>,
}

fn marks_of(
    changed: &BTreeSet<Uuid>,
    stores: [(&'static str, &Store); 2],
    diagram: Uuid,
) -> Result<(BTreeMap<Uuid, ChangeKind>, Apart), ClassifyError> {
    let items = |(side, store): (&'static str, &Store)| {
        let found = store.by_uuid(diagram).map_or(Ok(BTreeMap::new()), |d| items_of(store, d, changed));
        found.map_err(|e| ClassifyError::Unreadable { side, why: e.to_string() })
    };
    let [was, is] = stores.map(items);
    let (was, is) = (was?, is?);
    let (mut marks, mut layout, mut model) = (BTreeMap::new(), Vec::new(), BTreeMap::new());
    for (id, item) in is.iter().chain(&was) {
        if marks.contains_key(id) {
            continue;
        }
        let (then, now) = (was.get(id), is.get(id));
        let (placing, kind) = match (then, now) {
            (None, _) => (Some(Placing::Placed), ChangeKind::Added),
            (_, None) => (Some(Placing::TakenOff), ChangeKind::Removed),
            (Some(a), Some(b)) if a.at != b.at => (Some(Placing::Moved), ChangeKind::Changed),
            (Some(a), Some(b)) => ((a.own || b.own).then_some(Placing::Changed), ChangeKind::Changed),
        };
        let shown: Vec<_> = [now, then].into_iter().flatten().filter_map(|i| i.element.as_ref()).filter(|e| e.1).collect();
        if placing.is_none() && shown.is_empty() {
            continue;
        }
        marks.insert(*id, kind);
        layout.extend(placing.map(|kind| Placed { id: *id, kind, name: item.name.clone(), line: item.line }));
        for (e, _, name) in shown {
            let kind = match stores.map(|(_, s)| s.by_uuid(*e).is_some()) {
                [false, _] => ChangeKind::Added,
                [_, false] => ChangeKind::Removed,
                _ => ChangeKind::Changed,
            };
            model.entry(*e).or_insert_with(|| Placed { id: *e, kind, name: name.clone(), line: false });
        }
    }
    let mut model: Vec<_> = model.into_values().collect();
    model.sort_by(|a, b| a.name.cmp(&b.name));
    layout.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((marks, Apart { model, layout, itself: false, diagram: None }))
}

fn items_of(store: &Store, diagram: Obj, changed: &BTreeSet<Uuid>) -> Result<BTreeMap<Uuid, Item>, Invalid> {
    let refs = |list| Ok::<_, Invalid>(store.list(diagram, list)?.iter().filter_map(Value::as_ref).collect::<Vec<Obj>>());
    let boxes = refs(diagram::NODE)?.into_iter().flat_map(|top| node_tree(store, top)).map(|n| (n, false));
    let mut found = BTreeMap::new();
    for (item, line) in boxes.chain(refs(diagram::EDGE)?.into_iter().map(|e| (e, true))) {
        let shows = store.get(item, if line { edge::ELEMENT } else { node::ELEMENT })?;
        let element = match shows.as_ref().filter(|e| store.is_alive(*e)) {
            Some(e) => {
                let of = link_of(store, e).unwrap_or(e);
                Some((store.uuid(of)?, draws_a_change(store, e, changed, MAX_NESTING)?, shown_name(store, of)))
            }
            None => None,
        };
        let at = (!line).then(|| bounds_of(store, item)).map(|b| (b.x, b.y));
        let own = draws_a_change(store, item, changed, MAX_NESTING)?;
        found.insert(store.uuid(item)?, Item { line, own, at, element, name: shown_name(store, item) });
    }
    Ok(found)
}

fn draws_a_change(store: &Store, obj: Obj, changed: &BTreeSet<Uuid>, depth: usize) -> Result<bool, Invalid> {
    if changed.contains(&store.uuid(obj)?) {
        return Ok(true);
    }
    if depth > 0 {
        for part in store.owned_elements(obj)? {
            let class = store.class_of(part)?;
            if ([POINT, LABEL, STYLE].contains(&class) || is_feature(class)) && draws_a_change(store, part, changed, depth - 1)? {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn is_feature(class: ClassId) -> bool {
    class == archforge_uml::PARAMETER || kind_of(class) != ListKind::Members
}

pub fn on_a_card(prop: &Property) -> bool {
    prop.is_stored() && !prop.is_many() && matches!(prop.ty, TypeRef::Data(_)) && !prop.is_id && !prop.is_name
}

fn read_side(side: &'static str, store: &Store, id: Uuid) -> Result<Option<(ElementCard, (Vec<(PropId, Value)>, Vec<CardList>))>, ClassifyError> {
    let unreadable = |e: Invalid| ClassifyError::Unreadable { side, why: e.to_string() };
    let Some(obj) = store.by_uuid(id) else { return Ok(None) };
    let class = store.class_of(obj).map_err(unreadable)?;
    let universe = store.universe();
    let info = universe.info(class).ok_or_else(|| unreadable(Invalid::Internal(format!("there is no class {}", class.0))))?;
    let mut values = Vec::new();
    for prop in info.stored.iter().filter(|p| universe.prop(**p).is_some_and(on_a_card)) {
        values.push((*prop, store.get(obj, *prop).map_err(unreadable)?));
    }
    let (name, own) = resolved_name(store, obj).map_or((None, None), |(name, own)| (Some(name), own));
    let worded_by = worded_by(store, obj, class);
    Ok(Some((ElementCard { class, name, own, worded_by }, (values, lists_of(store, obj).map_err(unreadable)?))))
}

fn marked(side: &mut [CardList], other: &[CardList], gone: ChangeKind, changed: &BTreeSet<Uuid>) {
    let key = |kind: ListKind, row: &ListRow| {
        let text = (kind == ListKind::Features(archforge_er::ENUM_TYPE)).then(|| row.name.clone());
        (kind, if kind == ListKind::Ownership { None } else { Some(row.id) }, text)
    };
    let differ = |kind: ListKind, a: &ListRow, b: &ListRow| match (&a.name, &b.name) {
        _ if kind == ListKind::Ownership => a.id != b.id,
        _ if kind == ListKind::Relationships => {
            let far = |r: &ListRow| r.to.as_ref().map(|(id, _)| *id);
            changed.contains(&a.id) || (&a.name, &a.note, far(a)) != (&b.name, &b.note, far(b))
        }
        (Named::Made(_), Named::Made(_)) => changed.contains(&a.id),
        _ => (a.id, a.class, &a.name) != (b.id, b.class, &b.name),
    };
    let held: HashMap<_, _> = other.iter().flat_map(|l| l.rows.iter().map(move |r| (key(l.kind, r), r))).collect();
    for list in side {
        for row in &mut list.rows {
            row.change = match held.get(&key(list.kind, row)) {
                None => Some(gone),
                Some(theirs) if differ(list.kind, theirs, row) => Some(ChangeKind::Changed),
                Some(_) => None,
            };
        }
    }
}

fn lists_of(store: &Store, obj: Obj) -> Result<Vec<CardList>, Invalid> {
    let mut lists: BTreeMap<ListKind, Vec<ListRow>> = BTreeMap::new();
    let mut joined = BTreeSet::new();
    let owned = store.owned_elements(obj)?.into_iter().map(|m| (m, true));
    let signature = reference(store, obj, archforge_uml::classifier::OWNED_TEMPLATE_SIGNATURE);
    let referrers = [Some(obj), signature].into_iter().flatten().flat_map(|o| store.referrers(o)).map(|(by, _)| (by, false));
    for (item, own) in owned.chain(referrers) {
        let rel = relationship_of(store, item)?;
        let class = store.class_of(rel)?;
        match far_end(store, rel, class, obj) {
            Some(far) if joined.insert(rel) => lists.entry(ListKind::Relationships).or_default().push(relationship_row(store, rel, class, far)),
            Some(_) => {}
            None if own => {
                let class = store.class_of(item)?;
                lists.entry(kind_of(class)).or_default().push(ListRow { name: member_name(store, item, class), ..plain_row(store, item, class) });
            }
            None => {}
        }
    }
    if store.class_of(obj)? == archforge_er::ENUM_TYPE {
        let literal = |text: String| ListRow { name: Named::Said(text), ..plain_row(store, obj, archforge_er::ENUM_TYPE) };
        lists
            .entry(ListKind::Features(archforge_er::ENUM_TYPE))
            .or_default()
            .extend(archforge_er::rules::literals_of(store, obj).into_iter().map(literal));
    }
    lists.entry(ListKind::Ownership).or_default().push(owner_row(store, obj));
    let mut lists: Vec<CardList> = lists.into_iter().map(|(kind, rows)| CardList { kind, rows }).collect();
    lists.sort_by_key(|list| place(list.kind));
    Ok(lists)
}

const FEATURES: [ClassId; 5] =
    [archforge_uml::PROPERTY, archforge_er::ATTRIBUTE, archforge_uml::OPERATION, archforge_uml::ENUMERATION_LITERAL, archforge_er::ENUM_TYPE];

fn place(kind: ListKind) -> usize {
    match kind {
        ListKind::Features(class) => FEATURES.iter().position(|c| *c == class).unwrap_or(FEATURES.len()),
        ListKind::Members => FEATURES.len(),
        ListKind::Relationships => FEATURES.len() + 1,
        ListKind::Ownership => FEATURES.len() + 2,
    }
}

fn plain_row(store: &Store, obj: Obj, class: ClassId) -> ListRow {
    let id = store.uuid(obj).unwrap_or(Uuid([0; 16]));
    let worded_by = worded_by(store, obj, class);
    ListRow { id, class, name: named(store, obj), to: None, note: String::new(), change: None, worded_by, incoming: false }
}

fn worded_by(store: &Store, obj: Obj, class: ClassId) -> Option<(PropId, u32)> {
    let prop = (class == archforge_uml::PACKAGE_IMPORT).then_some(archforge_uml::package_import::VISIBILITY)?;
    match store.get(obj, prop).ok()? {
        Value::Enum(literal) => Some((prop, literal)),
        _ => None,
    }
}

fn relationship_of(store: &Store, item: Obj) -> Result<Obj, Invalid> {
    let end = store.class_of(item)? == archforge_uml::PROPERTY;
    Ok(if end { reference(store, item, archforge_uml::property::ASSOCIATION).unwrap_or(item) } else { item })
}

fn reference(store: &Store, obj: Obj, prop: PropId) -> Option<Obj> {
    store.get(obj, prop).ok()?.as_ref()
}

struct Far {
    element: Option<Obj>,
    end: Option<Obj>,
    incoming: bool,
}

fn far_end(store: &Store, rel: Obj, class: ClassId, obj: Obj) -> Option<Far> {
    let (ends, parts) = joined(store, rel, class)?;
    let far = 1 - ends.iter().position(|end| *end == Some(obj))?;
    Some(Far { element: ends[far], end: parts[far], incoming: far == 0 })
}

fn joined_directly(store: &Store, rel: Obj) -> Option<[Option<Uuid>; 2]> {
    let (ends, parts) = joined(store, rel, store.class_of(rel).ok()?)?;
    (parts == [None; 2]).then(|| ends.map(|end| store.uuid(end?).ok()))
}

fn joined(store: &Store, rel: Obj, class: ClassId) -> Option<([Option<Obj>; 2], [Option<Obj>; 2])> {
    use archforge_er::{generalization, relationship};
    use archforge_uml as uml;
    let at = |prop| reference(store, rel, prop);
    Some(match class {
        c if c == archforge_er::RELATIONSHIP => ([at(relationship::FROM), at(relationship::TO)], [None; 2]),
        c if c == archforge_er::GENERALIZATION => ([at(generalization::SUBTYPE), at(generalization::SUPERTYPE)], [None; 2]),
        c if uml::is_association(c) => {
            let parts = uml::figures::member_ends(store, rel)?;
            (parts.map(|end| reference(store, end, uml::typed_element::TYPE)), parts.map(Some))
        }
        c if uml::is_relationship(c) || uml::PACKAGE_RELATIONSHIPS.contains(&c) || [uml::EXTENSION, uml::INCLUDE].contains(&c) => {
            (uml::figures::ends(store, rel).map_or([None; 2], |(a, b)| [Some(a), Some(b)]), [None; 2])
        }
        _ => return None,
    })
}

fn relationship_row(store: &Store, rel: Obj, class: ClassId, Far { element, end, incoming }: Far) -> ListRow {
    let role = end.map(|e| archforge_uml::figures::end_role(store, e)).filter(|r| !r.is_empty());
    let reach = end.map(|e| archforge_uml::figures::multiplicity(store, e)).filter(|m| !m.is_empty());
    let to = element.map_or((None, Named::Unavailable), |o| (store.uuid(o).ok(), named(store, o)));
    let name = Named::Said(role.unwrap_or_else(|| archforge_core::name_of(store, rel)));
    ListRow { name, to: Some(to), note: reach.map_or_else(String::new, |m| format!(" [{m}]")), incoming, ..plain_row(store, rel, class) }
}

fn named(store: &Store, obj: Obj) -> Named {
    match resolved_name(store, obj) {
        Some((words, own)) if own.as_ref() == Some(&words) => Named::Said(words),
        Some((words, _)) => Named::Made(words),
        None => Named::Unnamed,
    }
}

fn owner_row(store: &Store, obj: Obj) -> ListRow {
    let class = store.class_of(obj).unwrap_or(archforge_core::ELEMENT);
    match store.container(obj) {
        Ok(Some((up, _))) if store.is_alive(up) => plain_row(store, up, store.class_of(up).unwrap_or(class)),
        Ok(None) => ListRow { name: Named::Nothing, ..plain_row(store, obj, class) },
        _ => ListRow { name: Named::Unavailable, ..plain_row(store, obj, class) },
    }
}

fn kind_of(class: ClassId) -> ListKind {
    if class != archforge_er::ENUM_TYPE && FEATURES.contains(&class) { ListKind::Features(class) } else { ListKind::Members }
}

fn member_name(store: &Store, m: Obj, class: ClassId) -> Named {
    match class {
        c if c == archforge_uml::PROPERTY || c == archforge_uml::OPERATION => Named::Said(archforge_uml::figures::member_text(store, m)),
        c if c == archforge_er::ATTRIBUTE => {
            let (name, ty) = (archforge_core::name_of(store, m), archforge_er::rules::type_display(store, m));
            Named::Said(if ty.is_empty() { name } else { format!("{name} : {ty}") })
        }
        _ => named(store, m),
    }
}

fn aligned(was: &[(PropId, Value)], is: &[(PropId, Value)], on_both: bool) -> Vec<CardField> {
    let value = |side: &[(PropId, Value)], prop: PropId| side.iter().find(|(p, _)| *p == prop).map(|(_, v)| v.clone());
    let only_after = is.iter().map(|(p, _)| *p).filter(|p| value(was, *p).is_none());
    let props = was.iter().map(|(p, _)| *p).chain(only_after);
    let field = |prop| {
        let (before, after) = (value(was, prop), value(is, prop));
        CardField { prop, changed: on_both && before != after, before, after }
    };
    props.map(field).collect()
}

fn repaired(
    notations: &Notations,
    side: &'static str,
    rows: &Rows,
    tables: &[Table],
    junctions: &[Junction],
    repair: &impl Fn(&mut Store),
) -> Result<(Store, Rows), ClassifyError> {
    let unreadable = |why: String| ClassifyError::Unreadable { side, why };
    let mut next = 0u128;
    let ids = Box::new(move || {
        next += 1;
        Uuid(next.to_be_bytes())
    });
    let rows = mended(rows, tables, junctions, crate::MARKS);
    let mut restored =
        restore_into_empty(notations.store(ids).map_err(unreadable)?, &rows, tables, junctions).map_err(|e| unreadable(e.to_string()))?;
    repair(&mut restored);
    let rows = snapshot(&restored, tables, junctions).map_err(|e| unreadable(e.to_string()))?;
    Ok((restored, rows))
}

pub fn shown_name(store: &Store, obj: Obj) -> Option<String> {
    resolved_name(store, obj).map(|(name, _)| name)
}

fn resolved_name(store: &Store, obj: Obj) -> Option<(String, Option<String>)> {
    let called = |o: Obj| {
        if let Some(link) = labels::link(store, o) {
            return Some((link, None));
        }
        let own = Some(archforge_core::name_of(store, o)).filter(|name| !name.is_empty());
        let words = labels::header(store, o).or_else(|| own.clone()).or_else(|| labels::unnamed(store, o))?;
        Some((words, own))
    };
    called(obj).or_else(|| {
        let shown = [archforge_diagram::node::ELEMENT, archforge_diagram::edge::ELEMENT].iter().find_map(|p| store.get(obj, *p).ok()?.as_ref())?;
        archforge_uml::slot_paths::path_text(store, shown).map(|words| (words, None)).or_else(|| called(shown))
    })
}

fn name_and_path(store: &Store, id: Uuid) -> (Option<String>, Vec<String>) {
    let Some(obj) = store.by_uuid(id) else { return (None, Vec::new()) };
    let mut path = Vec::new();
    let mut at = obj;
    for _ in 0..MAX_NESTING {
        let Ok(Some((up, _))) = store.container(at) else { break };
        path.extend(shown_name(store, up));
        at = up;
    }
    path.reverse();
    (shown_name(store, obj), path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_member_read_is_not_an_empty_list() {
        let empty = crate::NOTATIONS.store(Box::new(|| Uuid([1; 16]))).unwrap();
        assert!(matches!(lists_of(&empty, Obj(0)), Err(Invalid::NoSuchObject(_) | Invalid::Dead(_))));
    }
}
