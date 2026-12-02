//! The general merge transformations T5–T13 (UML 2.5.1 §12.2.3.3; design, "General merge T5–T13"):
//! the fields of each result whose elements T3 combines, each made from all of those elements by
//! its rule. A rule speaks of two matching elements; a result of more (a receiving element and
//! several merged ones, or merged ones alone) takes it over all of them, which is the same answer
//! in any order, since every rule is an and, an or, a least, a greatest or a union.
//!
//! - T5: private when every element is, otherwise public, whatever else they are.
//! - T6, T7: a classifier is abstract, or final, only when every element is.
//! - T8: derived when any element is.
//! - T9, T10: the least lower bound and the greatest upper one, many above every number. A bound
//!   is UML's lowerBound() and upperBound(): 1 when none is given, and 1 for a value other than a
//!   literal of its kind, whose integerValue() and unlimitedValue() UML.xmi defines as null.
//! - T11: every stereotype applied to any element, each with all its applications. Applications of
//!   one stereotype that are not exact copies leave its values unsettled, since no rule picks one:
//!   an unresolved finding, the applications all kept.
//! - T12: every redefinition of any element, each once, pointing where T4 rewrites it. An element
//!   redefined without a rewrite, one held inside a result's element that its owner's metatype
//!   rules key, leaves the redefinitions unresolved: a finding, and no list.
//! - T13: a redefinable element is a leaf only when every element is.
//!
//! A property takes two more, by the property rules (§12.2.3.6), which [`properties`](super::properties)
//! checks: read-only only when every element is (T3), and ordered when any element is (T4).
//!
//! A field the result's metatype does not have is none. Each element read, each application and
//! each redefinition spends one unit of the evaluation's budget, and reaching its cap fails the
//! evaluation. Nothing in the store is changed.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Universe, Uuid, Value};

use super::classifiers::conforms;
use super::general::exact_copy;
use super::matching::MatchingError;
use super::transformations::{Made, Target, Transformed};
use super::{Evaluation, Rule};
use crate::applications::applied_to;
use crate::defaults::path_of;
use crate::findings::FindingStatus;
use crate::{
    LITERAL_INTEGER, LITERAL_UNLIMITED_NATURAL, PROPERTY, VisibilityKind, association, classifier, literal_integer, literal_unlimited_natural,
    multiplicity_element, named_element, property, redefinable_element, structural_feature,
};

/// The fields T5–T13 give a combined result, each none when its metatype has no such field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fields {
    /// T5: private or public.
    pub visibility: Option<VisibilityKind>,
    /// T6.
    pub is_abstract: Option<bool>,
    /// T7.
    pub is_final_specialization: Option<bool>,
    /// T8.
    pub is_derived: Option<bool>,
    /// T9 and T10: the lower bound and the upper one, none for many.
    pub bounds: Option<(i64, Option<u64>)>,
    /// T11: each stereotype applied, by UUID, with its applications, sorted.
    pub stereotypes: BTreeMap<Uuid, Box<[Uuid]>>,
    /// T12: each redefinition once; none when unresolved, and empty for an element that cannot
    /// redefine.
    pub redefinitions: Option<BTreeSet<Target>>,
    /// T13.
    pub is_leaf: Option<bool>,
    /// Property T3.
    pub is_read_only: Option<bool>,
    /// Property T4.
    pub is_ordered: Option<bool>,
}

/// The fields of each result of `transformed` that T3 combines, by the index of its contributions:
/// none for a result copied or kept, which costs nothing. Findings go into `evaluation` in the
/// results' order, before C5, which reads them.
pub fn fields(store: &Store, transformed: &Transformed, evaluation: &mut Evaluation<'_>) -> Result<Vec<Option<Fields>>, MatchingError> {
    let graph = &transformed.contributions;
    let mut out = Vec::with_capacity(graph.matched.len());
    for (result, made) in graph.matched.iter().zip(&transformed.made) {
        if *made != Some(Made::Combined) {
            out.push(None);
            continue;
        }
        out.push(Some(combine(store, result.metatype, &result.receiving, &result.merged, &transformed.rewrites, evaluation)?));
    }
    Ok(out)
}

/// The fields of one result of `metatype` made of the matching `receiving` and `merged` elements,
/// by the module's rules, its redefinitions rewritten by `rewrites`. The property rules take it for
/// matching properties too.
pub fn combine(
    store: &Store,
    metatype: ClassId,
    receiving: &[Uuid],
    merged: &[Uuid],
    rewrites: &BTreeMap<Uuid, Target>,
    evaluation: &mut Evaluation<'_>,
) -> Result<Fields, MatchingError> {
    // Spent before any element is looked up or collected, so an exhausted budget reads nothing.
    evaluation.spend(u64::try_from(receiving.len().saturating_add(merged.len())).unwrap_or(u64::MAX))?;
    let sources = receiving.iter().chain(merged);
    let elements = sources.map(|&uuid| store.by_uuid(uuid).map(|o| (uuid, o)).ok_or(MatchingError::Unknown(uuid))).collect::<Result<Vec<_>, _>>()?;
    let universe = store.universe();
    let field = |family| own(universe, metatype, family);
    let of_property = |family| field(family).filter(|_| conforms(store, metatype, PROPERTY));
    let holds = |prop: Option<PropId>, value: Value, any: bool| -> Result<Option<bool>, MatchingError> {
        let Some(prop) = prop else { return Ok(None) };
        let values = elements.iter().map(|&(_, o)| store.get(o, prop).map(|v| v == value)).collect::<Result<Vec<bool>, _>>()?;
        Ok(Some(if any { values.contains(&true) } else { !values.contains(&false) }))
    };
    let (yes, private) = (Value::Bool(true), Value::Enum(VisibilityKind::Private.index()));
    let visibility = holds(field(named_element::VISIBILITY), private, false)?;
    let derived = field(property::IS_DERIVED).or_else(|| field(association::IS_DERIVED));
    let mut bounds = None;
    if universe.has(metatype, multiplicity_element::LOWER_VALUE) {
        for &(_, o) in &elements {
            let (l, u) = bounds_of(store, o)?;
            bounds = Some(bounds.map_or((l, u), |(lower, upper): (i64, Option<u64>)| (lower.min(l), upper.zip(u).map(|(a, b)| a.max(b)))));
        }
    }
    Ok(Fields {
        visibility: visibility.map(|private| if private { VisibilityKind::Private } else { VisibilityKind::Public }),
        is_abstract: holds(field(classifier::IS_ABSTRACT), yes.clone(), false)?,
        is_final_specialization: holds(field(classifier::IS_FINAL_SPECIALIZATION), yes.clone(), false)?,
        is_derived: holds(derived, yes.clone(), true)?,
        bounds,
        stereotypes: stereotypes(store, &elements, evaluation)?,
        redefinitions: redefinitions(store, metatype, &elements, rewrites, evaluation)?,
        is_leaf: holds(field(redefinable_element::IS_LEAF), yes.clone(), false)?,
        is_read_only: holds(of_property(structural_feature::IS_READ_ONLY), yes.clone(), false)?,
        is_ordered: holds(of_property(multiplicity_element::IS_ORDERED), yes, true)?,
    })
}

/// UML's lowerBound() and upperBound() of the multiplicity element `o`, as stored, none for many:
/// a bound's literal value, and 1 when it gives none or a value of another kind.
pub(super) fn bounds_of(store: &Store, o: Obj) -> Result<(i64, Option<u64>), Invalid> {
    let literal = |bound, class, prop| -> Result<Option<Value>, Invalid> {
        let Some(value) = store.get(o, bound)?.as_ref() else { return Ok(None) };
        Ok(if store.class_of(value)? == class { Some(store.get(value, prop)?) } else { None })
    };
    let lower = match literal(multiplicity_element::LOWER_VALUE, LITERAL_INTEGER, literal_integer::VALUE)? {
        Some(Value::Int(n)) => n,
        _ => 1,
    };
    let upper = match literal(multiplicity_element::UPPER_VALUE, LITERAL_UNLIMITED_NATURAL, literal_unlimited_natural::VALUE)? {
        Some(Value::Unlimited(n)) => n,
        _ => Some(1),
    };
    Ok((lower, upper))
}

/// The property of `metatype` that is `family` or redefines it, at any depth: a class's isAbstract
/// for a classifier's. None when the metatype has no such property.
pub(super) fn own(universe: &Universe, metatype: ClassId, family: PropId) -> Option<PropId> {
    /// Whether `prop` is `family` or redefines it, at any depth.
    fn redefines(universe: &Universe, prop: PropId, family: PropId) -> bool {
        prop == family || universe.prop(prop).is_some_and(|p| p.redefines.iter().any(|&q| redefines(universe, q, family)))
    }
    universe.info(metatype)?.all_props.iter().copied().find(|&prop| redefines(universe, prop, family))
}

/// T11 over a result's `elements`, each with its UUID: every stereotype applied, each with its
/// applications; an unresolved finding when two of one stereotype are not exact copies.
fn stereotypes(store: &Store, elements: &[(Uuid, Obj)], evaluation: &mut Evaluation<'_>) -> Result<BTreeMap<Uuid, Box<[Uuid]>>, MatchingError> {
    let mut applied: BTreeMap<Uuid, Vec<(Uuid, Obj)>> = BTreeMap::new();
    for &(_, o) in elements {
        for (stereotype, application) in applied_to(store, o) {
            evaluation.spend(1)?;
            applied.entry(store.uuid(stereotype)?).or_default().push((store.uuid(application)?, application));
        }
    }
    let mut differ = false;
    for applications in applied.values_mut() {
        applications.sort_unstable();
        // Exact copies are copies of one another, so each compared with the first will do.
        if let [(_, first), rest @ ..] = applications.as_slice() {
            for &(_, other) in rest {
                differ = differ || !exact_copy(store, *first, other, evaluation)?;
            }
        }
    }
    if differ {
        unresolved(store, Rule::GeneralT11, elements, evaluation);
    }
    Ok(applied.into_iter().map(|(stereotype, applications)| (stereotype, applications.into_iter().map(|(uuid, _)| uuid).collect())).collect())
}

/// T12 over a result's `elements` of `metatype`, each with its UUID: every redefinition rewritten by
/// `rewrites`, each once; none and an unresolved finding when one has no rewrite.
fn redefinitions(
    store: &Store,
    metatype: ClassId,
    elements: &[(Uuid, Obj)],
    rewrites: &BTreeMap<Uuid, Target>,
    evaluation: &mut Evaluation<'_>,
) -> Result<Option<BTreeSet<Target>>, MatchingError> {
    let mut found = BTreeSet::new();
    if !store.universe().has(metatype, redefinable_element::REDEFINED_ELEMENT) {
        return Ok(Some(found));
    }
    let mut resolved = true;
    for &(_, o) in elements {
        for target in store.list(o, redefinable_element::REDEFINED_ELEMENT)?.iter().filter_map(Value::as_ref) {
            evaluation.spend(1)?;
            if let Some(rewrite) = rewrites.get(&store.uuid(target)?) {
                found.insert(rewrite.clone());
            } else {
                resolved = false;
            }
        }
    }
    if !resolved {
        unresolved(store, Rule::GeneralT12, elements, evaluation);
    }
    Ok(resolved.then_some(found))
}

/// Records `rule` as unresolved about a result's `elements`, each with its UUID, in their order.
fn unresolved(store: &Store, rule: Rule, elements: &[(Uuid, Obj)], evaluation: &mut Evaluation<'_>) {
    let (subjects, paths): (Vec<Uuid>, Vec<Box<str>>) = elements.iter().map(|&(uuid, o)| (uuid, path_of(store, o).into())).unzip();
    evaluation.find(rule, FindingStatus::Unresolved, subjects.into(), paths.into());
}
