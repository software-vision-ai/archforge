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
//! Types (AR-618), C6's seven cases one fixture each: an unmatched untyped element and untyped
//! exact copies keep an absent type; a type absent on one side is unresolved, never a violation;
//! one type, or types with one result, give that result; different classes with a common supertype,
//! also through the results, are unresolved with every alternative and no supertype invented, and
//! unrelated ones a violation; other different types a violation, which dominates; a dangling type
//! the integrity error, never unresolved; a type no rewrite reaches yet unresolved; the same answer
//! in the reversed store order; the work cap fails the evaluation.
//!
//! Fields (AR-620): each combined result's fields by T5–T13, one paired-value fixture per field, each
//! receiving value with each merged one in both directions: private only when both are (T5);
//! abstract, final and leaf only when both are, derived when either is (T6–T8, T13); the lesser
//! lower and the greater upper bound, over three too (T9, T10); every stereotype with all its
//! applications, differing values unresolved (T11); every redefinition once where T4 points it, one
//! with no result yet unresolved (T12); C5 last; the same in the reversed store order; the work cap
//! fails the evaluation.
//!
//! Class and data type rules (AR-621): a class's owned attributes are matched under its result
//! (T1) and its nested classifiers merged recursively, two levels deep keyed under their holders and
//! rewritten (T2); an Enumeration and a PrimitiveType merge as DataTypes; an Interface is no Class,
//! an exact copy by the general rules; an AssociationClass takes the class rules and its ends the
//! association rules; a member of a kind with no rules of its own gets a general record, C4
//! naming it by its path from its package of any kind, and an operation is left to the operation
//! rules; the same answer in the reversed store order; the work and depth caps fail the evaluation.
//!
//! References and redefinitions (AR-619): C7 refuses an authored reference from a receiving element
//! to a merged one, the diamond's farther package's too, naming both, and leaves alone the exempt
//! ElementImport, derived references, T4's rewrites, references outside the merge or to no element,
//! the merged side's own and the receiving package's; C8 keeps differing redefinitions that stay
//! valid, refuses a redefined leaf, a foreign redefinition context and Property's inconsistent
//! types, bounds and composites, and is unresolved where no published formula settles it,
//! checking only combined results' rewritten redefinitions, each result read as T5–T13 and C6 give
//! it and an element outside the merge as itself; the same in the reversed store order;
//! each target and side read once; the work cap fails the evaluation.
//!
//! Property rules (AR-622): a property without a match is copied as it is (T1); matching ones are
//! combined, read-only only when both are and ordered when either is (T3, T4); C1 and C2 refuse
//! differing static or unique flags, naming both; C3 leaves constraints of different expressions
//! unresolved, one finding a pair, and one constraint, copies of one expression, an interval
//! constraint's own specification or one property's own constraints alone; T2 leaves a difference
//! no rule settles unresolved, a default value, an aggregation, qualifiers' order, an association
//! or comments, references compared where T4 points them, unordered lists of references or
//! comments in any order and ordered ones in theirs, and none a rule settles; only combined
//! properties are read; the same in the reversed store order; the work cap fails the evaluation.
//!
//! Property T5–T8 (AR-623): a result subsets every derived union either property subsets, once,
//! where T4 points it, one outside the merge as itself and one without a rewrite unresolved, and a
//! subset of a derived union is no difference T2 finds, while any other subset is (T5); every
//! constraint of either applies to the result once, matching ones as their one result, and one held
//! inside a result's element without a result of its own leaves them unresolved (T6); a result is
//! unique only when both are (T7); its type is the result of their types (T8); the same fields,
//! findings and work in the reversed store order; the work cap fails the evaluation.
//!
//! Operation rules (AR-625): operations match by name and the order and types of their parameters
//! other than the return one, types read where T4 points them, so overloads and the same types in
//! another order are results of their own, each holding its parameters matched by place; a
//! parameter type pointing nowhere leaves the match unsettled (T1); the provenance of a merged
//! operation and its parameters, the parameters merged as properties, a constraint included (T2);
//! C1 refuses parameters differing in isUnique and C6 return types that do not conform; C2 refuses a
//! merged query matched by a receiving operation that is not one; T2 leaves a difference no rule
//! settles unresolved; the same in the reversed store order; the work cap fails the evaluation.
//!
//! Enumeration and constraint rules (AR-626): C1 refuses matching literals in another order, naming
//! both enumerations, two merged ones too; T1 orders the result's literals keeping every
//! enumeration's order, ties broken by the literals' UUIDs, the same in the reversed store order;
//! three enumerations that agree pairwise but allow no order leave T1 unresolved, as matching
//! literals differing in a characteristic no rule settles do. A constraint is never evaluated: two
//! brought together by one result, of different elements or matching each other, are unresolved
//! (C1) unless their expressions are the same text, a body no parser could read included, and
//! matching properties' are the property C3's; each result of two or more elements has every
//! constraint of any once (T1), one without a rewrite unresolved, a parameter's left to the
//! property T6; the same in the reversed store order; the work cap fails the evaluation.
//!
//! Association rules (AR-624): matching binary associations merge as classifiers, each end mapped
//! onto the other's of its name and type in either member order, unnamed ones by type, each pair one
//! result held by the association's (T1); ends that pair off both ways or no way leave the match
//! unresolved; n-ary associations take the default rule, exact copies or C4's, an n-ary association
//! class merging as a class with its ends compared (C1); C2 refuses a merged composite end on a
//! receiving one that is not, the aggregation staying the property T2's; C3 refuses a merged own
//! end on a receiving attribute, and an end some associations and some classes own is unresolved;
//! a resulting end is navigable when either is (T2); the same in the reversed store order; the work
//! grows with the ends compared, and the cap fails the evaluation.
//!
//! The merge check (AR-627): every rule in one order, C5 last, the same findings and work in the
//! reversed store order; a pair the property C3 and the constraint C1 both find reported once; the
//! package rules C1 and C2 leaving associations out, an association class checked as a class.
#![allow(clippy::unwrap_used, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use archforge_mof::{ClassId, CompositeSlabs, Delta, Invalid, Obj, Op, PropId, Store, Uuid, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_uml::effective::{Contribution, Inspected, LocalKey, Role, RouteEdge, RouteKind, SourceRef, Status};
use archforge_uml::findings::{Finding, FindingStatus, Site};
use archforge_uml::imports::ImportRoute;
use archforge_uml::limits::{Budget, LimitReached, MAX_DEPTH, MAX_WORK, Resource};
use archforge_uml::merge::associations::navigability;
use archforge_uml::merge::classifiers::merges_members;
use archforge_uml::merge::constraints::constraints;
use archforge_uml::merge::contributions::{Contributions, contributions};
use archforge_uml::merge::enumerations::enumerations;
use archforge_uml::merge::fields::{Fields, combine, fields};
use archforge_uml::merge::general::{exact_copies, exact_copy, valid};
use archforge_uml::merge::matching::{Matched, MatchingError, matching};
use archforge_uml::merge::operations::operations;
use archforge_uml::merge::properties::{properties, unsettled};
use archforge_uml::merge::redefinitions::redefinitions;
use archforge_uml::merge::references::references;
use archforge_uml::merge::transformations::{Made, Target, Transformed, transform};
use archforge_uml::merge::types::{ResultType, types};
use archforge_uml::merge::{Checked, Checking, Evaluation, Failed, Outcome, Rule, check};
use archforge_uml::{
    ACTOR, ASSOCIATION, ASSOCIATION_CLASS, AggregationKind, CLASS, CLASSIFIERS, COMMENT, CONSTRAINT, DATA_TYPE, DEPENDENCY, ELEMENT_IMPORT,
    ENUMERATION, ENUMERATION_LITERAL, GENERALIZATION, INSTANCE_SPECIFICATION, INSTANCE_VALUE, INTERFACE, INTERVAL, INTERVAL_CONSTRAINT,
    LITERAL_INTEGER, LITERAL_STRING, LITERAL_UNLIMITED_NATURAL, OPAQUE_EXPRESSION, OPERATION, PACKAGE, PACKAGE_MERGE, PARAMETER, PRIMITIVE_TYPE,
    PROFILE, PROPERTY, ParameterDirectionKind, RECEPTION, SLOT, STEREOTYPE, TEMPLATE_PARAMETER, TEMPLATE_SIGNATURE, USE_CASE, VisibilityKind,
    association, behavioral_feature, class, classifier, comment, constraint, data_type, dependency, element, element_import, enumeration, feature,
    generalization, instance_specification, interface, interval_constraint, literal_integer, literal_string, literal_unlimited_natural,
    multiplicity_element, named_element, namespace, opaque_expression, operation, package, package_merge, packageable_element, parameter,
    parameterable_element, profiles, property, redefinable_element, slot, structural_feature, template_signature, templateable_element,
    typed_element,
};

/// The revision the tests' evaluations read.
const HERE: Inspected = Inspected::Working { history: 7, revision: 3 };

/// The site at `text` as agents read it: an import's or a merge's two ends, `Sales → Shared`, or an
/// element's path, each of its names before a `::`.
fn site(text: &str) -> Site {
    let path = |p: &str| p.split("::").collect();
    match text.split_once(" → ") {
        Some((from, to)) => Site::Between([path(from), path(to)]),
        None => Site::Element(path(text)),
    }
}

/// A finding of a merge rule with `status`, about one source.
fn finding(status: FindingStatus) -> Finding {
    Finding { rule: Rule::GeneralC6.id(), status, subjects: Box::new([Uuid([1; 16])]), paths: Box::new([site("Sales")]), inspected: HERE }
}

/// The catalogue is every numbered item of the merge clauses, in order, each id with its clause,
/// then the two integrity rules: a dangling type, and two merges' conflicting results (AR-874).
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
    expected.push(("merge.integrity.conflicting-results".into(), "UML 2.5.1 §12.2.3.3 T4".into()));
    let catalogue: Vec<(String, String)> = Rule::ALL.iter().map(|r| (r.id().into(), r.clause().into())).collect();
    assert_eq!(catalogue, expected);
    assert_eq!(Rule::ALL.len(), 53);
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
    evaluation.find(Rule::ConstraintC1, FindingStatus::Unresolved, Box::new([Uuid([2; 16])]), Box::new([site("Sales::Order")]));
    let checked = evaluation.finish().unwrap();
    let found = Finding {
        rule: "merge.constraint.C1",
        status: FindingStatus::Unresolved,
        subjects: Box::new([Uuid([2; 16])]),
        paths: Box::new([site("Sales::Order")]),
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
            evaluation.find(Rule::GeneralC1, status, Box::new([Uuid([3; 16])]), Box::new([site("Sales")]));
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
    let (subjects, paths) = (subjects.iter().copied().map(id).collect(), paths.iter().map(|p| site(p)).collect());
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
    Contribution {
        result: Arc::clone(result),
        source: SourceRef { source: id(n), package: id(package), inspected: HERE, route, path: path.split("::").collect() },
    }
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
/// way is one route edge; a nested result is keyed under its holder's key, its source's package the
/// merged package its routes end at.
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
        by(&tax, 23, 2, 50, "S::Billing::Tax"),
        by(&billing, 22, 2, 50, "S::Billing"),
        by(&billing, 42, 4, 50, "U::Billing"),
        by(&billing, 42, 4, 51, "U::Billing"),
        by(&invoice, 43, 4, 50, "U::Billing::Invoice"),
        by(&invoice, 43, 4, 51, "U::Billing::Invoice"),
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
        paths: Box::new([site("Sales → Shared")]),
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
                evaluation.find(Rule::GeneralC6, status, Box::new([id(9)]), Box::new([site("X")]));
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

/// Sales (1) merges Shared (2), which merges Extra (4); Sales and Shared each have a class Amount
/// and a class Tier, Sales also the class Order with Line nested in it and the interface Gate with
/// Hook nested in it; Lib (3), outside the merge, has the classes Base, Money, Gold and Silver
/// (both specializing Base), Plain (specializing itself, as a damaged model might), Bronze and Iron
/// (specializing Sales's and Shared's Tier), and the interfaces Port and Plug, both specializing
/// Socket; Ghost is held by nothing.
const TYPES: &[Part] = &[
    (PACKAGE, 1, "Sales", 0),
    (PACKAGE, 2, "Shared", 0),
    (PACKAGE, 3, "Lib", 0),
    (PACKAGE, 4, "Extra", 0),
    (CLASS, 15, "Amount", 1),
    (CLASS, 17, "Tier", 1),
    (CLASS, 18, "Order", 1),
    (INTERFACE, 16, "Gate", 1),
    (CLASS, 25, "Amount", 2),
    (CLASS, 27, "Tier", 2),
    (CLASS, 30, "Base", 3),
    (CLASS, 31, "Money", 3),
    (CLASS, 32, "Gold", 3),
    (CLASS, 33, "Silver", 3),
    (CLASS, 34, "Plain", 3),
    (INTERFACE, 35, "Port", 3),
    (INTERFACE, 36, "Plug", 3),
    (CLASS, 37, "Ghost", 0),
    (CLASS, 38, "Bronze", 3),
    (CLASS, 39, "Iron", 3),
    (INTERFACE, 42, "Socket", 3),
];

/// [`TYPES`] with the instance values `(n, package, name, type)` (type 0 for none), stored forwards
/// or backwards, and Ghost then destroyed without its references, so a type of Ghost dangles.
fn typed(values: &[(u8, u8, &'static str, u8)], reversed: bool) -> Store {
    typed_with(values, &[], reversed)
}

/// [`typed`] with the attributes `(n, class, name, type)` too, each typed, added in the order given
/// or in reverse.
fn typed_with(values: &[(u8, u8, &'static str, u8)], attributes: &[(u8, u8, &str, u8)], reversed: bool) -> Store {
    let parts: Vec<Part> = TYPES.iter().copied().chain(values.iter().map(|&(n, holder, name, _)| (INSTANCE_VALUE, n, name, holder))).collect();
    let mut st = build(&parts, &[(40, 1, 2), (41, 2, 4)], &[], reversed);
    let mut attributes = attributes.to_vec();
    if reversed {
        attributes.reverse();
    }
    for (n, owner, name, ty) in attributes {
        let a = st.create_with_uuid(PROPERTY, id(n)).unwrap();
        st.set(a, named_element::NAME, Value::str(name)).unwrap();
        st.set(a, typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
        st.push(obj(&st, owner), class::OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
    }
    let line = st.create_with_uuid(CLASS, id(19)).unwrap();
    st.set(line, named_element::NAME, Value::str("Line")).unwrap();
    st.push(obj(&st, 18), class::NESTED_CLASSIFIER, Value::Ref(line)).unwrap();
    let hook = st.create_with_uuid(CLASS, id(29)).unwrap();
    st.set(hook, named_element::NAME, Value::str("Hook")).unwrap();
    st.push(obj(&st, 16), interface::NESTED_CLASSIFIER, Value::Ref(hook)).unwrap();
    for (n, specific, general) in [(90, 32, 30), (91, 33, 30), (92, 38, 17), (93, 39, 27), (94, 35, 42), (95, 36, 42), (96, 34, 34)] {
        let g = st.create_with_uuid(GENERALIZATION, id(n)).unwrap();
        st.push(obj(&st, specific), classifier::GENERALIZATION, Value::Ref(g)).unwrap();
        st.set(g, generalization::GENERAL, Value::Ref(obj(&st, general))).unwrap();
    }
    let mut values = values.to_vec();
    if reversed {
        values.reverse();
    }
    for (n, _, _, ty) in values.into_iter().filter(|&(.., ty)| ty != 0) {
        st.set(obj(&st, n), typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
    }
    st.apply_delta(&Delta(vec![Op::Destroy { obj: obj(&st, 37), class: CLASS, uuid: id(37) }])).unwrap();
    st
}

/// The transformed merges of Sales, checked as `checking` on a fresh budget, then C6, then C5: the
/// transformation, the result types, the finished check and the work spent.
fn typed_run(st: &Store, checking: Checking) -> (Transformed, Vec<Option<ResultType>>, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(checking, HERE, &mut budget);
    let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
    let found = types(st, &result, &mut evaluation).unwrap();
    valid(st, obj(st, 1), &mut evaluation).unwrap();
    let checked = evaluation.finish().unwrap();
    (result, found, checked, budget.spent())
}

/// The type of the instance value result made of `sources`, from a run.
fn type_at(run: &(Transformed, Vec<Option<ResultType>>, Checked, u64), sources: &[u8]) -> Option<ResultType> {
    let key = result_key(INSTANCE_VALUE, sources);
    let keys = run.0.contributions.keys.iter().zip(&run.1);
    keys.filter(|(k, _)| k.as_ref() == Some(&key)).map(|(_, ty)| ty.clone()).next().flatten()
}

/// The C5 finding over Sales's merge of Shared with `status`.
fn c5(status: FindingStatus) -> Finding {
    found(Rule::GeneralC5, status, &[40], &["Sales → Shared"])
}

/// Case 1: an untyped element without a match is copied (T1) with its type absent, and nothing is
/// found about it.
#[test]
fn c6_an_unmatched_untyped_element_keeps_its_absent_type() {
    let run = typed_run(&typed(&[(60, 1, "solo", 0)], false), Checking::ProposedEdit);
    assert_eq!((type_at(&run, &[60]), made(&run.0, &result_key(INSTANCE_VALUE, &[60]))), (Some(ResultType::Absent), Some(Made::Copied(id(60)))));
    assert_eq!((run.2.outcome, run.2.findings), (Outcome::NoneFound, vec![]));
}

/// Case 2: untyped exact copies keep the receiving definition (T2), absent type included, with
/// nothing found by C4 or C6.
#[test]
fn c6_untyped_exact_copies_keep_the_receiving_absent_type() {
    let st = typed(&[(60, 1, "blank", 0), (70, 2, "blank", 0)], false);
    let run = typed_run(&st, Checking::ProposedEdit);
    assert_eq!(made(&run.0, &result_key(INSTANCE_VALUE, &[60, 70])), Some(Made::Kept(id(60))));
    assert_eq!((type_at(&run, &[60, 70]), run.2.findings), (Some(ResultType::Absent), vec![]));
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    exact_copies(&st, &run.0.contributions.matched, &mut evaluation).unwrap();
    assert_eq!(evaluation.finish().unwrap().findings, vec![]);
}

/// Case 3: a type absent on one side is no violation; the result type is unresolved with each
/// source's own, Not fully verified.
#[test]
fn c6_a_type_absent_on_one_side_is_unresolved_never_a_violation() {
    let run = typed_run(&typed(&[(60, 1, "half", 31), (70, 2, "half", 0)], false), Checking::ProposedEdit);
    assert_eq!(type_at(&run, &[60, 70]), Some(ResultType::Unresolved(Box::new([(id(60), Some(id(31))), (id(70), None)]))));
    let c6 = found(Rule::GeneralC6, FindingStatus::Unresolved, &[60, 70], &["Sales::half", "Shared::half"]);
    assert_eq!((run.2.outcome, run.2.findings), (Outcome::NotFullyVerified, vec![c6, c5(FindingStatus::Unresolved)]));
}

/// Case 4: one type gives its result through T4's rewrites: Money, outside the merge, itself, and
/// Sales's and Shared's Amount the one result Amount; an unmatched typed element the same way.
#[test]
fn c6_the_same_type_maps_to_its_result() {
    let values = [(60, 1, "cost", 31), (70, 2, "cost", 31), (61, 1, "fee", 15), (71, 2, "fee", 25), (62, 1, "own", 31)];
    let run = typed_run(&typed(&values, false), Checking::ProposedEdit);
    let money = Some(ResultType::Resolved(Target::Authored(id(31))));
    assert_eq!((type_at(&run, &[60, 70]), type_at(&run, &[62])), (money.clone(), money));
    assert_eq!(type_at(&run, &[61, 71]), Some(ResultType::Resolved(Target::Result(result_key(CLASS, &[15, 25])))));
    assert_eq!((run.2.outcome, run.2.findings), (Outcome::NoneFound, vec![]));
}

/// Case 5: different classes conform through a common supertype, Gold and Silver through Base,
/// Gold and Base, and Bronze and Iron through the result Tier their supertypes make; each result
/// type is unresolved with every alternative, never Base or Tier invented. Each source's type and
/// each classifier's generalizations cost one unit. Gold and the unrelated Plain are a violation.
#[test]
fn c6_different_classes_conform_by_a_common_supertype_none_invented() {
    let values = [(60, 1, "prize", 32), (70, 2, "prize", 33), (61, 1, "rank", 32), (71, 2, "rank", 30), (62, 1, "step", 38), (72, 2, "step", 39)];
    let st = typed(&values, false);
    let run = typed_run(&st, Checking::ProposedEdit);
    // The 6 types read; Gold, Base and Silver, Base walked up with one generalization each; Gold,
    // Base and Base with one; Bronze, Tier, Tier and Iron, Tier, Tier with one generalization and,
    // once per walk, the result Tier's other source followed: 13 classifiers, and 5 generalizations
    // and 2 other sources followed; and C5's one merge read.
    assert_eq!(run.3, transformed(&st, 1).2 + 6 + 13 + 7 + 1);
    // A third Tier, in Extra, which Shared merges, makes the result Tier one of three sources: each
    // of the two walks through it reads one more classifier and follows one more source, a cost
    // linear in the result's sources.
    let mut wide = typed(&values, false);
    let tier = wide.create_with_uuid(CLASS, id(26)).unwrap();
    wide.set(tier, named_element::NAME, Value::str("Tier")).unwrap();
    wide.push(obj(&wide, 4), package::PACKAGED_ELEMENT, Value::Ref(tier)).unwrap();
    assert_eq!(typed_run(&wide, Checking::ProposedEdit).3, transformed(&wide, 1).2 + 6 + 15 + 9 + 1);
    let mut expected = Vec::new();
    for ((a, ta), (b, tb), name) in [((60, 32), (70, 33), "prize"), ((61, 32), (71, 30), "rank"), ((62, 38), (72, 39), "step")] {
        let alternatives = Box::new([(id(a), Some(id(ta))), (id(b), Some(id(tb)))]);
        assert_eq!(type_at(&run, &[a, b]), Some(ResultType::Unresolved(alternatives)), "{name}");
        expected.push(found(Rule::GeneralC6, FindingStatus::Unresolved, &[a, b], &[&format!("Sales::{name}"), &format!("Shared::{name}")]));
    }
    expected.push(c5(FindingStatus::Unresolved));
    assert_eq!((run.2.outcome, run.2.findings), (Outcome::NotFullyVerified, expected));

    let run = typed_run(&typed(&[(60, 1, "odd", 32), (70, 2, "odd", 34)], false), Checking::ProposedEdit);
    let c6 = found(Rule::GeneralC6, FindingStatus::Violation, &[60, 70], &["Sales::odd", "Shared::odd"]);
    assert_eq!((type_at(&run, &[60, 70]), run.2.findings), (None, vec![c6, c5(FindingStatus::Violation)]));
}

/// Case 6: other different types do not conform, two interfaces even with a common supertype, or a
/// class and an interface: a violation that dominates a type unresolved beside it.
#[test]
fn c6_other_different_types_are_a_violation_that_dominates() {
    let values = [(60, 1, "half", 31), (70, 2, "half", 0), (61, 1, "link", 35), (71, 2, "link", 36), (62, 1, "mixed", 32), (72, 2, "mixed", 35)];
    let run = typed_run(&typed(&values, false), Checking::ProposedEdit);
    assert_eq!((type_at(&run, &[61, 71]), type_at(&run, &[62, 72])), (None, None));
    let expected = vec![
        found(Rule::GeneralC6, FindingStatus::Unresolved, &[60, 70], &["Sales::half", "Shared::half"]),
        found(Rule::GeneralC6, FindingStatus::Violation, &[61, 71], &["Sales::link", "Shared::link"]),
        found(Rule::GeneralC6, FindingStatus::Violation, &[62, 72], &["Sales::mixed", "Shared::mixed"]),
        c5(FindingStatus::Violation),
    ];
    assert_eq!((run.2.outcome, run.2.findings), (Outcome::Refused, expected));
}

/// Case 7: a type reference to no element is the integrity error about the element holding it,
/// matched or not, never an absent or unresolved type: it refuses an edit and makes a stored model
/// invalid. An attribute owned by the copied class Order, no result of its own, is found too. A
/// dangling reference that is no type, Order's generalization of Ghost, fails the walk as before.
#[test]
fn c6_a_dangling_type_is_an_integrity_error_never_unresolved() {
    let st = typed_with(&[(60, 1, "gone", 37), (70, 2, "gone", 31), (61, 1, "lost", 37)], &[(80, 18, "ref", 37)], false);
    let run = typed_run(&st, Checking::ProposedEdit);
    assert_eq!((type_at(&run, &[60, 70]), type_at(&run, &[61])), (None, None));
    let expected = vec![
        found(Rule::DanglingType, FindingStatus::Violation, &[60], &["Sales::gone"]),
        found(Rule::DanglingType, FindingStatus::Violation, &[61], &["Sales::lost"]),
        found(Rule::DanglingType, FindingStatus::Violation, &[80], &["Sales::Order::ref"]),
        c5(FindingStatus::Violation),
    ];
    assert_eq!((run.2.outcome, run.2.findings), (Outcome::Refused, expected.clone()));
    let stored = typed_run(&st, Checking::StoredModel).2;
    assert_eq!((stored.outcome, stored.findings), (Outcome::InvalidStoredModel, expected));
    // A dangling reference read costs what a live one does, and each path a step up per holder:
    // gone and lost one to Sales, ref two to Order and Sales.
    let mut alive = typed_with(&[(60, 1, "gone", 37), (70, 2, "gone", 31), (61, 1, "lost", 37)], &[(80, 18, "ref", 37)], false);
    let ghost = alive.get(obj(&alive, 60), typed_element::TYPE).unwrap().as_ref().unwrap();
    alive.apply_delta(&Delta(vec![Op::Create { obj: ghost, class: CLASS, uuid: id(37) }])).unwrap();
    assert_eq!(transformed(&st, 1).2, transformed(&alive, 1).2 + 4);

    let g = alive.create_with_uuid(GENERALIZATION, id(97)).unwrap();
    alive.push(obj(&alive, 18), classifier::GENERALIZATION, Value::Ref(g)).unwrap();
    alive.set(g, generalization::GENERAL, Value::Ref(ghost)).unwrap();
    alive.apply_delta(&Delta(vec![Op::Destroy { obj: ghost, class: CLASS, uuid: id(37) }])).unwrap();
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    assert_eq!(transform(&alive, obj(&alive, 1), &mut evaluation).err(), Some(MatchingError::Store(Invalid::Dead(ghost))));
}

/// A type held inside a result's element without a result of its own, Hook nested in the interface
/// Gate, whose members are part of it, has no rewrite yet: its result type is unresolved, not taken
/// as itself, nor as Money beside it. Line, nested in the class Order, is a result of its own
/// (class T2), so a type of Line is that result.
#[test]
fn c6_a_type_without_a_rewrite_yet_is_unresolved() {
    let values = [(60, 1, "hook", 29), (61, 1, "mix", 31), (71, 2, "mix", 29), (62, 1, "line", 19)];
    let run = typed_run(&typed(&values, false), Checking::ProposedEdit);
    assert_eq!(type_at(&run, &[60]), Some(ResultType::Unresolved(Box::new([(id(60), Some(id(29)))]))));
    assert_eq!(type_at(&run, &[61, 71]), Some(ResultType::Unresolved(Box::new([(id(61), Some(id(31))), (id(71), Some(id(29)))]))));
    let line = held(Role::Element, CLASS, &result_key(CLASS, &[18]), &[19]);
    assert_eq!(type_at(&run, &[62]), Some(ResultType::Resolved(Target::Result(line))));
    let expected = vec![
        found(Rule::GeneralC6, FindingStatus::Unresolved, &[60], &["Sales::hook"]),
        found(Rule::GeneralC6, FindingStatus::Unresolved, &[61, 71], &["Sales::mix", "Shared::mix"]),
        c5(FindingStatus::Unresolved),
    ];
    assert_eq!(run.2.findings, expected);
}

/// A type without a rewrite yet hides no conflict among the types that have one: Port and Plug in
/// Sales and Shared beside Hook in Extra are a violation, not unresolved.
#[test]
fn c6_a_type_without_a_rewrite_yet_hides_no_violation() {
    let run = typed_run(&typed(&[(60, 1, "plug", 35), (70, 2, "plug", 36), (76, 4, "plug", 29)], false), Checking::ProposedEdit);
    let c6 = found(Rule::GeneralC6, FindingStatus::Violation, &[60, 70, 76], &["Sales::plug", "Shared::plug", "Extra::plug"]);
    assert_eq!(type_at(&run, &[60, 70, 76]), None);
    assert_eq!((run.2.outcome, run.2.findings), (Outcome::Refused, vec![c6, c5(FindingStatus::Violation)]));
}

/// Every case at once: [`typed`]'s instance values for each.
const EVERY_CASE: [(u8, u8, &str, u8); 13] = [
    (60, 1, "solo", 0),
    (61, 1, "blank", 0),
    (71, 2, "blank", 0),
    (62, 1, "half", 31),
    (72, 2, "half", 0),
    (63, 1, "fee", 15),
    (73, 2, "fee", 25),
    (64, 1, "prize", 32),
    (74, 2, "prize", 33),
    (65, 1, "link", 35),
    (75, 2, "link", 36),
    (66, 1, "gone", 37),
    (67, 1, "line", 19),
];

/// The same types, findings and work with everything stored in reverse, Order's attributes with a
/// dangling type among them, so walked in another order.
#[test]
fn the_same_types_in_the_reversed_store_order() {
    let attributes = [(80, 18, "ref", 37), (81, 18, "back", 37)];
    for checking in [Checking::ProposedEdit, Checking::StoredModel] {
        assert_eq!(
            typed_run(&typed_with(&EVERY_CASE, &attributes, true), checking),
            typed_run(&typed_with(&EVERY_CASE, &attributes, false), checking)
        );
    }
}

/// C6 spends from the request's budget: one unit short of what it needs fails the evaluation,
/// never giving types; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_types_and_their_evaluation() {
    let st = typed(&EVERY_CASE, false);
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    types(&st, &transform(&st, obj(&st, 1), &mut evaluation).unwrap(), &mut evaluation).unwrap();
    drop(evaluation);
    let needed = budget.spent();
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation).unwrap();
        let found = types(&st, &result, &mut evaluation);
        let finished = evaluation.finish();
        if passes {
            assert!(found.is_ok() && finished.is_ok());
        } else {
            let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
            assert_eq!((found, finished), (Err(MatchingError::Failed(reached)), Err(reached)));
        }
    }
}

/// The fields of the results of the package `[n; 16]`'s merges that T3 combines, by key, checked
/// as a proposed edit on a fresh budget with C5 last, the finished check and the work spent.
fn combined(st: &Store, n: u8) -> (BTreeMap<Arc<LocalKey>, Fields>, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, n), &mut evaluation).unwrap();
    let found = fields(st, &result, &mut evaluation).unwrap();
    valid(st, obj(st, n), &mut evaluation).unwrap();
    let keyed = result.contributions.keys.iter().zip(found).filter_map(|(key, fields)| Some((key.clone()?, fields?))).collect();
    (keyed, evaluation.finish().unwrap(), budget.spent())
}

/// The names of paired elements, one for each pair.
const PAIRED: [&str; 7] = ["E0", "E1", "E2", "E3", "E4", "E5", "E6"];

/// Sales (1) merging Shared (2), each with an element of `metatype` named `E<i>` for each pair of
/// `values`: Sales's `[10 + i; 16]` holds the pair's first value in `prop`, Shared's `[30 + i; 16]`
/// its second. Stored forwards or backwards.
fn paired(metatype: ClassId, prop: PropId, values: &[(Value, Value)], reversed: bool) -> Store {
    let mut parts = vec![(PACKAGE, 1, "Sales", 0), (PACKAGE, 2, "Shared", 0)];
    for (i, name) in (0..).zip(PAIRED.iter().take(values.len())) {
        parts.extend([(metatype, 10 + i, *name, 1), (metatype, 30 + i, *name, 2)]);
    }
    let mut st = build(&parts, &[(40, 1, 2)], &[], reversed);
    for (i, (receiving, merged)) in (0..).zip(values) {
        st.set(obj(&st, 10 + i), prop, receiving.clone()).unwrap();
        st.set(obj(&st, 30 + i), prop, merged.clone()).unwrap();
    }
    st
}

/// The keys of the paired results of `metatype`, one for each of `count` pairs.
fn pair_keys(metatype: ClassId, count: u8) -> Vec<Arc<LocalKey>> {
    (0..count).map(|i| result_key(metatype, &[10 + i, 30 + i])).collect()
}

/// T6, T7 and T13: a class is abstract, final or a leaf only when both are; T8: an association is
/// derived when either is. Each receiving value with each merged one, in both directions, in either
/// store order, and nothing found.
#[test]
fn t6_to_t8_and_t13_take_both_or_either_value() {
    let (t, f) = (Value::Bool(true), Value::Bool(false));
    let pairs = [(f.clone(), f.clone()), (f.clone(), t.clone()), (t.clone(), f), (t.clone(), t)];
    let both = [false, false, false, true].map(Some);
    let cases: [(ClassId, PropId, [Option<bool>; 4], fn(&Fields) -> Option<bool>); 4] = [
        (CLASS, class::IS_ABSTRACT, both, |f| f.is_abstract),
        (CLASS, classifier::IS_FINAL_SPECIALIZATION, both, |f| f.is_final_specialization),
        (ASSOCIATION, association::IS_DERIVED, [false, true, true, true].map(Some), |f| f.is_derived),
        (CLASS, redefinable_element::IS_LEAF, both, |f| f.is_leaf),
    ];
    for (metatype, prop, expected, read) in cases {
        for reversed in [false, true] {
            let (results, checked, _) = combined(&paired(metatype, prop, &pairs, reversed), 1);
            let got: Vec<Option<bool>> = pair_keys(metatype, 4).iter().map(|key| read(&results[key])).collect();
            assert_eq!(got, expected, "{prop:?}");
            assert_eq!(checked.findings, vec![]);
        }
    }
}

/// T5: private only when both are, public otherwise, protected and package visibility included;
/// a class has no derived flag or bounds, no stereotype and no redefinition here.
#[test]
fn t5_makes_a_result_private_only_when_both_are() {
    use VisibilityKind::{Package, Private, Protected, Public};
    let pairs = [
        (Private, Private),
        (Private, Public),
        (Public, Private),
        (Protected, Private),
        (Private, Package),
        (Package, Package),
        (Protected, Protected),
    ];
    let values: Vec<(Value, Value)> = pairs.iter().map(|(r, m)| (Value::Enum(r.index()), Value::Enum(m.index()))).collect();
    let (results, _, _) = combined(&paired(CLASS, packageable_element::VISIBILITY, &values, false), 1);
    let got: Vec<Option<VisibilityKind>> = pair_keys(CLASS, 7).iter().map(|key| results[key].visibility).collect();
    assert_eq!(got, [Private, Public, Public, Public, Public, Public, Public].map(Some));
    let first = &results[&pair_keys(CLASS, 1)[0]];
    assert_eq!((first.is_derived, first.bounds, first.stereotypes.len(), first.redefinitions.clone()), (None, None, 0, Some(BTreeSet::new())));
}

/// A property `[n; 16]` with the lower bound `lower` and the upper `upper`, each a value of the
/// class given (`[n + 100; 16]` and `[n + 150; 16]`), or none.
fn bounded(st: &mut Store, n: u8, lower: Option<(ClassId, PropId, Value)>, upper: Option<(ClassId, PropId, Value)>) {
    let p = st.create_with_uuid(PROPERTY, id(n)).unwrap();
    for (bound, at, slot) in [(lower, 100, multiplicity_element::LOWER_VALUE), (upper, 150, multiplicity_element::UPPER_VALUE)] {
        let Some((class, prop, value)) = bound else { continue };
        let v = st.create_with_uuid(class, id(n + at)).unwrap();
        st.set(v, prop, value).unwrap();
        st.set(p, slot, Value::Ref(v)).unwrap();
    }
}

/// T9 and T10: the lesser lower bound and the greater upper one, many above every number, in both
/// directions and over three; a bound not given is 1, and so is one that is no literal of its kind.
#[test]
fn t9_and_t10_take_the_lesser_lower_and_the_greater_upper_bound() {
    let low = |n: i64| Some((LITERAL_INTEGER, literal_integer::VALUE, Value::Int(n)));
    let up = |n: Option<u64>| Some((LITERAL_UNLIMITED_NATURAL, literal_unlimited_natural::VALUE, Value::Unlimited(n)));
    let text = || Some((LITERAL_STRING, literal_string::VALUE, Value::str("n")));
    let mut st = bare();
    bounded(&mut st, 10, low(0), up(Some(1)));
    bounded(&mut st, 11, low(1), up(None));
    bounded(&mut st, 12, None, None);
    bounded(&mut st, 13, low(2), up(Some(5)));
    bounded(&mut st, 14, low(3), up(Some(4)));
    bounded(&mut st, 15, low(2), up(Some(3)));
    bounded(&mut st, 16, text(), up(Some(7)));
    bounded(&mut st, 17, low(4), text());
    let cases = [
        ([10, 11], (0, None)),
        ([12, 13], (1, Some(5))),
        ([14, 15], (2, Some(4))),
        ([16, 15], (1, Some(7))),
        ([17, 13], (2, Some(5))),
        ([17, 12], (1, Some(1))),
    ];
    let bounds_of = |st: &Store, sources: &[u8]| {
        let mut budget = Budget::new();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let sources: Vec<Uuid> = sources.iter().copied().map(id).collect();
        let fields = combine(st, PROPERTY, &sources, &[], &BTreeMap::new(), &mut evaluation).unwrap();
        assert_eq!(evaluation.finish().unwrap().findings, vec![]);
        fields.bounds
    };
    for ([a, b], expected) in cases {
        assert_eq!((bounds_of(&st, &[a, b]), bounds_of(&st, &[b, a])), (Some(expected), Some(expected)), "{a} and {b}");
    }
    assert_eq!(bounds_of(&st, &[14, 10, 13]), Some((0, Some(5))));
}

/// Sales (1) merging Shared (2), each with the classes E0 to E3, and the stereotypes A (5) and B
/// (6). Applied: Sales's E0 A, Shared's E0 B; both E1s A with the value x; Sales's E2 A with x and
/// Shared's with y; Shared's E3 B. Each application `[n; 16]` from 70, held by the project's Model
/// (69), its slot `[n + 10; 16]` and value `[n + 20; 16]`, its link `[n + 30; 16]`. Stored forwards
/// or backwards.
fn applied(reversed: bool) -> Store {
    let mut parts = vec![(PACKAGE, 1, "Sales", 0), (PACKAGE, 2, "Shared", 0), (STEREOTYPE, 5, "A", 0), (STEREOTYPE, 6, "B", 0)];
    for (i, name) in (0..).zip(&PAIRED[..4]) {
        parts.extend([(CLASS, 10 + i, *name, 1), (CLASS, 30 + i, *name, 2)]);
    }
    let mut st = build(&parts, &[(40, 1, 2)], &[], reversed);
    let model = st.create_with_uuid(archforge_core::MODEL, id(69)).unwrap();
    let mut applications = vec![(70, 5, 10, None), (71, 6, 30, None), (72, 5, 11, Some("x")), (73, 5, 31, Some("x"))];
    applications.extend([(74, 5, 12, Some("x")), (75, 5, 32, Some("y")), (76, 6, 33, None)]);
    if reversed {
        applications.reverse();
    }
    for (n, stereotype, element, value) in applications {
        let instance = st.create_with_uuid(INSTANCE_SPECIFICATION, id(n)).unwrap();
        st.push(instance, instance_specification::CLASSIFIER, Value::Ref(obj(&st, stereotype))).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(instance)).unwrap();
        if let Some(value) = value {
            let (s, v) = (st.create_with_uuid(SLOT, id(n + 10)).unwrap(), st.create_with_uuid(LITERAL_STRING, id(n + 20)).unwrap());
            st.set(v, literal_string::VALUE, Value::str(value)).unwrap();
            st.push(s, slot::VALUE, Value::Ref(v)).unwrap();
            st.push(instance, instance_specification::SLOT, Value::Ref(s)).unwrap();
        }
        let link = st.create_with_uuid(archforge_core::LINK, id(n + 30)).unwrap();
        st.set(link, archforge_core::link::KIND, Value::Enum(profiles::APPLICATION_LINK.index())).unwrap();
        st.set(link, archforge_core::link::SOURCE, Value::Ref(instance)).unwrap();
        st.set(link, archforge_core::link::TARGET, Value::Ref(obj(&st, element))).unwrap();
    }
    st
}

/// T11: every stereotype applied to either class applies to the result, with all its
/// applications. Two applications of A with the same value are copies; with x and y no rule picks
/// one, so the result keeps both, unresolved, and C5 follows. The same in either store order.
#[test]
fn t11_applies_every_stereotype_and_leaves_differing_values_unresolved() {
    let first = combined(&applied(false), 1);
    let (results, checked, _) = &first;
    let applied_as = |pairs: &[(u8, &[u8])]| -> BTreeMap<Uuid, Box<[Uuid]>> {
        pairs.iter().map(|(stereotype, applications)| (id(*stereotype), applications.iter().copied().map(id).collect())).collect()
    };
    let got: Vec<_> = pair_keys(CLASS, 4).iter().map(|key| results[key].stereotypes.clone()).collect();
    assert_eq!(got, [applied_as(&[(5, &[70]), (6, &[71])]), applied_as(&[(5, &[72, 73])]), applied_as(&[(5, &[74, 75])]), applied_as(&[(6, &[76])])]);
    let t11 = found(Rule::GeneralT11, FindingStatus::Unresolved, &[12, 32], &["Sales::E2", "Shared::E2"]);
    let c5 = found(Rule::GeneralC5, FindingStatus::Unresolved, &[40], &["Sales → Shared"]);
    assert_eq!((checked.outcome, &checked.findings), (Outcome::NotFullyVerified, &vec![t11, c5]));
    assert_eq!(combined(&applied(true), 1), first);
    // The 8 classes and 7 applications read, the two comparisons of A's applications and C5's merge.
    let st = applied(false);
    let compared: u64 = [(72, 73), (74, 75)]
        .iter()
        .map(|&(a, b)| {
            let mut budget = Budget::new();
            exact_copy(&st, obj(&st, a), obj(&st, b), &mut Evaluation::new(Checking::ProposedEdit, HERE, &mut budget)).unwrap();
            budget.spent()
        })
        .sum();
    assert_eq!(first.2, transformed(&st, 1).2 + 8 + 7 + compared + 1);
}

/// Sales (1) merging Shared (2), and Lib (3) with Money (50), merged by neither. Sales's Order (10)
/// redefines its Base (11) and Money; Shared's Order (30) its Base (31) and Extra (33), which Sales
/// lacks. Sales's Line (14) redefines Part (13), nested in Sales's interface Item (12); Shared has a
/// Line (34). Both have a package Docs (15, 35). Stored forwards or backwards.
fn redefining(reversed: bool) -> Store {
    redefining_in(INTERFACE, reversed)
}

/// [`redefining`] with Item of the metaclass `item`, an interface or a class.
fn redefining_in(item: ClassId, reversed: bool) -> Store {
    let parts = [
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (PACKAGE, 3, "Lib", 0),
        (CLASS, 50, "Money", 3),
        (CLASS, 10, "Order", 1),
        (CLASS, 11, "Base", 1),
        (item, 12, "Item", 1),
        (CLASS, 14, "Line", 1),
        (CLASS, 30, "Order", 2),
        (CLASS, 31, "Base", 2),
        (CLASS, 33, "Extra", 2),
        (CLASS, 34, "Line", 2),
        (PACKAGE, 15, "Docs", 1),
        (PACKAGE, 35, "Docs", 2),
    ];
    let mut st = build(&parts, &[(40, 1, 2)], &[], reversed);
    let part = st.create_with_uuid(CLASS, id(13)).unwrap();
    st.set(part, named_element::NAME, Value::str("Part")).unwrap();
    let nested = if item == CLASS { class::NESTED_CLASSIFIER } else { interface::NESTED_CLASSIFIER };
    st.push(obj(&st, 12), nested, Value::Ref(part)).unwrap();
    let mut redefinitions = vec![(10, 11), (10, 50), (30, 31), (30, 33), (14, 13)];
    if reversed {
        redefinitions.reverse();
    }
    for (by, of) in redefinitions {
        st.push(obj(&st, by), classifier::REDEFINED_CLASSIFIER, Value::Ref(obj(&st, of))).unwrap();
    }
    st
}

/// Fields with every field none and no stereotype.
fn fields_of_none() -> Fields {
    let stereotypes = BTreeMap::new();
    Fields {
        visibility: None,
        is_abstract: None,
        is_final_specialization: None,
        is_derived: None,
        bounds: None,
        stereotypes,
        redefinitions: None,
        is_leaf: None,
        is_read_only: None,
        is_ordered: None,
        is_derived_union: None,
        subsets: None,
        constraints: None,
        is_unique: None,
    }
}

/// T12: the result Order redefines the result Base once for both Bases, the result Extra and Money,
/// outside the merge, itself; Base and the package Docs redefine nothing. Line's Part, nested in the
/// interface Item, whose members are part of it, has no result to point at yet, so Line's
/// redefinitions are unresolved. Nested in a class Item, Part is a result of its own (class T2),
/// which Line redefines. The same in either store order.
#[test]
fn t12_applies_every_redefinition_once_where_t4_points_it() {
    let first = combined(&redefining(false), 1);
    let (results, checked, _) = &first;
    let order = [Target::Result(result_key(CLASS, &[11, 31])), Target::Result(result_key(CLASS, &[33])), Target::Authored(id(50))];
    assert_eq!(results[&result_key(CLASS, &[10, 30])].redefinitions, Some(BTreeSet::from(order)));
    assert_eq!(results[&result_key(CLASS, &[11, 31])].redefinitions, Some(BTreeSet::new()));
    assert_eq!(results[&result_key(CLASS, &[14, 34])].redefinitions, None);
    // A package has a visibility and no redefinition, and none of the other fields.
    let docs = Fields { visibility: Some(VisibilityKind::Public), redefinitions: Some(BTreeSet::new()), ..fields_of_none() };
    assert_eq!(results[&result_key(PACKAGE, &[15, 35])], docs);
    let t12 = found(Rule::GeneralT12, FindingStatus::Unresolved, &[14, 34], &["Sales::Line", "Shared::Line"]);
    let c5 = found(Rule::GeneralC5, FindingStatus::Unresolved, &[40], &["Sales → Shared"]);
    assert_eq!(checked.findings, vec![t12, c5]);
    assert_eq!(combined(&redefining(true), 1), first);
    // Copied results have no fields of their own; the 6 classes, 2 packages and 5 redefinitions
    // read, and C5's merge.
    assert!(!results.contains_key(&result_key(CLASS, &[33])) && !results.contains_key(&result_key(CLASS, &[12])));
    assert_eq!(first.2, transformed(&redefining(false), 1).2 + 8 + 5 + 1);
    let (results, checked, _) = combined(&redefining_in(CLASS, false), 1);
    let part = held(Role::Element, CLASS, &result_key(CLASS, &[12]), &[13]);
    assert_eq!(results[&result_key(CLASS, &[14, 34])].redefinitions, Some(BTreeSet::from([Target::Result(part)])));
    assert_eq!(checked.findings, vec![]);
}

/// A combination spends for its receiving and merged elements before it looks any up or collects
/// them: with one unit short, even unknown elements fail on the budget, never as unknown, and with
/// one unit for each it finds the first unknown.
#[test]
fn a_combination_with_no_budget_left_looks_up_nothing() {
    let st = bare();
    let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
    for (left, expected) in [(1, MatchingError::Failed(reached)), (2, MatchingError::Unknown(id(8)))] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        assert_eq!(combine(&st, CLASS, &[id(8)], &[id(9)], &BTreeMap::new(), &mut evaluation), Err(expected));
    }
}

/// A result copied (T1) or kept (T2) has no fields and costs nothing: with not one unit left after
/// the transformation, the fields of Sales's merge of Shared, where Plug is kept and Solo and
/// Other copied, are all none, and the evaluation finishes.
#[test]
fn results_copied_or_kept_cost_nothing() {
    let parts = [
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (INTERFACE, 10, "Plug", 1),
        (INTERFACE, 30, "Plug", 2),
        (CLASS, 11, "Solo", 1),
        (CLASS, 31, "Other", 2),
    ];
    let st = build(&parts, &[(40, 1, 2)], &[], false);
    let (_, _, needed) = transformed(&st, 1);
    let mut budget = Budget::new();
    budget.spend(MAX_WORK - needed).unwrap();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(&st, obj(&st, 1), &mut evaluation).unwrap();
    assert_eq!(result.made, [None, Some(Made::Copied(id(31))), Some(Made::Kept(id(10))), Some(Made::Copied(id(11)))]);
    assert_eq!(fields(&st, &result, &mut evaluation).unwrap(), [None, None, None, None]);
    assert_eq!(evaluation.finish().map(|checked| checked.findings), Ok(vec![]));
}

/// The fields spend from the request's budget, C5 after them: one unit short of what they need
/// fails the evaluation; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_fields_and_their_evaluation() {
    let st = applied(false);
    let (_, _, needed) = combined(&st, 1);
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation)
            .and_then(|t| fields(&st, &t, &mut evaluation))
            .and_then(|_| valid(&st, obj(&st, 1), &mut evaluation));
        let finished = evaluation.finish().map(|_| ());
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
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
/// combine, their attribute hours matched by the class rules, and their own ends worker mapped
/// onto each other by the association rules, one result held by Job's, its navigability T2's.
#[test]
fn an_association_class_takes_the_class_rules_and_the_association_rules() {
    let (result, _, _) = transformed(&classes(false, false), 1);
    let job = result_key(ASSOCIATION_CLASS, &[16, 26]);
    assert_eq!(made(&result, &job), Some(Made::Combined));
    assert_eq!(made(&result, &held(Role::Member, PROPERTY, &job, &[72, 73])), Some(Made::Combined));
    assert_eq!(made(&result, &held(Role::Member, PROPERTY, &job, &[74, 75])), Some(Made::Combined));
    // The end worker, owned by neither Job's navigable ends, is not navigable; the attribute hours
    // is no end.
    let (_, navigable, _, _) = association_run(&classes(false, false));
    assert_eq!(navigable, BTreeMap::from([(held(Role::Member, PROPERTY, &job, &[74, 75]), false)]));
}

/// A member of a kind with no merge rules of its own, a reception, gets a result by the general
/// rules: the two pings, exact copies, are one result kept as the receiving one, Shared's pong a
/// copy; when the pings differ, C4 refuses them, named by their paths from their packages, and C5
/// the merge. The operations run are left to the operation rules, which match them by signature.
#[test]
fn members_with_no_rules_of_their_own_get_general_records() {
    let (result, _, _) = transformed(&classes(false, false), 1);
    let order = result_key(CLASS, &[10, 20]);
    assert_eq!(made(&result, &held(Role::Member, RECEPTION, &order, &[53, 54])), Some(Made::Kept(id(53))));
    assert_eq!(made(&result, &held(Role::Member, RECEPTION, &order, &[55])), Some(Made::Copied(id(55))));
    assert_eq!(made(&result, &held(Role::Member, OPERATION, &order, &[56, 57])), Some(Made::Combined));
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

/// Sales (1) merges Shared (2), which merges Ledger (4); Lib (3) is outside. Sales holds Order and
/// Item, Shared Order and Money, Ledger Coin and Lib Date; Ghost is in no package.
const REFERRING: &[Part] = &[
    (PACKAGE, 1, "Sales", 0),
    (PACKAGE, 2, "Shared", 0),
    (PACKAGE, 3, "Lib", 0),
    (PACKAGE, 4, "Ledger", 0),
    (CLASS, 10, "Order", 1),
    (CLASS, 11, "Item", 1),
    (CLASS, 20, "Order", 2),
    (CLASS, 21, "Money", 2),
    (CLASS, 31, "Coin", 4),
    (CLASS, 50, "Date", 3),
    (CLASS, 37, "Ghost", 0),
];

/// [`REFERRING`] stored forwards or backwards, with Sales's ElementImport (80) of Shared's Money,
/// the attributes `(n, class, name, type)` below, Item's generalization (70) of Shared's Order, and
/// Shared's template signature (81) with its parameter (82), Sales's own template parameter. Ghost
/// is destroyed last, so gone's type dangles.
fn referring(reversed: bool) -> Store {
    let mut st = build(REFERRING, &[(40, 1, 2), (41, 2, 4)], &[(80, 1, 21)], reversed);
    let mut attributes =
        [(60, 10, "total", 21), (61, 10, "when", 50), (62, 10, "peer", 10), (63, 11, "coin", 31), (64, 11, "gone", 37), (65, 21, "back", 11)];
    if reversed {
        attributes.reverse();
    }
    for (n, owner, name, ty) in attributes {
        let a = st.create_with_uuid(PROPERTY, id(n)).unwrap();
        st.set(a, named_element::NAME, Value::str(name)).unwrap();
        st.set(a, typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
        st.push(obj(&st, owner), class::OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
    }
    let g = st.create_with_uuid(GENERALIZATION, id(70)).unwrap();
    st.push(obj(&st, 11), classifier::GENERALIZATION, Value::Ref(g)).unwrap();
    st.set(g, generalization::GENERAL, Value::Ref(obj(&st, 20))).unwrap();
    let (signature, parameter) = (st.create_with_uuid(TEMPLATE_SIGNATURE, id(81)).unwrap(), st.create_with_uuid(TEMPLATE_PARAMETER, id(82)).unwrap());
    st.set(obj(&st, 2), templateable_element::OWNED_TEMPLATE_SIGNATURE, Value::Ref(signature)).unwrap();
    st.push(signature, template_signature::OWNED_PARAMETER, Value::Ref(parameter)).unwrap();
    st.set(obj(&st, 1), parameterable_element::TEMPLATE_PARAMETER, Value::Ref(parameter)).unwrap();
    st.apply_delta(&Delta(vec![Op::Destroy { obj: obj(&st, 37), class: CLASS, uuid: id(37) }])).unwrap();
    st
}

/// The transformed merges of Sales, then C7 and C5, checked as a proposed edit on a fresh budget:
/// the transformation, the finished check and the work spent.
fn referred(st: &Store) -> (Transformed, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
    references(st, &result, &mut evaluation).unwrap();
    valid(st, obj(st, 1), &mut evaluation).unwrap();
    (result, evaluation.finish().unwrap(), budget.spent())
}

/// C7: a receiving attribute typed by a merged class, one typed by a class of a package reached
/// through a merged package (the diamond's farther side), and a receiving generalization of a merged
/// class are violations, each naming the receiving element and the merged one. Not checked: the
/// ElementImport of Money (exempt by the package rules' T2), the derived general Item has through
/// its generalization, the type of peer, which T4 rewrites to the result Order made of Shared's
/// Order too, a type outside the merge, a dangling type (the integrity error), the merged side's
/// own references, and the receiving package's own template parameter, the package being no
/// receiving element. The same in the reversed store order.
#[test]
fn c7_refuses_authored_references_from_receiving_to_merged_elements() {
    let (result, checked, _) = referred(&referring(false));
    assert_eq!(result.rewrites.get(&id(10)), Some(&Target::Result(result_key(CLASS, &[10, 20]))));
    let generalization = format!("Sales::Item::{}", id(70));
    let expected = vec![
        found(Rule::DanglingType, FindingStatus::Violation, &[64], &["Sales::Item::gone"]),
        found(Rule::GeneralC7, FindingStatus::Violation, &[60, 21], &["Sales::Order::total", "Shared::Money"]),
        found(Rule::GeneralC7, FindingStatus::Violation, &[63, 31], &["Sales::Item::coin", "Ledger::Coin"]),
        found(Rule::GeneralC7, FindingStatus::Violation, &[70, 20], &[&generalization, "Shared::Order"]),
        c5(FindingStatus::Violation),
    ];
    assert_eq!((checked.outcome, checked.findings), (Outcome::Refused, expected));
    assert_eq!(referred(&referring(true)), referred(&referring(false)));

    // Sales held by a package it merges (a C2 case) keeps its own elements receiving ones and is no
    // merged element itself: the nearest of a target and its holders decides.
    let mut st = referring(false);
    let outer = st.create_with_uuid(PACKAGE, id(5)).unwrap();
    st.set(outer, named_element::NAME, Value::str("Outer")).unwrap();
    st.push(outer, package::PACKAGED_ELEMENT, Value::Ref(obj(&st, 1))).unwrap();
    let merge = st.create_with_uuid(PACKAGE_MERGE, id(42)).unwrap();
    st.set(merge, package_merge::MERGED_PACKAGE, Value::Ref(outer)).unwrap();
    st.push(obj(&st, 1), package::PACKAGE_MERGE, Value::Ref(merge)).unwrap();
    let c7 = referred(&st).1.findings.into_iter().filter(|f| f.rule == Rule::GeneralC7.id()).map(|f| f.subjects);
    assert_eq!(c7.collect::<Vec<_>>(), [[60, 21], [63, 31], [70, 20]].map(|pair| pair.map(id).into()));

    // Sales also merging Vault, a package Shared holds, refers to Vault as a merged package, not as
    // an element Shared holds; an attribute typed by Vault's Safe still refers to a merged element.
    let mut st = referring(false);
    let vault = st.create_with_uuid(PACKAGE, id(6)).unwrap();
    st.set(vault, named_element::NAME, Value::str("Vault")).unwrap();
    st.push(obj(&st, 2), package::PACKAGED_ELEMENT, Value::Ref(vault)).unwrap();
    let safe = st.create_with_uuid(CLASS, id(32)).unwrap();
    st.set(safe, named_element::NAME, Value::str("Safe")).unwrap();
    st.push(vault, package::PACKAGED_ELEMENT, Value::Ref(safe)).unwrap();
    let merge = st.create_with_uuid(PACKAGE_MERGE, id(43)).unwrap();
    st.set(merge, package_merge::MERGED_PACKAGE, Value::Ref(vault)).unwrap();
    st.push(obj(&st, 1), package::PACKAGE_MERGE, Value::Ref(merge)).unwrap();
    let lock = st.create_with_uuid(PROPERTY, id(67)).unwrap();
    st.set(lock, typed_element::TYPE, Value::Ref(safe)).unwrap();
    st.push(obj(&st, 10), class::OWNED_ATTRIBUTE, Value::Ref(lock)).unwrap();
    let c7 = referred(&st).1.findings.into_iter().filter(|f| f.rule == Rule::GeneralC7.id()).map(|f| f.subjects);
    assert_eq!(c7.collect::<Vec<_>>(), [[60, 21], [63, 31], [67, 32], [70, 20]].map(|pair| pair.map(id).into()));

    // Sales merging Vault, a package it holds itself (C3's to refuse), walks no further into it:
    // Vault's Lock with a key typed by Vault's Key is a merged element's reference, not a receiving
    // element's.
    let mut st = referring(false);
    let vault = st.create_with_uuid(PACKAGE, id(6)).unwrap();
    st.set(vault, named_element::NAME, Value::str("Vault")).unwrap();
    st.push(obj(&st, 1), package::PACKAGED_ELEMENT, Value::Ref(vault)).unwrap();
    for (n, name) in [(33, "Lock"), (34, "Key")] {
        let class = st.create_with_uuid(CLASS, id(n)).unwrap();
        st.set(class, named_element::NAME, Value::str(name)).unwrap();
        st.push(vault, package::PACKAGED_ELEMENT, Value::Ref(class)).unwrap();
    }
    let key = st.create_with_uuid(PROPERTY, id(68)).unwrap();
    st.set(key, typed_element::TYPE, Value::Ref(obj(&st, 34))).unwrap();
    st.push(obj(&st, 33), class::OWNED_ATTRIBUTE, Value::Ref(key)).unwrap();
    let merge = st.create_with_uuid(PACKAGE_MERGE, id(43)).unwrap();
    st.set(merge, package_merge::MERGED_PACKAGE, Value::Ref(vault)).unwrap();
    st.push(obj(&st, 1), package::PACKAGE_MERGE, Value::Ref(merge)).unwrap();
    let c7 = referred(&st).1.findings.into_iter().filter(|f| f.rule == Rule::GeneralC7.id()).map(|f| f.subjects);
    assert_eq!(c7.collect::<Vec<_>>(), [[60, 21], [63, 31], [70, 20]].map(|pair| pair.map(id).into()));
}

/// C7 finds nothing when no receiving element refers to a merged element: total typed by Lib's
/// Date, coin by Sales's Item and Item specializing Sales's Order, with the exempt ElementImport
/// kept.
#[test]
fn c7_finds_nothing_without_a_reference_into_the_merged_packages() {
    let mut st = referring(false);
    st.set(obj(&st, 60), typed_element::TYPE, Value::Ref(obj(&st, 50))).unwrap();
    st.set(obj(&st, 63), typed_element::TYPE, Value::Ref(obj(&st, 11))).unwrap();
    st.set(obj(&st, 70), generalization::GENERAL, Value::Ref(obj(&st, 10))).unwrap();
    let (_, checked, _) = referred(&st);
    let expected = vec![found(Rule::DanglingType, FindingStatus::Violation, &[64], &["Sales::Item::gone"]), c5(FindingStatus::Violation)];
    assert_eq!(checked.findings, expected);
}

/// C7 spends from the request's budget: one unit short of what the transformation, C7 and C5 need
/// fails the evaluation; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_c7_and_its_evaluation() {
    let st = referring(false);
    let needed = referred(&st).2;
    // A target is looked up once: another attribute of Order typed Money costs C7 three units, the
    // attribute walked and its type and class read, Money and Order known already.
    let mut more = referring(false);
    let a = more.create_with_uuid(PROPERTY, id(66)).unwrap();
    more.set(a, typed_element::TYPE, Value::Ref(obj(&more, 21))).unwrap();
    more.push(obj(&more, 10), class::OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
    let c7 = |st: &Store| referred(st).2 - transformed(st, 1).2;
    assert_eq!(c7(&more), c7(&st) + 3);
    // A target not looked up before costs a unit for each step up to its holders: typed Fee, a new
    // class of Shared, instead, the attribute costs one more.
    let fee = more.create_with_uuid(CLASS, id(22)).unwrap();
    more.push(obj(&more, 2), package::PACKAGED_ELEMENT, Value::Ref(fee)).unwrap();
    more.set(a, typed_element::TYPE, Value::Ref(fee)).unwrap();
    assert_eq!(c7(&more), c7(&st) + 4);
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation)
            .and_then(|t| references(&st, &t, &mut evaluation))
            .and_then(|()| valid(&st, obj(&st, 1), &mut evaluation));
        let finished = evaluation.finish().map(|_| ());
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// Sales (1) merges Shared (2); Lib (3) is outside. Each side's Order specializes its Base, and
/// Shared's Order Extra too; Lib's Cash specializes Money; Ghost is in no package. Each side has a
/// package Docs and Sales the interface Port.
const REDEFINED: &[Part] = &[
    (PACKAGE, 1, "Sales", 0),
    (PACKAGE, 2, "Shared", 0),
    (PACKAGE, 3, "Lib", 0),
    (CLASS, 10, "Base", 1),
    (CLASS, 11, "Order", 1),
    (PACKAGE, 14, "Docs", 1),
    (INTERFACE, 15, "Port", 1),
    (PACKAGE, 25, "Docs", 2),
    (CLASS, 20, "Base", 2),
    (CLASS, 21, "Order", 2),
    (CLASS, 22, "Extra", 2),
    (CLASS, 50, "Money", 3),
    (CLASS, 51, "Cash", 3),
    (CLASS, 52, "Text", 3),
    (CLASS, 37, "Ghost", 0),
];

/// [`REDEFINED`] stored forwards or backwards, with the generalizations `(n, specific, general)`,
/// an attribute amount typed Money in each Base, Order and Extra and in Port, each Order's amount
/// redefining its Base's and Shared's Extra's too, Sales's Port's as well; an attribute total in
/// each Order and note in Sales's, which redefines Sales's total; and a class Line nested in each
/// Base and Order, each Order's Line redefining its Base's.
fn redefined(reversed: bool) -> Store {
    let mut st = build(REDEFINED, &[(40, 1, 2)], &[], reversed);
    let order = |n: usize| -> Vec<usize> { if reversed { (0..n).rev().collect() } else { (0..n).collect() } };
    let generalizations = [(90, 11, 10), (91, 21, 20), (92, 21, 22), (93, 51, 50)];
    for i in order(generalizations.len()) {
        let (n, specific, general) = generalizations[i];
        let g = st.create_with_uuid(GENERALIZATION, id(n)).unwrap();
        st.push(obj(&st, specific), classifier::GENERALIZATION, Value::Ref(g)).unwrap();
        st.set(g, generalization::GENERAL, Value::Ref(obj(&st, general))).unwrap();
    }
    let members = [
        (60, 10, "amount"),
        (61, 11, "amount"),
        (70, 20, "amount"),
        (71, 21, "amount"),
        (72, 22, "amount"),
        (64, 15, "amount"),
        (62, 11, "total"),
        (73, 21, "total"),
        (63, 11, "note"),
        (13, 10, "Line"),
        (12, 11, "Line"),
        (24, 20, "Line"),
        (23, 21, "Line"),
    ];
    for i in order(members.len()) {
        let (n, owner, name) = members[i];
        let m = st.create_with_uuid(if name == "Line" { CLASS } else { PROPERTY }, id(n)).unwrap();
        st.set(m, named_element::NAME, Value::str(name)).unwrap();
        let list = match (name, owner) {
            ("Line", _) => class::NESTED_CLASSIFIER,
            (_, 15) => interface::OWNED_ATTRIBUTE,
            _ => class::OWNED_ATTRIBUTE,
        };
        if name != "Line" {
            st.set(m, typed_element::TYPE, Value::Ref(obj(&st, 50))).unwrap();
        }
        st.push(obj(&st, owner), list, Value::Ref(m)).unwrap();
    }
    let redefinitions = [(61, 60), (71, 70), (71, 72), (61, 64), (63, 62), (12, 13), (23, 24)];
    for i in order(redefinitions.len()) {
        let (by, of) = redefinitions[i];
        redefine(&mut st, by, of);
    }
    st
}

/// Makes `[by; 16]` redefine `[of; 16]`, a property or a classifier.
fn redefine(st: &mut Store, by: u8, of: u8) {
    let list = if st.class_of(obj(st, by)).unwrap() == PROPERTY { property::REDEFINED_PROPERTY } else { classifier::REDEFINED_CLASSIFIER };
    st.push(obj(st, by), list, Value::Ref(obj(st, of))).unwrap();
}

/// Gives `[n; 16]` the lower bound `value`, a new literal `[at; 16]`.
fn lower_bound(st: &mut Store, n: u8, value: i64, at: u8) {
    let literal = st.create_with_uuid(LITERAL_INTEGER, id(at)).unwrap();
    st.set(literal, literal_integer::VALUE, Value::Int(value)).unwrap();
    st.set(obj(st, n), multiplicity_element::LOWER_VALUE, Value::Ref(literal)).unwrap();
}

/// Gives `[n; 16]` the upper bound `value`, none for many, a new literal `[at; 16]`.
fn upper_bound(st: &mut Store, n: u8, value: Option<u64>, at: u8) {
    let literal = st.create_with_uuid(LITERAL_UNLIMITED_NATURAL, id(at)).unwrap();
    st.set(literal, literal_unlimited_natural::VALUE, Value::Unlimited(value)).unwrap();
    st.set(obj(st, n), multiplicity_element::UPPER_VALUE, Value::Ref(literal)).unwrap();
}

/// The transformed merges of Sales, then T5–T13, C6, C8 and C5, checked as a proposed edit on a
/// fresh budget:
/// the finished check and the work spent.
fn redefinitions_of(st: &Store) -> (Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
    let (fields, types) = (fields(st, &result, &mut evaluation).unwrap(), types(st, &result, &mut evaluation).unwrap());
    redefinitions(st, &result, &fields, &types, &mut evaluation).unwrap();
    valid(st, obj(st, 1), &mut evaluation).unwrap();
    (evaluation.finish().unwrap(), budget.spent())
}

/// A finding of C8 with `status` about the redefinition `(by, of)` of [`redefined`].
fn c8(status: FindingStatus, (by, of): (u8, u8)) -> Finding {
    let path = |n: u8| match n {
        10 => "Sales::Base",
        11 => "Sales::Order",
        73 => "Shared::Order::total",
        53 => "Lib::Cash::amount",
        60 => "Sales::Base::amount",
        61 => "Sales::Order::amount",
        70 => "Shared::Base::amount",
        71 => "Shared::Order::amount",
        72 => "Shared::Extra::amount",
        12 => "Sales::Order::Line",
        13 => "Sales::Base::Line",
        23 => "Shared::Order::Line",
        _ => "Shared::Base::Line",
    };
    found(Rule::GeneralC8, status, &[by, of], &[path(by), path(of)])
}

/// T12's unresolved finding about the result Order's amount in [`redefined`], each amount by its
/// full path: Sales's amount redefines Port's, which has no rewrite, being part of Port, a result
/// that does not merge its members.
fn t12() -> Finding {
    found(Rule::GeneralT12, FindingStatus::Unresolved, &[61, 71], &["Sales::Order::amount", "Shared::Order::amount"])
}

/// The findings of [`redefined`] with `change` made: T12's ([`t12`]), then C8's: the Lines'
/// unresolved ones (a classifier's isConsistentWith is RedefinableElement's default), then the
/// amounts' redefinitions, each with `status` when given, then C5 at the worst.
fn c8_after(change: impl FnOnce(&mut Store), status: Option<FindingStatus>) {
    c8_after_c6(change, None, status);
}

/// [`c8_after`] with C6's finding `c6`, when given, after T12's, and C5 at the worst of all.
fn c8_after_c6(change: impl FnOnce(&mut Store), c6: Option<Finding>, status: Option<FindingStatus>) {
    let mut st = redefined(false);
    change(&mut st);
    let refused = c6.iter().map(|f| f.status).chain(status).any(|s| s == FindingStatus::Violation);
    let worst = if refused { FindingStatus::Violation } else { FindingStatus::Unresolved };
    let mut expected = vec![t12()];
    expected.extend(c6);
    expected.extend([c8(FindingStatus::Unresolved, (12, 13)), c8(FindingStatus::Unresolved, (23, 24))]);
    expected.extend(status.into_iter().flat_map(|s| [(61, 60), (71, 70), (71, 72)].map(|pair| c8(s, pair))));
    expected.push(c5(worst));
    assert_eq!(redefinitions_of(&st).0.findings, expected);
}

/// C8 holds for differing redefinitions that stay valid: the result Order's amount redefines the
/// results Base's and Extra's amount, each in a context Order specializes, of a type that conforms,
/// within its bounds and neither composite or both; also with Cash, which specializes Money, as the
/// redefining type, and with [2..2] redefining [1..*], which the published formula, repeating the
/// lower bounds in the upper bounds' clause, would refuse. The Lines' redefinitions are unresolved, never refused or passed. Not checked:
/// the copied note, no matching element, whose redefinition of total in its own context would
/// break; Port's amount, part of Port without a result, T12's to find unresolved; the packages
/// Docs, which redefine nothing. The same in the reversed store order.
#[test]
fn c8_keeps_differing_redefinitions_that_stay_valid() {
    c8_after(|_| {}, None);
    c8_after(
        |st| {
            for n in [61, 71] {
                st.set(obj(st, n), typed_element::TYPE, Value::Ref(obj(st, 51))).unwrap();
            }
        },
        None,
    );
    let composite = |st: &mut Store| {
        for n in [60, 61, 70, 71, 72] {
            st.set(obj(st, n), property::AGGREGATION, Value::Enum(AggregationKind::Composite.index())).unwrap();
        }
    };
    c8_after(composite, None);
    let narrower = |st: &mut Store| {
        for (n, at) in [(60, 230), (70, 231), (72, 232)] {
            upper_bound(st, n, None, at);
        }
        for (n, at) in [(61, 233), (71, 235)] {
            lower_bound(st, n, 2, at);
            upper_bound(st, n, Some(2), at + 1);
        }
    };
    c8_after(narrower, None);
    // The result Order specializes Extra through the result Base, made of Sales's Base and Shared's,
    // which alone specializes Extra: both Orders specializing Sales's Base, and Shared's Base Extra.
    let through_base = |st: &mut Store| {
        for n in [91, 92] {
            st.set(obj(st, n), generalization::GENERAL, Value::Ref(obj(st, 10))).unwrap();
        }
        let g = st.create_with_uuid(GENERALIZATION, id(95)).unwrap();
        st.push(obj(st, 20), classifier::GENERALIZATION, Value::Ref(g)).unwrap();
        st.set(g, generalization::GENERAL, Value::Ref(obj(st, 22))).unwrap();
    };
    c8_after(through_base, None);
    // A leaf on one side only is no leaf in the result (T13).
    c8_after(|st| st.set(obj(st, 60), redefinable_element::IS_LEAF, Value::Bool(true)).unwrap(), None);
    assert_eq!(redefinitions_of(&redefined(true)), redefinitions_of(&redefined(false)));
}

/// C8 refuses combined redefinitions that break UML's constraints on redefinition: redefining a
/// result that is a leaf; a redefining type that does not conform; a result's lower bound below the
/// redefined one's, the lesser of its elements' (T9); a result's upper bound above it, the greater
/// of its elements' (T10), as [1..*] redefining [1..1] (the owner's reading, 2026-12-02); a composite redefined by one that is not; a
/// redefinition context that does not specialize the redefined one's: Order's amount redefining
/// total in Order itself, Order, held by a package, redefining Base, and Order no longer specializing
/// Extra.
#[test]
fn c8_refuses_a_leaf_an_inconsistent_redefinition_or_a_foreign_context() {
    let leaf = |st: &mut Store| {
        for n in [60, 70, 72] {
            st.set(obj(st, n), redefinable_element::IS_LEAF, Value::Bool(true)).unwrap();
        }
    };
    c8_after(leaf, Some(FindingStatus::Violation));
    let text = |st: &mut Store| {
        for n in [61, 71] {
            st.set(obj(st, n), typed_element::TYPE, Value::Ref(obj(st, 52))).unwrap();
        }
    };
    c8_after(text, Some(FindingStatus::Violation));
    c8_after(|st| lower_bound(st, 61, 0, 171), Some(FindingStatus::Violation));
    c8_after(|st| upper_bound(st, 71, None, 221), Some(FindingStatus::Violation));
    let composite = |st: &mut Store| {
        for n in [60, 70, 72] {
            st.set(obj(st, n), property::AGGREGATION, Value::Enum(AggregationKind::Composite.index())).unwrap();
        }
    };
    c8_after(composite, Some(FindingStatus::Violation));
    let mut st = redefined(false);
    st.set(obj(&st, 92), generalization::GENERAL, Value::Ref(obj(&st, 52))).unwrap();
    redefine(&mut st, 71, 73);
    redefine(&mut st, 11, 10);
    let expected = vec![
        t12(),
        c8(FindingStatus::Violation, (11, 10)),
        c8(FindingStatus::Unresolved, (12, 13)),
        c8(FindingStatus::Unresolved, (23, 24)),
        c8(FindingStatus::Violation, (71, 72)),
        c8(FindingStatus::Violation, (71, 73)),
        c5(FindingStatus::Violation),
    ];
    assert_eq!(redefinitions_of(&st).0.findings, expected);
}

/// C8 reads a redefined element outside the merge as itself, with its own type, bounds and leaf:
/// Order, made to specialize Lib's Cash, has its amount redefine Cash's amount, which C8 keeps when
/// typed Money and refuses when typed Text, to which Money does not conform.
#[test]
fn c8_reads_an_authored_redefined_element_as_itself() {
    for (ty, status) in [(50, None), (52, Some(FindingStatus::Violation))] {
        let mut st = redefined(false);
        let g = st.create_with_uuid(GENERALIZATION, id(94)).unwrap();
        st.push(obj(&st, 11), classifier::GENERALIZATION, Value::Ref(g)).unwrap();
        st.set(g, generalization::GENERAL, Value::Ref(obj(&st, 51))).unwrap();
        let amount = st.create_with_uuid(PROPERTY, id(53)).unwrap();
        st.set(amount, named_element::NAME, Value::str("amount")).unwrap();
        st.set(amount, typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
        st.push(obj(&st, 51), class::OWNED_ATTRIBUTE, Value::Ref(amount)).unwrap();
        redefine(&mut st, 61, 53);
        let mut expected = vec![t12(), c8(FindingStatus::Unresolved, (12, 13)), c8(FindingStatus::Unresolved, (23, 24))];
        expected.extend(status.map(|status| c8(status, (61, 53))));
        expected.push(c5(status.unwrap_or(FindingStatus::Unresolved)));
        assert_eq!(redefinitions_of(&st).0.findings, expected);
    }
}

/// C8 is unresolved where no published formula settles it, never refused or passed: an untyped or
/// dangling redefining type, or one C6 gives no one result: Money and Cash, which conform without
/// a rule to pick one (C6 unresolved), and Money and Text, which do not conform (C6 refused); a
/// composite that differs between a result's elements; a classifier's consistency.
#[test]
fn c8_is_unresolved_where_no_formula_settles_it() {
    let untyped = |st: &mut Store| {
        for n in [61, 71] {
            st.set(obj(st, n), typed_element::TYPE, Value::Null).unwrap();
        }
    };
    c8_after(untyped, Some(FindingStatus::Unresolved));
    for (ty, c6) in [(51, FindingStatus::Unresolved), (52, FindingStatus::Violation)] {
        let c6 = found(Rule::GeneralC6, c6, &[61, 71], &["Sales::Order::amount", "Shared::Order::amount"]);
        c8_after_c6(|st| st.set(obj(st, 71), typed_element::TYPE, Value::Ref(obj(st, ty))).unwrap(), Some(c6), Some(FindingStatus::Unresolved));
    }
    let composite = |st: &mut Store| {
        for n in [60, 61, 70, 72] {
            st.set(obj(st, n), property::AGGREGATION, Value::Enum(AggregationKind::Composite.index())).unwrap();
        }
    };
    c8_after(composite, Some(FindingStatus::Unresolved));
    // Line redefining Base, which a package holds, so it has no redefinition context to break, is
    // unsettled as a classifier.
    let mut st = redefined(false);
    redefine(&mut st, 12, 10);
    let expected = [(12, 10), (12, 13), (23, 24)].map(|pair| c8(FindingStatus::Unresolved, pair));
    assert_eq!(redefinitions_of(&st).0.findings, [&[t12()], expected.as_slice(), &[c5(FindingStatus::Unresolved)]].concat());
    let mut st = redefined(false);
    st.set(obj(&st, 71), typed_element::TYPE, Value::Ref(obj(&st, 37))).unwrap();
    st.apply_delta(&Delta(vec![Op::Destroy { obj: obj(&st, 37), class: CLASS, uuid: id(37) }])).unwrap();
    let mut expected = vec![found(Rule::DanglingType, FindingStatus::Violation, &[71], &["Shared::Order::amount"]), t12()];
    expected.extend([(12, 13), (23, 24), (61, 60), (71, 70), (71, 72)].map(|pair| c8(FindingStatus::Unresolved, pair)));
    expected.push(c5(FindingStatus::Violation));
    assert_eq!(redefinitions_of(&st).0.findings, expected);
}

/// C8 spends from the request's budget: one unit short of what the transformation, T5–T13, C6, C8
/// and C5 need
/// fails the evaluation; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_c8_and_its_evaluation() {
    let st = redefined(false);
    let needed = redefinitions_of(&st).1;
    // Each side is read once: Sales's amount also redefining Extra's costs thirteen units, T12
    // reading the redefinition (one) and C8 reading it (one), walking up from the result Order
    // (ten: both Orders, both Bases and Extra, with three generalizations followed and the other
    // source of the results Order and Base once each) and from Money (one), its sides known already.
    let mut more = redefined(false);
    redefine(&mut more, 61, 72);
    let c8 = |st: &Store| redefinitions_of(st).1 - transformed(st, 1).2;
    assert_eq!(c8(&more), c8(&st) + 13);
    // A side not read before costs a unit for each of its elements: redefining the result total too
    // costs thirteen as above, two more, one for each of its elements, and one for the property T6
    // reading Sales's amount among Shared's total's referrers.
    redefine(&mut more, 61, 73);
    assert_eq!(c8(&more), c8(&st) + 29);
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation)
            .and_then(|t| {
                let (fields, types) = (fields(&st, &t, &mut evaluation)?, types(&st, &t, &mut evaluation)?);
                redefinitions(&st, &t, &fields, &types, &mut evaluation)
            })
            .and_then(|()| valid(&st, obj(&st, 1), &mut evaluation));
        let finished = evaluation.finish().map(|_| ());
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// Sales (1) merging Shared (2), each with a class Order (10, 20) and an association Link (11, 21),
/// Shared with an association Other (22) too. Sales's Order has the attributes E0…E3 (50…53),
/// Shared's E0…E3 (60…63) and note (64), which Sales lacks. Stored forwards or backwards.
fn attributed(reversed: bool) -> Store {
    let parts = [
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (CLASS, 10, "Order", 1),
        (ASSOCIATION, 11, "Link", 1),
        (CLASS, 20, "Order", 2),
        (ASSOCIATION, 21, "Link", 2),
        (ASSOCIATION, 22, "Other", 2),
    ];
    let mut st = build(&parts, &[(40, 1, 2)], &[], reversed);
    let mut attributes: Vec<(u8, u8, &str)> =
        (0..4u8).flat_map(|i| [(50 + i, 10, PAIRED[usize::from(i)]), (60 + i, 20, PAIRED[usize::from(i)])]).collect();
    attributes.push((64, 20, "note"));
    if reversed {
        attributes.reverse();
    }
    for (n, owner, name) in attributes {
        let a = st.create_with_uuid(PROPERTY, id(n)).unwrap();
        st.set(a, named_element::NAME, Value::str(name)).unwrap();
        st.push(obj(&st, owner), class::OWNED_ATTRIBUTE, Value::Ref(a)).unwrap();
    }
    st
}

/// The key of the result attribute `E<i>` of [`attributed`], made of Sales's and Shared's.
fn attribute(i: u8) -> Arc<LocalKey> {
    held(Role::Member, PROPERTY, &result_key(CLASS, &[10, 20]), &[50 + i, 60 + i])
}

/// The transformed merges of Sales, then T5–T13, the property rules and C5, checked as a proposed
/// edit on a fresh budget: the transformation, the fields of the results T3 combines by key, the
/// finished check and the work spent.
fn property_run(st: &Store) -> (Transformed, BTreeMap<Arc<LocalKey>, Fields>, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
    let found = fields(st, &result, &mut evaluation).unwrap();
    properties(st, &result, &found, &mut evaluation).unwrap();
    valid(st, obj(st, 1), &mut evaluation).unwrap();
    let keyed = result.contributions.keys.iter().zip(found).filter_map(|(key, fields)| Some((key.clone()?, fields?))).collect();
    (result, keyed, evaluation.finish().unwrap(), budget.spent())
}

/// A finding of the property rule `rule` with `status` about Sales's and Shared's attribute `E<i>`.
fn about(rule: Rule, status: FindingStatus, i: u8) -> Finding {
    let name = PAIRED[usize::from(i)];
    found(rule, status, &[50 + i, 60 + i], &[&format!("Sales::Order::{name}"), &format!("Shared::Order::{name}")])
}

/// Property T1: Shared's note, with no matching property in Sales's Order, is the result as it is,
/// copied, with no fields to combine, while the matching E0s are combined. Nothing is found.
#[test]
fn property_t1_copies_a_property_without_a_match() {
    let (result, fields, checked, _) = property_run(&attributed(false));
    let note = held(Role::Member, PROPERTY, &result_key(CLASS, &[10, 20]), &[64]);
    assert_eq!(made(&result, &note), Some(Made::Copied(id(64))));
    assert!(!fields.contains_key(&note));
    assert_eq!(made(&result, &attribute(0)), Some(Made::Combined));
    assert_eq!(checked.findings, vec![]);
}

/// Property T3 and T4: a result is read-only only when both properties are, and ordered when either
/// is, each receiving value with each merged one, in either store order, with nothing found; the
/// result class Order has neither field.
#[test]
fn property_t3_and_t4_take_read_only_from_both_and_ordered_from_either() {
    let (t, f) = (Value::Bool(true), Value::Bool(false));
    let pairs = [(f.clone(), f.clone()), (f.clone(), t.clone()), (t.clone(), f), (t.clone(), t)];
    let cases: [(PropId, [bool; 4], fn(&Fields) -> Option<bool>); 2] = [
        (structural_feature::IS_READ_ONLY, [false, false, false, true], |f| f.is_read_only),
        (multiplicity_element::IS_ORDERED, [false, true, true, true], |f| f.is_ordered),
    ];
    for (prop, expected, read) in cases {
        for reversed in [false, true] {
            let mut st = attributed(reversed);
            for (i, (receiving, merged)) in (0..).zip(&pairs) {
                st.set(obj(&st, 50 + i), prop, receiving.clone()).unwrap();
                st.set(obj(&st, 60 + i), prop, merged.clone()).unwrap();
            }
            let (_, fields, checked, _) = property_run(&st);
            let got: Vec<Option<bool>> = (0..4).map(|i| read(&fields[&attribute(i)])).collect();
            assert_eq!(got, expected.map(Some), "{prop:?}");
            assert_eq!(checked.findings, vec![]);
        }
    }
    let (_, fields, _, _) = property_run(&attributed(false));
    let order = &fields[&result_key(CLASS, &[10, 20])];
    assert_eq!((order.is_read_only, order.is_ordered), (None, None));
}

/// Property C1 and C2: matching properties both static, or both not unique, find nothing; E0 static
/// in Sales only violates C1 and E1 not unique in Shared only C2, each naming both, Sales's first,
/// and C5 refuses. The same in the reversed store order.
#[test]
fn property_c1_and_c2_refuse_differing_static_or_unique() {
    for reversed in [false, true] {
        let mut st = attributed(reversed);
        for n in [52, 62] {
            st.set(obj(&st, n), feature::IS_STATIC, Value::Bool(true)).unwrap();
        }
        for n in [53, 63] {
            st.set(obj(&st, n), multiplicity_element::IS_UNIQUE, Value::Bool(false)).unwrap();
        }
        assert_eq!(property_run(&st).2.findings, vec![]);
        st.set(obj(&st, 50), feature::IS_STATIC, Value::Bool(true)).unwrap();
        st.set(obj(&st, 61), multiplicity_element::IS_UNIQUE, Value::Bool(false)).unwrap();
        let expected = vec![
            about(Rule::PropertyC1, FindingStatus::Violation, 0),
            about(Rule::PropertyC2, FindingStatus::Violation, 1),
            c5(FindingStatus::Violation),
        ];
        assert_eq!(property_run(&st).2.findings, expected);
    }
}

/// Gives `[n; 16]` the default value `value`, a new literal `[at; 16]`.
fn default_value(st: &mut Store, n: u8, value: i64, at: u8) {
    let literal = st.create_with_uuid(LITERAL_INTEGER, id(at)).unwrap();
    st.set(literal, literal_integer::VALUE, Value::Int(value)).unwrap();
    st.set(obj(st, n), property::DEFAULT_VALUE, Value::Ref(literal)).unwrap();
}

/// Gives `[n; 16]` the comments `bodies`, new comments `[at; 16]` onwards, in that order.
fn comments(st: &mut Store, n: u8, bodies: &[&str], at: u8) {
    for (i, body) in (0..).zip(bodies) {
        let comment = st.create_with_uuid(COMMENT, id(at + i)).unwrap();
        st.set(comment, comment::BODY, Value::str(body)).unwrap();
        st.push(obj(st, n), element::OWNED_COMMENT, Value::Ref(comment)).unwrap();
    }
}

/// Gives `[n; 16]` the qualifiers `names`, new properties `[at; 16]` onwards, in that order.
fn qualifiers(st: &mut Store, n: u8, names: &[&str], at: u8) {
    for (i, name) in (0..).zip(names) {
        let qualifier = st.create_with_uuid(PROPERTY, id(at + i)).unwrap();
        st.set(qualifier, named_element::NAME, Value::str(name)).unwrap();
        st.push(obj(st, n), property::QUALIFIER, Value::Ref(qualifier)).unwrap();
    }
}

/// [`attributed`] whose matching properties agree on every characteristic no rule settles: each E0
/// a default value 1, two literals alike, and the qualifiers k and j in that order; the E1s ends of
/// the Links, which differ (Shared's is derived) but are one result; the E2s commented "a" and "b",
/// in either order. The E3s differ only where a rule settles it: visibility (T5), read-only (T3),
/// ordered (T4), leaf (T13), derived (T8), bounds (T9, T10), type (C6), redefinitions (T12) and
/// the derived unions they subset (the property T5): Sales's subsets its E2, a derived union as
/// Shared's is.
fn agreeing(reversed: bool) -> Store {
    let mut st = attributed(reversed);
    for n in [52, 62] {
        st.set(obj(&st, n), property::IS_DERIVED_UNION, Value::Bool(true)).unwrap();
    }
    default_value(&mut st, 50, 1, 150);
    default_value(&mut st, 60, 1, 160);
    qualifiers(&mut st, 50, &["k", "j"], 152);
    qualifiers(&mut st, 60, &["k", "j"], 162);
    for (n, link) in [(51, 11), (61, 21)] {
        st.set(obj(&st, n), property::ASSOCIATION, Value::Ref(obj(&st, link))).unwrap();
    }
    st.set(obj(&st, 21), association::IS_DERIVED, Value::Bool(true)).unwrap();
    comments(&mut st, 52, &["a", "b"], 170);
    comments(&mut st, 62, &["b", "a"], 180);
    let yes = Value::Bool(true);
    st.set(obj(&st, 53), named_element::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
    st.set(obj(&st, 63), structural_feature::IS_READ_ONLY, yes.clone()).unwrap();
    st.set(obj(&st, 53), multiplicity_element::IS_ORDERED, yes.clone()).unwrap();
    st.set(obj(&st, 63), redefinable_element::IS_LEAF, yes.clone()).unwrap();
    st.set(obj(&st, 53), property::IS_DERIVED, yes).unwrap();
    lower_bound(&mut st, 63, 0, 190);
    upper_bound(&mut st, 53, None, 191);
    st.set(obj(&st, 53), typed_element::TYPE, Value::Ref(obj(&st, 10))).unwrap();
    redefine(&mut st, 63, 64);
    st.push(obj(&st, 53), property::SUBSETTED_PROPERTY, Value::Ref(obj(&st, 52))).unwrap();
    st
}

/// Property T2: matching properties give one result whose characteristics no rule settles agree, so
/// nothing is found for [`agreeing`]. A differing default value or aggregation, qualifiers in another
/// order, an end of another association, a comment of another text, one comment more or a subset of
/// a property that is no derived union, which the property T5 leaves alone, leaves the result
/// unsettled: unresolved about both, Sales's first, and C5 follows. Shared's E1 moved to Other
/// leaves Shared's Link without the end Sales's has, so the association T1 cannot map their ends
/// either. The same in the reversed store order.
#[test]
fn property_t2_leaves_a_difference_no_rule_settles_unresolved() {
    let links = found(Rule::AssociationT1, FindingStatus::Unresolved, &[11, 21], &["Sales::Link", "Shared::Link"]);
    let unsettled = |i: u8| {
        let t2 = [about(Rule::PropertyT2, FindingStatus::Unresolved, i), c5(FindingStatus::Unresolved)];
        if i == 1 { [vec![links.clone()], t2.to_vec()].concat() } else { t2.to_vec() }
    };
    let changes: [(fn(&mut Store), u8); 7] = [
        (|st| default_value(st, 60, 2, 161), 0),
        (|st| st.set(obj(st, 50), property::AGGREGATION, Value::Enum(AggregationKind::Composite.index())).unwrap(), 0),
        (
            |st| {
                st.set(obj(st, 162), named_element::NAME, Value::str("j"))
                    .and_then(|()| st.set(obj(st, 163), named_element::NAME, Value::str("k")))
                    .unwrap()
            },
            0,
        ),
        (|st| st.set(obj(st, 61), property::ASSOCIATION, Value::Ref(obj(st, 22))).unwrap(), 1),
        (|st| st.set(obj(st, 181), comment::BODY, Value::str("c")).unwrap(), 2),
        (|st| comments(st, 62, &["a"], 182), 2),
        (|st| subset(st, 63, &[64]), 3),
    ];
    for reversed in [false, true] {
        assert_eq!(property_run(&agreeing(reversed)).2.findings, vec![]);
        for (change, i) in changes {
            let mut st = agreeing(reversed);
            change(&mut st);
            assert_eq!(property_run(&st).2.findings, unsettled(i));
        }
    }
}

/// Adds the constraint `[n; 16]` named `name` to the class `[owner; 16]`, constraining the
/// properties `on`, with the expression `[n + 100; 16]` reading `body`.
fn constrain(st: &mut Store, n: u8, owner: u8, name: &str, body: &str, on: &[u8]) {
    let (c, e) = (st.create_with_uuid(CONSTRAINT, id(n)).unwrap(), st.create_with_uuid(OPAQUE_EXPRESSION, id(n + 100)).unwrap());
    st.set(c, named_element::NAME, Value::str(name)).unwrap();
    st.push(e, opaque_expression::BODY, Value::str(body)).unwrap();
    st.set(c, constraint::SPECIFICATION, Value::Ref(e)).unwrap();
    for &element in on {
        st.push(c, constraint::CONSTRAINED_ELEMENT, Value::Ref(obj(st, element))).unwrap();
    }
    st.push(obj(st, owner), namespace::OWNED_RULE, Value::Ref(c)).unwrap();
}

/// [`attributed`] with constraints on the matching properties that are known not to conflict: each
/// E0 a pos of one expression; Sales's E1 two of its own, which were together before the merge;
/// both E2s one constraint, both, which the package Lib (3) outside the merge holds, as no receiving
/// element may refer to a merged one (C7); each E3 an interval constraint range of an empty
/// interval, whose specification is an interval constraint's own. When `differ`, Shared's pos reads
/// otherwise.
fn constrained(differ: bool, reversed: bool) -> Store {
    let mut st = attributed(reversed);
    st.create_with_uuid(PACKAGE, id(3)).unwrap();
    let mut rules = vec![
        (70, 10, "pos", "x > 0", vec![50]),
        (80, 20, "pos", if differ { "x >= 0" } else { "x > 0" }, vec![60]),
        (71, 10, "low", "y > 0", vec![51]),
        (72, 10, "high", "y < 9", vec![51]),
        (73, 3, "both", "z > 0", vec![52, 62]),
    ];
    if reversed {
        rules.reverse();
    }
    for (n, owner, name, body, on) in rules {
        constrain(&mut st, n, owner, name, body, &on);
    }
    for (n, owner, on) in [(74, 10, 53), (84, 20, 63)] {
        let (c, interval) = (st.create_with_uuid(INTERVAL_CONSTRAINT, id(n)).unwrap(), st.create_with_uuid(INTERVAL, id(n + 100)).unwrap());
        st.set(c, named_element::NAME, Value::str("range")).unwrap();
        st.set(c, interval_constraint::SPECIFICATION, Value::Ref(interval)).unwrap();
        st.push(c, constraint::CONSTRAINED_ELEMENT, Value::Ref(obj(&st, on))).unwrap();
        st.push(obj(&st, owner), namespace::OWNED_RULE, Value::Ref(c)).unwrap();
    }
    st
}

/// Property C3: constraints of matching properties of one expression, one constraint of both, or
/// of one property only, find nothing. Sales's pos and Shared's pos of another expression, or
/// without one, are never evaluated, so they are unresolved, never refused, and C5 follows. A pair
/// two results find, Sales's w on both its E0 and E1 and Shared's w on both of its, is one finding,
/// named in the order of their UUIDs. The same in the reversed store order.
#[test]
fn property_c3_leaves_differing_constraints_unresolved() {
    let pos = vec![
        found(Rule::PropertyC3, FindingStatus::Unresolved, &[70, 80], &["Sales::Order::pos", "Shared::Order::pos"]),
        c5(FindingStatus::Unresolved),
    ];
    for reversed in [false, true] {
        assert_eq!(property_run(&constrained(false, reversed)).2.findings, vec![]);
        assert_eq!(referred(&constrained(false, reversed)).1.findings, vec![]);
        assert_eq!(property_run(&constrained(true, reversed)).2.findings, pos);
        let mut st = constrained(false, reversed);
        st.set(obj(&st, 80), constraint::SPECIFICATION, Value::Null).unwrap();
        assert_eq!(property_run(&st).2.findings, pos);
        let mut st = attributed(reversed);
        constrain(&mut st, 76, 10, "w", "w > 0", &[50, 51]);
        constrain(&mut st, 65, 20, "w", "w > 1", &[60, 61]);
        let w = found(Rule::PropertyC3, FindingStatus::Unresolved, &[65, 76], &["Shared::Order::w", "Sales::Order::w"]);
        assert_eq!(property_run(&st).2.findings, vec![w, c5(FindingStatus::Unresolved)]);
    }
}

/// The work of the property rules alone over the merges of Sales, checked as a proposed edit, after
/// the transformation and its fields.
fn property_work(st: &Store) -> u64 {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
    let found = fields(st, &result, &mut evaluation).unwrap();
    properties(st, &result, &found, &mut evaluation).unwrap();
    drop(evaluation);
    budget.spent() - transformed(st, 1).2 - fields_work(st)
}

/// The property rules read only the results T3 combines: each pair of [`attributed`]'s E0…E3 costs
/// twenty-one units, one for the pair, twelve for the characteristics no rule settles and eight for
/// the single values among them compared; a constraint on Shared's note, copied, costs nothing.
/// [`constrained`]'s constraints cost thirteen more: one for each constraint read for a property
/// (eight, both E2s reading their one constraint), one for each of the three pairs compared, and
/// one for each pair of specifications compared that are two (the E0s' and the E3s').
#[test]
fn the_property_rules_read_only_combined_properties() {
    let st = attributed(false);
    assert_eq!(property_work(&st), 84);
    assert_eq!(property_work(&constrained(false, false)), 97);
    let mut noted = attributed(false);
    constrain(&mut noted, 79, 20, "short", "len < 9", &[64]);
    assert_eq!(property_work(&noted), 84);
}

/// Every property rule at once, in either store order: the same fields, findings and work. C1 and
/// T2 about E0, C2 about E1, then C3's, then C5.
#[test]
fn the_same_property_findings_in_the_reversed_store_order() {
    let every = |reversed| {
        let mut st = constrained(true, reversed);
        st.set(obj(&st, 50), feature::IS_STATIC, Value::Bool(true)).unwrap();
        st.set(obj(&st, 61), multiplicity_element::IS_UNIQUE, Value::Bool(false)).unwrap();
        default_value(&mut st, 60, 2, 161);
        property_run(&st)
    };
    let (forwards, backwards) = (every(false), every(true));
    let expected = vec![
        about(Rule::PropertyC1, FindingStatus::Violation, 0),
        about(Rule::PropertyT2, FindingStatus::Unresolved, 0),
        about(Rule::PropertyC2, FindingStatus::Violation, 1),
        found(Rule::PropertyC3, FindingStatus::Unresolved, &[70, 80], &["Sales::Order::pos", "Shared::Order::pos"]),
        c5(FindingStatus::Violation),
    ];
    assert_eq!(forwards.2.findings, expected);
    assert_eq!((&forwards.1, &forwards.2, forwards.3), (&backwards.1, &backwards.2, backwards.3));
}

/// The property rules spend from the request's budget: one unit short of what the transformation,
/// T5–T13, the property rules and C5 need fails the evaluation; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_property_rules_and_their_evaluation() {
    let st = constrained(true, false);
    let needed = property_run(&st).3;
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation)
            .and_then(|t| fields(&st, &t, &mut evaluation).map(|f| (t, f)))
            .and_then(|(t, f)| properties(&st, &t, &f, &mut evaluation))
            .and_then(|()| valid(&st, obj(&st, 1), &mut evaluation));
        let finished = evaluation.finish().map(|_| ());
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// T2's comparison reads an unordered list of references as a set of targets and an ordered one in
/// its order, in either store order: two classes whose use cases (Classifier::useCase, unordered)
/// are the same two in another order agree; two constraints whose constrained elements
/// (Constraint::constrainedElement, ordered) are the same two in another order differ.
#[test]
fn t2_compares_an_unordered_reference_list_in_any_order_and_an_ordered_one_in_its_order() {
    for reversed in [false, true] {
        let mut parts = vec![(PACKAGE, 1, "Sales", 0), (USE_CASE, 11, "Buy", 1), (USE_CASE, 12, "Pay", 1), (CLASS, 20, "Order", 1)];
        parts.extend([(CLASS, 21, "Order", 1), (CONSTRAINT, 30, "pos", 0), (CONSTRAINT, 31, "pos", 0)]);
        let mut st = build(&parts, &[], &[], reversed);
        for (holder, list, targets) in [
            (20, classifier::USE_CASE, [11, 12]),
            (21, classifier::USE_CASE, [12, 11]),
            (30, constraint::CONSTRAINED_ELEMENT, [20, 21]),
            (31, constraint::CONSTRAINED_ELEMENT, [21, 20]),
        ] {
            for target in targets {
                st.push(obj(&st, holder), list, Value::Ref(obj(&st, target))).unwrap();
            }
        }
        let mut budget = Budget::new();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let differs = |metatype, pair: [u8; 2], evaluation: &mut Evaluation<'_>| {
            unsettled(&st, metatype, &pair.map(|n| obj(&st, n)), (&BTreeMap::new(), &BTreeMap::new()), evaluation).unwrap()
        };
        assert!(!differs(CLASS, [20, 21], &mut evaluation));
        assert!(differs(CONSTRAINT, [30, 31], &mut evaluation));
    }
}

/// Creates the property `[n; 16]` named `name`, a derived union when `union`, in `list` of
/// `[owner; 16]`.
fn attribute_in(st: &mut Store, n: u8, name: &str, union: bool, (owner, list): (u8, PropId)) {
    let a = st.create_with_uuid(PROPERTY, id(n)).unwrap();
    st.set(a, named_element::NAME, Value::str(name)).unwrap();
    st.set(a, property::IS_DERIVED_UNION, Value::Bool(union)).unwrap();
    st.push(obj(st, owner), list, Value::Ref(a)).unwrap();
}

/// Makes `[by; 16]` subset each of `of`.
fn subset(st: &mut Store, by: u8, of: &[u8]) {
    for &n in of {
        st.push(obj(st, by), property::SUBSETTED_PROPERTY, Value::Ref(obj(st, n))).unwrap();
    }
}

/// [`attributed`] with Lib (3), outside the merge, holding Cash (33) with the derived union all
/// (90), and Shared's interface Port (23) the attribute peers (91), a derived union. Both E0s are derived unions;
/// Sales's E1 subsets its E0 and Shared's E1 nothing; each E2 subsets its own side's E3, no derived
/// union; both E3s subset all.
fn subsetting(reversed: bool) -> Store {
    let mut st = attributed(reversed);
    let lib = st.create_with_uuid(PACKAGE, id(3)).unwrap();
    let cash = st.create_with_uuid(CLASS, id(33)).unwrap();
    st.push(lib, package::PACKAGED_ELEMENT, Value::Ref(cash)).unwrap();
    attribute_in(&mut st, 90, "all", true, (33, class::OWNED_ATTRIBUTE));
    let port = st.create_with_uuid(INTERFACE, id(23)).unwrap();
    st.set(port, named_element::NAME, Value::str("Port")).unwrap();
    st.push(obj(&st, 2), package::PACKAGED_ELEMENT, Value::Ref(port)).unwrap();
    attribute_in(&mut st, 91, "peers", true, (23, interface::OWNED_ATTRIBUTE));
    for n in [50, 60] {
        st.set(obj(&st, n), property::IS_DERIVED_UNION, Value::Bool(true)).unwrap();
    }
    subset(&mut st, 51, &[50]);
    subset(&mut st, 52, &[53]);
    subset(&mut st, 62, &[63]);
    subset(&mut st, 53, &[90]);
    subset(&mut st, 63, &[90]);
    st
}

/// Property T5: Sales's E1 subsets the derived union E0 and Shared's does not, so the result does,
/// once, where T4 points it, its E0's result; the E2s subset no derived union, so their result
/// takes none by T5, their one other subset the same where T4 points it, so T2 finds nothing;
/// the E3s subset Lib's all, outside the merge, as itself. A subset of a derived union is no
/// characteristic T2 compares, so nothing is found, even with Shared's E1 subsetting its own E0
/// too, which points at the same result. A derived union held inside a result's element without a
/// result of its own, Shared's Port's attribute, leaves the E3s' subsets unresolved. The same in
/// either store order.
#[test]
fn property_t5_subsets_every_derived_union_either_subsets() {
    for reversed in [false, true] {
        let (_, fields, checked, _) = property_run(&subsetting(reversed));
        let subsets = |i: u8| fields[&attribute(i)].subsets.clone();
        assert_eq!(subsets(1), Some(BTreeSet::from([Target::Result(attribute(0))])));
        assert_eq!((subsets(0), subsets(2)), (Some(BTreeSet::new()), Some(BTreeSet::new())));
        assert_eq!(subsets(3), Some(BTreeSet::from([Target::Authored(id(90))])));
        assert_eq!(checked.findings, vec![]);
        let mut st = subsetting(reversed);
        subset(&mut st, 61, &[60]);
        let (_, fields, checked, _) = property_run(&st);
        assert_eq!(fields[&attribute(1)].subsets, Some(BTreeSet::from([Target::Result(attribute(0))])));
        assert_eq!(checked.findings, vec![]);
        subset(&mut st, 63, &[91]);
        let (_, fields, checked, _) = property_run(&st);
        assert_eq!(fields[&attribute(3)].subsets, None);
        assert_eq!(checked.findings, vec![about(Rule::PropertyT5, FindingStatus::Unresolved, 3), c5(FindingStatus::Unresolved)]);
    }
    // A class has no subsets.
    let (_, fields, _, _) = property_run(&subsetting(false));
    assert_eq!(fields[&result_key(CLASS, &[10, 20])].subsets, None);
}

/// The key of the constraint result made of `sources` in the result Order, of `metatype`.
fn rule_of_order(metatype: ClassId, sources: &[u8]) -> Arc<LocalKey> {
    held(Role::Member, metatype, &result_key(CLASS, &[10, 20]), sources)
}

/// Property T6, over [`constrained`]: the E0s' two pos, which match, apply to the result once, as
/// the E3s' two range do; Sales's E1's low and high both apply to the result, which Shared's E1
/// lacked; the E2s' one constraint both applies once, as before. A constraint held inside a
/// result's element without a result of its own, a precondition of Sales's operation run, or by the
/// receiving package itself, which no result holds, leaves the E0s' constraints unresolved. The
/// same in either store order; a class takes none.
#[test]
fn property_t6_applies_every_constraint_of_either_once() {
    for reversed in [false, true] {
        let (_, fields, checked, _) = property_run(&constrained(false, reversed));
        let applied = |i: u8| fields[&attribute(i)].constraints.clone();
        let one = |metatype, sources: &[u8]| Some(BTreeSet::from([Target::Result(rule_of_order(metatype, sources))]));
        assert_eq!(applied(0), one(CONSTRAINT, &[70, 80]));
        let both = [Target::Result(rule_of_order(CONSTRAINT, &[71])), Target::Result(rule_of_order(CONSTRAINT, &[72]))];
        assert_eq!(applied(1), Some(BTreeSet::from(both)));
        assert_eq!(applied(2), Some(BTreeSet::from([Target::Authored(id(73))])));
        assert_eq!(applied(3), one(INTERVAL_CONSTRAINT, &[74, 84]));
        assert_eq!(checked.findings, vec![]);
        assert_eq!(fields[&result_key(CLASS, &[10, 20])].constraints, None);
        let mut st = constrained(false, reversed);
        let run = st.create_with_uuid(OPERATION, id(95)).unwrap();
        st.set(run, named_element::NAME, Value::str("run")).unwrap();
        st.push(obj(&st, 10), class::OWNED_OPERATION, Value::Ref(run)).unwrap();
        constrain(&mut st, 96, 95, "pre", "x > 0", &[50]);
        let (_, fields, checked, _) = property_run(&st);
        assert_eq!(fields[&attribute(0)].constraints, None);
        assert_eq!(checked.findings, vec![about(Rule::PropertyT6, FindingStatus::Unresolved, 0), c5(FindingStatus::Unresolved)]);
        // A rule the receiving package owns is its own in the result (owner, 2026-12-02).
        let mut st = constrained(false, reversed);
        constrain(&mut st, 97, 1, "top", "x > 0", &[50]);
        let (_, fields, checked, _) = property_run(&st);
        let pos_and_top = [Target::Result(rule_of_order(CONSTRAINT, &[70, 80])), Target::Authored(id(97))];
        assert_eq!(fields[&attribute(0)].constraints, Some(BTreeSet::from(pos_and_top)));
        assert_eq!(checked.findings, vec![]);
        // A merged package's rule is not: it stays part of its package, unresolved.
        let mut st = constrained(false, reversed);
        constrain(&mut st, 97, 2, "top", "x > 0", &[60]);
        let (_, fields, checked, _) = property_run(&st);
        assert_eq!(fields[&attribute(0)].constraints, None);
        assert_eq!(checked.findings, vec![about(Rule::PropertyT6, FindingStatus::Unresolved, 0), c5(FindingStatus::Unresolved)]);
    }
}

/// T4 keeps only a rule the receiving package owns as itself: Sales's ElementImport (99), held by
/// Sales otherwise, and the expression (197) of Sales's rule top (97), held below it, are part of
/// the receiving package and have no rewrite, when a constraint of Sales's Order names both.
#[test]
fn t4_keeps_only_a_rule_the_receiving_package_owns_as_itself() {
    let mut st = constrained(false, false);
    constrain(&mut st, 97, 1, "top", "x > 0", &[50]);
    let import = st.create_with_uuid(ELEMENT_IMPORT, id(99)).unwrap();
    st.set(import, element_import::IMPORTED_ELEMENT, Value::Ref(obj(&st, 3))).unwrap();
    st.push(obj(&st, 1), namespace::ELEMENT_IMPORT, Value::Ref(import)).unwrap();
    constrain(&mut st, 94, 10, "odd", "x > 2", &[99, 197]);
    let rewrites = transformed(&st, 1).0.rewrites;
    assert_eq!((rewrites.get(&id(99)), rewrites.get(&id(197))), (None, None));
    assert_eq!(rewrites.get(&id(50)), Some(&Target::Result(attribute(0))));
}

/// Property T7: a result is unique only when both properties are, each receiving value with each
/// merged one, in either store order; C2 refuses the two that differ, naming both.
#[test]
fn property_t7_makes_a_result_unique_only_when_both_are() {
    let (t, f) = (Value::Bool(true), Value::Bool(false));
    let pairs = [(f.clone(), f.clone()), (f.clone(), t.clone()), (t.clone(), f), (t.clone(), t)];
    for reversed in [false, true] {
        let mut st = attributed(reversed);
        for (i, (receiving, merged)) in (0..).zip(&pairs) {
            st.set(obj(&st, 50 + i), multiplicity_element::IS_UNIQUE, receiving.clone()).unwrap();
            st.set(obj(&st, 60 + i), multiplicity_element::IS_UNIQUE, merged.clone()).unwrap();
        }
        let (_, fields, checked, _) = property_run(&st);
        let got: Vec<Option<bool>> = (0..4).map(|i| fields[&attribute(i)].is_unique).collect();
        assert_eq!(got, [false, false, false, true].map(Some));
        let c2 = |i| about(Rule::PropertyC2, FindingStatus::Violation, i);
        assert_eq!(checked.findings, vec![c2(1), c2(2), c5(FindingStatus::Violation)]);
        assert_eq!(fields[&result_key(CLASS, &[10, 20])].is_unique, None);
    }
}

/// Property T8: the type of a combined property is the result of its properties' types where T4
/// points them: the E0s, typed by their own side's Order, are typed by the result Order, which
/// neither was; the E1s, typed by Lib's Cash outside the merge, by Cash itself, as both were. The
/// same in either store order, with nothing found.
#[test]
fn property_t8_types_the_result_by_the_resulting_type() {
    for reversed in [false, true] {
        let mut st = subsetting(reversed);
        for (n, ty) in [(50, 10), (60, 20), (51, 33), (61, 33)] {
            st.set(obj(&st, n), typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
        }
        let mut budget = Budget::new();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation).unwrap();
        let found = types(&st, &result, &mut evaluation).unwrap();
        let type_of = |i: u8| result.contributions.keys.iter().position(|key| key.as_ref() == Some(&attribute(i))).and_then(|at| found[at].clone());
        assert_eq!(type_of(0), Some(ResultType::Resolved(Target::Result(result_key(CLASS, &[10, 20])))));
        assert_eq!(type_of(1), Some(ResultType::Resolved(Target::Authored(id(33)))));
        assert_eq!(evaluation.finish().unwrap().findings, vec![]);
    }
}

/// The property T5 reads a subsetted property as the merge result has it (owner, 2026-12-02). Both
/// E2s derived unions: the result E2 is one, and Sales's E3 subsetting its E2 is a subset of a
/// derived union, T5's, which Shared's E3 lacks; nothing is found. Sales's E2 a read-only derived
/// union and Shared's an ordinary writable property: no rule settles whether the result is a
/// derived union, so it is none, an unresolved T2 finding, and no writable derived union is made;
/// Sales's E3 subsetting it is neither T5's nor T2's, an unresolved T5 finding, and no subsets. The
/// same in either store order.
#[test]
fn property_t5_reads_a_derived_union_as_the_merge_result_has_it() {
    for reversed in [false, true] {
        let mut st = attributed(reversed);
        for n in [52, 62] {
            st.set(obj(&st, n), property::IS_DERIVED_UNION, Value::Bool(true)).unwrap();
        }
        subset(&mut st, 53, &[52]);
        let (_, fields, checked, _) = property_run(&st);
        assert_eq!(fields[&attribute(3)].subsets, Some(BTreeSet::from([Target::Result(attribute(2))])));
        assert_eq!(fields[&attribute(2)].is_derived_union, Some(true));
        assert_eq!(checked.findings, vec![]);
        for (n, prop) in [(62, property::IS_DERIVED_UNION), (52, structural_feature::IS_READ_ONLY), (52, property::IS_DERIVED)] {
            st.set(obj(&st, n), prop, Value::Bool(n == 52)).unwrap();
        }
        let (_, fields, checked, _) = property_run(&st);
        assert_eq!((fields[&attribute(2)].is_derived_union, fields[&attribute(2)].is_read_only), (None, Some(false)));
        assert_eq!(fields[&attribute(3)].subsets, None);
        let expected = vec![
            about(Rule::PropertyT5, FindingStatus::Unresolved, 3),
            about(Rule::PropertyT2, FindingStatus::Unresolved, 2),
            c5(FindingStatus::Unresolved),
        ];
        assert_eq!(checked.findings, expected);
    }
}

/// The work of the transformation's fields alone over the merges of Sales.
fn fields_work(st: &Store) -> u64 {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
    fields(st, &result, &mut evaluation).unwrap();
    drop(evaluation);
    budget.spent() - transformed(st, 1).2
}

/// T2 spends a unit for each subsetted property it reads to tell a derived union apart, kept or
/// not: both E3s subsetting all, a derived union of Cash (33) outside the merge, cost two units
/// more, though T2 compares nothing of them. A constraint outside the merge, held two packages deep, is found once
/// for the whole pass: constraining the E0s and the E1s costs one unit for each property it names
/// and two for its one walk up, not one walk for each result.
#[test]
fn the_property_rules_spend_for_every_subset_and_walk_up_from_a_constraint_once() {
    let mut st = attributed(false);
    st.create_with_uuid(CLASS, id(33)).unwrap();
    attribute_in(&mut st, 90, "all", true, (33, class::OWNED_ATTRIBUTE));
    let before = property_work(&st);
    subset(&mut st, 53, &[90]);
    subset(&mut st, 63, &[90]);
    assert_eq!(property_work(&st), before + 2);
    let st = constrained(false, false);
    let mut far = constrained(false, false);
    let (lib, inner) = (obj(&far, 3), far.create_with_uuid(PACKAGE, id(4)).unwrap());
    far.push(lib, package::PACKAGED_ELEMENT, Value::Ref(inner)).unwrap();
    constrain(&mut far, 98, 4, "far", "x > 1", &[50, 51]);
    assert_eq!(fields_work(&far), fields_work(&st) + 2 + 2);
}

/// Every property transformation at once, in either store order: the same fields, findings and
/// work; and the property T5 and T6 spend from the request's budget, one unit short of what the
/// transformation, T5–T13, the property rules and C5 need failing the evaluation.
#[test]
fn the_same_property_transformations_in_the_reversed_store_order_within_the_budget() {
    let every = |reversed| {
        let mut st = subsetting(reversed);
        constrain(&mut st, 70, 10, "pos", "x > 0", &[50, 51]);
        constrain(&mut st, 80, 20, "pos", "x > 0", &[60, 63]);
        st.set(obj(&st, 62), multiplicity_element::IS_UNIQUE, Value::Bool(false)).unwrap();
        subset(&mut st, 63, &[91]);
        st
    };
    let (forwards, backwards) = (property_run(&every(false)), property_run(&every(true)));
    assert_eq!((&forwards.1, &forwards.2, forwards.3), (&backwards.1, &backwards.2, backwards.3));
    let st = every(false);
    for (left, passes) in [(forwards.3, true), (forwards.3 - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&st, obj(&st, 1), &mut evaluation)
            .and_then(|t| fields(&st, &t, &mut evaluation).map(|f| (t, f)))
            .and_then(|(t, f)| properties(&st, &t, &f, &mut evaluation))
            .and_then(|()| valid(&st, obj(&st, 1), &mut evaluation));
        let finished = evaluation.finish().map(|_| ());
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// Sales (1) merging Shared (2), each with the classes Order (10, 20) and Money (11, 21); Lib (3),
/// outside the merge, holds Text (31) and Ghost (39). Each Order's operations, `(n, owner, name,
/// parameters)`, each parameter `(n, name, type, return)`, type 0 for none: Sales's
/// pay(a: Money, b: Text) (60), pay(a: Money) (63), total(): Money (65), log(x) (83) and
/// fee(a: Money): Text (90), its return parameter last; Shared's pay(a: Money, b: Text) (70),
/// pay(b: Text, a: Money) (73), total(): Money (76), log(x) (85) and fee(a: Money): Text (93), its
/// return parameter first.
const OPERATIONS: &[(u8, u8, &str, &[(u8, &str, u8, bool)])] = &[
    (60, 10, "pay", &[(61, "a", 11, false), (62, "b", 31, false)]),
    (63, 10, "pay", &[(64, "a", 11, false)]),
    (65, 10, "total", &[(66, "result", 11, true)]),
    (70, 20, "pay", &[(71, "a", 21, false), (72, "b", 31, false)]),
    (73, 20, "pay", &[(74, "b", 31, false), (75, "a", 21, false)]),
    (76, 20, "total", &[(77, "result", 21, true)]),
    (83, 10, "log", &[(84, "x", 0, false)]),
    (85, 20, "log", &[(86, "x", 0, false)]),
    (90, 10, "fee", &[(91, "a", 11, false), (92, "result", 31, true)]),
    (93, 20, "fee", &[(94, "result", 31, true), (95, "a", 21, false)]),
];

/// [`OPERATIONS`] stored forwards or backwards.
fn operated(reversed: bool) -> Store {
    let parts = [
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (PACKAGE, 3, "Lib", 0),
        (CLASS, 10, "Order", 1),
        (CLASS, 11, "Money", 1),
        (CLASS, 20, "Order", 2),
        (CLASS, 21, "Money", 2),
        (CLASS, 31, "Text", 3),
        (CLASS, 39, "Ghost", 3),
    ];
    let mut st = build(&parts, &[(40, 1, 2)], &[], reversed);
    let mut ops = OPERATIONS.to_vec();
    if reversed {
        ops.reverse();
    }
    for (n, owner, name, params) in ops {
        operate(&mut st, (n, owner, name), params);
    }
    st
}

/// Adds the operation `[n; 16]` named `name` to the class `[owner; 16]`, with the parameters
/// `(n, name, type, return)` in that order, each typed `[type; 16]` (none for 0), a return one when
/// `return`.
fn operate(st: &mut Store, (n, owner, name): (u8, u8, &str), params: &[(u8, &str, u8, bool)]) {
    let op = st.create_with_uuid(OPERATION, id(n)).unwrap();
    st.set(op, named_element::NAME, Value::str(name)).unwrap();
    st.push(obj(st, owner), class::OWNED_OPERATION, Value::Ref(op)).unwrap();
    for &(p, name, ty, returns) in params {
        let o = st.create_with_uuid(PARAMETER, id(p)).unwrap();
        st.set(o, named_element::NAME, Value::str(name)).unwrap();
        if ty != 0 {
            st.set(o, typed_element::TYPE, Value::Ref(obj(st, ty))).unwrap();
        }
        if returns {
            st.set(o, parameter::DIRECTION, Value::Enum(ParameterDirectionKind::Return.index())).unwrap();
        }
        st.push(op, operation::OWNED_PARAMETER, Value::Ref(o)).unwrap();
    }
}

/// The transformation of Sales's merges, then C4, T5–T13, C6, the operation rules and C5, in
/// `evaluation`: the transformation and the fields of its results.
fn operation_steps(st: &Store, evaluation: &mut Evaluation<'_>) -> Result<(Transformed, Vec<Option<Fields>>), MatchingError> {
    let result = transform(st, obj(st, 1), evaluation)?;
    exact_copies(st, &result.contributions.matched, evaluation)?;
    let found = fields(st, &result, evaluation)?;
    types(st, &result, evaluation)?;
    operations(st, &result, &found, evaluation)?;
    valid(st, obj(st, 1), evaluation)?;
    Ok((result, found))
}

/// [`operation_steps`] checked as a proposed edit on a fresh budget: the transformation, the fields
/// of the results T3 combines by key, the finished check and the work spent.
fn operation_run(st: &Store) -> (Transformed, BTreeMap<Arc<LocalKey>, Fields>, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let (result, found) = operation_steps(st, &mut evaluation).unwrap();
    let keyed = result.contributions.keys.iter().zip(found).filter_map(|(key, fields)| Some((key.clone()?, fields?))).collect();
    (result, keyed, evaluation.finish().unwrap(), budget.spent())
}

/// The key of the operation result made of `sources`, held by the result Order of [`operated`].
fn operation_key(sources: &[u8]) -> Arc<LocalKey> {
    held(Role::Member, OPERATION, &result_key(CLASS, &[10, 20]), sources)
}

/// The key of the parameter result made of `sources`, held by the operation result made of `op`.
fn parameter_key(op: &[u8], sources: &[u8]) -> Arc<LocalKey> {
    held(Role::Member, PARAMETER, &operation_key(op), sources)
}

/// Operations match by name and the order and types of their parameters other than the return one,
/// each type where T4 points it: the two pay(a: Money, b: Text) are one result, their Moneys one
/// result and Text, outside the merge, itself. Shared's pay(b: Text, a: Money), the same types in
/// another order, and Sales's pay(a: Money), an overload, are results of their own, copied (T1);
/// the totals match whatever they return, and the logs' absent types are the same. Each operation
/// result holds its parameters matched by place, the return ones together wherever they stand (the
/// fees'), a place's result named when its parameters share the name. Unnamed operations match
/// nothing. Nothing is found.
#[test]
fn overloads_are_told_apart_by_their_ordered_non_return_parameter_types() {
    let (result, _, checked, _) = operation_run(&operated(false));
    assert_eq!(checked.findings, vec![]);
    let operations = [
        (&[60, 70][..], Made::Combined),
        (&[73], Made::Copied(id(73))),
        (&[63], Made::Copied(id(63))),
        (&[65, 76], Made::Combined),
        (&[83, 85], Made::Combined),
        (&[90, 93], Made::Combined),
    ];
    for (sources, how) in operations {
        assert_eq!(made(&result, &operation_key(sources)), Some(how), "{sources:?}");
    }
    let parameters = [
        (&[60, 70][..], &[61, 71][..], Made::Combined),
        (&[60, 70], &[62, 72], Made::Combined),
        (&[73], &[74], Made::Copied(id(74))),
        (&[73], &[75], Made::Copied(id(75))),
        (&[63], &[64], Made::Copied(id(64))),
        (&[65, 76], &[66, 77], Made::Combined),
        (&[83, 85], &[84, 86], Made::Combined),
        (&[90, 93], &[91, 95], Made::Combined),
        (&[90, 93], &[92, 94], Made::Combined),
    ];
    for (op, sources, how) in parameters {
        assert_eq!(made(&result, &parameter_key(op, sources)), Some(how), "{sources:?}");
    }
    let held_by = |metatype| result.contributions.matched.iter().filter(|m| m.metatype == metatype).count();
    assert_eq!((held_by(OPERATION), held_by(PARAMETER)), (6, 9));
    let mut st = operated(false);
    operate(&mut st, (87, 10, ""), &[]);
    operate(&mut st, (88, 20, ""), &[]);
    let (unnamed, _, checked, _) = operation_run(&st);
    assert_eq!(made(&unnamed, &operation_key(&[87])), Some(Made::Copied(id(87))));
    assert_eq!(made(&unnamed, &operation_key(&[88])), Some(Made::Copied(id(88))));
    assert_eq!(checked.findings, vec![]);
    let mut st = operated(false);
    st.set(obj(&st, 71), named_element::NAME, Value::str("x")).unwrap();
    let renamed = transformed(&st, 1).0;
    let names: Vec<Option<&str>> = renamed.contributions.matched.iter().filter(|m| m.metatype == PARAMETER).map(|m| m.name.as_deref()).collect();
    let expected = [Some("a"), Some("result"), Some("x"), Some("a"), None, Some("b"), Some("b"), Some("a"), Some("result")];
    assert_eq!(names, expected);
}

/// Operation T1 and T2's provenance: the merged pay is made of Sales's, its own, and Shared's,
/// entering by the merge, each by its path, and each of its parameters the same way; Shared's
/// pay(b: Text, a: Money), copied, of Shared's alone. Its parameters are merged by the property
/// transformations: the result a is ordered when either is (the property T4), takes the lesser
/// lower bound (T9) and a constraint on Sales's a (the property T6), the reference to a pointing at
/// the result a (T4).
#[test]
fn a_merged_operation_traces_its_sources_and_merges_its_parameters_as_properties() {
    let mut st = operated(false);
    st.set(obj(&st, 71), multiplicity_element::IS_ORDERED, Value::Bool(true)).unwrap();
    lower_bound(&mut st, 61, 0, 140);
    constrain(&mut st, 80, 10, "pos", "a > 0", &[61]);
    let (result, fields, checked, _) = operation_run(&st);
    assert_eq!(checked.findings, vec![]);
    let of = |key: &Arc<LocalKey>| result.contributions.provenance.contributions.iter().filter(|c| c.result == *key).cloned().collect::<Vec<_>>();
    let (pay, a, other) = (operation_key(&[60, 70]), parameter_key(&[60, 70], &[61, 71]), operation_key(&[73]));
    assert_eq!(of(&pay), [by(&pay, 60, 1, 0, "Sales::Order::pay"), by(&pay, 70, 2, 40, "Shared::Order::pay")]);
    assert_eq!(of(&a), [by(&a, 61, 1, 0, "Sales::Order::pay::a"), by(&a, 71, 2, 40, "Shared::Order::pay::a")]);
    assert_eq!(of(&other), [by(&other, 73, 2, 40, "Shared::Order::pay")]);
    let merged = &fields[&a];
    assert_eq!((merged.is_ordered, merged.bounds, merged.is_unique), (Some(true), Some((0, Some(1))), Some(true)));
    assert_eq!(merged.constraints, Some(BTreeSet::from([Target::Result(rule_of_order(CONSTRAINT, &[80]))])));
    assert_eq!(result.rewrites.get(&id(61)), Some(&Target::Result(a)));
    assert_eq!(fields[&pay].constraints, None);
}

/// Paths of Sales's and Shared's `name` in their Order, below an operation pay when `pay`.
fn pair_paths(name: &str) -> [String; 2] {
    [format!("Sales::Order::{name}"), format!("Shared::Order::{name}")]
}

/// A finding of `rule` with `status` about Sales's `[a; 16]` and Shared's `[b; 16]`, `name` in
/// their Orders.
fn pair(rule: Rule, status: FindingStatus, (a, b): (u8, u8), name: &str) -> Finding {
    let [x, y] = pair_paths(name);
    found(rule, status, &[a, b], &[&x, &y])
}

/// Operation C2: both pays queries, or neither, find nothing. Shared's pay a query and Sales's not
/// violates C2, naming both, Sales's first, and C5 refuses; no rule says whether the result is a
/// query, so T2 finds it unsettled too. Sales's alone a query is no violation, but no rule says
/// whether the result is one either: unresolved. The same in the reversed store order.
#[test]
fn operation_c2_refuses_a_merged_query_matched_by_a_receiving_non_query() {
    for reversed in [false, true] {
        let query = |ns: &[u8]| {
            let mut st = operated(reversed);
            for &n in ns {
                st.set(obj(&st, n), operation::IS_QUERY, Value::Bool(true)).unwrap();
            }
            operation_run(&st).2.findings
        };
        assert_eq!(query(&[60, 70]), vec![]);
        let unsettled = pair(Rule::OperationT2, FindingStatus::Unresolved, (60, 70), "pay");
        let refused = pair(Rule::OperationC2, FindingStatus::Violation, (60, 70), "pay");
        assert_eq!(query(&[70]), vec![refused, unsettled.clone(), c5(FindingStatus::Violation)]);
        assert_eq!(query(&[60]), vec![unsettled, c5(FindingStatus::Unresolved)]);
    }
}

/// C2 compares each receiving operation with each merged one, never two of one side: Sales merges
/// Extra (4) too, whose Order (25) has pay(a: Money, b: Text) (97), a query, and Sales's Order a
/// second such pay (96), a query. Only Sales's first pay, no query, with Extra's violates C2; the
/// queries differing leave the result unsettled (T2); C5 refuses both merges.
#[test]
fn operation_c2_compares_a_receiving_operation_with_a_merged_one_only() {
    let mut st = operated(false);
    let extra = st.create_with_uuid(PACKAGE, id(4)).unwrap();
    st.set(extra, named_element::NAME, Value::str("Extra")).unwrap();
    let order = st.create_with_uuid(CLASS, id(25)).unwrap();
    st.set(order, named_element::NAME, Value::str("Order")).unwrap();
    st.push(extra, package::PACKAGED_ELEMENT, Value::Ref(order)).unwrap();
    let merge = st.create_with_uuid(PACKAGE_MERGE, id(41)).unwrap();
    st.set(merge, package_merge::MERGED_PACKAGE, Value::Ref(extra)).unwrap();
    st.push(obj(&st, 1), package::PACKAGE_MERGE, Value::Ref(merge)).unwrap();
    operate(&mut st, (97, 25, "pay"), &[(98, "a", 11, false), (99, "b", 31, false)]);
    operate(&mut st, (96, 10, "pay"), &[(101, "a", 11, false), (102, "b", 31, false)]);
    for n in [96, 97] {
        st.set(obj(&st, n), operation::IS_QUERY, Value::Bool(true)).unwrap();
    }
    let pays = ["Sales::Order::pay", "Sales::Order::pay", "Shared::Order::pay", "Extra::Order::pay"];
    let expected = vec![
        found(Rule::OperationC2, FindingStatus::Violation, &[60, 97], &["Sales::Order::pay", "Extra::Order::pay"]),
        found(Rule::OperationT2, FindingStatus::Unresolved, &[60, 96, 70, 97], &pays),
        found(Rule::GeneralC5, FindingStatus::Violation, &[40, 41], &["Sales → Shared", "Sales → Extra"]),
    ];
    assert_eq!(operation_run(&st).2.findings, expected);
}

/// Operation C1: matching parameters conform as properties do. Both a's not unique find nothing;
/// Shared's a alone not unique violates C1, naming both parameters; totals returning Money and
/// Text, which do not conform, violate C6 about their return parameters, which C6 names as it names
/// a property, by its full path; C5 refuses.
#[test]
fn operation_c1_refuses_parameters_differing_in_unique_or_in_a_type_that_does_not_conform() {
    let mut st = operated(false);
    for n in [61, 71] {
        st.set(obj(&st, n), multiplicity_element::IS_UNIQUE, Value::Bool(false)).unwrap();
    }
    assert_eq!(operation_run(&st).2.findings, vec![]);
    st.set(obj(&st, 61), multiplicity_element::IS_UNIQUE, Value::Bool(true)).unwrap();
    st.set(obj(&st, 77), typed_element::TYPE, Value::Ref(obj(&st, 31))).unwrap();
    let expected = vec![
        found(Rule::GeneralC6, FindingStatus::Violation, &[66, 77], &["Sales::Order::total::result", "Shared::Order::total::result"]),
        pair(Rule::OperationC1, FindingStatus::Violation, (61, 71), "pay::a"),
        c5(FindingStatus::Violation),
    ];
    assert_eq!(operation_run(&st).2.findings, expected);
}

/// Operation T2: what rules settle may differ with nothing found: visibility (T5), leaf (T13),
/// redefinitions (T12, Sales's pay redefining Text's pay outside the merge), a parameter's ordering
/// (the property T4) and bounds (T9, T10). What no rule settles leaves the
/// result unsettled, an unresolved finding about its operations or its parameters: Shared's pay
/// static, Shared's total without its return parameter, Shared's pay's a named x or an out one,
/// and C5 follows.
#[test]
fn operation_t2_leaves_a_difference_no_rule_settles_unresolved() {
    let mut st = operated(false);
    st.set(obj(&st, 60), named_element::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
    st.set(obj(&st, 70), redefinable_element::IS_LEAF, Value::Bool(true)).unwrap();
    st.set(obj(&st, 61), multiplicity_element::IS_ORDERED, Value::Bool(true)).unwrap();
    upper_bound(&mut st, 72, None, 150);
    operate(&mut st, (89, 31, "pay"), &[]);
    st.push(obj(&st, 60), operation::REDEFINED_OPERATION, Value::Ref(obj(&st, 89))).unwrap();
    assert_eq!(operation_run(&st).2.findings, vec![]);
    let changes: [(fn(&mut Store), Finding); 4] = [
        (
            |st| st.set(obj(st, 70), feature::IS_STATIC, Value::Bool(true)).map(drop).unwrap(),
            pair(Rule::OperationT2, FindingStatus::Unresolved, (60, 70), "pay"),
        ),
        (
            |st| st.remove_value(obj(st, 76), operation::OWNED_PARAMETER, &Value::Ref(obj(st, 77))).map(drop).unwrap(),
            pair(Rule::OperationT2, FindingStatus::Unresolved, (65, 76), "total"),
        ),
        (
            |st| st.set(obj(st, 71), named_element::NAME, Value::str("x")).map(drop).unwrap(),
            found(Rule::OperationT2, FindingStatus::Unresolved, &[61, 71], &["Sales::Order::pay::a", "Shared::Order::pay::x"]),
        ),
        (
            |st| st.set(obj(st, 71), parameter::DIRECTION, Value::Enum(ParameterDirectionKind::Out.index())).map(drop).unwrap(),
            pair(Rule::OperationT2, FindingStatus::Unresolved, (61, 71), "pay::a"),
        ),
    ];
    for (change, finding) in changes {
        let mut changed = operated(false);
        change(&mut changed);
        assert_eq!(operation_run(&changed).2.findings, vec![finding, c5(FindingStatus::Unresolved)]);
    }
}

/// An operation whose parameter type T4 points nowhere cannot be told to match or not, so it matches
/// nothing, an unresolved T1 finding about it: Sales's and Shared's hook(h: Hook), Hook nested in
/// Sales's interface Port, whose members are part of it, are two results, each found once (C6 finds
/// its type unresolved too); Shared's hook(g: Ghost), Ghost since gone, is one result, the dangling
/// type the integrity error. The same in the reversed store order.
#[test]
fn an_operation_whose_parameter_type_points_nowhere_matches_nothing_unresolved() {
    for reversed in [false, true] {
        let mut st = operated(reversed);
        let port = st.create_with_uuid(INTERFACE, id(12)).unwrap();
        st.set(port, named_element::NAME, Value::str("Port")).unwrap();
        st.push(obj(&st, 1), package::PACKAGED_ELEMENT, Value::Ref(port)).unwrap();
        let hook = st.create_with_uuid(CLASS, id(13)).unwrap();
        st.set(hook, named_element::NAME, Value::str("Hook")).unwrap();
        st.push(port, interface::NESTED_CLASSIFIER, Value::Ref(hook)).unwrap();
        let mut added =
            [((67, 10, "hook"), [(68, "h", 13, false)]), ((78, 20, "hook"), [(79, "h", 13, false)]), ((81, 20, "lost"), [(82, "g", 39, false)])];
        if reversed {
            added.reverse();
        }
        for (op, params) in added {
            operate(&mut st, op, &params);
        }
        st.apply_delta(&Delta(vec![Op::Destroy { obj: obj(&st, 39), class: CLASS, uuid: id(39) }])).unwrap();
        let (result, _, checked, _) = operation_run(&st);
        for (n, how) in [(67, Made::Copied(id(67))), (78, Made::Copied(id(78))), (81, Made::Copied(id(81)))] {
            assert_eq!(made(&result, &operation_key(&[n])), Some(how));
        }
        let unsettled = |n, path| found(Rule::OperationT1, FindingStatus::Unresolved, &[n], &[path]);
        let typed = |n, path| found(Rule::GeneralC6, FindingStatus::Unresolved, &[n], &[path]);
        let expected = vec![
            unsettled(67, "Sales::Order::hook"),
            unsettled(78, "Shared::Order::hook"),
            unsettled(81, "Shared::Order::lost"),
            found(Rule::DanglingType, FindingStatus::Violation, &[82], &["Shared::Order::lost::g"]),
            typed(68, "Sales::Order::hook::h"),
            typed(79, "Shared::Order::hook::h"),
            c5(FindingStatus::Violation),
        ];
        assert_eq!(checked.findings, expected);
    }
}

/// [`operated`] with every rule finding something: Shared's pay a query, Sales's pay's a unique and
/// Shared's not, Shared's total static, Shared's pay's b named c, and a hook typed by Hook nested in
/// Sales's interface Port.
fn every_operation_rule(reversed: bool) -> Store {
    let mut st = operated(reversed);
    st.set(obj(&st, 70), operation::IS_QUERY, Value::Bool(true)).unwrap();
    st.set(obj(&st, 71), multiplicity_element::IS_UNIQUE, Value::Bool(false)).unwrap();
    st.set(obj(&st, 76), feature::IS_STATIC, Value::Bool(true)).unwrap();
    st.set(obj(&st, 72), named_element::NAME, Value::str("c")).unwrap();
    let port = st.create_with_uuid(INTERFACE, id(12)).unwrap();
    st.set(port, named_element::NAME, Value::str("Port")).unwrap();
    st.push(obj(&st, 1), package::PACKAGED_ELEMENT, Value::Ref(port)).unwrap();
    let hook = st.create_with_uuid(CLASS, id(13)).unwrap();
    st.push(port, interface::NESTED_CLASSIFIER, Value::Ref(hook)).unwrap();
    operate(&mut st, (67, 10, "hook"), &[(68, "h", 13, false)]);
    st
}

/// Every operation rule at once, in either store order: the same results, fields, findings and
/// work.
#[test]
fn the_same_operation_merge_in_the_reversed_store_order() {
    let (forwards, backwards) = (operation_run(&every_operation_rule(false)), operation_run(&every_operation_rule(true)));
    assert_eq!(forwards.0, backwards.0);
    assert_eq!((&forwards.1, &forwards.2, forwards.3), (&backwards.1, &backwards.2, backwards.3));
    let rules: Vec<&str> = forwards.2.findings.iter().map(|f| f.rule).collect();
    let expected = [
        Rule::OperationT1,
        Rule::GeneralC6,
        Rule::OperationC2,
        Rule::OperationT2,
        Rule::OperationC1,
        Rule::OperationT2,
        Rule::OperationT2,
        Rule::GeneralC5,
    ];
    assert_eq!(rules, expected.map(Rule::id));
}

/// The operation rules spend from the request's budget, matching included: one unit short of what
/// the transformation, T5–T13, C6, the operation rules and C5 need fails the evaluation; the exact
/// amount passes.
#[test]
fn a_reached_work_cap_fails_the_operation_rules_and_their_evaluation() {
    let st = every_operation_rule(false);
    let needed = operation_run(&st).3;
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = operation_steps(&st, &mut evaluation).map(drop);
        let finished = evaluation.finish().map(drop);
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// Sales (1) merging Shared (2) and, when `extra`, Extra (3), each holding an enumeration Kind (10,
/// 20, 30), with the literals `(n, name, kind)`, each listed in its Kind in the order given and
/// created in that order, or all created in reverse.
fn enumerated(literals: &[(u8, &str, u8)], extra: bool, reversed: bool) -> Store {
    let mut parts = vec![(PACKAGE, 1, "Sales", 0), (PACKAGE, 2, "Shared", 0), (ENUMERATION, 10, "Kind", 1), (ENUMERATION, 20, "Kind", 2)];
    let mut merges = vec![(40, 1, 2)];
    if extra {
        parts.extend([(PACKAGE, 3, "Extra", 0), (ENUMERATION, 30, "Kind", 3)]);
        merges.push((41, 1, 3));
    }
    let mut st = build(&parts, &merges, &[], reversed);
    let mut created = literals.to_vec();
    if reversed {
        created.reverse();
    }
    for (n, name, _) in created {
        let literal = st.create_with_uuid(ENUMERATION_LITERAL, id(n)).unwrap();
        st.set(literal, named_element::NAME, Value::str(name)).unwrap();
    }
    for &(n, _, kind) in literals {
        st.push(obj(&st, kind), enumeration::OWNED_LITERAL, Value::Ref(obj(&st, n))).unwrap();
    }
    st
}

/// The transformation of Sales's merges, the enumeration rules and C5, in `evaluation`: the
/// transformation and each result's literal order.
type Ordered = (Transformed, Vec<Option<Box<[Arc<LocalKey>]>>>);

/// [`Ordered`]'s steps in `evaluation`.
fn enumeration_steps(st: &Store, evaluation: &mut Evaluation<'_>) -> Result<Ordered, MatchingError> {
    let result = transform(st, obj(st, 1), evaluation)?;
    let orders = enumerations(st, &result, evaluation)?;
    valid(st, obj(st, 1), evaluation)?;
    Ok((result, orders))
}

/// [`enumeration_steps`] checked as a proposed edit on a fresh budget: the literal order of the
/// result Kind made of `kind`, the finished check, the transformation and the work spent.
fn enumeration_run(st: &Store, kind: &[u8]) -> (Option<Box<[Arc<LocalKey>]>>, Checked, Transformed, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let (result, orders) = enumeration_steps(st, &mut evaluation).unwrap();
    let key = result_key(ENUMERATION, kind);
    let at = result.contributions.keys.iter().position(|k| k.as_ref() == Some(&key)).unwrap();
    (orders[at].clone(), evaluation.finish().unwrap(), result, budget.spent())
}

/// The keys of the literal results made of each of `literals` in the result Kind made of `kind`.
fn literals_of(kind: &[u8], literals: &[&[u8]]) -> Box<[Arc<LocalKey>]> {
    literals.iter().map(|sources| held(Role::Member, ENUMERATION_LITERAL, &result_key(ENUMERATION, kind), sources)).collect()
}

/// The C5 finding with `status` over Sales's merges of Shared and of Extra.
fn c5_both(status: FindingStatus) -> Finding {
    found(Rule::GeneralC5, status, &[40, 41], &["Sales → Shared", "Sales → Extra"])
}

/// Enumeration C1: Sales's Kind listing low before high and Shared's high before low is a
/// violation naming both enumerations, Sales's first, with no literal order, and C5 refuses; the
/// same two in one order find nothing. Two merged enumerations are compared too, named by path,
/// whatever the receiving one lists. The same in the reversed store order.
#[test]
fn enumeration_c1_refuses_matching_literals_in_another_order() {
    for reversed in [false, true] {
        let st = enumerated(&[(50, "low", 10), (51, "high", 10), (61, "high", 20), (60, "low", 20)], false, reversed);
        let (order, checked, _, _) = enumeration_run(&st, &[10, 20]);
        let c1 = found(Rule::EnumerationC1, FindingStatus::Violation, &[10, 20], &["Sales::Kind", "Shared::Kind"]);
        assert_eq!((order, checked.outcome, checked.findings), (None, Outcome::Refused, vec![c1, c5(FindingStatus::Violation)]));
        let st = enumerated(&[(50, "low", 10), (51, "high", 10), (60, "low", 20), (61, "high", 20)], false, reversed);
        let (order, checked, _, _) = enumeration_run(&st, &[10, 20]);
        assert_eq!((order, checked.findings), (Some(literals_of(&[10, 20], &[&[50, 60], &[51, 61]])), vec![]));
        let three = [(50, "low", 10), (60, "low", 20), (61, "high", 20), (71, "high", 30), (70, "low", 30)];
        let (order, checked, _, _) = enumeration_run(&enumerated(&three, true, reversed), &[10, 20, 30]);
        let c1 = found(Rule::EnumerationC1, FindingStatus::Violation, &[30, 20], &["Extra::Kind", "Shared::Kind"]);
        assert_eq!((order, checked.findings), (None, vec![c1, c5_both(FindingStatus::Violation)]));
    }
}

/// Enumeration T1: Shared's mid and a, with no match, join the result, every literal once in an
/// order keeping both Kinds': low, mid, high, then Shared's a and Sales's b, free to come next
/// together, in the order of their UUIDs, so a before b, and b first once its UUID is less, whichever
/// side holds it. Nothing is found. Sales's Kind listing low twice orders it where it first stands,
/// and Sales's Solo, copied, gets no order.
#[test]
fn enumeration_t1_keeps_every_order_and_breaks_ties_by_uuid() {
    let kind = |a| [(50, "low", 10), (52, "high", 10), (57, "b", 10), (60, "low", 20), (61, "mid", 20), (62, "high", 20), (a, "a", 20)];
    let (order, checked, _, _) = enumeration_run(&enumerated(&kind(56), false, false), &[10, 20]);
    assert_eq!(order, Some(literals_of(&[10, 20], &[&[50, 60], &[61], &[52, 62], &[56], &[57]])));
    assert_eq!(checked.findings, vec![]);
    let (order, _, _, _) = enumeration_run(&enumerated(&kind(58), false, false), &[10, 20]);
    assert_eq!(order, Some(literals_of(&[10, 20], &[&[50, 60], &[61], &[52, 62], &[57], &[58]])));
    // A literal listed twice counts where it first stands; a copied enumeration has no order to make.
    let mut st = enumerated(&[(50, "low", 10), (51, "high", 10), (53, "low", 10), (60, "low", 20), (61, "high", 20)], false, false);
    let solo = st.create_with_uuid(ENUMERATION, id(11)).unwrap();
    st.set(solo, named_element::NAME, Value::str("Solo")).unwrap();
    st.push(obj(&st, 1), package::PACKAGED_ELEMENT, Value::Ref(solo)).unwrap();
    let (order, checked, _, _) = enumeration_run(&st, &[10, 20]);
    assert_eq!((order, checked.findings), (Some(literals_of(&[10, 20], &[&[50, 53, 60], &[51, 61]])), vec![]));
    assert_eq!(enumeration_run(&st, &[11]).0, None);
}

/// The same transformation, literal order, findings and work in either store order, for an order
/// that a tie decides.
#[test]
fn the_same_literal_order_in_the_reversed_store_order() {
    let literals = [(50, "low", 10), (57, "b", 10), (60, "low", 20), (56, "a", 20), (63, "c", 20)];
    let (forwards, backwards) =
        (enumeration_run(&enumerated(&literals, false, false), &[10, 20]), enumeration_run(&enumerated(&literals, false, true), &[10, 20]));
    assert_eq!(forwards.0, Some(literals_of(&[10, 20], &[&[50, 60], &[56], &[57], &[63]])));
    assert_eq!((&forwards.0, &forwards.1, &forwards.2, forwards.3), (&backwards.0, &backwards.1, &backwards.2, backwards.3));
}

/// Three Kinds that agree two by two, a before b in Sales's, b before c in Shared's and c before a
/// in Extra's, allow no order: no rule settles one, so T1 is unresolved about all three, with no
/// order and no C1 violation. Matching literals differing in a specification no rule settles leave
/// T1 unresolved about both; differing in visibility alone, which the general T5 settles, they do
/// not.
#[test]
fn enumeration_t1_is_unresolved_where_no_order_or_value_is_settled() {
    let three = [(50, "a", 10), (51, "b", 10), (61, "b", 20), (62, "c", 20), (72, "c", 30), (70, "a", 30)];
    let (order, checked, _, _) = enumeration_run(&enumerated(&three, true, false), &[10, 20, 30]);
    let t1 = found(Rule::EnumerationT1, FindingStatus::Unresolved, &[10, 20, 30], &["Sales::Kind", "Shared::Kind", "Extra::Kind"]);
    assert_eq!((order, checked.outcome, checked.findings), (None, Outcome::NotFullyVerified, vec![t1, c5_both(FindingStatus::Unresolved)]));
    let mut st = enumerated(&[(50, "low", 10), (60, "low", 20)], false, false);
    st.set(obj(&st, 60), packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
    assert_eq!(enumeration_run(&st, &[10, 20]).1.findings, vec![]);
    let value = st.create_with_uuid(LITERAL_INTEGER, id(160)).unwrap();
    st.set(value, literal_integer::VALUE, Value::Int(2)).unwrap();
    st.set(obj(&st, 60), instance_specification::SPECIFICATION, Value::Ref(value)).unwrap();
    let (order, checked, _, _) = enumeration_run(&st, &[10, 20]);
    let t1 = found(Rule::EnumerationT1, FindingStatus::Unresolved, &[50, 60], &["Sales::Kind::low", "Shared::Kind::low"]);
    assert_eq!((order, checked.findings), (Some(literals_of(&[10, 20], &[&[50, 60]])), vec![t1, c5(FindingStatus::Unresolved)]));
}

/// The enumeration rules spend from the request's budget: one unit short of what the
/// transformation, the enumeration rules and C5 need fails the evaluation; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_enumeration_rules_and_their_evaluation() {
    let st = enumerated(&[(50, "low", 10), (51, "high", 10), (61, "high", 20), (60, "low", 20), (62, "max", 20)], false, false);
    let needed = enumeration_run(&st, &[10, 20]).3;
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = enumeration_steps(&st, &mut evaluation).map(drop);
        let finished = evaluation.finish().map(drop);
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// The transformation of Sales's merges, the constraint rules and C5, in `evaluation`: the
/// transformation and each result's constraints.
fn constraint_steps(st: &Store, evaluation: &mut Evaluation<'_>) -> Result<(Transformed, Vec<Option<BTreeSet<Target>>>), MatchingError> {
    let result = transform(st, obj(st, 1), evaluation)?;
    let found = constraints(st, &result, evaluation)?;
    valid(st, obj(st, 1), evaluation)?;
    Ok((result, found))
}

/// [`constraint_steps`] checked as a proposed edit on a fresh budget: the constraints T1 gives each
/// result by key, the finished check and the work spent.
fn constraint_run(st: &Store) -> (BTreeMap<Arc<LocalKey>, Option<BTreeSet<Target>>>, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let (result, found) = constraint_steps(st, &mut evaluation).unwrap();
    let keyed = result.contributions.keys.into_iter().zip(found).filter_map(|(key, found)| Some((key?, found))).collect();
    (keyed, evaluation.finish().unwrap(), budget.spent())
}

/// [`attributed`] with the package Lib (3), outside the merge, an interface Port (14, 24) in Sales
/// and in Shared, exact copies, and an operation pay(a) (90, 92) in each Order, with the parameters
/// 91 and 93.
fn ruled(reversed: bool) -> Store {
    let mut st = attributed(reversed);
    let lib = st.create_with_uuid(PACKAGE, id(3)).unwrap();
    st.set(lib, named_element::NAME, Value::str("Lib")).unwrap();
    for (n, package) in [(14, 1), (24, 2)] {
        let port = st.create_with_uuid(INTERFACE, id(n)).unwrap();
        st.set(port, named_element::NAME, Value::str("Port")).unwrap();
        st.push(obj(&st, package), package::PACKAGED_ELEMENT, Value::Ref(port)).unwrap();
    }
    operate(&mut st, (90, 10, "pay"), &[(91, "a", 0, false)]);
    operate(&mut st, (92, 20, "pay"), &[(93, "a", 0, false)]);
    st
}

/// The finding of `merge.constraint.C1`, unresolved, about the constraints `pair` at `paths`.
fn c1(pair: [u8; 2], paths: [&str; 2]) -> Finding {
    found(Rule::ConstraintC1, FindingStatus::Unresolved, &pair, &paths)
}

/// Constraint C1: Sales's invariant inv on its Order and Shared's rule on its own, a body no parser
/// could read, are brought together by the result Order and never evaluated: unresolved, never a
/// violation, named in the order of their UUIDs, and C5 follows; the same text finds nothing. Lib's p and q on the two Ports, exact
/// copies kept as one, are unresolved too, and the constraints of the two pays' parameters a.
/// Matching constraints are one result: two invs on the Orders with other bodies are unresolved,
/// once though both the Order and the inv results bring them together, differing in visibility
/// alone they are not, and [`constrained`]'s pos, matching,
/// is unresolved once with another body. Matching properties' own constraints are the property C3's.
/// The same in the reversed store order.
#[test]
fn constraint_c1_leaves_constraints_brought_together_unresolved_never_evaluated() {
    for reversed in [false, true] {
        let invariants = |body| {
            let mut st = ruled(reversed);
            constrain(&mut st, 76, 10, "inv", "x > 0", &[10]);
            constrain(&mut st, 75, 20, "rule", body, &[20]);
            constraint_run(&st).1
        };
        let checked = invariants("1 / 0 >>> (( not OCL");
        let expected = vec![c1([75, 76], ["Shared::Order::rule", "Sales::Order::inv"]), c5(FindingStatus::Unresolved)];
        assert_eq!((checked.outcome, checked.findings), (Outcome::NotFullyVerified, expected));
        assert_eq!(invariants("x > 0").findings, vec![]);
        let mut st = ruled(reversed);
        constrain(&mut st, 77, 3, "p", "x > 0", &[14]);
        constrain(&mut st, 87, 3, "q", "x > 1", &[24]);
        constrain(&mut st, 78, 10, "pa", "a > 0", &[91]);
        constrain(&mut st, 88, 20, "pb", "a > 1", &[93]);
        constrain(&mut st, 79, 10, "own", "e > 0", &[50]);
        constrain(&mut st, 89, 20, "other", "e > 1", &[60]);
        let expected =
            vec![c1([77, 87], ["Lib::p", "Lib::q"]), c1([78, 88], ["Sales::Order::pa", "Shared::Order::pb"]), c5(FindingStatus::Unresolved)];
        assert_eq!(constraint_run(&st).1.findings, expected);
        let matching = |shared: &str, private| {
            let mut st = ruled(reversed);
            constrain(&mut st, 76, 10, "inv", "x > 0", &[10]);
            constrain(&mut st, 86, 20, "inv", shared, &[20]);
            if private {
                st.set(obj(&st, 86), packageable_element::VISIBILITY, Value::Enum(VisibilityKind::Private.index())).unwrap();
            }
            constraint_run(&st).1.findings
        };
        assert_eq!(matching("x >= 0", false), vec![c1([76, 86], ["Sales::Order::inv", "Shared::Order::inv"]), c5(FindingStatus::Unresolved)]);
        assert_eq!(matching("x > 0", true), vec![]);
        assert_eq!(constraint_run(&constrained(false, reversed)).1.findings, vec![]);
        let pos = vec![c1([70, 80], ["Sales::Order::pos", "Shared::Order::pos"]), c5(FindingStatus::Unresolved)];
        assert_eq!(constraint_run(&constrained(true, reversed)).1.findings, pos);
    }
}

/// Constraint T1: the result Order has Sales's inv and Shared's rule, each once as its result; the
/// kept Port has Lib's p and q, outside the merge, as themselves; the pay result has none, and the
/// parameter a's are the property T6's, none here; a copied result's are its own, none here either.
/// A precondition of Sales's run constraining its Order and its pay, held inside a result's element
/// without a result of its own, leaves Order's and pay's unresolved, a finding about both Orders
/// and one about both pays, by their paths through their classes. The same in the
/// reversed store order.
#[test]
fn constraint_t1_gives_a_result_every_constraint_of_its_elements_once() {
    for reversed in [false, true] {
        let mut st = ruled(reversed);
        constrain(&mut st, 76, 10, "inv", "x > 0", &[10]);
        constrain(&mut st, 86, 20, "rule", "x > 0", &[20]);
        constrain(&mut st, 77, 3, "p", "x > 0", &[14]);
        constrain(&mut st, 87, 3, "q", "x > 0", &[24]);
        let (given, checked, _) = constraint_run(&st);
        assert_eq!(checked.findings, vec![]);
        let order = result_key(CLASS, &[10, 20]);
        let both = BTreeSet::from([Target::Result(rule_of_order(CONSTRAINT, &[76])), Target::Result(rule_of_order(CONSTRAINT, &[86]))]);
        assert_eq!(given[&order], Some(both));
        assert_eq!(given[&result_key(INTERFACE, &[14, 24])], Some(BTreeSet::from([Target::Authored(id(77)), Target::Authored(id(87))])));
        let pay = held(Role::Member, OPERATION, &order, &[90, 92]);
        assert_eq!((&given[&pay], &given[&held(Role::Member, PARAMETER, &pay, &[91, 93])]), (&Some(BTreeSet::new()), &None));
        assert_eq!(given[&held(Role::Member, PROPERTY, &order, &[64])], None);
        let run = st.create_with_uuid(OPERATION, id(95)).unwrap();
        st.set(run, named_element::NAME, Value::str("run")).unwrap();
        st.push(obj(&st, 10), class::OWNED_OPERATION, Value::Ref(run)).unwrap();
        constrain(&mut st, 96, 95, "pre", "x > 0", &[10, 90]);
        let (given, checked, _) = constraint_run(&st);
        let pays = found(Rule::ConstraintT1, FindingStatus::Unresolved, &[90, 92], &["Sales::Order::pay", "Shared::Order::pay"]);
        assert_eq!((&given[&order], &given[&pay]), (&None, &None));
        assert_eq!(checked.findings, vec![found_t1(), pays, c5(FindingStatus::Unresolved)]);
    }
}

/// The constraint T1 finding about the two Orders, unresolved.
fn found_t1() -> Finding {
    found(Rule::ConstraintT1, FindingStatus::Unresolved, &[10, 20], &["Sales::Order", "Shared::Order"])
}

/// The constraint rules spend from the request's budget, the same in either store order: one unit
/// short of what the transformation, the constraint rules and C5 need fails the evaluation; the
/// exact amount passes.
#[test]
fn a_reached_work_cap_fails_the_constraint_rules_and_their_evaluation() {
    let every = |reversed| {
        let mut st = constrained(true, reversed);
        constrain(&mut st, 76, 10, "inv", "x > 0", &[10]);
        constrain(&mut st, 86, 20, "rule", "x > 1", &[20]);
        st
    };
    let (forwards, backwards) = (constraint_run(&every(false)), constraint_run(&every(true)));
    assert_eq!(forwards, backwards);
    let st = every(false);
    for (left, passes) in [(forwards.2, true), (forwards.2 - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = constraint_steps(&st, &mut evaluation).map(drop);
        let finished = evaluation.finish().map(drop);
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// The packages of [`wide`]: Sales and the packages it merges.
const WIDE: [&str; 6] = ["Sales", "P2", "P3", "P4", "P5", "P6"];

/// Sales (1) merging the packages 2… up to `packages` of [`WIDE`] (merges `[40 + p; 16]`), each
/// package `p` holding an enumeration Kind (`[20 + p; 16]`) of `literals` literals of its own, named
/// `<p>.<i>` with the UUID of bytes `[20 + p, i, 1, 0…]`, so no two match.
fn wide(packages: u8, literals: u8) -> Store {
    let parts: Vec<Part> = (1..=packages).flat_map(|p| [(PACKAGE, p, WIDE[usize::from(p - 1)], 0), (ENUMERATION, 20 + p, "Kind", p)]).collect();
    let merges: Vec<(u8, u8, u8)> = (2..=packages).map(|p| (40 + p, 1, p)).collect();
    let mut st = build(&parts, &merges, &[], false);
    for p in 1..=packages {
        for i in 0..literals {
            let mut bytes = [0; 16];
            bytes[..3].copy_from_slice(&[20 + p, i, 1]);
            let literal = st.create_with_uuid(ENUMERATION_LITERAL, Uuid(bytes)).unwrap();
            st.set(literal, named_element::NAME, Value::str(&format!("{p}.{i}"))).unwrap();
            st.push(obj(&st, 20 + p), enumeration::OWNED_LITERAL, Value::Ref(literal)).unwrap();
        }
    }
    st
}

/// The work of the enumeration rules alone over the merges of Sales, after the transformation.
fn enumeration_work(st: &Store) -> u64 {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
    enumerations(st, &result, &mut evaluation).unwrap();
    drop(evaluation);
    budget.spent() - transformed(st, 1).2
}

/// Comparing two enumerations costs one unit for the pair and one for each literal of the first
/// looked up in the second, so the work grows with the literals compared: for `k` Kinds of `n`
/// literals, none matching, `k·n` literals read, `k(k−1)/2` pairs of `1 + n` units each and `k·n`
/// literals placed.
#[test]
fn comparing_two_enumerations_costs_one_unit_a_literal_compared() {
    for (k, n) in [(2u64, 1u64), (2, 4), (2, 16), (4, 16), (6, 40)] {
        let work = k * n + k * (k - 1) / 2 * (1 + n) + k * n;
        assert_eq!(enumeration_work(&wide(u8::try_from(k).unwrap(), u8::try_from(n).unwrap())), work, "{k} Kinds of {n}");
    }
}

/// Many merged packages with large Kinds spend from the request's budget for every literal
/// compared: one unit short of what the transformation, the enumeration rules and C5 need fails the
/// evaluation; the exact amount passes.
#[test]
fn a_reached_work_cap_fails_many_large_enumerations() {
    let st = wide(6, 200);
    let needed = enumeration_run(&st, &[21, 22, 23, 24, 25, 26]).3;
    // Fifteen pairs of two hundred literals compared each: 1200 read, 15 · 201 compared, 1200 placed.
    assert_eq!(enumeration_work(&st), 1200 + 15 * 201 + 1200);
    for (left, passes) in [(needed, true), (needed - 1, false)] {
        let mut budget = Budget::new();
        budget.spend(MAX_WORK - left).unwrap();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = enumeration_steps(&st, &mut evaluation).map(drop);
        let finished = evaluation.finish().map(drop);
        let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
        assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
    }
}

/// Where an end of [`linked`] sits: owned by its association, among its navigable owned ends too,
/// or an attribute of the class or interface `[n; 16]`.
#[derive(Debug, Clone, Copy)]
enum Held {
    Association,
    Navigable,
    Class(u8),
}

/// An end of [`linked`]: its byte, its name ("" for none), the byte of its type (0 for none), where
/// it sits and whether it is composite.
type EndOf = (u8, &'static str, u8, Held, bool);

/// Sales's ends of Buys: buyer, typed by Customer, and order, typed by Order, each owned by Buys.
const SALES_ENDS: [EndOf; 2] = [(50, "buyer", 11, Held::Association, false), (51, "order", 10, Held::Association, false)];

/// Shared's ends of Buys: the same, in the other member order.
const SHARED_ENDS: [EndOf; 2] = [(61, "order", 20, Held::Association, false), (60, "buyer", 21, Held::Association, false)];

/// Sales (1) merging Shared (2) (merge 40), each holding the classes Order (10, 20) and Customer
/// (11, 21), the interface Payee (13, 23) and Buys (12, 22) of `kind`, Sales's with the ends
/// `sales` and Shared's with `shared`, each in its member order; Lib (3), outside the merge, holds
/// the class Cash (33). Everything is created in the reversed order when `reversed`.
fn linked_as(kind: ClassId, sales: &[EndOf], shared: &[EndOf], reversed: bool) -> Store {
    let parts = [
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (CLASS, 10, "Order", 1),
        (CLASS, 11, "Customer", 1),
        (kind, 12, "Buys", 1),
        (CLASS, 20, "Order", 2),
        (CLASS, 21, "Customer", 2),
        (kind, 22, "Buys", 2),
        (INTERFACE, 13, "Payee", 1),
        (INTERFACE, 23, "Payee", 2),
        (PACKAGE, 3, "Lib", 0),
        (CLASS, 33, "Cash", 3),
    ];
    let mut st = build(&parts, &[(40, 1, 2)], &[], reversed);
    let ends: Vec<(u8, EndOf)> = sales.iter().map(|&e| (12, e)).chain(shared.iter().map(|&e| (22, e))).collect();
    let mut created = ends.clone();
    if reversed {
        created.reverse();
    }
    for &(_, (n, name, ty, _, composite)) in &created {
        let end = st.create_with_uuid(PROPERTY, id(n)).unwrap();
        st.set(end, named_element::NAME, Value::str(name)).unwrap();
        if ty != 0 {
            st.set(end, typed_element::TYPE, Value::Ref(obj(&st, ty))).unwrap();
        }
        if composite {
            st.set(end, property::AGGREGATION, Value::Enum(AggregationKind::Composite.index())).unwrap();
        }
    }
    for (a, (n, _, _, held, _)) in ends {
        end_of(&mut st, a, n, held);
    }
    st
}

/// [`linked_as`] with Buys a plain association.
fn linked(sales: &[EndOf], shared: &[EndOf], reversed: bool) -> Store {
    linked_as(ASSOCIATION, sales, shared, reversed)
}

/// Makes `[n; 16]` an end of the association `[a; 16]`, sitting where `held` says.
fn end_of(st: &mut Store, a: u8, n: u8, held: Held) {
    st.push(obj(st, a), association::MEMBER_END, Value::Ref(obj(st, n))).unwrap();
    match held {
        Held::Class(c) => {
            let list = if st.class_of(obj(st, c)).unwrap() == INTERFACE { interface::OWNED_ATTRIBUTE } else { class::OWNED_ATTRIBUTE };
            st.push(obj(st, c), list, Value::Ref(obj(st, n))).unwrap();
        }
        Held::Association | Held::Navigable => {
            if !st.list(obj(st, a), association::OWNED_END).unwrap().contains(&Value::Ref(obj(st, n))) {
                st.push(obj(st, a), association::OWNED_END, Value::Ref(obj(st, n))).unwrap();
            }
            if matches!(held, Held::Navigable) {
                st.push(obj(st, a), association::NAVIGABLE_OWNED_END, Value::Ref(obj(st, n))).unwrap();
            }
        }
    }
}

/// The transformation of Sales's merges, which maps the ends, then C4, T5–T13, the property rules,
/// the association T2 and C5: the transformation and each result's navigability.
fn association_steps(st: &Store, evaluation: &mut Evaluation<'_>) -> Result<(Transformed, Vec<Option<bool>>), MatchingError> {
    let result = transform(st, obj(st, 1), evaluation)?;
    exact_copies(st, &result.contributions.matched, evaluation)?;
    let found = fields(st, &result, evaluation)?;
    properties(st, &result, &found, evaluation)?;
    let navigable = navigability(st, &result, evaluation)?;
    valid(st, obj(st, 1), evaluation)?;
    Ok((result, navigable))
}

/// [`association_steps`] checked as a proposed edit on a fresh budget: the transformation, each end
/// result's navigability by key, the finished check and the work spent.
fn association_run(st: &Store) -> (Transformed, BTreeMap<Arc<LocalKey>, bool>, Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    let (result, navigable) = association_steps(st, &mut evaluation).unwrap();
    let keyed = result.contributions.keys.iter().zip(navigable).filter_map(|(key, navigable)| Some((key.clone()?, navigable?))).collect();
    (result, keyed, evaluation.finish().unwrap(), budget.spent())
}

/// The key of the end result made of `sources`, held by the result Buys of `kind`.
fn end_key(kind: ClassId, sources: &[u8]) -> Arc<LocalKey> {
    held(Role::Member, PROPERTY, &result_key(kind, &[12, 22]), sources)
}

/// A finding of `rule` with `status` about Sales's end `[a; 16]` and Shared's `[b; 16]`, named
/// `name`, each held by the class or association `holders` names.
fn ends_found(rule: Rule, status: FindingStatus, (a, b): (u8, u8), name: &str, holders: [&str; 2]) -> Finding {
    found(rule, status, &[a, b], &[&format!("Sales::{}::{name}", holders[0]), &format!("Shared::{}::{name}", holders[1])])
}

/// Association T1: the Buys merge as classifiers and their ends as properties, each Shared end
/// mapped onto Sales's of its name and type whatever their member order, each pair one result held
/// by Buys's, traced to both and rewritten; unnamed ends are mapped by their types. Two unnamed
/// ends of one type pair off both ways, and a renamed or retyped end, or an end missing, no way:
/// the match is unsettled, an unresolved finding about both Buys, whose ends get no results.
#[test]
fn association_t1_maps_binary_ends_by_type_and_role() {
    let unnamed = |ends: &[EndOf]| -> Vec<EndOf> { ends.iter().map(|&(n, _, ty, held, composite)| (n, "", ty, held, composite)).collect() };
    for (sales, shared, name) in [(SALES_ENDS.to_vec(), SHARED_ENDS.to_vec(), "buyer"), (unnamed(&SALES_ENDS), unnamed(&SHARED_ENDS), "")] {
        let (result, _, checked, _) = association_run(&linked(&sales, &shared, false));
        assert_eq!(checked.findings, vec![]);
        assert_eq!(made(&result, &result_key(ASSOCIATION, &[12, 22])), Some(Made::Combined));
        let (buyer, order) = (end_key(ASSOCIATION, &[50, 60]), end_key(ASSOCIATION, &[51, 61]));
        assert_eq!((made(&result, &buyer), made(&result, &order)), (Some(Made::Combined), Some(Made::Combined)));
        let traced: Vec<&Contribution> = result.contributions.provenance.contributions.iter().filter(|c| c.result == buyer).collect();
        let (sales_path, shared_path) = if name.is_empty() {
            (format!("Sales::Buys::{}", id(50)), format!("Shared::Buys::{}", id(60)))
        } else {
            ("Sales::Buys::buyer".into(), "Shared::Buys::buyer".into())
        };
        assert_eq!(traced, [&by(&buyer, 50, 1, 0, &sales_path), &by(&buyer, 60, 2, 40, &shared_path)]);
        assert_eq!(result.rewrites.get(&id(60)), Some(&Target::Result(buyer)));
    }
    let links = found(Rule::AssociationT1, FindingStatus::Unresolved, &[12, 22], &["Sales::Buys", "Shared::Buys"]);
    let selfish = |a: u8, b: u8, ty: u8| [(a, "", ty, Held::Association, false), (b, "", ty, Held::Association, false)];
    let mut renamed = SHARED_ENDS;
    renamed[1].1 = "client";
    let mut retyped = SHARED_ENDS;
    retyped[1].2 = 20;
    let unsettled: [(Vec<EndOf>, Vec<EndOf>); 5] = [
        (selfish(50, 51, 10).to_vec(), selfish(60, 61, 20).to_vec()),
        (SALES_ENDS.to_vec(), renamed.to_vec()),
        (SALES_ENDS.to_vec(), retyped.to_vec()),
        (SALES_ENDS.to_vec(), SHARED_ENDS[..1].to_vec()),
        (SALES_ENDS[..1].to_vec(), SHARED_ENDS.to_vec()),
    ];
    for (sales, shared) in unsettled {
        let (result, _, checked, _) = association_run(&linked(&sales, &shared, false));
        assert_eq!(checked.findings, vec![links.clone(), c5(FindingStatus::Unresolved)], "{sales:?} {shared:?}");
        assert!(!has_result(&result, 50) && !has_result(&result, 60));
    }
    // Both buyers typed by a class that is gone: a type that refers to no element maps nothing,
    // never as an absent one, and the walk reports it.
    let mut st = linked(&SALES_ENDS, &SHARED_ENDS, false);
    for (n, end) in [(37, 50), (38, 60)] {
        let ghost = st.create_with_uuid(CLASS, id(n)).unwrap();
        st.set(obj(&st, end), typed_element::TYPE, Value::Ref(ghost)).unwrap();
        st.apply_delta(&Delta(vec![Op::Destroy { obj: ghost, class: CLASS, uuid: id(n) }])).unwrap();
    }
    let dangling = |n: u8, side: &str| found(Rule::DanglingType, FindingStatus::Violation, &[n], &[&format!("{side}::Buys::buyer")]);
    let expected = vec![links, dangling(50, "Sales"), dangling(60, "Shared"), c5(FindingStatus::Violation)];
    assert_eq!(association_run(&st).2.findings, expected);
}

/// Association C1: the rules take binary associations, whose ends are mapped. Two ternary Buys, a
/// third end payer each, in one member order, take the default rule: exact copies kept as Sales's,
/// with no end results;
/// a renamed payer makes them a C4 violation, as does a binary Buys matching a ternary one. A
/// ternary association class still merges as a class, and its ends, with which of them it owns and
/// which are navigable, are compared as exact copies, its own attributes left to the class rules.
#[test]
fn association_c1_leaves_n_ary_associations_to_the_default_rule() {
    let payer = |n: u8, name: &'static str, ty: u8| (n, name, ty, Held::Association, false);
    let ternary = |name| (vec![SALES_ENDS[0], SALES_ENDS[1], payer(52, "payer", 11)], vec![SHARED_ENDS[1], SHARED_ENDS[0], payer(62, name, 21)]);
    let buys = found(Rule::GeneralC4, FindingStatus::Violation, &[12, 22], &["Sales::Buys", "Shared::Buys"]);
    let (sales, shared) = ternary("payer");
    let (result, navigable, checked, _) = association_run(&linked(&sales, &shared, false));
    assert_eq!((made(&result, &result_key(ASSOCIATION, &[12, 22])), checked.findings), (Some(Made::Kept(id(12))), vec![]));
    assert!(!has_result(&result, 50) && !has_result(&result, 52) && navigable.is_empty());
    let (sales, shared) = ternary("client");
    assert_eq!(association_run(&linked(&sales, &shared, false)).2.findings, vec![buys.clone(), c5(FindingStatus::Violation)]);
    let (_, shared) = ternary("payer");
    assert_eq!(association_run(&linked(&SALES_ENDS, &shared, false)).2.findings, vec![buys.clone(), c5(FindingStatus::Violation)]);
    // An association class: Combined by the class rules, its ends exact copies or C4's.
    for (name, findings) in [("payer", vec![]), ("client", vec![buys.clone(), c5(FindingStatus::Violation)])] {
        let (sales, shared) = ternary(name);
        let (result, _, checked, _) = association_run(&linked_as(ASSOCIATION_CLASS, &sales, &shared, false));
        assert_eq!((made(&result, &result_key(ASSOCIATION_CLASS, &[12, 22])), checked.findings), (Some(Made::Combined), findings));
        assert!(!has_result(&result, 52));
    }
    // Only the ends decide C4 there, in either store order: an attribute only Sales's has is the
    // class rules', even though each end refers back to its association class.
    let (sales, shared) = ternary("payer");
    let hours = |reversed| {
        let mut st = linked_as(ASSOCIATION_CLASS, &sales, &shared, reversed);
        attribute_in(&mut st, 70, "hours", false, (12, class::OWNED_ATTRIBUTE));
        association_run(&st)
    };
    let (result, _, checked, _) = hours(false);
    assert_eq!((made(&result, &result_key(ASSOCIATION_CLASS, &[12, 22])), checked.findings), (Some(Made::Combined), vec![]));
    assert_eq!(hours(true), hours(false));
    // The association's own lists of ends are compared there too, in either store order: a payer
    // navigable on one side only, or owned by Buys on one side and by Lib's Cash on the other (a
    // class no end's type reaches), is C4.
    for held in [Held::Navigable, Held::Class(33)] {
        let (mut sales, shared) = ternary("payer");
        sales[2].3 = held;
        for reversed in [false, true] {
            let findings = association_run(&linked_as(ASSOCIATION_CLASS, &sales, &shared, reversed)).2.findings;
            assert_eq!(findings, vec![buys.clone(), c5(FindingStatus::Violation)], "{held:?} {reversed}");
        }
    }
    // Binary on both sides: the association rules, the ends mapped.
    let (result, _, _, _) = association_run(&linked_as(ASSOCIATION_CLASS, &SALES_ENDS, &SHARED_ENDS, false));
    assert_eq!(made(&result, &end_key(ASSOCIATION_CLASS, &[50, 60])), Some(Made::Combined));
}

/// Association C2: both buyers composite find nothing; Shared's composite and Sales's not is a
/// violation naming both, Sales's first. Sales's composite and Shared's not is no C2 case, but no
/// rule gives the result an aggregation, so the property T2 leaves it unresolved, as it does
/// alongside the violation.
#[test]
fn association_c2_refuses_a_merged_composite_end_on_a_receiving_one_that_is_not() {
    let t2 = ends_found(Rule::PropertyT2, FindingStatus::Unresolved, (50, 60), "buyer", ["Buys", "Buys"]);
    let c2 = ends_found(Rule::AssociationC2, FindingStatus::Violation, (50, 60), "buyer", ["Buys", "Buys"]);
    let cases = [
        ((true, true), vec![]),
        ((false, true), vec![c2, t2.clone(), c5(FindingStatus::Violation)]),
        ((true, false), vec![t2, c5(FindingStatus::Unresolved)]),
    ];
    for ((receiving, merged), findings) in cases {
        let (mut sales, mut shared) = (SALES_ENDS, SHARED_ENDS);
        (sales[0].4, shared[1].4) = (receiving, merged);
        assert_eq!(association_run(&linked(&sales, &shared, false)).2.findings, findings, "{receiving} {merged}");
    }
}

/// Association C3: Sales's order an attribute of its Customer and Shared's owned by its Buys is a
/// violation naming both; both attributes are the class rules', one attribute result of the
/// Customers and no end result, with nothing found. Sales's owned by Buys and Shared's an
/// attribute, which C3 allows, is one end no rule places: unresolved, about both, as are mapped
/// attributes that the class rules do not make one result.
#[test]
fn association_c3_refuses_a_merged_own_end_on_a_receiving_attribute() {
    let attribute = |(n, name, ty, _, composite): EndOf, class| (n, name, ty, Held::Class(class), composite);
    let (sales, shared) = ([SALES_ENDS[0], attribute(SALES_ENDS[1], 11)], [attribute(SHARED_ENDS[0], 21), SHARED_ENDS[1]]);
    let c3 = ends_found(Rule::AssociationC3, FindingStatus::Violation, (51, 61), "order", ["Customer", "Buys"]);
    assert_eq!(association_run(&linked(&sales, &SHARED_ENDS, false)).2.findings, vec![c3, c5(FindingStatus::Violation)]);
    let (result, _, checked, _) = association_run(&linked(&sales, &shared, false));
    assert_eq!(checked.findings, vec![]);
    let customer = result_key(CLASS, &[11, 21]);
    assert_eq!(made(&result, &held(Role::Member, PROPERTY, &customer, &[51, 61])), Some(Made::Combined));
    assert!(made(&result, &end_key(ASSOCIATION, &[51, 61])).is_none());
    let placed = ends_found(Rule::AssociationT1, FindingStatus::Unresolved, (51, 61), "order", ["Buys", "Customer"]);
    assert_eq!(association_run(&linked(&SALES_ENDS, &shared, false)).2.findings, vec![placed, c5(FindingStatus::Unresolved)]);
    // Mapped attributes the class rules do not make one result are one end in no result:
    // unresolved, about both. Here both are of Lib's Cash, outside the merge, then of the Payees,
    // interfaces whose members are not merged (in one member order, so the Payees are copies).
    let (sales, shared) = ([SALES_ENDS[0], attribute(SALES_ENDS[1], 33)], [attribute(SHARED_ENDS[0], 33), SHARED_ENDS[1]]);
    let apart = found(Rule::AssociationT1, FindingStatus::Unresolved, &[51, 61], &["Lib::Cash::order", "Lib::Cash::order"]);
    assert_eq!(association_run(&linked(&sales, &shared, false)).2.findings, vec![apart, c5(FindingStatus::Unresolved)]);
    let (sales, shared) = ([SALES_ENDS[0], attribute(SALES_ENDS[1], 13)], [SHARED_ENDS[1], attribute(SHARED_ENDS[0], 23)]);
    let payees = ends_found(Rule::AssociationT1, FindingStatus::Unresolved, (51, 61), "order", ["Payee", "Payee"]);
    assert_eq!(association_run(&linked(&sales, &shared, false)).2.findings, vec![payees, c5(FindingStatus::Unresolved)]);
}

/// Association T2: a resulting end is navigable when either buyer is among its Buys's navigable
/// owned ends, and not when neither is; the orders, navigable on neither side, are not. Nothing
/// is found.
#[test]
fn association_t2_makes_a_resulting_end_navigable_when_either_is() {
    for (receiving, merged) in [(false, false), (true, false), (false, true), (true, true)] {
        let (mut sales, mut shared) = (SALES_ENDS, SHARED_ENDS);
        let navigable = |yes: bool| if yes { Held::Navigable } else { Held::Association };
        (sales[0].3, shared[1].3) = (navigable(receiving), navigable(merged));
        let (_, navigable, checked, _) = association_run(&linked(&sales, &shared, false));
        let expected = BTreeMap::from([(end_key(ASSOCIATION, &[50, 60]), receiving || merged), (end_key(ASSOCIATION, &[51, 61]), false)]);
        assert_eq!((navigable, checked.findings), (expected, vec![]), "{receiving} {merged}");
    }
}

/// Every association case of the tests above, each with its Buys of `kind`.
fn every_association_case() -> Vec<(ClassId, Vec<EndOf>, Vec<EndOf>)> {
    let mut composite = SHARED_ENDS;
    (composite[1].4, composite[0].3) = (true, Held::Class(21));
    let navigable = [(50, "buyer", 11, Held::Navigable, false), SALES_ENDS[1]];
    let ternary = [SHARED_ENDS[0], SHARED_ENDS[1], (62, "payer", 21, Held::Association, false)];
    let cash = |(n, name, ty, _, composite): EndOf| (n, name, ty, Held::Class(33), composite);
    vec![
        (ASSOCIATION, navigable.to_vec(), composite.to_vec()),
        (ASSOCIATION, vec![SALES_ENDS[0], cash(SALES_ENDS[1])], vec![cash(SHARED_ENDS[0]), SHARED_ENDS[1]]),
        (ASSOCIATION, SALES_ENDS.to_vec(), SHARED_ENDS[..1].to_vec()),
        (ASSOCIATION, SALES_ENDS.to_vec(), ternary.to_vec()),
        (ASSOCIATION_CLASS, SALES_ENDS.to_vec(), ternary.to_vec()),
    ]
}

/// The same results, navigability, findings and work with everything created backwards.
#[test]
fn the_same_association_merge_in_the_reversed_store_order() {
    for (kind, sales, shared) in every_association_case() {
        assert_eq!(association_run(&linked_as(kind, &sales, &shared, true)), association_run(&linked_as(kind, &sales, &shared, false)));
    }
}

/// Sales (1) merging the packages 2… up to `packages` of [`WIDE`] (merges `[40 + p; 16]`), each
/// package `p` holding the association Link (`[20 + p; 16]`) with, when `ends`, the untyped ends a
/// and b (`[60 + 2p; 16]`, `[61 + 2p; 16]`) it owns.
fn chained(packages: u8, ends: bool) -> Store {
    let parts: Vec<Part> = (1..=packages).flat_map(|p| [(PACKAGE, p, WIDE[usize::from(p - 1)], 0), (ASSOCIATION, 20 + p, "Link", p)]).collect();
    let merges: Vec<(u8, u8, u8)> = (2..=packages).map(|p| (40 + p, 1, p)).collect();
    let mut st = build(&parts, &merges, &[], false);
    for p in (1..=packages).filter(|_| ends) {
        for (n, name) in [(60 + 2 * p, "a"), (61 + 2 * p, "b")] {
            let end = st.create_with_uuid(PROPERTY, id(n)).unwrap();
            st.set(end, named_element::NAME, Value::str(name)).unwrap();
            end_of(&mut st, 20 + p, n, Held::Association);
        }
    }
    st
}

/// Mapping ends spends for every end read and every two compared: for `k` Links of two ends each,
/// what the transformation spends beyond the Links without ends is `2k` ends read, `4(k−1)` ends
/// compared in two member orders, `2(k−1)` pairs C2 and C3 read, `2k` contributions to the end
/// results and `6k` for the walk of T4 (each end and its association, each association's two
/// member ends); the association T2 then reads each of the `2k` ends once.
#[test]
fn mapping_ends_costs_one_unit_an_end_compared() {
    for k in [2u64, 3, 4, 6] {
        let packages = u8::try_from(k).unwrap();
        let (with, without) = (chained(packages, true), chained(packages, false));
        assert_eq!(transformed(&with, 1).2 - transformed(&without, 1).2, 2 * k + 4 * (k - 1) + 2 * (k - 1) + 2 * k + 6 * k, "{k} Links");
        let mut budget = Budget::new();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        let result = transform(&with, obj(&with, 1), &mut evaluation).unwrap();
        navigability(&with, &result, &mut evaluation).unwrap();
        drop(evaluation);
        assert_eq!(budget.spent() - transformed(&with, 1).2, 2 * k);
    }
}

/// [`chained`] without ends, each package `p` holding the class Node (`[30 + p; 16]`) too, with the
/// untyped attributes a and b (`[60 + 2p; 16]`, `[61 + 2p; 16]`), its Link's ends when `ends`.
fn noded(packages: u8, ends: bool) -> Store {
    let mut st = chained(packages, false);
    for p in 1..=packages {
        let node = st.create_with_uuid(CLASS, id(30 + p)).unwrap();
        st.set(node, named_element::NAME, Value::str("Node")).unwrap();
        st.push(obj(&st, p), package::PACKAGED_ELEMENT, Value::Ref(node)).unwrap();
        for (n, name) in [(60 + 2 * p, "a"), (61 + 2 * p, "b")] {
            attribute_in(&mut st, n, name, false, (30 + p, class::OWNED_ATTRIBUTE));
            if ends {
                st.push(obj(&st, 20 + p), association::MEMBER_END, Value::Ref(obj(&st, n))).unwrap();
            }
        }
    }
    st
}

/// Ends that are attributes cost as owned ones do, less the end results, plus one unit an end
/// looked up to find whether the class rules make them one: for `k` Links whose ends are the
/// attributes of the Node of their package, what the transformation spends beyond the Nodes alone
/// is `2k` ends read, `4(k−1)` compared, `2(k−1)` pairs C2 and C3 read, `2k` looked up when the
/// Links match (a lone end is one at no cost) and `4k` for the walk of T4 (each Link's two member
/// ends, each end's association). Nothing is found.
#[test]
fn ends_that_are_attributes_cost_one_unit_an_end_looked_up() {
    for k in [1u64, 2, 3, 4, 6] {
        let packages = u8::try_from(k).unwrap();
        let (with, without) = (transformed(&noded(packages, true), 1), transformed(&noded(packages, false), 1));
        let looked_up = if k > 1 { 2 * k } else { 0 };
        assert_eq!(with.2 - without.2, 2 * k + 4 * (k - 1) + 2 * (k - 1) + looked_up + 4 * k, "{k} Links");
        assert_eq!(with.1.findings, vec![]);
    }
}

/// The association rules spend from the request's budget: one unit short of what the
/// transformation, the rules they run among and C5 need fails the evaluation; the exact amount
/// passes.
#[test]
fn a_reached_work_cap_fails_the_association_rules_and_their_evaluation() {
    for (kind, sales, shared) in every_association_case() {
        let st = linked_as(kind, &sales, &shared, false);
        let needed = association_run(&st).3;
        for (left, passes) in [(needed, true), (needed - 1, false)] {
            let mut budget = Budget::new();
            budget.spend(MAX_WORK - left).unwrap();
            let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
            let result = association_steps(&st, &mut evaluation).map(drop);
            let finished = evaluation.finish().map(drop);
            let reached = Failed::Limit(LimitReached { resource: Resource::Work, attempted: MAX_WORK + 1, cap: MAX_WORK });
            assert_eq!((result.is_ok(), finished), if passes { (true, Ok(())) } else { (false, Err(reached)) });
        }
    }
}

/// Every merge rule over the merges of Sales (1), [`check`], as a proposed edit on a fresh budget:
/// the finished check and the work spent.
fn checked_all(st: &Store) -> (Checked, u64) {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
    check(st, obj(st, 1), &mut evaluation).unwrap();
    (evaluation.finish().unwrap(), budget.spent())
}

/// [`ruled`] with Sales's invariant inv on its Order and Shared's rule on its own, of other
/// expressions: a constraint C1 finding, which comes after every rule but C5.
fn invariants(reversed: bool) -> Store {
    let mut st = ruled(reversed);
    constrain(&mut st, 76, 10, "inv", "x > 0", &[10]);
    constrain(&mut st, 75, 20, "rule", "x >= 0", &[20]);
    st
}

/// The merge check runs every rule over the merges in one order, C5 last, once: the transformation
/// with the association rules, then the operation rules, the property rules after the association
/// rules' T1, the constraint rules after them, and C5 following the worst of them. Each fixture
/// gives the same check and the same work in the reversed store order.
#[test]
fn the_merge_check_runs_every_rule_in_one_order_c5_last() {
    use Rule::*;
    let fixtures: [(fn(bool) -> Store, &[Rule]); 5] = [
        (every_operation_rule, &[OperationT1, GeneralC6, OperationC2, OperationT2, OperationC1, OperationT2, OperationT2, GeneralC5]),
        (composite, &[AssociationC2, AssociationT1, PropertyT2, GeneralC5]),
        (|reversed| constrained(true, reversed), &[PropertyC3, GeneralC5]),
        (invariants, &[ConstraintC1, GeneralC5]),
        (attributed, &[]),
    ];
    for (fixture, rules) in fixtures {
        let (forwards, backwards) = (checked_all(&fixture(false)), checked_all(&fixture(true)));
        assert_eq!(forwards, backwards, "{rules:?}: the same in the reversed store order");
        let found: Vec<&str> = forwards.0.findings.iter().map(|f| f.rule).collect();
        assert_eq!(found, rules.iter().map(|r| r.id()).collect::<Vec<_>>());
    }
}

/// The first of [`every_association_case`]: Sales's buyer navigable, Shared's composite and its
/// order owned by the class Customer.
fn composite(reversed: bool) -> Store {
    let mut ends = SHARED_ENDS;
    (ends[1].4, ends[0].3) = (true, Held::Class(21));
    linked_as(ASSOCIATION, &[(50, "buyer", 11, Held::Navigable, false), SALES_ENDS[1]], &ends, reversed)
}

/// A pair two rules find is reported once (owner, 2026-12-02): [`constrained`]'s pos constraints,
/// matching constraints of matching properties with other expressions, which the constraint rules
/// alone find as their C1, are the property C3's finding when the merge check runs them all.
#[test]
fn a_pair_the_property_and_constraint_rules_both_find_is_reported_once() {
    for reversed in [false, true] {
        let st = constrained(true, reversed);
        let pos = ["Sales::Order::pos", "Shared::Order::pos"];
        let alone = vec![found(Rule::ConstraintC1, FindingStatus::Unresolved, &[70, 80], &pos), c5(FindingStatus::Unresolved)];
        assert_eq!(constraint_run(&st).1.findings, alone, "the constraint rules alone find the pair");
        let once = vec![found(Rule::PropertyC3, FindingStatus::Unresolved, &[70, 80], &pos), c5(FindingStatus::Unresolved)];
        assert_eq!(checked_all(&st).0, Checked { outcome: Outcome::NotFullyVerified, findings: once });
    }
}

/// The pair-once step reads property C3's pairs once and spends one unit a constraint conflict,
/// whatever was found before it (AR-627, review): [`invariants`] with a constraint p on Sales's Port
/// and q on Shared's, of one expression (one conflict, inv and rule) or of another (two), and a
/// thousand earlier findings or none. A conflict property C3 found already is not reported again
/// and still spends its unit; one another rule found is reported. The same in the reversed store
/// order.
#[test]
fn the_pair_once_step_spends_one_unit_a_conflict_whatever_was_found_before() {
    let ported = |second: &str, reversed| {
        let mut st = invariants(reversed);
        constrain(&mut st, 77, 14, "p", "a > 0", &[14]);
        constrain(&mut st, 78, 24, "q", second, &[24]);
        st
    };
    let run = |st: &Store, earlier: &[(Rule, [u8; 2])]| {
        let mut budget = Budget::new();
        let mut evaluation = Evaluation::new(Checking::ProposedEdit, HERE, &mut budget);
        for &(rule, [a, b]) in earlier {
            evaluation.find(rule, FindingStatus::Unresolved, Box::new([id(a), id(b)]), Box::new([site("a"), site("b")]));
        }
        let result = transform(st, obj(st, 1), &mut evaluation).unwrap();
        constraints(st, &result, &mut evaluation).unwrap();
        let c1 = evaluation.findings().iter().filter(|f| f.rule == Rule::ConstraintC1.id()).count();
        drop(evaluation);
        (c1, budget.spent())
    };
    let many: Vec<(Rule, [u8; 2])> = (0..1000).map(|i| (Rule::GeneralC6, [(i % 200) as u8, 201])).collect();
    for reversed in [false, true] {
        let (one, two) = (run(&ported("a > 0", reversed), &[]), run(&ported("a >= 0", reversed), &[]));
        assert_eq!((one.0, two.0), (1, 2), "the conflicts found");
        assert_eq!(two.1, one.1 + 1, "one more conflict, one more unit");
        assert_eq!(run(&ported("a >= 0", reversed), &many), two, "earlier findings add no work");
        assert_eq!(run(&ported("a >= 0", reversed), &[(Rule::PropertyC3, [77, 78])]), (1, two.1), "found already, reported once");
        assert_eq!(run(&ported("a >= 0", reversed), &[(Rule::GeneralC6, [77, 78])]), two, "found by another rule, reported");
    }
}

/// The package rules C1 and C2 leave associations out (owner, 2026-12-03): unnamed ones in the
/// receiving and the merged package, two named alike and an association named like an association
/// class refuse nothing, while an unnamed association class is still checked, as a class. The same
/// in the reversed store order.
#[test]
fn an_unnamed_association_refuses_nothing_by_c1_or_c2() {
    let parts: &[Part] = &[
        (PACKAGE, 1, "Sales", 0),
        (PACKAGE, 2, "Shared", 0),
        (ASSOCIATION, 13, "", 1),
        (ASSOCIATION, 23, "", 2),
        (ASSOCIATION, 24, "Buys", 2),
        (ASSOCIATION, 25, "Buys", 2),
        (ASSOCIATION_CLASS, 26, "", 2),
        (ASSOCIATION_CLASS, 27, "Line", 2),
        (ASSOCIATION, 28, "Line", 2),
    ];
    for reversed in [false, true] {
        let (_, checked, _) = run(&build(parts, &[(30, 1, 2)], &[], reversed), 1);
        let unnamed = format!("Shared::{}", id(26));
        let class = vec![found(Rule::PackageC1, FindingStatus::Violation, &[26], &[&unnamed])];
        assert_eq!(checked, Checked { outcome: Outcome::Refused, findings: class });
    }
}
