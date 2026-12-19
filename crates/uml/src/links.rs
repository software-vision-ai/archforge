//! Links (AR-964): a link is UML's InstanceSpecification classified by an association (UML 2.5.1
//! §9.8.3, §9.9.9), with one Slot per member end, each holding an InstanceValue (§9.9.10) that
//! names the object at that end. A package holds a link as it holds an object, in its
//! `packagedElement` (§9.9.9: an InstanceSpecification is a PackageableElement), the package of
//! the object at its first end unless another is given. No command names a link, so it is
//! anonymous, and a name a file gives it is told apart as an object's is ([`crate::names`]).
//!
//! An object, a link and a stereotype application are three kinds apart, each told by where it
//! sits and what classifies it, never by a mark kept beside it: a link is an InstanceSpecification
//! a package holds that an association or an association class classifies ([`is_link`]), an object
//! one that no association classifies, by the Association metaclass itself
//! ([`crate::objects::is_object`]), and an application sits at the Model's top level, or nowhere
//! ([`crate::applications::is_application`]). An association class's instance is both a link and an
//! object, a link object (AR-946, UML 2.5.1 §11.5.3.2): one element, its slots for the ends naming
//! the objects it joins and its slots for the class's attributes holding its values
//! ([`is_link_object`]).
//!
//! The object at each end is an instance of the end's type (`crate::objects::instance_of`): of
//! the type itself, of a classifier that specializes it, at any depth, or substitutes for it, or, for
//! an interface, of a class that realizes it. One object may sit at several ends, a link from an object
//! to itself. A qualified end links as any end does: a link holds no qualifier value, as UML gives it
//! no place (D6). An object never holds a slot for an association's end: the link holds it. Only how
//! many objects a link has, and of what, is checked here; how many links an object has at an end, which
//! its multiplicity counts, refuses nothing and is a finding ([`crate::object_findings`]).
//!
//! On a UML structure diagram a binary link is an edge of the link, and a link of three ends or
//! more ([`is_nary`]) a diamond, a node of the link, with an edge of each of its slots to the object
//! there ([`leg_of`]), as an n-ary association's diamond has an edge of each end (AR-965). What some
//! objects may be joined by is worked out of the associations' ends ([`offers`]).
//!
//! The commands add a link, move one of its ends onto another object, and list links by package
//! or by object (`uml.link.add`, `uml.link.reconnect`, `uml.link.list`). `element.remove` removes a
//! link with its slots and their values, and an object with the links at it
//! ([`crate::commands::remove_elements`]); an association a link stays classified by stays, as a
//! classifier of an object does, and so does an end a link has an object at
//! ([`crate::objects::removal_refusal`]).

use std::collections::BTreeSet;

use archforge_diagram::{ProjectView, drawable, end_node};
use archforge_engine::{CommandError, CommandSpec, Ctx, EndMend, EndMisfit, Facts, Params, Reason, SlotRule, expected_revision_if_given};
use archforge_mof::{Invalid, Obj, PropId, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, has_packages, id_of, name_of, refuse, short, text, uuid_of, what, with_article};
use crate::reads::Reads;
use crate::{
    ASSOCIATION, INSTANCE_SPECIFICATION, INSTANCE_VALUE, PACKAGE, SLOT, instance_specification, instance_value, package, slot, typed_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// Why a command that changes a link is not available.
pub const NO_LINKS: &str = "There is no link yet.";

/// Whether `o` is an InstanceSpecification, by its metaclass itself, that a package holds: an
/// object or a link.
pub(crate) fn packaged<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).ok() == Some(INSTANCE_SPECIFICATION)
        && store.container(o).ok().flatten().is_some_and(|(_, prop)| prop == package::PACKAGED_ELEMENT)
}

/// Whether an association, by its metaclass itself, classifies `o`.
pub(crate) fn by_association<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store
        .walk(o, instance_specification::CLASSIFIER)
        .filter_map(|v| v.as_ref())
        .any(|c| store.is_alive(c) && store.class_of(c).ok() == Some(ASSOCIATION))
}

/// Whether `o` is a link: an InstanceSpecification, by its metaclass itself, that a package holds
/// and an association or an association class classifies.
pub fn is_link<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    packaged(store, o) && association_of(store, o).is_some()
}

/// Whether `o` is a link object (AR-946): a link of an association class, which no association
/// classifies, so it is an object too ([`crate::objects::is_object`]).
pub fn is_link_object<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    crate::objects::is_object(store, o) && association_of(store, o).is_some()
}

/// The association or the association class that classifies the link `l`, the first when a file
/// gives it several, an association before any association class, so a link that an association
/// classifies stays its link.
pub fn association_of<S: Reads + ?Sized>(store: &S, l: Obj) -> Option<Obj> {
    let mut class_of_link = None;
    for c in store.walk(l, instance_specification::CLASSIFIER).filter_map(|v| v.as_ref()).filter(|c| store.is_alive(*c)) {
        match store.class_of(c) {
            Ok(ASSOCIATION) => return Some(c),
            Ok(class) if crate::is_association(class) && class_of_link.is_none() => class_of_link = Some(c),
            _ => {}
        }
    }
    class_of_link
}

/// Whether `feature` is an end of the association of the link `l`, a link object's among them: the
/// feature of a slot that names the object at that end.
pub fn is_end_of<S: Reads + ?Sized>(store: &S, l: Obj, feature: Obj) -> bool {
    is_link(store, l) && association_of(store, l).is_some_and(|a| crate::nary::ends(store, a).contains(&feature))
}

/// The links `package` holds, in its order, link objects among them.
pub fn links(store: &Store, package: Obj) -> Vec<Obj> {
    crate::commands::members(store, package, package::PACKAGED_ELEMENT, INSTANCE_SPECIFICATION)
        .into_iter()
        .filter(|l| association_of(store, *l).is_some())
        .collect()
}

/// Whether `l` is an n-ary link, one of an n-ary association ([`crate::nary::is_nary`]): a diagram
/// draws it as a diamond with a leg per end, where a binary link is a line (AR-965).
pub fn is_nary<S: Reads + ?Sized>(store: &S, l: Obj) -> bool {
    is_link(store, l) && association_of(store, l).is_some_and(|a| crate::nary::is_nary(store, a))
}

/// What an n-ary link's slot is drawn for, as a leg: its link, the association the link is of, and
/// the end of it the slot is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leg {
    pub link: Obj,
    pub association: Obj,
    pub end: Obj,
}

/// The leg the slot `s` draws (AR-965), by what it is alone: a slot of an n-ary link whose defining
/// feature is one of its association's ends, whatever it holds, so that a leg whose slot a merge
/// emptied, gave a second value or doubled is still its link's, selected, drawn and moved by its
/// handle as one. What it holds is read only where a new leg is drawn ([`line_ends`]). None for any
/// other element, an object's slot and a binary link's among them.
pub fn leg_of<S: Reads + ?Sized>(store: &S, s: Obj) -> Option<Leg> {
    if store.class_of(s).ok() != Some(SLOT) {
        return None;
    }
    let (link, _) = store.container(s).ok().flatten().filter(|(l, prop)| *prop == instance_specification::SLOT && is_nary(store, *l))?;
    let association = association_of(store, link)?;
    let end = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref().filter(|e| crate::nary::ends(store, association).contains(e))?;
    Some(Leg { link, association, end })
}

/// The slots of the link `l` for its end `end`, in its order, whatever they hold: none, one, or the
/// several a file may give ([`EndShape::Slots`]).
pub fn slots_of_end<S: Reads + ?Sized>(store: &S, l: Obj, end: Obj) -> Vec<Obj> {
    let of_end = |s: &Obj| store.is_alive(*s) && store.get(*s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()) == Some(end);
    store.walk(l, instance_specification::SLOT).filter_map(|v| v.as_ref()).filter(of_end).collect()
}

/// What the line of `element` joins on a diagram, where a new one may be drawn (AR-965): a binary
/// link's the objects at its two ends, in its association's order; an n-ary link's slot's its leg,
/// from the link, whose node is the diamond, to the object there, only where the slot is its end's
/// one slot naming one object ([`end_held`]). None where a file left an end without one object.
pub fn line_ends(store: &Store, element: Obj) -> Option<(Obj, Obj)> {
    if let Some(leg) = leg_of(store, element) {
        let held = end_held(store, leg.link, leg.end).ok().filter(|held| held.slot == element)?;
        return Some((leg.link, held.object));
    }
    let a = association_of(store, element).filter(|_| is_link(store, element))?;
    match ends_of(store, element, a).as_slice() {
        [(_, Some(from)), (_, Some(to))] => Some((*from, *to)),
        _ => None,
    }
}

/// The slots of the link `l`, one for each of its association's ends, in their order, whatever it
/// holds, none where the end has no slot or several ([`slots_of_end`]). A new leg is drawn only for
/// one naming one object ([`line_ends`]).
pub fn end_slots(store: &Store, l: Obj) -> Vec<Option<Obj>> {
    let ends = association_of(store, l).map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    ends.into_iter().map(|e| if let [s] = slots_of_end(store, l, e).as_slice() { Some(*s) } else { None }).collect()
}

/// What the end of a link holds where it holds other than UML gives it, one slot of one InstanceValue
/// naming an object: a shape a file or a merge leaves, which the finding `link.end.shape` reports
/// ([`crate::object_findings::LINK_SHAPE`]) and a command refuses to act on until it is set whole, as
/// [`SlotRule::EndShape`]; or no slot, an end not given yet, as an object of an association class has
/// before its ends are set, which no finding reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndShape {
    /// No slot for the end.
    NoSlot,
    /// So many slots for the end, two or more.
    Slots(usize),
    /// One slot, holding so many values: none, or two or more, a null beside an object among them.
    Values(usize),
    /// One slot of one value that names no object: a null, a literal, an expression, an instance that
    /// is no object, as a plain link a file names, or an object no longer there.
    NoObject,
}

/// An end of a link as UML gives it: its one slot, the slot's one value and the object that names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndHeld {
    pub slot: Obj,
    pub value: Obj,
    pub object: Obj,
}

/// The end `end` of the link `l` as it holds it, or the shape it has instead. The one read of a
/// link's end: what its line joins, its row, its card's rows, the commands that move it and the
/// findings all go through it, so none reads a shape the others do not.
pub fn end_held<S: Reads + ?Sized>(store: &S, l: Obj, end: Obj) -> Result<EndHeld, EndShape> {
    let slot = match slots_of_end(store, l, end).as_slice() {
        [] => return Err(EndShape::NoSlot),
        [s] => *s,
        several => return Err(EndShape::Slots(several.len())),
    };
    let values: Vec<Obj> = store.walk(slot, slot::VALUE).filter_map(|v| v.as_ref()).collect();
    let [value] = values.as_slice() else { return Err(EndShape::Values(values.len())) };
    let named = (store.class_of(*value).ok() == Some(INSTANCE_VALUE)).then(|| store.get(*value, instance_value::INSTANCE).ok()?.as_ref());
    let object = named.flatten().filter(|o| store.is_alive(*o) && crate::objects::is_object(store, *o)).ok_or(EndShape::NoObject)?;
    Ok(EndHeld { slot, value: *value, object })
}

/// The object at the end `end` of the link `l`, or the shape the end has instead ([`end_held`]).
pub fn end_object(store: &Store, l: Obj, end: Obj) -> Result<Obj, EndShape> {
    end_held(store, l, end).map(|held| held.object)
}

/// What the card at `side` of the line `e` shows, `edge::SOURCE` or `edge::TARGET`, where the line is
/// [`drawable`], the one test of whether a line is drawn, which the search shares: none for a line
/// that is not, or for a card of nothing, as a note. A link object's card leaves an end's row to its
/// line only where every line of it there shows that end's object here (`crate::figures`), and a
/// line that is not drawable is `link.end.line` at the side without a card ([`stale_lines`]), kept by
/// an edit of the other end ([`reconnect`]).
pub(crate) fn drawn_showing(store: &Store, e: Obj, side: PropId) -> Option<Obj> {
    let (source, target) = drawable(store, e)?;
    shown_by(store, if side == archforge_diagram::edge::SOURCE { source } else { target })
}

/// What the card `node` shows, none for a note. Its inverse, the cards of an element on a diagram,
/// is `archforge_diagram::commands::nodes_showing`, which mending a line reads.
fn shown_by(store: &Store, node: Obj) -> Option<Obj> {
    store.get(node, archforge_diagram::node::ELEMENT).ok()?.as_ref()
}

/// A line of a link that ends at the card of another object than its end holds, or at no card of its
/// diagram ([`stale_lines`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaleLine {
    /// The line, a binary link's or an n-ary link's leg.
    pub line: Obj,
    /// The end whose side of the line is elsewhere.
    pub end: Obj,
    /// That side of the line, `edge::SOURCE` or `edge::TARGET`.
    pub side: PropId,
    /// The card at that side, none where the line has no card of its diagram there, so that it cannot
    /// be drawn ([`drawable`]).
    pub card: Option<Obj>,
    /// What the card at that side shows, none for a card of nothing or for no card.
    pub shows: Option<Obj>,
}

/// The lines of the link `l`, on every diagram, that end at a card of another object than its end
/// holds: a binary link's line at the side of either end, its first at the source and its second at
/// the target as `diagram.connect` draws them, and an n-ary link's leg at its card, as a merge may
/// leave them; and an n-ary link's leg that starts at another card than `l`'s own diamond, the
/// element its source shows then other than `l`. At an end not given yet, which has no slot, any
/// card the line is drawn to is another's, a note's included. An end of another shape is the finding
/// `link.end.shape`'s ([`end_held`]), not its lines', but for a side without a card of the line's
/// diagram ([`drawable`]), which is found whatever its end holds, as no line of it can be drawn. An
/// n-ary link's legs are those of its end's slots, whatever they hold ([`leg_of`]): a leg of an end of
/// another shape is found at its start alone, and at a side without a card.
pub fn stale_lines(store: &Store, l: Obj) -> Vec<StaleLine> {
    use archforge_diagram::edge;
    let Some(a) = association_of(store, l) else { return Vec::new() };
    // Each end with what it holds, the ends of another shape kept in their places, so that the second
    // end stays at the target whatever the first holds.
    let held: Vec<(Obj, Result<EndHeld, EndShape>)> = crate::nary::ends(store, a).into_iter().map(|end| (end, end_held(store, l, end))).collect();
    // What a side should show: an object, anything at an end not given yet, or what a finding of the
    // end's shape leaves alone.
    let off = |line: Obj, side, end: Obj, wants: Result<Obj, EndShape>| {
        let card = end_node(store, line, side);
        let shows = card.and_then(|c| shown_by(store, c));
        let elsewhere = match (card, wants) {
            (None, _) => true,
            (Some(_), Ok(object)) => shows != Some(object),
            // Drawn to any card at all, a note's too, which shows nothing.
            (Some(_), Err(EndShape::NoSlot)) => true,
            (Some(_), Err(_)) => false,
        };
        elsewhere.then_some(StaleLine { line, end, side, card, shows })
    };
    if is_nary(store, l) {
        // A leg is a slot's of its end, whatever the slot holds; it leaves `l`'s diamond.
        let legs = held.iter().flat_map(|(end, at)| {
            let slots = slots_of_end(store, l, *end).into_iter();
            slots.flat_map(|s| archforge_diagram::views_of(store, s).1).map(move |leg| (leg, *end, at.map(|at| at.object)))
        });
        let sides = |(leg, end, object): (Obj, Obj, Result<Obj, EndShape>)| {
            off(leg, edge::SOURCE, end, Ok(l)).into_iter().chain(off(leg, edge::TARGET, end, object))
        };
        return legs.flat_map(sides).collect();
    }
    let sides = |line: Obj| {
        let paired = held.iter().zip([edge::SOURCE, edge::TARGET]);
        paired.filter_map(move |((end, at), side)| off(line, side, *end, at.map(|at| at.object)))
    };
    archforge_diagram::views_of(store, l).1.into_iter().flat_map(sides).collect()
}

/// The refusal, under `key`, of acting on the end `end` of the link `l`, which has `shape`
/// ([`SlotRule::EndShape`]): what it holds, the finding that reports it, and how to mend it, several
/// slots taken away by `uml.slot.clear` on a link object and with the link on any other, any other
/// shape set again whole.
pub(crate) fn shape_refusal(store: &Store, key: &str, l: Obj, end: Obj, shape: EndShape) -> CommandError {
    let (link, role) = (object_said(store, l), end_name(store, end));
    let holds = match shape {
        EndShape::NoSlot => format!("{link} has no slot for its end {role}, where it has one naming one object"),
        EndShape::Slots(n) => format!("{link} has {n} slots for its end {role}, where it has one"),
        EndShape::Values(0) => format!("{link}'s slot for its end {role} holds no value, where it names one object"),
        EndShape::Values(n) => format!("{link}'s slot for its end {role} holds {n} values, where it names one object"),
        EndShape::NoObject => format!("{link}'s slot for its end {role} names no object"),
    };
    let (mend, how) = match shape {
        EndShape::Slots(_) if is_link_object(store, l) => (EndMend::Clear, "take them away with uml.slot.clear first"),
        EndShape::Slots(_) => (EndMend::Redraw, "remove the link with element.remove and add it again"),
        _ => (EndMend::Set, "set that end first with uml.link.reconnect"),
    };
    let said = format!("{holds} (link.end.shape); {how}");
    refuse(key, said).because(Reason::SlotRefused { object: link.into(), feature: role.into(), why: SlotRule::EndShape(mend) })
}

/// The ends of the link `l`, in its association's order, each with the object it holds, none where
/// it has another shape ([`end_held`]).
pub fn link_ends(store: &Store, l: Obj) -> Vec<(Obj, Option<Obj>)> {
    association_of(store, l).map(|a| ends_of(store, l, a)).unwrap_or_default()
}

/// The ends of the link `l` of the association `a`, as [`link_ends`] gives them.
fn ends_of(store: &Store, l: Obj, a: Obj) -> Vec<(Obj, Option<Obj>)> {
    crate::nary::ends(store, a).into_iter().map(|e| (e, end_object(store, l, e).ok())).collect()
}

/// The links with the object `o` at an end, each once, found from the values that name it: a
/// value in a link's slot for one of its association's ends.
fn at(store: &Store, o: Obj) -> impl Iterator<Item = Obj> + '_ {
    store.referrers(o).into_iter().filter(|(_, prop)| *prop == instance_value::INSTANCE).filter_map(move |(v, _)| {
        let (s, _) = store.container(v).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE)?;
        let (l, _) = store.container(s).ok().flatten().filter(|(_, prop)| *prop == instance_specification::SLOT)?;
        let end = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?;
        let at_end = association_of(store, l).is_some_and(|a| crate::nary::ends(store, a).contains(&end));
        (at_end && is_link(store, l)).then_some(l)
    })
}

/// The refusal, under `key`, of giving the object `o` the classifiers `to`: none while every link
/// with `o` at an end still finds it an instance of that end's type
/// ([`crate::objects::instance_of`]), so a link never holds an object its end does not take; else
/// the first misfit, typed as [`Reason::EndMisfit`].
pub(crate) fn reclassify_refusal(store: &Store, key: &str, o: Obj, to: &[Obj]) -> Option<CommandError> {
    let links: BTreeSet<Obj> = at(store, o).collect();
    let misfit = links.into_iter().flat_map(|l| link_ends(store, l)).find_map(|(end, object)| {
        let ty = crate::nary::end_type(store, end).filter(|_| object == Some(o))?;
        (!crate::objects::instance_of(store, to, ty)).then_some((end, ty))
    })?;
    let (end, ty) = misfit;
    let (object, end, ty) = (object_said(store, o), end_name(store, end), name_of(store, ty));
    let said = format!("{object} would be no instance of {ty}, which the end {end} of its link takes; reconnect or remove the link first");
    Some(refuse(key, said).because(Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: end.into(), ty: ty.into() }))))
}

/// The links with any of `objects` at an end, each once: what a removal of the objects takes
/// along (AR-964).
pub(crate) fn at_any(store: &Store, objects: impl IntoIterator<Item = Obj>) -> BTreeSet<Obj> {
    objects.into_iter().flat_map(|o| at(store, o)).collect()
}

/// The links with the object `o` at an end, each once, by package in the order Models lists them,
/// then in each package's order.
pub fn links_of(store: &Store, o: Obj) -> Vec<Obj> {
    crate::objects::in_models_order(store, &at(store, o).collect())
}

/// Every link of the model, by package in the order Models lists them, then in each package's
/// order.
pub fn all_links(store: &Store) -> Vec<Obj> {
    crate::objects::in_models_order(store, &store.alive().filter(|o| is_link(store, *o)).collect())
}

/// The link `l` as its row in Models says it (AR-968), for its Properties, the search and the
/// comparison to say alike: the objects at its ends, in its association's order, each by its name,
/// or its header when it has none, `: Person`, or `?` at an end a file left without one. A binary
/// link puts its ends' roles between its objects, in the same order, `don —father/son— jim`, the
/// slash kept when one end has no role, `don —/son— jim`; with neither role, its association's
/// name, `don —parenthood— jim`, and with no name either, the dash alone, `don — jim`. A link from
/// an object to itself names it twice, `don —father/son— don`. A link of three ends or more is its
/// association's name with its objects in parentheses, `walk(don, jim, rex)`.
pub fn row_text(store: &Store, l: Obj) -> String {
    let a = association_of(store, l);
    let ends = a.map(|a| ends_of(store, l, a)).unwrap_or_default();
    let object = |o: Option<Obj>| o.map_or_else(|| "?".to_string(), |o| object_said(store, o));
    let association = || a.map(|a| name_of(store, a)).unwrap_or_default();
    let [(from_end, from), (to_end, to)] = ends.as_slice() else {
        let objects: Vec<String> = ends.iter().map(|(_, o)| object(*o)).collect();
        return format!("{}({})", association(), objects.join(", "));
    };
    let roles = [name_of(store, *from_end), name_of(store, *to_end)];
    let between = if roles.iter().all(String::is_empty) { association() } else { roles.join("/") };
    let (from, to) = (object(*from), object(*to));
    if between.is_empty() { format!("{from} — {to}") } else { format!("{from} —{between}— {to}") }
}

/// An object as a refusal, a link's text and a value that names it say it: its name, or its header
/// when it has none, `: Person`.
pub(crate) fn object_said(store: &Store, o: Obj) -> String {
    let name = name_of(store, o);
    if name.is_empty() { crate::objects::header(store, o) } else { name }
}

/// An end as a person reads it: its role, or its type's name when it has none.
pub fn end_word(store: &Store, end: Obj) -> String {
    let role = name_of(store, end);
    if role.is_empty() { crate::nary::end_type(store, end).map(|ty| name_of(store, ty)).unwrap_or_default() } else { role }
}

/// An association as what a link is of: its name, or its ends' words when it has none, `father/son`;
/// empty when no end has a word either.
pub fn association_text(store: &Store, a: Obj) -> String {
    let name = name_of(store, a);
    if !name.is_empty() {
        return name;
    }
    let words: Vec<String> = crate::nary::ends(store, a).into_iter().map(|e| end_word(store, e)).collect();
    if words.iter().all(String::is_empty) { String::new() } else { words.join("/") }
}

/// An end as the model's text names one, a link object's card row, `uml.slot.list`, the name
/// `uml.slot.set` finds it by and a refusal alike (AR-946): its [`end_word`], its role or else its
/// type's name, numbered from 1 among its association's ends whose words read alike whatever their
/// case, `Person 1` and `Person 2` for two ends of Person with no role, which Properties writes
/// `Person, 1 of 2`; its place among the ends from 0 where it has neither, as a file may give it, which
/// is how a command gives an end.
pub fn end_name(store: &Store, end: Obj) -> String {
    let word = end_word(store, end);
    let association =
        crate::nary::association_of_end(store, end).or_else(|| store.get(end, crate::property::ASSOCIATION).ok().and_then(|v| v.as_ref()));
    let ends = association.map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    let Some(place) = ends.iter().position(|e| *e == end) else { return word };
    if word.is_empty() {
        return place.to_string();
    }
    let reads = word.to_lowercase();
    let alike: Vec<Obj> = ends.into_iter().filter(|e| end_word(store, *e).to_lowercase() == reads).collect();
    match alike.iter().position(|e| *e == end) {
        Some(n) if alike.len() > 1 => format!("{word} {}", n + 1),
        _ => word,
    }
}

fn association_refusal(store: &Store, key: &str, a: Obj) -> Option<CommandError> {
    if store.class_of(a).is_ok_and(crate::is_association) {
        return None;
    }
    let name = crate::applications::name_or_id(store, a);
    Some(
        refuse(key, format!("{name} is {}, not an association", crate::commands::a_what(store, a)))
            .because(Reason::NotA { kind: "association", name }),
    )
}

/// The refusal, under `key`, of `o` at the end `end`, none for an instance of the end's type
/// ([`crate::objects::instance_of`]), or for any object at an end with no type: an element that is
/// no object, a link among them, typed as [`Reason::NotAnObject`]; an object that is no instance,
/// typed as [`Reason::EndMisfit`].
fn end_refusal(store: &Store, key: &str, end: Obj, o: Obj) -> Option<CommandError> {
    if !crate::objects::is_object(store, o) {
        let (name, kind) = (crate::applications::name_or_id(store, o), what(store, o));
        let said = format!("{name} is {}, not an object; a link's ends are objects", with_article(kind));
        return Some(refuse(key, said).because(Reason::NotAnObject { name: name.into(), kind }));
    }
    let ty = crate::nary::end_type(store, end)?;
    if takes(store, end, &crate::objects::classifiers_of(store, o)) {
        return None;
    }
    let (object, end, ty) = (object_said(store, o), end_name(store, end), name_of(store, ty));
    let said = format!("{object} is no instance of {ty}, which the end {end} takes");
    Some(refuse(key, said).because(Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: end.into(), ty: ty.into() }))))
}

/// Whether the end `end` takes an object of `classifiers`: an instance of its type, or any when it
/// has none.
fn takes(store: &Store, end: Obj, classifiers: &[Obj]) -> bool {
    crate::nary::end_type(store, end).is_none_or(|ty| crate::objects::instance_of(store, classifiers, ty))
}

/// The objects [`reconnect`] may put at the end `end`, in the order Models lists them.
pub fn candidates(store: &Store, end: Obj) -> Vec<Obj> {
    let fits = |o: &Obj| crate::objects::is_object(store, *o) && takes(store, end, &crate::objects::classifiers_of(store, *o));
    crate::objects::in_models_order(store, &store.alive().filter(fits).collect())
}

/// A link that could join some objects: the association it would be of, and the objects in the
/// order of the association's ends, as [`add_link`] takes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub association: Obj,
    pub ends: Vec<Obj>,
}

/// The links that could join `objects`, one for each association, or association class of two ends,
/// with as many ends whose ends they fit, in Models' order (AR-965): each object at the end it is
/// given for when they fit so, else at the first end that leaves every other one a place. An object
/// given twice sits at two ends.
pub fn offers(store: &Store, objects: &[Obj]) -> Vec<Offer> {
    if objects.is_empty() || !objects.iter().all(|o| crate::objects::is_object(store, *o)) {
        return Vec::new();
    }
    let classifiers: Vec<Vec<Obj>> = objects.iter().map(|o| crate::objects::classifiers_of(store, *o)).collect();
    let held = |p: Obj| {
        let all = store.list(p, package::PACKAGED_ELEMENT).unwrap_or_default();
        all.iter().filter_map(Value::as_ref).filter(|a| store.is_alive(*a) && store.class_of(*a).is_ok_and(crate::is_association)).collect::<Vec<_>>()
    };
    crate::commands::all_packages(store)
        .into_iter()
        .flat_map(held)
        .filter_map(|association| {
            let ends = crate::nary::ends(store, association);
            let undrawn = ends.len() != 2 && store.class_of(association).ok() == Some(crate::ASSOCIATION_CLASS);
            if ends.len() != objects.len() || undrawn {
                return None;
            }
            let fits: Vec<Vec<bool>> = ends.iter().map(|e| classifiers.iter().map(|c| takes(store, *e, c)).collect()).collect();
            Some(Offer { association, ends: seated(&fits)?.into_iter().filter_map(|i| objects.get(i).copied()).collect() })
        })
        .collect()
}

impl Offer {
    /// Why the link offered cannot be made, as [`add_link`] refuses it; none when it can.
    pub fn refusal(&self, store: &Store) -> Option<CommandError> {
        link_refusal(store, self.association, &self.ends)
    }

    /// The link offered as a list of several says it: what it is of ([`association_text`]), and which
    /// object sits at which end ([`end_name`]), as its slots will read, `father = don, son = jim`.
    pub fn text(&self, store: &Store) -> (String, String) {
        let ends = crate::nary::ends(store, self.association);
        let at: Vec<String> = ends.iter().zip(&self.ends).map(|(e, o)| format!("{} = {}", end_name(store, *e), object_said(store, *o))).collect();
        (association_text(store, self.association), at.join(", "))
    }
}

/// The object at each end, given which objects each end takes: each at its own place when all fit
/// there, else the first that leaves every later end one. None when no order seats them all.
fn seated(fits: &[Vec<bool>]) -> Option<Vec<usize>> {
    let takes = |end: usize, o: usize| fits.get(end).and_then(|row| row.get(o)).copied().unwrap_or(false);
    if (0..fits.len()).all(|i| takes(i, i)) {
        return Some((0..fits.len()).collect());
    }
    let mut seats: Vec<usize> = Vec::new();
    for end in 0..fits.len() {
        let seat = (0..fits.len()).find(|o| takes(end, *o) && !seats.contains(o) && rest_seated(fits, &seats, *o))?;
        seats.push(seat);
    }
    Some(seats)
}

/// Whether every end after those `seats` and `next` fill finds an object of its own among those
/// left: a bipartite matching, so no order of the objects is tried twice.
fn rest_seated(fits: &[Vec<bool>], seats: &[usize], next: usize) -> bool {
    /// Seats `end`, moving an end seated before it when another object is free for that one.
    fn seat(fits: &[Vec<bool>], end: usize, held: &mut [Option<usize>], tried: &mut [bool]) -> bool {
        for o in 0..held.len() {
            if tried[o] || !fits[end][o] {
                continue;
            }
            tried[o] = true;
            if held[o].is_none_or(|by| seat(fits, by, held, tried)) {
                held[o] = Some(end);
                return true;
            }
        }
        false
    }
    let mut held: Vec<Option<usize>> = vec![None; fits.len()];
    let taken: Vec<bool> = (0..fits.len()).map(|o| o == next || seats.contains(&o)).collect();
    (seats.len().saturating_add(1)..fits.len()).all(|end| seat(fits, end, &mut held, &mut taken.clone()))
}

/// The refusal, under `key`, of `given` objects for the ends of `a`, none when there is one for
/// each, typed as [`Reason::EndCount`].
fn count_refusal(store: &Store, key: &str, a: Obj, given: usize) -> Option<CommandError> {
    let ends = crate::nary::ends(store, a).len();
    if ends == given {
        return None;
    }
    let name = crate::applications::name_or_id(store, a);
    let said = format!("a link of {name} has an object at each of its {ends} ends; {given} were given");
    Some(refuse(key, said).because(Reason::EndCount { association: name.into(), ends, given }))
}

/// The slot of the link `l` for the end `end`, its one when it has no more ([`EndShape::Slots`]),
/// made to name the object `o` alone, by an InstanceValue typed by the end's type; the slot made when
/// there is none.
fn put_end(st: &mut Store, l: Obj, end: Obj, o: Obj) -> Result<(), Invalid> {
    let of_end = |s: &Obj| st.get(*s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()) == Some(end);
    let found = st.walk(l, instance_specification::SLOT).filter_map(|v| v.as_ref()).find(of_end);
    let s = match found {
        Some(s) => s,
        None => {
            let s = st.create(SLOT)?;
            st.set(s, slot::DEFINING_FEATURE, Value::Ref(end))?;
            st.push(l, instance_specification::SLOT, Value::Ref(s))?;
            s
        }
    };
    let held: Vec<Obj> = st.list(s, slot::VALUE)?.iter().filter_map(Value::as_ref).collect();
    for v in held {
        crate::data_values::destroy(st, v)?;
    }
    let v = st.create(INSTANCE_VALUE)?;
    st.set(v, instance_value::INSTANCE, Value::Ref(o))?;
    st.set(v, typed_element::TYPE, crate::nary::end_type(st, end).map_or(Value::Null, Value::Ref))?;
    st.push(s, slot::VALUE, Value::Ref(v)).map(drop)
}

/// The refusal of a link of `a` with the objects `ends`, one for each of its ends in their order,
/// none when it may be made: what is no association ([`association_refusal`]) under `association`;
/// another number of objects than of ends ([`count_refusal`]) and an object that does not fit its
/// end ([`end_refusal`]) under `ends`.
fn link_refusal(store: &Store, a: Obj, ends: &[Obj]) -> Option<CommandError> {
    association_refusal(store, "association", a)
        .or_else(|| count_refusal(store, "ends", a, ends.len()))
        .or_else(|| crate::nary::ends(store, a).into_iter().zip(ends).find_map(|(e, o)| end_refusal(store, "ends", e, *o)))
}

/// A link of the association `a` in `package`, anonymous, with the object `ends` gives at each of
/// its ends, in the ends' order: a slot per end naming its object, and no qualifier value; of an
/// association class, a link object, whose attributes' slots `uml.slot.set` gives it (AR-946).
/// Refused, changing nothing: what is no association, typed as [`Reason::NotA`], under
/// `association`; another number of objects than of ends, typed as
/// [`Reason::EndCount`], what is no object, as [`Reason::NotAnObject`], and an object that is no
/// instance of its end's type, as [`Reason::EndMisfit`], under `ends`. Gives the link.
pub fn add_link(store: &mut Store, package: Obj, a: Obj, ends: &[Obj]) -> Result<Obj, CommandError> {
    if let Some(refused) = link_refusal(store, a, ends) {
        return Err(refused);
    }
    make(store, package, a, ends)
}

/// A link of `a` in `package` with `ends` at its ends, made as [`add_link`] makes it, once
/// [`link_refusal`] has passed it.
fn make(store: &mut Store, package: Obj, a: Obj, ends: &[Obj]) -> Result<Obj, CommandError> {
    let members = crate::nary::ends(store, a);
    store
        .transaction(|st| {
            let l = st.create(INSTANCE_SPECIFICATION)?;
            st.set(l, crate::named_element::NAME, Value::str(""))?;
            st.push(l, instance_specification::CLASSIFIER, Value::Ref(a))?;
            for (e, o) in members.iter().zip(ends) {
                put_end(st, l, *e, *o)?;
            }
            st.push(package, package::PACKAGED_ELEMENT, Value::Ref(l))?;
            Ok(l)
        })
        .map_err(fail)
}

/// The end `end` of the link `l`, one of its association's ends, moved onto the object `o`: its
/// slot names `o` alone, and is made when a file left it out. Every diagram's line of the link, or
/// the end's leg of an n-ary one, follows onto `o`'s card, its bends dropped, and goes where the
/// diagram does not show `o` (AR-965); a binary link's line moves at its other side too onto a card of
/// the object there where it is elsewhere, and keeps that side where its diagram shows no card of it,
/// found as `link.end.line` ([`stale_lines`]). The slot is written whole, whatever it held ([`EndShape`]);
/// refused under `key`, changing nothing, as
/// [`SlotRule::EndShape`], where it has several slots, even onto the object there
/// already; and under `given`, the input that gave `o`, `uml.link.reconnect`'s `object` or
/// `uml.slot.set`'s `values`, when `o` is no object, typed as [`Reason::NotAnObject`], or no instance
/// of the end's type, as [`Reason::EndMisfit`]. The command that runs it sizes each card of the link
/// by its own rows after, as every UML command does (`links::fitting`). Onto the object it holds
/// already, only the lines that end elsewhere at that end move ([`stale_lines`]), at that end alone, an
/// n-ary link's leg that starts at another diamond back onto its own, the others as they are; with
/// none, it changes nothing. An end of a binary link that names no object, as once `uml.slot.clear`
/// takes it, is set as its lines are mended: each moves onto the cards of the objects its ends name,
/// and stays where it is, found, where the diagram shows no card of `o`, never going (AR-946). While
/// a binary link is drawn and another end of it has another shape, its one line can join nothing, so
/// the end is written and every drawing of the link left as it is, its bends and the notes linked to
/// it kept: the line is `link.end.line` at this end ([`stale_lines`]) until the other end is set, which
/// then moves it onto both ends' cards; a card of it that lists the end, as one drawn without its line
/// does, follows its own rows still. Onto the object it holds already, it then changes nothing.
pub fn reconnect(store: &mut Store, (key, given): (&str, &str), l: Obj, end: Obj, o: Obj) -> Result<(), CommandError> {
    let held = end_object(store, l, end);
    if let Err(shape @ EndShape::Slots(_)) = held {
        return Err(shape_refusal(store, key, l, end, shape));
    }
    if let Some(refused) = end_refusal(store, given, end, o) {
        return Err(refused);
    }
    if held == Ok(o) {
        return mend_end(store, l, end, o);
    }
    store.transaction(|st| put_end(st, l, end, o)).map_err(fail)?;
    if drawn_beside_another_shape(store, l, end) {
        // Every line stays, and a card that lists the end lists what it holds now.
        return Ok(());
    }
    if !is_nary(store, l) {
        // A line at an end that named no object is `link.end.line` there already: it is mended, never
        // taken away where the diagram shows no card of `o`.
        return reroute_lines(store, l, held.is_ok().then_some(end));
    }
    let Ok(at) = end_held(store, l, end) else { return Ok(()) };
    crate::nary::follow_leg(store, at.slot, Some(o))?;
    crate::nary::draw_legs(store, l, at.slot, o)
}

/// The lines of the link `l` whose end `end`, holding `o`, is at another card ([`stale_lines`]) moved
/// at that side alone onto `o`'s card on their diagram, or an n-ary link's leg that starts elsewhere
/// back onto `l`'s diamond there, nested in another card or not
/// (`archforge_diagram::commands::nodes_showing`), their bends dropped, and kept as they are, still
/// found, where the diagram shows no such card; every other line, and their other side, as they are.
/// Where another end of a binary link has another shape, nothing changes, every drawing of it left as
/// it is ([`drawn_beside_another_shape`]): setting that end moves its line onto both ends' cards.
fn mend_end(store: &mut Store, l: Obj, end: Obj, o: Obj) -> Result<(), CommandError> {
    use archforge_diagram::edge;
    let stale: Vec<StaleLine> = stale_lines(store, l).into_iter().filter(|s| s.end == end).collect();
    if stale.is_empty() || drawn_beside_another_shape(store, l, end) {
        return Ok(());
    }
    let nary = is_nary(store, l);
    for s in stale {
        let Some((d, _)) = store.container(s.line).map_err(fail)? else { continue };
        // A leg starts at its link's diamond and ends at its object's card.
        let at = if nary && s.side == edge::SOURCE { l } else { o };
        // A card of `at` anywhere on the diagram, nested in another too, as a line's end reads one.
        let Some(card) = archforge_diagram::commands::nodes_showing(store, d, at).into_iter().next() else { continue };
        store.set(s.line, s.side, Value::Ref(card)).map_err(fail)?;
        // Its bends were for the card it left.
        for w in store.list(s.line, edge::WAYPOINT).map_err(fail)?.into_iter().filter_map(|w| w.as_ref()) {
            store.destroy(w).map_err(fail)?;
        }
    }
    Ok(())
}

/// Every card of a link object on its diagram ([`Cards`]), with the size its node holds and the size
/// its own rows ask there ([`crate::figures::fitted_size`]), which leaves out the rows its lines give
/// back, as its node never holds them.
pub(crate) fn cards(store: &Store) -> Cards {
    let mut out = Vec::new();
    for l in store.alive().filter(|o| store.class_of(*o).ok() == Some(crate::INSTANCE_SPECIFICATION) && is_link_object(store, *o)) {
        for n in archforge_diagram::views_of(store, l).2 {
            let Some(d) = archforge_diagram::diagram_of(store, n) else { continue };
            if let Some(asked) = crate::figures::fitted_size(store, l, d) {
                let b = archforge_diagram::grid::bounds_of(store, n);
                out.push((n, (b.width, b.height), asked));
            }
        }
    }
    Cards(out)
}

/// What [`cards`] reads before a command: each card of a link object by its node, the size the node
/// holds and the size its own rows ask.
pub(crate) struct Cards(Vec<(Obj, (f64, f64), (f64, f64))>);

/// Sizes each card of `before`, still drawn, by its own rows as they ask now, having asked as `before`
/// says, by the one rule (`archforge_diagram::commands::fit_node`): one whose rows ask what they did
/// keeps its size, one a person sized by hand among them; one at the size its rows asked follows them;
/// one sized by hand keeps the room it was given beyond its rows. A card the command sized itself, as
/// drawing a line does, keeps that size, so no card is fitted twice.
pub(crate) fn fit_cards(store: &mut Store, before: Cards) -> Result<(), CommandError> {
    for (n, held, was) in before.0 {
        if !store.is_alive(n) {
            continue;
        }
        let b = archforge_diagram::grid::bounds_of(store, n);
        if (b.width, b.height) != held {
            continue;
        }
        let (Some(l), Some(d)) = (shown_by(store, n), archforge_diagram::diagram_of(store, n)) else { continue };
        if let Some(now) = crate::figures::fitted_size(store, l, d) {
            archforge_diagram::commands::fit_node(store, n, was, now).map_err(fail)?;
        }
    }
    Ok(())
}

/// Runs the UML command `run` and then sizes each link object's card by its own rows ([`fit_cards`]),
/// whatever the command changed that the card lists (AR-946): a name, a type shown, a value, a slot, a
/// line, a stereotype. Every undoable UML command runs through it (the crate's `cmd!`), and so does a
/// UML element's removal, so the window, the control channel and Chat size a card alike, in the
/// command's own undo step, and no command is left out.
pub(crate) fn fitting(ctx: &mut C<'_>, p: &Params, run: archforge_engine::cmd::RunFn<Store, ProjectView>) -> R {
    let before = cards(ctx.doc);
    let value = run(ctx, p)?;
    fit_cards(ctx.doc, before)?;
    Ok(value)
}

/// Whether the binary link `l` is drawn and an end of it other than `end` has another shape
/// ([`end_held`]): its one line joins both ends, so it can be drawn onto no cards then, and rerouting
/// it would take every drawing of it away, its bends and the notes linked to it with it. Its drawings
/// are left as they are instead until that end is set too. Never for an n-ary link, whose legs are each
/// their own end's, nor for a link drawn nowhere, which has no line to lose.
fn drawn_beside_another_shape(store: &Store, l: Obj, end: Obj) -> bool {
    if is_nary(store, l) || archforge_diagram::views_of(store, l).1.is_empty() {
        return false;
    }
    let others = association_of(store, l).map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    others.into_iter().any(|e| e != end && end_held(store, l, e).is_err())
}

/// Every diagram's line of the binary link `l` moved at each side onto a card of the object its end
/// names now, nested in another card or not, its bends dropped where a side moves: a side at a card of
/// that object already stays, and so does one whose object its diagram shows no card of, still found
/// as `link.end.line` ([`stale_lines`]), but at the end `edited`, just set, whose line goes then, as
/// the diagram does not show what it joins. Where an end names no object, as once `uml.slot.clear`
/// takes an end, every line stays as it is, its bends and the notes linked to it kept, as at an end of
/// any other shape: it is `link.end.line` at that end until the end is set, which mends it there in
/// place, as [`reconnect`] does (AR-946).
pub(crate) fn reroute_lines(store: &mut Store, l: Obj, edited: Option<Obj>) -> Result<(), CommandError> {
    use archforge_diagram::edge;
    let Some((from, to)) = line_ends(store, l) else {
        return Ok(());
    };
    let ends = association_of(store, l).map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    for line in archforge_diagram::views_of(store, l).1 {
        let Some((d, _)) = store.container(line).map_err(fail)? else { continue };
        let (mut moves, mut gone) = (Vec::new(), false);
        for ((side, object), end) in [(edge::SOURCE, from), (edge::TARGET, to)].into_iter().zip(&ends) {
            if end_node(store, line, side).and_then(|c| shown_by(store, c)) == Some(object) {
                continue;
            }
            match archforge_diagram::commands::nodes_showing(store, d, object).into_iter().next() {
                Some(card) => moves.push((side, card)),
                None => gone |= edited == Some(*end),
            }
        }
        if gone {
            archforge_diagram::destroy_edge_with_links(store, line).map_err(fail)?;
            continue;
        }
        if moves.is_empty() {
            continue;
        }
        for (side, card) in moves {
            store.set(line, side, Value::Ref(card)).map_err(fail)?;
        }
        // Its bends were for the cards it left.
        for w in store.list(line, edge::WAYPOINT).map_err(fail)?.into_iter().filter_map(|w| w.as_ref()) {
            store.destroy(w).map_err(fail)?;
        }
    }
    Ok(())
}

// The commands.

/// Available while the model holds a link, else [`NO_LINKS`].
fn has_links(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_link(f.doc, o)) { Ok(()) } else { Err(NO_LINKS) }
}

/// The id `given` holds, as text or as the `id` of an `{id, name}` item as the reads give one,
/// under `key`; a value of another kind, or an item with another key, refused typed.
fn id_in<'a>(key: &str, given: &'a Json, kind: &'static str) -> Result<&'a str, CommandError> {
    if let Some(extra) = given.as_object().and_then(|o| o.keys().find(|k| *k != "id" && *k != "name")) {
        let said = format!("{} is not a key of {}; it holds id and name", short(extra), with_article(kind));
        return Err(refuse(key, said).because(Reason::NotAnItemKey { key: short(extra) }));
    }
    let Some(id) = given.as_str().or_else(|| given.get("id").and_then(Json::as_str)) else {
        let said = format!("{} is not {}'s id, as text or as an {{id, name}} object", short(&given.to_string()), with_article(kind));
        return Err(refuse(key, said).because(Reason::IdsExpected { kind }));
    };
    if id.is_empty() {
        return Err(refuse(key, format!("no {kind} is given; give its id")).because(Reason::IdEmpty { kind }));
    }
    Ok(id)
}

/// The live element `id` names, under `key`, typed as [`Reason::NoElement`] when it names none.
fn element_named(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let none = |said: String| refuse(key, said).because(Reason::NoElement { id: short(id) });
    let Some(uuid) = Uuid::parse(id) else { return Err(none(format!("{:?} is not an id", short(id)))) };
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| none(format!("there is no element {}", short(id))))
}

/// The element given for an object, under `key` ([`id_in`], [`element_named`]); whether it is
/// one is the end's to check ([`end_refusal`]).
fn object_given(store: &Store, key: &str, given: &Json) -> Result<Obj, CommandError> {
    element_named(store, key, id_in(key, given, "object")?)
}

/// The end among `members`, the ends of `a`, that `given` names under `key`, with its place: a
/// place from 0, an end's id, or an `{id, name}` item as the reads give one. A place past the last
/// is typed as [`Reason::NoPlace`], an element that is none of the ends as [`Reason::NotA`].
fn end_given(store: &Store, key: &str, a: Obj, members: &[Obj], given: &Json) -> Result<(usize, Obj), CommandError> {
    let last = members.len().saturating_sub(1);
    if let Some(at) = given.as_i64() {
        let nowhere = || refuse(key, format!("there is no end {at}; the ends are 0 to {last}")).because(Reason::NoPlace { kind: "end", at, last });
        return usize::try_from(at).ok().and_then(|i| members.get(i).map(|e| (i, *e))).ok_or_else(nowhere);
    }
    let e = element_named(store, key, id_in(key, given, "association end")?)?;
    members.iter().position(|m| *m == e).map(|i| (i, e)).ok_or_else(|| {
        let (name, of) = (crate::applications::name_or_id(store, e), crate::applications::name_or_id(store, a));
        refuse(key, format!("{name} is no end of {of}")).because(Reason::NotA { kind: "association end", name })
    })
}

/// The objects under `ends`, one for each of the ends of `a`, in the ends' order: each an object's
/// id or `{id, name}` item, in that order, or each an `{end, object}` item, in any order, the end
/// by its place, its id or its `{id, name}` item ([`end_given`]), each end once. Another number of
/// objects than of ends is refused first ([`count_refusal`]); an end named twice, typed as
/// [`Reason::NamedTwice`], and an item with another key, typed as [`Reason::UnknownKey`], too.
fn ends_given(store: &Store, p: &Params, a: Obj) -> Result<Vec<Obj>, CommandError> {
    const KEY: &str = "ends";
    let items = p.get(KEY).and_then(Json::as_array).map(Vec::as_slice).unwrap_or_default();
    if let Some(refused) = count_refusal(store, KEY, a, items.len()) {
        return Err(refused);
    }
    if !items.iter().any(|i| i.get("end").is_some()) {
        return items.iter().map(|i| object_given(store, KEY, i)).collect();
    }
    let members = crate::nary::ends(store, a);
    let mut placed: Vec<Option<Obj>> = vec![None; members.len()];
    for item in items {
        let Some(map) = item.as_object().filter(|m| m.contains_key("end") && m.contains_key("object")) else {
            let said = format!(
                "{} is no {{end, object}} item; give every end as one, or every object by its id in the ends' order",
                short(&item.to_string())
            );
            return Err(refuse(KEY, said).because(Reason::ItemsExpected { kind: "link end" }));
        };
        if let Some(extra) = map.keys().find(|k| *k != "end" && *k != "object") {
            let said = format!("{} is not a key of an end; an end holds end and object", short(extra));
            return Err(refuse(KEY, said).because(Reason::UnknownKey { key: short(extra), takes: &["end", "object"] }));
        }
        let (at, end) = end_given(store, KEY, a, &members, &map["end"])?;
        let o = object_given(store, KEY, &map["object"])?;
        if placed.get_mut(at).and_then(|p| p.replace(o)).is_some() {
            let name = end_name(store, end);
            return Err(
                refuse(KEY, format!("the end {name} is given twice; give each end one object")).because(Reason::NamedTwice { kind: "end", name })
            );
        }
    }
    Ok(placed.into_iter().flatten().collect())
}

/// The association under `key`: an id, typed as [`Reason::NoElement`] when it names nothing, and
/// what is no association refused ([`association_refusal`]).
fn association_given(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let a = element_named(store, key, text(p, key))?;
    association_refusal(store, key, a).map_or(Ok(a), Err)
}

/// The link under `key`, with its association; an element that is none typed as [`Reason::NotA`].
fn link_given(store: &Store, p: &Params, key: &str) -> Result<(Obj, Obj), CommandError> {
    let l = element_named(store, key, text(p, key))?;
    if let Some(a) = association_of(store, l).filter(|_| is_link(store, l)) {
        return Ok((l, a));
    }
    let name = crate::applications::name_or_id(store, l);
    Err(refuse(key, format!("{name} is {}, not a link", crate::commands::a_what(store, l))).because(Reason::NotA { kind: "link", name }))
}

/// `uml.link.add`: a link of an association between objects, one at each end, in the package given,
/// else in the package that holds the object at its first end.
fn link_add(ctx: &mut C<'_>, p: &Params) -> R {
    let a = association_given(ctx.doc, p, "association")?;
    let ends = ends_given(ctx.doc, p, a)?;
    if let Some(refused) = link_refusal(ctx.doc, a, &ends) {
        return Err(refused);
    }
    let package = match p.get("package") {
        Some(_) => id_of(ctx.doc, p, "package", PACKAGE, "a package")?,
        // An object sits in a package, and an association has two ends or more.
        None => ends.first().and_then(|o| ctx.doc.container(*o).ok().flatten()).map(|(pkg, _)| pkg).ok_or_else(|| {
            let name = crate::applications::name_or_id(ctx.doc, a);
            refuse("ends", format!("{name} has no end")).because(Reason::EndCount { association: name.into(), ends: 0, given: 0 })
        })?,
    };
    let l = make(ctx.doc, package, a, &ends)?;
    Ok(json!({ "id": uuid_of(ctx.doc, l)?, "slots": end_slots(ctx.doc, l).into_iter().map(|s| id_json(ctx.doc, s)).collect::<Vec<_>>() }))
}

/// `uml.link.reconnect`: an end of a link, by its place, moved onto another object.
fn link_reconnect(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision_if_given(ctx, p)?;
    let (l, a) = link_given(ctx.doc, p, "link")?;
    let members = crate::nary::ends(ctx.doc, a);
    let (_, end) = end_given(ctx.doc, "end", a, &members, p.get("end").unwrap_or(&Json::Null))?;
    let o = object_given(ctx.doc, "object", p.get("object").unwrap_or(&Json::Null))?;
    reconnect(ctx.doc, ("end", "object"), l, end, o)?;
    Ok(json!({ "id": uuid_of(ctx.doc, l)? }))
}

/// An element as a read gives it, `{id, name}`.
fn named_json(store: &Store, o: Obj) -> Json {
    json!({ "id": uuid_of(store, o).unwrap_or_default(), "name": name_of(store, o) })
}

fn id_json(store: &Store, o: Option<Obj>) -> Json {
    o.and_then(|o| uuid_of(store, o).ok()).map_or(Json::Null, Json::from)
}

/// A link as `uml.link.list` gives it: its id, its association as `{id, name}` and its ends in the
/// association's order, each `{end: {id, name}, object: {id, name}, slot: id}`, the object null where
/// the end holds other than one slot naming one object ([`end_held`]), and the slot where it has no
/// slot or several ([`end_slots`]).
fn link_json(store: &Store, l: Obj) -> Json {
    let end = |((e, o), s): ((Obj, Option<Obj>), Option<Obj>)| json!({ "end": named_json(store, e), "object": o.map(|o| named_json(store, o)), "slot": id_json(store, s) });
    let ends: Vec<Json> = link_ends(store, l).into_iter().zip(end_slots(store, l)).map(end).collect();
    json!({ "id": uuid_of(store, l).unwrap_or_default(), "association": association_of(store, l).map(|a| named_json(store, a)), "ends": ends })
}

/// `uml.link.list`: the links a package holds, in its order, or every package's in Models' order,
/// those with an object at an end alone when one is given.
fn link_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let package = p.get("package").map(|_| id_of(store, p, "package", PACKAGE, "a package")).transpose()?;
    let object = p.get("object").map(|_| id_of(store, p, "object", INSTANCE_SPECIFICATION, "an object")).transpose()?;
    let listed = match (package, object) {
        (Some(pkg), _) => links(store, pkg),
        (None, Some(o)) => links_of(store, o),
        (None, None) => all_links(store),
    };
    let at_object = |l: &Obj| object.is_none_or(|o| link_ends(store, *l).iter().any(|(_, x)| *x == Some(o)));
    Ok(json!({ "links": listed.into_iter().filter(at_object).map(|l| link_json(store, l)).collect::<Vec<_>>() }))
}

/// The link commands; a link is removed with its slots through `element.remove`, and with an
/// object at its ends.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.link.add",
            "Add link",
            &["Link"],
            None,
            concat!(
                "association: string; the id of the association it is a link of, binary or n-ary, or of an association class, whose link is an object too, a link object: uml.slot.set gives it its attributes' values, and on a diagram diagram.place draws its card, tied to its line\n",
                "ends: array; the objects at its ends, one for each: each an object's id, or an {id, name} object as the reads give them, in the order of the association's ends; or each an {end, object} item, in any order, end its place among the ends from 0, its id or an {id, name} object, as uml.link.list gives a link's ends; each object an instance of its end's type, of a classifier specializing it or, for an interface, of a class realizing it; one object at several ends links it to itself; a qualified end takes no qualifier value\n",
                "package: string?; the id of the package that holds it; left out, the package of the object at its first end; the answer gives the link's id and, under slots, the ids of its slots in the ends' order: on a diagram a link of two ends is a line, diagram.connect from its first object to its second, and a link of an association of three ends or more a diamond, diagram.place the link, then diagram.connect each slot from it to the object at that end; a link object of an association class of three ends or more, which only a file makes, is drawn as its card alone, diagram.place it"
            ),
            crate::objects::has_objects,
            link_add
        ),
        cmd!(
            "uml.link.reconnect",
            "Reconnect link",
            &["Link"],
            None,
            concat!(
                "link: string; the link's id\n",
                "end: integer, 0..31; which end, by its place among its association's ends from 0; set whole whatever its one slot held, made where it has none; an end with several slots, a link.end.shape finding, is refused, typed as SlotRefused EndShape, until a link object's uml.slot.clear takes them\n",
                "object: string; the id of the object the end moves onto, an instance of the end's type, of a classifier specializing it or, for an interface, of a class realizing it; onto the object the end names already, only the lines that end at another card there, or at no card of their diagram, move back (link.end.line), one the diagram shows no card of that object for staying as it is, and with none it changes nothing; the link's line, or that end's leg of one of three ends or more, follows it on every diagram, and goes where the diagram does not show it; a line of a link of two ends moves at its other side too onto a card of the object there, and keeps that side where the diagram shows none; while the other end of a link of two ends drawn on a diagram has no one object (link.end.shape, or not given yet), the end is set and every drawing of the link stays as it is, its line a link.end.line finding at this end until that other end is set, which moves it onto both ends' cards\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; checked whenever given, and left out or null not checked"
            ),
            has_links,
            link_reconnect
        ),
        cmd!(
            query "uml.link.list",
            "List links",
            &["Link"],
            None,
            concat!(
                "package: string?; the id of a package, whose links are listed in its order; left out, every package's, by package in Models' order, then in each package's order; each link with its id, its association as {id, name} and its ends in the association's order, each {end: {id, name}, object: {id, name}, slot: id}, the slot what diagram.connect draws the end's leg by on a link of three ends or more, once it names one object; the object null at an end that names other than one object (link.end.shape), and the slot null where the end has no slot or several\n",
                "object: string?; the id of an object; only the links with it at an end are listed"
            ),
            has_packages,
            link_list
        ),
    ]
}
