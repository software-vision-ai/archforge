#![allow(clippy::too_many_lines)]

use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, PropId, Reflect, Store, Value};

use super::meta::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cardinality {
    ZeroOrOne,
    ExactlyOne,
    ZeroOrMore,
    OneOrMore,
}

impl Cardinality {
    pub const DATA_TYPE: DataId = CARDINALITY;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::ZeroOrOne),
            1 => Some(Self::ExactlyOne),
            2 => Some(Self::ZeroOrMore),
            3 => Some(Self::OneOrMore),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::ZeroOrOne => "zeroOrOne",
            Self::ExactlyOne => "exactlyOne",
            Self::ZeroOrMore => "zeroOrMore",
            Self::OneOrMore => "oneOrMore",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Regular,
    Associative,
}

impl EntityKind {
    pub const DATA_TYPE: DataId = ENTITY_KIND;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::Regular),
            1 => Some(Self::Associative),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Associative => "associative",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferentialAction {
    NoAction,
    Restrict,
    Cascade,
    SetNull,
    SetDefault,
}

impl ReferentialAction {
    pub const DATA_TYPE: DataId = REFERENTIAL_ACTION;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::NoAction),
            1 => Some(Self::Restrict),
            2 => Some(Self::Cascade),
            3 => Some(Self::SetNull),
            4 => Some(Self::SetDefault),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::NoAction => "noAction",
            Self::Restrict => "restrict",
            Self::Cascade => "cascade",
            Self::SetNull => "setNull",
            Self::SetDefault => "setDefault",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchType {
    Simple,
    Full,
    Partial,
}

impl MatchType {
    pub const DATA_TYPE: DataId = MATCH_TYPE;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::Simple),
            1 => Some(Self::Full),
            2 => Some(Self::Partial),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::Simple => "simple",
            Self::Full => "full",
            Self::Partial => "partial",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deferrability {
    NotDeferrable,
    InitiallyImmediate,
    InitiallyDeferred,
}

impl Deferrability {
    pub const DATA_TYPE: DataId = DEFERRABILITY;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::NotDeferrable),
            1 => Some(Self::InitiallyImmediate),
            2 => Some(Self::InitiallyDeferred),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::NotDeferrable => "notDeferrable",
            Self::InitiallyImmediate => "initiallyImmediate",
            Self::InitiallyDeferred => "initiallyDeferred",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generation {
    NoneKind,
    IdentityAlways,
    IdentityByDefault,
    ComputedStored,
    ComputedVirtual,
}

impl Generation {
    pub const DATA_TYPE: DataId = GENERATION;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::NoneKind),
            1 => Some(Self::IdentityAlways),
            2 => Some(Self::IdentityByDefault),
            3 => Some(Self::ComputedStored),
            4 => Some(Self::ComputedVirtual),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::NoneKind => "none",
            Self::IdentityAlways => "identityAlways",
            Self::IdentityByDefault => "identityByDefault",
            Self::ComputedStored => "computedStored",
            Self::ComputedVirtual => "computedVirtual",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtypeMapping {
    TablePerType,
    SingleTable,
    TablePerConcreteType,
}

impl SubtypeMapping {
    pub const DATA_TYPE: DataId = SUBTYPE_MAPPING;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::TablePerType),
            1 => Some(Self::SingleTable),
            2 => Some(Self::TablePerConcreteType),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::TablePerType => "tablePerType",
            Self::SingleTable => "singleTable",
            Self::TablePerConcreteType => "tablePerConcreteType",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

impl SortDirection {
    pub const DATA_TYPE: DataId = SORT_DIRECTION;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::Ascending),
            1 => Some(Self::Descending),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::Ascending => "ascending",
            Self::Descending => "descending",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NullsOrder {
    Default,
    First,
    Last,
}

impl NullsOrder {
    pub const DATA_TYPE: DataId = NULLS_ORDER;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::Default),
            1 => Some(Self::First),
            2 => Some(Self::Last),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::First => "first",
            Self::Last => "last",
        }
    }
}

use archforge_mof::DataId;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SchemaObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub entity: Vec<Value>,
    pub relationship: Vec<Value>,
    pub domain: Vec<Value>,
    pub enum_type: Vec<Value>,
    pub generalization: Vec<Value>,
    pub sequence: Vec<Value>,
    pub view: Vec<Value>,
}

impl Reflect for SchemaObj {
    fn class(&self) -> ClassId {
        SCHEMA
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Schema", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            schema::ENTITY => Some(&self.entity),
            schema::RELATIONSHIP => Some(&self.relationship),
            schema::DOMAIN => Some(&self.domain),
            schema::ENUM_TYPE => Some(&self.enum_type),
            schema::GENERALIZATION => Some(&self.generalization),
            schema::SEQUENCE => Some(&self.sequence),
            schema::VIEW => Some(&self.view),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            schema::ENTITY => Some(&mut self.entity),
            schema::RELATIONSHIP => Some(&mut self.relationship),
            schema::DOMAIN => Some(&mut self.domain),
            schema::ENUM_TYPE => Some(&mut self.enum_type),
            schema::GENERALIZATION => Some(&mut self.generalization),
            schema::SEQUENCE => Some(&mut self.sequence),
            schema::VIEW => Some(&mut self.view),
            _ => None,
        }
    }
}

impl SchemaObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn entity(&self) -> &[Value] {
        &self.entity
    }
    pub fn relationship(&self) -> &[Value] {
        &self.relationship
    }
    pub fn domain(&self) -> &[Value] {
        &self.domain
    }
    pub fn enum_type(&self) -> &[Value] {
        &self.enum_type
    }
    pub fn generalization(&self) -> &[Value] {
        &self.generalization
    }
    pub fn sequence(&self) -> &[Value] {
        &self.sequence
    }
    pub fn view(&self) -> &[Value] {
        &self.view
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn push_entity(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, schema::ENTITY, value)
    }
    pub fn push_relationship(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, schema::RELATIONSHIP, value)
    }
    pub fn push_domain(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, schema::DOMAIN, value)
    }
    pub fn push_enum_type(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, schema::ENUM_TYPE, value)
    }
    pub fn push_generalization(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, schema::GENERALIZATION, value)
    }
    pub fn push_sequence(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, schema::SEQUENCE, value)
    }
    pub fn push_view(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, schema::VIEW, value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub attribute: Vec<Value>,
    pub kind: u32,
    pub primary_key: Option<Obj>,
    pub unique_constraint: Vec<Value>,
    pub foreign_key: Vec<Value>,
    pub check_constraint: Vec<Value>,
    pub table_index: Vec<Value>,
    pub subtypes_complete: bool,
    pub subtypes_disjoint: bool,
    pub discriminator: Option<Obj>,
    pub subtype_mapping: u32,
}

impl Default for EntityObj {
    fn default() -> Self {
        Self {
            description: None,
            name: None,
            attribute: Vec::new(),
            kind: 0,
            primary_key: None,
            unique_constraint: Vec::new(),
            foreign_key: Vec::new(),
            check_constraint: Vec::new(),
            table_index: Vec::new(),
            subtypes_complete: false,
            subtypes_disjoint: true,
            discriminator: None,
            subtype_mapping: 0,
        }
    }
}

impl Reflect for EntityObj {
    fn class(&self) -> ClassId {
        ENTITY
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            entity::KIND => Some(Value::Enum(self.kind)),
            entity::PRIMARY_KEY => Some(self.primary_key.map_or(Value::Null, Value::Ref)),
            entity::SUBTYPES_COMPLETE => Some(Value::Bool(self.subtypes_complete)),
            entity::SUBTYPES_DISJOINT => Some(Value::Bool(self.subtypes_disjoint)),
            entity::DISCRIMINATOR => Some(self.discriminator.map_or(Value::Null, Value::Ref)),
            entity::SUBTYPE_MAPPING => Some(Value::Enum(self.subtype_mapping)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            entity::KIND => {
                match value {
                    Value::Enum(v) => self.kind = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            entity::PRIMARY_KEY => {
                match value {
                    Value::Null => self.primary_key = None,
                    Value::Ref(v) => self.primary_key = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            entity::SUBTYPES_COMPLETE => {
                match value {
                    Value::Bool(v) => self.subtypes_complete = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            entity::SUBTYPES_DISJOINT => {
                match value {
                    Value::Bool(v) => self.subtypes_disjoint = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            entity::DISCRIMINATOR => {
                match value {
                    Value::Null => self.discriminator = None,
                    Value::Ref(v) => self.discriminator = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            entity::SUBTYPE_MAPPING => {
                match value {
                    Value::Enum(v) => self.subtype_mapping = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Entity", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            entity::ATTRIBUTE => Some(&self.attribute),
            entity::UNIQUE_CONSTRAINT => Some(&self.unique_constraint),
            entity::FOREIGN_KEY => Some(&self.foreign_key),
            entity::CHECK_CONSTRAINT => Some(&self.check_constraint),
            entity::TABLE_INDEX => Some(&self.table_index),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            entity::ATTRIBUTE => Some(&mut self.attribute),
            entity::UNIQUE_CONSTRAINT => Some(&mut self.unique_constraint),
            entity::FOREIGN_KEY => Some(&mut self.foreign_key),
            entity::CHECK_CONSTRAINT => Some(&mut self.check_constraint),
            entity::TABLE_INDEX => Some(&mut self.table_index),
            _ => None,
        }
    }
}

impl EntityObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn attribute(&self) -> &[Value] {
        &self.attribute
    }
    pub fn kind(&self) -> u32 {
        self.kind
    }
    pub fn primary_key(&self) -> Option<Obj> {
        self.primary_key
    }
    pub fn unique_constraint(&self) -> &[Value] {
        &self.unique_constraint
    }
    pub fn foreign_key(&self) -> &[Value] {
        &self.foreign_key
    }
    pub fn check_constraint(&self) -> &[Value] {
        &self.check_constraint
    }
    pub fn table_index(&self) -> &[Value] {
        &self.table_index
    }
    pub fn subtypes_complete(&self) -> bool {
        self.subtypes_complete
    }
    pub fn subtypes_disjoint(&self) -> bool {
        self.subtypes_disjoint
    }
    pub fn discriminator(&self) -> Option<Obj> {
        self.discriminator
    }
    pub fn subtype_mapping(&self) -> u32 {
        self.subtype_mapping
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn push_attribute(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, entity::ATTRIBUTE, value)
    }
    pub fn set_kind(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, entity::KIND, Value::Enum(v))
    }
    pub fn set_primary_key(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, entity::PRIMARY_KEY, v.map_or(Value::Null, Value::Ref))
    }
    pub fn push_unique_constraint(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, entity::UNIQUE_CONSTRAINT, value)
    }
    pub fn push_foreign_key(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, entity::FOREIGN_KEY, value)
    }
    pub fn push_check_constraint(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, entity::CHECK_CONSTRAINT, value)
    }
    pub fn push_table_index(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, entity::TABLE_INDEX, value)
    }
    pub fn set_subtypes_complete(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, entity::SUBTYPES_COMPLETE, Value::Bool(v))
    }
    pub fn set_subtypes_disjoint(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, entity::SUBTYPES_DISJOINT, Value::Bool(v))
    }
    pub fn set_discriminator(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, entity::DISCRIMINATOR, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_subtype_mapping(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, entity::SUBTYPE_MAPPING, Value::Enum(v))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AttributeObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub type_: Option<Arc<str>>,
    pub nullable: bool,
    pub length: i64,
    pub precision: i64,
    pub scale: i64,
    pub default: Option<Arc<str>>,
    pub generation: u32,
    pub expression: Option<Arc<str>>,
    pub collation: Option<Arc<str>>,
    pub linked_to: Option<Obj>,
    pub domain: Option<Obj>,
    pub enum_type: Option<Obj>,
}

impl Default for AttributeObj {
    fn default() -> Self {
        Self {
            description: None,
            name: None,
            type_: None,
            nullable: true,
            length: 0,
            precision: 0,
            scale: 0,
            default: None,
            generation: 0,
            expression: None,
            collation: None,
            linked_to: None,
            domain: None,
            enum_type: None,
        }
    }
}

impl Reflect for AttributeObj {
    fn class(&self) -> ClassId {
        ATTRIBUTE
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            attribute::TYPE => Some(self.type_.clone().map_or(Value::Null, Value::Str)),
            attribute::NULLABLE => Some(Value::Bool(self.nullable)),
            attribute::LENGTH => Some(Value::Int(self.length)),
            attribute::PRECISION => Some(Value::Int(self.precision)),
            attribute::SCALE => Some(Value::Int(self.scale)),
            attribute::DEFAULT => Some(self.default.clone().map_or(Value::Null, Value::Str)),
            attribute::GENERATION => Some(Value::Enum(self.generation)),
            attribute::EXPRESSION => Some(self.expression.clone().map_or(Value::Null, Value::Str)),
            attribute::COLLATION => Some(self.collation.clone().map_or(Value::Null, Value::Str)),
            attribute::LINKED_TO => Some(self.linked_to.map_or(Value::Null, Value::Ref)),
            attribute::DOMAIN => Some(self.domain.map_or(Value::Null, Value::Ref)),
            attribute::ENUM_TYPE => Some(self.enum_type.map_or(Value::Null, Value::Ref)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            attribute::TYPE => {
                match value {
                    Value::Null => self.type_ = None,
                    Value::Str(v) => self.type_ = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            attribute::NULLABLE => {
                match value {
                    Value::Bool(v) => self.nullable = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            attribute::LENGTH => {
                match value {
                    Value::Int(v) => self.length = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            attribute::PRECISION => {
                match value {
                    Value::Int(v) => self.precision = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            attribute::SCALE => {
                match value {
                    Value::Int(v) => self.scale = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            attribute::DEFAULT => {
                match value {
                    Value::Null => self.default = None,
                    Value::Str(v) => self.default = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            attribute::GENERATION => {
                match value {
                    Value::Enum(v) => self.generation = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            attribute::EXPRESSION => {
                match value {
                    Value::Null => self.expression = None,
                    Value::Str(v) => self.expression = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            attribute::COLLATION => {
                match value {
                    Value::Null => self.collation = None,
                    Value::Str(v) => self.collation = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            attribute::LINKED_TO => {
                match value {
                    Value::Null => self.linked_to = None,
                    Value::Ref(v) => self.linked_to = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            attribute::DOMAIN => {
                match value {
                    Value::Null => self.domain = None,
                    Value::Ref(v) => self.domain = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            attribute::ENUM_TYPE => {
                match value {
                    Value::Null => self.enum_type = None,
                    Value::Ref(v) => self.enum_type = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Attribute", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl AttributeObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn type_(&self) -> Option<&str> {
        self.type_.as_deref()
    }
    pub fn nullable(&self) -> bool {
        self.nullable
    }
    pub fn length(&self) -> i64 {
        self.length
    }
    pub fn precision(&self) -> i64 {
        self.precision
    }
    pub fn scale(&self) -> i64 {
        self.scale
    }
    pub fn default(&self) -> Option<&str> {
        self.default.as_deref()
    }
    pub fn generation(&self) -> u32 {
        self.generation
    }
    pub fn expression(&self) -> Option<&str> {
        self.expression.as_deref()
    }
    pub fn collation(&self) -> Option<&str> {
        self.collation.as_deref()
    }
    pub fn linked_to(&self) -> Option<Obj> {
        self.linked_to
    }
    pub fn domain(&self) -> Option<Obj> {
        self.domain
    }
    pub fn enum_type(&self) -> Option<Obj> {
        self.enum_type
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_type_(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, attribute::TYPE, v.map_or(Value::Null, Value::str))
    }
    pub fn set_nullable(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, attribute::NULLABLE, Value::Bool(v))
    }
    pub fn set_length(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, attribute::LENGTH, Value::Int(v))
    }
    pub fn set_precision(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, attribute::PRECISION, Value::Int(v))
    }
    pub fn set_scale(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, attribute::SCALE, Value::Int(v))
    }
    pub fn set_default(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, attribute::DEFAULT, v.map_or(Value::Null, Value::str))
    }
    pub fn set_generation(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, attribute::GENERATION, Value::Enum(v))
    }
    pub fn set_expression(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, attribute::EXPRESSION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_collation(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, attribute::COLLATION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_linked_to(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, attribute::LINKED_TO, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_domain(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, attribute::DOMAIN, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_enum_type(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, attribute::ENUM_TYPE, v.map_or(Value::Null, Value::Ref))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RelationshipObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub from: Option<Obj>,
    pub to: Option<Obj>,
    pub from_end: u32,
    pub to_end: u32,
    pub from_role: Option<Arc<str>>,
    pub to_role: Option<Arc<str>>,
    pub identifying: bool,
}

impl Default for RelationshipObj {
    fn default() -> Self {
        Self { description: None, name: None, from: None, to: None, from_end: 1, to_end: 2, from_role: None, to_role: None, identifying: false }
    }
}

impl Reflect for RelationshipObj {
    fn class(&self) -> ClassId {
        RELATIONSHIP
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            relationship::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            relationship::FROM => Some(self.from.map_or(Value::Null, Value::Ref)),
            relationship::TO => Some(self.to.map_or(Value::Null, Value::Ref)),
            relationship::FROM_END => Some(Value::Enum(self.from_end)),
            relationship::TO_END => Some(Value::Enum(self.to_end)),
            relationship::FROM_ROLE => Some(self.from_role.clone().map_or(Value::Null, Value::Str)),
            relationship::TO_ROLE => Some(self.to_role.clone().map_or(Value::Null, Value::Str)),
            relationship::IDENTIFYING => Some(Value::Bool(self.identifying)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            relationship::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            relationship::FROM => {
                match value {
                    Value::Null => self.from = None,
                    Value::Ref(v) => self.from = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            relationship::TO => {
                match value {
                    Value::Null => self.to = None,
                    Value::Ref(v) => self.to = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            relationship::FROM_END => {
                match value {
                    Value::Enum(v) => self.from_end = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            relationship::TO_END => {
                match value {
                    Value::Enum(v) => self.to_end = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            relationship::FROM_ROLE => {
                match value {
                    Value::Null => self.from_role = None,
                    Value::Str(v) => self.from_role = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            relationship::TO_ROLE => {
                match value {
                    Value::Null => self.to_role = None,
                    Value::Str(v) => self.to_role = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            relationship::IDENTIFYING => {
                match value {
                    Value::Bool(v) => self.identifying = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Relationship", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl RelationshipObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn from(&self) -> Option<Obj> {
        self.from
    }
    pub fn to(&self) -> Option<Obj> {
        self.to
    }
    pub fn from_end(&self) -> u32 {
        self.from_end
    }
    pub fn to_end(&self) -> u32 {
        self.to_end
    }
    pub fn from_role(&self) -> Option<&str> {
        self.from_role.as_deref()
    }
    pub fn to_role(&self) -> Option<&str> {
        self.to_role.as_deref()
    }
    pub fn identifying(&self) -> bool {
        self.identifying
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, relationship::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_from(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, relationship::FROM, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_to(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, relationship::TO, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_from_end(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, relationship::FROM_END, Value::Enum(v))
    }
    pub fn set_to_end(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, relationship::TO_END, Value::Enum(v))
    }
    pub fn set_from_role(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, relationship::FROM_ROLE, v.map_or(Value::Null, Value::str))
    }
    pub fn set_to_role(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, relationship::TO_ROLE, v.map_or(Value::Null, Value::str))
    }
    pub fn set_identifying(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, relationship::IDENTIFYING, Value::Bool(v))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PrimaryKeyObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub column: Vec<Value>,
}

impl Reflect for PrimaryKeyObj {
    fn class(&self) -> ClassId {
        PRIMARY_KEY
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            key::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            key::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on PrimaryKey", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            key::COLUMN => Some(&self.column),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            key::COLUMN => Some(&mut self.column),
            _ => None,
        }
    }
}

impl PrimaryKeyObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn column(&self) -> &[Value] {
        &self.column
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, key::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn push_column(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, key::COLUMN, value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UniqueConstraintObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub column: Vec<Value>,
    pub nulls_distinct: bool,
}

impl Default for UniqueConstraintObj {
    fn default() -> Self {
        Self { description: None, name: None, column: Vec::new(), nulls_distinct: true }
    }
}

impl Reflect for UniqueConstraintObj {
    fn class(&self) -> ClassId {
        UNIQUE_CONSTRAINT
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            key::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            unique_constraint::NULLS_DISTINCT => Some(Value::Bool(self.nulls_distinct)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            key::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            unique_constraint::NULLS_DISTINCT => {
                match value {
                    Value::Bool(v) => self.nulls_distinct = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on UniqueConstraint", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            key::COLUMN => Some(&self.column),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            key::COLUMN => Some(&mut self.column),
            _ => None,
        }
    }
}

impl UniqueConstraintObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn column(&self) -> &[Value] {
        &self.column
    }
    pub fn nulls_distinct(&self) -> bool {
        self.nulls_distinct
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, key::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn push_column(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, key::COLUMN, value)
    }
    pub fn set_nulls_distinct(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, unique_constraint::NULLS_DISTINCT, Value::Bool(v))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ForeignKeyObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub references: Option<Obj>,
    pub column: Vec<Value>,
    pub on_delete: u32,
    pub on_update: u32,
    pub relationship: Option<Obj>,
    pub match_: u32,
    pub deferrable: u32,
}

impl Reflect for ForeignKeyObj {
    fn class(&self) -> ClassId {
        FOREIGN_KEY
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            foreign_key::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            foreign_key::REFERENCES => Some(self.references.map_or(Value::Null, Value::Ref)),
            foreign_key::ON_DELETE => Some(Value::Enum(self.on_delete)),
            foreign_key::ON_UPDATE => Some(Value::Enum(self.on_update)),
            foreign_key::RELATIONSHIP => Some(self.relationship.map_or(Value::Null, Value::Ref)),
            foreign_key::MATCH => Some(Value::Enum(self.match_)),
            foreign_key::DEFERRABLE => Some(Value::Enum(self.deferrable)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            foreign_key::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            foreign_key::REFERENCES => {
                match value {
                    Value::Null => self.references = None,
                    Value::Ref(v) => self.references = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            foreign_key::ON_DELETE => {
                match value {
                    Value::Enum(v) => self.on_delete = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            foreign_key::ON_UPDATE => {
                match value {
                    Value::Enum(v) => self.on_update = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            foreign_key::RELATIONSHIP => {
                match value {
                    Value::Null => self.relationship = None,
                    Value::Ref(v) => self.relationship = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            foreign_key::MATCH => {
                match value {
                    Value::Enum(v) => self.match_ = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            foreign_key::DEFERRABLE => {
                match value {
                    Value::Enum(v) => self.deferrable = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on ForeignKey", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            foreign_key::COLUMN => Some(&self.column),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            foreign_key::COLUMN => Some(&mut self.column),
            _ => None,
        }
    }
}

impl ForeignKeyObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn references(&self) -> Option<Obj> {
        self.references
    }
    pub fn column(&self) -> &[Value] {
        &self.column
    }
    pub fn on_delete(&self) -> u32 {
        self.on_delete
    }
    pub fn on_update(&self) -> u32 {
        self.on_update
    }
    pub fn relationship(&self) -> Option<Obj> {
        self.relationship
    }
    pub fn match_(&self) -> u32 {
        self.match_
    }
    pub fn deferrable(&self) -> u32 {
        self.deferrable
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, foreign_key::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_references(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, foreign_key::REFERENCES, v.map_or(Value::Null, Value::Ref))
    }
    pub fn push_column(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, foreign_key::COLUMN, value)
    }
    pub fn set_on_delete(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, foreign_key::ON_DELETE, Value::Enum(v))
    }
    pub fn set_on_update(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, foreign_key::ON_UPDATE, Value::Enum(v))
    }
    pub fn set_relationship(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, foreign_key::RELATIONSHIP, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_match_(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, foreign_key::MATCH, Value::Enum(v))
    }
    pub fn set_deferrable(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, foreign_key::DEFERRABLE, Value::Enum(v))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CheckConstraintObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub expression: Option<Arc<str>>,
}

impl Reflect for CheckConstraintObj {
    fn class(&self) -> ClassId {
        CHECK_CONSTRAINT
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            check_constraint::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            check_constraint::EXPRESSION => Some(self.expression.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            check_constraint::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            check_constraint::EXPRESSION => {
                match value {
                    Value::Null => self.expression = None,
                    Value::Str(v) => self.expression = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on CheckConstraint", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl CheckConstraintObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn expression(&self) -> Option<&str> {
        self.expression.as_deref()
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, check_constraint::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_expression(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, check_constraint::EXPRESSION, v.map_or(Value::Null, Value::str))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableIndexObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub unique: bool,
    pub column: Vec<Value>,
    pub where_: Option<Arc<str>>,
    pub method: Option<Arc<str>>,
}

impl Reflect for TableIndexObj {
    fn class(&self) -> ClassId {
        TABLE_INDEX
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            table_index::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            table_index::UNIQUE => Some(Value::Bool(self.unique)),
            table_index::WHERE => Some(self.where_.clone().map_or(Value::Null, Value::Str)),
            table_index::METHOD => Some(self.method.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            table_index::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            table_index::UNIQUE => {
                match value {
                    Value::Bool(v) => self.unique = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            table_index::WHERE => {
                match value {
                    Value::Null => self.where_ = None,
                    Value::Str(v) => self.where_ = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            table_index::METHOD => {
                match value {
                    Value::Null => self.method = None,
                    Value::Str(v) => self.method = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on TableIndex", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            table_index::COLUMN => Some(&self.column),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            table_index::COLUMN => Some(&mut self.column),
            _ => None,
        }
    }
}

impl TableIndexObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn unique(&self) -> bool {
        self.unique
    }
    pub fn column(&self) -> &[Value] {
        &self.column
    }
    pub fn where_(&self) -> Option<&str> {
        self.where_.as_deref()
    }
    pub fn method(&self) -> Option<&str> {
        self.method.as_deref()
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, table_index::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_unique(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, table_index::UNIQUE, Value::Bool(v))
    }
    pub fn push_column(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, table_index::COLUMN, value)
    }
    pub fn set_where_(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, table_index::WHERE, v.map_or(Value::Null, Value::str))
    }
    pub fn set_method(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, table_index::METHOD, v.map_or(Value::Null, Value::str))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct IndexColumnObj {
    pub description: Option<Arc<str>>,
    pub attribute: Option<Obj>,
    pub expression: Option<Arc<str>>,
    pub direction: u32,
    pub nulls: u32,
}

impl Reflect for IndexColumnObj {
    fn class(&self) -> ClassId {
        INDEX_COLUMN
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            index_column::ATTRIBUTE => Some(self.attribute.map_or(Value::Null, Value::Ref)),
            index_column::EXPRESSION => Some(self.expression.clone().map_or(Value::Null, Value::Str)),
            index_column::DIRECTION => Some(Value::Enum(self.direction)),
            index_column::NULLS => Some(Value::Enum(self.nulls)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            index_column::ATTRIBUTE => {
                match value {
                    Value::Null => self.attribute = None,
                    Value::Ref(v) => self.attribute = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            index_column::EXPRESSION => {
                match value {
                    Value::Null => self.expression = None,
                    Value::Str(v) => self.expression = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            index_column::DIRECTION => {
                match value {
                    Value::Enum(v) => self.direction = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            index_column::NULLS => {
                match value {
                    Value::Enum(v) => self.nulls = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on IndexColumn", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl IndexColumnObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn attribute(&self) -> Option<Obj> {
        self.attribute
    }
    pub fn expression(&self) -> Option<&str> {
        self.expression.as_deref()
    }
    pub fn direction(&self) -> u32 {
        self.direction
    }
    pub fn nulls(&self) -> u32 {
        self.nulls
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_attribute(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, index_column::ATTRIBUTE, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_expression(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, index_column::EXPRESSION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_direction(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, index_column::DIRECTION, Value::Enum(v))
    }
    pub fn set_nulls(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, index_column::NULLS, Value::Enum(v))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DomainObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub base_type: Option<Arc<str>>,
    pub length: i64,
    pub precision: i64,
    pub scale: i64,
    pub default: Option<Arc<str>>,
    pub not_null: bool,
    pub check: Vec<Value>,
}

impl Reflect for DomainObj {
    fn class(&self) -> ClassId {
        DOMAIN
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            domain::BASE_TYPE => Some(self.base_type.clone().map_or(Value::Null, Value::Str)),
            domain::LENGTH => Some(Value::Int(self.length)),
            domain::PRECISION => Some(Value::Int(self.precision)),
            domain::SCALE => Some(Value::Int(self.scale)),
            domain::DEFAULT => Some(self.default.clone().map_or(Value::Null, Value::Str)),
            domain::NOT_NULL => Some(Value::Bool(self.not_null)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            domain::BASE_TYPE => {
                match value {
                    Value::Null => self.base_type = None,
                    Value::Str(v) => self.base_type = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            domain::LENGTH => {
                match value {
                    Value::Int(v) => self.length = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            domain::PRECISION => {
                match value {
                    Value::Int(v) => self.precision = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            domain::SCALE => {
                match value {
                    Value::Int(v) => self.scale = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            domain::DEFAULT => {
                match value {
                    Value::Null => self.default = None,
                    Value::Str(v) => self.default = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            domain::NOT_NULL => {
                match value {
                    Value::Bool(v) => self.not_null = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Domain", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            domain::CHECK => Some(&self.check),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            domain::CHECK => Some(&mut self.check),
            _ => None,
        }
    }
}

impl DomainObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn base_type(&self) -> Option<&str> {
        self.base_type.as_deref()
    }
    pub fn length(&self) -> i64 {
        self.length
    }
    pub fn precision(&self) -> i64 {
        self.precision
    }
    pub fn scale(&self) -> i64 {
        self.scale
    }
    pub fn default(&self) -> Option<&str> {
        self.default.as_deref()
    }
    pub fn not_null(&self) -> bool {
        self.not_null
    }
    pub fn check(&self) -> &[Value] {
        &self.check
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_base_type(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, domain::BASE_TYPE, v.map_or(Value::Null, Value::str))
    }
    pub fn set_length(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, domain::LENGTH, Value::Int(v))
    }
    pub fn set_precision(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, domain::PRECISION, Value::Int(v))
    }
    pub fn set_scale(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, domain::SCALE, Value::Int(v))
    }
    pub fn set_default(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, domain::DEFAULT, v.map_or(Value::Null, Value::str))
    }
    pub fn set_not_null(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, domain::NOT_NULL, Value::Bool(v))
    }
    pub fn push_check(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, domain::CHECK, value)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DomainCheckObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub expression: Option<Arc<str>>,
}

impl Reflect for DomainCheckObj {
    fn class(&self) -> ClassId {
        DOMAIN_CHECK
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            domain_check::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            domain_check::EXPRESSION => Some(self.expression.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            domain_check::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            domain_check::EXPRESSION => {
                match value {
                    Value::Null => self.expression = None,
                    Value::Str(v) => self.expression = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on DomainCheck", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl DomainCheckObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn expression(&self) -> Option<&str> {
        self.expression.as_deref()
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, domain_check::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_expression(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, domain_check::EXPRESSION, v.map_or(Value::Null, Value::str))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EnumTypeObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub literal: Vec<Value>,
}

impl Reflect for EnumTypeObj {
    fn class(&self) -> ClassId {
        ENUM_TYPE
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on EnumType", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            enum_type::LITERAL => Some(&self.literal),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            enum_type::LITERAL => Some(&mut self.literal),
            _ => None,
        }
    }
}

impl EnumTypeObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn literal(&self) -> &[Value] {
        &self.literal
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn push_literal(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, enum_type::LITERAL, value)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct GeneralizationObj {
    pub description: Option<Arc<str>>,
    pub supertype: Option<Obj>,
    pub subtype: Option<Obj>,
    pub key_relationship: Option<Obj>,
}

impl Reflect for GeneralizationObj {
    fn class(&self) -> ClassId {
        GENERALIZATION
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            generalization::SUPERTYPE => Some(self.supertype.map_or(Value::Null, Value::Ref)),
            generalization::SUBTYPE => Some(self.subtype.map_or(Value::Null, Value::Ref)),
            generalization::KEY_RELATIONSHIP => Some(self.key_relationship.map_or(Value::Null, Value::Ref)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            generalization::SUPERTYPE => {
                match value {
                    Value::Null => self.supertype = None,
                    Value::Ref(v) => self.supertype = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            generalization::SUBTYPE => {
                match value {
                    Value::Null => self.subtype = None,
                    Value::Ref(v) => self.subtype = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            generalization::KEY_RELATIONSHIP => {
                match value {
                    Value::Null => self.key_relationship = None,
                    Value::Ref(v) => self.key_relationship = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Generalization", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl GeneralizationObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn supertype(&self) -> Option<Obj> {
        self.supertype
    }
    pub fn subtype(&self) -> Option<Obj> {
        self.subtype
    }
    pub fn key_relationship(&self) -> Option<Obj> {
        self.key_relationship
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_supertype(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, generalization::SUPERTYPE, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_subtype(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, generalization::SUBTYPE, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_key_relationship(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, generalization::KEY_RELATIONSHIP, v.map_or(Value::Null, Value::Ref))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SequenceObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub start: i64,
    pub increment: i64,
    pub minimum: Option<Arc<str>>,
    pub maximum: Option<Arc<str>>,
    pub cycle: bool,
    pub owned_by: Option<Obj>,
}

impl Default for SequenceObj {
    fn default() -> Self {
        Self { description: None, name: None, start: 1, increment: 1, minimum: None, maximum: None, cycle: false, owned_by: None }
    }
}

impl Reflect for SequenceObj {
    fn class(&self) -> ClassId {
        SEQUENCE
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            sequence::START => Some(Value::Int(self.start)),
            sequence::INCREMENT => Some(Value::Int(self.increment)),
            sequence::MINIMUM => Some(self.minimum.clone().map_or(Value::Null, Value::Str)),
            sequence::MAXIMUM => Some(self.maximum.clone().map_or(Value::Null, Value::Str)),
            sequence::CYCLE => Some(Value::Bool(self.cycle)),
            sequence::OWNED_BY => Some(self.owned_by.map_or(Value::Null, Value::Ref)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            sequence::START => {
                match value {
                    Value::Int(v) => self.start = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            sequence::INCREMENT => {
                match value {
                    Value::Int(v) => self.increment = v,
                    other => return Err(format!("not an integer: {other}")),
                }
                Ok(())
            }
            sequence::MINIMUM => {
                match value {
                    Value::Null => self.minimum = None,
                    Value::Str(v) => self.minimum = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            sequence::MAXIMUM => {
                match value {
                    Value::Null => self.maximum = None,
                    Value::Str(v) => self.maximum = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            sequence::CYCLE => {
                match value {
                    Value::Bool(v) => self.cycle = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            sequence::OWNED_BY => {
                match value {
                    Value::Null => self.owned_by = None,
                    Value::Ref(v) => self.owned_by = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Sequence", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl SequenceObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn start(&self) -> i64 {
        self.start
    }
    pub fn increment(&self) -> i64 {
        self.increment
    }
    pub fn minimum(&self) -> Option<&str> {
        self.minimum.as_deref()
    }
    pub fn maximum(&self) -> Option<&str> {
        self.maximum.as_deref()
    }
    pub fn cycle(&self) -> bool {
        self.cycle
    }
    pub fn owned_by(&self) -> Option<Obj> {
        self.owned_by
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_start(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, sequence::START, Value::Int(v))
    }
    pub fn set_increment(store: &mut Store, obj: Obj, v: i64) -> Result<(), Invalid> {
        store.set(obj, sequence::INCREMENT, Value::Int(v))
    }
    pub fn set_minimum(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, sequence::MINIMUM, v.map_or(Value::Null, Value::str))
    }
    pub fn set_maximum(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, sequence::MAXIMUM, v.map_or(Value::Null, Value::str))
    }
    pub fn set_cycle(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, sequence::CYCLE, Value::Bool(v))
    }
    pub fn set_owned_by(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, sequence::OWNED_BY, v.map_or(Value::Null, Value::Ref))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ViewObj {
    pub description: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub query: Option<Arc<str>>,
    pub materialized: bool,
}

impl Reflect for ViewObj {
    fn class(&self) -> ClassId {
        VIEW
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            element::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            view::QUERY => Some(self.query.clone().map_or(Value::Null, Value::Str)),
            view::MATERIALIZED => Some(Value::Bool(self.materialized)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            element::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            view::QUERY => {
                match value {
                    Value::Null => self.query = None,
                    Value::Str(v) => self.query = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            view::MATERIALIZED => {
                match value {
                    Value::Bool(v) => self.materialized = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on View", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl ViewObj {
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }
    pub fn materialized(&self) -> bool {
        self.materialized
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, element::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_query(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, view::QUERY, v.map_or(Value::Null, Value::str))
    }
    pub fn set_materialized(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, view::MATERIALIZED, Value::Bool(v))
    }
}
