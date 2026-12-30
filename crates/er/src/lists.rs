use archforge_mof::places::ListRule;
use archforge_mof::{ClassId, PropId};

use crate::{
    ATTRIBUTE, CHECK_CONSTRAINT, DOMAIN, DOMAIN_CHECK, ENTITY, ENUM_TYPE, FOREIGN_KEY, GENERALIZATION, INDEX_COLUMN, PRIMARY_KEY, RELATIONSHIP,
    SCHEMA, SEQUENCE, TABLE_INDEX, UNIQUE_CONSTRAINT, VIEW, domain, entity, enum_type, foreign_key, key, schema, table_index,
};

pub const LISTS: &[(PropId, ListRule)] = &[
    (schema::ENTITY, ListRule::Additions),
    (schema::RELATIONSHIP, ListRule::Additions),
    (schema::DOMAIN, ListRule::Additions),
    (schema::ENUM_TYPE, ListRule::Additions),
    (schema::GENERALIZATION, ListRule::Additions),
    (schema::SEQUENCE, ListRule::Additions),
    (schema::VIEW, ListRule::Additions),
    (entity::ATTRIBUTE, ListRule::Additions),
    (entity::UNIQUE_CONSTRAINT, ListRule::Additions),
    (entity::FOREIGN_KEY, ListRule::Additions),
    (entity::CHECK_CONSTRAINT, ListRule::Additions),
    (entity::TABLE_INDEX, ListRule::Additions),
    (key::COLUMN, ListRule::Whole),
    (foreign_key::COLUMN, ListRule::Whole),
    (table_index::COLUMN, ListRule::Whole),
    (enum_type::LITERAL, ListRule::Whole),
    (domain::CHECK, ListRule::Whole),
];

pub const LEAVES: &[ClassId] = &[
    SCHEMA,
    ENTITY,
    ATTRIBUTE,
    RELATIONSHIP,
    PRIMARY_KEY,
    UNIQUE_CONSTRAINT,
    FOREIGN_KEY,
    CHECK_CONSTRAINT,
    TABLE_INDEX,
    INDEX_COLUMN,
    DOMAIN,
    DOMAIN_CHECK,
    ENUM_TYPE,
    GENERALIZATION,
    SEQUENCE,
    VIEW,
];
