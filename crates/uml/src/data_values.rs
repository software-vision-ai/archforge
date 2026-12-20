//! Data values (AR-949): the value of a slot whose feature a data type types, such as an `Address`,
//! kept field by field as UML 2.5.1 keeps it (§9.8.3, §9.9.10), never as text. The slot holds an
//! InstanceValue that names an InstanceSpecification of the data type, the data value, and that
//! holds a slot for each field given, in the data type's attribute order ([`DataValue`]). A card
//! writes it `address = (street = "1 Main St", city = "Springfield")`.
//!
//! UML gives no slot, value or instance a composite that holds an InstanceSpecification, so the
//! project's Model holds a data value at its top level, as it holds a stereotype application; no
//! package does, so Models, search and a classifier's instances never list one, and a data value is
//! no object ([`crate::objects::is_object`]). It has no UML owner: an exporter places it in its
//! holder's package. Exactly one InstanceValue names a data value, and the value it is goes with it:
//! every place a slot or a value goes does so through one helper, `destroy`, so none is left that nothing names,
//! nor a value naming one that is gone. Given again, a data value is written in place
//! (`values::write`): it, its slots and their values keep their ids. One given anew is a copy,
//! never shared.
//!
//! Where a data value is said, it is said by its holder ([`path`]): `ann.address`, and its field
//! `ann.address.street`, in a refusal, a finding and a comparison alike. A finding about it shows on
//! the object or the link that holds it at any depth ([`root`]). A primitive type of the model's own
//! is no data type here: its values stay text, as an enumeration's are its literals.

use std::collections::BTreeSet;

use archforge_engine::CommandError;
use archforge_mof::{Invalid, Obj, Store, Value as MofValue};

use crate::commands::{fail, name_of};
use crate::values::{Key, Value};
use crate::{DATA_TYPE, INSTANCE_SPECIFICATION, INSTANCE_VALUE, instance_specification, instance_value, slot, typed_element};

/// How deep data values inside data values are read: a file may close a circle of them.
pub(crate) const MAX_DEPTH: usize = 16;

/// A value of a data type as it is given: its type and, in the type's attribute order, each field
/// given with its values. A field left out has no slot. `kept` is the data value it is given as, by
/// its id, which a slot that holds it keeps wherever the value now stands; `as_is` when it is given by
/// its id alone, which keeps it as it is, its fields unread and unwritten. Two are the same value by
/// their type and fields, or, given as they are, by the data value they keep.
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

/// The live element `o` names under the single reference `prop`, when it names one.
fn one(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

/// The data type whose data values `feature` takes: its type, when that is a data type by its metaclass
/// itself, never a primitive type or an enumeration, of the model's own, never a UML metaclass nor a
/// template parameter's own classifier, which stands for a type not chosen yet.
pub fn data_type(store: &Store, feature: Obj) -> Option<Obj> {
    let ty = one(store, feature, typed_element::TYPE)?;
    let own = !crate::profiles::is_metaclass(store, ty) && !crate::templates::is_parameter_element(store, ty);
    (store.class_of(ty).ok() == Some(DATA_TYPE) && own).then_some(ty)
}

/// Whether `o` is a data value: an InstanceSpecification, by its metaclass itself, that sits where a
/// stereotype application does, the Model holding it or nothing, that a data type classifies and no
/// stereotype does.
pub fn is_data_value(store: &Store, o: Obj) -> bool {
    store.is_alive(o)
        && crate::applications::sits_as_application(store, o)
        && crate::objects::classifiers_of(store, o).iter().any(|c| store.class_of(*c).ok() == Some(DATA_TYPE))
        && !crate::applications::is_application(store, o)
}

/// The data value the value `v` names, when it is an InstanceValue that names one.
pub fn named_by(store: &Store, v: Obj) -> Option<Obj> {
    held_by(store, v).filter(|n| is_data_value(store, *n))
}

/// The instance the value `v` names where it sits as a data value does, whatever classifies it: a data
/// type that went before it in the same removal leaves it none.
fn held_by(store: &Store, v: Obj) -> Option<Obj> {
    let n = (store.class_of(v).ok() == Some(INSTANCE_VALUE)).then(|| one(store, v, instance_value::INSTANCE)).flatten()?;
    let sits = store.class_of(n).ok() == Some(INSTANCE_SPECIFICATION) && crate::applications::sits_as_application(store, n);
    (sits && !crate::applications::is_application(store, n)).then_some(n)
}

/// The InstanceValue that names the data value `n`, the first where a file gives it several.
fn naming(store: &Store, n: Obj) -> Option<Obj> {
    store.referring(n).filter(|(_, prop)| *prop == instance_value::INSTANCE).map(|(v, _)| v).find(|v| store.is_alive(*v))
}

/// The slot whose value names the data value `n`, and what holds that slot: an object, a link or
/// another data value. None for anything that is no data value, and for one no slot's value names.
pub fn holder_of(store: &Store, n: Obj) -> Option<(Obj, Obj)> {
    if !is_data_value(store, n) {
        return None;
    }
    let s = crate::objects::slot_holding(store, naming(store, n)?)?;
    let (holder, _) = store.container(s).ok().flatten()?;
    Some((s, holder))
}

/// The holders of `o` outward, each slot that holds it at any depth with what holds that slot, the
/// nearest first: none for anything that is no data value.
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

/// What `o` stands for where a finding, a refusal or the window places it: the object or the link
/// whose slot holds the data value `o` at any depth; `o` itself for anything else.
pub fn root(store: &Store, o: Obj) -> Obj {
    holders(store, o).last().map_or(o, |(_, holder)| *holder)
}

/// Where the data value `n` sits: the object or the link whose slot holds it at any depth, and the name
/// of each field down to it, `address`, or `address.geo` for one inside another. None for anything that
/// is no data value a slot holds.
pub fn held_at(store: &Store, n: Obj) -> Option<(Obj, String)> {
    let held = holders(store, n);
    let (_, top) = held.last()?;
    let fields = held.iter().rev().map(|(s, _)| crate::slots::feature_of(store, *s).map(|f| name_of(store, f)).unwrap_or_default());
    Some((*top, fields.collect::<Vec<_>>().join(".")))
}

/// The data value `n` said by its holder, `ann.address`: the object or the link that holds it at any
/// depth as `holder_said` says it, then the name of each field down to it ([`held_at`]). Anything else
/// as `holder_said` says it.
pub fn path(store: &Store, n: Obj, holder_said: &dyn Fn(Obj) -> String) -> String {
    match held_at(store, n) {
        Some((top, fields)) => format!("{}.{fields}", holder_said(top)),
        None => holder_said(n),
    }
}

/// The slot outermost among those that hold `part` through a data value: `part` being a data value, a
/// slot or a value inside one, or a value that names one. None for anything else, the holder's slot
/// itself among it, so a comparison says a change inside a data value as its holder's slot changed.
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

/// The data values the values among `held` name, and those their own values name, at any depth, the
/// outer ones first, none of `held` among them.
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

/// What goes with `taken`, a removal's every element with what each holds: the data values the values
/// among them name, at any depth, as [`destroy`] takes them along, each with what it holds.
pub(crate) fn taken_along(store: &Store, taken: &BTreeSet<Obj>) -> Vec<Obj> {
    named_within(store, taken).into_iter().flat_map(|n| archforge_diagram::within(store, n).unwrap_or_default()).collect()
}

/// Destroys `o` with what it holds and the links at any of it, then each data value a value among them
/// names, at any depth, that nothing else names ([`going_with`]): a value, a slot, an object, a link, a
/// package or anything else that holds them, each with what diagrams draw of it, a value's paths
/// (AR-951) among it. Every place a slot or its value goes does so through this, so no data value is
/// left that nothing names (AR-949) and no path is left that shows nothing. Gives how many objects went.
pub(crate) fn destroy(store: &mut Store, o: Obj) -> Result<usize, Invalid> {
    let held: BTreeSet<Obj> = archforge_diagram::within(store, o)?.into_iter().collect();
    let nested = going_with(store, &held);
    store.transaction(|st| {
        let mut gone = 0;
        for going in std::iter::once(o).chain(nested.iter().copied()) {
            gone += archforge_diagram::remove_views_of(st, going)?;
        }
        gone += archforge_core::destroy_with_links(st, o)?;
        // What names them goes first: in a circle each is named from inside another that goes.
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

/// The data values the values among `held` name, at any depth ([`named_within`]), that no value but one
/// among `held` or inside them names: those that go with `held`. A circle of them, which a file may hold,
/// a data value whose field names itself or one outside it, goes whole, as only what goes names it.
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

/// A new InstanceValue typed by `ty` that names a new data value holding `data`, which the Model holds;
/// refused for a data value kept as it is, which is never made anew.
pub(crate) fn make(store: &mut Store, data: &DataValue, ty: Option<Obj>) -> Result<Obj, CommandError> {
    if data.as_is {
        return Err(CommandError::new("a data value given by its id alone is one its slot holds"));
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

/// Writes `data`, typed by `ty`, into the value `v` in place, while `v` names a data value of `data`'s
/// type alone; gives whether it does. The data value keeps its id, and so do each slot of a field given
/// and each value written over ([`crate::slots::set_slot`]); a field left out loses its slot. One kept as
/// it is is written where `v` names it, and nothing of it changes.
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

/// Gives the data value `n` a slot for each field of `data`, in its order, holding its values, and takes
/// away every other slot with its values.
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
            let place = u32::try_from(at).map_err(|_| CommandError::new("a data value holds too many fields"))?;
            let place = place.min(u32::try_from(crate::objects::slots(store, n).len()).unwrap_or(u32::MAX));
            store.insert(n, instance_specification::SLOT, place, MofValue::Ref(s)).map_err(fail)?;
        }
        crate::slots::set_slot(store, n, *f, values)?;
    }
    Ok(())
}

/// What tells the data value `n` from another: each of its fields with what tells its values apart, in
/// its slots' order, so two that say the same are one value (UML 2.5.1 §10.2.3).
pub(crate) fn key(store: &Store, n: Obj, depth: usize) -> Vec<(Option<Obj>, Vec<Key>)> {
    let fields = crate::objects::slots(store, n).into_iter().map(|s| {
        let values =
            crate::objects::values_of(store, s).map(|v| if depth == 0 { Key::Unread(v) } else { crate::values::key_within(store, v, depth - 1) });
        (crate::slots::feature_of(store, s), values.collect())
    });
    fields.collect()
}

/// The depth [`key`] starts at.
pub(crate) const KEY_DEPTH: usize = MAX_DEPTH;
