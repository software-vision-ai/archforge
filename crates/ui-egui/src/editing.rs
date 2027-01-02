use std::collections::BTreeMap;

use archforge_diagram::grid::{Shape, bounds_of, drawn_bounds};
use archforge_diagram::{Depth, DiagramView, Grid, Hit, ProjectView, node};
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

pub(crate) use archforge_shell_api::editing::Action;
pub use archforge_shell_api::editing::{Corner, ElementMenu, Gesture, NodeRename, NoteEdit, diagrams_showing};
pub(crate) use archforge_shell_api::editing::{ask_delete_cx, element_of, hit, nodes_of, select_cx, unit_rect, unplace_cx, uuid};
use archforge_shell_api::editing::{ask_delete_of, remove_or_ask_cx};
use archforge_shell_api::kinds::{DiagramKind, kind_of};
use archforge_shell_api::notation_ui::EndedText;
use archforge_shell_api::panels::run_cx;

use crate::canvas::{CARD_FIRST_ROW, CARD_HEADER, CARD_ROW, Tool, View};
use crate::cx::Ctx;
use crate::home::{control, named_control};
use crate::i18n::{fmt, tr};
use crate::notation_ui::{Layer, Overlaid};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

const MIN_SIZE: f64 = 20.0;
const DRAG_MIN: f32 = 0.5;
const SEGMENT_REACH: f32 = 6.0;
const NUDGE: f64 = 1.0;
const NUDGE_FAR: f64 = 10.0;
const HANDLE_REACH: f32 = 7.0;
const ADORNER: f32 = 26.0;
const ADORNER_GAP: f32 = 8.0;
const ARRANGE: Vec2 = vec2(189.0, 42.0);
const ARRANGE_GAP: f32 = 16.0;
const STACK_GAP: f64 = 24.0;
const MENU_WIDTH: f32 = 260.0;
const MENU_ROW: f32 = 30.0;
const REFUSAL_WIDTH: f32 = 172.0;
const REFUSAL_ROWS: usize = 4;
const REFUSAL_GAP: f32 = 4.0;
const REFUSAL_PAD: Vec2 = vec2(8.0, 5.0);

const NOTE_SIZE: (f64, f64) = (200.0, 72.0);

pub(crate) fn only_looks(action: &Action) -> bool {
    matches!(action, Action::Nothing | Action::Select(_) | Action::Toggle(_) | Action::Start(Gesture::Marquee { .. }, _) | Action::Commit)
}

pub(crate) fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let query = shell.session.as_ref().and_then(|s| s.registry().is_query(id)).unwrap_or(false);
    if !query && shell.canvas.inspecting_effective() {
        return Err(crate::effective_view::read_only_words());
    }
    crate::panels::run(shell, id, params)
}

pub(crate) fn select(shell: &mut Shell, ids: Vec<Uuid>) {
    shell.cx(|cx| select_cx(cx, ids));
}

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

fn line_target(store: &Store, notations: &ProjectView, e: Obj) -> Obj {
    notations.selects_as(store, store.get(e, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref()).unwrap_or(e))
}

fn node_target(store: &Store, notations: &ProjectView, n: Obj) -> Obj {
    element_of(store, n).map_or(n, |e| notations.selects_as(store, e))
}

fn part_of_node(kind: Option<&'static dyn crate::kinds::DiagramKind>, store: &Store, n: Obj) -> Option<Obj> {
    element_of(store, n).filter(|e| kind.is_some_and(|k| k.takes_part(store, *e)))
}

fn named_in_place(shell: &Shell, kind: Option<&'static dyn crate::kinds::DiagramKind>, store: &Store, n: Obj) -> Option<Obj> {
    let element = element_of(store, n)?;
    if kind.is_some_and(|k| k.renames_in_place(store, element)) {
        return Some(element);
    }
    part_of_node(kind, store, n).filter(|e| !shell.kinds.iter().any(|k| k.opens_on_double_click(store, *e)))
}

fn selected_nodes(store: &Store, notations: &ProjectView, d: Obj, selection: &[Obj], hit: Obj) -> Vec<Uuid> {
    let mut out: Vec<Uuid> = uuid(store, hit).into_iter().collect();
    for n in nodes_of(store, d) {
        if n != hit && is_selected(store, notations, selection, n) {
            out.extend(uuid(store, n));
        }
    }
    out
}

pub(crate) fn is_selected(store: &Store, notations: &ProjectView, selection: &[Obj], n: Obj) -> bool {
    selection.contains(&n) || element_of(store, n).is_some_and(|e| selection.contains(&e) || selection.contains(&notations.selects_as(store, e)))
}

fn single_selected(store: &Store, notations: &ProjectView, d: Obj, selection: &[Obj]) -> Option<Obj> {
    let mut found = nodes_of(store, d).into_iter().filter(|n| is_selected(store, notations, selection, *n));
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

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

fn stored_of(store: &Store, notations: &ProjectView, id: Uuid, base: Rect, drawn: Rect) -> Rect {
    let Some(n) = store.by_uuid(id) else { return drawn };
    let height = if (drawn.height() - base.height()).abs() < 0.5 {
        bounds_of(store, n).height
    } else {
        archforge_diagram::grid::stored_height(store, notations, n, f64::from(drawn.height()), 1.0).max(MIN_SIZE)
    };
    Rect::from_min_size(drawn.min, vec2(drawn.width(), height as f32))
}

fn least_drawn(store: &Store, notations: &ProjectView, id: Uuid) -> Vec2 {
    let height = store.by_uuid(id).map_or(MIN_SIZE, |n| archforge_diagram::grid::drawn_height(store, notations, n, MIN_SIZE, 1.0));
    vec2(MIN_SIZE as f32, height as f32)
}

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
                    out.insert(*id, view.rect(&bounds_of(store, n)).translate(delta));
                }
            }
        }
        Gesture::Resize { node, corner, base, from } => {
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

pub(crate) fn label_preview(shell: &Shell, pointer: Option<Pos2>) -> Option<(Uuid, Vec2)> {
    match (shell.canvas.gesture.as_ref(), pointer.filter(|p| p.is_finite())) {
        (Some(Gesture::ExtraLabel { element, from, .. }), Some(at)) => Some((*element, at - *from)),
        _ => None,
    }
}

pub(crate) fn end_preview(shell: &Shell, pointer: Option<Pos2>) -> Option<(Uuid, u8, Pos2)> {
    match (shell.canvas.gesture.as_ref(), pointer.filter(|p| p.is_finite())) {
        (Some(Gesture::EndText { edge, end, from, centre, .. }), Some(at)) => Some((*edge, *end, *centre + (at - *from))),
        _ => None,
    }
}

pub(crate) fn segment_preview(shell: &Shell, view: View, pointer: Option<Pos2>) -> Option<(Uuid, Vec<(f64, f64)>)> {
    match (shell.canvas.gesture.as_ref(), pointer.filter(|p| p.is_finite())) {
        (Some(Gesture::Segment { edge, index, route, from }), Some(at)) => Some((*edge, bends(route, *index, (at - *from) / view.zoom))),
        _ => None,
    }
}

fn bends(route: &[(f64, f64)], k: usize, by: Vec2) -> Vec<(f64, f64)> {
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
    if out.len() == 2 { out } else { out[1..out.len() - 1].to_vec() }
}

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
    let node_hit = |pos: Pos2, among: &dyn Fn(Obj) -> bool| {
        let (x, y) = view.to_canvas(pos);
        let seen = |n: Obj| among(n) && !notations.node_is_label(store, n);
        let node = |hit| if let Some(Hit::Node(n)) = hit { Some(n) } else { None };
        let filled = grid.hit_keeping(x, y, |n| grid.fills(n) && seen(n));
        on_top(shell, store, grid, node(grid.hit_keeping(x, y, seen)), node(filled), pos)
    };
    let hit_node = |pos: Pos2| node_hit(pos, &|_| true);
    let above_ground = |pos: Pos2| hit_node(pos).filter(|n| grid.depth(*n) != Depth::Ground);
    let for_tool = |pos: Pos2| node_hit(pos, &|n| grid.depth(n) != Depth::Ground);
    let label_at = |pos: Pos2| {
        if above_ground(pos).is_some() {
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
    let press = crate::kinds::Press {
        at: pos,
        clicked: resp.clicked(),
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
            if let Some(action) = own(&press) {
                return action;
            }
            if (resp.drag_stopped_by(egui::PointerButton::Primary) || released) && shell.canvas.gesture.is_some() {
                return Action::Commit;
            }
            let Some(pos) = pos else { return Action::Nothing };
            if resp.drag_started_by(egui::PointerButton::Primary) && shell.canvas.gesture.is_none() {
                let from = origin.filter(|o| o.is_finite()).unwrap_or(pos);
                let part = for_tool(from).and_then(|n| Some((n, part_of_node(kind, store, n)?)));
                if let Some(why) = kind.and_then(|k| k.line_start_problem(&cx, store, tool, part.map(|(_, element)| element))) {
                    return Action::Notice(why);
                }
                return match part.and_then(|(n, _)| uuid(store, n)) {
                    Some(from_node) => Action::Start(Gesture::Connect { tool, from_node, from }, None),
                    None => Action::Nothing,
                };
            }
            if resp.clicked() {
                return match for_tool(pos) {
                    Some(n) => Action::Select(uuid(store, node_target(store, notations, n)).into_iter().collect()),
                    None => Action::Nothing,
                };
            }
            Action::Nothing
        }
        Tool::Link => {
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
            (true, Some(pos)) => match for_tool(pos) {
                Some(n) => Action::Select(uuid(store, node_target(store, notations, n)).into_iter().collect()),
                None => {
                    let (x, y) = view.to_canvas(pos);
                    Action::PlaceNote(x, y)
                }
            },
            _ => Action::Nothing,
        },
        Tool::Place(tool) => match (resp.clicked(), pos) {
            (true, Some(pos)) => match for_tool(pos) {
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
            if let Some(action) = own(&press) {
                return action;
            }
            if resp.drag_started_by(egui::PointerButton::Primary) && shell.canvas.gesture.is_none() {
                let from = origin.filter(|o| o.is_finite()).unwrap_or(pos);
                if handle_at(store, notations, d, selection, view, from).is_none()
                    && above_ground(from).is_none()
                    && let Some(t) = shell.canvas.ends.iter().find(|t| t.rect.contains(from))
                {
                    return Action::Start(Gesture::EndText { edge: t.edge, end: t.end, from, centre: t.rect.center(), anchor: t.anchor }, None);
                }
                if let Some((n, corner)) = handle_at(store, notations, d, selection, view, from)
                    && let Some(id) = uuid(store, n)
                {
                    return Action::Start(Gesture::Resize { node: id, corner, base: unit_rect(store, notations, n), from }, None);
                }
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
                            let target = node_target(store, notations, n);
                            (selected_nodes(store, notations, d, &[target], n), uuid(store, target))
                        };
                        Action::Start(Gesture::Move { nodes, from }, select_first)
                    }
                    None => {
                        let (x, y) = view.to_canvas(from);
                        match hit(store, notations, grid, x, y) {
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
            if resp.secondary_clicked()
                && let Some(action) = kind.and_then(|k| k.secondary_click(&cx, &press))
            {
                return action;
            }
            if resp.secondary_clicked()
                && let Some(n) = hit_node(pos)
                && let Some(element) = part_of_node(kind, store, n)
                && kind.is_some_and(|k| k.menu(store, element, resp.ctx.os() == egui::os::OperatingSystem::Mac).is_some())
                && let (Some(node), Some(element)) = (uuid(store, n), uuid(store, element))
            {
                return Action::Menu(ElementMenu { node, element, at: pos });
            }
            if resp.double_clicked() && above_ground(pos).is_none() {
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
            if (resp.double_clicked() || resp.triple_clicked())
                && let Some(n) = hit_node(pos)
                && element_of(store, n).is_none()
                && let Some(node) = uuid(store, n)
            {
                return Action::EditNote(node);
            }
            if (resp.double_clicked() || resp.triple_clicked())
                && let Some(n) = hit_node(pos)
                && let Some(e) = element_of(store, n).filter(|e| kind.is_some_and(|k| k.renames_in_place(store, *e)))
                && let (Some(node), Some(e)) = (uuid(store, n), uuid(store, e))
            {
                return Action::Rename(node, e);
            }
            if (resp.double_clicked() || resp.triple_clicked())
                && let Some(n) = hit_node(pos)
                && let Some(e) = element_of(store, n)
                && shell.kinds.iter().any(|k| k.opens_on_double_click(store, e))
                && let Some(id) = uuid(store, e)
            {
                return Action::Open(id, None);
            }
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

pub(crate) fn dismissing(shell: &mut Shell, ui: &egui::Ui) -> bool {
    let dismissing = shell.canvas.dismissing;
    if dismissing && ui.input(|i| i.pointer.primary_released() || !i.pointer.any_down()) {
        shell.canvas.dismissing = false;
    }
    dismissing
}

pub(crate) fn pointer(shell: &mut Shell, ui: &egui::Ui, resp: &egui::Response, view: View, grid: &Grid, d: Obj) {
    let (shift, origin, released) = ui.input(|i| (i.modifiers.shift, i.pointer.press_origin(), i.pointer.primary_released()));
    let pointer = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.hover_pos()));
    let kind = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d));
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
        crate::canvas::used(shell);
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
            match gesture {
                Gesture::Connect { .. } => shell.canvas.start_line(gesture),
                _ => shell.canvas.gesture = Some(gesture),
            }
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
                shell.canvas.notice = None;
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
    if shell.canvas.gesture.is_none()
        && shell.canvas.tool == Tool::Select
        && let Some(at) = ui.input(|i| i.pointer.hover_pos()).filter(|at| resp.rect.contains(*at))
    {
        let over_node = shell.session.as_ref().is_some_and(|s| {
            let (x, y) = view.to_canvas(at);
            matches!(hit(s.doc(), s.view(), grid, x, y), Some(Hit::Node(n)) if grid.depth(n) != Depth::Ground)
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

fn commit(shell: &mut Shell, view: View, d: Obj, pointer: Option<Pos2>, shift: bool, canvas: Rect) {
    let Some(gesture) = shell.canvas.gesture.take() else { return };
    let Some(pointer) = pointer.filter(|p| p.is_finite()) else { return };
    match gesture {
        Gesture::Move { nodes, from } => {
            let delta = (pointer - from) / view.zoom;
            if delta.length() < DRAG_MIN {
                return;
            }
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
            let points: Vec<serde_json::Value> = bends(&route, index, by).iter().map(|(x, y)| json!({ "x": x, "y": y })).collect();
            if let Err(e) = run(shell, "diagram.route", json!({ "edge": edge.to_string(), "points": points })) {
                shell.canvas.notice = Some(e);
            }
        }
        Gesture::Connect { tool, from_node, from } => {
            let Some(kind) = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d)) else { return };
            if let Some(to_node) = node_at(shell, view, d, pointer) {
                shell.cx(|cx| kind.connect(cx, tool, d, from_node, to_node));
                shell.canvas.tool = Tool::Select;
            } else if canvas.contains(pointer) && (pointer - from).length() / view.zoom >= DRAG_MIN {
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
            shell.canvas.notice = None;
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
                    shell.canvas.tool = Tool::Select;
                }
            } else {
                shell.canvas.notice = Some(tr("Drop the link on an element or a relationship's line"));
            }
        }
        Gesture::Marquee { from } => {
            let [from, to] = [from, pointer].map(|at| view.to_canvas(at));
            let area = archforge_diagram::Rect::new(from.0.min(to.0), from.1.min(to.1), (to.0 - from.0).abs(), (to.1 - from.1).abs());
            let Some(session) = shell.session.as_ref() else { return };
            let store = session.doc();
            let mut ids: Vec<Uuid> = if shift { session.view().selection.iter().filter_map(|o| uuid(store, *o)).collect() } else { Vec::new() };
            let grid = archforge_shell_api::canvas::current_grid(&shell.canvas, session, d);
            for n in outermost(store, session.view(), d, |n| grid.meets(n, &area)) {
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

fn link_target(shell: &Shell, view: View, d: Obj, at: Pos2) -> Option<Uuid> {
    if let Some(n) = node_at(shell, view, d, at) {
        return Some(n);
    }
    let session = shell.session.as_ref()?;
    let store = session.doc();
    let (x, y) = view.to_canvas(at);
    let shows_element = |e: Obj| store.get(e, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref()).is_some();
    let line = archforge_shell_api::canvas::current_grid(&shell.canvas, session, d).hit_edge(x, y, shows_element);
    line.and_then(|e| uuid(store, e)).or_else(|| node_among(shell, view, d, at, |depth| depth == Depth::Ground))
}

fn selected_here(shell: &Shell, d: Obj) -> archforge_shell_api::editing::Here {
    let Some(session) = shell.session.as_ref() else { return Default::default() };
    let store = session.doc();
    let also = |lines: &[Obj]| crate::kinds::kind_of(shell, store, d).map(|k| k.also_selects(store, lines)).unwrap_or_default();
    archforge_shell_api::editing::selected_here(store, session.view(), d, &session.view().selection, also)
}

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

fn node_at(shell: &Shell, view: View, d: Obj, at: Pos2) -> Option<Uuid> {
    node_among(shell, view, d, at, |depth| depth != Depth::Ground)
}

fn node_among(shell: &Shell, view: View, d: Obj, at: Pos2, among: impl Fn(Depth) -> bool) -> Option<Uuid> {
    let session = shell.session.as_ref()?;
    let store = session.doc();
    let kind = crate::kinds::kind_of(shell, store, d);
    let grid = archforge_shell_api::canvas::current_grid(&shell.canvas, session, d);
    let (x, y) = view.to_canvas(at);
    let ends = |n: &Obj| among(grid.depth(*n)) && part_of_node(kind, store, *n).is_some();
    let mut under: Vec<Obj> = outermost(store, session.view(), d, |n| grid.reaches(n, x, y)).into_iter().filter(ends).collect();
    grid.sort_drawn(&mut under);
    let seen = |n: &&Obj| grid.outline(**n).is_some_and(|o| o.contains(x, y));
    let card = under.iter().rev().find(seen).or(under.last()).copied();
    let filled = under.iter().rev().find(|n| grid.fills(**n)).copied();
    on_top(shell, store, &grid, card, filled, at).filter(|n| part_of_node(kind, store, *n).is_some()).and_then(|n| uuid(store, n))
}

fn outermost(store: &Store, notations: &ProjectView, d: Obj, meets: impl Fn(Obj) -> bool) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut next = nodes_of(store, d);
    next.reverse();
    while let Some(n) = next.pop() {
        if notations.node_is_label(store, n) {
            continue;
        }
        let met = meets(n);
        if met {
            out.push(n);
        }
        if !met || notations.node_depth(store, n) == Depth::Ground {
            let children = store.list(n, node::CHILD).unwrap_or_default();
            next.extend(children.iter().rev().filter_map(archforge_mof::Value::as_ref).filter(|c| store.is_alive(*c)));
        }
    }
    out
}

fn on_top(shell: &Shell, store: &Store, grid: &Grid, card: Option<Obj>, filled: Option<Obj>, at: Pos2) -> Option<Obj> {
    let Some(part) = part_at(shell, store, at) else { return card };
    filled.filter(|c| grid.drawn_at(*c) > grid.drawn_at(part)).or(Some(part))
}

fn part_at(shell: &Shell, store: &Store, at: Pos2) -> Option<Obj> {
    shell.canvas.card_parts.iter().rev().find(|t| t.contains(at)).and_then(|t| store.by_uuid(t.node)).filter(|n| store.is_alive(*n))
}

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
            shell.canvas.tool = Tool::Select;
        }
        Err(e) => shell.canvas.notice = Some(e),
    }
}

fn commit_note(shell: &mut Shell, entered: bool) {
    let Some(edit) = shell.canvas.note_edit.clone() else { return };
    match if note_retyped(shell, &edit) { shell.cx(|cx| take_note(cx, &edit)) } else { Ok(()) } {
        Ok(()) => shell.canvas.note_edit = None,
        Err(e) => {
            if let Some(ne) = shell.canvas.note_edit.as_mut() {
                ne.refused = Some(e);
                ne.opened = entered;
            }
        }
    }
}

fn note_retyped(shell: &Shell, edit: &NoteEdit) -> bool {
    let now = shell.session.as_ref().and_then(|s| {
        s.doc().by_uuid(edit.node).map(|n| s.doc().get(n, node::TEXT).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())
    });
    edit.retyped(&now.unwrap_or_default())
}

fn take_note(cx: &mut Ctx, edit: &NoteEdit) -> Result<(), String> {
    run_cx(cx, "diagram.set-text", json!({ "node": edit.node.to_string(), "text": edit.text.trim() })).map(|_| ())
}

fn note_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, rect: Rect, z: f32) {
    let paint = ui.painter().clone();
    let field = rect.shrink(6.0 * z);
    paint.rect_filled(field, 2.0 * z, p.surface);
    widgets::record_visible(ui, &mut shell.registry, NOTE, "field", field);
    let Some(ne) = shell.canvas.note_edit.as_mut() else { return };
    let fresh = std::mem::take(&mut ne.opened);
    let id = widgets::egui_id(NOTE);
    if fresh && ne.refused.is_none() {
        widgets::forget_typing(ui.ctx(), id);
    }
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
    let own = archforge_shell_api::panels::keys_at_start(ui).is_none_or(|f| f == id);
    if escape && own {
        shell.canvas.note_edit = None;
    } else if (has_focus && enter) || (!fresh && crate::menu_bar::ends(shell, ui.ctx(), id, out.response.lost_focus(), has_focus)) {
        commit_note(shell, enter);
    }
}

fn open_rename(shell: &mut Shell, node: Uuid, element: Uuid) {
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let Some(e) = store.by_uuid(element) else { return };
    let text = archforge_core::name_of(store, e);
    shell.canvas.notice = None;
    shell.canvas.rename = Some(NodeRename::new(node, element, text));
}

fn commit_rename(shell: &mut Shell, entered: bool) {
    let Some(r) = shell.canvas.rename.clone() else { return };
    let kinds = shell.kinds;
    match if name_retyped(shell, &r) { shell.cx(|cx| take_name(cx, kinds, &r)) } else { Ok(()) } {
        Ok(()) => shell.canvas.rename = None,
        Err(e) => {
            if let Some(rename) = shell.canvas.rename.as_mut() {
                rename.refused = Some(e);
                rename.opened = entered;
            }
        }
    }
}

fn name_retyped(shell: &Shell, r: &NodeRename) -> bool {
    let now = shell.session.as_ref().and_then(|s| s.doc().by_uuid(r.element).map(|e| archforge_core::name_of(s.doc(), e)));
    r.retyped(&now.unwrap_or_default())
}

fn take_name(cx: &mut Ctx, kinds: &[&'static dyn DiagramKind], r: &NodeRename) -> Result<(), String> {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return Ok(()) };
    let name = r.text.trim();
    let drawn_on = store.by_uuid(r.node).and_then(|n| archforge_diagram::diagram_of(store, n));
    if let Some(kind) = drawn_on.and_then(|d| kind_of(kinds, store, d)) {
        return kind.rename(cx, r.element, name);
    }
    let named = store.by_uuid(r.element).and_then(|e| crate::notation_ui::of(cx.notation_uis, store, e)?.rename(store, e));
    let Some((cmd, key)) = named else { return Ok(()) };
    run_cx(cx, cmd, json!({ key: r.element.to_string(), "name": name })).map(|_| ())
}

pub(crate) fn take(shell: &mut Shell, ended: Vec<EndedText>) -> Option<String> {
    let refused: Vec<String> = shell.cx(|cx| ended.into_iter().filter_map(|text| (text.take)(cx).err()).collect());
    (!refused.is_empty()).then(|| refused.join("\n"))
}

pub(crate) fn not_written(ended: &[EndedText]) -> Option<String> {
    let said = tr("This was typed while another version was loading, so it was not written: “{text}”");
    let lost: Vec<String> = ended.iter().filter(|ended| !ended.text.is_empty()).map(|ended| fmt(&said, &[("text", &ended.text)])).collect();
    (!lost.is_empty()).then(|| lost.join("\n"))
}

pub(crate) fn end_typing(shell: &mut Shell) -> Vec<EndedText> {
    let (name, note, uis) = (shell.canvas.rename.take(), shell.canvas.note_edit.take(), shell.notation_uis);
    let mut ended = ended(shell, name, note);
    shell.cx(|cx| ended.extend(uis.iter().filter_map(|ui| ui.end_typing(cx))));
    ended.extend(crate::explorer::end_typing(shell));
    ended
}

fn ended(shell: &Shell, name: Option<NodeRename>, note: Option<NoteEdit>) -> Vec<EndedText> {
    let mut ended = Vec::new();
    if let Some(name) = name.filter(|r| name_retyped(shell, r)) {
        let kinds = shell.kinds;
        ended.push(EndedText { text: name.text.trim().to_string(), take: Box::new(move |cx| take_name(cx, kinds, &name)) });
    }
    if let Some(note) = note.filter(|n| note_retyped(shell, n)) {
        ended.push(EndedText { text: note.text.trim().to_string(), take: Box::new(move |cx| take_note(cx, &note)) });
    }
    ended
}

pub(crate) fn end_away_from(shell: &mut Shell, shown: Option<Obj>) {
    let away = |node: Uuid| {
        let store = shell.session.as_ref().map(|s| s.doc());
        store.is_some_and(|s| shown.is_none() || s.by_uuid(node).and_then(|n| archforge_diagram::diagram_of(s, n)) != shown)
    };
    let name = shell.canvas.rename.take_if(|r| away(r.node));
    let note = shell.canvas.note_edit.take_if(|n| away(n.node));
    let mut ended = ended(shell, name, note);
    let shown = shown.and_then(|d| shell.session.as_ref()?.doc().uuid(d).ok());
    if std::mem::replace(&mut shell.drawn_diagram, shown) != shown {
        (shell.canvas.gesture, shell.canvas.minimap_drag) = (None, None);
    }
    let uis = shell.notation_uis;
    shell.cx(|cx| ended.extend(uis.iter().filter_map(|ui| ui.end_away_from(cx, shown))));
    let free = shell.holding.when_free(ended);
    if let Some(refused) = take(shell, free) {
        shell.canvas.notice = Some(refused);
    }
}

pub(crate) fn unplace(shell: &mut Shell, nodes: Vec<Uuid>) {
    shell.cx(|cx| unplace_cx(cx, nodes));
}

pub(crate) fn ask_delete(shell: &mut Shell, node: Uuid, entity: Uuid) {
    shell.cx(|cx| ask_delete_cx(cx, node, entity));
}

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
    let painted = painted.filter(|at| shell.session.as_ref().is_some_and(|s| at.session == (s.history(), s.doc().changes()))).map(|at| &at.at);
    let grid = shell.session.as_ref().map(|s| archforge_shell_api::canvas::current_grid(&shell.canvas, s, d));
    let drawn = |s: &archforge_notations::Session, n: Obj| match (painted.and_then(|at| at.get(&n)), &grid) {
        (Some((_, on_screen)), _) => *on_screen,
        (None, Some(grid)) => archforge_shell_api::canvas::drawn_node(s.doc(), s.view(), &view, overrides, grid, n).1,
        (None, None) => view.rect(&drawn_bounds(s.doc(), s.view(), n)),
    };
    let ending = matches!(shell.canvas.gesture, Some(Gesture::Connect { .. } | Gesture::Reconnect { .. }));
    shell.canvas.over = ui.input(|i| i.pointer.hover_pos()).filter(|_| ending).and_then(|pointer| node_at(shell, view, d, pointer));
    if let Some(Gesture::Connect { from_node, .. }) = shell.canvas.gesture
        && let Some(kind) = kind
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
    {
        let target = shell
            .canvas
            .over
            .and_then(|id| shell.session.as_ref()?.doc().by_uuid(id))
            .map(|n| shell.session.as_ref().map(|s| drawn(s, n)).unwrap_or(Rect::NOTHING));
        kind.live_line(&shell.cx_ref(), &paint, p, view, from_node, pointer, target);
    }
    if let Some(Gesture::LinkNote { note }) = shell.canvas.gesture
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
        && let Some(rect) = shell.session.as_ref().and_then(|s| s.doc().by_uuid(note).map(|n| drawn(s, n)))
    {
        let start = crate::canvas::exit_point(rect, pointer);
        let z = view.zoom;
        let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), p.accent);
        paint.extend(egui::Shape::dashed_line(&[start, pointer], stroke, 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
    }
    if let Some(Gesture::Reconnect { fixed, .. }) = shell.canvas.gesture
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
    {
        let z = view.zoom;
        let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), p.accent);
        paint.extend(egui::Shape::dashed_line(&[fixed, pointer], stroke, 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
        let target = shell.canvas.over.and_then(|id| shell.session.as_ref()?.doc().by_uuid(id));
        if let Some(rect) = target.and_then(|n| shell.session.as_ref().map(|s| drawn(s, n))) {
            paint.rect_stroke(rect.expand(3.0), 6.0, Stroke::new(2.0, p.accent), StrokeKind::Outside);
        }
    }
    let on = Overlaid { p, r, view, d, overrides };
    crate::notation_ui::overlays(shell, ui, Layer::Drafts, &on);
    if let Some(Gesture::Marquee { from }) = shell.canvas.gesture
        && let Some(to) = ui.input(|i| i.pointer.hover_pos())
    {
        let area = Rect::from_two_pos(from, to);
        paint.rect_filled(area, 2.0, p.accent_tint.gamma_multiply(0.6));
        paint.rect_stroke(area, 2.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    }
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
        && !shell.canvas.connecting()
    {
        link_handle(shell, ui, p, r, rect, note);
    }
    if !many.is_empty() && shell.canvas.gesture.is_none() {
        arrange_bar(shell, ui, p, r, view, &many);
    }
    if let Some(kind) = kind
        && shell.canvas.gesture.is_none()
        && !shell.canvas.connecting()
    {
        line_ends(shell, ui, p, r, view, d, kind);
    }
    if let Some(rect) = rename_rect {
        rename_field(shell, ui, p, r, rect, view.zoom);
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

fn selected_line(
    canvas: &archforge_shell_api::canvas::State,
    session: &archforge_notations::Session,
    d: Obj,
) -> Option<(Uuid, Vec<Vec<(f64, f64)>>, [archforge_diagram::figure::EndMark; 2])> {
    let (store, view) = (session.doc(), session.view());
    let [element] = view.selection.as_slice() else { return None };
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
    let n = screen.len();
    for i in [0, n.saturating_sub(1)] {
        if let Some(at) = screen.get(i).copied()
            && let Some((_, outer)) = shell.canvas.moved_ends.iter().find(|(from, _)| (*from - at).length() < 0.5)
        {
            screen[i] = *outer;
        }
    }
    let (Some(a), Some(b)) = (screen.first().copied(), screen.last().copied()) else { return };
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
            shell.canvas.start_line(Gesture::Reconnect { element, source, fixed, at });
        }
    }
}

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
    let grounded = shell.session.as_ref().is_some_and(|s| s.doc().by_uuid(node).is_some_and(|n| s.view().node_depth(s.doc(), n) == Depth::Ground));
    let draws = |t: &&archforge_shell_api::kinds::KindTool| t.use_ == crate::kinds::ToolUse::Connect && !grounded;
    let connects: Vec<&'static str> = kind.tools().iter().filter(draws).map(|t| t.key).collect();
    let second = shell.session.as_ref().and_then(|s| s.doc().by_uuid(entity).and_then(|e| kind.adorner(s.doc(), e)));
    let mut boxes = Vec::new();
    if !connects.is_empty() && !shell.canvas.connecting() {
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
        if key == "connect" && resp.drag_started_by(egui::PointerButton::Primary) && shell.canvas.gesture.is_none() {
            let problem = |tool: &'static str| {
                let store = shell.session.as_ref()?.doc();
                kind.line_start_problem(&shell.cx_ref(), store, tool, store.by_uuid(entity))
            };
            if let Some(tool) = connects.iter().copied().find(|tool| problem(tool).is_none()) {
                let from = ui.input(|i| i.pointer.press_origin()).filter(|o| o.is_finite()).unwrap_or(b.center());
                shell.canvas.start_line(Gesture::Connect { tool, from_node: node, from });
            } else {
                shell.canvas.notice = connects.first().and_then(|tool| problem(tool));
            }
        }
    }
    shell.cx(|cx| kind.card_controls(cx, ui, p, r, rect, entity));
}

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

fn header_field(rect: Rect, z: f32) -> (Rect, ux::Type) {
    (Rect::from_min_size(rect.min + vec2(14.0, 28.0) * z, vec2((rect.width() - 28.0 * z).max(0.0), 30.0 * z)), types::SECTION.scaled(z))
}

const NOTE: &str = "workspace.canvas.note";

const FIELDS: [&str; 4] = ["workspace.canvas.rename", NOTE, "workspace.canvas.member.name", "workspace.canvas.member.type"];

const OVER_THE_CANVAS: [&str; 8] = [
    "workspace.canvas.notice",
    "workspace.minimap",
    "workspace.toast",
    "workspace.chat.toast",
    "workspace.canvas.path",
    "workspace.canvas.gestureHint",
    "workspace.canvas.effective.toggle",
    "workspace.canvas.effective.return",
];

fn recorded<'a>(shell: &'a Shell, ids: &'a [&str]) -> impl Iterator<Item = Rect> + 'a {
    let entries = shell.registry.entries().iter().filter(|e| ids.contains(&e.id.as_str()));
    entries.map(|e| Rect::from_min_max(pos2(e.rect[0], e.rect[1]), pos2(e.rect[2], e.rect[3])))
}

fn over_the_canvas(shell: &Shell, canvas: Rect) -> Vec<Rect> {
    let over = recorded(shell, &OVER_THE_CANVAS).chain(crate::canvas::toolbar_box(shell, canvas));
    over.chain(crate::version_chip::list_box(shell)).collect()
}

fn fits(part: Rect, room: Rect) -> bool {
    part.width() <= room.width() && part.height() <= room.height()
}

fn beside(room: Rect, over: Rect) -> Vec<Rect> {
    if !room.intersects(over) {
        return vec![room];
    }
    let sides = [room.with_max_y(over.top()), room.with_min_y(over.bottom()), room.with_max_x(over.left()), room.with_min_x(over.right())];
    sides.into_iter().filter(Rect::is_positive).collect()
}

fn clear_of(part: Rect, over: &[Rect]) -> Vec<Rect> {
    over.iter().fold(vec![part], |parts, over| parts.into_iter().flat_map(|part| beside(part, *over)).collect())
}

fn drawn(shell: &Shell, id: &str) -> Option<Rect> {
    shell.egui.read_response(widgets::egui_id(id)).map(|field| field.rect)
}

pub(crate) fn field_in_sight(shell: &Shell) -> bool {
    let Some(canvas) = drawn(shell, "workspace.canvas") else { return false };
    let over = over_the_canvas(shell, canvas);
    let long_note = shell.registry.drew_since(0, widgets::egui_id(NOTE)).then(|| drawn(shell, NOTE)).flatten();
    let mut fields = recorded(shell, &FIELDS).chain(long_note);
    fields.any(|field| clear_of(field.intersect(canvas), &over).iter().any(Rect::is_positive))
}

#[derive(Debug, Clone, PartialEq)]
struct NameState {
    node: Uuid,
    canvas: Rect,
    figure: Option<archforge_diagram::Rect>,
    text: String,
    caret: Option<egui::text::CCursorRange>,
    refused: bool,
}

#[derive(Debug, Clone, Copy)]
struct Typed {
    with_reason: Rect,
    words: Rect,
    field: Rect,
    caret: Option<Rect>,
}

#[derive(Debug, Clone)]
pub(crate) struct NameInPlace {
    state: NameState,
    asks: bool,
    at: Typed,
}

fn typed_at(shell: &Shell, canvas: Rect) -> Option<Typed> {
    if let Some(name) = &shell.name_in_place {
        return Some(name.at);
    }
    let whole = |row: Rect, field: Rect| if row.union(field).width() <= canvas.width() { row.union(field) } else { row };
    let words = FIELDS.iter().filter_map(|id| drawn(shell, id)).reduce(whole)?;
    let typed_in = shell.egui.memory(|m| FIELDS.iter().any(|id| m.has_focus(widgets::egui_id(id))));
    let caret = shell.egui.output(|o| o.ime.as_ref().map(|ime| ime.cursor_rect)).filter(|_| typed_in);
    Some(Typed { with_reason: words, words, field: words, caret })
}

fn shortest_way(rooms: &[Rect], part: Rect) -> Option<Vec2> {
    let ways = rooms.iter().filter(|room| fits(part, **room)).map(|room| part.min.min(room.max - part.size()).max(room.min) - part.min);
    ways.min_by(|a, b| a.length().total_cmp(&b.length()))
}

fn way_into_sight(typed: Typed, rooms: &[Rect]) -> Option<Vec2> {
    let Typed { with_reason, words, field, caret } = typed;
    let whole = [with_reason, words].map(|part| (part, part.union(field)));
    let to_caret = caret.map(|caret| whole.map(|(part, framed)| (part.with_max_x(caret.right()), framed.with_max_x(caret.right()))));
    for (part, framed) in whole.into_iter().chain(to_caret.into_iter().flatten()) {
        if let Some(way) = shortest_way(rooms, part) {
            return if way == Vec2::ZERO { Some(way) } else { shortest_way(rooms, framed).or(Some(way)) };
        }
    }
    if caret.and_then(|caret| shortest_way(rooms, caret)) == Some(Vec2::ZERO) {
        return Some(Vec2::ZERO);
    }
    let room = rooms.iter().copied().max_by(|a, b| a.area().total_cmp(&b.area()))?;
    let size = words.size().min(room.size());
    let start = caret.map_or(words.min, |caret| words.min.max(caret.max - size));
    shortest_way(&[room], Rect::from_min_size(start, size))
}

pub(crate) fn show_field(shell: &mut Shell) {
    let open = shell.canvas.rename.as_ref().map(|rename| rename.node);
    shell.name_in_place.take_if(|name| Some(name.state.node) != open);
    if shell.egui.input(|i| i.pointer.any_down()) {
        shell.edit_to_show |= std::mem::take(&mut shell.field_to_show);
        return;
    }
    if std::mem::take(&mut shell.edit_to_show) && shell.canvas.notice_is_refused_step() {
        shell.show_open_field();
        shell.egui.request_repaint();
        return;
    }
    let asks = shell.name_in_place.as_mut().is_some_and(|name| std::mem::take(&mut name.asks));
    if !std::mem::take(&mut shell.field_to_show) && !asks {
        return;
    }
    let Some(canvas) = drawn(shell, "workspace.canvas") else { return };
    let Some(typed) = typed_at(shell, canvas) else { return };
    let over = if asks || shell.canvas.notice_is_refused_step() { over_the_canvas(shell, canvas) } else { Vec::new() };
    let way = way_into_sight(typed, &clear_of(canvas, &over)).unwrap_or_default();
    if way.is_finite() && way.length() > 0.5 {
        shell.canvas.pan += way;
        shell.field_to_show = true;
        shell.egui.request_repaint();
    }
}

fn refusal_card(shell: &Shell, canvas: Rect, field: Rect, size: Vec2) -> Rect {
    let left = field.center().x - size.x / 2.0;
    let [below, above] = [field.bottom() + REFUSAL_GAP, field.top() - REFUSAL_GAP - size.y].map(|top| Rect::from_min_size(pos2(left, top), size));
    if !canvas.intersects(field) {
        return below;
    }
    let over = [crate::canvas::toolbar_box(shell, canvas), crate::canvas::minimap_box(shell, canvas)];
    let over: Vec<Rect> = over.into_iter().flatten().map(|over| over.expand(REFUSAL_GAP)).collect();
    let rooms = clear_of(canvas.shrink(REFUSAL_GAP), &over);
    let moved = |card: Rect, room: &Rect| fits(card, *room).then(|| card.min.min(room.max - size).max(room.min));
    let near =
        |card: Rect| rooms.iter().filter_map(move |room| moved(card, room)).map(move |min| (min.distance(card.min), Rect::from_min_size(min, size)));
    let free = near(below).chain(near(above)).filter(|(_, card)| !card.intersects(field));
    free.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(below, |(_, card)| card)
}

fn others_beside_the_name(shell: &Shell, node: Uuid, at: Rect) -> bool {
    let at = archforge_diagram::Rect::new(at.left().into(), at.top().into(), at.width().into(), at.height().into());
    let Some(session) = shell.session.as_ref() else { return false };
    let (store, view) = (session.doc(), session.view());
    let Some(n) = store.by_uuid(node) else { return false };
    view.node_depth(store, n) == Depth::Ground || view.node_outline(store, n, &at).is_some_and(|outline| outline.shape == Shape::Ellipse)
}

fn rename_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, canvas: Rect, rect: Rect, z: f32) {
    let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(canvas));
    ui.shrink_clip_rect(canvas);
    let paint = ui.painter().clone();
    let placed = shell.canvas.rename.as_ref().and_then(|rn| {
        let drew = shell.canvas.kind_cards.iter().find(|(node, _)| *node == rn.node).map(|(_, kind)| *kind);
        let kind = drew.and_then(|drew| shell.kinds.iter().copied().find(|k| k.kind() == drew)).or_else(|| crate::kinds::active_kind(shell))?;
        let store = shell.session.as_ref()?.doc();
        kind.name_field(&paint, store, store.by_uuid(rn.node)?, rect, &rn.text, z)
    });
    let (field, font) = placed.unwrap_or_else(|| header_field(rect, z));
    paint.rect_filled(field, 2.0 * z, p.accent_tint);
    widgets::record_visible(ui, &mut shell.registry, "workspace.canvas.rename", "field", field);
    let Some((element, node)) = shell.canvas.rename.as_ref().map(|rn| (rn.element, rn.node)) else { return };
    let own_ground = others_beside_the_name(shell, node, rect);
    let limit = crate::notation_ui::name_limit_of(shell, element);
    let Some(rn) = shell.canvas.rename.as_mut() else { return };
    let fresh = std::mem::take(&mut rn.opened);
    let inner = Rect::from_min_max(
        pos2(field.left() + 4.0 * z, field.top() + 2.0 * z),
        pos2((field.right() - 4.0 * z).max(field.left() + 4.0 * z), field.bottom() - 2.0 * z),
    );
    let id = widgets::egui_id("workspace.canvas.rename");
    if fresh && rn.refused.is_none() {
        widgets::forget_typing(ui.ctx(), id);
    }
    let edit = egui::TextEdit::singleline(&mut rn.text)
        .id(id)
        .frame(egui::Frame::NONE)
        .font(font.font())
        .text_color(p.text.into())
        .char_limit(limit)
        .desired_width(inner.width());
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let _ = (*out.response).clone().accessible_name(tr("Name"));
    let mut caret = out.cursor_range;
    if fresh {
        out.response.request_focus();
        caret = Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(rn.text.chars().count())));
        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), id) {
            state.cursor.set_char_range(caret);
            state.store(ui.ctx(), id);
        }
    }
    let (text, refused) = (rn.text.clone(), rn.refused.clone());
    let figure = shell.session.as_ref().and_then(|s| Some(drawn_bounds(s.doc(), s.view(), s.doc().by_uuid(node)?)));
    let state = NameState { node, canvas, figure, text, caret, refused: refused.is_some() };
    let asks = fresh || shell.name_in_place.as_ref().is_none_or(|name| name.asks || name.state != state);
    let words = out.response.rect.intersect(field);
    let mut with_reason = words;
    if let Some(refused) = &refused {
        let said = ux::galley_rows(&paint, refused, types::CAPTION, p.amber, Some(field.width().max(REFUSAL_WIDTH)), REFUSAL_ROWS);
        let at = if own_ground {
            let card = refusal_card(shell, canvas, field, said.size() + 2.0 * REFUSAL_PAD);
            paint.rect_filled(card, 6.0, p.amber_tint);
            paint.rect_stroke(card, 6.0, Stroke::new(1.0, p.amber), StrokeKind::Inside);
            card.min + REFUSAL_PAD
        } else {
            let under = pos2(field.left(), field.bottom() + REFUSAL_GAP * z);
            if asks {
                with_reason = words.union(Rect::from_min_size(under, said.size()));
            }
            under
        };
        paint.galley(at, said, p.amber.into());
    }
    let caret_x = caret.map_or(inner.left(), |caret| out.galley_pos.x + out.galley.pos_from_cursor(caret.primary).center().x);
    let caret = Rect::from_x_y_ranges(egui::Rangef::point(caret_x.clamp(inner.left(), inner.right())), words.y_range());
    let at = Typed { with_reason, words, field, caret: Some(caret) };
    shell.name_in_place = Some(NameInPlace { state, asks, at });
    let has_focus = out.response.has_focus();
    let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
    let own = archforge_shell_api::panels::keys_at_start(ui).is_none_or(|f| f == id);
    if escape && own {
        shell.canvas.rename = None;
    } else if (has_focus && enter) || (!fresh && crate::menu_bar::ends(shell, ui.ctx(), id, out.response.lost_focus(), has_focus)) {
        commit_rename(shell, enter);
    }
}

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

pub(crate) fn menu_open(shell: &Shell) -> bool {
    menu_beside_the_canvas(shell) || shell.canvas.popover.is_some()
}

fn menu_beside_the_canvas(shell: &Shell) -> bool {
    shell.panels.menu_open() || shell.chat_panel.row_menu.is_some() || shell.chat_panel.menu || shell.diagrams.menu.is_some()
}

pub(crate) fn close_menus(shell: &mut Shell) {
    shell.notation_states.canvas_pressed();
    if !shell.notation_states.holds_keys() {
        shell.panels.close_menu();
    }
    shell.panels.picker = None;
    (shell.explorer.menu, shell.diagrams.menu) = (None, None);
    (shell.chat_panel.row_menu, shell.chat_panel.menu) = (None, false);
    let c = &mut shell.canvas;
    (c.popover, c.menu_focus, c.menu, c.source_choice) = (None, None, None, None);
}

pub(crate) fn canvas_busy(shell: &Shell) -> bool {
    let c = &shell.canvas;
    c.rename.is_some()
        || c.note_edit.is_some()
        || c.menu.is_some()
        || c.reuse.is_some()
        || c.source_choice.is_some()
        || shell.notation_states.holds_keys()
        || (shell.panels.menu_open() && shell.notation_states.menu_takes_keys(shell.panels.menu))
}

pub(crate) fn waits_on_the_diagram(shell: &Shell) -> bool {
    shell.canvas.source_choice.is_some() || (crate::canvas::drawn_diagram(shell).is_some() && canvas_busy(shell))
}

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

pub(crate) fn keyboard(shell: &mut Shell, ui: &egui::Ui, d: Obj) {
    let here = selects_here(shell, d);
    if !(shell.canvas.focused || here) || !crate::actions::free(shell) || canvas_busy(shell) || menu_beside_the_canvas(shell) {
        return;
    }
    if ui.memory(|m| m.focused().is_some()) {
        return;
    }
    let (escape, delete, rename, shift, add_row, add_second, left, right, up, down) = ui.input(|i| {
        let command = egui::Modifiers::COMMAND;
        (
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
            crate::actions::plain_press(i, egui::Key::F2),
            i.modifiers.shift,
            crate::actions::chord_press(i, egui::Key::Enter, command),
            crate::actions::chord_press(i, egui::Key::Enter, command | egui::Modifiers::SHIFT),
            crate::actions::plain_press(i, egui::Key::ArrowLeft),
            crate::actions::plain_press(i, egui::Key::ArrowRight),
            crate::actions::plain_press(i, egui::Key::ArrowUp),
            crate::actions::plain_press(i, egui::Key::ArrowDown),
        )
    });
    let walked = shell.canvas.popover == Some(crate::canvas::MORE) || crate::kinds::popover_takes_keys(shell);
    if !escape && (walked || crate::explorer::has_keys(shell)) {
        return;
    }
    if shell.canvas.inspecting_effective() {
        if escape {
            crate::effective_view::deselect(shell);
        } else {
            if crate::effective_view::editing_keys(shell, ui) || left || right || up || down {
                crate::effective_view::refused(shell);
            }
            return;
        }
    }
    if !shell.panels.keys_free(ui) {
        ui.input_mut(|i| crate::actions::take_plain(i, egui::Key::Enter));
    }
    if delete && here {
        crate::explorer::leaves_its_diagram(shell);
    }
    let kind = shell.session.as_ref().and_then(|s| crate::kinds::kind_of(shell, s.doc(), d));
    if kind.is_some_and(|k| shell.cx(|cx| k.keys(cx, ui, d))) {
        shell.panels.escape_elsewhere |= escape;
        ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::Enter));
        return;
    }
    if shell.looking_only() && !escape {
        return;
    }
    if escape && walked {
        shell.canvas.popover = None;
        shell.canvas.menu_focus = None;
        return;
    }
    let uis = shell.notation_uis;
    if uis.iter().any(|u| shell.cx(|cx| u.canvas_keys(cx, ui))) {
        return;
    }
    if escape {
        let armed = shell.canvas.tool != Tool::Select || shell.canvas.gesture.is_some();
        shell.canvas.tool = Tool::Select;
        shell.canvas.gesture = None;
        shell.canvas.popover = None;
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
    if delete && selected.is_empty() && uis.iter().any(|u| shell.cx(|cx| u.canvas_delete(cx, shift))) {
        return;
    }
    if delete && !shift && selected.is_empty() && (remove_selected_link(shell, d) || remove_selected_line(shell, d)) {
        return;
    }
    if selected.is_empty() {
        if delete && !shift {
            remove_lines_here(shell, d);
        } else if delete {
            let elements = line_elements_here(shell, d, kind);
            shell.cx(|cx| ask_delete_of(cx, Vec::new(), &elements));
        }
        return;
    }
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
            open_rename(shell, *node, element);
        }
        return;
    }
    if delete {
        if shift {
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

pub(crate) fn selects_here(shell: &Shell, d: Obj) -> bool {
    let here = selected_here(shell, d);
    !here.elements.is_empty() || !here.figures.is_empty()
}

fn line_elements_here(shell: &Shell, d: Obj, kind: Option<&'static dyn crate::kinds::DiagramKind>) -> Vec<Uuid> {
    let here = selected_here(shell, d);
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return Vec::new() };
    let by_a_line = |e: &Obj| {
        archforge_diagram::views_of(store, *e).1.iter().any(|edge| archforge_diagram::diagram_of(store, *edge) == Some(d))
            && kind.is_some_and(|k| k.deletes(store, *e))
    };
    here.elements.into_iter().filter(by_a_line).filter_map(|e| uuid(store, e)).collect()
}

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

pub fn retain_valid(state: &mut crate::canvas::State, store: &Store) {
    let alive = |id: &Uuid| store.by_uuid(*id).is_some_and(|o| store.is_alive(o));
    if state.rename.as_ref().is_some_and(|r| !alive(&r.element)) {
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
