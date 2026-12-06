//! Package merge rules (UML 2.5.1 §§12.2.3.3–10): the catalogue of rule ids, each with the clause
//! it comes from, the outcomes of checking a merge and the work a check spends. A pure module, like
//! `imports`: it reads nothing but what it is handed and changes no model.
//!
//! Each [`Rule`] is one numbered constraint (C) or transformation (T) of a clause, named
//! `merge.<group>.<item>`, and one integrity rule of the design's own, `merge.integrity.dangling-type`
//! (design, "Optional types and merge result precision"): a non-null reference to a type that does
//! not exist. A finding names its rule by [`Rule::id`].
//!
//! Checking a merge ends in one [`Outcome`] (design, "Validation outcomes"): none found in the
//! checked scope, Not fully verified, Refused for a proposed edit, or invalid stored model for a
//! model already stored. A known violation dominates unresolved findings. The design's Checking is
//! the time before an outcome, not one of them.
//!
//! Every step of a check spends from the request's [`Budget`]. Reaching its cap fails the whole
//! evaluation ([`Failed::Limit`], the design's resourceLimit), whatever was found before it, and so
//! does a cancel of a cancellable budget, which each step reads ([`Failed::Cancelled`]): an
//! evaluation that did not finish never passes for a merge with nothing found, nor for one Not fully
//! verified.
//!
//! [`matching`] pairs a receiving package's elements with its merged packages' by name and
//! metatype, through the whole receiving context (§12.2.3.4). [`contributions`] keys each result
//! of a receiving package's merges by the effective results' structural key and gives its
//! provenance: what contributes to it and the merges each contribution comes by. [`general`]
//! checks the general rules C4, exact copies compared structurally, and C5, a merge valid only when
//! every rule it needs holds.
//! [`transformations`] makes the results by T1–T4: copies of what has no match, exact copies kept
//! once, matches combined, and every reference inside the result rewritten to point at the results.
//! [`classifiers`] says which results merge their members by the class and data type rules
//! (§12.2.3.5 T1–T2), kinds of Class and DataType, and which members matching matches inside them:
//! their attributes, their nested classifiers at any depth, and every other member by the general
//! rules.
//! [`fields`] gives each combined result its fields by T5–T13: visibility, abstract, final,
//! derived, bounds, stereotypes, redefinitions and leaf, each from all its elements by its rule.
//! [`types`] checks C6, matching typed elements with conforming types, and gives each typed
//! result's type: absent, resolved, or unresolved with its sources' own; a type reference to no
//! element is the dangling-type integrity error. [`references`] checks C7, no authored reference
//! from a receiving element to a merged one, and [`redefinitions`] C8, no combined redefinitions
//! that break UML's constraints on redefinition. [`properties`] checks the property rules C1–C3 on
//! matching properties, static, unique and their constraints, and T2's characteristics no rule
//! settles; T3–T7 are [`fields`]' and T8 [`types`]'. [`operations`] matches the operations of a
//! result that merges its members by their signatures, their parameters as results of their own,
//! and checks the operation rules C1–C2 and T2's characteristics no rule settles.
//! [`associations`] maps the ends of matching binary associations onto one another, each mapped end
//! a result for the property rules, leaves n-ary ones to the default rule, checks the association
//! rules C2–C3 and gives each resulting end its navigability by T2.
//! [`enumerations`] checks the enumeration rule C1 and gives each merged enumeration its literals'
//! order by T1, and [`constraints`] leaves the constraint rule C1 unresolved, never evaluating a
//! constraint, and gives each result its constraints by T1. C5 reads every other rule's findings,
//! so it runs last.
//!
//! [`check`] runs them all over a receiving package's merges, in one fixed order, as the merge
//! commands do before a merge is stored.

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
use crate::findings::{Finding, FindingStatus};
use crate::limits::{Budget, LimitReached, Stopped, depth};
use matching::MatchingError;
use transformations::Transformed;
use types::ResultType;

/// Declares [`Rule`] with every rule's id and clause, and [`Rule::ALL`] in that order.
macro_rules! rules {
    ($($(#[$doc:meta])* $rule:ident => $id:literal, $clause:literal;)*) => {
        /// A package merge rule: a numbered constraint or transformation of UML 2.5.1's clauses on
        /// package merge, or the design's integrity rule on dangling types.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Rule {
            $($(#[$doc])* $rule,)*
        }

        impl Rule {
            /// Every rule, in the order of the clauses and their numbers.
            pub const ALL: &'static [Rule] = &[$(Rule::$rule,)*];

            /// The rule's id, `merge.<group>.<item>`, as findings name it.
            pub fn id(self) -> &'static str {
                match self {
                    $(Rule::$rule => $id,)*
                }
            }

            /// The clause the rule comes from, with its numbered item: `UML 2.5.1 §12.2.3.3 C1`.
            pub fn clause(self) -> &'static str {
                match self {
                    $(Rule::$rule => $clause,)*
                }
            }
        }
    };
}

rules! {
    /// The merge graph has no cycle.
    GeneralC1 => "merge.general.C1", "UML 2.5.1 §12.2.3.3 C1";
    /// A package merges no package it is contained in.
    GeneralC2 => "merge.general.C2", "UML 2.5.1 §12.2.3.3 C2";
    /// A package merges no package it contains.
    GeneralC3 => "merge.general.C3", "UML 2.5.1 §12.2.3.3 C3";
    /// Outside the specialised metatypes, a same-name, same-metatype match is an exact copy.
    GeneralC4 => "merge.general.C4", "UML 2.5.1 §12.2.3.3 C4";
    /// A merge is valid only when every constraint it needs holds.
    GeneralC5 => "merge.general.C5", "UML 2.5.1 §12.2.3.3 C5";
    /// Matching typed elements have conforming types.
    GeneralC6 => "merge.general.C6", "UML 2.5.1 §12.2.3.3 C6";
    /// A receiving element refers to no merged element.
    GeneralC7 => "merge.general.C7", "UML 2.5.1 §12.2.3.3 C7";
    /// The redefinitions of matching elements do not conflict.
    GeneralC8 => "merge.general.C8", "UML 2.5.1 §12.2.3.3 C8";
    /// An element without a match is copied into the result.
    GeneralT1 => "merge.general.T1", "UML 2.5.1 §12.2.3.3 T1";
    /// Matching exact copies give the receiving element.
    GeneralT2 => "merge.general.T2", "UML 2.5.1 §12.2.3.3 T2";
    /// Matching elements combine by their metatype's rules.
    GeneralT3 => "merge.general.T3", "UML 2.5.1 §12.2.3.3 T3";
    /// Type references point at the resulting elements.
    GeneralT4 => "merge.general.T4", "UML 2.5.1 §12.2.3.3 T4";
    /// The result is private only when both are.
    GeneralT5 => "merge.general.T5", "UML 2.5.1 §12.2.3.3 T5";
    /// The result is abstract only when both are.
    GeneralT6 => "merge.general.T6", "UML 2.5.1 §12.2.3.3 T6";
    /// The result is final only when both are.
    GeneralT7 => "merge.general.T7", "UML 2.5.1 §12.2.3.3 T7";
    /// The result is derived when either is.
    GeneralT8 => "merge.general.T8", "UML 2.5.1 §12.2.3.3 T8";
    /// The result's lower bound is the lesser.
    GeneralT9 => "merge.general.T9", "UML 2.5.1 §12.2.3.3 T9";
    /// The result's upper bound is the greater.
    GeneralT10 => "merge.general.T10", "UML 2.5.1 §12.2.3.3 T10";
    /// Stereotypes applied to either apply to the result.
    GeneralT11 => "merge.general.T11", "UML 2.5.1 §12.2.3.3 T11";
    /// Every redefinition of either applies to the result.
    GeneralT12 => "merge.general.T12", "UML 2.5.1 §12.2.3.3 T12";
    /// The result is leaf only when both are.
    GeneralT13 => "merge.general.T13", "UML 2.5.1 §12.2.3.3 T13";
    /// The merged package's classifiers are named and distinguishable.
    PackageC1 => "merge.package.C1", "UML 2.5.1 §12.2.3.4 C1";
    /// The receiving package's classifiers are named and distinguishable.
    PackageC2 => "merge.package.C2", "UML 2.5.1 §12.2.3.4 C2";
    /// Matching nested packages merge, others are copied.
    PackageT1 => "merge.package.T1", "UML 2.5.1 §12.2.3.4 T1";
    /// The receiving package's ElementImports are kept, their targets not merged.
    PackageT2 => "merge.package.T2", "UML 2.5.1 §12.2.3.4 T2";
    /// Owned attributes merge by the property rules.
    ClassT1 => "merge.class.T1", "UML 2.5.1 §12.2.3.5 T1";
    /// Nested classifiers merge by the same rules.
    ClassT2 => "merge.class.T2", "UML 2.5.1 §12.2.3.5 T2";
    /// Matching properties are both static or neither.
    PropertyC1 => "merge.property.C1", "UML 2.5.1 §12.2.3.6 C1";
    /// Matching properties are both unique or neither.
    PropertyC2 => "merge.property.C2", "UML 2.5.1 §12.2.3.6 C2";
    /// The constraints of matching properties do not conflict.
    PropertyC3 => "merge.property.C3", "UML 2.5.1 §12.2.3.6 C3";
    /// A property without a match is the result as it is.
    PropertyT1 => "merge.property.T1", "UML 2.5.1 §12.2.3.6 T1";
    /// Matching properties give one, its differences settled by the rules.
    PropertyT2 => "merge.property.T2", "UML 2.5.1 §12.2.3.6 T2";
    /// The result is read-only only when both are.
    PropertyT3 => "merge.property.T3", "UML 2.5.1 §12.2.3.6 T3";
    /// The result is ordered when either is.
    PropertyT4 => "merge.property.T4", "UML 2.5.1 §12.2.3.6 T4";
    /// The result subsets a derived union when either does.
    PropertyT5 => "merge.property.T5", "UML 2.5.1 §12.2.3.6 T5";
    /// Every constraint of either applies to the result.
    PropertyT6 => "merge.property.T6", "UML 2.5.1 §12.2.3.6 T6";
    /// The result is non-unique when either is.
    PropertyT7 => "merge.property.T7", "UML 2.5.1 §12.2.3.6 T7";
    /// The result's type is the resulting type.
    PropertyT8 => "merge.property.T8", "UML 2.5.1 §12.2.3.6 T8";
    /// Only binary associations take these rules; n-ary ones take the default.
    AssociationC1 => "merge.association.C1", "UML 2.5.1 §12.2.3.7 C1";
    /// A receiving end is composite when its merged end is.
    AssociationC2 => "merge.association.C2", "UML 2.5.1 §12.2.3.7 C2";
    /// A receiving end is owned by the association when its merged end is.
    AssociationC3 => "merge.association.C3", "UML 2.5.1 §12.2.3.7 C3";
    /// Matching associations merge as classifiers, their ends as properties.
    AssociationT1 => "merge.association.T1", "UML 2.5.1 §12.2.3.7 T1";
    /// A resulting end is navigable when either is.
    AssociationT2 => "merge.association.T2", "UML 2.5.1 §12.2.3.7 T2";
    /// Parameters conform as properties do.
    OperationC1 => "merge.operation.C1", "UML 2.5.1 §12.2.3.8 C1";
    /// A receiving operation is a query when its merged one is.
    OperationC2 => "merge.operation.C2", "UML 2.5.1 §12.2.3.8 C2";
    /// An operation without a match keeps its name and signature.
    OperationT1 => "merge.operation.T1", "UML 2.5.1 §12.2.3.8 T1";
    /// Matching operations merge, their parameters as properties.
    OperationT2 => "merge.operation.T2", "UML 2.5.1 §12.2.3.8 T2";
    /// Matching literals are in the same order.
    EnumerationC1 => "merge.enumeration.C1", "UML 2.5.1 §12.2.3.9 C1";
    /// Literals without a match join the receiving enumeration.
    EnumerationT1 => "merge.enumeration.T1", "UML 2.5.1 §12.2.3.9 T1";
    /// Constraints do not contradict one another.
    ConstraintC1 => "merge.constraint.C1", "UML 2.5.1 §12.2.3.10 C1";
    /// The merged elements' constraints join the receiving elements'.
    ConstraintT1 => "merge.constraint.T1", "UML 2.5.1 §12.2.3.10 T1";
    /// A typed element's type is absent or exists: a reference to a missing type is an integrity error
    /// (the design's rule over TypedElement::type), never an absent type.
    DanglingType => "merge.integrity.dangling-type", "UML 2.5.1 §7.8.22.5";
    /// One element's results of two packages' merges, met in one effective result as one record,
    /// point its type at different results: no rule settles which, so its type is unresolved.
    ConflictingResults => "merge.integrity.conflicting-results", "UML 2.5.1 §12.2.3.3 T4";
}

/// Checks every merge rule over the merges of `receiving`, its findings going into `evaluation`, in
/// one fixed order: the matching with the package rules C1, C2 and T1, and the dangling types, by
/// the transformation; then C4, T5–T13, C6, C7, C8, the property, operation, association,
/// enumeration and constraint rules; and C5 last, which reads every other finding. The general
/// C1–C3, about a merge's two packages alone, are the merge commands' to refuse before. A step that
/// fails ends the check, and its evaluation then has no outcome. Gives the transformed merges and
/// each result's type by C6, which an effective result's records take (398-E2).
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

/// What a check is about: a proposed edit, which a known violation refuses, or a model already
/// stored, which one makes an invalid stored model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checking {
    ProposedEdit,
    StoredModel,
}

/// How a finished check ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// No violation and nothing unresolved in the checked scope.
    NoneFound,
    /// Nothing violated, but at least one check could not be evaluated.
    NotFullyVerified,
    /// A proposed edit with a known violation.
    Refused,
    /// A stored model with a known violation.
    InvalidStoredModel,
}

impl Outcome {
    /// The outcome of `findings` about what `checking` names: a known violation first, then an
    /// unresolved finding; a diagnostic decides nothing.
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

    /// The outcome as an effective result's status: Refused and invalid stored model are both
    /// violations. No outcome is [`Status::NotChecked`], a result's status before its merges are
    /// checked, and a failed evaluation has no status, since it publishes no result.
    pub fn status(self) -> Status {
        match self {
            Outcome::NoneFound => Status::NoViolations,
            Outcome::NotFullyVerified => Status::NotFullyVerified,
            Outcome::Refused | Outcome::InvalidStoredModel => Status::Violations,
        }
    }
}

/// Why an evaluation failed: the request's work ran out, or the request was cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failed {
    Limit(LimitReached),
    Cancelled,
}

impl From<Stopped> for Failed {
    /// What stopped the request.
    fn from(stopped: Stopped) -> Self {
        match stopped {
            Stopped::Limit(limit) => Failed::Limit(limit),
            Stopped::Cancelled => Failed::Cancelled,
        }
    }
}

impl From<LimitReached> for Failed {
    /// A limit reached.
    fn from(limit: LimitReached) -> Self {
        Failed::Limit(limit)
    }
}

/// A budget an evaluation spends from, whatever cancel flag it borrows.
trait Tick: std::fmt::Debug {
    /// Spends `units`, or stops at the cap or on a cancel ([`Budget::tick`]).
    fn tick(&mut self, units: u64) -> Result<(), Stopped>;
}

impl Tick for Budget<'_> {
    /// [`Budget::tick`].
    fn tick(&mut self, units: u64) -> Result<(), Stopped> {
        Budget::tick(self, units)
    }
}

/// A finished check: its outcome and the findings it is made of, in the order they were found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checked {
    pub outcome: Outcome,
    pub findings: Vec<Finding>,
}

/// One check of merge rules under way: what it is about, the revision it reads, the findings so
/// far, the request's budget it spends from and the table its results' keys are made in. Once a
/// step fails, the evaluation stays failed.
#[derive(Debug)]
pub struct Evaluation<'b> {
    checking: Checking,
    inspected: Inspected,
    /// The request's budget, one never cancelled ([`Budget::new`]) or a cancellable one, whose
    /// flag each step reads ([`Budget::tick`]).
    budget: &'b mut dyn Tick,
    findings: Vec<Finding>,
    failed: Option<Failed>,
    keys: Keys,
}

impl<'b> Evaluation<'b> {
    /// A check of what `checking` names in the model read at `inspected`, which each of its
    /// findings carries, as every findings contributor's do, nothing found yet, spending from
    /// `budget`, which a cancel of stops.
    pub fn new(checking: Checking, inspected: Inspected, budget: &'b mut Budget<'_>) -> Evaluation<'b> {
        Evaluation { checking, inspected, budget, findings: Vec::new(), failed: None, keys: Keys::default() }
    }

    /// The table the results' keys are made in: an empty one of its own, unless the effective
    /// resolver lends its result's table, so the merges' keys are that result's (AR-874).
    pub fn keys(&mut self) -> &mut Keys {
        &mut self.keys
    }

    /// The revision the evaluation reads, which its findings and everything it reads carry.
    pub fn inspected(&self) -> &Inspected {
        &self.inspected
    }

    /// The findings so far, in the order they were found.
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// Spends `units` of work on a step, or fails the evaluation when the budget's cap would be
    /// passed, or its request is cancelled, with nothing spent. A step after a failure fails again
    /// with the first failure.
    pub fn spend(&mut self, units: u64) -> Result<(), Failed> {
        self.step(|budget| Ok(budget.tick(units)?))
    }

    /// Enters an ownership or nesting `level`, or fails the evaluation when it is deeper than the
    /// depth cap; the level at the cap is still entered. After a failure it fails again with the
    /// first failure.
    pub fn enter(&mut self, level: u64) -> Result<(), Failed> {
        self.step(|_| Ok(depth(level)?))
    }

    /// Takes a step that `limit` allows or refuses: a refusal fails the evaluation for good, and
    /// no step is taken after a failure.
    fn step(&mut self, limit: impl FnOnce(&mut dyn Tick) -> Result<(), Failed>) -> Result<(), Failed> {
        if let Some(failed) = self.failed {
            return Err(failed);
        }
        limit(&mut *self.budget).map_err(|failed| *self.failed.insert(failed))
    }

    /// Records a finding of `rule` about `subjects`, with their display paths from the same snapshot,
    /// read at the evaluation's revision.
    pub fn find(&mut self, rule: Rule, status: FindingStatus, subjects: Box<[Uuid]>, paths: Box<[Box<str>]>) {
        self.findings.push(Finding { rule: rule.id(), status, subjects, paths, inspected: self.inspected.clone() });
    }

    /// The finished check, or the failure that stopped it: a failed evaluation has no outcome,
    /// whatever it found before.
    pub fn finish(self) -> Result<Checked, Failed> {
        if let Some(failed) = self.failed {
            return Err(failed);
        }
        Ok(Checked { outcome: Outcome::of(self.checking, &self.findings), findings: self.findings })
    }
}
