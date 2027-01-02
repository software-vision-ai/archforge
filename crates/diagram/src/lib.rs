mod advances;
pub mod arrange;
pub mod claims;
pub mod commands;
pub mod defaults;
pub mod figure;
mod generated;
pub mod grid;
pub mod lists;
pub mod marked;
pub mod project;
pub mod route;
pub mod rules;
pub mod types;

use std::collections::BTreeSet;
use std::sync::Arc;

use archforge_mof::{ClassId, CompositeSlabs, Invalid, MetaError, Metamodel, Obj, PropId, Store, Universe};

pub use generated::classes::*;
pub use generated::meta::*;
pub use generated::schema::{JUNCTIONS, TABLES};
pub use generated::slabs::DiagramSlabs;
pub use grid::{Depth, Grid, Hit, Rect};
pub use project::{
    KeptResult, Notation, OpenProblem, OpenStep, PreviewTokens, ProjectView, RESULTS_KEPT, Removed, SpentToken, Standing, TOKENS_KEPT, a_diagram,
    class_words, of_class_problem, with_article,
};
pub use route::{Way, route};

pub trait DiagramView: archforge_engine::View<Store> {
    fn open_diagram(&self) -> Option<Obj>;
    fn set_open_diagram(&mut self, diagram: Option<Obj>);
    fn selection_mut(&mut self) -> &mut Vec<Obj>;
    fn kinds(&self) -> Vec<&'static str>;
    fn types(&self, kind: &str) -> &'static [&'static str] {
        let _ = kind;
        &[]
    }
    fn layout(&self, kind: &str, ty: Option<&str>) -> arrange::Layout {
        let _ = (kind, ty);
        arrange::Layout::Layers
    }
    fn routing(&self, kind: &str) -> Routing {
        let _ = kind;
        Routing::RightAngled
    }
    fn node_depth(&self, store: &Store, node: Obj) -> Depth {
        let _ = (store, node);
        Depth::Front
    }
    fn node_outline(&self, store: &Store, node: Obj, at: &Rect) -> Option<grid::Outline> {
        let _ = (store, node, at);
        None
    }
    fn home(&self, store: &Store) -> Result<Option<(Obj, PropId)>, String>;
    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String>;
    fn needs_element(&self, kind: &str) -> bool {
        let _ = kind;
        false
    }
    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    fn shows(&self, kind: &str, class: ClassId) -> bool;
    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        let _ = (store, diagram, element);
        true
    }
    fn connects(&self, kind: &str, class: ClassId) -> bool;
    fn line_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<archforge_engine::CommandError> {
        let _ = (store, kind, element);
        None
    }
    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)>;
    fn text_slots(&self, class: ClassId) -> &'static [&'static str];
    fn default_size(&self, class: ClassId) -> (f64, f64);
    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        let _ = diagram;
        store.class_of(element).map_or(project::DEFAULT_SIZE, |class| self.default_size(class))
    }
    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<figure::Card> {
        let _ = (store, element, diagram);
        None
    }
    fn card_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<figure::Card> {
        let _ = row_lines;
        self.card(store, element, diagram)
    }
    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<figure::Line> {
        let _ = (store, element, diagram, row_lines);
        None
    }
    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        let _ = (store, edge);
        LineRole::Own
    }
    fn line_hidden(&self, store: &Store, edge: Obj) -> bool {
        self.line_role(store, edge) == LineRole::Hidden
    }
    fn card_rows_given_back(&self, store: &Store, element: Obj, diagram: Obj) -> f32 {
        let _ = (store, element, diagram);
        0.0
    }
    fn own_card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<figure::Card> {
        self.card(store, element, diagram)
    }
    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        let _ = (store, element, diagram);
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineRole {
    #[default]
    Own,
    Row,
    Hidden,
}

pub fn universe_with(others: Vec<Arc<Metamodel>>) -> Result<Arc<Universe>, MetaError> {
    let mut all = vec![metamodel()?];
    all.extend(others);
    Ok(Arc::new(Universe::new(all)?))
}

pub fn with_slabs(slabs: CompositeSlabs) -> Result<CompositeSlabs, String> {
    slabs.with(INDEX, Box::new(DiagramSlabs::default()))
}

pub fn diagram_of(store: &Store, obj: Obj) -> Option<Obj> {
    let mut cur = obj;
    for _ in 0..=rules::MAX_DEPTH.saturating_add(3) {
        if store.class_of(cur).ok() == Some(DIAGRAM) {
            return Some(cur);
        }
        cur = store.container(cur).ok().flatten()?.0;
    }
    None
}

pub fn node_tree(store: &Store, node: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut stack = vec![(node, 0usize)];
    let mut seen = BTreeSet::new();
    while let Some((n, depth)) = stack.pop() {
        if !seen.insert(n) || depth > rules::MAX_DEPTH {
            continue;
        }
        out.push(n);
        let children: Vec<Obj> = store.list(n, node::CHILD).unwrap_or_default().iter().filter_map(archforge_mof::Value::as_ref).collect();
        for c in children.into_iter().rev() {
            stack.push((c, depth.saturating_add(1)));
        }
    }
    out
}

pub fn edges_on(store: &Store, node: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut found = BTreeSet::new();
    for n in node_tree(store, node) {
        for (edge, prop) in store.referrers(n) {
            if (prop == edge::SOURCE || prop == edge::TARGET) && found.insert(edge) {
                out.push(edge);
            }
        }
    }
    out
}

pub fn links_on(store: &Store, edge: Obj) -> Vec<Obj> {
    let mut found = BTreeSet::from([edge]);
    let mut out = Vec::new();
    let mut queue = vec![edge];
    while let Some(on) = queue.pop() {
        for (e, p) in store.referrers(on) {
            if (p == self::edge::SOURCE || p == self::edge::TARGET) && found.insert(e) {
                out.push(e);
                queue.push(e);
            }
        }
    }
    out
}

pub fn destroy_edge_with_links(store: &mut Store, edge: Obj) -> Result<usize, Invalid> {
    let links = links_on(store, edge);
    store.transaction(|st| {
        let mut gone = 0;
        for l in links {
            if st.is_alive(l) {
                gone += st.destroy(l)?;
            }
        }
        gone += st.destroy(edge)?;
        Ok(gone)
    })
}

pub fn destroy_node_with_edges(store: &mut Store, node: Obj) -> Result<usize, Invalid> {
    let edges = edges_on(store, node);
    store.transaction(|st| {
        let mut gone = 0;
        for e in edges {
            if st.is_alive(e) {
                gone += destroy_edge_with_links(st, e)?;
            }
        }
        gone += st.destroy(node)?;
        Ok(gone)
    })
}

pub fn views_of(store: &Store, element: Obj) -> (Vec<Obj>, Vec<Obj>, Vec<Obj>) {
    let (mut diagrams, mut edges, mut nodes) = (Vec::new(), Vec::new(), Vec::new());
    for (src, prop) in store.referrers(element) {
        if prop == diagram::ELEMENT {
            diagrams.push(src);
        } else if prop == edge::ELEMENT {
            edges.push(src);
        } else if prop == node::ELEMENT {
            nodes.push(src);
        }
    }
    (diagrams, edges, nodes)
}

pub fn end_node(store: &Store, e: Obj, side: PropId) -> Option<Obj> {
    let node = store.get(e, side).ok()?.as_ref().filter(|n| store.is_alive(*n) && store.class_of(*n).ok() == Some(NODE))?;
    let here = diagram_of(store, e)?;
    (diagram_of(store, node) == Some(here)).then_some(node)
}

pub fn drawable(store: &Store, e: Obj) -> Option<(Obj, Obj)> {
    end_node(store, e, edge::SOURCE).zip(end_node(store, e, edge::TARGET))
}

pub fn within(store: &Store, element: Obj) -> Result<Vec<Obj>, Invalid> {
    let mut elements = Vec::new();
    let mut stack = vec![element];
    let mut seen = BTreeSet::new();
    while let Some(o) = stack.pop() {
        if !seen.insert(o) {
            continue;
        }
        elements.push(o);
        stack.extend(store.owned_elements(o)?);
    }
    Ok(elements)
}

pub fn remove_views_of(store: &mut Store, element: Obj) -> Result<usize, Invalid> {
    let elements = within(store, element)?;
    let (mut bindings, mut diagrams, mut edges, mut nodes) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for e in elements {
        bindings.extend(defaults::bindings_of(store, e));
        let (d, ed, n) = views_of(store, e);
        diagrams.extend(d);
        edges.extend(ed);
        nodes.extend(n);
    }
    store.transaction(|st| {
        let mut gone = 0;
        for b in bindings {
            gone += st.destroy(b)?;
        }
        for d in diagrams {
            if st.is_alive(d) {
                types::set(st, d, None)?;
                gone += archforge_core::destroy_with_links(st, d)?;
            }
        }
        for e in edges {
            if st.is_alive(e) {
                gone += destroy_edge_with_links(st, e)?;
            }
        }
        for n in nodes {
            if st.is_alive(n) {
                gone += destroy_node_with_edges(st, n)?;
            }
        }
        Ok(gone)
    })
}
