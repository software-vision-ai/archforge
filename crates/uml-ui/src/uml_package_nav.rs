use std::collections::HashMap;

use archforge_diagram::{ProjectView, diagram, grid::drawn_bounds, node};
use archforge_mof::{Obj, Store, Uuid, Value};
use egui::{Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

use crate::uml_nav_route::{Route, Step};
use crate::uml_state::{uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::panels::control_cx;

pub const ENTER_COVER: f32 = 0.6;
pub const REST: f64 = 0.6;
pub const QUIET: f64 = 0.3;
pub const LANDING: f32 = 1.0;
const MAX_DEPTH: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landing {
    pub(crate) package: Uuid,
    pub(crate) view: Option<(Vec2, f32)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nav {
    pub routes: HashMap<Uuid, Route>,
    pub reveal: Option<Landing>,
    pub centre: bool,
    pub(crate) settled: u64,
    pub last_zoom: Option<f64>,
    pub disarmed: bool,
}

impl Nav {
    pub(crate) fn keep_open(&mut self, tabs: &[Uuid]) {
        self.routes.retain(|tab, _| tabs.contains(tab));
    }

    pub(crate) fn closed(&mut self, diagram: Uuid) {
        self.routes.remove(&diagram);
    }

    pub(crate) fn forget(&mut self) {
        self.routes.clear();
        (self.reveal, self.centre) = (None, false);
    }
}

fn nav<'a>(cx: &'a mut Ctx<'_>) -> Option<&'a mut Nav> {
    uml_mut(cx.notation_states).map(|uml| &mut uml.nav)
}

fn switched(cx: &mut Ctx, now: f64) {
    cx.canvas.switched = Some(now);
    if let Some(nav) = nav(cx) {
        nav.disarmed = true;
    }
}

fn is_package(store: &Store, o: Obj) -> bool {
    store.class_of(o).ok() == Some(archforge_uml::PACKAGE)
}

pub fn package_of_diagram(store: &Store, d: Obj) -> Option<Obj> {
    let kind = store.get(d, diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string))?;
    if kind != archforge_uml::STRUCTURE_DIAGRAM {
        return None;
    }
    store.get(d, diagram::ELEMENT).ok().and_then(|v| v.as_ref()).filter(|p| store.is_alive(*p) && is_package(store, *p))
}

pub(crate) fn chain(store: &Store, package: Obj) -> Vec<Obj> {
    let mut out = vec![package];
    while out.len() < MAX_DEPTH {
        match out.last().and_then(|p| archforge_uml::commands::package_of(store, *p)) {
            Some(parent) => out.push(parent),
            None => break,
        }
    }
    out.reverse();
    out
}

fn nodes(store: &Store, d: Obj) -> Vec<Obj> {
    store.list(d, diagram::NODE).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|n| store.is_alive(*n)).collect()
}

fn element(store: &Store, n: Obj) -> Option<Obj> {
    store.get(n, node::ELEMENT).ok().and_then(|v| v.as_ref()).filter(|e| store.is_alive(*e))
}

fn screen(view: archforge_shell_api::canvas::View, store: &Store, notations: &ProjectView, n: Obj) -> Rect {
    view.rect(&drawn_bounds(store, notations, n))
}

fn area(r: Rect) -> f32 {
    if r.is_positive() { r.width() * r.height() } else { 0.0 }
}

fn default_of(cx: &mut Ctx, package: Uuid) -> Option<Uuid> {
    let session = cx.session.as_mut()?;
    match session.execute("uml.package.diagram", &json!({ "package": package.to_string() })) {
        Ok(o) => o.value.get("id").and_then(|i| i.as_str()).and_then(Uuid::parse),
        Err(e) => {
            let why = archforge_shell_api::panels::refusal(cx.notation_uis, &e);
            let unsound = matches!(&e, archforge_engine::EngineError::Failed { error, .. }
                if matches!(error.reason, Some(archforge_engine::Reason::InvalidBinding { .. })));
            let doc = session.doc();
            let none_own = doc.by_uuid(package).is_some_and(|o| archforge_uml::defaults::eligible(doc, o).is_empty());
            let said = if unsound { unsound_note(&why, none_own) } else { why };
            cx.canvas.notice = Some(said);
            None
        }
    }
}

fn unsound_note(why: &str, none_own: bool) -> String {
    let then = if none_own {
        tr("{why} Select the package and choose New diagram in Properties, under Default diagram.")
    } else {
        tr("{why} Select the package and choose the diagram in Properties, under Default diagram.")
    };
    fmt(&then, &[("why", why)])
}

pub fn enter(cx: &mut Ctx, package: Uuid, now: f64) {
    enter_by(cx, package, now, false);
}

fn enter_by(cx: &mut Ctx, package: Uuid, now: f64, by_zoom: bool) {
    let Some(from) = cx.canvas.active else { return };
    let Some(d) = default_of(cx, package) else { return };
    let view = (!by_zoom).then_some((cx.canvas.pan, cx.canvas.zoom));
    if d != from
        && let Some(session) = cx.session.as_ref()
        && let Some(nav) = uml_mut(cx.notation_states).map(|uml| &mut uml.nav)
    {
        let store = session.doc();
        let source_name = store.by_uuid(from).map(|o| archforge_core::name_of(store, o)).unwrap_or_default();
        let mut route = nav.routes.get(&from).cloned().unwrap_or_default();
        route.push(Step { source: from, destination: d, source_name, view, history: session.history() });
        nav.routes.insert(d, route);
    }
    archforge_shell_api::canvas::open_cx(cx, d);
    if by_zoom && d != from && cx.canvas.active == Some(d) {
        cx.canvas.views.remove(&from);
    }
    cx.canvas.fit_pending = false;
    cx.canvas.zoom = LANDING;
    let settled = cx.canvas.settled;
    if let Some(nav) = nav(cx) {
        (nav.centre, nav.reveal, nav.settled) = (true, None, settled);
    }
    switched(cx, now);
}

pub fn leave(cx: &mut Ctx, package: Uuid, now: f64) {
    let Some(d) = default_of(cx, package) else { return };
    if let Some(nav) = nav(cx) {
        nav.routes.remove(&d);
    }
    switch_out(cx, d, None, now);
}

fn switch_out(cx: &mut Ctx, d: Uuid, reveal: Option<Landing>, now: f64) -> bool {
    archforge_shell_api::canvas::open_cx(cx, d);
    match (reveal, cx.canvas.views.get(&d).copied()) {
        (Some(_), _) => {
            cx.canvas.zoom = LANDING;
            cx.canvas.fit_pending = false;
        }
        (None, Some((pan, zoom))) => {
            cx.canvas.pan = pan;
            cx.canvas.zoom = zoom;
            cx.canvas.fit_pending = false;
        }
        (None, None) => cx.canvas.fit_pending = true,
    }
    let settled = cx.canvas.settled;
    if let Some(nav) = nav(cx) {
        (nav.reveal, nav.centre, nav.settled) = (reveal, false, settled);
    }
    switched(cx, now);
    cx.canvas.active == Some(d)
}

#[derive(Debug, Default)]
struct Back {
    to: Option<(Uuid, Option<(Vec2, f32)>)>,
    deleted: Option<String>,
}

fn take_return(cx: &mut Ctx) -> Back {
    let (Some(from), Some(session)) = (cx.canvas.active, cx.session.as_ref()) else { return Back::default() };
    let Some(nav) = uml_mut(cx.notation_states).map(|uml| &mut uml.nav) else { return Back::default() };
    let Some(mut route) = nav.routes.remove(&from) else { return Back::default() };
    let (store, history) = (session.doc(), session.history());
    let shown = |s: Uuid| store.by_uuid(s).is_some_and(|d| store.is_alive(d) && store.class_of(d).ok() == Some(archforge_diagram::DIAGRAM));
    let taken = route.take_return(history, shown);
    let deleted = taken.skipped.into_iter().find(|s| s.history == history).map(|s| s.source_name);
    let to = taken.reached.map(|step| {
        nav.routes.insert(step.source, route);
        (step.source, step.view)
    });
    Back { to, deleted }
}

fn most_covered(store: &Store, notations: &ProjectView, d: Obj, view: archforge_shell_api::canvas::View, r: Rect) -> Option<(Obj, f32)> {
    let canvas_area = area(r).max(1.0);
    nodes(store, d)
        .into_iter()
        .filter_map(|n| {
            element(store, n).filter(|e| is_package(store, *e)).map(|e| (e, area(screen(view, store, notations, n).intersect(r)) / canvas_area))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

fn restorable(store: &Store, notations: &ProjectView, r: Rect, d: Obj, card: Obj, (pan, zoom): (Vec2, f32)) -> bool {
    let (least, most) = archforge_shell_api::canvas::ZOOM_RANGE;
    if !pan.is_finite() || !zoom.is_finite() || !(least..=most).contains(&zoom) {
        return false;
    }
    let view = archforge_shell_api::canvas::View { origin: r.min, pan, zoom };
    area(screen(view, store, notations, card).intersect(r)) > 0.0
        && most_covered(store, notations, d, view, r).is_none_or(|(_, cover)| cover < ENTER_COVER)
}

fn land(cx: &mut Ctx, r: Rect, d: Obj, landing: Landing) {
    let Some((store, notations)) = cx.session.as_ref().map(|s| (s.doc(), s.view())) else { return };
    let card = store.by_uuid(landing.package).and_then(|p| nodes(store, d).into_iter().find(|n| element(store, *n) == Some(p)));
    cx.canvas.fit_pending = false;
    match (card, landing.view) {
        (Some(card), Some(view)) if restorable(store, notations, r, d, card, view) => (cx.canvas.pan, cx.canvas.zoom) = view,
        (Some(card), _) => {
            let b = drawn_bounds(store, notations, card);
            let centre = vec2((b.x + b.width / 2.0) as f32, (b.y + b.height / 2.0) as f32);
            centre_at_landing(cx.canvas, r, Some(centre));
        }
        (None, _) => {
            let bounds = archforge_shell_api::canvas::diagram_bounds(store, notations, d);
            let cards = archforge_shell_api::canvas::diagram_cards(store, notations, d);
            archforge_shell_api::canvas::fit(cx.canvas, r.size(), bounds, cards, archforge_shell_api::canvas::FIT_LEAST);
        }
    }
}

fn centre_at_landing(state: &mut archforge_shell_api::canvas::State, r: Rect, centre: Option<Vec2>) {
    state.zoom = LANDING;
    state.fit_pending = false;
    let pan = centre.map_or(Vec2::ZERO, |c| r.size() / 2.0 - c * LANDING);
    state.pan = if pan.is_finite() { pan } else { Vec2::ZERO };
}

pub(crate) fn before_draw(cx: &mut Ctx, ui: &egui::Ui, r: Rect, d: Obj) {
    let now = ui.input(|i| i.time);
    let Some((store, notations)) = cx.session.as_ref().map(|s| (s.doc(), s.view())) else { return };
    let Some(here) = package_of_diagram(store, d) else { return };
    let settled = cx.canvas.settled;
    let (reveal, centre) = match uml_mut(cx.notation_states).map(|uml| &mut uml.nav) {
        Some(nav) if nav.settled == settled => (nav.reveal.take(), std::mem::take(&mut nav.centre)),
        Some(nav) => {
            (nav.reveal, nav.centre) = (None, false);
            (None, false)
        }
        None => (None, false),
    };
    if let Some(landing) = reveal {
        land(cx, r, d, landing);
    } else if centre {
        let boxes: Vec<archforge_diagram::Rect> = archforge_diagram::grid::drawn_nodes(store, notations, d).map(|(_, b)| b).collect();
        let centre = if boxes.is_empty() {
            None
        } else {
            let (x0, y0) = boxes.iter().fold((f64::INFINITY, f64::INFINITY), |(x, y), b| (x.min(b.x), y.min(b.y)));
            let (x1, y1) = boxes.iter().fold((f64::NEG_INFINITY, f64::NEG_INFINITY), |(x, y), b| (x.max(b.x + b.width), y.max(b.y + b.height)));
            Some(vec2(((x0 + x1) / 2.0) as f32, ((y0 + y1) / 2.0) as f32))
        };
        centre_at_landing(cx.canvas, r, centre);
    }
    keys(cx, ui, r, d, here, now);
    let intent = std::mem::take(&mut cx.canvas.zoom_intent);
    let (last_switch, fit_pending) = (cx.canvas.switched, cx.canvas.fit_pending);
    let Some(nav) = nav(cx) else { return };
    let rested = nav.last_zoom.is_none_or(|t| now - t >= QUIET) && last_switch.is_none_or(|t| now - t >= REST);
    if nav.disarmed && rested {
        nav.disarmed = false;
    }
    if intent != 0.0 {
        nav.last_zoom = Some(now);
    }
    if intent == 0.0 || (intent - 1.0).abs() < f32::EPSILON || nav.disarmed || fit_pending {
        return;
    }
    let Some((store, notations)) = cx.session.as_ref().map(|s| (s.doc(), s.view())) else { return };
    let view = archforge_shell_api::canvas::View { origin: r.min, pan: cx.canvas.pan, zoom: cx.canvas.zoom };
    if intent > 1.0 {
        if let Some((package, cover)) = most_covered(store, notations, d, view, r)
            && cover >= ENTER_COVER
            && let Ok(id) = store.uuid(package)
        {
            enter_by(cx, id, now, true);
        }
    } else if cx.canvas.zoom <= archforge_shell_api::canvas::zoom_out_floor(cx.canvas) + f32::EPSILON {
        let Ok(left) = store.uuid(here) else { return };
        let parent = archforge_uml::commands::package_of(store, here).map(|p| store.uuid(p));
        let back = take_return(cx);
        let target = match (back.to, parent) {
            (Some(way_in), _) => Some(way_in),
            (None, Some(Ok(parent))) => default_of(cx, parent).map(|d| (d, None)),
            (None, None) if back.deleted.is_none() => {
                stay(cx, tr("This is the top package: zooming out goes no further"), now);
                return;
            }
            (None, _) => None,
        };
        let Some((to, view)) = target else {
            stay(cx, tr("No return destination is available. Open a diagram from Models."), now);
            return;
        };
        if switch_out(cx, to, Some(Landing { package: left, view }), now)
            && let Some(deleted) = back.deleted
        {
            say_returned(cx, &deleted, to);
        }
    }
}

fn say_returned(cx: &mut Ctx, deleted: &str, reached: Uuid) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let called = archforge_shell_api::notation_ui::diagram_called;
    let deleted = called(deleted);
    let reached = called(&store.by_uuid(reached).map(|d| archforge_core::name_of(store, d)).unwrap_or_default());
    let said = tr("{deleted} was deleted. Returned to {reached}.");
    cx.canvas.notice = Some(fmt(&said, &[("deleted", deleted.as_str()), ("reached", reached.as_str())]));
}

fn stay(cx: &mut Ctx, why: String, now: f64) {
    cx.canvas.notice = Some(why);
    switched(cx, now);
}

fn keys(cx: &mut Ctx, ui: &egui::Ui, r: Rect, d: Obj, here: Obj, now: f64) {
    let selected = cx.session.as_ref().and_then(|s| selected_package(cx, s.doc(), d));
    if !(cx.canvas.focused || selected.is_some())
        || cx.panels.menu_open()
        || cx.canvas.rename.is_some()
        || uml(cx.notation_states).is_some_and(|uml| uml.inline.is_some())
        || cx.canvas.note_edit.is_some()
        || ui.memory(|m| m.focused().is_some())
    {
        return;
    }
    let (down, up, zoom_in, zoom_out) = ui.input_mut(pressed);
    if zoom_in || zoom_out {
        archforge_shell_api::canvas::zoom_by(
            cx.canvas,
            if zoom_in { archforge_shell_api::canvas::ZOOM_STEP } else { 1.0 / archforge_shell_api::canvas::ZOOM_STEP },
            r.size() / 2.0,
        );
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    if down && let Some(package) = selected {
        enter(cx, package, now);
    } else if up && let Some(parent) = archforge_uml::commands::package_of(store, here).and_then(|p| store.uuid(p).ok()) {
        leave(cx, parent, now);
    }
}

fn pressed(i: &mut egui::InputState) -> (bool, bool, bool, bool) {
    use archforge_shell_api::actions::{Keys, take, take_plain};
    let chord = |key| Keys { modifiers: egui::Modifiers::COMMAND, key };
    (
        take(i, &chord(egui::Key::ArrowDown)),
        take(i, &chord(egui::Key::ArrowUp)),
        take_plain(i, egui::Key::Plus) | take_plain(i, egui::Key::Equals),
        take_plain(i, egui::Key::Minus),
    )
}

fn selected_package(cx: &Ctx, store: &Store, d: Obj) -> Option<Uuid> {
    let selection = &cx.session.as_ref()?.view().selection;
    let [one] = selection.as_slice() else { return None };
    let package = if is_package(store, *one) { *one } else { element(store, *one).filter(|e| is_package(store, *e))? };
    nodes(store, d).into_iter().any(|n| element(store, n) == Some(package)).then(|| store.uuid(package).ok()).flatten()
}

pub(crate) fn after_draw(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj, corner: Option<Rect>) -> f32 {
    let now = ui.input(|i| i.time);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return 0.0 };
    let Some(here) = package_of_diagram(store, d) else { return 0.0 };
    let below = path_bar(cx, ui, p, r, here, now, corner);
    open_control(cx, ui, p, r, d, now);
    below
}

fn path_bar(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, here: Obj, now: f64, corner: Option<Rect>) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return 0.0 };
    let path: Vec<(Uuid, String)> =
        chain(store, here).into_iter().filter_map(|o| Some((store.uuid(o).ok()?, archforge_core::name_of(store, o)))).collect();
    let paint = ui.painter().clone();
    let room = (r.width() - 32.0).max(0.0);
    let galleys: Vec<_> = path
        .iter()
        .enumerate()
        .map(|(i, (_, name))| {
            let last = i + 1 == path.len();
            let ty = if last { types::UI_STRONG } else { types::UI };
            ux::galley(&paint, name, ty, if last { p.text } else { p.accent }, Some(180.0))
        })
        .collect();
    const MORE: f32 = 30.0;
    const CHEVRON: f32 = 18.0;
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 20.0).collect();
    let width_from = |start: usize| -> f32 {
        let shown: f32 = widths[start..].iter().sum::<f32>() + CHEVRON * (widths.len() - start).saturating_sub(1) as f32;
        shown + if start > 0 { MORE + CHEVRON } else { 0.0 } + 8.0
    };
    let mut start = 0;
    while start + 1 < widths.len() && width_from(start) > room {
        start += 1;
    }
    let beside = corner.map_or(room, |c| (c.left() - 12.0 - r.left() - 16.0).min(room));
    let top = match corner {
        Some(c) if width_from(0) > beside => c.bottom() + 8.0,
        _ => r.top() + 14.0,
    };
    let bar = Rect::from_min_size(pos2(r.left() + 16.0, top), vec2(width_from(start).min(room), 30.0));
    widgets_record(cx, ui, bar);
    paint.rect_filled(bar, 8.0, p.surface);
    paint.rect_stroke(bar, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let clip = paint.with_clip_rect(bar);
    let mut x = bar.left() + 4.0;
    let mut go: Option<Uuid> = None;
    let chevron =
        |x: f32, y: f32| ux::icon_in(&clip, Rect::from_center_size(pos2(x + 9.0, y), Vec2::splat(12.0)), &icons::CHEVRON_RIGHT, p.text_muted);
    if start > 0 {
        let b = Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(MORE, 22.0));
        let hidden: Vec<&str> = path[..start].iter().map(|(_, n)| n.as_str()).collect();
        let resp = control_cx(cx, ui, "workspace.canvas.path.more", "button", b, true)
            .accessible_name(fmt(&tr("Folded packages: {names}"), &[("names", &hidden.join(", "))]))
            .on_hover_text(hidden.join(" › "));
        clip.rect_filled(b, 5.0, if resp.hovered() { p.accent_tint } else { p.field });
        if resp.has_focus() {
            clip.rect_stroke(b, 5.0, Stroke::new(2.0, p.focus), StrokeKind::Inside);
        }
        ux::text_mid(&clip, b.left() + 9.0, b.center().y, "…", types::UI, p.accent, None);
        if resp.clicked() {
            go = path.get(start - 1).map(|(id, _)| *id);
        }
        x = b.right();
        chevron(x, b.center().y);
        x += CHEVRON;
    }
    for (i, ((id, name), g)) in path.iter().zip(galleys).enumerate().skip(start) {
        let last = i + 1 == path.len();
        let b = Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(g.size().x + 20.0, 22.0));
        if !last {
            let resp = control_cx(cx, ui, &format!("workspace.canvas.path.{i}"), "button", b.intersect(bar), true)
                .accessible_name(name.as_str())
                .on_hover_text(tr("Open this package's diagram"));
            clip.rect_filled(b, 5.0, if resp.hovered() { p.accent_tint } else { p.field });
            if resp.has_focus() {
                clip.rect_stroke(b, 5.0, Stroke::new(2.0, p.focus), StrokeKind::Inside);
            }
            if resp.clicked() {
                go = Some(*id);
            }
        } else {
            archforge_shell_api::widgets::record_visible(ui, cx.registry, &format!("workspace.canvas.path.{i}"), "text", b.intersect(bar));
        }
        let ink = if last { p.text } else { p.accent };
        clip.galley(pos2(b.left() + 10.0, b.center().y - g.size().y / 2.0), g, ink.into());
        x = b.right();
        if !last {
            chevron(x, b.center().y);
            x += CHEVRON;
        }
    }
    if let Some(id) = go {
        leave(cx, id, now);
    }
    bar.bottom() - r.top()
}

fn widgets_record(cx: &mut Ctx, ui: &egui::Ui, bar: Rect) {
    archforge_shell_api::widgets::record_visible(ui, cx.registry, "workspace.canvas.path", "toolbar", bar);
}

fn open_control(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj, now: f64) {
    let Some((store, notations)) = cx.session.as_ref().map(|s| (s.doc(), s.view())) else { return };
    let Some(package) = selected_package(cx, store, d) else { return };
    let Some(o) = store.by_uuid(package) else { return };
    let Some(n) = nodes(store, d).into_iter().find(|n| element(store, *n) == Some(o)) else { return };
    let Ok(node_id) = store.uuid(n) else { return };
    let view = archforge_shell_api::canvas::View { origin: r.min, pan: cx.canvas.pan, zoom: cx.canvas.zoom };
    let card = screen(view, store, notations, n);
    let paint = ui.painter().with_clip_rect(r);
    let label = tr("Open");
    let g = ux::galley(&paint, &label, types::CAPTION_STRONG, p.on_accent, None);
    let size = vec2(g.size().x + 34.0, 24.0);
    if card.width() < size.x + 24.0 || card.height() < size.y + 20.0 {
        return;
    }
    let b = Rect::from_min_size(pos2(card.right() - size.x - 12.0, card.top() + 12.0), size);
    if !r.contains_rect(b) {
        return;
    }
    let named = fmt(&tr("Open {package}"), &[("package", &archforge_core::name_of(store, o))]);
    let resp = control_cx(cx, ui, &format!("workspace.canvas.node.{node_id}.enter"), "button", b, true)
        .accessible_name(named)
        .on_hover_text(tr("Open this package's diagram (⌘↓)"));
    paint.rect_filled(b, 6.0, p.accent_fill);
    if resp.has_focus() {
        paint.rect_stroke(b.expand(2.0), 8.0, Stroke::new(2.0, p.focus), StrokeKind::Outside);
    }
    ux::icon_in(&paint, Rect::from_center_size(pos2(b.left() + 14.0, b.center().y), Vec2::splat(10.0)), &icons::OPEN_IN, p.on_accent);
    paint.galley(pos2(b.left() + 24.0, b.center().y - g.size().y / 2.0), g, p.on_accent.into());
    if resp.clicked() {
        enter(cx, package, now);
    }
}

pub(crate) fn move_package(cx: &mut Ctx, package: Obj, to: Obj) -> Result<(), String> {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return Ok(()) };
    if archforge_uml::commands::package_of(store, package) == Some(to) {
        return Ok(());
    }
    let (Ok(package_id), Ok(to_id)) = (store.uuid(package), store.uuid(to)) else { return Ok(()) };
    let (what, into) = (archforge_core::name_of(store, package), archforge_core::name_of(store, to));
    let label = tr("Move package");
    let Some(session) = cx.session.as_mut() else { return Ok(()) };
    let moved =
        session.batch(&label, |b| b.execute("uml.package.move", &json!({ "package": package_id.to_string(), "to": to_id.to_string() })).map(|_| ()));
    moved.map_err(|e| archforge_shell_api::panels::refusal(cx.notation_uis, &e))?;
    let text = archforge_shell_api::i18n::fmt(&tr("{what} moved into {where}"), &[("what", what.as_str()), ("where", into.as_str())]);
    cx.canvas.toast = Some(archforge_shell_api::canvas::Toast { text, until: cx.frames.saturating_add(300), undo_label: Some(label) });
    Ok(())
}

#[cfg(test)]
mod tests {
    use egui::{Event, Key, Modifiers};

    fn read(event: &Event) -> ((bool, bool, bool, bool), bool) {
        let mut input = egui::InputState::default();
        input.events = vec![event.clone()];
        (super::pressed(&mut input), input.events.is_empty())
    }

    fn down(modifiers: Modifiers, key: Key) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
    }

    #[test]
    fn the_keys_are_exact_and_take_only_their_own_press() {
        let none = (false, false, false, false);
        let mac = Modifiers::MAC_CMD.plus(Modifiers::COMMAND);
        for shape in [mac, Modifiers::CTRL.plus(Modifiers::COMMAND)] {
            assert_eq!(read(&down(shape, Key::ArrowDown)), ((true, false, false, false), true), "{shape:?}");
            assert_eq!(read(&down(shape, Key::ArrowUp)), ((false, true, false, false), true), "{shape:?}");
            assert_eq!(read(&down(shape, Key::Minus)), (none, false), "{shape:?}: a chord of −");
            for key in [Key::ArrowDown, Key::ArrowUp, Key::Equals, Key::Minus] {
                for more in [Modifiers::SHIFT, Modifiers::ALT] {
                    assert_eq!(read(&down(shape | more, key)), (none, false), "{shape:?} {more:?} {key:?}");
                }
            }
        }
        for key in [Key::ArrowDown, Key::ArrowUp] {
            assert_eq!(read(&down(mac | Modifiers::CTRL, key)), (none, true), "a Mac's Control with {key:?}");
        }
        for held in [Modifiers::NONE, Modifiers::SHIFT] {
            for (key, read_as) in
                [(Key::Plus, (false, false, true, false)), (Key::Equals, (false, false, true, false)), (Key::Minus, (false, false, false, true))]
            {
                assert_eq!(read(&down(held, key)), (read_as, true), "{held:?} {key:?}");
                assert_eq!(read(&down(held | Modifiers::ALT, key)), (none, false), "{held:?} with Alt {key:?}");
            }
        }
        assert_eq!(read(&down(Modifiers::CTRL, Key::Minus)), (none, false), "Control alone");
    }
}
