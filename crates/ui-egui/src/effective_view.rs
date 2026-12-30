use std::sync::{Arc, Weak};

use archforge_diagram::figure::Tone;
use archforge_mof::{Obj, Op, Uuid};
use archforge_shell_api::effective::{
    Arranged, Aside, Bounded, Checks, Drawing, EffectiveContents, EffectiveView, Failed, Fit, Key, Reading, ResultCard, ResultLine, Showing,
    Standing, Verification,
};
use archforge_shell_api::panels::PATH_SEP;
use egui::{Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

use crate::canvas::Tool;
use crate::home::control;
use crate::i18n::{fmt, number, tr, trn};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

const BAND_MAX: f32 = 520.0;
const EDGE: Vec2 = vec2(16.0, 14.0);
const BAND_LEAST: f32 = 240.0;
const TOGGLE_HEIGHT: f32 = 30.0;
const SAID_AT: Vec2 = vec2(68.0, 56.0);
const SAID_MAX: f32 = 560.0;
const READABLE: f32 = 1.0;
const FLOW_GAP: f64 = 80.0;
const ROOM_GAP: f32 = 10.0;
const STALE: f32 = 0.4;
const RETRY: &str = "workspace.canvas.effective.retry";
const STATUS: &str = "workspace.canvas.effective.status";
const RESULT: &str = "workspace.canvas.effective.result";

fn contents(shell: &Shell, d: Obj) -> Option<(&'static dyn EffectiveContents, Uuid)> {
    let store = shell.session.as_ref()?.doc();
    let effective = crate::kinds::kind_of(shell, store, d)?.effective()?;
    Some((effective, effective.context(store, d)?))
}

fn shown(shell: &Shell) -> Option<(archforge_engine::Revision, u64)> {
    shell.session.as_ref().map(|s| (s.token(), s.doc().changes()))
}

pub(crate) fn read_only_words() -> String {
    tr("Effective contents are read only; nothing was changed.")
}

pub(crate) fn refused(shell: &mut Shell) -> bool {
    let inspecting = shell.canvas.inspecting_effective();
    if inspecting {
        shell.canvas.say_refused_step(Some(read_only_words()));
    }
    inspecting
}

pub(crate) fn canvas(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, resp: &egui::Response, d: Obj) -> f32 {
    let Some(tab) = shell.canvas.active else { return 0.0 };
    if contents(shell, d).is_none() {
        leave(shell, tab);
        return 0.0;
    }
    let dismissing = crate::editing::dismissing(shell, ui);
    let select = shell.canvas.tool == Tool::Select;
    let clicked = resp.interact_pointer_pos().filter(|_| resp.clicked() && select && !dismissing);
    gestures(shell, ui, r, resp, d);
    read(shell, ui.ctx(), tab);
    let view = crate::canvas::View { origin: r.min, pan: shell.canvas.pan, zoom: shell.canvas.zoom };
    if shell.canvas.grid {
        crate::canvas::grid_dots(&ui.painter().with_clip_rect(r), p, r, &view);
    }
    if std::mem::take(&mut shell.canvas.fit_pending)
        && let Some(EffectiveView { showing: Showing::Effective { fit, .. }, .. }) = shell.canvas.effective.get_mut(&tab)
    {
        *fit = Fit::Next;
    }
    let (scene, fit, updating) = match shell.canvas.effective.get(&tab).map(|v| &v.showing) {
        Some(Showing::Effective { reading, fit, .. }) => (reading.scene().cloned(), *fit, matches!(reading, Standing::Updating { .. })),
        _ => (None, Fit::Kept, false),
    };
    let drawn = scene.as_ref().filter(|_| fit != Fit::Next).map(|scene| flowed(&mut shell.flowed, scene, r));
    if let Some(drawn) = &drawn {
        if select {
            card_gestures(shell, ui, resp, &view, &drawn.cards);
        }
        let mut paint = ui.painter().with_clip_rect(r);
        if updating {
            paint.multiply_opacity(STALE);
        }
        let selected = shell.canvas.effective.get(&tab).and_then(|v| v.showing.selected());
        crate::canvas::draw_result(&paint, p, &view, drawn, selected, shell.canvas.key_status);
    }
    let toggle_left = toggle(shell, ui, p, r, d);
    let below = band(shell, ui, p, r, d, tab, toggle_left);
    if let Some(drawn) = drawn.as_ref().filter(|_| !updating) {
        pick(shell, ui, p, r, clicked, &view, drawn, tab);
    }
    if let (Some(scene), Fit::Next) = (scene, fit) {
        fit_scene(shell, tab, r, below, &scene, updating);
        ui.ctx().request_repaint();
    }
    if outcome(shell, ui, p, r, tab, below) {
        retry(shell, ui.ctx(), tab);
    }
    crate::canvas::toast(shell, ui, p, r);
    crate::canvas::toolbar(shell, ui, p, r);
    below
}

fn gestures(shell: &mut Shell, ui: &egui::Ui, r: Rect, resp: &egui::Response, d: Obj) {
    let pressed = resp.clicked() || resp.drag_started_by(egui::PointerButton::Primary);
    if pressed || resp.secondary_clicked() {
        (shell.canvas.focused, shell.canvas.lent) = (true, false);
        shell.canvas.menu = None;
        shell.notation_states.canvas_pressed();
    }
    let making = !matches!(shell.canvas.tool, Tool::Select | Tool::Pan);
    let dropped = shell.explorer.dropped.take_if(|(_, at)| r.contains(*at)).is_some();
    if ((making && pressed) || dropped) && refused(shell) {
        shell.canvas.tool = Tool::Select;
    }
    crate::editing::keyboard(shell, ui, d);
}

fn card_gestures(shell: &mut Shell, ui: &egui::Ui, resp: &egui::Response, view: &crate::canvas::View, cards: &[ResultCard]) {
    let on = |at: Option<Pos2>| at.map(|at| view.to_canvas(at)).and_then(|(x, y)| Some((crate::canvas::result_card_at(cards, (x, y))?, y)));
    let dragged = resp.drag_started_by(egui::PointerButton::Primary) && on(ui.input(|i| i.pointer.press_origin())).is_some();
    let renamed = (resp.double_clicked() || resp.triple_clicked())
        && on(resp.interact_pointer_pos()).is_some_and(|(c, y)| c.card.tone == Tone::Tabbed || y < c.place.y + f64::from(crate::canvas::CARD_HEADER));
    if dragged || renamed {
        refused(shell);
    }
}

pub(crate) fn touched(shell: &Shell) -> Vec<Obj> {
    shell.session.as_ref().and_then(|s| s.undo_delta()).map_or_else(Vec::new, |delta| delta.0.iter().filter_map(Op::obj).collect())
}

pub(crate) fn stepped(shell: &mut Shell, undo: bool, done: &serde_json::Value, touched: &[Obj]) {
    if !shell.canvas.inspecting_effective() {
        return;
    }
    let step = tr(done[if undo { "undone" } else { "redone" }].as_str().unwrap_or_default());
    let path = shell.session.as_ref().zip(crate::canvas::active_diagram(shell)).and_then(|(session, d)| {
        let store = session.doc();
        let effective = crate::kinds::kind_of(shell, store, d)?.effective()?;
        touched.iter().filter(|o| store.is_alive(**o)).find_map(|o| effective.source_path(store, *o))
    });
    let path = path.map(|names| names.join(PATH_SEP));
    shell.canvas.notice = Some(match (undo, path) {
        (true, Some(path)) => fmt(&tr("Undid {step}: {path}"), &[("step", &step), ("path", &path)]),
        (true, None) => fmt(&tr("Undid {step}"), &[("step", &step)]),
        (false, Some(path)) => fmt(&tr("Redid {step}: {path}"), &[("step", &step), ("path", &path)]),
        (false, None) => fmt(&tr("Redid {step}"), &[("step", &step)]),
    });
}

fn pick(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, clicked: Option<Pos2>, view: &crate::canvas::View, drawn: &Flowed, tab: Uuid) {
    let (cards, lines) = (&drawn.cards, &drawn.lines);
    let card_at = cards.iter().enumerate().map(|(i, c)| Some((i, &c.key, view.rect(&crate::canvas::result_drawn(c)))));
    let line_at = lines
        .iter()
        .zip(&drawn.routes)
        .enumerate()
        .map(|(i, (l, route))| Some((cards.len() + i, &l.key, view.rect(&route.as_ref()?.bounds).expand(4.0))));
    let showing = shell.canvas.effective.get(&tab).map(|v| &v.showing);
    let selected = showing.and_then(Showing::selected).cloned();
    let shown = match showing {
        Some(Showing::Effective { reading, .. }) => reading.scene().map_or(0, |scene| Arc::as_ptr(scene).cast::<()>() as usize),
        _ => 0,
    };
    let had_focus = ui.scope_id().with(("workspace.canvas.effective.focus", tab));
    let unfocused = ui.ctx().memory(|m| m.focused().is_none());
    let last = ui.ctx().data(|d| d.get_temp::<Option<(Key, usize)>>(had_focus)).flatten();
    let refocus = last.filter(|(key, was)| *was != shown && unfocused && selected.as_ref() == Some(key)).map(|(key, _)| key);
    let mut stops: Vec<(egui::Id, &Key, usize)> = Vec::new();
    let mut focused = None;
    for (i, key, rect) in card_at.chain(line_at).flatten().filter(|(_, _, rect)| rect.intersects(r)) {
        let (name, at) = (format!("{RESULT}.{tab}.{key}"), rect.intersect(r));
        widgets::record_visible(ui, &mut shell.registry, &name, if i < cards.len() { "node" } else { "edge" }, at);
        let id = widgets::egui_id(&name);
        if refocus.as_ref() == Some(key) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        if ui.interact(at, id, Sense::focusable_noninteractive()).has_focus() {
            focused = Some(stops.len());
        }
        stops.push((id, key, i));
    }
    let picked = match (clicked, focused) {
        (Some(at), _) => Some(crate::canvas::result_at(ui.painter(), p, view, drawn, at)),
        (None, Some(at)) => {
            let (on, back) = ui.input_mut(|i| {
                let take = |i: &mut egui::InputState, key| crate::actions::take_alone(i, key);
                (take(i, egui::Key::ArrowDown) | take(i, egui::Key::ArrowRight), take(i, egui::Key::ArrowUp) | take(i, egui::Key::ArrowLeft))
            });
            let to = match (on, back) {
                (true, false) => (at + 1).min(stops.len() - 1),
                (false, true) => at.saturating_sub(1),
                _ => at,
            };
            if on || back {
                ui.memory_mut(|m| {
                    m.move_focus(egui::FocusDirection::None);
                    m.request_focus(stops[to].0);
                });
            }
            Some(Some(stops[to].1.clone())).filter(|k| *k != selected)
        }
        (None, None) => None,
    };
    let in_focus = ui.ctx().memory(|m| m.focused()).and_then(|f| stops.iter().find(|s| s.0 == f)).map(|s| (s.1.clone(), shown));
    ui.ctx().data_mut(|d| d.insert_temp(had_focus, in_focus));
    let now = picked.clone().unwrap_or(selected);
    for &(id, key, i) in &stops {
        let name = match i.checked_sub(cards.len()) {
            None => card_name(shell, &cards[i]),
            Some(l) => line_name(cards, &lines[l]),
        };
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(egui::accesskit::Role::ListBoxOption);
            node.set_label(name);
            node.set_selected(now.as_ref() == Some(key));
        });
    }
    if focused.is_some() && editing_keys(shell, ui) {
        refused(shell);
    }
    let authored = shell.session.as_ref().is_some_and(|s| !s.view().selection.is_empty());
    let instead = selected_instead(shell, tab);
    let published = shell.canvas.effective.get_mut(&tab).map(|v| &mut v.showing);
    let Some(Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(_), selected, .. }, .. }) = published else { return };
    let picked = match picked.filter(|picked| selected != picked) {
        Some(picked) => Some(picked),
        None if instead && selected.is_some() => {
            if let Some(at) = focused {
                ui.memory_mut(|m| m.surrender_focus(stops[at].0));
            }
            Some(None)
        }
        None => None,
    };
    if let Some(picked) = picked {
        let taken = picked.is_some();
        *selected = picked;
        shell.panels.sources = None;
        ui.ctx().request_repaint();
        if taken && authored {
            crate::editing::select(shell, Vec::new());
        }
    }
}

const EDITING: [&str; 2] = [crate::actions::CUT, crate::actions::PASTE];

pub(crate) fn editing_keys(shell: &Shell, ui: &egui::Ui) -> bool {
    let command = egui::Modifiers::COMMAND;
    let keys = ui.input(|i| {
        let chord = |keys: &crate::actions::Keys| crate::actions::chord_press(i, keys.key, keys.modifiers);
        i.key_pressed(egui::Key::Delete)
            || i.key_pressed(egui::Key::Backspace)
            || i.key_pressed(egui::Key::F2)
            || crate::actions::chord_press(i, egui::Key::Enter, command)
            || crate::actions::chord_press(i, egui::Key::Enter, command | egui::Modifiers::SHIFT)
            || EDITING.iter().filter_map(|id| crate::actions::keys(id)).any(chord)
            || i.events.iter().any(|e| matches!(e, egui::Event::Cut | egui::Event::Paste(_) | egui::Event::PasteImage(_)))
    });
    keys || shell.notation_uis.iter().any(|u| u.canvas_chord(ui))
}

pub(crate) fn deselect(shell: &mut Shell) {
    let Some(tab) = shell.canvas.active else { return };
    let Some(EffectiveView { showing: Showing::Effective { reading, held, .. }, .. }) = shell.canvas.effective.get_mut(&tab) else { return };
    let selected = match reading {
        Standing::Published { selected, .. } => selected.take(),
        _ => None,
    };
    if selected.or(held.take()).is_some() {
        shell.panels.sources = None;
    }
}

pub(crate) fn go_to(shell: &mut Shell, element: Obj) -> bool {
    let Some(tab) = shell.canvas.active else { return false };
    let scene = match shell.canvas.effective.get(&tab).map(|v| &v.showing) {
        Some(Showing::Effective { reading, .. }) => reading.scene().cloned(),
        _ => None,
    };
    let (Some(scene), Some(session)) = (scene, shell.session.as_ref()) else { return false };
    let store = session.doc();
    let up = |o: &Obj| store.container(*o).ok().flatten().map(|(holder, _)| holder);
    let Some(key) = std::iter::successors(Some(element), up).filter_map(|o| store.uuid(o).ok()).find_map(|id| scene.holding(id)) else {
        let path = crate::canvas::active_diagram(shell).and_then(|d| contents(shell, d)).and_then(|(by, _)| by.source_path(store, element));
        shell.canvas.notice = Some(match path {
            Some(path) => fmt(&tr("{path} is not among the effective contents shown."), &[("path", &path.join(PATH_SEP))]),
            None => tr("That is not among the effective contents shown."),
        });
        return true;
    };
    let flowed = flowed(&mut shell.flowed, &scene, Rect::from_min_size(Pos2::ZERO, shell.canvas.size));
    let card = flowed.cards.iter().find(|c| c.key == key).map(|c| c.place);
    let drawn =
        card.or_else(|| flowed.lines.iter().zip(&flowed.routes).find(|(l, _)| l.key == key).and_then(|(_, route)| Some(route.as_ref()?.bounds)));
    let centre = drawn.map(|b| Rect::from_min_max(pos2(b.x as f32, b.y as f32), pos2((b.x + b.width) as f32, (b.y + b.height) as f32)).center());
    if let Some(centre) = centre {
        shell.canvas.zoom = shell.canvas.zoom.max(0.75);
        let pan = shell.canvas.size / 2.0 - centre.to_vec2() * shell.canvas.zoom;
        if pan.is_finite() {
            shell.canvas.pan = pan;
        }
    }
    let authored = !session.view().selection.is_empty();
    if let Some(EffectiveView { showing: Showing::Effective { reading, held, fit, .. }, .. }) = shell.canvas.effective.get_mut(&tab) {
        *fit = Fit::Kept;
        match reading {
            Standing::Published { selected, .. } => *selected = Some(key),
            _ => *held = Some(key),
        }
    }
    shell.panels.sources = None;
    if authored {
        crate::editing::select(shell, Vec::new());
    }
    true
}

pub(crate) fn selected_instead(shell: &Shell, tab: Uuid) -> bool {
    let Some(session) = shell.session.as_ref() else { return false };
    session.view().selection.iter().any(|o| session.doc().uuid(*o).ok() != Some(tab))
}

fn card_name(shell: &Shell, c: &ResultCard) -> String {
    let universe = shell.session.as_ref().map(|s| s.doc().universe());
    let kind = universe.map(|u| crate::model_words::kind_label(shell.notation_uis, u, c.class)).unwrap_or_default();
    let name = c.card.title.text();
    match c.origin.as_ref() {
        Some(origin) => fmt(&tr("{kind} · {name} · {origin}"), &[("kind", &kind), ("name", &name), ("origin", origin)]),
        None => fmt(&tr("{kind} · {name}"), &[("kind", &kind), ("name", &name)]),
    }
}

fn line_name(cards: &[ResultCard], l: &ResultLine) -> String {
    let name = fmt(&tr("Line from {source} to {target}"), &[("source", &end_name(cards, l.ends[0])), ("target", &end_name(cards, l.ends[1]))]);
    match (l.kind.as_ref(), l.origin.as_ref()) {
        (Some(kind), Some(origin)) => fmt(&tr("{kind} · {name} · {origin}"), &[("kind", kind), ("name", &name), ("origin", origin)]),
        (Some(kind), None) => fmt(&tr("{kind} · {name}"), &[("kind", kind), ("name", &name)]),
        (None, _) => name,
    }
}

fn end_name(cards: &[ResultCard], at: usize) -> String {
    cards.get(at).map(|c| c.card.title.text().into_owned()).unwrap_or_default()
}

pub(crate) fn toggle_rect(shell: &Shell, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj) -> Option<Rect> {
    shell.canvas.active?;
    contents(shell, d)?;
    let w = ux::galley(ui.painter(), &tr("Effective contents"), types::UI, p.text_secondary, None).size().x + 40.0;
    Some(Rect::from_min_size(pos2(r.right() - EDGE.x - w, r.top() + EDGE.y), vec2(w, TOGGLE_HEIGHT)))
}

pub(crate) fn toggle(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj) -> f32 {
    let (Some(tab), Some(b)) = (shell.canvas.active, toggle_rect(shell, ui, p, r, d)) else { return r.right() };
    let on = shell.canvas.inspecting_effective();
    let (label, ink) = (tr("Effective contents"), if on { p.accent } else { p.text_secondary });
    let paint = ui.painter().with_clip_rect(r);
    let g = ux::galley(&paint, &label, types::UI, ink, None);
    let hint = if on { tr("Back to the authored diagram") } else { tr("Show the whole package's effective contents, read only") };
    let id = "workspace.canvas.effective.toggle";
    crate::menu_bar::refuses_edits_at(shell, b);
    let resp = control(shell, ui, id, "toggle", b, true).accessible_name(&label).on_hover_text(hint);
    ui.ctx().accesskit_node_builder(widgets::egui_id(id), |node| {
        node.set_toggled(if on { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False });
    });
    paint.rect_filled(b, 8.0, if on { p.accent_tint } else { p.surface });
    paint.rect_stroke(b, 8.0, Stroke::new(1.0, if on { p.accent } else { p.border }), StrokeKind::Inside);
    if resp.has_focus() {
        paint.rect_stroke(b, 8.0, Stroke::new(2.0, p.focus), StrokeKind::Inside);
    }
    ux::icon_in(&paint, Rect::from_center_size(pos2(b.left() + 18.0, b.center().y), Vec2::splat(14.0)), &icons::VIEW, ink);
    paint.galley(pos2(b.left() + 31.0, b.center().y - g.size().y / 2.0), g, ink.into());
    if resp.clicked() {
        if on { leave(shell, tab) } else { enter(shell, ui.ctx(), tab, d) }
    }
    b.left()
}

fn enter(shell: &mut Shell, egui: &egui::Context, tab: Uuid, d: Obj) {
    let (Some((by, context)), Some((revision, changes))) = (contents(shell, d), shown(shell)) else { return };
    if shell.editing() {
        shell.show_open_field();
        shell.canvas.say_refused_step(Some(tr("Finish or cancel your edit first.")));
        return;
    }
    let authored = Aside { pan: shell.canvas.pan, zoom: shell.canvas.zoom, selection: authored_selection(shell) };
    let view = shell.canvas.effective.entry(tab).or_insert(EffectiveView { showing: Showing::Authored { effective: None }, published: None });
    let left = match view.showing {
        Showing::Authored { effective } => effective,
        Showing::Effective { .. } => None,
    };
    (shell.canvas.pan, shell.canvas.zoom) = left.unwrap_or((Vec2::ZERO, 1.0));
    let (reading, fit) = (Standing::Updating { last: None }, if left.is_some() { Fit::Kept } else { Fit::Next });
    view.showing = Showing::Effective { by, context, request: None, revision, reading, held: None, authored, fit, changes };
    (shell.canvas.tool, shell.canvas.popover, shell.canvas.menu_focus, shell.canvas.menu) = (Tool::Select, None, None, None);
    shell.notation_states.canvas_pressed();
    crate::editing::select(shell, Vec::new());
    read(shell, egui, tab);
}

pub(crate) fn leave(shell: &mut Shell, tab: Uuid) {
    let shown = (shell.canvas.pan, shell.canvas.zoom);
    let Some(view) = shell.canvas.effective.get_mut(&tab) else { return };
    let Showing::Effective { by, context, request, authored, fit, .. } = view.showing.clone() else { return };
    view.showing = Showing::Authored { effective: (fit != Fit::Next).then_some(shown) };
    (shell.canvas.pan, shell.canvas.zoom) = (authored.pan, authored.zoom);
    select_still_there(shell, authored.selection);
    release(shell, by, tab, context, request);
}

fn authored_selection(shell: &Shell) -> Vec<Uuid> {
    shell.session.as_ref().map(|s| s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect()).unwrap_or_default()
}

fn select_still_there(shell: &mut Shell, ids: Vec<Uuid>) {
    let alive = |id: &Uuid| shell.session.as_ref().is_some_and(|s| s.doc().by_uuid(*id).is_some_and(|o| s.doc().is_alive(o)));
    let selection = ids.into_iter().filter(alive).collect();
    crate::editing::select(shell, selection);
}

pub(crate) fn agent_request<T>(shell: &mut Shell, answer: impl FnOnce(&mut Shell) -> T) -> T {
    let picked = shell.canvas.active.and_then(|tab| shell.canvas.effective.get(&tab)).is_some_and(|v| match &v.showing {
        Showing::Effective { reading, held, .. } => reading.selected().or(held.as_ref()).is_some(),
        Showing::Authored { .. } => false,
    });
    let kept = picked.then(|| authored_selection(shell));
    let answered = answer(shell);
    if let Some(kept) = kept.filter(|kept| *kept != authored_selection(shell)) {
        select_still_there(shell, kept);
    }
    answered
}

pub(crate) fn tab_closed(shell: &mut Shell, tab: Uuid) {
    let Some(EffectiveView { showing: Showing::Effective { by, context, request, .. }, .. }) = shell.canvas.effective.remove(&tab) else { return };
    release(shell, by, tab, context, request);
}

pub(crate) fn retain_valid(shell: &mut Shell) {
    let shown = |f: &Flowed| {
        shell.canvas.effective.values().any(|v| matches!(&v.showing, Showing::Effective { reading, .. } if reading.scene().is_some_and(|s| f.of(s))))
    };
    if shell.flowed.as_deref().is_some_and(|f| !shown(f)) {
        shell.flowed = None;
    }
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let tabs = &shell.canvas.tabs;
    let gone: Vec<Uuid> = shell.canvas.effective.keys().filter(|tab| !tabs.contains(tab) || store.by_uuid(**tab).is_none()).copied().collect();
    for tab in gone {
        tab_closed(shell, tab);
    }
}

pub(crate) fn set_aside(shell: &mut Shell) {
    for view in shell.canvas.effective.values_mut() {
        if let Showing::Effective { request, reading: Standing::Updating { .. }, .. } = &mut view.showing {
            *request = None;
        }
    }
}

fn release(shell: &mut Shell, by: &'static dyn EffectiveContents, tab: Uuid, context: Uuid, request: Option<u64>) {
    let wanted = shell.canvas.effective.iter().any(|(t, v)| *t != tab && matches!(v.showing, Showing::Effective { context: c, .. } if c == context));
    if let (false, Some(request)) = (wanted, request) {
        shell.cx(|cx| by.cancel(cx, request));
    }
}

fn read(shell: &mut Shell, egui: &egui::Context, tab: Uuid) {
    let Some(now) = shown(shell) else { return };
    let Some(EffectiveView { showing: Showing::Effective { by, context, request, revision, reading: was, changes, .. }, .. }) =
        shell.canvas.effective.get(&tab)
    else {
        return;
    };
    let (by, context, pending) = (*by, *context, matches!(was, Standing::Updating { .. }));
    let held = request.filter(|_| (*revision, *changes) == now);
    if held.is_some() && !pending {
        return;
    }
    let reading = held.map(|n| shell.cx(|cx| by.read(cx, egui, n)));
    let held = match reading {
        None | Some(Reading::Gone) => shell.cx(|cx| by.request(cx, egui, context)),
        _ => held,
    };
    let shown = (shell.canvas.pan, shell.canvas.zoom);
    let Some(view) = shell.canvas.effective.get_mut(&tab) else { return };
    let Showing::Effective { request, revision, reading: kept, held: selection, fit, changes, .. } = &mut view.showing else { return };
    (*request, (*revision, *changes)) = (held, now);
    let mut lost = false;
    match reading {
        Some(Reading::Published { path, drawing, verification }) => {
            view.published = Some((context, path));
            let before = selection.take();
            let selected = before.as_ref().and_then(|before| match &drawing {
                Drawing::Scene(scene) => scene.counterpart(before),
                Drawing::Empty | Drawing::CanvasLimit { .. } => None,
            });
            lost = before.is_some() && selected.is_none();
            *kept = Standing::Published { drawing, verification, selected };
            if let Fit::Stale { pan, zoom } = *fit {
                *fit = if shown == (pan, zoom) { Fit::Next } else { Fit::Kept };
            }
        }
        Some(Reading::Failed(why)) => *kept = Standing::Failed(why),
        Some(Reading::Updating) | None => updating(kept, selection),
        Some(Reading::Gone) => {}
    }
    if lost {
        shell.canvas.notice = Some(tr("The selected result changed."));
    }
}

fn updating(reading: &mut Standing, held: &mut Option<Key>) {
    hold(reading, held);
    *reading = reading.updating();
}

fn hold(reading: &Standing, held: &mut Option<Key>) {
    if let Some(key) = reading.selected() {
        *held = Some(key.clone());
    }
}

fn fit_scene(shell: &mut Shell, tab: Uuid, r: Rect, below: f32, scene: &Arc<dyn Arranged>, updating: bool) {
    let above = crate::canvas::ORIGIN_ABOVE;
    let drawn = flowed(&mut shell.flowed, scene, r).cards.iter().map(crate::canvas::result_drawn).collect::<Vec<_>>();
    let bounds = drawn.iter().map(|b| Rect::from_min_size(pos2(b.x as f32, b.y as f32 - above), vec2(b.width as f32, b.height as f32 + above)));
    let bounds = bounds.filter(|b| b.is_finite()).reduce(Rect::union);
    let below = below.clamp(0.0, r.height());
    let room = vec2(r.width(), (r.height() - below - crate::canvas::TOOLBAR_ROOM).max(0.0));
    crate::canvas::fit(&mut shell.canvas, room, bounds, [], READABLE);
    if let Some(b) = bounds {
        let (z, pan) = (shell.canvas.zoom, &mut shell.canvas.pan);
        if b.width() * z > room.x {
            pan.x = EDGE.x - b.min.x * z;
        }
        if b.height() * z > room.y {
            pan.y = EDGE.y - b.min.y * z;
        }
    }
    shell.canvas.pan.y += below;
    let (pan, zoom) = (shell.canvas.pan, shell.canvas.zoom);
    if let Some(EffectiveView { showing: Showing::Effective { fit, .. }, .. }) = shell.canvas.effective.get_mut(&tab) {
        *fit = if updating { Fit::Stale { pan, zoom } } else { Fit::Kept };
    }
}

pub(crate) fn flowed(kept: &mut Option<Arc<Flowed>>, scene: &Arc<dyn Arranged>, r: Rect) -> Arc<Flowed> {
    let language = crate::i18n::language();
    if let Some(k) = kept.as_ref().filter(|k| k.of(scene) && k.width == r.width() && k.language == language) {
        return Arc::clone(k);
    }
    let (mut cards, lines) = (scene.cards(), scene.lines());
    wrap(&mut cards, &lines, r.width());
    let routes = lines.iter().map(|l| crate::canvas::result_route(&cards, l).map(Route::new)).collect();
    let read = Arc::new(Flowed { scene: Arc::downgrade(scene), width: r.width(), language, cards, lines, routes });
    *kept = Some(Arc::clone(&read));
    read
}

pub(crate) struct Flowed {
    scene: Weak<dyn Arranged>,
    width: f32,
    language: &'static str,
    pub(crate) cards: Vec<ResultCard>,
    pub(crate) lines: Vec<ResultLine>,
    pub(crate) routes: Vec<Option<Route>>,
}

impl Flowed {
    fn of(&self, scene: &Arc<dyn Arranged>) -> bool {
        std::ptr::addr_eq(self.scene.as_ptr(), Arc::as_ptr(scene))
    }
}

pub(crate) struct Route {
    pub(crate) points: Vec<(f64, f64)>,
    pub(crate) bounds: archforge_diagram::Rect,
}

impl Route {
    fn new(points: Vec<(f64, f64)>) -> Route {
        let (mut low, mut high) = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
        for &(x, y) in &points {
            (low, high) = ((low.0.min(x), low.1.min(y)), (high.0.max(x), high.1.max(y)));
        }
        Route { points, bounds: archforge_diagram::Rect::new(low.0, low.1, high.0 - low.0, high.1 - low.1) }
    }
}

fn wrap(cards: &mut [ResultCard], lines: &[ResultLine], width: f32) {
    let row = f64::from((width - 2.0 * EDGE.x) / READABLE);
    let left = cards.iter().map(|c| c.place.x).fold(f64::INFINITY, f64::min);
    let mut joined: Vec<usize> = (0..cards.len()).collect();
    let root = |joined: &mut [usize], mut i: usize| {
        while joined[i] != i {
            joined[i] = joined[joined[i]];
            i = joined[i];
        }
        i
    };
    for l in lines.iter().filter(|l| l.ends.iter().all(|&e| e < cards.len())) {
        let (a, b) = (root(&mut joined, l.ends[0]), root(&mut joined, l.ends[1]));
        joined[a] = b;
    }
    let mut blocks: std::collections::BTreeMap<usize, (archforge_diagram::Rect, Vec<usize>)> = Default::default();
    for (i, c) in cards.iter().enumerate() {
        let (at, members) = blocks.entry(root(&mut joined, i)).or_insert((c.place, Vec::new()));
        let (x, y) = (at.x.min(c.place.x), at.y.min(c.place.y));
        let (far, foot) = ((at.x + at.width).max(c.place.x + c.place.width), (at.y + at.height).max(c.place.y + c.place.height));
        *at = archforge_diagram::Rect::new(x, y, far - x, foot - y);
        members.push(i);
    }
    let mut blocks: Vec<_> = blocks.into_values().collect();
    blocks.sort_by(|(a, _), (b, _)| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
    let top = blocks.first().map_or(0.0, |(at, _)| at.y);
    let (mut x, mut y, mut tallest) = (left, top, 0.0_f64);
    for (at, members) in blocks {
        if x > left && x + at.width > left + row {
            (x, y, tallest) = (left, y + tallest + FLOW_GAP, 0.0);
        }
        for i in members {
            cards[i].place.x += x - at.x;
            cards[i].place.y += y - at.y;
        }
        x += at.width + FLOW_GAP;
        tallest = tallest.max(at.height);
    }
}

pub(crate) fn make_room(shell: &mut Shell, tab: Uuid, r: Rect, opened: f32) {
    let Some(EffectiveView { showing: Showing::Effective { reading, .. }, .. }) = shell.canvas.effective.get(&tab) else { return };
    let Some(scene) = reading.scene() else { return };
    let view = crate::canvas::View { origin: r.min, pan: shell.canvas.pan, zoom: shell.canvas.zoom };
    let Some(drawn) = flowed(&mut shell.flowed, scene, r).cards.iter().map(|c| view.rect(&crate::canvas::result_drawn(c))).reduce(Rect::union) else {
        return;
    };
    let drawn = drawn.with_min_y(drawn.top() - crate::canvas::ORIGIN_ABOVE * view.zoom);
    let (top, foot) = (opened + ROOM_GAP, r.bottom() - crate::canvas::TOOLBAR_ROOM - ROOM_GAP);
    let (left, right) = (r.left() + EDGE.x, r.right() - EDGE.x);
    if !(r.top()..top).contains(&drawn.top()) || top >= foot {
        return;
    }
    let shown = drawn.with_max_y(drawn.bottom().min(foot));
    let across = (right - left) / shown.width();
    let zoom = (view.zoom * ((foot - top) / shown.height()).min(across).min(1.0)).max(READABLE.min(view.zoom));
    let k = zoom / view.zoom;
    let (x, wide) = (r.center().x + (shown.left() - r.center().x) * k, shown.width() * k);
    let x = if zoom <= view.zoom * across { x.clamp(left, (right - wide).max(left)) } else { x };
    shell.canvas.pan = (pos2(x, top) - r.min) + (r.min + view.pan - shown.min) * k;
    shell.canvas.zoom = zoom;
}

pub(crate) fn clear_of(shell: &mut Shell, tab: Uuid, r: Rect, over: Rect) {
    let Some(EffectiveView { showing: Showing::Effective { reading, .. }, .. }) = shell.canvas.effective.get(&tab) else { return };
    let (Some(scene), Some(key)) = (reading.scene(), reading.selected()) else { return };
    let view = crate::canvas::View { origin: r.min, pan: shell.canvas.pan, zoom: shell.canvas.zoom };
    let Some(card) = flowed(&mut shell.flowed, scene, r).cards.iter().find(|c| c.key == *key).map(|c| view.rect(&crate::canvas::result_drawn(c)))
    else {
        return;
    };
    let card = Rect::from_min_max(pos2(card.left(), card.top() - crate::canvas::ORIGIN_ABOVE * view.zoom), card.max);
    if card.intersects(over) {
        shell.canvas.pan.x -= (card.right() + EDGE.x - over.left()).min(card.left() - r.left() - EDGE.x).max(0.0);
    }
}

fn retry(shell: &mut Shell, egui: &egui::Context, tab: Uuid) {
    let Some(EffectiveView { showing: Showing::Effective { by, context, .. }, .. }) = shell.canvas.effective.get(&tab) else { return };
    let (by, context) = (*by, *context);
    let asked = shell.cx(|cx| by.request(cx, egui, context));
    if let Some(EffectiveView { showing: Showing::Effective { request, reading, held, .. }, .. }) = shell.canvas.effective.get_mut(&tab) {
        *request = asked;
        updating(reading, held);
    }
}

struct Said {
    id: &'static str,
    heading: String,
    sentence: String,
    retry: bool,
}

fn said(reading: &Standing) -> Option<Said> {
    const EMPTY: &str = "workspace.canvas.effective.empty";
    const REFRESHING: &str = "workspace.canvas.effective.refreshing";
    const UNAVAILABLE: &str = "workspace.canvas.effective.unavailable";
    let unavailable = |heading: String, sentence: String, retry: bool| Some(Said { id: UNAVAILABLE, heading, sentence, retry });
    match reading {
        Standing::Published { drawing: Drawing::Scene(_), .. } => None,
        Standing::Updating { .. } => Some(Said {
            id: REFRESHING,
            heading: tr("Refreshing effective contents…"),
            sentence: tr("Updating the whole package. You can continue navigating or leave this view."),
            retry: false,
        }),
        Standing::Published { drawing: Drawing::Empty, .. } => Some(Said {
            id: EMPTY,
            heading: tr("No effective contents"),
            sentence: tr("This package has no available elements. The authored diagram is unchanged."),
            retry: false,
        }),
        Standing::Published { drawing: Drawing::CanvasLimit { counts, counted, cap }, .. } => {
            let cap = cap.to_string();
            let sentence = match counts {
                Some((cards, lines)) => fmt(
                    &tr("Cards: {cards} · Lines: {lines}. Drawing them would pass the limit of {cap} {counted}. The result itself is whole."),
                    &[("cards", &cards.to_string()), ("lines", &lines.to_string()), ("cap", &cap), ("counted", counted)],
                ),
                None => fmt(
                    &tr("Drawing the result would pass the limit of {cap} {counted}. The result itself is whole."),
                    &[("cap", &cap), ("counted", counted)],
                ),
            };
            unavailable(tr("Canvas limit reached"), sentence, false)
        }
        Standing::Failed(Failed::Transient) => unavailable(
            tr("Could not update effective contents"),
            tr("The calculation stopped before completion. Try again or return to the authored diagram."),
            true,
        ),
        Standing::Failed(Failed::Limit { of, counted, attempted, cap }) => {
            #[rustfmt::skip]
            let template = match of {
                Bounded::Read => tr("Reading the model exceeds a supported limit: {attempted} {counted}, at most {cap} allowed. Trying again unchanged reaches the same limit. The authored diagram is unchanged."),
                Bounded::Depth => tr("The model nests deeper than supported: {attempted} {counted}, at most {cap} allowed. Trying again unchanged reaches the same limit. The authored diagram is unchanged."),
                Bounded::Work => tr("The calculation exceeds a supported limit: {attempted} {counted}, at most {cap} allowed. Trying again unchanged reaches the same limit. The authored diagram is unchanged."),
                Bounded::Result => tr("The result exceeds a supported limit: {attempted} {counted}, at most {cap} allowed. Trying again unchanged reaches the same limit. The authored diagram is unchanged."),
            };
            let sentence = fmt(&template, &[("attempted", &number(*attempted)), ("counted", counted), ("cap", &number(*cap))]);
            unavailable(tr("Effective contents unavailable"), sentence, false)
        }
        Standing::Failed(Failed::Unresolvable) => unavailable(
            tr("Effective contents unavailable"),
            tr("This package's effective contents cannot be worked out from the model as it is. The authored diagram is unchanged."),
            false,
        ),
        Standing::Failed(Failed::Unbuildable) => {
            #[rustfmt::skip]
            let sentence = tr("The model as it is could not be read for the calculation. Trying again unchanged fails the same way. The authored diagram is unchanged.");
            unavailable(tr("Effective contents unavailable"), sentence, false)
        }
        Standing::Failed(Failed::InvalidModel { found }) => {
            let template = tr("{found} Effective contents are unavailable until the model is corrected. Authored contents remain available.");
            unavailable(tr("Invalid model"), fmt(&template, &[("found", found)]), false)
        }
        Standing::Failed(Failed::Undecided { said }) => {
            let template = tr("{said} This case cannot be settled; it is not an error found in the model. The authored diagram is unchanged.");
            unavailable(tr("Effective contents unresolved"), fmt(&template, &[("said", said)]), false)
        }
    }
}

fn verified(reading: &Standing, p: &Palette) -> (String, ux::Colour) {
    match reading {
        Standing::Updating { .. } => (tr("Refreshing · Findings pending"), p.warning),
        Standing::Failed(Failed::Transient) => (tr("Update failed · Findings unavailable"), p.warning),
        Standing::Failed(_) => (tr("Result unavailable · Not verified"), p.warning),
        Standing::Published { verification, .. } => match verification.checks {
            Checks::NotChecked => (tr("Not checked yet"), p.warning),
            Checks::NoViolations => (tr("No unresolved checks"), p.text_secondary),
            Checks::NotFullyVerified { unresolved: n } => {
                (trn("Not fully verified · {n} unresolved check", "Not fully verified · {n} unresolved checks", n), p.warning)
            }
            Checks::Violations { violations: n } => {
                (trn("Violations found · {n} known violation", "Violations found · {n} known violations", n), p.danger)
            }
        },
    }
}

fn outcome(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, tab: Uuid, below: f32) -> bool {
    let Some(EffectiveView { showing: Showing::Effective { reading, .. }, .. }) = shell.canvas.effective.get(&tab) else { return false };
    let Some(said) = said(reading) else { return false };
    let over = reading.scene().is_some();
    let at = pos2(r.left() + SAID_AT.x, r.top() + below.max(EDGE.y) + SAID_AT.y);
    let width = (r.right() - at.x - EDGE.x).min(SAID_MAX);
    if width <= 24.0 {
        return false;
    }
    let paint = ui.painter().with_clip_rect(r);
    let heading_g = ux::galley(&paint, &said.heading, types::LEAD, p.text, Some(width));
    let sentence_g = ux::galley_rows(&paint, &said.sentence, types::UI, p.text_secondary, Some(width), 4);
    let sentence_at = at + vec2(0.0, heading_g.size().y + 8.0);
    let area = Rect::from_min_max(at, sentence_at + sentence_g.size());
    widgets::announce(ui, &mut shell.registry, said.id, area, &format!("{} · {}", said.heading, said.sentence));
    if over {
        let panel = area.expand2(vec2(16.0, 12.0));
        ux::shadow(&paint, panel, 8.0, p.shadow);
        paint.rect_filled(panel, 8.0, p.surface);
        paint.rect_stroke(panel, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    paint.galley(at, heading_g, p.text.into());
    paint.galley(sentence_at, sentence_g, p.text_secondary.into());
    if !said.retry {
        return false;
    }
    let b = Rect::from_min_size(pos2(at.x, area.bottom() + 16.0), Vec2::splat(28.0));
    paint.rect_filled(b, 6.0, p.surface);
    paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    crate::settings::icon_button(shell, ui, p, RETRY, b, &icons::LOOK_AGAIN, &tr("Try again")).clicked()
}

fn band(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj, tab: Uuid, right: f32) -> f32 {
    let beside = right - 12.0 - r.left() - EDGE.x;
    let (at, width) = if beside >= BAND_LEAST {
        (r.min + EDGE, beside.min(BAND_MAX))
    } else {
        (r.min + EDGE + vec2(0.0, TOGGLE_HEIGHT + 8.0), (r.width() - 2.0 * EDGE.x).min(BAND_MAX))
    };
    if width <= 24.0 {
        return 0.0;
    }
    let name = shell.session.as_ref().map(|s| crate::diagrams::diagram_name(s.doc(), d)).unwrap_or_default();
    let heading = tr("Effective contents · Whole package · Read only");
    let (scope_id, scope) = under_path(shell, &name);
    let left = Standing::Updating { last: None };
    let (reading, path) = match shell.canvas.effective.get(&tab) {
        Some(EffectiveView { showing: Showing::Effective { reading, context, .. }, published }) => {
            (reading, published.as_ref().filter(|(c, _)| c == context))
        }
        view => (&left, view.and_then(|v| v.published.as_ref())),
    };
    let (checked, ink) = verified(reading, p);
    let (unsettled, total) = match reading {
        Standing::Published { verification: Verification { unsettled, unsettled_total, .. }, .. } => (unsettled.as_slice(), *unsettled_total),
        _ => (&[][..], 0),
    };
    let more = total.saturating_sub(u64::try_from(unsettled.len()).unwrap_or(u64::MAX));
    let more = (more > 0).then(|| fmt(&tr("… and {n} more"), &[("n", &more.to_string())]));
    let paint = ui.painter().with_clip_rect(r);
    let room = Some(width - 24.0);
    let heading_g = ux::galley_rows(&paint, &heading, types::UI_STRONG, p.text, room, usize::MAX);
    let path = path.map(|(_, names)| names.join(PATH_SEP));
    let path_g = path.as_deref().map(|path| ux::galley_rows(&paint, path, types::UI, p.text_secondary, room, usize::MAX));
    let scope_g = as_widest(&paint, &scope, types::SMALL, p.text_secondary, width - 24.0, 2);
    let checked_g = as_widest(&paint, &checked, types::UI, ink, width - 24.0, 1);
    let listed: Vec<_> = unsettled.iter().chain(&more).map(|line| as_widest(&paint, line, types::SMALL, p.text_secondary, width - 24.0, 3)).collect();
    let status_h = heading_g.size().y + path_g.as_ref().map_or(0.0, |g| 2.0 + g.size().y);
    let checked_h = listed.iter().fold(checked_g.size().y, |h, g| h + 4.0 + g.size().y);
    let band = Rect::from_min_size(at, vec2(width, 10.0 + status_h + 6.0 + scope_g.size().y + 8.0 + checked_h + 10.0));
    ux::shadow(&paint, band, 8.0, p.shadow);
    paint.rect_filled(band, 8.0, p.surface);
    paint.rect_stroke(band, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let status = Rect::from_min_size(at + vec2(12.0, 10.0), vec2(width - 24.0, status_h));
    let scope_at = pos2(status.left(), status.bottom() + 6.0);
    let mut said = path.map_or_else(|| heading.clone(), |path| format!("{heading} · {path}"));
    if shell.viewing().is_some() {
        said = format!("{said} · {scope}");
    }
    widgets::announce(ui, &mut shell.registry, STATUS, status, &said);
    widgets::record_visible(ui, &mut shell.registry, scope_id, "text", Rect::from_min_size(scope_at, scope_g.size()));
    let heading_h = heading_g.size().y;
    paint.galley(status.min, heading_g, p.text.into());
    if let Some(g) = path_g {
        paint.galley(status.min + vec2(0.0, heading_h + 2.0), g, p.text_secondary.into());
    }
    let checked_at = scope_at + vec2(0.0, scope_g.size().y + 8.0);
    paint.galley(scope_at, scope_g, p.text_secondary.into());
    let words = std::iter::once(checked.as_str()).chain(unsettled.iter().chain(&more).map(String::as_str)).collect::<Vec<_>>().join(" · ");
    widgets::announce(
        ui,
        &mut shell.registry,
        "workspace.canvas.effective.verification",
        Rect::from_min_size(checked_at, vec2(width - 24.0, checked_h)),
        &words,
    );
    let mut y = checked_at.y + checked_g.size().y;
    paint.galley(checked_at, checked_g, ink.into());
    for (i, (g, line)) in listed.into_iter().zip(unsettled.iter().chain(&more)).enumerate() {
        let (at, cut) = (pos2(checked_at.x, y + 4.0), g.elided);
        let area = Rect::from_min_size(at, g.size());
        paint.galley(at, g, p.text_secondary.into());
        if cut {
            ui.interact(area, ui.scope_id().with(("workspace.canvas.effective.unsettled", i)), Sense::hover()).on_hover_text(line);
        }
        y = area.bottom();
    }
    let stop = ui.interact(band, widgets::egui_id(STATUS), Sense::focusable_noninteractive());
    if stop.has_focus() && editing_keys(shell, ui) {
        refused(shell);
    }
    ui.ctx().accesskit_node_builder(stop.id, |node| node.set_description(format!("{scope} · {words}")));
    crate::settings::focus_ring(&paint, p, band, 8.0, &stop);
    band.bottom() - r.top()
}

fn as_widest(paint: &egui::Painter, text: &str, ty: ux::Type, ink: ux::Colour, room: f32, rows: usize) -> std::sync::Arc<egui::Galley> {
    let shown = |g: &egui::Galley| g.rows.iter().map(|r| r.row.glyphs.len()).sum::<usize>().saturating_sub(usize::from(g.elided));
    let widest = shown(&ux::galley_rows(paint, text, ty, ink, Some(BAND_MAX - 24.0), rows));
    let mut n = 1;
    loop {
        let g = ux::galley_rows(paint, text, ty, ink, Some(room), n);
        if !g.elided || shown(&g) >= widest {
            return g;
        }
        n += 1;
    }
}

fn under_path(shell: &Shell, diagram: &str) -> (&'static str, String) {
    const REVISION: &str = "workspace.canvas.effective.revision";
    match (shell.viewing(), crate::version_chip::shown(shell)) {
        (None, _) => ("workspace.canvas.effective.scope", fmt(&tr("Includes available elements not placed on {diagram}"), &[("diagram", diagram)])),
        (Some(_), Some(date)) => (REVISION, fmt(&tr("Version of {date} · Read only · Sources stay in this version."), &[("date", date)])),
        (Some(_), None) => (REVISION, tr("An earlier version · Read only · Sources stay in this version.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{LANGUAGES, set_language};

    #[test]
    fn a_limit_says_what_reached_it_in_every_language() {
        const OF: [Bounded; 4] = [Bounded::Read, Bounded::Depth, Bounded::Work, Bounded::Result];
        let sentences = |code: &str| -> Vec<String> {
            set_language(code);
            let limit = |of| Standing::Failed(Failed::Limit { of, counted: "items".into(), attempted: 2, cap: 1 });
            OF.iter().map(|&of| said(&limit(of)).expect("a limit says why").sentence).collect()
        };
        let english = sentences("en");
        for lang in LANGUAGES.iter().filter(|l| l.complete) {
            let own = sentences(lang.code);
            for (i, of) in OF.iter().enumerate() {
                assert!(!own[..i].contains(&own[i]), "{}: {of:?} reads as another limit: {:?}", lang.code, own[i]);
                assert!(lang.code == "en" || own[i] != english[i], "{}: {of:?} is not translated: {:?}", lang.code, own[i]);
            }
        }
        set_language("en");
    }
}
