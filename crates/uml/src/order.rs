use archforge_mof::{Obj, Store};

use crate::generalization_sets::{general_of, is_set};
use crate::{
    ACTOR, ENUMERATION_LITERAL, GENERALIZATION_SET, INSTANCE_SPECIFICATION, MODEL, OPERATION, PACKAGE, PROFILE, PROPERTY, USE_CASE, is_classifier,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Package,
    Profile,
    Actor,
    UseCase,
    Classifier,
    Literal,
    Attribute,
    Operation,
    GeneralizationSet,
    Object,
    Link,
}

fn place(store: &Store, o: Obj) -> Place {
    match store.class_of(o).ok() {
        Some(c) if c == PACKAGE || c == MODEL => Place::Package,
        Some(c) if c == PROFILE => Place::Profile,
        Some(c) if c == ACTOR => Place::Actor,
        Some(c) if c == USE_CASE => Place::UseCase,
        Some(c) if c == ENUMERATION_LITERAL => Place::Literal,
        Some(c) if c == PROPERTY => Place::Attribute,
        Some(c) if c == OPERATION => Place::Operation,
        Some(c) if c == GENERALIZATION_SET => Place::GeneralizationSet,
        Some(c) if c == INSTANCE_SPECIFICATION && crate::links::by_association(store, o) => Place::Link,
        Some(c) if c == INSTANCE_SPECIFICATION => Place::Object,
        _ => Place::Classifier,
    }
}

pub fn in_models(store: &Store, owner: Obj) -> Vec<Obj> {
    let stored = store.owned_elements(owner).unwrap_or_default();
    let beside = |o: Obj| {
        let general = is_set(store, o).then(|| general_of(store, o)).flatten()?;
        store.class_of(general).is_ok_and(is_classifier).then(|| stored.iter().position(|x| *x == general)).flatten()
    };
    let mut out: Vec<(usize, Obj)> = stored.iter().copied().enumerate().filter(|(_, o)| store.is_alive(*o)).collect();
    out.sort_by_cached_key(|(i, o)| match beside(*o) {
        Some(general) => (Place::Classifier, general, true),
        None => (place(store, *o), *i, false),
    });
    out.into_iter().map(|(_, o)| o).collect()
}
