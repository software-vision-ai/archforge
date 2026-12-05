//! The merge rules over an effective result (398-E2; design, "Optional types and merge result
//! precision" and "Validation outcomes"): the type of each typed record, the dangling types that
//! fail a result and the status of a result's findings.
//!
//! The merges of each package a result reads are checked as the merge commands check them, every
//! rule ([`crate::merge::check`]), as a stored model, on the request's budget, which a cancel stops,
//! each finding read at the result's revision. The check gives the contribution graph the records
//! are keyed by, each result's type and where T4 points the targets met inside the merges.
//!
//! A record that is a typed element, as an attribute is, has a [`ResultType`], one of three kept
//! apart: absent, an untyped element, which UML permits (TypedElement::type is 0..1); resolved, to a
//! result of the merges or an authored element; or unresolved, with each source and its own type,
//! shown as "Type unresolved" and never read as absent, as any type or as a supertype no rule
//! names. A merged result's type is C6's ([`crate::merge::types`]), and one whose types C6 finds a
//! violation in is unresolved too: no rule gives it a type. A record no merge makes has its
//! authored type: among the merges' results where T4 points it, unresolved where T4 points it
//! nowhere yet, as C6 reads such a type; elsewhere the type itself.
//!
//! A type reference to no element is the integrity error `merge.integrity.dangling-type`: a result
//! holding a result of merges whose check found one, or a record whose own type is one, fails as
//! [`ResolveError::DanglingType`], never giving an absent type or Not fully verified.
//!
//! A result's status is the outcome of all its findings ([`Outcome::of`]): the imports' and those
//! of each package's merges it holds a result of, each finding once. A known violation dominates
//! unresolved findings, which leave the result Not fully verified, and a diagnostic decides nothing.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Obj, Store, TypeRef, Uuid};

use super::{EffectiveResult, Inspected, ResolveError};
use crate::findings::{Finding, FindingStatus};
use crate::limits::Budget;
use crate::merge::contributions::{Contributions, receives};
use crate::merge::matching::{Matched, MatchingError};
use crate::merge::transformations::Target;
use crate::merge::types::ResultType;
use crate::merge::{Checking, Evaluation, Outcome, Rule, check};
use crate::{TYPED_ELEMENT, typed_element};

/// The merge rules checked over the merges of one package: each result's type by its place in the
/// contribution graph, none for a result that is no typed element or that C6 or a dangling type
/// leaves without one; where T4 points each target met inside the merges, by its UUID; and the
/// findings.
pub(super) struct Checked {
    types: Vec<Option<ResultType>>,
    rewrites: BTreeMap<Uuid, Target>,
    findings: Vec<Finding>,
}

/// The contribution graph of the merges `package` receives, with every merge rule checked over
/// them, read at `inspected` on `budget`: none for an element that is no package, or a package
/// that merges nothing.
pub(super) fn checked(
    store: &Store,
    package: Obj,
    inspected: &Inspected,
    budget: &mut Budget<'_>,
) -> Result<Option<(Contributions, Checked)>, ResolveError> {
    if !receives(store, package)? {
        return Ok(None);
    }
    let mut evaluation = Evaluation::new(Checking::StoredModel, inspected.clone(), budget);
    let (transformed, types) = check(store, package, &mut evaluation)?;
    let findings = evaluation.finish().map_err(MatchingError::from)?.findings;
    Ok(Some((transformed.contributions, Checked { types, rewrites: transformed.rewrites, findings })))
}

impl Checked {
    /// Fails with the dangling types the check found, when it found any: they are in every result
    /// that holds a result of these merges.
    pub(super) fn dangling(&self) -> Result<(), ResolveError> {
        let found: Box<[Finding]> = self.findings.iter().filter(|f| f.rule == Rule::DanglingType.id()).cloned().collect();
        if found.is_empty() { Ok(()) } else { Err(ResolveError::DanglingType(found)) }
    }

    /// The type of `result`, the merges' result at `at`, read once they hold no dangling type
    /// ([`Checked::dangling`]): C6's, or for a typed result C6 gives none, unresolved with each
    /// source, receiving first, and its type, a unit of `budget` each source read. None for a
    /// result that is no typed element.
    pub(super) fn type_at(
        &self,
        store: &Store,
        (at, result): (usize, &Matched),
        budget: &mut Budget<'_>,
    ) -> Result<Option<ResultType>, ResolveError> {
        if let Some(ty) = self.types.get(at).cloned().flatten() {
            return Ok(Some(ty));
        }
        if !typed(store, result.metatype) {
            return Ok(None);
        }
        let mut alternatives = Vec::new();
        for &source in result.receiving.iter().chain(&result.merged) {
            budget.tick(1)?;
            let element = store.by_uuid(source).ok_or(ResolveError::Unknown(source))?;
            alternatives.push((source, store.get(element, typed_element::TYPE)?.as_ref().map(|ty| store.uuid(ty)).transpose()?));
        }
        Ok(Some(ResultType::Unresolved(alternatives.into())))
    }
}

/// The type of the record of `element`, `uuid` of the metaclass `class` at the display path `path`,
/// which no merge makes: none when it is no typed element; absent when it is untyped; else its
/// type, where the merges `within` point it when the record is among their results, unresolved
/// when they point it nowhere yet. A type that is no element fails the result, its finding read
/// at `inspected`.
pub(super) fn authored(
    store: &Store,
    (uuid, element, class): (Uuid, Obj, ClassId),
    (path, inspected): (&str, &Inspected),
    within: Option<&Checked>,
) -> Result<Option<ResultType>, ResolveError> {
    if !typed(store, class) {
        return Ok(None);
    }
    let Some(ty) = store.get(element, typed_element::TYPE)?.as_ref() else { return Ok(Some(ResultType::Absent)) };
    if !store.is_alive(ty) {
        let (subjects, paths) = (Box::new([uuid]), Box::new([path.into()]));
        let found = Finding { rule: Rule::DanglingType.id(), status: FindingStatus::Violation, subjects, paths, inspected: inspected.clone() };
        return Err(ResolveError::DanglingType(Box::new([found])));
    }
    let target = store.uuid(ty)?;
    Ok(Some(match within.map(|checked| checked.rewrites.get(&target)) {
        None => ResultType::Resolved(Target::Authored(target)),
        Some(Some(rewrite)) => ResultType::Resolved(rewrite.clone()),
        Some(None) => ResultType::Unresolved(Box::new([(uuid, Some(target))])),
    }))
}

/// Gives `result` the findings of `checks` after its own, each once by its key, a unit of `budget`
/// each finding read, and the status all its findings make.
pub(super) fn conclude<'c>(
    result: &mut EffectiveResult,
    checks: impl Iterator<Item = &'c Checked>,
    budget: &mut Budget<'_>,
) -> Result<(), ResolveError> {
    let mut seen: BTreeSet<_> = result.findings.iter().map(Finding::key).collect();
    for found in checks.flat_map(|checked| &checked.findings) {
        budget.tick(1)?;
        if seen.insert(found.key()) {
            result.findings.push(found.clone());
        }
    }
    result.header.status = Outcome::of(Checking::StoredModel, &result.findings).status();
    Ok(())
}

/// Whether an element of the metaclass `class` is a typed element.
fn typed(store: &Store, class: ClassId) -> bool {
    store.universe().conforms(class, TypeRef::Class(TYPED_ELEMENT))
}
