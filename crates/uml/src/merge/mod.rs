pub mod associations;
pub mod classifiers;
pub mod constraints;
pub mod contributions;
pub mod enumerations;
pub mod fields;
pub mod general;
pub mod matching;
pub mod operations;
pub mod properties;
pub mod redefinitions;
pub mod references;
pub mod transformations;
pub mod types;

use archforge_mof::{Obj, Store, Uuid};

use crate::effective::{Inspected, Keys, Status};
use crate::findings::{Finding, FindingStatus, Site};
use crate::limits::{Budget, LimitReached, Stopped, depth};
use matching::MatchingError;
use transformations::Transformed;
use types::ResultType;

macro_rules! rules {
    ($($(#[$doc:meta])* $rule:ident => $id:literal, $clause:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Rule {
            $($(#[$doc])* $rule,)*
        }

        impl Rule {
            pub const ALL: &'static [Rule] = &[$(Rule::$rule,)*];

            pub fn id(self) -> &'static str {
                match self {
                    $(Rule::$rule => $id,)*
                }
            }

            pub fn clause(self) -> &'static str {
                match self {
                    $(Rule::$rule => $clause,)*
                }
            }
        }
    };
}

rules! {
    GeneralC1 => "merge.general.C1", "UML 2.5.1 §12.2.3.3 C1";
    GeneralC2 => "merge.general.C2", "UML 2.5.1 §12.2.3.3 C2";
    GeneralC3 => "merge.general.C3", "UML 2.5.1 §12.2.3.3 C3";
    GeneralC4 => "merge.general.C4", "UML 2.5.1 §12.2.3.3 C4";
    GeneralC5 => "merge.general.C5", "UML 2.5.1 §12.2.3.3 C5";
    GeneralC6 => "merge.general.C6", "UML 2.5.1 §12.2.3.3 C6";
    GeneralC7 => "merge.general.C7", "UML 2.5.1 §12.2.3.3 C7";
    GeneralC8 => "merge.general.C8", "UML 2.5.1 §12.2.3.3 C8";
    GeneralT1 => "merge.general.T1", "UML 2.5.1 §12.2.3.3 T1";
    GeneralT2 => "merge.general.T2", "UML 2.5.1 §12.2.3.3 T2";
    GeneralT3 => "merge.general.T3", "UML 2.5.1 §12.2.3.3 T3";
    GeneralT4 => "merge.general.T4", "UML 2.5.1 §12.2.3.3 T4";
    GeneralT5 => "merge.general.T5", "UML 2.5.1 §12.2.3.3 T5";
    GeneralT6 => "merge.general.T6", "UML 2.5.1 §12.2.3.3 T6";
    GeneralT7 => "merge.general.T7", "UML 2.5.1 §12.2.3.3 T7";
    GeneralT8 => "merge.general.T8", "UML 2.5.1 §12.2.3.3 T8";
    GeneralT9 => "merge.general.T9", "UML 2.5.1 §12.2.3.3 T9";
    GeneralT10 => "merge.general.T10", "UML 2.5.1 §12.2.3.3 T10";
    GeneralT11 => "merge.general.T11", "UML 2.5.1 §12.2.3.3 T11";
    GeneralT12 => "merge.general.T12", "UML 2.5.1 §12.2.3.3 T12";
    GeneralT13 => "merge.general.T13", "UML 2.5.1 §12.2.3.3 T13";
    PackageC1 => "merge.package.C1", "UML 2.5.1 §12.2.3.4 C1";
    PackageC2 => "merge.package.C2", "UML 2.5.1 §12.2.3.4 C2";
    PackageT1 => "merge.package.T1", "UML 2.5.1 §12.2.3.4 T1";
    PackageT2 => "merge.package.T2", "UML 2.5.1 §12.2.3.4 T2";
    ClassT1 => "merge.class.T1", "UML 2.5.1 §12.2.3.5 T1";
    ClassT2 => "merge.class.T2", "UML 2.5.1 §12.2.3.5 T2";
    PropertyC1 => "merge.property.C1", "UML 2.5.1 §12.2.3.6 C1";
    PropertyC2 => "merge.property.C2", "UML 2.5.1 §12.2.3.6 C2";
    PropertyC3 => "merge.property.C3", "UML 2.5.1 §12.2.3.6 C3";
    PropertyT1 => "merge.property.T1", "UML 2.5.1 §12.2.3.6 T1";
    PropertyT2 => "merge.property.T2", "UML 2.5.1 §12.2.3.6 T2";
    PropertyT3 => "merge.property.T3", "UML 2.5.1 §12.2.3.6 T3";
    PropertyT4 => "merge.property.T4", "UML 2.5.1 §12.2.3.6 T4";
    PropertyT5 => "merge.property.T5", "UML 2.5.1 §12.2.3.6 T5";
    PropertyT6 => "merge.property.T6", "UML 2.5.1 §12.2.3.6 T6";
    PropertyT7 => "merge.property.T7", "UML 2.5.1 §12.2.3.6 T7";
    PropertyT8 => "merge.property.T8", "UML 2.5.1 §12.2.3.6 T8";
    AssociationC1 => "merge.association.C1", "UML 2.5.1 §12.2.3.7 C1";
    AssociationC2 => "merge.association.C2", "UML 2.5.1 §12.2.3.7 C2";
    AssociationC3 => "merge.association.C3", "UML 2.5.1 §12.2.3.7 C3";
    AssociationT1 => "merge.association.T1", "UML 2.5.1 §12.2.3.7 T1";
    AssociationT2 => "merge.association.T2", "UML 2.5.1 §12.2.3.7 T2";
    OperationC1 => "merge.operation.C1", "UML 2.5.1 §12.2.3.8 C1";
    OperationC2 => "merge.operation.C2", "UML 2.5.1 §12.2.3.8 C2";
    OperationT1 => "merge.operation.T1", "UML 2.5.1 §12.2.3.8 T1";
    OperationT2 => "merge.operation.T2", "UML 2.5.1 §12.2.3.8 T2";
    EnumerationC1 => "merge.enumeration.C1", "UML 2.5.1 §12.2.3.9 C1";
    EnumerationT1 => "merge.enumeration.T1", "UML 2.5.1 §12.2.3.9 T1";
    ConstraintC1 => "merge.constraint.C1", "UML 2.5.1 §12.2.3.10 C1";
    ConstraintT1 => "merge.constraint.T1", "UML 2.5.1 §12.2.3.10 T1";
    DanglingType => "merge.integrity.dangling-type", "UML 2.5.1 §7.8.22.5";
    ConflictingResults => "merge.integrity.conflicting-results", "UML 2.5.1 §12.2.3.3 T4";
}

pub fn check(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<(Transformed, Vec<Option<ResultType>>), MatchingError> {
    let transformed = transformations::transform(store, receiving, evaluation)?;
    general::exact_copies(store, &transformed.contributions.matched, evaluation)?;
    let fields = fields::fields(store, &transformed, evaluation)?;
    let types = types::types(store, &transformed, evaluation)?;
    references::references(store, &transformed, evaluation)?;
    redefinitions::redefinitions(store, &transformed, &fields, &types, evaluation)?;
    properties::properties(store, &transformed, &fields, evaluation)?;
    operations::operations(store, &transformed, &fields, evaluation)?;
    associations::navigability(store, &transformed, evaluation)?;
    enumerations::enumerations(store, &transformed, evaluation)?;
    constraints::constraints(store, &transformed, evaluation)?;
    general::valid(store, receiving, evaluation)?;
    Ok((transformed, types))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checking {
    ProposedEdit,
    StoredModel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    NoneFound,
    NotFullyVerified,
    Refused,
    InvalidStoredModel,
}

impl Outcome {
    pub fn of(checking: Checking, findings: &[Finding]) -> Outcome {
        let has = |status| findings.iter().any(|f| f.status == status);
        if has(FindingStatus::Violation) {
            return match checking {
                Checking::ProposedEdit => Outcome::Refused,
                Checking::StoredModel => Outcome::InvalidStoredModel,
            };
        }
        if has(FindingStatus::Unresolved) { Outcome::NotFullyVerified } else { Outcome::NoneFound }
    }

    pub fn status(self) -> Status {
        match self {
            Outcome::NoneFound => Status::NoViolations,
            Outcome::NotFullyVerified => Status::NotFullyVerified,
            Outcome::Refused | Outcome::InvalidStoredModel => Status::Violations,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failed {
    Limit(LimitReached),
    Cancelled,
}

impl From<Stopped> for Failed {
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::Limit(limit) => Failed::Limit(limit),
            Stopped::Cancelled => Failed::Cancelled,
        }
    }
}

impl From<LimitReached> for Failed {
    fn from(limit: LimitReached) -> Self {
        Failed::Limit(limit)
    }
}

trait Tick: std::fmt::Debug {
    fn tick(&mut self, units: u64) -> Result<(), Stopped>;
}

impl Tick for Budget<'_> {
    fn tick(&mut self, units: u64) -> Result<(), Stopped> {
        Budget::tick(self, units)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub outcome: Outcome,
    pub findings: Vec<Finding>,
}

#[derive(Debug)]
pub struct Evaluation<'b> {
    checking: Checking,
    inspected: Inspected,
    budget: &'b mut dyn Tick,
    findings: Vec<Finding>,
    failed: Option<Failed>,
    keys: Keys,
}

impl<'b> Evaluation<'b> {
    pub fn new(checking: Checking, inspected: Inspected, budget: &'b mut Budget<'_>) -> Evaluation<'b> {
        Evaluation { checking, inspected, budget, findings: Vec::new(), failed: None, keys: Keys::default() }
    }

    pub fn keys(&mut self) -> &mut Keys {
        &mut self.keys
    }

    pub fn inspected(&self) -> &Inspected {
        &self.inspected
    }

    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    pub fn spend(&mut self, units: u64) -> Result<(), Failed> {
        self.step(|budget| Ok(budget.tick(units)?))
    }

    pub fn enter(&mut self, level: u64) -> Result<(), Failed> {
        self.step(|_| Ok(depth(level)?))
    }

    fn step(&mut self, limit: impl FnOnce(&mut dyn Tick) -> Result<(), Failed>) -> Result<(), Failed> {
        if let Some(failed) = self.failed {
            return Err(failed);
        }
        limit(&mut *self.budget).map_err(|failed| *self.failed.insert(failed))
    }

    pub fn find(&mut self, rule: Rule, status: FindingStatus, subjects: Box<[Uuid]>, paths: Box<[Site]>) {
        self.findings.push(Finding { rule: rule.id(), status, subjects, paths, inspected: self.inspected.clone() });
    }

    pub fn finish(self) -> Result<Checked, Failed> {
        if let Some(failed) = self.failed {
            return Err(failed);
        }
        Ok(Checked { outcome: Outcome::of(self.checking, &self.findings), findings: self.findings })
    }
}
