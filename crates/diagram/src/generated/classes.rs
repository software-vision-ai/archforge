#![allow(clippy::too_many_lines)]

use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, PropId, Reflect, Store, Value};

use super::meta::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelPlace {
    Source,
    Middle,
    Target,
}

impl LabelPlace {
    pub const DATA_TYPE: DataId = LABEL_PLACE;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::Source),
            1 => Some(Self::Middle),
            2 => Some(Self::Target),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Middle => "middle",
            Self::Target => "target",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routing {
    AsDiagram,
    Straight,
    RightAngled,
    Curved,
}

impl Routing {
    pub const DATA_TYPE: DataId = ROUTING;
    pub fn from_index(i: u32) -> Option<Self> {
        match i {
            0 => Some(Self::AsDiagram),
            1 => Some(Self::Straight),
            2 => Some(Self::RightAngled),
            3 => Some(Self::Curved),
            _ => None,
        }
    }
    pub fn index(self) -> u32 {
        self as u32
    }
    pub fn literal(self) -> &'static str {
        match self {
            Self::AsDiagram => "asDiagram",
            Self::Straight => "straight",
            Self::RightAngled => "rightAngled",
            Self::Curved => "curved",
        }
    }
}

use archforge_mof::DataId;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DiagramObj {
    pub kind: Option<Arc<str>>,
    pub name: Option<Arc<str>>,
    pub element: Option<Obj>,
    pub node: Vec<Value>,
    pub edge: Vec<Value>,
    pub style: Option<Obj>,
}

impl Reflect for DiagramObj {
    fn class(&self) -> ClassId {
        DIAGRAM
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            diagram::KIND => Some(self.kind.clone().map_or(Value::Null, Value::Str)),
            diagram::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            diagram::ELEMENT => Some(self.element.map_or(Value::Null, Value::Ref)),
            diagram::STYLE => Some(self.style.map_or(Value::Null, Value::Ref)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            diagram::KIND => {
                match value {
                    Value::Null => self.kind = None,
                    Value::Str(v) => self.kind = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            diagram::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            diagram::ELEMENT => {
                match value {
                    Value::Null => self.element = None,
                    Value::Ref(v) => self.element = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            diagram::STYLE => {
                match value {
                    Value::Null => self.style = None,
                    Value::Ref(v) => self.style = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Diagram", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            diagram::NODE => Some(&self.node),
            diagram::EDGE => Some(&self.edge),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            diagram::NODE => Some(&mut self.node),
            diagram::EDGE => Some(&mut self.edge),
            _ => None,
        }
    }
}

impl DiagramObj {
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn element(&self) -> Option<Obj> {
        self.element
    }
    pub fn node(&self) -> &[Value] {
        &self.node
    }
    pub fn edge(&self) -> &[Value] {
        &self.edge
    }
    pub fn style(&self) -> Option<Obj> {
        self.style
    }
    pub fn set_kind(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, diagram::KIND, v.map_or(Value::Null, Value::str))
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, diagram::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_element(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, diagram::ELEMENT, v.map_or(Value::Null, Value::Ref))
    }
    pub fn push_node(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, diagram::NODE, value)
    }
    pub fn push_edge(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, diagram::EDGE, value)
    }
    pub fn set_style(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, diagram::STYLE, v.map_or(Value::Null, Value::Ref))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeObj {
    pub element: Option<Obj>,
    pub kind: Option<Arc<str>>,
    pub text: Option<Arc<str>>,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub child: Vec<Value>,
    pub style: Option<Obj>,
}

impl Reflect for NodeObj {
    fn class(&self) -> ClassId {
        NODE
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            node::ELEMENT => Some(self.element.map_or(Value::Null, Value::Ref)),
            node::KIND => Some(self.kind.clone().map_or(Value::Null, Value::Str)),
            node::TEXT => Some(self.text.clone().map_or(Value::Null, Value::Str)),
            node::X => Some(Value::Real(self.x)),
            node::Y => Some(Value::Real(self.y)),
            node::WIDTH => Some(Value::Real(self.width)),
            node::HEIGHT => Some(Value::Real(self.height)),
            node::STYLE => Some(self.style.map_or(Value::Null, Value::Ref)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            node::ELEMENT => {
                match value {
                    Value::Null => self.element = None,
                    Value::Ref(v) => self.element = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            node::KIND => {
                match value {
                    Value::Null => self.kind = None,
                    Value::Str(v) => self.kind = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            node::TEXT => {
                match value {
                    Value::Null => self.text = None,
                    Value::Str(v) => self.text = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            node::X => {
                match value {
                    Value::Real(v) => self.x = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            node::Y => {
                match value {
                    Value::Real(v) => self.y = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            node::WIDTH => {
                match value {
                    Value::Real(v) => self.width = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            node::HEIGHT => {
                match value {
                    Value::Real(v) => self.height = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            node::STYLE => {
                match value {
                    Value::Null => self.style = None,
                    Value::Ref(v) => self.style = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Node", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            node::CHILD => Some(&self.child),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            node::CHILD => Some(&mut self.child),
            _ => None,
        }
    }
}

impl NodeObj {
    pub fn element(&self) -> Option<Obj> {
        self.element
    }
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }
    pub fn x(&self) -> f64 {
        self.x
    }
    pub fn y(&self) -> f64 {
        self.y
    }
    pub fn width(&self) -> f64 {
        self.width
    }
    pub fn height(&self) -> f64 {
        self.height
    }
    pub fn child(&self) -> &[Value] {
        &self.child
    }
    pub fn style(&self) -> Option<Obj> {
        self.style
    }
    pub fn set_element(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, node::ELEMENT, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_kind(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, node::KIND, v.map_or(Value::Null, Value::str))
    }
    pub fn set_text(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, node::TEXT, v.map_or(Value::Null, Value::str))
    }
    pub fn set_x(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, node::X, Value::Real(v))
    }
    pub fn set_y(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, node::Y, Value::Real(v))
    }
    pub fn set_width(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, node::WIDTH, Value::Real(v))
    }
    pub fn set_height(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, node::HEIGHT, Value::Real(v))
    }
    pub fn push_child(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, node::CHILD, value)
    }
    pub fn set_style(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, node::STYLE, v.map_or(Value::Null, Value::Ref))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EdgeObj {
    pub element: Option<Obj>,
    pub source: Option<Obj>,
    pub target: Option<Obj>,
    pub waypoint: Vec<Value>,
    pub label: Vec<Value>,
    pub style: Option<Obj>,
}

impl Reflect for EdgeObj {
    fn class(&self) -> ClassId {
        EDGE
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            edge::ELEMENT => Some(self.element.map_or(Value::Null, Value::Ref)),
            edge::SOURCE => Some(self.source.map_or(Value::Null, Value::Ref)),
            edge::TARGET => Some(self.target.map_or(Value::Null, Value::Ref)),
            edge::STYLE => Some(self.style.map_or(Value::Null, Value::Ref)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            edge::ELEMENT => {
                match value {
                    Value::Null => self.element = None,
                    Value::Ref(v) => self.element = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            edge::SOURCE => {
                match value {
                    Value::Null => self.source = None,
                    Value::Ref(v) => self.source = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            edge::TARGET => {
                match value {
                    Value::Null => self.target = None,
                    Value::Ref(v) => self.target = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            edge::STYLE => {
                match value {
                    Value::Null => self.style = None,
                    Value::Ref(v) => self.style = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Edge", prop.0)),
        }
    }
    fn list(&self, prop: PropId) -> Option<&[Value]> {
        match prop {
            edge::WAYPOINT => Some(&self.waypoint),
            edge::LABEL => Some(&self.label),
            _ => None,
        }
    }
    fn list_mut(&mut self, prop: PropId) -> Option<&mut Vec<Value>> {
        match prop {
            edge::WAYPOINT => Some(&mut self.waypoint),
            edge::LABEL => Some(&mut self.label),
            _ => None,
        }
    }
}

impl EdgeObj {
    pub fn element(&self) -> Option<Obj> {
        self.element
    }
    pub fn source(&self) -> Option<Obj> {
        self.source
    }
    pub fn target(&self) -> Option<Obj> {
        self.target
    }
    pub fn waypoint(&self) -> &[Value] {
        &self.waypoint
    }
    pub fn label(&self) -> &[Value] {
        &self.label
    }
    pub fn style(&self) -> Option<Obj> {
        self.style
    }
    pub fn set_element(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, edge::ELEMENT, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_source(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, edge::SOURCE, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_target(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, edge::TARGET, v.map_or(Value::Null, Value::Ref))
    }
    pub fn push_waypoint(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, edge::WAYPOINT, value)
    }
    pub fn push_label(store: &mut Store, obj: Obj, value: Value) -> Result<u32, Invalid> {
        store.push(obj, edge::LABEL, value)
    }
    pub fn set_style(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, edge::STYLE, v.map_or(Value::Null, Value::Ref))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PointObj {
    pub x: f64,
    pub y: f64,
}

impl Reflect for PointObj {
    fn class(&self) -> ClassId {
        POINT
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            point::X => Some(Value::Real(self.x)),
            point::Y => Some(Value::Real(self.y)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            point::X => {
                match value {
                    Value::Real(v) => self.x = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            point::Y => {
                match value {
                    Value::Real(v) => self.y = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Point", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl PointObj {
    pub fn x(&self) -> f64 {
        self.x
    }
    pub fn y(&self) -> f64 {
        self.y
    }
    pub fn set_x(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, point::X, Value::Real(v))
    }
    pub fn set_y(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, point::Y, Value::Real(v))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LabelObj {
    pub kind: Option<Arc<str>>,
    pub at: u32,
    pub dx: f64,
    pub dy: f64,
}

impl Default for LabelObj {
    fn default() -> Self {
        Self { kind: None, at: 1, dx: 0.0, dy: 0.0 }
    }
}

impl Reflect for LabelObj {
    fn class(&self) -> ClassId {
        LABEL
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            label::KIND => Some(self.kind.clone().map_or(Value::Null, Value::Str)),
            label::AT => Some(Value::Enum(self.at)),
            label::DX => Some(Value::Real(self.dx)),
            label::DY => Some(Value::Real(self.dy)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            label::KIND => {
                match value {
                    Value::Null => self.kind = None,
                    Value::Str(v) => self.kind = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            label::AT => {
                match value {
                    Value::Enum(v) => self.at = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            label::DX => {
                match value {
                    Value::Real(v) => self.dx = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            label::DY => {
                match value {
                    Value::Real(v) => self.dy = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Label", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl LabelObj {
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }
    pub fn at(&self) -> u32 {
        self.at
    }
    pub fn dx(&self) -> f64 {
        self.dx
    }
    pub fn dy(&self) -> f64 {
        self.dy
    }
    pub fn set_kind(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, label::KIND, v.map_or(Value::Null, Value::str))
    }
    pub fn set_at(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, label::AT, Value::Enum(v))
    }
    pub fn set_dx(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, label::DX, Value::Real(v))
    }
    pub fn set_dy(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, label::DY, Value::Real(v))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StyleObj {
    pub name: Option<Arc<str>>,
    pub fill: Option<Arc<str>>,
    pub stroke: Option<Arc<str>>,
    pub text: Option<Arc<str>>,
    pub line: f64,
    pub routing: u32,
    pub avoid: bool,
}

impl Reflect for StyleObj {
    fn class(&self) -> ClassId {
        STYLE
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            style::NAME => Some(self.name.clone().map_or(Value::Null, Value::Str)),
            style::FILL => Some(self.fill.clone().map_or(Value::Null, Value::Str)),
            style::STROKE => Some(self.stroke.clone().map_or(Value::Null, Value::Str)),
            style::TEXT => Some(self.text.clone().map_or(Value::Null, Value::Str)),
            style::LINE => Some(Value::Real(self.line)),
            style::ROUTING => Some(Value::Enum(self.routing)),
            style::AVOID => Some(Value::Bool(self.avoid)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            style::NAME => {
                match value {
                    Value::Null => self.name = None,
                    Value::Str(v) => self.name = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            style::FILL => {
                match value {
                    Value::Null => self.fill = None,
                    Value::Str(v) => self.fill = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            style::STROKE => {
                match value {
                    Value::Null => self.stroke = None,
                    Value::Str(v) => self.stroke = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            style::TEXT => {
                match value {
                    Value::Null => self.text = None,
                    Value::Str(v) => self.text = Some(v),
                    other => return Err(format!("not a string: {other}")),
                }
                Ok(())
            }
            style::LINE => {
                match value {
                    Value::Real(v) => self.line = v,
                    other => return Err(format!("not a real: {other}")),
                }
                Ok(())
            }
            style::ROUTING => {
                match value {
                    Value::Enum(v) => self.routing = v,
                    other => return Err(format!("not a literal: {other}")),
                }
                Ok(())
            }
            style::AVOID => {
                match value {
                    Value::Bool(v) => self.avoid = v,
                    other => return Err(format!("not a boolean: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on Style", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl StyleObj {
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
    pub fn fill(&self) -> Option<&str> {
        self.fill.as_deref()
    }
    pub fn stroke(&self) -> Option<&str> {
        self.stroke.as_deref()
    }
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }
    pub fn line(&self) -> f64 {
        self.line
    }
    pub fn routing(&self) -> u32 {
        self.routing
    }
    pub fn avoid(&self) -> bool {
        self.avoid
    }
    pub fn set_name(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, style::NAME, v.map_or(Value::Null, Value::str))
    }
    pub fn set_fill(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, style::FILL, v.map_or(Value::Null, Value::str))
    }
    pub fn set_stroke(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, style::STROKE, v.map_or(Value::Null, Value::str))
    }
    pub fn set_text(store: &mut Store, obj: Obj, v: Option<&str>) -> Result<(), Invalid> {
        store.set(obj, style::TEXT, v.map_or(Value::Null, Value::str))
    }
    pub fn set_line(store: &mut Store, obj: Obj, v: f64) -> Result<(), Invalid> {
        store.set(obj, style::LINE, Value::Real(v))
    }
    pub fn set_routing(store: &mut Store, obj: Obj, v: u32) -> Result<(), Invalid> {
        store.set(obj, style::ROUTING, Value::Enum(v))
    }
    pub fn set_avoid(store: &mut Store, obj: Obj, v: bool) -> Result<(), Invalid> {
        store.set(obj, style::AVOID, Value::Bool(v))
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DefaultDiagramBindingObj {
    pub owner_element: Option<Obj>,
    pub default_diagram: Option<Obj>,
}

impl Reflect for DefaultDiagramBindingObj {
    fn class(&self) -> ClassId {
        DEFAULT_DIAGRAM_BINDING
    }
    fn get(&self, prop: PropId) -> Option<Value> {
        match prop {
            default_diagram_binding::OWNER_ELEMENT => Some(self.owner_element.map_or(Value::Null, Value::Ref)),
            default_diagram_binding::DEFAULT_DIAGRAM => Some(self.default_diagram.map_or(Value::Null, Value::Ref)),
            _ => None,
        }
    }
    fn set(&mut self, prop: PropId, value: Value) -> Result<(), String> {
        match prop {
            default_diagram_binding::OWNER_ELEMENT => {
                match value {
                    Value::Null => self.owner_element = None,
                    Value::Ref(v) => self.owner_element = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            default_diagram_binding::DEFAULT_DIAGRAM => {
                match value {
                    Value::Null => self.default_diagram = None,
                    Value::Ref(v) => self.default_diagram = Some(v),
                    other => return Err(format!("not a reference: {other}")),
                }
                Ok(())
            }
            _ => Err(format!("no single-valued property {} on DefaultDiagramBinding", prop.0)),
        }
    }
    fn list(&self, _prop: PropId) -> Option<&[Value]> {
        None
    }
    fn list_mut(&mut self, _prop: PropId) -> Option<&mut Vec<Value>> {
        None
    }
}

impl DefaultDiagramBindingObj {
    pub fn owner_element(&self) -> Option<Obj> {
        self.owner_element
    }
    pub fn default_diagram(&self) -> Option<Obj> {
        self.default_diagram
    }
    pub fn set_owner_element(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, default_diagram_binding::OWNER_ELEMENT, v.map_or(Value::Null, Value::Ref))
    }
    pub fn set_default_diagram(store: &mut Store, obj: Obj, v: Option<Obj>) -> Result<(), Invalid> {
        store.set(obj, default_diagram_binding::DEFAULT_DIAGRAM, v.map_or(Value::Null, Value::Ref))
    }
}
