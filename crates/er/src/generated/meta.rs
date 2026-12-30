#![allow(clippy::too_many_lines, clippy::unreadable_literal)]

use std::sync::{Arc, LazyLock};

use archforge_mof::{Builder, ClassId, DataId, DataKind, MetaError, Metamodel, PropId, PropertySpec, TypeRef, Value};

pub const INDEX: u16 = 3;
pub const URI: &str = "archforge:er";
pub const VERSION: &str = "1";
pub const CONTENT_HASH: &str = "b5e4b53623309169";

pub const BOOLEAN: DataId = DataId::new(INDEX, 0);
pub const INTEGER: DataId = DataId::new(INDEX, 1);
pub const REAL: DataId = DataId::new(INDEX, 2);
pub const STRING: DataId = DataId::new(INDEX, 3);
pub const UNLIMITED_NATURAL: DataId = DataId::new(INDEX, 4);
pub const CARDINALITY: DataId = DataId::new(INDEX, 5);
pub const ENTITY_KIND: DataId = DataId::new(INDEX, 6);
pub const REFERENTIAL_ACTION: DataId = DataId::new(INDEX, 7);
pub const MATCH_TYPE: DataId = DataId::new(INDEX, 8);
pub const DEFERRABILITY: DataId = DataId::new(INDEX, 9);
pub const GENERATION: DataId = DataId::new(INDEX, 10);
pub const SUBTYPE_MAPPING: DataId = DataId::new(INDEX, 11);
pub const SORT_DIRECTION: DataId = DataId::new(INDEX, 12);
pub const NULLS_ORDER: DataId = DataId::new(INDEX, 13);

pub const ELEMENT: ClassId = ClassId::new(INDEX, 0);
pub const NAMED_ELEMENT: ClassId = ClassId::new(INDEX, 1);
pub const SCHEMA: ClassId = ClassId::new(INDEX, 2);
pub const ENTITY: ClassId = ClassId::new(INDEX, 3);
pub const ATTRIBUTE: ClassId = ClassId::new(INDEX, 4);
pub const RELATIONSHIP: ClassId = ClassId::new(INDEX, 5);
pub const KEY: ClassId = ClassId::new(INDEX, 6);
pub const PRIMARY_KEY: ClassId = ClassId::new(INDEX, 7);
pub const UNIQUE_CONSTRAINT: ClassId = ClassId::new(INDEX, 8);
pub const FOREIGN_KEY: ClassId = ClassId::new(INDEX, 9);
pub const CHECK_CONSTRAINT: ClassId = ClassId::new(INDEX, 10);
pub const TABLE_INDEX: ClassId = ClassId::new(INDEX, 11);
pub const INDEX_COLUMN: ClassId = ClassId::new(INDEX, 12);
pub const DOMAIN: ClassId = ClassId::new(INDEX, 13);
pub const DOMAIN_CHECK: ClassId = ClassId::new(INDEX, 14);
pub const ENUM_TYPE: ClassId = ClassId::new(INDEX, 15);
pub const GENERALIZATION: ClassId = ClassId::new(INDEX, 16);
pub const SEQUENCE: ClassId = ClassId::new(INDEX, 17);
pub const VIEW: ClassId = ClassId::new(INDEX, 18);

pub mod element {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_ELEMENT: PropId = PropId::new(INDEX, 0);
    pub const DESCRIPTION: PropId = PropId::new(INDEX, 1);
}
pub mod named_element {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 2);
}
pub mod schema {
    use super::INDEX;
    use super::PropId;
    pub const ENTITY: PropId = PropId::new(INDEX, 3);
    pub const RELATIONSHIP: PropId = PropId::new(INDEX, 4);
    pub const DOMAIN: PropId = PropId::new(INDEX, 5);
    pub const ENUM_TYPE: PropId = PropId::new(INDEX, 6);
    pub const GENERALIZATION: PropId = PropId::new(INDEX, 7);
    pub const SEQUENCE: PropId = PropId::new(INDEX, 8);
    pub const VIEW: PropId = PropId::new(INDEX, 9);
}
pub mod entity {
    use super::INDEX;
    use super::PropId;
    pub const ATTRIBUTE: PropId = PropId::new(INDEX, 10);
    pub const KIND: PropId = PropId::new(INDEX, 11);
    pub const PRIMARY_KEY: PropId = PropId::new(INDEX, 12);
    pub const UNIQUE_CONSTRAINT: PropId = PropId::new(INDEX, 13);
    pub const FOREIGN_KEY: PropId = PropId::new(INDEX, 14);
    pub const CHECK_CONSTRAINT: PropId = PropId::new(INDEX, 15);
    pub const TABLE_INDEX: PropId = PropId::new(INDEX, 16);
    pub const SUBTYPES_COMPLETE: PropId = PropId::new(INDEX, 17);
    pub const SUBTYPES_DISJOINT: PropId = PropId::new(INDEX, 18);
    pub const DISCRIMINATOR: PropId = PropId::new(INDEX, 19);
    pub const SUBTYPE_MAPPING: PropId = PropId::new(INDEX, 20);
}
pub mod attribute {
    use super::INDEX;
    use super::PropId;
    pub const TYPE: PropId = PropId::new(INDEX, 21);
    pub const NULLABLE: PropId = PropId::new(INDEX, 22);
    pub const LENGTH: PropId = PropId::new(INDEX, 23);
    pub const PRECISION: PropId = PropId::new(INDEX, 24);
    pub const SCALE: PropId = PropId::new(INDEX, 25);
    pub const DEFAULT: PropId = PropId::new(INDEX, 26);
    pub const GENERATION: PropId = PropId::new(INDEX, 27);
    pub const EXPRESSION: PropId = PropId::new(INDEX, 28);
    pub const COLLATION: PropId = PropId::new(INDEX, 29);
    pub const LINKED_TO: PropId = PropId::new(INDEX, 30);
    pub const DOMAIN: PropId = PropId::new(INDEX, 31);
    pub const ENUM_TYPE: PropId = PropId::new(INDEX, 32);
}
pub mod relationship {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 33);
    pub const FROM: PropId = PropId::new(INDEX, 34);
    pub const TO: PropId = PropId::new(INDEX, 35);
    pub const FROM_END: PropId = PropId::new(INDEX, 36);
    pub const TO_END: PropId = PropId::new(INDEX, 37);
    pub const FROM_ROLE: PropId = PropId::new(INDEX, 38);
    pub const TO_ROLE: PropId = PropId::new(INDEX, 39);
    pub const IDENTIFYING: PropId = PropId::new(INDEX, 40);
}
pub mod key {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 41);
    pub const COLUMN: PropId = PropId::new(INDEX, 42);
}
pub mod unique_constraint {
    use super::INDEX;
    use super::PropId;
    pub const NULLS_DISTINCT: PropId = PropId::new(INDEX, 43);
}
pub mod foreign_key {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 44);
    pub const REFERENCES: PropId = PropId::new(INDEX, 45);
    pub const COLUMN: PropId = PropId::new(INDEX, 46);
    pub const ON_DELETE: PropId = PropId::new(INDEX, 47);
    pub const ON_UPDATE: PropId = PropId::new(INDEX, 48);
    pub const RELATIONSHIP: PropId = PropId::new(INDEX, 49);
    pub const MATCH: PropId = PropId::new(INDEX, 50);
    pub const DEFERRABLE: PropId = PropId::new(INDEX, 51);
}
pub mod check_constraint {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 52);
    pub const EXPRESSION: PropId = PropId::new(INDEX, 53);
}
pub mod table_index {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 54);
    pub const UNIQUE: PropId = PropId::new(INDEX, 55);
    pub const COLUMN: PropId = PropId::new(INDEX, 56);
    pub const WHERE: PropId = PropId::new(INDEX, 57);
    pub const METHOD: PropId = PropId::new(INDEX, 58);
}
pub mod index_column {
    use super::INDEX;
    use super::PropId;
    pub const ATTRIBUTE: PropId = PropId::new(INDEX, 59);
    pub const EXPRESSION: PropId = PropId::new(INDEX, 60);
    pub const DIRECTION: PropId = PropId::new(INDEX, 61);
    pub const NULLS: PropId = PropId::new(INDEX, 62);
}
pub mod domain {
    use super::INDEX;
    use super::PropId;
    pub const BASE_TYPE: PropId = PropId::new(INDEX, 63);
    pub const LENGTH: PropId = PropId::new(INDEX, 64);
    pub const PRECISION: PropId = PropId::new(INDEX, 65);
    pub const SCALE: PropId = PropId::new(INDEX, 66);
    pub const DEFAULT: PropId = PropId::new(INDEX, 67);
    pub const NOT_NULL: PropId = PropId::new(INDEX, 68);
    pub const CHECK: PropId = PropId::new(INDEX, 69);
}
pub mod domain_check {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 70);
    pub const EXPRESSION: PropId = PropId::new(INDEX, 71);
}
pub mod enum_type {
    use super::INDEX;
    use super::PropId;
    pub const LITERAL: PropId = PropId::new(INDEX, 72);
}
pub mod generalization {
    use super::INDEX;
    use super::PropId;
    pub const SUPERTYPE: PropId = PropId::new(INDEX, 73);
    pub const SUBTYPE: PropId = PropId::new(INDEX, 74);
    pub const KEY_RELATIONSHIP: PropId = PropId::new(INDEX, 75);
}
pub mod sequence {
    use super::INDEX;
    use super::PropId;
    pub const START: PropId = PropId::new(INDEX, 76);
    pub const INCREMENT: PropId = PropId::new(INDEX, 77);
    pub const MINIMUM: PropId = PropId::new(INDEX, 78);
    pub const MAXIMUM: PropId = PropId::new(INDEX, 79);
    pub const CYCLE: PropId = PropId::new(INDEX, 80);
    pub const OWNED_BY: PropId = PropId::new(INDEX, 81);
}
pub mod view {
    use super::INDEX;
    use super::PropId;
    pub const QUERY: PropId = PropId::new(INDEX, 82);
    pub const MATERIALIZED: PropId = PropId::new(INDEX, 83);
}

fn build() -> Result<Arc<Metamodel>, MetaError> {
    let mut b = Builder::new(INDEX, URI, "er", VERSION, CONTENT_HASH);
    b.data_type("Boolean", DataKind::Boolean, "")?;
    b.data_type("Integer", DataKind::Integer, "")?;
    b.data_type("Real", DataKind::Real, "")?;
    b.data_type("String", DataKind::String, "")?;
    b.data_type("UnlimitedNatural", DataKind::UnlimitedNatural, "")?;
    b.data_type("Cardinality", DataKind::Enumeration(vec!["zeroOrOne".into(), "exactlyOne".into(), "zeroOrMore".into(), "oneOrMore".into()]), "")?;
    b.data_type("EntityKind", DataKind::Enumeration(vec!["regular".into(), "associative".into()]), "")?;
    b.data_type(
        "ReferentialAction",
        DataKind::Enumeration(vec!["noAction".into(), "restrict".into(), "cascade".into(), "setNull".into(), "setDefault".into()]),
        "",
    )?;
    b.data_type("MatchType", DataKind::Enumeration(vec!["simple".into(), "full".into(), "partial".into()]), "")?;
    b.data_type("Deferrability", DataKind::Enumeration(vec!["notDeferrable".into(), "initiallyImmediate".into(), "initiallyDeferred".into()]), "")?;
    b.data_type(
        "Generation",
        DataKind::Enumeration(vec![
            "none".into(),
            "identityAlways".into(),
            "identityByDefault".into(),
            "computedStored".into(),
            "computedVirtual".into(),
        ]),
        "",
    )?;
    b.data_type("SubtypeMapping", DataKind::Enumeration(vec!["tablePerType".into(), "singleTable".into(), "tablePerConcreteType".into()]), "")?;
    b.data_type("SortDirection", DataKind::Enumeration(vec!["ascending".into(), "descending".into()]), "")?;
    b.data_type("NullsOrder", DataKind::Enumeration(vec!["default".into(), "first".into(), "last".into()]), "")?;
    b.class("Element", true, &[], "")?;
    b.class("NamedElement", true, &[ELEMENT], "")?;
    b.class("Schema", false, &[NAMED_ELEMENT], "")?;
    b.class("Entity", false, &[NAMED_ELEMENT], "")?;
    b.class("Attribute", false, &[NAMED_ELEMENT], "")?;
    b.class("Relationship", false, &[ELEMENT], "")?;
    b.class("Key", true, &[ELEMENT], "")?;
    b.class("PrimaryKey", false, &[KEY], "")?;
    b.class("UniqueConstraint", false, &[KEY], "")?;
    b.class("ForeignKey", false, &[ELEMENT], "")?;
    b.class("CheckConstraint", false, &[ELEMENT], "")?;
    b.class("TableIndex", false, &[ELEMENT], "")?;
    b.class("IndexColumn", false, &[ELEMENT], "")?;
    b.class("Domain", false, &[NAMED_ELEMENT], "")?;
    b.class("DomainCheck", false, &[ELEMENT], "")?;
    b.class("EnumType", false, &[NAMED_ELEMENT], "")?;
    b.class("Generalization", false, &[ELEMENT], "")?;
    b.class("Sequence", false, &[NAMED_ELEMENT], "")?;
    b.class("View", false, &[NAMED_ELEMENT], "")?;
    b.property(PropertySpec {
        name: "ownedElement",
        owner: ELEMENT,
        ty: TypeRef::Any,
        lower: 0,
        upper: None,
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: true,
        is_read_only: true,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "description",
        owner: ELEMENT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: NAMED_ELEMENT,
        ty: TypeRef::Data(STRING),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "entity",
        owner: SCHEMA,
        ty: TypeRef::Class(ENTITY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "relationship",
        owner: SCHEMA,
        ty: TypeRef::Class(RELATIONSHIP),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "domain",
        owner: SCHEMA,
        ty: TypeRef::Class(DOMAIN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "enumType",
        owner: SCHEMA,
        ty: TypeRef::Class(ENUM_TYPE),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "generalization",
        owner: SCHEMA,
        ty: TypeRef::Class(GENERALIZATION),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "sequence",
        owner: SCHEMA,
        ty: TypeRef::Class(SEQUENCE),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "view",
        owner: SCHEMA,
        ty: TypeRef::Class(VIEW),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "attribute",
        owner: ENTITY,
        ty: TypeRef::Class(ATTRIBUTE),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "kind",
        owner: ENTITY,
        ty: TypeRef::Data(ENTITY_KIND),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "primaryKey",
        owner: ENTITY,
        ty: TypeRef::Class(PRIMARY_KEY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "uniqueConstraint",
        owner: ENTITY,
        ty: TypeRef::Class(UNIQUE_CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "foreignKey",
        owner: ENTITY,
        ty: TypeRef::Class(FOREIGN_KEY),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "checkConstraint",
        owner: ENTITY,
        ty: TypeRef::Class(CHECK_CONSTRAINT),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "tableIndex",
        owner: ENTITY,
        ty: TypeRef::Class(TABLE_INDEX),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subtypesComplete",
        owner: ENTITY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subtypesDisjoint",
        owner: ENTITY,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "discriminator",
        owner: ENTITY,
        ty: TypeRef::Class(ATTRIBUTE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subtypeMapping",
        owner: ENTITY,
        ty: TypeRef::Data(SUBTYPE_MAPPING),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "type",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nullable",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "length",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "precision",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "scale",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "default",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "generation",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(GENERATION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "expression",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "collation",
        owner: ATTRIBUTE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "linkedTo",
        owner: ATTRIBUTE,
        ty: TypeRef::Class(ATTRIBUTE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "domain",
        owner: ATTRIBUTE,
        ty: TypeRef::Class(DOMAIN),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "enumType",
        owner: ATTRIBUTE,
        ty: TypeRef::Class(ENUM_TYPE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: RELATIONSHIP,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "from",
        owner: RELATIONSHIP,
        ty: TypeRef::Class(ENTITY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "to",
        owner: RELATIONSHIP,
        ty: TypeRef::Class(ENTITY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "fromEnd",
        owner: RELATIONSHIP,
        ty: TypeRef::Data(CARDINALITY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(1)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "toEnd",
        owner: RELATIONSHIP,
        ty: TypeRef::Data(CARDINALITY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(2)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "fromRole",
        owner: RELATIONSHIP,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "toRole",
        owner: RELATIONSHIP,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "identifying",
        owner: RELATIONSHIP,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: KEY,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "column",
        owner: KEY,
        ty: TypeRef::Class(ATTRIBUTE),
        lower: 1,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nullsDistinct",
        owner: UNIQUE_CONSTRAINT,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(true)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: FOREIGN_KEY,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "references",
        owner: FOREIGN_KEY,
        ty: TypeRef::Class(KEY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "column",
        owner: FOREIGN_KEY,
        ty: TypeRef::Class(ATTRIBUTE),
        lower: 1,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "onDelete",
        owner: FOREIGN_KEY,
        ty: TypeRef::Data(REFERENTIAL_ACTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "onUpdate",
        owner: FOREIGN_KEY,
        ty: TypeRef::Data(REFERENTIAL_ACTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "relationship",
        owner: FOREIGN_KEY,
        ty: TypeRef::Class(RELATIONSHIP),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "match",
        owner: FOREIGN_KEY,
        ty: TypeRef::Data(MATCH_TYPE),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "deferrable",
        owner: FOREIGN_KEY,
        ty: TypeRef::Data(DEFERRABILITY),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: CHECK_CONSTRAINT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "expression",
        owner: CHECK_CONSTRAINT,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: TABLE_INDEX,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "unique",
        owner: TABLE_INDEX,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "column",
        owner: TABLE_INDEX,
        ty: TypeRef::Class(INDEX_COLUMN),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "where",
        owner: TABLE_INDEX,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "method",
        owner: TABLE_INDEX,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "attribute",
        owner: INDEX_COLUMN,
        ty: TypeRef::Class(ATTRIBUTE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "expression",
        owner: INDEX_COLUMN,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "direction",
        owner: INDEX_COLUMN,
        ty: TypeRef::Data(SORT_DIRECTION),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "nulls",
        owner: INDEX_COLUMN,
        ty: TypeRef::Data(NULLS_ORDER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Enum(0)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "baseType",
        owner: DOMAIN,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "length",
        owner: DOMAIN,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "precision",
        owner: DOMAIN,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "scale",
        owner: DOMAIN,
        ty: TypeRef::Data(INTEGER),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "default",
        owner: DOMAIN,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "notNull",
        owner: DOMAIN,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "check",
        owner: DOMAIN,
        ty: TypeRef::Class(DOMAIN_CHECK),
        lower: 0,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: true,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[element::OWNED_ELEMENT],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "name",
        owner: DOMAIN_CHECK,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: true,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "expression",
        owner: DOMAIN_CHECK,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "literal",
        owner: ENUM_TYPE,
        ty: TypeRef::Data(STRING),
        lower: 1,
        upper: None,
        is_ordered: true,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "supertype",
        owner: GENERALIZATION,
        ty: TypeRef::Class(ENTITY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "subtype",
        owner: GENERALIZATION,
        ty: TypeRef::Class(ENTITY),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "keyRelationship",
        owner: GENERALIZATION,
        ty: TypeRef::Class(RELATIONSHIP),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "start",
        owner: SEQUENCE,
        ty: TypeRef::Data(INTEGER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Int(1)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "increment",
        owner: SEQUENCE,
        ty: TypeRef::Data(INTEGER),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Int(1)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "minimum",
        owner: SEQUENCE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "maximum",
        owner: SEQUENCE,
        ty: TypeRef::Data(STRING),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "cycle",
        owner: SEQUENCE,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "ownedBy",
        owner: SEQUENCE,
        ty: TypeRef::Class(ATTRIBUTE),
        lower: 0,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "query",
        owner: VIEW,
        ty: TypeRef::Data(STRING),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: None,
        doc: "",
    })?;
    b.property(PropertySpec {
        name: "materialized",
        owner: VIEW,
        ty: TypeRef::Data(BOOLEAN),
        lower: 1,
        upper: Some(1),
        is_ordered: false,
        is_unique: true,
        is_composite: false,
        is_derived: false,
        is_derived_union: false,
        is_read_only: false,
        is_id: false,
        is_name: false,
        opposite: None,
        subsets: &[],
        redefines: &[],
        default: Some(Value::Bool(false)),
        doc: "",
    })?;
    Ok(b.finish())
}

static METAMODEL: LazyLock<Result<Arc<Metamodel>, MetaError>> = LazyLock::new(build);

pub fn metamodel() -> Result<Arc<Metamodel>, MetaError> {
    METAMODEL.clone()
}
