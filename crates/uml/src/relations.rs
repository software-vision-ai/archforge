use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, End, Facts, Params, Reason, expected_revision, expected_revision_if_given};
use archforge_mof::{Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{
    a_what, classifier_of, element_of, fail, id_of, name_of, packaged_visibility, refuse, refuse_for, refuse_unseen, set_name,
    set_packaged_visibility, text, uuid_of, what, with_article,
};
use crate::inclusions;
use crate::matches::{Kind, Reuse, existing_matches};
use crate::package_relationships::Checks;
use crate::participations;
use crate::{
    ACTOR, ASSOCIATION, ASSOCIATION_CLASS, CLASS, DATA_TYPE, DEPENDENCY, ENUMERATION, GENERALIZATION, INCLUDE, INTERFACE, INTERFACE_REALIZATION,
    PACKAGE, PRIMITIVE_TYPE, PROPERTY, VisibilityKind, association, behaviored_classifier, classifier, dependency, extend, generalization, include,
    interface_realization, package, property, substitution, typed_element, use_case,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const ASSOCIATION_KINDS: [&str; 4] = ["association", "directed", "aggregation", "composition"];
const AGGREGATIONS: [&str; 3] = ["none", "shared", "composite"];

fn list(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn one(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

pub fn generals(store: &Store, c: Obj) -> Vec<Obj> {
    list(store, c, classifier::GENERALIZATION).into_iter().filter_map(|g| one(store, g, generalization::GENERAL)).collect()
}

pub fn specializes(store: &Store, from: Obj, to: Obj) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    let mut stack = vec![from];
    while let Some(c) = stack.pop() {
        if c == to {
            return true;
        }
        if seen.insert(c) {
            stack.extend(generals(store, c));
        }
    }
    false
}

pub(crate) fn contracts(store: &Store, c: Obj) -> Vec<Obj> {
    list(store, c, behaviored_classifier::INTERFACE_REALIZATION).into_iter().filter_map(|r| one(store, r, interface_realization::CONTRACT)).collect()
}

pub(crate) fn substituted(store: &Store, c: Obj) -> Vec<Obj> {
    list(store, c, classifier::SUBSTITUTION).into_iter().filter_map(|s| one(store, s, substitution::CONTRACT)).collect()
}

pub fn is_final(store: &Store, c: Obj) -> bool {
    store.get(c, classifier::IS_FINAL_SPECIALIZATION).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

pub fn is_leaf<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store.get(o, crate::redefinable_element::IS_LEAF).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

pub fn redefiners(store: &Store, o: Obj) -> Vec<Obj> {
    let by = [property::REDEFINED_PROPERTY, crate::operation::REDEFINED_OPERATION, classifier::REDEFINED_CLASSIFIER];
    let mut out: Vec<Obj> =
        store.referrers(o).into_iter().filter(|(r, prop)| by.contains(prop) && *r != o && store.is_alive(*r)).map(|(r, _)| r).collect();
    out.sort();
    out.dedup();
    out
}

pub fn redefiner_name(store: &Store, o: Obj) -> String {
    let own = name_of(store, o);
    if store.class_of(o).is_ok_and(crate::is_classifier) {
        return own;
    }
    let owner = match store.class_of(o).ok() {
        Some(k) if k == PROPERTY => crate::modifiers::context_of(store, o).first().copied(),
        _ => store.container(o).ok().flatten().map(|(c, _)| c),
    };
    let own = if store.class_of(o).ok() == Some(crate::OPERATION) { format!("{own}()") } else { own };
    match owner {
        Some(c) => format!("{}::{own}", name_of(store, c)),
        None => own,
    }
}

pub fn leaf_problem(store: &Store, o: Obj) -> Option<CommandError> {
    let id = uuid_of(store, o).unwrap_or_default();
    if crate::members::is_built_in(store, o) {
        let name = name_of(store, o);
        let said = format!("{id} is the built-in type {name}, which is never made leaf");
        return Some(refuse("leaf", said).because(Reason::BuiltInNotLeaf { name }));
    }
    let by = redefiners(store, o);
    if by.is_empty() {
        return None;
    }
    let names: Box<[String]> = by.iter().map(|r| redefiner_name(store, *r)).collect();
    let listed: Vec<String> = by.iter().zip(&names).map(|(r, name)| format!("{name} ({})", uuid_of(store, *r).unwrap_or_default())).collect();
    let said = format!(
        "{id} is redefined by {}; remove those redefinitions (a property's redefines, with uml.attribute.set or uml.association.set-end) before making it leaf",
        listed.join(", ")
    );
    Some(refuse("leaf", said).because(Reason::Redefined(names)))
}

pub fn specializations(store: &Store, c: Obj) -> Vec<(Obj, Obj)> {
    let mut out: Vec<(Obj, Obj)> = store
        .referrers(c)
        .into_iter()
        .filter(|(g, prop)| *prop == generalization::GENERAL && store.is_alive(*g) && store.class_of(*g).ok() == Some(GENERALIZATION))
        .filter_map(|(g, _)| {
            let specific = store.container(g).ok().flatten().filter(|(_, p)| *p == classifier::GENERALIZATION).map(|(o, _)| o)?;
            store.is_alive(specific).then_some((g, specific))
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

pub fn final_problem(store: &Store, c: Obj) -> Option<String> {
    let id = uuid_of(store, c).unwrap_or_default();
    if crate::members::is_built_in(store, c) {
        return Some(format!(
            "{id} is the built-in type {}, which is never made final; a primitive type of the model's own may specialize it",
            name_of(store, c)
        ));
    }
    let below = specializations(store, c);
    if below.is_empty() {
        return None;
    }
    let names: Vec<String> = below.iter().map(|(_, s)| format!("{} ({})", name_of(store, *s), uuid_of(store, *s).unwrap_or_default())).collect();
    Some(format!("{id} is specialized by {}; remove those generalizations (element.remove) before making it final", names.join(", ")))
}

fn classifier_set(ctx: &mut C<'_>, p: &Params) -> R {
    let visibility = p.str("visibility").map(|_| crate::package_relationships::visibility(p)).transpose()?;
    if visibility.is_some() {
        expected_revision(ctx, p)?;
    } else {
        expected_revision_if_given(ctx, p)?;
    }
    let c = classifier_of(ctx.doc, p, "classifier")?;
    let final_on = p.bool("final");
    let leaf_on = p.bool("leaf");
    if let Some(to) = visibility
        && packaged_visibility(ctx.doc, c) != Some(to)
        && let Some(why) = crate::members::built_in_problem(ctx.doc, c, &format!("made {}", to.literal()))
    {
        return Err(refuse_for("visibility", why));
    }
    if final_on == Some(true)
        && !is_final(ctx.doc, c)
        && let Some(why) = final_problem(ctx.doc, c)
    {
        return Err(refuse_unseen("final", why));
    }
    if leaf_on == Some(true)
        && !is_leaf(ctx.doc, c)
        && let Some(refused) = leaf_problem(ctx.doc, c)
    {
        return Err(refused);
    }
    if let Some(on) = final_on.filter(|on| *on != is_final(ctx.doc, c)) {
        ctx.doc.set(c, classifier::IS_FINAL_SPECIALIZATION, Value::Bool(on)).map_err(fail)?;
    }
    if let Some(on) = leaf_on.filter(|on| *on != is_leaf(ctx.doc, c)) {
        ctx.doc.set(c, crate::redefinable_element::IS_LEAF, Value::Bool(on)).map_err(fail)?;
    }
    if let Some(to) = visibility {
        set_packaged_visibility(ctx.doc, c, to)?;
    }
    let visibility = packaged_visibility(ctx.doc, c).map(VisibilityKind::literal);
    Ok(json!({ "id": uuid_of(ctx.doc, c)?, "final": is_final(ctx.doc, c), "leaf": is_leaf(ctx.doc, c), "visibility": visibility }))
}

fn aggregation(store: &Store, end: Obj) -> usize {
    match store.get(end, property::AGGREGATION) {
        Ok(Value::Enum(i)) => (i as usize).min(AGGREGATIONS.len() - 1),
        _ => 0,
    }
}

fn upper(store: &Store, end: Obj) -> Option<u64> {
    match one(store, end, crate::multiplicity_element::UPPER_VALUE).map(|u| store.get(u, crate::literal_unlimited_natural::VALUE)) {
        Some(Ok(Value::Unlimited(n))) => n,
        _ => Some(1),
    }
}

pub(crate) fn association_at(store: &Store, end: Obj) -> Option<Obj> {
    let owner = || {
        let held = store.container(end).ok().flatten();
        held.filter(|(o, p)| *p == association::OWNED_END && store.class_of(*o).is_ok_and(crate::is_association)).map(|(o, _)| o)
    };
    one(store, end, property::ASSOCIATION).or_else(owner)
}

pub fn relationships_of(store: &Store, c: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    for (src, prop) in store.referrers(c) {
        let r = if prop == typed_element::TYPE && store.class_of(src).ok() == Some(PROPERTY) {
            association_at(store, src)
        } else if [
            generalization::GENERAL,
            dependency::CLIENT,
            dependency::SUPPLIER,
            interface_realization::CONTRACT,
            interface_realization::IMPLEMENTING_CLASSIFIER,
            include::ADDITION,
            extend::EXTENDED_CASE,
        ]
        .contains(&prop)
        {
            Some(src)
        } else {
            None
        };
        out.extend(r.filter(|r| store.is_alive(*r)));
    }
    out.extend(list(store, c, classifier::GENERALIZATION));
    out.extend(list(store, c, behaviored_classifier::INTERFACE_REALIZATION));
    out.extend(list(store, c, use_case::INCLUDE));
    out.extend(list(store, c, use_case::EXTEND));
    out.extend(crate::bindings::bindings_of(store, c));
    out.extend(crate::templates::bindings_to(store, c));
    out.sort();
    out.dedup();
    out
}

fn package_from(store: &Store, from: Obj) -> Result<Obj, CommandError> {
    crate::nesting::home_package(store, from).ok_or_else(|| refuse_unseen("from", format!("the {} is in no package", what(store, from))))
}

fn association_types(store: &Store, p: &Params) -> Result<[Obj; 2], CommandError> {
    let (from, to) = (participations::end_of(store, p, "from")?, participations::end_of(store, p, "to")?);
    if let Some(problem) = participations::join_problem(store, from, to) {
        return Err(problem.refusal(store, "to", from, to));
    }
    if ![from, to].iter().any(|o| participations::takes_part(store, *o)) {
        for (key, end) in [("from", End::Source), ("to", End::Target)] {
            let c = classifier_of(store, p, key)?;
            association_end_refusal(store, key, end, c).map_or(Ok(()), Err)?;
        }
    }
    Ok([from, to])
}

fn check_name(name: &str) -> Result<(), CommandError> {
    if name.is_empty() {
        return Ok(());
    }
    match archforge_core::skills::name_problem(name, crate::commands::MAX_NAME) {
        Some(p) => Err(refuse("name", format!("the name {p}")).because(p.reason)),
        None => Ok(()),
    }
}

fn set_navigable(store: &mut Store, a: Obj, end: Obj, navigable: bool) -> Result<(), CommandError> {
    let listed = list(store, a, association::NAVIGABLE_OWNED_END).contains(&end);
    if navigable && !listed {
        store.push(a, association::NAVIGABLE_OWNED_END, Value::Ref(end)).map_err(fail)?;
    } else if !navigable && listed {
        let at = store.list(a, association::MEMBER_END).map_err(fail)?.iter().position(|v| *v == Value::Ref(end)).unwrap_or(0);
        store.remove_value(a, association::NAVIGABLE_OWNED_END, &Value::Ref(end)).map_err(fail)?;
        if !store.list(a, association::MEMBER_END).map_err(fail)?.contains(&Value::Ref(end)) {
            store.insert(a, association::MEMBER_END, at as u32, Value::Ref(end)).map_err(fail)?;
        }
        if !store.list(a, association::OWNED_END).map_err(fail)?.contains(&Value::Ref(end)) {
            store.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        }
    }
    Ok(())
}

pub fn association_end_problem(store: &Store, c: Obj) -> Option<String> {
    let is = match store.class_of(c).ok() {
        Some(k) if k == ENUMERATION => "an enumeration, a data type,",
        Some(k) if k == DATA_TYPE => "a data type",
        Some(k) if k == PRIMITIVE_TYPE => "a primitive type",
        _ => return None,
    };
    let id = uuid_of(store, c).unwrap_or_default();
    Some(format!("{id} is {is} and joins no association; an association joins classes and interfaces"))
}

pub(crate) fn association_end_refusal(store: &Store, key: &str, end: End, c: Obj) -> Option<CommandError> {
    let why = association_end_problem(store, c)?;
    Some(refuse(key, why).because(Reason::WrongEnd { relationship: "association", end, kind: what(store, c) }))
}

fn association_add(ctx: &mut C<'_>, p: &Params) -> R {
    let mut types = association_types(ctx.doc, p)?;
    let pkg = package_from(ctx.doc, types[0])?;
    let participation = participations::takes_part(ctx.doc, types[0]);
    let kind = match text(p, "kind") {
        "" => "association",
        k if ASSOCIATION_KINDS.contains(&k) => k,
        k => return Err(refuse_unseen("kind", format!("{k:?} is not one of {}", ASSOCIATION_KINDS.join(", ")))),
    };
    if participation && kind != "association" {
        return Err(participations::plain_refusal("kind"));
    }
    if participation && ctx.doc.class_of(types[1]).ok() == Some(ACTOR) {
        types.reverse();
    }
    let name = text(p, "name");
    check_name(name)?;
    let a = ctx.doc.create(ASSOCIATION).map_err(fail)?;
    set_name(ctx.doc, a, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(a)).map_err(fail)?;
    let mut ends = Vec::new();
    for ty in types {
        let end = ctx.doc.create(PROPERTY).map_err(fail)?;
        ctx.doc.set(end, typed_element::TYPE, Value::Ref(ty)).map_err(fail)?;
        ctx.doc.push(a, association::MEMBER_END, Value::Ref(end)).map_err(fail)?;
        if !ctx.doc.list(a, association::OWNED_END).map_err(fail)?.contains(&Value::Ref(end)) {
            ctx.doc.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        }
        ends.push(end);
    }
    set_navigable(ctx.doc, a, ends[0], false)?;
    set_navigable(ctx.doc, a, ends[1], kind == "directed")?;
    let aggregation = match kind {
        "aggregation" => 1,
        "composition" => 2,
        _ => 0,
    };
    ctx.doc.set(ends[1], property::AGGREGATION, Value::Enum(aggregation)).map_err(fail)?;
    ctx.view.selection = vec![a];
    Ok(json!({ "id": uuid_of(ctx.doc, a)?, "ends": [uuid_of(ctx.doc, ends[0])?, uuid_of(ctx.doc, ends[1])?] }))
}

pub fn association_class_end_problem(store: &Store, c: Obj, ac: Option<Obj>) -> Option<String> {
    let id = uuid_of(store, c).unwrap_or_default();
    if Some(c) == ac {
        return Some(format!("{id} is the association class itself; its ends are other classes"));
    }
    match store.class_of(c).ok() {
        Some(k) if k == CLASS || k == ASSOCIATION_CLASS => None,
        _ => Some(format!("{id} is {}; an association class joins only classes (a class or an association class)", a_what(store, c))),
    }
}

fn association_class_end_refusal(store: &Store, key: &str, end: End, c: Obj, ac: Option<Obj>) -> Option<CommandError> {
    let why = association_class_end_problem(store, c, ac)?;
    let kind = what(store, c);
    let reason = if Some(c) == ac {
        Reason::Itself { relationship: "association class", kind }
    } else {
        Reason::WrongEnd { relationship: "association class", end, kind }
    };
    Some(refuse(key, why).because(reason))
}

fn association_class_add(ctx: &mut C<'_>, p: &Params) -> R {
    let from = participations::end_of(ctx.doc, p, "from")?;
    let pkg = package_from(ctx.doc, from)?;
    let to = participations::end_of(ctx.doc, p, "to")?;
    for (key, end, c) in [("from", End::Source, from), ("to", End::Target, to)] {
        if let Some(refused) = association_class_end_refusal(ctx.doc, key, end, c, None) {
            return Err(refused);
        }
    }
    let name = text(p, "name");
    if !name.is_empty() {
        if let Some(why) = crate::members::reserved_problem(ctx.doc, pkg, name) {
            return Err(refuse_for("name", why));
        }
        crate::commands::check_name(ctx.doc, Some(pkg), ASSOCIATION_CLASS, name, None)?;
    }
    let a = ctx.doc.create(ASSOCIATION_CLASS).map_err(fail)?;
    set_name(ctx.doc, a, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(a)).map_err(fail)?;
    let mut ends = Vec::new();
    for ty in [from, to] {
        let end = ctx.doc.create(PROPERTY).map_err(fail)?;
        ctx.doc.set(end, typed_element::TYPE, Value::Ref(ty)).map_err(fail)?;
        ctx.doc.push(a, association::MEMBER_END, Value::Ref(end)).map_err(fail)?;
        if !ctx.doc.list(a, association::OWNED_END).map_err(fail)?.contains(&Value::Ref(end)) {
            ctx.doc.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        }
        ends.push(end);
    }
    for end in &ends {
        set_navigable(ctx.doc, a, *end, false)?;
    }
    ctx.view.selection = vec![a];
    Ok(json!({ "id": uuid_of(ctx.doc, a)?, "ends": [uuid_of(ctx.doc, ends[0])?, uuid_of(ctx.doc, ends[1])?] }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneralizationProblem {
    NotAnInterface,
    ClassOfInterface,
    NotAnEnumeration,
    NoEnumeration,
    NotADataType,
    NoDataType,
    NotAPrimitiveType,
    NoPrimitiveType,
    BuiltIn,
    AssociationClass,
    Itself,
    Final,
    Again,
    Cycle,
}

impl GeneralizationProblem {
    pub fn key(self) -> &'static str {
        match self {
            GeneralizationProblem::ClassOfInterface
            | GeneralizationProblem::NoEnumeration
            | GeneralizationProblem::NoDataType
            | GeneralizationProblem::NoPrimitiveType
            | GeneralizationProblem::BuiltIn => "specific",
            _ => "general",
        }
    }

    pub fn why(self, store: &Store, specific: Obj, general: Obj) -> String {
        let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
        let (s, g) = (id(specific), id(general));
        let (kind, a_kind) = (what(store, specific), a_what(store, specific));
        match self {
            GeneralizationProblem::NotAnInterface => {
                format!("{g} is {}; an interface specializes only an interface", a_what(store, general))
            }
            GeneralizationProblem::ClassOfInterface => {
                format!("{s} is {a_kind}; a class cannot specialize an interface, only a class")
            }
            GeneralizationProblem::AssociationClass => {
                format!("{g} is an association class, which nothing specializes; {s} specializes a class instead")
            }
            GeneralizationProblem::NotAnEnumeration => {
                format!("{g} is {}; an enumeration specializes only an enumeration", a_what(store, general))
            }
            GeneralizationProblem::NoEnumeration => {
                format!("{s} is {a_kind}; only an enumeration specializes an enumeration")
            }
            GeneralizationProblem::NotADataType => {
                format!("{g} is {}; a data type specializes only a data type", a_what(store, general))
            }
            GeneralizationProblem::NoDataType => {
                format!("{s} is {a_kind}; only a data type specializes a data type")
            }
            GeneralizationProblem::NotAPrimitiveType => {
                format!("{g} is {}; a primitive type specializes only a primitive type", a_what(store, general))
            }
            GeneralizationProblem::NoPrimitiveType => {
                format!("{s} is {a_kind}; only a primitive type specializes a primitive type")
            }
            GeneralizationProblem::BuiltIn => {
                format!(
                    "{s} is the built-in type {}, which specializes nothing; a primitive type of the model's own may specialize it",
                    name_of(store, specific)
                )
            }
            GeneralizationProblem::Itself => format!("{s}: {a_kind} cannot specialize itself; it specializes another {kind}"),
            GeneralizationProblem::Final => {
                format!("{g} is final (isFinalSpecialization), so nothing may specialize it; clear final with uml.classifier.set first")
            }
            GeneralizationProblem::Again => format!("{s}: the {kind} specializes that {kind} already, {g}; one generalization joins two"),
            GeneralizationProblem::Cycle => {
                format!("{g}: that {kind} specializes this one already, which would make a cycle; {s} specializes only what is not below it")
            }
        }
    }

    pub fn reason(self, store: &Store, specific: Obj, general: Obj) -> Reason {
        let (s, g) = (what(store, specific), what(store, general));
        match self {
            GeneralizationProblem::NotAnInterface
            | GeneralizationProblem::NotAnEnumeration
            | GeneralizationProblem::NotADataType
            | GeneralizationProblem::NotAPrimitiveType => Reason::SpecializesOnlyItsKind { kind: s },
            GeneralizationProblem::NoEnumeration | GeneralizationProblem::NoDataType | GeneralizationProblem::NoPrimitiveType => {
                Reason::OnlyItsKindSpecializes { kind: g }
            }
            GeneralizationProblem::ClassOfInterface => Reason::CannotSpecialize { kind: s, general: g },
            GeneralizationProblem::BuiltIn => Reason::SpecializesNothing { kind: "built-in type" },
            GeneralizationProblem::AssociationClass => Reason::NothingSpecializes { kind: g },
            GeneralizationProblem::Itself => Reason::Itself { relationship: "generalization", kind: s },
            GeneralizationProblem::Final => Reason::Final { name: name_of(store, general) },
            GeneralizationProblem::Again => Reason::Again { relationship: "generalization" },
            GeneralizationProblem::Cycle => Reason::Cycle { relationship: "generalization" },
        }
    }

    pub fn refusal(self, store: &Store, key: &str, specific: Obj, general: Obj) -> CommandError {
        refuse(key, self.why(store, specific, general)).because(self.reason(store, specific, general))
    }
}

pub fn generalization_problem(store: &Store, specific: Obj, general: Obj, except: Option<Obj>) -> Option<GeneralizationProblem> {
    let is = |o: Obj, k| store.class_of(o).ok() == Some(k);
    match (is(specific, ENUMERATION), is(general, ENUMERATION)) {
        (true, false) => return Some(GeneralizationProblem::NotAnEnumeration),
        (false, true) => return Some(GeneralizationProblem::NoEnumeration),
        _ => {}
    }
    match (is(specific, DATA_TYPE), is(general, DATA_TYPE)) {
        (true, false) => return Some(GeneralizationProblem::NotADataType),
        (false, true) => return Some(GeneralizationProblem::NoDataType),
        _ => {}
    }
    match (is(specific, PRIMITIVE_TYPE), is(general, PRIMITIVE_TYPE)) {
        (true, false) => return Some(GeneralizationProblem::NotAPrimitiveType),
        (false, true) => return Some(GeneralizationProblem::NoPrimitiveType),
        _ => {}
    }
    if crate::members::is_built_in(store, specific) {
        return Some(GeneralizationProblem::BuiltIn);
    }
    match (is(specific, INTERFACE), is(general, INTERFACE)) {
        (true, false) => return Some(GeneralizationProblem::NotAnInterface),
        (false, true) => return Some(GeneralizationProblem::ClassOfInterface),
        _ => {}
    }
    if is(general, ASSOCIATION_CLASS) {
        return Some(GeneralizationProblem::AssociationClass);
    }
    if specific == general {
        return Some(GeneralizationProblem::Itself);
    }
    if is_final(store, general) {
        return Some(GeneralizationProblem::Final);
    }
    if list(store, specific, classifier::GENERALIZATION)
        .into_iter()
        .any(|g| Some(g) != except && one(store, g, generalization::GENERAL) == Some(general))
    {
        return Some(GeneralizationProblem::Again);
    }
    specializes(store, general, specific).then_some(GeneralizationProblem::Cycle)
}

fn generalization_add(ctx: &mut C<'_>, p: &Params) -> R {
    let specific = classifier_of(ctx.doc, p, "specific")?;
    let general = classifier_of(ctx.doc, p, "general")?;
    if let Some(problem) = generalization_problem(ctx.doc, specific, general, None) {
        return Err(problem.refusal(ctx.doc, problem.key(), specific, general));
    }
    let g = ctx.doc.create(GENERALIZATION).map_err(fail)?;
    ctx.doc.set(g, generalization::GENERAL, Value::Ref(general)).map_err(fail)?;
    ctx.doc.push(specific, classifier::GENERALIZATION, Value::Ref(g)).map_err(fail)?;
    ctx.view.selection = vec![g];
    Ok(json!({ "id": uuid_of(ctx.doc, g)? }))
}

fn has_dependency_ends(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    let fits = |o| f.doc.class_of(o).is_ok_and(|c| crate::is_classifier(c) || c == PACKAGE) && crate::constraints::in_model(f.doc, o);
    if f.doc.alive().any(fits) { Ok(()) } else { Err(crate::constraints::NO_CONTEXTS) }
}

fn has_reconnect_ends(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    let fits = |o| f.doc.class_of(o).is_ok_and(|c| crate::is_classifier(c) || (c == PACKAGE && crate::constraints::in_model(f.doc, o)));
    if f.doc.alive().any(fits) { Ok(()) } else { Err(crate::constraints::NO_CONTEXTS) }
}

fn dependency_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    model_end(store, p, key, end, "dependency", |c| crate::is_classifier(c) || c == PACKAGE, "packages and classifiers")
}

pub(crate) fn model_end(
    store: &Store,
    p: &Params,
    key: &str,
    end: End,
    relationship: &'static str,
    fits: fn(archforge_mof::ClassId) -> bool,
    joins: &str,
) -> Result<Obj, CommandError> {
    let o = crate::commands::live_element_of(store, p, key)?;
    if let Some(refused) = crate::profiles::library_refusal(store, key, o) {
        return Err(refused);
    }
    if let Some(parameter) = crate::templates::parameter_of(store, o) {
        let template = crate::templates::template_of(store, parameter).map(|t| name_of(store, t)).unwrap_or_default();
        let why = Reason::WrongEnd { relationship, end, kind: "template parameter" };
        let said = format!("the template parameter {} of {template}", name_of(store, o));
        let message = format!("{} is {said}; {} here joins {joins} only", text(p, key), with_article(relationship));
        return Err(refuse(key, message).because(why));
    }
    if !store.class_of(o).is_ok_and(fits) {
        let why = Reason::WrongEnd { relationship, end, kind: what(store, o) };
        let is = with_article(&crate::contexts::kind_word(store, o));
        let message = format!("{} is {is}; {} here joins {joins} only", text(p, key), with_article(relationship));
        return Err(refuse(key, message).because(why));
    }
    if !crate::constraints::in_model(store, o) {
        return Err(refuse_unseen(
            key,
            format!("{} is outside this project's model; {} here joins elements of one model", text(p, key), with_article(relationship)),
        ));
    }
    Ok(o)
}

pub(crate) fn dependency_owner(store: &Store, client: Obj, key: &str) -> Result<Obj, CommandError> {
    if store.class_of(client).ok() == Some(PACKAGE) {
        return Ok(client);
    }
    crate::nesting::home_package(store, client).ok_or_else(|| refuse_unseen(key, format!("the {} is in no package", what(store, client))))
}

fn rehome(store: &mut Store, d: Obj, owner: Obj) -> Result<(), CommandError> {
    let held = store.container(d).map_err(fail)?;
    if held.is_some_and(|(was, _)| was == owner) {
        return Ok(());
    }
    if let Some((was, by)) = held {
        store.remove_value(was, by, &Value::Ref(d)).map_err(fail)?;
    }
    store.push(owner, package::PACKAGED_ELEMENT, Value::Ref(d)).map_err(fail).map(|_| ())
}

pub(crate) fn follow_client(store: &mut Store, c: Obj) -> Result<(), CommandError> {
    for x in std::iter::once(c).chain(crate::nesting::nested_within(store, c)) {
        let is_client = |(d, prop): &(Obj, archforge_mof::PropId)| *prop == dependency::CLIENT && store.class_of(*d).ok() == Some(DEPENDENCY);
        let held: Vec<Obj> =
            store.referrers(x).into_iter().filter(is_client).map(|(d, _)| d).filter(|d| list(store, *d, dependency::CLIENT).len() == 1).collect();
        if held.is_empty() {
            continue;
        }
        let owner = dependency_owner(store, x, "classifier")?;
        for d in held {
            rehome(store, d, owner)?;
        }
    }
    Ok(())
}

fn dependency_add(ctx: &mut C<'_>, p: &Params) -> R {
    let client = dependency_end(ctx.doc, p, "client", End::Source)?;
    let supplier = dependency_end(ctx.doc, p, "supplier", End::Target)?;
    let owner = dependency_owner(ctx.doc, client, "client")?;
    if client == supplier {
        let why = Reason::DependsOnItself { kind: crate::commands::what(ctx.doc, client) };
        return Err(refuse("supplier", format!("{} cannot depend on itself", a_what(ctx.doc, client))).because(why));
    }
    let name = text(p, "name");
    check_name(name)?;
    let at = match crate::matches::reuse(ctx, Kind::Dependency, p, (client, supplier), ["client", "supplier"])? {
        Reuse::Reused { relationship, outcome, candidate } => {
            return Ok(json!({ "id": uuid_of(ctx.doc, relationship)?, "outcome": outcome, "candidates": [candidate] }));
        }
        Reuse::Choice(candidates) => return Ok(json!({ "id": Json::Null, "outcome": "choiceRequired", "candidates": candidates })),
        Reuse::New(at) => at,
    };
    let d = new_dependency(ctx.doc, owner, (client, supplier), name)?;
    if let Some(at) = at {
        archforge_diagram::commands::draw_line(&*ctx.view, ctx.doc, at, d)?;
    }
    ctx.view.selection = vec![d];
    Ok(json!({ "id": uuid_of(ctx.doc, d)?, "outcome": "created", "candidates": [] }))
}

pub(crate) fn new_dependency(store: &mut Store, owner: Obj, (client, supplier): (Obj, Obj), name: &str) -> Result<Obj, CommandError> {
    let d = store.create(DEPENDENCY).map_err(fail)?;
    set_name(store, d, name)?;
    store.push(owner, package::PACKAGED_ELEMENT, Value::Ref(d)).map_err(fail)?;
    store.push(d, dependency::CLIENT, Value::Ref(client)).map_err(fail)?;
    store.push(d, dependency::SUPPLIER, Value::Ref(supplier)).map_err(fail)?;
    Ok(d)
}

const NAMED_CHOICES: usize = 12;

pub(crate) fn chosen_match(store: &Store, kind: Kind, found: &[Obj], chosen: &str, (from, to): (Obj, Obj)) -> Result<Obj, CommandError> {
    let picked = archforge_mof::Uuid::parse(chosen).and_then(|u| store.by_uuid(u));
    if let Some(d) = picked.filter(|d| found.contains(d)) {
        return Ok(d);
    }
    let ids = found.iter().map(|d| uuid_of(store, *d)).collect::<Result<Vec<String>, CommandError>>()?;
    let more = ids.len().saturating_sub(NAMED_CHOICES);
    let tail = if more > 0 { format!(" and {more} more") } else { String::new() };
    let named = ids.iter().take(NAMED_CHOICES).cloned().collect::<Vec<_>>().join(", ");
    let now = if ids.is_empty() { "none does now".to_string() } else { format!("those that do now: {named}{tail}") };
    let message = format!(
        "{} is no {} from {} to {}; {now}",
        crate::commands::short(chosen),
        kind.word(),
        crate::applications::name_or_id(store, from),
        crate::applications::name_or_id(store, to)
    );
    Err(refuse("existing", message).because(Reason::StaleChoice { candidates: ids.into_iter().map(String::into_boxed_str).collect() }))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealizationProblem {
    NotAClass,
    NotAnInterface,
    Again,
}

impl RealizationProblem {
    pub fn key(self) -> &'static str {
        match self {
            RealizationProblem::NotAClass => "class",
            RealizationProblem::NotAnInterface | RealizationProblem::Again => "interface",
        }
    }

    pub fn why(self) -> &'static str {
        match self {
            RealizationProblem::NotAClass => "only a class implements an interface",
            RealizationProblem::NotAnInterface => "a class realizes only an interface",
            RealizationProblem::Again => "the class realizes that interface already",
        }
    }

    pub fn said(self, store: &Store, implementing: Obj, contract: Obj) -> String {
        let offending = if self == RealizationProblem::NotAClass { implementing } else { contract };
        format!("{} is {}; {}", uuid_of(store, offending).unwrap_or_default(), a_what(store, offending), self.why())
    }

    pub fn refusal(self, store: &Store, key: &str, implementing: Obj, contract: Obj) -> CommandError {
        let reason = match self {
            RealizationProblem::NotAClass => Reason::WrongEnd { relationship: "realization", end: End::Source, kind: what(store, implementing) },
            RealizationProblem::NotAnInterface => Reason::WrongEnd { relationship: "realization", end: End::Target, kind: what(store, contract) },
            RealizationProblem::Again => Reason::Again { relationship: "realization" },
        };
        refuse(key, self.said(store, implementing, contract)).because(reason)
    }
}

pub fn realization_problem(store: &Store, implementing: Obj, contract: Obj, except: Option<Obj>) -> Option<RealizationProblem> {
    if !store.class_of(implementing).is_ok_and(|k| k == CLASS || k == ASSOCIATION_CLASS) {
        return Some(RealizationProblem::NotAClass);
    }
    if store.class_of(contract).ok() != Some(INTERFACE) {
        return Some(RealizationProblem::NotAnInterface);
    }
    let again = list(store, implementing, behaviored_classifier::INTERFACE_REALIZATION)
        .into_iter()
        .any(|r| Some(r) != except && one(store, r, interface_realization::CONTRACT) == Some(contract));
    again.then_some(RealizationProblem::Again)
}

fn mirror_ends(store: &mut Store, r: Obj) -> Result<(), CommandError> {
    let ends = [
        (dependency::CLIENT, one(store, r, interface_realization::IMPLEMENTING_CLASSIFIER)),
        (dependency::SUPPLIER, one(store, r, interface_realization::CONTRACT)),
    ];
    for (prop, want) in ends {
        for old in list(store, r, prop).into_iter().filter(|o| Some(*o) != want) {
            store.remove_value(r, prop, &Value::Ref(old)).map_err(fail)?;
        }
        if let Some(w) = want
            && !list(store, r, prop).contains(&w)
        {
            store.push(r, prop, Value::Ref(w)).map_err(fail)?;
        }
    }
    Ok(())
}

fn realization_add(ctx: &mut C<'_>, p: &Params) -> R {
    let implementing = classifier_of(ctx.doc, p, "class")?;
    let contract = classifier_of(ctx.doc, p, "interface")?;
    if let Some(problem) = realization_problem(ctx.doc, implementing, contract, None) {
        return Err(problem.refusal(ctx.doc, problem.key(), implementing, contract));
    }
    let r = ctx.doc.create(INTERFACE_REALIZATION).map_err(fail)?;
    ctx.doc.set(r, interface_realization::CONTRACT, Value::Ref(contract)).map_err(fail)?;
    ctx.doc.push(implementing, behaviored_classifier::INTERFACE_REALIZATION, Value::Ref(r)).map_err(fail)?;
    mirror_ends(ctx.doc, r)?;
    ctx.view.selection = vec![r];
    Ok(json!({ "id": uuid_of(ctx.doc, r)? }))
}

fn named_relationship(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    if let Ok(ac) = id_of(store, p, key, ASSOCIATION_CLASS, "") {
        return Err(refuse_unseen(
            key,
            format!("{} is an association class; rename it with uml.association-class.rename, as the classifier it is", uuid_of(store, ac)?),
        ));
    }
    let r = id_of(store, p, key, ASSOCIATION, "an association").or_else(|_| id_of(store, p, key, DEPENDENCY, "a dependency"));
    r.map_err(|_| refuse_unseen(key, format!("{} is no association or dependency", crate::commands::short(text(p, key)))))
}

fn relationship_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let r = named_relationship(ctx.doc, p, "relationship")?;
    let name = text(p, "name");
    check_name(name)?;
    set_name(ctx.doc, r, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, r)? }))
}

fn ends_of(store: &Store, a: Obj, key: &str) -> Result<[Obj; 2], CommandError> {
    crate::figures::member_ends(store, a).ok_or_else(|| refuse_unseen(key, "the association has not two ends"))
}

fn own_end(store: &mut Store, a: Obj, end: Obj) -> Result<(), CommandError> {
    if let Some((owner, prop)) = store.container(end).map_err(fail)?
        && owner != a
    {
        store.remove_value(owner, prop, &Value::Ref(end)).map_err(fail)?;
        store.push(a, association::OWNED_END, Value::Ref(end)).map_err(fail)?;
        set_navigable(store, a, end, true)?;
    }
    Ok(())
}

fn association_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    id_of(store, p, key, ASSOCIATION, "")
        .or_else(|_| id_of(store, p, key, ASSOCIATION_CLASS, ""))
        .map_err(|_| refuse_unseen(key, format!("{} is no association or association class", crate::commands::short(text(p, key)))))
}

fn association_set_end(ctx: &mut C<'_>, p: &Params) -> R {
    let a = association_of(ctx.doc, p, "association")?;
    if crate::nary::is_nary(ctx.doc, a) {
        return nary_set_end(ctx, p, a);
    }
    let ends = ends_of(ctx.doc, a, "association")?;
    let i = match p.integer("end") {
        Some(i @ 0..=1) => i as usize,
        _ => return Err(refuse_unseen("end", "the end is 0 or 1")),
    };
    let (end, other) = (ends[i], ends[1 - i]);
    let kept_role = name_of(ctx.doc, end);
    let role = p.str("role").unwrap_or(&kept_role);
    if let Some(problem) = (!role.is_empty()).then(|| archforge_core::skills::name_problem(role, crate::commands::MAX_NAME)).flatten() {
        return Err(refuse("role", format!("the role {problem}")).because(problem.reason));
    }
    let other_role = name_of(ctx.doc, other);
    if !role.is_empty() && archforge_mof::same_name(&other_role, role) {
        let message = format!("the other end's role is {other_role} already");
        return Err(refuse("role", message).because(Reason::NameTaken { kind: "association end", name: other_role }));
    }
    if let Some(attribute) = crate::members::attribute_clash(ctx.doc, a, role) {
        let taken = Reason::NameTaken { kind: "attribute", name: name_of(ctx.doc, attribute) };
        return Err(refuse(
            "role",
            format!(
                "the association class {} has an attribute {} named {}; its ends' roles and its attributes share its names, so the role {role} takes another",
                uuid_of(ctx.doc, a)?,
                uuid_of(ctx.doc, attribute)?,
                name_of(ctx.doc, attribute)
            ),
        )
        .because(taken));
    }
    let kind = match p.str("aggregation") {
        None => aggregation(ctx.doc, end),
        Some(k) => AGGREGATIONS
            .iter()
            .position(|w| *w == k)
            .ok_or_else(|| refuse_unseen("aggregation", format!("{k:?} is not one of {}", AGGREGATIONS.join(", "))))?,
    };
    if participations::of(ctx.doc, a).is_some() {
        if kind != 0 && kind != aggregation(ctx.doc, end) {
            return Err(participations::plain_refusal("aggregation"));
        }
        if p.bool("navigable") == Some(true) && !crate::figures::navigable(ctx.doc, a, end) {
            return Err(participations::plain_refusal("navigable"));
        }
    }
    if kind != 0 && aggregation(ctx.doc, other) != 0 {
        return Err(refuse("aggregation", "the other end aggregates already: only the part's end can").because(Reason::OtherEndAggregates));
    }
    let bounds = match p.str("multiplicity") {
        Some(typed) => crate::members::parse_multiplicity(typed).map_err(|why| crate::members::unread_multiplicity("multiplicity", &why))?,
        None => Some(crate::modifiers::bounds(ctx.doc, end)),
    };
    if kind == 2 && upper(ctx.doc, other).is_none_or(|u| u > 1) {
        let why = "a composition's whole end allows one at most; set the other end's multiplicity to 1 or 0..1 first";
        return Err(refuse("aggregation", why).because(Reason::WholeAllowsMany));
    }
    if aggregation(ctx.doc, other) == 2 && bounds.is_some_and(|(_, u)| u.is_none_or(|u| u > 1)) {
        return Err(refuse("multiplicity", "this end is a composition's whole, which allows one at most").because(Reason::WholeAllowsOne));
    }
    let whole = aggregation(ctx.doc, other) != 0;
    let navigable = p.bool("navigable").unwrap_or(!whole && crate::figures::navigable(ctx.doc, a, end));
    if whole && navigable {
        return Err(refuse("navigable", "the whole's end of an aggregation or composition is not navigable").because(Reason::WholeNavigable));
    }
    let (lower, upper) = bounds.unwrap_or((1, Some(1)));
    let shape = crate::modifiers::Shape {
        itself: Some(end),
        context: one(ctx.doc, other, typed_element::TYPE).into_iter().collect(),
        ty: one(ctx.doc, end, typed_element::TYPE),
        lower,
        upper,
        composite: kind == 2,
        name: role.to_string(),
    };
    let modifiers = crate::modifiers::read(ctx.doc, p, &shape, Some(end))?;
    let role = role.to_string();
    own_end(ctx.doc, a, end)?;
    set_name(ctx.doc, end, &role)?;
    if let Some(typed) = p.str("multiplicity") {
        crate::members::set_multiplicity(ctx.doc, end, typed, "multiplicity")?;
    }
    if let Some(on) = p.bool("static") {
        ctx.doc.set(end, crate::feature::IS_STATIC, Value::Bool(on)).map_err(fail)?;
    }
    crate::modifiers::apply(ctx.doc, end, &modifiers)?;
    set_navigable(ctx.doc, a, end, navigable)?;
    ctx.doc.set(end, property::AGGREGATION, Value::Enum(kind as u32)).map_err(fail)?;
    if kind != 0 {
        own_end(ctx.doc, a, other)?;
        set_navigable(ctx.doc, a, other, false)?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, end)? }))
}

fn nary_set_end(ctx: &mut C<'_>, p: &Params, a: Obj) -> R {
    let ends = crate::nary::ends(ctx.doc, a);
    let last = ends.len().saturating_sub(1);
    let end = p.integer("end").and_then(|i| usize::try_from(i).ok()).and_then(|i| ends.get(i).copied());
    let end = end.ok_or_else(|| refuse_unseen("end", format!("the end is one of 0 to {last}")))?;
    let kept_role = name_of(ctx.doc, end);
    let role = p.str("role").unwrap_or(&kept_role).to_string();
    if let Some(refused) = crate::nary::role_problem(ctx.doc, a, &role, Some(end)) {
        return Err(refused);
    }
    if let Some(k) = p.str("aggregation").filter(|k| *k != "none") {
        if !AGGREGATIONS.contains(&k) {
            return Err(refuse_unseen("aggregation", format!("{k:?} is not one of {}", AGGREGATIONS.join(", "))));
        }
        let why = "an n-ary association's ends are not aggregations: only a binary association has a whole and a part";
        return Err(refuse("aggregation", why).because(Reason::NaryAggregates));
    }
    let bounds = match p.str("multiplicity") {
        Some(typed) => crate::members::parse_multiplicity(typed).map_err(|why| crate::members::unread_multiplicity("multiplicity", &why))?,
        None => Some(crate::modifiers::bounds(ctx.doc, end)),
    };
    let navigable = p.bool("navigable").unwrap_or_else(|| crate::figures::navigable(ctx.doc, a, end));
    let (lower, upper) = bounds.unwrap_or((1, Some(1)));
    let mut context: Vec<Obj> = ends.iter().filter(|e| **e != end).filter_map(|e| one(ctx.doc, *e, typed_element::TYPE)).collect();
    context.sort();
    context.dedup();
    let shape = crate::modifiers::Shape {
        itself: Some(end),
        context,
        ty: one(ctx.doc, end, typed_element::TYPE),
        lower,
        upper,
        composite: false,
        name: role.clone(),
    };
    let modifiers = crate::modifiers::read(ctx.doc, p, &shape, Some(end))?;
    own_end(ctx.doc, a, end)?;
    set_name(ctx.doc, end, &role)?;
    if let Some(typed) = p.str("multiplicity") {
        crate::members::set_multiplicity(ctx.doc, end, typed, "multiplicity")?;
    }
    if let Some(on) = p.bool("static") {
        ctx.doc.set(end, crate::feature::IS_STATIC, Value::Bool(on)).map_err(fail)?;
    }
    crate::modifiers::apply(ctx.doc, end, &modifiers)?;
    set_navigable(ctx.doc, a, end, navigable)?;
    if aggregation(ctx.doc, end) != 0 {
        ctx.doc.set(end, property::AGGREGATION, Value::Enum(0)).map_err(fail)?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, end)? }))
}

pub(crate) fn follow_ends(store: &mut Store, element: Obj) -> Result<(), CommandError> {
    let Some((from, to)) = crate::figures::ends(store, element).or_else(|| crate::links::line_ends(store, element)) else { return Ok(()) };
    let (_, edges, _) = archforge_diagram::views_of(store, element);
    for e in edges {
        let Some((d, _)) = store.container(e).map_err(fail)? else { continue };
        let node_of = |c: Obj| {
            list(store, d, archforge_diagram::diagram::NODE).into_iter().find(|n| one(store, *n, archforge_diagram::node::ELEMENT) == Some(c))
        };
        let (Some(source), Some(target)) = (node_of(from), node_of(to)) else {
            archforge_diagram::destroy_edge_with_links(store, e).map_err(fail)?;
            continue;
        };
        if one(store, e, archforge_diagram::edge::SOURCE) == Some(source) && one(store, e, archforge_diagram::edge::TARGET) == Some(target) {
            continue;
        }
        store.set(e, archforge_diagram::edge::SOURCE, Value::Ref(source)).map_err(fail)?;
        store.set(e, archforge_diagram::edge::TARGET, Value::Ref(target)).map_err(fail)?;
        for w in list(store, e, archforge_diagram::edge::WAYPOINT) {
            store.destroy(w).map_err(fail)?;
        }
    }
    Ok(())
}

fn wrong_end(store: &Store, which: &str, end: Obj, needs: &str) -> String {
    let id = uuid_of(store, end).unwrap_or_default();
    let is = store.class_of(end).map(|c| store.universe().class_name(c)).unwrap_or_else(|_| "nothing".into());
    format!("the realization's existing {which} end {id} is of kind {is}; it must be {needs}")
}

struct Move {
    end: Obj,
    onto: Obj,
    at: End,
    key: &'static str,
}

fn association_move_refusal(store: &Store, p: &Params, a: Obj, ends: [Obj; 2], moves: &[Move]) -> Option<CommandError> {
    let was = ends.map(|e| one(store, e, typed_element::TYPE));
    if !was.into_iter().flatten().chain(moves.iter().map(|m| m.onto)).any(|o| participations::takes_part(store, o)) {
        return moves.iter().find_map(|m| match classifier_of(store, p, m.key) {
            Ok(c) => association_end_refusal(store, m.key, m.at, c),
            Err(refused) => Some(refused),
        });
    }
    let now = |end: Obj| moves.iter().find(|m| m.end == end).map(|m| m.onto).or_else(|| one(store, end, typed_element::TYPE));
    let keeps_kind = |m: &Move| one(store, m.end, typed_element::TYPE).is_some_and(|was| participations::same_kind(store, was, m.onto));
    let [Some(one), Some(other)] = ends.map(now) else { return None };
    let problem = participations::ends_problem(store, a, [(ends[0], one), (ends[1], other)])?;
    let at_fault = |m: &&Move| match problem {
        participations::Problem::KeepsKind(onto) => onto == m.onto,
        _ => !keeps_kind(m),
    };
    let key = moves.iter().find(at_fault).or(moves.first()).map_or("class", |m| m.key);
    Some(problem.refusal(store, key, one, other))
}

fn relationship_reconnect(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision_if_given(ctx, p)?;
    let key = "relationship";
    let id = text(p, key);
    let r = crate::RELATIONSHIPS.into_iter().chain([INCLUDE]).find_map(|k| id_of(ctx.doc, p, key, k, "").ok()).ok_or_else(|| {
        refuse_unseen(
            key,
            format!(
                "{} is no association, generalization, dependency, interface realization, association class, template binding or include",
                crate::commands::short(id)
            ),
        )
    })?;
    let source = match text(p, "end") {
        "source" => true,
        "target" => false,
        e => return Err(refuse_unseen("end", format!("{e:?} is not source or target"))),
    };
    let class = ctx.doc.class_of(r).map_err(fail)?;
    if class == DEPENDENCY {
        expected_revision(ctx, p)?;
    }
    let (at, across) = if source { (End::Source, End::Target) } else { (End::Target, End::Source) };
    let c = if class == DEPENDENCY {
        dependency_end(ctx.doc, p, "class", at)?
    } else if class == INCLUDE {
        inclusions::goal_at(ctx.doc, p, "class", at)?
    } else if crate::is_association(class) {
        participations::end_of(ctx.doc, p, "class")?
    } else {
        classifier_of(ctx.doc, p, "class")?
    };
    let second = match p.str("other") {
        Some(_) if class == ASSOCIATION => Some(participations::end_of(ctx.doc, p, "other")?),
        Some(_) if class == INCLUDE => Some(inclusions::goal_at(ctx.doc, p, "other", across)?),
        Some(_) => return Err(refuse_unseen("other", "only an association or an include moves both ends in one edit")),
        None => None,
    };
    let mut dropped: Vec<Json> = Vec::new();
    if crate::is_association(class) {
        if class == ASSOCIATION_CLASS
            && let Some(refused) = association_class_end_refusal(ctx.doc, "class", at, c, Some(r))
        {
            return Err(refused);
        }
        let ends = ends_of(ctx.doc, r, key)?;
        let (end, other) = if source { (ends[0], ends[1]) } else { (ends[1], ends[0]) };
        let first = Move { end, onto: c, at, key: "class" };
        let moves: Vec<Move> = [first].into_iter().chain(second.map(|onto| Move { end: other, onto, at: across, key: "other" })).collect();
        if class == ASSOCIATION {
            association_move_refusal(ctx.doc, p, r, [end, other], &moves).map_or(Ok(()), Err)?;
        }
        for m in &moves {
            if let Some(refused) = crate::objects::retype_refusal(ctx.doc, m.key, m.end, Some(m.onto)) {
                return Err(refused);
            }
            own_end(ctx.doc, r, m.end)?;
            crate::modifiers::set_type(ctx.doc, m.end, Some(m.onto))?;
        }
        for e in ends {
            for (list, t) in crate::modifiers::drop_stale(ctx.doc, e)? {
                dropped.push(json!({ "end": uuid_of(ctx.doc, e)?, "list": list, "id": uuid_of(ctx.doc, t)?, "name": name_of(ctx.doc, t) }));
            }
        }
    } else if class == GENERALIZATION {
        let (specific, general) =
            crate::figures::ends(ctx.doc, r).ok_or_else(|| refuse_unseen(key, "the generalization joins no two classifiers"))?;
        let (s, g) = if source { (c, general) } else { (specific, c) };
        if (s, g) != (specific, general)
            && let Some(why) = crate::generalization_sets::reconnect_problem(ctx.doc, r)
        {
            return Err(refuse_unseen(key, why));
        }
        if let Some(problem) = generalization_problem(ctx.doc, s, g, Some(r)) {
            return Err(problem.refusal(ctx.doc, "class", s, g));
        }
        if source && s != specific {
            ctx.doc.remove_value(specific, classifier::GENERALIZATION, &Value::Ref(r)).map_err(fail)?;
            ctx.doc.push(s, classifier::GENERALIZATION, Value::Ref(r)).map_err(fail)?;
        }
        ctx.doc.set(r, generalization::GENERAL, Value::Ref(g)).map_err(fail)?;
    } else if class == INTERFACE_REALIZATION {
        let (implementing, contract) =
            crate::figures::ends(ctx.doc, r).ok_or_else(|| refuse_unseen(key, "the interface realization joins no class and interface"))?;
        let (i, c) = if source { (c, contract) } else { (implementing, c) };
        match realization_problem(ctx.doc, i, c, Some(r)) {
            Some(RealizationProblem::NotAClass) if !source => {
                let reason = Reason::WrongEnd { relationship: "realization", end: End::Source, kind: what(ctx.doc, implementing) };
                return Err(refuse(key, wrong_end(ctx.doc, "implementing", implementing, "a Class")).because(reason));
            }
            Some(RealizationProblem::NotAnInterface) if source => {
                let reason = Reason::WrongEnd { relationship: "realization", end: End::Target, kind: what(ctx.doc, contract) };
                return Err(refuse(key, wrong_end(ctx.doc, "contract", contract, "an Interface")).because(reason));
            }
            Some(problem) => return Err(problem.refusal(ctx.doc, "class", i, c)),
            None => {}
        }
        if i != implementing {
            ctx.doc.remove_value(implementing, behaviored_classifier::INTERFACE_REALIZATION, &Value::Ref(r)).map_err(fail)?;
            ctx.doc.push(i, behaviored_classifier::INTERFACE_REALIZATION, Value::Ref(r)).map_err(fail)?;
        }
        ctx.doc.set(r, interface_realization::CONTRACT, Value::Ref(c)).map_err(fail)?;
        mirror_ends(ctx.doc, r)?;
    } else if class == INCLUDE {
        inclusions::reconnect(ctx.doc, r, source, c, second)?;
    } else if class == crate::TEMPLATE_BINDING {
        if crate::figures::ends(ctx.doc, r).map(|(a, b)| if source { a } else { b }) != Some(c) {
            crate::bindings::reconnect(ctx.doc, r, source, c)?;
        }
    } else {
        if list(ctx.doc, r, dependency::CLIENT).len() != 1 || list(ctx.doc, r, dependency::SUPPLIER).len() != 1 {
            return Err(refuse_unseen(key, "the dependency does not join one client to one supplier; remove it and draw it again"));
        }
        let (client, supplier) = crate::figures::ends(ctx.doc, r).ok_or_else(|| refuse_unseen(key, "the dependency joins no two elements"))?;
        let (cl, su) = if source { (c, supplier) } else { (client, c) };
        let (kept, role, end) = if source { (supplier, "supplier", End::Target) } else { (client, "client", End::Source) };
        if !ctx.doc.class_of(kept).is_ok_and(|k| crate::is_classifier(k) || k == PACKAGE) {
            let why = Reason::WrongEnd { relationship: "dependency", end, kind: what(ctx.doc, kept) };
            let message = format!("the dependency's {role} is {}; a dependency here joins packages and classifiers only", a_what(ctx.doc, kept));
            return Err(refuse(key, message).because(why));
        }
        let outside = |o| format!("{} is outside this project's model, which a dependency stays within", uuid_of(ctx.doc, o).unwrap_or_default());
        if !crate::constraints::in_model(ctx.doc, kept) {
            return Err(refuse_unseen(key, format!("the dependency's {role} {}", outside(kept))));
        }
        if let Some((why, reason)) = crate::templates::parameter_element_why(ctx.doc, kept) {
            return Err(refuse(key, format!("the dependency's {role}: {why}")).because(reason));
        }
        if !crate::constraints::in_model(ctx.doc, c) {
            return Err(refuse_unseen("class", outside(c)));
        }
        if cl == su {
            let why = Reason::DependsOnItself { kind: crate::commands::what(ctx.doc, cl) };
            return Err(refuse("class", format!("{} cannot depend on itself", a_what(ctx.doc, cl))).because(why));
        }
        let (prop, old) = if source { (dependency::CLIENT, client) } else { (dependency::SUPPLIER, supplier) };
        let owner = if source { Some(dependency_owner(ctx.doc, c, "class")?) } else { dependency_owner(ctx.doc, client, key).map(|_| None)? };
        if (cl, su) != (client, supplier)
            && let Some(&other) = existing_matches(ctx.doc, Kind::Dependency, cl, su).first()
        {
            let message = format!(
                "{} depends on {} through the dependency {} already; select that one instead",
                a_what(ctx.doc, cl),
                a_what(ctx.doc, su),
                uuid_of(ctx.doc, other)?
            );
            let existing = crate::applications::name_or_id(ctx.doc, other).into();
            return Err(refuse("class", message).because(Reason::ConnectionExists { relationship: "dependency", existing }));
        }
        if c == old {
            ctx.view.selection = vec![r];
            return Ok(json!({ "id": uuid_of(ctx.doc, r)?, "dropped": dropped }));
        }
        ctx.doc.remove_value(r, prop, &Value::Ref(old)).map_err(fail)?;
        ctx.doc.push(r, prop, Value::Ref(c)).map_err(fail)?;
        if let Some(owner) = owner {
            rehome(ctx.doc, r, owner)?;
        }
    }
    follow_ends(ctx.doc, r)?;
    ctx.view.selection = vec![r];
    Ok(json!({ "id": uuid_of(ctx.doc, r)?, "dropped": dropped }))
}

pub(crate) fn ends_json(store: &Store, r: Obj) -> Json {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let ends: Vec<Json> = crate::nary::ends(store, r)
        .iter()
        .map(|e| {
            let mut end = json!({
                "id": id(*e),
                "class": one(store, *e, typed_element::TYPE).map_or(Json::Null, |t| json!(id(t))),
                "role": name_of(store, *e),
                "multiplicity": crate::figures::multiplicity(store, *e),
                "navigable": crate::figures::navigable(store, r, *e),
                "aggregation": AGGREGATIONS[aggregation(store, *e)],
                "static": store.get(*e, crate::feature::IS_STATIC).ok().and_then(|v| v.as_bool()).unwrap_or(false),
            });
            crate::modifiers::merge_into(store, *e, &mut end);
            if let Some(fields) = end.as_object_mut() {
                fields.insert("qualifiers".to_string(), crate::qualifiers::qualifiers_json(store, *e));
            }
            end
        })
        .collect();
    Json::Array(ends)
}

fn describe(store: &Store, r: Obj, found: &[crate::findings::Finding], checks: &mut Checks<'_>) -> R {
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    let (from, to) = crate::figures::ends(store, r).map_or((Json::Null, Json::Null), |(a, b)| (json!(id(a)), json!(id(b))));
    let mut out = match store.class_of(r).ok() {
        Some(c) if c == ASSOCIATION && crate::nary::is_nary(store, r) => {
            json!({ "id": id(r), "kind": "n-ary association", "name": name_of(store, r), "ends": ends_json(store, r) })
        }
        Some(c) if c == ASSOCIATION => {
            json!({ "id": id(r), "kind": "association", "name": name_of(store, r), "from": from, "to": to, "ends": ends_json(store, r) })
        }
        Some(c) if c == ASSOCIATION_CLASS => {
            json!({ "id": id(r), "kind": "association_class", "name": name_of(store, r), "from": from, "to": to, "ends": ends_json(store, r) })
        }
        Some(c) if c == GENERALIZATION => {
            let sets: Vec<Json> = crate::generalization_sets::sets_of(store, r)
                .into_iter()
                .map(|s| json!({ "id": id(s), "name": name_of(store, s), "label": crate::generalization_sets::label(store, s) }))
                .collect();
            json!({ "id": id(r), "kind": "generalization", "specific": from, "general": to, "sets": sets })
        }
        Some(c) if c == INTERFACE_REALIZATION => json!({ "id": id(r), "kind": "realization", "implementing": from, "contract": to }),
        Some(c) if c == crate::TEMPLATE_BINDING => crate::bindings::binding_json(store, r),
        Some(c) if c == crate::PACKAGE_IMPORT => json!({
            "id": id(r),
            "kind": "package_import",
            "importing": from,
            "imported": to,
            "visibility": crate::package_relationships::visibility_of(store, r).map_or(Json::Null, |v| json!(v.literal())),
        }),
        Some(c) if c == crate::PACKAGE_MERGE => json!({
            "id": id(r),
            "kind": "package_merge",
            "receiving": from,
            "merged": to,
            "status": crate::package_relationships::merge_status(store, checks, r)?,
        }),
        Some(c) if c == INCLUDE => {
            let (including, included) = inclusions::ends(store, r);
            json!({ "id": id(r), "kind": "include", "name": name_of(store, r), "including": including.map(id), "included": included.map(id) })
        }
        Some(c) if c == crate::EXTEND => {
            let from = store.container(r).map_err(fail)?.map(|(owner, _)| owner);
            json!({ "id": id(r), "kind": "extend", "name": name_of(store, r), "from": from.map(id), "to": one(store, r, extend::EXTENDED_CASE).map(id) })
        }
        _ => json!({ "id": id(r), "kind": "dependency", "name": name_of(store, r), "client": from, "supplier": to }),
    };
    if let Some(fields) = out.as_object_mut() {
        fields.insert("description".to_string(), Json::String(crate::descriptions::description_of(store, r)));
        fields.insert("findings".to_string(), store.uuid(r).map_or(Json::Array(Vec::new()), |u| crate::findings::about(found, u)));
    }
    Ok(out)
}

fn with_relationships(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let o = element_of(store, p, key)?;
    let has_some = |c| crate::is_classifier(c) || c == crate::COMPONENT;
    if participations::takes_part(store, o) || store.class_of(o).is_ok_and(has_some) {
        return participations::end_of(store, p, key);
    }
    let taken = "a class, an interface, an enumeration, a data type, a primitive type, an association class, an actor, a use case or a component";
    Err(refuse_unseen(key, format!("{} is {}, not {taken}", uuid_of(store, o).unwrap_or_default(), a_what(store, o))))
}

fn relationship_list(ctx: &mut C<'_>, p: &Params) -> R {
    let at = ctx.revision();
    let store = &*ctx.doc;
    let listed = match (p.str("class"), p.str("package")) {
        (Some(_), None) => relationships_of(store, with_relationships(store, p, "class")?),
        (None, Some(_)) => crate::package_relationships::relationships_of(store, id_of(store, p, "package", PACKAGE, "a package")?),
        (Some(_), Some(_)) => return Err(refuse_unseen("package", "give a class or a package, not both")),
        (None, None) => return Err(refuse_unseen("class", "give a class or a package whose relationships to list")),
    };
    let found = crate::findings::shared(store, at);
    let mut checks = Checks::new(&mut ctx.view.kept, at, "package");
    Ok(json!({ "relationships": listed.into_iter().map(|r| describe(store, r, &found, &mut checks)).collect::<Result<Vec<_>, _>>()? }))
}

fn has_related(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).is_ok_and(|c| crate::is_classifier(c) || c == PACKAGE)) {
        Ok(())
    } else {
        Err(crate::constraints::NO_CONTEXTS)
    }
}

macro_rules! end_lines {
    () => {
        concat!(
            "association: string; the association's or association class's id\n",
            "end: integer, 0..31; which end, 0 at the class or interface it was drawn from, 1 at the other; of an association with an actor or a use case, 0 at from and 1 at to as uml.relationship.list gives them, the actor first in each one that uml.association.add makes, while one that a file has may start with the use case; an n-ary association's end by its place among its ends from 0; every other field left out keeps what the end has, and clearing is said explicitly\n",
            "role: string?; the end's role name, \"\" for none; never another end's role whatever the case; an association class's end never takes one of its attributes' names; left out, kept\n",
            "multiplicity: string?; 1, 0..1, *, 1..*, 2..5, \"\" for none; left out, kept\n",
            "navigable: bool?; the association navigates to this end; never the whole's end of an aggregation or composition, and never set between an actor and a use case; left out, kept\n",
            "aggregation: string?, none|shared|composite; this end is a part of the other end's class, shared or composed; an n-ary association's ends and one between an actor and a use case take none; left out, kept\n",
            "static: bool?; belongs to the class, not its instances; left out, kept\n",
            kept_modifier_lines!()
        )
    };
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.association.add",
            "Add association",
            &["Association"],
            None,
            concat!(
                "from: string; the id of the class or interface it is drawn from, the whole of an aggregation or composition, or of an actor or a use case, whose package the association goes into; never an enumeration, a data type, a primitive type or a component\n",
                "to: string; the id of the class or interface it is drawn to, the part of an aggregation or composition; never an enumeration, a data type, a primitive type or a component; an actor goes only with a use case and a use case only with an actor, either one as from, each pair once, and the answer's first end is always the actor's; any other pair with one of them is refused, saying whether UML allows it\n",
                "kind: string = \"association\", association|directed|aggregation|composition; directed navigates only to the second class; an actor and a use case take only association\n",
                "name: string = \"\"; the association's name, or nothing"
            ),
            crate::members::has_classes,
            association_add
        ),
        cmd!(
            "uml.association.set-end",
            "Set association end",
            &["Association", "Association class"],
            None,
            end_lines!(),
            crate::members::has_classes,
            association_set_end
        ),
        cmd!(
            "uml.association-class.add",
            "Add association class",
            &["Association class"],
            None,
            concat!(
                "from: string; the id of the class it is drawn from, in whose package it goes; a class or an association class, never an interface, an enumeration, a data type, a primitive type, an actor, a use case or a component\n",
                "to: string; the id of the class it is drawn to; a class or an association class, never an interface, an enumeration, a data type, a primitive type, an actor, a use case or a component\n",
                "name: string = \"\"; its name, free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types, association classes and components), or nothing; its ends have no roles or multiplicities and navigate to neither class until set with uml.association.set-end, and its attributes and operations are added as a class's"
            ),
            crate::members::has_classes,
            association_class_add
        ),
        cmd!(
            "uml.generalization.add",
            "Add generalization",
            &["Generalization"],
            None,
            concat!(
                "specific: string; the id of the class, interface, enumeration, data type or primitive type that specializes; never a built-in type\n",
                "general: string; the id of the class, interface, enumeration, data type or primitive type it specializes: an interface specializes only an interface, a class never specializes one, an enumeration specializes only an enumeration and is specialized only by one, and a data type and a primitive type likewise only their own kind; never a final one"
            ),
            crate::members::has_classes,
            generalization_add
        ),
        cmd!(
            "uml.classifier.set",
            "Set classifier",
            &["Class", "Interface", "Enumeration", "Data type", "Primitive type", "Association class"],
            None,
            concat!(
                "classifier: string; the id of the class, interface, enumeration, data type, primitive type or association class; every field left out keeps its value\n",
                "final: bool?; nothing may specialize it (UML's isFinalSpecialization, not the leaf setting): made final only while no generalization specializes it and never for a built-in type; cleared, other classifiers may specialize it again; left out, kept\n",
                "leaf: bool?; nothing may redefine it (UML's isLeaf), written {leaf} after its name: made leaf only while nothing redefines it and never for a built-in type; cleared, it may be redefined again; left out, kept\n",
                "visibility: string?, public|private; whether it is visible outside its owner: public, as every classifier is until set, passes it on to what imports its package; private keeps it to its owner; never changed for a built-in type; left out, kept\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; needed with visibility, refused when left out, null or not the revision the model is at; without visibility checked whenever given, and left out or null not checked"
            ),
            crate::members::has_classes,
            classifier_set
        ),
        cmd!(
            "uml.dependency.add",
            "Add dependency",
            &["Dependency"],
            None,
            concat!(
                "client: string; the id of the package, class, interface, enumeration, data type, primitive type or association class that depends; a package owns the dependency, a classifier's package does otherwise\n",
                "supplier: string; the id of the package, class, interface, enumeration, data type, primitive type or association class it depends on, never the client itself\n",
                "name: string = \"\"; the dependency's name, or nothing; a dependency reused keeps its own\n",
                "existing: string?; the id of the dependency to reuse among the candidates a call gave, one that joins the client to the supplier; refused when it no longer does (removed or reconnected since), naming the ones that do; left out or null, a single dependency that joins them already is reused, several give outcome choiceRequired, with nothing changed, and none adds one\n",
                "diagram: string?; the id of a diagram to show the dependency on as well, between the nodes source and target: a dependency added gets its line there with its name, in the same undo step; one reused that the diagram shows is selected with nothing changed (outcome selected), and one it does not show gets its line there and nothing else (outcome appearanceAdded); with it, each candidate has shown, whether the diagram showed it before the call; left out or null, no line is drawn\n",
                "source: string?; with diagram, the id of the diagram's node that shows the client; refused as diagram.connect refuses it, with nothing changed\n",
                "target: string?; with diagram, the id of the diagram's node that shows the supplier; refused as diagram.connect refuses it, with nothing changed"
            ),
            has_dependency_ends,
            dependency_add
        ),
        cmd!(
            "uml.realization.add",
            "Add interface realization",
            &["Interface realization"],
            None,
            concat!(
                "class: string; the id of the class that implements the interface, its implementing classifier; only a class implements\n",
                "interface: string; the id of the interface it implements, its contract; a class realizes an interface once"
            ),
            crate::members::has_classes,
            realization_add
        ),
        cmd!(
            "uml.relationship.rename",
            "Rename relationship",
            &["Association", "Dependency"],
            None,
            "relationship: string; the association's or dependency's id\nname: string; the new name, or nothing",
            has_dependency_ends,
            relationship_rename
        ),
        cmd!(
            "uml.relationship.reconnect",
            "Reconnect relationship",
            &["Association", "Generalization", "Dependency", "Interface realization", "Association class", "Template binding", "Include"],
            None,
            concat!(
                "relationship: string; the association's, generalization's, dependency's, interface realization's, association class's, template binding's or include's id\n",
                "end: string, source|target; the end to move: the classifier it was drawn from (the specific one, the client, the implementing class, the bound element, the including use case) or to; of an association with an actor or a use case, its from or its to as uml.relationship.list gives them, whichever it was made from: the actor is the source of each one that uml.association.add makes, while one that a file has may start with the use case\n",
                "class: string; the id of the class, interface, enumeration, data type or primitive type the end moves to, of an include the use case; an association's end never moves to an enumeration, a data type or a primitive type, and one between classes never to a component; between an actor and a use case, the actor's end moves only to another actor and the use case's only to another use case, never to a pair associated already; an association that a file has between other kinds keeps the kind at each end, a class and a component being one; refused when it would join two use cases with a subject in common; a generalization in a generalization set keeps its ends, refused naming its sets; a generalization's end keeps its rules: an interface specializes only an interface, a class never one, an enumeration only an enumeration, a data type only a data type, a primitive type only a primitive type, a built-in type nothing, and the general end never moves onto a final classifier; a realization's source is a class and its target an interface, the class realizing it once; an association class's ends move only onto a class or another association class; a template binding's source moves onto another class, interface or data type of the template's kind, keeping its arguments, and its target onto another template only when every parameter of that one has a default (else uml.template-binding.set gives the template with its arguments); a moved association's ends drop what they subset or redefine that the rules no longer allow, listed under dropped in the result; an include's end moves onto another use case only, never so that a use case includes one a second time or itself, directly or through others, judged without the include that moves, and it is always owned by the use case that includes; a dependency's end moves onto a package as well, of the model, never so that it joins one client to one supplier that another dependency of just those two ends joins already; dropped back on the end it has, with its expected_revision and its kept ends checked as for any move, it changes nothing in the model and is selected\n",
                "other: string?; the id of the element that an association's or an include's other end moves to in the same edit, by the same rules; only the two ends that result count, so a pair is free though one of the two moves alone would be refused; left out or null, the other end stays; refused for any other relationship\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; needed to move a dependency's end, refused when left out, null or not the revision the model is at; for any other relationship checked whenever given, and left out or null not checked"
            ),
            has_reconnect_ends,
            relationship_reconnect
        ),
        cmd!(
            query "uml.relationship.list",
            "List relationships",
            &["Association", "Generalization", "Dependency", "Interface realization", "Association class", "Template binding", "Include"],
            None,
            concat!(
                "class: string?; the class's, interface's, enumeration's, data type's, primitive type's, association class's, actor's, use case's or component's id; an include is listed at both of its use cases, with including and included in place of from and to; give it or package, not both\n",
                "package: string?; a package's id, to list its imports, those it holds and those that import it, its merges, those it holds and those that merge it, and its dependencies either way; give it or class, not both"
            ),
            has_related,
            relationship_list
        ),
        cmd!(
            query "uml.relationship.convert.preview",
            "Preview relationship conversion",
            &["Dependency", "Package import", "Package merge"],
            None,
            concat!(
                "relationship: string; the id of the ordinary dependency (one client, one supplier; never a usage or another specialised dependency), package import or package merge to convert; nothing changes\n",
                "target_kind: string, dependency|package_import|package_merge; the kind it would become, never the kind it is (refused as SameKind); direction kept: client, importing package and receiving package stand for one another, as do supplier, imported package and merged package; an import or a merge joins two packages of the model only, a classifier end refused as WrongEnd; a merge meets merge.general.C1-C3, and its other merge rules are checked as uml.package-merge.add checks them, a broken one listed under validation and never refused, a check that reaches its limits refused as ResourceLimit\n",
                "visibility: string?, public|private; the new import's visibility, needed for package_import and never assumed (refused as VisibilityNeeded when left out); refused for dependency and package_merge, which take none here; with a survivor only requested, the survivor keeping its own\n",
                "survivor: string?; the id of the existing relationship of target_kind, joining the same two ends in the same direction, to reuse in its place instead of a new one; refused when it does not (removed or reconnected since), naming those that do (StaleChoice); left out or null, the only one is reused, several are refused naming them (SurvivorNeeded), and none gives a new one\n",
                "final_visibility: string?, public|private; the visibility a package import reused as survivor ends with, listed under changes when it is not its own; left out or null, it keeps its own; refused without a survivor and for dependency and package_merge"
            ),
            crate::commands::has_packages,
            crate::convert::preview
        ),
        cmd!(
            "uml.relationship.convert.apply",
            "Apply relationship conversion",
            &["Dependency", "Package import", "Package merge"],
            None,
            concat!(
                "relationship: string; the id of the relationship a preview converted, as uml.relationship.convert.preview took it\n",
                "target_kind: string, dependency|package_import|package_merge; the kind it becomes, as the preview took it\n",
                "visibility: string?, public|private; the new import's visibility, as the preview took it: needed for package_import, refused for the other kinds\n",
                "survivor: string?; as the preview took it; a preview that reuses a survivor, chosen or the only one, writes its final values to it and moves the original's comments, references, stereotypes and lines onto it, the answer mapping the original to it\n",
                "final_visibility: string?, public|private; as the preview took it; one left without the import the preview reused is refused as ReviewRequired\n",
                "token: object; the preview's token, {\"history\": h, \"revision\": r, \"preview\": n, \"digest\": d}, applied once: one of another history is refused as ReviewRequired, one an apply in this session used already, its number and digest both, as PreviewSpent with the earlier answer's old and new ids, nothing applied again, one whose preview number this session did not give for its digest, or gave before its last 64 previews, or so long ago that it is no longer among its last 64 applies, as PreviewUnverifiable, and one lacking history, preview or digest as PreviewTokenMissing; the preview is recomputed from the parameters above, and a token of another history or whose digest is not the recomputed one's (the model changed what the preview says since) is refused as ReviewRequired, nothing changed and nothing recomputed and applied in its place; preview again and review that"
            ),
            crate::commands::has_packages,
            crate::convert::apply
        ),
    ]
}
