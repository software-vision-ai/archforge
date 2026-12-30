use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Parameter, Params, Reason, always};
use archforge_mof::{ClassId, Obj, PropId, Store, TypeRef, Value};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

use crate::commands::{fail, has_classifier, name_of, refuse, refuse_unseen, set_name, short, text, uuid_of};
use crate::{
    CLASS, CLASSIFIER_TEMPLATE_PARAMETER, DATA_TYPE, ENUMERATION, INTERFACE, PRIMITIVE_TYPE, REDEFINABLE_TEMPLATE_SIGNATURE, TEMPLATE_BINDING,
    TEMPLATE_PARAMETER_SUBSTITUTION, classifier, classifier_template_parameter, template_binding, template_parameter,
    template_parameter_substitution, template_signature,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const MAX_PARAMETERS: usize = 32;

pub const NO_TEMPLATES: &str = "There is no class, interface or data type yet.";

pub const TEMPLATES: [ClassId; 3] = [CLASS, INTERFACE, DATA_TYPE];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Class,
    Interface,
    DataType,
    Enumeration,
    PrimitiveType,
    Value,
    Operation,
}

impl Kind {
    pub const ALL: [Kind; 7] = [Kind::Class, Kind::Interface, Kind::DataType, Kind::Enumeration, Kind::PrimitiveType, Kind::Value, Kind::Operation];

    pub fn key(self) -> &'static str {
        match self {
            Kind::Class => "class",
            Kind::Interface => "interface",
            Kind::DataType => "data-type",
            Kind::Enumeration => "enumeration",
            Kind::PrimitiveType => "primitive-type",
            Kind::Value => "value",
            Kind::Operation => "operation",
        }
    }

    pub fn keyword(self) -> &'static str {
        match self {
            Kind::Class => "Class",
            Kind::Interface => "Interface",
            Kind::DataType => "DataType",
            Kind::Enumeration => "Enumeration",
            Kind::PrimitiveType => "PrimitiveType",
            Kind::Value => "Value",
            Kind::Operation => "Operation",
        }
    }

    pub fn noun(self) -> &'static str {
        match self {
            Kind::DataType => "data type",
            Kind::PrimitiveType => "primitive type",
            other => other.key(),
        }
    }

    pub fn metaclass(self) -> Option<ClassId> {
        match self {
            Kind::Class => Some(CLASS),
            Kind::Interface => Some(INTERFACE),
            Kind::DataType => Some(DATA_TYPE),
            Kind::Enumeration => Some(ENUMERATION),
            Kind::PrimitiveType => Some(PRIMITIVE_TYPE),
            Kind::Value | Kind::Operation => None,
        }
    }

    pub fn supported(self) -> bool {
        self.metaclass().is_some()
    }

    pub fn from_key(key: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.key() == key)
    }

    pub fn of_class(class: ClassId) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.metaclass() == Some(class))
    }
}

fn one(store: &Store, o: Obj, prop: PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

fn list(store: &Store, o: Obj, prop: PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

pub fn can_be_template(class: ClassId) -> bool {
    TEMPLATES.contains(&class)
}

pub fn signature(store: &Store, c: Obj) -> Option<Obj> {
    one(store, c, classifier::OWNED_TEMPLATE_SIGNATURE)
}

pub fn parameters(store: &Store, c: Obj) -> Vec<Obj> {
    signature(store, c)
        .map(|s| list(store, s, template_signature::OWNED_PARAMETER))
        .unwrap_or_default()
        .into_iter()
        .filter(|p| store.class_of(*p).ok() == Some(CLASSIFIER_TEMPLATE_PARAMETER))
        .collect()
}

pub fn is_template(store: &Store, c: Obj) -> bool {
    !parameters(store, c).is_empty()
}

pub fn is_parameter(store: &Store, o: Obj) -> bool {
    template_of(store, o).is_some()
}

pub fn template_of(store: &Store, p: Obj) -> Option<Obj> {
    if store.class_of(p).ok() != Some(CLASSIFIER_TEMPLATE_PARAMETER) {
        return None;
    }
    let (sig, prop) = store.container(p).ok()??;
    if prop != template_signature::OWNED_PARAMETER {
        return None;
    }
    match store.container(sig).ok()?? {
        (c, prop) if prop == classifier::OWNED_TEMPLATE_SIGNATURE => Some(c),
        _ => None,
    }
}

pub fn element_of(store: &Store, p: Obj) -> Option<Obj> {
    one(store, p, template_parameter::OWNED_PARAMETERED_ELEMENT).or_else(|| one(store, p, classifier_template_parameter::PARAMETERED_ELEMENT))
}

pub fn parameter_of(store: &Store, o: Obj) -> Option<Obj> {
    match store.container(o).ok()?? {
        (p, prop) if prop == template_parameter::OWNED_PARAMETERED_ELEMENT && store.class_of(p).ok() == Some(CLASSIFIER_TEMPLATE_PARAMETER) => {
            Some(p)
        }
        _ => None,
    }
}

pub fn is_parameter_element(store: &Store, o: Obj) -> bool {
    parameter_of(store, o).is_some()
}

pub fn parameter_element_problem(store: &Store, o: Obj) -> Option<String> {
    let p = parameter_of(store, o)?;
    let template = template_of(store, p).map(|t| name_of(store, t)).unwrap_or_default();
    Some(format!(
        "{} is the template parameter {} of {template}, which only types {template}'s own members; its name, kind, constraint and default are set with uml.template-parameter.set on the parameter {}",
        uuid_of(store, o).unwrap_or_default(),
        name_of(store, o),
        uuid_of(store, p).unwrap_or_default()
    ))
}

pub fn parameter_element_why(store: &Store, o: Obj) -> Option<(String, Reason)> {
    let said = parameter_element_problem(store, o)?;
    let template = parameter_of(store, o).and_then(|p| template_of(store, p)).map(|t| name_of(store, t)).unwrap_or_default();
    Some((said, Reason::ParameterElement { name: name_of(store, o).into(), template: template.into() }))
}

pub fn type_scope_problem(store: &Store, ty: Obj, within: Option<Obj>) -> Option<(String, Reason)> {
    let p = parameter_of(store, ty)?;
    let template = template_of(store, p)?;
    if within == Some(template) {
        return None;
    }
    let (name, template) = (name_of(store, ty), name_of(store, template));
    let said = format!(
        "{} is the template parameter {name} of {template}, which types only that template's own attributes, operations and parameters",
        uuid_of(store, ty).unwrap_or_default()
    );
    Some((said, Reason::ParameterElement { name: name.into(), template: template.into() }))
}

pub fn kind_of(store: &Store, p: Obj) -> Option<Kind> {
    element_of(store, p).and_then(|e| store.class_of(e).ok()).and_then(Kind::of_class)
}

pub fn constraint_of(store: &Store, p: Obj) -> Option<Obj> {
    list(store, p, classifier_template_parameter::CONSTRAINING_CLASSIFIER).into_iter().next()
}

pub fn default_of(store: &Store, p: Obj) -> Option<Obj> {
    one(store, p, template_parameter::DEFAULT)
}

pub fn parameter_name(store: &Store, p: Obj) -> String {
    element_of(store, p).map(|e| name_of(store, e)).unwrap_or_default()
}

pub fn parameter_text(store: &Store, p: Obj) -> String {
    let mut out = parameter_name(store, p);
    if let Some(k) = kind_of(store, p) {
        out.push_str(&format!(" : {}", k.keyword()));
    }
    if let Some(c) = constraint_of(store, p) {
        out.push_str(&format!(" > {}", name_of(store, c)));
    }
    if let Some(d) = default_of(store, p) {
        out.push_str(&format!(" = {}", name_of(store, d)));
    }
    out.chars().take(200).collect()
}

pub fn signature_rows(store: &Store, c: Obj) -> Vec<String> {
    parameters(store, c).into_iter().take(MAX_PARAMETERS).map(|p| parameter_text(store, p)).collect()
}

pub fn name_clash(store: &Store, template: Obj, name: &str, except: Option<Obj>) -> Option<Obj> {
    let kind = crate::names::kind(CLASS);
    parameters(store, template).into_iter().find(|p| {
        Some(*p) != except
            && element_of(store, *p).and_then(|e| store.class_of(e).ok()).and_then(crate::names::kind) == kind
            && archforge_mof::same_name(&parameter_name(store, *p), name)
    })
}

pub fn substitutions(store: &Store, p: Obj) -> Vec<Obj> {
    let mut out: Vec<Obj> = store
        .referrers(p)
        .into_iter()
        .filter(|(s, prop)| *prop == template_parameter_substitution::FORMAL && store.class_of(*s).ok() == Some(TEMPLATE_PARAMETER_SUBSTITUTION))
        .map(|(s, _)| s)
        .filter(|s| store.is_alive(*s))
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn binding_of(store: &Store, substitution: Obj) -> Option<Obj> {
    one(store, substitution, template_parameter_substitution::TEMPLATE_BINDING)
}

pub fn bound_element(store: &Store, binding: Obj) -> Option<Obj> {
    one(store, binding, template_binding::BOUND_ELEMENT)
}

pub fn actual_of(store: &Store, substitution: Obj) -> Option<Obj> {
    one(store, substitution, template_parameter_substitution::ACTUAL)
}

pub fn users(store: &Store, p: Obj) -> Vec<(Obj, Option<Obj>, Option<Obj>)> {
    let mut out: Vec<(Obj, Option<Obj>, Option<Obj>)> = Vec::new();
    for s in substitutions(store, p) {
        let Some(b) = binding_of(store, s) else { continue };
        if out.iter().all(|(x, _, _)| *x != b) {
            out.push((b, bound_element(store, b), actual_of(store, s)));
        }
    }
    out
}

pub fn bindings_to(store: &Store, c: Obj) -> Vec<Obj> {
    let Some(sig) = signature(store, c) else { return Vec::new() };
    let mut out: Vec<Obj> = store
        .referrers(sig)
        .into_iter()
        .filter(|(b, prop)| *prop == template_binding::SIGNATURE && store.class_of(*b).ok() == Some(TEMPLATE_BINDING))
        .map(|(b, _)| b)
        .filter(|b| store.is_alive(*b))
        .collect();
    out.sort();
    out.dedup();
    out
}

fn use_text(store: &Store, p: Obj, (binding, bound, actual): (Obj, Option<Obj>, Option<Obj>)) -> String {
    let bound = bound.map(|b| name_of(store, b)).unwrap_or_else(|| uuid_of(store, binding).unwrap_or_default());
    match actual {
        Some(a) => format!("{bound} binds {} to {}", parameter_name(store, p), name_of(store, a)),
        None => format!("{bound} binds {}", parameter_name(store, p)),
    }
}

fn removal_problem(store: &Store, p: Obj, goes: &impl Fn(Obj) -> bool) -> Option<CommandError> {
    let users: Vec<_> = users(store, p).into_iter().filter(|(b, _, _)| !goes(*b)).collect();
    let first = *users.first()?;
    let more = users.len().saturating_sub(1);
    let others = match more {
        0 => String::new(),
        1 => " and 1 other binding".to_string(),
        n => format!(" and {n} other bindings"),
    };
    let said = format!("{}{others}; change or remove that binding first, then remove {}", use_text(store, p, first), parameter_name(store, p));
    Some(refuse("ids", said).because(Reason::ParameterInUse(Box::new(in_binding(store, p, first)))))
}

pub fn parameter_named(store: &Store, p: Obj) -> Parameter {
    Parameter {
        name: parameter_name(store, p),
        kind: kind_of(store, p).map_or("", Kind::noun),
        constraint: constraint_of(store, p).map(|c| name_of(store, c)),
        template: template_of(store, p).map(|t| name_of(store, t)).unwrap_or_default(),
        ..Parameter::default()
    }
}

fn in_binding(store: &Store, p: Obj, (_, bound, actual): (Obj, Option<Obj>, Option<Obj>)) -> Parameter {
    let name = |o: Option<Obj>| o.map(|o| name_of(store, o)).unwrap_or_default();
    Parameter { bound: name(bound), argument: name(actual), ..parameter_named(store, p) }
}

pub fn removals_problem(store: &Store, params: &[Obj], goes: impl Fn(Obj) -> bool) -> Option<CommandError> {
    for p in params {
        if let Some(why) = removal_problem(store, *p, &goes) {
            return Some(why);
        }
    }
    let mut templates: Vec<Obj> = params.iter().filter_map(|p| template_of(store, *p)).collect();
    templates.sort();
    templates.dedup();
    for t in templates {
        let all = parameters(store, t);
        if all.iter().all(|p| params.contains(p))
            && let Some(last) = all.last()
            && let Some(why) = signature_problem(store, t, *last, &goes)
        {
            return Some(why);
        }
    }
    None
}

fn signature_problem(store: &Store, t: Obj, p: Obj, goes: &impl Fn(Obj) -> bool) -> Option<CommandError> {
    let bindings: Vec<Obj> = bindings_to(store, t).into_iter().filter(|b| !goes(*b)).collect();
    let first = *bindings.first()?;
    let bound = bound_element(store, first).map(|b| name_of(store, b)).unwrap_or_else(|| uuid_of(store, first).unwrap_or_default());
    let named = Parameter { bound: bound.clone(), ..parameter_named(store, p) };
    let others = match bindings.len().saturating_sub(1) {
        0 => String::new(),
        1 => " and 1 other binding".to_string(),
        n => format!(" and {n} other bindings"),
    };
    let said = format!(
        "{bound} binds {}{others}, and {} is its last template parameter: its signature, which the binding names, would go with it; remove that binding first, then remove {}",
        name_of(store, t),
        parameter_name(store, p),
        parameter_name(store, p)
    );
    Some(refuse("ids", said).because(Reason::LastParameter(Box::new(named))))
}

pub fn last_parameter_problem(store: &Store, p: Obj) -> Option<CommandError> {
    let t = template_of(store, p)?;
    (parameters(store, t).as_slice() == [p]).then(|| signature_problem(store, t, p, &|_| false)).flatten()
}

fn specializes_after(store: &Store, from: Obj, to: Obj, gone_classes: &BTreeSet<Obj>, gone_generalizations: &BTreeSet<Obj>) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack = vec![from];
    while let Some(c) = stack.pop() {
        if gone_classes.contains(&c) {
            continue;
        }
        if c == to {
            return true;
        }
        if seen.insert(c) {
            for g in list(store, c, classifier::GENERALIZATION).into_iter().filter(|g| !gone_generalizations.contains(g)) {
                stack.extend(one(store, g, crate::generalization::GENERAL));
            }
        }
    }
    false
}

pub fn constraint_problem(
    store: &Store,
    gone_classes: &BTreeSet<Obj>,
    gone_generalizations: &BTreeSet<Obj>,
    gone: &[Obj],
) -> Option<(String, Reason)> {
    if gone_classes.is_empty() && gone_generalizations.is_empty() {
        return None;
    }
    let breaks = |x: Obj, c: Obj| {
        !gone_classes.contains(&x)
            && crate::relations::specializes(store, x, c)
            && !specializes_after(store, x, c, gone_classes, gone_generalizations)
    };
    for p in store.alive().filter(|o| store.class_of(*o).ok() == Some(CLASSIFIER_TEMPLATE_PARAMETER)) {
        if gone.contains(&p) {
            continue;
        }
        let Some(t) = template_of(store, p).filter(|t| !gone_classes.contains(t)) else { continue };
        let Some(c) = constraint_of(store, p).filter(|c| !gone_classes.contains(c)) else { continue };
        let (name, template, constraint) = (parameter_name(store, p), name_of(store, t), name_of(store, c));
        if let Some(d) = default_of(store, p).filter(|d| breaks(*d, c)) {
            let default = name_of(store, d);
            let said = format!(
                "{default}, the default of {template}'s template parameter {name}, would no longer specialize {constraint}, the parameter's constraint; change that default or constraint first"
            );
            return Some((said, Reason::DefaultWouldNotFit(Box::new(Parameter { argument: default, ..parameter_named(store, p) }))));
        }
        for (b, bound, actual) in users(store, p) {
            if gone.contains(&b) || bound.is_none_or(|o| gone_classes.contains(&o)) {
                continue;
            }
            if let Some(a) = actual.filter(|a| breaks(*a, c)) {
                let said = format!(
                    "{}, and {} would no longer specialize {constraint}, {name}'s constraint; change or remove that binding first",
                    use_text(store, p, (b, bound, actual)),
                    name_of(store, a)
                );
                return Some((said, Reason::WouldNotFit(Box::new(in_binding(store, p, (b, bound, actual))))));
            }
        }
    }
    None
}

pub fn fits(store: &Store, arg: Obj, kind: Kind, constraint: Option<Obj>) -> bool {
    let (Some(meta), Ok(class)) = (kind.metaclass(), store.class_of(arg)) else { return false };
    store.universe().conforms(class, TypeRef::Class(meta)) && constraint.is_none_or(|c| crate::relations::specializes(store, arg, c))
}

fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::Class => "a class",
        Kind::Interface => "an interface",
        Kind::DataType => "a data type",
        Kind::Enumeration => "an enumeration",
        Kind::PrimitiveType => "a primitive type",
        Kind::Value => "a value",
        Kind::Operation => "an operation",
    }
}

fn kind_param(p: &Params, key: &str) -> Result<Kind, CommandError> {
    let typed = text(p, key);
    let kind = Kind::from_key(typed)
        .ok_or_else(|| refuse_unseen(key, format!("{:?} is no parameter kind; one of {}", short(typed), Kind::ALL.map(Kind::key).join(", "))))?;
    if !kind.supported() {
        return Err(refuse(
            key,
            format!(
                "{} template parameters are not supported yet and are never turned into another kind; the kinds supported are class, interface, data-type, enumeration and primitive-type",
                kind.keyword()
            ),
        )
        .because(Reason::KindNotSupported { kind: kind.noun() }));
    }
    Ok(kind)
}

fn classifier_param(store: &mut Store, key: &str, value: &str) -> Result<Option<Obj>, CommandError> {
    let Some(c) = crate::members::resolve_type(store, key, value, None)? else { return Ok(None) };
    if !store.class_of(c).is_ok_and(crate::is_classifier) {
        return Err(refuse_unseen(key, format!("{} is not a class, an interface, a data type, an enumeration or a primitive type", short(value))));
    }
    if crate::constraints::in_model(store, c) { Ok(Some(c)) } else { Err(refuse_unseen(key, format!("{} is not in this model", short(value)))) }
}

fn check_constraint(store: &Store, name: &str, kind: Kind, constraint: Option<Obj>) -> Result<(), CommandError> {
    let Some(c) = constraint else { return Ok(()) };
    let Some(meta) = kind.metaclass() else { return Ok(()) };
    if !store.class_of(c).is_ok_and(|k| store.universe().conforms(k, TypeRef::Class(meta))) {
        return Err(refuse(
            "constraint",
            format!(
                "{} is {}, and an argument of {} parameter is {}: it could neither be it nor specialize it; constrain it to {} instead",
                name_of(store, c),
                crate::commands::a_what(store, c),
                kind_words(kind),
                kind_words(kind),
                kind_words(kind)
            ),
        )
        .because(Reason::Misfit(Box::new(Parameter { name: name.to_string(), kind: kind.noun(), ..Parameter::default() }))));
    }
    Ok(())
}

fn check_default(store: &Store, name: &str, kind: Kind, constraint: Option<Obj>, default: Option<Obj>) -> Result<(), CommandError> {
    let Some(d) = default else { return Ok(()) };
    let Some(meta) = kind.metaclass() else { return Ok(()) };
    let misfit = || Reason::DefaultMisfit(Box::new(Parameter { name: name.to_string(), argument: name_of(store, d), ..Parameter::default() }));
    if !store.class_of(d).is_ok_and(|k| store.universe().conforms(k, TypeRef::Class(meta))) {
        return Err(refuse(
            "default",
            format!(
                "{} is {}, and a default of {} parameter is {}",
                name_of(store, d),
                crate::commands::a_what(store, d),
                kind_words(kind),
                kind_words(kind)
            ),
        )
        .because(misfit()));
    }
    if let Some(c) = constraint
        && !crate::relations::specializes(store, d, c)
    {
        return Err(refuse(
            "default",
            format!(
                "{} neither is {} nor specializes it, and the parameter is constrained to {}",
                name_of(store, d),
                name_of(store, c),
                name_of(store, c)
            ),
        )
        .because(misfit()));
    }
    Ok(())
}

fn check_name(store: &Store, template: Obj, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    if let Some(problem) = archforge_core::skills::name_problem(name, crate::commands::MAX_NAME) {
        return Err(refuse("name", format!("the name {problem}")).because(problem.reason));
    }
    if let Some(other) = name_clash(store, template, name, except) {
        let existing = parameter_name(store, other);
        return Err(refuse(
            "name",
            format!(
                "{} has a template parameter named {existing} already, {}, and {:?} matches it whatever the case; choose a name none of its other parameters has",
                name_of(store, template),
                uuid_of(store, other)?,
                short(name)
            ),
        )
        .because(Reason::NameTaken { kind: "template parameter", name: existing }));
    }
    Ok(())
}

fn template_param(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let c = crate::commands::classifier_of(store, p, key)?;
    let class = store.class_of(c).map_err(fail)?;
    if !can_be_template(class) {
        return Err(refuse_unseen(
            key,
            format!("{} is {} and is no template; a class, an interface or a data type is", text(p, key), crate::commands::a_what(store, c)),
        ));
    }
    Ok(c)
}

fn parameter_param(store: &Store, p: &Params, key: &str) -> Result<(Obj, Obj), CommandError> {
    let typed = text(p, key);
    let obj = archforge_mof::Uuid::parse(typed)
        .and_then(|u| store.by_uuid(u))
        .filter(|o| store.is_alive(*o))
        .ok_or_else(|| refuse_unseen(key, format!("there is no template parameter {}", short(typed))))?;
    let param = parameter_of(store, obj).unwrap_or(obj);
    let template =
        template_of(store, param).ok_or_else(|| refuse_unseen(key, format!("{} is no template parameter of a classifier", short(typed))))?;
    Ok((param, template))
}

fn bindings_problem(store: &Store, key: &str, p: Obj, kind: Kind, constraint: Option<Obj>) -> Option<CommandError> {
    let bad = users(store, p).into_iter().find(|(_, _, actual)| actual.is_some_and(|a| !fits(store, a, kind, constraint)))?;
    let why = match constraint {
        Some(c) => format!("as {} constrained to {} it would not fit", kind_words(kind), name_of(store, c)),
        None => format!("it is not {}", kind_words(kind)),
    };
    let said = format!("{}, and {why}; change or remove that binding first", use_text(store, p, bad));
    Some(refuse(key, said).because(Reason::WouldNotFit(Box::new(in_binding(store, p, bad)))))
}

fn change_kind(store: &mut Store, p: Obj, old: Obj, kind: Kind, name: &str) -> Result<Obj, CommandError> {
    let meta = kind.metaclass().ok_or_else(|| refuse_unseen("kind", format!("{} parameters are not supported yet", kind.keyword())))?;
    let new = store.create(meta).map_err(fail)?;
    set_name(store, new, name)?;
    let referrers: Vec<(Obj, PropId)> = store.referrers(old).into_iter().filter(|(src, _)| *src != p && !store.contains(old, *src)).collect();
    store.set(p, template_parameter::OWNED_PARAMETERED_ELEMENT, Value::Ref(new)).map_err(fail)?;
    store.set(p, classifier_template_parameter::PARAMETERED_ELEMENT, Value::Ref(new)).map_err(fail)?;
    for (src, prop) in referrers {
        let many = store.universe().prop(prop).is_some_and(|q| q.is_many());
        if many {
            let values = store.list(src, prop).map_err(fail)?;
            if let Some(i) = values.iter().position(|v| v.as_ref() == Some(old)) {
                let i = u32::try_from(i).map_err(|_| refuse_unseen("kind", "a list too long to change"))?;
                store.remove_at(src, prop, i).map_err(fail)?;
                store.insert(src, prop, i, Value::Ref(new)).map_err(fail)?;
            }
        } else if store.get(src, prop).ok().and_then(|v| v.as_ref()) == Some(old) {
            store.set(src, prop, Value::Ref(new)).map_err(fail)?;
        }
    }
    if store.is_alive(old) {
        store.destroy(old).map_err(fail)?;
    }
    Ok(new)
}

fn set_constraint_and_default(store: &mut Store, p: Obj, constraint: Option<Obj>, default: Option<Obj>) -> Result<(), CommandError> {
    for old in list(store, p, classifier_template_parameter::CONSTRAINING_CLASSIFIER) {
        store.remove_value(p, classifier_template_parameter::CONSTRAINING_CLASSIFIER, &Value::Ref(old)).map_err(fail)?;
    }
    if let Some(c) = constraint {
        store.push(p, classifier_template_parameter::CONSTRAINING_CLASSIFIER, Value::Ref(c)).map_err(fail)?;
    }
    store.set(p, template_parameter::DEFAULT, default.map_or(Value::Null, Value::Ref)).map_err(fail)?;
    Ok(())
}

fn parameter_add(ctx: &mut C<'_>, p: &Params) -> R {
    let template = template_param(ctx.doc, p, "classifier")?;
    let count = parameters(ctx.doc, template).len();
    if count >= MAX_PARAMETERS {
        return Err(refuse(
            "classifier",
            format!(
                "{} has {count} template parameters already, and a template has at most {MAX_PARAMETERS}; remove one before adding another",
                name_of(ctx.doc, template)
            ),
        )
        .because(Reason::TooMany { kind: "template parameter", max: MAX_PARAMETERS }));
    }
    let name = text(p, "name").to_string();
    check_name(ctx.doc, template, &name, None)?;
    let kind = kind_param(p, "kind")?;
    let at = match p.integer("at").unwrap_or(-1) {
        -1 => count,
        at => usize::try_from(at).ok().filter(|k| *k <= count).ok_or_else(|| {
            refuse_unseen("at", format!("{at} is past the end of {count} parameters; a place from 0 to {count}, or -1 for the end"))
        })?,
    };
    let at = u32::try_from(at).map_err(|_| refuse_unseen("at", format!("{at} is too far; a place from 0 to {count}, or -1 for the end")))?;
    let constraint = classifier_param(ctx.doc, "constraint", text(p, "constraint"))?;
    check_constraint(ctx.doc, &name, kind, constraint)?;
    let default = classifier_param(ctx.doc, "default", text(p, "default"))?;
    check_default(ctx.doc, &name, kind, constraint, default)?;
    if let Some(refused) = crate::bindings::needs_argument_problem(ctx.doc, template, &name, default.is_some(), None) {
        return Err(refused);
    }
    let meta = kind.metaclass().ok_or_else(|| refuse_unseen("kind", "not supported yet"))?;
    let sig = match signature(ctx.doc, template) {
        Some(s) => s,
        None => {
            let s = ctx.doc.create(REDEFINABLE_TEMPLATE_SIGNATURE).map_err(fail)?;
            ctx.doc.set(template, classifier::OWNED_TEMPLATE_SIGNATURE, Value::Ref(s)).map_err(fail)?;
            s
        }
    };
    let param = ctx.doc.create(CLASSIFIER_TEMPLATE_PARAMETER).map_err(fail)?;
    ctx.doc.set(param, classifier_template_parameter::ALLOW_SUBSTITUTABLE, Value::Bool(false)).map_err(fail)?;
    let element = ctx.doc.create(meta).map_err(fail)?;
    set_name(ctx.doc, element, &name)?;
    ctx.doc.set(param, template_parameter::OWNED_PARAMETERED_ELEMENT, Value::Ref(element)).map_err(fail)?;
    ctx.doc.set(param, classifier_template_parameter::PARAMETERED_ELEMENT, Value::Ref(element)).map_err(fail)?;
    set_constraint_and_default(ctx.doc, param, constraint, default)?;
    ctx.doc.insert(sig, template_signature::OWNED_PARAMETER, at, Value::Ref(param)).map_err(fail)?;
    keep_order(ctx.doc, sig)?;
    Ok(json!({ "id": uuid_of(ctx.doc, param)?, "element": uuid_of(ctx.doc, element)?, "classifier": uuid_of(ctx.doc, template)? }))
}

fn keep_order(store: &mut Store, sig: Obj) -> Result<(), CommandError> {
    let owned = store.list(sig, template_signature::OWNED_PARAMETER).map_err(fail)?;
    for (to, v) in owned.iter().enumerate() {
        let now = store.list(sig, template_signature::PARAMETER).map_err(fail)?;
        let Some(from) = now.iter().position(|x| x == v) else { continue };
        if from != to {
            let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else { continue };
            store.move_item(sig, template_signature::PARAMETER, from, to).map_err(fail)?;
        }
    }
    Ok(())
}

fn parameter_set(ctx: &mut C<'_>, p: &Params) -> R {
    let (param, template) = parameter_param(ctx.doc, p, "parameter")?;
    let element = element_of(ctx.doc, param).ok_or_else(|| refuse_unseen("parameter", "the parameter stands for no classifier"))?;
    let name = match p.str("name") {
        Some(n) => n.to_string(),
        None => parameter_name(ctx.doc, param),
    };
    check_name(ctx.doc, template, &name, Some(param))?;
    let was = kind_of(ctx.doc, param).ok_or_else(|| refuse_unseen("parameter", "the parameter's classifier is of no kind a parameter has"))?;
    let kind = match p.str("kind") {
        Some(_) => kind_param(p, "kind")?,
        None => was,
    };
    let constraint = match p.str("constraint") {
        Some(c) => classifier_param(ctx.doc, "constraint", c)?,
        None => constraint_of(ctx.doc, param),
    };
    check_constraint(ctx.doc, &name, kind, constraint)?;
    let default = match p.str("default") {
        Some(d) => classifier_param(ctx.doc, "default", d)?,
        None => default_of(ctx.doc, param),
    };
    check_default(ctx.doc, &name, kind, constraint, default)?;
    if default_of(ctx.doc, param).is_some()
        && let Some(refused) = crate::bindings::needs_argument_problem(ctx.doc, template, &name, default.is_some(), Some(param))
    {
        return Err(refused);
    }
    if (kind != was || constraint != constraint_of(ctx.doc, param))
        && let Some(refused) = bindings_problem(ctx.doc, if kind != was { "kind" } else { "constraint" }, param, kind, constraint)
    {
        return Err(refused);
    }
    let element = if kind != was { change_kind(ctx.doc, param, element, kind, &name)? } else { element };
    set_name(ctx.doc, element, &name)?;
    set_constraint_and_default(ctx.doc, param, constraint, default)?;
    Ok(json!({ "id": uuid_of(ctx.doc, param)?, "element": uuid_of(ctx.doc, element)? }))
}

fn parameter_move(ctx: &mut C<'_>, p: &Params) -> R {
    let (param, template) = parameter_param(ctx.doc, p, "parameter")?;
    let sig = signature(ctx.doc, template).ok_or_else(|| refuse_unseen("parameter", "its template has no signature"))?;
    let all = ctx.doc.list(sig, template_signature::OWNED_PARAMETER).map_err(fail)?;
    let last = all.len().saturating_sub(1);
    let from =
        all.iter().position(|x| x.as_ref() == Some(param)).ok_or_else(|| refuse_unseen("parameter", "it is not among its template's parameters"))?;
    let to = match p.integer("at").unwrap_or(-1) {
        -1 => last,
        at => usize::try_from(at)
            .ok()
            .filter(|k| *k <= last)
            .ok_or_else(|| refuse_unseen("at", format!("{at} is past the last parameter; a place from 0 to {last}, or -1 for the last")))?,
    };
    let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else {
        return Err(refuse_unseen("at", format!("a place from 0 to {last}, or -1 for the last")));
    };
    ctx.doc.move_item(sig, template_signature::OWNED_PARAMETER, from, to).map_err(fail)?;
    keep_order(ctx.doc, sig)?;
    Ok(json!({ "id": uuid_of(ctx.doc, param)? }))
}

pub fn parameter_json(store: &Store, p: Obj) -> Json {
    let named = |o: Option<Obj>| o.map_or(Json::Null, |o| json!({ "id": uuid_of(store, o).unwrap_or_default(), "name": name_of(store, o) }));
    json!({
        "id": uuid_of(store, p).unwrap_or_default(),
        "name": parameter_name(store, p),
        "kind": kind_of(store, p).map(Kind::key),
        "element": element_of(store, p).and_then(|e| uuid_of(store, e).ok()),
        "constraint": named(constraint_of(store, p)),
        "default": named(default_of(store, p)),
        "bound_by": users(store, p).into_iter().map(|(b, bound, actual)| json!({
            "binding": uuid_of(store, b).unwrap_or_default(),
            "bound": named(bound),
            "actual": named(actual),
        })).collect::<Vec<_>>(),
    })
}

pub fn parameters_json(store: &Store, c: Obj) -> Json {
    Json::Array(parameters(store, c).into_iter().map(|p| parameter_json(store, p)).collect())
}

fn parameter_list(ctx: &mut C<'_>, p: &Params) -> R {
    let c = crate::commands::classifier_of(ctx.doc, p, "classifier")?;
    Ok(json!({ "template": is_template(ctx.doc, c), "parameters": parameters_json(ctx.doc, c) }))
}

pub(crate) fn remove(store: &mut Store, params: &[Obj]) -> Result<usize, CommandError> {
    if let Some(refused) = removals_problem(store, params, |_| false) {
        return Err(refused);
    }
    let mut gone = 0;
    for p in params {
        if !store.is_alive(*p) {
            continue;
        }
        let template = template_of(store, *p);
        gone += store.destroy(*p).map_err(fail)?;
        if let Some(t) = template
            && parameters(store, t).is_empty()
            && let Some(sig) = signature(store, t)
        {
            gone += store.destroy(sig).map_err(fail)?;
        }
    }
    Ok(gone)
}

fn has_templates(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    has_classifier(f, can_be_template, NO_TEMPLATES)
}

pub const NO_PARAMETERS: &str = "There is no template parameter yet.";

fn has_parameters(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).ok() == Some(CLASSIFIER_TEMPLATE_PARAMETER)) { Ok(()) } else { Err(NO_PARAMETERS) }
}

macro_rules! kind_line {
    () => {
        "class|interface|data-type|enumeration|primitive-type|value|operation; what an argument is: a class, an interface, a data type, an enumeration or a primitive type; value and operation are UML's other kinds, refused as not supported yet, never turned into another kind"
    };
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.template-parameter.add",
            "Add template parameter",
            &["Class", "Interface", "Data type"],
            None,
            concat!(
                "classifier: string; the class's, interface's or data type's id; it becomes a template with its first parameter\n",
                "name: string; the parameter's name, free among the template's parameters whatever the case; a template has at most 32\n",
                "kind: string = \"class\", ",
                kind_line!(),
                "\nconstraint: string = \"\"; a classifier's id, or a built-in type's name, of the parameter's kind: every argument is it or specializes it; nothing for none\n",
                "default: string = \"\"; a classifier's id, or a built-in type's name, of the parameter's kind and fitting its constraint: the argument a binding that leaves the parameter out uses; nothing for none\n",
                "at: integer = -1, -1..1000000; where among the template's parameters, from 0 to their count, -1 for the end"
            ),
            has_templates,
            parameter_add
        ),
        cmd!(
            "uml.template-parameter.set",
            "Set template parameter",
            &["Class", "Interface", "Data type"],
            None,
            concat!(
                "parameter: string; the template parameter's id (its classifier's id names it too); every other field left out keeps what it has\n",
                "name: string?; its name, free among the template's other parameters whatever the case; renaming keeps every binding and member typed by it; left out, kept\n",
                "kind: string?, ",
                kind_line!(),
                "; a binding's argument that would not fit the new kind refuses it; left out, kept\n",
                "constraint: string?; a classifier's id, or a built-in type's name, of the parameter's kind; \"\" for none; a binding's argument that would not fit refuses it; left out, kept\n",
                "default: string?; a classifier's id, or a built-in type's name, of the parameter's kind and fitting its constraint; \"\" for none; left out, kept"
            ),
            has_parameters,
            parameter_set
        ),
        cmd!(
            "uml.template-parameter.move",
            "Move template parameter",
            &["Class", "Interface", "Data type"],
            None,
            "parameter: string; the template parameter's id\nat: integer = -1, -1..1000000; its new place among its template's parameters, from 0 to their count less one, -1 for the last; bindings follow the parameter, not its place",
            has_parameters,
            parameter_move
        ),
        cmd!(
            query "uml.template-parameter.list",
            "List template parameters",
            &["Class", "Interface", "Data type"],
            None,
            "classifier: string; the classifier's id",
            always,
            parameter_list
        ),
    ]
}
