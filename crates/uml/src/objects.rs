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
//! literal one of its values names ([`literal_refusal`]), and such a property keeps a type its
//! values read in and bounds they fit ([`reshape_refusal`]). An empty slot holds no value to lose,
//! so it goes with its property ([`removal_refusal`]). An InstanceSpecification no package holds
//! that is no stereotype application, as a file may hold one at the Model's top level or in
//! nothing, is guarded as an object is and named as one: UML makes it an instance of its
//! classifiers all the same, and its slots need their features. Each refusal names the objects in
//! store order while at most two are told apart, by different names, and counts them otherwise, and
//! says to change them in the file, as no command changes an object yet.

use std::collections::BTreeSet;

use archforge_engine::{CommandError, ObjectsMisfit, ObjectsNameLiteral, Reason};
use archforge_mof::{Obj, Store, Value};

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

/// Whether what `o` depends on is guarded as an object's is: an InstanceSpecification, by its
/// metaclass itself, that is no stereotype application ([`crate::applications::is_application`]),
/// wherever it sits. An object is one, and so is an instance no package holds that no stereotype
/// classifies, as a file may hold one.
fn guarded(store: &Store, o: Obj) -> bool {
    store.is_alive(o) && store.class_of(o).ok() == Some(INSTANCE_SPECIFICATION) && !crate::applications::is_application(store, o)
}

/// The guarded instances ([`guarded`]) `classifier` classifies.
fn classified_by(store: &Store, classifier: Obj) -> impl Iterator<Item = Obj> + '_ {
    store.referring(classifier).filter(|(o, prop)| *prop == instance_specification::CLASSIFIER && guarded(store, *o)).map(|(o, _)| o)
}

/// An object's slot of a property: the slot, the object that holds it and its values in their
/// order.
struct ObjectSlot {
    slot: Obj,
    object: Obj,
    values: Vec<Obj>,
}

/// The slots of guarded instances ([`guarded`]) that `feature` defines.
fn slots_of(store: &Store, feature: Obj) -> Vec<ObjectSlot> {
    let values = |s: Obj| store.list(s, slot::VALUE).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|v| store.is_alive(*v)).collect();
    store
        .referring(feature)
        .filter(|(s, prop)| *prop == slot::DEFINING_FEATURE && store.class_of(*s).ok() == Some(SLOT))
        .filter_map(|(s, _)| store.container(s).ok().flatten().map(|(object, _)| (s, object)))
        .filter(|(_, object)| guarded(store, *object))
        .map(|(s, object)| ObjectSlot { slot: s, object, values: values(s) })
        .collect()
}

/// The refusal under `key` for `objects`: `said` given them in words, `the objects bob and alice`
/// or `3 objects`, and how many there are, then `; change them in the file first`, or `it` for
/// one, as no command changes an object yet; and `reason` given their names, while there are at
/// most two told apart, by different names, else none, and how many. None when there are none.
fn refusal(
    store: &Store,
    key: &str,
    objects: &BTreeSet<Obj>,
    said: impl FnOnce(&str, usize) -> String,
    reason: impl FnOnce(Box<[String]>, usize) -> Reason,
) -> Option<CommandError> {
    if objects.is_empty() {
        return None;
    }
    let names: Vec<String> = objects.iter().take(MAX_NAMED.saturating_add(1)).map(|o| name_of(store, *o)).collect();
    let alike = matches!(names.as_slice(), [a, b] if a.eq_ignore_ascii_case(b));
    let told = names.len() <= MAX_NAMED && !alike && names.iter().all(|n| !n.is_empty());
    let names = if told { names } else { Vec::new() };
    let count = objects.len();
    let on = match count {
        1 if told => format!("the object {}", names.join(" and ")),
        _ if told => format!("the objects {}", names.join(" and ")),
        1 => "1 object".to_string(),
        n => format!("{n} objects"),
    };
    let them = if count == 1 { "it" } else { "them" };
    Some(refuse(key, format!("{}; change {them} in the file first", said(&on, count))).because(reason(names.into(), count)))
}

/// The refusal to remove `root` with what it holds, in one removal that takes along `taken`, every
/// element it takes with what that holds, while an object depends on any of it: one it classifies
/// that stays, as nothing in `taken` holds it, as `Person classifies the objects bob and alice;
/// change them in the file first`, typed as [`Reason::ObjectsClassified`]; else one whose slot holds
/// a value of a property `root` holds, the object outside `root`, as the store would take the
/// property before the slot, as `age is set on the object carol; change it in the file first`,
/// typed as [`Reason::ObjectsSet`]. An empty slot refuses nothing: it goes with its property, so
/// without a refusal it gives the empty slots of the properties `root` holds, for the removal to
/// take along before them. Only a classifier is asked what it classifies, and only a structural
/// feature for its slots (AR-948).
pub fn removal_refusal(store: &Store, root: Obj, taken: &BTreeSet<Obj>) -> Result<Vec<Obj>, CommandError> {
    let held = archforge_diagram::within(store, root).unwrap_or_default();
    let goes = |o: Obj| store.container(o).ok().flatten().is_some_and(|(holder, _)| taken.contains(&holder));
    let classified = |c: Obj| {
        let objects = classified_by(store, c).filter(|o| !goes(*o)).collect();
        let name = || name_of(store, c);
        let said = |on: &str, _| format!("{} classifies {on}", name());
        refusal(store, "ids", &objects, said, |objects, count| Reason::ObjectsClassified { name: name().into(), objects, count })
    };
    if let Some(refused) = held.iter().copied().filter(|o| is_kind(store, *o, CLASSIFIER)).find_map(classified) {
        return Err(refused);
    }
    let mut empty = Vec::new();
    for p in held.iter().copied().filter(|o| is_kind(store, *o, STRUCTURAL_FEATURE)) {
        let (idle, set): (Vec<ObjectSlot>, Vec<ObjectSlot>) = slots_of(store, p).into_iter().partition(|s| s.values.is_empty());
        let objects = set.iter().map(|s| s.object).filter(|o| !store.contains(root, *o)).collect();
        let name = || name_of(store, p);
        let said = |on: &str, _| format!("{} is set on {on}", name());
        if let Some(refused) = refusal(store, "ids", &objects, said, |objects, count| Reason::ObjectsSet { name: name().into(), objects, count }) {
            return Err(refused);
        }
        empty.extend(idle.into_iter().map(|s| s.slot));
    }
    Ok(empty)
}

/// The refusal to take away, in one removal that takes along `taken`, a literal a value in an
/// object's slot names while the object stays, as nothing in `taken` holds it, whatever classifies
/// the object: the value would go with the literal. It names the first such literal, the property
/// of the first slot found naming it and the objects whose slot of that property names it, as `the
/// object alice sets status to Active; change it in the file first`, typed as
/// [`Reason::ObjectsNameLiteral`]. Never a stereotype's value, which
/// [`crate::applications::literal_refusal`] keeps.
pub fn literal_refusal(store: &Store, taken: &BTreeSet<Obj>) -> Option<CommandError> {
    let stays = |o: Obj| guarded(store, o) && !store.container(o).ok().flatten().is_some_and(|(holder, _)| taken.contains(&holder));
    let naming = |l: Obj| {
        store.referring(l).filter(|(_, prop)| *prop == instance_value::INSTANCE).filter_map(move |(v, _)| {
            let (s, _) = store.container(v).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE)?;
            let (object, _) = store.container(s).ok().flatten()?;
            let property = store.get(s, slot::DEFINING_FEATURE).ok()?.as_ref()?;
            stays(object).then_some((property, object))
        })
    };
    let literals = taken.iter().copied().filter(|l| store.class_of(*l).ok() == Some(ENUMERATION_LITERAL));
    let (literal, property) = literals.flat_map(|l| naming(l).map(move |(p, _)| (l, p))).next()?;
    let objects = naming(literal).filter(|(p, _)| *p == property).map(|(_, o)| o).collect();
    let (literal, property) = (name_of(store, literal), name_of(store, property));
    let said = |on: &str, n: usize| format!("{on} {} {property} to {literal}", if n == 1 { "sets" } else { "set" });
    let reason = |objects, count| {
        Reason::ObjectsNameLiteral(Box::new(ObjectsNameLiteral {
            literal: literal.as_str().into(),
            property: property.as_str().into(),
            objects,
            count,
        }))
    };
    refusal(store, "ids", &objects, said, reason)
}

/// The refusal of `property` taking the type `ty` and the bounds `bounds`, unique or not, while
/// objects have slots of it, as a stereotype's values are kept
/// ([`crate::applications::reshape_refusal`]): another type while an object sets a value of it,
/// which the type would read otherwise, under `type`, typed as [`Reason::ObjectsSet`]; else bounds
/// an object's values break, an empty slot's none among them, under `multiplicity`, naming those
/// objects alone, typed as [`Reason::ObjectsMisfit`]; else uniqueness an object breaks setting one
/// value twice, under `unique`, as `the object alice sets friends to one value twice; change it in
/// the file first`, typed as [`Reason::ObjectsRepeat`]. None when the objects' values keep their
/// type and fit.
pub fn reshape_refusal(store: &Store, property: Obj, ty: Option<Obj>, bounds: (u64, Option<u64>), unique: bool) -> Option<CommandError> {
    let slots = slots_of(store, property);
    if slots.is_empty() {
        return None;
    }
    let name = name_of(store, property);
    let typed = store.get(property, typed_element::TYPE).ok().and_then(|v| v.as_ref()).filter(|t| store.is_alive(*t));
    if ty != typed {
        let setting = slots.iter().filter(|s| !s.values.is_empty()).map(|s| s.object).collect();
        let reason = |objects, count| Reason::ObjectsSet { name: name.as_str().into(), objects, count };
        let said = |on: &str, _| format!("{name} is set on {on}");
        if let Some(refused) = refusal(store, "type", &setting, said, reason) {
            return Some(refused);
        }
    }
    let misfits: Vec<(Misfit, Obj)> = slots.iter().filter_map(|s| Some((misfit(store, &s.values, bounds, unique)?, s.object))).collect();
    let counted: BTreeSet<Obj> = misfits.iter().filter(|(m, _)| *m == Misfit::Count).map(|(_, o)| *o).collect();
    if !counted.is_empty() {
        let fit = crate::applications::bounds_text(bounds.0, bounds.1);
        let said = |on: &str, _| format!("the values set on {on} do not fit {name} [{fit}]");
        let reason = |objects, count| {
            Reason::ObjectsMisfit(Box::new(ObjectsMisfit { name: name.as_str().into(), objects, count, bounds: fit.as_str().into() }))
        };
        return refusal(store, "multiplicity", &counted, said, reason);
    }
    let repeated = misfits.into_iter().map(|(_, o)| o).collect();
    let said = |on: &str, n: usize| format!("{on} {} {name} to one value twice", if n == 1 { "sets" } else { "set" });
    refusal(store, "unique", &repeated, said, |objects, count| Reason::ObjectsRepeat { name: name.as_str().into(), objects, count })
}
