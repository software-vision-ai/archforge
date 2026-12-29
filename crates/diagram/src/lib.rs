//! The diagram metamodel for every notation (decision): a diagram of some element shows
//! model elements as nodes and relationships as edges, with labels that name a text slot of their
//! element and styles over the shipped style sheet; our own, in the spirit of OMG DI. The metamodel
//! is `diagram.xmi`, generated into `generated/` by `cargo xtask generate diagram`; the rules, the
//! generic commands, the cascades, the spatial index and the project's view are written here.
//! Knows no notation: the view says what each diagram shows through [`DiagramView`], asking the
//! [`Notation`] that owns the diagram's kind. Pure: builds for the portable target.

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
pub use grid::{Grid, Hit, Rect};
pub use project::{
    KeptResult, Notation, OpenProblem, OpenStep, PreviewTokens, ProjectView, RESULTS_KEPT, Removed, SpentToken, Standing, TOKENS_KEPT, a_diagram,
    of_class_problem, with_article,
};
pub use route::{Way, route};

/// What the view brings to the diagram commands: the open diagram and the selection, which
/// undo never touches, and the notation's policy, which the commands enforce so a diagram never
/// shows what its kind cannot draw.
pub trait DiagramView: archforge_engine::View<Store> {
    /// The diagram the canvas shows.
    fn open_diagram(&self) -> Option<Obj>;
    /// Makes `diagram` the one the canvas shows, or none.
    fn set_open_diagram(&mut self, diagram: Option<Obj>);
    /// The selection, which the commands set to what they made.
    fn selection_mut(&mut self) -> &mut Vec<Obj>;
    /// The diagram kinds the notations know, such as `er` or `uml.structure`.
    fn kinds(&self) -> Vec<&'static str>;
    /// The types a diagram of `kind` may have, the default first ([`crate::Notation::types`]);
    /// none for a kind without types, as every kind has by default.
    fn types(&self, kind: &str) -> &'static [&'static str] {
        let _ = kind;
        &[]
    }
    /// How `diagram.arrange` places the boxes of a diagram of `kind` and of type `ty`
    /// ([`crate::Notation::layout`]): in layers along their lines by default.
    fn layout(&self, kind: &str, ty: Option<&str>) -> arrange::Layout {
        let _ = (kind, ty);
        arrange::Layout::Layers
    }
    /// Where a new diagram goes: a container and its list property, None for a diagram without a
    /// container, or why no diagram can be added now.
    fn home(&self, store: &Store) -> Result<Option<(Obj, PropId)>, String>;
    /// Why a diagram of `kind` cannot be of `element`, in words for an agent, none when it can
    /// ([`crate::Notation::of_problem`]).
    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String>;
    /// Whether a diagram of `kind` must be of an element.
    fn needs_element(&self, kind: &str) -> bool {
        let _ = kind;
        false
    }
    /// Whether the first diagram of `kind` of an element of `class` becomes that element's default
    /// as `diagram.add` makes it ([`crate::Notation::binds_default`]). None does by default.
    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    /// Whether a diagram of `kind` shows elements of `class` as nodes.
    fn shows(&self, kind: &str, class: ClassId) -> bool;
    /// Whether `diagram` may show `element`, beyond its class: a notation keeps a diagram to its own
    /// scope here, such as a schema's entities. Everything may by default.
    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        let _ = (store, diagram, element);
        true
    }
    /// Whether a diagram of `kind` shows elements of `class` as edges.
    fn connects(&self, kind: &str, class: ClassId) -> bool;
    /// The two ends of a relationship element, source first, or None when it is no relationship or
    /// lacks an end.
    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)>;
    /// The text slots of an element of `class` a label may show, such as `name`.
    fn text_slots(&self, class: ClassId) -> &'static [&'static str];
    /// A node's width and height for an element of `class` when the user names none.
    fn default_size(&self, class: ClassId) -> (f64, f64);
    /// The width and height a new node of `element` takes on `diagram` when the user names none
    /// ([`crate::Notation::new_size`]): its class's by default.
    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        let _ = diagram;
        store.class_of(element).map_or(project::DEFAULT_SIZE, |class| self.default_size(class))
    }
    /// The card a node of `element` draws on `diagram` ([`crate::Notation::card`]); none where it
    /// draws none, as by default.
    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<figure::Card> {
        let _ = (store, element, diagram);
        None
    }
    /// [`DiagramView::card`] where it is known whether a line of `diagram` says a card's row
    /// ([`crate::Notation::card_on`]); the card itself by default.
    fn card_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<figure::Card> {
        let _ = row_lines;
        self.card(store, element, diagram)
    }
    /// The line an edge of `element` draws on `diagram`, where it is known whether a line there says a
    /// card's row ([`crate::Notation::line_on`]); none by default.
    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<figure::Line> {
        let _ = (store, element, diagram, row_lines);
        None
    }
    /// What the line of the diagram edge `edge` is ([`crate::Notation::line_role`]); every one a line of
    /// its own by default.
    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        let _ = (store, edge);
        LineRole::Own
    }
    /// Whether the diagram edge `edge` is kept but neither drawn nor hit, so that nothing the diagram
    /// says or lays out reads it ([`LineRole::Hidden`]).
    fn line_hidden(&self, store: &Store, edge: Obj) -> bool {
        self.line_role(store, edge) == LineRole::Hidden
    }
    /// How much taller than its node a card of `element` on `diagram` is drawn, for rows its lines
    /// there would say but do not ([`crate::Notation::card_rows_given_back`]); none by default.
    fn card_rows_given_back(&self, store: &Store, element: Obj, diagram: Obj) -> f32 {
        let _ = (store, element, diagram);
        0.0
    }
    /// The card a node of `element` on `diagram` is sized for: its `card` less the rows its lines there
    /// give back ([`crate::Notation::own_card`]); the card itself by default.
    fn own_card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<figure::Card> {
        self.card(store, element, diagram)
    }
    /// The size a node of `element` on `diagram` is stored at to show its own rows whole
    /// ([`crate::Notation::fitted_size`]); none, as by default, where nothing sizes it by them.
    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        let _ = (store, element, diagram);
        None
    }
}

/// What the line of a diagram's edge is to the cards there, as its element's notation says
/// ([`Notation::line_role`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineRole {
    /// A line of its own: a relationship's, a link's or a note's.
    #[default]
    Own,
    /// A line that says a row of the card of what holds its element: the card leaves the row out while
    /// the line is drawn, as an object's does for a slot's value drawn as a path (AR-951).
    Row,
    /// A line kept but neither drawn nor hit, as it no longer joins what its element stands for until a
    /// command runs it between the right nodes again, such as a slot's path a merge left at another card
    /// (AR-951).
    Hidden,
}

/// A universe of the diagram metamodel and the metamodels given.
pub fn universe_with(others: Vec<Arc<Metamodel>>) -> Result<Arc<Universe>, MetaError> {
    let mut all = vec![metamodel()?];
    all.extend(others);
    Ok(Arc::new(Universe::new(all)?))
}

/// The diagram slabs joined to `slabs`.
pub fn with_slabs(slabs: CompositeSlabs) -> Result<CompositeSlabs, String> {
    slabs.with(INDEX, Box::new(DiagramSlabs::default()))
}

/// The diagram a node, edge, point, label or style belongs to, through its containers.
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

/// A node with every node under it, parents first, bounded by the nesting depth.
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

/// The edges with `node` or a node under it as an end, each once.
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

/// The note links that end on `edge`, and those that end on them in turn (an edge's end may be
/// another edge: a note pointing at a relationship's line; a file may hold a chain or a loop of
/// them, which a command never makes), each once and `edge` itself left out.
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

/// Destroys an edge with the note links on it, all or nothing; gives how many objects went. The
/// MOF core alone refuses the edge while a link requires it as an end.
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

/// Destroys a node with the edges on it or on the nodes under it, and the note links on those
/// edges, all or nothing; gives how many objects went. The MOF core alone refuses the node while
/// an edge requires it as an end.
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

/// The diagrams of `element`, the edges that show it and the nodes that show it, in that order.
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

/// The node at `side` of the edge `e`, `edge::SOURCE` or `edge::TARGET`: a node of the edge's own
/// diagram, nested in another or not, a note's among them. None where a damaged file or a merge left
/// that side at nothing, at something gone, at something that is no node, as a line, or at a node of
/// another diagram.
pub fn end_node(store: &Store, e: Obj, side: PropId) -> Option<Obj> {
    let node = store.get(e, side).ok()?.as_ref().filter(|n| store.is_alive(*n) && store.class_of(*n).ok() == Some(NODE))?;
    let here = diagram_of(store, e)?;
    (diagram_of(store, node) == Some(here)).then_some(node)
}

/// The two nodes the line `e` of an element joins, at its source then at its target, where the canvas
/// draws it: both of its own diagram ([`end_node`]). None where either side is not. The one test of
/// whether such a line is drawn, which the search and a notation's reads share.
pub fn drawable(store: &Store, e: Obj) -> Option<(Obj, Obj)> {
    end_node(store, e, edge::SOURCE).zip(end_node(store, e, edge::TARGET))
}

/// `element` and everything it contains, each once, in the order a walk down meets them: what
/// [`remove_views_of`] removes the views of.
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

/// Removes every view of `element` and of everything it contains: the default-diagram bindings
/// they own, with no replacement (AR-577), then the diagrams of them, each off the tag of its type
/// first ([`types::set`]), the edges that show them, the nodes that show them
/// with the edges on those nodes. A notation calls it before it destroys
/// a model element, so no node stays behind showing nothing (the MOF core alone would drop the
/// optional reference and leave the shape) and no binding keeps the store from destroying the
/// element or its diagrams. All or nothing; gives how many objects went.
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
