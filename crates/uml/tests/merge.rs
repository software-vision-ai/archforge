//! Package merge rules (AR-613): every rule id of UML 2.5.1's merge clauses, in their order, with the
//! clause and numbered item it comes from, and the design's dangling-type integrity rule; a known
//! violation dominates unresolved findings, refusing a proposed edit and marking a stored model
//! invalid, and each outcome's effective status; a reached work cap fails the evaluation, whatever
//! it found before, and a step at the cap does not.

use archforge_mof::Uuid;
use archforge_uml::effective::{Inspected, Status};
use archforge_uml::findings::{Finding, FindingStatus};
use archforge_uml::limits::{Budget, LimitReached, MAX_WORK, Resource};
use archforge_uml::merge::{Checked, Checking, Evaluation, Failed, Outcome, Rule};

/// The revision the tests' evaluations read.
const HERE: Inspected = Inspected::Working { history: 7, revision: 3 };

/// A finding of a merge rule with `status`, about one source.
fn finding(status: FindingStatus) -> Finding {
    Finding { rule: Rule::GeneralC6.id(), status, subjects: Box::new([Uuid([1; 16])]), paths: Box::new(["Sales".into()]), inspected: HERE }
}

/// The catalogue is every numbered item of the merge clauses, in order, each id with its clause.
#[test]
fn every_rule_has_the_clause_and_item_it_comes_from() {
    // The clauses of UML 2.5.1 on package merge, with their numbered constraints and transformations.
    let clauses = [
        ("general", "12.2.3.3", 8, 13),
        ("package", "12.2.3.4", 2, 2),
        ("class", "12.2.3.5", 0, 2),
        ("property", "12.2.3.6", 3, 8),
        ("association", "12.2.3.7", 3, 2),
        ("operation", "12.2.3.8", 2, 2),
        ("enumeration", "12.2.3.9", 1, 1),
        ("constraint", "12.2.3.10", 1, 1),
    ];
    let mut expected = Vec::new();
    for (group, section, constraints, transformations) in clauses {
        let items = (1..=constraints).map(|n| format!("C{n}")).chain((1..=transformations).map(|n| format!("T{n}")));
        expected.extend(items.map(|item| (format!("merge.{group}.{item}"), format!("UML 2.5.1 §{section} {item}"))));
    }
    expected.push(("merge.integrity.dangling-type".into(), "UML 2.5.1 §7.8.22.5".into()));
    let catalogue: Vec<(String, String)> = Rule::ALL.iter().map(|r| (r.id().into(), r.clause().into())).collect();
    assert_eq!(catalogue, expected);
    assert_eq!(Rule::ALL.len(), 52);
    assert_eq!((Rule::GeneralT13.id(), Rule::DanglingType.clause()), ("merge.general.T13", "UML 2.5.1 §7.8.22.5"));
}

/// A violation decides the outcome over unresolved findings, and each outcome has its status.
#[test]
fn a_known_violation_dominates_unresolved_findings() {
    let (violation, unresolved, diagnostic) =
        (finding(FindingStatus::Violation), finding(FindingStatus::Unresolved), finding(FindingStatus::Diagnostic));
    for checking in [Checking::ProposedEdit, Checking::StoredModel] {
        assert_eq!(Outcome::of(checking, &[]), Outcome::NoneFound);
        assert_eq!(Outcome::of(checking, std::slice::from_ref(&diagnostic)), Outcome::NoneFound);
        assert_eq!(Outcome::of(checking, &[diagnostic.clone(), unresolved.clone()]), Outcome::NotFullyVerified);
    }
    for findings in [vec![violation.clone()], vec![unresolved.clone(), violation.clone()], vec![violation.clone(), unresolved.clone(), diagnostic]] {
        assert_eq!(Outcome::of(Checking::ProposedEdit, &findings), Outcome::Refused);
        assert_eq!(Outcome::of(Checking::StoredModel, &findings), Outcome::InvalidStoredModel);
    }
    let statuses = [Outcome::NoneFound, Outcome::NotFullyVerified, Outcome::Refused, Outcome::InvalidStoredModel].map(Outcome::status);
    assert_eq!(statuses, [Status::NoViolations, Status::NotFullyVerified, Status::Violations, Status::Violations]);
}

/// A finished evaluation gives the findings of the rules it found, each read at its revision, and
/// their outcome, its work spent.
#[test]
fn a_finished_evaluation_gives_its_findings_and_their_outcome() {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    evaluation.spend(2).unwrap();
    evaluation.find(Rule::ConstraintC1, FindingStatus::Unresolved, Box::new([Uuid([2; 16])]), Box::new(["Sales::Order".into()]));
    let checked = evaluation.finish().unwrap();
    let found = Finding {
        rule: "merge.constraint.C1",
        status: FindingStatus::Unresolved,
        subjects: Box::new([Uuid([2; 16])]),
        paths: Box::new(["Sales::Order".into()]),
        inspected: HERE,
    };
    assert_eq!(checked, Checked { outcome: Outcome::NotFullyVerified, findings: vec![found] });
    assert_eq!(budget.spent(), 2);
}

/// A step past the work cap fails the evaluation for good, whatever it found before.
#[test]
fn a_reached_cap_is_a_failed_evaluation_never_a_waiver() {
    let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });

    // The cap itself is within the budget.
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - 3).unwrap();
    let mut evaluation = Evaluation::new(Checking::StoredModel, HERE, &mut budget);
    assert_eq!(evaluation.spend(3), Ok(()));
    assert_eq!(evaluation.finish().map(|c| c.outcome), Ok(Outcome::NoneFound));
    assert_eq!(budget.spent(), MAX_WORK);

    // One unit past it fails, nothing spent; the failure stays, also for a step that would fit.
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - 3).unwrap();
    let mut evaluation = Evaluation::new(Checking::StoredModel, HERE, &mut budget);
    assert_eq!(evaluation.spend(4), Err(reached));
    assert_eq!((evaluation.spend(1), evaluation.spend(0)), (Err(reached), Err(reached)));
    assert_eq!(evaluation.finish(), Err(reached));
    assert_eq!(budget.spent(), MAX_WORK - 3);

    // Nothing found before the cap does not pass for nothing found, nor does a violation found
    // before it give an outcome.
    for status in [None, Some(FindingStatus::Unresolved), Some(FindingStatus::Violation)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        if let Some(status) = status {
            evaluation.find(Rule::GeneralC1, status, Box::new([Uuid([3; 16])]), Box::new(["Sales".into()]));
        }
        assert_eq!(evaluation.spend(1), Err(reached));
        assert_eq!(evaluation.finish(), Err(reached));
    }
}
