//! The merges an edit affects, checked again as the edit is about to be kept (401-16): the
//! registry's commit check ([`archforge_engine::CommitCheck`]), never run for an undo or a redo.
//!
//! An edit affects the merges whose packages hold an object it changed or placed, or one that
//! refers to one it changed (C6's types, C7's references), and every merge that reaches their
//! receiving packages through others (R → S → U: a change in U affects S's merge and R's). A model
//! with no merges does no merge work.
//!
//! A merge rule never refuses an edit (owner, 2026-12-03): its findings and status are worked out
//! from the model when read ([`crate::package_relationships::merge_status`]), never stored. Only
//! [`commit_check`]'s two refusals take an edit back.

use std::collections::BTreeSet;

use archforge_engine::CommandError;
use archforge_mof::{Delta, Invalid, Obj, Op, Store, Value};

use crate::merge::matching::MatchingError;
use crate::package_relationships::{UNKEPT, merge_containment, merge_problem, rules_checked, unchecked};
use crate::{package, package_merge};

/// What an edit did that the merge rules read, every object live after it: the objects its steps
/// changed, the objects it put into an owner, and the merges whose packages it set: given a merged
/// package, or put into a receiving package, as a new merge is too.
#[derive(Default)]
struct Edit {
    changed: BTreeSet<Obj>,
    placed: BTreeSet<Obj>,
    rejoined: BTreeSet<Obj>,
}

impl Edit {
    /// What the steps of `delta` did to `store`, which holds the edit made. A step that destroys an
    /// object names nothing: the step that took it out of its owner names the owner.
    fn of(store: &Store, delta: &Delta) -> Edit {
        let mut edit = Edit::default();
        for op in &delta.0 {
            let (obj, prop, value) = match op {
                Op::Create { obj, .. } | Op::Remove { obj, .. } | Op::Move { obj, .. } | Op::Reorder { obj, .. } => (*obj, None, None),
                Op::Set { obj, prop, new, .. } => (*obj, Some(*prop), Some(new)),
                Op::Insert { obj, prop, value, .. } => (*obj, Some(*prop), Some(value)),
                Op::Destroy { .. } => continue,
            };
            edit.changed.insert(obj);
            let (Some(prop), Some(target)) = (prop, value.and_then(Value::as_ref)) else { continue };
            if prop == package_merge::MERGED_PACKAGE {
                edit.rejoined.insert(obj);
            } else if prop == package::PACKAGE_MERGE {
                edit.rejoined.insert(target);
            }
            // The step that put `target` where it is now: its owner and the property holding it.
            if store.container(target).ok().flatten() == Some((obj, prop)) {
                edit.placed.insert(target);
            }
        }
        for set in [&mut edit.changed, &mut edit.placed, &mut edit.rejoined] {
            set.retain(|o| store.is_alive(*o));
        }
        edit
    }
}

/// The merges `pkg` holds, live, in the order it holds them.
fn held(store: &Store, pkg: Obj) -> Vec<Obj> {
    let merges = store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default();
    merges.iter().filter_map(Value::as_ref).filter(|m| store.is_alive(*m)).collect()
}

/// The live merges of `pkg`, each with the package that receives it.
fn merges_of(store: &Store, pkg: Obj) -> Vec<(Obj, Obj)> {
    let by = store.referrers(pkg).into_iter().filter(|(m, prop)| *prop == package_merge::MERGED_PACKAGE && store.is_alive(*m));
    by.filter_map(|(m, _)| Some((m, store.container(m).ok().flatten()?.0))).collect()
}

/// `o` and every object above it, its owner first.
fn upward(store: &Store, o: Obj) -> impl Iterator<Item = Obj> + '_ {
    std::iter::successors(Some(o), |at| store.container(*at).ok().flatten().map(|(owner, _)| owner))
}

/// The receiving packages of the merges `edit` affects, each once: those of the merges held by, or
/// merging, a package that holds what it changed or placed, or an element of UML's that refers to
/// what it changed, then those that reach them through merges. Each package is walked once.
fn affected(store: &Store, edit: &Edit) -> BTreeSet<Obj> {
    let readers = edit.changed.iter().flat_map(|c| store.referrers(*c)).map(|(r, _)| r);
    let readers = readers.filter(|r| store.is_alive(*r) && store.class_of(*r).is_ok_and(|c| c.metamodel() == crate::INDEX));
    let starts: Vec<Obj> = edit.changed.iter().chain(&edit.placed).copied().chain(readers).collect();
    let (mut walked, mut receiving) = (BTreeSet::new(), BTreeSet::new());
    for start in starts {
        for pkg in upward(store, start) {
            if !walked.insert(pkg) {
                break;
            }
            if !held(store, pkg).is_empty() {
                receiving.insert(pkg);
            }
            receiving.extend(merges_of(store, pkg).into_iter().map(|(_, r)| r));
        }
    }
    let mut queue: Vec<Obj> = receiving.iter().copied().collect();
    while let Some(pkg) = queue.pop() {
        for (_, r) in merges_of(store, pkg) {
            if receiving.insert(r) {
                queue.push(r);
            }
        }
    }
    receiving
}

/// A merge the edit left breaking a rule about its two packages alone that the edit broke: one it
/// set any package of, checked as a merge command checks it, or one between a package above an
/// object it placed and a package that object holds or is, now either holding the other.
fn new_problem(store: &Store, edit: &Edit) -> Option<CommandError> {
    for &m in &edit.rejoined {
        if let Some(refused) = crate::figures::ends(store, m).and_then(|ends| merge_problem(store, ends, Some(m), "")) {
            return Some(refused);
        }
    }
    let within = |x: Obj, o: Obj| x == o || store.contains(x, o);
    for &x in &edit.placed {
        for above in upward(store, x).skip(1) {
            // A merge `above` holds of a package `x` is or holds, or one of `above` by such a package.
            let holding = held(store, above).into_iter().filter_map(|m| crate::figures::ends(store, m)).filter(|&(_, m)| within(x, m));
            let merging = merges_of(store, above).into_iter().map(|(_, r)| (r, above)).filter(|&(r, _)| within(x, r));
            if let Some(refused) = holding.chain(merging).find_map(|ends| merge_containment(store, ends, "")) {
                return Some(refused);
            }
        }
    }
    None
}

/// The commit check of UML's merges: refuses the edit `delta` made to `store` when it broke a
/// merge rule about a merge's two packages alone ([`new_problem`]), or when the merge rules over an
/// affected receiving package's merges can no longer be checked within their limits, or cannot
/// read the store as its metamodel says ([`unchecked`]); about no parameter, since the edit, not
/// one of its values, is refused. Every other merge rule broken, and every object they read that the model
/// does not hold, is answered, never refused.
pub fn commit_check(store: &Store, delta: &Delta) -> Result<(), CommandError> {
    let edit = Edit::of(store, delta);
    let unkeyed = |e: CommandError| CommandError { key: None, ..e };
    if let Some(refused) = new_problem(store, &edit) {
        return Err(unkeyed(refused));
    }
    for receiving in affected(store, &edit) {
        match rules_checked(store, receiving, UNKEPT) {
            // An object the rules read that the model does not hold, as a damaged project may name
            // one, is the merge's status to answer when read, never the edit's to refuse.
            Ok(_) | Err(MatchingError::Unknown(_) | MatchingError::Store(Invalid::Dead(_) | Invalid::NoSuchObject(_))) => {}
            Err(stopped) => return Err(unkeyed(unchecked("", stopped))),
        }
    }
    Ok(())
}
