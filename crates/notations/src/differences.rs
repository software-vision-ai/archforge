//! What differs between two states of a project, classified and named for a person to follow: in
//! the model or a diagram, added, changed or removed, with the names and path of the item. Each
//! side is restored into a store of its own and repaired as an opening repairs it, so a box an
//! opening fits shows no false change. One selected element's two sides are read the same way, as
//! typed cards with their fields aligned and its members, relationships and owner listed, for a
//! view to word later; one diagram's two sides are kept as stores of their own, for a view to draw.
//! Nothing here writes to the project.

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

/// Where a difference lies, in the order a list of changes shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Area {
    Model,
    /// A diagram, its layout or its style: what presents the model.
    Diagram,
    /// A skill, its text or its triggers: guidance kept beside the model, listed on its own.
    Skill,
}

/// What happened to an item between the two states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

/// One item that differs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub id: Uuid,
    pub class: ClassId,
    pub area: Area,
    pub kind: ChangeKind,
    /// The item's name, an object's header, a link's objects and ends, or what it joins or states when it has none, or for a box or line in a
    /// diagram that of the element it shows; none when it has nothing to go by. A removed item's comes from the before side, any other's from the after side.
    pub name: Option<String>,
    /// The names of what contains the item, outermost first, from the same side as its name.
    pub path: Vec<String>,
    /// What a relationship was before it became another kind, when it is one (402-M); none for any
    /// other item.
    pub converted: Option<Converted>,
    /// The type a diagram had and has, when its type changed (AR-956); none for any other item.
    pub retyped: Option<Retyped>,
    /// The values whose type a diagram shows on one side and not the other (AR-953); none for any
    /// other item, and for a diagram that shows the same types on both.
    pub value_types: Option<ValueTypes>,
}

/// A diagram whose type changed within its kind, for a view to word as "Shop packages: type class →
/// package". A type is stored in a core tag, so the tag's own change is never listed: the diagram's
/// is ([`types`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Retyped {
    /// The key of the type it had, as its notation names it: `class`.
    pub from: &'static str,
    /// The key of the type it has.
    pub to: &'static str,
}

/// The values a diagram shows the type of and did not, and those it no longer does, for a view to
/// word as "Family: type of don.age shown". The choice is stored in a core tag, so the tag's own
/// change is never listed: the diagram's is ([`slot_types`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ValueTypes {
    /// Each value whose type it shows and did not, by its object and its feature, `don.age`, sorted.
    pub shown: Vec<String>,
    /// Each value whose type it showed and does not, the value itself still there, the same way.
    pub hidden: Vec<String>,
}

/// A relationship that became another kind between the same two ends in the same order, as a
/// comparison pairs the one removed with the one it became, for a view to word as "Dependency
/// Sales → Shared became Package import «import»". The [`Difference`] is the one it became.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    /// The relationship it was, gone on the after side.
    pub from: Uuid,
    /// The kind it was.
    pub class: ClassId,
    /// The stored literal the kind it was is worded by ([`ElementCard::worded_by`]).
    pub worded_by: Option<(PropId, u32)>,
    /// The stored literal the kind it became is worded by.
    pub now_worded_by: Option<(PropId, u32)>,
    /// What its line writes now, as its notation writes it and never translated: `«import»`,
    /// `«access»` or `«merge»`; none when it writes nothing.
    pub keyword: Option<String>,
}

/// What an element is and is called on one side of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElementCard {
    pub class: ClassId,
    /// Its name on this side, an object's header, a link's objects and ends, what it joins or states
    /// when it has none, or for a box or line that of the element it shows; none when it has nothing
    /// to go by.
    pub name: Option<String>,
    /// Its own name in `name`, as `don` in an object's `don : Person`; none when `name` is other words
    /// alone.
    pub own: Option<String>,
    /// The stored literal its kind is worded by on this side, `(property, literal)`, as its
    /// notation words it: a package import's visibility, as a private one is a package access;
    /// none for any other element.
    pub worded_by: Option<(PropId, u32)>,
}

impl ElementCard {
    /// Whether the element was renamed between `other` and this card. Words made from what it joins
    /// or states, or from its classifiers, follow those, so they differ without any renaming.
    pub fn renamed_from(&self, other: &ElementCard) -> bool {
        self.own != other.own
    }
}

/// One property of a compared element, in the same place on both cards.
#[derive(Debug, Clone, PartialEq)]
pub struct CardField {
    pub prop: PropId,
    /// The value before: none when that side has no such property, `Some(Value::Null)` when it has
    /// one left empty.
    pub before: Option<Value>,
    /// The value after, read as `before` is.
    pub after: Option<Value>,
    /// Whether the element is on both sides and this field differs between them, a property only
    /// one side's class has included. An added or removed element has nothing to differ from.
    pub changed: bool,
}

/// One element's two sides, found by its id, so a rename or move stays one element. A side is none
/// when the element is not there: added elements have no `before`, removed ones no `after`.
#[derive(Debug, Clone, PartialEq)]
pub struct ElementSides {
    pub id: Uuid,
    pub before: Option<ElementCard>,
    pub after: Option<ElementCard>,
    /// The stored, single-valued, data-typed properties of its class in the metamodel's order, id
    /// and name left out; when the classes differ, the after side's own ones follow.
    pub fields: Vec<CardField>,
    /// Each side's members, relationships and owner, shared so that a copy of the sides stays cheap however long a list is.
    pub lists: Arc<CardLists>,
}

/// One list of a side. A card holds its lists in the order a view shows them (frames V1.1 and
/// V3.3 of page 09), its own features first as its box lists them, then its other members, its
/// relationships and its owner; the order of the kinds themselves is no card's. A list of features
/// is named by the notation of their class, never here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ListKind {
    /// Its own features of one class, by that class: a class's attributes or operations, an
    /// enumeration's literals, a table's columns, or an enum type's literals, whose rows are the
    /// enum type's own as its literals are no elements.
    Features(ClassId),
    /// Its other members, of any class.
    Members,
    /// The lines that join it to another element, whoever owns them.
    Relationships,
    Ownership,
}

/// What a row names, typed so a view words it in the language shown.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Named {
    Said(String),
    /// Words made from what a link or a nameless element joins or states, or from an object's
    /// classifiers, which follow those: a rename of what it joins leaves its own row as it was.
    Made(String),
    Unnamed,
    /// There is no owner to name.
    Nothing,
    /// A reference set on this side whose element this side has no way of showing.
    Unavailable,
}

/// One row of a list on one side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListRow {
    /// The member, relationship or owner the row stands for; the element itself when no owner can be named.
    pub id: Uuid,
    pub class: ClassId,
    /// Its notation text, or its name; a relationship's role, or its own name, which is empty when it has neither.
    pub name: Named,
    /// What a relationship joins the element to: its id, none when this side can't show it, and its name; none for any other row.
    pub to: Option<(Option<Uuid>, Named)>,
    /// What a relationship's row writes after the rest, as its line does: the far end's multiplicity, ` [1..*]`; empty for any other.
    pub note: String,
    /// How it differs from the other side's row, when the element is on both.
    pub change: Option<ChangeKind>,
    /// The stored literal its kind is worded by, as a card's ([`ElementCard::worded_by`]).
    pub worded_by: Option<(PropId, u32)>,
}

/// The rows of one kind on one side, in model order, kept whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardList {
    pub kind: ListKind,
    pub rows: Vec<ListRow>,
}

/// The lists of each side. A side the element is not on has none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CardLists {
    pub before: Vec<CardList>,
    pub after: Vec<CardList>,
    /// What the element is connected to on either side, each once, the after side's first. A view
    /// keeps those the comparison lists: most of them will not differ.
    pub related: Vec<Uuid>,
    /// How many members differ, counted once when read, so a summary doesn't walk the lists each frame.
    pub member_changes: usize,
    /// How many relationships differ, counted as members are.
    pub relationship_changes: usize,
}

/// One side of a compared diagram: a store of its own, so names and places are what they were there.
pub struct DiagramSide {
    pub store: Store,
    pub diagram: Obj,
    pub grid: Grid,
}

/// One diagram's two sides, found by its id. A side is none when the diagram is not there.
pub struct DiagramSides {
    pub id: Uuid,
    /// Its name and the names of what contains it, from the after side when it is there.
    pub name: Option<String>,
    pub path: Vec<String>,
    pub before: Option<DiagramSide>,
    pub after: Option<DiagramSide>,
    /// What happened to each box and line of this diagram that differs, by its id: Added or Removed
    /// when it is on one side only, Changed when it or what it draws differs: its element, or a member listed on it.
    pub marks: BTreeMap<Uuid, ChangeKind>,
    /// The same differences kept apart: in the model the diagram draws, and in its layout.
    pub apart: Apart,
}

/// What differs on a compared diagram, kept apart (frame V3.4 of page 09): the model elements its
/// boxes and lines draw, and its own boxes, lines and details, so a view can say that the model
/// changed and the layout did not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Apart {
    /// Each element a box or line draws on either side that differs, itself or a member listed with it, sorted by name.
    pub model: Vec<Placed<ChangeKind>>,
    /// Each box and line whose own part differs, or that is on one side only, sorted by name.
    pub layout: Vec<Placed<Placing>>,
    /// Whether the diagram's own row or lists differ on both sides, such as its name or the order it draws its boxes in.
    pub itself: bool,
    /// Added when only the after side has the diagram, Removed when only the before side has it,
    /// so an empty diagram that came or went still says so; none when both sides have it.
    pub diagram: Option<ChangeKind>,
}

/// One item of [`Apart`]: its id, what happened to it, and its name from the side that has it, the after side first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<K> {
    pub id: Uuid,
    pub kind: K,
    pub name: Option<String>,
    /// Whether it is a line rather than a box; always false for a model element.
    pub line: bool,
}

/// What happened to a box or line in a diagram's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placing {
    Placed,
    /// A box whose place differs; a line's route is a change of its own.
    Moved,
    Changed,
    TakenOff,
}

/// Why two states could not be classified. There is never a partial answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassifyError {
    /// The rows of the `side` named could not be restored.
    Unreadable {
        side: &'static str,
        why: String,
    },
    Compare(CompareError),
}

impl fmt::Display for ClassifyError {
    /// The reason in English, as the store's own errors give it; a screen words it through `tr`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClassifyError::Unreadable { side, why } => write!(f, "the {side} side cannot be read: {why}"),
            ClassifyError::Compare(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ClassifyError {}

/// What happened to each item that differs between two states, each its store and its rows, by id and
/// table. An actor in another package is that actor changed ([`actor_moved`]).
fn kinds_between(
    (old, old_rows): (&Store, &Rows),
    (new, new_rows): (&Store, &Rows),
    tables: &[Table],
    junctions: &[Junction],
) -> Result<BTreeMap<(Uuid, ClassId), ChangeKind>, ClassifyError> {
    let found = compare(old_rows, new_rows, tables, junctions, MAX_COMPARED).map_err(ClassifyError::Compare)?;
    // By id and class: an item that moved to another table is removed there and added here.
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
    for (list, changes) in junctions.iter().zip(&found.lists) {
        for change in changes {
            // A value that only came or went with its own row is already listed: not an owner's change too.
            // Nor is an actor's move, listed as the actor's.
            let mut own = false;
            for value in change.added.iter().chain(&change.removed) {
                match value {
                    Cell::Id(id) if came_or_went.contains(id) => {}
                    Cell::Id(id) if actor_moved(old, new, *id, list.prop) => {
                        kinds.entry((*id, archforge_uml::ACTOR)).or_insert(ChangeKind::Changed);
                    }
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

/// Whether `id` is an actor on both sides that another package holds, in its list `held`, on the one than on
/// the other. A comparison lists its move as the actor's change (AR-1072), while a package or a classifier
/// moved is a change of the two that held and hold it. A list that only names the actor is no move.
fn actor_moved(old: &Store, new: &Store, id: Uuid, held: PropId) -> bool {
    let home = |store: &Store| {
        let actor = store.by_uuid(id).filter(|o| store.class_of(*o).ok() == Some(archforge_uml::ACTOR))?;
        store.container(actor).ok()?.filter(|(_, prop)| *prop == held).and_then(|(up, _)| store.uuid(up).ok())
    };
    home(old).zip(home(new)).is_some_and(|(was, is)| was != is)
}

/// Classifies and names what differs between `before` and `after`, two states of a project of
/// `notations`, sorted by id. `repair` is what an opening does to a store, applied to a private copy
/// of each side.
pub fn classified(notations: &Notations, before: &Rows, after: &Rows, repair: impl Fn(&mut Store)) -> Result<Vec<Difference>, ClassifyError> {
    let (tables, junctions) = notations.storage();
    let (old, old_rows) = repaired(notations, "before", before, &tables, &junctions, &repair)?;
    let (new, new_rows) = repaired(notations, "after", after, &tables, &junctions, &repair)?;
    let mut kinds = kinds_between((&old, &old_rows), (&new, &new_rows), &tables, &junctions)?;
    // A relationship that became another kind is one change, the one it became's (402-M).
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

/// Takes the tags that keep a fact about a diagram ([`archforge_diagram::marked`]) out of `kinds`, as
/// what each keeps is said as its diagram's change. One that another tool made an ordinary tag is that
/// tag added, and an ordinary one made one of these is it removed.
fn take_out_marked(old: &Store, new: &Store, kinds: &mut BTreeMap<(Uuid, ClassId), ChangeKind>) {
    // Whether the side has a tag of that id, and whether it is one of these there.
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

/// Marks each diagram on both sides whose type differs as changed in `kinds` (AR-956); gives what each
/// of those had and has. A diagram's type is read as `view` reads it: the kind's default when no
/// type tag lists it.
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

/// Marks each diagram on both sides that shows other types of values as changed in `kinds` (AR-953);
/// gives what each of those shows and hides.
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

/// The slots, as `new` has them, whose type each diagram on both sides is set to show on one of them
/// alone: those set in `new`, then those set in `old`. This compares the setting, so a card without
/// room for the row hides no change. A slot is in neither when it is gone from `new`, which is the
/// model's change, when its feature has no type on the side that is set to show it, or when its object
/// has no card on the diagram that both sides have: a card placed, taken away or placed anew is that
/// change, and one absent from both shows nothing. Given `only`, it is that diagram alone.
fn slots_retyped(old: &Store, new: &Store, only: Option<Uuid>) -> BTreeMap<Uuid, (Vec<Obj>, Vec<Obj>)> {
    let shown = |st: &Store| -> BTreeMap<Uuid, BTreeSet<Uuid>> {
        let ids = |slots: Vec<Obj>| slots.into_iter().filter_map(|s| st.uuid(s).ok()).collect();
        slot_types::by_diagram(st).into_iter().filter(|(d, _)| st.by_uuid(*d).is_some()).map(|(d, slots)| (d, ids(slots))).collect()
    };
    let (had, has) = (shown(old), shown(new));
    let none = BTreeSet::new();
    // An object's cards, each with its diagram, and the diagrams it keeps one on: looked up once an object,
    // however many of its slots and diagrams there are.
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
        // Those set on the side `on` alone.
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

/// The text `prop` of `obj` holds; empty when it holds none.
fn text_of(store: &Store, obj: Obj, prop: PropId) -> String {
    store.get(obj, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// The kinds a relationship is converted among (`uml.relationship.convert`): an ordinary
/// dependency, a package import and a package merge.
const CONVERTED: [ClassId; 3] = [archforge_uml::DEPENDENCY, archforge_uml::PACKAGE_IMPORT, archforge_uml::PACKAGE_MERGE];

/// The kind of `obj` in `store` when it is one [`CONVERTED`], with the ids of its two ends in order.
fn converted_kind(store: &Store, obj: Obj) -> Option<(ClassId, [Uuid; 2])> {
    let class = store.class_of(obj).ok().filter(|c| CONVERTED.contains(c))?;
    let (from, to) = archforge_uml::figures::ends(store, obj)?;
    Some((class, [store.uuid(from).ok()?, store.uuid(to).ok()?]))
}

/// Each relationship of `kinds` removed between `old` and `new` with the one of another kind it
/// became, `(removed, became)`, both [`CONVERTED`] and joining the same two ends in the same order:
/// one added, or one on both sides that took over its line, a comment or a reference, a survivor
/// reused in its place. Nothing in the rows says which became which, so a pair is made only when
/// neither has another to pair with.
fn conversions(old: &Store, new: &Store, kinds: &BTreeMap<(Uuid, ClassId), ChangeKind>) -> Vec<(Uuid, Uuid)> {
    let on = |store: &Store, id: Uuid| store.by_uuid(id).and_then(|o| converted_kind(store, o));
    // The added ones by their ends, so each removed one meets only those between its own.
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

/// What took over from the element `id` of `old` in `new`: what each of its referrers' same field
/// refers to there, a line's element among them, and the new owner of each comment it held.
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

/// Takes the parts of data values out of `kinds`, each data value, the value naming it, its slots and
/// their values at any depth, and marks the slot of an object or a link that holds them as changed,
/// unless it was added or removed itself ([`archforge_uml::data_values::outermost_slot`]), so an
/// address set, edited or cleared is one difference, `address = (street = "2 Elm St")` in `ann`
/// (AR-949). A part outside data values on a side it is on stays listed.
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

/// Takes the parts of links ([`link_of`]) out of `kinds` and marks each link they lie in as changed,
/// unless it was added or removed itself, so a link added, reconnected or removed is one difference
/// (AR-938). A part outside links on a side it is on, such as a slot a file moved from a link into an
/// object, stays listed.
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

/// The id of the link the item `id` of `store` is a part of ([`link_of`]).
fn link_with(store: &Store, id: Uuid) -> Option<Uuid> {
    store.uuid(link_of(store, store.by_uuid(id)?)?).ok()
}

/// The link `part` is a part of, as its slot or a value in one; none for anything else, a comment
/// the link owns among them.
fn link_of(store: &Store, part: Obj) -> Option<Obj> {
    let holder = |o: Obj, within: PropId| store.container(o).ok().flatten().filter(|(_, prop)| *prop == within).map(|(up, _)| up);
    let slot = holder(part, archforge_uml::slot::VALUE).unwrap_or(part);
    holder(slot, archforge_uml::instance_specification::SLOT).filter(|link| archforge_uml::links::is_link(store, *link))
}

/// What draws the part `id` of a link of `store` (AR-965): the link, whose line or diamond it is, and
/// its slot, whose leg it is, a value's change being both's; none for any other item.
fn link_drawn_with(store: &Store, id: Uuid) -> Option<[Uuid; 2]> {
    let part = store.by_uuid(id)?;
    let link = link_of(store, part)?;
    let (up, _) = store.container(part).ok()??;
    let slot = if up == link { part } else { up };
    Some([store.uuid(link).ok()?, store.uuid(slot).ok()?])
}

/// The area an item of `class` lies in. A package's default-diagram binding is stored with the
/// diagrams but says which diagram the package opens on, so it is the model's, read as an element
/// is and never drawn as a diagram.
fn area_of(class: ClassId) -> Area {
    match class {
        c if c == archforge_core::SKILL => Area::Skill,
        c if c.metamodel() == archforge_diagram::INDEX && c != archforge_diagram::DEFAULT_DIAGRAM_BINDING => Area::Diagram,
        _ => Area::Model,
    }
}

/// The two sides of the element `id` between `before` and `after`, two states of a project of
/// `notations`, each restored and repaired as
/// [`classified`] does it, so a card and the list read the same states. Built for one selected
/// element from rows the caller holds; `Ok(None)` when neither side has the element.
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
        // A part's row is its own, so a change there, such as a constraint's expression, is its holder's too, on whichever side holds it.
        let holder = |store: &Store, id: Uuid| store.container(store.by_uuid(id)?).ok()?.and_then(|(up, _)| store.uuid(up).ok());
        // A link's value lies two levels in, and is the link's change as in the list of changes.
        let up = |store: &Store, id: Uuid| [holder(store, id), link_with(store, id)];
        let held: Vec<Uuid> = changed.iter().flat_map(|id| [up(&old, *id), up(&new, *id)]).flatten().flatten().collect();
        changed.extend(held);
        marked(&mut before_lists, &after_lists, ChangeKind::Removed, &changed);
        marked(&mut after_lists, &before_lists, ChangeKind::Added, &changed);
    }
    // A changed row is on both sides, so it counts once, on the before side.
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
    let lists = Arc::new(CardLists { before: before_lists, after: after_lists, related, member_changes, relationship_changes });
    Ok(Some(ElementSides { id, before: card_before, after: card_after, fields: aligned(&was, &is, on_both), lists }))
}

/// The two sides of the diagram that holds the item `id`, a box or a line of it or the diagram
/// itself, in two states of a project of `notations`, each restored and repaired as [`classified`] does it. `Ok(None)` when neither side has one.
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
    let side = |store: Store| {
        store.by_uuid(diagram).map(|d| {
            // Each box where the canvas draws it, as the change view draws the side as the canvas would.
            let drawn = |n| archforge_diagram::grid::drawn_bounds(&store, &view, n);
            let (behind, role) = (|n| view.node_drawn_behind(&store, n), |e| view.line_role(&store, e));
            DiagramSide { grid: Grid::build_by(&store, d, behind, role, drawn), diagram: d, store }
        })
    };
    let (before, after) = (side(old), side(new));
    apart.itself = before.is_some() && after.is_some() && changed.contains(&diagram);
    apart.diagram = match (&before, &after) {
        (None, _) => Some(ChangeKind::Added),
        (_, None) => Some(ChangeKind::Removed),
        _ => None,
    };
    Ok(Some(DiagramSides { id: diagram, name, path, before, after, marks, apart }))
}

/// The boxes of the diagram `diagram` whose object has a value whose type it shows on one side alone
/// (AR-953): the choice is kept in a tag, and it is the box that looks different.
fn boxes_retyped(old: &Store, new: &Store, diagram: Uuid) -> Vec<Uuid> {
    let Some((shown, hidden)) = slots_retyped(old, new, Some(diagram)).remove(&diagram) else { return Vec::new() };
    let Some(d) = new.by_uuid(diagram) else { return Vec::new() };
    let objects: BTreeSet<Obj> = shown.into_iter().chain(hidden).filter_map(|s| new.container(s).ok()?.map(|(o, _)| o)).collect();
    let shows = |(item, prop): &(Obj, PropId)| *prop == node::ELEMENT && diagram_of(new, *item) == Some(d);
    objects.into_iter().flat_map(|o| new.referrers(o)).filter(shows).filter_map(|(n, _)| new.uuid(n).ok()).collect()
}

/// One box or line of a side, as [`marks_of`] weighs it.
struct Item {
    line: bool,
    /// Whether a part of its own differs: its row, a bend, a label or its style.
    own: bool,
    /// A box's place; none for a line.
    at: Option<(f64, f64)>,
    /// The element it draws, with whether that or a member listed with it differs, and its name; a
    /// leg of an n-ary link the link, with whether the end it is for differs.
    element: Option<(Uuid, bool, Option<String>)>,
    name: Option<String>,
}

/// What each box and line of the diagram `diagram` is marked with on the two `stores`, and the same
/// kept apart. One on a single side was added or removed there, whether or not its own row
/// differs, as a box can move between diagrams. One on both is Changed when something it draws
/// differs on either, as a member gone is only on the side that still has it: in the layout when
/// that is a part of its own, in the model when it is of its element.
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

/// Every box of the diagram `diagram`, nested ones too, and every line, as [`Item`]s by id.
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

/// Whether `obj` or a part drawn with it differs, within `depth` levels.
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

/// Whether `class` is listed on its owner's box.
fn is_feature(class: ClassId) -> bool {
    class == archforge_uml::PARAMETER || kind_of(class) != ListKind::Members
}

/// Whether `prop` belongs on a card: one stored data value, not the element's id or name. The
/// words a card shows are made for these same properties.
pub fn on_a_card(prop: &Property) -> bool {
    prop.is_stored() && !prop.is_many() && matches!(prop.ty, TypeRef::Data(_)) && !prop.is_id && !prop.is_name
}

/// The card, field values and lists of the element `id` in `store`; none when it is not there. A
/// value that cannot be read refuses the side, naming it.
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

/// Marks each row of `side` against the rows of `other`: `gone` when `other` has no such row,
/// Changed when it says something else, or for words made from what it joins when it or a part of it
/// is in `changed`. A relationship is Changed by its own change as well, and by what it joins only
/// when that is another element, never when that element was renamed. A row is one member or relationship by its id, an ER enum's literal by its text; a
/// card's owner is one row whatever the owner's id, so a move reads as a changed owner and a renamed owner doesn't.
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

/// The lists of `obj`: its own members, the relationships it is an end of, whoever owns them and
/// whether they refer to it or to its template signature, and
/// its owner, read once, off the interface thread, so a view only ever draws what is held. An
/// association's end the element owns is listed as its association, and a relationship it owns
/// between others stays a member.
fn lists_of(store: &Store, obj: Obj) -> Result<Vec<CardList>, Invalid> {
    let mut lists: BTreeMap<ListKind, Vec<ListRow>> = BTreeMap::new();
    let mut joined = BTreeSet::new();
    let owned = store.owned_elements(obj)?.into_iter().map(|m| (m, true));
    // A template binding refers to the template's signature, not to the template.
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

/// The classes whose members a card lists as its features, each class in a list of its own, in
/// the order a view shows those lists: attributes, columns, operations, then literals, an
/// enumeration's and an enum type's (frames V1.1 and V3.3 of page 09).
const FEATURES: [ClassId; 5] =
    [archforge_uml::PROPERTY, archforge_er::ATTRIBUTE, archforge_uml::OPERATION, archforge_uml::ENUMERATION_LITERAL, archforge_er::ENUM_TYPE];

/// Where a list of `kind` stands on a card: its features in the order of [`FEATURES`], then its
/// other members, its relationships and its owner.
fn place(kind: ListKind) -> usize {
    match kind {
        ListKind::Features(class) => FEATURES.iter().position(|c| *c == class).unwrap_or(FEATURES.len()),
        ListKind::Members => FEATURES.len(),
        ListKind::Relationships => FEATURES.len() + 1,
        ListKind::Ownership => FEATURES.len() + 2,
    }
}

/// A row for `obj` naming it, unmarked.
fn plain_row(store: &Store, obj: Obj, class: ClassId) -> ListRow {
    let id = store.uuid(obj).unwrap_or(Uuid([0; 16]));
    ListRow { id, class, name: named(store, obj), to: None, note: String::new(), change: None, worded_by: worded_by(store, obj, class) }
}

/// The stored literal the kind of `obj`, of `class`, is worded by ([`ElementCard::worded_by`]): a
/// package import's visibility (AR-593); none for any other element, or an import whose visibility
/// can't be read.
fn worded_by(store: &Store, obj: Obj, class: ClassId) -> Option<(PropId, u32)> {
    let prop = (class == archforge_uml::PACKAGE_IMPORT).then_some(archforge_uml::package_import::VISIBILITY)?;
    match store.get(obj, prop).ok()? {
        Value::Enum(literal) => Some((prop, literal)),
        _ => None,
    }
}

/// The association of `item` when it is an association's end, or `item` itself.
fn relationship_of(store: &Store, item: Obj) -> Result<Obj, Invalid> {
    let end = store.class_of(item)? == archforge_uml::PROPERTY;
    Ok(if end { reference(store, item, archforge_uml::property::ASSOCIATION).unwrap_or(item) } else { item })
}

/// The value of the single reference `prop` of `obj`, when it is set.
fn reference(store: &Store, obj: Obj, prop: PropId) -> Option<Obj> {
    store.get(obj, prop).ok()?.as_ref()
}

/// The far end of `rel`, of `class`, from `obj`, as each notation stores its two ends: the element
/// there, none when it is unset, and for an association the end itself; a package import's are
/// its two packages, so a package's card lists its imports both ways (AR-593); none when `rel` is
/// no relationship between two or `obj` is not one of its ends.
fn far_end(store: &Store, rel: Obj, class: ClassId, obj: Obj) -> Option<(Option<Obj>, Option<Obj>)> {
    use archforge_er::{generalization, relationship};
    use archforge_uml as uml;
    let at = |prop| reference(store, rel, prop);
    let (ends, parts) = match class {
        c if c == archforge_er::RELATIONSHIP => ([at(relationship::FROM), at(relationship::TO)], [None; 2]),
        c if c == archforge_er::GENERALIZATION => ([at(generalization::SUBTYPE), at(generalization::SUPERTYPE)], [None; 2]),
        c if uml::is_association(c) => {
            let parts = uml::figures::member_ends(store, rel)?;
            (parts.map(|end| reference(store, end, uml::typed_element::TYPE)), parts.map(Some))
        }
        c if uml::is_relationship(c) || uml::PACKAGE_RELATIONSHIPS.contains(&c) || c == uml::EXTENSION => {
            (uml::figures::ends(store, rel).map_or([None; 2], |(a, b)| [Some(a), Some(b)]), [None; 2])
        }
        _ => return None,
    };
    let far = 1 - ends.iter().position(|end| *end == Some(obj))?;
    Some((ends[far], parts[far]))
}

/// The row of the relationship `rel`, of `class`, whose far end is `(element, end)`: the end's role
/// or the relationship's own name, what it joins to, or that this side can't show it, and the
/// end's multiplicity.
fn relationship_row(store: &Store, rel: Obj, class: ClassId, (element, end): (Option<Obj>, Option<Obj>)) -> ListRow {
    let role = end.map(|e| archforge_uml::figures::end_role(store, e)).filter(|r| !r.is_empty());
    let reach = end.map(|e| archforge_uml::figures::multiplicity(store, e)).filter(|m| !m.is_empty());
    let to = element.map_or((None, Named::Unavailable), |o| (store.uuid(o).ok(), named(store, o)));
    let name = Named::Said(role.unwrap_or_else(|| archforge_core::name_of(store, rel)));
    ListRow { name, to: Some(to), note: reach.map_or_else(String::new, |m| format!(" [{m}]")), ..plain_row(store, rel, class) }
}

/// `obj`'s name, the words made for it, or that it has none.
fn named(store: &Store, obj: Obj) -> Named {
    match resolved_name(store, obj) {
        Some((words, own)) if own.as_ref() == Some(&words) => Named::Said(words),
        Some((words, _)) => Named::Made(words),
        None => Named::Unnamed,
    }
}

/// The row of the owner of `obj`; an element with no owner says so, and one whose owner cannot be read says that.
fn owner_row(store: &Store, obj: Obj) -> ListRow {
    let class = store.class_of(obj).unwrap_or(archforge_core::ELEMENT);
    match store.container(obj) {
        Ok(Some((up, _))) if store.is_alive(up) => plain_row(store, up, store.class_of(up).unwrap_or(class)),
        Ok(None) => ListRow { name: Named::Nothing, ..plain_row(store, obj, class) },
        _ => ListRow { name: Named::Unavailable, ..plain_row(store, obj, class) },
    }
}

/// The list a member of `class` belongs to: its features of that class for an attribute, a
/// column, an operation or an enumeration literal, its other members for anything else. An enum
/// type is a feature only of itself, by its literals: one a schema holds is the schema's member.
fn kind_of(class: ClassId) -> ListKind {
    if class != archforge_er::ENUM_TYPE && FEATURES.contains(&class) { ListKind::Features(class) } else { ListKind::Members }
}

/// What a member's row writes: a feature as its element box lists it, a column with its type, anything else what [`named`] gives.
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

/// The fields of both sides lined up by property, `was`'s order first; `on_both` says whether the
/// element is on both sides, so a difference can mean a change.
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

/// `rows` restored into a store of `notations` of their own, as an opening reads them, and repaired,
/// with the rows of the repaired store.
fn repaired(
    notations: &Notations,
    side: &'static str,
    rows: &Rows,
    tables: &[Table],
    junctions: &[Junction],
    repair: &impl Fn(&mut Store),
) -> Result<(Store, Rows), ClassifyError> {
    let unreadable = |why: String| ClassifyError::Unreadable { side, why };
    // The same ids each time, so an object a repair makes is the same object on both sides.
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

/// The name of `obj`, an object's header, a link's objects and ends or the words made for it, or those of the element it shows, a slot's path its feature's and its own value's, `panes = small`; none when there are none.
pub fn shown_name(store: &Store, obj: Obj) -> Option<String> {
    resolved_name(store, obj).map(|(name, _)| name)
}

/// What [`shown_name`] finds, with the element's own name, none when that is empty: the words are
/// made, rather than a name, when they are not exactly that.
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

/// The name of the item `id` and the names of what contains it, outermost first.
fn name_and_path(store: &Store, id: Uuid) -> (Option<String>, Vec<String>) {
    let Some(obj) = store.by_uuid(id) else { return (None, Vec::new()) };
    let mut path = Vec::new();
    let mut at = obj;
    // Restoring refused anything nested deeper, so this always reaches the top.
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

    /// A member read that fails is an error, never an empty list that would read as no members.
    #[test]
    fn a_failed_member_read_is_not_an_empty_list() {
        let empty = crate::NOTATIONS.store(Box::new(|| Uuid([1; 16]))).unwrap();
        assert!(matches!(lists_of(&empty, Obj(0)), Err(Invalid::NoSuchObject(_) | Invalid::Dead(_))));
    }
}
