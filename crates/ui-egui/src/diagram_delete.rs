use archforge_diagram::DIAGRAM;
use archforge_engine::{EngineError, Reason, cmd::Revision};
use archforge_mof::{Obj, Store, Uuid};
use egui::{Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

use crate::diagrams::subject_name;
use crate::i18n::{fmt, tr};
use crate::notation_ui::NotationUi;
use crate::panels::MenuId;
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

const ID: &str = "workspace.diagrams.delete.default";
const MENU: MenuId = MenuId::shell("diagrams.delete.default.replacement");
const WIDTH: f32 = 420.0;
const INSET: f32 = 24.0;
const BUTTON: f32 = 28.0;
const ROWS: usize = 4;
const MAX_NAME: usize = archforge_diagram::rules::MAX_NAME;
const NAME_BLOCK: f32 = 16.0 + 17.0 + 28.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteDefault {
    pub diagram: Uuid,
    pub replacement: Option<Uuid>,
    pub create: bool,
    pub name: String,
    pub opened: bool,
    pub refused: Option<String>,
    pub stale: Option<String>,
    pub(crate) shown: Shown,
}

impl Role {
    fn same(&self, other: &Role) -> bool {
        match (self, other) {
            (Role::Default { owner: a, .. }, Role::Default { owner: b, .. }) => a == b,
            (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
        }
    }
}

impl DeleteDefault {
    pub(crate) fn shown_name(&self) -> &str {
        &self.shown.facts.name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    at: Revision,
    facts: Facts,
    changes: u32,
    pressed_at: Option<u32>,
}

pub(crate) fn owner_of_default(store: &Store, d: Obj) -> Option<String> {
    let refused = archforge_diagram::defaults::diagram_removal_problem(store, d, "diagram", |_| false)?;
    match refused.reason? {
        Reason::DefaultDiagramOf { package, fault: None, .. } => Some(package.into()),
        _ => None,
    }
}

pub fn open(shell: &mut Shell, id: Uuid) {
    let uis = shell.notation_uis;
    let Some((at, facts)) = shell.session.as_ref().and_then(|s| Some((s.token(), facts(s.doc(), uis, id)?))) else { return };
    let create = facts.choices.is_empty();
    let shown = Shown { at, facts, changes: 0, pressed_at: None };
    let state = DeleteDefault { diagram: id, replacement: None, create, name: String::new(), opened: true, refused: None, stale: None, shown };
    shell.diagrams.delete = Some(state);
    shell.diagrams.menu = None;
    shell.panels.menu = None;
}

fn close(shell: &mut Shell) {
    shell.diagrams.delete = None;
    if shell.panels.menu == Some(MENU) {
        shell.panels.menu = None;
    }
}

fn confirm_removal(shell: &mut Shell, ui: &egui::Ui, diagram: Uuid, with: Option<(&str, serde_json::Value)>, at: Revision, name: &str) -> bool {
    let revision = json!({ "history": at.history, "revision": at.revision });
    let mut params = json!({ "diagram": diagram.to_string(), "expected_revision": revision });
    if let Some((key, value)) = with {
        params[key] = value;
    }
    let Some(session) = shell.session.as_mut() else { return false };
    match session.execute("diagram.remove", &params) {
        Ok(done) => {
            let shown = shell.canvas.active == Some(diagram);
            let replacement = done.value["replacement"].as_str().and_then(Uuid::parse).filter(|_| shown);
            if let Some(r) = replacement {
                crate::canvas::open_in_place_of(shell, diagram, r);
            }
            crate::diagrams::deleted(shell, name);
            close(shell);
            if let Some(f) = ui.memory(|m| m.focused()) {
                ui.memory_mut(|m| m.surrender_focus(f));
            }
            if replacement.is_some() && shell.canvas.active == replacement {
                crate::canvas::used(shell);
            }
            false
        }
        Err(e) => {
            let stale = matches!(&e, EngineError::Failed { error, .. } if matches!(error.reason, Some(Reason::StaleRevision { .. })));
            let words = crate::panels::refusal(shell.notation_uis, &e);
            if let Some(state) = shell.diagrams.delete.as_mut() {
                state.refused = Some(words);
            }
            stale
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    Default { owner: Option<Uuid>, name: String },
    Plain,
    Kept(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Facts {
    name: String,
    role: Role,
    choices: Vec<(Uuid, String)>,
}

fn facts(store: &Store, uis: &[&'static dyn NotationUi], id: Uuid) -> Option<Facts> {
    let d = store.by_uuid(id).filter(|d| store.is_alive(*d) && store.class_of(*d).ok() == Some(DIAGRAM))?;
    let role = match owner_of_default(store, d) {
        Some(name) => {
            let element = store.get(d, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref());
            Role::Default { owner: element.and_then(|o| store.uuid(o).ok()), name }
        }
        None => crate::diagrams::kept_because(uis, store, d).map_or(Role::Plain, Role::Kept),
    };
    let replacements = if matches!(role, Role::Default { .. }) { archforge_diagram::defaults::replacements(store, d) } else { Vec::new() };
    let choices = replacements.into_iter().filter_map(|r| Some((store.uuid(r).ok()?, subject_name(store, r)))).collect();
    Some(Facts { name: subject_name(store, d), role, choices })
}

pub(crate) fn dialog(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette) {
    let Some(open) = shell.diagrams.delete.clone() else {
        if shell.panels.menu == Some(MENU) {
            shell.panels.menu = None;
        }
        return;
    };
    let uis = shell.notation_uis;
    let read = shell.session.as_ref().filter(|_| !shell.looking_only()).map(|s| (s.token(), facts(s.doc(), uis, open.diagram)));
    let Some((at, read)) = read else {
        close(shell);
        return;
    };
    let Some(facts) = read else {
        crate::diagrams::already_deleted(&mut shell.diagrams);
        close(shell);
        return;
    };
    let was = &open.shown.facts;
    let moved = !facts.role.same(&was.role);
    let gone = open.replacement.filter(|r| !open.create && !facts.choices.iter().any(|(id, _)| id == r));
    let stale = match (&facts.role, moved, gone) {
        (Role::Default { name: owner, .. }, true, _) => {
            let words = [("diagram", facts.name.as_str()), ("owner", owner.as_str())];
            Some(fmt(&tr("{diagram} is now the default diagram of {owner}. Check its replacement before confirming."), &words))
        }
        (Role::Default { .. }, false, Some(r)) => {
            let name = was.choices.iter().find(|(id, _)| *id == r).map_or("", |(_, n)| n.as_str());
            Some(fmt(&tr("{name} is no longer available. Choose another owned diagram or create an empty replacement."), &[("name", name)]))
        }
        _ => None,
    };
    let changed = moved || gone.is_some();
    let listed = |f: &Facts| f.choices.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    let replacing = matches!(facts.role, Role::Default { .. });
    let dismissed = shell.panels.menu == Some(MENU) && (listed(&facts) != listed(was) || !replacing);
    if dismissed {
        shell.panels.menu = None;
    }
    let seen = open.shown.at;
    if let Some(state) = shell.diagrams.delete.as_mut() {
        if gone.is_some() {
            state.replacement = None;
        }
        if changed {
            (state.stale, state.refused, state.opened) = (stale, None, false);
        }
        let changes = state.shown.changes.wrapping_add(u32::from(changed));
        state.shown = Shown { at, facts: facts.clone(), changes, pressed_at: state.shown.pressed_at };
    }
    if changed {
        let to = if matches!(facts.role, Role::Default { .. }) { "replacement" } else { "cancel" };
        ui.memory_mut(|m| m.request_focus(widgets::egui_id(&format!("{ID}.{to}"))));
        ui.input_mut(|i| [Key::Enter, Key::Space].map(|k| i.consume_key(Modifiers::NONE, k)));
    }
    let chosen = shell.diagrams.delete.as_ref().and_then(|d| d.replacement).and_then(|r| facts.choices.iter().position(|(id, _)| *id == r));
    let chosen = chosen.filter(|_| !open.create);
    let window = ui.ctx().content_rect();
    let p = *p;
    let title = fmt(&tr("Delete {name}?"), &[("name", facts.name.as_str())]);
    let area = egui::Area::new(widgets::egui_id(ID)).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        let paint = ui.painter().clone();
        paint.rect_filled(window, 0.0, p.scrim);
        let veil = widgets::egui_id(&format!("{ID}.veil"));
        archforge_shell_api::dialog::drawn(ui.ctx(), veil);
        let veil = widgets::catch(ui, window, veil);
        body(shell, ui, &p, &paint, window, &facts, chosen, &veil, (seen, changed));
        ui.expand_to_include_rect(window);
    });
}

#[allow(clippy::too_many_arguments, reason = "the card is drawn from the facts read once, into the layer the dialog opened")]
fn body(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    window: Rect,
    facts: &Facts,
    chosen: Option<usize>,
    veil: &egui::Response,
    confirm: (Revision, bool),
) {
    let menu_open = shell.panels.menu == Some(MENU);
    let width = WIDTH.min((window.width() - 32.0).max(240.0));
    let inner = Some(width - 2.0 * INSET);
    let name = [("name", facts.name.as_str())];
    let title = fmt(&tr("Delete {name}?"), &name);
    let heading = ux::galley_rows(paint, &title, types::CARD_TITLE, p.text, inner, ROWS);
    let (of_text, stays) = match &facts.role {
        Role::Default { name: owner, .. } => {
            let owner = [("owner", owner.as_str())];
            let stays = tr("Choose its replacement before deleting it. {owner} and its model elements stay.");
            (fmt(&tr("This is the default diagram of {owner}."), &owner), fmt(&stays, &owner))
        }
        Role::Plain => (
            fmt(&tr("{name} is no longer the default diagram of any element. It can be deleted without a replacement."), &name),
            tr("The model elements it shows stay."),
        ),
        Role::Kept(_) => (fmt(&tr("{name} can no longer be deleted here."), &name), tr("The model elements it shows stay.")),
    };
    let of = ux::galley_rows(paint, &of_text, types::UI, p.text, inner, ROWS);
    let stays = ux::galley_rows(paint, &stays, types::SMALL, p.text_secondary, inner, ROWS);
    let replacing = matches!(facts.role, Role::Default { .. });
    let creating = replacing && shell.diagrams.delete.as_ref().is_some_and(|d| d.create);
    let new_name = shell.diagrams.delete.as_ref().map(|d| d.name.trim().to_string()).filter(|_| creating);
    let replacement = chosen.and_then(|i| facts.choices.get(i));
    let (line, part, off) = match (&facts.role, new_name.as_deref(), replacement) {
        (Role::Plain, ..) => (fmt(&tr("{name} will be deleted."), &name), "preview", false),
        (Role::Kept(why), ..) => (why.clone(), "reason", true),
        (Role::Default { .. }, Some(""), _) => (tr("Enter a name for the replacement diagram."), "reason", true),
        (Role::Default { name: owner, .. }, Some(n), _) => {
            let words = [("name", n), ("owner", owner.as_str()), ("diagram", facts.name.as_str())];
            (fmt(&tr("A new diagram {name} becomes the default diagram of {owner}. {diagram} will be deleted."), &words), "preview", false)
        }
        (Role::Default { .. }, None, None) => (tr("Choose the diagram that takes its place."), "reason", true),
        (Role::Default { name: owner, .. }, None, Some((_, r))) => {
            let words = [("replacement", r.as_str()), ("owner", owner.as_str()), ("diagram", facts.name.as_str())];
            (fmt(&tr("{replacement} becomes the default diagram of {owner}. {diagram} will be deleted."), &words), "preview", false)
        }
    };
    let stale = shell.diagrams.delete.as_ref().and_then(|d| d.stale.clone());
    let (line, stale) = match stale {
        Some(s) if off => (s, None),
        s => (line, s),
    };
    let ink = if off { p.text_secondary } else { p.text };
    let reason = ux::galley_rows(paint, &line, types::CAPTION, ink, inner, ROWS);
    let refused = shell.diagrams.delete.as_ref().and_then(|d| d.refused.clone()).or(stale);
    let refusal = refused.as_ref().map(|r| ux::galley_rows(paint, r, types::CAPTION, p.amber, inner.map(|w| w - 20.0), ROWS));
    let refusal_height = refusal.as_ref().map_or(0.0, |r| r.size().y + 12.0 + 12.0);
    let undo = match replacing {
        true => fmt(&tr("Replacement and deletion are one action. Undo restores {name} and its default."), &name),
        false => fmt(&tr("Undo restores {name}."), &name),
    };
    let undo = ux::galley_rows(paint, &undo, types::SMALL, p.text_secondary, inner, ROWS);
    let select = format!("{ID}.replacement");
    let (new_name_id, cancel_id, confirm_id) = (format!("{ID}.newName"), format!("{ID}.cancel"), format!("{ID}.confirm"));
    let stops = [replacing.then_some(&select), creating.then_some(&new_name_id), Some(&cancel_id), (!off).then_some(&confirm_id)];
    let stops: Vec<egui::Id> = stops.into_iter().flatten().map(|id| widgets::egui_id(id)).collect();
    let pending = replacing && shell.diagrams.delete.as_ref().is_some_and(|d| d.opened);
    keep_keyboard(shell, ui, &stops, pending);
    let select_at = INSET + heading.size().y + 12.0 + of.size().y + 16.0 + stays.size().y + 24.0;
    let name_at = select_at + 17.0 + 28.0 + 16.0;
    let reason_at = select_at + if replacing { 17.0 + 28.0 + 8.0 } else { 0.0 } + if creating { NAME_BLOCK } else { 0.0 };
    let undo_at = reason_at + reason.size().y + refusal_height + 20.0;
    let content = undo_at + undo.size().y;
    let height = content + 24.0 + BUTTON + INSET;
    let dialog = Rect::from_center_size(window.center(), vec2(width, height.min(window.height() - 16.0)));
    ux::shadow(paint, dialog, 10.0, p.shadow);
    paint.rect_filled(dialog, 10.0, p.surface);
    paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    let body = Rect::from_min_max(dialog.min, pos2(dialog.right(), dialog.bottom() - INSET - BUTTON - 24.0));
    let mut card = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    card.set_clip_rect(body.intersect(ui.clip_rect()));
    card.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    let mut field = Rect::NOTHING;
    let scroll = egui::ScrollArea::vertical().id_salt(widgets::egui_id(&format!("{ID}.body"))).auto_shrink([false, false]);
    scroll.show_viewport(&mut card, |ui, viewport| {
        let top = body.min - viewport.min.to_vec2();
        let paint = ui.painter().clone();
        let at = |y: f32| top + vec2(INSET, y);
        let drawn = Rect::from_min_size(at(INSET), heading.size());
        paint.galley(drawn.min, heading, p.text.into());
        ui.interact(drawn, widgets::egui_id(&format!("{ID}.title")), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title.as_str()));
        let of_at = INSET + drawn.height() + 12.0;
        let stays_at = of_at + of.size().y + 16.0;
        let of_area = Rect::from_min_size(at(of_at), of.size());
        paint.galley(of_area.min, of, p.text.into());
        if !replacing {
            widgets::announce(ui, &mut shell.registry, &format!("{ID}.state"), of_area, &of_text);
        }
        paint.galley(at(stays_at), stays, p.text_secondary.into());
        let inner_w = width - 2.0 * INSET;
        if replacing {
            let value = match chosen.and_then(|i| facts.choices.get(i)) {
                _ if creating => tr("Create empty replacement…"),
                Some((_, n)) => n.clone(),
                None => tr("Choose a diagram"),
            };
            let label = tr("Replacement");
            field = shell.cx(|cx| archforge_shell_api::panels::select_field_cx(cx, ui, p, at(select_at), inner_w, &select, &label, &value, MENU));
            if menu_open || ui.memory(|m| m.has_focus(widgets::egui_id(&select))) {
                paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
            }
            ui.ctx().accesskit_node_builder(widgets::egui_id(&select), |node| {
                node.set_expanded(menu_open);
            });
            let take = shell.diagrams.delete.as_mut().is_some_and(|d| std::mem::take(&mut d.opened));
            if take && !creating {
                ui.memory_mut(|m| m.request_focus(widgets::egui_id(&select)));
            }
            if creating {
                new_name_field(shell, ui, p, at(name_at), inner_w, take);
            }
        }
        let reason_area = Rect::from_min_size(at(reason_at), reason.size());
        paint.galley(reason_area.min, reason, ink.into());
        widgets::announce(ui, &mut shell.registry, &format!("{ID}.{part}"), reason_area, &line);
        if let (Some(galley), Some(words)) = (refusal, refused.as_deref()) {
            let r = Rect::from_min_size(at(reason_at + reason_area.height() + 12.0), vec2(inner_w, galley.size().y + 12.0));
            paint.rect_filled(r, 6.0, p.amber_tint);
            paint.galley(r.min + vec2(10.0, 6.0), galley, p.amber.into());
            widgets::announce(ui, &mut shell.registry, &format!("{ID}.refusal"), r, words);
        }
        paint.galley(at(undo_at), undo, p.text_secondary.into());
        ui.allocate_rect(Rect::from_min_size(ui.max_rect().min, vec2(width, content)), Sense::hover());
    });
    let y = dialog.bottom() - INSET - BUTTON;
    let confirm_at = Rect::from_min_size(pos2(dialog.right() - INSET - BUTTON, y), Vec2::splat(BUTTON));
    let cancel = confirm_at.translate(vec2(-(BUTTON + 16.0), 0.0));
    let cancelled = icon_button(shell, ui, p, paint, cancel, &cancel_id, &icons::CLOSE, &tr("Cancel deletion"), None);
    let confirm_name = if replacing { tr("Replace default and delete diagram") } else { tr("Delete diagram") };
    let (seen, settling) = confirm;
    let confirm_key = widgets::egui_id(&confirm_id);
    let focused = ui.memory(|m| m.has_focus(confirm_key));
    let began = ui.input(|i| {
        let pointer = |e: &egui::Event| {
            matches!(e, egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, .. } if confirm_at.contains(*pos))
        };
        let key = |e: &egui::Event| matches!(e, egui::Event::Key { key: Key::Enter | Key::Space, pressed: true, repeat: false, .. });
        i.events.iter().any(pointer) || (focused && i.events.iter().any(key)) || i.has_accesskit_action_request(confirm_key, egui::accesskit::Action::Click)
    });
    if let Some(state) = shell.diagrams.delete.as_mut()
        && began
        && !settling
    {
        state.shown.pressed_at = Some(state.shown.changes);
    }
    let current = shell.diagrams.delete.as_ref().is_some_and(|d| d.shown.pressed_at == Some(d.shown.changes));
    let confirmed = icon_button(shell, ui, p, paint, confirm_at, &confirm_id, &icons::TICK, &confirm_name, off.then_some(line.as_str()));
    if shell.panels.menu == Some(MENU) && replacing {
        let mut items: Vec<String> = facts.choices.iter().map(|(_, n)| n.clone()).collect();
        items.push(tr("Create empty replacement…"));
        if let Some(i) = crate::panels::menu(shell, ui, p, field, &select, &items)
            && let Some(state) = shell.diagrams.delete.as_mut()
        {
            let picked = facts.choices.get(i).map(|(id, _)| *id);
            if picked != state.replacement || state.create != picked.is_none() {
                (state.refused, state.stale) = (None, None);
            }
            state.opened = picked.is_none();
            (state.replacement, state.create) = (picked, picked.is_none());
            ui.ctx().request_repaint();
        }
    }
    let d = shell.diagrams.delete.as_ref().map(|d| d.diagram);
    let with = match (&facts.role, new_name, replacement) {
        (Role::Plain, ..) => Some(None),
        (Role::Default { .. }, Some(n), _) => Some(Some(("create_replacement", json!({ "name": n })))),
        (Role::Default { .. }, None, Some((r, _))) => Some(Some(("replacement_diagram", json!(r.to_string())))),
        _ => None,
    };
    if confirmed
        && current
        && let (Some(with), Some(d)) = (with, d)
    {
        if confirm_removal(shell, ui, d, with, seen, &facts.name) && replacing {
            ui.memory_mut(|m| m.request_focus(widgets::egui_id(&select)));
        }
        ui.ctx().request_repaint();
    }
    let escape = !menu_open && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let outside = veil.clicked() && !menu_open && !ui.input(|i| i.pointer.interact_pos()).is_some_and(|at| dialog.contains(at));
    if cancelled || escape || outside {
        let row = shell.diagrams.delete.as_ref().map(|d| widgets::egui_id(&format!("workspace.diagrams.row.{}", d.diagram)));
        close(shell);
        if let Some(row) = row {
            ui.memory_mut(|m| m.request_focus(row));
        }
    }
}

fn keep_keyboard(shell: &mut Shell, ui: &egui::Ui, stops: &[egui::Id], pending: bool) {
    if !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return;
    }
    let menu_open = shell.panels.menu == Some(MENU);
    let n = stops.len();
    let forward = ui.input_mut(|i| {
        if i.consume_key(Modifiers::SHIFT, Key::Tab) {
            Some(false)
        } else if i.consume_key(Modifiers::NONE, Key::Tab) {
            Some(true)
        } else {
            None
        }
    });
    ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    let focused = ui.memory(|m| m.focused());
    let at = if menu_open { Some(0) } else { stops.iter().position(|s| Some(*s) == focused) };
    if let Some(forward) = forward {
        if menu_open {
            shell.panels.menu = None;
        }
        let next = match (at, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        ui.memory_mut(|m| m.request_focus(stops[next]));
    } else if menu_open {
        if let Some(f) = focused {
            ui.memory_mut(|m| m.surrender_focus(f));
        }
    } else if at.is_none() && !pending {
        ui.memory_mut(|m| m.request_focus(stops[0]));
    }
}

fn new_name_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, take: bool) {
    let Some(mut name) = shell.diagrams.delete.as_ref().map(|d| d.name.clone()) else { return };
    let id = format!("{ID}.newName");
    let out = crate::panels::edit_field(shell, ui, p, at, width, &id, &tr("New diagram name"), &mut name, MAX_NAME, take, false);
    if out == crate::panels::FieldOut::Commit {
        ui.memory_mut(|m| m.request_focus(widgets::egui_id(&id)));
    }
    if let Some(state) = shell.diagrams.delete.as_mut()
        && state.name != name
    {
        state.name = name;
        (state.refused, state.stale) = (None, None);
    }
}

#[allow(clippy::too_many_arguments, reason = "a button is drawn at its place with its id, icon, words and state")]
fn icon_button(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    b: Rect,
    id: &str,
    icon: &ux::Icon,
    name: &str,
    off: Option<&str>,
) -> bool {
    widgets::record_visible(ui, &mut shell.registry, id, "button", b);
    let resp = ui.interact(b, widgets::egui_id(id), if off.is_none() { Sense::click() } else { Sense::hover() });
    ui.ctx().accesskit_node_builder(widgets::egui_id(id), |node| {
        node.set_role(egui::accesskit::Role::Button);
        node.set_label(name);
        if let Some(why) = off {
            node.set_disabled();
            node.set_description(why);
        }
    });
    let ink = match off {
        None => {
            paint.rect_filled(b, 6.0, p.surface);
            paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
            p.text
        }
        Some(_) => {
            paint.rect_filled(b, 6.0, p.field);
            p.text_muted
        }
    };
    ux::icon_in(paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), icon, ink);
    if resp.has_focus() {
        paint.rect_stroke(b.expand(2.0), 8.0, Stroke::new(2.0, p.focus), StrokeKind::Outside);
    }
    let resp = if off.is_none() { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    resp.on_hover_text(name).clicked()
}
