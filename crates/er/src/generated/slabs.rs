use archforge_mof::{ClassId, Reflect, Slabs};

use super::classes::*;
use super::meta::*;

#[derive(Debug, Default, Clone)]
pub struct ErSlabs {
    pub schemas: Vec<SchemaObj>,
    pub entities: Vec<EntityObj>,
    pub attributes: Vec<AttributeObj>,
    pub relationships: Vec<RelationshipObj>,
    pub primary_keys: Vec<PrimaryKeyObj>,
    pub unique_constraints: Vec<UniqueConstraintObj>,
    pub foreign_keys: Vec<ForeignKeyObj>,
    pub check_constraints: Vec<CheckConstraintObj>,
    pub table_indexes: Vec<TableIndexObj>,
    pub index_columns: Vec<IndexColumnObj>,
    pub domains: Vec<DomainObj>,
    pub domain_checks: Vec<DomainCheckObj>,
    pub enum_types: Vec<EnumTypeObj>,
    pub generalizations: Vec<GeneralizationObj>,
    pub sequences: Vec<SequenceObj>,
    pub views: Vec<ViewObj>,
}

fn push<T: Default>(v: &mut Vec<T>) -> Option<u32> {
    let slot = u32::try_from(v.len()).ok()?;
    v.push(T::default());
    Some(slot)
}

fn at<T: Reflect>(v: &[T], slot: u32) -> Option<&dyn Reflect> {
    v.get(slot as usize).map(|o| o as &dyn Reflect)
}

fn at_mut<T: Reflect>(v: &mut [T], slot: u32) -> Option<&mut dyn Reflect> {
    v.get_mut(slot as usize).map(|o| o as &mut dyn Reflect)
}

impl Slabs for ErSlabs {
    fn create(&mut self, class: ClassId) -> Option<u32> {
        match class {
            SCHEMA => push(&mut self.schemas),
            ENTITY => push(&mut self.entities),
            ATTRIBUTE => push(&mut self.attributes),
            RELATIONSHIP => push(&mut self.relationships),
            PRIMARY_KEY => push(&mut self.primary_keys),
            UNIQUE_CONSTRAINT => push(&mut self.unique_constraints),
            FOREIGN_KEY => push(&mut self.foreign_keys),
            CHECK_CONSTRAINT => push(&mut self.check_constraints),
            TABLE_INDEX => push(&mut self.table_indexes),
            INDEX_COLUMN => push(&mut self.index_columns),
            DOMAIN => push(&mut self.domains),
            DOMAIN_CHECK => push(&mut self.domain_checks),
            ENUM_TYPE => push(&mut self.enum_types),
            GENERALIZATION => push(&mut self.generalizations),
            SEQUENCE => push(&mut self.sequences),
            VIEW => push(&mut self.views),
            _ => None,
        }
    }
    fn object(&self, class: ClassId, slot: u32) -> Option<&dyn Reflect> {
        match class {
            SCHEMA => at(&self.schemas, slot),
            ENTITY => at(&self.entities, slot),
            ATTRIBUTE => at(&self.attributes, slot),
            RELATIONSHIP => at(&self.relationships, slot),
            PRIMARY_KEY => at(&self.primary_keys, slot),
            UNIQUE_CONSTRAINT => at(&self.unique_constraints, slot),
            FOREIGN_KEY => at(&self.foreign_keys, slot),
            CHECK_CONSTRAINT => at(&self.check_constraints, slot),
            TABLE_INDEX => at(&self.table_indexes, slot),
            INDEX_COLUMN => at(&self.index_columns, slot),
            DOMAIN => at(&self.domains, slot),
            DOMAIN_CHECK => at(&self.domain_checks, slot),
            ENUM_TYPE => at(&self.enum_types, slot),
            GENERALIZATION => at(&self.generalizations, slot),
            SEQUENCE => at(&self.sequences, slot),
            VIEW => at(&self.views, slot),
            _ => None,
        }
    }
    fn object_mut(&mut self, class: ClassId, slot: u32) -> Option<&mut dyn Reflect> {
        match class {
            SCHEMA => at_mut(&mut self.schemas, slot),
            ENTITY => at_mut(&mut self.entities, slot),
            ATTRIBUTE => at_mut(&mut self.attributes, slot),
            RELATIONSHIP => at_mut(&mut self.relationships, slot),
            PRIMARY_KEY => at_mut(&mut self.primary_keys, slot),
            UNIQUE_CONSTRAINT => at_mut(&mut self.unique_constraints, slot),
            FOREIGN_KEY => at_mut(&mut self.foreign_keys, slot),
            CHECK_CONSTRAINT => at_mut(&mut self.check_constraints, slot),
            TABLE_INDEX => at_mut(&mut self.table_indexes, slot),
            INDEX_COLUMN => at_mut(&mut self.index_columns, slot),
            DOMAIN => at_mut(&mut self.domains, slot),
            DOMAIN_CHECK => at_mut(&mut self.domain_checks, slot),
            ENUM_TYPE => at_mut(&mut self.enum_types, slot),
            GENERALIZATION => at_mut(&mut self.generalizations, slot),
            SEQUENCE => at_mut(&mut self.sequences, slot),
            VIEW => at_mut(&mut self.views, slot),
            _ => None,
        }
    }
    fn bytes(&self) -> usize {
        0usize
            .saturating_add(self.schemas.capacity().saturating_mul(size_of::<SchemaObj>()))
            .saturating_add(self.entities.capacity().saturating_mul(size_of::<EntityObj>()))
            .saturating_add(self.attributes.capacity().saturating_mul(size_of::<AttributeObj>()))
            .saturating_add(self.relationships.capacity().saturating_mul(size_of::<RelationshipObj>()))
            .saturating_add(self.primary_keys.capacity().saturating_mul(size_of::<PrimaryKeyObj>()))
            .saturating_add(self.unique_constraints.capacity().saturating_mul(size_of::<UniqueConstraintObj>()))
            .saturating_add(self.foreign_keys.capacity().saturating_mul(size_of::<ForeignKeyObj>()))
            .saturating_add(self.check_constraints.capacity().saturating_mul(size_of::<CheckConstraintObj>()))
            .saturating_add(self.table_indexes.capacity().saturating_mul(size_of::<TableIndexObj>()))
            .saturating_add(self.index_columns.capacity().saturating_mul(size_of::<IndexColumnObj>()))
            .saturating_add(self.domains.capacity().saturating_mul(size_of::<DomainObj>()))
            .saturating_add(self.domain_checks.capacity().saturating_mul(size_of::<DomainCheckObj>()))
            .saturating_add(self.enum_types.capacity().saturating_mul(size_of::<EnumTypeObj>()))
            .saturating_add(self.generalizations.capacity().saturating_mul(size_of::<GeneralizationObj>()))
            .saturating_add(self.sequences.capacity().saturating_mul(size_of::<SequenceObj>()))
            .saturating_add(self.views.capacity().saturating_mul(size_of::<ViewObj>()))
    }
    fn duplicate(&self) -> Box<dyn Slabs> {
        Box::new(self.clone())
    }
}
