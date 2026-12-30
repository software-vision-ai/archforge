use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Obj, Uuid};

use super::read::Reader;
use super::resolve::package_path;
use super::{EffectiveResult, Inspected, Keys, Path, ResolveError};
use crate::findings::{Finding, FindingStatus};
use crate::merge::contributions::{Contributions, receives};
use crate::merge::matching::{Matched, MatchingError};
use crate::merge::transformations::Target;
use crate::merge::types::ResultType;
use crate::merge::{Checking, Evaluation, Outcome, Rule, check};
use crate::{TYPED_ELEMENT, typed_element};

pub(super) struct Checked {
    types: Vec<Option<ResultType>>,
    rewrites: BTreeMap<Uuid, Target>,
    findings: Vec<Finding>,
    dangling: Box<[Finding]>,
}

pub(super) fn checked(
    read: &mut Reader<'_, '_, '_>,
    package: Obj,
    (inspected, keys): (&Inspected, &mut Keys),
) -> Result<Option<(Contributions, Checked)>, ResolveError> {
    let (store, budget) = read.lend();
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
    pub(super) fn dangling(&self) -> Result<(), ResolveError> {
        if self.dangling.is_empty() { Ok(()) } else { Err(ResolveError::DanglingType(self.dangling.clone())) }
    }

    pub(super) fn type_at(&self, read: &mut Reader<'_, '_, '_>, (at, result): (usize, &Matched)) -> Result<Option<ResultType>, ResolveError> {
        if let Some(ty) = self.types.get(at).cloned().flatten() {
            return Ok(Some(ty));
        }
        if !read.conforms(result.metatype, TYPED_ELEMENT) {
            return Ok(None);
        }
        unsettled(read, result.receiving.iter().chain(&result.merged).copied()).map(Some)
    }
}

pub(super) fn unsettled(read: &mut Reader<'_, '_, '_>, sources: impl Iterator<Item = Uuid>) -> Result<ResultType, ResolveError> {
    let mut alternatives = Vec::new();
    for source in sources {
        let element = read.by_uuid(source)?.ok_or(ResolveError::Unknown(source))?;
        alternatives.push((source, read.reference(element, typed_element::TYPE)?.map(|ty| read.uuid(ty)).transpose()?));
    }
    Ok(ResultType::Unresolved(alternatives.into()))
}

pub(super) fn conflicting(
    read: &mut Reader<'_, '_, '_>,
    (sources, packages): (&[Uuid], &[Uuid]),
    inspected: &Inspected,
) -> Result<Finding, ResolveError> {
    let subjects: Box<[Uuid]> = sources.iter().chain(packages).copied().collect();
    let mut paths = Vec::new();
    for &subject in &subjects {
        let element = read.by_uuid(subject)?.ok_or(ResolveError::Unknown(subject))?;
        paths.push(package_path(read, element)?.into());
    }
    let status = FindingStatus::Unresolved;
    Ok(Finding { rule: Rule::ConflictingResults.id(), status, subjects, paths: paths.into(), inspected: inspected.clone() })
}

pub(super) fn authored(
    read: &mut Reader<'_, '_, '_>,
    (uuid, element, class): (Uuid, Obj, ClassId),
    (path, inspected): (&Path, &Inspected),
    within: Option<&Checked>,
) -> Result<Option<ResultType>, ResolveError> {
    if !read.conforms(class, TYPED_ELEMENT) {
        return Ok(None);
    }
    let Some(ty) = read.reference(element, typed_element::TYPE)? else { return Ok(Some(ResultType::Absent)) };
    if !read.is_alive(ty) {
        return Err(ResolveError::DanglingType(Box::new([dangling(uuid, path, inspected)])));
    }
    let target = read.uuid(ty)?;
    Ok(Some(match within.map(|checked| checked.rewrites.get(&target)) {
        None => ResultType::Resolved(Target::Authored(target)),
        Some(Some(rewrite)) => ResultType::Resolved(rewrite.clone()),
        Some(None) => ResultType::Unresolved(Box::new([(uuid, Some(target))])),
    }))
}

pub(super) fn dangling(uuid: Uuid, path: &Path, inspected: &Inspected) -> Finding {
    let (subjects, paths) = (Box::new([uuid]), Box::new([path.clone().into()]));
    Finding { rule: Rule::DanglingType.id(), status: FindingStatus::Violation, subjects, paths, inspected: inspected.clone() }
}

pub(super) fn conclude<'c>(
    result: &mut EffectiveResult,
    checks: impl Iterator<Item = &'c Checked>,
    read: &mut Reader<'_, '_, '_>,
) -> Result<(), ResolveError> {
    let mut seen = BTreeSet::new();
    read.spend(result.findings.len())?;
    seen.extend(result.findings.iter().map(Finding::key));
    for found in checks.flat_map(|checked| &checked.findings) {
        read.spend(1)?;
        if seen.insert(found.key()) {
            result.findings.push(found.clone());
        }
    }
    let status = Outcome::of(Checking::StoredModel, &result.findings).status();
    read.spend(result.findings.len())?;
    result.header.status = status;
    Ok(())
}
