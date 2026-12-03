//! The general merge rules C4 and C5 (UML 2.5.1 §12.2.3.3; design, "UML audit corrections", C4
//! boundary and merge result precision).
//!
//! C4: the elements of one result that match by name and metatype are exact copies of each other,
//! receiving and merged alike, so two merged elements with no receiving one are compared too,
//! unless their metatype is a kind of one with merge rules of its own (Package, Class, DataType,
//! Property, Association, Operation, Constraint, Enumeration, EnumerationLiteral), which those rules
//! settle, or they are an operation's parameters, which the operation rules merge. An n-ary
//! association is the default rule's (§12.2.3.7 C1), so C4 compares it. Elements of one name and different metatypes do not match, so C4 never refuses them.
//!
//! Two elements are exact copies when they have one metatype, equal stored values and owned
//! structure in corresponding places, and references to the same element or to elements that are
//! exact copies in turn. An expression's text is compared as text: the same stored body, never a
//! judgement of what it means. The comparison keeps the pairs it is comparing, so a pair met again
//! (a cyclic structure) holds unless something else differs, and it walks a worklist, not the call
//! stack. An unordered list pairs its values off in any order. Each pair compared and each pairing
//! tried spends one unit of the evaluation's budget, and each unordered list it descends into one
//! nesting level: a comparison that reaches a cap fails the evaluation, never passes.
//!
//! C5: a merge is valid only when every rule it needs holds. It is read off the other rules'
//! findings, so it is checked after them.

use std::collections::BTreeSet;

use archforge_mof::{ClassId, Obj, Property, Store, TypeRef, Uuid, Value};

use super::associations::by_default;
use super::classifiers::conforms;
use super::matching::{Matched, MatchingError, merges};
use super::operations::parameter;
use super::{Evaluation, Rule};
use crate::applications::name_or_id;
use crate::defaults::path_of;
use crate::findings::FindingStatus;
use crate::{ASSOCIATION, CLASS, CONSTRAINT, DATA_TYPE, ENUMERATION, ENUMERATION_LITERAL, OPERATION, PACKAGE, PROPERTY};

/// The metatypes whose matches C4 leaves to merge rules of their own, with every kind of them.
const SPECIALISED: [ClassId; 9] = [PACKAGE, CLASS, DATA_TYPE, PROPERTY, ASSOCIATION, OPERATION, CONSTRAINT, ENUMERATION, ENUMERATION_LITERAL];

/// Finds `merge.general.C4` in `matched`, a matching of the store: any two elements of one result
/// outside [`SPECIALISED`], receiving or merged, that are not exact copies are a violation about
/// both. The pairs go in the result's order, its receiving elements before its merged ones; a
/// violation names a receiving element first, and two of one side by path, then by UUID.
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

/// Whether `metatype` is one of [`SPECIALISED`] or a kind of one, whose matches have merge rules
/// of their own.
pub(super) fn specialised(store: &Store, metatype: ClassId) -> bool {
    SPECIALISED.iter().any(|&family| store.universe().conforms(metatype, TypeRef::Class(family)))
}

/// Whether the elements of `result`, one of `matched`, are combined by merge rules of their own: its
/// metatype is [`specialised`], unless it is an n-ary association, which takes the default rule
/// (§12.2.3.7 C1), or it is an operation's parameter, which the operation rules merge as a property
/// (§12.2.3.8 T2).
pub(super) fn combined(store: &Store, matched: &[Matched], result: &Matched) -> bool {
    (specialised(store, result.metatype) && !by_default(store, result)) || parameter(store, matched, result)
}

/// Records a violation of `rule` about `first` and `second`, each `(receiving, uuid, element)`, of
/// one result's elements in their order: a receiving one before a merged one stays first, and two
/// of one side, sorted by UUID, go by path.
pub(super) fn violation(store: &Store, rule: Rule, first: (bool, Uuid, Obj), second: (bool, Uuid, Obj), evaluation: &mut Evaluation<'_>) {
    let mut named = [(first.1, path(store, first.2)), (second.1, path(store, second.2))];
    if first.0 == second.0 && named[1].1 < named[0].1 {
        named.swap(0, 1);
    }
    let [(a, path_a), (b, path_b)] = named;
    evaluation.find(rule, FindingStatus::Violation, Box::new([a, b]), Box::new([path_a.into(), path_b.into()]));
}

/// The display path of `element`, a result's source: the path of the package nearest it, of any
/// kind of Package (a profile, a model), then the names of what holds it below that package, such as
/// a class holding a member, and its own last. The walk up ends: the store refuses an element that
/// contains itself.
pub(super) fn path(store: &Store, element: Obj) -> String {
    let package = |at: Obj| store.class_of(at).is_ok_and(|class| conforms(store, class, PACKAGE));
    let (mut inner, mut at) = (Vec::new(), element);
    while let Some((holder, _)) = store.container(at).ok().flatten().filter(|_| !package(at)) {
        inner.push(name_or_id(store, at));
        at = holder;
    }
    let mut path = path_of(store, at);
    for name in inner.iter().rev() {
        path.push_str("::");
        path.push_str(name);
    }
    path
}

/// Whether `a` and `b` are exact copies, compared as the module says.
pub fn exact_copy(store: &Store, a: Obj, b: Obj, evaluation: &mut Evaluation<'_>) -> Result<bool, MatchingError> {
    Copies { store, assumed: BTreeSet::new(), taken: Vec::new() }.same(a, b, 0, evaluation)
}

/// Whether the values `xs` and `ys` of one property, `ordered` or not, are copies, compared as the
/// module says: an ordered list value by value, an unordered one paired off in any order.
pub(super) fn same_values(
    store: &Store,
    ordered: bool,
    xs: Vec<Value>,
    ys: Vec<Value>,
    evaluation: &mut Evaluation<'_>,
) -> Result<bool, MatchingError> {
    same_lists(store, None, vec![(ordered, xs, ys)], evaluation)
}

/// Whether each of `lists`, the values `(ordered, xs, ys)` of one property each, are copies, as
/// [`same_values`] compares one, in one comparison that holds the two elements `owners` to
/// correspond, so a reference back to them compares nothing of theirs: an n-ary association class's
/// lists of ends, whose own attributes the class rules merge.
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

/// One comparison under way: the pairs it holds to be copies unless something differs, and the
/// order it took them in, so a pairing that fails gives back the pairs it took.
struct Copies<'s> {
    store: &'s Store,
    assumed: BTreeSet<(Obj, Obj)>,
    taken: Vec<(Obj, Obj)>,
}

impl Copies<'_> {
    /// Whether `a` and `b` are copies, comparing every pair their references lead to, an unordered
    /// list `depth` levels down. When they are not, the pairs taken on the way are given back.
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

    /// Whether `a` and `b` have one metaclass and equal stored values, the reference pairs of
    /// single-valued and ordered properties put on `work`. The reference to the owner is not
    /// compared: it is where a copy sits, not what it is.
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

    /// Whether the unordered values `xs` and `ys` pair off: each value of `xs` with an equal one of
    /// `ys` not yet taken, references by a comparison one level down. Copies are interchangeable,
    /// so the first that pairs will do.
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

/// Finds `merge.general.C5` for the merges of `receiving`, from the findings of every other rule
/// checked so far: a violation when one was found, unresolved when one could not be evaluated,
/// about each merge, sorted, as `Receiving → Merged`. Each merge read spends one unit.
pub fn valid(store: &Store, receiving: Obj, evaluation: &mut Evaluation<'_>) -> Result<(), MatchingError> {
    let others = evaluation.findings().iter().filter(|f| f.rule != Rule::GeneralC5.id());
    let Some(worst) = others.map(|f| f.status).filter(|s| *s != FindingStatus::Diagnostic).min() else { return Ok(()) };
    let mut found = merges(store, receiving, evaluation)?;
    if found.is_empty() {
        return Ok(());
    }
    found.sort_unstable_by_key(|(merge, _, _)| *merge);
    let from = path_of(store, receiving);
    let paths = found.iter().map(|(_, _, merged)| format!("{from} → {}", path_of(store, *merged)).into()).collect();
    evaluation.find(Rule::GeneralC5, worst, found.iter().map(|(merge, _, _)| *merge).collect(), paths);
    Ok(())
}
