use std::collections::BTreeSet;

use archforge_engine::CommandError;
use archforge_mof::{Invalid, Obj, Store, Value as MofValue};

use crate::commands::{fail, fault, name_of};
use crate::values::{Key, Value};
use crate::{DATA_TYPE, INSTANCE_SPECIFICATION, INSTANCE_VALUE, instance_specification, instance_value, slot, typed_element};

pub(crate) const MAX_DEPTH: usize = 16;

#[derive(Debug, Clone)]
pub struct DataValue {
    pub data_type: Obj,
    pub fields: Vec<(Obj, Vec<Value>)>,
    pub kept: Option<Obj>,
    pub as_is: bool,
}

impl PartialEq for DataValue {
    fn eq(&self, other: &Self) -> bool {
        match (self.as_is, other.as_is) {
            (false, false) => (self.data_type, &self.fields) == (other.data_type, &other.fields),
            (true, true) => self.kept == other.kept,
            _ => false,
        }
    }
}

fn one(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

pub fn data_type(store: &Store, feature: Obj) -> Option<Obj> {
    let ty = one(store, feature, typed_element::TYPE)?;
    let own = !crate::profiles::is_metaclass(store, ty) && !crate::templates::is_parameter_element(store, ty);
    (store.class_of(ty).ok() == Some(DATA_TYPE) && own).then_some(ty)
}

pub fn is_data_value(store: &Store, o: Obj) -> bool {
    store.is_alive(o)
        && crate::applications::sits_as_application(store, o)
        && crate::objects::classifiers_of(store, o).iter().any(|c| store.class_of(*c).ok() == Some(DATA_TYPE))
        && !crate::applications::is_application(store, o)
}

pub fn named_by(store: &Store, v: Obj) -> Option<Obj> {
    held_by(store, v).filter(|n| is_data_value(store, *n))
}

fn held_by(store: &Store, v: Obj) -> Option<Obj> {
    let n = (store.class_of(v).ok() == Some(INSTANCE_VALUE)).then(|| one(store, v, instance_value::INSTANCE)).flatten()?;
    let sits = store.class_of(n).ok() == Some(INSTANCE_SPECIFICATION) && crate::applications::sits_as_application(store, n);
    (sits && !crate::applications::is_application(store, n)).then_some(n)
}

fn naming(store: &Store, n: Obj) -> Option<Obj> {
    store.referring(n).filter(|(_, prop)| *prop == instance_value::INSTANCE).map(|(v, _)| v).find(|v| store.is_alive(*v))
}

pub fn holder_of(store: &Store, n: Obj) -> Option<(Obj, Obj)> {
    if !is_data_value(store, n) {
        return None;
    }
    let s = crate::objects::slot_holding(store, naming(store, n)?)?;
    let (holder, _) = store.container(s).ok().flatten()?;
    Some((s, holder))
}

fn holders(store: &Store, o: Obj) -> Vec<(Obj, Obj)> {
    let (mut out, mut at) = (Vec::new(), o);
    while out.len() < MAX_DEPTH
        && let Some((s, holder)) = holder_of(store, at)
    {
        out.push((s, holder));
        at = holder;
    }
    out
}

pub fn root(store: &Store, o: Obj) -> Obj {
    holders(store, o).last().map_or(o, |(_, holder)| *holder)
}

pub fn held_at(store: &Store, n: Obj) -> Option<(Obj, String)> {
    let held = holders(store, n);
    let (_, top) = held.last()?;
    let fields = held.iter().rev().map(|(s, _)| crate::slots::feature_of(store, *s).map(|f| name_of(store, f)).unwrap_or_default());
    Some((*top, fields.collect::<Vec<_>>().join(".")))
}

pub fn path(store: &Store, n: Obj, holder_said: &dyn Fn(Obj) -> String) -> String {
    match held_at(store, n) {
        Some((top, fields)) => format!("{}.{fields}", holder_said(top)),
        None => holder_said(n),
    }
}

pub fn outermost_slot(store: &Store, part: Obj) -> Option<Obj> {
    let mut found = named_by(store, part).and_then(|_| crate::objects::slot_holding(store, part));
    let (mut at, mut steps) = (part, 0);
    while steps < MAX_DEPTH * 4 {
        steps += 1;
        let up = match holder_of(store, at) {
            Some((s, _)) => {
                found = Some(s);
                s
            }
            None => match store.container(at).ok().flatten() {
                Some((up, _)) => up,
                None => break,
            },
        };
        at = up;
    }
    found
}

fn named_within(store: &Store, held: &BTreeSet<Obj>) -> Vec<Obj> {
    let (mut out, mut seen) = (Vec::new(), held.clone());
    let mut open: Vec<Obj> = held.iter().filter_map(|v| held_by(store, *v)).collect();
    let mut at = 0;
    while at < open.len() {
        let n = open[at];
        at += 1;
        if !seen.insert(n) {
            continue;
        }
        out.push(n);
        let inside = archforge_diagram::within(store, n).unwrap_or_default();
        seen.extend(inside.iter().copied());
        open.extend(inside.into_iter().filter_map(|v| held_by(store, v)));
    }
    out
}

pub(crate) fn taken_along(store: &Store, taken: &BTreeSet<Obj>) -> Vec<Obj> {
    named_within(store, taken).into_iter().flat_map(|n| archforge_diagram::within(store, n).unwrap_or_default()).collect()
}

pub(crate) fn destroy(store: &mut Store, o: Obj) -> Result<usize, Invalid> {
    let held: BTreeSet<Obj> = archforge_diagram::within(store, o)?.into_iter().collect();
    let nested = going_with(store, &held);
    store.transaction(|st| {
        let mut gone = 0;
        for going in std::iter::once(o).chain(nested.iter().copied()) {
            gone += archforge_diagram::remove_views_of(st, going)?;
        }
        gone += archforge_core::destroy_with_links(st, o)?;
        for n in &nested {
            let naming: Vec<Obj> =
                st.referring(*n).filter(|(v, prop)| *prop == instance_value::INSTANCE && st.is_alive(*v)).map(|(v, _)| v).collect();
            for v in naming {
                gone += archforge_core::destroy_with_links(st, v)?;
            }
        }
        for n in nested {
            if st.is_alive(n) {
                gone += archforge_core::destroy_with_links(st, n)?;
            }
        }
        Ok(gone)
    })
}

fn going_with(store: &Store, held: &BTreeSet<Obj>) -> Vec<Obj> {
    let mut going = named_within(store, held);
    loop {
        let inside: BTreeSet<Obj> =
            held.iter().copied().chain(going.iter().flat_map(|n| archforge_diagram::within(store, *n).unwrap_or_default())).collect();
        let named_inside = |n: &Obj| {
            store.referring(*n).filter(|(v, prop)| *prop == instance_value::INSTANCE && store.is_alive(*v)).all(|(v, _)| inside.contains(&v))
        };
        let was = going.len();
        going.retain(named_inside);
        if going.len() == was {
            return going;
        }
    }
}

pub(crate) fn make(store: &mut Store, data: &DataValue, ty: Option<Obj>) -> Result<Obj, CommandError> {
    if data.as_is {
        return Err(fault("a data value given by its id alone is one its slot holds"));
    }
    let model = crate::commands::model(store)?;
    let n = store.create(INSTANCE_SPECIFICATION).map_err(fail)?;
    store.push(n, instance_specification::CLASSIFIER, MofValue::Ref(data.data_type)).map_err(fail)?;
    store.push(model, archforge_core::model::MEMBER, MofValue::Ref(n)).map_err(fail)?;
    write_fields(store, n, data)?;
    let v = store.create(INSTANCE_VALUE).map_err(fail)?;
    store.set(v, instance_value::INSTANCE, MofValue::Ref(n)).map_err(fail)?;
    store.set(v, typed_element::TYPE, ty.map_or(MofValue::Null, MofValue::Ref)).map_err(fail)?;
    Ok(v)
}

pub(crate) fn write(store: &mut Store, v: Obj, data: &DataValue, ty: Option<Obj>) -> Result<bool, CommandError> {
    let Some(n) = named_by(store, v).filter(|n| crate::objects::classifiers_of(store, *n) == [data.data_type]) else { return Ok(false) };
    if data.as_is {
        return Ok(Some(n) == data.kept);
    }
    write_fields(store, n, data)?;
    if one(store, v, typed_element::TYPE) != ty {
        store.set(v, typed_element::TYPE, ty.map_or(MofValue::Null, MofValue::Ref)).map_err(fail)?;
    }
    Ok(true)
}

fn write_fields(store: &mut Store, n: Obj, data: &DataValue) -> Result<(), CommandError> {
    let given: BTreeSet<Obj> = data.fields.iter().map(|(f, _)| *f).collect();
    for s in crate::objects::slots(store, n) {
        if !crate::slots::feature_of(store, s).is_some_and(|f| given.contains(&f)) {
            destroy(store, s).map_err(fail)?;
        }
    }
    for (at, (f, values)) in data.fields.iter().enumerate() {
        if !crate::objects::slots(store, n).iter().any(|s| crate::slots::feature_of(store, *s) == Some(*f)) {
            let s = store.create(crate::SLOT).map_err(fail)?;
            store.set(s, slot::DEFINING_FEATURE, MofValue::Ref(*f)).map_err(fail)?;
            let place = u32::try_from(at).map_err(|_| fault("a data value holds too many fields"))?;
            let place = place.min(u32::try_from(crate::objects::slots(store, n).len()).unwrap_or(u32::MAX));
            store.insert(n, instance_specification::SLOT, place, MofValue::Ref(s)).map_err(fail)?;
        }
        crate::slots::set_slot(store, n, *f, values)?;
    }
    Ok(())
}

pub(crate) fn key(store: &Store, n: Obj, depth: usize) -> Vec<(Option<Obj>, Vec<Key>)> {
    let fields = crate::objects::slots(store, n).into_iter().map(|s| {
        let values =
            crate::objects::values_of(store, s).map(|v| if depth == 0 { Key::Unread(v) } else { crate::values::key_within(store, v, depth - 1) });
        (crate::slots::feature_of(store, s), values.collect())
    });
    fields.collect()
}

pub(crate) const KEY_DEPTH: usize = MAX_DEPTH;
