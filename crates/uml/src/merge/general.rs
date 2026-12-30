use std::collections::BTreeSet;

use archforge_mof::{ClassId, Obj, Property, Store, TypeRef, Uuid, Value};

use super::associations::by_default;
use super::classifiers::conforms;
use super::matching::{Matched, MatchingError, merges};
use super::operations::parameter;
use super::{Evaluation, Rule};
use crate::applications::name_or_id;
use crate::defaults::path_of;
use crate::effective::Path;
use crate::findings::{FindingStatus, Site};
use crate::{ASSOCIATION, CLASS, CONSTRAINT, DATA_TYPE, ENUMERATION, ENUMERATION_LITERAL, OPERATION, PACKAGE, PROPERTY};

const SPECIALISED: [ClassId; 9] = [PACKAGE, CLASS, DATA_TYPE, PROPERTY, ASSOCIATION, OPERATION, CONSTRAINT, ENUMERATION, ENUMERATION_LITERAL];

pub fn exact_copies(store: &Store, matched: &[Matched], evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let general = matched.iter().filter(|result| !combined(store, matched, result));
    for result in general {
        let sides = result.receiving.iter().map(|&uuid| (true, uuid)).chain(result.merged.iter().map(|&uuid| (false, uuid)));
        let elements = sides
            .map(|(receiving, uuid)| store.by_uuid(uuid).map(|o| (receiving, uuid, o)).ok_or(MatchingError::Unknown(uuid)))
            .collect::<Result<Vec<_>, _>>()?;
        for (at, &first) in elements.iter().enumerate() {
            for &second in &elements[at + 1..] {
                if !exact_copy(store, first.2, second.2, evaluation)? {
                    violation(store, Rule::GeneralC4, first, second, evaluation);
                }
            }
        }
    }
    Ok(())
}

pub(super) fn specialised(store: &Store, metatype: ClassId) -> bool {
    SPECIALISED.iter().any(|&family| store.universe().conforms(metatype, TypeRef::Class(family)))
}

pub(super) fn combined(store: &Store, matched: &[Matched], result: &Matched) -> bool {
    (specialised(store, result.metatype) && !by_default(store, result)) || parameter(store, matched, result)
}

pub(super) fn violation(store: &Store, rule: Rule, first: (bool, Uuid, Obj), second: (bool, Uuid, Obj), evaluation: &mut Evaluation<'_>) {
    let mut named = [(first.1, path(store, first.2)), (second.1, path(store, second.2))];
    if first.0 == second.0 && named[1].1 < named[0].1 {
        named.swap(0, 1);
    }
    let [(a, path_a), (b, path_b)] = named;
    evaluation.find(rule, FindingStatus::Violation, Box::new([a, b]), Box::new([path_a.into(), path_b.into()]));
}

pub(super) fn path(store: &Store, element: Obj) -> Path {
    let package = |at: Obj| store.class_of(at).is_ok_and(|class| conforms(store, class, PACKAGE));
    let (mut inner, mut at) = (Vec::new(), element);
    while let Some((holder, _)) = store.container(at).ok().flatten().filter(|_| !package(at)) {
        inner.push(name_or_id(store, at));
        at = holder;
    }
    path_of(store, at).parts().iter().cloned().chain(inner.into_iter().rev().map(Into::into)).collect()
}

pub fn exact_copy(store: &Store, a: Obj, b: Obj, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
    Copies { store, assumed: BTreeSet::new(), taken: Vec::new() }.same(a, b, 0, evaluation)
}

pub(super) fn same_values(
    store: &Store,
    ordered: bool,
    xs: Vec<Value>,
    ys: Vec<Value>,
    evaluation: &mut Evaluation<'_>,
) -> Result<bool, MatchingError> {
    same_lists(store, None, vec![(ordered, xs, ys)], evaluation)
}

pub(super) fn same_lists(
    store: &Store,
    owners: Option<(Obj, Obj)>,
    lists: Vec<(bool, Vec<Value>, Vec<Value>)>,
    evaluation: &mut Evaluation<'_>,
) -> Result<bool, MatchingError> {
    let mut copies = Copies { store, assumed: owners.into_iter().collect(), taken: Vec::new() };
    for (ordered, xs, ys) in lists {
        if xs.len() != ys.len() {
            return Ok(false);
        }
        if !ordered {
            if !copies.pairs(xs, ys, 0, evaluation)? {
                return Ok(false);
            }
            continue;
        }
        for (x, y) in xs.into_iter().zip(ys) {
            if !copies.pairs(vec![x], vec![y], 0, evaluation)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

struct Copies<'s> {
    store: &'s Store,
    assumed: BTreeSet<(Obj, Obj)>,
    taken: Vec<(Obj, Obj)>,
}

impl Copies<'_> {
    fn same(&mut self, a: Obj, b: Obj, depth: u64, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
        evaluation.enter(depth)?;
        let (start, mut work) = (self.taken.len(), vec![(a, b)]);
        while let Some((a, b)) = work.pop() {
            if a == b || !self.assumed.insert((a, b)) {
                continue;
            }
            self.taken.push((a, b));
            evaluation.spend(1)?;
            if !self.step(a, b, depth, &mut work, evaluation)? {
                for pair in self.taken.drain(start..) {
                    self.assumed.remove(&pair);
                }
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn step(&mut self, a: Obj, b: Obj, depth: u64, work: &mut Vec<(Obj, Obj)>, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
        let (store, class) = (self.store, self.store.class_of(a)?);
        if class != store.class_of(b)? {
            return Ok(false);
        }
        let universe = store.universe();
        let owner = |p: &Property| p.opposite.and_then(|o| universe.prop(o)).is_some_and(|o| o.is_composite);
        let props = universe.info(class).into_iter().flat_map(|info| &info.stored);
        for (prop, p) in props.filter_map(|&prop| universe.prop(prop).filter(|p| !owner(p)).map(|p| (prop, p))) {
            let read = |o| if p.is_many() { store.list(o, prop) } else { store.get(o, prop).map(|v| vec![v]) };
            let (xs, ys) = (read(a)?, read(b)?);
            if xs.len() != ys.len() {
                return Ok(false);
            }
            if p.is_many() && !p.is_ordered {
                if !self.pairs(xs, ys, depth, evaluation)? {
                    return Ok(false);
                }
                continue;
            }
            for (x, y) in xs.iter().zip(&ys) {
                match (x, y) {
                    (Value::Ref(x), Value::Ref(y)) => work.push((*x, *y)),
                    _ if x != y => return Ok(false),
                    _ => {}
                }
            }
        }
        Ok(true)
    }

    fn pairs(&mut self, xs: Vec<Value>, mut ys: Vec<Value>, depth: u64, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
        for x in xs {
            let mut paired = None;
            for (at, y) in ys.iter().enumerate() {
                evaluation.spend(1)?;
                let equal = match (&x, y) {
                    (Value::Ref(x), Value::Ref(y)) => self.same(*x, *y, depth.saturating_add(1), evaluation)?,
                    _ => x == *y,
                };
                if equal {
                    paired = Some(at);
                    break;
                }
            }
            let Some(at) = paired else { return Ok(false) };
            ys.swap_remove(at);
        }
        Ok(true)
    }
}

pub fn valid(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let others = evaluation.findings().iter().filter(|f| f.rule != Rule::GeneralC5.id());
    let Some(worst) = others.map(|f| f.status).filter(|s| *s != FindingStatus::Diagnostic).min() else { return Ok(()) };
    let mut found = merges(store, receiving, evaluation)?;
    if found.is_empty() {
        return Ok(());
    }
    found.sort_unstable_by_key(|(merge, _, _)| *merge);
    let from = path_of(store, receiving);
    let paths = found.iter().map(|(_, _, merged)| Site::Between([from.clone(), path_of(store, *merged)])).collect();
    evaluation.find(Rule::GeneralC5, worst, found.iter().map(|(merge, _, _)| *merge).collect(), paths);
    Ok(())
}
