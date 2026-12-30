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
