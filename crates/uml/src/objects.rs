//! Objects (AR-915): an object is UML's InstanceSpecification (UML 2.5.1 §9.9.9) that a package
//! holds and no association classifies, whatever else does, a stereotype included. Three things a
//! model holds are InstanceSpecifications already and none is an object: an enumeration's literal,
//! whose metaclass EnumerationLiteral specializes InstanceSpecification; a stereotype application,
//! which the project's Model holds at its top level, or nothing holds
//! ([`crate::applications::stereotype_of`]); and a link, which an association classifies
//! ([`crate::links`], AR-964). A link of an association class, a link object, is an object too
//! (AR-946). An object is told from each by its metaclass itself, by where it
//! sits and by what classifies it, never by a mark kept beside it.
//!
//! What an object depends on stays while it does (AR-948): a classifier that classifies it is not
//! removed, nor is a property one of its slots holds a value of ([`removal_refusal`]), nor a
//! literal one of its values names ([`named_refusal`]), nor is an association's end moved onto
//! another classifier while a link has an object there ([`retype_refusal`]). The type of an attribute
//! or a qualifier, and any property's bounds and uniqueness, change freely: what an object's values
//! then have wrong is a finding ([`crate::object_findings`], AR-939). Another object its values name
//! is no such thing: removed, it takes those values along, and each slot that leaves without one
//! ([`slots_losing_values`], AR-955). A link's are guarded alike,
//! the association that classifies it and the ends its slots name objects at, and it is named as a
//! link, to be removed first, as `element.remove` removes one (AR-964). An empty slot holds no value
//! to lose, and a slot no instance holds no object's, so either goes with its property
//! ([`removal_refusal`]). A generalization through which alone an instance inherits a feature it
//! sets stays too, and an empty slot of it goes along (AR-940). An InstanceSpecification no package holds
//! that is no stereotype application, as a file may hold one at the Model's top level or in
//! nothing, is guarded as an object is and named as one: UML makes it an instance of its
//! classifiers all the same, and its slots need their features. So are a literal's slots, as a file
//! may give a literal slots, its own values kept out of every count of objects and applications,
//! and it is named as a literal. Each refusal names the objects in store order while at most two
//! are told apart, by different names, and counts them otherwise, the literals the same way when no
//! object stands in the way, and says what to do first: clear an object's value, with
//! `uml.slot.clear` (AR-952), and change a literal's in the file, as no command reaches its slots.
//!
//! The commands (AR-962) add an object to a package, rename, move and reclassify it, and list a
//! package's objects, or a classifier's instances (AR-970); `element.remove` removes one with its
//! slots. An object is named, or anonymous with an empty name, its name told apart, whatever the
//! case, from the other objects of its package alone ([`crate::names`]). Its classifiers are any of
//! the model's [`crate::CLASSIFIERS`], none twice and at most [`MAX_CLASSIFIERS`], parsed once from
//! a call (`classifiers_param`): never a stereotype, which is applied instead, nor an association,
//! whose instance is a link ([`crate::links`]). Reclassified, an object keeps every slot one of its new
//! classifiers still has a feature for; a slot only the classifiers it had have goes with them when
//! empty, and refuses the change while it holds a value (`stranded`). No command reaches a
//! stereotype application through these.
//!
//! An object may specify its value (AR-926): UML's own `InstanceSpecification.specification`
//! (§9.9.9.5), a value specification read and written through [`crate::values`], typed by the
//! first of the object's classifiers whose form reads it, so that its type conforms to one
//! (§9.8.3), and written after `=` in its card's header (§9.8.4, Fig 9.28). A value no classifier's
//! form reads is refused, and so is a reclassification that would leave the value kept a type
//! none of the new classifiers is, unless it reads in one of them (`specification_change`). One a
//! file holds is a finding ([`crate::object_findings::VALUE_TYPE`]).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_diagram::ProjectView;
use archforge_diagram::figure::{CardTitle, TitleClassifier};
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Instance, ObjectsName, Params, Reason, SlotNames, ValueMisfit, Values};
use archforge_mof::{Invalid, Obj, Store, TypeRef, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{check_name, fail, has_packages, id_of, name_of, refuse, set_name, short, text, uuid_of, what, with_article};
use crate::profiles::is_kind;
use crate::reads::Reads;
use crate::slots::{object_type, slottable_features};
use crate::values::{MAX_TEXT, ValueError, ValueForm};
use crate::{
    CLASSIFIER, ENUMERATION_LITERAL, INSTANCE_SPECIFICATION, INTERFACE, PACKAGE, SLOT, STRUCTURAL_FEATURE, instance_specification, instance_value,
    package, slot, typed_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The most objects a refusal names one by one; past it they are counted.
const MAX_NAMED: usize = 2;

/// What to do first with a value an object sets that stands in the way: `uml.slot.clear` clears it.
const CLEARED: Option<&str> = Some("clear it");

/// Whether `o` is an object: an InstanceSpecification, by its metaclass itself, that a package
/// holds and no association classifies, as one classifies a link ([`crate::links::is_link`]).
pub fn is_object<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    crate::links::packaged(store, o) && !crate::links::by_association(store, o)
}

/// Whether what `o` depends on is guarded as an object's is: an InstanceSpecification, an
/// enumeration's literal among them, that is no stereotype application
/// ([`crate::applications::is_application`]), wherever it sits. An object is one, and so are an
/// instance no package holds that no stereotype classifies and a literal, as a file may give either
/// slots.
pub(crate) fn guarded(store: &Store, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(INSTANCE_SPECIFICATION)))
        && !crate::applications::is_application(store, o)
}

/// What a refusal names `o` as: a literal, a link, or else an object.
fn instance_kind(store: &Store, o: Obj) -> Instance {
    if store.class_of(o).ok() == Some(ENUMERATION_LITERAL) {
        Instance::Literal
    } else if crate::links::is_link(store, o) {
        Instance::Link
    } else {
        Instance::Object
    }
}

/// The guarded instances ([`guarded`]) `classifier` classifies, by their metaclass itself: never a
/// literal, whose classifier is the enumeration that holds it.
fn classified_by(store: &Store, classifier: Obj) -> impl Iterator<Item = Obj> + '_ {
    store
        .referring(classifier)
        .filter(|(o, prop)| *prop == instance_specification::CLASSIFIER && store.class_of(*o).ok() == Some(INSTANCE_SPECIFICATION))
        .map(|(o, _)| o)
        .filter(|o| guarded(store, *o))
}

/// An object's slot of a property: the slot and the object that holds it.
struct ObjectSlot {
    slot: Obj,
    object: Obj,
}

/// The slots `feature` defines, each with what holds it, if anything does.
fn defined_by(store: &Store, feature: Obj) -> impl Iterator<Item = (Obj, Option<Obj>)> + '_ {
    store
        .referring(feature)
        .filter(|(s, prop)| *prop == slot::DEFINING_FEATURE && store.class_of(*s).ok() == Some(SLOT))
        .map(|(s, _)| (s, store.container(s).ok().flatten().map(|(holder, _)| holder)))
}

/// The slots of guarded instances ([`guarded`]) that `feature` defines.
fn slots_of(store: &Store, feature: Obj) -> impl Iterator<Item = ObjectSlot> + '_ {
    defined_by(store, feature).filter_map(|(slot, holder)| holder.filter(|o| guarded(store, *o)).map(|object| ObjectSlot { slot, object }))
}

/// The values `slot` holds, in their order, read one by one from the stored list.
pub(crate) fn values_of(store: &Store, slot: Obj) -> impl Iterator<Item = Obj> + '_ {
    store.listed(slot, slot::VALUE).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|v| store.is_alive(*v))
}

/// Whether `slot` holds a value, found without reading the rest.
fn is_set(store: &Store, slot: Obj) -> bool {
    values_of(store, slot).next().is_some()
}

/// The refusal under `key` for `instances`: its objects, else its links, else its literals, one
/// kind to a refusal ([`Instance`]); `said` given them in words, `the objects bob and alice`, `the
/// literal Active` or `3 links`, and how many there are, then what to do first: for objects `first`,
/// when a command does it, as `uml.slot.clear` clears a value (AR-952); for links `remove them`, or
/// `it` for one, as `element.remove` removes a link (AR-964); else, for literals, for instances no
/// package holds and with no `first`, `change them in the file`. `reason` is given their names, while
/// there are at most two told apart, by different names, else none, how many, and their kind. An
/// object is named by its name, or its header when it has none, `: Person`, a link by its text,
/// `don —father/son— jim` (AR-968), and a literal by its name (AR-940). None when there are none.
fn refusal(
    store: &Store,
    key: &str,
    instances: &BTreeSet<Obj>,
    first: Option<&str>,
    said: impl FnOnce(&str, usize) -> String,
    reason: impl FnOnce(Box<[String]>, usize, Instance) -> Reason,
) -> Option<CommandError> {
    let kinds: Vec<(Obj, Instance)> = instances.iter().map(|o| (*o, instance_kind(store, *o))).collect();
    let kind = [Instance::Object, Instance::Link, Instance::Literal].into_iter().find(|k| kinds.iter().any(|(_, i)| i == k))?;
    let named: Vec<Obj> = kinds.into_iter().filter(|(_, i)| *i == kind).map(|(o, _)| o).collect();
    let (one, many) = match kind {
        Instance::Object => ("object", "objects"),
        Instance::Link => ("link", "links"),
        Instance::Literal => ("literal", "literals"),
    };
    let said_as = |o: Obj| match kind {
        Instance::Object => crate::links::object_said(store, o),
        Instance::Link => crate::links::row_text(store, o),
        Instance::Literal => name_of(store, o),
    };
    let names: Vec<String> = named.iter().take(MAX_NAMED.saturating_add(1)).map(|o| said_as(*o)).collect();
    let alike = matches!(names.as_slice(), [a, b] if archforge_mof::same_name(a, b));
    let told = names.len() <= MAX_NAMED && !alike && names.iter().all(|n| !n.is_empty());
    let names = if told { names } else { Vec::new() };
    let count = named.len();
    let on = match count {
        1 if told => format!("the {one} {}", names.join(" and ")),
        _ if told => format!("the {many} {}", names.join(" and ")),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    let them = if count == 1 { "it" } else { "them" };
    let link_objects_alone = kind == Instance::Link && named.iter().all(|o| is_object(store, *o));
    let then = match first {
        Some(first) if link_objects_alone => first.to_string(),
        _ if kind == Instance::Link => format!("remove {them}"),
        Some(first) if named.iter().any(|o| is_object(store, *o)) => first.to_string(),
        _ => format!("change {them} in the file"),
    };
    Some(refuse(key, format!("{}; {then} first", said(&on, count))).because(reason(names.into(), count, kind)))
}

/// The refusal, under `key`, to remove `root` with what it holds, in one removal that takes along
/// `taken`, every element it takes with what that holds, while an object depends on any of it: one
/// it classifies that stays, as `taken` does not hold it, as `Person classifies the objects bob
/// and alice; remove them or change their classifiers first`, as `element.remove` and
/// `uml.object.set` do (AR-940), or a link an association classifies, as `parenthood classifies
/// the link don —father/son— jim; remove it first` (AR-964), typed as
/// [`Reason::ObjectsClassified`]; else one that stays whose slot holds a value of a property
/// `root` holds, as `age is set on the object
/// carol; clear it first`, or a literal, as `code is set on the literal Active; change
/// it in the file first`, typed as [`Reason::ObjectsSet`]. An empty slot refuses nothing, nor does
/// a slot no instance holds, as a hand-edited file may keep one, nor a slot of an object that goes
/// too (AR-962): each goes with its property, so without a refusal it gives those slots of the
/// properties `root` holds that `root` does not hold itself, for the removal to take along before
/// them, as the store would take the property before the slot. Only a classifier is asked what it
/// classifies, and only a structural feature for its slots (AR-948).
pub fn removal_refusal(store: &Store, key: &str, root: Obj, taken: &BTreeSet<Obj>) -> Result<Vec<Obj>, CommandError> {
    let held = archforge_diagram::within(store, root).unwrap_or_default();
    let goes = |o: Obj| taken.contains(&o);
    let classified = |c: Obj| {
        let (values, objects): (BTreeSet<Obj>, BTreeSet<Obj>) =
            classified_by(store, c).filter(|o| !goes(*o)).partition(|o| crate::data_values::is_data_value(store, *o));
        if objects.is_empty() {
            return set_refusal(store, key, values, None, "");
        }
        let name = || name_of(store, c);
        let said = |on: &str, _| format!("{} classifies {on}", name());
        let one = objects.iter().filter(|o| instance_kind(store, **o) == Instance::Object).count() == 1;
        let first = if one { "remove it or change its classifiers" } else { "remove them or change their classifiers" };
        let reason = |objects, count, kind| Reason::ObjectsClassified { name: name().into(), objects, count, kind };
        refusal(store, key, &objects, Some(first), said, reason)
    };
    if let Some(refused) = held.iter().copied().filter(|o| is_kind(store, *o, CLASSIFIER)).find_map(classified) {
        return Err(refused);
    }
    let mut empty = Vec::new();
    for p in held.iter().copied().filter(|o| is_kind(store, *o, STRUCTURAL_FEATURE)) {
        let (set, idle): (Vec<ObjectSlot>, Vec<ObjectSlot>) = slots_of(store, p).partition(|s| is_set(store, s.slot));
        let (going, staying): (Vec<ObjectSlot>, Vec<ObjectSlot>) = set.into_iter().partition(|s| goes(s.object));
        if let Some(refused) = set_refusal(store, key, staying.iter().map(|s| s.object).collect(), Some(&name_of(store, p)), "") {
            return Err(refused);
        }
        empty.extend(idle.into_iter().map(|s| s.slot));
        empty.extend(going.into_iter().filter(|s| !store.contains(root, s.object)).map(|s| s.slot));
        empty.extend(defined_by(store, p).filter(|(_, holder)| holder.is_none()).map(|(s, _)| s));
    }
    Ok(empty)
}

/// The refusal, under `key`, while `instances` set `field`, or, with none given, are values of a data
/// type that goes, as `age is set on the object carol; clear it first`, `why` said after the instances
/// where it is not plain, as `, which would no longer inherit it`, typed as
/// [`Reason::ObjectsSet`] ([`refusal`]). A data value among them is said by what holds it
/// ([`crate::data_values::held_at`]): while none is an object, a link or a literal, the holder of the
/// first data value and of each at the same place, with the fields down to it, `address.street is set on
/// the object ann`. None when there are none.
fn set_refusal(store: &Store, key: &str, instances: BTreeSet<Obj>, field: Option<&str>, why: &str) -> Option<CommandError> {
    let (values, plain): (BTreeSet<Obj>, BTreeSet<Obj>) = instances.into_iter().partition(|o| crate::data_values::is_data_value(store, *o));
    let (name, objects) = match (plain.is_empty(), field) {
        (false, Some(field)) => (field.to_string(), plain),
        _ => {
            let at: Vec<(Obj, String)> = values.iter().filter_map(|o| crate::data_values::held_at(store, *o)).collect();
            let (_, first) = at.first()?;
            let holders = at.iter().filter(|(_, fields)| fields == first).map(|(holder, _)| *holder).collect();
            (field.map_or_else(|| first.clone(), |field| format!("{first}.{field}")), holders)
        }
    };
    let said = |on: &str, _| format!("{name} is set on {on}{why}");
    refusal(store, key, &objects, CLEARED, said, |objects, count, kind| Reason::ObjectsSet { name: name.as_str().into(), objects, count, kind })
}

/// The refusal to take away, in one removal that takes along `taken`, a literal a value in an
/// object's slot names while the object stays, as `taken` does not hold it, whatever classifies the
/// object: the value would go with what it names. It names the first literal taken that an instance
/// other than a literal names, else the first a literal names, stopping at the first, the property
/// of the first slot found naming it and the instances whose slot of that property names it, as
/// `the object alice sets status to Active; clear it first`, or, when no object does,
/// `the literal Active sets next to Retired; change it in the file first`, typed as
/// [`Reason::ObjectsName`]; a data value's slot by the path from what holds it, `address.status` set on
/// the object ann (AR-949). Never a stereotype's value, which
/// [`crate::applications::literal_refusal`] keeps, nor an object, which takes the values naming it
/// along ([`slots_losing_values`], AR-955).
pub fn named_refusal(store: &Store, taken: &BTreeSet<Obj>) -> Option<CommandError> {
    let stays = |o: Obj| guarded(store, o) && !taken.contains(&o);
    let naming = |l: Obj| {
        store.referring(l).filter(|(_, prop)| *prop == instance_value::INSTANCE).filter_map(move |(v, _)| {
            let (s, _) = store.container(v).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE)?;
            let (object, _) = store.container(s).ok().flatten()?;
            let property = name_of(store, store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?);
            let at = stays(object).then(|| crate::data_values::held_at(store, object)).flatten();
            let (property, object) = at.map_or((property.clone(), object), |(top, fields)| (format!("{fields}.{property}"), top));
            stays(object).then_some((property, object))
        })
    };
    let mut found = None;
    for l in taken.iter().copied().filter(|l| store.class_of(*l).ok() == Some(ENUMERATION_LITERAL)) {
        if let Some((p, _)) = naming(l).find(|(_, o)| instance_kind(store, *o) != Instance::Literal) {
            found = Some((l, p));
            break;
        }
        found = found.or_else(|| naming(l).next().map(|(p, _)| (l, p)));
    }
    let (named, property) = found?;
    let objects = naming(named).filter(|(p, _)| *p == property).map(|(_, o)| o).collect();
    let named = name_of(store, named);
    let said = |on: &str, n: usize| format!("{on} {} {property} to {named}", if n == 1 { "sets" } else { "set" });
    let reason = |objects, count, kind| {
        Reason::ObjectsName(Box::new(ObjectsName { named: named.as_str().into(), property: property.as_str().into(), objects, count, kind }))
    };
    refusal(store, "ids", &objects, CLEARED, said, reason)
}

/// The refusal, under `key`, to take away the generalizations `gone`, in one removal that takes
/// along `taken`, while an instance that stays sets a feature it has only through them (AR-940): a
/// slot's feature is one its classifiers have, owned or inherited (UML 2.5.1 §9.9.9,
/// `defining_feature`). Only the instances of a classifier at or below a generalization that goes
/// are asked, an object by its classifiers and a literal by its enumeration, as
/// [`crate::slots::slottable_features`] gives them before and [`crate::slots::slottable_without`]
/// after. It names the instances that set the first such feature, as `age is set on the
/// object carol, which would no longer inherit it; clear it first`, typed as [`Reason::ObjectsSet`], a
/// data value said by its holder ([`set_refusal`], AR-949).
/// Without a refusal it gives such slots that are empty, for the removal to take along, as
/// reclassifying an object does. A feature that goes itself is [`removal_refusal`]'s.
pub(crate) fn inheritance_refusal(store: &Store, key: &str, gone: &BTreeSet<Obj>, taken: &BTreeSet<Obj>) -> Result<Vec<Obj>, CommandError> {
    let (mut below, mut open) = (BTreeSet::new(), gone.iter().filter_map(|g| holder(store, *g)).collect::<Vec<Obj>>());
    while let Some(c) = open.pop() {
        if below.insert(c) {
            open.extend(crate::relations::specializations(store, c).into_iter().map(|(_, specific)| specific));
        }
    }
    let mut instances: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
    for c in below {
        instances.extend(classified_by(store, c).map(|o| (o, classifiers_of(store, o))));
        let literals = store.list(c, crate::enumeration::OWNED_LITERAL).unwrap_or_default();
        instances.extend(literals.iter().filter_map(Value::as_ref).filter(|l| guarded(store, *l)).map(|l| (l, vec![c])));
    }
    let (mut stranded, mut empty): (BTreeMap<Obj, BTreeSet<Obj>>, Vec<Obj>) = (BTreeMap::new(), Vec::new());
    for (o, classifiers) in instances.into_iter().filter(|(o, _)| !taken.contains(o)) {
        let had = slottable_features(store, &classifiers);
        let has = crate::slots::slottable_without(store, &classifiers, gone);
        for s in slots(store, o) {
            let Some(f) = crate::slots::feature_of(store, s).filter(|f| !taken.contains(f) && had.contains(f) && !has.contains(f)) else { continue };
            if is_set(store, s) {
                stranded.entry(f).or_default().insert(o);
            } else {
                empty.push(s);
            }
        }
    }
    if let Some((f, instances)) = stranded.into_iter().next()
        && let Some(first) = instances.first().copied()
        && let Some(refused) =
            set_refusal(store, key, instances, Some(&crate::slots::listed_name(store, first, f)), ", which would no longer inherit it")
    {
        return Err(refused);
    }
    Ok(empty)
}

/// The values that name any of `taken`, each with what it names, an object, a link or a literal:
/// what a removal of `taken` takes along first, wherever they sit, as an InstanceValue needs its
/// instance (UML 2.5.1 §9.9.10). They sit in the slots of objects, links, literals and stereotype
/// applications, and in attributes' defaults.
pub(crate) fn naming(store: &Store, taken: impl IntoIterator<Item = Obj>) -> Vec<(Obj, Obj)> {
    let naming = |named: Obj| store.referring(named).filter(|(_, prop)| *prop == instance_value::INSTANCE).map(move |(v, _)| (v, named));
    taken.into_iter().flat_map(naming).collect()
}

/// The slot that holds the value `v`, none for a value elsewhere, such as an attribute's default.
pub(crate) fn slot_holding(store: &Store, v: Obj) -> Option<Obj> {
    store.container(v).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE).map(|(s, _)| s)
}

/// Destroys the value `v`, and the slot it leaves without one, as a feature without a value has no
/// slot (AR-955), each with the data value it names ([`crate::data_values::destroy`]). It gives how
/// many elements went.
pub(crate) fn destroy_value(store: &mut Store, v: Obj) -> Result<usize, Invalid> {
    let slot = slot_holding(store, v);
    let gone = crate::data_values::destroy(store, v)?;
    match slot.filter(|s| values_of(store, *s).next().is_none()) {
        Some(s) => Ok(gone + crate::data_values::destroy(store, s)?),
        None => Ok(gone),
    }
}

/// The slots that lose a value as `objs` are removed together and would stay otherwise, each with how
/// many it loses (AR-955): those whose values name (`naming`) an object or a link the removal takes,
/// as an object takes itself, and a package with no parent every object it holds. A slot of something
/// that goes too, as a link at the object or an application on what goes, is never among them. None for
/// a nested package, which hands its objects up, nor for a literal, which the values naming it keep
/// ([`named_refusal`]).
pub fn slots_losing_values(store: &Store, objs: &[Obj]) -> Vec<(Obj, usize)> {
    let taken = crate::commands::taken_with(store, objs);
    let named = taken.iter().copied().filter(|o| store.class_of(*o).ok() == Some(INSTANCE_SPECIFICATION));
    let mut out = std::collections::BTreeMap::new();
    for (v, _) in naming(store, named) {
        let Some(s) = slot_holding(store, v).filter(|s| !taken.contains(s)) else { continue };
        let on = holder(store, s).and_then(|holder| crate::profiles::element_of(store, holder));
        if !on.is_some_and(|e| taken.contains(&e)) {
            *out.entry(s).or_insert(0) += 1;
        }
    }
    out.into_iter().collect()
}

/// The refusal, under `key`, of the association's end `property` moved onto the classifier `ty` while
/// a link has an object there, as `son is set on 2 links; remove them first`, or an object or a
/// literal sets it, as a file may have one do, typed as [`Reason::ObjectsSet`]. None when it keeps its
/// classifier or nothing sets it.
pub fn retype_refusal(store: &Store, key: &str, property: Obj, ty: Option<Obj>) -> Option<CommandError> {
    let typed = store.get(property, typed_element::TYPE).ok().and_then(|v| v.as_ref()).filter(|t| store.is_alive(*t));
    if ty == typed {
        return None;
    }
    let setting = slots_of(store, property).filter(|s| is_set(store, s.slot)).map(|s| s.object).collect();
    let name = name_of(store, property);
    let said = |on: &str, _| format!("{name} is set on {on}");
    refusal(store, key, &setting, CLEARED, said, |objects, count, kind| Reason::ObjectsSet { name: name.as_str().into(), objects, count, kind })
}

// The commands (AR-962).

/// The most classifiers an object has.
pub const MAX_CLASSIFIERS: usize = 32;

/// Why a command that changes an object is not available.
pub const NO_OBJECTS: &str = "There is no object yet.";

/// The objects `package` holds, in its order, never a link.
pub fn objects(store: &Store, package: Obj) -> Vec<Obj> {
    crate::commands::members(store, package, package::PACKAGED_ELEMENT, INSTANCE_SPECIFICATION)
        .into_iter()
        .filter(|o| !crate::links::by_association(store, *o))
        .collect()
}

/// The objects `classifier` classifies itself (AR-970), never a specializing classifier's, a
/// stereotype application or a literal, found from its referrers, in the order Models lists them.
pub fn instances_of(store: &Store, classifier: Obj) -> Vec<Obj> {
    in_models_order(store, &classified_by(store, classifier).filter(|o| is_object(store, *o)).collect())
}

/// `found`, objects or links that packages hold, in the order Models lists them: by package
/// ([`crate::commands::all_packages`]), then in each package's order. Those of a package that walk
/// misses, as a file may give a profile objects, come last.
pub(crate) fn in_models_order(store: &Store, found: &BTreeSet<Obj>) -> Vec<Obj> {
    if found.is_empty() {
        return Vec::new();
    }
    let mut holders: BTreeSet<Obj> = found.iter().filter_map(|o| holder(store, *o)).collect();
    let mut packages: Vec<Obj> = crate::commands::all_packages(store).into_iter().filter(|p| holders.remove(p)).collect();
    packages.extend(holders);
    let held = |p: Obj| crate::commands::members(store, p, package::PACKAGED_ELEMENT, INSTANCE_SPECIFICATION);
    packages.into_iter().flat_map(held).filter(|o| found.contains(o)).collect()
}

/// Whether an object of the classifiers `classifiers` is an instance of `ty`: what a link's end and
/// an object's slot typed by `ty` take. One of them is `ty`, or specializes it at any depth. An
/// interface has no direct instances (UML 2.5.1 §10.4.3), so an object is an instance of one too
/// when one of its classifiers realizes it, or an interface specializing it, itself or through a
/// classifier it specializes. A classifier that substitutes for another, as a file may have it, counts
/// as that one, since its instances may stand wherever the other's are expected (§9.9.22). A circle of
/// them, as a file may hold one, is walked once.
pub(crate) fn instance_of(store: &Store, classifiers: &[Obj], ty: Obj) -> bool {
    let realized = store.class_of(ty).ok() == Some(INTERFACE);
    let (mut seen, mut open) = (BTreeSet::new(), classifiers.to_vec());
    while let Some(c) = open.pop() {
        if c == ty {
            return true;
        }
        if seen.insert(c) {
            open.extend(crate::relations::generals(store, c));
            open.extend(crate::relations::substituted(store, c));
            if realized {
                open.extend(crate::relations::contracts(store, c));
            }
        }
    }
    false
}

/// The classifiers `o` is an instance of, in its order.
pub fn classifiers_of<S: Reads + ?Sized>(store: &S, o: Obj) -> Vec<Obj> {
    store.list(o, instance_specification::CLASSIFIER).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|c| store.is_alive(*c)).collect()
}

/// An object's title, as its card's header draws it (UML 2.5.1 §9.8.4): its name and its
/// classifiers in their order, an abstract one slanted.
pub fn title<S: Reads + ?Sized>(store: &S, o: Obj) -> CardTitle {
    let name = |o: Obj| crate::figures::shared_name(store, o).map(|n| n.to_string()).unwrap_or_default();
    let classifiers = classifiers_of(store, o).into_iter();
    let classifiers = classifiers.map(|c| TitleClassifier { name: name(c), slanted: crate::figures::is_abstract(store, c) }).collect();
    CardTitle::Instance { name: name(o), classifiers, value: None }
}

/// The value specification the object `o` specifies its value by (UML 2.5.1 §9.9.9.5), none for
/// none.
pub fn specification<S: Reads + ?Sized>(store: &S, o: Obj) -> Option<Obj> {
    store.get(o, instance_specification::SPECIFICATION).ok().and_then(|v| v.as_ref()).filter(|v| store.is_alive(*v))
}

/// The value the object `o` specifies, as its card's header writes it after `=` (AR-926): as a slot
/// of one value writes it ([`slot_text`]), `"S. Crown Street"`, on one line, no more of it read once
/// it holds `chars` characters; none for none.
pub fn value_words(store: &Store, o: Obj, chars: usize) -> Option<String> {
    let v = specification(store, o)?;
    let shown = crate::values::show_within(store, v, chars.saturating_mul(2));
    Some(one_line(&as_written(store, v, &shown, false)).into_owned())
}

/// An object as its row in Models and its card's header say it: [`title`] as one line,
/// `don : Person`, `jim : Person, Employee`; anonymous, `: Person`, and `:` with no classifier
/// either; named and unclassified, its name alone, `don`.
pub fn header(store: &Store, o: Obj) -> String {
    title(store, o).text().into_owned()
}

/// The slots the object `o` holds, in its order.
pub fn slots(store: &Store, o: Obj) -> Vec<Obj> {
    store.list(o, instance_specification::SLOT).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|s| store.is_alive(*s)).collect()
}

/// The object that holds the slot `s`, none for anything else, a stereotype application's slot
/// among them.
pub fn object_of(store: &Store, s: Obj) -> Option<Obj> {
    let (holder, prop) = store.container(s).ok().flatten()?;
    (prop == instance_specification::SLOT && is_object(store, holder)).then_some(holder)
}

/// Each slot of `named` by what holds it and its feature, `don.age`: an object by its name, or its
/// header when it has none, `: Person`; a link by its text in Models, a literal by its name, a
/// stereotype application by its stereotype and its element, `«Entity» Order.owner`, and a data value
/// by what holds it, `ann.address.street` (AR-949). The feature goes
/// with its owners where its holder has a slot for another of its name. A slot that still reads as
/// another, or whose holder reads as another of `beside`, the objects it is seen with, as two without
/// a name do, has its id after. A holder's slots are read once, however many of them are named.
pub fn slot_names(store: &Store, named: &BTreeSet<Obj>, beside: &BTreeSet<Obj>) -> BTreeMap<Obj, String> {
    let feature_of = |s: Obj| store.get(s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()).filter(|f| store.is_alive(*f));
    let top_said = |o: Obj| match crate::applications::stereotype_of(store, o) {
        Some(stereotype) => {
            let element = crate::profiles::element_of(store, o).map(|e| name_of(store, e)).unwrap_or_default();
            format!("«{}» {element}", name_of(store, stereotype)).trim_end().to_string()
        }
        None if crate::links::is_link(store, o) => crate::links::row_text(store, o),
        None => crate::links::object_said(store, o),
    };
    let holder_said = |o: Obj| crate::data_values::path(store, o, &top_said);
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    beside.iter().for_each(|o| *seen.entry(holder_said(*o)).or_default() += 1);
    let mut holders: BTreeMap<Obj, (String, BTreeMap<Obj, String>)> = BTreeMap::new();
    let said = |s: Obj| {
        let Some(o) = holder(store, s) else { return (s, String::new()) };
        let (held_by, features) = holders.entry(o).or_insert_with(|| {
            let features = slots(store, o).into_iter().filter_map(feature_of).collect();
            let mut names = told_apart(store, features, usize::MAX);
            // A link's end by the name its card and `uml.slot.list` give it (AR-946).
            for (f, name) in &mut names {
                if crate::links::is_end_of(store, o, *f) {
                    *name = crate::links::end_name(store, *f);
                }
            }
            (holder_said(o), names)
        });
        let feature = feature_of(s).and_then(|f| features.get(&f)).map_or("", String::as_str);
        (s, format!("{held_by}.{feature}"))
    };
    let mut names: BTreeMap<Obj, String> = named.iter().copied().map(said).collect();
    for (s, name) in &mut names {
        let held_by = holder(store, *s).filter(|o| beside.contains(o)).map(holder_said);
        if held_by.and_then(|o| seen.get(&o)).is_some_and(|n| *n > 1) {
            *name = format!("{name} {}", uuid_of(store, *s).unwrap_or_default());
        }
    }
    with_ids(store, &mut names);
    names
}

/// The most characters a card writes of a feature's name, and of its owners' together, where it says
/// them both, so the attribute and its value stay in the row.
const NAME_APART: usize = 40;

/// What a row of `chars` characters ([`slot_words`]) says the feature of each slot among `held` as, none
/// where each reads by its own name. One that reads as another's, of one name or of two cut to the same, is
/// told apart ([`told_apart`]), `Person::age`, cut to [`NAME_APART`], and has its id after where its row
/// would still read as another's. A card asks this every frame, so no name is copied before two read alike
/// but one that is cut.
pub(crate) fn named_apart(store: &Store, held: &[Obj], chars: usize) -> BTreeMap<Obj, String> {
    let feature_of = |s: Obj| crate::slots::feature_of(store, s).filter(|f| store.is_alive(*f));
    let mut by_name: BTreeMap<Arc<str>, BTreeSet<Obj>> = BTreeMap::new();
    for f in held.iter().filter_map(|s| feature_of(*s)) {
        // One without a name, as a file may give an association's end, reads as any other without one.
        let name = crate::figures::shared_name(store, f).unwrap_or_default();
        let name = match in_row(&name, chars / 2) {
            Cow::Borrowed(_) => name,
            Cow::Owned(said) => said.into(),
        };
        by_name.entry(name).or_default().insert(f);
    }
    if by_name.values().all(|f| f.len() < 2) {
        return BTreeMap::new();
    }
    let mut said = BTreeMap::new();
    for (name, features) in by_name {
        if features.len() > 1 {
            said.extend(told_apart(store, features, NAME_APART));
        } else {
            said.extend(features.into_iter().map(|f| (f, name.to_string())));
        }
    }
    with_ids(store, &mut said);
    held.iter().filter_map(|s| Some((*s, said.get(&feature_of(*s)?)?.clone()))).collect()
}

/// What each slot of the object `o` is called where its feature's own name does not say it, among
/// `held`, all its slots: an end of a link object by its name, its role or else its type's, `Person 1`
/// (AR-946), and a feature that shares its name with another of the object's by its owners' names too
/// ([`named_apart`]). The one name a slot has wherever it is said of its object, its card's row, its path,
/// Properties and a notice, for one slot by [`row_name`]; told among every slot, never those one card
/// lists, so a slot drawn as a path renames no other (AR-951).
pub(crate) fn row_names(store: &Store, o: Obj, held: &[Obj]) -> BTreeMap<Obj, String> {
    let mut names = named_apart(store, held, ROW_CHARS);
    if crate::links::is_link(store, o) {
        for s in held {
            if let Some(f) = crate::slots::feature_of(store, *s).filter(|f| crate::links::is_end_of(store, o, *f)) {
                names.insert(*s, in_row(&crate::links::end_name(store, f), ROW_CHARS / 2).into_owned());
            }
        }
    }
    names
}

/// What the slot `s` is called where it is said of its object: as `row_names` gives it, else its
/// feature's own name, cut as a row cuts it. A path asks it every frame, so the names of all the slots are
/// worked out only where another's feature reads by the same name, or its own may be what one told apart
/// reads by, and for an end.
pub fn row_name(store: &Store, s: Obj) -> String {
    let feature_of = |s: Obj| crate::slots::feature_of(store, s);
    let name_of = |f: Obj| crate::figures::shared_name(store, f).unwrap_or_default();
    let Some(f) = feature_of(s) else { return String::new() };
    let name = name_of(f);
    let own = in_row(&name, ROW_CHARS / 2);
    let Some(o) = holder(store, s) else { return own.into_owned() };
    let held = slots(store, o);
    let alike = |other: Obj| other != f && in_row(&name_of(other), ROW_CHARS / 2) == own;
    if own.contains("::") || held.iter().filter_map(|s| feature_of(*s)).any(alike) || crate::links::is_end_of(store, o, f) {
        return row_names(store, o, &held).remove(&s).unwrap_or_else(|| own.into_owned());
    }
    own.into_owned()
}

/// How many characters a card's row reads to write one: one more than it holds, so that one written
/// shorter reads as cut.
pub(crate) const ROW_CHARS: usize = crate::figures::MAX_ROW.saturating_add(1);

/// Each of `features` by its name behind as few of its owners' as tell it from the others, `age`,
/// `Person::age`, `Shop::Person::age`, or behind all where none do, as a file may have it. Whole names
/// are compared, shared and not copied; only then is each written, its own name and its owners' together
/// each by its start and its end when longer than `each` characters.
fn told_apart(store: &Store, features: BTreeSet<Obj>, each: usize) -> BTreeMap<Obj, String> {
    let below_the_model = |o: &Obj| store.class_of(*o).ok() != Some(archforge_core::MODEL);
    let owner = |o: Obj| store.container(o).ok().flatten().map(|(owner, _)| owner).filter(below_the_model);
    let shared = |o: Obj| crate::figures::shared_name(store, o).unwrap_or_default();
    let written = |path: &[Arc<str>]| {
        let Some((own, owners)) = path.split_first() else { return String::new() };
        // The start and the end of them all are within the start and the end of each.
        let owners =
            owners.iter().rev().filter(|name| !name.is_empty()).map(|name| in_row(name, each.saturating_mul(2))).collect::<Vec<_>>().join("::");
        let between = if owners.is_empty() { "" } else { "::" };
        format!("{}{between}{}", shortened(&owners, each), in_row(own, each))
    };
    let mut out = BTreeMap::new();
    // Those not told apart yet: each with the names that say it, its own first, and the owner to say next.
    let mut alike: Vec<(Obj, Vec<Arc<str>>, Option<Obj>)> = features.into_iter().map(|f| (f, vec![shared(f)], owner(f))).collect();
    while !alike.is_empty() {
        let mut times: BTreeMap<Vec<Arc<str>>, usize> = BTreeMap::new();
        alike.iter().for_each(|(_, path, _)| *times.entry(path.clone()).or_default() += 1);
        for (f, mut path, next) in std::mem::take(&mut alike) {
            match next.filter(|_| times.get(&path).is_some_and(|n| *n > 1)) {
                Some(o) => {
                    path.push(shared(o));
                    alike.push((f, path, owner(o)));
                }
                None => drop(out.insert(f, written(&path))),
            }
        }
    }
    out
}

/// Puts the id of each element after its label in `said` where another's label is the same.
fn with_ids(store: &Store, said: &mut BTreeMap<Obj, String>) {
    let mut times: BTreeMap<String, usize> = BTreeMap::new();
    said.values().for_each(|label| *times.entry(label.clone()).or_default() += 1);
    for (o, label) in said {
        if times.get(label).is_some_and(|n| *n > 1) {
            *label = format!("{label} {}", uuid_of(store, *o).unwrap_or_default()).trim_start().to_string();
        }
    }
}

/// `name` as a row writes it, on one line ([`one_line`]) and in at most `most` characters and an ellipsis
/// ([`shortened`]), however long it is: borrowed where it is written as it stands.
pub(crate) fn in_row(name: &str, most: usize) -> Cow<'_, str> {
    match shortened(name, most.saturating_mul(2)) {
        Cow::Borrowed(name) => match one_line(name) {
            Cow::Borrowed(name) => shortened(name, most),
            Cow::Owned(name) => Cow::Owned(shortened(&name, most).into_owned()),
        },
        Cow::Owned(name) => Cow::Owned(shortened(&one_line(&name), most).into_owned()),
    }
}

/// `name`, or its start and its end about an ellipsis when it has more than `most` characters.
fn shortened(name: &str, most: usize) -> Cow<'_, str> {
    if name.chars().nth(most).is_none() {
        return Cow::Borrowed(name);
    }
    let half = most / 2;
    let from = name.char_indices().rev().take(half).last().map_or(name.len(), |(at, _)| at);
    Cow::Owned(name.chars().take(half).chain(['…']).chain(name.get(from..).unwrap_or_default().chars()).collect())
}

/// A slot as its row in Models, search and a comparison say it: its feature's name, ` = `, then
/// its values in their order as a card writes each ([`crate::values::show`]), joined by `, `:
/// `name = "Don"`, `scores = 3, 5`. Within one of several, a `, ` outside quotes is written `\, ` and a
/// `\` right before a quote twice; the text `null` of no quotes is `\null`, and text of no String that
/// starts with a quote has a `\` before it. A slot without a value ends at `=`. A line break in it is
/// written `↵`, so it is one line.
pub fn slot_text(store: &Store, s: Obj) -> String {
    // A link's end by its name, its role or else its type's, `Person 1 = don` (AR-946).
    let link = store.container(s).ok().flatten().map(|(l, _)| l);
    let end = crate::slots::feature_of(store, s).filter(|f| link.is_some_and(|l| crate::links::is_end_of(store, l, *f)));
    let named = end.map(|f| crate::links::end_name(store, f));
    slot_words(store, s, named.as_deref(), false, false, usize::MAX, &|_| false).0
}

/// [`slot_text`] with what an object's card adds (UML 2.5.1 §9.8.4): `^` before an `inherited`
/// feature, ` : Type` after a `typed` one that has a type, `^age : Integer = 42`, and the feature as
/// `named` where its own name does not tell it apart ([`named_apart`]), and without the values
/// `left_out`, as a diagram's card leaves those it draws as paths ([`crate::slot_paths`]). Once it holds
/// `chars` characters no further value is read, nor more of a name or a string, so a row cut shorter
/// writes the same. Gives with it how many bytes are before ` = `.
pub(crate) fn slot_words(
    store: &Store,
    s: Obj,
    named: Option<&str>,
    inherited: bool,
    typed: bool,
    chars: usize,
    left_out: &dyn Fn(Obj) -> bool,
) -> (String, usize) {
    // A break of two characters is written as one, so twice as many are read: cut there, the row is still
    // longer than `chars` and reads as cut.
    let read = chars.saturating_mul(2);
    let feature = store.get(s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()).filter(|f| store.is_alive(*f));
    let ty = feature.filter(|_| typed).and_then(|f| crate::figures::type_name(store, f));
    let mut text = if inherited { String::from("^") } else { String::new() };
    let own = feature.filter(|_| named.is_none()).and_then(|f| crate::figures::shared_name(store, f));
    // A name of any length leaves its value room: at most half the row, and its type a quarter.
    if let Some(name) = named {
        text.push_str(name);
    } else if let Some(name) = own {
        text.push_str(&in_row(&name, chars / 2));
    }
    if let Some(ty) = ty {
        text.push_str(&format!(" : {}", in_row(&ty, chars / 4)));
    }
    let value_at = text.len();
    text.push_str(" =");
    let mut written = text.chars().count();
    let several = values_of(store, s).nth(1).is_some() || feature.is_none_or(|f| crate::modifiers::bounds(store, f).1 != Some(1));
    for (at, v) in values_of(store, s).filter(|v| !left_out(*v)).enumerate() {
        if written >= read {
            break;
        }
        let shown = crate::values::show_within(store, v, read.saturating_sub(written));
        let shown = as_written(store, v, &shown, several);
        let value = format!("{}{shown}", if at == 0 { " " } else { ", " });
        written = written.saturating_add(value.chars().count());
        text.push_str(&one_line(&value));
    }
    (text, value_at)
}

/// The value `v`, `shown` as a card writes it ([`crate::values::show`]), as a row writes it, alone
/// or one of `several`: a String's quotes say where it ends, and that it is no null, so the text
/// `null` of no quotes is `\null`, and text of no String that starts with a quote has a `\` before
/// it; within several, a `, ` of its own is told from theirs ([`in_list`], [`quoted_in_list`]). A data
/// value is written as it is, as its parentheses say where it ends (AR-949).
fn as_written<'a>(store: &Store, v: Obj, shown: &'a str, several: bool) -> Cow<'a, str> {
    match store.class_of(v).ok() {
        Some(crate::LITERAL_STRING) if several => quoted_in_list(shown),
        Some(crate::LITERAL_STRING | crate::LITERAL_NULL) => Cow::Borrowed(shown),
        _ if crate::data_values::named_by(store, v).is_some() => Cow::Borrowed(shown),
        _ if shown.trim_start_matches('\\') == "null" => Cow::Owned(format!("\\{shown}")),
        _ => {
            let one = if several { in_list(shown) } else { Cow::Borrowed(shown) };
            if shown.trim_start_matches('\\').starts_with('"') { Cow::Owned(format!("\\{one}")) } else { one }
        }
    }
}

/// `text` as one value of several: a `, ` of its own is written `\, `, and a `\` right before that or at
/// its end twice, so it never reads as two.
fn in_list(text: &str) -> Cow<'_, str> {
    if !text.contains(", ") && !text.ends_with('\\') {
        return Cow::Borrowed(text);
    }
    let slashes = |part: &str| part.chars().rev().take_while(|c| *c == '\\').count();
    let parts: Vec<String> = text.split(", ").map(|part| format!("{part}{}", "\\".repeat(slashes(part)))).collect();
    Cow::Owned(parts.join("\\, "))
}

/// The String `shown` in its quotes as one value of several: a `\` of its own right before a quote is
/// written twice, so the quote that ends it never reads as one within it.
fn quoted_in_list(shown: &str) -> Cow<'_, str> {
    if !shown.contains("\\\"") {
        return Cow::Borrowed(shown);
    }
    let last = shown.len().saturating_sub(1);
    let (mut out, mut slashes) = (String::with_capacity(shown.len()), 0_usize);
    for (at, c) in shown.char_indices() {
        if c == '"' {
            // The `\` right before a quote within the text is the one that writes it.
            let own = if at == last { slashes } else { slashes.saturating_sub(1) };
            out.extend(std::iter::repeat_n('\\', own));
        }
        out.push(c);
        slashes = if c == '\\' { slashes + 1 } else { 0 };
    }
    Cow::Owned(out)
}

/// `text` on one line: a line break, of one character or of two, is written `↵`, and a `↵` of the text
/// itself `\↵`. A `\` right before either is written twice, so no two texts read alike but for which
/// characters break their lines.
fn one_line(text: &str) -> Cow<'_, str> {
    if !text.contains(['\n', '\r', '↵']) {
        return Cow::Borrowed(text);
    }
    let (mut out, mut slashes) = (String::with_capacity(text.len()), 0);
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let own = usize::from(c == '↵');
        match c {
            '\r' if rest.peek() == Some(&'\n') => continue,
            '\n' | '\r' | '↵' => {
                out.extend(std::iter::repeat_n('\\', slashes + own));
                out.push('↵');
            }
            _ => out.push(c),
        }
        slashes = if c == '\\' { slashes + 1 } else { 0 };
    }
    Cow::Owned(out)
}

/// Available while the model holds an object, else [`NO_OBJECTS`].
pub(crate) fn has_objects(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_object(f.doc, o)) { Ok(()) } else { Err(NO_OBJECTS) }
}

/// What holds `o`.
fn holder(store: &Store, o: Obj) -> Option<Obj> {
    store.container(o).ok().flatten().map(|(p, _)| p)
}

/// The refusal, under `key`, of `o` as an object's classifier, none for one of the model's
/// [`crate::CLASSIFIERS`], an abstract one and a built-in type among them: a template parameter's
/// own classifier, typed as [`Reason::ParameterElement`]; a UML metaclass, typed as
/// [`Reason::UmlOwn`]; and an element of another kind, typed as [`Reason::ClassifiesNoObject`], a
/// stereotype, which is applied instead, and an association, whose instance is a link
/// ([`crate::links`]), each said in its own words.
fn classifier_refusal(store: &Store, key: &str, o: Obj) -> Option<CommandError> {
    if let Some((said, reason)) = crate::templates::parameter_element_why(store, o) {
        return Some(refuse(key, said).because(reason));
    }
    if let Some(refused) = crate::profiles::library_refusal(store, key, o) {
        return Some(refused);
    }
    if store.class_of(o).is_ok_and(crate::is_classifier) {
        return None;
    }
    let (name, kind) = (crate::applications::name_or_id(store, o), what(store, o));
    let said = match kind {
        "stereotype" => format!("{name} is a stereotype, which is applied to an element (uml.stereotype.apply) and classifies no object"),
        "association" => format!("{name} is an association; an object of it is a link, which uml.link.add makes between objects"),
        _ => format!(
            "{name} is {}; an object's classifiers are classes, interfaces, data types, enumerations, primitive types and association classes",
            with_article(kind)
        ),
    };
    Some(refuse(key, said).because(Reason::ClassifiesNoObject { name: name.into(), kind }))
}

/// The live element `id` names, under `key`; an id that is none, or names nothing live, typed as
/// [`Reason::NoElement`].
pub(crate) fn element_named(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let none = |said: String| refuse(key, said).because(Reason::NoElement { id: short(id) });
    let Some(uuid) = Uuid::parse(id) else { return Err(none(format!("{:?} is not an id", short(id)))) };
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| none(format!("there is no element {}", short(id))))
}

/// The classifier an object may have that `id` names, under `key` ([`element_named`],
/// [`classifier_refusal`]).
fn classifier_named(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let o = element_named(store, key, id)?;
    classifier_refusal(store, key, o).map_or(Ok(o), Err)
}

/// The classifiers under `key`, none when it is left out: an array of at most [`MAX_CLASSIFIERS`]
/// items, each a classifier's id as text, or an object with its `id` as the reads give them
/// (`{id, name}`), named once, each one an object may have ([`classifier_refusal`]). Every refusal
/// is typed.
fn classifiers_param(store: &Store, p: &Params, key: &str) -> Result<Option<Vec<Obj>>, CommandError> {
    let Some(items) = p.get(key).and_then(Json::as_array) else { return Ok(None) };
    if items.len() > MAX_CLASSIFIERS {
        let most = Reason::TooMany { kind: "classifier", max: MAX_CLASSIFIERS };
        return Err(refuse(key, format!("an object has at most {MAX_CLASSIFIERS} classifiers; {} were given", items.len())).because(most));
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if let Some(extra) = item.as_object().and_then(|o| o.keys().find(|k| *k != "id" && *k != "name")) {
            let said = format!("{} is not a key of a classifier here; an object holds id and name", short(extra));
            return Err(refuse(key, said).because(Reason::NotAnItemKey { key: short(extra) }));
        }
        let Some(id) = item.as_str().or_else(|| item.get("id").and_then(Json::as_str)) else {
            let item = short(&item.to_string());
            let said = format!("{item} is not a classifier's id; the list holds ids as text, or objects with an id as the reads give them");
            return Err(refuse(key, said).because(Reason::IdsExpected { kind: "classifier" }));
        };
        if id.is_empty() {
            let said = "an item gives no id; the list holds the ids of classifiers";
            return Err(refuse(key, said).because(Reason::IdEmpty { kind: "classifier" }));
        }
        let o = classifier_named(store, key, id)?;
        if out.contains(&o) {
            let twice = Reason::NamedTwice { kind: "classifier", name: short(id) };
            return Err(refuse(key, format!("{} is named twice; name each classifier once", short(id))).because(twice));
        }
        out.push(o);
    }
    Ok(Some(out))
}

/// `name` checked for an object of `package` other than `except`: an empty one, the name of an
/// anonymous object, always; any other a name ([`check_name`]) no other object there has, whatever
/// the case, typed as [`Reason::NameTaken`].
fn check_object_name(store: &Store, package: Option<Obj>, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    if name.is_empty() { Ok(()) } else { check_name(store, package, INSTANCE_SPECIFICATION, name, except) }
}

/// The slots of the object `o` that taking the classifiers `to` for `was` strands: each of a
/// feature one of `was` has and none of `to` has ([`slottable_features`]), given to go with the change while
/// empty. One that holds a value refuses the change under `classifiers`, the first in the object's
/// order, as `loyalty is set on the object don, and no classifier given has loyalty; clear it
/// first`, typed as [`Reason::ObjectsSet`]. A slot of a feature none of `was` has either is
/// no change of this one's, and stays.
fn stranded(store: &Store, o: Obj, was: &[Obj], to: &[Obj]) -> Result<Vec<Obj>, CommandError> {
    let (had, has) = (slottable_features(store, was), slottable_features(store, to));
    let mut empty = Vec::new();
    for s in store.list(o, instance_specification::SLOT).unwrap_or_default().iter().filter_map(Value::as_ref) {
        let Some(feature) = store.get(s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()) else { continue };
        if !had.contains(&feature) || has.contains(&feature) {
            continue;
        }
        if !is_set(store, s) {
            empty.push(s);
            continue;
        }
        // A link object's end by the name its card and `uml.slot.list` give it (AR-946).
        let name = crate::slots::listed_name(store, o, feature);
        let said = |on: &str, _| format!("{name} is set on {on}, and no classifier given has {name}");
        let reason = |objects, count, kind| Reason::ObjectsSet { name: name.as_str().into(), objects, count, kind };
        if let Some(refused) = refusal(store, "classifiers", &BTreeSet::from([o]), CLEARED, said, reason) {
            return Err(refused);
        }
    }
    Ok(empty)
}

/// The refusal, under `classifiers`, of giving the object `o` the classifiers `to` for `was`: none
/// while every object's slot that names it as an instance of its feature's type
/// ([`crate::slots::object_type`]) still finds it one ([`instance_of`]); else the first that would
/// not, as `rex.owner names jim as an instance of Person, which it would no longer be; clear or
/// change that value first`, typed as [`Reason::SlotNames`]. A value that names no instance of the
/// type already, as a file may give one, is no change of this one's.
fn named_as_refusal(store: &Store, o: Obj, was: &[Obj], to: &[Obj]) -> Option<CommandError> {
    let (s, ty) = naming(store, [o]).into_iter().find_map(|(v, _)| {
        let s = slot_holding(store, v).filter(|s| object_of(store, *s).is_some())?;
        let ty = object_type(store, store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?)?;
        (instance_of(store, was, ty) && !instance_of(store, to, ty)).then_some((s, ty))
    })?;
    let (slot, object, ty) = (
        slot_names(store, &BTreeSet::from([s]), &BTreeSet::new()).into_values().collect::<String>(),
        crate::links::object_said(store, o),
        name_of(store, ty),
    );
    let said = format!("{slot} names {object} as an instance of {ty}, which it would no longer be; clear or change that value first");
    Some(refuse("classifiers", said).because(Reason::SlotNames(Box::new(SlotNames { slot: slot.into(), object: object.into(), ty: ty.into() }))))
}

/// `uml.object.add`: an object in a package, named or anonymous, an instance of the classifiers
/// given, in their order; selected.
fn object_add(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let name = text(p, "name");
    check_object_name(ctx.doc, Some(pkg), name, None)?;
    let classifiers = classifiers_param(ctx.doc, p, "classifiers")?.unwrap_or_default();
    let o = ctx
        .doc
        .transaction(|st| {
            let o = st.create(INSTANCE_SPECIFICATION)?;
            st.set(o, crate::named_element::NAME, Value::str(name))?;
            for c in &classifiers {
                st.push(o, instance_specification::CLASSIFIER, Value::Ref(*c))?;
            }
            st.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(o))?;
            Ok(o)
        })
        .map_err(fail)?;
    ctx.view.selection = vec![o];
    Ok(json!({ "id": uuid_of(ctx.doc, o)? }))
}

/// `uml.object.rename`: an object renamed, or made anonymous by an empty name.
fn object_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let o = id_of(ctx.doc, p, "object", INSTANCE_SPECIFICATION, "an object")?;
    let name = text(p, "name");
    check_object_name(ctx.doc, holder(ctx.doc, o), name, Some(o))?;
    set_name(ctx.doc, o, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, o)? }))
}

/// `uml.object.move`: an object into another package, keeping its id, name, classifiers and slots;
/// selected. Into its own package it changes nothing.
fn object_move(ctx: &mut C<'_>, p: &Params) -> R {
    let o = id_of(ctx.doc, p, "object", INSTANCE_SPECIFICATION, "an object")?;
    let to = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    if holder(ctx.doc, o) == Some(to) {
        return Ok(json!({ "id": uuid_of(ctx.doc, o)? }));
    }
    check_object_name(ctx.doc, Some(to), &name_of(ctx.doc, o), Some(o))?;
    // A move that would take stereotype applications out of their profile's scope is refused
    // (AR-134), as a file may apply one to an object.
    let uses = crate::profiles::moving_uses(ctx.doc, o, to);
    if !uses.is_empty() {
        return Err(crate::profiles::stranding(ctx.doc, "package", o, &uses));
    }
    ctx.doc
        .transaction(|st| {
            if let Some((owner, prop)) = st.container(o)? {
                st.remove_value(owner, prop, &Value::Ref(o))?;
            }
            st.push(to, package::PACKAGED_ELEMENT, Value::Ref(o))
        })
        .map_err(fail)?;
    ctx.view.selection = vec![o];
    Ok(json!({ "id": uuid_of(ctx.doc, o)? }))
}

/// What a call does to an object's specification (AR-926).
enum Specified {
    /// It stays as it is.
    Kept,
    /// It goes.
    Cleared,
    /// It holds the value, typed by the classifier, none for none.
    Given(crate::values::Value, Option<Obj>),
}

/// The value read by `read` in the form of each of `classifiers` in their order, with the first
/// whose form reads it, so the value's type conforms to it (UML 2.5.1 §9.8.3); read as an
/// expression's text, of no type, for an object of none. None for an empty text. When no form reads
/// it, why: too long, past a whole number's limit, else not of the form, in that order.
fn read_in(
    store: &Store,
    classifiers: &[Obj],
    read: impl Fn(ValueForm) -> Result<Option<crate::values::Value>, ValueError>,
) -> Result<Option<(crate::values::Value, Option<Obj>)>, ValueError> {
    if classifiers.is_empty() {
        return Ok(read(ValueForm::Opaque)?.map(|v| (v, None)));
    }
    let rank = |e: &ValueError| match e {
        ValueError::TooLong => 0,
        ValueError::PastLimit(..) => 1,
        ValueError::Malformed(..) => 2,
    };
    let mut why: Option<ValueError> = None;
    for c in classifiers {
        match read(ValueForm::of(store, Some(*c))) {
            Ok(v) => return Ok(v.map(|v| (v, Some(*c)))),
            Err(e) => why = Some(why.filter(|w| rank(w) <= rank(&e)).unwrap_or(e)),
        }
    }
    Err(why.unwrap_or(ValueError::TooLong))
}

/// The refusal, under `specification`, of the value `typed` for an object of the classifiers `to`,
/// as no classifier's form reads it: too long, or past a whole number's limit, typed as
/// [`Reason::Values`]; else of none of them, typed as [`Reason::SpecificationUnfit`], `kept` when it
/// is the value the object has, which classifiers given in place of its own would not read.
fn specification_refusal(store: &Store, to: &[Obj], typed: &str, kept: bool, why: &ValueError) -> CommandError {
    let values = |misfit| Reason::Values(Box::new(Values { property: "specification".into(), misfit }));
    match why {
        ValueError::TooLong => refuse("specification", format!("the value is longer than {MAX_TEXT} characters; a value is at most {MAX_TEXT}"))
            .because(values(ValueMisfit::TooLong { max: MAX_TEXT })),
        ValueError::PastLimit(value, limit) => refuse("specification", format!("the value {value:?} is {}", crate::values::past(*limit)))
            .because(values(ValueMisfit::PastLimit { value: value.clone(), limit: *limit })),
        ValueError::Malformed(..) => {
            let (value, classifiers) = (short(typed.trim()), to.iter().map(|c| name_of(store, *c)).collect::<Vec<_>>());
            let said = if kept {
                format!("the object's value {value:?} is of none of {}; change or clear the value first", classifiers.join(", "))
            } else {
                format!("{value:?} is no value of any of the object's classifiers, {}", classifiers.join(", "))
            };
            refuse("specification", said).because(Reason::SpecificationUnfit { value: value.into(), classifiers: classifiers.into(), kept })
        }
    }
}

/// What a call does to the specification of the object `o` of the classifiers `to` (AR-926): the
/// text `typed` read in their forms ([`read_in`]), an empty one clearing it; left out, the value it
/// has kept while `reclassified` is not, or its type is, or specializes or realizes, one of `to`
/// ([`instance_of`]), or `to` is empty; else read again from its own text in their forms
/// ([`crate::values::reread`]) and typed by the first that reads it. A value no form reads refuses
/// the call ([`specification_refusal`]).
fn specification_change(store: &Store, o: Obj, to: &[Obj], typed: Option<&str>, reclassified: bool) -> Result<Specified, CommandError> {
    let given = |read: Option<(crate::values::Value, Option<Obj>)>| read.map_or(Specified::Cleared, |(v, ty)| Specified::Given(v, ty));
    if let Some(typed) = typed {
        return read_in(store, to, |form| crate::values::parse(store, form, typed))
            .map(given)
            .map_err(|why| specification_refusal(store, to, typed, false, &why));
    }
    let Some(v) = specification(store, o).filter(|_| reclassified && !to.is_empty()) else { return Ok(Specified::Kept) };
    let ty = store.get(v, typed_element::TYPE).ok().and_then(|t| t.as_ref()).filter(|t| store.is_alive(*t));
    if ty.is_some_and(|t| to.iter().any(|c| instance_of(store, &[t], *c))) {
        return Ok(Specified::Kept);
    }
    match read_in(store, to, |form| crate::values::reread(store, form, v)) {
        Ok(Some((value, ty))) => Ok(Specified::Given(value, ty)),
        Ok(None) => Ok(Specified::Kept),
        Err(why) => Err(specification_refusal(store, to, &crate::values::text(store, v), true, &why)),
    }
}

/// Gives the object `o` the specification `change` says: its value specification written in place
/// where its metaclass keeps the value, and typed by the classifier that read it even where the value
/// is as it was, as [`crate::values::write`] leaves that one's type; else a new one in its place.
fn specify(store: &mut Store, o: Obj, change: Specified) -> Result<(), CommandError> {
    let had = specification(store, o);
    let (value, ty) = match change {
        Specified::Kept => return Ok(()),
        Specified::Cleared => return had.map_or(Ok(()), |v| store.destroy(v).map(drop).map_err(fail)),
        Specified::Given(value, ty) => (value, ty),
    };
    if let Some(v) = had
        && crate::values::write(store, v, &value, ty)?
    {
        return store.set(v, typed_element::TYPE, ty.map_or(Value::Null, Value::Ref)).map_err(fail);
    }
    if let Some(v) = had {
        store.destroy(v).map_err(fail)?;
    }
    let v = crate::values::make(store, &value, ty)?;
    store.set(o, instance_specification::SPECIFICATION, Value::Ref(v)).map_err(fail)
}

/// `uml.object.set`: an object changed, each field left out keeping its value: its classifiers
/// replaced, in the order given, the slots that strands going with them while empty ([`stranded`]),
/// and its specification given, or cleared by an empty text ([`specification_change`], AR-926). The
/// classifiers it has already are no change. A link with it at an end keeps finding it an
/// instance of that end's type ([`crate::links::reclassify_refusal`]), and an object's slot that
/// names it an instance of its feature's ([`named_as_refusal`], AR-955).
fn object_set(ctx: &mut C<'_>, p: &Params) -> R {
    let o = id_of(ctx.doc, p, "object", INSTANCE_SPECIFICATION, "an object")?;
    let was = classifiers_of(ctx.doc, o);
    let to = classifiers_param(ctx.doc, p, "classifiers")?.filter(|to| *to != was);
    let mut empty = Vec::new();
    if let Some(to) = &to {
        if let Some(refused) = crate::links::reclassify_refusal(ctx.doc, "classifiers", o, to) {
            return Err(refused);
        }
        if let Some(refused) = named_as_refusal(ctx.doc, o, &was, to) {
            return Err(refused);
        }
        empty = stranded(ctx.doc, o, &was, to)?;
    }
    let specified = specification_change(ctx.doc, o, to.as_deref().unwrap_or(&was), p.str("specification"), to.is_some())?;
    if let Some(to) = &to {
        ctx.doc
            .transaction(|st| {
                while !st.list(o, instance_specification::CLASSIFIER)?.is_empty() {
                    st.remove_at(o, instance_specification::CLASSIFIER, 0)?;
                }
                for c in to {
                    st.push(o, instance_specification::CLASSIFIER, Value::Ref(*c))?;
                }
                for s in &empty {
                    crate::data_values::destroy(st, *s)?;
                }
                Ok(())
            })
            .map_err(fail)?;
    }
    specify(ctx.doc, o, specified)?;
    Ok(json!({ "id": uuid_of(ctx.doc, o)? }))
}

/// An object as `uml.object.list` gives it: its id, its name, empty when it is anonymous, its
/// classifiers, each `{id, name}`, and its specification as it is typed
/// ([`crate::values::text`]), null for none.
fn object_json(store: &Store, o: Obj) -> Json {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let classifiers: Vec<Json> = classifiers_of(store, o).into_iter().map(|c| json!({ "id": id(c), "name": name_of(store, c) })).collect();
    let specification = specification(store, o).map(|v| crate::values::text(store, v));
    json!({ "id": id(o), "name": name_of(store, o), "classifiers": classifiers, "specification": specification })
}

/// `uml.object.list`: a package's objects, in its order.
fn object_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    Ok(json!({ "objects": objects(store, pkg).into_iter().map(|o| object_json(store, o)).collect::<Vec<_>>() }))
}

/// `uml.object.instances`: the objects a classifier classifies itself, in [`instances_of`]'s order,
/// each with its id, its name, empty when it is anonymous, its header and its package as
/// `{id, name}`.
fn object_instances(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let classifier = classifier_named(store, "classifier", text(p, "classifier"))?;
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let said = |o: Obj| {
        let package = holder(store, o).map(|pk| json!({ "id": id(pk), "name": name_of(store, pk) }));
        json!({ "id": id(o), "name": name_of(store, o), "header": header(store, o), "package": package })
    };
    Ok(json!({ "objects": instances_of(store, classifier).into_iter().map(said).collect::<Vec<_>>() }))
}

/// The lines `uml.object.add` and `uml.object.set` say a classifier list with.
macro_rules! classifiers_line {
    () => {
        "each an id or an {id, name} object as the reads give them, named once, at most 32: the model's classes, abstract ones among them, interfaces, data types, enumerations, primitive types, the built-in ones among them, and association classes; never a stereotype, which is applied instead, nor an association, whose instance is a link, made by uml.link.add"
    };
}

/// The object commands; an object is removed with its slots through `element.remove`.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.object.add",
            "Add object",
            &["Object"],
            None,
            concat!(
                "package: string; the id of the package that holds it\n",
                "name: string = \"\"; its name, free among the package's objects whatever the case, a class's name among the names it may have; nothing for an anonymous object\n",
                "classifiers: array = []; what it is an instance of, in order, ",
                classifiers_line!()
            ),
            has_packages,
            object_add
        ),
        cmd!(
            "uml.object.rename",
            "Rename object",
            &["Object"],
            None,
            "object: string; the object's id\nname: string; the new name, free among its package's objects whatever the case; nothing makes it anonymous",
            has_objects,
            object_rename
        ),
        cmd!(
            "uml.object.move",
            "Move object",
            &["Object"],
            None,
            "object: string; the object's id\npackage: string; the id of the package it goes into, where its name is free among the objects; it keeps its id, name, classifiers and slots",
            has_objects,
            object_move
        ),
        cmd!(
            "uml.object.set",
            "Set object",
            &["Object"],
            None,
            concat!(
                "object: string; the object's id; every field left out keeps its value\n",
                "classifiers: array?; its classifiers in place of those it has, in order, ",
                classifiers_line!(),
                "; [] leaves it unclassified; a slot of an attribute only the classifiers it had have, owned or inherited, goes with them when empty and refuses the change while it holds a value; refused too while a link has it at an end, or an object's slot names it, as an instance of a type it would no longer be, or while its specification is of none of them and reads as none of their values; left out, kept\n",
                "specification: string?; the value the object specifies (UML 2.5.1 §9.9.9.5), drawn after = in its card's header, as text read in the form of its first classifier that reads it, in their order, and typed by that one: a whole number for an Integer, true or false for a Boolean, any text for a String, quotes not needed, a literal's name for an enumeration, an expression's text for any other classifier, and for an object of none; refused when no classifier reads it; an empty text clears it; left out, kept"
            ),
            has_objects,
            object_set
        ),
        cmd!(
            query "uml.object.list",
            "List objects",
            &["Object"],
            None,
            "package: string; the package's id; its objects in its order, each with its id, its name, empty when anonymous, its classifiers as {id, name}, and its specification as typed, null for none",
            has_packages,
            object_list
        ),
        cmd!(
            query "uml.object.instances",
            "List instances",
            &["Object"],
            None,
            "classifier: string; the id of a classifier an object may have: a class, an interface, a data type, an enumeration, a primitive type, a built-in one among them, or an association class; the objects it classifies itself, never those of a classifier specializing it, by package in Models' order, then in each package's order, each with its id, its name, empty when anonymous, its header as its row says it (don : Person), and its package as {id, name}",
            has_packages,
            object_instances
        ),
    ]
}
