use archforge_mof::{ClassId, NameKind, Obj, Store};

use crate::{
    ABSTRACTION, ASSOCIATION, COMMUNICATION_PATH, COMPONENT_REALIZATION, CONSTRAINT, DEPENDENCY, DEPLOYMENT, EXTEND, EXTENSION, GENERALIZATION,
    INCLUDE, INFORMATION_FLOW, INTERFACE_REALIZATION, MANIFESTATION, PACKAGE, PROFILE, REALIZATION, SUBSTITUTION, USAGE,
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
    if crate::is_classifier(class) {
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

pub fn clash(store: &Store, owner: Obj, class: ClassId, name: &str, except: Option<Obj>) -> Option<Obj> {
    store.name_clash(owner, class, name, except, kind)
}
