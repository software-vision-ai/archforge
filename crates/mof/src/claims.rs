use crate::meta::{ClassId, PropId};
use crate::store::NameKind;

#[derive(Debug, Clone, Default)]
pub struct Claims {
    pub names: Vec<(ClassId, NameKind)>,
    pub elements: Vec<Claim>,
    pub entries: Vec<Listed>,
    pub rests: Vec<Rest>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Claim {
    pub of: &'static str,
    pub classes: &'static [ClassId],
    pub key: &'static [Key],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Owner,
    Within(ClassId),
    OwnerOf(ClassId),
    Name,
    One(PropId),
    OneOrNone(PropId),
    Pair(PropId, PropId),
    Through { through: PropId, at: ClassId, then: PropId, is: ClassId },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    pub of: &'static str,
    pub class: ClassId,
    pub mark: PropId,
    pub value: &'static str,
    pub list: PropId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    Owner { class: ClassId, names: &'static [&'static str], on: &'static [ClassId] },
    Through { class: ClassId, through: PropId, at: ClassId, then: PropId, on: &'static [ClassId] },
}

impl Rest {
    pub fn class(&self) -> ClassId {
        let (Rest::Owner { class, .. } | Rest::Through { class, .. }) = self;
        *class
    }

    pub fn on(&self) -> &'static [ClassId] {
        let (Rest::Owner { on, .. } | Rest::Through { on, .. }) = self;
        on
    }
}
