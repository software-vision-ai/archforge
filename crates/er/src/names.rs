use archforge_mof::{ClassId, NameKind, Obj, Store};

use crate::{CHECK_CONSTRAINT, DOMAIN, ENTITY, ENUM_TYPE, FOREIGN_KEY, PRIMARY_KEY, SEQUENCE, TABLE_INDEX, UNIQUE_CONSTRAINT, VIEW};

pub const RELATION: NameKind = NameKind::Group("relation");

pub const CONSTRAINT: NameKind = NameKind::Group("constraint");

pub fn kind(class: ClassId) -> Option<NameKind> {
    if [ENTITY, DOMAIN, ENUM_TYPE, SEQUENCE, VIEW].contains(&class) {
        return Some(RELATION);
    }
    if [PRIMARY_KEY, UNIQUE_CONSTRAINT, FOREIGN_KEY, CHECK_CONSTRAINT, TABLE_INDEX].contains(&class) {
        return Some(CONSTRAINT);
    }
    Some(NameKind::Class(class))
}

pub fn clash(store: &Store, owner: Obj, class: ClassId, name: &str, except: Option<Obj>) -> Option<Obj> {
    store.name_clash(owner, class, name, except, kind)
}
