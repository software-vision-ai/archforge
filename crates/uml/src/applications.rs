use archforge_diagram::ProjectView;
use archforge_engine::{
    Accepted, AppliedTo, CommandError, CommandSpec, Ctx, Facts, LiteralValued, NoProperty, Params, Reason, Unextended, ValueMisfit, Values, always,
};
use archforge_mof::{Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{fail, name_of, refuse, refuse_unseen, short, text, uuid_of};
use crate::profiles::{self, METACLASSES};
use crate::values::{ValueError, ValueForm};
use crate::{INSTANCE_SPECIFICATION, INSTANCE_VALUE, SLOT, instance_specification, instance_value, slot, typed_element};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;
type Why = (String, Option<Reason>);

pub const MAX_APPLIED: usize = 32;
pub const MAX_VALUES: usize = 256;
pub const VALUES_TAG: &str = "archforge.stereotypeValues";

pub const NO_APPLICATIONS: &str = "No stereotype is applied yet.";

fn one<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

fn refs<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

pub fn stereotype_of<S: crate::reads::Reads + ?Sized>(store: &S, instance: Obj) -> Option<Obj> {
    if !sits_as_application(store, instance) {
        return None;
    }
    store
        .walk(instance, instance_specification::CLASSIFIER)
        .filter_map(|v| v.as_ref())
        .filter(|c| store.is_alive(*c))
        .find(|c| profiles::is_stereotype(store, *c))
}

pub fn sits_as_application<S: crate::reads::Reads + ?Sized>(store: &S, instance: Obj) -> bool {
    store.class_of(instance).ok() == Some(INSTANCE_SPECIFICATION)
        && store.container(instance).is_ok_and(|held| held.is_none_or(|(_, prop)| prop == archforge_core::model::MEMBER))
}

pub fn is_application<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> bool {
    stereotype_of(store, o).is_some()
}

pub fn all_stereotypes(store: &Store) -> Vec<Obj> {
    profiles::all_profiles(store).into_iter().flat_map(|p| profiles::stereotypes(store, p)).collect()
}

pub fn applied_to<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj) -> Vec<(Obj, Obj)> {
    let mut out: Vec<(Obj, Obj)> = store
        .referrers(element)
        .into_iter()
        .filter(|(_, prop)| *prop == archforge_core::link::TARGET)
        .filter_map(|(l, _)| {
            let instance = one(store, l, archforge_core::link::SOURCE)?;
            Some((stereotype_of(store, instance)?, instance))
        })
        .collect();
    if out.len() > 1 {
        let ranks: Vec<_> = store.with_places(|places| {
            let mut key = |s, i| {
                let rank = rank(store, places, s);
                (rank.is_none(), rank, i)
            };
            out.iter().map_while(|&(s, i)| (!store.stopped()).then(|| key(s, i))).collect()
        });
        if store.stopped() {
            return out;
        }
        let mut ranked: Vec<_> = ranks.into_iter().zip(out).collect();
        ranked.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        out = ranked.into_iter().map(|(_, a)| a).collect();
    }
    out
}

fn rank<S: crate::reads::Reads + ?Sized>(store: &S, places: &mut crate::reads::Places, stereotype: Obj) -> Option<Vec<(u8, usize)>> {
    let mut place = |holder: Obj, prop, o: Obj| places.place(store, holder, prop, o);
    let held = |o: Obj, class| {
        let (holder, prop) = store.container(o).ok()??;
        (prop == crate::package::PACKAGED_ELEMENT && store.is_alive(holder) && store.class_of(holder).ok() == Some(class)).then_some(holder)
    };
    let profile = held(stereotype, crate::PROFILE)?;
    let mut rank = vec![(0, place(profile, crate::package::PACKAGED_ELEMENT, stereotype)?)];
    let mut package = held(profile, crate::PACKAGE)?;
    rank.push((0, place(package, crate::package::PACKAGED_ELEMENT, profile)?));
    loop {
        match held(package, crate::PACKAGE) {
            Some(outer) => {
                rank.push((1, place(outer, crate::package::PACKAGED_ELEMENT, package)?));
                package = outer;
            }
            None => {
                let (model, prop) = store.container(package).ok()??;
                if prop != archforge_core::model::MEMBER || store.class_of(model).ok() != Some(archforge_core::MODEL) {
                    return None;
                }
                rank.push((1, place(model, archforge_core::model::MEMBER, package)?));
                rank.reverse();
                return Some(rank);
            }
        }
    }
}

pub fn application(store: &Store, element: Obj, stereotype: Obj) -> Option<Obj> {
    applied_to(store, element).into_iter().find(|(s, _)| *s == stereotype).map(|(_, i)| i)
}

pub fn keywords(store: &Store, element: Obj) -> Option<String> {
    crate::figures::stereotype_keywords(&crate::figures::stereotypes(store, element))
}

pub fn element_problem(store: &Store, element: Obj) -> Option<String> {
    element_why(store, element).map(|(said, _)| said)
}

fn refusal(key: &str, (said, reason): Why) -> CommandError {
    match reason {
        Some(reason) => refuse(key, said).because(reason),
        None => refuse_unseen(key, said),
    }
}

fn element_why(store: &Store, element: Obj) -> Option<Why> {
    if !store.is_alive(element) {
        return Some(("it is gone".into(), Some(Reason::Gone)));
    }
    if let Some(refused) = profiles::library_refusal(store, "element", element) {
        return Some((refused.message, refused.reason));
    }
    if let Some((said, reason)) = crate::templates::parameter_element_why(store, element) {
        return Some((said, Some(reason)));
    }
    if is_application(store, element) {
        let id = uuid_of(store, element).unwrap_or_default();
        return Some((format!("{id} is a stereotype application; stereotypes apply to the model's elements"), Some(Reason::IsApplication)));
    }
    let mut at = Some(element);
    for _ in 0..256 {
        let Some(o) = at else { break };
        if store.class_of(o).is_ok_and(|c| c == crate::PROFILE || c == crate::STEREOTYPE || c == crate::EXTENSION) {
            let name = name_or_id(store, element);
            return Some((format!("{name} belongs to a profile, which defines stereotypes and takes none"), Some(Reason::InProfile { name })));
        }
        at = store.container(o).ok().flatten().map(|(c, _)| c);
    }
    if !in_model(store, element) {
        return Some((format!("{} is no element of the model", uuid_of(store, element).unwrap_or_default()), Some(Reason::NotInModel)));
    }
    if store.class_of(element).is_err() {
        return Some(("it has no metaclass".into(), Some(Reason::TakesNoStereotype { name: name_or_id(store, element) })));
    }
    if METACLASSES.iter().any(|(_, kind)| profiles::is_kind(store, element, *kind)) {
        return None;
    }
    let offered: Vec<&str> = METACLASSES.iter().map(|(n, _)| *n).collect();
    let name = name_or_id(store, element);
    let what = crate::commands::a_what(store, element);
    let said = format!("{name} is {what}, which takes no stereotype: stereotypes extend {}", offered.join(", "));
    Some((said, Some(Reason::TakesNoStereotype { name })))
}

fn in_model(store: &Store, o: Obj) -> bool {
    crate::commands::model(store).is_ok_and(|m| store.contains(m, o))
}

pub(crate) fn name_or_id(store: &Store, o: Obj) -> String {
    let n = name_of(store, o);
    if n.is_empty() { uuid_of(store, o).unwrap_or_default() } else { n }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    Open,
    Applied,
    Extends(Vec<String>),
    OutOfScope,
}

pub fn offer(store: &Store, stereotype: Obj, element: Obj) -> Offer {
    if application(store, element, stereotype).is_some() {
        return Offer::Applied;
    }
    let exts = profiles::extensions(store, stereotype);
    if !exts.iter().any(|e| profiles::extends_kind(store, e.metaclass, element)) {
        return Offer::Extends(exts.into_iter().map(|e| name_of(store, e.metaclass)).collect());
    }
    match profiles::profile_of(store, stereotype) {
        Some(p) if profiles::in_scope(store, p, element) => Offer::Open,
        _ => Offer::OutOfScope,
    }
}

pub fn choices(store: &Store, element: Obj) -> Vec<(Obj, Offer)> {
    all_stereotypes(store).into_iter().map(|s| (s, offer(store, s, element))).collect()
}

pub fn apply_problem(store: &Store, stereotype: Obj, element: Obj) -> Option<String> {
    apply_why(store, stereotype, element).map(|(said, _)| said)
}

fn apply_why(store: &Store, stereotype: Obj, element: Obj) -> Option<Why> {
    if let Some(why) = element_why(store, element) {
        return Some(why);
    }
    let (s, e) = (name_of(store, stereotype), name_or_id(store, element));
    let unextended = |extends: &[String]| {
        let metaclass = profiles::metaclass_name(store, element);
        Reason::Unextended(Box::new(Unextended { stereotype: s.clone(), metaclass, extends: extends.to_vec() }))
    };
    let (said, reason) = match offer(store, stereotype, element) {
        Offer::Open if applied_to(store, element).len() >= MAX_APPLIED => (
            format!("{e} carries {MAX_APPLIED} stereotypes, the most one element carries"),
            Reason::TooMany { kind: "applied stereotype", max: MAX_APPLIED },
        ),
        Offer::Open => return None,
        Offer::Applied => {
            (format!("«{s}» is applied to {e} already"), Reason::StereotypeApplied { stereotype: s.as_str().into(), element: e.as_str().into() })
        }
        Offer::Extends(m) if m.is_empty() => (format!("«{s}» extends no metaclass yet; add one to what it extends first"), unextended(&m)),
        Offer::Extends(m) => (format!("«{s}» extends {}, and {e} is {}", m.join(", "), crate::commands::a_what(store, element)), unextended(&m)),
        Offer::OutOfScope => {
            let profile = profiles::profile_of(store, stereotype).map(|p| name_of(store, p)).unwrap_or_default();
            let home = profiles::home_of(store, element).map(|p| name_of(store, p)).unwrap_or_default();
            let said =
                format!("«{s}» is of the profile {profile}, which no package around {e} applies; apply it to {home} or a package around it first");
            (said, Reason::ProfileOutOfScope { profile: profile.as_str().into(), package: home.as_str().into() })
        }
    };
    Some((said, Some(reason)))
}

pub fn apply(store: &mut Store, stereotype: Obj, element: Obj) -> Result<Obj, CommandError> {
    if let Some(why) = apply_why(store, stereotype, element) {
        return Err(refusal("stereotype", why));
    }
    let model = crate::commands::model(store)?;
    let instance = store.create(INSTANCE_SPECIFICATION).map_err(fail)?;
    store.push(instance, instance_specification::CLASSIFIER, Value::Ref(stereotype)).map_err(fail)?;
    store.push(model, archforge_core::model::MEMBER, Value::Ref(instance)).map_err(fail)?;
    archforge_core::link(store, model, profiles::APPLICATION_LINK, instance, element, None).map_err(fail)?;
    Ok(instance)
}

pub fn slot_of(store: &Store, instance: Obj, property: Obj) -> Option<Obj> {
    refs(store, instance, instance_specification::SLOT).into_iter().find(|s| one(store, *s, slot::DEFINING_FEATURE) == Some(property))
}

pub fn values(store: &Store, instance: Obj, property: Obj) -> Vec<Obj> {
    slot_of(store, instance, property).map(|s| refs(store, s, slot::VALUE)).unwrap_or_default()
}

pub fn is_set(store: &Store, instance: Obj, property: Obj) -> bool {
    !values(store, instance, property).is_empty()
}

pub fn value_texts(store: &Store, instance: Obj, property: Obj) -> Vec<String> {
    values(store, instance, property).into_iter().map(|v| crate::values::text(store, v)).collect()
}

pub fn shown(store: &Store, instance: Obj, property: Obj) -> Option<String> {
    let all: Vec<String> = values(store, instance, property).into_iter().map(|v| crate::values::show(store, v)).collect();
    (!all.is_empty()).then(|| all.join(", "))
}

#[derive(Debug, Clone, PartialEq)]
pub enum ValueProblem {
    TooMany,
    Empty,
    Malformed(ValueError),
    Count(usize, u64, Option<u64>),
    Twice(String),
    Missing,
    NullAmongValues,
    NoObject(String),
    SeveralObjects(String, usize),
    NotAnObject(Obj),
    NoInstance(Obj, Obj),
    NoField(String, Obj),
    NotHeld(String),
    InField(Vec<Obj>, Box<ValueProblem>),
}

impl ValueProblem {
    pub fn said(&self, store: &Store, property: Obj) -> String {
        self.said_of(store, &name_of(store, property))
    }

    pub(crate) fn in_field(self, field: Obj) -> ValueProblem {
        match self {
            ValueProblem::InField(mut path, problem) => {
                path.insert(0, field);
                ValueProblem::InField(path, problem)
            }
            problem => ValueProblem::InField(vec![field], Box::new(problem)),
        }
    }

    fn down(store: &Store, p: &str, path: &[Obj]) -> String {
        std::iter::once(p.to_string()).chain(path.iter().map(|f| name_of(store, *f))).collect::<Vec<_>>().join(".")
    }

    fn said_of(&self, store: &Store, p: &str) -> String {
        match self {
            ValueProblem::TooMany => format!("{p} holds at most {MAX_VALUES} values"),
            ValueProblem::Empty => "a value is empty; clear the property to show its default".into(),
            ValueProblem::Malformed(e) => match e {
                ValueError::TooLong => format!("a value is longer than {} characters", crate::values::MAX_TEXT),
                ValueError::Malformed(v, form) => format!("{v:?} is no value of {p}: {}", accepted(store, *form)),
                ValueError::PastLimit(v, limit) => format!("{v:?} is no value of {p}: it is {}", crate::values::past(*limit)),
            },
            ValueProblem::Count(n, lower, upper) => {
                let values = if *n == 1 { "value" } else { "values" };
                format!("the multiplicity of {p}, [{}], does not allow {n} {values}", bounds_text(*lower, *upper))
            }
            ValueProblem::Twice(v) => format!("{p} is unique and holds {v:?} twice"),
            ValueProblem::Missing => {
                format!("no value of {p} is given; give one, or null alone, or take its slot away with uml.slot.clear")
            }
            ValueProblem::NullAmongValues => format!("null stands alone: {p} is null, or holds values, never both"),
            ValueProblem::NoObject(v) => {
                format!("{v:?} is the name or the id of no object, and a value of {p} is one; an object without a name is given by its id")
            }
            ValueProblem::SeveralObjects(name, n) => format!("{p} takes {n} objects named {name}; give the id of one"),
            ValueProblem::NotAnObject(o) => {
                format!("{} is {}, not an object; a value of {p} is an object", name_or_id(store, *o), crate::commands::a_what(store, *o))
            }
            ValueProblem::NoInstance(o, ty) => {
                format!("{} is no instance of {}, the type of {p}", crate::links::object_said(store, *o), name_of(store, *ty))
            }
            ValueProblem::NoField(key, dt) => {
                let fields = field_names(store, *dt).join(", ");
                format!("{key:?} names no one field of {}, the type of {p}; its fields are {fields}", name_of(store, *dt))
            }
            ValueProblem::NotHeld(id) => {
                format!("{id:?} is the id of no value {p} holds; an id alone keeps one it holds as it is, a new one is given whole")
            }
            ValueProblem::InField(path, problem) => problem.said_of(store, &Self::down(store, p, path)),
        }
    }

    pub fn refusal(&self, store: &Store, property: Obj) -> CommandError {
        refuse("values", self.said(store, property)).because(Reason::Values(Box::new(self.typed(store, property))))
    }

    pub fn refusal_named(&self, store: &Store, named: String) -> CommandError {
        refuse("values", self.said_of(store, &named)).because(Reason::Values(Box::new(self.typed_of(store, named))))
    }

    pub fn typed(&self, store: &Store, property: Obj) -> Values {
        self.typed_of(store, name_of(store, property))
    }

    fn typed_of(&self, store: &Store, property: String) -> Values {
        let misfit = match self {
            ValueProblem::TooMany => ValueMisfit::TooMany { max: MAX_VALUES },
            ValueProblem::Empty => ValueMisfit::Empty,
            ValueProblem::Malformed(ValueError::TooLong) => ValueMisfit::TooLong { max: crate::values::MAX_TEXT },
            ValueProblem::Malformed(ValueError::Malformed(v, form)) => {
                let accepted = match form {
                    ValueForm::Integer => Accepted::Integer,
                    ValueForm::Real => Accepted::Real,
                    ValueForm::Boolean => Accepted::Boolean,
                    ValueForm::UnlimitedNatural => Accepted::UnlimitedNatural,
                    ValueForm::String | ValueForm::Opaque => Accepted::Text,
                    ValueForm::Enumeration(e) => {
                        let names: Vec<String> = crate::commands::literals(store, *e).into_iter().map(|l| name_of(store, l)).collect();
                        if names.is_empty() { Accepted::NoLiterals { enumeration: name_of(store, *e) } } else { Accepted::Literals(names) }
                    }
                };
                ValueMisfit::Unread { value: v.clone(), accepted }
            }
            ValueProblem::Malformed(ValueError::PastLimit(v, limit)) => ValueMisfit::PastLimit { value: v.clone(), limit: *limit },
            ValueProblem::Count(n, lower, upper) => ValueMisfit::Count { given: *n, lower: *lower, upper: *upper },
            ValueProblem::Twice(v) => ValueMisfit::Twice { value: v.clone() },
            ValueProblem::Missing => ValueMisfit::Missing,
            ValueProblem::NullAmongValues => ValueMisfit::NullAmongValues,
            ValueProblem::NoObject(v) => ValueMisfit::NoObject { value: v.clone() },
            ValueProblem::SeveralObjects(name, count) => ValueMisfit::SeveralObjects { name: name.clone(), count: *count },
            ValueProblem::NotAnObject(o) => ValueMisfit::NotAnObject { name: name_or_id(store, *o), kind: crate::commands::what(store, *o) },
            ValueProblem::NoInstance(o, ty) => ValueMisfit::NoInstance { object: crate::links::object_said(store, *o), ty: name_of(store, *ty) },
            ValueProblem::NoField(key, dt) => {
                ValueMisfit::NoField { field: key.clone(), data_type: name_of(store, *dt), fields: field_names(store, *dt) }
            }
            ValueProblem::NotHeld(id) => ValueMisfit::NotHeld { value: id.clone() },
            ValueProblem::InField(path, problem) => return problem.typed_of(store, Self::down(store, &property, path)),
        };
        Values { property, misfit }
    }
}

fn field_names(store: &Store, dt: Obj) -> Vec<String> {
    crate::slots::slottable_features(store, &[dt]).into_iter().map(|f| name_of(store, f)).collect()
}

pub fn accepted(store: &Store, form: ValueForm) -> String {
    match form {
        ValueForm::Integer => "an Integer is a whole number, such as 42 or -7".into(),
        ValueForm::Real => "a Real is a number, such as 2.5 or -1e3".into(),
        ValueForm::Boolean => "a Boolean is true or false".into(),
        ValueForm::UnlimitedNatural => "an UnlimitedNatural is a whole number of 0 or more, or *".into(),
        ValueForm::String | ValueForm::Opaque => "any text".into(),
        ValueForm::Enumeration(e) => {
            let names: Vec<String> = crate::commands::literals(store, e).into_iter().map(|l| name_of(store, l)).collect();
            if names.is_empty() {
                return format!("the enumeration {} has no literals yet", name_of(store, e));
            }
            let shown: Vec<String> = names.iter().take(12).cloned().collect();
            let more = names.len().saturating_sub(shown.len());
            let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
            format!("a value of {} is one of its literals: {}{tail}", name_of(store, e), shown.join(", "))
        }
    }
}

pub fn bounds_text(lower: u64, upper: Option<u64>) -> String {
    match upper {
        None if lower == 0 => "*".into(),
        None => format!("{lower}..*"),
        Some(u) if u == lower => u.to_string(),
        Some(u) => format!("{lower}..{u}"),
    }
}

pub fn read_values(store: &Store, property: Obj, texts: &[String]) -> Result<Vec<crate::values::Value>, ValueProblem> {
    let out = read_some(store, property, texts, |t| read_typed(store, property, t), |t| short(t.trim()))?;
    let (lower, upper) = crate::modifiers::bounds(store, property);
    if !out.is_empty() && u64::try_from(out.len()).is_ok_and(|n| n < lower) {
        return Err(ValueProblem::Count(out.len(), lower, upper));
    }
    Ok(out)
}

pub(crate) fn read_typed(store: &Store, feature: Obj, text: &str) -> Result<crate::values::Value, ValueProblem> {
    let form = crate::values::form_of(store, feature);
    crate::values::parse(store, form, text).map_err(ValueProblem::Malformed)?.ok_or(ValueProblem::Empty)
}

pub(crate) fn read_some<T>(
    store: &Store,
    feature: Obj,
    texts: &[T],
    read: impl Fn(&T) -> Result<crate::values::Value, ValueProblem>,
    said: impl Fn(&T) -> String,
) -> Result<Vec<crate::values::Value>, ValueProblem> {
    if texts.len() > MAX_VALUES {
        return Err(ValueProblem::TooMany);
    }
    let (_, _, _, unique) = crate::modifiers::flags(store, feature);
    let mut out: Vec<crate::values::Value> = Vec::with_capacity(texts.len());
    for t in texts {
        let v = read(t)?;
        if unique && out.contains(&v) {
            return Err(ValueProblem::Twice(match v {
                crate::values::Value::Instance(o) => crate::links::object_said(store, o),
                _ => said(t),
            }));
        }
        out.push(v);
    }
    let (lower, upper) = crate::modifiers::bounds(store, feature);
    if upper.is_some_and(|u| u64::try_from(out.len()).map_or(true, |n| n > u)) {
        return Err(ValueProblem::Count(out.len(), lower, upper));
    }
    Ok(out)
}

pub fn set_values(store: &mut Store, instance: Obj, property: Obj, values: &[crate::values::Value]) -> Result<(), CommandError> {
    if let Some(s) = slot_of(store, instance, property) {
        crate::data_values::destroy(store, s).map_err(fail)?;
    }
    if values.is_empty() {
        return Ok(());
    }
    let s = store.create(SLOT).map_err(fail)?;
    store.set(s, slot::DEFINING_FEATURE, Value::Ref(property)).map_err(fail)?;
    let ty = one(store, property, typed_element::TYPE);
    for v in values {
        let spec = crate::values::make(store, v, ty)?;
        store.push(s, slot::VALUE, Value::Ref(spec)).map_err(fail)?;
    }
    store.push(instance, instance_specification::SLOT, Value::Ref(s)).map(|_| ()).map_err(fail)
}

pub fn value_rows(store: &Store, element: Obj) -> Vec<(String, Vec<String>)> {
    applied_to(store, element)
        .into_iter()
        .filter_map(|(s, i)| {
            let rows: Vec<String> =
                profiles::properties(store, s).into_iter().filter_map(|p| Some(format!("{} = {}", name_of(store, p), shown(store, i, p)?))).collect();
            (!rows.is_empty()).then(|| (format!("«{}»", name_of(store, s)), rows))
        })
        .collect()
}

pub fn reshape_refusal(store: &Store, property: Obj, ty: Option<Obj>, bounds: (u64, Option<u64>), unique: bool) -> Option<CommandError> {
    let s = store.container(property).ok().flatten().map(|(c, _)| c).filter(|c| profiles::is_stereotype(store, *c))?;
    let applications: Vec<Obj> =
        profiles::applications_of(store, s).into_iter().map(|a| a.instance).filter(|i| is_set(store, *i, property)).collect();
    if applications.is_empty() {
        return None;
    }
    let p = name_of(store, property);
    let on = |n: usize| if n == 1 { "1 element".to_string() } else { format!("{n} elements") };
    if ty != one(store, property, typed_element::TYPE) {
        let said = format!("the values of {p} are set on {}; clear them before giving it another type", on(applications.len()));
        return Some(refuse("type", said).because(Reason::ValuesSet { name: p, elements: applications.len() }));
    }
    let misfits: Vec<Misfit> = applications.iter().filter_map(|i| misfit(store, &values(store, *i, property), bounds, unique)).collect();
    let counted = misfits.iter().filter(|m| **m == Misfit::Count).count();
    if counted > 0 {
        let bounds = bounds_text(bounds.0, bounds.1);
        let said = format!("the values set on {} do not fit {p} [{bounds}]; change those values first", on(counted));
        return Some(refuse("multiplicity", said).because(Reason::ValuesMisfit { name: p.into(), elements: counted, bounds: bounds.into() }));
    }
    let repeated = misfits.len();
    if repeated == 0 {
        return None;
    }
    let said = format!("{} {} {p} to one value twice; remove the repeats first", on(repeated), if repeated == 1 { "sets" } else { "set" });
    Some(refuse("unique", said).because(Reason::ValuesRepeat { name: p.into(), elements: repeated }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Misfit {
    Count,
    Repeat,
}

fn misfit(store: &Store, vs: &[Obj], (lower, upper): (u64, Option<u64>), unique: bool) -> Option<Misfit> {
    let n = u64::try_from(vs.len()).unwrap_or(u64::MAX);
    if n < lower || upper.is_some_and(|u| n > u) {
        return Some(Misfit::Count);
    }
    let mut read = std::collections::HashSet::new();
    (unique && !vs.iter().all(|v| read.insert(crate::values::key(store, *v)))).then_some(Misfit::Repeat)
}

pub fn literal_refusal(store: &Store, key: &str, goes: impl Fn(Obj) -> bool) -> Option<CommandError> {
    for v in store.alive().filter(|o| store.class_of(*o).ok() == Some(INSTANCE_VALUE)) {
        let Some(l) = one(store, v, instance_value::INSTANCE).filter(|l| store.class_of(*l).ok() == Some(crate::ENUMERATION_LITERAL)) else {
            continue;
        };
        if !goes(l) {
            continue;
        }
        let Some((s, _)) = store.container(v).ok().flatten() else { continue };
        let Some((instance, _)) = store.container(s).ok().flatten() else { continue };
        let Some(stereotype) = stereotype_of(store, instance) else { continue };
        let element = profiles::element_of(store, instance);
        if element.is_some_and(&goes) {
            continue;
        }
        let property = one(store, s, slot::DEFINING_FEATURE).map(|p| name_of(store, p)).unwrap_or_default();
        let element = element.map_or(AppliedTo::Nothing, |e| AppliedTo::Element(profiles::named(store, e)));
        let (literal, stereotype) = (name_of(store, l), name_of(store, stereotype));
        let valued = format!("the literal {literal} is the value of {property} in «{stereotype}»");
        let said = match &element {
            AppliedTo::Element(e) => format!("{valued} on {}; set another value there first", profiles::named_text(e)),
            AppliedTo::Nothing => format!("{valued} on no element; change that value in the file first"),
        };
        return Some(refuse(key, said).because(Reason::LiteralValued(Box::new(LiteralValued { literal, property, stereotype, element }))));
    }
    None
}

fn values_tag(store: &Store) -> Option<Obj> {
    let model = crate::commands::model(store).ok()?;
    let held = |t: &Obj| store.container(*t).ok().flatten() == Some((model, archforge_core::model::TAG));
    let named = |t: &Obj| store.get(*t, archforge_core::tag::NAME).is_ok_and(|v| v.as_str() == Some(VALUES_TAG));
    store.by_name(archforge_core::tag::NAME, VALUES_TAG).into_iter().find(|t| held(t) && named(t))
}

pub fn values_shown(store: &Store, diagram: Obj) -> bool {
    values_tag(store).is_some_and(|t| refs(store, t, archforge_core::tag::ELEMENT).contains(&diagram))
}

fn show_values(store: &mut Store, diagram: Obj, on: bool) -> Result<(), CommandError> {
    if values_shown(store, diagram) == on {
        return Ok(());
    }
    let tag = values_tag(store);
    match (tag, on) {
        (Some(t), true) => store.push(t, archforge_core::tag::ELEMENT, Value::Ref(diagram)).map(|_| ()).map_err(fail),
        (None, true) => {
            let model = crate::commands::model(store)?;
            let t = store.create(archforge_core::TAG).map_err(fail)?;
            store.set(t, archforge_core::tag::NAME, Value::str(VALUES_TAG)).map_err(fail)?;
            store.push(t, archforge_core::tag::ELEMENT, Value::Ref(diagram)).map_err(fail)?;
            store.push(model, archforge_core::model::TAG, Value::Ref(t)).map(|_| ()).map_err(fail)
        }
        (Some(t), false) => {
            store.remove_value(t, archforge_core::tag::ELEMENT, &Value::Ref(diagram)).map_err(fail)?;
            if refs(store, t, archforge_core::tag::ELEMENT).is_empty() {
                store.destroy(t).map_err(fail)?;
            }
            Ok(())
        }
        (None, false) => Ok(()),
    }
}

fn element_param(store: &Store, p: &Params, key: &str, kind: &'static str) -> Result<Obj, CommandError> {
    let id = text(p, key);
    let Some(uuid) = Uuid::parse(id) else {
        let reason = if id.is_empty() { Reason::IdEmpty { kind } } else { Reason::NoElement { id: short(id) } };
        return Err(refuse(key, format!("{:?} is not an id", short(id))).because(reason));
    };
    let none = || refuse(key, format!("there is no element {}", short(id))).because(Reason::NoElement { id: short(id) });
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(none)
}

pub(crate) fn kind_param(store: &Store, p: &Params, key: &str, kind: &'static str, is: impl Fn(Obj) -> bool) -> Result<Obj, CommandError> {
    let o = element_param(store, p, key, kind)?;
    if !is(o) {
        return Err(refuse(key, format!("{} is not a {kind}", text(p, key))).because(Reason::NotA { kind, name: name_or_id(store, o) }));
    }
    Ok(o)
}

pub(crate) fn structure_diagram_param(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    kind_param(store, p, key, "UML structure diagram", |d| {
        let kind = store.get(d, archforge_diagram::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string));
        store.class_of(d).ok() == Some(archforge_diagram::DIAGRAM) && kind.as_deref() == Some(crate::STRUCTURE_DIAGRAM)
    })
}

fn stereotype_param(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    kind_param(store, p, key, "stereotype", |s| profiles::is_stereotype(store, s))
}

fn property_param(store: &Store, p: &Params, key: &str, stereotype: Obj) -> Result<Obj, CommandError> {
    let wanted = text(p, key);
    let all = profiles::properties(store, stereotype);
    let by_id = Uuid::parse(wanted).and_then(|u| store.by_uuid(u)).filter(|o| all.contains(o));
    let by_name = || all.iter().copied().find(|a| archforge_mof::same_name(&name_of(store, *a), wanted));
    by_id.or_else(by_name).ok_or_else(|| {
        let has: Vec<String> = all.iter().map(|a| name_of(store, *a)).collect();
        let offered = if has.is_empty() { "it has none".to_string() } else { format!("it has {}", has.join(", ")) };
        let (stereotype, name) = (name_of(store, stereotype), short(wanted));
        let said = format!("«{stereotype}» has no property {name:?}; {offered}");
        let reason = if name.is_empty() {
            Reason::IdEmpty { kind: "property" }
        } else if has.is_empty() {
            Reason::NoProperties { stereotype: stereotype.into(), name: name.into() }
        } else {
            Reason::NoProperty(Box::new(NoProperty { stereotype, name, has }))
        };
        refuse(key, said).because(reason)
    })
}

fn application_param(store: &Store, p: &Params) -> Result<(Obj, Obj, Obj), CommandError> {
    let element = element_param(store, p, "element", "element")?;
    let stereotype = stereotype_param(store, p, "stereotype")?;
    let instance = application(store, element, stereotype).ok_or_else(|| {
        let (s, e) = (name_of(store, stereotype), name_or_id(store, element));
        refuse("stereotype", format!("«{s}» is not applied to {e}")).because(Reason::NotApplied { stereotype: s.into(), element: e.into() })
    })?;
    Ok((element, stereotype, instance))
}

fn apply_cmd(ctx: &mut C<'_>, p: &Params) -> R {
    let element = element_param(ctx.doc, p, "element", "element")?;
    let stereotype = stereotype_param(ctx.doc, p, "stereotype")?;
    if let Some(why) = element_why(ctx.doc, element) {
        return Err(refusal("element", why));
    }
    let instance = apply(ctx.doc, stereotype, element)?;
    Ok(json!({ "id": uuid_of(ctx.doc, instance)?, "element": uuid_of(ctx.doc, element)? }))
}

fn unapply_cmd(ctx: &mut C<'_>, p: &Params) -> R {
    let (element, _, instance) = application_param(ctx.doc, p)?;
    crate::data_values::destroy(ctx.doc, instance).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, element)? }))
}

fn texts_param(store: &Store, p: &Params, property: Obj) -> Result<Vec<String>, CommandError> {
    let expected = || refuse("values", "a list of values, each as text").because(Reason::ValuesExpected);
    match p.get("values") {
        Some(Json::Array(items)) => {
            if items.len() > MAX_VALUES {
                let most = Reason::Values(Box::new(ValueProblem::TooMany.typed(store, property)));
                return Err(refuse("values", format!("at most {MAX_VALUES} values")).because(most));
            }
            items.iter().map(|i| i.as_str().map(str::to_string).ok_or_else(expected)).collect()
        }
        _ => Err(expected()),
    }
}

fn set_value_cmd(ctx: &mut C<'_>, p: &Params) -> R {
    let (element, stereotype, instance) = application_param(ctx.doc, p)?;
    let property = property_param(ctx.doc, p, "property", stereotype)?;
    let texts = texts_param(ctx.doc, p, property)?;
    let values = read_values(ctx.doc, property, &texts).map_err(|e| e.refusal(ctx.doc, property))?;
    set_values(ctx.doc, instance, property, &values)?;
    for n in archforge_diagram::views_of(ctx.doc, element).2 {
        if archforge_diagram::diagram_of(ctx.doc, n).is_some_and(|d| values_shown(ctx.doc, d)) {
            crate::figures::grow_node(ctx.doc, element, n).map_err(fail)?;
        }
    }
    Ok(json!({ "id": uuid_of(ctx.doc, element)?, "values": value_texts(ctx.doc, instance, property) }))
}

fn property_json(store: &Store, instance: Obj, property: Obj) -> Json {
    let ty = one(store, property, typed_element::TYPE).map(|t| name_of(store, t));
    let (lower, upper) = crate::modifiers::bounds(store, property);
    let default = crate::modifiers::default_text(store, property);
    json!({
        "id": uuid_of(store, property).unwrap_or_default(), "name": name_of(store, property), "type": ty,
        "multiplicity": bounds_text(lower, upper), "set": is_set(store, instance, property),
        "values": value_texts(store, instance, property),
        "default": if default.is_empty() { Json::Null } else { json!(default) },
    })
}

fn list_applied(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let element = element_param(store, p, "element", "element")?;
    let items: Vec<Json> = applied_to(store, element)
        .into_iter()
        .map(|(s, i)| {
            json!({
                "stereotype": uuid_of(store, s).unwrap_or_default(), "name": name_of(store, s), "id": uuid_of(store, i).unwrap_or_default(),
                "profile": profiles::profile_of(store, s).map(|x| name_of(store, x)),
                "properties": profiles::properties(store, s).into_iter().map(|a| property_json(store, i, a)).collect::<Vec<_>>(),
            })
        })
        .collect();
    let mut out = json!({ "element": uuid_of(store, element)?, "keywords": keywords(store, element), "applied": items });
    if !text(p, "diagram").is_empty() {
        let d = element_param(store, p, "diagram", "UML structure diagram")?;
        out["values_shown"] = json!(values_shown(store, d));
    }
    Ok(out)
}

fn applicable_cmd(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let element = element_param(store, p, "element", "element")?;
    if let Some(why) = element_problem(store, element) {
        return Ok(json!({ "element": uuid_of(store, element)?, "takes": false, "why": why, "stereotypes": [] }));
    }
    let items: Vec<Json> = choices(store, element)
        .into_iter()
        .map(|(s, offer)| {
            let (state, why) = match &offer {
                Offer::Open => ("open", None),
                Offer::Applied => ("applied", None),
                Offer::Extends(_) | Offer::OutOfScope => ("refused", apply_problem(store, s, element)),
            };
            json!({
                "id": uuid_of(store, s).unwrap_or_default(), "name": name_of(store, s),
                "profile": profiles::profile_of(store, s).map(|x| name_of(store, x)), "state": state, "why": why,
            })
        })
        .collect();
    Ok(json!({ "element": uuid_of(store, element)?, "takes": true, "stereotypes": items }))
}

fn show_values_cmd(ctx: &mut C<'_>, p: &Params) -> R {
    let d = structure_diagram_param(ctx.doc, p, "diagram")?;
    let on = p.bool("show").unwrap_or(false);
    show_values(ctx.doc, d, on)?;
    if on {
        let store: &Store = ctx.doc;
        let valued: Vec<(Obj, Obj)> = store
            .alive()
            .filter(|n| store.class_of(*n).ok() == Some(archforge_diagram::NODE) && archforge_diagram::diagram_of(store, *n) == Some(d))
            .filter_map(|n| Some((n, one(store, n, archforge_diagram::node::ELEMENT)?)))
            .filter(|(_, e)| !value_rows(store, *e).is_empty())
            .collect();
        for (n, e) in valued {
            crate::figures::grow_node(ctx.doc, e, n).map_err(fail)?;
        }
    }
    Ok(json!({ "id": uuid_of(ctx.doc, d)?, "show": values_shown(ctx.doc, d) }))
}

fn has_stereotypes(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| profiles::is_stereotype(f.doc, o)) { Ok(()) } else { Err(profiles::NO_STEREOTYPES) }
}

fn has_applications(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| is_application(f.doc, o)) { Ok(()) } else { Err(NO_APPLICATIONS) }
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.stereotype.apply",
            "Apply stereotype",
            &["Stereotype"],
            None,
            concat!(
                "element: string; the id of the element it applies to: a class, an interface, an enumeration, a data type, a primitive type, an association class, an attribute, an association end, an operation, an association, a generalization or a package, of the metaclass the stereotype extends or one specializing it\n",
                "stereotype: string; the stereotype's id; its profile is applied to the element's package or a package around it; each stereotype once on an element"
            ),
            has_stereotypes,
            apply_cmd
        ),
        cmd!(
            "uml.stereotype.unapply",
            "Unapply stereotype",
            &["Stereotype"],
            None,
            "element: string; the id of the element it is applied to\nstereotype: string; the stereotype's id; its values on the element go with it, and the stereotype stays",
            has_applications,
            unapply_cmd
        ),
        cmd!(
            "uml.stereotype.set-value",
            "Set stereotype value",
            &["Stereotype"],
            None,
            concat!(
                "element: string; the id of the element the stereotype is applied to\n",
                "stereotype: string; the stereotype's id\n",
                "property: string; the id of one of the stereotype's properties, or its name\n",
                "values: array; the values as text, read by the property's type: an Integer's a whole number, a Real's a number, a Boolean's true or false, an UnlimitedNatural's a whole number of 0 or more or *, a String's any text, an enumeration's one of its literals' names, any other type's an expression's text; as many as its multiplicity allows, each once while it is unique, at most 256; [] clears them, so the property shows its default"
            ),
            has_applications,
            set_value_cmd
        ),
        cmd!(
            query "uml.stereotype.list-applied",
            "List applied stereotypes",
            &["Stereotype"],
            None,
            "element: string; the element's id; its stereotypes, each with its profile and every property's values, set says whether they were set or the default shows\ndiagram: string = \"\"; a UML structure diagram's id, to say whether it shows the values",
            always,
            list_applied
        ),
        cmd!(
            query "uml.stereotype.applicable",
            "List applicable stereotypes",
            &["Stereotype"],
            None,
            "element: string; the element's id; every stereotype of the model, open when it may be applied, applied when it is, refused with why: it extends another metaclass, or its profile is applied to no package around the element",
            has_stereotypes,
            applicable_cmd
        ),
        cmd!(
            "uml.stereotype.show-values",
            "Show stereotype values",
            &["Stereotype", "Diagram"],
            None,
            "diagram: string; a UML structure diagram's id\nshow: bool; on, its cards list the values set on their stereotypes in a compartment per stereotype; off, they do not; every other diagram keeps its own choice",
            has_stereotypes,
            show_values_cmd
        ),
    ]
}
