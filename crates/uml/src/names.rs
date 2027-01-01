use archforge_mof::{ClassId, NameKind, Obj, Store};

use crate::{
    ABSTRACTION, ASSOCIATION, COMMUNICATION_PATH, COMPONENT, COMPONENT_REALIZATION, CONSTRAINT, DEPENDENCY, DEPLOYMENT, EXTEND, EXTENSION,
    GENERALIZATION, INCLUDE, INFORMATION_FLOW, INTERFACE_REALIZATION, MANIFESTATION, PACKAGE, PROFILE, REALIZATION, SUBSTITUTION, USAGE,
};

pub const CLASSIFIER: NameKind = NameKind::Group("classifier");

const LABELLED: [ClassId; 16] = [
    ASSOCIATION,
    COMMUNICATION_PATH,
    EXTENSION,
    DEPENDENCY,
    ABSTRACTION,
    REALIZATION,
    USAGE,
    COMPONENT_REALIZATION,
    INTERFACE_REALIZATION,
    SUBSTITUTION,
    MANIFESTATION,
    DEPLOYMENT,
    INFORMATION_FLOW,
    INCLUDE,
    EXTEND,
    GENERALIZATION,
];

pub fn kind(class: ClassId) -> Option<NameKind> {
    if crate::is_classifier(class) || class == COMPONENT {
        return Some(CLASSIFIER);
    }
    if class == CONSTRAINT || LABELLED.contains(&class) {
        return None;
    }
    if class == PROFILE {
        return Some(NameKind::Class(PACKAGE));
    }
    Some(NameKind::Class(class))
}

pub fn classifiers(store: &Store, owner: Obj) -> Vec<Obj> {
    let held = store.owned_elements(owner).unwrap_or_default();
    held.into_iter().filter(|o| store.is_alive(*o) && store.class_of(*o).ok().and_then(kind) == Some(CLASSIFIER)).collect()
}

pub fn clash(store: &Store, owner: Obj, class: ClassId, name: &str, except: Option<Obj>) -> Option<Obj> {
    store.name_clash(owner, class, name, except, kind)
}
