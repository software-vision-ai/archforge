use archforge_diagram::{DiagramView, Grid, Hit, ProjectView, diagram, edge, node};
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, pos2, vec2};
use serde_json::json;

use crate::cx::{Ctx, Request};
use crate::explorer::Delete;
use crate::notation_ui::Removal;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeRename {
    pub node: Uuid,
    pub element: Uuid,
    was: String,
    pub text: String,
    pub opened: bool,
    pub refused: Option<String>,
}

impl NodeRename {
    pub fn new(node: Uuid, element: Uuid, text: String) -> Self {
        Self { node, element, was: text.clone(), text, opened: true, refused: None }
    }

    pub fn retyped(&self, now: &str) -> bool {
        retyped(&self.was, &self.text, now)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEdit {
    pub node: Uuid,
    was: String,
    pub text: String,
    pub opened: bool,
    pub refused: Option<String>,
}

impl NoteEdit {
    pub fn new(node: Uuid, text: String) -> Self {
        Self { node, was: text.clone(), text, opened: true, refused: None }
    }

    pub fn retyped(&self, now: &str) -> bool {
        retyped(&self.was, &self.text, now)
    }
}

pub fn retyped(was: &str, text: &str, now: &str) -> bool {
    let typed = text.trim();
    typed != was.trim() && typed != now
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    Move { nodes: Vec<Uuid>, from: Pos2 },
    Resize { node: Uuid, corner: Corner, base: Rect, from: Pos2 },
    Marquee { from: Pos2 },
    Connect { tool: &'static str, from_node: Uuid, from: Pos2 },
    LinkNote { note: Uuid },
    EndText { edge: Uuid, end: u8, from: Pos2, centre: Pos2, anchor: Pos2 },
    Segment { edge: Uuid, index: usize, route: Vec<(f64, f64)>, from: Pos2 },
    Reconnect { element: Uuid, source: bool, fixed: Pos2, at: archforge_engine::Revision },
    ExtraLabel { element: Uuid, from: Pos2, rect: Rect },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElementMenu {
    pub node: Uuid,
    pub element: Uuid,
    pub at: Pos2,
}

pub enum Action {
    Nothing,
    Select(Vec<Uuid>),
    Toggle(Uuid),
    Start(Gesture, Option<Uuid>),
    Commit,
    Place(&'static str, f64, f64),
    Menu(ElementMenu),
    Rename(Uuid, Uuid),
    Open(Uuid, Option<usize>),
    PlaceNote(f64, f64),
    EditNote(Uuid),
    ResetEnd(Uuid, u8),
    ResetRoute(Uuid),
    Notice(String),
    Own(Box<dyn FnOnce(&mut Ctx)>),
}

pub fn hit(store: &Store, notations: &ProjectView, grid: &Grid, x: f64, y: f64) -> Option<Hit> {
    grid.hit_keeping(x, y, |n| !notations.node_is_label(store, n))
}

pub fn select_cx(cx: &mut Ctx, ids: Vec<Uuid>) {
    let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    if let Err(e) = crate::panels::run_cx(cx, "view.select", json!({ "ids": ids })) {
        cx.canvas.notice = Some(e);
    }
}

pub fn uuid(store: &Store, o: Obj) -> Option<Uuid> {
    store.uuid(o).ok()
}

pub fn element_of(store: &Store, n: Obj) -> Option<Obj> {
    store.get(n, node::ELEMENT).ok().and_then(|v| v.as_ref()).filter(|e| store.is_alive(*e))
}

pub fn stands_for(store: &Store, o: Obj) -> Obj {
    let shown = match store.class_of(o).ok() {
        Some(c) if c == archforge_diagram::EDGE => edge::ELEMENT,
        Some(c) if c == archforge_diagram::NODE => node::ELEMENT,
        _ => return o,
    };
    store.get(o, shown).ok().and_then(|v| v.as_ref()).filter(|e| store.is_alive(*e)).unwrap_or(o)
}

pub fn draws_line(store: &Store, notations: &ProjectView, d: Obj, edge: Obj) -> bool {
    let kept = |e: Obj| archforge_diagram::diagram_of(store, e) == Some(d) && !notations.line_hidden(store, e);
    let between_boxes = |e: Obj| kept(e) && archforge_diagram::drawable(store, e).is_some();
    let link_to_a_line = || {
        let target = store.get(edge, edge::TARGET).ok().and_then(|v| v.as_ref()).filter(|t| store.is_alive(*t));
        let line = target.filter(|t| store.class_of(*t).ok() == Some(archforge_diagram::EDGE));
        let from_its_note = archforge_diagram::end_node(store, edge, edge::SOURCE).is_some();
        kept(edge) && stands_for(store, edge) == edge && from_its_note && line.is_some_and(between_boxes)
    };
    between_boxes(edge) || link_to_a_line()
}

pub fn nodes_of(store: &Store, d: Obj) -> Vec<Obj> {
    store.list(d, diagram::NODE).unwrap_or_default().iter().filter_map(archforge_mof::Value::as_ref).filter(|n| store.is_alive(*n)).collect()
}

pub fn on_diagram(store: &Store, d: Obj, e: Obj) -> bool {
    !archforge_diagram::commands::nodes_showing(store, d, e).is_empty()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Here {
    pub elements: Vec<Obj>,
    pub figures: Vec<Obj>,
}

pub fn selected_here(store: &Store, notations: &ProjectView, d: Obj, selection: &[Obj], also: impl Fn(&[Obj]) -> Vec<Obj>) -> Here {
    let on_d = |figure: Obj| archforge_diagram::diagram_of(store, figure) == Some(d);
    let line_on_d = |edge: &Obj| draws_line(store, notations, d, *edge);
    let box_on_d = |node: &Obj| on_d(*node) && !notations.node_is_label(store, *node);
    let beside: std::cell::OnceCell<Vec<Obj>> = std::cell::OnceCell::new();
    let said_by_lines = || {
        let edges = store.list(d, diagram::EDGE).unwrap_or_default();
        let lines = edges.iter().filter_map(archforge_mof::Value::as_ref).filter(|e| store.is_alive(*e) && line_on_d(e));
        let elements: Vec<Obj> = lines.map(|e| stands_for(store, e)).collect();
        let clicked = elements.iter().map(|e| notations.selects_as(store, *e));
        clicked.chain(also(&elements)).collect::<Vec<Obj>>()
    };
    let drawn = |o: Obj| {
        let (_, edges, nodes) = archforge_diagram::views_of(store, o);
        nodes.iter().any(box_on_d) || edges.iter().any(line_on_d) || beside.get_or_init(said_by_lines).contains(&o)
    };
    let mut seen = std::collections::BTreeSet::new();
    let here = |o: Obj| match store.class_of(o).ok()? {
        c if c == archforge_diagram::EDGE => line_on_d(&o).then(|| stands_for(store, o)),
        c if c == archforge_diagram::NODE => {
            let e = stands_for(store, o);
            (box_on_d(&o) || on_d(o) && drawn(e)).then_some(e)
        }
        _ => (drawn(o) || notations.drawn_selected_with(store, o).is_some_and(drawn)).then_some(o),
    };
    let all = selection.iter().copied().filter(|o| store.is_alive(*o)).filter_map(here).filter(|o| seen.insert(*o));
    let figure = |o: &Obj| store.class_of(*o).is_ok_and(|c| c == archforge_diagram::EDGE || c == archforge_diagram::NODE);
    let (figures, elements) = all.partition(figure);
    Here { elements, figures }
}

pub fn unit_rect(store: &Store, notations: &ProjectView, n: Obj) -> Rect {
    let b = archforge_diagram::grid::drawn_bounds(store, notations, n);
    Rect::from_min_size(pos2(b.x as f32, b.y as f32), vec2(b.width as f32, b.height as f32))
}

pub fn owner_of(store: &Store, d: Obj) -> Option<Obj> {
    store.get(d, diagram::ELEMENT).ok().and_then(|v| v.as_ref()).filter(|o| store.is_alive(*o))
}

#[allow(clippy::too_many_arguments, reason = "a drop is placed with its size, its lines and its step's name")]
pub fn place_with_lines_cx(
    cx: &mut Ctx,
    d: Obj,
    e: Obj,
    at: (f64, f64),
    size: Option<(f64, f64)>,
    links: &[Obj],
    notation: &dyn archforge_diagram::Notation,
    label: &str,
) {
    let Some(session) = cx.session.as_ref() else { return };
    let store = session.doc();
    let (Some(diagram_id), Some(element_id)) = (uuid(store, d), uuid(store, e)) else { return };
    let shown = |t: Obj| archforge_diagram::commands::nodes_showing(store, d, t).into_iter().next().and_then(|n| uuid(store, n));
    let mut lines: Vec<(Uuid, Option<Uuid>, Option<Uuid>)> = Vec::new();
    for &l in links {
        let Some((from, to)) = notation.ends(store, l) else { continue };
        let end = |t: Obj| if t == e { Some(None) } else { shown(t).map(Some) };
        if let (Some(a), Some(b), Some(id)) = (end(from), end(to), uuid(store, l))
            && !lines.iter().any(|(x, _, _)| *x == id)
        {
            lines.push((id, a, b));
        }
    }
    let connect = |element: &Uuid, source: String, target: String| json!({ "diagram": diagram_id.to_string(), "element": element.to_string(), "source": source, "target": target });
    let out = cx.session.as_mut().map(|session| {
        session.batch(label, |b| {
            for (element, source, target) in &lines {
                if let (Some(source), Some(target)) = (source, target) {
                    b.execute("diagram.connect", &connect(element, source.to_string(), target.to_string()))?;
                }
            }
            let (width, height) = size.unwrap_or_else(|| notation.new_size(b.doc(), e, d));
            let (x, y) = ((at.0 - width / 2.0).round(), (at.1 - height / 2.0).round());
            let place =
                json!({ "diagram": diagram_id.to_string(), "element": element_id.to_string(), "x": x, "y": y, "width": width, "height": height });
            let placed = b.execute("diagram.place", &place)?;
            let node = placed.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
            for (element, source, target) in lines.iter().filter(|(_, source, target)| source.is_none() || target.is_none()) {
                let end = |x: &Option<Uuid>| x.map_or(node.clone(), |u| u.to_string());
                b.execute("diagram.connect", &connect(element, end(source), end(target)))?;
            }
            Ok(())
        })
    });
    match out {
        Some(Ok(_)) => select_cx(cx, vec![element_id]),
        Some(Err(e)) => cx.canvas.notice = Some(crate::panels::refusal(cx.notation_uis, &e)),
        None => {}
    }
}

pub fn unplace_cx(cx: &mut Ctx, nodes: Vec<Uuid>) {
    if nodes.is_empty() {
        return;
    }
    let ids: Vec<String> = nodes.iter().map(Uuid::to_string).collect();
    if let Err(e) = crate::panels::run_cx(cx, "diagram.unplace", json!({ "nodes": ids })) {
        cx.canvas.notice = Some(e);
    }
}

pub fn diagrams_showing(store: &Store, elements: &[Obj]) -> usize {
    let on = |element: &Obj| {
        let (_, edges, nodes) = archforge_diagram::views_of(store, *element);
        nodes.into_iter().chain(edges).filter_map(|v| archforge_diagram::diagram_of(store, v)).collect::<Vec<Obj>>()
    };
    elements.iter().flat_map(on).collect::<std::collections::BTreeSet<Obj>>().len()
}

pub fn figures_showing(store: &Store, notations: &ProjectView, element: Obj, shown: Obj) -> Vec<Obj> {
    let figures = archforge_diagram::views_of(store, shown).2;
    let cards = |n: &&Obj| element != shown && notations.node_depth(store, **n) != archforge_diagram::Depth::Ground;
    let cards: Vec<Obj> = figures.iter().filter(cards).copied().collect();
    if cards.is_empty() { figures } else { cards }
}

pub fn ask_delete_cx(cx: &mut Ctx, node: Uuid, element: Uuid) {
    ask_delete_of(cx, vec![node], &[element]);
}

pub fn ask_delete_of(cx: &mut Ctx, nodes: Vec<Uuid>, elements: &[Uuid]) {
    let Some(session) = cx.session.as_mut() else { return };
    let objs: Vec<Obj> = elements.iter().filter_map(|e| session.doc().by_uuid(*e)).collect();
    if objs.is_empty() {
        return;
    }
    cx.canvas.menu = None;
    match Delete::of(cx.notation_uis, session, &objs, nodes) {
        Ok(asked) => cx.requests.push(Request::AskDelete(Box::new(asked))),
        Err(why) => cx.canvas.notice = Some(why),
    }
}

pub fn remove_or_ask_cx(cx: &mut Ctx, elements: &[Obj]) -> Option<Result<Removal, String>> {
    let session = cx.session.as_mut()?;
    let asked = match Delete::of(cx.notation_uis, session, elements, Vec::new()) {
        Ok(asked) => asked,
        Err(why) => return Some(Err(why)),
    };
    let store = session.doc();
    let holds = |o: &Obj| crate::notation_ui::of(cx.notation_uis, store, *o).is_some_and(|ui| ui.has_children(store, *o));
    let has_a_card = |o: &Obj| !archforge_diagram::views_of(store, *o).2.is_empty();
    if !asked.consequences.is_empty() || elements.iter().any(|o| holds(o) || has_a_card(o)) {
        cx.canvas.menu = None;
        cx.requests.push(Request::AskDelete(Box::new(asked)));
        return None;
    }
    let ids: Vec<String> = asked.ids.iter().map(Uuid::to_string).collect();
    Some(crate::panels::run_cx(cx, "element.remove", json!({ "ids": ids })).map(|_| asked.removal))
}

pub fn new_row_keys(mac: bool) -> &'static str {
    if mac { "⌘↩" } else { "Ctrl Enter" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_retyped_is_written() {
        for (was, text, now, written) in [
            ("Desk", "Desk", "Desk", false),
            ("Desk", "Desk", "Counter", false),
            ("Desk", " Desk ", "Counter", false),
            ("Desk", "Shop", "Desk", true),
            ("Desk", "Shop", "Counter", true),
            ("Desk", "Counter ", "Counter", false),
            ("Desk", "", "Counter", true),
            ("", "", "Counter", false),
        ] {
            assert_eq!(retyped(was, text, now), written, "{was:?}, {text:?} over {now:?}");
        }
    }
}
