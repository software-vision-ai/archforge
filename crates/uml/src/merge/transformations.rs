use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid, Value};

use super::contributions::{Contributions, contributions};
use super::general::combined;
use super::matching::{MatchingError, name, shown};
use super::{Evaluation, Rule};
use crate::effective::{LocalKey, Path};
use crate::findings::FindingStatus;
use crate::{namespace, typed_element};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    Copied(Uuid),
    Kept(Uuid),
    Combined,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    Result(Arc<LocalKey>),
    Authored(Uuid),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transformed {
    pub contributions: Contributions,
    pub made: Vec<Option<Made>>,
    pub rewrites: BTreeMap<Uuid, Target>,
}

pub fn transform(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<Transformed, MatchingError> {
    let graph = contributions(store, receiving, evaluation)?;
    let mut made = Vec::with_capacity(graph.matched.len());
    for (result, key) in graph.matched.iter().zip(&graph.keys) {
        if key.is_none() {
            made.push(None);
            continue;
        }
        let elements: Vec<Uuid> = result.receiving.iter().chain(&result.merged).copied().collect();
        made.push(match elements.as_slice() {
            [only] => Some(Made::Copied(*only)),
            [first, ..] if !combined(store, &graph.matched, result) => Some(Made::Kept(*first)),
            _ => Some(Made::Combined),
        });
    }
    let mut rewrite = Rewrite { store, scope: Scope::of(&graph), found: BTreeMap::new(), dangling: BTreeMap::new() };
    let (mut seen, mut work) = (BTreeSet::new(), Vec::new());
    for &uuid in rewrite.scope.sources.keys() {
        work.push(store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))?);
    }
    while let Some(at) = work.pop() {
        if seen.insert(at) {
            rewrite.walk(at, &mut work, evaluation)?;
        }
    }
    for (uuid, element) in rewrite.dangling {
        let path = held_path(store, element, evaluation)?.into();
        evaluation.find(Rule::DanglingType, FindingStatus::Violation, Box::new([uuid]), Box::new([path]));
    }
    let rewrites = rewrite.found.into_iter().filter_map(|(uuid, target)| target.map(|target| (uuid, target))).collect();
    Ok(Transformed { contributions: graph, made, rewrites })
}

pub(super) struct Scope {
    sources: BTreeMap<Uuid, Arc<LocalKey>>,
    context: BTreeSet<Uuid>,
    receiving: Option<Uuid>,
}

impl Scope {
    pub(super) fn of(graph: &Contributions) -> Scope {
        let mut sources = BTreeMap::new();
        for (result, key) in graph.matched.iter().zip(&graph.keys) {
            let Some(key) = key else { continue };
            sources.extend(result.receiving.iter().chain(&result.merged).map(|&uuid| (uuid, Arc::clone(key))));
        }
        let root = graph.matched.first();
        let context = root.map(|root| root.receiving.iter().chain(&root.merged).copied().collect()).unwrap_or_default();
        Scope { sources, context, receiving: root.and_then(|root| root.receiving.first().copied()) }
    }

    pub(super) fn target(&self, store: &Store, target: Obj, evaluation: &mut Evaluation<'_>) -> Result<Option<Target>, MatchingError> {
        let uuid = store.uuid(target)?;
        if let Some(key) = self.sources.get(&uuid) {
            return Ok(Some(Target::Result(Arc::clone(key))));
        }
        if self.context.contains(&uuid) {
            return Ok(self.receiving.map(Target::Authored));
        }
        let mut at = target;
        while let Some((holder, by)) = store.container(at)? {
            evaluation.spend(1)?;
            let held = store.uuid(holder)?;
            if at == target && by == namespace::OWNED_RULE && Some(held) == self.receiving {
                return Ok(Some(Target::Authored(uuid)));
            }
            if self.sources.contains_key(&held) || self.context.contains(&held) {
                return Ok(None);
            }
            at = holder;
        }
        Ok(Some(Target::Authored(uuid)))
    }
}

struct Rewrite<'s> {
    store: &'s Store,
    scope: Scope,
    found: BTreeMap<Uuid, Option<Target>>,
    dangling: BTreeMap<Uuid, Obj>,
}

impl Rewrite<'_> {
    fn walk(&mut self, at: Obj, work: &mut Vec<Obj>, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
        evaluation.spend(1)?;
        let (store, universe) = (self.store, self.store.universe());
        let stored = universe.info(store.class_of(at)?).into_iter().flat_map(|info| &info.stored);
        for (prop, p) in stored.filter_map(|&prop| universe.prop(prop).map(|p| (prop, p))) {
            if p.opposite.and_then(|o| universe.prop(o)).is_some_and(|o| o.is_composite) {
                continue;
            }
            let values = if p.is_many() { store.list(at, prop)? } else { vec![store.get(at, prop)?] };
            for target in values.iter().filter_map(Value::as_ref) {
                if p.is_composite {
                    work.push(target);
                    continue;
                }
                evaluation.spend(1)?;
                if prop == typed_element::TYPE && !store.is_alive(target) {
                    self.dangling.insert(store.uuid(at)?, at);
                } else {
                    self.look_up(target, evaluation)?;
                }
            }
        }
        Ok(())
    }

    fn look_up(&mut self, target: Obj, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
        let uuid = self.store.uuid(target)?;
        if !self.found.contains_key(&uuid) {
            let rewrite = self.scope.target(self.store, target, evaluation)?;
            self.found.insert(uuid, rewrite);
        }
        Ok(())
    }
}

fn held_path(store: &Store, element: Obj, evaluation: &mut Evaluation<'_>) -> Result<Path, MatchingError> {
    let (mut names, mut at) = (vec![shown(store, element, name(store, element)?)?], element);
    while let Some((holder, _)) = store.container(at)? {
        evaluation.spend(1)?;
        names.push(shown(store, holder, name(store, holder)?)?);
        at = holder;
    }
    Ok(names.into_iter().rev().collect())
}
