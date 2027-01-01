use archforge_diagram::figure::{CardTitle, Text, Tone};
use archforge_diagram::node;
use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::nary;
use egui::{Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

use crate::uml_relate::Relate;
use crate::uml_state::menus;
use crate::uml_state::{UmlState, uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::canvas::{Drawing, Look, Tool, View, along, exit_point, look_of, title_line};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::editing::Action;
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::kinds::{CardDrawn, Press};
use archforge_shell_api::notation_ui::Subject;
use archforge_shell_api::panels::{FIELD, PAD, ROW, check_cx, control_cx, icon_button_cx, run_cx, section_cx, select_field_cx, text_field_cx};
use archforge_shell_api::widgets;

const FINISHES: &str = "Enter, or a double-click on the last class, finishes once there are 3 ends or more. One undo step adds the association, its diamond and every end.";
const SELECTING: &str = "Selecting the diamond or any leg selects the one association. Remove from this diagram hides it here; Delete from the model deletes it and its ends everywhere.";
const BINARY_UNNAMED: &str = "Make it binary turns it into a plain association between {first} and {second}, keeping both ends, as one undo step. Keep 3 ends, or Esc, changes nothing.";
const BINARY_NAMED: &str = "Make it binary turns {name} into a plain association between {first} and {second}, keeping its name and both ends, as one undo step. Keep 3 ends, or Esc, changes nothing.";

const TOOL: &str = crate::uml_relate::TOOL;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Nary {
    Draft { diagram: Uuid, ends: Vec<DraftEnd> },
    AddEnd { diagram: Uuid, association: Uuid },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraftEnd {
    pub class: Uuid,
    pub node: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndEdit {
    pub association: Uuid,
    pub end: usize,
    pub role: String,
    pub ty: Option<Uuid>,
    pub multiplicity: String,
    pub navigable: bool,
    pub ordered: bool,
    pub unique: bool,
    pub refused: Option<(Option<&'static str>, String)>,
    pub opened: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoveAsk {
    pub association: Uuid,
    pub end: usize,
    pub opened: bool,
}

fn name_of(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

fn uuid(store: &Store, o: Obj) -> Option<Uuid> {
    store.uuid(o).ok()
}

pub fn armed(cx: &CtxRef) -> bool {
    cx.canvas.tool == Tool::Connect(TOOL)
        && uml(cx.notation_states).map(|uml| uml.relation).unwrap_or_default() == Relate::NAry
        && on_class_diagram(cx)
}

pub(crate) fn on_class_diagram(cx: &CtxRef) -> bool {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return false };
    let kind = cx.canvas.active.and_then(|id| store.by_uuid(id)).and_then(|d| store.get(d, archforge_diagram::diagram::KIND).ok());
    kind.is_some_and(|k| k.as_str() == Some(archforge_uml::STRUCTURE_DIAGRAM))
}

pub(crate) fn clicks(cx: &CtxRef, tool: &str) -> bool {
    tool == TOOL && armed(cx)
}

fn draft(cx: &Ctx) -> Vec<DraftEnd> {
    match uml(cx.notation_states).and_then(|uml| uml.nary.as_ref()) {
        Some(Nary::Draft { diagram, ends }) if cx.canvas.active == Some(*diagram) => ends.clone(),
        _ => Vec::new(),
    }
}

pub(crate) fn adding_end(cx: &CtxRef) -> Option<Uuid> {
    match uml(cx.notation_states).and_then(|uml| uml.nary.as_ref()) {
        Some(Nary::AddEnd { diagram, association }) if cx.canvas.active == Some(*diagram) => Some(*association),
        _ => None,
    }
}

pub(crate) fn retain(state: &mut UmlState, canvas: &archforge_shell_api::canvas::State, store: &Store) {
    let alive = |id: &Uuid| store.by_uuid(*id).is_some_and(|o| store.is_alive(o));
    let keep = match &state.nary {
        None => true,
        Some(Nary::Draft { diagram, ends }) => {
            canvas.active == Some(*diagram)
                && canvas.tool == Tool::Connect(TOOL)
                && state.relation == Relate::NAry
                && ends.iter().all(|e| alive(&e.class) && alive(&e.node))
        }
        Some(Nary::AddEnd { diagram, association }) => {
            canvas.active == Some(*diagram)
                && canvas.tool == Tool::Select
                && store.by_uuid(*association).is_some_and(|a| store.is_alive(a) && nary::is_nary(store, a))
        }
    };
    if !keep {
        state.nary = None;
    }
    if state.nary_menu.as_ref().is_some_and(|(_, a)| store.by_uuid(*a).is_none_or(|a| !store.is_alive(a) || !is_diamond(store, a))) {
        state.nary_menu = None;
    }
}

fn roles(store: &Store, classes: &[Obj]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in classes {
        let role = nary::default_role(store, *c, &out);
        out.push(role);
    }
    out
}

pub(crate) fn pointer(cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
    let card = |at: Pos2| (press.node_at)(at).and_then(|n| uuid(press.store, n));
    match cx.canvas.tool {
        Tool::Connect(tool) if clicks(cx, tool) => Some(match press.at {
            Some(at) if press.clicked => match card(at) {
                Some(node) => {
                    let (d, double) = (press.d, press.double);
                    Action::Own(Box::new(move |cx| click(cx, d, node, double)))
                }
                None => Action::Own(Box::new(cancel)),
            },
            _ => Action::Nothing,
        }),
        Tool::Select if press.clicked && adding_end(cx).is_some() => {
            let at = press.at?;
            Some(match card(at) {
                Some(node) => Action::Own(Box::new(move |cx| add_end(cx, node))),
                None => Action::Own(Box::new(cancel)),
            })
        }
        _ => None,
    }
}

pub(crate) fn secondary_click(press: &Press<'_>) -> Option<Action> {
    let (store, at) = (press.store, press.at?);
    let shown = match (press.node_at)(at) {
        Some(n) => archforge_shell_api::editing::element_of(store, n),
        None => (press.line_at)(at).and_then(|e| store.get(e, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref())),
    };
    let a = shown.map(|e| press.notations.selects_as(store, e)).filter(|a| is_diamond(store, *a)).and_then(|a| uuid(store, a))?;
    Some(Action::Own(Box::new(move |cx| {
        archforge_shell_api::editing::select_cx(cx, vec![a]);
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.nary_menu = Some((at, a));
        }
    })))
}

fn shown_by(store: &Store, element: Obj) -> Option<Obj> {
    if is_diamond(store, element) {
        return Some(element);
    }
    nary::association_of_end(store, element).or_else(|| archforge_uml::links::leg_of(store, element).map(|leg| leg.link))
}

fn legs(store: &Store, shown: Obj) -> Vec<(usize, Obj)> {
    if nary::is_nary(store, shown) {
        return nary::ends(store, shown).into_iter().enumerate().collect();
    }
    let ends = archforge_uml::links::association_of(store, shown).map(|a| nary::ends(store, a)).unwrap_or_default();
    let slots = |(i, end): (usize, Obj)| archforge_uml::links::slots_of_end(store, shown, end).into_iter().map(move |s| (i, s));
    ends.into_iter().enumerate().flat_map(slots).collect()
}

fn leg_handle_id(i: usize, k: usize) -> String {
    if k == 0 { format!("workspace.canvas.leg-end.{i}") } else { format!("workspace.canvas.leg-end.{i}.{k}") }
}

pub fn click(cx: &mut Ctx, d: Obj, node: Uuid, double: bool) {
    cx.canvas.notice = None;
    let mut ends = draft(cx);
    if double && ends.len() >= nary::MIN_ENDS {
        finish(cx, d);
        return;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(diagram) = uuid(store, d) else { return };
    let Some(c) = crate::uml_relate::end_of_node(Relate::NAry, store, node) else {
        cx.canvas.notice = Some(tr("An n-ary association joins classes and interfaces"));
        return;
    };
    if let Some(why) = crate::uml_relate::association_refusal(Relate::Association, store, c) {
        cx.canvas.notice = Some(why);
        return;
    }
    if ends.len() >= nary::MAX_ENDS {
        cx.canvas.notice = Some(fmt(&tr("An association takes at most {n} ends"), &[("n", &nary::MAX_ENDS.to_string())]));
        return;
    }
    let Some(class) = uuid(store, c) else { return };
    ends.push(DraftEnd { class, node });
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.nary = Some(Nary::Draft { diagram, ends });
    }
}

pub(crate) fn back(cx: &mut Ctx) {
    if let Some(Nary::Draft { ends, .. }) = uml_mut(cx.notation_states).and_then(|uml| uml.nary.as_mut()) {
        ends.pop();
    }
}

pub(crate) fn cancel(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.nary = None;
    }
    cx.canvas.tool = Tool::Select;
}

pub(crate) fn diamond_place(cards: &[archforge_diagram::Rect]) -> Option<archforge_diagram::Rect> {
    if cards.is_empty() {
        return None;
    }
    let n = cards.len() as f64;
    let cx = cards.iter().map(|r| r.x + r.width / 2.0).sum::<f64>() / n;
    let cy = cards.iter().map(|r| r.y + r.height / 2.0).sum::<f64>() / n;
    let (w, h) = nary::DIAMOND_SIZE;
    let place = archforge_diagram::Rect::new((cx - w / 2.0).round(), (cy - h / 2.0).round(), w, h);
    (place.x.is_finite() && place.y.is_finite()).then_some(place)
}

pub(crate) fn finish(cx: &mut Ctx, d: Obj) {
    let ends = draft(cx);
    if ends.len() < nary::MIN_ENDS {
        cx.canvas.notice = Some(tr("An n-ary association needs three ends or more: click another class"));
        return;
    }
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(diagram) = uuid(store, d) else { return };
    let picked: Vec<Uuid> = ends.iter().map(|e| e.node).collect();
    let Some(place) = diamond_place(&cards(store, session.view(), &picked)) else { return };
    let classes: Vec<String> = ends.iter().map(|e| e.class.to_string()).collect();
    let nodes: Vec<String> = ends.iter().map(|e| e.node.to_string()).collect();
    let out = session.batch(&tr("Add n-ary association"), |b| {
        let a = b.execute("uml.association.add-nary", &json!({ "classes": classes }))?;
        let id = a.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
        let made: Vec<String> =
            a.get("ends").and_then(|e| e.as_array()).into_iter().flatten().filter_map(|e| e.as_str().map(str::to_string)).collect();
        place_diamond(b, &diagram.to_string(), &id, &place, made.iter().zip(&nodes))
    });
    match out {
        Ok(o) => {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.nary = None;
            }
            cx.canvas.tool = Tool::Select;
            if let Some(id) = o.value.get(0).and_then(|v| v.get("id")).and_then(|v| v.as_str())
                && let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id] }))
            {
                cx.canvas.notice = Some(e);
            }
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

pub(crate) fn place_diamond<'l, V: archforge_engine::View<Store>>(
    b: &mut archforge_engine::Batch<'_, Store, V>,
    diagram: &str,
    element: &str,
    place: &archforge_diagram::Rect,
    legs: impl Iterator<Item = (&'l String, &'l String)>,
) -> Result<(), archforge_engine::EngineError> {
    let at = json!({ "diagram": diagram, "element": element, "x": place.x, "y": place.y, "width": place.width, "height": place.height });
    let made = b.execute("diagram.place", &at)?;
    for (end, card) in legs {
        b.execute("diagram.connect", &json!({ "diagram": diagram, "element": end, "source": made.get("id"), "target": card }))?;
    }
    Ok(())
}

pub(crate) fn keys(cx: &mut Ctx, ui: &egui::Ui, d: Obj) -> bool {
    let drafting = armed(&cx.cx_ref());
    let adding = adding_end(&cx.cx_ref()).is_some();
    if !drafting && !adding {
        return false;
    }
    let (enter, back_key, escape) = ui.input(|i| {
        (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Backspace) || i.key_pressed(egui::Key::Delete), i.key_pressed(egui::Key::Escape))
    });
    if escape {
        if adding {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.nary = None;
            }
        } else {
            cancel(cx);
        }
        return true;
    }
    if drafting && enter {
        finish(cx, d);
        return true;
    }
    if drafting && back_key && !draft(cx).is_empty() {
        back(cx);
        return true;
    }
    false
}

fn leg_points(diamond: Rect, card: Rect) -> Vec<Pos2> {
    let (m, c) = (diamond.center(), card.center());
    if m.x >= card.left() && m.x <= card.right() {
        let from = if c.y < m.y { diamond.center_top() } else { diamond.center_bottom() };
        let to = pos2(m.x, if c.y < m.y { card.bottom() } else { card.top() });
        return vec![from, to];
    }
    let from = if c.x < m.x { diamond.left_center() } else { diamond.right_center() };
    if m.y >= card.top() && m.y <= card.bottom() {
        return vec![from, pos2(if c.x < m.x { card.right() } else { card.left() }, m.y)];
    }
    vec![from, pos2(c.x, m.y), pos2(c.x, if c.y < m.y { card.bottom() } else { card.top() })]
}

pub(crate) fn draw_card(paint: &egui::Painter, d: &Drawing<'_>, c: &CardDrawn<'_>) -> bool {
    if c.card.tone != Tone::Diamond {
        return false;
    }
    let keyword = match &c.card.eyebrow {
        Text::Plain(k) => Some(k.as_str()),
        Text::Said(..) => None,
    };
    draw_diamond(paint, d.p, c.rect, &c.card.title, keyword, d.view.zoom, c.selected, &look_of(d.store, c.node, node::STYLE));
    true
}

pub(crate) fn diamond_shape(paint: &egui::Painter, rect: Rect, fill: ux::Colour, stroke: Stroke) {
    let points = vec![rect.left_center(), rect.center_top(), rect.right_center(), rect.center_bottom()];
    paint.add(egui::Shape::convex_polygon(points, fill, stroke));
}

#[allow(clippy::too_many_arguments, reason = "a diamond is drawn with its name, its stereotypes and its look")]
fn draw_diamond(paint: &egui::Painter, p: &Palette, rect: Rect, title: &CardTitle, keyword: Option<&str>, z: f32, selected: bool, look: &Look) {
    let ink = if selected { p.accent } else { look.stroke.unwrap_or(p.text_secondary) };
    let width = look.width.map_or((1.5 * z).clamp(1.0, 3.0), |w| (w * z).clamp(1.0, 6.0));
    diamond_shape(paint, rect, look.fill.unwrap_or(p.canvas), Stroke::new(width, ink));
    let text_ink = look.text.unwrap_or(p.text_secondary);
    let mut top = rect.top() - 8.0 * z;
    if !title.text().is_empty() {
        let inks = Palette { text: text_ink, text_secondary: text_ink, ..*p };
        let line = title_line(paint, title, types::SMALL.scaled(z), &inks, false, f32::INFINITY);
        let size = line.size();
        top -= size.y;
        line.paint(paint, pos2(rect.center().x - size.x / 2.0, top));
    }
    if let Some(k) = keyword {
        let g = ux::galley(paint, k, types::CAPTION.scaled(z), text_ink, None);
        paint.galley(pos2(rect.center().x - g.size().x / 2.0, top - g.size().y - 1.0 * z), g, text_ink.into());
    }
}

pub fn leg_start(store: &Store, source: Obj, rect: impl FnOnce() -> Rect, tip: Pos2, next: Pos2) -> Option<Pos2> {
    archforge_shell_api::canvas::element_of(store, source, archforge_diagram::node::ELEMENT).filter(|o| is_diamond(store, *o))?;
    onto_diamond(rect(), tip, next)
}

pub(crate) fn is_diamond(store: &Store, o: Obj) -> bool {
    nary::is_nary(store, o) || archforge_uml::links::is_nary(store, o)
}

pub(crate) fn onto_diamond(rect: Rect, tip: Pos2, towards: Pos2) -> Option<Pos2> {
    let dir = tip - towards;
    if dir.length() <= f32::EPSILON || !dir.is_finite() {
        return None;
    }
    let corners = [rect.left_center(), rect.center_top(), rect.right_center(), rect.center_bottom()];
    let mut best: Option<f32> = None;
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let e = b - a;
        let den = dir.x * e.y - dir.y * e.x;
        if den.abs() <= f32::EPSILON {
            continue;
        }
        let w = a - tip;
        let t = (w.x * e.y - w.y * e.x) / den;
        let s = (w.x * dir.y - w.y * dir.x) / den;
        if t >= 0.0 && (0.0..=1.0).contains(&s) {
            best = Some(best.map_or(t, |b| b.min(t)));
        }
    }
    best.map(|t| tip + dir * t)
}

fn draw_draft(cx: &Ctx, paint: &egui::Painter, p: &Palette, view: View, d: Obj, pointer: Option<Pos2>) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let ends = draft(cx);
    let nodes: Vec<Uuid> = ends.iter().map(|e| e.node).collect();
    let classes: Vec<Obj> = ends.iter().filter_map(|e| store.by_uuid(e.class)).collect();
    let texts: Vec<[String; 2]> = roles(store, &classes).into_iter().map(|role| [role, nary::NEW_MULTIPLICITY.to_string()]).collect();
    let takes = |node: Uuid| crate::uml_relate::end_of_node(Relate::NAry, store, node).is_some();
    Preview { nodes: &nodes, texts: &texts, diamond_from: 2, takes: &takes }.draw(cx, paint, p, view, d, pointer);
}

pub(crate) fn cards(store: &Store, notations: &archforge_diagram::ProjectView, nodes: &[Uuid]) -> Vec<archforge_diagram::Rect> {
    nodes.iter().filter_map(|n| store.by_uuid(*n)).map(|n| archforge_diagram::grid::drawn_bounds(store, notations, n)).collect()
}

pub(crate) struct Preview<'a> {
    pub nodes: &'a [Uuid],
    pub texts: &'a [[String; 2]],
    pub diamond_from: usize,
    pub takes: &'a dyn Fn(Uuid) -> bool,
}

impl Preview<'_> {
    pub fn draw(&self, cx: &Ctx, paint: &egui::Painter, p: &Palette, view: View, d: Obj, pointer: Option<Pos2>) {
        let Some(session) = cx.session.as_ref() else { return };
        let (store, notations) = (session.doc(), session.view());
        let z = view.zoom;
        let stroke = Stroke::new((1.5 * z).clamp(1.0, 3.0), p.accent);
        let dashed = |paint: &egui::Painter, a: Pos2, b: Pos2| {
            paint.extend(egui::Shape::dashed_line(&[a, b], Stroke::new((1.2 * z).clamp(1.0, 2.5), p.accent), 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
        };
        let grid = archforge_shell_api::canvas::current_grid(cx.canvas, session, d);
        let drawn = |n: Obj| grid.rect(n).unwrap_or_else(|| archforge_diagram::grid::drawn_bounds(store, notations, n));
        let target = pointer.and_then(|at| {
            let (x, y) = view.to_canvas(at);
            match archforge_shell_api::editing::hit(store, notations, &grid, x, y) {
                Some(archforge_diagram::Hit::Node(n)) if (self.takes)(uuid(store, n)?) => Some(view.rect(&drawn(n))),
                _ => None,
            }
        });
        if let Some(t) = target {
            paint.rect_stroke(t.expand(3.0), 6.0, Stroke::new(2.0, p.accent), StrokeKind::Outside);
        }
        let units: Vec<archforge_diagram::Rect> = self.nodes.iter().filter_map(|n| store.by_uuid(*n)).map(drawn).collect();
        let rects: Vec<Rect> = units.iter().map(|r| view.rect(r)).collect();
        if rects.len() < self.diamond_from {
            let towards = |from: Pos2| pointer.map(|at| target.map_or(at, |t| exit_point(t, from)));
            match rects.as_slice() {
                [card] => {
                    if let Some(end) = towards(card.center()) {
                        dashed(paint, exit_point(*card, end), end);
                    }
                }
                [first, second] => {
                    let line: Vec<Pos2> = match (self.nodes, units.first()) {
                        ([a, b], Some(unit)) if a == b => {
                            archforge_diagram::grid::self_loop(unit).into_iter().map(|(x, y)| view.to_screen(x, y)).collect()
                        }
                        _ => vec![exit_point(*first, second.center()), exit_point(*second, first.center())],
                    };
                    let middle = along(&line, 0.5);
                    paint.add(egui::Shape::line(line, stroke));
                    if let Some(end) = towards(middle) {
                        dashed(paint, middle, end);
                    }
                }
                _ => {}
            }
            return;
        }
        let Some(place) = diamond_place(&units) else { return };
        let diamond = view.rect(&place);
        for (i, card) in rects.iter().enumerate() {
            let points = leg_points(diamond, *card);
            paint.add(egui::Shape::line(points.clone(), stroke));
            let Some([role, many]) = self.texts.get(i) else { continue };
            let (Some(end), Some(before)) = (points.last().copied(), points.get(points.len().saturating_sub(2)).copied()) else { continue };
            let role_g = ux::galley(paint, role, types::SMALL.scaled(z), p.text_secondary, None);
            let many_g = ux::galley(paint, many, types::SMALL.scaled(z), p.text_secondary, None);
            let (role_size, many_size) = (role_g.size(), many_g.size());
            let gap = 6.0 * z;
            let (role_at, many_at) = if (before.y - end.y).abs() > (before.x - end.x).abs() {
                let y = if before.y > end.y { end.y + gap } else { end.y - gap - role_size.y };
                (pos2(end.x + 2.0 * gap, y), pos2(end.x - 2.0 * gap - many_size.x, y))
            } else {
                let x = |w: f32| if before.x > end.x { end.x + 2.0 * gap } else { end.x - 2.0 * gap - w };
                (pos2(x(role_size.x), end.y - gap - role_size.y), pos2(x(many_size.x), end.y + gap))
            };
            paint.galley(role_at, role_g, p.text_secondary.into());
            paint.galley(many_at, many_g, p.text_secondary.into());
        }
        diamond_shape(paint, diamond, p.canvas, stroke);
        if let Some(at) = pointer.filter(|at| !diamond.contains(*at)) {
            let end = target.map_or(at, |t| exit_point(t, diamond.center()));
            let from = onto_diamond(diamond, exit_point(diamond, end), end).unwrap_or(diamond.center());
            dashed(paint, from, end);
        }
    }
}

#[allow(clippy::too_many_arguments, reason = "the overlay sits over the canvas, in its view, for its diagram")]
pub(crate) fn overlay(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, view: View, d: Obj) {
    let paint = ui.painter().with_clip_rect(r);
    if armed(&cx.cx_ref()) {
        let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|at| r.contains(*at));
        draw_draft(cx, &paint, p, view, d, pointer);
    }
    if cx.canvas.gesture.is_none() && !cx.canvas.connecting() {
        leg_handles(cx, ui, p, r, view, d);
    }
    if let Some((at, a)) = uml(cx.notation_states).and_then(|uml| uml.nary_menu) {
        menu(cx, ui, p, r, at, a, d);
    }
}

fn selected(cx: &Ctx) -> Option<Obj> {
    let s = cx.session.as_ref()?;
    match s.view().selection.as_slice() {
        [o] => shown_by(s.doc(), *o),
        _ => None,
    }
}

fn leg_handles(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, view: View, d: Obj) {
    let Some(a) = selected(cx) else { return };
    let Some(session) = cx.session.as_ref() else { return };
    let store = session.doc();
    let on_d: Vec<(usize, Obj, Vec<Obj>)> = legs(store, a)
        .into_iter()
        .map(|(i, end)| {
            (i, end, archforge_diagram::views_of(store, end).1.into_iter().filter(|e| archforge_diagram::diagram_of(store, *e) == Some(d)).collect())
        })
        .collect();
    if on_d.iter().all(|(_, _, here)| here.is_empty()) {
        return;
    }
    let grid = archforge_shell_api::canvas::current_grid(cx.canvas, session, d);
    let hint = crate::uml_ui::moves_end(store, a);
    let mut handles: Vec<(usize, Uuid, Pos2, Pos2)> = Vec::new();
    for (i, end, here) in on_d {
        let Some(end_id) = uuid(store, end) else { continue };
        let mark = archforge_uml::figures::line(store, end).map(|l| l.ends[1].mark).unwrap_or(archforge_diagram::figure::EndMark::None);
        for leg in here {
            let Some(route) = grid.line(leg) else { continue };
            let screen: Vec<Pos2> = route.iter().map(|(x, y)| view.to_screen(*x, *y)).collect();
            let (Some(first), Some(last)) = (screen.first().copied(), screen.last().copied()) else { continue };
            let at =
                archforge_shell_api::canvas::end_handles_at(&screen, [archforge_diagram::figure::EndMark::None, mark], view.zoom)[1].unwrap_or(last);
            handles.push((i, end_id, at, first));
        }
    }
    let paint = ui.painter().with_clip_rect(r);
    let mut seen: Vec<usize> = Vec::new();
    for (i, end, at, fixed) in handles {
        let k = seen.iter().filter(|x| **x == i).count();
        seen.push(i);
        if !r.contains(at) {
            continue;
        }
        let radius = archforge_shell_api::canvas::END_HANDLE;
        paint.circle_filled(at, radius, p.surface);
        paint.circle_stroke(at, radius, Stroke::new(1.5, p.accent));
        let id = leg_handle_id(i, k);
        let handle = Rect::from_center_size(at, Vec2::splat(12.0));
        widgets::record_visible(ui, cx.registry, &id, "button", handle);
        let resp = ui
            .interact(handle.expand(2.0), widgets::egui_id(&id), egui::Sense::click_and_drag())
            .on_hover_cursor(egui::CursorIcon::Crosshair)
            .on_hover_text(hint.as_str());
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(at) = cx.session.as_ref().map(|s| s.token())
        {
            cx.canvas.start_line(archforge_shell_api::editing::Gesture::Reconnect { element: end, source: false, fixed, at });
        }
    }
}

pub(crate) fn hint_bar(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
    let (main, keys) = if armed(&cx.cx_ref()) {
        let n = u64::try_from(draft(cx).len()).unwrap_or(u64::MAX);
        (
            trn("N-ary association · {n} end — click a class for the next end", "N-ary association · {n} ends — click a class for the next end", n),
            tr("Enter finishes at 3+ · Backspace drops the last · Esc cancels"),
        )
    } else if adding_end(&cx.cx_ref()).is_some() {
        (tr("Click a class for the new end"), tr("Esc cancels"))
    } else {
        return;
    };
    draw_hint(cx, ui, p, r, below, &main, &keys);
}

pub(crate) fn draw_hint(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32, main: &str, keys: &str) {
    let paint = ui.painter().with_clip_rect(r);
    let room = (r.width() - 32.0 - 24.0).max(0.0);
    let [main_g, keys_g] =
        [(main, p.surface), (keys, p.text_muted)].map(|(text, ink)| ux::galley_rows(&paint, text, types::SMALL, ink, Some(room), 3));
    let (first, then) = (main_g.size(), keys_g.size());
    let beside = first.x + 10.0 + then.x <= room;
    let (size, after) = if beside {
        (vec2(first.x + 10.0 + then.x, first.y), vec2(first.x + 10.0, 0.0))
    } else {
        (vec2(first.x.max(then.x), first.y + then.y), vec2(0.0, first.y))
    };
    let bar =
        Rect::from_min_size(pos2(r.center().x - size.x / 2.0 - 12.0, r.top() + 12.0 + below), vec2(size.x + 24.0, size.y + 33.0 - types::SMALL.line));
    ux::shadow(&paint, bar, 8.0, p.shadow);
    paint.rect_filled(bar, 8.0, p.text);
    let at = bar.center() - size / 2.0;
    paint.galley(at, main_g, p.surface.into());
    paint.galley(at + after, keys_g, p.text_muted.into());
    widgets::record_visible(ui, cx.registry, "workspace.canvas.gestureHint", "status", bar);
}

pub(crate) fn add_end(cx: &mut Ctx, node: Uuid) {
    cx.canvas.notice = None;
    let Some(a) = adding_end(&cx.cx_ref()) else { return };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.nary = None;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(c) = crate::uml_relate::end_of_node(Relate::NAry, store, node) else {
        cx.canvas.notice = Some(tr("An n-ary association joins classes and interfaces"));
        return;
    };
    if let Some(why) = crate::uml_relate::association_refusal(Relate::Association, store, c) {
        cx.canvas.notice = Some(why);
        return;
    }
    let Some(class) = uuid(store, c) else { return };
    match run_cx(cx, "uml.association.add-end", json!({ "association": a.to_string(), "class": class.to_string() })) {
        Ok(_) => {
            let _ = run_cx(cx, "view.select", json!({ "ids": [a.to_string()] }));
        }
        Err(e) => cx.canvas.notice = Some(e),
    }
}

pub(crate) fn arm_add_end(cx: &mut Ctx, a: Uuid) {
    let Some(diagram) = cx.canvas.active else {
        cx.panels.notice = Some(tr("Open a UML structure diagram to pick the new end's class"));
        return;
    };
    cx.canvas.tool = Tool::Select;
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.nary = Some(Nary::AddEnd { diagram, association: a });
    }
    cx.canvas.focused = true;
}

pub(crate) fn reconnect_end(cx: &mut Ctx, end: Uuid, to_node: Uuid, at: archforge_engine::Revision) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(e) = store.by_uuid(end) else { return };
    let Some(a) = nary::association_of_end(store, e) else { return };
    let Some(i) = nary::ends(store, a).iter().position(|x| *x == e) else { return };
    let Some(c) = crate::uml_relate::end_of_node(Relate::NAry, store, to_node) else {
        cx.canvas.notice = Some(tr("An n-ary association joins classes and interfaces"));
        return;
    };
    if nary::end_type(store, e) == Some(c) {
        return;
    }
    if let Some(why) = crate::uml_relate::association_refusal(Relate::Association, store, c) {
        cx.canvas.notice = Some(why);
        return;
    }
    let (Some(a_id), Some(class)) = (uuid(store, a), uuid(store, c)) else { return };
    let revision = json!({ "history": at.history, "revision": at.revision });
    let params = json!({ "association": a_id.to_string(), "end": i, "class": class.to_string(), "expected_revision": revision });
    match run_cx(cx, "uml.association.reconnect-end", params) {
        Ok(out) => say_dropped(cx, &out),
        Err(e) => cx.canvas.notice = Some(e),
    }
}

fn say_dropped(cx: &mut Ctx, out: &serde_json::Value) {
    let names: Vec<&str> = out.get("dropped").and_then(|d| d.as_array()).into_iter().flatten().filter_map(|d| d.get("name")?.as_str()).collect();
    if !names.is_empty() {
        cx.canvas.notice =
            Some(fmt(&tr("The moved ends no longer subset or redefine {names}, so those were dropped."), &[("names", &names.join(", "))]));
    }
}

const MENU_WIDTH: f32 = 260.0;
const MENU_ROW: f32 = 30.0;

#[allow(clippy::too_many_arguments, reason = "the menu sits over the canvas for its association and diagram")]
fn menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, at: Pos2, a: Uuid, d: Obj) {
    let paint = ui.painter().with_clip_rect(r);
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let (delete_chord, model_chord) = if mac { ("⌫", "⇧⌫") } else { ("Del", "Shift Del") };
    let association = cx.session.as_ref().is_some_and(|s| s.doc().by_uuid(a).is_some_and(|a| nary::is_nary(s.doc(), a)));
    let mut rows: Vec<(&str, String, String, bool)> = vec![
        ("reconnect-end", tr("Reconnect end"), tr("Drag a leg end"), false),
        ("remove", tr("Remove from this diagram"), delete_chord.to_string(), false),
        ("delete", tr("Delete from the model…"), model_chord.to_string(), true),
    ];
    if association {
        rows.insert(0, ("add-end", tr("Add end"), tr("Draws a new leg"), false));
    }
    let height = 8.0 + rows.len() as f32 * MENU_ROW + 1.0;
    let x = at.x.min(r.right() - MENU_WIDTH - 8.0).max(r.left() + 8.0);
    let y = at.y.min(r.bottom() - height - 8.0).max(r.top() + 8.0);
    let m = Rect::from_min_size(pos2(x, y), vec2(MENU_WIDTH, height));
    ux::shadow(&paint, m, 8.0, p.shadow);
    paint.rect_filled(m, 8.0, p.surface);
    paint.rect_stroke(m, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut picked = None;
    let mut ry = m.top() + 4.0;
    for (i, (key, label, detail, danger)) in rows.iter().enumerate() {
        if i > 0 && *key == "remove" {
            paint.rect_filled(Rect::from_min_size(pos2(m.left() + 8.0, ry), vec2(MENU_WIDTH - 16.0, 1.0)), 0.0, p.border);
            ry += 1.0;
        }
        let row = Rect::from_min_size(pos2(m.left() + 4.0, ry), vec2(MENU_WIDTH - 8.0, MENU_ROW));
        let name = format!("{label}, {detail}");
        let resp = control_cx(cx, ui, &format!("workspace.canvas.menu.{key}"), "menu-item", row, true).accessible_name(name);
        if resp.hovered() {
            paint.rect_filled(row, 5.0, p.page);
        }
        let g = ux::galley(&paint, detail, types::CAPTION, p.text_muted, Some(MENU_WIDTH / 2.0));
        let ink = if *danger { p.danger } else { p.text };
        ux::text(&paint, row.min + vec2(10.0, 7.5), label, types::SMALL, ink, Some((row.width() - 24.0 - g.size().x).max(0.0)));
        paint.galley(pos2(row.right() - 10.0 - g.size().x, row.top() + 8.0), g, p.text_muted.into());
        if resp.clicked() {
            picked = Some(*key);
        }
        ry += MENU_ROW;
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos)));
    if (outside || ui.input(|i| i.key_pressed(egui::Key::Escape)))
        && let Some(uml) = uml_mut(cx.notation_states)
    {
        uml.nary_menu = None;
    }
    let Some(key) = picked else { return };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.nary_menu = None;
    }
    let diamond = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        uuid(store, nary::node_in(store, d, store.by_uuid(a)?)?)
    });
    let _ = run_cx(cx, "view.select", json!({ "ids": [a.to_string()] }));
    match key {
        "add-end" => arm_add_end(cx, a),
        "remove" => {
            if let Some(n) = diamond {
                archforge_shell_api::editing::unplace_cx(cx, vec![n]);
            }
        }
        "delete" => {
            if let Some(n) = diamond {
                archforge_shell_api::editing::ask_delete_cx(cx, n, a);
            }
        }
        _ => {}
    }
}

pub(crate) fn draft_body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32) -> bool {
    let ends = draft(cx);
    if !armed(&cx.cx_ref()) || ends.is_empty() {
        return false;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return false };
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    ux::text(&paint, pos2(left, r.top() + y), &tr("New n-ary association"), types::CARD_TITLE, p.text, Some(width));
    ux::text(
        &paint,
        pos2(left, r.top() + y + 26.0),
        &tr("Drawing · not in the model until you finish"),
        types::CAPTION,
        p.text_secondary,
        Some(width),
    );
    let mut at = r.top() + y + 51.0;
    let classes: Vec<Obj> = ends.iter().filter_map(|e| store.by_uuid(e.class)).collect();
    let names = roles(store, &classes);
    let rows: Vec<String> =
        classes.iter().zip(&names).map(|(c, role)| format!("{role} : {} [{}]", name_of(store, *c), nary::NEW_MULTIPLICITY)).collect();
    let title = fmt(&tr("Ends so far · {n}"), &[("n", &rows.len().to_string())]);
    at = section_cx(cx, ui, p, r, at, &title, None).unwrap_or(at + 50.0) - 6.0;
    for (i, text) in rows.iter().enumerate() {
        let row = Rect::from_min_size(pos2(left, at), vec2(width, ROW));
        ux::text_mid(&paint, row.left() + 10.0, row.center().y, text, types::UI, p.text, Some((width - 20.0).max(0.0)));
        widgets::record_visible(ui, cx.registry, &format!("workspace.properties.nary.draft.{i}"), "text", row);
        at += ROW;
    }
    let next = if rows.len() >= nary::MIN_ENDS {
        tr("Next: click a class on the canvas, or press Enter to finish")
    } else {
        tr("Next: click a class on the canvas")
    };
    let g = ux::galley_rows(&paint, &next, types::UI, p.text_muted, Some((width - 10.0).max(0.0)), 2);
    let h = g.size().y;
    paint.galley(pos2(left + 10.0, at + 9.0), g, p.text_muted.into());
    at += h + 26.0;
    paint.rect_filled(Rect::from_min_size(pos2(r.left(), at), vec2(r.width(), 1.0)), 0.0, p.border);
    at += 24.0;
    for said in [
        tr(FINISHES),
        tr("Esc, switching tools or clicking empty canvas cancels and leaves nothing in the model. Backspace takes the last end off."),
        tr("New ends are named after their class and start at *; change them after finishing."),
    ] {
        let g = ux::galley_rows(&paint, &said, types::CAPTION, p.text_secondary, Some(width), 6);
        let h = g.size().y;
        paint.galley(pos2(left, at), g, p.text_secondary.into());
        at += h + 10.0;
    }
    true
}

pub fn end_types(store: &Store) -> Vec<(Uuid, String)> {
    let mut out: Vec<(Uuid, String)> = store
        .alive()
        .filter(|o| store.class_of(*o).is_ok_and(archforge_uml::is_classifier))
        .filter(|o| !archforge_uml::members::is_built_in(store, *o))
        .filter(|o| archforge_uml::relations::association_end_problem(store, *o).is_none())
        .filter_map(|o| Some((uuid(store, o)?, name_of(store, o))))
        .collect();
    out.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
    out
}

fn row_text(store: &Store, e: Obj) -> String {
    let role = name_of(store, e);
    let class = nary::end_type(store, e).map(|t| name_of(store, t)).unwrap_or_default();
    let m = archforge_uml::figures::multiplicity(store, e);
    let mut text = if role.is_empty() { class } else { format!("{role} : {class}") };
    if !m.is_empty() {
        text.push_str(&format!(" [{m}]"));
    }
    text
}

pub fn open(cx: &mut Ctx, id: Uuid, i: usize) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(e) = store.by_uuid(id).and_then(|a| nary::ends(store, a).get(i).copied()) else { return };
    let (_, _, ordered, unique) = archforge_uml::modifiers::flags(store, e);
    let navigable = store.by_uuid(id).is_some_and(|a| archforge_uml::figures::navigable(store, a, e));
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.nary_end = Some(EndEdit {
            association: id,
            end: i,
            role: name_of(store, e),
            ty: nary::end_type(store, e).and_then(|t| uuid(store, t)),
            multiplicity: archforge_uml::figures::multiplicity(store, e),
            navigable,
            ordered,
            unique,
            refused: None,
            opened: true,
        });
        uml.nary_remove = None;
    }
    cx.panels.menu = None;
}

#[allow(clippy::too_many_arguments, reason = "the body is drawn into the panel for its subject")]
pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, subject: &Subject, a: Obj, id: Uuid) {
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    let half = ((width - 8.0) / 2.0).max(0.0);
    archforge_shell_api::panels::name_field_cx(cx, ui, p, pos2(left, y), half, subject, "uml.relationship.rename", "relationship");
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let parts = archforge_uml::commands::package_of(store, a).map(|pkg| crate::uml_panel::package_parts(store, pkg)).unwrap_or_default();
    let path = parts.join(archforge_shell_api::panels::PATH_SEP);
    let at = pos2(left + half + 8.0, y);
    let paint = ui.painter().clone();
    let label = tr("Package");
    ux::text(&paint, at, &label, types::CAPTION, p.text_secondary, Some(half));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(half, FIELD));
    paint.rect_filled(field, 6.0, p.field);
    ux::text_mid_front(
        &paint,
        field.left() + 8.0,
        field.center().y,
        &parts,
        archforge_shell_api::panels::PATH_SEP,
        types::SMALL,
        p.text_secondary,
        (half - 16.0).max(0.0),
    );
    widgets::record_visible(ui, cx.registry, "workspace.properties.association.package", "field", field);
    let resp = ui.interact(field, widgets::egui_id("workspace.properties.association.package"), egui::Sense::hover());
    let resp = resp.accessible_name(format!("{label}: {path}"));
    if !path.is_empty() {
        let _ = resp.on_hover_text(&path);
    }
    y += 17.0 + FIELD + 16.0;
    y = crate::uml_stereotypes::section_for(cx, ui, p, r, y, a);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let ends = nary::ends(store, a);
    let undrawn = ends.iter().filter_map(|e| nary::end_type(store, *e)).any(|end| !store.class_of(end).is_ok_and(archforge_uml::is_classifier));
    let rows: Vec<String> = ends.iter().map(|e| row_text(store, *e)).collect();
    let title = fmt(&tr("Ends · {n}"), &[("n", &rows.len().to_string())]);
    let Some(next) = section_cx(cx, ui, p, r, y, &title, Some(("workspace.properties.association.ends.add", "Add end"))) else {
        arm_add_end(cx, id);
        return;
    };
    y = next - 6.0;
    let asking = uml(cx.notation_states).and_then(|uml| uml.nary_remove).filter(|q| q.association == id);
    for (i, text) in rows.iter().enumerate() {
        if uml(cx.notation_states).and_then(|uml| uml.nary_end.as_ref()).is_some_and(|e| e.association == id && e.end == i) {
            y = editor(cx, ui, p, r, y);
            continue;
        }
        let row = Rect::from_min_size(pos2(left, y), vec2(width, ROW));
        let key = format!("workspace.properties.end.{i}");
        let resp = control_cx(cx, ui, &key, "row", row, true).accessible_name(text.as_str()).on_hover_text(text.as_str());
        let paint = ui.painter().clone();
        if asking.is_some_and(|q| q.end == i) {
            paint.rect_filled(row, 6.0, p.accent_tint);
        } else if resp.contains_pointer() {
            paint.rect_filled(row, 6.0, p.page);
        }
        ux::text_mid(&paint, row.left() + 10.0, row.center().y, text, types::UI, p.text, Some((width - 50.0).max(0.0)));
        if archforge_shell_api::panels::edit_button_cx(cx, ui, p, row, &key, resp.contains_pointer()) || resp.double_clicked() {
            open(cx, id, i);
        }
        y += ROW;
    }
    if let Some(q) = asking {
        y = ask_remove(cx, ui, p, r, y + 8.0, a, q);
    }
    if undrawn {
        return;
    }
    let paint = ui.painter().clone();
    paint.rect_filled(Rect::from_min_size(pos2(r.left(), y + 10.0), vec2(r.width(), 1.0)), 0.0, p.border);
    let said = tr(SELECTING);
    let g = ux::galley_rows(&paint, &said, types::CAPTION, p.text_secondary, Some(width), 6);
    let h = g.size().y;
    let note = Rect::from_min_size(pos2(left, y + 26.0), vec2(width, h));
    paint.galley(note.min, g, p.text_secondary.into());
    widgets::record_visible(ui, cx.registry, "workspace.properties.association.note", "text", note);
}

pub(crate) fn refusal_box(paint: &egui::Painter, p: &Palette, at: Pos2, width: f32, why: &str) -> f32 {
    let g = ux::galley_rows(paint, why, types::SMALL, p.text, Some((width - 40.0).max(0.0)), 6);
    let r = Rect::from_min_size(at, vec2(width.max(0.0), g.size().y + 20.0));
    paint.rect_filled(r, 6.0, p.danger_tint);
    ux::icon_in(paint, Rect::from_min_size(r.min + vec2(10.0, 11.0), Vec2::splat(14.0)), &icons::ISSUE, p.danger);
    paint.galley(r.min + vec2(32.0, 10.0), g, p.text.into());
    r.height()
}

const MAX_MULTIPLICITY: usize = 24;

fn editor(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> f32 {
    let own = cx.registry.drawn();
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let Some(mut edit) = uml(cx.notation_states).and_then(|uml| uml.nary_end.clone()) else { return y };
    let background = paint.add(egui::Shape::Noop);
    let left = r.left() + PAD;
    let inner = (width - 24.0).max(0.0);
    let half = ((inner - 8.0) / 2.0).max(0.0);
    let at = |x: f32, dy: f32| pos2(left + 12.0 + x, y + dy);
    let row = 17.0 + FIELD + 10.0;
    let take = std::mem::take(&mut edit.opened);
    let key = format!("workspace.properties.end.{}", edit.end);
    let refused_at = edit.refused.as_ref().and_then(|(at, _)| *at);
    let mut cy = 12.0;
    let mut enter = false;
    let typed = edit.role.clone();
    let role_id = format!("{key}.role");
    enter |= text_field_cx(cx, ui, p, at(0.0, cy), half, &role_id, &tr("Role"), &mut edit.role, archforge_uml::commands::MAX_NAME, take, false);
    if refused_at == Some("role") {
        if edit.role != typed {
            edit.refused = None;
        } else {
            let field = Rect::from_min_size(at(0.0, cy + 17.0), vec2(half, FIELD));
            paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.danger), StrokeKind::Inside);
        }
    }
    let types_of = cx.session.as_ref().map(|s| end_types(s.doc())).unwrap_or_default();
    let type_id = format!("{key}.type");
    let shown = cx.session.as_ref().map(|s| s.doc()).and_then(|store| Some(name_of(store, store.by_uuid(edit.ty?)?))).unwrap_or_default();
    let type_field = select_field_cx(cx, ui, p, at(half + 8.0, cy), half, &type_id, &tr("Type"), &shown, menus::NARY_END_TYPE);
    cy += row;
    if let Some((Some("role"), why)) = edit.refused.clone() {
        cy += refusal_box(&paint, p, at(0.0, cy - 4.0), inner, &why) + 8.0;
    }
    let m_id = format!("{key}.multiplicity");
    let typed_m = edit.multiplicity.clone();
    let m_label = tr("Multiplicity");
    let combo = archforge_shell_api::panels::Combo {
        id: &m_id,
        label: &m_label,
        name: &m_label,
        placeholder: "—",
        options: &crate::uml_relate::MULTIPLICITIES,
        current: crate::uml_relate::MULTIPLICITIES.iter().position(|m| *m == edit.multiplicity),
        pick: &tr("Pick a multiplicity"),
        pick_name: &tr("Pick a multiplicity"),
        hint: &tr("Or type a number or range"),
        clear: &tr("Clear"),
        refused: edit.refused.as_ref().filter(|(at, _)| *at == Some("multiplicity")).map(|(_, why)| why.as_str()),
        menu: menus::NARY_END_MULTIPLICITY,
        limit: MAX_MULTIPLICITY,
    };
    match archforge_shell_api::panels::editable_select_cx(cx, ui, p, at(0.0, cy), half, &mut edit.multiplicity, &combo) {
        archforge_shell_api::panels::ComboOut::Pick(k) => {
            edit.multiplicity = crate::uml_relate::MULTIPLICITIES.get(k).map(|m| (*m).to_string()).unwrap_or_default();
        }
        archforge_shell_api::panels::ComboOut::Commit => enter |= ui.input(|i| i.key_pressed(egui::Key::Enter)),
        archforge_shell_api::panels::ComboOut::Cancel | archforge_shell_api::panels::ComboOut::Idle => {}
    }
    if refused_at == Some("multiplicity") && edit.multiplicity != typed_m {
        edit.refused = None;
    }
    check_cx(cx, ui, p, at(half + 8.0, cy + 23.0), &format!("{key}.navigable"), &tr("Navigable"), &mut edit.navigable);
    cy += row;
    if let Some((Some("multiplicity"), why)) = edit.refused.clone() {
        cy += refusal_box(&paint, p, at(0.0, cy - 4.0), inner, &why) + 8.0;
    }
    check_cx(cx, ui, p, at(0.0, cy), &format!("{key}.ordered"), &tr("Ordered"), &mut edit.ordered);
    check_cx(cx, ui, p, at(half + 8.0, cy), &format!("{key}.unique"), &tr("Unique"), &mut edit.unique);
    cy += 28.0;
    let note =
        tr("Ends of an n-ary association are not aggregations, so Aggregation is not offered. Repeat a type for two ends when the roles differ.");
    let g = ux::galley_rows(&paint, &note, types::CAPTION, p.text_secondary, Some(inner), 5);
    let h = g.size().y;
    paint.galley(at(0.0, cy), g, p.text_secondary.into());
    cy += h + 12.0;
    let remove = icon_button_cx(cx, ui, p, at(0.0, cy), &format!("{key}.remove"), &icons::TRASH, p.danger, None, "Remove");
    let cancel =
        icon_button_cx(cx, ui, p, at(inner - 2.0 * FIELD - 8.0, cy), &format!("{key}.cancel"), &icons::CLOSE, p.text_secondary, None, "Cancel");
    let apply = icon_button_cx(cx, ui, p, at(inner - FIELD, cy), &format!("{key}.apply"), &icons::TICK, p.on_accent, Some(p.accent_fill), "Apply");
    cy += FIELD + 12.0;
    if let Some((None, why)) = &edit.refused {
        let g = ux::galley_rows(&paint, why, types::CAPTION, p.amber, Some(inner), 4);
        let h = g.size().y;
        paint.galley(at(0.0, cy - 4.0), g, p.amber.into());
        cy += h + 8.0;
    }
    let card = Rect::from_min_size(pos2(left, y), vec2(width, cy));
    paint.set(background, egui::Shape::rect_filled(card, 8.0, p.surface));
    paint.rect_stroke(card, 8.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    archforge_shell_api::panels::reveal_cx(cx, ui, crate::uml_state::NARY_END, card);
    if cx.panels.menu == Some(menus::NARY_END_TYPE) {
        let names: Vec<String> = types_of.iter().map(|(_, n)| n.clone()).collect();
        if let Some(k) = archforge_shell_api::panels::menu_cx(cx, ui, p, type_field, &type_id, &names)
            && let Some((t, _)) = types_of.get(k)
        {
            edit.ty = Some(*t);
            cx.panels.menu = None;
        }
    }
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.nary_end = Some(edit.clone());
    }
    if cancel || archforge_shell_api::panels::escape_gives_up(cx, ui, own) {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.nary_end = None;
        }
    } else if remove {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.nary_end = None;
        }
        remove_end(cx, edit.association, edit.end);
    } else if apply || enter {
        commit(cx, &edit);
    }
    card.bottom() + 8.0
}

fn refusal(store: &Store, edit: &EndEdit) -> Option<(Option<&'static str>, String)> {
    let a = store.by_uuid(edit.association)?;
    let ends = nary::ends(store, a);
    let role = edit.role.trim();
    if !role.is_empty()
        && let Some(other) = ends.iter().enumerate().find(|(k, e)| *k != edit.end && name_of(store, **e).to_lowercase() == role.to_lowercase())
    {
        return Some((Some("role"), fmt(&tr("Another end has the role {role} already. Pick another role."), &[("role", &name_of(store, *other.1))])));
    }
    if let Err(e) = archforge_uml::members::parse_multiplicity(edit.multiplicity.trim()) {
        return Some((Some("multiplicity"), crate::uml_relate::multiplicity_problem(&e)));
    }
    None
}

fn commit(cx: &mut Ctx, edit: &EndEdit) {
    if let Some(why) = cx.session.as_ref().and_then(|s| refusal(s.doc(), edit)) {
        if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.nary_end.as_mut()) {
            e.refused = Some(why);
        }
        return;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let moved = store
        .by_uuid(edit.association)
        .and_then(|a| nary::ends(store, a).get(edit.end).copied())
        .and_then(|e| nary::end_type(store, e))
        .and_then(|t| uuid(store, t))
        != edit.ty;
    let (a, i) = (edit.association.to_string(), edit.end);
    let class = edit.ty.map(|t| t.to_string());
    let set = json!({
        "association": a,
        "end": i,
        "role": edit.role.trim(),
        "multiplicity": edit.multiplicity.trim(),
        "navigable": edit.navigable,
        "ordered": edit.ordered,
        "unique": edit.unique,
    });
    let Some(session) = cx.session.as_mut() else { return };
    let out = session.batch(&tr("Set association end"), |b| {
        if moved && let Some(class) = &class {
            b.execute("uml.association.reconnect-end", &json!({ "association": a, "end": i, "class": class }))?;
        }
        b.execute("uml.association.set-end", &set)?;
        Ok(())
    });
    match out {
        Ok(o) => {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.nary_end = None;
            }
            cx.panels.notice = None;
            if let Some(first) = o.value.get(0).filter(|_| moved) {
                say_dropped(cx, first);
            }
        }
        Err(e) => {
            if let Some(ed) = uml_mut(cx.notation_states).and_then(|uml| uml.nary_end.as_mut()) {
                ed.refused = Some((None, archforge_shell_api::panels::refusal(cx.notation_uis, &e)));
            }
        }
    }
}

pub(crate) fn remove_end(cx: &mut Ctx, id: Uuid, i: usize) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(a) = store.by_uuid(id) else { return };
    let ends = nary::ends(store, a);
    let Some(end) = ends.get(i).copied() else { return };
    if ends.len() <= nary::MIN_ENDS {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.nary_remove = Some(RemoveAsk { association: id, end: i, opened: true });
        }
        return;
    }
    let called = {
        let role = name_of(store, end);
        if role.is_empty() { nary::end_type(store, end).map(|t| name_of(store, t)).unwrap_or_default() } else { role }
    };
    match run_cx(cx, "uml.association.remove-end", json!({ "association": id.to_string(), "end": i })) {
        Ok(_) => {
            let text = fmt(&tr("End {role} removed"), &[("role", &called)]);
            let undo_label = cx.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
            cx.canvas.toast = Some(archforge_shell_api::canvas::Toast {
                text,
                until: cx.frames.saturating_add(archforge_shell_api::canvas::TOAST_FRAMES),
                undo_label,
            });
        }
        Err(e) => cx.panels.notice = Some(e),
    }
}

#[allow(clippy::too_many_arguments, reason = "the question is drawn into the panel for its association")]
fn ask_remove(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, a: Obj, q: RemoveAsk) -> f32 {
    let own = cx.registry.drawn();
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let ends = nary::ends(store, a);
    let Some(end) = ends.get(q.end).copied() else {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.nary_remove = None;
        }
        return y;
    };
    let class_of = |e: Obj| nary::end_type(store, e).map(|t| name_of(store, t)).unwrap_or_default();
    let left_over: Vec<String> = ends.iter().filter(|e| **e != end).map(|e| class_of(*e)).collect();
    let (first, second) = (left_over.first().cloned().unwrap_or_default(), left_over.get(1).cloned().unwrap_or_default());
    let role = {
        let role = name_of(store, end);
        if role.is_empty() { class_of(end) } else { role }
    };
    let name = name_of(store, a);
    let a_id = uuid(store, a).map(|u| u.to_string()).unwrap_or_default();
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    let inner = (width - 28.0).max(0.0);
    let background = paint.add(egui::Shape::Noop);
    let mut cy = y + 14.0;
    ux::icon_in(&paint, Rect::from_min_size(pos2(left + 14.0, cy + 1.0), Vec2::splat(15.0)), &icons::WARNING, p.amber);
    ux::text(&paint, pos2(left + 37.0, cy), &tr("Two ends would remain"), types::UI_STRONG, p.text, Some((inner - 23.0).max(0.0)));
    cy += 26.0;
    let why = fmt(
        &tr("An n-ary association needs three ends or more. Without {role}, only {first} and {second} remain."),
        &[("role", &role), ("first", &first), ("second", &second)],
    );
    let g = ux::galley_rows(&paint, &why, types::SMALL, p.text_secondary, Some(inner), 6);
    let h = g.size().y;
    paint.galley(pos2(left + 14.0, cy), g, p.text_secondary.into());
    cy += h + 12.0;
    let keep_label = tr("Keep 3 ends");
    let binary_label = tr("Make it binary");
    let keep_g = ux::galley(&paint, &keep_label, types::SMALL, p.text, None);
    let binary_g = ux::galley(&paint, &binary_label, types::SMALL, p.on_accent, None);
    let keep = Rect::from_min_size(pos2(left + 14.0, cy), vec2(keep_g.size().x + 24.0, FIELD));
    let binary = Rect::from_min_size(pos2(keep.right() + 8.0, cy), vec2(binary_g.size().x + 24.0, FIELD));
    paint.rect_filled(keep, 6.0, p.surface);
    paint.rect_stroke(keep, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    paint.galley(keep.center() - keep_g.size() / 2.0, keep_g, p.text.into());
    paint.rect_filled(binary, 6.0, p.accent_fill);
    paint.galley(binary.center() - binary_g.size() / 2.0, binary_g, p.on_accent.into());
    let keep_id = "workspace.properties.association.ends.removeConfirm.keep";
    let binary_id = "workspace.properties.association.ends.removeConfirm.binary";
    let keep_resp = control_cx(cx, ui, keep_id, "button", keep, true).accessible_name(keep_label.as_str());
    let binary_resp = control_cx(cx, ui, binary_id, "button", binary, true).accessible_name(binary_label.as_str());
    if q.opened {
        keep_resp.request_focus();
        if let Some(ask) = uml_mut(cx.notation_states).and_then(|uml| uml.nary_remove.as_mut()) {
            ask.opened = false;
        }
    }
    for (resp, b) in [(&keep_resp, keep), (&binary_resp, binary)] {
        if resp.has_focus() {
            paint.rect_stroke(b.expand(2.0), 8.0, Stroke::new(2.0, p.focus), StrokeKind::Outside);
        }
    }
    cy += FIELD + 14.0;
    let card = Rect::from_min_max(pos2(left, y), pos2(left + width, cy));
    paint.set(background, egui::Shape::rect_filled(card, 8.0, p.amber_tint));
    archforge_shell_api::panels::reveal_cx(cx, ui, crate::uml_state::NARY_REMOVE, card);
    let after = if name.is_empty() {
        fmt(&tr(BINARY_UNNAMED), &[("first", &first), ("second", &second)])
    } else {
        fmt(&tr(BINARY_NAMED), &[("name", &name), ("first", &first), ("second", &second)])
    };
    let g = ux::galley_rows(&paint, &after, types::CAPTION, p.text_secondary, Some(width), 6);
    let h = g.size().y;
    paint.galley(pos2(left, card.bottom() + 12.0), g, p.text_secondary.into());
    if keep_resp.clicked() || archforge_shell_api::panels::escape_gives_up(cx, ui, own) {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.nary_remove = None;
        }
    } else if binary_resp.clicked() {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.nary_remove = None;
        }
        if let Err(e) = run_cx(cx, "uml.association.remove-end", json!({ "association": a_id, "end": q.end, "binary": true })) {
            cx.panels.notice = Some(e);
        }
    }
    card.bottom() + 12.0 + h + 8.0
}

pub(crate) fn retain_valid(state: &mut UmlState, store: &Store) {
    let ends = |id: Uuid| store.by_uuid(id).filter(|a| store.is_alive(*a) && nary::is_nary(store, *a)).map(|a| nary::ends(store, a).len());
    if state.nary_end.as_ref().is_some_and(|e| ends(e.association).is_none_or(|n| e.end >= n)) {
        state.nary_end = None;
    }
    if state.nary_remove.as_ref().is_some_and(|q| ends(q.association).is_none_or(|n| q.end >= n)) {
        state.nary_remove = None;
    }
}

#[cfg(any(test, feature = "snapshot"))]
pub fn put_recommends(cx: &mut Ctx, drawn: bool) -> Result<std::collections::BTreeMap<&'static str, String>, String> {
    let session = cx.session.as_mut().ok_or("the sample needs a session")?;
    let store = session.doc();
    let find = |n: &str| {
        store
            .alive()
            .find(|o| store.class_of(*o).is_ok_and(archforge_uml::is_classifier) && name_of(store, *o) == n)
            .ok_or_else(|| format!("the sample has no {n}"))
    };
    let (customer, product, catalog) = (find("Customer")?, find("Product")?, find("Catalog")?);
    let pkg = archforge_uml::nesting::home_package(store, customer).ok_or("Customer's package")?;
    let id = |o: Obj| store.uuid(o).map(|u| u.to_string()).map_err(|e| e.to_string());
    let height = |c: Obj| {
        crate::uml_ui::members_height(archforge_uml::members::attributes(store, c).len(), archforge_uml::members::operations(store, c).len())
    };
    let cards = [(id(customer)?, 80, 80, height(customer)), (id(product)?, 640, 80, height(product)), (id(catalog)?, 360, 560, height(catalog))];
    let mut ids = std::collections::BTreeMap::new();
    ids.insert("Customer", cards[0].0.clone());
    ids.insert("Product", cards[1].0.clone());
    ids.insert("Catalog", cards[2].0.clone());
    let pkg = id(pkg)?;
    let pick = |v: &serde_json::Value| v.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
    let mut made: Vec<String> = Vec::new();
    session
        .batch("Add the recommendations diagram", |b| {
            let d = pick(&b.execute("diagram.add", &json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Recommendations" }))?);
            made.push(d.clone());
            for (c, x, y, h) in &cards {
                made.push(pick(&b.execute("diagram.place", &json!({ "diagram": d, "element": c, "x": x, "y": y, "width": 200, "height": h }))?));
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    let [d, customer_node, product_node, catalog_node] = <[String; 4]>::try_from(made).map_err(|_| "the diagram and three cards".to_string())?;
    if drawn {
        let place = {
            let store = session.doc();
            let rects: Vec<archforge_diagram::Rect> = [&customer_node, &product_node, &catalog_node]
                .iter()
                .filter_map(|n| Uuid::parse(n).and_then(|u| store.by_uuid(u)))
                .map(|n| archforge_diagram::grid::drawn_bounds(store, session.view(), n))
                .collect();
            diamond_place(&rects).ok_or("the diamond's place")?
        };
        let classes = [cards[0].0.clone(), cards[1].0.clone(), cards[2].0.clone()];
        let nodes = [customer_node.clone(), product_node.clone(), catalog_node.clone()];
        let mut out: Vec<String> = Vec::new();
        session
            .batch("Add n-ary association", |b| {
                let a = b.execute("uml.association.add-nary", &json!({ "classes": classes, "name": "recommends" }))?;
                let ends: Vec<String> =
                    a.get("ends").and_then(|e| e.as_array()).into_iter().flatten().filter_map(|e| e.as_str().map(str::to_string)).collect();
                let n = b.execute(
                    "diagram.place",
                    &json!({ "diagram": d, "element": pick(&a), "x": place.x, "y": place.y, "width": place.width, "height": place.height }),
                )?;
                for (end, card) in ends.iter().zip(&nodes) {
                    b.execute("diagram.connect", &json!({ "diagram": d, "element": end, "source": pick(&n), "target": card }))?;
                }
                b.execute("uml.association.set-end", &json!({ "association": pick(&a), "end": 2, "multiplicity": "1" }))?;
                out.push(pick(&a));
                out.push(pick(&n));
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        ids.insert("recommends", out.first().cloned().unwrap_or_default());
        ids.insert("diamond", out.get(1).cloned().unwrap_or_default());
    }
    session.mark_saved().map_err(|e| e.to_string())?;
    ids.insert("customer", customer_node);
    ids.insert("product", product_node);
    ids.insert("catalog", catalog_node);
    ids.insert("diagram", d.clone());
    archforge_shell_api::canvas::open_cx(cx, Uuid::parse(&d).ok_or("the diagram's id")?);
    Ok(ids)
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    ["Add end", "Remove", "Cancel", "Apply", FINISHES, SELECTING, BINARY_UNNAMED, BINARY_NAMED].into_iter()
}
