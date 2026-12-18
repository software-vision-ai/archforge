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
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, Reason, SlotRule, cmd};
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
    once(classifiers.iter().flat_map(|c| given_by(store, *c)))
}

/// The features an object of the classifier `c` alone may have a slot for: the attributes `c` owns,
/// association ends among them, and what it joins when it is an association class; then those of
/// the classifiers it specializes, at any depth, the nearest first, private attributes included and
/// an association class's private ends left out. One that another of them redefines, directly or
/// through others, is replaced by it wherever the redefinition sits. An end its association owns
/// is never its classes', nor a realized interface's attribute the realizing class's.
fn given_by(store: &Store, c: Obj) -> Vec<Obj> {
    let all = once(with_generals(store, c).flat_map(|g| members(store, g, g != c)));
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
    let (mut next, mut seen) = (VecDeque::from([c]), BTreeSet::from([c]));
    std::iter::from_fn(move || {
        let at = next.pop_front()?;
        next.extend(crate::relations::generals(store, at).into_iter().filter(|g| seen.insert(*g)));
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
    let object = crate::links::object_said(store, o);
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

/// The values of `feature` an object is given, each as typed or none for null, read as a
/// stereotype's are ([`crate::applications::read_values`]) but for the lower bound, which an object
/// may not reach, and for a feature whose values are objects, each the object its text names
/// ([`object_type`]). Null stands alone; no value at all, or one of nothing but spaces, is a
/// problem, as a feature without a value has no slot.
pub fn read_values(store: &Store, feature: Obj, given: &[Option<String>]) -> Result<Vec<Given>, ValueProblem> {
    match given {
        [] => Err(ValueProblem::Missing),
        [None] => Ok(vec![Given::Null]),
        _ => {
            let texts: Vec<String> = given.iter().cloned().collect::<Option<_>>().ok_or(ValueProblem::NullAmongValues)?;
            let ty = object_type(store, feature);
            let among = LazyCell::new(|| candidates(store, feature));
            let read = |text: &str| ty.map_or_else(|| read_typed(store, feature, text), |ty| read_object(store, ty, &among, text));
            read_some(store, feature, &texts, read).map_err(|e| if e == ValueProblem::Empty { ValueProblem::Missing } else { e })
        }
    }
}

/// Whether the value `v` of `feature`, given again by the text it has, or an object by its id, would be
/// another value, as one of another type that a file or a merge gave is: the String `007` of an Integer
/// reads as 7.
pub fn converts(store: &Store, feature: Obj, v: Obj) -> bool {
    let given = match read_back(store, feature, v) {
        ReadBack::Object(id) => id.to_string(),
        _ => values::text(store, v),
    };
    let again = read_values(store, feature, &[Some(given)]);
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
        (Some(_), Some(Given::Instance(o))) if is_object(store, o) => store.uuid(o).map_or_else(|_| told(), ReadBack::Object),
        (Some(_), _) => told(),
        (None, _) => values::read_only_within(store, v, chars).map_or_else(|| ReadBack::Text(values::text(store, v)), ReadBack::ReadOnly),
    }
}

/// The refusal of `o` holding `n` slots for `feature`, where an object has one.
fn has_several(store: &Store, o: Obj, feature: Obj, n: usize) -> CommandError {
    let name = name_or_id(store, feature);
    refused(store, o, &name, SlotRule::HasSeveral, |object| {
        format!("{object} has {n} slots for {name}, where an object has one; take them away with uml.slot.clear first")
    })
}

/// Gives the object `o` the values `values` of `feature`, each typed by the feature's type, and
/// gives their slot. The slot it has is edited in place: a value given that it holds already is that
/// one at whatever place it is given, the first that says the same, so it keeps its id and its paths; the others fill the places
/// left in their order, at each a value of the metaclass that keeps the new one written, any other
/// replaced, and the values left over are taken away. The values it has already, in their order, are
/// no change. Each value's paths follow that value, a value added after the last one is drawn where
/// the one before it is, and an edge of a value left at another card than it names runs between the
/// cards it names again, as [`crate::slot_paths`] says. An object with several slots for the
/// feature is refused, as [`SlotRule::HasSeveral`].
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
    let mut want: Vec<Option<Obj>> = (0..values.len())
        .map(|at| {
            let named = kept.get(at).copied().flatten()?;
            let i = free.iter().position(|v| *v == named)?;
            Some(free.remove(i))
        })
        .collect();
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
        match had {
            Some(v) => {
                archforge_diagram::remove_views_of(store, v).map_err(fail)?;
                store.destroy(v).map_err(fail)?;
            }
            None => {
                if let Some(before) = at.checked_sub(1).and_then(|b| values_of(store, s).nth(b)) {
                    crate::slot_paths::draw_after(store, before, spec)?;
                }
            }
        }
    }
    for v in dropped {
        archforge_diagram::remove_views_of(store, v).map_err(fail)?;
        store.destroy(v).map_err(fail)?;
    }
    crate::slot_paths::mend_stale(store, s)?;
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

/// The object under `object`: an id that names nothing typed as [`Reason::NoElement`], and any
/// other element as [`id_of`] refuses it.
fn object_param(store: &Store, p: &Params) -> Result<Obj, CommandError> {
    element_named(store, "object", text(p, "object"))?;
    id_of(store, p, "object", INSTANCE_SPECIFICATION, "an object")
}

/// What `wanted` names for the object `o`, which may have slots for `may`: the element with that
/// id; else the one of `may` with that name, or, when none has it, the one a slot of `o` is left over for;
/// the name exactly, else whatever the case. None when nothing has it. A name several have is
/// refused, as [`SlotRule::SharedName`], and no name or id at all as [`Reason::IdEmpty`].
fn feature_named(store: &Store, o: Obj, may: &[Obj], wanted: &str) -> Result<Option<Obj>, CommandError> {
    if wanted.trim().is_empty() {
        let said = "no feature is given; give its name or id, as uml.slot.list gives them";
        return Err(refuse("feature", said).because(Reason::IdEmpty { kind: "property" }));
    }
    if let Some(f) = with_id(store, wanted) {
        return Ok(Some(f));
    }
    let left = once(slots(store, o).into_iter().filter_map(|s| feature_of(store, s)));
    match [may, &left].into_iter().map(|all| named(store, all, wanted)).find(|found| !found.is_empty()).as_deref() {
        None => Ok(None),
        Some([f]) => Ok(Some(*f)),
        Some(several) => {
            let name = several.first().map(|f| name_of(store, *f)).unwrap_or_default();
            let owners: Vec<String> = several.iter().filter_map(|f| owner_of(store, *f)).map(|c| name_or_id(store, c)).collect();
            Err(refused(store, o, &name, SlotRule::SharedName, |object| {
                let (n, owners) = (several.len(), owners.join(" and "));
                format!("{object} may have {n} features named {name}, of {owners}; give the id of one, as uml.slot.list gives them")
            }))
        }
    }
}

/// What owns `feature`: a classifier, or the association whose end it is.
fn owner_of(store: &Store, feature: Obj) -> Option<Obj> {
    store.container(feature).ok().flatten().map(|(c, _)| c)
}

/// The values under `values`, each a text or null; anything else is refused, typed as
/// [`Reason::ValuesExpected`].
fn given_param(p: &Params) -> Result<Vec<Item>, CommandError> {
    let expected =
        || refuse("values", "a list of values, each as text or as {\"id\": …, \"value\": …}, or null alone").because(Reason::ValuesExpected);
    let items = p.get("values").and_then(Json::as_array).ok_or_else(expected)?;
    let read = |item: &Json| match item {
        Json::Null => Ok((None, None)),
        Json::String(s) => Ok((Some(s.clone()), None)),
        Json::Object(o) if o.keys().all(|k| k == "id" || k == "value") => {
            let value = o.get("value").and_then(Json::as_str).ok_or_else(expected)?;
            let id = o.get("id").map(|id| id.as_str().map(str::to_string).ok_or_else(expected)).transpose()?;
            Ok((Some(value.to_string()), id))
        }
        _ => Err(expected()),
    };
    items.iter().map(read).collect()
}

/// One value `uml.slot.set` is given: its text, none for null, and the id of the value the slot holds
/// that it is, given as `{"id": …, "value": …}`.
type Item = (Option<String>, Option<String>);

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
    let found = feature_named(store, o, &may, wanted)?;
    let Some(feature) = found.filter(|f| may.contains(f)) else {
        let name = found.map_or_else(|| short(wanted), |f| name_or_id(store, f));
        return Err(refused(store, o, &name, SlotRule::NotItsFeature, |object| {
            format!("no classifier of {object} has {name}; uml.slot.list gives those it may have")
        }));
    };
    let (given, ids): (Vec<Option<String>>, Vec<Option<String>>) = given_param(p)?.into_iter().unzip();
    if ends.contains(&feature) {
        return set_end(store, o, feature, &given);
    }
    let values = read_values(store, feature, &given).map_err(|e| e.refusal(store, feature))?;
    let kept: Vec<Option<Obj>> = ids.iter().map(|id| id.as_deref().and_then(|id| with_id(store, id))).collect();
    let s = set_slot_keeping(store, o, feature, &values, &kept)?;
    crate::figures::grow_cards(store, o).map_err(fail)?;
    Ok(json!({ "id": uuid_of(store, o)?, "slot": uuid_of(store, s)?, "values": values_json(store, feature, values_of(store, s)) }))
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
/// multiplicity, which counts the links at an object ([`end_object`]).
fn set_end(store: &mut Store, l: Obj, end: Obj, given: &[Option<String>]) -> R {
    let [Some(text)] = given else {
        // Every value given counts, a null beside an object too; a null alone names no object.
        let n = if given.iter().all(Option::is_none) { 0 } else { given.len() };
        return Err(ValueProblem::Count(n, 1, Some(1)).refusal(store, end));
    };
    let object = end_object(store, end, text).map_err(|e| e.refusal(store, end))?;
    crate::links::reconnect(store, "feature", l, end, object)?;
    let held = crate::links::end_held(store, l, end).map_err(|shape| crate::links::shape_refusal(store, "feature", l, end, shape))?;
    Ok(json!({ "id": uuid_of(store, l)?, "slot": uuid_of(store, held.slot)?, "values": values_json(store, end, values_of(store, held.slot)) }))
}

/// The slots the object `o` has for the feature under `feature`, one its classifiers no longer have
/// among them; with none, refused for `why`, so there is `nothing`, as `nothing to clear`.
fn held_param(store: &Store, p: &Params, o: Obj, why: SlotRule, nothing: &str) -> Result<Vec<Obj>, CommandError> {
    let wanted = text(p, "feature");
    let found = feature_named(store, o, &slottable_features(store, &classifiers_of(store, o)), wanted)?;
    let held = found.map(|f| slots_for(store, o, f)).unwrap_or_default();
    if held.is_empty() {
        let name = found.map_or_else(|| short(wanted), |f| name_or_id(store, f));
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
        archforge_diagram::remove_views_of(store, s).map_err(fail)?;
        store.destroy(s).map_err(fail)?;
    }
    if an_end {
        crate::links::reroute_lines(store, o)?;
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
/// every value, or the one `value` gives, the other values' paths kept as they are. Paths taken off
/// bring their rows back, and the object's cards on that diagram grow to show them; no other card
/// changes.
fn slot_show_path(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &mut *ctx.doc;
    let o = object_param(store, p)?;
    let d = diagram_of_param(store, p, o)?;
    let held = held_param(store, p, o, SlotRule::NoPath, "no path to draw")?;
    let on = p.bool("show").unwrap_or(false);
    let name = held.first().and_then(|s| feature_of(store, *s)).map(|f| name_or_id(store, f)).unwrap_or_default();
    let values: Vec<Obj> = held.iter().flat_map(|s| values_of(store, *s)).collect();
    let values = match text(p, "value") {
        "" => values,
        wanted => {
            let Some(v) = with_id(store, wanted).filter(|v| values.contains(v)) else {
                let object = crate::links::object_said(store, o);
                let said = format!("the object {object} has no value {} of {name}, so there is no path to draw", short(wanted));
                let why = Reason::SlotRefused { object: object.into(), feature: name.into(), why: SlotRule::NoPath };
                return Err(refuse("value", said).because(why));
            };
            vec![v]
        }
    };
    if on && !values.iter().any(|v| crate::slot_paths::can_draw(store, d, *v)) {
        let said = |object: &str| format!("{object} has no value of {name} naming an object the diagram shows, so there is no path to draw");
        return Err(refused(store, o, &name, SlotRule::NoPath, said));
    }
    let rows_back = !on && values.iter().any(|v| crate::slot_paths::is_drawn(store, d, *v));
    for v in values {
        crate::slot_paths::show(store, d, v, on)?;
    }
    if rows_back {
        let cards: Vec<Obj> =
            archforge_diagram::views_of(store, o).2.into_iter().filter(|n| archforge_diagram::diagram_of(store, *n) == Some(d)).collect();
        for n in cards {
            crate::figures::grow_node(store, o, n).map_err(fail)?;
        }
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
/// `{id, name}`, its header for its name when it has none, and `{kind, text}` for what is only read.
fn values_json(store: &Store, feature: Obj, values: impl IntoIterator<Item = Obj>) -> Json {
    let said = |v: Obj| match read_back(store, feature, v) {
        ReadBack::Object(id) => {
            json!({ "id": id.to_string(), "name": store.by_uuid(id).map(|o| crate::links::object_said(store, o)).unwrap_or_default() })
        }
        ReadBack::Null => Json::Null,
        ReadBack::Text(text) => json!(text),
        ReadBack::ReadOnly(whole) => json!({ "kind": whole.kind, "text": whole.text }),
    };
    values.into_iter().map(said).collect()
}

/// `uml.slot.list`: every feature an object may have a value for, in order, then each one a slot of
/// it is left over for; with a diagram that shows the object, whether it is set to show each one's type.
fn slot_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let o = object_param(store, p)?;
    let on = if text(p, "diagram").is_empty() { None } else { Some(diagram_of_param(store, p, o)?) };
    let named = |o: Obj| json!({ "id": uuid_of(store, o).unwrap_or_default(), "name": name_of(store, o) });
    let row = |l: Listed| {
        let f = l.feature;
        let (lower, upper) = crate::modifiers::bounds(store, f);
        let mut row = json!({
            "id": uuid_of(store, f).unwrap_or_default(), "name": name_of(store, f), "classifier": owner_of(store, f).map(named),
            "type": one(store, f, typed_element::TYPE).map(named), "multiplicity": bounds_text(lower, upper),
            "inherited": l.inherited, "slottable": l.slottable, "slots": l.slots.len(),
            "values": if l.slots.is_empty() { Json::Null } else { values_json(store, f, l.values) },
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
        "object: string; the object's id, a link object's among them, whose end takes one object, written whole, and whose line follows an end set or cleared on every diagram, an end with several slots refused as link.end.shape until uml.slot.clear takes them, never a link's of an association, a stereotype application's or a literal's\nfeature: string; the attribute, as uml.slot.list gives it: its id, or its name while one alone has it"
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
                "values: array; its values in order, in place of those it has, each the text typed as uml.stereotype.set-value takes it, read by the attribute's type: an Integer's a whole number, a Real's a number, a Boolean's true or false, an UnlimitedNatural's a whole number of 0 or more or *, a String's any text, an inner double quote typed \\\", an enumeration's one of its literals, a class's, an interface's or an association class's an object that is an instance of it, or of a class specializing or realizing it, by its id or, while one such object alone has it, its name, whatever the case, an unnamed object by its id alone, any other type's or none's the text of an expression; at most 256, no more than the multiplicity allows, fewer taken, each once while it is unique, one object given by its id and by its name the same value; or null alone, [null], which says it has none explicitly, as no text does: \"null\" is that text; never empty, as uml.slot.clear leaves the attribute out; the slot and each value keep their ids, a value given again keeping its own wherever it is given, and one given as {\"id\": …, \"value\": …}, its text with the id of a value the slot holds, such as a path's element in diagram.get, being that one before any other that says the same; a value uml.slot.list gives as {kind, text} is replaced whole"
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
                "; one the object has a slot for, never an end of a link object\nvalue: string = \"\"; the id of one of its values, to draw or take away that value's path alone, the other values' paths kept as they are; every value when empty\nshow: bool; whether each value of it that names an object the diagram shows is drawn as a path, a solid line from the object's card to that object's with an open arrow and the attribute's name there, the card's row leaving it out, or listed on the card, as it is until asked; refused when it names no object the diagram shows; each diagram chooses for itself, the choice is its layout and never the model's: no value changes, diagram.disconnect takes one path away and the value stays, and as the values change the paths follow them; an edge of a value a merge left at another card than the value names is no path, and is run between the cards it names again, or taken away, with either choice; gives the ids of the paths drawn, the edges diagram.get gives with the value's id for their element"
            ),
            has_objects,
            slot_show_path
        ),
        cmd!(
            query "uml.slot.list",
            "List slots",
            &["Object", "Slot", "Value"],
            None,
            "object: string; the object's id; every attribute it may have values for, its classifiers' own first, then those they inherit, the nearest first, each with its id, its name, the classifier that owns it and its type as {id, name}, its multiplicity, whether it is inherited, how many slots the object has for it, one at most unless a file or a merge gave more, and its values: null when it has no slot, else a list of each as it is typed, an object as {id, name}, its header for its name when it has none, : Person, null for an explicit null and {kind, text} for a value nothing typed gives back, such as an Expression; then each attribute a slot is left over for, though its classifiers no longer have it, with slottable false: uml.slot.clear takes it away\ndiagram: string = \"\"; the id of a UML structure diagram that shows the object, to say besides, in type_shown, whether that diagram is set to show each attribute's type, as uml.slot.show-type sets it; false for one without a type, and kept while the card has no room for the row; and in paths the ids of the paths that diagram draws for its values, as uml.slot.show-path draws them, none for none",
            has_objects,
            slot_list
        ),
    ]
}
