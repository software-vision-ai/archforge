use crate::meta::{ClassId, PropId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table {
    pub name: &'static str,
    pub class: ClassId,
    pub columns: &'static [Column],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    pub name: &'static str,
    pub prop: Option<PropId>,
    pub sql: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Junction {
    pub name: &'static str,
    pub class: ClassId,
    pub prop: PropId,
    pub ordered: bool,
    pub reference: bool,
}
