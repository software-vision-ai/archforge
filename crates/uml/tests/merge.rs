//! Package merge rules (AR-613): every rule id of UML 2.5.1's merge clauses, in their order, with the
//! clause and numbered item it comes from, and the design's dangling-type integrity rule; a known
//! violation dominates unresolved findings, refusing a proposed edit and marking a stored model
//! invalid, and each outcome's effective status; a reached work cap fails the evaluation, whatever
//! it found before, and a step at the cap does not.
//!
//! Matching (AR-614), over models built through the store: matching nested packages are matched
//! again inside and others copied (T1), by name and exact metaclass; two nested packages that cannot
//! be told apart leave T1 unsettled; the merged (C1) and receiving (C2) packages' classifiers need
//! qualified names and must be distinguishable, with conformance deciding; a receiving
//! ElementImport is kept and its target not merged, unless the receiving package also merges the
//! target's package (T2); the same answer, findings and work in the reversed store order; the work
//! and depth caps fail the evaluation.
//!
//! Contributions (AR-615): a merge diamond's shared element is one contribution entering by both
//! routes, each supplier's own element one of its own, every merge on the way one route edge; the
//! same keys and provenance in every insertion, storage and traversal order; a merge back into the
//! receiving package brings nothing; the work cap fails the evaluation.
//!
//! General rules (AR-616): C4 refuses a same-name, same-metatype match outside the specialised
//! families that is not an exact copy, its references followed and its expressions compared as
//! text, and leaves the families and different metatypes alone; a cyclic structure compares, an
//! unordered list pairs off in any order and a pairing tried and failed is not held; a comparison
//! that reaches a cap is a failed check, never a pass; C5 follows the worst other finding; the same
//! findings in the reversed store order. C4 compares every two elements of a result (AR-865), merged
//! ones with each other too, naming a receiving one first and two of one side by path.
//!
//! Transformations (AR-617): an element without a match is copied (T1); matching exact copies are
//! one result, the receiving element or, with none, the copies' values (T2); matches of a
//! specialised metatype are one result to combine (T3); references inside the result point at the
//! results, a merged package at the receiving package and an outside target at itself (T4); the
//! source store is unchanged; the same answer in every order; the work cap fails the evaluation.
//!
//! Class and data type rules (AR-621): a class's owned attributes are matched under its result
//! (T1) and its nested classifiers merged recursively, two levels deep keyed under their holders and
//! rewritten (T2); an Enumeration and a PrimitiveType merge as DataTypes; an Interface is no Class,
//! an exact copy by the general rules; an AssociationClass takes the class rules and leaves its ends
//! to the association rules; a member of a kind with no rules of its own gets a general record, C4
//! naming it by its path from its package of any kind, and an operation is left to the operation
//! rules; the same answer in the reversed store order; the work and depth caps fail the evaluation.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::{ClassId, CompositeSlabs, Obj, PropId, Store, Uuid, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

use archforge_uml::effective::{Contribution, Inspected, LocalKey, Role, RouteEdge, RouteKind, SourceRef, Status};
use archforge_uml::findings::{Finding, FindingStatus};
use archforge_uml::imports::ImportRoute;
use archforge_uml::limits::{Budget, LimitReached, MAX_DEPTH, MAX_WORK, Resource};
use archforge_uml::merge::classifiers::merges_members;
use archforge_uml::merge::contributions::{Contributions, contributions};
use archforge_uml::merge::general::{exact_copies, exact_copy, valid};
use archforge_uml::merge::matching::{Matched, MatchingError, matching};
use archforge_uml::merge::transformations::{Made, Target, Transformed, transform};
use archforge_uml::merge::{Checked, Checking, Evaluation, Failed, Outcome, Rule};
use archforge_uml::{
    ACTOR, ASSOCIATION, ASSOCIATION_CLASS, CLASS, CLASSIFIERS, CONSTRAINT, DATA_TYPE, DEPENDENCY, ELEMENT_IMPORT, ENUMERATION, ENUMERATION_LITERAL,
    INTERFACE, OPAQUE_EXPRESSION, OPERATION, PACKAGE, PACKAGE_MERGE, PRIMITIVE_TYPE, PROFILE, PROPERTY, RECEPTION, VisibilityKind, association,
    behavioral_feature, class, constraint, data_type, dependency, element_import, enumeration, interface, named_element, namespace,
    opaque_expression, package, package_merge, typed_element,
};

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

/// A UUID whose bytes are all `n`.
fn id(n: u8) -> Uuid {
    Uuid([n; 16])
}

/// An empty store of the core, the diagrams and UML.
fn bare() -> Store {
    let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), archforge_uml::metamodel().unwrap()]).unwrap();
    let slabs = CompositeSlabs::new()
        .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
        .and_then(|s| s.with(archforge_uml::INDEX, Box::new(archforge_uml::UmlSlabs::default())))
        .and_then(archforge_diagram::with_slabs)
        .unwrap();
    Store::new(universe, Box::new(slabs), Box::new(|| Uuid([0; 16])))
}

/// An element of a fixture: its metaclass, the byte of its UUID, its name ("" for none) and the
/// byte of the package holding it (0 for none).
type Part = (ClassId, u8, &'static str, u8);

/// A store of `parts`, the package merges `(n, receiving, merged)` and the public ElementImports
/// `(n, importing, imported)`, each created and stored in the order given, or all in reverse.
fn build(parts: &[Part], merges: &[(u8, u8, u8)], imports: &[(u8, u8, u8)], reversed: bool) -> Store {
    let order = |n: usize| -> Vec<usize> { if reversed { (0..n).rev().collect() } else { (0..n).collect() } };
    let mut st = bare();
    for i in order(parts.len()) {
        let (kind, n, name, _) = parts[i];
        let o = st.create_with_uuid(kind, id(n)).unwrap();
        st.set(o, named_element::NAME, Value::str(name)).unwrap();
    }
    for i in order(parts.len()) {
        let (_, n, _, holder) = parts[i];
        if holder != 0 {
            st.push(obj(&st, holder), package::PACKAGED_ELEMENT, Value::Ref(obj(&st, n))).unwrap();
        }
    }
    for i in order(merges.len()) {
        let (n, receiving, merged) = merges[i];
        let m = st.create_with_uuid(PACKAGE_MERGE, id(n)).unwrap();
        st.set(m, package_merge::MERGED_PACKAGE, Value::Ref(obj(&st, merged))).unwrap();
        st.push(obj(&st, receiving), package::PACKAGE_MERGE, Value::Ref(m)).unwrap();
    }
    for i in order(imports.len()) {
        let (n, importing, imported) = imports[i];
        let e = st.create_with_uuid(ELEMENT_IMPORT, id(n)).unwrap();
        st.set(e, element_import::IMPORTED_ELEMENT, Value::Ref(obj(&st, imported))).unwrap();
        st.set(e, element_import::VISIBILITY, Value::Enum(VisibilityKind::Public.index())).unwrap();
        st.push(obj(&st, importing), namespace::ELEMENT_IMPORT, Value::Ref(e)).unwrap();
    }
    st
}

/// The object `[n; 16]`.
fn obj(st: &Store, n: u8) -> Obj {
    st.by_uuid(id(n)).unwrap()
}

/// A result of the matching: held by the result at `parent`, of `metatype` and named `name`, made
/// of the receiving elements `receiving` and the merged `merged`, keeping no ElementImport.
fn m(parent: Option<usize>, metatype: ClassId, name: &str, receiving: &[u8], merged: &[u8]) -> Matched {
    let ids = |ns: &[u8]| ns.iter().copied().map(id).collect();
    let name = (!name.is_empty()).then(|| name.into());
    Matched { parent, metatype, name, receiving: ids(receiving), merged: ids(merged), imports: Box::default() }
}

/// The matching of the package `[n; 16]` checked as a proposed edit on a fresh budget, its
/// finished check and the work spent.
fn run(st: &Store, n: u8) -> (Vec<Matched>, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let matched = matching(st, obj(st, n), &mut evaluation).unwrap();
    let checked = evaluation.finish().unwrap();
    (matched, checked, budget.spent())
}

/// A finding of `rule` with `status` about the elements `[n; 16]` at `paths`, read at [`HERE`].
fn found(rule: Rule, status: FindingStatus, subjects: &[u8], paths: &[&str]) -> Finding {
    let (subjects, paths) = (subjects.iter().copied().map(id).collect(), paths.iter().map(|p| Box::from(*p)).collect());
    Finding { rule: rule.id(), status, subjects, paths, inspected: HERE }
}

/// Sales (1) holding Order, Kind, the package Billing with Invoice, and Audit (a package) merges
/// Shared (2) holding Order, Money, Billing with Tax, and Audit as a profile; the two Billings merge.
const T1: &[Part] = &[
    (PACKAGE, 1, "Sales", 0),
    (PACKAGE, 2, "Shared", 0),
    (CLASS, 10, "Order", 1),
    (ENUMERATION, 11, "Kind", 1),
    (PACKAGE, 12, "Billing", 1),
    (CLASS, 13, "Invoice", 12),
    (PACKAGE, 14, "Audit", 1),
    (CLASS, 20, "Order", 2),
    (CLASS, 21, "Money", 2),
    (PACKAGE, 22, "Billing", 2),
    (CLASS, 23, "Tax", 22),
    (PROFILE, 24, "Audit", 2),
    (CLASS, 25, "Log", 24),
];

/// T1: matching nested packages are matched again inside, at any depth; a nested package of the
/// merged package with no match is copied with its contents; a different metaclass of one name
/// (a profile and a package) is no match. Nothing is found.
#[test]
fn matching_nested_packages_merge_and_others_are_copied() {
    let st = build(T1, &[(30, 1, 2)], &[], false);
    let (matched, checked, spent) = run(&st, 1);
    // Within the name Audit, the results go by their metaclasses: Package before Profile.
    let expected = vec![
        m(None, PACKAGE, "Sales", &[1], &[2]),
        m(Some(0), PACKAGE, "Audit", &[14], &[]),
        m(Some(0), PROFILE, "Audit", &[], &[24]),
        m(Some(0), PACKAGE, "Billing", &[12], &[22]),
        m(Some(0), ENUMERATION, "Kind", &[11], &[]),
        m(Some(0), CLASS, "Money", &[], &[21]),
        m(Some(0), CLASS, "Order", &[10], &[20]),
        m(Some(2), CLASS, "Log", &[], &[25]),
        m(Some(3), CLASS, "Invoice", &[13], &[]),
        m(Some(3), CLASS, "Tax", &[], &[23]),
    ];
    assert_eq!(matched, expected);
    assert_eq!(checked, Checked { outcome: Outcome::NoneFound, findings: vec![] });
    // One merge, the 8 members of Sales and Shared, the 2 of the Billings and Log; no name shared.
    assert_eq!(spent, 12);
}

/// An unnamed element matches nothing, not even another unnamed one of its metaclass.
#[test]
fn unnamed_elements_match_nothing() {
    let parts: &[Part] = &[(PACKAGE, 1, "Sales", 0), (PACKAGE, 2, "Shared", 0), (PACKAGE, 17, "", 1), (PACKAGE, 27, "", 2)];
    let st = build(parts, &[(30, 1, 2)], &[], false);
    let (matched, checked, _) = run(&st, 1);
    let expected = vec![m(None, PACKAGE, "Sales", &[1], &[2]), m(Some(0), PACKAGE, "", &[17], &[]), m(Some(0), PACKAGE, "", &[], &[27])];
    assert_eq!((matched, checked.outcome), (expected, Outcome::NoneFound));
}

/// A merge without its merged package merges nothing, and an ElementImport without its target is
/// kept as nothing; what else the package merges and imports is matched and kept all the same.
#[test]
fn a_merge_or_an_import_without_its_target_brings_nothing() {
    let parts: &[Part] = &[(PACKAGE, 1, "Sales", 0), (PACKAGE, 2, "Shared", 0), (CLASS, 21, "Money", 2)];
    let mut st = build(parts, &[(30, 1, 2)], &[(41, 1, 21)], false);
    let sales = obj(&st, 1);
    let empty = st.create_with_uuid(PACKAGE_MERGE, id(31)).unwrap();
    st.push(sales, package::PACKAGE_MERGE, Value::Ref(empty)).unwrap();
    let import = st.create_with_uuid(ELEMENT_IMPORT, id(40)).unwrap();
    st.push(sales, namespace::ELEMENT_IMPORT, Value::Ref(import)).unwrap();
    let mut root = m(None, PACKAGE, "Sales", &[1], &[2]);
    root.imports = Box::new([ImportRoute { relationship: id(41), from: id(1), to: id(21), public: true }]);
    assert_eq!(run(&st, 1).0, vec![root, m(Some(0), CLASS, "Money", &[], &[21])]);
}

/// T1: two nested packages of one name in the receiving package leave the package they would match
/// unsettled, never one picked by order; a profile of that name, a kind of package, is one of them
/// though it matches no package.
#[test]
fn two_indistinguishable_nested_packages_leave_the_match_unsettled() {
    let parts = [T1, &[(PACKAGE, 15, "Billing", 1), (PROFILE, 16, "Billing", 1), (CLASS, 9, "Invoice", 15)]].concat();
    let st = build(&parts, &[(30, 1, 2)], &[], false);
    let (matched, checked, _) = run(&st, 1);
    let billing = matched.iter().find(|r| r.metatype == PACKAGE && r.name.as_deref() == Some("Billing")).unwrap();
    assert_eq!((&*billing.receiving, &*billing.merged), (&[id(12), id(15)][..], &[id(22)][..]));
    // Both Billings' contents are matched inside, sorted.
    let invoice = matched.iter().find(|r| r.name.as_deref() == Some("Invoice")).unwrap();
    assert_eq!(&*invoice.receiving, &[id(9), id(13)]);
    let unsettled = found(Rule::PackageT1, FindingStatus::Unresolved, &[12, 15, 16], &["Sales::Billing"; 3]);
    assert_eq!(checked, Checked { outcome: Outcome::NotFullyVerified, findings: vec![unsettled] });
}

/// C1 and C2 hold: every classifier is named in named packages, and one name is shared only by
/// classifiers that are told apart (a class and an interface) or by a classifier and a package.
#[test]
fn distinguishable_named_classifiers_find_nothing() {
    let parts: &[Part] = &[
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (CLASS, 10, "Order", 1),
        (INTERFACE, 11, "Order", 1),
        (PACKAGE, 12, "Order", 1),
        (CLASS, 13, "Line", 12),
        (CLASS, 20, "Money", 2),
        (DATA_TYPE, 21, "Rate", 2),
        (INTERFACE, 22, "Money", 2),
        // Neither a classifier nor a package: C1, C2 and T1 do not ask about it.
        (DEPENDENCY, 14, "uses", 1),
        (DEPENDENCY, 15, "uses", 1),
    ];
    let st = build(parts, &[(30, 1, 2)], &[], false);
    let (_, checked, spent) = run(&st, 1);
    assert_eq!(checked, Checked { outcome: Outcome::NoneFound, findings: vec![] });
    // One merge, 9 members, 5 pairs sharing a name (three Orders, two uses, two Moneys).
    assert_eq!(spent, 15);
}

/// C1: in the merged package, two classes Order, a class and an association class Line (one
/// conforms to the other) and an unnamed data type are violations, each set once; the same in the
/// receiving package is C2's, a classifier under an unnamed nested package included. A merged
/// package that another merged package holds is checked once.
#[test]
fn indistinguishable_or_unnamed_classifiers_violate_c1_and_c2() {
    let parts: &[Part] = &[
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (CLASS, 20, "Order", 2),
        (CLASS, 21, "Order", 2),
        (CLASS, 22, "Line", 2),
        (ASSOCIATION_CLASS, 23, "Line", 2),
        (DATA_TYPE, 24, "", 2),
        (INTERFACE, 25, "Order", 2),
        (ENUMERATION, 10, "Kind", 1),
        (ENUMERATION, 11, "Kind", 1),
        (PACKAGE, 12, "", 1),
        (CLASS, 13, "Deep", 12),
        (ASSOCIATION_CLASS, 16, "Item", 1),
        (CLASS, 17, "Item", 1),
        // Merged both as Shared's and on its own: checked once.
        (PACKAGE, 26, "Sub", 2),
        (CLASS, 27, "Dup", 26),
        (CLASS, 28, "Dup", 26),
    ];
    let st = build(parts, &[(30, 1, 2), (31, 1, 26)], &[], false);
    let (_, checked, _) = run(&st, 1);
    let violation = FindingStatus::Violation;
    let unnamed = format!("Shared::{}", id(24));
    let deep = format!("Sales::{}::Deep", id(12));
    let findings = vec![
        found(Rule::PackageC2, violation, &[16, 17], &["Sales::Item", "Sales::Item"]),
        found(Rule::PackageC2, violation, &[10, 11], &["Sales::Kind", "Sales::Kind"]),
        found(Rule::PackageC1, violation, &[24], &[&unnamed]),
        found(Rule::PackageC1, violation, &[22, 23], &["Shared::Line", "Shared::Line"]),
        found(Rule::PackageC1, violation, &[20, 21], &["Shared::Order", "Shared::Order"]),
        found(Rule::PackageC1, violation, &[27, 28], &["Shared::Sub::Dup", "Shared::Sub::Dup"]),
        found(Rule::PackageC2, violation, &[13], &[&deep]),
    ];
    assert_eq!(checked, Checked { outcome: Outcome::Refused, findings });
}

/// C2 reads the qualified name up through the namespaces holding the receiving package: under an
/// unnamed package its classifiers have none; under a named one they do.
#[test]
fn a_receiving_package_under_an_unnamed_one_has_no_qualified_names() {
    for (top, outcome) in [("", Outcome::Refused), ("Top", Outcome::NoneFound)] {
        let parts: &[Part] = &[(PACKAGE, 3, top, 0), (PACKAGE, 1, "Sales", 3), (PACKAGE, 2, "Shared", 0), (CLASS, 10, "Order", 1)];
        let st = build(parts, &[(30, 1, 2)], &[], false);
        let (_, checked, spent) = run(&st, 1);
        assert_eq!(checked.outcome, outcome);
        // One merge, one namespace above Sales and its one member.
        assert_eq!(spent, 3);
        if top.is_empty() {
            let path = format!("{}::Sales::Order", id(3));
            assert_eq!(checked.findings, vec![found(Rule::PackageC2, FindingStatus::Violation, &[10], &[&path])]);
        }
    }
}

/// T2: Sales imports Ledger::Money by an ElementImport and merges Shared with its own Money; the
/// import is kept, also in a nested receiving package, and Ledger's Money is not merged. When Sales
/// also merges Ledger, Ledger contributes its Money by that merge, and the import is still kept.
#[test]
fn a_receiving_element_import_is_kept_and_its_target_not_merged() {
    let parts: &[Part] = &[
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (PACKAGE, 3, "Ledger", 0),
        (CLASS, 21, "Money", 2),
        (CLASS, 31, "Money", 3),
        (PACKAGE, 12, "Billing", 1),
    ];
    let imports = [(40, 1, 31), (41, 12, 31)];
    let kept = |n: u8, from: u8| ImportRoute { relationship: id(n), from: id(from), to: id(31), public: true };
    let mut root = m(None, PACKAGE, "Sales", &[1], &[2]);
    root.imports = Box::new([kept(40, 1)]);
    let mut billing = m(Some(0), PACKAGE, "Billing", &[12], &[]);
    billing.imports = Box::new([kept(41, 12)]);
    let st = build(parts, &[(30, 1, 2)], &imports, false);
    let (matched, _, spent) = run(&st, 1);
    assert_eq!(matched, vec![root.clone(), billing.clone(), m(Some(0), CLASS, "Money", &[], &[21])]);
    // One merge, two imports and two members.
    assert_eq!(spent, 5);

    let st = build(parts, &[(30, 1, 2), (32, 1, 3)], &imports, false);
    root.merged = Box::new([id(2), id(3)]);
    let (matched, _, spent) = run(&st, 1);
    assert_eq!(matched, vec![root, billing, m(Some(0), CLASS, "Money", &[], &[21, 31])]);
    assert_eq!(spent, 7);
}

/// The answer, its findings and its work are the same whatever order the merges, the members and
/// the imports are stored in: Sales merging Shared and Ledger, with a clash in each.
#[test]
fn the_same_matching_in_the_reversed_store_order() {
    let parts =
        [T1, &[(PACKAGE, 3, "Ledger", 0), (CLASS, 18, "Order", 3), (CLASS, 19, "Order", 3), (PACKAGE, 33, "Billing", 3), (CLASS, 15, "Kind", 1)]]
            .concat();
    let (merges, imports) = ([(30, 1, 2), (34, 1, 3)], [(40, 1, 21), (41, 12, 18), (42, 1, 13)]);
    let forward = run(&build(&parts, &merges, &imports, false), 1);
    let reversed = run(&build(&parts, &merges, &imports, true), 1);
    assert_eq!(forward, reversed);
    let order = forward.0.iter().find(|r| r.parent == Some(0) && r.name.as_deref() == Some("Order")).unwrap();
    assert_eq!(&*order.merged, &[id(18), id(19), id(20)]);
    assert_eq!(forward.0[0].imports.iter().map(|r| r.relationship).collect::<Vec<_>>(), [id(40), id(42)]);
    assert_eq!(forward.1.outcome, Outcome::Refused);
}

/// Matching spends from the request's budget: one unit short of what it needs fails the
/// evaluation, which then has no outcome; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_matching_and_its_evaluation() {
    let st = build(T1, &[(30, 1, 2)], &[], false);
    let (_, _, needed) = run(&st, 1);
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let matched = matching(&st, obj(&st, 1), &mut evaluation);
        let finished = evaluation.finish();
        if passes {
            assert!(matched.is_ok() && finished.is_ok());
        } else {
            let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
            assert_eq!((matched, finished), (Err(MatchingError::Failed(reached)), Err(reached)));
        }
    }
}

/// Nested packages deeper than the depth cap fail the evaluation, below the receiving package or
/// above it, as its qualified name is read; at the cap they are matched.
#[test]
fn nesting_past_the_depth_cap_fails_the_matching() {
    for (levels, passes) in [(MAX_DEPTH, true), (MAX_DEPTH + 1, false)] {
        let mut st = bare();
        let mut at = st.create_with_uuid(PACKAGE, id(1)).unwrap();
        st.set(at, named_element::NAME, Value::str("Sales")).unwrap();
        for level in 0..levels {
            let [high, low] = u16::try_from(level).unwrap().to_be_bytes();
            let nested = st.create_with_uuid(PACKAGE, Uuid([0xEE, high, low, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
            st.set(nested, named_element::NAME, Value::str("Inner")).unwrap();
            st.push(at, package::PACKAGED_ELEMENT, Value::Ref(nested)).unwrap();
            at = nested;
        }
        // From the top, every package is below; from the innermost, every package is above.
        for (receiving, results) in [(obj(&st, 1), MAX_DEPTH + 1), (at, 1)] {
            let mut budget = Budget::new();
            let mut evaluation = Evaluation::new(Checking::StoredModel, HERE, &mut budget);
            let matched = matching(&st, receiving, &mut evaluation);
            if passes {
                assert_eq!(matched.map(|m| m.len()).ok(), Some(usize::try_from(results).unwrap()));
            } else {
                let reached = Failed::Limit(LimitReached { resource: Resource::Depth, attempted: MAX_DEPTH + 1, cap: MAX_DEPTH });
                assert_eq!((matched, evaluation.finish()), (Err(MatchingError::Failed(reached)), Err(reached)));
            }
        }
    }
}

/// The contribution graph of the package `[n; 16]` checked as a proposed edit on a fresh budget,
/// its finished check and the work spent.
fn contributed(st: &Store, n: u8) -> (Contributions, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let graph = contributions(st, obj(st, n), &mut evaluation).unwrap();
    let checked = evaluation.finish().unwrap();
    (graph, checked, budget.spent())
}

/// The contribution of the source `[n; 16]` in the package `[package; 16]`, at `path`, to `result`,
/// entering by the merge `[route; 16]` (0 for the receiving package's own).
fn by(result: &Arc<LocalKey>, n: u8, package: u8, route: u8, path: &str) -> Contribution {
    let route = (route != 0).then(|| id(route));
    Contribution { result: Arc::clone(result), source: SourceRef { source: id(n), package: id(package), inspected: HERE, route, path: path.into() } }
}

/// A merge route edge `[n; 16]` from the package `[from; 16]` to `[to; 16]`.
fn edge(n: u8, from: u8, to: u8) -> RouteEdge {
    RouteEdge { relationship: id(n), kind: RouteKind::Merge, from: id(from), to: id(to) }
}

/// The diamond: R (1) merges S (2) and T (3), and both merge U (4). Each holds its own class A;
/// U also holds Money, and S and U a package Billing, with Tax in S's and Invoice in U's.
const DIAMOND: &[Part] = &[
    (PACKAGE, 1, "R", 0),
    (PACKAGE, 2, "S", 0),
    (PACKAGE, 3, "T", 0),
    (PACKAGE, 4, "U", 0),
    (CLASS, 10, "A", 1),
    (CLASS, 20, "A", 2),
    (PACKAGE, 22, "Billing", 2),
    (CLASS, 23, "Tax", 22),
    (CLASS, 30, "A", 3),
    (CLASS, 40, "A", 4),
    (CLASS, 41, "Money", 4),
    (PACKAGE, 42, "Billing", 4),
    (CLASS, 43, "Invoice", 42),
];

/// The diamond's merges: R's of S (50) and of T (51), S's of U (52) and T's of U (53).
const DIAMOND_MERGES: [(u8, u8, u8); 4] = [(50, 1, 2), (51, 1, 3), (52, 2, 4), (53, 3, 4)];

/// The diamond: U's elements are one contribution each, entering R by both of its merges, and R's
/// result A holds U's A once; S's and T's own A stay contributions of their own; each merge on the
/// way is one route edge; a nested result is keyed under its holder's key.
#[test]
fn a_diamond_contribution_is_counted_once_with_both_routes() {
    let st = build(DIAMOND, &DIAMOND_MERGES, &[], false);
    let (graph, checked, spent) = contributed(&st, 1);
    assert_eq!(checked, Checked { outcome: Outcome::NoneFound, findings: vec![] });
    // R reaches U through both S and T, and every package it reaches is merged into it.
    assert_eq!(&*graph.matched[0].merged, &[id(2), id(3), id(4)]);
    let key = |parent: Option<&Arc<LocalKey>>, metatype, sources: &[u8]| {
        Arc::new(LocalKey::new(Role::Element, metatype, parent.cloned(), sources.iter().copied().map(id)))
    };
    let (a, billing, money) = (key(None, CLASS, &[10, 20, 30, 40]), key(None, PACKAGE, &[22, 42]), key(None, CLASS, &[41]));
    let (invoice, tax) = (key(Some(&billing), CLASS, &[43]), key(Some(&billing), CLASS, &[23]));
    let keys: Vec<Option<Arc<LocalKey>>> =
        vec![None, Some(a.clone()), Some(billing.clone()), Some(money.clone()), Some(invoice.clone()), Some(tax.clone())];
    assert_eq!(graph.keys, keys);
    assert_eq!(graph.keys[4].as_ref().and_then(|k| k.parent()), Some(&billing));
    let contributions = vec![
        by(&a, 10, 1, 0, "R::A"),
        by(&a, 20, 2, 50, "S::A"),
        by(&a, 30, 3, 51, "T::A"),
        by(&a, 40, 4, 50, "U::A"),
        by(&a, 40, 4, 51, "U::A"),
        by(&money, 41, 4, 50, "U::Money"),
        by(&money, 41, 4, 51, "U::Money"),
        by(&tax, 23, 22, 50, "S::Billing::Tax"),
        by(&billing, 22, 2, 50, "S::Billing"),
        by(&billing, 42, 4, 50, "U::Billing"),
        by(&billing, 42, 4, 51, "U::Billing"),
        by(&invoice, 43, 42, 50, "U::Billing::Invoice"),
        by(&invoice, 43, 42, 51, "U::Billing::Invoice"),
    ];
    let mut sorted = contributions.clone();
    sorted.sort_by(|x, y| (&x.result, x.source.source, x.source.route).cmp(&(&y.result, y.source.source, y.source.route)));
    assert_eq!(graph.provenance.contributions, sorted);
    assert_eq!(graph.provenance.routes, vec![edge(50, 1, 2), edge(51, 1, 3), edge(52, 2, 4), edge(53, 3, 4)]);
    // The 4 merges read once each, S and U walked for 50 and T and U for 51, the 9 members matched
    // and the 13 contributions.
    assert_eq!(spent, 4 + 4 + 9 + 13);
}

/// The same keys, provenance, findings and work in every order the merges are added in, with the
/// elements stored forwards or backwards, so walked in other orders.
#[test]
fn the_same_contributions_in_every_insertion_storage_and_traversal_order() {
    let parts = [DIAMOND, &[(CLASS, 21, "A", 2), (PACKAGE, 5, "V", 0), (CLASS, 60, "Money", 5)]].concat();
    let merges = [DIAMOND_MERGES.as_slice(), &[(54, 4, 5), (55, 2, 5)]].concat();
    let first = contributed(&build(&parts, &merges, &[], false), 1);
    assert_eq!(first.1.outcome, Outcome::Refused);
    let mut order: Vec<usize> = (0..merges.len()).collect();
    for turn in 0..merges.len() {
        order.rotate_left(1);
        if turn % 2 == 1 {
            order.reverse();
        }
        let permuted: Vec<(u8, u8, u8)> = order.iter().map(|&i| merges[i]).collect();
        for reversed in [false, true] {
            assert_eq!(contributed(&build(&parts, &permuted, &[], reversed), 1), first);
        }
    }
}

/// A merge back into the receiving package brings nothing and is no route, and a merge cycle
/// among the merged packages walks each once: R's own A stays the package's own.
#[test]
fn a_merge_back_into_the_receiving_package_brings_nothing() {
    let parts: &[Part] = &[(PACKAGE, 1, "R", 0), (PACKAGE, 2, "S", 0), (PACKAGE, 3, "T", 0), (CLASS, 10, "A", 1), (CLASS, 30, "B", 3)];
    let st = build(parts, &[(52, 1, 2), (50, 2, 3), (51, 3, 2), (53, 2, 1), (54, 1, 1)], &[], false);
    let (graph, _, _) = contributed(&st, 1);
    assert_eq!(&*graph.matched[0].merged, &[id(2), id(3)]);
    let (a, b) = (Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(10)])), Arc::new(LocalKey::new(Role::Element, CLASS, None, [id(30)])));
    assert_eq!(graph.provenance.contributions, vec![by(&a, 10, 1, 0, "R::A"), by(&b, 30, 3, 52, "T::B")]);
    // The route edges go by merge, not by the package that owns each.
    assert_eq!(graph.provenance.routes, vec![edge(50, 2, 3), edge(51, 3, 2), edge(52, 1, 2)]);
}

/// The contribution graph spends from the request's budget: one unit short of what it needs fails
/// the evaluation, which then has no outcome; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_contributions_and_their_evaluation() {
    let st = build(DIAMOND, &DIAMOND_MERGES, &[], false);
    let (_, _, needed) = contributed(&st, 1);
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let graph = contributions(&st, obj(&st, 1), &mut evaluation);
        let finished = evaluation.finish();
        if passes {
            assert!(graph.is_ok() && finished.is_ok());
        } else {
            let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
            assert_eq!((graph, finished), (Err(MatchingError::Failed(reached)), Err(reached)));
        }
    }
}

/// Sales (1) merges Shared (2); Lib (3) holds the Money both use. Each side has the interfaces Port
/// and Link, which refer to each other and Port to itself; Rules, with two constraints stored in
/// the other order on each side; Check, with a constraint's expression; Fee, typed by its side's
/// class Amount; the class Order; and Gate, an interface in Sales and an actor in Shared.
const COPIES: &[Part] = &[
    (PACKAGE, 1, "Sales", 0),
    (PACKAGE, 2, "Shared", 0),
    (PACKAGE, 3, "Lib", 0),
    (CLASS, 30, "Money", 3),
    (INTERFACE, 10, "Port", 1),
    (INTERFACE, 11, "Link", 1),
    (INTERFACE, 12, "Rules", 1),
    (INTERFACE, 13, "Check", 1),
    (INTERFACE, 14, "Fee", 1),
    (CLASS, 15, "Amount", 1),
    (CLASS, 16, "Order", 1),
    (INTERFACE, 17, "Gate", 1),
    (INTERFACE, 20, "Port", 2),
    (INTERFACE, 21, "Link", 2),
    (INTERFACE, 22, "Rules", 2),
    (INTERFACE, 23, "Check", 2),
    (INTERFACE, 24, "Fee", 2),
    (CLASS, 25, "Amount", 2),
    (CLASS, 26, "Order", 2),
    (ACTOR, 27, "Gate", 2),
];

/// Adds to `st` the attributes `(n, owner, name, type)` (type 0 for none) and the constraints
/// `(n, owner, name, body)`, each constraint's expression `[n + 100; 16]`, in the order given or
/// all in reverse. An owner of a byte below 15 or from 20 to 24 is an interface, else a class.
fn add(st: &mut Store, attributes: &[(u8, u8, &str, u8)], rules: &[(u8, u8, &str, &str)], reversed: bool) {
    let order = |n: usize| -> Vec<usize> { if reversed { (0..n).rev().collect() } else { (0..n).collect() } };
    for i in order(attributes.len()) {
        let (n, owner, name, ty) = attributes[i];
        let a = st.create_with_uuid(PROPERTY, id(n)).unwrap();
        st.set(a, named_element::NAME, Value::str(name)).unwrap();
        if ty != 0 {
            st.set(a, typed_element::TYPE, Value::Ref(obj(st, ty))).unwrap();
        }
        let list = if owner < 15 || (20..25).contains(&owner) { interface::OWNED_ATTRIBUTE } else { class::OWNED_ATTRIBUTE };
        st.push(obj(st, owner), list, Value::Ref(a)).unwrap();
    }
    for i in order(rules.len()) {
        let (n, owner, name, body) = rules[i];
        let (c, e) = (st.create_with_uuid(CONSTRAINT, id(n)).unwrap(), st.create_with_uuid(OPAQUE_EXPRESSION, id(n + 100)).unwrap());
        st.set(c, named_element::NAME, Value::str(name)).unwrap();
        st.push(e, opaque_expression::BODY, Value::str(body)).unwrap();
        st.set(c, constraint::SPECIFICATION, Value::Ref(e)).unwrap();
        st.push(obj(st, owner), namespace::OWNED_RULE, Value::Ref(c)).unwrap();
    }
}

/// [`COPIES`] merged, stored forwards or backwards. When `differ`, Shared's Check reads `b + a`
/// where Sales' reads `a + b`, Shared's Amount lacks Sales' attribute and the Orders differ.
fn copies(differ: bool, reversed: bool) -> Store {
    let mut st = build(COPIES, &[(40, 1, 2)], &[], reversed);
    let mut attributes = vec![
        (50, 10, "peer", 10),
        (51, 10, "cost", 30),
        (52, 11, "to", 10),
        (53, 10, "back", 11),
        (57, 14, "amount", 15),
        (58, 15, "value", 30),
        (59, 16, "id", 0),
        (60, 20, "peer", 20),
        (61, 20, "cost", 30),
        (62, 21, "to", 20),
        (63, 20, "back", 21),
        (67, 24, "amount", 25),
    ];
    if !differ {
        attributes.extend([(68, 25, "value", 30), (69, 26, "id", 0)]);
    }
    let check = if differ { "b + a" } else { "a + b" };
    let rules = [
        (54, 12, "pos", "x > 0"),
        (55, 12, "max", "x < 9"),
        (56, 13, "sum", "a + b"),
        (65, 22, "max", "x < 9"),
        (64, 22, "pos", "x > 0"),
        (66, 23, "sum", check),
    ];
    add(&mut st, &attributes, &rules, reversed);
    st
}

/// The general rules over the matching of the package `[n; 16]`, C4 then C5, checked as a
/// proposed edit on a fresh budget, and the finished check.
fn general(st: &Store, n: u8) -> Checked {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let matched = matching(st, obj(st, n), &mut evaluation).unwrap();
    exact_copies(st, &matched, &mut evaluation).unwrap();
    valid(st, obj(st, n), &mut evaluation).unwrap();
    evaluation.finish().unwrap()
}

/// C4 holds for exact copies: Port and Link refer to each other and Port to itself, one cycle
/// within each side, and to the same Money; Rules' constraints pair off in either order; the
/// expressions are the same text. Nothing is found, so C5 finds nothing either.
#[test]
fn exact_copies_satisfy_c4_and_c5() {
    let checked = general(&copies(false, false), 1);
    assert_eq!((checked.outcome, checked.findings), (Outcome::NoneFound, vec![]));
}

/// C4 refuses Check, whose expressions differ only as text, and Fee, whose Amounts differ, once
/// each, the receiving element first; the differing classes Amount and Order are Class's rules',
/// and Gate, an interface and an actor, is no match. C5 then finds the merge invalid.
#[test]
fn matches_that_are_not_exact_copies_violate_c4_and_c5() {
    let checked = general(&copies(true, false), 1);
    let c5 = Finding {
        rule: Rule::GeneralC5.id(),
        status: FindingStatus::Violation,
        subjects: Box::new([id(40)]),
        paths: Box::new(["Sales → Shared".into()]),
        inspected: HERE,
    };
    let expected = vec![
        found(Rule::GeneralC4, FindingStatus::Violation, &[13, 23], &["Sales::Check", "Shared::Check"]),
        found(Rule::GeneralC4, FindingStatus::Violation, &[14, 24], &["Sales::Fee", "Shared::Fee"]),
        c5,
    ];
    assert_eq!((checked.outcome, checked.findings), (Outcome::Refused, expected));
}

/// The same findings with everything stored in reverse, so lists and pairings read in other orders.
#[test]
fn the_same_general_findings_in_the_reversed_store_order() {
    for differ in [false, true] {
        assert_eq!(general(&copies(differ, true), 1), general(&copies(differ, false), 1));
    }
}

/// West (1) merges South (2) and North (3), each holding an interface A with an attribute x.
const SUPPLIERS: &[Part] = &[
    (PACKAGE, 1, "West", 0),
    (PACKAGE, 2, "South", 0),
    (PACKAGE, 3, "North", 0),
    (INTERFACE, 10, "A", 1),
    (INTERFACE, 11, "A", 2),
    (INTERFACE, 12, "A", 3),
];

/// [`SUPPLIERS`], stored forwards or backwards; without West's A unless `receiving`, and North's A
/// naming its attribute y when `differ`.
fn suppliers(receiving: bool, differ: bool, reversed: bool) -> Store {
    let parts: Vec<Part> = SUPPLIERS.iter().copied().filter(|&(_, n, _, _)| receiving || n != 10).collect();
    let mut st = build(&parts, &[(40, 1, 2), (41, 1, 3)], &[], reversed);
    let mut attributes = vec![(51, 11, "x", 0), (52, 12, if differ { "y" } else { "x" }, 0)];
    if receiving {
        attributes.push((50, 10, "x", 0));
    }
    add(&mut st, &attributes, &[], reversed);
    st
}

/// C4 compares merged elements with each other, not only with a receiving one: South's and North's
/// A, with no A in West, pass as copies and are a violation when they differ, the two named by
/// path. With West's A a copy of South's, a differing North's A differs from both, West's named
/// first; and two receiving elements are compared the same way. Store order changes nothing.
#[test]
fn c4_compares_every_two_elements_of_a_result() {
    let c4 = |subjects: &[u8], paths: &[&str]| found(Rule::GeneralC4, FindingStatus::Violation, subjects, paths);
    let c5 = found(Rule::GeneralC5, FindingStatus::Violation, &[40, 41], &["West → South", "West → North"]);
    let merged_differ = vec![c4(&[12, 11], &["North::A", "South::A"]), c5.clone()];
    let one_differs = vec![c4(&[10, 12], &["West::A", "North::A"]), c4(&[12, 11], &["North::A", "South::A"]), c5];
    for (receiving, differ, expected) in [(false, false, vec![]), (false, true, merged_differ), (true, false, vec![]), (true, true, one_differs)] {
        let checked = general(&suppliers(receiving, differ, false), 1);
        assert_eq!(checked.findings, expected, "receiving {receiving}, differ {differ}");
        assert_eq!(general(&suppliers(receiving, differ, true), 1), checked, "reversed: receiving {receiving}, differ {differ}");
    }
    let st = suppliers(false, true, false);
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    exact_copies(&st, &[m(Some(0), INTERFACE, "A", &[11, 12], &[])], &mut evaluation).unwrap();
    assert_eq!(evaluation.finish().unwrap().findings, vec![c4(&[12, 11], &["North::A", "South::A"])]);
}

/// Comparisons one by one: an element is a copy of itself at no cost; metatypes must be one (Gate,
/// an interface and an actor); each value of an unordered list pairs once (Twice's two pos
/// constraints against a pos and a max); and a pairing tried and failed is not held afterwards:
/// Kit's K and L pair off by name after K was tried with L, and I's attribute, typed K on one side
/// and L on the other, still differs.
#[test]
fn comparisons_pair_each_value_once_and_hold_no_failed_pairing() {
    let parts: &[Part] = &[
        (PACKAGE, 1, "Kit", 0),
        (CLASS, 10, "K", 1),
        (CLASS, 11, "L", 1),
        (INTERFACE, 12, "I", 1),
        (PACKAGE, 2, "Kit", 0),
        (CLASS, 21, "L", 2),
        (CLASS, 20, "K", 2),
        (INTERFACE, 22, "I", 2),
        (INTERFACE, 13, "Gate", 0),
        (ACTOR, 23, "Gate", 0),
        (INTERFACE, 14, "Twice", 0),
        (INTERFACE, 24, "Twice", 0),
    ];
    let mut st = build(parts, &[], &[], false);
    let rules = [(52, 14, "pos", "x > 0"), (53, 14, "pos", "x > 0"), (54, 24, "pos", "x > 0"), (55, 24, "max", "x < 9")];
    add(&mut st, &[(50, 12, "a", 10), (51, 22, "a", 21)], &rules, false);
    // Each comparison on a fresh budget: whether the two are copies and the work spent.
    let compare = |a: u8, b: u8| {
        let mut budget = Budget::new();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let same = exact_copy(&st, obj(&st, a), obj(&st, b), &mut evaluation).unwrap();
        assert_eq!(evaluation.finish().unwrap().findings, vec![]);
        (same, budget.spent())
    };
    let compared = [compare(10, 10), compare(13, 23), compare(14, 24), compare(1, 2), compare(53, 54)];
    // Gate: the pair. Twice: the pair, two pairings tried, pos with pos and its expressions, then
    // pos with max. Kit: the pair; K with L, then K; L; I with I, their attributes and the types,
    // K with L again, each pairing tried at a unit and each pair at one. A constraint with its
    // expression: two pairs.
    assert_eq!(compared, [(true, 0), (false, 1), (false, 6), (false, 11), (true, 2)]);
}

/// Two copies whose unordered lists nest deeper than the depth cap fail the evaluation; and a
/// match outside the store is refused, never passed over.
#[test]
fn a_comparison_past_the_depth_cap_or_of_an_unknown_element_fails() {
    let mut parts: Vec<Part> = vec![(PACKAGE, 1, "A", 0), (PACKAGE, 2, "A", 0)];
    let mut st = build(&parts, &[], &[], false);
    let mut holders = (obj(&st, 1), obj(&st, 2));
    for level in 0..=MAX_DEPTH {
        let uuid = |side: u8| {
            let mut bytes = [side; 16];
            bytes[..8].copy_from_slice(&level.to_be_bytes());
            Uuid(bytes)
        };
        let (a, b) = (st.create_with_uuid(PACKAGE, uuid(0xa0)).unwrap(), st.create_with_uuid(PACKAGE, uuid(0xb0)).unwrap());
        st.push(holders.0, package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
        st.push(holders.1, package::PACKAGED_ELEMENT, Value::Ref(b)).unwrap();
        holders = (a, b);
    }
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let reached = Failed::Limit(LimitReached { resource: Resource::Depth, attempted: MAX_DEPTH + 1, cap: MAX_DEPTH });
    assert_eq!(exact_copy(&st, obj(&st, 1), obj(&st, 2), &mut evaluation), Err(MatchingError::Failed(reached)));
    assert_eq!(evaluation.finish(), Err(reached));
    parts.push((INTERFACE, 10, "Port", 1));
    let st = build(&parts, &[], &[], false);
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let unknown = [Matched {
        parent: Some(0),
        metatype: INTERFACE,
        name: Some("Port".into()),
        receiving: Box::new([id(10)]),
        merged: Box::new([id(99)]),
        imports: Box::default(),
    }];
    assert_eq!(exact_copies(&st, &unknown, &mut evaluation), Err(MatchingError::Unknown(id(99))));
}

/// A comparison that cannot finish within the budget is a failed check, never a pass: one unit
/// short of what C4 over the copies needs fails the evaluation, the exact amount passes.
#[test]
fn an_unfinished_comparison_is_a_failed_check_not_a_pass() {
    let st = copies(false, false);
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let matched = matching(&st, obj(&st, 1), &mut evaluation).unwrap();
    exact_copies(&st, &matched, &mut evaluation).unwrap();
    assert_eq!(evaluation.finish().unwrap().outcome, Outcome::NoneFound);
    let needed = budget.spent();
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let matched = matching(&st, obj(&st, 1), &mut evaluation).unwrap();
        let compared = exact_copies(&st, &matched, &mut evaluation);
        let finished = evaluation.finish();
        if passes {
            assert_eq!((compared, finished.map(|c| c.outcome)), (Ok(()), Ok(Outcome::NoneFound)));
        } else {
            let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
            assert_eq!((compared, finished), (Err(MatchingError::Failed(reached)), Err(reached)));
        }
    }
}

/// C5 follows the worst finding of the other rules about each merge of the receiving package,
/// sorted: none or only a diagnostic finds nothing, an unresolved one makes it unresolved, a
/// violation a violation; a package without merges has no merge to find invalid.
#[test]
fn c5_follows_the_worst_finding_of_the_other_rules() {
    let parts: &[Part] = &[(PACKAGE, 1, "Sales", 0), (PACKAGE, 2, "Shared", 0), (PACKAGE, 3, "Lib", 0), (PACKAGE, 4, "Solo", 0)];
    let st = build(parts, &[(41, 1, 3), (40, 1, 2)], &[], false);
    let (violation, unresolved, diagnostic) = (FindingStatus::Violation, FindingStatus::Unresolved, FindingStatus::Diagnostic);
    for (statuses, expected) in [
        (vec![], None),
        (vec![diagnostic], None),
        (vec![diagnostic, unresolved], Some(unresolved)),
        (vec![unresolved, violation, diagnostic], Some(violation)),
    ] {
        for (package, merges) in [(1, true), (4, false)] {
            let mut budget = Budget::new();
            let mut evaluation = Evaluation::new(Checking::StoredModel, HERE, &mut budget);
            for &status in &statuses {
                evaluation.find(Rule::GeneralC6, status, Box::new([id(9)]), Box::new(["X".into()]));
            }
            valid(&st, obj(&st, package), &mut evaluation).unwrap();
            let c5: Vec<Finding> = evaluation.finish().unwrap().findings.into_iter().filter(|f| f.rule == Rule::GeneralC5.id()).collect();
            let want = expected.filter(|_| merges).map(|status| found(Rule::GeneralC5, status, &[40, 41], &["Sales → Shared", "Sales → Lib"]));
            assert_eq!(c5, want.into_iter().collect::<Vec<_>>());
        }
    }
}

/// Sales (1) merges Shared (2) and Extra (6); Lib (3) holds Money and is merged by none. Sales
/// holds the interface Fee, the classes Amount and Order and Solo, which nothing matches; Shared
/// holds its own Fee, Amount and Order, Tax and the package Billing with Invoice, which nothing
/// matches, the interface Plug and an unnamed dependency; Extra holds its own Plug.
const RESULTS: &[Part] = &[
    (PACKAGE, 1, "Sales", 0),
    (PACKAGE, 2, "Shared", 0),
    (PACKAGE, 3, "Lib", 0),
    (PACKAGE, 6, "Extra", 0),
    (CLASS, 30, "Money", 3),
    (INTERFACE, 10, "Fee", 1),
    (CLASS, 15, "Amount", 1),
    (CLASS, 16, "Order", 1),
    (CLASS, 17, "Solo", 1),
    (INTERFACE, 20, "Fee", 2),
    (INTERFACE, 21, "Plug", 2),
    (CLASS, 25, "Amount", 2),
    (CLASS, 26, "Order", 2),
    (CLASS, 27, "Tax", 2),
    (DEPENDENCY, 28, "", 2),
    (PACKAGE, 29, "Billing", 2),
    (CLASS, 33, "Invoice", 29),
    (INTERFACE, 61, "Plug", 6),
];

/// [`RESULTS`] with the merges `(n, receiving, merged)` in the order given and everything else
/// stored forwards or backwards. Each Fee's attribute amount is typed by its side's Amount, Shared's
/// Order has tax, typed Tax, cost, typed Money, and bill, typed Invoice, and each Plug's attribute
/// to is typed Money.
/// The dependency goes from Shared's Order to Shared and to Order's tax.
fn results(merges: &[(u8, u8, u8)], reversed: bool) -> Store {
    let mut st = build(RESULTS, merges, &[], reversed);
    let mut attributes = vec![
        (50, 10, interface::OWNED_ATTRIBUTE, "amount", 15),
        (51, 20, interface::OWNED_ATTRIBUTE, "amount", 25),
        (52, 26, class::OWNED_ATTRIBUTE, "tax", 27),
        (53, 26, class::OWNED_ATTRIBUTE, "cost", 30),
        (54, 21, interface::OWNED_ATTRIBUTE, "to", 30),
        (55, 61, interface::OWNED_ATTRIBUTE, "to", 30),
        (56, 26, class::OWNED_ATTRIBUTE, "bill", 33),
    ];
    if reversed {
        attributes.reverse();
    }
    for (n, owner, list, name, ty) in attributes {
        let a = st.create_with_uuid(PROPERTY, id(n)).unwrap();
        st.set(a, named_element::NAME, Value::str(name)).unwrap();
        st.set(a, typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
        st.push(obj(&st, owner), list, Value::Ref(a)).unwrap();
    }
    let dependency = obj(&st, 28);
    st.push(dependency, dependency::CLIENT, Value::Ref(obj(&st, 26))).unwrap();
    let suppliers = if reversed { [52, 2] } else { [2, 52] };
    for n in suppliers {
        st.push(dependency, dependency::SUPPLIER, Value::Ref(obj(&st, n))).unwrap();
    }
    st
}

/// [`RESULTS`]' merges: Sales's of Shared (40) and of Extra (41).
const RESULTS_MERGES: [(u8, u8, u8); 2] = [(40, 1, 2), (41, 1, 6)];

/// The transformed merges of the package `[n; 16]`, checked as a proposed edit on a fresh budget,
/// its finished check and the work spent.
fn transformed(st: &Store, n: u8) -> (Transformed, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, n), &mut evaluation).unwrap();
    let checked = evaluation.finish().unwrap();
    (result, checked, budget.spent())
}

/// The key of a result of the receiving package, of `metatype`, made of the sources `[n; 16]`.
fn result_key(metatype: ClassId, sources: &[u8]) -> Arc<LocalKey> {
    Arc::new(LocalKey::new(Role::Element, metatype, None, sources.iter().copied().map(id)))
}

/// How the result keyed `key` is made, from the transformed merges.
fn made(result: &Transformed, key: &Arc<LocalKey>) -> Option<Made> {
    let keys = result.contributions.keys.iter().zip(&result.made);
    keys.filter(|(k, _)| k.as_ref() == Some(key)).map(|(_, made)| *made).next().flatten()
}

/// T1: an element without a match, receiving (Solo) or merged (Tax, the unnamed dependency, the
/// package Billing), is copied, the one source of its result, and Billing's Invoice with it; the
/// receiving package is the results' context, made of nothing.
#[test]
fn t1_copies_an_element_without_a_match() {
    let (result, _, _) = transformed(&results(&RESULTS_MERGES, false), 1);
    assert_eq!(result.made.first(), Some(&None));
    for (metatype, n) in [(CLASS, 17), (CLASS, 27), (DEPENDENCY, 28), (PACKAGE, 29)] {
        assert_eq!(made(&result, &result_key(metatype, &[n])), Some(Made::Copied(id(n))));
    }
    assert_eq!(made(&result, &invoice()), Some(Made::Copied(id(33))));
}

/// The key of the result Invoice, held by the result Billing.
fn invoice() -> Arc<LocalKey> {
    Arc::new(LocalKey::new(Role::Element, CLASS, Some(result_key(PACKAGE, &[29])), [id(33)]))
}

/// T2: matching exact copies outside the specialised metatypes are one result keyed by all of
/// them: the receiving Fee, or, with no receiving Plug, the values of Shared's, the first of the
/// copies. C4, comparing every two of them, finds them copies.
#[test]
fn t2_keeps_exact_copies_once_with_or_without_a_receiving_element() {
    let st = results(&RESULTS_MERGES, false);
    let (result, _, _) = transformed(&st, 1);
    assert_eq!(made(&result, &result_key(INTERFACE, &[10, 20])), Some(Made::Kept(id(10))));
    assert_eq!(made(&result, &result_key(INTERFACE, &[21, 61])), Some(Made::Kept(id(21))));
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    exact_copies(&st, &result.contributions.matched, &mut evaluation).unwrap();
    assert_eq!(evaluation.finish().unwrap().findings, vec![]);
}

/// T3: matching elements of a specialised metatype, the classes Amount and Order, are one result
/// each, keyed by both, for the class rules to combine, even when they differ.
#[test]
fn t3_combines_matching_elements_of_a_specialised_metatype() {
    let (result, _, _) = transformed(&results(&RESULTS_MERGES, false), 1);
    for sources in [[15, 25], [16, 26]] {
        assert_eq!(made(&result, &result_key(CLASS, &sources)), Some(Made::Combined));
    }
}

/// T4: references inside the result point at the results: Shared's Fee, a merged element, at the
/// result Amount, merged too, as Sales's Fee does; Shared's Order at the results Tax and Invoice,
/// which nothing matches; the dependency at the result Order, at Order's tax, a member with a result
/// of its own under Order's (class T1), and, for Shared, a merged package, at Sales, the results'
/// context. Money, outside the merge, stays itself. Each result target is the graph's own key, and
/// each object is walked and each target looked up once.
#[test]
fn t4_rewrites_references_inside_the_result_to_the_results() {
    let st = results(&RESULTS_MERGES, false);
    let (result, checked, spent) = transformed(&st, 1);
    assert_eq!(checked.outcome, Outcome::NoneFound);
    let (amount, order, tax) = (result_key(CLASS, &[15, 25]), result_key(CLASS, &[16, 26]), result_key(CLASS, &[27]));
    let attribute = Arc::new(LocalKey::new(Role::Member, PROPERTY, Some(order.clone()), [id(52)]));
    let expected = BTreeMap::from([
        (id(2), Target::Authored(id(1))),
        (id(15), Target::Result(amount.clone())),
        (id(25), Target::Result(amount)),
        (id(26), Target::Result(order)),
        (id(27), Target::Result(tax)),
        (id(30), Target::Authored(id(30))),
        (id(33), Target::Result(invoice())),
        (id(52), Target::Result(attribute)),
    ]);
    assert_eq!(result.rewrites, expected);
    for target in result.rewrites.values() {
        if let Target::Result(key) = target {
            assert!(result.contributions.keys.iter().flatten().any(|k| Arc::ptr_eq(k, key)), "a second key for {key:?}");
        }
    }
    // The 16 results' sources, Order's three attributes among them, and the interfaces' 4
    // attributes walked, the 10 references read, and a step up from Money to Lib.
    assert_eq!(spent, contributed(&st, 1).2 + 16 + 4 + 10 + 1);
}

/// Every live object of `st` by UUID: its metaclass and the values of each stored property.
fn dump(st: &Store) -> Vec<(Uuid, ClassId, Vec<Vec<Value>>)> {
    let mut objects: Vec<_> = st
        .alive()
        .map(|o| {
            let class = st.class_of(o).unwrap();
            let stored = st.universe().info(class).map(|info| info.stored.clone()).unwrap_or_default();
            (st.uuid(o).unwrap(), class, stored.into_iter().map(|p| st.list(o, p).or_else(|_| st.get(o, p).map(|v| vec![v])).unwrap()).collect())
        })
        .collect();
    objects.sort_by_key(|(uuid, _, _)| *uuid);
    objects
}

/// The source store is unchanged by a run: every object, value and change count as before.
#[test]
fn transforming_leaves_the_source_store_unchanged() {
    let st = results(&RESULTS_MERGES, false);
    let (before, changes) = (dump(&st), st.changes());
    transformed(&st, 1);
    assert_eq!((dump(&st), st.changes()), (before, changes));
}

/// The same results, rewrites, findings and work with the merges added in either order and
/// everything stored forwards or backwards, so walked in other orders.
#[test]
fn the_same_transformation_in_every_insertion_storage_and_traversal_order() {
    let first = transformed(&results(&RESULTS_MERGES, false), 1);
    for merges in [RESULTS_MERGES, [RESULTS_MERGES[1], RESULTS_MERGES[0]]] {
        for reversed in [false, true] {
            assert_eq!(transformed(&results(&merges, reversed), 1), first);
        }
    }
}

/// The transformation spends from the request's budget: one unit short of what it needs fails the
/// evaluation, never giving a partial result; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_transformation_and_its_evaluation() {
    let st = results(&RESULTS_MERGES, false);
    let (_, _, needed) = transformed(&st, 1);
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation);
        let finished = evaluation.finish();
        if passes {
            assert!(result.is_ok() && finished.is_ok());
        } else {
            let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
            assert_eq!((result, finished), (Err(MatchingError::Failed(reached)), Err(reached)));
        }
    }
}

/// Sales (1) merges Shared (2), each holding the class Order, the enumeration Kind, the primitive
/// type Cents, the interface Port, the association class Job and the data type Money.
const CLASSES: &[Part] = &[
    (PACKAGE, 1, "Sales", 0),
    (PACKAGE, 2, "Shared", 0),
    (CLASS, 10, "Order", 1),
    (ENUMERATION, 13, "Kind", 1),
    (PRIMITIVE_TYPE, 14, "Cents", 1),
    (INTERFACE, 15, "Port", 1),
    (ASSOCIATION_CLASS, 16, "Job", 1),
    (DATA_TYPE, 17, "Money", 1),
    (CLASS, 20, "Order", 2),
    (ENUMERATION, 23, "Kind", 2),
    (PRIMITIVE_TYPE, 24, "Cents", 2),
    (INTERFACE, 25, "Port", 2),
    (ASSOCIATION_CLASS, 26, "Job", 2),
    (DATA_TYPE, 27, "Money", 2),
];

/// What [`CLASSES`]' classifiers own: each element's metaclass, byte, name, owner and the list
/// holding it. Each Order nests Line, which nests Note, whose attribute is text; Sales's Order has
/// id, typed by its Note, Shared's has id and total, typed by its Note; both have the reception
/// ping and the operation run, Shared's the reception pong too. Each Kind has the literal high,
/// Shared's low too; each Cents and Money one attribute, raw and amount; each Port the attribute
/// peer; each Job the attribute hours and its own end worker.
const OWNED: &[(ClassId, u8, &str, u8, PropId)] = &[
    (CLASS, 11, "Line", 10, class::NESTED_CLASSIFIER),
    (CLASS, 12, "Note", 11, class::NESTED_CLASSIFIER),
    (CLASS, 21, "Line", 20, class::NESTED_CLASSIFIER),
    (CLASS, 22, "Note", 21, class::NESTED_CLASSIFIER),
    (PROPERTY, 60, "text", 12, class::OWNED_ATTRIBUTE),
    (PROPERTY, 61, "text", 22, class::OWNED_ATTRIBUTE),
    (PROPERTY, 50, "id", 10, class::OWNED_ATTRIBUTE),
    (PROPERTY, 51, "id", 20, class::OWNED_ATTRIBUTE),
    (PROPERTY, 52, "total", 20, class::OWNED_ATTRIBUTE),
    (RECEPTION, 53, "ping", 10, class::OWNED_RECEPTION),
    (RECEPTION, 54, "ping", 20, class::OWNED_RECEPTION),
    (RECEPTION, 55, "pong", 20, class::OWNED_RECEPTION),
    (OPERATION, 56, "run", 10, class::OWNED_OPERATION),
    (OPERATION, 57, "run", 20, class::OWNED_OPERATION),
    (ENUMERATION_LITERAL, 62, "high", 13, enumeration::OWNED_LITERAL),
    (ENUMERATION_LITERAL, 63, "high", 23, enumeration::OWNED_LITERAL),
    (ENUMERATION_LITERAL, 64, "low", 23, enumeration::OWNED_LITERAL),
    (PROPERTY, 65, "raw", 14, data_type::OWNED_ATTRIBUTE),
    (PROPERTY, 66, "raw", 24, data_type::OWNED_ATTRIBUTE),
    (PROPERTY, 67, "amount", 17, data_type::OWNED_ATTRIBUTE),
    (PROPERTY, 68, "amount", 27, data_type::OWNED_ATTRIBUTE),
    (PROPERTY, 70, "peer", 15, interface::OWNED_ATTRIBUTE),
    (PROPERTY, 71, "peer", 25, interface::OWNED_ATTRIBUTE),
    (PROPERTY, 72, "hours", 16, class::OWNED_ATTRIBUTE),
    (PROPERTY, 73, "hours", 26, class::OWNED_ATTRIBUTE),
    (PROPERTY, 74, "worker", 16, association::OWNED_END),
    (PROPERTY, 75, "worker", 26, association::OWNED_END),
];

/// [`CLASSES`] with what they own ([`OWNED`]), merged, stored forwards or backwards. When `differ`,
/// Shared's ping is abstract and Shared's Port's attribute is named peers.
fn classes(differ: bool, reversed: bool) -> Store {
    let mut st = build(CLASSES, &[(40, 1, 2)], &[], reversed);
    let mut owned = OWNED.to_vec();
    if reversed {
        owned.reverse();
    }
    for &(kind, n, name, _, _) in &owned {
        let o = st.create_with_uuid(kind, id(n)).unwrap();
        let name = if differ && n == 71 { "peers" } else { name };
        st.set(o, named_element::NAME, Value::str(name)).unwrap();
    }
    for &(_, n, _, owner, list) in &owned {
        st.push(obj(&st, owner), list, Value::Ref(obj(&st, n))).unwrap();
    }
    for (attribute, ty) in [(50, 12), (52, 22)] {
        st.set(obj(&st, attribute), typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
    }
    if differ {
        st.set(obj(&st, 54), behavioral_feature::IS_ABSTRACT, Value::Bool(true)).unwrap();
    }
    st
}

/// The key of a result of `role` and `metatype` held by the result keyed `parent`, made of the
/// sources `[n; 16]`.
fn held(role: Role, metatype: ClassId, parent: &Arc<LocalKey>, sources: &[u8]) -> Arc<LocalKey> {
    Arc::new(LocalKey::new(role, metatype, Some(parent.clone()), sources.iter().copied().map(id)))
}

/// Whether any result of the transformed merges has the source `[n; 16]`.
fn has_result(result: &Transformed, n: u8) -> bool {
    result.contributions.keys.iter().flatten().any(|key| key.sources().contains(&id(n)))
}

/// Class T1: the matching classes' owned attributes are matched by name and metatype, members of
/// the result Order keyed under it: the two ids are one result for the property rules to combine,
/// Shared's total, with no match, a copy; each attribute's provenance names its own source by its
/// path and the merge it enters by.
#[test]
fn class_t1_matches_owned_attributes_for_the_property_rules() {
    let (result, checked, _) = transformed(&classes(false, false), 1);
    assert_eq!(checked.outcome, Outcome::NoneFound);
    let order = result_key(CLASS, &[10, 20]);
    assert_eq!(made(&result, &order), Some(Made::Combined));
    let id_key = held(Role::Member, PROPERTY, &order, &[50, 51]);
    assert_eq!(made(&result, &id_key), Some(Made::Combined));
    assert_eq!(made(&result, &held(Role::Member, PROPERTY, &order, &[52])), Some(Made::Copied(id(52))));
    let ids: Vec<&Contribution> = result.contributions.provenance.contributions.iter().filter(|c| c.result == id_key).collect();
    assert_eq!(ids, [&by(&id_key, 50, 1, 0, "Sales::Order::id"), &by(&id_key, 51, 2, 40, "Shared::Order::id")]);
}

/// Class T2: nested classifiers merge recursively by the same rules: Line, nested in Order, and
/// Note, nested in Line two levels down, are each one result keyed under its holder's, Note's
/// attribute text matched inside it; the attributes typed by either side's Note point at the one
/// result Note.
#[test]
fn class_t2_merges_nested_classifiers_at_any_depth_keyed_and_rewritten() {
    let (result, _, _) = transformed(&classes(false, false), 1);
    let line = held(Role::Element, CLASS, &result_key(CLASS, &[10, 20]), &[11, 21]);
    let note = held(Role::Element, CLASS, &line, &[12, 22]);
    for key in [&line, &note, &held(Role::Member, PROPERTY, &note, &[60, 61])] {
        assert_eq!(made(&result, key), Some(Made::Combined), "{key:?}");
    }
    for n in [12, 22] {
        assert_eq!(result.rewrites.get(&id(n)), Some(&Target::Result(note.clone())));
    }
    // An unnamed class nested in each Order matches nothing, a copy each, and the package rules,
    // which check a package's classifiers, find nothing about it.
    let mut st =
        build(&[(PACKAGE, 1, "Sales", 0), (PACKAGE, 2, "Shared", 0), (CLASS, 10, "Order", 1), (CLASS, 20, "Order", 2)], &[(40, 1, 2)], &[], false);
    for (n, owner) in [(11, 10), (21, 20)] {
        let nested = st.create_with_uuid(CLASS, id(n)).unwrap();
        st.push(obj(&st, owner), class::NESTED_CLASSIFIER, Value::Ref(nested)).unwrap();
    }
    let (result, checked, _) = transformed(&st, 1);
    for n in [11, 21] {
        assert_eq!(made(&result, &held(Role::Element, CLASS, &result_key(CLASS, &[10, 20]), &[n])), Some(Made::Copied(id(n))));
    }
    assert_eq!((checked.outcome, checked.findings), (Outcome::NoneFound, vec![]));
}

/// An Enumeration and a PrimitiveType are kinds of DataType, so they merge by the data type rules
/// as the DataType Money does: Kind's literals matched by name, high one result and Shared's low a
/// copy, and Cents's and Money's attributes one result each. Every classifier family is decided by
/// metaclass: the classes, data types and association classes merge their members, an interface
/// and a plain association do not.
#[test]
fn enumerations_and_primitive_types_merge_as_data_types() {
    let st = classes(false, false);
    let (result, _, _) = transformed(&st, 1);
    let kind = result_key(ENUMERATION, &[13, 23]);
    assert_eq!(made(&result, &held(Role::Member, ENUMERATION_LITERAL, &kind, &[62, 63])), Some(Made::Combined));
    assert_eq!(made(&result, &held(Role::Member, ENUMERATION_LITERAL, &kind, &[64])), Some(Made::Copied(id(64))));
    for (metatype, holder, attribute) in [(PRIMITIVE_TYPE, [14, 24], [65, 66]), (DATA_TYPE, [17, 27], [67, 68])] {
        let attribute = held(Role::Member, PROPERTY, &result_key(metatype, &holder), &attribute);
        assert_eq!(made(&result, &attribute), Some(Made::Combined));
    }
    let families: Vec<(ClassId, bool)> = CLASSIFIERS.iter().chain([&ASSOCIATION]).map(|&c| (c, merges_members(&st, c))).collect();
    let expected = [CLASS, ENUMERATION, DATA_TYPE, PRIMITIVE_TYPE, ASSOCIATION_CLASS];
    assert_eq!(families, CLASSIFIERS.iter().chain([&ASSOCIATION]).map(|&c| (c, expected.contains(&c))).collect::<Vec<_>>());
}

/// An Interface is not a Class: matching interfaces are exact copies by the general rules, the
/// receiving Port kept and its attribute part of it with no result of its own; when the two Ports'
/// attributes differ, C4 refuses them, which the class rules would have merged.
#[test]
fn an_interface_is_not_merged_as_a_class() {
    let (result, _, _) = transformed(&classes(false, false), 1);
    assert_eq!(made(&result, &result_key(INTERFACE, &[15, 25])), Some(Made::Kept(id(15))));
    assert!(!has_result(&result, 70) && !has_result(&result, 71));
    let checked = general(&classes(true, false), 1);
    let port = found(Rule::GeneralC4, FindingStatus::Violation, &[15, 25], &["Sales::Port", "Shared::Port"]);
    assert!(checked.findings.contains(&port), "{:?}", checked.findings);
}

/// An AssociationClass is a Class and an Association at once: the matching Jobs are one result to
/// combine, their attribute hours matched by the class rules, and their own ends left to the
/// association rules, part of the result with none of their own.
#[test]
fn an_association_class_takes_the_class_rules_and_leaves_its_ends() {
    let (result, _, _) = transformed(&classes(false, false), 1);
    let job = result_key(ASSOCIATION_CLASS, &[16, 26]);
    assert_eq!(made(&result, &job), Some(Made::Combined));
    assert_eq!(made(&result, &held(Role::Member, PROPERTY, &job, &[72, 73])), Some(Made::Combined));
    assert!(!has_result(&result, 74) && !has_result(&result, 75));
}

/// A member of a kind with no merge rules of its own, a reception, gets a result by the general
/// rules: the two pings, exact copies, are one result kept as the receiving one, Shared's pong a
/// copy; when the pings differ, C4 refuses them, named by their paths from their packages, and C5
/// the merge. The operations are left to the operation rules, which match them by signature.
#[test]
fn members_with_no_rules_of_their_own_get_general_records() {
    let (result, _, _) = transformed(&classes(false, false), 1);
    let order = result_key(CLASS, &[10, 20]);
    assert_eq!(made(&result, &held(Role::Member, RECEPTION, &order, &[53, 54])), Some(Made::Kept(id(53))));
    assert_eq!(made(&result, &held(Role::Member, RECEPTION, &order, &[55])), Some(Made::Copied(id(55))));
    assert!(!has_result(&result, 56) && !has_result(&result, 57));
    // Sales sits in the project's model, which its path does not name.
    let mut st = classes(true, false);
    let model = st.create(archforge_core::MODEL).unwrap();
    archforge_core::ModelObj::set_name(&mut st, model, Some("Shop")).unwrap();
    let sales = obj(&st, 1);
    archforge_core::ModelObj::push_member(&mut st, model, Value::Ref(sales)).unwrap();
    let checked = general(&st, 1);
    let ping = found(Rule::GeneralC4, FindingStatus::Violation, &[53, 54], &["Sales::Order::ping", "Shared::Order::ping"]);
    assert!(checked.findings.contains(&ping), "{:?}", checked.findings);
    assert_eq!(checked.outcome, Outcome::Refused);
}

/// A member's C4 path runs from the package nearest it, of any kind: Sales merges the profile
/// Audit, both in the project's model, and each holds the class Log with the reception ping, Audit's
/// abstract. The two pings are named from Sales and from Audit, never from the model above them.
#[test]
fn a_member_s_c4_path_runs_from_its_package_of_any_kind() {
    let mut st =
        build(&[(PACKAGE, 1, "Sales", 0), (PROFILE, 2, "Audit", 0), (CLASS, 10, "Log", 1), (CLASS, 20, "Log", 2)], &[(40, 1, 2)], &[], false);
    for (n, owner) in [(11, 10), (21, 20)] {
        let ping = st.create_with_uuid(RECEPTION, id(n)).unwrap();
        st.set(ping, named_element::NAME, Value::str("ping")).unwrap();
        st.push(obj(&st, owner), class::OWNED_RECEPTION, Value::Ref(ping)).unwrap();
    }
    st.set(obj(&st, 21), behavioral_feature::IS_ABSTRACT, Value::Bool(true)).unwrap();
    let model = st.create(archforge_core::MODEL).unwrap();
    archforge_core::ModelObj::set_name(&mut st, model, Some("Shop")).unwrap();
    for n in [1, 2] {
        let package = obj(&st, n);
        archforge_core::ModelObj::push_member(&mut st, model, Value::Ref(package)).unwrap();
    }
    let ping = found(Rule::GeneralC4, FindingStatus::Violation, &[11, 21], &["Sales::Log::ping", "Audit::Log::ping"]);
    let c5 = found(Rule::GeneralC5, FindingStatus::Violation, &[40], &["Sales → Audit"]);
    assert_eq!(general(&st, 1).findings, vec![ping, c5]);
}

/// The same results, keys, rewrites, findings and work with everything stored backwards.
#[test]
fn the_same_classifier_merge_in_the_reversed_store_order() {
    for differ in [false, true] {
        assert_eq!(transformed(&classes(differ, true), 1), transformed(&classes(differ, false), 1));
        assert_eq!(general(&classes(differ, true), 1), general(&classes(differ, false), 1));
    }
}

/// Matching members spends from the request's budget: one unit short of what it needs fails the
/// evaluation; and classes nested deeper than the depth cap fail it, at the cap they are matched.
#[test]
fn a_reached_cap_fails_the_classifier_merge_and_its_evaluation() {
    let st = classes(false, false);
    let (_, _, needed) = transformed(&st, 1);
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - needed + 1).unwrap();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(&st, obj(&st, 1), &mut evaluation);
    let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
    assert_eq!((result.map(|_| ()), evaluation.finish().map(|_| ())), (Err(MatchingError::Failed(reached)), Err(reached)));
    // Sales holds one class, and each class nests the next: the package's results are one level
    // down, each nested class one more.
    for (levels, passes) in [(MAX_DEPTH, true), (MAX_DEPTH + 1, false)] {
        let mut st = build(&[(PACKAGE, 1, "Sales", 0), (CLASS, 2, "Outer", 1)], &[], &[], false);
        let mut at = obj(&st, 2);
        for level in 1..levels {
            let [high, low] = u16::try_from(level).unwrap().to_be_bytes();
            let nested = st.create_with_uuid(CLASS, Uuid([0xEE, high, low, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
            st.set(nested, named_element::NAME, Value::str("Inner")).unwrap();
            st.push(at, class::NESTED_CLASSIFIER, Value::Ref(nested)).unwrap();
            at = nested;
        }
        let mut budget = Budget::new();
        let mut evaluation = Evaluation::new(Checking::StoredModel, HERE, &mut budget);
        let matched = matching(&st, obj(&st, 1), &mut evaluation);
        if passes {
            assert_eq!(matched.map(|m| m.len()).ok(), Some(usize::try_from(levels).unwrap() + 1));
        } else {
            let reached = Failed::Limit(LimitReached { resource: Resource::Depth, attempted: MAX_DEPTH + 1, cap: MAX_DEPTH });
            assert_eq!((matched, evaluation.finish()), (Err(MatchingError::Failed(reached)), Err(reached)));
        }
    }
}
