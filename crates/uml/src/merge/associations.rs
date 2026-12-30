use archforge_mof::{ClassId, Obj, Store, Uuid, Value};

use super::classifiers::conforms;
use super::contributions::Contributions;
use super::general::{path, same_lists, violation};
use super::matching::{Found, Matched, MatchingError, name, shown};
use super::operations::result_of;
use super::transformations::{Scope, Target, Transformed};
use super::{Evaluation, Rule};
use crate::findings::{FindingStatus, Site};
use crate::{ASSOCIATION, AggregationKind, CLASS, association, property, typed_element};

type Key = Option<(ClassId, Option<Box<str>>, Option<Target>)>;

struct End {
    found: Found,
    receiving: bool,
    end: Obj,
    key: Key,
    owned: bool,
}

pub(super) fn by_default(store: &Store, result: &Matched) -> bool {
    let nary = |uuid| store.by_uuid(uuid).is_some_and(|a| store.list(a, association::MEMBER_END).is_ok_and(|ends| ends.len() > 2));
    conforms(store, result.metatype, ASSOCIATION)
        && !conforms(store, result.metatype, CLASS)
        && result.receiving.iter().chain(&result.merged).any(|&u| nary(u))
}

pub(super) fn matched(
    store: &Store,
    graph: &Contributions,
    found: &[Vec<Found>],
    evaluation: &mut Evaluation<'_>,
) -> Result<Vec<(Matched, Vec<Found>)>, MatchingError> {
    let (scope, mut out) = (Scope::of(graph), Vec::new());
    for (at, (result, sources)) in graph.matched.iter().zip(found).enumerate() {
        if !conforms(store, result.metatype, ASSOCIATION) {
            continue;
        }
        let (mut elements, mut ends) = (Vec::with_capacity(sources.len()), Vec::with_capacity(sources.len()));
        for holder in sources {
            let a = store.by_uuid(holder.source).ok_or(MatchingError::Unknown(holder.source))?;
            let receiving = result.receiving.binary_search(&holder.source).is_ok();
            elements.push((receiving, holder.source, a));
            ends.push(ends_of(store, (holder, receiving, a), &scope, evaluation)?);
        }
        if ends.iter().any(|own| own.len() > 2) {
            if conforms(store, result.metatype, CLASS) {
                copies(store, &elements, evaluation)?;
            }
            continue;
        }
        let Some(slots) = map(ends, evaluation)? else {
            unresolved(store, elements.iter().map(|&(_, uuid, a)| (uuid, a)), evaluation);
            continue;
        };
        for slot in slots {
            let refused = agree(store, &slot, evaluation)?;
            let (metatype, own) = match slot.first() {
                Some(first) => (store.class_of(first.end)?, name(store, first.end)?),
                None => continue,
            };
            if slot.iter().all(|e| e.owned) {
                let side = |receiving: bool| slot.iter().filter(|e| e.receiving == receiving).map(|e| e.found.clone()).collect();
                out.push(result_of(Some(at), metatype, own, [side(true), side(false)]));
            } else if !refused && (slot.iter().any(|e| e.owned) || !one(store, &slot, &scope, evaluation)?) {
                unresolved(store, slot.iter().map(|e| (e.found.source, e.end)), evaluation);
            }
        }
    }
    Ok(out)
}

fn ends_of(
    store: &Store,
    (holder, receiving, a): (&Found, bool, Obj),
    scope: &Scope,
    evaluation: &mut Evaluation<'_>,
) -> Result<Vec<End>, MatchingError> {
    let mut ends = Vec::new();
    for end in store.list(a, association::MEMBER_END)?.iter().filter_map(Value::as_ref) {
        evaluation.spend(1)?;
        let ty = match store.get(end, typed_element::TYPE)?.as_ref() {
            None => Some(None),
            Some(ty) if store.is_alive(ty) => scope.target(store, ty, evaluation)?.map(Some),
            Some(_) => None,
        };
        let (own, class) = (name(store, end)?, store.class_of(end)?);
        let found =
            Found { source: store.uuid(end)?, package: holder.package, path: holder.path.child(&shown(store, end, own.clone())?), top: holder.top };
        let owned = store.container(end)?.is_some_and(|(_, list)| list == association::OWNED_END);
        ends.push(End { found, receiving, end, key: ty.map(|ty| (class, own, ty)), owned });
    }
    Ok(ends)
}

fn map(ends: Vec<Vec<End>>, evaluation: &mut Evaluation<'_>) -> Result<Option<Vec<Vec<End>>>, MatchingError> {
    let mut elements = ends.into_iter();
    let Some(first) = elements.next() else { return Ok(Some(Vec::new())) };
    let keys: Vec<Key> = first.iter().map(|e| e.key.clone()).collect();
    let mut slots: Vec<Vec<End>> = first.into_iter().map(|e| vec![e]).collect();
    for other in elements {
        let orders: &[[usize; 2]] = if other.len() == 2 { &[[0, 1], [1, 0]] } else { &[[0, 1]] };
        let mut fits = Vec::new();
        for order in orders {
            let mut fit = other.len() == keys.len();
            for (key, end) in keys.iter().zip(order.iter().map(|&i| other.get(i))) {
                evaluation.spend(1)?;
                fit &= key.is_some() && end.is_some_and(|end| end.key == *key);
            }
            if fit {
                fits.push(order);
            }
        }
        let [order] = fits.as_slice() else { return Ok(None) };
        let mut other: Vec<Option<End>> = other.into_iter().map(Some).collect();
        for (slot, &i) in slots.iter_mut().zip(order.iter()) {
            slot.extend(other.get_mut(i).and_then(Option::take));
        }
    }
    Ok(Some(slots))
}

fn one(store: &Store, slot: &[End], scope: &Scope, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
    if slot.len() < 2 {
        return Ok(true);
    }
    let mut first = None;
    for e in slot {
        evaluation.spend(1)?;
        let Some(target) = scope.target(store, e.end, evaluation)? else { return Ok(false) };
        match &first {
            None => first = Some(target),
            Some(seen) if *seen != target => return Ok(false),
            Some(_) => {}
        }
    }
    Ok(true)
}

fn agree(store: &Store, slot: &[End], evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
    let composite = |e: &End| store.get(e.end, property::AGGREGATION).map(|v| v == Value::Enum(AggregationKind::Composite.index()));
    let mut refused = false;
    for r in slot.iter().filter(|e| e.receiving) {
        for m in slot.iter().filter(|e| !e.receiving) {
            evaluation.spend(1)?;
            let pair = ((true, r.found.source, r.end), (false, m.found.source, m.end));
            if composite(m)? && !composite(r)? {
                violation(store, Rule::AssociationC2, pair.0, pair.1, evaluation);
            }
            if m.owned && !r.owned {
                violation(store, Rule::AssociationC3, pair.0, pair.1, evaluation);
                refused = true;
            }
        }
    }
    Ok(refused)
}

fn copies(store: &Store, elements: &[(bool, Uuid, Obj)], evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let lists = [(true, association::MEMBER_END), (true, association::OWNED_END), (false, association::NAVIGABLE_OWNED_END)];
    for (at, &first) in elements.iter().enumerate() {
        for &second in elements.iter().skip(at.saturating_add(1)) {
            evaluation.spend(1)?;
            let read = |(ordered, list)| Ok::<_, MatchingError>((ordered, store.list(first.2, list)?, store.list(second.2, list)?));
            if !same_lists(store, Some((first.2, second.2)), lists.into_iter().map(read).collect::<Result<_, _>>()?, evaluation)? {
                violation(store, Rule::GeneralC4, first, second, evaluation);
            }
        }
    }
    Ok(())
}

fn unresolved(store: &Store, elements: impl Iterator<Item = (Uuid, Obj)>, evaluation: &mut Evaluation<'_>) {
    let (subjects, paths): (Vec<Uuid>, Vec<Site>) = elements.map(|(uuid, o)| (uuid, path(store, o).into())).unzip();
    evaluation.find(Rule::AssociationT1, FindingStatus::Unresolved, subjects.into(), paths.into());
}

pub fn navigability(store: &Store, transformed: &Transformed, evaluation: &mut Evaluation<'_>) -> Result<Vec<Option<bool>>, MatchingError> {
    let graph = &transformed.contributions;
    let mut out = Vec::with_capacity(graph.matched.len());
    for result in &graph.matched {
        let mut navigable = None;
        for &uuid in result.receiving.iter().chain(&result.merged) {
            let end = store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))?;
            let Some((a, _)) = store.container(end)?.filter(|&(_, list)| list == association::OWNED_END) else { continue };
            evaluation.spend(1)?;
            let listed = store.list(a, association::NAVIGABLE_OWNED_END)?.contains(&Value::Ref(end));
            navigable = Some(navigable.unwrap_or(false) || listed);
        }
        out.push(navigable);
    }
    Ok(out)
}
