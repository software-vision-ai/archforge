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
//! A file, a merge or a change to its classifiers may leave an object two slots for one feature, or
//! one for a feature it may no longer have one for. Such a slot is never set, only listed and
//! cleared. The commands reach an object alone ([`crate::objects::is_object`]): never a link, whose
//! slots name its objects, nor a stereotype application or a literal. A diagram that shows the
//! object may show a slot's type ([`crate::slot_types`]), which is its layout alone (AR-953).

use std::collections::BTreeSet;

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Params, Reason, SlotRule, cmd};
use archforge_mof::{Obj, PropId, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::applications::{ValueProblem, bounds_text, name_or_id, read_some, structure_diagram_param};
use crate::commands::{fail, id_of, name_of, refuse, short, text, uuid_of};
use crate::objects::{classifiers_of, element_named, has_objects, slots, values_of};
use crate::values::{self, Value as Given};
use crate::{ASSOCIATION_CLASS, INSTANCE_SPECIFICATION, SLOT, VisibilityKind, instance_specification, slot, typed_element};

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
    let from = with_generals(store, c);
    let near: BTreeSet<Obj> = from.iter().copied().collect();
    let all = once(from.into_iter().flat_map(|g| members(store, g, g != c)));
    let mut replaced = BTreeSet::new();
    let redefines = |p: Obj| crate::modifiers::redefines(store, p).into_iter().filter(move |t| *t != p);
    let mut open: Vec<Obj> = all.iter().flat_map(|p| redefines(*p)).collect();
    while let Some(p) = open.pop() {
        if replaced.insert(p) && is_of(store, &near, p) {
            open.extend(redefines(p));
        }
    }
    all.into_iter().filter(|p| !replaced.contains(p)).collect()
}

/// `c`, then the classifiers it specializes at any depth, the nearest first.
fn with_generals(store: &Store, c: Obj) -> Vec<Obj> {
    let (mut nearest, mut seen, mut at) = (vec![c], BTreeSet::from([c]), 0);
    while let Some(next) = nearest.get(at).copied() {
        nearest.extend(crate::relations::generals(store, next).into_iter().filter(|g| seen.insert(*g)));
        at += 1;
    }
    nearest
}

/// The most references to a feature read to find what redefines it: every object's slot for it is one,
/// so past them the features of the classifiers asked about are fewer.
const REFERENCES_READ: usize = 64;

/// The features of the classifiers `near` that redefine `p` directly.
fn redefiners(store: &Store, near: &BTreeSet<Obj>, p: Obj) -> Vec<Obj> {
    if store.referring(p).nth(REFERENCES_READ).is_none() {
        let by = store.referring(p).filter(|(_, prop)| *prop == crate::property::REDEFINED_PROPERTY).map(|(q, _)| q);
        return by.filter(|q| store.is_alive(*q) && is_of(store, near, *q)).collect();
    }
    let redefines = |q: &Obj| store.listed(*q, crate::property::REDEFINED_PROPERTY).is_ok_and(|to| to.contains(&Value::Ref(p)));
    near.iter().flat_map(|c| members(store, *c, false)).filter(redefines).collect()
}

/// The features among `asked` that an object of `classifiers` may have a slot for, as
/// [`slottable_features`] gives them, found from each of `asked` without reading the classifiers'
/// other features.
pub fn slottable_among(store: &Store, classifiers: &[Obj], asked: &BTreeSet<Obj>) -> BTreeSet<Obj> {
    let mut out = BTreeSet::new();
    for c in classifiers {
        let from = with_generals(store, *c);
        let near: BTreeSet<Obj> = from.iter().copied().collect();
        let has = |f: Obj| from.iter().any(|g| has_member(store, *g, f, g != c));
        // Whether a feature `c` gives redefines `f`, directly or through others.
        let replaced = |f: Obj| {
            let (mut open, mut seen) = (vec![f], BTreeSet::from([f]));
            while let Some(p) = open.pop() {
                for q in redefiners(store, &near, p) {
                    if seen.insert(q) {
                        if has(q) {
                            return true;
                        }
                        open.push(q);
                    }
                }
            }
            false
        };
        out.extend(asked.iter().copied().filter(|f| has(*f) && !replaced(*f)));
    }
    out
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

/// Whether `feature` is one that a classifier of `near` owns, or an end of one.
fn is_of(store: &Store, near: &BTreeSet<Obj>, feature: Obj) -> bool {
    let of = [owner_of(store, feature), one(store, feature, crate::property::ASSOCIATION)];
    of.into_iter().flatten().any(|c| near.contains(&c))
}

/// Whether [`members`] gives `feature` for `c`: `c` owns it, or it is an end of `c`, an association
/// class, and not a private one when `inherited`.
fn has_member(store: &Store, c: Obj, feature: Obj, inherited: bool) -> bool {
    if store.class_of(c).ok() == Some(ASSOCIATION_CLASS) && one(store, feature, crate::property::ASSOCIATION) == Some(c) {
        return !(inherited && crate::figures::visibility_kind(store, feature) == Some(VisibilityKind::Private));
    }
    owner_of(store, feature) == Some(c)
}

/// Whether one of `classifiers` has `feature` itself rather than from what it specializes.
fn owned_by_one(store: &Store, classifiers: &[Obj], feature: Obj) -> bool {
    classifiers.iter().any(|c| has_member(store, *c, feature, false))
}

/// The slots among `held`, of the object `o`, whose feature `o` inherits: one it may have a slot for
/// ([`slottable_features`]) that none of its classifiers owns itself. A slot left over for a feature
/// its classifiers no longer have is none. A card asks this every frame, so it reads no feature but
/// these and those that redefine them.
pub(crate) fn inherited_among(store: &Store, o: Obj, held: &[Obj]) -> BTreeSet<Obj> {
    let classifiers = classifiers_of(store, o);
    let foreign = |s: &Obj| feature_of(store, *s).filter(|f| !owned_by_one(store, &classifiers, *f)).map(|f| (*s, f));
    let foreign: Vec<(Obj, Obj)> = held.iter().filter_map(foreign).collect();
    if foreign.is_empty() {
        return BTreeSet::new();
    }
    let may = slottable_among(store, &classifiers, &foreign.iter().map(|(_, f)| *f).collect());
    foreign.into_iter().filter(|(_, f)| may.contains(f)).map(|(s, _)| s).collect()
}

/// Whether the feature of the slot `s` has a type its row can show. A diagram's setting to show it says
/// something only then, and stays as it was set whatever rows the card has room for.
pub fn is_typed(store: &Store, s: Obj) -> bool {
    feature_of(store, s).is_some_and(|f| crate::figures::type_name(store, f).is_some())
}

/// The feature the slot `s` holds values of, none for a slot a file gave none.
fn feature_of(store: &Store, s: Obj) -> Option<Obj> {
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

/// The values of `feature` an object is given, each as typed or none for null, read as a
/// stereotype's are ([`crate::applications::read_values`]) but for the lower bound, which an object
/// may not reach. Null stands alone; no value at all, or one of nothing but spaces, is a problem, as
/// a feature without a value has no slot.
pub fn read_values(store: &Store, feature: Obj, given: &[Option<String>]) -> Result<Vec<Given>, ValueProblem> {
    match given {
        [] => Err(ValueProblem::Missing),
        [None] => Ok(vec![Given::Null]),
        _ => {
            let texts: Vec<String> = given.iter().cloned().collect::<Option<_>>().ok_or(ValueProblem::NullAmongValues)?;
            read_some(store, feature, &texts).map_err(|e| if e == ValueProblem::Empty { ValueProblem::Missing } else { e })
        }
    }
}

/// Gives the object `o` the values `values` of `feature`, each typed by the feature's type, and
/// gives their slot. The slot it has is edited in place: at each place a value of the metaclass that
/// keeps the new one is written, any other replaced, and the values past the last new one are taken
/// away; the values it has already are no change. An object with several slots for the feature is
/// refused, as [`SlotRule::HasSeveral`].
pub fn set_slot(store: &mut Store, o: Obj, feature: Obj, values: &[Given]) -> Result<Obj, CommandError> {
    let s = match slots_for(store, o, feature).as_slice() {
        [] => {
            let s = store.create(SLOT).map_err(fail)?;
            store.set(s, slot::DEFINING_FEATURE, Value::Ref(feature)).map_err(fail)?;
            store.push(o, instance_specification::SLOT, Value::Ref(s)).map_err(fail)?;
            s
        }
        [s] => *s,
        several => {
            let (name, n) = (name_or_id(store, feature), several.len());
            return Err(refused(store, o, &name, SlotRule::HasSeveral, |object| {
                format!("{object} has {n} slots for {name}, where an object has one; take them away with uml.slot.clear first")
            }));
        }
    };
    let ty = one(store, feature, typed_element::TYPE);
    let held: Vec<Obj> = values_of(store, s).collect();
    for (at, value) in values.iter().enumerate() {
        let had = held.get(at).copied();
        if let Some(v) = had
            && values::write(store, v, value, ty)?
        {
            continue;
        }
        let spec = values::make(store, value, ty)?;
        let place = u32::try_from(at).map_err(|_| CommandError::new("a slot holds too many values"))?;
        store.insert(s, slot::VALUE, place, Value::Ref(spec)).map_err(fail)?;
        if let Some(v) = had {
            store.destroy(v).map_err(fail)?;
        }
    }
    for v in held.into_iter().skip(values.len()) {
        store.destroy(v).map_err(fail)?;
    }
    Ok(s)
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
    if let Some(f) = Uuid::parse(wanted).and_then(|u| store.by_uuid(u)).filter(|f| store.is_alive(*f)) {
        return Ok(Some(f));
    }
    let left = once(slots(store, o).into_iter().filter_map(|s| feature_of(store, s)));
    let exactly = |n: &str| n == wanted;
    let alike = |n: &str| n.to_lowercase() == wanted.to_lowercase();
    let among = |all: &[Obj], is: &dyn Fn(&str) -> bool| all.iter().copied().filter(|f| is(&name_of(store, *f))).collect::<Vec<_>>();
    let tries = [among(may, &exactly), among(may, &alike), among(&left, &exactly), among(&left, &alike)];
    match tries.into_iter().find(|found| !found.is_empty()).as_deref() {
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
fn given_param(p: &Params) -> Result<Vec<Option<String>>, CommandError> {
    let expected = || refuse("values", "a list of values, each as text, or null alone").because(Reason::ValuesExpected);
    let items = p.get("values").and_then(Json::as_array).ok_or_else(expected)?;
    let read = |item: &Json| match item {
        Json::Null => Ok(None),
        Json::String(s) => Ok(Some(s.clone())),
        _ => Err(expected()),
    };
    items.iter().map(read).collect()
}

/// `uml.slot.set`: the values of one feature of an object, in place of those it has. Its cards too
/// short for its rows grow to show them.
fn slot_set(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &mut *ctx.doc;
    let o = object_param(store, p)?;
    let may = slottable_features(store, &classifiers_of(store, o));
    let wanted = text(p, "feature");
    let found = feature_named(store, o, &may, wanted)?;
    let Some(feature) = found.filter(|f| may.contains(f)) else {
        let name = found.map_or_else(|| short(wanted), |f| name_or_id(store, f));
        return Err(refused(store, o, &name, SlotRule::NotItsFeature, |object| {
            format!("no classifier of {object} has {name}; uml.slot.list gives those it may have")
        }));
    };
    let values = read_values(store, feature, &given_param(p)?).map_err(|e| e.refusal(store, feature))?;
    let s = set_slot(store, o, feature, &values)?;
    crate::figures::grow_cards(store, o).map_err(fail)?;
    Ok(json!({ "id": uuid_of(store, o)?, "slot": uuid_of(store, s)?, "values": values_json(store, &[s]) }))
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
    for s in held_param(store, p, o, SlotRule::HasNone, "nothing to clear")? {
        store.destroy(s).map_err(fail)?;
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

/// The values the slots `held` hold, in order, as `uml.slot.set` takes each: its text as typed, null
/// for null, and `{kind, text}` for a value no text gives back ([`values::read_only`]).
fn values_json(store: &Store, held: &[Obj]) -> Json {
    let said = |v: Obj| match values::read_only(store, v) {
        Some(whole) => json!({ "kind": whole.kind, "text": whole.text }),
        None if values::stored(store, v) == Some(Given::Null) => Json::Null,
        None => json!(values::text(store, v)),
    };
    held.iter().flat_map(|s| values_of(store, *s)).map(said).collect()
}

/// `uml.slot.list`: every feature an object may have a value for, in order, then each one a slot of
/// it is left over for; with a diagram that shows the object, whether it is set to show each one's type.
fn slot_list(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let o = object_param(store, p)?;
    let classifiers = classifiers_of(store, o);
    let may = slottable_features(store, &classifiers);
    let on = if text(p, "diagram").is_empty() { None } else { Some(diagram_of_param(store, p, o)?) };
    let left = slots(store, o).into_iter().filter_map(|s| feature_of(store, s)).filter(|f| !may.contains(f));
    let named = |o: Obj| json!({ "id": uuid_of(store, o).unwrap_or_default(), "name": name_of(store, o) });
    let row = |f: Obj| {
        let (slottable, held) = (may.contains(&f), slots_for(store, o, f));
        let (lower, upper) = crate::modifiers::bounds(store, f);
        let mut row = json!({
            "id": uuid_of(store, f).unwrap_or_default(), "name": name_of(store, f), "classifier": owner_of(store, f).map(named),
            "type": one(store, f, typed_element::TYPE).map(named), "multiplicity": bounds_text(lower, upper),
            "inherited": slottable && !owned_by_one(store, &classifiers, f), "slottable": slottable, "slots": held.len(),
            "values": if held.is_empty() { Json::Null } else { values_json(store, &held) },
        });
        if let Some(d) = on {
            row["type_shown"] = json!(crate::slot_types::shown_among(store, d, &held).into_iter().any(|s| is_typed(store, s)));
        }
        row
    };
    let features: Vec<Json> = once(may.iter().copied().chain(left)).into_iter().map(row).collect();
    Ok(json!({ "features": features }))
}

/// The lines `uml.slot.set` and `uml.slot.clear` say their object and feature with.
macro_rules! slot_lines {
    () => {
        "object: string; the object's id, never a link's, a stereotype application's or a literal's\nfeature: string; the attribute, as uml.slot.list gives it: its id, or its name while one alone has it"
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
                "values: array; its values in order, in place of those it has, each the text typed as uml.stereotype.set-value takes it, read by the attribute's type: an Integer's a whole number, a Real's a number, a Boolean's true or false, an UnlimitedNatural's a whole number of 0 or more or *, a String's any text, an inner double quote typed \\\", an enumeration's one of its literals, any other type's or none's the text of an expression; at most 256, no more than the multiplicity allows, fewer taken, each once while it is unique; or null alone, [null], which says it has none explicitly, as no text does: \"null\" is that text; never empty, as uml.slot.clear leaves the attribute out; the slot and each value keep their ids; a value uml.slot.list gives as {kind, text} is replaced whole"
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
            query "uml.slot.list",
            "List slots",
            &["Object", "Slot", "Value"],
            None,
            "object: string; the object's id; every attribute it may have values for, its classifiers' own first, then those they inherit, the nearest first, each with its id, its name, the classifier that owns it and its type as {id, name}, its multiplicity, whether it is inherited, how many slots the object has for it, one at most unless a file or a merge gave more, and its values: null when it has no slot, else a list of each as it is typed, null for an explicit null and {kind, text} for a value no text gives back, such as an Expression; then each attribute a slot is left over for, though its classifiers no longer have it, with slottable false: uml.slot.clear takes it away\ndiagram: string = \"\"; the id of a UML structure diagram that shows the object, to say besides, in type_shown, whether that diagram is set to show each attribute's type, as uml.slot.show-type sets it; false for one without a type, and kept while the card has no room for the row",
            has_objects,
            slot_list
        ),
    ]
}
