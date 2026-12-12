//! Objects (AR-915): an object is UML's InstanceSpecification (UML 2.5.1 §9.9.9) that a package
//! holds, whatever classifies it, a stereotype included. Two things a model holds are
//! InstanceSpecifications already and neither is an object: an enumeration's literal, whose
//! metaclass EnumerationLiteral specializes InstanceSpecification, and a stereotype application,
//! which the project's Model holds at its top level, or nothing holds
//! ([`crate::applications::stereotype_of`]). An object is told from both by its metaclass itself
//! and by where it sits, never by a mark kept beside it.
//!
//! What an object depends on stays while it does (AR-948): a classifier that classifies it is not
//! removed, nor is a property one of its slots holds a value of ([`removal_refusal`]), nor a
//! literal or an object one of its values names ([`named_refusal`]), and such a property keeps a
//! type its values read in and bounds they fit ([`reshape_refusal`]). An empty slot holds no value
//! to lose, and a slot no instance holds no object's, so either goes with its property
//! ([`removal_refusal`]). An InstanceSpecification no package holds
//! that is no stereotype application, as a file may hold one at the Model's top level or in
//! nothing, is guarded as an object is and named as one: UML makes it an instance of its
//! classifiers all the same, and its slots need their features. So are a literal's slots, as a file
//! may give a literal slots, its own values kept out of every count of objects and applications,
//! and it is named as a literal. Each refusal names the objects in store order while at most two
//! are told apart, by different names, and counts them otherwise, the literals the same way when no
//! object stands in the way, and says to change them in the file, as no command changes an object
//! or a literal's slots yet.

use std::collections::BTreeSet;

use archforge_engine::{CommandError, Instance, ObjectsMisfit, ObjectsName, Reason};
use archforge_mof::{Obj, Store, TypeRef, Value};

use crate::applications::{Misfit, misfit};
use crate::commands::{name_of, refuse};
use crate::profiles::is_kind;
use crate::reads::Reads;
use crate::{
    CLASSIFIER, ENUMERATION_LITERAL, INSTANCE_SPECIFICATION, SLOT, STRUCTURAL_FEATURE, instance_specification, instance_value, package, slot,
    typed_element,
};

/// The most objects a refusal names one by one; past it they are counted.
const MAX_NAMED: usize = 2;

/// Whether `o` is an object: an InstanceSpecification, by its metaclass itself, that a package
/// holds.
pub fn is_object<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).ok() == Some(INSTANCE_SPECIFICATION)
        && store.container(o).ok().flatten().is_some_and(|(_, prop)| prop == package::PACKAGED_ELEMENT)
}

/// Whether what `o` depends on is guarded as an object's is: an InstanceSpecification, an
/// enumeration's literal among them, that is no stereotype application
/// ([`crate::applications::is_application`]), wherever it sits. An object is one, and so are an
/// instance no package holds that no stereotype classifies and a literal, as a file may give either
/// slots.
fn guarded(store: &Store, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(INSTANCE_SPECIFICATION)))
        && !crate::applications::is_application(store, o)
}

/// Whether the value `v` sits in the slot of a guarded instance ([`guarded`]): an object's value,
/// never a stereotype's.
pub(crate) fn in_guarded_slot(store: &Store, v: Obj) -> bool {
    store
        .container(v)
        .ok()
        .flatten()
        .filter(|(_, prop)| *prop == slot::VALUE)
        .and_then(|(s, _)| store.container(s).ok().flatten())
        .is_some_and(|(holder, _)| guarded(store, holder))
}

/// Whether `o` is an enumeration literal, which a refusal names as a literal, never as an object.
fn is_literal(store: &Store, o: Obj) -> bool {
    store.class_of(o).ok() == Some(ENUMERATION_LITERAL)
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
fn values_of(store: &Store, slot: Obj) -> impl Iterator<Item = Obj> + '_ {
    store.listed(slot, slot::VALUE).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|v| store.is_alive(*v))
}

/// Whether `slot` holds a value, found without reading the rest.
fn is_set(store: &Store, slot: Obj) -> bool {
    values_of(store, slot).next().is_some()
}

/// The refusal under `key` for `instances`: its objects, else its literals, one kind to a refusal
/// ([`Instance`]); `said` given them in words, `the objects bob and alice`, `the literal Active` or
/// `3 objects`, and how many there are, then `; change them in the file first`, or `it` for one, as
/// no command changes an object or a literal's slots yet; and `reason` given their names, while
/// there are at most two told apart, by different names, else none, how many, and their kind. None
/// when there are none.
fn refusal(
    store: &Store,
    key: &str,
    instances: &BTreeSet<Obj>,
    said: impl FnOnce(&str, usize) -> String,
    reason: impl FnOnce(Box<[String]>, usize, Instance) -> Reason,
) -> Option<CommandError> {
    let (literals, objects): (Vec<Obj>, Vec<Obj>) = instances.iter().partition(|o| is_literal(store, **o));
    let (named, kind, (one, many)) =
        if objects.is_empty() { (literals, Instance::Literal, ("literal", "literals")) } else { (objects, Instance::Object, ("object", "objects")) };
    if named.is_empty() {
        return None;
    }
    let names: Vec<String> = named.iter().take(MAX_NAMED.saturating_add(1)).map(|o| name_of(store, *o)).collect();
    let alike = matches!(names.as_slice(), [a, b] if a.eq_ignore_ascii_case(b));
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
    Some(refuse(key, format!("{}; change {them} in the file first", said(&on, count))).because(reason(names.into(), count, kind)))
}

/// The refusal, under `key`, to remove `root` with what it holds, in one removal that takes along
/// `taken`, every element it takes with what that holds, while an object depends on any of it: one
/// it classifies that stays, as nothing in `taken` holds it, as `Person classifies the objects bob
/// and alice; change them in the file first`, typed as [`Reason::ObjectsClassified`]; else one
/// whose slot holds a value of a property `root` holds, the object outside `root`, as the store
/// would take the property before the slot, as `age is set on the object carol; change it in the
/// file first`, or a literal, as `code is set on the literal Active; change it in the file first`,
/// typed as [`Reason::ObjectsSet`]. An empty slot refuses nothing, nor does a slot no instance
/// holds, as a hand-edited file may keep one: either goes with its property, so without a refusal
/// it gives those slots of the properties `root` holds, for the removal to take along before them.
/// Only a classifier is asked what it classifies, and only a structural feature for its slots
/// (AR-948).
pub fn removal_refusal(store: &Store, key: &str, root: Obj, taken: &BTreeSet<Obj>) -> Result<Vec<Obj>, CommandError> {
    let held = archforge_diagram::within(store, root).unwrap_or_default();
    let goes = |o: Obj| store.container(o).ok().flatten().is_some_and(|(holder, _)| taken.contains(&holder));
    let classified = |c: Obj| {
        let objects = classified_by(store, c).filter(|o| !goes(*o)).collect();
        let name = || name_of(store, c);
        let said = |on: &str, _| format!("{} classifies {on}", name());
        refusal(store, key, &objects, said, |objects, count, _| Reason::ObjectsClassified { name: name().into(), objects, count })
    };
    if let Some(refused) = held.iter().copied().filter(|o| is_kind(store, *o, CLASSIFIER)).find_map(classified) {
        return Err(refused);
    }
    let mut empty = Vec::new();
    for p in held.iter().copied().filter(|o| is_kind(store, *o, STRUCTURAL_FEATURE)) {
        let (set, idle): (Vec<ObjectSlot>, Vec<ObjectSlot>) = slots_of(store, p).partition(|s| is_set(store, s.slot));
        let objects = set.iter().map(|s| s.object).filter(|o| !store.contains(root, *o)).collect();
        let name = || name_of(store, p);
        let said = |on: &str, _| format!("{} is set on {on}", name());
        let reason = |objects, count, kind| Reason::ObjectsSet { name: name().into(), objects, count, kind };
        if let Some(refused) = refusal(store, key, &objects, said, reason) {
            return Err(refused);
        }
        empty.extend(idle.into_iter().map(|s| s.slot));
        empty.extend(defined_by(store, p).filter(|(_, holder)| holder.is_none()).map(|(s, _)| s));
    }
    Ok(empty)
}

/// The refusal to take away, in one removal that takes along `taken`, a literal or an object a
/// value in an object's slot names while the object stays, as `taken` does not hold it, whatever
/// classifies the object: the value would go with what it names. It names the first instance taken
/// that an instance other than a literal names, else the first a literal names, stopping at the
/// first, the property of the first slot found naming it and the instances whose slot of that
/// property names it, as `the object alice sets status to Active; change it in the file first`,
/// `the object carol sets friend to dave; change it in the file first`, or, when no object does,
/// `the literal Active sets next to Retired; change it in the file first`, typed as
/// [`Reason::ObjectsName`]. Never a stereotype's value, which
/// [`crate::applications::literal_refusal`] keeps.
pub fn named_refusal(store: &Store, taken: &BTreeSet<Obj>) -> Option<CommandError> {
    let stays = |o: Obj| guarded(store, o) && !taken.contains(&o);
    let naming = |l: Obj| {
        store.referring(l).filter(|(_, prop)| *prop == instance_value::INSTANCE).filter_map(move |(v, _)| {
            let (s, _) = store.container(v).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE)?;
            let (object, _) = store.container(s).ok().flatten()?;
            let property = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?;
            stays(object).then_some((property, object))
        })
    };
    let mut found = None;
    for l in taken.iter().copied().filter(|l| guarded(store, *l)) {
        if let Some((p, _)) = naming(l).find(|(_, o)| !is_literal(store, *o)) {
            found = Some((l, p));
            break;
        }
        found = found.or_else(|| naming(l).next().map(|(p, _)| (l, p)));
    }
    let (named, property) = found?;
    let objects = naming(named).filter(|(p, _)| *p == property).map(|(_, o)| o).collect();
    let (named, property) = (name_of(store, named), name_of(store, property));
    let said = |on: &str, n: usize| format!("{on} {} {property} to {named}", if n == 1 { "sets" } else { "set" });
    let reason = |objects, count, kind| {
        Reason::ObjectsName(Box::new(ObjectsName { named: named.as_str().into(), property: property.as_str().into(), objects, count, kind }))
    };
    refusal(store, "ids", &objects, said, reason)
}

/// The refusal, under `key`, of the structural feature `property` taking the type `ty` while an
/// object or a literal sets a value of it, which the type would read otherwise, as `age is set on
/// the object carol; change it in the file first`, typed as [`Reason::ObjectsSet`]: an attribute or
/// a qualifier given another type, an association's end moved onto another classifier. None when
/// it keeps its type or nothing sets it.
pub fn retype_refusal(store: &Store, key: &str, property: Obj, ty: Option<Obj>) -> Option<CommandError> {
    let typed = store.get(property, typed_element::TYPE).ok().and_then(|v| v.as_ref()).filter(|t| store.is_alive(*t));
    if ty == typed {
        return None;
    }
    let setting = slots_of(store, property).filter(|s| is_set(store, s.slot)).map(|s| s.object).collect();
    let name = name_of(store, property);
    let said = |on: &str, _| format!("{name} is set on {on}");
    refusal(store, key, &setting, said, |objects, count, kind| Reason::ObjectsSet { name: name.as_str().into(), objects, count, kind })
}

/// The refusal of `property` taking the type `ty` and the bounds `bounds`, unique or not, while
/// objects have slots of it, as a stereotype's values are kept
/// ([`crate::applications::reshape_refusal`]): another type while an object sets a value of it,
/// under `type` ([`retype_refusal`]); else a bound the edit tightens, each on its own, that an
/// object's values break, an empty slot's none among them, under `multiplicity`, naming those objects alone,
/// typed as [`Reason::ObjectsMisfit`]; else uniqueness the property gains that an object breaks
/// setting one value twice, under `unique`, as `the object alice sets friends to one value twice;
/// change it in the file first`, typed as [`Reason::ObjectsRepeat`]. None when the objects' values
/// keep their type and fit, and for bounds and uniqueness the edit leaves as they are, so a project
/// whose values already break them takes every other edit.
pub fn reshape_refusal(store: &Store, property: Obj, ty: Option<Obj>, bounds: (u64, Option<u64>), unique: bool) -> Option<CommandError> {
    if let Some(refused) = retype_refusal(store, "type", property, ty) {
        return Some(refused);
    }
    let (was, was_unique) = (crate::modifiers::bounds(store, property), crate::modifiers::flags(store, property).3);
    let raised = bounds.0 > was.0;
    let lowered = bounds.1.is_some_and(|u| was.1.is_none_or(|w| u < w));
    let made_unique = unique && !was_unique;
    if !raised && !lowered && !made_unique {
        return None;
    }
    let checked = (if raised { bounds.0 } else { 0 }, if lowered { bounds.1 } else { None });
    let name = name_of(store, property);
    let misfits: Vec<(Misfit, Obj)> = slots_of(store, property)
        .filter_map(|s| Some((misfit(store, &values_of(store, s.slot).collect::<Vec<_>>(), checked, made_unique)?, s.object)))
        .collect();
    let counted: BTreeSet<Obj> = misfits.iter().filter(|(m, _)| *m == Misfit::Count).map(|(_, o)| *o).collect();
    if !counted.is_empty() {
        let fit = crate::applications::bounds_text(bounds.0, bounds.1);
        let said = |on: &str, _| format!("the values set on {on} do not fit {name} [{fit}]");
        let reason = |objects, count, kind| {
            Reason::ObjectsMisfit(Box::new(ObjectsMisfit { name: name.as_str().into(), objects, count, bounds: fit.as_str().into(), kind }))
        };
        return refusal(store, "multiplicity", &counted, said, reason);
    }
    let repeated = misfits.into_iter().map(|(_, o)| o).collect();
    let said = |on: &str, n: usize| format!("{on} {} {name} to one value twice", if n == 1 { "sets" } else { "set" });
    refusal(store, "unique", &repeated, said, |objects, count, kind| Reason::ObjectsRepeat { name: name.as_str().into(), objects, count, kind })
}
