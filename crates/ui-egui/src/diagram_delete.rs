//! The default-deletion dialog (AR-646; the design's "Default deletion transaction and
//! interaction" and its frames D2 and D5): Delete on a diagram that is its own element's default,
//! by the row's key or its menu, opens it over the window in place of deleting. It names the
//! diagram and the element it is the default of, says that the model elements stay and that Undo
//! restores the diagram, and offers the diagrams that may take its place, the ones `diagram.remove`
//! takes ([`archforge_diagram::defaults::replacements`]). Replace default and delete diagram stays
//! off, its reason in text under the choice, until one is chosen; then the line under the choice
//! says what confirming does (AR-648), and Replace default and delete diagram runs `diagram.remove`
//! with the replacement on the revision shown, one undo step: done, the dialog closes and the toast
//! offers Undo; refused, the refusal shows in the dialog, which keeps its choice. The select's last
//! item, Create empty replacement…, and the select itself when no other diagram may take the
//! place, ask for a new empty diagram instead (AR-649): its name is typed in a field under the
//! select, following the New diagram dialog's rules, kept while the choice changes, and Confirm
//! runs `diagram.remove` with `create_replacement`. Cancel deletion, Escape and a click on the veil
//! close the dialog and write nothing. It names no notation: the owner by its name alone.
//!
//! The keyboard stays in it (AR-656): Tab and Shift+Tab go round its own controls alone, the
//! select, the name field when it shows, Cancel deletion and Replace default and delete diagram
//! when it is on; Enter in the select's open menu picks and never confirms, and Escape closes that
//! menu before it closes the dialog. No key reaches the canvas or the Diagrams explorer behind it.

use archforge_diagram::DIAGRAM;
use archforge_engine::Reason;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Key, Modifiers, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

use crate::diagrams::subject_name;
use crate::i18n::{fmt, tr};
use crate::panels::MenuId;
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

/// The dialog's automation ids start with this.
const ID: &str = "workspace.diagrams.delete.default";
/// The replacement select's menu in the shell's one open-menu slot.
const MENU: MenuId = MenuId::shell("diagrams.delete.default.replacement");
/// The design's width of the dialog and its inset.
const WIDTH: f32 = 420.0;
const INSET: f32 = 24.0;
/// An icon button's side.
const BUTTON: f32 = 28.0;
/// The most rows a text of the card wraps to; a name too long for them is cut at their end.
const ROWS: usize = 4;
/// The New diagram dialog's limit on a diagram's name.
const MAX_NAME: usize = archforge_diagram::rules::MAX_NAME;
/// The height the name field adds under the select: the gap, its label and the field.
const NAME_BLOCK: f32 = 16.0 + 17.0 + 28.0;

/// The open dialog: the default it deletes, the replacement chosen, or whether a new empty one is
/// asked for and the name typed for it, kept while the choice changes; whether the keyboard has yet
/// to go to the choice, or to the name once a new diagram is asked for, as it does when the dialog
/// opens and when Create empty replacement… is picked; and the refusal of the last Confirm, until
/// another choice or name is given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteDefault {
    pub diagram: Uuid,
    pub replacement: Option<Uuid>,
    pub create: bool,
    pub name: String,
    pub opened: bool,
    pub refused: Option<String>,
}

/// The name of the element whose default the diagram `d` is, by its own element's binding, when
/// deleting it asks for a replacement; none for any other diagram, a default named by another
/// element's binding among them, which no replacement mends.
pub(crate) fn owner_of_default(store: &Store, d: Obj) -> Option<String> {
    let refused = archforge_diagram::defaults::diagram_removal_problem(store, d, "diagram", |_| false)?;
    match refused.reason? {
        Reason::DefaultDiagramOf { package, fault: None } => Some(package.into()),
        _ => None,
    }
}

/// Opens the dialog on the diagram `id`, nothing chosen yet; an open select's menu closes.
pub fn open(shell: &mut Shell, id: Uuid) {
    let state = DeleteDefault { diagram: id, replacement: None, create: false, name: String::new(), opened: true, refused: None };
    shell.diagrams.delete = Some(state);
    shell.diagrams.menu = None;
    shell.panels.menu = None;
}

/// Closes the dialog with nothing written, and its select's menu with it.
fn close(shell: &mut Shell) {
    shell.diagrams.delete = None;
    if shell.panels.menu == Some(MENU) {
        shell.panels.menu = None;
    }
}

/// Replaces the default `diagram` with the replacement `with`, `diagram.remove`'s key and value for
/// it, and deletes it, one undo step on the revision the session shows: done, the toast says `name`
/// was deleted, with Undo, and the dialog closes on the next frame, its diagram gone; refused, the
/// refusal stays in the dialog with its choice.
fn confirm_removal(shell: &mut Shell, diagram: Uuid, with: (&str, serde_json::Value), name: &str) {
    let Some(at) = shell.session.as_ref().map(|s| s.token()) else { return };
    let revision = json!({ "history": at.history, "revision": at.revision });
    let mut params = json!({ "diagram": diagram.to_string(), "expected_revision": revision });
    params[with.0] = with.1;
    match crate::panels::run(shell, "diagram.remove", params) {
        Ok(_) => crate::diagrams::deleted(shell, name),
        Err(why) => {
            if let Some(state) = shell.diagrams.delete.as_mut() {
                state.refused = Some(why);
            }
        }
    }
}

/// What the dialog shows, read from the store each frame: the diagram's name, its owner's, and the
/// diagrams that may replace it with their names.
struct Facts {
    name: String,
    owner: String,
    choices: Vec<(Uuid, String)>,
}

/// The facts of the dialog on `id`; none once the diagram is gone or no longer asks for a
/// replacement.
fn facts(store: &Store, id: Uuid) -> Option<Facts> {
    let d = store.by_uuid(id).filter(|d| store.is_alive(*d) && store.class_of(*d).ok() == Some(DIAGRAM))?;
    let owner = owner_of_default(store, d)?;
    let replacements = archforge_diagram::defaults::replacements(store, d);
    let choices = replacements.into_iter().filter_map(|r| Some((store.uuid(r).ok()?, subject_name(store, r)))).collect();
    Some(Facts { name: subject_name(store, d), owner, choices })
}

/// Draws the dialog over the window while it is open, on its own layer behind a veil; closes it
/// when its diagram no longer asks for a replacement or a version is being looked at.
pub(crate) fn dialog(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette) {
    let Some(open) = shell.diagrams.delete.clone() else { return };
    let read = shell.session.as_ref().filter(|_| !shell.looking_only()).and_then(|s| facts(s.doc(), open.diagram));
    let Some(facts) = read else {
        close(shell);
        return;
    };
    // A choice that is no longer offered is no choice.
    let chosen = open.replacement.and_then(|r| facts.choices.iter().position(|(id, _)| *id == r)).filter(|_| !open.create);
    if let Some(state) = shell.diagrams.delete.as_mut() {
        state.replacement = chosen.and_then(|i| facts.choices.get(i)).map(|(id, _)| *id);
    }
    let window = ui.ctx().content_rect();
    let p = *p;
    egui::Area::new(widgets::egui_id(ID)).order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        let paint = ui.painter().clone();
        paint.rect_filled(window, 0.0, p.scrim);
        let veil = ui.interact(window, widgets::egui_id(&format!("{ID}.veil")), Sense::click_and_drag());
        body(shell, ui, &p, &paint, window, &facts, chosen, &veil);
        // The layer covers the window, so the wheel over the card reaches the card's body.
        ui.expand_to_include_rect(window);
    });
}

/// The dialog's card in `window`: the question naming the diagram, whose default it is, what stays,
/// the replacement select, the new diagram's name under it when one is asked for, Confirm's reason
/// under them, or what confirming does once a choice or name is given, the last refusal, what Undo
/// does, then Cancel deletion and Replace default and delete diagram, off until then, at its foot;
/// in a window too short for it all, what is above the buttons scrolls, so no text runs under them.
/// Cancel, Escape with no menu open and a click on `veil` outside the card close it.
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
) {
    let menu_open = shell.panels.menu == Some(MENU);
    let width = WIDTH.min((window.width() - 32.0).max(240.0));
    let inner = Some(width - 2.0 * INSET);
    let (name, owner) = ([("name", facts.name.as_str())], [("owner", facts.owner.as_str())]);
    let title = fmt(&tr("Delete {name}?"), &name);
    let heading = ux::galley_rows(paint, &title, types::CARD_TITLE, p.text, inner, ROWS);
    let of = ux::galley_rows(paint, &fmt(&tr("This is the default diagram of {owner}."), &owner), types::UI, p.text, inner, ROWS);
    let stays = fmt(&tr("Choose its replacement before deleting it. {owner} and its model elements stay."), &owner);
    let stays = ux::galley_rows(paint, &stays, types::SMALL, p.text_secondary, inner, ROWS);
    // A new empty diagram is asked for once picked, and at once when no other may take the place.
    let creating = facts.choices.is_empty() || shell.diagrams.delete.as_ref().is_some_and(|d| d.create);
    let new_name = shell.diagrams.delete.as_ref().map(|d| d.name.trim().to_string()).filter(|_| creating);
    // Under the choice: Confirm's reason while it is off, else what confirming does.
    let replacement = chosen.and_then(|i| facts.choices.get(i));
    let (line, part, off) = match (new_name.as_deref(), replacement) {
        (Some(""), _) => (tr("Enter a name for the replacement diagram."), "reason", true),
        (Some(n), _) => {
            let words = [("name", n), ("owner", facts.owner.as_str()), ("diagram", facts.name.as_str())];
            (fmt(&tr("A new diagram {name} becomes the default diagram of {owner}. {diagram} will be deleted."), &words), "preview", false)
        }
        (None, None) => (tr("Choose the diagram that takes its place."), "reason", true),
        (None, Some((_, r))) => {
            let words = [("replacement", r.as_str()), ("owner", facts.owner.as_str()), ("diagram", facts.name.as_str())];
            (fmt(&tr("{replacement} becomes the default diagram of {owner}. {diagram} will be deleted."), &words), "preview", false)
        }
    };
    let ink = if off { p.text_secondary } else { p.text };
    let reason = ux::galley_rows(paint, &line, types::CAPTION, ink, inner, ROWS);
    let refused = shell.diagrams.delete.as_ref().and_then(|d| d.refused.clone());
    let refusal = refused.as_ref().map(|r| ux::galley_rows(paint, r, types::CAPTION, p.amber, inner.map(|w| w - 20.0), ROWS));
    let refusal_height = refusal.as_ref().map_or(0.0, |r| r.size().y + 12.0 + 12.0);
    let undo = fmt(&tr("Replacement and deletion are one action. Undo restores {name} and its default."), &name);
    let undo = ux::galley_rows(paint, &undo, types::SMALL, p.text_secondary, inner, ROWS);
    let select = format!("{ID}.replacement");
    let (new_name_id, cancel_id, confirm_id) = (format!("{ID}.newName"), format!("{ID}.cancel"), format!("{ID}.confirm"));
    let stops = [Some(&select), creating.then_some(&new_name_id), Some(&cancel_id), (!off).then_some(&confirm_id)];
    let stops: Vec<egui::Id> = stops.into_iter().flatten().map(|id| widgets::egui_id(id)).collect();
    let pending = shell.diagrams.delete.as_ref().is_some_and(|d| d.opened);
    keep_keyboard(shell, ui, &stops, pending);
    // The card's rows from its top: each block and the gap after it.
    let select_at = INSET + heading.size().y + 12.0 + of.size().y + 16.0 + stays.size().y + 24.0;
    let name_at = select_at + 17.0 + 28.0 + 16.0;
    let reason_at = select_at + 17.0 + 28.0 + 8.0 + if creating { NAME_BLOCK } else { 0.0 };
    let undo_at = reason_at + reason.size().y + refusal_height + 20.0;
    let content = undo_at + undo.size().y;
    let height = content + 24.0 + BUTTON + INSET;
    let dialog = Rect::from_center_size(window.center(), vec2(width, height.min(window.height() - 16.0)));
    ux::shadow(paint, dialog, 10.0, p.shadow);
    paint.rect_filled(dialog, 10.0, p.surface);
    paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    // Above the buttons, the body: it scrolls when the window is too short to show it all, so no
    // text runs under the buttons.
    let body = Rect::from_min_max(dialog.min, pos2(dialog.right(), dialog.bottom() - INSET - BUTTON - 24.0));
    let mut card = ui.new_child(egui::UiBuilder::new().max_rect(body).layout(egui::Layout::top_down(egui::Align::Min)));
    card.set_clip_rect(body.intersect(ui.clip_rect()));
    card.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    let mut field = Rect::NOTHING;
    let scroll = egui::ScrollArea::vertical().id_salt(widgets::egui_id(&format!("{ID}.body"))).auto_shrink([false, false]);
    scroll.show_viewport(&mut card, |ui, viewport| {
        // From the card's own top, not the scrolled area's, which is rounded to a pixel.
        let top = body.min - viewport.min.to_vec2();
        let paint = ui.painter().clone();
        let at = |y: f32| top + vec2(INSET, y);
        let drawn = Rect::from_min_size(at(INSET), heading.size());
        paint.galley(drawn.min, heading, p.text.into());
        ui.interact(drawn, widgets::egui_id(&format!("{ID}.title")), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title.as_str()));
        let of_at = INSET + drawn.height() + 12.0;
        let stays_at = of_at + of.size().y + 16.0;
        paint.galley(at(of_at), of, p.text.into());
        paint.galley(at(stays_at), stays, p.text_secondary.into());
        // The replacement: the diagrams that may take its place, by name, or a new one.
        let value = match chosen.and_then(|i| facts.choices.get(i)) {
            _ if creating => tr("Create empty replacement…"),
            Some((_, n)) => n.clone(),
            None => tr("Choose a diagram"),
        };
        let label = tr("Replacement");
        let inner_w = width - 2.0 * INSET;
        field = shell.cx(|cx| archforge_shell_api::panels::select_field_cx(cx, ui, p, at(select_at), inner_w, &select, &label, &value, MENU));
        // Ringed while it holds the keyboard or its menu is open, as the shared select is; a combo
        // box to a screen reader, open or shut with its menu.
        if menu_open || ui.memory(|m| m.has_focus(widgets::egui_id(&select))) {
            paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
        }
        ui.ctx().accesskit_node_builder(widgets::egui_id(&select), |node| {
            node.set_role(egui::accesskit::Role::ComboBox);
            node.set_expanded(menu_open);
        });
        let take = shell.diagrams.delete.as_mut().is_some_and(|d| std::mem::take(&mut d.opened));
        if take && !creating {
            ui.memory_mut(|m| m.request_focus(widgets::egui_id(&select)));
        }
        if creating {
            new_name_field(shell, ui, p, at(name_at), inner_w, take);
        }
        let reason_area = Rect::from_min_size(at(reason_at), reason.size());
        paint.galley(reason_area.min, reason, ink.into());
        widgets::announce(ui, &mut shell.registry, &format!("{ID}.{part}"), reason_area, &line);
        // The last Confirm's refusal, on its tint under the line.
        if let (Some(galley), Some(words)) = (refusal, refused.as_deref()) {
            let r = Rect::from_min_size(at(reason_at + reason_area.height() + 12.0), vec2(inner_w, galley.size().y + 12.0));
            paint.rect_filled(r, 6.0, p.amber_tint);
            paint.galley(r.min + vec2(10.0, 6.0), galley, p.amber.into());
            widgets::announce(ui, &mut shell.registry, &format!("{ID}.refusal"), r, words);
        }
        paint.galley(at(undo_at), undo, p.text_secondary.into());
        ui.allocate_rect(Rect::from_min_size(ui.max_rect().min, vec2(width, content)), Sense::hover());
    });
    // Cancel deletion, then Replace default and delete diagram, off until a choice, at the card's foot.
    let y = dialog.bottom() - INSET - BUTTON;
    let confirm = Rect::from_min_size(pos2(dialog.right() - INSET - BUTTON, y), Vec2::splat(BUTTON));
    let cancel = confirm.translate(vec2(-(BUTTON + 16.0), 0.0));
    let cancelled = icon_button(shell, ui, p, paint, cancel, &cancel_id, &icons::CLOSE, &tr("Cancel deletion"), None);
    let confirm_name = tr("Replace default and delete diagram");
    let confirmed = icon_button(shell, ui, p, paint, confirm, &confirm_id, &icons::TICK, &confirm_name, off.then_some(line.as_str()));
    // The select's menu over the rest: the diagrams, then Create empty replacement….
    if shell.panels.menu == Some(MENU) {
        let mut items: Vec<String> = facts.choices.iter().map(|(_, n)| n.clone()).collect();
        items.push(tr("Create empty replacement…"));
        if let Some(i) = crate::panels::menu(shell, ui, p, field, &select, &items)
            && let Some(state) = shell.diagrams.delete.as_mut()
        {
            let picked = facts.choices.get(i).map(|(id, _)| *id);
            // Another choice is another request: the last refusal was not about it.
            if picked != state.replacement || state.create != picked.is_none() {
                state.refused = None;
            }
            // A new diagram's name takes the keyboard, the name typed before kept.
            state.opened = picked.is_none();
            (state.replacement, state.create) = (picked, picked.is_none());
            ui.ctx().request_repaint();
        }
    }
    let d = shell.diagrams.delete.as_ref().map(|d| d.diagram);
    let with = match (new_name, replacement) {
        (Some(n), _) => Some(("create_replacement", json!({ "name": n }))),
        (None, Some((r, _))) => Some(("replacement_diagram", json!(r.to_string()))),
        (None, None) => None,
    };
    if confirmed && let (Some(with), Some(d)) = (with, d) {
        confirm_removal(shell, d, with, &facts.name);
        ui.ctx().request_repaint();
    }
    // Escape closes the open menu first, which takes it itself; then the dialog.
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

/// Keeps the keyboard in the dialog, before any of its controls is drawn: Tab and Shift+Tab go
/// round `stops`, its own controls in order, from the last to the first and back, and close the
/// select's menu, from which they go on as from the select; the toolkit's own Tab and arrow walk,
/// which would reach the controls behind the dialog, goes nowhere. While the menu is open no
/// control holds the keyboard, so Enter reaches the menu alone and never Confirm. Once it is shut,
/// a keyboard left nowhere, as Escape leaves it, or behind the dialog comes back to the select,
/// unless `pending` says the dialog is about to place it itself.
fn keep_keyboard(shell: &mut Shell, ui: &egui::Ui, stops: &[egui::Id], pending: bool) {
    let menu_open = shell.panels.menu == Some(MENU);
    let n = stops.len();
    // Shift+Tab first: Tab alone would match it too, as the toolkit ignores Shift unless asked.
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

/// The new empty diagram's name at `at`, `width` wide, the New diagram dialog's field: up to its
/// limit, the keys its own, the arrows and Enter among them, which keep it; taking the keyboard
/// when `take` says so. A changed name is another request: the last refusal was not about it.
fn new_name_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, take: bool) {
    let Some(mut name) = shell.diagrams.delete.as_ref().map(|d| d.name.clone()) else { return };
    let id = format!("{ID}.newName");
    let out = crate::panels::edit_field(shell, ui, p, at, width, &id, &tr("New diagram name"), &mut name, MAX_NAME, take, false);
    // Enter, which a one-line field gives the keyboard up on, leaves it where it is.
    if out == crate::panels::FieldOut::Commit {
        ui.memory_mut(|m| m.request_focus(widgets::egui_id(&id)));
    }
    if let Some(state) = shell.diagrams.delete.as_mut()
        && state.name != name
    {
        state.name = name;
        state.refused = None;
    }
}

/// An icon button of the card in `b`, its words `name` as its tooltip and accessible name: quiet
/// and bordered, or, when `off` says why, muted, unavailable to a screen reader with the reason as
/// its description, and taking no click; gives whether it was clicked.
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
