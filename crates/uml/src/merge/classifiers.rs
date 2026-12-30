use archforge_mof::{ClassId, Invalid, Obj, Store, TypeRef};

use crate::effective::Role;
use crate::{CLASS, CLASSIFIER, DATA_TYPE, OPERATION, PACKAGE, association};

pub fn merges_members(store: &Store, metatype: ClassId) -> bool {
    [CLASS, DATA_TYPE].iter().any(|&family| conforms(store, metatype, family))
}

pub(super) fn left(store: &Store, member: Obj) -> Result<bool, Invalid> {
    let end = store.container(member)?.is_some_and(|(_, held)| held == association::OWNED_END);
    Ok(end || conforms(store, store.class_of(member)?, OPERATION))
}

pub(crate) fn role(store: &Store, holder: ClassId, metatype: ClassId) -> Role {
    if conforms(store, holder, PACKAGE) || conforms(store, metatype, CLASSIFIER) { Role::Element } else { Role::Member }
}

pub(crate) fn conforms(store: &Store, class: ClassId, of: ClassId) -> bool {
    store.universe().conforms(class, TypeRef::Class(of))
}
