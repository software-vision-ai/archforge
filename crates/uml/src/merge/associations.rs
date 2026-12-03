//! The association rules (UML 2.5.1 §12.2.3.7; design, "Association C1–C3, T1–T2"): which ends of
//! matching associations are one end of the result, what those ends agree on and where the result's
//! ends are navigable.
//!
//! Associations match by name and metatype, as every element does, and an AssociationClass is a
//! kind of Class too, so the class rules merge its attributes as well
//! ([`classifiers`](super::classifiers)).
//!
//! - C1: these rules take binary associations only. An association one of whose elements has three
//!   ends or more is n-ary and takes the default rule: copied without a match (T1), and otherwise
//!   kept as the receiving element, exact copies that C4 compares ([`general`](super::general)). An
//!   n-ary association class still merges as a class; its ends, part of its result, are compared as
//!   exact copies, each two of its elements whose member ends, own ends or navigable owned ends are
//!   not a C4 violation about both. The two are held to correspond there, so an end's reference
//!   back to its association class compares none of the attributes the class rules merge.
//! - T1: matching binary associations merge as classifiers, and their ends as properties. Each end
//!   of an element is mapped onto the first element's end of its metaclass, its name and its type
//!   where T4 points it (an absent one the same as an absent one): the one way of pairing the ends
//!   off that keeps all three, in either member order. Ends that pair off no way or both ways, an
//!   element with another number of ends, or a type T4 points nowhere leave the match unsettled: an
//!   unresolved finding about every element, and its ends part of its result, as before. Mapped
//!   ends the associations own are one result held by the association's, for the property rules
//!   to combine ([`properties`](super::properties)); ends classes own are those classes' attributes,
//!   which the class rules match. Mapped attributes the class rules do not make one result, such as
//!   two of a class outside the merge or an interface's, whose members are not merged, are one end
//!   in no result: unresolved, about every end. Mapped ends some associations own and some classes
//!   own, which C3 allows, are one end no rule places: unresolved too.
//! - C2: a receiving end is composite when a merged end mapped onto it is: each that is not, with
//!   each merged one that is, a violation about both, a receiving one first.
//! - C3: a receiving end is owned by its association when a merged end mapped onto it is: the same.
//! - T2: a resulting end is in its association's navigable owned ends when any of its ends is in
//!   its own association's, and otherwise not.
//!
//! An end's aggregation is no field a rule gives the result: matching ends that differ in it, which
//! C2 allows when the receiving one is the composite, leave the result unsettled by the property
//! T2. Each end read, each two ends compared, each pair C2 and C3 read, each mapped attribute
//! looked up and each end of a result T2 reads spends one unit of the evaluation's budget, and
//! reaching its cap fails the evaluation. The answer is the same in whatever order the store holds
//! things: each side's elements and ends come sorted by UUID, and an element's ends are mapped by
//! what they are, not by their order.

use archforge_mof::{ClassId, Obj, Store, Uuid, Value};

use super::classifiers::conforms;
use super::contributions::Contributions;
use super::general::{path, same_lists, violation};
use super::matching::{Found, Matched, MatchingError, name, shown};
use super::operations::result_of;
use super::transformations::{Scope, Target, Transformed};
use super::{Evaluation, Rule};
use crate::findings::FindingStatus;
use crate::{ASSOCIATION, AggregationKind, CLASS, association, property, typed_element};

/// What an end is mapped by: its metaclass, its name and its type where T4 points it, none when
/// absent; none at all when its type points nowhere or refers to no element.
type Key = Option<(ClassId, Option<Box<str>>, Option<Target>)>;

/// One end of an element of an association result: where it was found, whether its association is
/// a receiving one, the end, what it is mapped by and whether its association owns it.
struct End {
    found: Found,
    receiving: bool,
    end: Obj,
    key: Key,
    owned: bool,
}

/// Whether `result`, one of a matching's results, takes the default rule as a whole: an n-ary
/// association (C1), one of its elements with three ends or more, that is no association class,
/// which the class rules merge.
pub(super) fn by_default(store: &Store, result: &Matched) -> bool {
    let nary = |uuid| store.by_uuid(uuid).is_some_and(|a| store.list(a, association::MEMBER_END).is_ok_and(|ends| ends.len() > 2));
    conforms(store, result.metatype, ASSOCIATION)
        && !conforms(store, result.metatype, CLASS)
        && result.receiving.iter().chain(&result.merged).any(|&u| nary(u))
}

/// The end results of `graph`'s binary association results, by T1, each held by its association's
/// result, whose index counts on from the graph's; `found` is where each result's sources were
/// found, by the graph's index. Findings of C2, C3, T1 and an n-ary association class's C4 go into
/// `evaluation` in the results' order.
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

/// The ends of `a`, an element found at `holder`, receiving or not, in its member order, each
/// keyed with its type where `scope` points it, one unit an end.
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
        let found = Found {
            source: store.uuid(end)?,
            package: holder.package,
            path: format!("{}::{}", holder.path, shown(store, end, own.clone())?).into(),
            top: holder.top,
        };
        let owned = store.container(end)?.is_some_and(|(_, list)| list == association::OWNED_END);
        ends.push(End { found, receiving, end, key: ty.map(|ty| (class, own, ty)), owned });
    }
    Ok(ends)
}

/// The ends of every element, `ends`, mapped onto the first element's, as T1 maps them: each slot
/// one end of the first element and the end of each other element mapped onto it, in the elements'
/// order. One unit for each two ends compared, in each member order tried; none when an element
/// pairs off no way, both ways or with another number of ends.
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

/// Whether the ends of `slot`, all classes' attributes, are one result of the class rules. A lone
/// end is, at no cost; more are when each points where `scope` points the first, one unit an end
/// looked up. An end held inside a result's element without a result of its own, such as an
/// interface's attribute, points nowhere, and no rule makes it one with another.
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

/// Finds C2 and C3 in one end of the result, `slot`: each receiving end with each merged end mapped
/// onto it, one unit a pair. Whether C3 refused one.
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

/// Finds C4 among the `elements` of an n-ary association class, each `(receiving, uuid, element)`:
/// each two whose member ends, own ends or navigable owned ends, each list in its order where it
/// has one, are not exact copies, the two association classes held to correspond, so only the ends
/// decide, one unit a pair.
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

/// Records T1 as unresolved about `elements`, each by UUID and display path, in their order.
fn unresolved(store: &Store, elements: impl Iterator<Item = (Uuid, Obj)>, evaluation: &mut Evaluation<'_>) {
    let (subjects, paths): (Vec<Uuid>, Vec<Box<str>>) = elements.map(|(uuid, o)| (uuid, path(store, o).into())).unzip();
    evaluation.find(Rule::AssociationT1, FindingStatus::Unresolved, subjects.into(), paths.into());
}

/// T2 over the results of `transformed`, by the index of their contributions: for each end result,
/// made of ends their associations own, whether it is in the result's navigable owned ends, which
/// it is when any of its ends is in its own association's, one unit an end; none for any other
/// result, which costs nothing.
pub fn navigability(store: &Store, transformed: &Transformed, evaluation: &mut Evaluation<'_>) -> Result<Vec<Option<bool>>, MatchingError> {
    let graph = &transformed.contributions;
    let mut out = Vec::with_capacity(graph.matched.len());
    for result in &graph.matched {
        let mut navigable = None;
        for &uuid in result.receiving.iter().chain(&result.merged) {
            let end = store.by_uuid(uuid).ok_or(MatchingError::Unknown(uuid))?;
            // Only an association's own end, never an association class's attribute, is one.
            let Some((a, _)) = store.container(end)?.filter(|&(_, list)| list == association::OWNED_END) else { continue };
            evaluation.spend(1)?;
            let listed = store.list(a, association::NAVIGABLE_OWNED_END)?.contains(&Value::Ref(end));
            navigable = Some(navigable.unwrap_or(false) || listed);
        }
        out.push(navigable);
    }
    Ok(out)
}
