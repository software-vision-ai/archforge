use std::collections::BTreeSet;

use archforge_engine::{CommandError, Reason};
use archforge_mof::{Delta, Obj, Op, Store, Value};

use crate::package_relationships::{UNKEPT, merge_containment, merge_problem, validated};
use crate::{package, package_merge};

#[derive(Default)]
struct Edit {
    changed: BTreeSet<Obj>,
    placed: BTreeSet<Obj>,
    rejoined: BTreeSet<Obj>,
}

impl Edit {
    fn of(store: &Store, delta: &Delta) -> Edit {
        let mut edit = Edit::default();
        for op in &delta.0 {
            let (obj, prop, value) = match op {
                Op::Create { obj, .. } | Op::Remove { obj, .. } | Op::Move { obj, .. } | Op::Reorder { obj, .. } => (*obj, None, None),
                Op::Set { obj, prop, new, .. } => (*obj, Some(*prop), Some(new)),
                Op::Insert { obj, prop, value, .. } => (*obj, Some(*prop), Some(value)),
                Op::Destroy { .. } | Op::Placed(_) => continue,
            };
            edit.changed.insert(obj);
            let (Some(prop), Some(target)) = (prop, value.and_then(Value::as_ref)) else { continue };
            if prop == package_merge::MERGED_PACKAGE {
                edit.rejoined.insert(obj);
            } else if prop == package::PACKAGE_MERGE {
                edit.rejoined.insert(target);
            }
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

fn held(store: &Store, pkg: Obj) -> Vec<Obj> {
    let merges = store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default();
    merges.iter().filter_map(Value::as_ref).filter(|m| store.is_alive(*m)).collect()
}

fn merges_of(store: &Store, pkg: Obj) -> Vec<(Obj, Obj)> {
    let by = store.referrers(pkg).into_iter().filter(|(m, prop)| *prop == package_merge::MERGED_PACKAGE && store.is_alive(*m));
    by.filter_map(|(m, _)| Some((m, store.container(m).ok().flatten()?.0))).collect()
}

fn upward(store: &Store, o: Obj) -> impl Iterator<Item = Obj> + '_ {
    std::iter::successors(Some(o), |at| store.container(*at).ok().flatten().map(|(owner, _)| owner))
}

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

fn new_problem(store: &Store, edit: &Edit) -> Option<CommandError> {
    for &m in &edit.rejoined {
        if let Some(refused) = crate::figures::ends(store, m).and_then(|ends| merge_problem(store, ends, Some(m), "")) {
            return Some(refused);
        }
    }
    let within = |x: Obj, o: Obj| x == o || store.contains(x, o);
    for &x in &edit.placed {
        for above in upward(store, x).skip(1) {
            let holding = held(store, above).into_iter().filter_map(|m| crate::figures::ends(store, m)).filter(|&(_, m)| within(x, m));
            let merging = merges_of(store, above).into_iter().map(|(_, r)| (r, above)).filter(|&(r, _)| within(x, r));
            if let Some(refused) = holding.chain(merging).find_map(|ends| merge_containment(store, ends, "")) {
                return Some(refused);
            }
        }
    }
    None
}

pub fn commit_check(store: &Store, delta: &Delta) -> Result<(), CommandError> {
    if let Some(refused) = crate::participations::commit_problem(store, delta).or_else(|| crate::inclusions::commit_problem(store, delta)) {
        return Err(refused);
    }
    let edit = Edit::of(store, delta);
    let unkeyed = |e: CommandError| CommandError { key: None, ..e };
    if let Some(refused) = new_problem(store, &edit) {
        return Err(unkeyed(refused));
    }
    for receiving in affected(store, &edit) {
        if let Err(e) = validated(store, receiving, UNKEPT, "")
            && matches!(e.reason, Some(Reason::ResourceLimit(_)))
        {
            return Err(unkeyed(e));
        }
    }
    Ok(())
}
