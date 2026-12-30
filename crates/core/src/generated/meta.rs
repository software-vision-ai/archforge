#![allow(clippy::too_many_lines, clippy::unreadable_literal)]

use std::sync::{Arc, LazyLock};

use archforge_mof::{Builder, ClassId, DataId, DataKind, MetaError, Metamodel, PropId, PropertySpec, TypeRef, Value};

pub const INDEX: u16 = 1;
pub const URI: &str = "archforge:core";
pub const VERSION: &str = "1";
pub const CONTENT_HASH: &str = "62084e3985074cb0";

pub const BOOLEAN: DataId = DataId::new(INDEX, 0);
pub const INTEGER: DataId = DataId::new(INDEX, 1);
pub const REAL: DataId = DataId::new(INDEX, 2);
pub const STRING: DataId = DataId::new(INDEX, 3);
pub const UNLIMITED_NATURAL: DataId = DataId::new(INDEX, 4);
pub const LINK_KIND: DataId = DataId::new(INDEX, 5);
pub const SKILL_TRIGGER: DataId = DataId::new(INDEX, 6);

pub const ELEMENT: ClassId = ClassId::new(INDEX, 0);
pub const NAMED_ELEMENT: ClassId = ClassId::new(INDEX, 1);
pub const MODEL: ClassId = ClassId::new(INDEX, 2);
pub const FOLDER: ClassId = ClassId::new(INDEX, 3);
pub const COMMENT: ClassId = ClassId::new(INDEX, 4);
pub const TAG: ClassId = ClassId::new(INDEX, 5);
pub const LINK: ClassId = ClassId::new(INDEX, 6);
pub const SKILL: ClassId = ClassId::new(INDEX, 7);

pub mod element {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_ELEMENT: PropId = PropId::new(INDEX, 0);
    pub const OWNED_COMMENT: PropId = PropId::new(INDEX, 1);
}
pub mod named_element {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 2);
}
pub mod model {
    use super::INDEX;
    use super::PropId;
    pub const MEMBER: PropId = PropId::new(INDEX, 3);
    pub const COMMENT: PropId = PropId::new(INDEX, 4);
    pub const TAG: PropId = PropId::new(INDEX, 5);
    pub const LINK: PropId = PropId::new(INDEX, 6);
    pub const SKILL: PropId = PropId::new(INDEX, 7);
}
pub mod folder {
    use super::INDEX;
    use super::PropId;
    pub const MEMBER: PropId = PropId::new(INDEX, 8);
    pub const TAG: PropId = PropId::new(INDEX, 9);
}
pub mod comment {
    use super::INDEX;
    use super::PropId;
    pub const BODY: PropId = PropId::new(INDEX, 10);
    pub const ANNOTATED_ELEMENT: PropId = PropId::new(INDEX, 11);
}
pub mod tag {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 12);
    pub const VALUE: PropId = PropId::new(INDEX, 13);
    pub const ELEMENT: PropId = PropId::new(INDEX, 14);
}
pub mod link {
    use super::INDEX;
    use super::PropId;
    pub const KIND: PropId = PropId::new(INDEX, 15);
    pub const SOURCE: PropId = PropId::new(INDEX, 16);
    pub const TARGET: PropId = PropId::new(INDEX, 17);
    pub const NOTE: PropId = PropId::new(INDEX, 18);
}
pub mod skill {
    use super::INDEX;
    use super::PropId;
    pub const DESCRIPTION: PropId = PropId::new(INDEX, 19);
    pub const BODY: PropId = PropId::new(INDEX, 20);
    pub const TRIGGER: PropId = PropId::new(INDEX, 21);
    pub const DIALECT: PropId = PropId::new(INDEX, 22);
    pub const SUBJECT: PropId = PropId::new(INDEX, 23);
    pub const APPLIES_TO: PropId = PropId::new(INDEX, 24);
    pub const TYPE_PATTERN: PropId = PropId::new(INDEX, 25);
}

fn build() -> Result<Arc<Metamodel>, MetaError> {
    let mut b = Builder::new(INDEX, URI, "core", VERSION, CONTENT_HASH);
    b.data_type("Boolean", DataKind::Boolean, "")?;
    b.data_type("Integer", DataKind::Integer, "")?;
    b.data_type("Real", DataKind::Real, "")?;
    b.data_type("String", DataKind::String, "")?;
    b.data_type("UnlimitedNatural", DataKind::UnlimitedNatural, "")?;
    b.data_type(
        "LinkKind",
        DataKind::Enumeration(vec![
            "trace".into(),
            "realization".into(),
            "persistence".into(),
            "derivation".into(),
            "satisfaction".into(),
            "refinement".into(),
        ]),
        "",
    )?;
    b.data_type("SkillTrigger", DataKind::Enumeration(vec!["modelling".into(), "drawing".into(), "naming".into(), "export".into()]), "")?;
    b.class("Element", true, &[], "")?;
    b.class("NamedElement", true, &[ELEMENT], "")?;
    b.class("Model", false, &[NAMED_ELEMENT], "")?;
    b.class("Folder", false, &[NAMED_ELEMENT], "")?;
    b.class("Comment", false, &[ELEMENT], "")?;
    b.class("Tag", false, &[ELEMENT], "")?;
    b.class("Link", false, &[ELEMENT], "")?;
    b.class("Skill", false, &[NAMED_ELEMENT], "")?;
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
        name: "ownedComment",
        owner: ELEMENT,
        ty: TypeRef::Class(COMMENT),
        lower: 0,
        upper: None,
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
        name: "name",
        owner: NAMED_ELEMENT,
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
        name: "member",
        owner: MODEL,
        ty: TypeRef::Any,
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
        name: "comment",
        owner: MODEL,
        ty: TypeRef::Class(COMMENT),
        lower: 0,
        upper: None,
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
        name: "tag",
        owner: MODEL,
        ty: TypeRef::Class(TAG),
        lower: 0,
        upper: None,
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
        name: "link",
        owner: MODEL,
        ty: TypeRef::Class(LINK),
        lower: 0,
        upper: None,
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
        name: "skill",
        owner: MODEL,
        ty: TypeRef::Class(SKILL),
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
        name: "member",
        owner: FOLDER,
        ty: TypeRef::Any,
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
        name: "tag",
        owner: FOLDER,
        ty: TypeRef::Class(TAG),
        lower: 0,
        upper: None,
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
        name: "body",
        owner: COMMENT,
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
        name: "annotatedElement",
        owner: COMMENT,
        ty: TypeRef::Any,
        lower: 0,
        upper: None,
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
        owner: TAG,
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
        name: "value",
        owner: TAG,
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
        name: "element",
        owner: TAG,
        ty: TypeRef::Any,
        lower: 0,
        upper: None,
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
        name: "kind",
        owner: LINK,
        ty: TypeRef::Data(LINK_KIND),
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
        name: "source",
        owner: LINK,
        ty: TypeRef::Any,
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
        name: "target",
        owner: LINK,
        ty: TypeRef::Any,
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
        name: "note",
        owner: LINK,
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
        name: "description",
        owner: SKILL,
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
        name: "body",
        owner: SKILL,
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
        name: "trigger",
        owner: SKILL,
        ty: TypeRef::Data(SKILL_TRIGGER),
        lower: 0,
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
        name: "dialect",
        owner: SKILL,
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
        name: "subject",
        owner: SKILL,
        ty: TypeRef::Any,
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
        name: "appliesTo",
        owner: SKILL,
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
        name: "typePattern",
        owner: SKILL,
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
    Ok(b.finish())
}

static METAMODEL: LazyLock<Result<Arc<Metamodel>, MetaError>> = LazyLock::new(build);

pub fn metamodel() -> Result<Arc<Metamodel>, MetaError> {
    METAMODEL.clone()
}
