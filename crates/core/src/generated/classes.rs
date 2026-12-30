#![allow(clippy::too_many_lines)]

use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, PropId, Reflect, Store, Value};

use super::meta::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkKind {
    Trace,
    Realization,
    Persistence,
    Derivation,
    Satisfaction,
    Refinement,
}

impl LinkKind {
    pub const DATA_TYPE: DataId = LINK_KIND;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::Trace),
            1 => Some(Self::Realization),
            2 => Some(Self::Persistence),
            3 => Some(Self::Derivation),
            4 => Some(Self::Satisfaction),
            5 => Some(Self::Refinement),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Realization => "realization",
            Self::Persistence => "persistence",
            Self::Derivation => "derivation",
            Self::Satisfaction => "satisfaction",
            Self::Refinement => "refinement",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillTrigger {
    Modelling,
    Drawing,
    Naming,
    Export,
}

impl SkillTrigger {
    pub const DATA_TYPE: DataId = SKILL_TRIGGER;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::Modelling),
            1 => Some(Self::Drawing),
            2 => Some(Self::Naming),
            3 => Some(Self::Export),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::Modelling => "modelling",
            Self::Drawing => "drawing",
            Self::Naming => "naming",
            Self::Export => "export",
        }
    }
}

use archforge_mof::DataId;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModelObj {
    pub owned_comment: Vec<Value>,
    pub name: Option<Arc<str>>,
    pub member: Vec<Value>,
    pub comment: Vec<Value>,
    pub tag: Vec<Value>,
    pub link: Vec<Value>,
    pub skill: Vec<Value>,
}

impl Reflect for ModelObj {
    fn class(&self) -> ClassId {
        MODEL
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Model", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            element::OWNED_COMMENT => Some(&self.owned_comment),
            model::MEMBER => Some(&self.member),
            model::COMMENT => Some(&self.comment),
            model::TAG => Some(&self.tag),
            model::LINK => Some(&self.link),
            model::SKILL => Some(&self.skill),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            element::OWNED_COMMENT => Some(&mut self.owned_comment),
            model::MEMBER => Some(&mut self.member),
            model::COMMENT => Some(&mut self.comment),
            model::TAG => Some(&mut self.tag),
            model::LINK => Some(&mut self.link),
            model::SKILL => Some(&mut self.skill),
            _ => None,
        }
    }
}

impl ModelObj {
    pub fn owned_comment(&self) -> &[Value] {
        &self.owned_comment
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn member(&self) -> &[Value] {
        &self.member
    }
    pub fn comment(&self) -> &[Value] {
        &self.comment
    }
    pub fn tag(&self) -> &[Value] {
        &self.tag
    }
    pub fn link(&self) -> &[Value] {
        &self.link
    }
    pub fn skill(&self) -> &[Value] {
        &self.skill
    }
    pub fn push_owned_comment(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, element::OWNED_COMMENT, value)
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn push_member(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, model::MEMBER, value)
    }
    pub fn push_comment(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, model::COMMENT, value)
    }
    pub fn push_tag(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, model::TAG, value)
    }
    pub fn push_link(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, model::LINK, value)
    }
    pub fn push_skill(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, model::SKILL, value)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct FolderObj {
    pub owned_comment: Vec<Value>,
    pub name: Option<Arc<str>>,
    pub member: Vec<Value>,
    pub tag: Vec<Value>,
}

impl Reflect for FolderObj {
    fn class(&self) -> ClassId {
        FOLDER
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Folder", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            element::OWNED_COMMENT => Some(&self.owned_comment),
            folder::MEMBER => Some(&self.member),
            folder::TAG => Some(&self.tag),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            element::OWNED_COMMENT => Some(&mut self.owned_comment),
            folder::MEMBER => Some(&mut self.member),
            folder::TAG => Some(&mut self.tag),
            _ => None,
        }
    }
}

impl FolderObj {
    pub fn owned_comment(&self) -> &[Value] {
        &self.owned_comment
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn member(&self) -> &[Value] {
        &self.member
    }
    pub fn tag(&self) -> &[Value] {
        &self.tag
    }
    pub fn push_owned_comment(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, element::OWNED_COMMENT, value)
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn push_member(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, folder::MEMBER, value)
    }
    pub fn push_tag(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, folder::TAG, value)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CommentObj {
    pub owned_comment: Vec<Value>,
    pub body: Option<Arc<str>>,
    pub annotated_element: Vec<Value>,
}

impl Reflect for CommentObj {
    fn class(&self) -> ClassId {
        COMMENT
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            comment::BODY => Some(self.body.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            comment::BODY => {
                match value {
                    Value::Null => self.body = None,
                    Value::Str(v) => self.body = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Comment", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            element::OWNED_COMMENT => Some(&self.owned_comment),
            comment::ANNOTATED_ELEMENT => Some(&self.annotated_element),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            element::OWNED_COMMENT => Some(&mut self.owned_comment),
            comment::ANNOTATED_ELEMENT => Some(&mut self.annotated_element),
            _ => None,
        }
    }
}

impl CommentObj {
    pub fn owned_comment(&self) -> &[Value] {
        &self.owned_comment
    }
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }
    pub fn annotated_element(&self) -> &[Value] {
        &self.annotated_element
    }
    pub fn push_owned_comment(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, element::OWNED_COMMENT, value)
    }
    pub fn set_body(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, comment::BODY, v.map_or(Value::Null, Value::str))
    }
    pub fn push_annotated_element(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, comment::ANNOTATED_ELEMENT, value)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TagObj {
    pub owned_comment: Vec<Value>,
    pub name: Option<Arc<str>>,
    pub value: Option<Arc<str>>,
    pub element: Vec<Value>,
}

impl Reflect for TagObj {
    fn class(&self) -> ClassId {
        TAG
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            tag::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            tag::VALUE => Some(self.value.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            tag::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            tag::VALUE => {
                match value {
                    Value::Null => self.value = None,
                    Value::Str(v) => self.value = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Tag", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            element::OWNED_COMMENT => Some(&self.owned_comment),
            tag::ELEMENT => Some(&self.element),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            element::OWNED_COMMENT => Some(&mut self.owned_comment),
            tag::ELEMENT => Some(&mut self.element),
            _ => None,
        }
    }
}

impl TagObj {
    pub fn owned_comment(&self) -> &[Value] {
        &self.owned_comment
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn value(&self) -> Option<&str> {
        self.value.as_deref()
    }
    pub fn element(&self) -> &[Value] {
        &self.element
    }
    pub fn push_owned_comment(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, element::OWNED_COMMENT, value)
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, tag::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_value(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, tag::VALUE, v.map_or(Value::Null, Value::str))
    }
    pub fn push_element(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, tag::ELEMENT, value)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LinkObj {
    pub owned_comment: Vec<Value>,
    pub kind: u32,
    pub source: Option<Obj>,
    pub target: Option<Obj>,
    pub note: Option<Arc<str>>,
}

impl Reflect for LinkObj {
    fn class(&self) -> ClassId {
        LINK
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            link::KIND => Some(Value::Enum(self.kind)),
            link::SOURCE => Some(self.source.map_or(Value::Null, Value::Ref)),
            link::TARGET => Some(self.target.map_or(Value::Null, Value::Ref)),
            link::NOTE => Some(self.note.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            link::KIND => {
                match value {
                    Value::Enum(v) => self.kind = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            link::SOURCE => {
                match value {
                    Value::Null => self.source = None,
                    Value::Ref(v) => self.source = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            link::TARGET => {
                match value {
                    Value::Null => self.target = None,
                    Value::Ref(v) => self.target = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            link::NOTE => {
                match value {
                    Value::Null => self.note = None,
                    Value::Str(v) => self.note = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Link", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            element::OWNED_COMMENT => Some(&self.owned_comment),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            element::OWNED_COMMENT => Some(&mut self.owned_comment),
            _ => None,
        }
    }
}

impl LinkObj {
    pub fn owned_comment(&self) -> &[Value] {
        &self.owned_comment
    }
    pub fn kind(&self) -> u32 {
        self.kind
    }
    pub fn source(&self) -> Option<Obj> {
        self.source
    }
    pub fn target(&self) -> Option<Obj> {
        self.target
    }
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }
    pub fn push_owned_comment(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, element::OWNED_COMMENT, value)
    }
    pub fn set_kind(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, link::KIND, Value::Enum(v))
    }
    pub fn set_source(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, link::SOURCE, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_target(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, link::TARGET, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_note(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, link::NOTE, v.map_or(Value::Null, Value::str))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SkillObj {
    pub owned_comment: Vec<Value>,
    pub name: Option<Arc<str>>,
    pub description: Option<Arc<str>>,
    pub body: Option<Arc<str>>,
    pub trigger: Vec<Value>,
    pub dialect: Option<Arc<str>>,
    pub subject: Option<Obj>,
    pub applies_to: Option<Arc<str>>,
    pub type_pattern: Option<Arc<str>>,
}

impl Reflect for SkillObj {
    fn class(&self) -> ClassId {
        SKILL
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            named_element::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            skill::DESCRIPTION => Some(self.description.clone().map_or(Value::Null, Value::Str)),
            skill::BODY => Some(self.body.clone().map_or(Value::Null, Value::Str)),
            skill::DIALECT => Some(self.dialect.clone().map_or(Value::Null, Value::Str)),
            skill::SUBJECT => Some(self.subject.map_or(Value::Null, Value::Ref)),
            skill::APPLIES_TO => Some(self.applies_to.clone().map_or(Value::Null, Value::Str)),
            skill::TYPE_PATTERN => Some(self.type_pattern.clone().map_or(Value::Null, Value::Str)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            named_element::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            skill::DESCRIPTION => {
                match value {
                    Value::Null => self.description = None,
                    Value::Str(v) => self.description = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            skill::BODY => {
                match value {
                    Value::Null => self.body = None,
                    Value::Str(v) => self.body = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            skill::DIALECT => {
                match value {
                    Value::Null => self.dialect = None,
                    Value::Str(v) => self.dialect = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            skill::SUBJECT => {
                match value {
                    Value::Null => self.subject = None,
                    Value::Ref(v) => self.subject = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            skill::APPLIES_TO => {
                match value {
                    Value::Null => self.applies_to = None,
                    Value::Str(v) => self.applies_to = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            skill::TYPE_PATTERN => {
                match value {
                    Value::Null => self.type_pattern = None,
                    Value::Str(v) => self.type_pattern = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Skill", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            element::OWNED_COMMENT => Some(&self.owned_comment),
            skill::TRIGGER => Some(&self.trigger),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            element::OWNED_COMMENT => Some(&mut self.owned_comment),
            skill::TRIGGER => Some(&mut self.trigger),
            _ => None,
        }
    }
}

impl SkillObj {
    pub fn owned_comment(&self) -> &[Value] {
        &self.owned_comment
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }
    pub fn trigger(&self) -> &[Value] {
        &self.trigger
    }
    pub fn dialect(&self) -> Option<&str> {
        self.dialect.as_deref()
    }
    pub fn subject(&self) -> Option<Obj> {
        self.subject
    }
    pub fn applies_to(&self) -> Option<&str> {
        self.applies_to.as_deref()
    }
    pub fn type_pattern(&self) -> Option<&str> {
        self.type_pattern.as_deref()
    }
    pub fn push_owned_comment(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, element::OWNED_COMMENT, value)
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, named_element::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_description(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, skill::DESCRIPTION, v.map_or(Value::Null, Value::str))
    }
    pub fn set_body(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, skill::BODY, v.map_or(Value::Null, Value::str))
    }
    pub fn push_trigger(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, skill::TRIGGER, value)
    }
    pub fn set_dialect(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, skill::DIALECT, v.map_or(Value::Null, Value::str))
    }
    pub fn set_subject(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, skill::SUBJECT, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_applies_to(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, skill::APPLIES_TO, v.map_or(Value::Null, Value::str))
    }
    pub fn set_type_pattern(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, skill::TYPE_PATTERN, v.map_or(Value::Null, Value::str))
    }
}
