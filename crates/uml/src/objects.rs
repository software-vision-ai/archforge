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

const MAX_NAMED: usize = 2;

const CLEARED: Option<&str> = Some("clear it");

pub fn is_object<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    crate::links::packaged(store, o) && !crate::links::by_association(store, o)
}

pub(crate) fn guarded(store: &Store, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(INSTANCE_SPECIFICATION)))
        && !crate::applications::is_application(store, o)
}

fn instance_kind(store: &Store, o: Obj) -> Instance {
    if store.class_of(o).ok() == Some(ENUMERATION_LITERAL) {
        Instance::Literal
    } else if crate::links::is_link(store, o) {
        Instance::Link
    } else {
        Instance::Object
    }
}

fn classified_by(store: &Store, classifier: Obj) -> impl Iterator<Item = Obj> + '_ {
    store
        .referring(classifier)
        .filter(|(o, prop)| *prop == instance_specification::CLASSIFIER && store.class_of(*o).ok() == Some(INSTANCE_SPECIFICATION))
        .map(|(o, _)| o)
        .filter(|o| guarded(store, *o))
}

struct ObjectSlot {
    slot: Obj,
    object: Obj,
}

fn defined_by(store: &Store, feature: Obj) -> impl Iterator<Item = (Obj, Option<Obj>)> + '_ {
    store
        .referring(feature)
        .filter(|(s, prop)| *prop == slot::DEFINING_FEATURE && store.class_of(*s).ok() == Some(SLOT))
        .map(|(s, _)| (s, store.container(s).ok().flatten().map(|(holder, _)| holder)))
}

fn slots_of(store: &Store, feature: Obj) -> impl Iterator<Item = ObjectSlot> + '_ {
    defined_by(store, feature).filter_map(|(slot, holder)| holder.filter(|o| guarded(store, *o)).map(|object| ObjectSlot { slot, object }))
}

pub(crate) fn values_of(store: &Store, slot: Obj) -> impl Iterator<Item = Obj> + '_ {
    store.listed(slot, slot::VALUE).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|v| store.is_alive(*v))
}

fn is_set(store: &Store, slot: Obj) -> bool {
    values_of(store, slot).next().is_some()
}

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

pub(crate) fn naming(store: &Store, taken: impl IntoIterator<Item = Obj>) -> Vec<(Obj, Obj)> {
    let naming = |named: Obj| store.referring(named).filter(|(_, prop)| *prop == instance_value::INSTANCE).map(move |(v, _)| (v, named));
    taken.into_iter().flat_map(naming).collect()
}

pub(crate) fn slot_holding(store: &Store, v: Obj) -> Option<Obj> {
    store.container(v).ok().flatten().filter(|(_, prop)| *prop == slot::VALUE).map(|(s, _)| s)
}

pub(crate) fn destroy_value(store: &mut Store, v: Obj) -> Result<usize, Invalid> {
    let slot = slot_holding(store, v);
    let gone = crate::data_values::destroy(store, v)?;
    match slot.filter(|s| values_of(store, *s).next().is_none()) {
        Some(s) => Ok(gone + crate::data_values::destroy(store, s)?),
        None => Ok(gone),
    }
}

pub fn slots_losing_values(store: &Store, gone: &BTreeSet<Obj>) -> Vec<(Obj, usize)> {
    let mut out = std::collections::BTreeMap::new();
    for s in gone.iter().filter_map(|v| slot_holding(store, *v)).filter(|s| holder(store, *s).is_none_or(|h| !gone.contains(&h))) {
        *out.entry(s).or_insert(0) += 1;
    }
    out.into_iter().collect()
}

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

pub const MAX_CLASSIFIERS: usize = 32;

pub const NO_OBJECTS: &str = "There is no object yet.";

pub fn objects(store: &Store, package: Obj) -> Vec<Obj> {
    crate::commands::members(store, package, package::PACKAGED_ELEMENT, INSTANCE_SPECIFICATION)
        .into_iter()
        .filter(|o| !crate::links::by_association(store, *o))
        .collect()
}

pub fn instances_of(store: &Store, classifier: Obj) -> Vec<Obj> {
    in_models_order(store, &classified_by(store, classifier).filter(|o| is_object(store, *o)).collect())
}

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

pub fn classifiers_of<S: Reads + ?Sized>(store: &S, o: Obj) -> Vec<Obj> {
    store.list(o, instance_specification::CLASSIFIER).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|c| store.is_alive(*c)).collect()
}

pub fn title<S: Reads + ?Sized>(store: &S, o: Obj) -> CardTitle {
    let name = |o: Obj| crate::figures::shared_name(store, o).map(|n| n.to_string()).unwrap_or_default();
    let classifiers = classifiers_of(store, o).into_iter();
    let classifiers = classifiers.map(|c| TitleClassifier { name: name(c), slanted: crate::figures::is_abstract(store, c) }).collect();
    CardTitle::Instance { name: name(o), classifiers, value: None }
}

pub fn specification<S: Reads + ?Sized>(store: &S, o: Obj) -> Option<Obj> {
    store.get(o, instance_specification::SPECIFICATION).ok().and_then(|v| v.as_ref()).filter(|v| store.is_alive(*v))
}

pub fn value_words(store: &Store, o: Obj, chars: usize) -> Option<String> {
    let v = specification(store, o)?;
    let shown = crate::values::show_within(store, v, chars.saturating_mul(2));
    Some(one_line(&as_written(store, v, &shown, false)).into_owned())
}

pub fn header(store: &Store, o: Obj) -> String {
    title(store, o).text().into_owned()
}

pub fn slots(store: &Store, o: Obj) -> Vec<Obj> {
    store.list(o, instance_specification::SLOT).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|s| store.is_alive(*s)).collect()
}

pub fn object_of(store: &Store, s: Obj) -> Option<Obj> {
    let (holder, prop) = store.container(s).ok().flatten()?;
    (prop == instance_specification::SLOT && is_object(store, holder)).then_some(holder)
}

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

const NAME_APART: usize = 40;

pub(crate) fn named_apart(store: &Store, held: &[Obj], chars: usize) -> BTreeMap<Obj, String> {
    let feature_of = |s: Obj| crate::slots::feature_of(store, s).filter(|f| store.is_alive(*f));
    let mut by_name: BTreeMap<Arc<str>, BTreeSet<Obj>> = BTreeMap::new();
    for f in held.iter().filter_map(|s| feature_of(*s)) {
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

pub(crate) const ROW_CHARS: usize = crate::figures::MAX_ROW.saturating_add(1);

fn told_apart(store: &Store, features: BTreeSet<Obj>, each: usize) -> BTreeMap<Obj, String> {
    let below_the_model = |o: &Obj| store.class_of(*o).ok() != Some(archforge_core::MODEL);
    let owner = |o: Obj| store.container(o).ok().flatten().map(|(owner, _)| owner).filter(below_the_model);
    let shared = |o: Obj| crate::figures::shared_name(store, o).unwrap_or_default();
    let written = |path: &[Arc<str>]| {
        let Some((own, owners)) = path.split_first() else { return String::new() };
        let owners =
            owners.iter().rev().filter(|name| !name.is_empty()).map(|name| in_row(name, each.saturating_mul(2))).collect::<Vec<_>>().join("::");
        let between = if owners.is_empty() { "" } else { "::" };
        format!("{}{between}{}", shortened(&owners, each), in_row(own, each))
    };
    let mut out = BTreeMap::new();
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

fn with_ids(store: &Store, said: &mut BTreeMap<Obj, String>) {
    let mut times: BTreeMap<String, usize> = BTreeMap::new();
    said.values().for_each(|label| *times.entry(label.clone()).or_default() += 1);
    for (o, label) in said {
        if times.get(label).is_some_and(|n| *n > 1) {
            *label = format!("{label} {}", uuid_of(store, *o).unwrap_or_default()).trim_start().to_string();
        }
    }
}

pub(crate) fn in_row(name: &str, most: usize) -> Cow<'_, str> {
    match shortened(name, most.saturating_mul(2)) {
        Cow::Borrowed(name) => match one_line(name) {
            Cow::Borrowed(name) => shortened(name, most),
            Cow::Owned(name) => Cow::Owned(shortened(&name, most).into_owned()),
        },
        Cow::Owned(name) => Cow::Owned(shortened(&one_line(&name), most).into_owned()),
    }
}

fn shortened(name: &str, most: usize) -> Cow<'_, str> {
    if name.chars().nth(most).is_none() {
        return Cow::Borrowed(name);
    }
    let half = most / 2;
    let from = name.char_indices().rev().take(half).last().map_or(name.len(), |(at, _)| at);
    Cow::Owned(name.chars().take(half).chain(['…']).chain(name.get(from..).unwrap_or_default().chars()).collect())
}

pub fn slot_text(store: &Store, s: Obj) -> String {
    let link = store.container(s).ok().flatten().map(|(l, _)| l);
    let end = crate::slots::feature_of(store, s).filter(|f| link.is_some_and(|l| crate::links::is_end_of(store, l, *f)));
    let named = end.map(|f| crate::links::end_name(store, f));
    slot_words(store, s, named.as_deref(), false, false, usize::MAX, &|_| false).0
}

pub(crate) fn slot_words(
    store: &Store,
    s: Obj,
    named: Option<&str>,
    inherited: bool,
    typed: bool,
    chars: usize,
    left_out: &dyn Fn(Obj) -> bool,
) -> (String, usize) {
    let read = chars.saturating_mul(2);
    let feature = store.get(s, slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref()).filter(|f| store.is_alive(*f));
    let ty = feature.filter(|_| typed).and_then(|f| crate::figures::type_name(store, f));
    let mut text = if inherited { String::from("^") } else { String::new() };
    let own = feature.filter(|_| named.is_none()).and_then(|f| crate::figures::shared_name(store, f));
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

fn in_list(text: &str) -> Cow<'_, str> {
    if !text.contains(", ") && !text.ends_with('\\') {
        return Cow::Borrowed(text);
    }
    let slashes = |part: &str| part.chars().rev().take_while(|c| *c == '\\').count();
    let parts: Vec<String> = text.split(", ").map(|part| format!("{part}{}", "\\".repeat(slashes(part)))).collect();
    Cow::Owned(parts.join("\\, "))
}

fn quoted_in_list(shown: &str) -> Cow<'_, str> {
    if !shown.contains("\\\"") {
        return Cow::Borrowed(shown);
    }
    let last = shown.len().saturating_sub(1);
    let (mut out, mut slashes) = (String::with_capacity(shown.len()), 0_usize);
    for (at, c) in shown.char_indices() {
        if c == '"' {
            let own = if at == last { slashes } else { slashes.saturating_sub(1) };
            out.extend(std::iter::repeat_n('\\', own));
        }
        out.push(c);
        slashes = if c == '\\' { slashes + 1 } else { 0 };
    }
    Cow::Owned(out)
}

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

pub(crate) fn has_objects(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_object(f.doc, o)) { Ok(()) } else { Err(NO_OBJECTS) }
}

fn holder(store: &Store, o: Obj) -> Option<Obj> {
    store.container(o).ok().flatten().map(|(p, _)| p)
}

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

pub(crate) fn element_named(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let none = |said: String| refuse(key, said).because(Reason::NoElement { id: short(id) });
    let Some(uuid) = Uuid::parse(id) else { return Err(none(format!("{:?} is not an id", short(id)))) };
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| none(format!("there is no element {}", short(id))))
}

fn classifier_named(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let o = element_named(store, key, id)?;
    classifier_refusal(store, key, o).map_or(Ok(o), Err)
}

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

fn check_object_name(store: &Store, package: Option<Obj>, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    if name.is_empty() { Ok(()) } else { check_name(store, package, INSTANCE_SPECIFICATION, name, except) }
}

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
        let name = crate::slots::listed_name(store, o, feature);
        let said = |on: &str, _| format!("{name} is set on {on}, and no classifier given has {name}");
        let reason = |objects, count, kind| Reason::ObjectsSet { name: name.as_str().into(), objects, count, kind };
        if let Some(refused) = refusal(store, "classifiers", &BTreeSet::from([o]), CLEARED, said, reason) {
            return Err(refused);
        }
    }
    Ok(empty)
}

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

fn object_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let o = id_of(ctx.doc, p, "object", INSTANCE_SPECIFICATION, "an object")?;
    let name = text(p, "name");
    check_object_name(ctx.doc, holder(ctx.doc, o), name, Some(o))?;
    set_name(ctx.doc, o, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, o)? }))
}

fn object_move(ctx: &mut C<'_>, p: &Params) -> R {
    let o = id_of(ctx.doc, p, "object", INSTANCE_SPECIFICATION, "an object")?;
    let to = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    if holder(ctx.doc, o) == Some(to) {
        return Ok(json!({ "id": uuid_of(ctx.doc, o)? }));
    }
    check_object_name(ctx.doc, Some(to), &name_of(ctx.doc, o), Some(o))?;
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

enum Specified {
    Kept,
    Cleared,
    Given(crate::values::Value, Option<Obj>),
}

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

fn object_json(store: &Store, o: Obj) -> Json {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let classifiers: Vec<Json> = classifiers_of(store, o).into_iter().map(|c| json!({ "id": id(c), "name": name_of(store, c) })).collect();
    let specification = specification(store, o).map(|v| crate::values::text(store, v));
    json!({ "id": id(o), "name": name_of(store, o), "classifiers": classifiers, "specification": specification })
}

fn object_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    Ok(json!({ "objects": objects(store, pkg).into_iter().map(|o| object_json(store, o)).collect::<Vec<_>>() }))
}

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

macro_rules! classifiers_line {
    () => {
        "each an id or an {id, name} object as the reads give them, named once, at most 32: the model's classes, abstract ones among them, interfaces, data types, enumerations, primitive types, the built-in ones among them, and association classes; never a stereotype, which is applied instead, nor an association, whose instance is a link, made by uml.link.add"
    };
}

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
