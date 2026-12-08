//! The constraint rules (UML 2.5.1 §12.2.3.10; design, "Constraint C1, T1"): the constraints a
//! merge brings together, and those each result keeps.
//!
//! A constraint of an element is one naming it among its constrained elements, as the property
//! rules read it ([`properties`](super::properties)). A constraint is never evaluated: an
//! OpaqueExpression's text is neither executed nor parsed as a rule, so whether two constraints
//! contradict each other is never known from what they say.
//!
//! - C1: the constraints brought together do not contradict one another. Two are known not to only
//!   when their specifications are exact copies, the same stored expression, compared as text; any
//!   other two are unresolved, never a violation and never a pass, one finding a pair, in the order
//!   of their UUIDs, however many results bring it together. Brought together are the constraints
//!   of different elements of one result of two or more (one element's own constraints were
//!   together before the merge), and matching constraints themselves, one result: two of those
//!   that differ in anything but their visibility (the general T5), constrained elements compared
//!   where T4 points them, are unresolved too. Matching properties' constraints are the property
//!   C3's: a pair it found already, as it does when it runs first, is not reported again; its pairs
//!   are read once, and each conflict looked up among them spends one unit.
//! - T1: the constraints of the merged elements join the receiving elements': a result of two or
//!   more elements has every constraint of any of them, each once where T4 points it, as the
//!   property T6 gives a property and an operation's parameter. One held inside a result's element
//!   without a result of its own, such as an operation's precondition, leaves them unresolved: a
//!   T1 finding about the result's elements, and no list. An operation's preconditions,
//!   postconditions and body condition are its own characteristics, which the operation T2 reads:
//!   this rule does not say which of them a constraint becomes.
//!
//! Only results with two or more elements are read, the receiving package itself, the results'
//! context, none of them. Each element referring to an element read, each pair of constraints
//! compared, each conflict looked up among the property C3's pairs, each characteristic and each
//! step up from a constraint to its holders spends one unit of the evaluation's budget, and
//! reaching its cap fails the evaluation. The answer is the same in whatever order the store holds
//! things: C1's findings are sorted once every pair is compared.

use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{Store, Uuid};

use super::classifiers::conforms;
use super::fields::{Unions, applied};
use super::general::path;
use super::matching::MatchingError;
use super::operations::parameter;
use super::properties::{agree, constraints as constraining, differs};
use super::transformations::{Made, Scope, Target, Transformed};
use super::{Evaluation, Rule};
use crate::findings::{FindingStatus, Site};
use crate::{CONSTRAINT, PROPERTY, named_element};

/// The constraints T1 gives each result of `transformed`, by the index of its contributions: for a
/// result of two or more elements, other than a property or a parameter, whose are the property
/// T6's, each once where T4 points it; none for any other result, and when unresolved. Findings of
/// `merge.constraint.T1` go into `evaluation` in the results' order, C1's after them, before C5,
/// which reads them.
pub fn constraints(
    store: &Store,
    transformed: &Transformed,
    evaluation: &mut Evaluation<'_>,
) -> Result<Vec<Option<BTreeSet<Target>>>, MatchingError> {
    let graph = &transformed.contributions;
    let (scope, mut placed, mut conflicts) = (Scope::of(graph), BTreeMap::new(), BTreeMap::new());
    let mut out = Vec::with_capacity(graph.matched.len());
    for (result, made) in graph.matched.iter().zip(&transformed.made) {
        if !matches!(made, Some(Made::Kept(_) | Made::Combined)) || conforms(store, result.metatype, PROPERTY) {
            out.push(None);
            continue;
        }
        let sources = result.receiving.iter().chain(&result.merged);
        let elements =
            sources.map(|&uuid| store.by_uuid(uuid).map(|o| (uuid, o)).ok_or(MatchingError::Unknown(uuid))).collect::<Result<Vec<_>, _>>()?;
        let constrained = elements.iter().map(|&(_, o)| constraining(store, o, evaluation)).collect::<Result<Vec<_>, _>>()?;
        let matching = conforms(store, result.metatype, CONSTRAINT);
        let mut differing = Vec::new();
        for (at, (&(_, x), of_x)) in elements.iter().zip(&constrained).enumerate() {
            for (&(_, y), of_y) in elements.iter().zip(&constrained).skip(at.saturating_add(1)) {
                for (&a, &b) in of_x.iter().flat_map(|a| of_y.iter().map(move |b| (a, b))) {
                    evaluation.spend(1)?;
                    if !agree(store, a, b, evaluation)? {
                        differing.push((a, b));
                    }
                }
                let settled = (&transformed.rewrites, &Unions::new());
                if matching && differs(store, result.metatype, &[named_element::VISIBILITY], &[x, y], settled, evaluation)? {
                    differing.push((x, y));
                }
            }
        }
        for (a, b) in differing {
            let mut pair = [(store.uuid(a)?, a), (store.uuid(b)?, b)];
            pair.sort_unstable();
            conflicts.insert(pair.map(|(uuid, _)| uuid), pair.map(|(_, c)| c));
        }
        out.push(if parameter(store, &graph.matched, result) {
            None
        } else {
            applied(store, Rule::ConstraintT1, &elements, &constrained, &scope, &mut placed, evaluation)?
        });
    }
    // A pair the property C3 found already, matching constraints of matching properties, is
    // reported once, as its finding (owner, 2026-12-02): its pairs are read once, and each
    // conflict looked up among them spends one unit.
    let found_by_c3: BTreeSet<[Uuid; 2]> =
        evaluation.findings().iter().filter(|f| f.rule == Rule::PropertyC3.id()).filter_map(|f| <[Uuid; 2]>::try_from(&*f.subjects).ok()).collect();
    for (subjects, pair) in conflicts {
        evaluation.spend(1)?;
        if found_by_c3.contains(&subjects) {
            continue;
        }
        let paths: [Site; 2] = pair.map(|c| path(store, c).into());
        evaluation.find(Rule::ConstraintC1, FindingStatus::Unresolved, Box::new(subjects), Box::new(paths));
    }
    Ok(out)
}
