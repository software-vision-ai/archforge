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
//! A property takes more, by the property rules (§12.2.3.6), which [`properties`](super::properties)
//! checks: read-only only when every element is (T3), ordered when any element is (T4), and unique
//! only when every element is (T7). A result of another metatype with these fields, such as an
//! operation's parameter, takes them by the property rules too (§12.2.3.8 T2), and a parameter its
//! constraints by the property T6. No rule settles
//! whether a property is a derived union, so it is one when every element is, none when no element
//! is, and unsettled otherwise (T2's finding). It also subsets every derived union that any element
//! subsets, each once where T4 points it (T5), a subsetted property read as the merge result has it
//! (owner, 2026-12-02): a result's source by the result's isDerivedUnion. Its other subsets are
//! T2's, the same in every element or unsettled. One without a rewrite, or one whose result is
//! unsettled, leaves them unresolved, as for T12. And every constraint naming any element among its
//! constrained elements applies to it, each once where T4 would point it (T6), a constraint held
//! inside a result's element without a result of its own leaving them unresolved; each
//! constraint's place is found once for all results. T5 and T6 read every result's fields, so they
//! come after them, with their findings.
//! Its type is C6's ([`types`](super::types)): the result of its elements' types (T8).
//!
//! A field the result's metatype does not have is none. Each element read, each application, each
//! redefinition, each subset, each element referring to a property and each step up from a
//! constraint to its holders spends one unit of the evaluation's budget, and reaching its cap fails
//! the evaluation. Nothing in the store is changed.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Universe, Uuid, Value};

use super::classifiers::conforms;
use super::contributions::Contributions;
use super::general::{exact_copy, path};
use super::matching::MatchingError;
use super::operations::parameter;
use super::properties::{constraints, derived_union};
use super::transformations::{Made, Scope, Target, Transformed};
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
    /// A derived union when every element is, not when none is; none when they differ.
    pub is_derived_union: Option<bool>,
    /// Property T5: each derived union subset once, filled by [`fields`] for a property; none for a
    /// result that is no property, and when unresolved.
    pub subsets: Option<BTreeSet<Target>>,
    /// Property T6: each constraint once, filled by [`fields`] for a property or an operation's
    /// parameter; none for another result, and when unresolved.
    pub constraints: Option<BTreeSet<Target>>,
    /// Property T7.
    pub is_unique: Option<bool>,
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
    let (scope, unions, mut placed) = (Scope::of(graph), unions(graph, &out), BTreeMap::new());
    for (result, fields) in graph.matched.iter().zip(&mut out) {
        let property = conforms(store, result.metatype, PROPERTY);
        let Some(fields) = fields.as_mut().filter(|_| property || parameter(store, &graph.matched, result)) else { continue };
        let sources = result.receiving.iter().chain(&result.merged);
        let elements =
            sources.map(|&uuid| store.by_uuid(uuid).map(|o| (uuid, o)).ok_or(MatchingError::Unknown(uuid))).collect::<Result<Vec<_>, _>>()?;
        if property {
            let union = &mut |o, evaluation: &mut Evaluation<'_>| derived_union(store, o, &unions, evaluation);
            fields.subsets = rewritten(store, (Rule::PropertyT5, property::SUBSETTED_PROPERTY), union, &elements, &transformed.rewrites, evaluation)?;
        }
        let constrained = elements.iter().map(|&(_, o)| constraints(store, o, evaluation)).collect::<Result<Vec<_>, _>>()?;
        fields.constraints = applied(store, Rule::PropertyT6, &elements, &constrained, &scope, &mut placed, evaluation)?;
    }
    Ok(out)
}

/// The fields of one result of `metatype` made of the matching `receiving` and `merged` elements,
/// by the module's rules, its redefinitions rewritten by `rewrites`. The property rules take it for
/// matching properties too, all but T5's subsets and T6's constraints, which [`fields`] adds.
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
    let holds = |prop: Option<PropId>, value: Value, any: bool| -> Result<Option<bool>, MatchingError> {
        let Some(prop) = prop else { return Ok(None) };
        let values = elements.iter().map(|&(_, o)| store.get(o, prop).map(|v| v == value)).collect::<Result<Vec<bool>, _>>()?;
        Ok(Some(if any { values.contains(&true) } else { !values.contains(&false) }))
    };
    let (yes, private) = (Value::Bool(true), Value::Enum(VisibilityKind::Private.index()));
    let visibility = holds(field(named_element::VISIBILITY), private, false)?;
    let (derived, union) = (field(property::IS_DERIVED).or_else(|| field(association::IS_DERIVED)), field(property::IS_DERIVED_UNION));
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
        redefinitions: if universe.has(metatype, redefinable_element::REDEFINED_ELEMENT) {
            rewritten(store, (Rule::GeneralT12, redefinable_element::REDEFINED_ELEMENT), &mut |_, _| Ok(Some(true)), &elements, rewrites, evaluation)?
        } else {
            Some(BTreeSet::new())
        },
        is_leaf: holds(field(redefinable_element::IS_LEAF), yes.clone(), false)?,
        is_read_only: holds(field(structural_feature::IS_READ_ONLY), yes.clone(), false)?,
        is_ordered: holds(field(multiplicity_element::IS_ORDERED), yes.clone(), true)?,
        is_derived_union: holds(union, yes.clone(), false)?.zip(holds(union, yes.clone(), true)?).and_then(|(all, any)| (all == any).then_some(all)),
        subsets: None,
        constraints: None,
        is_unique: holds(field(multiplicity_element::IS_UNIQUE), yes, false)?,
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

/// The targets a rule gives a result: T12's redefinitions, or the property T5's subsets. Over a
/// result's `elements`, each with its UUID, every target of `prop` that `keeps` takes (T5 each
/// derived union) rewritten by `rewrites`, each once; none and an unresolved finding of `rule` when
/// one has no rewrite or `keeps` cannot tell. Each target read spends one unit.
fn rewritten(
    store: &Store,
    (rule, prop): (Rule, PropId),
    keeps: &mut dyn FnMut(Obj, &mut Evaluation<'_>) -> Result<Option<bool>, MatchingError>,
    elements: &[(Uuid, Obj)],
    rewrites: &BTreeMap<Uuid, Target>,
    evaluation: &mut Evaluation<'_>,
) -> Result<Option<BTreeSet<Target>>, MatchingError> {
    let (mut found, mut resolved) = (BTreeSet::new(), true);
    for &(_, o) in elements {
        for target in store.list(o, prop)?.iter().filter_map(Value::as_ref) {
            evaluation.spend(1)?;
            match (keeps(target, evaluation)?, rewrites.get(&store.uuid(target)?)) {
                (Some(false), _) => {}
                (Some(true), Some(rewrite)) => drop(found.insert(rewrite.clone())),
                _ => resolved = false,
            }
        }
    }
    if !resolved {
        unresolved(store, rule, elements, evaluation);
    }
    Ok(resolved.then_some(found))
}

/// The property T6 over a result's matching properties, or the constraint T1 over another result's
/// elements, the `rule` either: over `elements`, with the constraints naming each, `constrained`,
/// every one of them once where `scope` points it, found once a pass and kept in `placed`; none and
/// an unresolved finding of `rule` when one is held inside a result's element without a result of
/// its own.
pub(super) fn applied(
    store: &Store,
    rule: Rule,
    elements: &[(Uuid, Obj)],
    constrained: &[Vec<Obj>],
    scope: &Scope,
    placed: &mut BTreeMap<Obj, Option<Target>>,
    evaluation: &mut Evaluation<'_>,
) -> Result<Option<BTreeSet<Target>>, MatchingError> {
    let (mut found, mut resolved) = (BTreeSet::new(), true);
    for &constraint in constrained.iter().flatten() {
        let target = match placed.get(&constraint) {
            Some(target) => target.clone(),
            None => placed.entry(constraint).or_insert(scope.target(store, constraint, evaluation)?).clone(),
        };
        match target {
            Some(target) => drop(found.insert(target)),
            None => resolved = false,
        }
    }
    if !resolved {
        unresolved(store, rule, elements, evaluation);
    }
    Ok(resolved.then_some(found))
}

/// Whether each source of a combined result is a derived union, by UUID.
pub(super) type Unions = BTreeMap<Uuid, Option<bool>>;

/// Whether each source of a combined result is a derived union, by UUID: the result's
/// isDerivedUnion, none when unsettled, which T5 reads a subset by.
pub(super) fn unions(graph: &Contributions, fields: &[Option<Fields>]) -> Unions {
    let results = graph.matched.iter().zip(fields).filter_map(|(result, fields)| Some((result, fields.as_ref()?.is_derived_union)));
    results.flat_map(|(result, union)| result.receiving.iter().chain(&result.merged).map(move |&uuid| (uuid, union))).collect()
}

/// Records `rule` as unresolved about a result's `elements`, each with its UUID and its display
/// path, in their order: the property rules' and the constraint T1's by its path through its
/// holders, as they name a member, the others' by its own.
fn unresolved(store: &Store, rule: Rule, elements: &[(Uuid, Obj)], evaluation: &mut Evaluation<'_>) {
    let shown = if matches!(rule, Rule::PropertyT5 | Rule::PropertyT6 | Rule::ConstraintT1) { path } else { path_of };
    let (subjects, paths): (Vec<Uuid>, Vec<Box<str>>) = elements.iter().map(|&(uuid, o)| (uuid, shown(store, o).into())).unzip();
    evaluation.find(rule, FindingStatus::Unresolved, subjects.into(), paths.into());
}
