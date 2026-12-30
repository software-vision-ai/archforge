use archforge_mof::{ClassId, Reflect, Slabs};

use super::classes::*;
use super::meta::*;

#[derive(Debug, Default, Clone)]
pub struct DiagramSlabs {
    pub diagrams: Vec<DiagramObj>,
    pub nodes: Vec<NodeObj>,
    pub edges: Vec<EdgeObj>,
    pub points: Vec<PointObj>,
    pub labels: Vec<LabelObj>,
    pub styles: Vec<StyleObj>,
    pub default_diagram_bindings: Vec<DefaultDiagramBindingObj>,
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

impl Slabs for DiagramSlabs {
    fn create(&mut self, class: ClassId) -> Option<u32> {
        match class {
            DIAGRAM => push(&mut self.diagrams),
            NODE => push(&mut self.nodes),
            EDGE => push(&mut self.edges),
            POINT => push(&mut self.points),
            LABEL => push(&mut self.labels),
            STYLE => push(&mut self.styles),
            DEFAULT_DIAGRAM_BINDING => push(&mut self.default_diagram_bindings),
            _ => None,
        }
    }
    fn object(&self, class: ClassId, slot: u32) -> Option<&dyn Reflect> {
        match class {
            DIAGRAM => at(&self.diagrams, slot),
            NODE => at(&self.nodes, slot),
            EDGE => at(&self.edges, slot),
            POINT => at(&self.points, slot),
            LABEL => at(&self.labels, slot),
            STYLE => at(&self.styles, slot),
            DEFAULT_DIAGRAM_BINDING => at(&self.default_diagram_bindings, slot),
            _ => None,
        }
    }
    fn object_mut(&mut self, class: ClassId, slot: u32) -> Option<&mut dyn Reflect> {
        match class {
            DIAGRAM => at_mut(&mut self.diagrams, slot),
            NODE => at_mut(&mut self.nodes, slot),
            EDGE => at_mut(&mut self.edges, slot),
            POINT => at_mut(&mut self.points, slot),
            LABEL => at_mut(&mut self.labels, slot),
            STYLE => at_mut(&mut self.styles, slot),
            DEFAULT_DIAGRAM_BINDING => at_mut(&mut self.default_diagram_bindings, slot),
            _ => None,
        }
    }
    fn bytes(&self) -> usize {
        0usize
            .saturating_add(self.diagrams.capacity().saturating_mul(size_of::<DiagramObj>()))
            .saturating_add(self.nodes.capacity().saturating_mul(size_of::<NodeObj>()))
            .saturating_add(self.edges.capacity().saturating_mul(size_of::<EdgeObj>()))
            .saturating_add(self.points.capacity().saturating_mul(size_of::<PointObj>()))
            .saturating_add(self.labels.capacity().saturating_mul(size_of::<LabelObj>()))
            .saturating_add(self.styles.capacity().saturating_mul(size_of::<StyleObj>()))
            .saturating_add(self.default_diagram_bindings.capacity().saturating_mul(size_of::<DefaultDiagramBindingObj>()))
    }
    fn duplicate(&self) -> Box<dyn Slabs> {
        Box::new(self.clone())
    }
}
