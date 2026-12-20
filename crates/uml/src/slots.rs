//! An object's slots (AR-952): the values it has for the features of its classifiers.
//!
//! An object may have a slot for each feature [`slottable_features`] gives its classifiers, their
//! own attributes and those they inherit (UML 2.5.1, `Classifier::allSlottableFeatures`). Its values
//! are read as a stereotype's are, by the feature's type, as many as its multiplicity allows and
//! each once while it is unique, but for the lower bound: an object says what is known of it, so
//! fewer are taken ([`read_values`]). A feature left out has no slot; one that is null has a slot
//! holding null alone. A slot is edited in place ([`set_slot`]): it keeps its id, and so does each
//! value whose metaclass fits what it takes, so a comparison shows the one value changed and two
//! branches that change it meet in one row.
//!
//! The values of a feature typed by a class, an interface or an association class are objects
//! ([`object_type`], AR-955): each is an InstanceValue that refers to an instance of the type
//! (UML 2.5.1 §9.9.10), given by its id or by the name it alone has among those the feature takes
//! ([`candidates`]), so it says the object's name of the day and is the same value however it was
//! given. Only a slot reads its values so. A default and a stereotype's value of such a type stay
//! the text of an expression ([`crate::values::ValueForm`]), and so does a slot's value of a data
//! type. How a value reads back is decided once ([`read_back`]).
//!
//! A file, a merge or a change to its classifiers may leave an object two slots for one feature, or
//! one for a feature it may no longer have one for. Such a slot is never set, only listed and
//! cleared. The commands reach an object alone ([`crate::objects::is_object`]): never a link of an
//! association, whose slots name its objects, nor a stereotype application or a literal. A diagram
//! that shows the object may show a slot's type ([`crate::slot_types`]), which is its layout alone
//! (AR-953).

use std::cell::LazyCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, Reason, SlotRule};
use archforge_mof::{Obj, PropId, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::applications::{ValueProblem, bounds_text, name_or_id, read_some, read_typed, structure_diagram_param};
use crate::commands::{fail, id_of, name_of, refuse, short, text, uuid_of};
use crate::objects::{classifiers_of, element_named, has_objects, in_models_order, instance_of, is_object, slots, values_of};
use crate::values::{self, Value as Given};
use crate::{ASSOCIATION_CLASS, CLASS, INSTANCE_SPECIFICATION, INTERFACE, SLOT, VisibilityKind, instance_specification, slot, typed_element};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The live element `o` names under the single reference `prop`, when it names one.
fn one(store: &Store, o: Obj, prop: PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

/// The live elements `o` lists under `prop`, in their order.
fn refs(store: &Store, o: Obj, prop: PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

/// `all`, each once, where it comes first.
fn once(all: impl IntoIterator<Item = Obj>) -> Vec<Obj> {
    let mut seen = BTreeSet::new();
    all.into_iter().filter(|o| seen.insert(*o)).collect()
}

/// The features an object of `classifiers` may have a slot for: what each classifier gives, in
/// their order, each feature once. A classifier gives its own and those it inherits, the nearest
/// first, without any that another of them redefines.
pub fn slottable_features(store: &Store, classifiers: &[Obj]) -> Vec<Obj> {
    let generals = |at: Obj| crate::relations::generals(store, at);
    once(classifiers.iter().flat_map(|c| given_by(store, *c, generals)))
}

/// The features an object of `classifiers` may have a slot for once the generalizations `gone` are
/// removed (AR-940): what [`slottable_features`] gives as if they were not there.
pub(crate) fn slottable_without(store: &Store, classifiers: &[Obj], gone: &BTreeSet<Obj>) -> BTreeSet<Obj> {
    let generals = |at: Obj| {
        let kept = refs(store, at, crate::classifier::GENERALIZATION).into_iter().filter(|g| !gone.contains(g));
        kept.filter_map(|g| one(store, g, crate::generalization::GENERAL)).collect()
    };
    classifiers.iter().flat_map(|c| given_by(store, *c, generals)).collect()
}

/// The features an object of the classifier `c` alone may have a slot for: the attributes `c` owns,
/// association ends among them, and what it joins when it is an association class; then those of
/// the classifiers it specializes through `generals`, at any depth, the nearest first, private
/// attributes included and an association class's private ends left out. One that another of them
/// redefines, directly or through others, is replaced by it wherever the redefinition sits. An end
/// its association owns is never its classes', nor a realized interface's attribute the realizing
/// class's.
fn given_by(store: &Store, c: Obj, generals: impl Fn(Obj) -> Vec<Obj>) -> Vec<Obj> {
    let all = once(reached(c, generals).flat_map(|g| members(store, g, g != c)));
    let mut replaced = BTreeSet::new();
    let redefines = |p: Obj| crate::modifiers::redefines(store, p).into_iter().filter(move |t| *t != p);
    let mut open: Vec<Obj> = all.iter().flat_map(|p| redefines(*p)).collect();
    while let Some(p) = open.pop() {
        if replaced.insert(p) {
            open.extend(redefines(p));
        }
    }
    all.into_iter().filter(|p| !replaced.contains(p)).collect()
}

/// Whether an attribute or an end of `c`, or of a classifier it specializes, redefines `feature`,
/// directly or through others, whatever kind of classifier a file gives it to.
pub(crate) fn redefined_in(store: &Store, c: Obj, feature: Obj) -> bool {
    let generals: BTreeSet<Obj> = with_generals(store, c).collect();
    let given =
        |p: Obj| owner_of(store, p).is_some_and(|o| generals.contains(&o)) || generals.iter().any(|g| crate::nary::ends(store, *g).contains(&p));
    let (mut open, mut seen) = (vec![feature], BTreeSet::from([feature]));
    while let Some(at) = open.pop() {
        for (p, prop) in store.referrers(at) {
            if prop == crate::property::REDEFINED_PROPERTY && store.is_alive(p) && seen.insert(p) {
                if given(p) {
                    return true;
                }
                open.push(p);
            }
        }
    }
    false
}

/// `c`, then the classifiers it specializes at any depth, the nearest first, each read as it is reached.
pub(crate) fn with_generals(store: &Store, c: Obj) -> impl Iterator<Item = Obj> + '_ {
    reached(c, move |at| crate::relations::generals(store, at))
}

/// `c`, then what `generals` gives of it and of each it gives, at any depth, the nearest first, each
/// once and read as it is reached.
fn reached(c: Obj, generals: impl Fn(Obj) -> Vec<Obj>) -> impl Iterator<Item = Obj> {
    let (mut next, mut seen) = (VecDeque::from([c]), BTreeSet::from([c]));
    std::iter::from_fn(move || {
        let at = next.pop_front()?;
        next.extend(generals(at).into_iter().filter(|g| seen.insert(*g)));
        Some(at)
    })
}

/// The structural features `c` itself has, its attributes before its ends, a private end left out
/// when `inherited`.
fn members(store: &Store, c: Obj, inherited: bool) -> Vec<Obj> {
    let mut out = crate::members::member_lists(store, c).map(|(attributes, _)| refs(store, c, attributes)).unwrap_or_default();
    if store.class_of(c).ok() == Some(ASSOCIATION_CLASS) {
        let private = |p: Obj| crate::figures::visibility_kind(store, p) == Some(VisibilityKind::Private);
        out.extend(crate::nary::ends(store, c).into_iter().filter(|p| !(inherited && private(*p))));
    }
    out
}

/// Whether [`members`] gives `feature` for `c`: `c` owns it, or it is an end of `c`, an association
/// class, and not a private one when `inherited`.
fn has_member(store: &Store, c: Obj, feature: Obj, inherited: bool) -> bool {
    if store.class_of(c).ok() == Some(ASSOCIATION_CLASS) && one(store, feature, crate::property::ASSOCIATION) == Some(c) {
        return !(inherited && crate::figures::visibility_kind(store, feature) == Some(VisibilityKind::Private));
    }
    owner_of(store, feature) == Some(c)
}

/// The features among `asked` that an object of `classifiers` has from a classifier one of them
/// specializes and from none of them itself, one redefined on the way too: where a feature comes from,
/// while [`slottable_features`] says whether it may have a slot. The generals are read
/// no further than the last of these, as a card asks it every frame.
pub(crate) fn inherited_among(store: &Store, classifiers: &[Obj], asked: &BTreeSet<Obj>) -> BTreeSet<Obj> {
    let own = |f: &Obj| classifiers.iter().any(|c| has_member(store, *c, *f, false));
    let (mut open, mut out): (Vec<Obj>, _) = (asked.iter().copied().filter(|f| !own(f)).collect(), BTreeSet::new());
    for c in classifiers {
        let mut generals = with_generals(store, *c).skip(1);
        while !open.is_empty()
            && let Some(g) = generals.next()
        {
            let (has, rest) = open.into_iter().partition(|f| has_member(store, g, *f, true));
            out.extend::<Vec<Obj>>(has);
            open = rest;
        }
    }
    out
}

/// Whether the feature of the slot `s` has a type its row can show. A diagram's setting to show it says
/// something only then, and stays as it was set whatever rows the card has room for.
pub fn is_typed(store: &Store, s: Obj) -> bool {
    feature_of(store, s).is_some_and(|f| crate::figures::type_name(store, f).is_some())
}

/// The feature the slot `s` holds values of, none for a slot a file gave none.
pub(crate) fn feature_of(store: &Store, s: Obj) -> Option<Obj> {
    one(store, s, slot::DEFINING_FEATURE)
}

/// The slots the object `o` has for `feature`, in its order: one at most, but from a file or a merge.
fn slots_for(store: &Store, o: Obj, feature: Obj) -> Vec<Obj> {
    slots(store, o).into_iter().filter(|s| feature_of(store, *s) == Some(feature)).collect()
}

/// The refusal under `feature` of the object `o`'s feature named `feature`, for `why`.
fn refused(store: &Store, o: Obj, feature: &str, why: SlotRule, said: impl FnOnce(&str) -> String) -> CommandError {
    let object = said_as(store, o);
    let said = said(&format!("the object {object}"));
    refuse("feature", said).because(Reason::SlotRefused { object: object.into(), feature: feature.into(), why })
}

/// The type of `feature` when its values are objects of it (AR-955): a class, an interface or an
/// association class of the model, by its metaclass itself. None when they are read as text: for any
/// other type, or none; for a UML metaclass, which types a stereotype's extension and no object; and
/// for a template parameter's own classifier, which stands for a type not chosen yet.
pub fn object_type(store: &Store, feature: Obj) -> Option<Obj> {
    let ty = one(store, feature, typed_element::TYPE)?;
    let of_objects = store.class_of(ty).is_ok_and(|c| [CLASS, INTERFACE, ASSOCIATION_CLASS].contains(&c));
    (of_objects && !crate::profiles::is_metaclass(store, ty) && !crate::templates::is_parameter_element(store, ty)).then_some(ty)
}

/// The objects a slot of `feature` may name, in the order Models lists them: the instances of its
/// type (`objects::instance_of`), never a link, a stereotype application or a literal. None for a
/// feature whose values are no objects.
pub fn candidates(store: &Store, feature: Obj) -> Vec<Obj> {
    let Some(ty) = object_type(store, feature) else { return Vec::new() };
    in_models_order(store, &store.alive().filter(|o| is_object(store, *o) && instance_of(store, &classifiers_of(store, *o), ty)).collect())
}

/// The live element with the id `text` holds.
fn with_id(store: &Store, text: &str) -> Option<Obj> {
    Uuid::parse(text).and_then(|u| store.by_uuid(u)).filter(|o| store.is_alive(*o))
}

/// Those of `all` with the name `wanted`: exactly, else whatever the case.
fn named(store: &Store, all: &[Obj], wanted: &str) -> Vec<Obj> {
    let among = |is: &dyn Fn(&str) -> bool| all.iter().copied().filter(|o| is(&name_of(store, *o))).collect::<Vec<_>>();
    let exactly = among(&|n| n == wanted);
    if exactly.is_empty() { among(&|n| n.to_lowercase() == wanted.to_lowercase()) } else { exactly }
}

/// The instance of `ty` that `text` names: the one with that id; else the one of `among`
/// ([`candidates`]) with that name ([`named`]). The problem when there is none: an element that is
/// no object, an object of another classifier, a name several of `among` have, and a text that is
/// the name or the id of nothing here.
fn read_object(store: &Store, ty: Obj, among: &LazyCell<Vec<Obj>, impl FnOnce() -> Vec<Obj>>, text: &str) -> Result<Given, ValueProblem> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ValueProblem::Empty);
    }
    if let Some(o) = with_id(store, text) {
        return match is_object(store, o) {
            false => Err(ValueProblem::NotAnObject(o)),
            true if instance_of(store, &classifiers_of(store, o), ty) => Ok(Given::Instance(o)),
            true => Err(ValueProblem::NoInstance(o, ty)),
        };
    }
    let found = named(store, among, text);
    match found.as_slice() {
        [o] => Ok(Given::Instance(*o)),
        [first, ..] => Err(ValueProblem::SeveralObjects(name_of(store, *first), found.len())),
        [] => {
            let all: Vec<Obj> = store.alive().filter(|o| is_object(store, *o)).collect();
            let other = named(store, &all, text).first().copied();
            Err(other.map_or_else(|| ValueProblem::NoObject(short(text)), |o| ValueProblem::NoInstance(o, ty)))
        }
    }
}

/// One value given for an object's feature, as `uml.slot.set` takes it: its text, null, a data value's
/// fields, each by its name or its id with its values, and the id of the data value it is, when it is
/// given as one, or the id alone of a value the slot holds, a data value or an object, kept as it is
/// (AR-949, AR-946).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Text(String),
    Null,
    Fields { id: Option<String>, fields: Vec<(String, Vec<Item>)> },
    Held(String),
}

impl Item {
    /// The item as a refusal of one given twice says it, cut short.
    fn said(&self) -> String {
        match self {
            Item::Text(text) => short(text.trim()),
            Item::Null => "null".into(),
            Item::Fields { fields, .. } => short(&format!("({})", fields.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>().join(", "))),
            Item::Held(id) => short(id),
        }
    }
}

/// The values of `feature` an object is given, each as typed or none for null, read as a
/// stereotype's are ([`crate::applications::read_values`]) but for the lower bound, which an object
/// may not reach; for a feature whose values are objects, each the object its text names
/// ([`object_type`]); and for one a data type types, a data value given field by field
/// ([`crate::data_values::data_type`]), or the text of an expression as before. Null stands alone; no
/// value at all, or one of nothing but spaces, is a problem, as a feature without a value has no slot.
pub fn read_values(store: &Store, feature: Obj, given: &[Item]) -> Result<Vec<Given>, ValueProblem> {
    match given {
        [] => Err(ValueProblem::Missing),
        [Item::Null] => Ok(vec![Given::Null]),
        _ if given.contains(&Item::Null) => Err(ValueProblem::NullAmongValues),
        _ => {
            let ty = object_type(store, feature);
            let among = LazyCell::new(|| candidates(store, feature));
            let read = |item: &Item| match item {
                Item::Text(text) => ty.map_or_else(|| read_typed(store, feature, text), |ty| read_object(store, ty, &among, text)),
                Item::Fields { id, fields } => read_data(store, feature, (id.as_deref(), fields), &item.said()),
                Item::Held(id) => read_held(store, feature, id),
                Item::Null => Err(ValueProblem::NullAmongValues),
            };
            read_some(store, feature, given, read, Item::said).map_err(|e| if e == ValueProblem::Empty { ValueProblem::Missing } else { e })
        }
    }
}

/// The data value of `feature`'s data type that `fields` give, each field once, by its id or its name,
/// its values read as a slot's are, kept as the data value `id` names; `said` the fields as a refusal
/// says them where `feature` takes no data value.
fn read_data(store: &Store, feature: Obj, (id, fields): (Option<&str>, &[(String, Vec<Item>)]), said: &str) -> Result<Given, ValueProblem> {
    let Some(dt) = crate::data_values::data_type(store, feature) else {
        return Err(match object_type(store, feature) {
            Some(_) => ValueProblem::NoObject(said.to_string()),
            None => ValueProblem::Malformed(values::ValueError::Malformed(said.to_string(), values::form_of(store, feature))),
        });
    };
    let may = slottable_features(store, &[dt]);
    let mut given: BTreeMap<Obj, Vec<Given>> = BTreeMap::new();
    for (key, items) in fields {
        let found = with_id(store, key).filter(|f| may.contains(f)).map_or_else(|| named(store, &may, key), |f| vec![f]);
        let [f] = found.as_slice() else { return Err(ValueProblem::NoField(short(key), dt)) };
        let values = read_values(store, *f, items).map_err(|e| e.in_field(*f))?;
        if given.insert(*f, values).is_some() {
            return Err(ValueProblem::NoField(short(key), dt));
        }
    }
    let fields = may.into_iter().filter_map(|f| Some((f, given.remove(&f)?))).collect();
    let kept = id.and_then(|id| with_id(store, id)).filter(|n| crate::data_values::is_data_value(store, *n));
    Ok(Given::Data(Box::new(crate::data_values::DataValue { data_type: dt, fields, kept, as_is: false })))
}

/// The data value `id` names, of `feature`'s data type, kept as it is; any other id refused as
/// [`ValueProblem::NotHeld`], as is one no slot of `feature` holds ([`set_slot`]).
fn read_held(store: &Store, feature: Obj, id: &str) -> Result<Given, ValueProblem> {
    let dt = crate::data_values::data_type(store, feature);
    let of_type = |n: &Obj| crate::data_values::is_data_value(store, *n) && dt.is_some_and(|dt| classifiers_of(store, *n) == [dt]);
    let (Some(n), Some(dt)) = (with_id(store, id).filter(of_type), dt) else { return Err(ValueProblem::NotHeld(short(id))) };
    Ok(Given::Data(Box::new(crate::data_values::DataValue { data_type: dt, fields: Vec::new(), kept: Some(n), as_is: true })))
}

/// Whether the value `v` of `feature`, given again by the text it has, or an object by its id, would be
/// another value, as one of another type that a file or a merge gave is: the String `007` of an Integer
/// reads as 7. Never a data value, which is given again by its id, never as text (AR-949).
pub fn converts(store: &Store, feature: Obj, v: Obj) -> bool {
    let given = match read_back(store, feature, v) {
        ReadBack::Data(_) => return false,
        ReadBack::Object(id) => id.to_string(),
        _ => values::text(store, v),
    };
    let again = read_values(store, feature, &[Item::Text(given)]);
    again.is_ok_and(|again| again.first() != values::stored(store, v).as_ref())
}

/// A value of an object's feature as it reads back ([`read_back`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadBack {
    /// The object it names, by the id that gives it back, of a feature whose values are objects.
    Object(Uuid),
    /// Null, said explicitly.
    Null,
    /// The text that gives it back.
    Text(String),
    /// What nothing typed for the feature gives back, only read.
    ReadOnly(values::ReadOnly),
    /// A data value, by its id: its fields are its own slots ([`listed`], AR-949).
    Data(Uuid),
}

/// How the value specification `v` of `feature` reads back: null as null; for a feature whose values
/// are objects ([`object_type`]), the object it names, and anything else, such as the text an older
/// build kept, read only; for any other feature its text, or read only when no text gives it back
/// ([`values::read_only`]), an object it names among that.
pub fn read_back(store: &Store, feature: Obj, v: Obj) -> ReadBack {
    read_back_as(store, feature, v, usize::MAX)
}

/// [`read_back`] for an editor, which draws it every frame: no more than the first `chars` characters of
/// a value that is only read are read, and a text longer than [`values::MAX_TEXT`] is one too, as no field
/// may enter it.
pub fn read_back_within(store: &Store, feature: Obj, v: Obj, chars: usize) -> ReadBack {
    // Told by what the store shares, before anything copies it.
    if values::is_too_long(store, v) { ReadBack::ReadOnly(values::told(store, v, chars)) } else { read_back_as(store, feature, v, chars) }
}

fn read_back_as(store: &Store, feature: Obj, v: Obj, chars: usize) -> ReadBack {
    let told = || ReadBack::ReadOnly(values::told(store, v, chars));
    match (object_type(store, feature), values::stored(store, v)) {
        (_, Some(Given::Null)) => ReadBack::Null,
        (_, Some(Given::Instance(n))) if crate::data_values::is_data_value(store, n) => store.uuid(n).map_or_else(|_| told(), ReadBack::Data),
        (Some(_), Some(Given::Instance(o))) if is_object(store, o) => store.uuid(o).map_or_else(|_| told(), ReadBack::Object),
        (Some(_), _) => told(),
        (None, _) => values::read_only_within(store, v, chars).map_or_else(|| ReadBack::Text(values::text(store, v)), ReadBack::ReadOnly),
    }
}

/// The feature `f` of the object `o` as a refusal or a read names it: by the name `uml.slot.list`
/// gives it ([`listed_name`]), or by its id where it has none.
fn feature_said(store: &Store, o: Obj, f: Obj) -> String {
    let name = listed_name(store, o, f);
    if name.is_empty() { uuid_of(store, f).unwrap_or_default() } else { name }
}

/// The name `uml.slot.list` gives the feature `f` of the object `o`, and the one name a command finds
/// it by ([`feature_named`]), so the two never differ: a link object's end by its name
/// ([`crate::links::end_name`]), its role or else its type's, numbered where two read alike (AR-946);
/// any other by its own name. Every refusal, finding and list that names a slot's feature names it so.
pub(crate) fn listed_name(store: &Store, o: Obj, f: Obj) -> String {
    if crate::links::is_end_of(store, o, f) { crate::links::end_name(store, f) } else { name_of(store, f) }
}

/// The refusal of `o` holding `n` slots for `feature`, where an object has one.
fn has_several(store: &Store, o: Obj, feature: Obj, n: usize) -> CommandError {
    let name = feature_said(store, o, feature);
    refused(store, o, &name, SlotRule::HasSeveral, |object| {
        format!("{object} has {n} slots for {name}, where an object has one; take them away with uml.slot.clear first")
    })
}

/// Gives the object `o` the values `values` of `feature`, each typed by the feature's type, and
/// gives their slot. The slot it has is edited in place: a data value given as one the slot holds, by
/// its id, is that one at whatever place it is given, so it keeps its id (AR-949), and so is a value
/// that says what one the slot holds says, the first that does (AR-951); the others fill the places
/// left in their order, at each a value of the metaclass that keeps the new one written, any other
/// replaced, and the values left over are taken away. The values it has already, in their order, are
/// no change. Each value's paths follow that value, as [`crate::slot_paths`] says. An object with
/// several slots for the feature is refused, as [`SlotRule::HasSeveral`].
pub fn set_slot(store: &mut Store, o: Obj, feature: Obj, values: &[Given]) -> Result<Obj, CommandError> {
    set_slot_keeping(store, o, feature, values, &[])
}

/// [`set_slot`], the value at each place of `kept` that the slot holds being the value given at that
/// place, before any other that says the same: of two values that say the same, the one named keeps
/// its id and its paths. An id of no value the slot holds keeps nothing.
fn set_slot_keeping(store: &mut Store, o: Obj, feature: Obj, values: &[Given], kept: &[Option<Obj>]) -> Result<Obj, CommandError> {
    let s = match slots_for(store, o, feature).as_slice() {
        [] => {
            let s = store.create(SLOT).map_err(fail)?;
            store.set(s, slot::DEFINING_FEATURE, Value::Ref(feature)).map_err(fail)?;
            store.push(o, instance_specification::SLOT, Value::Ref(s)).map_err(fail)?;
            s
        }
        [s] => *s,
        several => return Err(has_several(store, o, feature, several.len())),
    };
    let ty = one(store, feature, typed_element::TYPE);
    let mut free: Vec<Obj> = values_of(store, s).collect();
    let mut want: Vec<Option<Obj>> = values
        .iter()
        .enumerate()
        .map(|(at, value)| {
            let named = kept.get(at).copied().flatten();
            let data = if let Given::Data(data) = value { data.kept } else { None };
            let is = |v: Obj| named == Some(v) || (data.is_some() && crate::data_values::named_by(store, v) == data);
            let i = free.iter().position(|v| is(*v))?;
            Some(free.remove(i))
        })
        .collect();
    for (at, value) in values.iter().enumerate() {
        if let Given::Data(data) = value
            && data.as_is
            && want.get(at).copied().flatten().is_none()
        {
            let id = data.kept.and_then(|n| store.uuid(n).ok()).map(|u| u.to_string()).unwrap_or_default();
            return Err(ValueProblem::NotHeld(id).refusal_named(store, feature_said(store, o, feature)));
        }
    }
    for (place, value) in want.iter_mut().zip(values).filter(|(place, _)| place.is_none()) {
        if let Some(i) = free.iter().position(|v| values::says(store, *v, value)) {
            *place = Some(free.remove(i));
        }
    }
    let mut rest = free.into_iter();
    for place in want.iter_mut().filter(|w| w.is_none()) {
        *place = rest.next();
    }
    let dropped: Vec<Obj> = rest.collect();
    arrange(store, s, want.iter().flatten().chain(&dropped).copied())?;
    for (at, value) in values.iter().enumerate() {
        let had = want.get(at).copied().flatten();
        if let Some(v) = had
            && values::write(store, v, value, ty)?
        {
            crate::slot_paths::follow(store, v)?;
            continue;
        }
        let spec = values::make(store, value, ty)?;
        store.insert(s, slot::VALUE, place(at)?, Value::Ref(spec)).map_err(fail)?;
        if let Some(v) = had {
            crate::data_values::destroy(store, v).map_err(fail)?;
        } else if let Some(before) = at.checked_sub(1).and_then(|b| values_of(store, s).nth(b)) {
            crate::slot_paths::draw_after(store, before, spec)?;
        }
    }
    for v in dropped {
        crate::data_values::destroy(store, v).map_err(fail)?;
    }
    crate::slot_paths::mend(store, s)?;
    Ok(s)
}

/// The place `at` in a slot's values.
fn place(at: usize) -> Result<u32, CommandError> {
    u32::try_from(at).map_err(|_| CommandError::new("a slot holds too many values"))
}

/// Puts the values of the slot `s` in the order `order`, each of them once.
fn arrange(store: &mut Store, s: Obj, order: impl Iterator<Item = Obj>) -> Result<(), CommandError> {
    let mut now: Vec<Obj> = values_of(store, s).collect();
    for (to, v) in order.enumerate() {
        let Some(from) = now.iter().position(|x| *x == v).filter(|from| *from != to) else { continue };
        store.move_item(s, slot::VALUE, place(from)?, place(to)?).map_err(fail)?;
        now.remove(from);
        now.insert(to, v);
    }
    Ok(())
}

/// The object under `object`, or a data value one of its slots holds at any depth (AR-949): an id that
/// names nothing typed as [`Reason::NoElement`], and any other element as [`id_of`] refuses it.
fn object_param(store: &Store, p: &Params) -> Result<Obj, CommandError> {
    let o = element_named(store, "object", text(p, "object"))?;
    if crate::data_values::is_data_value(store, o) {
        return Ok(o);
    }
    id_of(store, p, "object", INSTANCE_SPECIFICATION, "an object")
}

/// The object `o` as a refusal says it, a data value by its holder, `ann.address`.
fn said_as(store: &Store, o: Obj) -> String {
    crate::data_values::path(store, o, &|holder| crate::links::object_said(store, holder))
}

/// The feature of the object `o` that `wanted` names: the element with that id; else the one feature
/// `uml.slot.list` gives ([`listed`]) by the name it gives it ([`listed_name`]), a link object's end
/// among them, ranked as the list ranks them: one its classifiers have, by that name exactly, else
/// whatever the case, above one a slot is left over for, which answers only where none of theirs does
/// (AR-946). None when none has it. A name two features of one rank answer to at once is refused as
/// [`SlotRule::SharedName`], naming each, and no name or id at all as [`Reason::IdEmpty`].
fn feature_named(store: &Store, o: Obj, wanted: &str) -> Result<Option<Obj>, CommandError> {
    if wanted.trim().is_empty() {
        let said = "no feature is given; give its name or id, as uml.slot.list gives them";
        return Err(refuse("feature", said).because(Reason::IdEmpty { kind: "property" }));
    }
    if let Some(f) = with_id(store, wanted) {
        return Ok(Some(f));
    }
    let all: Vec<(Obj, String, bool)> = listed(store, o).into_iter().map(|l| (l.feature, listed_name(store, o, l.feature), l.slottable)).collect();
    let among = |rank: bool, is: &dyn Fn(&str) -> bool| {
        all.iter().filter(|(_, name, slottable)| *slottable == rank && is(name)).map(|(f, name, _)| (*f, name.clone())).collect::<Vec<_>>()
    };
    let lowered = wanted.to_lowercase();
    let (exactly, lower) = (|name: &str| name == wanted, |name: &str| name.to_lowercase() == lowered);
    let found = [true, false]
        .into_iter()
        .map(|rank| Some(among(rank, &exactly)).filter(|f| !f.is_empty()).unwrap_or_else(|| among(rank, &lower)))
        .find(|found| !found.is_empty())
        .unwrap_or_default();
    match found.as_slice() {
        [] => Ok(None),
        [(f, _)] => Ok(Some(*f)),
        several => {
            let name = short(wanted);
            let each = |(f, listed): &(Obj, String)| {
                if crate::links::is_end_of(store, o, *f) {
                    let of = crate::links::association_of(store, o).map(|a| name_or_id(store, a)).unwrap_or_default();
                    return format!("the end {listed} of {of}");
                }
                owner_of(store, *f).map_or_else(|| listed.clone(), |c| format!("{listed} of {}", name_or_id(store, c)))
            };
            let candidates: Vec<String> = several.iter().map(each).collect();
            Err(refused(store, o, &name, SlotRule::SharedName, |object| {
                let (n, candidates) = (several.len(), candidates.join(" and "));
                format!("{object} may have {n} features named {name}: {candidates}; give the id of one, as uml.slot.list gives them")
            }))
        }
    }
}

/// What owns `feature`: a classifier, or the association whose end it is.
fn owner_of(store: &Store, feature: Obj) -> Option<Obj> {
    store.container(feature).ok().flatten().map(|(c, _)| c)
}

/// The values under `values`, each a text, null, or a data value as `{"fields": {…}}`, each field's
/// values a list of the same or one of them, an `id` beside the fields left unread, as a read gives it;
/// anything else is refused, typed as [`Reason::ValuesExpected`].
fn given_param(p: &Params) -> Result<Vec<Item>, CommandError> {
    let items = p.get("values").and_then(Json::as_array).ok_or_else(values_expected)?;
    items.iter().map(|item| item_of(item, 0)).collect()
}

/// The refusal of values that are none of what `uml.slot.set` takes.
fn values_expected() -> CommandError {
    refuse("values", "a list of values, each as text, a data value as {\"fields\": {…}} or one held as {\"id\": …}, or null alone")
        .because(Reason::ValuesExpected)
}

/// The deepest data value inside data values a call gives.
const MAX_FIELDS_DEPTH: usize = 16;

/// One value given ([`given_param`]), `depth` data values inside one.
fn item_of(item: &Json, depth: usize) -> Result<Item, CommandError> {
    match item {
        Json::Null => Ok(Item::Null),
        Json::String(s) => Ok(Item::Text(s.clone())),
        Json::Object(o) if o.len() == 1 && o.contains_key("id") => {
            o.get("id").and_then(Json::as_str).map(|id| Item::Held(id.to_string())).ok_or_else(values_expected)
        }
        Json::Object(o) if depth < MAX_FIELDS_DEPTH && o.keys().all(|k| k == "fields" || k == "id") => {
            let fields = o.get("fields").and_then(Json::as_object).ok_or_else(values_expected)?;
            let field = |(key, given): (&String, &Json)| {
                let items = match given {
                    Json::Array(items) => items.iter().map(|item| item_of(item, depth + 1)).collect::<Result<_, _>>()?,
                    one => vec![item_of(one, depth + 1)?],
                };
                Ok((key.clone(), items))
            };
            let id = o.get("id").map(|id| id.as_str().map(str::to_string).ok_or_else(values_expected)).transpose()?;
            Ok(Item::Fields { id, fields: fields.iter().map(field).collect::<Result<_, CommandError>>()? })
        }
        _ => Err(values_expected()),
    }
}

/// The ends of the association class that classifies the link object `o`, whichever classifier owns
/// each, as `uml.link.add` gives every one a slot; none for anything else.
fn link_object_ends(store: &Store, o: Obj) -> Vec<Obj> {
    if !crate::links::is_link_object(store, o) {
        return Vec::new();
    }
    crate::links::association_of(store, o).map(|a| crate::nary::ends(store, a)).unwrap_or_default()
}

/// `uml.slot.set`: the values of one feature of an object, in place of those it has. Its cards too
/// short for its rows grow to show them.
fn slot_set(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &mut *ctx.doc;
    let o = object_param(store, p)?;
    let ends = link_object_ends(store, o);
    let may = once(ends.iter().copied().chain(slottable_features(store, &classifiers_of(store, o))));
    let wanted = text(p, "feature");
    let found = feature_named(store, o, wanted)?;
    let Some(feature) = found.filter(|f| may.contains(f)) else {
        let name = found.map_or_else(|| short(wanted), |f| feature_said(store, o, f));
        return Err(refused(store, o, &name, SlotRule::NotItsFeature, |object| {
            format!("no classifier of {object} has {name}; uml.slot.list gives those it may have")
        }));
    };
    let given = given_param(p)?;
    let (given, kept) = kept_values(store, o, feature, given);
    if ends.contains(&feature) {
        return set_end(store, o, feature, &given);
    }
    let values = read_values(store, feature, &given).map_err(|e| match crate::data_values::is_data_value(store, o) {
        true => e.refusal_named(store, format!("{}.{}", said_as(store, o), name_of(store, feature))),
        false => e.refusal(store, feature),
    })?;
    let s = set_slot_keeping(store, o, feature, &values, &kept)?;
    // A card grows to show its rows; a link object's follows its own rows once the command ran
    // (`refit::fitting`), so it is sized once (AR-946).
    crate::figures::grow_cards(store, crate::data_values::root(store, o)).map_err(fail)?;
    Ok(
        json!({ "id": uuid_of(store, o)?, "slot": uuid_of(store, s)?, "values": values_json(store, feature, values_of(store, s), crate::data_values::MAX_DEPTH) }),
    )
}

/// The element `text` names for the end `end`, as the link commands read an end's object: its id,
/// else the name of an object the end takes ([`crate::links::candidates`]) or of any other object.
/// The end's multiplicity, which counts links, bounds nothing here, and whether the element is an
/// object that fits the end is [`crate::links::reconnect`]'s to say.
fn end_object(store: &Store, end: Obj, text: &str) -> Result<Obj, ValueProblem> {
    let text = text.trim();
    if text.is_empty() {
        return Err(ValueProblem::Missing);
    }
    if let Some(o) = with_id(store, text) {
        return Ok(o);
    }
    let fits = named(store, &crate::links::candidates(store, end), text);
    match fits.as_slice() {
        [o] => Ok(*o),
        [first, ..] => Err(ValueProblem::SeveralObjects(name_of(store, *first), fits.len())),
        [] => {
            let all: Vec<Obj> = store.alive().filter(|o| is_object(store, *o)).collect();
            named(store, &all, text).first().copied().ok_or_else(|| ValueProblem::NoObject(short(text)))
        }
    }
}

/// `uml.slot.set` of the end `end` of the link object `l`: one object, whatever the end's
/// multiplicity, which counts the links at an object ([`end_object`]); the object it names now given
/// by its id alone ([`kept_objects`]) kept, its lines mended.
fn set_end(store: &mut Store, l: Obj, end: Obj, given: &[Item]) -> R {
    // Said by its name, its role or else its type's.
    let refused = |problem: ValueProblem| problem.refusal_named(store, crate::links::end_name(store, end));
    let text = match given {
        [Item::Text(text)] => text,
        // An id alone that names no object the end holds now, and fields, which name no object.
        [Item::Held(id)] => return Err(refused(ValueProblem::NotHeld(short(id)))),
        [item @ Item::Fields { .. }] => return Err(refused(ValueProblem::NoObject(item.said()))),
        // Every value given counts, a null too; a lone null names no object, so it gives none.
        [Item::Null] => return Err(refused(ValueProblem::Count(0, 1, Some(1)))),
        _ => return Err(refused(ValueProblem::Count(given.len(), 1, Some(1)))),
    };
    let object = end_object(store, end, text).map_err(refused)?;
    crate::links::reconnect(store, ("feature", "values"), l, end, object)?;
    let held = crate::links::end_held(store, l, end).map_err(|shape| crate::links::shape_refusal(store, "feature", l, end, shape))?;
    let values = values_json(store, end, values_of(store, held.slot), crate::data_values::MAX_DEPTH);
    Ok(json!({ "id": uuid_of(store, l)?, "slot": uuid_of(store, held.slot)?, "values": values }))
}

/// `given` for `feature` of the object `o`, each value given by its id alone that a slot of `o` holds
/// for it now read as that value, so it is kept as it is, with that value where its own id gives it:
/// one rule for an id alone, a value the slot holds kept. It is given by its own id, which tells two
/// that say the same apart (AR-951), or an object by the id of the object, a link object's end among
/// them (AR-946), and a data value by the data value's, read apart ([`read_held`]). Any other id
/// alone is left to be refused as [`ValueProblem::NotHeld`].
fn kept_values(store: &Store, o: Obj, feature: Obj, given: Vec<Item>) -> (Vec<Item>, Vec<Option<Obj>>) {
    if !given.iter().any(|item| matches!(item, Item::Held(_))) {
        return (given, Vec::new());
    }
    let held: Vec<(Obj, ReadBack)> = slots_for(store, o, feature)
        .into_iter()
        .flat_map(|s| values_of(store, s).collect::<Vec<_>>())
        .map(|v| (v, read_back(store, feature, v)))
        .collect();
    let kept = |id: &str| {
        let x = with_id(store, id)?;
        let Some((v, said)) = held.iter().find(|(v, _)| *v == x) else {
            let named = held.iter().any(|(_, said)| matches!(said, ReadBack::Object(o) if store.by_uuid(*o) == Some(x)));
            return named.then(|| (Item::Text(id.to_string()), None));
        };
        let item = match said {
            ReadBack::Object(o) => Item::Text(o.to_string()),
            ReadBack::Text(text) => Item::Text(text.clone()),
            ReadBack::Data(n) => Item::Held(n.to_string()),
            ReadBack::Null => Item::Null,
            ReadBack::ReadOnly(_) => return None,
        };
        Some((item, Some(*v)))
    };
    given
        .into_iter()
        .map(|item| match &item {
            Item::Held(id) => kept(id).unwrap_or((item, None)),
            _ => (item, None),
        })
        .unzip()
}

/// The slots the object `o` has for the feature under `feature`, one its classifiers no longer have
/// among them; with none, refused for `why`, so there is `nothing`, as `nothing to clear`.
fn held_param(store: &Store, p: &Params, o: Obj, why: SlotRule, nothing: &str) -> Result<Vec<Obj>, CommandError> {
    let wanted = text(p, "feature");
    let found = feature_named(store, o, wanted)?;
    let held = found.map(|f| slots_for(store, o, f)).unwrap_or_default();
    if held.is_empty() {
        let name = found.map_or_else(|| short(wanted), |f| feature_said(store, o, f));
        return Err(refused(store, o, &name, why, |object| format!("{object} has no slot for {name}, so there is {nothing}")));
    }
    Ok(held)
}

/// `uml.slot.clear`: every slot an object has for one feature taken away with its values, one its
/// classifiers no longer have a feature for among them.
fn slot_clear(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &mut *ctx.doc;
    let o = object_param(store, p)?;
    let held = held_param(store, p, o, SlotRule::HasNone, "nothing to clear")?;
    let an_end = held.iter().any(|s| feature_of(store, *s).is_some_and(|f| crate::links::is_end_of(store, o, f)));
    for s in held {
        crate::data_values::destroy(store, s).map_err(fail)?;
    }
    if an_end {
        crate::links::reroute_lines(store, o, None)?;
    }
    Ok(json!({ "id": uuid_of(store, o)? }))
}

/// The UML structure diagram under `diagram`, refused unless it shows the object `o`, typed as
/// [`Reason::NotOnDiagram`].
fn diagram_of_param(store: &Store, p: &Params, o: Obj) -> Result<Obj, CommandError> {
    let d = structure_diagram_param(store, p, "diagram")?;
    if !crate::figures::shows(store, d, o) {
        let (name, diagram) = (crate::links::object_said(store, o), name_or_id(store, d));
        let said = format!("the diagram {diagram} does not show the object {name}; place it there with diagram.place first");
        return Err(refuse("diagram", said).because(Reason::NotOnDiagram { name: name.into(), diagram: diagram.into() }));
    }
    Ok(d)
}

/// `uml.slot.show-type`: whether a diagram writes the type of one feature of an object on the
/// object's card there, `age : Integer = 42` ([`crate::slot_types`]).
fn slot_show_type(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &mut *ctx.doc;
    let o = object_param(store, p)?;
    let d = diagram_of_param(store, p, o)?;
    let held = held_param(store, p, o, SlotRule::HasNoneToShow, "no type to show")?;
    let on = p.bool("show").unwrap_or(false);
    for s in held {
        crate::slot_types::show(store, d, s, on).map_err(fail)?;
    }
    Ok(json!({ "id": uuid_of(store, o)?, "diagram": uuid_of(store, d)?, "show": on }))
}

/// `uml.slot.show-path`: whether a diagram draws the values of one feature of an object that name
/// objects it shows as paths to them, or lists them on the object's card ([`crate::slot_paths`]):
/// every value, or the one `value` gives, the other values' paths kept as they are. An edge of one a
/// merge left at another card is seen to first, so where its object is off the diagram it goes, and the
/// call has done that. Paths taken off bring their rows back, and the object's cards on that diagram grow
/// to show them (`crate::refit`); no other card changes. A link object's end is refused, drawn or not, as
/// [`SlotRule::LineEnd`], a value the object does not hold for the feature as [`SlotRule::NotItsValue`],
/// and nothing to draw as [`SlotRule::NoPath`].
fn slot_show_path(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &mut *ctx.doc;
    let o = object_param(store, p)?;
    let d = diagram_of_param(store, p, o)?;
    if let Some(end) = feature_named(store, o, text(p, "feature"))?.filter(|f| crate::links::is_end_of(store, o, *f)) {
        let name = feature_said(store, o, end);
        let said = |object: &str| format!("{name} is an end of the link object {object}, which the link's line says, so it is drawn as no path");
        return Err(refused(store, o, &name, SlotRule::LineEnd, said));
    }
    let held = held_param(store, p, o, SlotRule::NoPath, "no path to draw")?;
    let on = p.bool("show").unwrap_or(false);
    let name = held.first().and_then(|s| feature_of(store, *s)).map(|f| feature_said(store, o, f)).unwrap_or_default();
    let values: Vec<Obj> = held.iter().flat_map(|s| values_of(store, *s)).collect();
    let under_value = |refused: CommandError| CommandError { key: Some("value".into()), ..refused };
    let wanted = text(p, "value");
    let values = match with_id(store, wanted).filter(|v| values.contains(v)) {
        _ if wanted.is_empty() => values,
        Some(v) => vec![v],
        None => {
            let said = |object: &str| format!("{object} has no value {} of {name}; give one's own id, as uml.slot.list gives it", short(wanted));
            return Err(under_value(refused(store, o, &name, SlotRule::NotItsValue, said)));
        }
    };
    if on && !values.iter().any(|v| crate::slot_paths::can_show(store, d, *v)) {
        if wanted.is_empty() {
            let said = |object: &str| format!("{object} has no value of {name} naming an object the diagram shows, so there is no path to draw");
            return Err(refused(store, o, &name, SlotRule::NoPath, said));
        }
        let said = |object: &str| {
            format!("the value {} of {name} of {object} names no object the diagram shows, so there is no path to draw", short(wanted))
        };
        return Err(under_value(refused(store, o, &name, SlotRule::NoPath, said)));
    }
    for v in values {
        crate::slot_paths::show(store, d, v, on)?;
    }
    let paths: Vec<String> = held.iter().flat_map(|s| crate::slot_paths::paths(store, d, *s)).filter_map(|e| uuid_of(store, e).ok()).collect();
    Ok(json!({ "id": uuid_of(store, o)?, "diagram": uuid_of(store, d)?, "show": on, "paths": paths }))
}

/// A feature an object may have values for, or one a slot of it is left over for, with what the
/// object has for it.
pub struct Listed {
    pub feature: Obj,
    /// Whether one of its classifiers has it, itself or by inheritance, so it may be set; else a
    /// slot is left over for it, which can only be cleared.
    pub slottable: bool,
    /// Whether it comes from a classifier one of its own specializes, one redefined since too.
    pub inherited: bool,
    /// The slots the object has for it: one at most, but from a file or a merge.
    pub slots: Vec<Obj>,
    /// The values those slots hold, in order.
    pub values: Vec<Obj>,
}

/// Every feature the object `o` may have a value for, in the order of [`slottable_features`], then
/// each one a slot of it is left over for.
pub fn listed(store: &Store, o: Obj) -> Vec<Listed> {
    let classifiers = classifiers_of(store, o);
    let may = slottable_features(store, &classifiers);
    let held: Vec<(Obj, Obj)> = slots(store, o).into_iter().filter_map(|s| Some((feature_of(store, s)?, s))).collect();
    let mut by_feature: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
    for (feature, s) in &held {
        by_feature.entry(*feature).or_default().push(*s);
    }
    let slottables = may.len();
    // What a slot is left over for comes after all it may have.
    let features = once(may.into_iter().chain(held.into_iter().map(|(feature, _)| feature)));
    let inherited = inherited_among(store, &classifiers, &features.iter().copied().collect());
    features
        .into_iter()
        .enumerate()
        .map(|(at, feature)| {
            let (slottable, slots) = (at < slottables, by_feature.remove(&feature).unwrap_or_default());
            let inherited = inherited.contains(&feature);
            let values = slots.iter().flat_map(|s| values_of(store, *s)).collect();
            Listed { feature, slottable, inherited, slots, values }
        })
        .collect()
}

/// `values` of `feature`, each as it reads back ([`read_back`]): its text, null for null, an object as
/// `{id, name, value}`, its header for its name when it has none and `value` the id of the value itself,
/// which names one of the slot's values to `uml.slot.show-path` and keeps it in `uml.slot.set` (AR-951),
/// a data value as `{id, fields}` ([`fields_json`])
/// while it is fewer than `depth` data values deep and as `{id}` alone, which gives it again as it is, once
/// it is that deep, as a circle of them that a file holds never ends, and `{kind, text}` for what is only
/// read.
fn values_json(store: &Store, feature: Obj, values: impl IntoIterator<Item = Obj>, depth: usize) -> Json {
    let said = |v: Obj| match read_back(store, feature, v) {
        ReadBack::Object(id) => {
            let name = store.by_uuid(id).map(|o| crate::links::object_said(store, o)).unwrap_or_default();
            json!({ "id": id.to_string(), "name": name, "value": uuid_of(store, v).unwrap_or_default() })
        }
        ReadBack::Null => Json::Null,
        ReadBack::Text(text) => json!(text),
        ReadBack::ReadOnly(whole) => json!({ "kind": whole.kind, "text": whole.text }),
        ReadBack::Data(id) => match depth.checked_sub(1) {
            Some(below) => json!({ "id": id.to_string(), "fields": store.by_uuid(id).map(|n| fields_json(store, n, below)).unwrap_or_default() }),
            None => json!({ "id": id.to_string() }),
        },
    };
    values.into_iter().map(said).collect()
}

/// The fields the data value `n` has a slot for, in its order, each by its name, or by its id where
/// another has its name, with what lists its values: those of a field by `listed`.
fn fields_with(store: &Store, n: Obj, mut listed_as: impl FnMut(Obj, Vec<Obj>) -> Option<Json>) -> Option<Json> {
    let held: Vec<Listed> = listed(store, n).into_iter().filter(|l| !l.slots.is_empty()).collect();
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    held.iter().for_each(|l| *names.entry(name_of(store, l.feature)).or_default() += 1);
    let key = |f: Obj| {
        let name = name_of(store, f);
        if names.get(&name).is_some_and(|n| *n > 1) || name.is_empty() { uuid_of(store, f).unwrap_or_default() } else { name }
    };
    let fields = held.into_iter().map(|l| Some((key(l.feature), listed_as(l.feature, l.values)?)));
    Some(Json::Object(fields.collect::<Option<_>>()?))
}

/// The fields of the data value `n` with their values as [`values_json`] gives them, `depth` data values
/// deep at most, as a read gives them back (AR-949).
fn fields_json(store: &Store, n: Obj, depth: usize) -> Json {
    fields_with(store, n, |f, values| Some(values_json(store, f, values, depth))).unwrap_or_default()
}

/// `uml.slot.list`: every feature an object may have a value for, in order, then each one a slot of
/// it is left over for; with a diagram that shows the object, whether it is set to show each one's type.
fn slot_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let o = object_param(store, p)?;
    let on = if text(p, "diagram").is_empty() { None } else { Some(diagram_of_param(store, p, o)?) };
    let named = |o: Obj| json!({ "id": uuid_of(store, o).unwrap_or_default(), "name": name_of(store, o) });
    // By the one name a command finds it by, a link object's end by its role or else its type's.
    let said = |f: Obj| listed_name(store, o, f);
    let row = |l: Listed| {
        let f = l.feature;
        let (lower, upper) = crate::modifiers::bounds(store, f);
        let mut row = json!({
            "id": uuid_of(store, f).unwrap_or_default(), "name": said(f), "classifier": owner_of(store, f).map(named),
            "type": one(store, f, typed_element::TYPE).map(named), "multiplicity": bounds_text(lower, upper),
            "inherited": l.inherited, "slottable": l.slottable, "slots": l.slots.len(),
            "values": if l.slots.is_empty() { Json::Null } else { values_json(store, f, l.values, crate::data_values::MAX_DEPTH) },
        });
        if let Some(d) = on {
            row["type_shown"] = json!(crate::slot_types::shown_among(store, d, &l.slots).into_iter().any(|s| is_typed(store, s)));
            let paths = l.slots.iter().flat_map(|s| crate::slot_paths::paths(store, d, *s));
            row["paths"] = json!(paths.filter_map(|e| uuid_of(store, e).ok()).collect::<Vec<_>>());
        }
        row
    };
    let features: Vec<Json> = listed(store, o).into_iter().map(row).collect();
    Ok(json!({ "features": features }))
}

/// The lines `uml.slot.set` and `uml.slot.clear` say their object and feature with.
macro_rules! slot_lines {
    () => {
        "object: string; the object's id, a link object's among them, whose end takes one object, written whole, and whose line follows an end set on every diagram and stays where it is while an end is cleared, found as link.end.line until the end is set again, which sets it as setting it directly from the object whose card the line is drawn at does, the line moved onto the new object's card or taken away where the diagram shows none, an end with several slots refused as link.end.shape until uml.slot.clear takes them, never a link's of an association, a stereotype application's or a literal's, or a data value's, as uml.slot.list gives it in a value, to reach one of its fields\nfeature: string; the attribute, as uml.slot.list gives it: its id, or the name the list gives it, exactly and else whatever the case, one its classifiers have before one a slot is left over for, while one alone of them answers to it, a link object's end by its role or else its type's name, numbered where two read alike, Person 1"
    };
}

/// The slot commands.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.slot.set",
            "Set slot",
            &["Object", "Slot", "Value"],
            None,
            concat!(
                slot_lines!(),
                "; one of its classifiers' own or one they inherit, private ones among them, never one another of them redefines\n",
                "values: array; its values in order, in place of those it has, each the text typed as uml.stereotype.set-value takes it, read by the attribute's type: an Integer's a whole number, a Real's a number, a Boolean's true or false, an UnlimitedNatural's a whole number of 0 or more or *, a String's any text, an inner double quote typed \\\", an enumeration's one of its literals, a class's, an interface's or an association class's an object that is an instance of it, or of a class specializing or realizing it, by its id or, while one such object alone has it, its name, whatever the case, an unnamed object by its id alone, a data type's a data value given field by field, {\"fields\": {\"street\": \"1 Main St\", \"city\": [\"Springfield\"]}}, each field by its name or its id with its values as this list takes them, a list or one of them, a data value of a data type for a field of one, a field left out having no slot, an id beside the fields, as uml.slot.list gives it, left unread, or the text of an expression, any other type's or none's the text of an expression; a value the slot holds, a data value or an object, a link object's end's among them, given by its id alone, {\"id\": …}, kept as it is, and any value so by its own id, which uml.slot.list gives as value beside the object it names and diagram.get as a path's element, and which tells two that say the same apart, an id alone it does not hold refused; at most 256, no more than the multiplicity allows, fewer taken, each once while it is unique, one object given by its id and by its name the same value; or null alone, [null], which says it has none explicitly, as no text does: \"null\" is that text; never empty, as uml.slot.clear leaves the attribute out; the slot and each value keep their ids, one given again its own wherever it is given, a data value given again its own, its fields' and their values', one given anew is a copy and never shared; a value uml.slot.list gives as {kind, text} is replaced whole"
            ),
            has_objects,
            slot_set
        ),
        cmd!(
            "uml.slot.clear",
            "Clear slot",
            &["Object", "Slot", "Value"],
            None,
            concat!(
                slot_lines!(),
                "; every slot the object has for it goes with its values, so the attribute is left out, one uml.slot.list gives as not slottable among them"
            ),
            has_objects,
            slot_clear
        ),
        cmd!(
            "uml.slot.show-type",
            "Show slot type",
            &["Object", "Slot", "Type"],
            None,
            concat!(
                "diagram: string; the id of a UML structure diagram that shows the object\n",
                slot_lines!(),
                "; one the object has a slot for\nshow: bool; whether the object's card on that diagram writes the attribute's type, age : Integer = 42, or leaves it out, age = 42, as it does until asked; each diagram chooses for itself, the choice is its layout and never the model's, and it goes when the slot is cleared"
            ),
            has_objects,
            slot_show_type
        ),
        cmd!(
            "uml.slot.show-path",
            "Show slot as path",
            &["Object", "Slot", "Path"],
            None,
            concat!(
                "diagram: string; the id of a UML structure diagram that shows the object\n",
                slot_lines!(),
                "; one the object has a slot for; an end of a link object, which its line shows, is refused for either choice\nvalue: string = \"\"; the id of one of its values, which uml.slot.list gives as value beside the object it names, to draw or take away that value's path alone, the other values' paths kept as they are; every value when empty; any other id refused\nshow: bool; whether each value of it that names an object the diagram shows is drawn as a path, a solid line from the object's card to that object's with an open arrow and the attribute's name there, the card's row leaving it out, or listed on the card, as it is until asked; refused when no value asked for names an object the diagram shows, unless a merge left an edge of one there, which the call takes away; each diagram chooses for itself, the choice is its layout and never the model's: no value changes, diagram.disconnect takes one path away and the value stays, and as the values change the paths follow them; an edge of a value a merge left at another card than the value names is no path: true runs it between the two objects' cards, or takes it away where the diagram does not show both, and false takes it away; each value has one edge on a diagram at most once either has run, the notes linked to another linked to it; gives the ids of the paths drawn, the edges diagram.get gives with the value's id for their element"
            ),
            has_objects,
            slot_show_path
        ),
        cmd!(
            query "uml.slot.list",
            "List slots",
            &["Object", "Slot", "Value"],
            None,
            "object: string; the object's id, or a data value's, as a value gives it; every attribute it may have values for, its classifiers' own first, then those they inherit, the nearest first, each with its id, its name, the one uml.slot.set and uml.slot.clear find it by, a link object's end's its role or else its type's, numbered where two read alike, Person 1, the classifier that owns it and its type as {id, name}, its multiplicity, whether it is inherited, how many slots the object has for it, one at most unless a file or a merge gave more, and its values: null when it has no slot, else a list of each as it is typed, an object as {id, name, value}, its header for its name when it has none, : Person, and in value the id of the value itself, which uml.slot.show-path takes for its value and uml.slot.set keeps the value by, a data value as {id, fields}, its fields by name with their values listed alike, null for an explicit null and {kind, text} for a value nothing typed gives back, such as an Expression; then each attribute a slot is left over for, though its classifiers no longer have it, with slottable false: uml.slot.clear takes it away\ndiagram: string = \"\"; the id of a UML structure diagram that shows the object, to say besides, in type_shown, whether that diagram is set to show each attribute's type, as uml.slot.show-type sets it; false for one without a type, and kept while the card has no room for the row; and in paths the ids of the paths that diagram draws for its values, as uml.slot.show-path draws them, none for none",
            has_objects,
            slot_list
        ),
    ]
}
