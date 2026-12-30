#![allow(clippy::too_many_lines, clippy::unreadable_literal)]

use std::sync::{Arc, LazyLock};

use archforge_mof::{Builder, ClassId, DataId, DataKind, MetaError, Metamodel, PropId, PropertySpec, TypeRef, Value};

pub const INDEX: u16 = 5;
pub const URI: &str = "archforge:diagram";
pub const VERSION: &str = "1";
pub const CONTENT_HASH: &str = "525bff3bbdfa9a8c";

pub const BOOLEAN: DataId = DataId::new(INDEX, 0);
pub const INTEGER: DataId = DataId::new(INDEX, 1);
pub const REAL: DataId = DataId::new(INDEX, 2);
pub const STRING: DataId = DataId::new(INDEX, 3);
pub const UNLIMITED_NATURAL: DataId = DataId::new(INDEX, 4);
pub const LABEL_PLACE: DataId = DataId::new(INDEX, 5);
pub const ROUTING: DataId = DataId::new(INDEX, 6);

pub const ELEMENT: ClassId = ClassId::new(INDEX, 0);
pub const DIAGRAM: ClassId = ClassId::new(INDEX, 1);
pub const VIEW: ClassId = ClassId::new(INDEX, 2);
pub const NODE: ClassId = ClassId::new(INDEX, 3);
pub const EDGE: ClassId = ClassId::new(INDEX, 4);
pub const POINT: ClassId = ClassId::new(INDEX, 5);
pub const LABEL: ClassId = ClassId::new(INDEX, 6);
pub const STYLE: ClassId = ClassId::new(INDEX, 7);
pub const DEFAULT_DIAGRAM_BINDING: ClassId = ClassId::new(INDEX, 8);

pub mod element {
    use super::INDEX;
    use super::PropId;
    pub const OWNED_ELEMENT: PropId = PropId::new(INDEX, 0);
}
pub mod diagram {
    use super::INDEX;
    use super::PropId;
    pub const KIND: PropId = PropId::new(INDEX, 1);
    pub const NAME: PropId = PropId::new(INDEX, 2);
    pub const ELEMENT: PropId = PropId::new(INDEX, 3);
    pub const NODE: PropId = PropId::new(INDEX, 4);
    pub const EDGE: PropId = PropId::new(INDEX, 5);
    pub const STYLE: PropId = PropId::new(INDEX, 6);
}
pub mod node {
    use super::INDEX;
    use super::PropId;
    pub const ELEMENT: PropId = PropId::new(INDEX, 7);
    pub const KIND: PropId = PropId::new(INDEX, 8);
    pub const TEXT: PropId = PropId::new(INDEX, 9);
    pub const X: PropId = PropId::new(INDEX, 10);
    pub const Y: PropId = PropId::new(INDEX, 11);
    pub const WIDTH: PropId = PropId::new(INDEX, 12);
    pub const HEIGHT: PropId = PropId::new(INDEX, 13);
    pub const CHILD: PropId = PropId::new(INDEX, 14);
    pub const STYLE: PropId = PropId::new(INDEX, 15);
}
pub mod edge {
    use super::INDEX;
    use super::PropId;
    pub const ELEMENT: PropId = PropId::new(INDEX, 16);
    pub const SOURCE: PropId = PropId::new(INDEX, 17);
    pub const TARGET: PropId = PropId::new(INDEX, 18);
    pub const WAYPOINT: PropId = PropId::new(INDEX, 19);
    pub const LABEL: PropId = PropId::new(INDEX, 20);
    pub const STYLE: PropId = PropId::new(INDEX, 21);
}
pub mod point {
    use super::INDEX;
    use super::PropId;
    pub const X: PropId = PropId::new(INDEX, 22);
    pub const Y: PropId = PropId::new(INDEX, 23);
}
pub mod label {
    use super::INDEX;
    use super::PropId;
    pub const KIND: PropId = PropId::new(INDEX, 24);
    pub const AT: PropId = PropId::new(INDEX, 25);
    pub const DX: PropId = PropId::new(INDEX, 26);
    pub const DY: PropId = PropId::new(INDEX, 27);
}
pub mod style {
    use super::INDEX;
    use super::PropId;
    pub const NAME: PropId = PropId::new(INDEX, 28);
    pub const FILL: PropId = PropId::new(INDEX, 29);
    pub const STROKE: PropId = PropId::new(INDEX, 30);
    pub const TEXT: PropId = PropId::new(INDEX, 31);
    pub const LINE: PropId = PropId::new(INDEX, 32);
    pub const ROUTING: PropId = PropId::new(INDEX, 33);
    pub const AVOID: PropId = PropId::new(INDEX, 34);
}
pub mod default_diagram_binding {
    use super::INDEX;
    use super::PropId;
    pub const OWNER_ELEMENT: PropId = PropId::new(INDEX, 35);
    pub const DEFAULT_DIAGRAM: PropId = PropId::new(INDEX, 36);
}

fn build() -> Result<Arc<Metamodel>, MetaError> {
    let mut b = Builder::new(INDEX, URI, "diagram", VERSION, CONTENT_HASH);
    b.data_type("Boolean", DataKind::Boolean, "")?;
    b.data_type("Integer", DataKind::Integer, "")?;
    b.data_type("Real", DataKind::Real, "")?;
    b.data_type("String", DataKind::String, "")?;
    b.data_type("UnlimitedNatural", DataKind::UnlimitedNatural, "")?;
    b.data_type("LabelPlace", DataKind::Enumeration(vec!["source".into(), "middle".into(), "target".into()]), "")?;
    b.data_type("Routing", DataKind::Enumeration(vec!["asDiagram".into(), "straight".into(), "rightAngled".into(), "curved".into()]), "")?;
    b.class("Element", true, &[], "")?;
    b.class("Diagram", false, &[ELEMENT], "")?;
    b.class("View", true, &[ELEMENT], "")?;
    b.class("Node", false, &[VIEW], "")?;
    b.class("Edge", false, &[VIEW], "")?;
    b.class("Point", false, &[ELEMENT], "")?;
    b.class("Label", false, &[ELEMENT], "")?;
    b.class("Style", false, &[ELEMENT], "")?;
    b.class("DefaultDiagramBinding", false, &[ELEMENT], "")?;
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
        name: "kind",
        owner: DIAGRAM,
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
        name: "name",
        owner: DIAGRAM,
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
        name: "element",
        owner: DIAGRAM,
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
        name: "node",
        owner: DIAGRAM,
        ty: TypeRef::Class(NODE),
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
        name: "edge",
        owner: DIAGRAM,
        ty: TypeRef::Class(EDGE),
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
        name: "style",
        owner: DIAGRAM,
        ty: TypeRef::Class(STYLE),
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
        name: "element",
        owner: NODE,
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
        name: "kind",
        owner: NODE,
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
        name: "text",
        owner: NODE,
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
        name: "x",
        owner: NODE,
        ty: TypeRef::Data(REAL),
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
        name: "y",
        owner: NODE,
        ty: TypeRef::Data(REAL),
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
        name: "width",
        owner: NODE,
        ty: TypeRef::Data(REAL),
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
        name: "height",
        owner: NODE,
        ty: TypeRef::Data(REAL),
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
        name: "child",
        owner: NODE,
        ty: TypeRef::Class(NODE),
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
        name: "style",
        owner: NODE,
        ty: TypeRef::Class(STYLE),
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
        name: "element",
        owner: EDGE,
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
        name: "source",
        owner: EDGE,
        ty: TypeRef::Class(VIEW),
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
        owner: EDGE,
        ty: TypeRef::Class(VIEW),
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
        name: "waypoint",
        owner: EDGE,
        ty: TypeRef::Class(POINT),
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
        name: "label",
        owner: EDGE,
        ty: TypeRef::Class(LABEL),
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
        name: "style",
        owner: EDGE,
        ty: TypeRef::Class(STYLE),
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
        name: "x",
        owner: POINT,
        ty: TypeRef::Data(REAL),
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
        name: "y",
        owner: POINT,
        ty: TypeRef::Data(REAL),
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
        name: "kind",
        owner: LABEL,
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
        name: "at",
        owner: LABEL,
        ty: TypeRef::Data(LABEL_PLACE),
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
        name: "dx",
        owner: LABEL,
        ty: TypeRef::Data(REAL),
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
        name: "dy",
        owner: LABEL,
        ty: TypeRef::Data(REAL),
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
        name: "name",
        owner: STYLE,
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
        name: "fill",
        owner: STYLE,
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
        name: "stroke",
        owner: STYLE,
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
        name: "text",
        owner: STYLE,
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
        name: "line",
        owner: STYLE,
        ty: TypeRef::Data(REAL),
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
        name: "routing",
        owner: STYLE,
        ty: TypeRef::Data(ROUTING),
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
        name: "avoid",
        owner: STYLE,
        ty: TypeRef::Data(BOOLEAN),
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
        name: "ownerElement",
        owner: DEFAULT_DIAGRAM_BINDING,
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
        name: "defaultDiagram",
        owner: DEFAULT_DIAGRAM_BINDING,
        ty: TypeRef::Class(DIAGRAM),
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
    Ok(b.finish())
}

static METAMODEL: LazyLock<Result<Arc<Metamodel>, MetaError>> = LazyLock::new(build);

pub fn metamodel() -> Result<Arc<Metamodel>, MetaError> {
    METAMODEL.clone()
}
