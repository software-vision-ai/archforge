//! Links (AR-964): a link is UML's InstanceSpecification classified by an association (UML 2.5.1
//! §9.8.3, §9.9.9), with one Slot per member end, each holding an InstanceValue (§9.9.10) that
//! names the object at that end. A package holds a link as it holds an object, in its
//! `packagedElement` (§9.9.9: an InstanceSpecification is a PackageableElement), the package of
//! the object at its first end unless another is given. No command names a link, so it is
//! anonymous, and a name a file gives it is told apart as an object's is ([`crate::names`]).
//!
//! An object, a link and a stereotype application are three kinds apart, each told by where it
//! sits and what classifies it, never by a mark kept beside it: a link is an InstanceSpecification
//! a package holds that an association classifies ([`is_link`]), an object one that no association
//! classifies ([`crate::objects::is_object`]), and an application sits at the Model's top level, or
//! nowhere ([`crate::applications::is_application`]). An association is the Association metaclass
//! itself: an association class's instance, a link object, is not made yet, and one a file makes
//! stays an object.
//!
//! The object at each end is an instance of the end's type, or of a classifier that specializes
//! it, at any depth; one object may sit at several ends, a link from an object to itself. A
//! qualified end links as any end does: a link holds no qualifier value, as UML gives it no place
//! (D6). An object never holds a slot for an association's end: the link holds it. Only how many
//! objects a link has, and of what, is checked here; how many links an object has at an end, which
//! its multiplicity counts, is not.
//!
//! The commands add a link, move one of its ends onto another object, and list links by package
//! or by object (`uml.link.add`, `uml.link.reconnect`, `uml.link.list`). `element.remove` removes a
//! link with its slots and their values, and an object with the links at it
//! ([`crate::commands::remove_elements`]); an association a link stays classified by stays, as a
//! classifier of an object does, and so does an end a link has an object at
//! ([`crate::objects::removal_refusal`]).

use std::collections::BTreeSet;

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, EndMisfit, Facts, Params, Reason, cmd};
use archforge_mof::{Invalid, Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, has_packages, id_of, name_of, refuse, short, text, uuid_of, what, with_article};
use crate::reads::Reads;
use crate::{
    ASSOCIATION, ASSOCIATION_CLASS, INSTANCE_SPECIFICATION, INSTANCE_VALUE, PACKAGE, SLOT, instance_specification, instance_value, package, slot,
    typed_element,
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
/// and an association classifies.
pub fn is_link<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    packaged(store, o) && by_association(store, o)
}

/// The association that classifies the link `l`, the first when a file gives it several.
pub fn association_of(store: &Store, l: Obj) -> Option<Obj> {
    store
        .walk(l, instance_specification::CLASSIFIER)
        .filter_map(|v| v.as_ref())
        .find(|c| store.is_alive(*c) && store.class_of(*c).ok() == Some(ASSOCIATION))
}

/// The links `package` holds, in its order.
pub fn links(store: &Store, package: Obj) -> Vec<Obj> {
    crate::commands::members(store, package, package::PACKAGED_ELEMENT, INSTANCE_SPECIFICATION)
        .into_iter()
        .filter(|l| by_association(store, *l))
        .collect()
}

/// The slot of the link `l` for the end `end`, the first when a file gives it several.
fn slot_for(store: &Store, l: Obj, end: Obj) -> Option<Obj> {
    crate::objects::slots(store, l).into_iter().find(|s| store.get(*s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()) == Some(end))
}

/// The object the slot `s` names: the instance of its first value, an InstanceValue's.
fn named_by(store: &Store, s: Obj) -> Option<Obj> {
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
/// with `o` at an end still finds it an instance of that end's type, or of a classifier that
/// specializes it, so a link never holds an object its end does not take; else the first misfit,
/// typed as [`Reason::EndMisfit`].
pub(crate) fn reclassify_refusal(store: &Store, key: &str, o: Obj, to: &[Obj]) -> Option<CommandError> {
    let links: BTreeSet<Obj> = at(store, o).collect();
    let misfit = links.into_iter().flat_map(|l| link_ends(store, l)).find_map(|(end, object)| {
        let ty = crate::nary::end_type(store, end).filter(|_| object == Some(o))?;
        (!to.iter().any(|c| crate::relations::specializes(store, *c, ty))).then_some((end, ty))
    })?;
    let (end, ty) = misfit;
    let (object, end, ty) = (object_said(store, o), end_said(store, end), name_of(store, ty));
    let said = format!(
        "{object} would be no instance of {ty}, nor of a classifier that specializes it, which the end {end} of its link takes; reconnect or remove the link first"
    );
    Some(refuse(key, said).because(Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: end.into(), ty: ty.into() }))))
}

/// The links with any of `objects` at an end, each once: what a removal of the objects takes
/// along (AR-964).
pub(crate) fn at_any(store: &Store, objects: impl IntoIterator<Item = Obj>) -> BTreeSet<Obj> {
    objects.into_iter().flat_map(|o| at(store, o)).collect()
}

/// `found` in the order Models lists their packages ([`crate::commands::all_packages`]), then in
/// each package's order ([`links`]); those of a package that walk misses, as a file may give a
/// profile links, last.
fn in_models_order(store: &Store, found: &BTreeSet<Obj>) -> Vec<Obj> {
    let holder = |l: &Obj| store.container(*l).ok().flatten().map(|(p, _)| p);
    let mut holders: BTreeSet<Obj> = found.iter().filter_map(holder).collect();
    let mut packages: Vec<Obj> = crate::commands::all_packages(store).into_iter().filter(|p| holders.remove(p)).collect();
    packages.extend(holders);
    packages.into_iter().flat_map(|p| links(store, p)).filter(|l| found.contains(l)).collect()
}

/// The links with the object `o` at an end, each once, by package in the order Models lists them,
/// then in each package's order.
pub fn links_of(store: &Store, o: Obj) -> Vec<Obj> {
    in_models_order(store, &at(store, o).collect())
}

/// Every link of the model, by package in the order Models lists them, then in each package's
/// order.
pub fn all_links(store: &Store) -> Vec<Obj> {
    in_models_order(store, &store.alive().filter(|o| is_link(store, *o)).collect())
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

/// The refusal, under `key`, of `a` as what a link is of, none for an association: an association
/// class, whose link would be an object too, a link object, typed as [`Reason::LinkObject`]; any
/// other element, typed as [`Reason::NotA`].
fn association_refusal(store: &Store, key: &str, a: Obj) -> Option<CommandError> {
    let name = crate::applications::name_or_id(store, a);
    match store.class_of(a).ok() {
        Some(c) if c == ASSOCIATION => None,
        Some(c) if c == ASSOCIATION_CLASS => {
            let said = format!("{name} is an association class; its link would be an object too, a link object, which is not supported yet");
            Some(refuse(key, said).because(Reason::LinkObject { name: name.into() }))
        }
        _ => Some(
            refuse(key, format!("{name} is {}, not an association", crate::commands::a_what(store, a)))
                .because(Reason::NotA { kind: "association", name }),
        ),
    }
}

/// The refusal, under `key`, of `o` at the end `end`, none for an object an instance of the end's
/// type or of a classifier that specializes it, at any depth, or for any object at an end with no
/// type: an element that is no object, a link among them, typed as [`Reason::NotAnObject`]; an
/// object of another classifier, typed as [`Reason::EndMisfit`].
fn end_refusal(store: &Store, key: &str, end: Obj, o: Obj) -> Option<CommandError> {
    if !crate::objects::is_object(store, o) {
        let (name, kind) = (crate::applications::name_or_id(store, o), what(store, o));
        let said = format!("{name} is {}, not an object; a link's ends are objects", with_article(kind));
        return Some(refuse(key, said).because(Reason::NotAnObject { name: name.into(), kind }));
    }
    let ty = crate::nary::end_type(store, end)?;
    if crate::objects::classifiers_of(store, o).into_iter().any(|c| crate::relations::specializes(store, c, ty)) {
        return None;
    }
    let (object, end, ty) = (object_said(store, o), end_said(store, end), name_of(store, ty));
    let said = format!("{object} is no instance of {ty}, nor of a classifier that specializes it, which the end {end} takes");
    Some(refuse(key, said).because(Reason::EndMisfit(Box::new(EndMisfit { object: object.into(), end: end.into(), ty: ty.into() }))))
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
/// its ends, in the ends' order: a slot per end naming its object, and no qualifier value. Refused,
/// changing nothing: what is no association, typed as [`Reason::NotA`], or an association class, as
/// [`Reason::LinkObject`], under `association`; another number of objects than of ends, typed as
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
/// slot names `o` alone, and is made when a file left it out. Refused under `object`, changing
/// nothing, when `o` is no object, typed as [`Reason::NotAnObject`], or no instance of the end's
/// type, as [`Reason::EndMisfit`]. Onto the object there already, it changes nothing.
pub fn reconnect(store: &mut Store, l: Obj, end: Obj, o: Obj) -> Result<(), CommandError> {
    if let Some(refused) = end_refusal(store, "object", end, o) {
        return Err(refused);
    }
    if link_ends(store, l).contains(&(end, Some(o))) {
        return Ok(());
    }
    store.transaction(|st| put_end(st, l, end, o)).map_err(fail)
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

/// `uml.link.add`: a link of an association between objects, one at each end, in the package
/// given, else in the package that holds the object at its first end.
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
    Ok(json!({ "id": uuid_of(ctx.doc, l)? }))
}

/// `uml.link.reconnect`: an end of a link, by its place, moved onto another object.
fn link_reconnect(ctx: &mut C<'_>, p: &Params) -> R {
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

/// A link as `uml.link.list` gives it: its id, its association as `{id, name}` and its ends in the
/// association's order, each `{end: {id, name}, object: {id, name}}`, the object null where a file
/// left the end without one.
fn link_json(store: &Store, l: Obj) -> Json {
    let ends: Vec<Json> =
        link_ends(store, l).into_iter().map(|(e, o)| json!({ "end": named_json(store, e), "object": o.map(|o| named_json(store, o)) })).collect();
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
                "association: string; the id of the association it is a link of, binary or n-ary; never an association class, whose link would be an object too, a link object, not supported yet\n",
                "ends: array; the objects at its ends, one for each: each an object's id, or an {id, name} object as the reads give them, in the order of the association's ends; or each an {end, object} item, in any order, end its place among the ends from 0, its id or an {id, name} object, as uml.link.list gives a link's ends; each object an instance of its end's type, or of a classifier specializing it; one object at several ends links it to itself; a qualified end takes no qualifier value\n",
                "package: string?; the id of the package that holds it; left out, the package of the object at its first end"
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
                "end: integer, 0..31; which end, by its place among its association's ends from 0\n",
                "object: string; the id of the object the end moves onto, an instance of the end's type, or of a classifier specializing it; the object there already changes nothing"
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
                "package: string?; the id of a package, whose links are listed in its order; left out, every package's, by package in Models' order, then in each package's order; each link with its id, its association as {id, name} and its ends in the association's order, each {end: {id, name}, object: {id, name}}\n",
                "object: string?; the id of an object; only the links with it at an end are listed"
            ),
            has_packages,
            link_list
        ),
    ]
}
