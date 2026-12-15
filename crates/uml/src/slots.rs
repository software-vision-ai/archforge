//! An object's slots (AR-952): the features an object of its classifiers may have a value for, its
//! classifiers' own attributes and those they inherit ([`slottable_features`], UML 2.5.1
//! `Classifier::allSlottableFeatures`).

use std::collections::BTreeSet;

use archforge_mof::{Obj, PropId, Store, Value};

use crate::{ASSOCIATION_CLASS, VisibilityKind};

/// The live elements `o` lists under `prop`, in their order.
fn refs(store: &Store, o: Obj, prop: PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

/// `all`, each once, where it comes first.
fn once(all: impl IntoIterator<Item = Obj>) -> Vec<Obj> {
    let mut seen = BTreeSet::new();
    all.into_iter().filter(|o| seen.insert(*o)).collect()
}

/// The features an object of `classifiers` may have a slot for: what each classifier gives
/// ([`given_by`]), in their order, each feature once.
pub fn slottable_features(store: &Store, classifiers: &[Obj]) -> Vec<Obj> {
    once(classifiers.iter().flat_map(|c| given_by(store, *c)))
}

/// The features an object of the classifier `c` alone may have a slot for: the attributes `c` owns,
/// association ends among them, and what it joins when it is an association class; then those of
/// the classifiers it specializes, at any depth, the nearest first, private attributes included and
/// an association class's private ends left out. One that another of them redefines, directly or
/// through others, is replaced by it wherever the redefinition sits. An end its association owns
/// is never its classes', nor a realized interface's attribute the realizing class's.
fn given_by(store: &Store, c: Obj) -> Vec<Obj> {
    let (mut nearest, mut seen, mut at) = (vec![c], BTreeSet::from([c]), 0);
    while let Some(next) = nearest.get(at).copied() {
        nearest.extend(crate::relations::generals(store, next).into_iter().filter(|g| seen.insert(*g)));
        at += 1;
    }
    let all = once(nearest.into_iter().flat_map(|g| members(store, g, g != c)));
    let mut replaced = BTreeSet::new();
    let redefines = |p: Obj| crate::modifiers::redefines(store, p).into_iter().filter(move |t| *t != p);
    let mut open: Vec<Obj> = all.iter().flat_map(|p| redefines(*p)).collect();
    while let Some(p) = open.pop() {
        if replaced.insert(p) {
            open.extend(redefines(p));
        }
    }
    all.into_iter().filter(|p| !replaced.contains(p)).collect()
}

/// The structural features `c` itself has, its attributes before its ends, a private end left out
/// when `inherited`.
fn members(store: &Store, c: Obj, inherited: bool) -> Vec<Obj> {
    let mut out = crate::members::member_lists(store, c).map(|(attributes, _)| refs(store, c, attributes)).unwrap_or_default();
    if store.class_of(c).ok() == Some(ASSOCIATION_CLASS) {
        let private = |p: Obj| crate::figures::visibility_kind(store, p) == Some(VisibilityKind::Private);
        out.extend(crate::nary::ends(store, c).into_iter().filter(|p| !(inherited && private(*p))));
    }
    out
}
