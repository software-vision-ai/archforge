use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{Obj, Store, Uuid, Value};

use super::general::path;
use super::matching::MatchingError;
use super::transformations::Transformed;
use super::{Evaluation, Rule};
use crate::element_import;
use crate::findings::FindingStatus;

pub fn references(store: &Store, transformed: &Transformed, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let Some(root) = transformed.contributions.matched.first() else { return Ok(()) };
    let Some(&receiving) = root.receiving.first() else { return Ok(()) };
    let mut sides = Sides { store, receiving, merged: root.merged.iter().copied().collect(), found: BTreeMap::new() };
    let universe = store.universe();
    let mut found = BTreeSet::new();
    let mut work = vec![store.by_uuid(receiving).ok_or(MatchingError::Unknown(receiving))?];
    while let Some(at) = work.pop() {
        evaluation.spend(1)?;
        let own = store.uuid(at)?;
        let stored = universe.info(store.class_of(at)?).into_iter().flat_map(|info| &info.stored);
        for (prop, p) in stored.filter_map(|&prop| universe.prop(prop).map(|p| (prop, p))) {
            if prop == element_import::IMPORTED_ELEMENT {
                continue;
            }
            let values = if p.is_many() { store.list(at, prop)? } else { vec![store.get(at, prop)?] };
            for target in values.iter().filter_map(Value::as_ref).filter(|&t| store.is_alive(t)) {
                if p.is_composite {
                    if !sides.merged.contains(&store.uuid(target)?) {
                        work.push(target);
                    }
                    continue;
                }
                evaluation.spend(1)?;
                if own != receiving && sides.merged_element(target, evaluation)? {
                    found.insert((own, store.uuid(target)?, at, target));
                }
            }
        }
    }
    for (a, b, at, target) in found {
        evaluation.find(Rule::GeneralC7, FindingStatus::Violation, Box::new([a, b]), Box::new([path(store, at).into(), path(store, target).into()]));
    }
    Ok(())
}

struct Sides<'s> {
    store: &'s Store,
    receiving: Uuid,
    merged: BTreeSet<Uuid>,
    found: BTreeMap<Obj, bool>,
}

impl Sides<'_> {
    fn merged_element(&mut self, target: Obj, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
        if let Some(&merged) = self.found.get(&target) {
            return Ok(merged);
        }
        let mut at = target;
        let merged = loop {
            let uuid = self.store.uuid(at)?;
            if uuid == self.receiving || self.merged.contains(&uuid) {
                break at != target && self.merged.contains(&uuid);
            }
            let Some((holder, _)) = self.store.container(at)? else { break false };
            evaluation.spend(1)?;
            at = holder;
        };
        self.found.insert(target, merged);
        Ok(merged)
    }
}
