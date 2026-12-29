//! Editing on the canvas, shared by every diagram kind (from the design's cards "Two entities
//! selected", "Entity menu" and "Delete from the model"): a kind's tool places or connects through
//! the kind's hooks ([`crate::kinds::DiagramKind`]); Select drags nodes, resizes them by their
//! handles, draws a marquee, nudges with the arrows and arranges two or more with the Arrange bar;
//! a selected card shows its kind's adorners (connect, and its new row); the element menu opens in
//! Models, hands the element to an agent, removes it from the diagram or deletes it from the model
//! after the dialog, with the rows its kind adds. Every change is one engine step: a drag is
//! previewed on the canvas and committed as one command or one batch on release.

use std::collections::BTreeMap;

use archforge_diagram::grid::{bounds_of, drawn_bounds};
use archforge_diagram::{DiagramView, Grid, Hit, ProjectView, node};
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

pub(crate) use archforge_shell_api::editing::Action;
pub use archforge_shell_api::editing::{Corner, ElementMenu, Gesture, NodeRename, NoteEdit, diagrams_showing};
pub(crate) use archforge_shell_api::editing::{ask_delete_cx, element_of, hit, nodes_of, select_cx, unit_rect, unplace_cx, uuid};
use archforge_shell_api::editing::{ask_delete_of, remove_or_ask_cx};

use crate::canvas::{CARD_FIRST_ROW, CARD_HEADER, CARD_ROW, Tool, View};
use crate::home::{control, named_control};
use crate::i18n::tr;
use crate::notation_ui::{Layer, Overlaid};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

/// The least a node may be resized to: the diagram rule's.
const MIN_SIZE: f64 = 20.0;
/// How far a drag must go before it counts as a move.
const DRAG_MIN: f32 = 0.5;
/// How near a line's segment the pointer grabs it, in logical pixels.
const SEGMENT_REACH: f32 = 6.0;
/// A nudge by the arrows, and with Shift.
const NUDGE: f64 = 1.0;
const NUDGE_FAR: f64 = 10.0;
/// The distance from a handle's centre that still hits it.
const HANDLE_REACH: f32 = 7.0;
/// An adorner's box and its gap from the node.
const ADORNER: f32 = 26.0;
const ADORNER_GAP: f32 = 8.0;
/// The Arrange bar's size and its gap under the selection.
const ARRANGE: Vec2 = vec2(189.0, 42.0);
const ARRANGE_GAP: f32 = 16.0;
/// The gap the stack action leaves between nodes.
const STACK_GAP: f64 = 24.0;
/// The element menu's width and row height.
const MENU_WIDTH: f32 = 260.0;
const MENU_ROW: f32 = 30.0;
/// The least width in which why a name typed in place was refused is said, and the most lines it takes.
const REFUSAL_WIDTH: f32 = 172.0;
const REFUSAL_ROWS: usize = 4;

/// A note's size when placed, in diagram units.
const NOTE_SIZE: (f64, f64) = (200.0, 72.0);

/// Whether a canvas action changes nothing, so that it stays on while a version shows.
pub(crate) fn only_looks(action: &Action) -> bool {
    matches!(action, Action::Nothing | Action::Select(_) | Action::Toggle(_) | Action::Start(Gesture::Marquee { .. }, _) | Action::Commit)
}

/// Runs a canvas command on the open project's session; a refusal comes back in Properties' plain
/// words ([`crate::panels::refusal`]), never with the command's id. While the tab shows Effective
/// contents, what the canvas targets is a result, so a command that changes anything is refused
/// before the engine sees it, whatever gesture asked (399-B).
pub(crate) fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let query = shell.session.as_ref().and_then(|s| s.registry().is_query(id)).unwrap_or(false);
    if !query && shell.canvas.inspecting_effective() {
        return Err(crate::effective_view::read_only_words());
    }
    crate::panels::run(shell, id, params)
}

/// [`select_cx`] over the whole shell, for code not on the narrow context yet.
pub(crate) fn select(shell: &mut Shell, ids: Vec<Uuid>) {
    shell.cx(|cx| select_cx(cx, ids));
}

/// Selects what each box and line drawn on diagram `d` stands for, as a click on it would, boxes
/// nested in others included, and what the diagram's kind takes in beside them
/// ([`crate::kinds::DiagramKind::also_selects`]: the figures that span its lines); or the
/// diagram itself when it draws nothing.
pub(crate) fn select_all(shell: &mut Shell, d: Obj) {
    let Some(session) = shell.session.as_ref() else { return };
    let store = session.doc();
    let mut ids: Vec<Uuid> = Vec::new();
    let boxes =
        nodes_of(store, d).into_iter().flat_map(|top| archforge_diagram::node_tree(store, top)).map(|n| node_target(store, session.view(), n));
    let lines: Vec<Obj> = crate::canvas::grid(store, session.view(), d).lines().map(|(e, _)| line_target(store, session.view(), e)).collect();
    let labels = crate::kinds::kind_of(shell, store, d).map(|k| k.also_selects(store, &lines)).unwrap_or_default();
    for id in boxes.chain(lines).chain(labels).filter_map(|o| uuid(store, o)) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        ids.extend(uuid(store, d));
    }
    select(shell, ids);
}

/// What a click on line `e` selects: what its notation says a click on the element it draws
/// selects (a leg of an n-ary association its association, AR-128), and a note link itself.
fn line_target(store: &Store, notations: &ProjectView, e: Obj) -> Obj {
    notations.selects_as(store, store.get(e, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref()).unwrap_or(e))
}

/// What a click on node `n` selects: what its notation says a click on the element it shows
/// selects ([`ProjectView::selects_as`]), and a note, which shows none, itself.
fn node_target(store: &Store, notations: &ProjectView, n: Obj) -> Obj {
    element_of(store, n).map_or(n, |e| notations.selects_as(store, e))
}

/// The element of node `n` when it takes part in the gestures of `kind`.
fn part_of_node(kind: Option<&'static dyn crate::kinds::DiagramKind>, store: &Store, n: Obj) -> Option<Obj> {
    element_of(store, n).filter(|e| kind.is_some_and(|k| k.takes_part(store, *e)))
}

/// The element of node `n` whose name F2 opens in place, as a double click on the card's name does: one
/// that renames there alone, or one that takes part in the gestures of `kind`, unless a double click opens
/// it whole.
fn named_in_place(shell: &Shell, kind: Option<&'static dyn crate::kinds::DiagramKind>, store: &Store, n: Obj) -> Option<Obj> {
    let element = element_of(store, n)?;
    if kind.is_some_and(|k| k.renames_in_place(store, element)) {
        return Some(element);
    }
    part_of_node(kind, store, n).filter(|e| !shell.kinds.iter().any(|k| k.opens_on_double_click(store, *e)))
}

/// The nodes of the selected elements on diagram `d`, with the hit node first.
fn selected_nodes(store: &Store, notations: &ProjectView, d: Obj, selection: &[Obj], hit: Obj) -> Vec<Uuid> {
    let mut out: Vec<Uuid> = uuid(store, hit).into_iter().collect();
    for n in nodes_of(store, d) {
        if n != hit && is_selected(store, notations, selection, n) {
            out.extend(uuid(store, n));
        }
    }
    out
}

/// Whether node `n` counts as selected, as the canvas draws it and as the gestures take it: the
/// node itself, the element it shows, or what a click on it selects ([`ProjectView::selects_as`])
/// is in `selection`.
pub(crate) fn is_selected(store: &Store, notations: &ProjectView, selection: &[Obj], n: Obj) -> bool {
    selection.contains(&n) || element_of(store, n).is_some_and(|e| selection.contains(&e) || selection.contains(&notations.selects_as(store, e)))
}

/// The one selected node of `d`, when exactly one is.
fn single_selected(store: &Store, notations: &ProjectView, d: Obj, selection: &[Obj]) -> Option<Obj> {
    let mut found = nodes_of(store, d).into_iter().filter(|n| is_selected(store, notations, selection, *n));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// The corner handle of the selected node under `pos`, if any.
fn handle_at(store: &Store, notations: &ProjectView, d: Obj, selection: &[Obj], view: View, pos: Pos2) -> Option<(Obj, Corner)> {
    let n = single_selected(store, notations, d, selection).filter(|n| !notations.node_is_label(store, *n))?;
    let ring = view.rect(&drawn_bounds(store, notations, n)).expand(4.0);
    let corners = [
        (Corner::TopLeft, ring.left_top()),
        (Corner::TopRight, ring.right_top()),
        (Corner::BottomLeft, ring.left_bottom()),
        (Corner::BottomRight, ring.right_bottom()),
    ];
    corners.into_iter().find(|(_, c)| (*c - pos).length() <= HANDLE_REACH).map(|(corner, _)| (n, corner))
}

/// The rectangle in diagram units the node `id` is stored at to be drawn as `drawn`, a resize from
/// `base`, where it was drawn: its height the one that draws that tall
/// ([`archforge_diagram::grid::stored_height`]), never below the rule's least, so the card's foot
/// follows the pointer that drags its handle. A drag that leaves the drawn height as it was keeps the
/// stored one, which several stored heights may draw alike, so the card goes back to it once its
/// lines give no rows back.
fn stored_of(store: &Store, notations: &ProjectView, id: Uuid, base: Rect, drawn: Rect) -> Rect {
    let Some(n) = store.by_uuid(id) else { return drawn };
    let height = if (drawn.height() - base.height()).abs() < 0.5 {
        bounds_of(store, n).height
    } else {
        archforge_diagram::grid::stored_height(store, notations, n, f64::from(drawn.height()), 1.0).max(MIN_SIZE)
    };
    Rect::from_min_size(drawn.min, vec2(drawn.width(), height as f32))
}

/// The least size the node `id` is drawn at in diagram units: the rule's least, as tall as a node
/// stored that tall is drawn ([`archforge_diagram::grid::drawn_height`]), so a resize that reaches it
/// stops there with the far edge where it was.
fn least_drawn(store: &Store, notations: &ProjectView, id: Uuid) -> Vec2 {
    let height = store.by_uuid(id).map_or(MIN_SIZE, |n| archforge_diagram::grid::drawn_height(store, notations, n, MIN_SIZE, 1.0));
    vec2(MIN_SIZE as f32, height as f32)
}

/// The drawn rectangle a resize by `corner` gives, in diagram units, never smaller than `least`, the
/// edge across from the handle held where it was.
fn resized(base: Rect, corner: Corner, delta: Vec2, least: Vec2) -> Rect {
    let (mut min, mut max) = (base.min, base.max);
    match corner {
        Corner::TopLeft => min += delta,
        Corner::TopRight => {
            min.y += delta.y;
            max.x += delta.x;
        }
        Corner::BottomLeft => {
            min.x += delta.x;
            max.y += delta.y;
        }
        Corner::BottomRight => max += delta,
    }
    if max.x - min.x < least.x {
        if matches!(corner, Corner::TopLeft | Corner::BottomLeft) { min.x = max.x - least.x } else { max.x = min.x + least.x }
    }
    if max.y - min.y < least.y {
        if matches!(corner, Corner::TopLeft | Corner::TopRight) { min.y = max.y - least.y } else { max.y = min.y + least.y }
    }
    Rect::from_min_max(min, max)
}

/// The screen rectangles of the nodes a gesture moves or resizes, as the canvas previews them.
pub(crate) fn preview_rects(shell: &Shell, view: View, pointer: Option<Pos2>) -> BTreeMap<Uuid, Rect> {
    let mut out = BTreeMap::new();
    let (Some(session), Some(gesture), Some(pointer)) = (shell.session.as_ref(), shell.canvas.gesture.as_ref(), pointer) else {
        return out;
    };
    let store = session.doc();
    if !pointer.is_finite() {
        return out;
    }
    match gesture {
        Gesture::Move { nodes, from } => {
            let delta = pointer - *from;
            for id in nodes {
                if let Some(n) = store.by_uuid(*id) {
                    // A preview of the stored rect the move writes; the canvas draws it grown as the
                    // node is (`canvas::node_rect`).
                    out.insert(*id, view.rect(&bounds_of(store, n)).translate(delta));
                }
            }
        }
        Gesture::Resize { node, corner, base, from } => {
            // The stored rect the resize writes, which the canvas draws as tall as the pointer reaches.
            let drawn = resized(*base, *corner, (pointer - *from) / view.zoom, least_drawn(store, session.view(), *node));
            let r = stored_of(store, session.view(), *node, *base, drawn);
            out.insert(*node, Rect::from_min_size(view.to_screen(r.left() as f64, r.top() as f64), r.size() * view.zoom));
        }
        Gesture::Marquee { .. }
        | Gesture::Connect { .. }
        | Gesture::LinkNote { .. }
        | Gesture::EndText { .. }
        | Gesture::Segment { .. }
        | Gesture::Reconnect { .. }
        | Gesture::ExtraLabel { .. } => {}
    }
    out
}

/// A label of the figures of no one node or line being dragged where no node holds it yet: the
/// element it stands for and how far it moved.
pub(crate) fn label_preview(shell: &Shell, pointer: Option<Pos2>) -> Option<(Uuid, Vec2)> {
    match (shell.canvas.gesture.as_ref(), pointer.filter(|p| p.is_finite())) {
        (Some(Gesture::ExtraLabel { element, from, .. }), Some(at)) => Some((*element, at - *from)),
        _ => None,
    }
}

/// A cardinality text being dragged: its line, end and where its centre is now.
pub(crate) fn end_preview(shell: &Shell, pointer: Option<Pos2>) -> Option<(Uuid, u8, Pos2)> {
    match (shell.canvas.gesture.as_ref(), pointer.filter(|p| p.is_finite())) {
        (Some(Gesture::EndText { edge, end, from, centre, .. }), Some(at)) => Some((*edge, *end, *centre + (at - *from))),
        _ => None,
    }
}

/// A line whose segment is being slid: its route as it is now, in diagram units.
pub(crate) fn segment_preview(shell: &Shell, view: View, pointer: Option<Pos2>) -> Option<(Uuid, Vec<(f64, f64)>)> {
    match (shell.canvas.gesture.as_ref(), pointer.filter(|p| p.is_finite())) {
        (Some(Gesture::Segment { edge, index, route, from }), Some(at)) => Some((*edge, slid(route, *index, (at - *from) / view.zoom))),
        _ => None,
    }
}

/// The route with segment `k` slid across by `by`: a level segment up or down, an upright one left
/// or right, its two corners with it.
fn slid(route: &[(f64, f64)], k: usize, by: Vec2) -> Vec<(f64, f64)> {
    let mut out = route.to_vec();
    if k + 1 >= out.len() {
        return out;
    }
    let level = (out[k].1 - out[k + 1].1).abs() < 1e-6;
    for p in &mut out[k..=k + 1] {
        if level {
            p.1 += f64::from(by.y);
        } else {
            p.0 += f64::from(by.x);
        }
    }
    out
}

/// The segment of a right-angled line `e` at diagram point (x, y), within `reach` units: its index
/// and the route. A middle segment slides across; the first or last slides where the line meets
/// its card, along the card's side.
fn segment_at(store: &Store, grid: &Grid, e: Obj, x: f64, y: f64, reach: f64) -> Option<(usize, Vec<(f64, f64)>)> {
    use archforge_diagram::Way;
    if !matches!(archforge_diagram::route::way_of(store, e), Way::RightAngled | Way::Avoiding) {
        return None;
    }
    let route = grid.line(e)?.to_vec();
    let n = route.len();
    (0..n.saturating_sub(1)).find_map(|k| {
        let ((ax, ay), (bx, by)) = (route[k], route[k + 1]);
        let near = if (ay - by).abs() < 1e-6 {
            (y - ay).abs() <= reach && x >= ax.min(bx) - reach && x <= ax.max(bx) + reach
        } else if (ax - bx).abs() < 1e-6 {
            (x - ax).abs() <= reach && y >= ay.min(by) - reach && y <= ay.max(by) + reach
        } else {
            false
        };
        near.then(|| (k, route.clone()))
    })
}

/// Reads what the pointer asked for this frame.
#[allow(clippy::too_many_arguments, reason = "the decision reads the response, the view, the grid and the store apart")]
fn decide(
    shell: &Shell,
    resp: &egui::Response,
    view: View,
    grid: &Grid,
    store: &Store,
    notations: &ProjectView,
    d: Obj,
    selection: &[Obj],
    shift: bool,
    origin: Option<Pos2>,
    released: bool,
) -> Action {
    let pos = resp.interact_pointer_pos().filter(|p| p.is_finite());
    let kind = crate::kinds::kind_of(shell, store, d);
    let hit_node = |pos: Pos2| {
        let (x, y) = view.to_canvas(pos);
        let node = |hit| if let Some(Hit::Node(n)) = hit { Some(n) } else { None };
        let filled = grid.hit_keeping(x, y, |n| grid.fills(n) && !notations.node_is_label(store, n));
        on_top(shell, store, grid, node(hit(store, notations, grid, x, y)), node(filled), pos)
    };
    // A label of the figures of no one node or line as the last frame drew it, where no card is
    // over it (the label of a figure drawn across several lines).
    let label_at = |pos: Pos2| {
        if hit_node(pos).is_some() {
            return None;
        }
        shell.canvas.extra_labels.iter().rev().find(|l| l.rect.contains(pos)).cloned()
    };
    let line_at = |pos: Pos2| {
        let (x, y) = view.to_canvas(pos);
        match hit(store, notations, grid, x, y) {
            Some(Hit::Edge(e)) => Some(e),
            _ => None,
        }
    };
    // The press as the diagram's kind reads it.
    let press = crate::kinds::Press {
        at: pos,
        clicked: resp.clicked(),
        // A third click in a row reads as a double one too: egui counts it a triple.
        double: resp.double_clicked() || resp.triple_clicked(),
        store,
        notations,
        d,
        selection,
        node_at: &hit_node,
        line_at: &line_at,
    };
    let cx = shell.cx_ref();
    let own = |press: &crate::kinds::Press<'_>| kind.and_then(|k| k.pointer(&cx, press));
    match shell.canvas.tool {
        Tool::Pan => Action::Nothing,
        Tool::Connect(tool) => {
            // The kind's own clicks come first (a figure drawn click by click).
            if let Some(action) = own(&press) {
                return action;
            }
            if (resp.drag_stopped_by(egui::PointerButton::Primary) || released) && shell.canvas.gesture.is_some() {
                return Action::Commit;
            }
            let Some(pos) = pos else { return Action::Nothing };
            if resp.drag_started_by(egui::PointerButton::Primary) && shell.canvas.gesture.is_none() {
                let from = origin.filter(|o| o.is_finite()).unwrap_or(pos);
                let Some((n, element)) = hit_node(from).and_then(|n| Some((n, part_of_node(kind, store, n)?))) else { return Action::Nothing };
                if let Some(why) = kind.and_then(|k| k.line_start_problem(&cx, store, tool, element)) {
                    return Action::Notice(why);
                }
                return match uuid(store, n) {
                    Some(from_node) => Action::Start(Gesture::Connect { tool, from_node, from }, None),
                    None => Action::Nothing,
                };
            }
            if resp.clicked() {
                return match hit_node(pos) {
                    Some(n) => Action::Select(uuid(store, node_target(store, notations, n)).into_iter().collect()),
                    None => Action::Nothing,
                };
            }
            Action::Nothing
        }
        Tool::Link => {
            // Pressed on a note and dragged onto a card or a line, as the note's
            // own link handle does.
            if (resp.drag_stopped_by(egui::PointerButton::Primary) || released) && shell.canvas.gesture.is_some() {
                return Action::Commit;
            }
            let Some(pos) = pos else { return Action::Nothing };
            if resp.drag_started_by(egui::PointerButton::Primary) && shell.canvas.gesture.is_none() {
                let from = origin.filter(|o| o.is_finite()).unwrap_or(pos);
                return match hit_node(from).filter(|n| element_of(store, *n).is_none()).and_then(|n| uuid(store, n)) {
                    Some(note) => Action::Start(Gesture::LinkNote { note }, None),
                    None => Action::Nothing,
                };
            }
            if resp.clicked() {
                return match hit_node(pos) {
                    Some(n) => Action::Select(uuid(store, node_target(store, notations, n)).into_iter().collect()),
                    None => Action::Nothing,
                };
            }
            Action::Nothing
        }
        Tool::Note => match (resp.clicked(), pos) {
            (true, Some(pos)) => match hit_node(pos) {
                Some(n) => Action::Select(uuid(store, node_target(store, notations, n)).into_iter().collect()),
                None => {
                    let (x, y) = view.to_canvas(pos);
                    Action::PlaceNote(x, y)
                }
            },
            _ => Action::Nothing,
        },
        Tool::Place(tool) => match (resp.clicked(), pos) {
            (true, Some(pos)) => match hit_node(pos) {
                Some(n) => Action::Select(uuid(store, node_target(store, notations, n)).into_iter().collect()),
                None => {
                    let (x, y) = view.to_canvas(pos);
                    Action::Place(tool, x, y)
                }
            },
            _ => Action::Nothing,
        },
        Tool::Select => {
            if (resp.drag_stopped_by(egui::PointerButton::Primary) || released) && shell.canvas.gesture.is_some() {
                return Action::Commit;
            }
            let Some(pos) = pos else { return Action::Nothing };
            // The kind's own clicks come before a drag starts (a step waiting for the element it
            // needs).
            if let Some(action) = own(&press) {
                return action;
            }
            if resp.drag_started_by(egui::PointerButton::Primary) && shell.canvas.gesture.is_none() {
                // The gesture starts where the button went down, not where the pointer is now.
                let from = origin.filter(|o| o.is_finite()).unwrap_or(pos);
                // A cardinality text, grabbed where the last frame drew it, unless a card or its
                // handle is over it there.
                if handle_at(store, notations, d, selection, view, from).is_none()
                    && hit_node(from).is_none()
                    && let Some(t) = shell.canvas.ends.iter().find(|t| t.rect.contains(from))
                {
                    return Action::Start(Gesture::EndText { edge: t.edge, end: t.end, from, centre: t.rect.center(), anchor: t.anchor }, None);
                }
                if let Some((n, corner)) = handle_at(store, notations, d, selection, view, from)
                    && let Some(id) = uuid(store, n)
                {
                    return Action::Start(Gesture::Resize { node: id, corner, base: unit_rect(store, notations, n), from }, None);
                }
                // Such a label moves on this diagram alone: its node when it has one, else the
                // diagram's kind places it where it is let go.
                if let Some(l) = label_at(from) {
                    return match l.node {
                        Some(node) => Action::Start(Gesture::Move { nodes: vec![node], from }, Some(l.element)),
                        None => Action::Start(Gesture::ExtraLabel { element: l.element, from, rect: l.rect }, Some(l.element)),
                    };
                }
                return match hit_node(from) {
                    Some(n) => {
                        let (nodes, select_first) = if is_selected(store, notations, selection, n) {
                            (selected_nodes(store, notations, d, selection, n), None)
                        } else {
                            // The press selects what a click on the node selects, and the drag
                            // moves every node that selection takes in, as the next drag would:
                            // the pressed node, and any other whose element is the target or whose
                            // click selects it too. Where nothing else is, the node alone.
                            let target = node_target(store, notations, n);
                            (selected_nodes(store, notations, d, &[target], n), uuid(store, target))
                        };
                        Action::Start(Gesture::Move { nodes, from }, select_first)
                    }
                    None => {
                        let (x, y) = view.to_canvas(from);
                        match hit(store, notations, grid, x, y) {
                            // A right-angled line's middle segment slides; the rest of a line holds.
                            Some(Hit::Edge(e)) => match (segment_at(store, grid, e, x, y, f64::from(SEGMENT_REACH / view.zoom)), uuid(store, e)) {
                                (Some((index, route)), Some(edge)) => {
                                    let element = store.get(e, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref()).unwrap_or(e);
                                    let element = notations.selects_as(store, element);
                                    Action::Start(Gesture::Segment { edge, index, route, from }, uuid(store, element))
                                }
                                _ => Action::Nothing,
                            },
                            _ => Action::Start(Gesture::Marquee { from }, None),
                        }
                    }
                };
            }
            // A right click means what the diagram's kind says first (a menu of its own for a
            // figure, or for several lines at once).
            if resp.secondary_clicked()
                && let Some(action) = kind.and_then(|k| k.secondary_click(&cx, &press))
            {
                return action;
            }
            // Its element menu, where the kind answers one for what the card shows.
            if resp.secondary_clicked()
                && let Some(n) = hit_node(pos)
                && let Some(element) = part_of_node(kind, store, n)
                && kind.is_some_and(|k| k.menu(store, element, resp.ctx.os() == egui::os::OperatingSystem::Mac).is_some())
                && let (Some(node), Some(element)) = (uuid(store, n), uuid(store, element))
            {
                return Action::Menu(ElementMenu { node, element, at: pos });
            }
            // A double click puts a moved cardinality text back, or a line's dragged route.
            if resp.double_clicked() && hit_node(pos).is_none() {
                if let Some(t) = shell.canvas.ends.iter().find(|t| t.rect.contains(pos))
                    && let Some(e) = store.by_uuid(t.edge)
                    && end_label(store, e, t.end).is_some()
                {
                    return Action::ResetEnd(t.edge, t.end);
                }
                let (x, y) = view.to_canvas(pos);
                if let Some(Hit::Edge(e)) = hit(store, notations, grid, x, y)
                    && !store.list(e, archforge_diagram::edge::WAYPOINT).unwrap_or_default().is_empty()
                    && let Some(id) = uuid(store, e)
                {
                    return Action::ResetRoute(id);
                }
            }
            // A third click in a row still opens; egui counts it as a triple click.
            if (resp.double_clicked() || resp.triple_clicked())
                && let Some(n) = hit_node(pos)
                && element_of(store, n).is_none()
                && let Some(node) = uuid(store, n)
            {
                return Action::EditNote(node);
            }
            // A double click on a card that renames in place alone (one that takes no part in the
            // gestures): it renames.
            if (resp.double_clicked() || resp.triple_clicked())
                && let Some(n) = hit_node(pos)
                && let Some(e) = element_of(store, n).filter(|e| kind.is_some_and(|k| k.renames_in_place(store, *e)))
                && let (Some(node), Some(e)) = (uuid(store, n), uuid(store, e))
            {
                return Action::Rename(node, e);
            }
            // A double click on a card a kind of the shell opens whole opens its element's editor,
            // with no row: every kind the shell knows is asked.
            if (resp.double_clicked() || resp.triple_clicked())
                && let Some(n) = hit_node(pos)
                && let Some(e) = element_of(store, n)
                && shell.kinds.iter().any(|k| k.opens_on_double_click(store, e))
                && let Some(id) = uuid(store, e)
            {
                return Action::Open(id, None);
            }
            // A double click on a card: its header renames it in place, a row opens its editor there.
            if (resp.double_clicked() || resp.triple_clicked())
                && let Some(n) = hit_node(pos)
                && let Some(entity) = part_of_node(kind, store, n)
                && let (Some(node), Some(entity_id)) = (uuid(store, n), uuid(store, entity))
            {
                let rect = view.rect(&drawn_bounds(store, notations, n));
                let y_units = (pos.y - rect.top()) / view.zoom;
                if y_units < CARD_HEADER {
                    return Action::Rename(node, entity_id);
                }
                // The row under the pointer, counted across the card's compartments.
                let card = shell.session.as_ref().and_then(|s| s.view().of_element(store, entity)?.card(store, entity, d));
                let row = match card {
                    Some(card) => crate::canvas::row_at(&card, y_units),
                    None => {
                        let row = ((y_units - (CARD_FIRST_ROW - 4.0)) / CARD_ROW).floor();
                        (row >= 0.0).then_some(row as usize)
                    }
                };
                return Action::Open(entity_id, row);
            }
            if resp.clicked()
                && let Some(l) = label_at(pos)
            {
                return if shift { Action::Toggle(l.element) } else { Action::Select(vec![l.element]) };
            }
            if resp.clicked() {
                let (x, y) = view.to_canvas(pos);
                // A part of a card its kind drew outside it is the card's, over any line that crosses
                // it; a card and a part over each other give the one drawn on top.
                let target = match (hit_node(pos), hit(store, notations, grid, x, y)) {
                    (Some(n), _) => node_target(store, notations, n),
                    (None, Some(Hit::Edge(e))) => line_target(store, notations, e),
                    (None, _) => d,
                };
                let Some(id) = uuid(store, target) else { return Action::Nothing };
                return if shift && target != d { Action::Toggle(id) } else { Action::Select(vec![id]) };
            }
            Action::Nothing
        }
    }
}

/// Whether the press that closed a menu over the canvas is still under way or let go this frame
/// (`canvas::State::dismissing`): the canvas takes nothing from it. It ends as the button lets go.
pub(crate) fn dismissing(shell: &mut Shell, ui: &egui::Ui) -> bool {
    let dismissing = shell.canvas.dismissing;
    if dismissing && ui.input(|i| i.pointer.primary_released() || !i.pointer.any_down()) {
        shell.canvas.dismissing = false;
    }
    dismissing
}

/// Reads and applies what the pointer asked for this frame.
pub(crate) fn pointer(shell: &mut Shell, ui: &egui::Ui, resp: &egui::Response, view: View, grid: &Grid, d: Obj) {
    let (shift, origin, released) = ui.input(|i| (i.modifiers.shift, i.pointer.press_origin(), i.pointer.primary_released()));
    let pointer = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.hover_pos()));
    let kind = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d));
    // The press that closed a menu of kinds ends with the menu: its release places nothing.
    let dismissing = dismissing(shell, ui);
    let action = match shell.session.as_ref() {
        _ if dismissing => Action::Nothing,
        Some(s) => {
            let selection = s.view().selection.clone();
            decide(shell, resp, view, grid, s.doc(), s.view(), d, &selection, shift, origin, released)
        }
        None => Action::Nothing,
    };
    if resp.clicked() || resp.drag_started() || resp.secondary_clicked() {
        shell.canvas.focused = true;
        shell.canvas.menu = None;
        shell.notation_states.canvas_pressed();
    }
    let refused = !only_looks(&action) && (shell.looking_only() || crate::effective_view::refused(shell));
    match if refused { Action::Nothing } else { action } {
        Action::Nothing => {}
        Action::Own(run) => shell.cx(|cx| run(cx)),
        Action::Select(ids) => select(shell, ids),
        Action::Toggle(id) => {
            let mut ids: Vec<Uuid> =
                shell.session.as_ref().map(|s| s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect()).unwrap_or_default();
            if let Some(i) = ids.iter().position(|x| *x == id) {
                ids.remove(i);
            } else {
                ids.push(id);
            }
            select(shell, ids);
        }
        Action::Notice(why) => shell.canvas.notice = Some(why),
        Action::Start(gesture, select_first) => {
            if let Some(id) = select_first {
                select(shell, vec![id]);
            }
            shell.canvas.gesture = Some(gesture);
        }
        Action::Commit => commit(shell, view, d, pointer, shift, resp.rect),
        Action::Place(tool, x, y) => {
            if let Some(kind) = kind {
                shell.cx(|cx| kind.place(cx, tool, d, x, y));
            }
        }
        Action::Menu(m) => shell.canvas.menu = Some(m),
        Action::Rename(node, element) => open_rename(shell, node, element),
        Action::PlaceNote(x, y) => place_note(shell, d, x, y),
        Action::EditNote(node) => {
            let text = shell.session.as_ref().and_then(|s| {
                s.doc().by_uuid(node).map(|n| s.doc().get(n, node::TEXT).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())
            });
            if let Some(text) = text {
                shell.canvas.note_edit = Some(NoteEdit::new(node, text));
            }
        }
        Action::Open(element, row) => {
            if let Some(kind) = kind {
                shell.cx(|cx| kind.open(cx, element, row));
            }
        }
        Action::ResetEnd(edge, end) => {
            let label = shell.session.as_ref().and_then(|s| s.doc().by_uuid(edge).and_then(|e| end_label(s.doc(), e, end)));
            if let Some(label) = label
                && let Err(e) = run(shell, "diagram.unlabel", json!({ "label": label.to_string() }))
            {
                shell.canvas.notice = Some(e);
            }
        }
        Action::ResetRoute(edge) => {
            if let Err(e) = run(shell, "diagram.route", json!({ "edge": edge.to_string(), "points": [] })) {
                shell.canvas.notice = Some(e);
            }
        }
    }
    // What the pointer may grab: a cardinality text moves, a right-angled line's segment slides
    // across.
    if shell.canvas.gesture.is_none()
        && shell.canvas.tool == Tool::Select
        && let Some(at) = ui.input(|i| i.pointer.hover_pos()).filter(|at| resp.rect.contains(*at))
    {
        let over_node = shell.session.as_ref().is_some_and(|s| {
            let (x, y) = view.to_canvas(at);
            matches!(hit(s.doc(), s.view(), grid, x, y), Some(Hit::Node(_)))
        });
        if !over_node && shell.canvas.ends.iter().any(|t| t.rect.contains(at)) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        } else if let Some(session) = shell.session.as_ref() {
            let (store, (x, y)) = (session.doc(), view.to_canvas(at));
            if let Some(Hit::Edge(e)) = hit(store, session.view(), grid, x, y)
                && let Some((k, route)) = segment_at(store, grid, e, x, y, f64::from(SEGMENT_REACH / view.zoom))
            {
                let level = (route[k].1 - route[k + 1].1).abs() < 1e-6;
                ui.ctx().set_cursor_icon(if level { egui::CursorIcon::ResizeVertical } else { egui::CursorIcon::ResizeHorizontal });
            }
        }
    }
}

/// The label that holds where the user put the cardinality text at `end` of line `e`.
fn end_label(store: &Store, e: Obj, end: u8) -> Option<Uuid> {
    let kind = if end == 0 { "from_end" } else { "to_end" };
    store
        .list(e, archforge_diagram::edge::LABEL)
        .unwrap_or_default()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .find(|l| store.get(*l, archforge_diagram::label::KIND).ok().and_then(|v| v.as_str().map(|k| k == kind)).unwrap_or(false))
        .and_then(|l| uuid(store, l))
}

/// Ends the gesture: a move or a resize as one engine step, a marquee as a selection.
fn commit(shell: &mut Shell, view: View, d: Obj, pointer: Option<Pos2>, shift: bool, canvas: Rect) {
    let Some(gesture) = shell.canvas.gesture.take() else { return };
    let Some(pointer) = pointer.filter(|p| p.is_finite()) else { return };
    match gesture {
        Gesture::Move { nodes, from } => {
            let delta = (pointer - from) / view.zoom;
            if delta.length() < DRAG_MIN {
                return;
            }
            // Only the layout changes, wherever the nodes are let go: over another card or the path
            // bar too, ownership stays (AR-566).
            let ids: Vec<String> = nodes.iter().map(Uuid::to_string).collect();
            if let Err(e) = run(shell, "diagram.move", json!({ "nodes": ids, "dx": delta.x as f64, "dy": delta.y as f64 })) {
                shell.canvas.notice = Some(e);
            }
        }
        Gesture::Resize { node, corner, base, from } => {
            let Some(session) = shell.session.as_mut() else { return };
            let drawn = resized(base, corner, (pointer - from) / view.zoom, least_drawn(session.doc(), session.view(), node));
            if (drawn.min - base.min).length() < DRAG_MIN && (drawn.size() - base.size()).length() < DRAG_MIN {
                return;
            }
            let r = stored_of(session.doc(), session.view(), node, base, drawn);
            let node = node.to_string();
            let (dx, dy) = ((r.left() - base.left()) as f64, (r.top() - base.top()) as f64);
            let (w, h) = (r.width() as f64, r.height() as f64);
            let out = session.batch(&tr("Resize"), |b| {
                if dx.abs() >= DRAG_MIN as f64 || dy.abs() >= DRAG_MIN as f64 {
                    b.execute("diagram.move", &json!({ "nodes": [&node], "dx": dx, "dy": dy }))?;
                }
                b.execute("diagram.resize", &json!({ "node": &node, "width": w, "height": h }))?;
                Ok(())
            });
            if let Err(e) = out {
                shell.canvas.notice = Some(crate::panels::refusal(shell.notation_uis, &e));
            }
        }
        Gesture::EndText { edge, end, from, centre, anchor } => {
            if (pointer - from).length() / view.zoom < DRAG_MIN {
                return;
            }
            // Kept as the text's centre from its line's end, in diagram units, so it moves with it.
            let at = (centre + (pointer - from) - anchor) / view.zoom;
            let old = shell.session.as_ref().and_then(|s| s.doc().by_uuid(edge).and_then(|e| end_label(s.doc(), e, end)));
            let Some(session) = shell.session.as_mut() else { return };
            let (kind, place) = if end == 0 { ("from_end", "source") } else { ("to_end", "target") };
            let out = session.batch(&tr("Move cardinality"), |b| {
                if let Some(old) = old {
                    b.execute("diagram.unlabel", &json!({ "label": old.to_string() }))?;
                }
                b.execute("diagram.label", &json!({ "edge": edge.to_string(), "kind": kind, "at": place, "dx": at.x as f64, "dy": at.y as f64 }))?;
                Ok(())
            });
            if let Err(e) = out {
                shell.canvas.notice = Some(crate::panels::refusal(shell.notation_uis, &e));
            }
        }
        Gesture::Segment { edge, index, route, from } => {
            let by = (pointer - from) / view.zoom;
            if by.length() < DRAG_MIN || route.len() < 2 {
                return;
            }
            // The corners between the ends become the line's waypoints; a line straight across keeps
            // both its ends, which the route then meets its cards at.
            let moved = slid(&route, index, by);
            let kept = if moved.len() == 2 { &moved[..] } else { &moved[1..moved.len() - 1] };
            let points: Vec<serde_json::Value> = kept.iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
            if let Err(e) = run(shell, "diagram.route", json!({ "edge": edge.to_string(), "points": points })) {
                shell.canvas.notice = Some(e);
            }
        }
        Gesture::Connect { tool, from_node, from } => {
            let Some(kind) = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d)) else { return };
            if let Some(to_node) = node_at(shell, view, d, pointer) {
                shell.cx(|cx| kind.connect(cx, tool, d, from_node, to_node));
                // The line drawn, the tool hands back to Select, as the placing tools do.
                shell.canvas.tool = Tool::Select;
            } else if canvas.contains(pointer) && (pointer - from).length() / view.zoom >= DRAG_MIN {
                // Dropped on empty canvas: a new element there, joined to the one the drag began on.
                let (x, y) = view.to_canvas(pointer);
                shell.cx(|cx| kind.connect_to_new(cx, tool, d, from_node, x, y));
                shell.canvas.tool = Tool::Select;
            }
        }
        Gesture::ExtraLabel { element, from, rect } => {
            if ((pointer - from) / view.zoom).length() < DRAG_MIN {
                return;
            }
            let (x, y) = view.to_canvas(rect.min + (pointer - from));
            let Some(kind) = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d)) else { return };
            shell.cx(|cx| kind.place_label(cx, d, element, x, y));
        }
        Gesture::Reconnect { element, source, at, .. } => {
            let Some(kind) = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d)) else { return };
            if let Some(to_node) = node_at(shell, view, d, pointer) {
                shell.cx(|cx| kind.reconnect(cx, element, source, to_node, at));
            }
        }
        Gesture::LinkNote { note } => {
            if let Some(target) = link_target(shell, view, d, pointer) {
                let ids = shell.session.as_ref().and_then(|s| s.doc().uuid(d).ok());
                if let Some(diagram) = ids
                    && let Err(e) = run(
                        shell,
                        "diagram.link-note",
                        json!({ "diagram": diagram.to_string(), "note": note.to_string(), "target": target.to_string() }),
                    )
                {
                    shell.canvas.notice = Some(e);
                } else {
                    // The link drawn, the tool hands back to Select, as the placing tools do.
                    shell.canvas.tool = Tool::Select;
                }
            } else {
                shell.canvas.notice = Some(tr("Drop the link on an element or a relationship's line"));
            }
        }
        Gesture::Marquee { from } => {
            let area = Rect::from_two_pos(from, pointer);
            let Some(session) = shell.session.as_ref() else { return };
            let store = session.doc();
            let mut ids: Vec<Uuid> = if shift { session.view().selection.iter().filter_map(|o| uuid(store, *o)).collect() } else { Vec::new() };
            // Each card where the canvas drew it, as the index it drew from holds it (AR-946).
            let grid = archforge_shell_api::canvas::current_grid(&shell.canvas, session, d);
            let drawn = |n: Obj| grid.rect(n).unwrap_or_else(|| drawn_bounds(store, session.view(), n));
            for n in outermost(store, session.view(), d, |n| view.rect(&drawn(n)).intersects(area)) {
                if let Some(id) = uuid(store, node_target(store, session.view(), n))
                    && !ids.contains(&id)
                {
                    ids.push(id);
                }
            }
            if ids.is_empty() {
                ids.extend(uuid(store, d));
            }
            select(shell, ids);
        }
    }
}

/// What a note link dropped at `at` points at: the card under it, else the line nearest it.
fn link_target(shell: &Shell, view: View, d: Obj, at: Pos2) -> Option<Uuid> {
    if let Some(n) = node_at(shell, view, d, at) {
        return Some(n);
    }
    let session = shell.session.as_ref()?;
    let store = session.doc();
    let (x, y) = view.to_canvas(at);
    let shows_element = |e: Obj| store.get(e, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref()).is_some();
    crate::canvas::grid(store, session.view(), d).hit_edge(x, y, shows_element).and_then(|e| uuid(store, e))
}

/// What of the selection the open diagram `d` shows ([`archforge_shell_api::editing::selected_here`]):
/// what the keys on its lines act on.
fn selected_here(shell: &Shell, d: Obj) -> archforge_shell_api::editing::Here {
    let Some(session) = shell.session.as_ref() else { return Default::default() };
    let store = session.doc();
    let also = |lines: &[Obj]| crate::kinds::kind_of(shell, store, d).map(|k| k.also_selects(store, lines)).unwrap_or_default();
    archforge_shell_api::editing::selected_here(store, session.view(), d, &session.view().selection, also)
}

/// Whether what is selected on diagram `d` is one note link; it is removed (Delete), and true is given.
fn remove_selected_link(shell: &mut Shell, d: Obj) -> bool {
    let here = selected_here(shell, d);
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return false };
    let link = match here.figures.as_slice() {
        [e] if here.elements.is_empty() && store.class_of(*e).ok() == Some(archforge_diagram::EDGE) => uuid(store, *e),
        _ => None,
    };
    let Some(link) = link else { return false };
    if let Err(e) = run(shell, "diagram.disconnect", json!({ "edge": link.to_string() })) {
        shell.canvas.notice = Some(e);
    }
    true
}

/// Removes the elements of the lines selected on diagram `d`, of any notation, with
/// the lines that show them, as one undo step, and says so in the toast with Undo; false when one of
/// them is no such line. When something goes with them, as their notation says, the delete dialog asks
/// first ([`remove_or_ask_cx`]). An element its notation also draws as a card is never deleted from the
/// model here, card or no card: Delete on its line takes it from the diagram, and only ⇧⌫ and its dialog
/// delete it. One whose line its notation says is layout alone
/// ([`crate::notation_ui::NotationUi::line_is_layout`]) is passed over.
pub fn remove_selected_line(shell: &mut Shell, d: Obj) -> bool {
    let here = selected_here(shell, d);
    let Some(session) = shell.session.as_ref() else { return false };
    let store = session.doc();
    let layout = |e: &Obj| crate::notation_ui::of(shell.notation_uis, store, *e).is_some_and(|ui| ui.line_is_layout(store, *e));
    let elements: Vec<Obj> = here.elements.into_iter().filter(|e| !layout(e)).collect();
    let line_alone = |e: &Obj| {
        let (_, edges, nodes) = archforge_diagram::views_of(store, *e);
        !edges.is_empty() && nodes.is_empty() && !session.view().drawn_as_card(store, *e)
    };
    if elements.is_empty() || !elements.iter().all(line_alone) {
        return false;
    }
    let ui = elements.first().and_then(|e| crate::notation_ui::of(shell.notation_uis, store, *e));
    let word = match elements.as_slice() {
        [one] => ui.and_then(|ui| ui.words(store, *one)).map(|w| w.word).unwrap_or_default(),
        _ => crate::i18n::trn("{n} element", "{n} elements", elements.len() as u64),
    };
    match shell.cx(|cx| remove_or_ask_cx(cx, &elements)) {
        Some(Ok(removal)) => {
            // The one notation that gives the toast names what went with them.
            let text = ui.map_or_else(|| crate::i18n::fmt(&tr("{what} removed"), &[("what", &word)]), |ui| ui.removed_text(&word, &removal));
            let undo_label = shell.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
            shell.canvas.toast = Some(crate::canvas::Toast { text, until: shell.frames.saturating_add(crate::canvas::TOAST_FRAMES), undo_label });
            crate::notation_ui::say_after(shell, removal.after, "");
        }
        Some(Err(e)) => shell.canvas.notice = Some(e),
        None => {}
    }
    true
}

/// The topmost node of `d` under a screen point whose element takes part in the diagram kind's
/// gestures: on its card, the one drawn on top where cards overlap (a card its notation draws
/// behind the others lies under them, whatever their stored order), or on a part of one its kind
/// drew outside it, the one drawn on top where a card covers a part (AR-570). A card or a figure seen
/// through the empty margin of another comes before that one ([`archforge_diagram::grid::Outline`]). A
/// nested card counts where it lies outside its parent ([`outermost`]).
fn node_at(shell: &Shell, view: View, d: Obj, at: Pos2) -> Option<Uuid> {
    let session = shell.session.as_ref()?;
    let store = session.doc();
    let kind = crate::kinds::kind_of(shell, store, d);
    // Read each frame a line is drawn or an end moved: the index the canvas drew from, each card
    // where it holds it, measuring none again (AR-946).
    let grid = archforge_shell_api::canvas::current_grid(&shell.canvas, session, d);
    let drawn = |n: Obj| grid.rect(n).unwrap_or_else(|| drawn_bounds(store, session.view(), n));
    let mut under: Vec<Obj> = outermost(store, session.view(), d, |n| view.rect(&drawn(n)).contains(at))
        .into_iter()
        .filter(|n| part_of_node(kind, store, *n).is_some())
        .collect();
    grid.sort_drawn(&mut under);
    let (x, y) = view.to_canvas(at);
    let seen = |n: &&Obj| grid.outline(**n).is_some_and(|o| o.contains(x, y));
    let card = under.iter().rev().find(seen).or(under.last()).copied();
    let filled = under.iter().rev().find(|n| grid.fills(**n)).copied();
    on_top(shell, store, &grid, card, filled, at).filter(|n| part_of_node(kind, store, *n).is_some()).and_then(|n| uuid(store, n))
}

/// The nodes of `d` that `meets` holds for, in the diagram's order, each the outermost on its branch
/// of the node tree: a nested node is tried only where its parent fails, so a card within its parent
/// is met through the parent alone, as before, and one drawn past its parent's box, a link object's
/// with the rows a stale line gives back (AR-946), is met where it lies outside it. A node its
/// notation says holds a label is looked through, as [`hit`] looks through it: the label takes a
/// press only where a frame drew it. Containment is a tree, so the walk ends.
fn outermost(store: &Store, notations: &ProjectView, d: Obj, meets: impl Fn(Obj) -> bool) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut next = nodes_of(store, d);
    next.reverse();
    while let Some(n) = next.pop() {
        if notations.node_is_label(store, n) {
            continue;
        }
        if meets(n) {
            out.push(n);
        } else {
            let children = store.list(n, node::CHILD).unwrap_or_default();
            next.extend(children.iter().rev().filter_map(archforge_mof::Value::as_ref).filter(|c| store.is_alive(*c)));
        }
    }
    out
}

/// What is seen on top under a point: of the part of a card there and `filled`, the topmost card there that
/// fills its rectangle, the later in the grid's drawing order, nested nodes included, as the canvas draws
/// them (AR-113). A figure without a card is seen by its parts alone ([`archforge_diagram::grid::Outline`]),
/// so its empty rectangle hides neither. `card`, what the grid has there, is taken where no part is.
fn on_top(shell: &Shell, store: &Store, grid: &Grid, card: Option<Obj>, filled: Option<Obj>, at: Pos2) -> Option<Obj> {
    let Some(part) = part_at(shell, store, at) else { return card };
    filled.filter(|c| grid.drawn_at(*c) > grid.drawn_at(part)).or(Some(part))
}

/// The node of the part of a card its kind drew outside it in the last frame under a screen point,
/// the topmost first: the part takes a press as its card does
/// (`archforge_shell_api::kinds::DiagramKind::draw_card`).
fn part_at(shell: &Shell, store: &Store, at: Pos2) -> Option<Obj> {
    shell.canvas.card_parts.iter().rev().find(|t| t.rect.contains(at)).and_then(|t| store.by_uuid(t.node)).filter(|n| store.is_alive(*n))
}

/// Places a note at `(x, y)`, its centre under the click, and opens its text for typing.
fn place_note(shell: &mut Shell, d: Obj, x: f64, y: f64) {
    shell.canvas.notice = None;
    let Some(diagram_id) = shell.session.as_ref().and_then(|s| s.doc().uuid(d).ok()) else { return };
    let text = tr("Note");
    let params = json!({ "diagram": diagram_id.to_string(), "text": text, "x": (x - NOTE_SIZE.0 / 2.0).round(), "y": (y - NOTE_SIZE.1 / 2.0).round(), "width": NOTE_SIZE.0, "height": NOTE_SIZE.1 });
    match run(shell, "diagram.note", params) {
        Ok(v) => {
            if let Some(node) = v.get("id").and_then(|i| i.as_str()).and_then(Uuid::parse) {
                shell.canvas.note_edit = Some(NoteEdit::new(node, text));
                shell.canvas.focused = true;
            }
            // A creating tool makes one thing, then hands back to Select.
            shell.canvas.tool = Tool::Select;
        }
        Err(e) => shell.canvas.notice = Some(e),
    }
}

/// Commits the note's text, if the person changed it; an empty text is refused by the engine and stays
/// open. `entered` as [`commit_rename`] takes it.
fn commit_note(shell: &mut Shell, entered: bool) {
    let Some(edit) = shell.canvas.note_edit.clone() else { return };
    let current = shell.session.as_ref().and_then(|s| {
        s.doc().by_uuid(edit.node).map(|n| s.doc().get(n, node::TEXT).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())
    });
    if current.is_some_and(|now| !edit.retyped(&now)) {
        shell.canvas.note_edit = None;
        return;
    }
    match run(shell, "diagram.set-text", json!({ "node": edit.node.to_string(), "text": edit.text.trim() })) {
        Ok(_) => shell.canvas.note_edit = None,
        Err(e) => {
            if let Some(ne) = shell.canvas.note_edit.as_mut() {
                ne.refused = Some(e);
                ne.opened = entered;
            }
        }
    }
}

/// The note's text typed in place: a field over the note; Cmd/Ctrl+Enter, exactly, or the keyboard
/// leaving commits, though not for the in-window Edit menu, whose rows act on it; Escape closes, a
/// refusal stays under it.
fn note_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, rect: Rect, z: f32) {
    let paint = ui.painter().clone();
    let field = rect.shrink(6.0 * z);
    paint.rect_filled(field, 2.0 * z, p.surface);
    widgets::record_visible(ui, &mut shell.registry, "workspace.canvas.note", "field", field);
    let Some(ne) = shell.canvas.note_edit.as_mut() else { return };
    let fresh = std::mem::take(&mut ne.opened);
    let id = widgets::egui_id("workspace.canvas.note");
    let edit = egui::TextEdit::multiline(&mut ne.text)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(types::UI.scaled(z).font())
        .text_color(p.text.into())
        .char_limit(archforge_diagram::rules::MAX_TEXT)
        .desired_width(field.width().max(0.0));
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(field.shrink(4.0 * z))));
    let _ = (*out.response).clone().accessible_name(tr("Note"));
    if fresh {
        out.response.request_focus();
    }
    if let Some(refused) = ne.refused.clone() {
        ux::text(&paint, pos2(rect.left(), rect.bottom() + 4.0 * z), &refused, types::CAPTION, p.amber, Some(rect.width().max(0.0)));
    }
    let has_focus = out.response.has_focus();
    let (enter, escape) =
        ui.input(|i| (crate::actions::chord_press(i, egui::Key::Enter, egui::Modifiers::COMMAND), i.key_pressed(egui::Key::Escape)));
    // Escape in another field is that field's: a refused text stays open without the keyboard (AR-1018).
    let own = archforge_shell_api::panels::keys_at_start(ui).is_none_or(|f| f == id);
    if escape && own {
        shell.canvas.note_edit = None;
    } else if (has_focus && enter) || (!fresh && crate::menu_bar::ends(shell, ui.ctx(), id, out.response.lost_focus(), has_focus)) {
        commit_note(shell, enter);
    }
}

/// Opens the name field in the header of `node` for the element it shows, holding the element's
/// name as it is; nothing opens when no project is open or the element is gone.
fn open_rename(shell: &mut Shell, node: Uuid, element: Uuid) {
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let Some(e) = store.by_uuid(element) else { return };
    let text = archforge_core::name_of(store, e);
    shell.canvas.rename = Some(NodeRename::new(node, element, text));
}

/// Commits the name typed in place, if the person changed it; a refusal keeps it open. Refused on Enter
/// (`entered`) it has the keyboard again, to be corrected; left another way it leaves the keyboard where it
/// went, as it would take what is typed there, in a dialog or the search, for the name (AR-1018).
fn commit_rename(shell: &mut Shell, entered: bool) {
    let Some(r) = shell.canvas.rename.clone() else { return };
    let current = shell.session.as_ref().and_then(|s| s.doc().by_uuid(r.element).map(|e| archforge_core::name_of(s.doc(), e)));
    if current.is_some_and(|now| !r.retyped(&now)) {
        shell.canvas.rename = None;
        return;
    }
    let kind = shell.session.as_ref().and_then(|s| {
        let d = s.doc().by_uuid(r.node).and_then(|n| archforge_diagram::diagram_of(s.doc(), n))?;
        crate::kinds::kind_of(shell, s.doc(), d)
    });
    let Some(kind) = kind else { return };
    match shell.cx(|cx| kind.rename(cx, r.element, r.text.trim())) {
        Ok(()) => shell.canvas.rename = None,
        Err(e) => {
            // The text is selected with it, so the name can be retyped.
            if let Some(rename) = shell.canvas.rename.as_mut() {
                rename.refused = Some(e);
                rename.opened = entered;
            }
        }
    }
}

/// Ends a name or a note's text still open on another diagram than `d`, whose own nodes the canvas draws now:
/// it is committed as on leaving the field and closes, for its field would stand on a diagram it does not
/// belong to and take what is typed there (AR-1073). Refused, it says why, as nothing else tells that it was
/// not taken. Where no field is drawn, as over a skill or Effective contents, it stays open unseen (AR-1022).
pub(crate) fn end_elsewhere(shell: &mut Shell, d: Obj) {
    let elsewhere = |node: Uuid| {
        let store = shell.session.as_ref().map(|s| s.doc());
        store.is_some_and(|s| s.by_uuid(node).and_then(|n| archforge_diagram::diagram_of(s, n)) != Some(d))
    };
    let name = shell.canvas.rename.as_ref().is_some_and(|r| elsewhere(r.node));
    let note = shell.canvas.note_edit.as_ref().is_some_and(|n| elsewhere(n.node));
    if name {
        commit_rename(shell, false);
        if let Some(refused) = shell.canvas.rename.take().and_then(|r| r.refused) {
            shell.canvas.notice = Some(refused);
        }
    }
    if note {
        commit_note(shell, false);
        if let Some(refused) = shell.canvas.note_edit.take().and_then(|n| n.refused) {
            shell.canvas.notice = Some(refused);
        }
    }
}

/// [`unplace_cx`] over the whole shell, for code not on the narrow context yet.
pub(crate) fn unplace(shell: &mut Shell, nodes: Vec<Uuid>) {
    shell.cx(|cx| unplace_cx(cx, nodes));
}

/// [`ask_delete_cx`] over the whole shell, for code not on the narrow context yet.
pub(crate) fn ask_delete(shell: &mut Shell, node: Uuid, entity: Uuid) {
    shell.cx(|cx| ask_delete_cx(cx, node, entity));
}

/// Draws what sits over the diagram: the marquee, a selected node's adorners, the Arrange bar,
/// the name typed in place and the element menu, with the notations' drafts, rows and menus each at
/// its layer among them ([`crate::notation_ui::Layer`]); then reads the keys.
pub(crate) fn overlays(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    r: Rect,
    view: View,
    d: Obj,
    overrides: &BTreeMap<Uuid, Rect>,
    painted: Option<&crate::canvas::Painted>,
) {
    let paint = ui.painter().with_clip_rect(r);
    let kind = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d));
    // Where a node is drawn on screen, as the frame painted it: where the frame put it while the store
    // is as it was then, else read from the index the canvas drew from, a drag's preview where it has
    // one, so no node is measured again (AR-946).
    let painted = painted.filter(|at| shell.session.as_ref().is_some_and(|s| at.session == (s.history(), s.doc().changes()))).map(|at| &at.at);
    let grid = shell.session.as_ref().map(|s| archforge_shell_api::canvas::current_grid(&shell.canvas, s, d));
    let drawn = |s: &archforge_notations::Session, n: Obj| match (painted.and_then(|at| at.get(&n)), &grid) {
        (Some((_, on_screen)), _) => *on_screen,
        (None, Some(grid)) => archforge_shell_api::canvas::drawn_node(s.doc(), s.view(), &view, overrides, grid, n).1,
        (None, None) => view.rect(&drawn_bounds(s.doc(), s.view(), n)),
    };
    if let Some(Gesture::Connect { from_node, .. }) = shell.canvas.gesture
        && let Some(kind) = kind
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
    {
        let target = node_at(shell, view, d, pointer)
            .and_then(|id| shell.session.as_ref()?.doc().by_uuid(id))
            .map(|n| shell.session.as_ref().map(|s| drawn(s, n)).unwrap_or(Rect::NOTHING));
        kind.live_line(&shell.cx_ref(), &paint, p, view, from_node, pointer, target);
    }
    // A note link being drawn: dashed from the note to the pointer.
    if let Some(Gesture::LinkNote { note }) = shell.canvas.gesture
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
        && let Some(rect) = shell.session.as_ref().and_then(|s| s.doc().by_uuid(note).map(|n| drawn(s, n)))
    {
        let start = crate::canvas::exit_point(rect, pointer);
        let z = view.zoom;
        let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), p.accent);
        paint.extend(egui::Shape::dashed_line(&[start, pointer], stroke, 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
    }
    // A line's end being moved: dashed from the end that stays to the pointer, the element under
    // the pointer ringed.
    if let Some(Gesture::Reconnect { fixed, .. }) = shell.canvas.gesture
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
    {
        let z = view.zoom;
        let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), p.accent);
        paint.extend(egui::Shape::dashed_line(&[fixed, pointer], stroke, 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
        let target = node_at(shell, view, d, pointer).and_then(|id| shell.session.as_ref()?.doc().by_uuid(id));
        if let Some(rect) = target.and_then(|n| shell.session.as_ref().map(|s| drawn(s, n))) {
            paint.rect_stroke(rect.expand(3.0), 6.0, Stroke::new(2.0, p.accent), StrokeKind::Outside);
        }
    }
    // What the notations draw over the canvas, each at its place: a line drafted, not in the model
    // yet; a row typed in place on a card; their own menus.
    let on = Overlaid { p, r, view, d, overrides };
    crate::notation_ui::overlays(shell, ui, Layer::Drafts, &on);
    if let Some(Gesture::Marquee { from }) = shell.canvas.gesture
        && let Some(to) = ui.input(|i| i.pointer.hover_pos())
    {
        let area = Rect::from_two_pos(from, to);
        paint.rect_filled(area, 2.0, p.accent_tint.gamma_multiply(0.6));
        paint.rect_stroke(area, 2.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    }
    // What is selected on this diagram, read once.
    let (single, many, rename_rect, note) = match shell.session.as_ref() {
        Some(s) => {
            let store = s.doc();
            let selection = &s.view().selection;
            let selected: Vec<(Obj, Uuid, Rect)> = nodes_of(store, d)
                .into_iter()
                .filter(|n| is_selected(store, s.view(), selection, *n))
                .filter_map(|n| {
                    let id = uuid(store, n)?;
                    Some((n, id, drawn(s, n)))
                })
                .collect();
            let single = match selected.as_slice() {
                [(n, id, rect)] => part_of_node(kind, store, *n).and_then(|e| uuid(store, e)).map(|e| (*id, e, *rect)),
                _ => None,
            };
            // A selected note alone: its link handle.
            let note = match selected.as_slice() {
                [(n, id, rect)] if element_of(store, *n).is_none() => Some((*id, *rect)),
                _ => None,
            };
            let many: Vec<(Uuid, Rect)> = if selected.len() >= 2 { selected.iter().map(|(_, id, rect)| (*id, *rect)).collect() } else { Vec::new() };
            let rename_rect = shell.canvas.rename.as_ref().and_then(|rn| store.by_uuid(rn.node)).map(|n| drawn(s, n));
            (single, many, rename_rect, note)
        }
        None => (None, Vec::new(), None, None),
    };
    if let Some((node, entity, rect)) = single
        && let Some(kind) = kind
        && shell.canvas.gesture.is_none()
    {
        adorners(shell, ui, p, r, kind, rect, node, entity);
    }
    if let Some((note, rect)) = note
        && shell.canvas.gesture.is_none()
        && shell.canvas.note_edit.is_none()
    {
        link_handle(shell, ui, p, r, rect, note);
    }
    if !many.is_empty() && shell.canvas.gesture.is_none() {
        arrange_bar(shell, ui, p, r, view, &many);
    }
    if let Some(kind) = kind
        && shell.canvas.gesture.is_none()
    {
        line_ends(shell, ui, p, r, view, d, kind);
    }
    if let Some(rect) = rename_rect {
        rename_field(shell, ui, p, rect, view.zoom);
    }
    crate::notation_ui::overlays(shell, ui, Layer::Rows, &on);
    let note_rect = shell.session.as_ref().and_then(|s| shell.canvas.note_edit.as_ref().and_then(|ne| s.doc().by_uuid(ne.node)).map(|n| drawn(s, n)));
    if let Some(rect) = note_rect {
        note_field(shell, ui, p, rect, view.zoom);
    }
    if let Some(menu) = shell.canvas.menu.clone() {
        element_menu(shell, ui, p, r, &menu);
    }
    crate::notation_ui::overlays(shell, ui, Layer::Menus, &on);
    keyboard(shell, ui, d);
}

/// The selected line element of `d`, the route of each line of it drawn there and its ends' marks,
/// when one line is selected: every line of it, as a file or a merge may draw an element twice on one
/// diagram, each keeping its handles; a line the canvas cannot route left out. Read each frame, so a
/// selection with no line on `d`, a card's, reads no index, and the routes are those the canvas drew
/// ([`archforge_shell_api::canvas::current_grid`]).
fn selected_line(
    canvas: &archforge_shell_api::canvas::State,
    session: &archforge_notations::Session,
    d: Obj,
) -> Option<(Uuid, Vec<Vec<(f64, f64)>>, [archforge_diagram::figure::EndMark; 2])> {
    let (store, view) = (session.doc(), session.view());
    let [element] = view.selection.as_slice() else { return None };
    // Its notation says whether its line has handles: a leg of a figure drawn on a node moves only
    // its far end, by its own handle; a card's element has no line, but an element drawn as both a
    // card and a line has both, and its line keeps its handles.
    if !view.line_handles(store, *element) {
        return None;
    }
    let (_, edges, _) = archforge_diagram::views_of(store, *element);
    let here: Vec<Obj> = edges.into_iter().filter(|e| store.container(*e).ok().flatten().is_some_and(|(c, _)| c == d)).collect();
    if here.is_empty() {
        return None;
    }
    let grid = archforge_shell_api::canvas::current_grid(canvas, session, d);
    let routes: Vec<Vec<(f64, f64)>> = here.into_iter().filter_map(|e| Some(grid.line(e)?.to_vec())).collect();
    if routes.is_empty() {
        return None;
    }
    let line = view.of_element(store, *element).and_then(|n| n.line(store, *element)).unwrap_or_default();
    Some((uuid(store, *element)?, routes, [line.ends[0].mark, line.ends[1].mark]))
}

/// A selected line's two end handles, each on the line clear of its end's mark so the mark shows
/// whole, on the end itself where it has none, the two kept apart on screen
/// ([`crate::canvas::end_handles_at`]): each drags onto another element to move that end there, and
/// says so on hover in the words of `kind`; a line it has none for shows no handles. An element drawn
/// twice on the diagram has handles on each of its lines, `workspace.canvas.line-end.source` and
/// `.target` on the first, with `.<k>` after them on the `k`th after it.
#[allow(clippy::too_many_arguments, reason = "the handles sit on a line over the canvas, for its kind")]
fn line_ends(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, view: View, d: Obj, kind: &'static dyn crate::kinds::DiagramKind) {
    if shell.looking_only() || shell.canvas.inspecting_effective() {
        return;
    }
    let shown = shell.session.as_ref().and_then(|s| {
        let (element, route, marks) = selected_line(&shell.canvas, s, d)?;
        let hint = kind.reconnects(s.doc(), s.doc().by_uuid(element)?)?;
        Some((element, route, marks, hint))
    });
    let Some((element, routes, marks, hint)) = shown else { return };
    for (k, route) in routes.iter().enumerate() {
        line_end_handles(shell, ui, p, r, view, (element, k), route, marks, &hint);
    }
}

/// The two end handles of the `k`th line of `element` drawn on the diagram, along `route`
/// ([`line_ends`]).
#[allow(clippy::too_many_arguments, reason = "the handles sit on one line over the canvas, for its element")]
fn line_end_handles(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    r: Rect,
    view: View,
    (element, k): (Uuid, usize),
    route: &[(f64, f64)],
    marks: [archforge_diagram::figure::EndMark; 2],
    hint: &str,
) {
    let mut screen: Vec<Pos2> = route.iter().map(|(x, y)| view.to_screen(*x, *y)).collect();
    // An end a kind moved off its node's border in the last frame starts where it moved to.
    let n = screen.len();
    for i in [0, n.saturating_sub(1)] {
        if let Some(at) = screen.get(i).copied()
            && let Some((_, outer)) = shell.canvas.moved_ends.iter().find(|(from, _)| (*from - at).length() < 0.5)
        {
            screen[i] = *outer;
        }
    }
    let (Some(a), Some(b)) = (screen.first().copied(), screen.last().copied()) else { return };
    // Both handles placed together, so their hit boxes never meet on screen.
    let [at_source, at_target] = crate::canvas::end_handles_at(&screen, marks, view.zoom);
    let paint = ui.painter().with_clip_rect(r);
    for (source, at, fixed) in [(true, at_source.unwrap_or(a), b), (false, at_target.unwrap_or(b), a)] {
        let handle = Rect::from_center_size(at, Vec2::splat(12.0));
        if !r.contains(at) {
            continue;
        }
        let radius = crate::canvas::END_HANDLE;
        paint.circle_filled(at, radius, p.surface);
        paint.circle_stroke(at, radius, Stroke::new(1.5, p.accent));
        let side = if source { "source" } else { "target" };
        let id = if k == 0 { format!("workspace.canvas.line-end.{side}") } else { format!("workspace.canvas.line-end.{side}.{k}") };
        widgets::record_visible(ui, &mut shell.registry, &id, "button", handle);
        let resp = ui
            .interact(handle.expand(2.0), widgets::egui_id(&id), egui::Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Crosshair)
            .on_hover_text(hint);
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(at) = shell.session.as_ref().map(|s| s.token())
        {
            shell.canvas.gesture = Some(Gesture::Reconnect { element, source, fixed, at });
        }
    }
}

/// The adorners of a selected element: connect (E2), with the kind's first connect tool that starts
/// a line there, and the kind's own (a new row) with its card's controls, when its card takes new
/// rows.
#[allow(clippy::too_many_arguments, reason = "the adorners sit beside a node over the canvas, for its kind")]
fn adorners(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    r: Rect,
    kind: &'static dyn crate::kinds::DiagramKind,
    rect: Rect,
    node: Uuid,
    entity: Uuid,
) {
    if shell.looking_only() || shell.canvas.inspecting_effective() {
        return;
    }
    let paint = ui.painter().with_clip_rect(r);
    let connects: Vec<&'static str> = kind.tools().iter().filter(|t| t.use_ == crate::kinds::ToolUse::Connect).map(|t| t.key).collect();
    // The second adorner is the element's own: a new row of its card.
    let second = shell.session.as_ref().and_then(|s| s.doc().by_uuid(entity).and_then(|e| kind.adorner(s.doc(), e)));
    let mut boxes = Vec::new();
    if !connects.is_empty() {
        boxes.push(("connect", &icons::ADORN_CONNECT, "Connect", pos2(rect.right() + ADORNER_GAP, rect.top() - ADORNER - 6.0), true));
    }
    if let Some((key, hint)) = second {
        boxes.push((key, &icons::ADORN_ADD, hint, pos2(rect.right() + ADORNER_GAP, rect.bottom() - ADORNER + 6.0), true));
    }
    for (key, icon, hint, at, live) in boxes {
        let b = Rect::from_min_size(at, Vec2::splat(ADORNER));
        if !r.intersects(b) {
            continue;
        }
        paint.rect_filled(b, 4.0, p.surface);
        paint.rect_stroke(b, 4.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        ux::icon_in(&paint, b, icon, if live { p.text_secondary } else { p.text_muted });
        // The connect adorner is dragged, so it senses drags where the other takes clicks.
        let id = format!("workspace.canvas.adorn.{key}");
        let resp = if key == "connect" {
            widgets::record_visible(ui, &mut shell.registry, &id, "button", b);
            ui.interact(b, widgets::egui_id(&id), egui::Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::Crosshair).on_hover_text(tr(hint))
        } else {
            control(shell, ui, &id, "button", b, live).on_hover_text(tr(hint))
        };
        if resp.clicked() && key != "connect" {
            shell.cx(|cx| kind.open(cx, entity, None));
        }
        // Dragging the connect adorner draws a line from this element.
        if key == "connect" && resp.drag_started_by(egui::PointerButton::Primary) && shell.canvas.gesture.is_none() {
            let problem = |tool: &'static str| {
                let store = shell.session.as_ref()?.doc();
                kind.line_start_problem(&shell.cx_ref(), store, tool, store.by_uuid(entity)?)
            };
            if let Some(tool) = connects.iter().copied().find(|tool| problem(tool).is_none()) {
                let from = ui.input(|i| i.pointer.press_origin()).filter(|o| o.is_finite()).unwrap_or(b.center());
                shell.canvas.gesture = Some(Gesture::Connect { tool, from_node: node, from });
            } else {
                shell.canvas.notice = connects.first().and_then(|tool| problem(tool));
            }
        }
    }
    shell.cx(|cx| kind.card_controls(cx, ui, p, r, rect, entity));
}

/// A selected note's link handle at its top right: dragged onto a card or a line,
/// it links the note to it (owner decision). None where the diagram can have neither (AR-991).
fn link_handle(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, rect: Rect, note: Uuid) {
    if shell.looking_only() || shell.canvas.inspecting_effective() || !crate::model_menu::offered(shell, Tool::Link) {
        return;
    }
    let paint = ui.painter().with_clip_rect(r);
    let b = Rect::from_min_size(pos2(rect.right() + ADORNER_GAP, rect.top() - ADORNER - 6.0), Vec2::splat(ADORNER));
    if !r.intersects(b) {
        return;
    }
    paint.rect_filled(b, 4.0, p.surface);
    paint.rect_stroke(b, 4.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_in(&paint, b, &icons::TOOL_LINK_NOTE, p.text_secondary);
    let id = "workspace.canvas.adorn.link";
    widgets::record_visible(ui, &mut shell.registry, id, "button", b);
    let resp = ui
        .interact(b, widgets::egui_id(id), egui::Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::Crosshair)
        .on_hover_text(tr("Link to an element or a relationship"));
    if resp.drag_started_by(egui::PointerButton::Primary) {
        shell.canvas.gesture = Some(Gesture::LinkNote { note });
    }
}

/// The Arrange bar under two or more selected nodes: align left, centre, right; distribute;
/// stack. Each is one undo step over the selection.
fn arrange_bar(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, view: View, nodes: &[(Uuid, Rect)]) {
    let paint = ui.painter().with_clip_rect(r);
    let bounds = nodes.iter().fold(Rect::NOTHING, |b, (_, rect)| b.union(*rect));
    let x = (bounds.center().x - ARRANGE.x / 2.0).clamp(r.left() + 8.0, (r.right() - ARRANGE.x - 8.0).max(r.left() + 8.0));
    let y = (bounds.bottom() + ARRANGE_GAP).min(r.bottom() - ARRANGE.y - 8.0);
    let bar = Rect::from_min_size(pos2(x, y), ARRANGE);
    ux::shadow(&paint, bar, 10.0, p.shadow);
    paint.rect_filled(bar, 10.0, p.surface);
    paint.rect_stroke(bar, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let buttons: [(&str, &ux::Icon, &str, f32); 5] = [
        ("left", &icons::ARRANGE_LEFT, "Align left", 7.0),
        ("centre", &icons::ARRANGE_CENTRE, "Align centres", 41.0),
        ("right", &icons::ARRANGE_RIGHT, "Align right", 75.0),
        ("distribute", &icons::ARRANGE_DISTRIBUTE, "Distribute horizontally", 120.0),
        ("stack", &icons::ARRANGE_STACK, "Stack vertically", 154.0),
    ];
    paint.rect_filled(Rect::from_min_size(pos2(bar.left() + 112.0, bar.top() + 11.0), vec2(1.0, 20.0)), 0.0, p.border);
    let mut picked = None;
    for (key, icon, hint, bx) in buttons {
        let b = Rect::from_min_size(pos2(bar.left() + bx, bar.top() + 5.0), Vec2::splat(32.0));
        ux::icon_in(&paint, b, icon, p.text_secondary);
        if control(shell, ui, &format!("workspace.canvas.arrange.{key}"), "button", b, true).on_hover_text(tr(hint)).clicked() {
            picked = Some(key);
        }
    }
    let Some(key) = picked else { return };
    // The moves in diagram units, from the rectangles as stored.
    let units: Vec<(Uuid, Rect)> =
        nodes.iter().map(|(id, rect)| (*id, Rect::from_min_size(pos2_of(view.to_canvas(rect.min)), rect.size() / view.zoom))).collect();
    let all = units.iter().fold(Rect::NOTHING, |b, (_, rect)| b.union(*rect));
    let mut moves: Vec<(Uuid, f64, f64)> = Vec::new();
    match key {
        "left" => moves.extend(units.iter().map(|(id, rc)| (*id, (all.left() - rc.left()) as f64, 0.0))),
        "centre" => moves.extend(units.iter().map(|(id, rc)| (*id, (all.center().x - rc.center().x) as f64, 0.0))),
        "right" => moves.extend(units.iter().map(|(id, rc)| (*id, (all.right() - rc.right()) as f64, 0.0))),
        "distribute" => {
            let mut sorted = units.clone();
            sorted.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
            let widths: f32 = sorted.iter().map(|(_, rc)| rc.width()).sum();
            let gap = ((all.width() - widths) / (sorted.len().saturating_sub(1)).max(1) as f32).max(0.0);
            let mut x = all.left();
            for (id, rc) in &sorted {
                moves.push((*id, (x - rc.left()) as f64, 0.0));
                x += rc.width() + gap;
            }
        }
        _ => {
            let mut sorted = units.clone();
            sorted.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
            let mut y = all.top();
            for (id, rc) in &sorted {
                moves.push((*id, (all.left() - rc.left()) as f64, (y - rc.top()) as f64));
                y += rc.height() + STACK_GAP as f32;
            }
        }
    }
    moves.retain(|(_, dx, dy)| dx.abs() >= DRAG_MIN as f64 || dy.abs() >= DRAG_MIN as f64);
    if moves.is_empty() {
        return;
    }
    let Some(session) = shell.session.as_mut() else { return };
    let out = session.batch(&tr("Arrange"), |b| {
        for (id, dx, dy) in &moves {
            b.execute("diagram.move", &json!({ "nodes": [id.to_string()], "dx": dx, "dy": dy }))?;
        }
        Ok(())
    });
    if let Err(e) = out {
        shell.canvas.notice = Some(crate::panels::refusal(shell.notation_uis, &e));
    }
}

fn pos2_of((x, y): (f64, f64)) -> Pos2 {
    pos2(x as f32, y as f32)
}

/// Where the name in the header of the card at `rect` is typed at zoom `z`, and its style.
fn header_field(rect: Rect, z: f32) -> (Rect, ux::Type) {
    (Rect::from_min_size(rect.min + vec2(14.0, 28.0) * z, vec2((rect.width() - 28.0 * z).max(0.0), 30.0 * z)), types::SECTION.scaled(z))
}

/// Opens the name of the one selected node `node` for typing in place (F2), for the element
/// `element` it shows, and brings it to the middle of the canvas where it is out of sight, wholly or in
/// part: the card with it, or the name alone where the card is larger than the canvas.
fn rename_selected(shell: &mut Shell, ui: &egui::Ui, kind: Option<&'static dyn crate::kinds::DiagramKind>, node: Uuid, element: Uuid) {
    let place = shell.session.as_ref().and_then(|s| {
        let (store, z) = (s.doc(), shell.canvas.zoom);
        let n = store.by_uuid(node)?;
        let rect = View { origin: Pos2::ZERO, pan: shell.canvas.pan, zoom: z }.rect(&drawn_bounds(store, s.view(), n));
        let name = archforge_core::name_of(store, store.by_uuid(element)?);
        let (field, _) = kind.and_then(|k| k.name_field(ui.painter(), store, n, rect, &name, z)).unwrap_or_else(|| header_field(rect, z));
        Some((rect.union(field), field))
    });
    let room = Rect::from_min_size(Pos2::ZERO, shell.canvas.size);
    if let Some((card, field)) = place {
        let shown = if card.width() <= room.width() && card.height() <= room.height() { card } else { field };
        let by = room.center() - shown.center();
        if !room.contains_rect(shown) && by.is_finite() {
            shell.canvas.pan += by;
        }
    }
    open_rename(shell, node, element);
}

/// The name typed in the node's header, or where a kind places it on a card the kind drew itself
/// in the last frame: the design's tinted field over the name, the text selected when
/// the element is new; Enter commits, Escape closes, a refusal stays under it.
fn rename_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, rect: Rect, z: f32) {
    let paint = ui.painter().clone();
    let placed = shell.canvas.rename.as_ref().and_then(|rn| {
        let drew = shell.canvas.kind_cards.iter().find(|(node, _)| *node == rn.node)?.1;
        let kind = shell.kinds.iter().find(|k| k.kind() == drew)?;
        let store = shell.session.as_ref()?.doc();
        kind.name_field(&paint, store, store.by_uuid(rn.node)?, rect, &rn.text, z)
    });
    let (field, font) = placed.unwrap_or_else(|| header_field(rect, z));
    paint.rect_filled(field, 2.0 * z, p.accent_tint);
    widgets::record_visible(ui, &mut shell.registry, "workspace.canvas.rename", "field", field);
    let Some(element) = shell.canvas.rename.as_ref().map(|rn| rn.element) else { return };
    let limit = crate::notation_ui::name_limit_of(shell, element);
    let Some(rn) = shell.canvas.rename.as_mut() else { return };
    let fresh = std::mem::take(&mut rn.opened);
    let inner = Rect::from_min_max(
        pos2(field.left() + 4.0 * z, field.top() + 2.0 * z),
        pos2((field.right() - 4.0 * z).max(field.left() + 4.0 * z), field.bottom() - 2.0 * z),
    );
    let id = widgets::egui_id("workspace.canvas.rename");
    let edit = egui::TextEdit::singleline(&mut rn.text)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font.font())
        .text_color(p.text.into())
        .char_limit(limit)
        .desired_width(inner.width());
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let _ = (*out.response).clone().accessible_name(tr("Name"));
    if fresh {
        out.response.request_focus();
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(rn.text.chars().count()))));
            state.store(ui.ctx(), id);
        }
    }
    if let Some(refused) = rn.refused.clone() {
        // Whole on a few lines, as wide as the field and never narrower than its words need.
        let said = ux::galley_rows(&paint, &refused, types::CAPTION, p.amber, Some(field.width().max(REFUSAL_WIDTH)), REFUSAL_ROWS);
        paint.galley(pos2(field.left(), field.bottom() + 4.0 * z), said, p.amber.into());
    }
    let has_focus = out.response.has_focus();
    let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    // Escape in another field is that field's: a refused text stays open without the keyboard (AR-1018).
    let own = archforge_shell_api::panels::keys_at_start(ui).is_none_or(|f| f == id);
    if escape && own {
        shell.canvas.rename = None;
    } else if (has_focus && enter) || (!fresh && crate::menu_bar::ends(shell, ui.ctx(), id, out.response.lost_focus(), has_focus)) {
        commit_rename(shell, enter);
    }
}

/// The element menu: the design's rows with their shortcuts. Open in Models, Generate…, Remove from
/// this diagram and Delete from the model… are every element's; the diagram's kind adds its own
/// ([`crate::kinds::DiagramKind::menu`]: rows that open, add to or change the element its own
/// way), each with what it does.
fn element_menu(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, menu: &ElementMenu) {
    let paint = ui.painter().clone();
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let (delete_chord, model_chord) = if mac { ("⌫", "⇧⌫") } else { ("Del", "Shift Del") };
    let kind = crate::kinds::active_kind(shell);
    let own: Vec<crate::kinds::MenuRow> =
        shell.session.as_ref().and_then(|s| s.doc().by_uuid(menu.element).zip(kind).and_then(|(e, k)| k.menu(s.doc(), e, mac))).unwrap_or_default();
    let (first, after): (Vec<&crate::kinds::MenuRow>, Vec<&crate::kinds::MenuRow>) = own.iter().partition(|row| row.first);
    let row_of = |row: &&crate::kinds::MenuRow| (row.key, row.label, row.keys, row.live, false);
    let mut rows: Vec<(&str, &str, &str, bool, bool)> = first.iter().map(row_of).collect();
    rows.push(("open", "Open in Models", "", true, false));
    rows.extend(after.iter().map(row_of));
    // The handoff to an agent, on every platform.
    let generate_chord = crate::actions::keys(crate::actions::GENERATE).map(crate::menu_bar::chord).unwrap_or_default();
    rows.push(("generate", "Generate…", if mac { "⇧⌘G" } else { generate_chord.as_str() }, true, false));
    rows.push(("remove", "Remove from this diagram", delete_chord, true, false));
    rows.push(("delete", "Delete from the model…", model_chord, true, true));
    let separators: Vec<usize> = if first.is_empty() { vec![rows.len() - 2] } else { vec![first.len(), rows.len() - 2] };
    let height = 8.0 + rows.len() as f32 * MENU_ROW + 2.0;
    let x = menu.at.x.min(r.right() - MENU_WIDTH - 8.0).max(r.left() + 8.0);
    let y = menu.at.y.min(r.bottom() - height - 8.0).max(r.top() + 8.0);
    let m = Rect::from_min_size(pos2(x, y), vec2(MENU_WIDTH, height));
    ux::shadow(&paint, m, 8.0, p.shadow);
    paint.rect_filled(m, 8.0, p.surface);
    paint.rect_stroke(m, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut picked = None;
    let mut ry = m.top() + 4.0;
    for (i, (key, label, shortcut, live, danger)) in rows.iter().enumerate() {
        if separators.contains(&i) {
            paint.rect_filled(Rect::from_min_size(pos2(m.left() + 8.0, ry), vec2(MENU_WIDTH - 16.0, 1.0)), 0.0, p.border);
            ry += 1.0;
        }
        let row = Rect::from_min_size(pos2(m.left() + 4.0, ry), vec2(MENU_WIDTH - 8.0, MENU_ROW));
        let words = tr(label);
        let resp = named_control(shell, ui, &format!("workspace.canvas.menu.{key}"), "menu-item", row, *live, &words);
        if resp.hovered() && *live {
            paint.rect_filled(row, 5.0, p.page);
        }
        let ink = if *danger {
            p.danger
        } else if *live {
            p.text
        } else {
            p.text_muted
        };
        ux::text(&paint, row.min + vec2(10.0, 7.5), &words, types::SMALL, ink, Some(MENU_WIDTH - 70.0));
        if !shortcut.is_empty() {
            let g = ux::galley(&paint, shortcut, types::CAPTION, p.text_muted, None);
            paint.galley(pos2(row.right() - 10.0 - g.size().x, row.top() + 8.0), g, p.text_muted.into());
        }
        if resp.clicked() && *live {
            picked = Some(*key);
        }
        ry += MENU_ROW;
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos)));
    if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        shell.canvas.menu = None;
    }
    let Some(key) = picked else { return };
    shell.canvas.menu = None;
    match key {
        "open" => crate::explorer::show(shell, menu.element),
        "generate" => {
            select(shell, vec![menu.element]);
            shell.open_generate();
        }
        "remove" => unplace(shell, vec![menu.node]),
        "delete" => ask_delete(shell, menu.node, menu.element),
        key => {
            if let Some(row) = own.iter().find(|row| row.key == key) {
                shell.cx(|cx| (row.run)(cx, menu));
            }
        }
    }
}

/// Whether something open on the canvas holds its keys: an editor, a menu, the chooser among the
/// relationships that join two elements already, which takes Escape itself, the chooser among the
/// diagrams that show a source (`effective_open::chooser`), something a notation
/// opened there ([`crate::notation_ui::NotationState::holding_keys`]), or a notation's menu that takes
/// typing, Backspace, the arrows and Enter, as a picker filtered as it is typed does
/// ([`crate::notation_ui::NotationState::menu_takes_keys`]).
pub(crate) fn canvas_busy(shell: &Shell) -> bool {
    let c = &shell.canvas;
    c.rename.is_some()
        || c.note_edit.is_some()
        || c.menu.is_some()
        || c.reuse.is_some()
        || c.source_choice.is_some()
        || shell.notation_states.holds_keys()
        || shell.notation_states.menu_takes_keys(shell.panels.menu)
}

/// How many things are open that close with Escape before an editor in Properties does: on the canvas
/// ([`canvas_busy`]), over its toolbar and in the explorers. They are all drawn before Properties, so
/// fewer once they are drawn means that one took the key, and one that is not drawn takes none
/// ([`archforge_shell_api::panels::escape_gives_up`]). A tool or a drag that [`keyboard`] lets go of
/// says so itself.
pub(crate) fn open_before_properties(shell: &Shell) -> usize {
    let c = &shell.canvas;
    let e = &shell.explorer;
    [
        c.rename.is_some(),
        c.note_edit.is_some(),
        c.menu.is_some(),
        c.reuse.is_some(),
        c.source_choice.is_some(),
        c.popover.is_some(),
        e.menu.is_some(),
        shell.diagrams.menu.is_some(),
    ]
    .into_iter()
    .filter(|open| *open)
    .count()
        + shell.notation_states.holding_keys()
}

/// The keys while the canvas has them, and Models does not ([`crate::explorer::State::has_keys`]): a
/// drawing under way on the diagram's kind takes its own first, then a notation's chord on the
/// selection; Escape back to Select, Delete removes a notation's selected element its own way or the
/// selected nodes from the diagram (with Shift, asks before deleting from the model), F2 opens the name of the one selected card in place, the
/// arrows nudge (plain or with Shift, never as part of a chord), ⌘↩ opens a new row on a card that takes one and ⇧⌘↩ its second kind of row;
/// the chords are matched exactly. While the tab shows Effective contents only Escape acts, and an
/// arrow or a key that would edit is refused (399-B), the chords of the Edit menu's actions that
/// edit included ([`crate::effective_view::editing_keys`], AR-883).
pub(crate) fn keyboard(shell: &mut Shell, ui: &egui::Ui, d: Obj) {
    if !shell.canvas.focused
        || !crate::actions::free(shell)
        || canvas_busy(shell)
        // A Chat history row's menu takes the keys (AR-217).
        || shell.chat_panel.row_menu.is_some()
        // So does a diagram row's menu (AR-644).
        || shell.diagrams.menu.is_some()
    {
        return;
    }
    if ui.memory(|m| m.focused().is_some()) {
        return;
    }
    // An open menu the keys walk (a menu of kinds of element) takes the arrows and Enter itself;
    // the other popovers leave them to the canvas.
    let menu = crate::kinds::popover_takes_keys(shell);
    let (escape, delete, rename, shift, add_row, add_second, left, right, up, down) = ui.input(|i| {
        let command = egui::Modifiers::COMMAND;
        (
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
            !menu && crate::actions::plain_press(i, egui::Key::F2),
            i.modifiers.shift,
            !menu && crate::actions::chord_press(i, egui::Key::Enter, command),
            !menu && crate::actions::chord_press(i, egui::Key::Enter, command | egui::Modifiers::SHIFT),
            !menu && crate::actions::plain_press(i, egui::Key::ArrowLeft),
            !menu && crate::actions::plain_press(i, egui::Key::ArrowRight),
            !menu && crate::actions::plain_press(i, egui::Key::ArrowUp),
            !menu && crate::actions::plain_press(i, egui::Key::ArrowDown),
        )
    });
    // Keys that act on a row of Models, and those pressed while a menu of Models is open, are Models' (AR-1073):
    // here they would change what the canvas shows behind it. What is selected without a row there, as a note
    // and a line, is the canvas's to act on, whatever was clicked last. A Models out of sight has none:
    // `workspace::show` takes them from it in every frame before it draws the canvas. Escape always comes
    // through, as Models has no use for it and a tool armed on the canvas is put down with it.
    if shell.explorer.has_keys() && !escape {
        return;
    }
    if shell.canvas.inspecting_effective() {
        // Escape lets go of the result selected (399-L), and goes on as on the authored diagram;
        // an arrow, which would nudge, and any other key that would change the model are refused.
        if escape {
            crate::effective_view::deselect(shell);
        } else {
            if crate::effective_view::editing_keys(shell, ui) || left || right || up || down {
                crate::effective_view::refused(shell);
            }
            return;
        }
    }
    // A drawing under way on the diagram's kind takes its keys first (Enter, Backspace and Escape
    // while a figure is drawn click by click).
    let kind = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d));
    // An open list of Properties, which leaves the canvas the keys, picks its row with Enter alone.
    let list = !escape && shell.panels.menu.is_some() && ui.input(|i| crate::actions::chord_press(i, egui::Key::Enter, egui::Modifiers::NONE));
    if !list && kind.is_some_and(|k| shell.cx(|cx| k.keys(cx, ui, d))) {
        shell.panels.escape_elsewhere |= escape;
        // Enter that finished it applies no editor in Properties too (AR-1026).
        ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::Enter));
        return;
    }
    if shell.looking_only() && !escape {
        return;
    }
    // Escape in a menu the keys walk closes the menu alone; the armed tool stays.
    if escape && menu {
        shell.canvas.popover = None;
        shell.canvas.menu_focus = None;
        return;
    }
    // A notation's chord on the selection.
    let uis = shell.notation_uis;
    if uis.iter().any(|u| shell.cx(|cx| u.canvas_keys(cx, ui))) {
        return;
    }
    if escape {
        let armed = shell.canvas.tool != Tool::Select || shell.canvas.gesture.is_some();
        shell.canvas.tool = Tool::Select;
        shell.canvas.gesture = None;
        shell.canvas.popover = None;
        // What it ended here it does not end in Properties too (AR-1022).
        shell.panels.escape_elsewhere |= shell.notation_states.canvas_escape() || armed;
        return;
    }
    let selected: Vec<(Uuid, Option<Uuid>)> = match shell.session.as_ref() {
        Some(s) => {
            let store = s.doc();
            let selection = &s.view().selection;
            nodes_of(store, d)
                .into_iter()
                .filter(|n| is_selected(store, s.view(), selection, *n))
                .filter_map(|n| Some((uuid(store, n)?, part_of_node(kind, store, n).and_then(|e| uuid(store, e)))))
                .collect()
        }
        None => Vec::new(),
    };
    // A selection that holds boxes, such as Select all's, takes the boxes off below: a set or a
    // line selected beside them is never deleted from the model on its own.
    // A notation removes one of its own selected elements its own way, with Shift or without as the
    // notation says. A label's node never counts as a box here: `selected` holds the diagram's own
    // nodes alone, and a label's node is always nested in another card's, so an element selected by
    // its label, moved or not, leaves `selected` empty
    // (`delete_on_a_set_label_removes_the_set_and_keeps_its_lines`).
    if delete && selected.is_empty() && uis.iter().any(|u| shell.cx(|cx| u.canvas_delete(cx, shift))) {
        return;
    }
    if delete && !shift && selected.is_empty() && (remove_selected_link(shell, d) || remove_selected_line(shell, d)) {
        return;
    }
    if selected.is_empty() {
        // A line whose element has its card on another diagram only, or on none (an element drawn
        // as both a card and a line, here with the cards at its ends): Delete takes the line from
        // this diagram, and Shift+Delete asks to delete the element from the model.
        if delete && !shift {
            remove_lines_here(shell, d);
        } else if delete {
            let elements = line_elements_here(shell, d, kind);
            shell.cx(|cx| ask_delete_of(cx, Vec::new(), &elements));
        }
        return;
    }
    // The kind's new row, as its adorner opens it.
    if add_row || add_second {
        let takes_rows = |k: &&'static dyn crate::kinds::DiagramKind, entity: Uuid| {
            shell.session.as_ref().is_some_and(|s| s.doc().by_uuid(entity).is_some_and(|e| k.adorner(s.doc(), e).is_some()))
        };
        if let [(_, Some(entity))] = selected.as_slice()
            && let Some(kind) = kind.filter(|k| takes_rows(k, *entity))
        {
            if add_second { shell.cx(|cx| kind.open_second(cx, *entity)) } else { shell.cx(|cx| kind.open(cx, *entity, None)) }
        }
        return;
    }
    if rename {
        let named = |node: Uuid| {
            let store = shell.session.as_ref()?.doc();
            named_in_place(shell, kind, store, store.by_uuid(node)?).and_then(|e| uuid(store, e))
        };
        if let [(node, _)] = selected.as_slice()
            && let Some(element) = named(*node)
        {
            rename_selected(shell, ui, kind, *node, element);
        }
        return;
    }
    if delete {
        if shift {
            // Deleting from the model takes any element the kind deletes, a card that takes no part
            // in the gestures too, not only those taking part in its gestures; of several cards all
            // their elements, asked about together.
            let deletable = |node: Uuid| {
                let store = shell.session.as_ref()?.doc();
                let e = element_of(store, store.by_uuid(node)?)?;
                kind.filter(|k| k.deletes(store, e)).and_then(|_| uuid(store, e))
            };
            let (mut nodes, mut elements) = (Vec::new(), Vec::new());
            for (node, element) in selected.iter().filter_map(|(n, e)| Some((*n, e.or_else(|| deletable(*n))?))) {
                nodes.push(node);
                if !elements.contains(&element) {
                    elements.push(element);
                }
            }
            shell.cx(|cx| ask_delete_of(cx, nodes, &elements));
        } else {
            unplace(shell, selected.iter().map(|(n, _)| *n).collect());
        }
        return;
    }
    let step = if shift { NUDGE_FAR } else { NUDGE };
    let (dx, dy) = match (left, right, up, down) {
        (true, _, _, _) => (-step, 0.0),
        (_, true, _, _) => (step, 0.0),
        (_, _, true, _) => (0.0, -step),
        (_, _, _, true) => (0.0, step),
        _ => return,
    };
    let ids: Vec<String> = selected.iter().map(|(n, _)| n.to_string()).collect();
    if let Err(e) = run(shell, "diagram.move", json!({ "nodes": ids, "dx": dx, "dy": dy, "coalesce": "nudge" })) {
        shell.canvas.notice = Some(e);
    }
}

/// The selected elements lines of diagram `d` show ([`selected_here`]) that the diagram's kind deletes
/// from the model (an association class whose card is not on `d`), in the selection's order.
fn line_elements_here(shell: &Shell, d: Obj, kind: Option<&'static dyn crate::kinds::DiagramKind>) -> Vec<Uuid> {
    let here = selected_here(shell, d);
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return Vec::new() };
    let by_a_line = |e: &Obj| {
        archforge_diagram::views_of(store, *e).1.iter().any(|edge| archforge_diagram::diagram_of(store, *edge) == Some(d))
            && kind.is_some_and(|k| k.deletes(store, *e))
    };
    here.elements.into_iter().filter(by_a_line).filter_map(|e| uuid(store, e)).collect()
}

/// Removes from diagram `d` the lines that show the elements selected there, as one undo step, the
/// model untouched: what Delete does to a line whose element's card is not on this diagram. A line
/// kept but not drawn there stays, as nothing on screen says it would go.
fn remove_lines_here(shell: &mut Shell, d: Obj) {
    let here = selected_here(shell, d);
    let Some(session) = shell.session.as_ref() else { return };
    let store = session.doc();
    let edges: Vec<String> = here
        .elements
        .into_iter()
        .flat_map(|e| archforge_diagram::views_of(store, e).1)
        .filter(|e| archforge_diagram::diagram_of(store, *e) == Some(d) && !session.view().line_hidden(store, *e))
        .filter_map(|e| uuid(store, e).map(|u| u.to_string()))
        .collect();
    if edges.is_empty() {
        return;
    }
    let Some(session) = shell.session.as_mut() else { return };
    let out = session.batch(&tr("Remove from this diagram"), |b| {
        for edge in &edges {
            b.execute("diagram.disconnect", &json!({ "edge": edge }))?;
        }
        Ok(())
    });
    if let Err(e) = out {
        shell.canvas.notice = Some(crate::panels::refusal(shell.notation_uis, &e));
    }
}

/// Drops what the store no longer has.
pub fn retain_valid(state: &mut crate::canvas::State, store: &Store) {
    let alive = |id: &Uuid| store.by_uuid(*id).is_some_and(|o| store.is_alive(o));
    if state.rename.as_ref().is_some_and(|r| !alive(&r.node) || !alive(&r.element)) {
        state.rename = None;
    }
    if state.note_edit.as_ref().is_some_and(|ne| !alive(&ne.node)) {
        state.note_edit = None;
    }
    if state.menu.as_ref().is_some_and(|m| !alive(&m.node)) {
        state.menu = None;
    }
    let gone = match &state.gesture {
        Some(Gesture::Move { nodes, .. }) => nodes.iter().any(|n| !alive(n)),
        Some(Gesture::Resize { node, .. }) => !alive(node),
        Some(Gesture::Connect { from_node, .. }) => !alive(from_node),
        Some(Gesture::LinkNote { note }) => !alive(note),
        Some(Gesture::Reconnect { element, .. }) => !alive(element),
        _ => false,
    };
    if gone {
        state.gesture = None;
    }
}

/// Every hover text and menu row to translate, for the catalogue tests.
#[cfg(any(test, feature = "testing"))]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    [
        "Connect",
        "Align left",
        "Align centres",
        "Align right",
        "Distribute horizontally",
        "Stack vertically",
        "Open in Models",
        "Generate…",
        "Remove from this diagram",
        "Delete from the model…",
    ]
    .into_iter()
}
