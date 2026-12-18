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

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, EndMisfit, Facts, Params, Reason, cmd, expected_revision_if_given};
use archforge_mof::{Invalid, Obj, Store, Uuid, Value};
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

pub(crate) fn is_end_of<S: Reads + ?Sized>(store: &S, l: Obj, feature: Obj) -> bool {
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

/// The leg the slot `s` draws (AR-965): an n-ary link's, the one its link has for that end. None
/// for any other element, an object's slot and a binary link's among them.
pub fn leg_of<S: Reads + ?Sized>(store: &S, s: Obj) -> Option<Leg> {
    if store.class_of(s).ok() != Some(SLOT) {
        return None;
    }
    let (link, _) = store.container(s).ok().flatten().filter(|(l, prop)| *prop == instance_specification::SLOT && is_nary(store, *l))?;
    let association = association_of(store, link)?;
    let end = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref().filter(|e| crate::nary::ends(store, association).contains(e))?;
    (slot_for(store, link, end) == Some(s)).then_some(Leg { link, association, end })
}

/// What the line of `element` joins on a diagram (AR-965): a binary link's the objects at its two
/// ends, in its association's order; an n-ary link's slot's its leg, from the link, whose node is
/// the diamond, to the object there. None where a file left an end without an object.
pub fn line_ends(store: &Store, element: Obj) -> Option<(Obj, Obj)> {
    if let Some(leg) = leg_of(store, element) {
        return Some((leg.link, named_by(store, element)?));
    }
    let a = association_of(store, element).filter(|_| is_link(store, element))?;
    match ends_of(store, element, a).as_slice() {
        [(_, Some(from)), (_, Some(to))] => Some((*from, *to)),
        _ => None,
    }
}

/// The slot of the link `l` for the end `end`, the first when a file gives it several.
fn slot_for<S: Reads + ?Sized>(store: &S, l: Obj, end: Obj) -> Option<Obj> {
    let slots = store.walk(l, instance_specification::SLOT).filter_map(|v| v.as_ref()).filter(|s| store.is_alive(*s));
    slots.into_iter().find(|s| store.get(*s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()) == Some(end))
}

/// The slots of the link `l`, one for each of its association's ends, in their order, none where a
/// file left one out: what a diagram connects to draw an n-ary link's legs.
pub fn end_slots(store: &Store, l: Obj) -> Vec<Option<Obj>> {
    let ends = association_of(store, l).map(|a| crate::nary::ends(store, a)).unwrap_or_default();
    ends.into_iter().map(|e| slot_for(store, l, e)).collect()
}

/// The object the slot `s` names: the instance of its first value, an InstanceValue's.
pub(crate) fn named_by(store: &Store, s: Obj) -> Option<Obj> {
    let v = store.walk(s, slot::VALUE).next()?.as_ref().filter(|v| store.class_of(*v).ok() == Some(INSTANCE_VALUE))?;
    store.get(v, instance_value::INSTANCE).ok()?.as_ref().filter(|o| store.is_alive(*o))
}

/// The ends of the link `l`, in its association's order, each with the object its slot names;
/// none for an end with no slot, or one naming nothing, as a file may leave it.
pub fn link_ends(store: &Store, l: Obj) -> Vec<(Obj, Option<Obj>)> {
    association_of(store, l).map(|a| ends_of(store, l, a)).unwrap_or_default()
}

/// The ends of the link `l` of the association `a`, as [`link_ends`] gives them, its slots read
/// once for them all.
fn ends_of(store: &Store, l: Obj, a: Obj) -> Vec<(Obj, Option<Obj>)> {
    let slots: Vec<(Obj, Obj)> = store
        .walk(l, instance_specification::SLOT)
        .filter_map(|v| v.as_ref())
        .filter(|s| store.is_alive(*s))
        .filter_map(|s| Some((store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?, s)))
        .collect();
    let object_at = |e: Obj| slots.iter().find(|(feature, _)| *feature == e).and_then(|(_, s)| named_by(store, *s));
    crate::nary::ends(store, a).into_iter().map(|e| (e, object_at(e))).collect()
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
    let (object, end, ty) = (object_said(store, o), end_said(store, end), name_of(store, ty));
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

/// An end as a refusal names it: its role, or its place among its association's ends from 0.
fn end_said(store: &Store, end: Obj) -> String {
    let role = name_of(store, end);
    if !role.is_empty() {
        return role;
    }
    let place = crate::nary::association_of_end(store, end)
        .or_else(|| store.get(end, crate::property::ASSOCIATION).ok().and_then(|v| v.as_ref()))
        .and_then(|a| crate::nary::ends(store, a).iter().position(|e| *e == end));
    place.map(|p| p.to_string()).unwrap_or_default()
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
    let (object, end, ty) = (object_said(store, o), end_said(store, end), name_of(store, ty));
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
    /// object sits at which end ([`end_word`]), as its slots will read, `father = don, son = jim`.
    pub fn text(&self, store: &Store) -> (String, String) {
        let ends = crate::nary::ends(store, self.association);
        let at: Vec<String> = ends.iter().zip(&self.ends).map(|(e, o)| format!("{} = {}", end_word(store, *e), object_said(store, *o))).collect();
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

/// The slot of the link `l` for the end `end` made to name the object `o` alone, by an
/// InstanceValue typed by the end's type; the slot made when there is none.
fn put_end(st: &mut Store, l: Obj, end: Obj, o: Obj) -> Result<(), Invalid> {
    let s = match slot_for(st, l, end) {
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
        st.destroy(v)?;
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
/// diagram does not show `o` (AR-965). Refused, changing nothing, at an end of a link object that a
/// file gives several slots, as [`archforge_engine::SlotRule::HasSeveral`], even onto the object there
/// already; and under `object` when `o` is no object, typed as [`Reason::NotAnObject`], or no instance
/// of the end's type, as [`Reason::EndMisfit`]. Onto the object there already, the slot's one value,
/// it changes nothing; a slot a file gave other values beside it is left with that one alone.
pub fn reconnect(store: &mut Store, l: Obj, end: Obj, o: Obj) -> Result<(), CommandError> {
    if let Some(refused) = crate::slots::several_at_end(store, l, end) {
        return Err(refused);
    }
    if let Some(refused) = end_refusal(store, "object", end, o) {
        return Err(refused);
    }
    if names_alone(store, l, end, o) {
        return Ok(());
    }
    store.transaction(|st| put_end(st, l, end, o)).map_err(fail)?;
    if !is_nary(store, l) {
        return reroute_lines(store, l);
    }
    let Some(s) = slot_for(store, l, end) else { return Ok(()) };
    crate::nary::follow_leg(store, s, Some(o))?;
    crate::nary::draw_legs(store, l, s, o)
}

/// Whether the slot of the link `l` for `end` holds one value alone, naming `o`: the end as moving
/// it onto `o` leaves it, and not one a file gave a second value that the first object hides.
fn names_alone(store: &Store, l: Obj, end: Obj, o: Obj) -> bool {
    slot_for(store, l, end).is_some_and(|s| store.walk(s, slot::VALUE).count() == 1 && named_by(store, s) == Some(o))
}

/// Every diagram's line of the binary link `l` moved onto the cards of the objects its ends name
/// now, its bends dropped, and gone where an end names no object; a link object's card then grows
/// to list the ends its line no longer says.
pub(crate) fn reroute_lines(store: &mut Store, l: Obj) -> Result<(), CommandError> {
    if line_ends(store, l).is_some() {
        crate::relations::follow_ends(store, l)?;
    } else {
        for e in archforge_diagram::views_of(store, l).1 {
            archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
        }
    }
    crate::figures::grow_cards(store, l).map_err(fail)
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
            let name = end_said(store, end);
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
    reconnect(ctx.doc, l, end, o)?;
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
/// association's order, each `{end: {id, name}, object: {id, name}, slot: id}`, the object and the
/// slot null where a file left the end without one.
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
                "end: integer, 0..31; which end, by its place among its association's ends from 0; a link object's end that a file gives several slots is refused until uml.slot.clear takes them\n",
                "object: string; the id of the object the end moves onto, an instance of the end's type, of a classifier specializing it or, for an interface, of a class realizing it; the object there already changes nothing; the link's line, or that end's leg of one of three ends or more, follows it on every diagram, and goes where the diagram does not show it\n",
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
                "package: string?; the id of a package, whose links are listed in its order; left out, every package's, by package in Models' order, then in each package's order; each link with its id, its association as {id, name} and its ends in the association's order, each {end: {id, name}, object: {id, name}, slot: id}, the slot what diagram.connect draws the end's leg by on a link of three ends or more\n",
                "object: string?; the id of an object; only the links with it at an end are listed"
            ),
            has_packages,
            link_list
        ),
    ]
}
