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
use crate::findings::{FindingStatus, Site};
use crate::{
    LITERAL_INTEGER, LITERAL_UNLIMITED_NATURAL, PROPERTY, VisibilityKind, association, classifier, literal_integer, literal_unlimited_natural,
    multiplicity_element, named_element, property, redefinable_element, structural_feature,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fields {
    pub visibility: Option<VisibilityKind>,
    pub is_abstract: Option<bool>,
    pub is_final_specialization: Option<bool>,
    pub is_derived: Option<bool>,
    pub bounds: Option<(i64, Option<u64>)>,
    pub stereotypes: BTreeMap<Uuid, Box<[Uuid]>>,
    pub redefinitions: Option<BTreeSet<Target>>,
    pub is_leaf: Option<bool>,
    pub is_read_only: Option<bool>,
    pub is_ordered: Option<bool>,
    pub is_derived_union: Option<bool>,
    pub subsets: Option<BTreeSet<Target>>,
    pub constraints: Option<BTreeSet<Target>>,
    pub is_unique: Option<bool>,
}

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

pub fn combine(
    store: &Store,
    metatype: ClassId,
    receiving: &[Uuid],
    merged: &[Uuid],
    rewrites: &BTreeMap<Uuid, Target>,
    evaluation: &mut Evaluation<'_>,
) -> Result<Fields, MatchingError> {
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

pub(super) fn own(universe: &Universe, metatype: ClassId, family: PropId) -> Option<PropId> {
    fn redefines(universe: &Universe, prop: PropId, family: PropId) -> bool {
        prop == family || universe.prop(prop).is_some_and(|p| p.redefines.iter().any(|&q| redefines(universe, q, family)))
    }
    universe.info(metatype)?.all_props.iter().copied().find(|&prop| redefines(universe, prop, family))
}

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

pub(super) type Unions = BTreeMap<Uuid, Option<bool>>;

pub(super) fn unions(graph: &Contributions, fields: &[Option<Fields>]) -> Unions {
    let results = graph.matched.iter().zip(fields).filter_map(|(result, fields)| Some((result, fields.as_ref()?.is_derived_union)));
    results.flat_map(|(result, union)| result.receiving.iter().chain(&result.merged).map(move |&uuid| (uuid, union))).collect()
}

fn unresolved(store: &Store, rule: Rule, elements: &[(Uuid, Obj)], evaluation: &mut Evaluation<'_>) {
    let (subjects, paths): (Vec<Uuid>, Vec<Site>) = elements.iter().map(|&(uuid, o)| (uuid, path(store, o).into())).unzip();
    evaluation.find(rule, FindingStatus::Unresolved, subjects.into(), paths.into());
}
