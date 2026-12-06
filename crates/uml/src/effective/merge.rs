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

use super::resolve::package_path;
use super::{EffectiveResult, Inspected, Keys, ResolveError};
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
/// leaves without one; where T4 points each target met inside the merges, by its UUID; the
/// findings; and those of them about dangling types, picked out once.
pub(super) struct Checked {
    types: Vec<Option<ResultType>>,
    rewrites: BTreeMap<Uuid, Target>,
    findings: Vec<Finding>,
    dangling: Box<[Finding]>,
}

/// The contribution graph of the merges `package` receives, its keys made in `keys`, with every
/// merge rule checked over them, read at `inspected` on `budget`: none for an element that is no
/// package, or a package that merges nothing.
pub(super) fn checked(
    store: &Store,
    package: Obj,
    (inspected, keys): (&Inspected, &mut Keys),
    budget: &mut Budget<'_>,
) -> Result<Option<(Contributions, Checked)>, ResolveError> {
    if !receives(store, package)? {
        return Ok(None);
    }
    let mut evaluation = Evaluation::new(Checking::StoredModel, inspected.clone(), budget);
    std::mem::swap(evaluation.keys(), keys);
    let found = check(store, package, &mut evaluation);
    std::mem::swap(evaluation.keys(), keys);
    let (transformed, types) = found?;
    let findings = evaluation.finish().map_err(MatchingError::from)?.findings;
    let dangling = findings.iter().filter(|f| f.rule == Rule::DanglingType.id()).cloned().collect();
    Ok(Some((transformed.contributions, Checked { types, rewrites: transformed.rewrites, findings, dangling })))
}

impl Checked {
    /// Fails with the dangling types the check found, when it found any: they are in every result
    /// that holds a result of these merges.
    pub(super) fn dangling(&self) -> Result<(), ResolveError> {
        if self.dangling.is_empty() { Ok(()) } else { Err(ResolveError::DanglingType(self.dangling.clone())) }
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
        unsettled(store, result.receiving.iter().chain(&result.merged).copied(), budget).map(Some)
    }
}

/// The type no rule settles of a result of `sources`: unresolved with each source and its own
/// type, a unit of `budget` each source read.
pub(super) fn unsettled(store: &Store, sources: impl Iterator<Item = Uuid>, budget: &mut Budget<'_>) -> Result<ResultType, ResolveError> {
    let mut alternatives = Vec::new();
    for source in sources {
        budget.tick(1)?;
        let element = store.by_uuid(source).ok_or(ResolveError::Unknown(source))?;
        alternatives.push((source, store.get(element, typed_element::TYPE)?.as_ref().map(|ty| store.uuid(ty)).transpose()?));
    }
    Ok(ResultType::Unresolved(alternatives.into()))
}

/// The finding `merge.integrity.conflicting-results` about a record of `sources` that the merges
/// of `packages` give different types (AR-874): its sources, then those packages, each at its
/// display path read on `budget`, at `inspected`. No rule settles the record's type, so it is
/// unresolved.
pub(super) fn conflicting(
    store: &Store,
    (sources, packages): (&[Uuid], &[Uuid]),
    inspected: &Inspected,
    budget: &mut Budget<'_>,
) -> Result<Finding, ResolveError> {
    let subjects: Box<[Uuid]> = sources.iter().chain(packages).copied().collect();
    let mut paths = Vec::new();
    for &subject in &subjects {
        let element = store.by_uuid(subject).ok_or(ResolveError::Unknown(subject))?;
        paths.push(package_path(store, element, budget)?);
    }
    let status = FindingStatus::Unresolved;
    Ok(Finding { rule: Rule::ConflictingResults.id(), status, subjects, paths: paths.into(), inspected: inspected.clone() })
}

/// The type of the record of `element`, `uuid` of the metaclass `class` at the display path `path`,
/// which no merge makes: none when it is no typed element; absent when it is untyped; else its
/// type, where the merges `within` point it when the record is among their results, unresolved
/// when they point it nowhere yet. T4 walks everything the merges' results hold, so it met this
/// type: it points one outside the merges at itself, and nowhere only one held inside a result's
/// element that is no result. A type that is no element fails the result, its finding read at
/// `inspected`.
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
        return Err(ResolveError::DanglingType(Box::new([dangling(uuid, path, inspected)])));
    }
    let target = store.uuid(ty)?;
    Ok(Some(match within.map(|checked| checked.rewrites.get(&target)) {
        None => ResultType::Resolved(Target::Authored(target)),
        Some(Some(rewrite)) => ResultType::Resolved(rewrite.clone()),
        Some(None) => ResultType::Unresolved(Box::new([(uuid, Some(target))])),
    }))
}

/// The integrity error about `uuid`, a typed element at the display path `path` whose type is no
/// element, read at `inspected`.
pub(super) fn dangling(uuid: Uuid, path: &str, inspected: &Inspected) -> Finding {
    let (subjects, paths) = (Box::new([uuid]), Box::new([path.into()]));
    Finding { rule: Rule::DanglingType.id(), status: FindingStatus::Violation, subjects, paths, inspected: inspected.clone() }
}

/// Gives `result` the findings of `checks` after its own, each once by its key, and the status all
/// its findings make, a unit of `budget` each finding read: its own and those of `checks` as they
/// are gathered, then each again for the status.
pub(super) fn conclude<'c>(
    result: &mut EffectiveResult,
    checks: impl Iterator<Item = &'c Checked>,
    budget: &mut Budget<'_>,
) -> Result<(), ResolveError> {
    let mut seen = BTreeSet::new();
    for own in &result.findings {
        budget.tick(1)?;
        seen.insert(own.key());
    }
    for found in checks.flat_map(|checked| &checked.findings) {
        budget.tick(1)?;
        if seen.insert(found.key()) {
            result.findings.push(found.clone());
        }
    }
    let status = Outcome::of(Checking::StoredModel, &result.findings).status();
    budget.tick(u64::try_from(result.findings.len()).unwrap_or(u64::MAX))?;
    result.header.status = status;
    Ok(())
}

/// Whether an element of the metaclass `class` is a typed element.
fn typed(store: &Store, class: ClassId) -> bool {
    store.universe().conforms(class, TypeRef::Class(TYPED_ELEMENT))
}
