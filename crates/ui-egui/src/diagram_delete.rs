//! The default-deletion dialog (AR-646; the design's "Default deletion transaction and
//! interaction" and its frames D2 and D5): Delete on a diagram that is its own element's default,
//! by the row's key or its menu, opens it over the window in place of deleting. It names the
//! diagram and the element it is the default of, says that the model elements stay and that Undo
//! restores the diagram, and offers the diagrams that may take its place, the ones `diagram.remove`
//! takes ([`archforge_diagram::defaults::replacements`]). Replace default and delete diagram stays
//! off, its reason in text under the choice; Cancel deletion, Escape and a click on the veil close
//! the dialog and write nothing. It names no notation: the owner by its name alone.

use archforge_diagram::DIAGRAM;
use archforge_engine::Reason;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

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

/// The open dialog: the default it deletes, the replacement chosen, and whether the choice has yet
/// to take the keyboard, as it does once when the dialog opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteDefault {
    pub diagram: Uuid,
    pub replacement: Option<Uuid>,
    pub opened: bool,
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
    shell.diagrams.delete = Some(DeleteDefault { diagram: id, replacement: None, opened: true });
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
    let chosen = open.replacement.and_then(|r| facts.choices.iter().position(|(id, _)| *id == r));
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
    });
}

/// The dialog's card in `window`: the question naming the diagram, whose default it is, what stays,
/// the replacement select with Confirm's reason under it, what Undo does, then Cancel deletion and
/// Replace default and delete diagram, off. Cancel, Escape with no menu open and a click on `veil`
/// outside the card close it.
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
    let why = match (facts.choices.is_empty(), chosen) {
        (true, _) => fmt(&tr("{owner} has no other diagram of this kind to take its place."), &owner),
        (false, None) => tr("Choose the diagram that takes its place."),
        (false, Some(_)) => tr("Not available yet"),
    };
    let reason = ux::galley_rows(paint, &why, types::CAPTION, p.text_secondary, inner, ROWS);
    let undo = fmt(&tr("Replacement and deletion are one action. Undo restores {name} and its default."), &name);
    let undo = ux::galley_rows(paint, &undo, types::SMALL, p.text_secondary, inner, ROWS);
    // The card's rows from its top: each block and the gap after it.
    let select_at = INSET + heading.size().y + 12.0 + of.size().y + 16.0 + stays.size().y + 24.0;
    let reason_at = select_at + 17.0 + 28.0 + 8.0;
    let undo_at = reason_at + reason.size().y + 20.0;
    let height = undo_at + undo.size().y + 24.0 + BUTTON + INSET;
    let dialog = Rect::from_center_size(window.center(), vec2(width, height.min(window.height() - 16.0)));
    ux::shadow(paint, dialog, 10.0, p.shadow);
    paint.rect_filled(dialog, 10.0, p.surface);
    paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    let at = |y: f32| dialog.min + vec2(INSET, y);
    let drawn = Rect::from_min_size(at(INSET), heading.size());
    paint.galley(drawn.min, heading, p.text.into());
    ui.interact(drawn, widgets::egui_id(&format!("{ID}.title")), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title.as_str()));
    let of_at = INSET + drawn.height() + 12.0;
    let stays_at = of_at + of.size().y + 16.0;
    paint.galley(at(of_at), of, p.text.into());
    paint.galley(at(stays_at), stays, p.text_secondary.into());
    // The replacement: the diagrams that may take its place, by name.
    let select = format!("{ID}.replacement");
    let value = match (facts.choices.is_empty(), chosen.and_then(|i| facts.choices.get(i))) {
        (true, _) => tr("None available"),
        (false, Some((_, n))) => n.clone(),
        (false, None) => tr("Choose a diagram"),
    };
    let label = tr("Replacement");
    let field =
        shell.cx(|cx| archforge_shell_api::panels::select_field_cx(cx, ui, p, at(select_at), width - 2.0 * INSET, &select, &label, &value, MENU));
    if shell.diagrams.delete.as_ref().is_some_and(|d| d.opened) {
        ui.memory_mut(|m| m.request_focus(widgets::egui_id(&select)));
        if let Some(d) = shell.diagrams.delete.as_mut() {
            d.opened = false;
        }
    }
    let reason_area = Rect::from_min_size(at(reason_at), reason.size());
    paint.galley(reason_area.min, reason, p.text_secondary.into());
    widgets::announce(ui, &mut shell.registry, &format!("{ID}.reason"), reason_area, &why);
    paint.galley(at(undo_at), undo, p.text_secondary.into());
    // Cancel deletion, then Replace default and delete diagram, off, at the card's foot.
    let y = dialog.bottom() - INSET - BUTTON;
    let confirm = Rect::from_min_size(pos2(dialog.right() - INSET - BUTTON, y), Vec2::splat(BUTTON));
    let cancel = confirm.translate(vec2(-(BUTTON + 16.0), 0.0));
    let cancelled = icon_button(shell, ui, p, paint, cancel, &format!("{ID}.cancel"), &icons::CLOSE, &tr("Cancel deletion"), None);
    let confirm_name = tr("Replace default and delete diagram");
    icon_button(shell, ui, p, paint, confirm, &format!("{ID}.confirm"), &icons::TICK, &confirm_name, Some(&why));
    // The select's menu over the rest; a choice offered with nothing is no menu.
    if shell.panels.menu == Some(MENU) {
        if facts.choices.is_empty() {
            shell.panels.menu = None;
        } else {
            let items: Vec<String> = facts.choices.iter().map(|(_, n)| n.clone()).collect();
            if let Some(i) = crate::panels::menu(shell, ui, p, field, &select, &items)
                && let Some(state) = shell.diagrams.delete.as_mut()
            {
                state.replacement = facts.choices.get(i).map(|(id, _)| *id);
            }
        }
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
