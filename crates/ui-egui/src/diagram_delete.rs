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
//!
//! Its facts are read again each frame and at Confirm (AR-652), the design's point 4: what changed
//! since the frame the user confirmed on keeps the dialog open and is said in it, never another
//! diagram deleted nor a replacement chosen in silence. A replacement gone is cleared, with why; an
//! owner changed refreshes the heading and the choices, with why; a diagram no longer anyone's
//! default is offered for deletion without a replacement, by plain `diagram.remove`, and one another
//! element's binding now keeps says why, Confirm off. The keyboard goes back to the select, and the
//! name typed stays. Confirm sends the revision of the frame the user saw, so a change in between
//! is refused by the engine and handled alike. A diagram deleted by another hand closes the dialog,
//! a notice under the tree saying so ([`crate::diagrams::retain_valid`]).
//!
//! Deleting the diagram shown hands its tab to the replacement (AR-654): one already open is shown
//! where it is, one not open takes the deleted tab's place in the strip, with no way back, as any
//! tab opened anew; its canvas takes the keys. Deleting another diagram leaves the tabs and the
//! selection as they were. Either way the dialog lets go of the keyboard, so ⌘Z undoes the step at
//! once; Undo brings the diagram back without opening it.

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
/// asked for and the name typed for it, kept while the choice changes and the facts refresh; whether
/// the keyboard has yet to go to the choice, or to the name once a new diagram is asked for, as it
/// does when the dialog opens and when Create empty replacement… is picked; the refusal of the last
/// Confirm and what changed while it was open (AR-652), until another choice or name is given; and
/// what it last showed.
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
    /// Whether `other` is the same: the default of the same element, whatever its name says, as an
    /// element renamed is no other (AR-652); no default, or kept, whatever the reason's words.
    fn same(&self, other: &Role) -> bool {
        match (self, other) {
            (Role::Default { owner: a, .. }, Role::Default { owner: b, .. }) => a == b,
            (a, b) => std::mem::discriminant(a) == std::mem::discriminant(b),
        }
    }
}

impl DeleteDefault {
    /// The diagram's name as the dialog last showed it, which stays once the diagram is gone.
    pub(crate) fn shown_name(&self) -> &str {
        &self.shown.facts.name
    }
}

/// What the dialog last drew and the revision it was read on, which Confirm sends: a change made
/// after the user saw it is refused by the engine; and whether a press on Confirm began on what it
/// shows now (AR-652).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shown {
    at: Revision,
    facts: Facts,
    /// How many times the facts changed while the dialog was open, and the count a press on
    /// Confirm began at: only a press begun on the facts shown now confirms (AR-652).
    changes: u32,
    pressed_at: Option<u32>,
}

/// The name of the element whose default the diagram `d` is, by its own element's binding, when
/// deleting it asks for a replacement; none for any other diagram, a default named by another
/// element's binding among them, which no replacement mends.
pub(crate) fn owner_of_default(store: &Store, d: Obj) -> Option<String> {
    let refused = archforge_diagram::defaults::diagram_removal_problem(store, d, "diagram", |_| false)?;
    match refused.reason? {
        Reason::DefaultDiagramOf { package, fault: None, .. } => Some(package.into()),
        _ => None,
    }
}

/// Opens the dialog on the diagram `id`, nothing chosen yet; an open select's menu closes. Nothing
/// opens on a diagram the open project does not hold.
pub fn open(shell: &mut Shell, id: Uuid) {
    let uis = shell.notation_uis;
    let Some((at, facts)) = shell.session.as_ref().and_then(|s| Some((s.token(), facts(s.doc(), uis, id)?))) else { return };
    // With no other diagram to take its place, a new one is asked for at once; only as it opens, so
    // the choices going later never asks for one in the user's stead (AR-652).
    let create = facts.choices.is_empty();
    let shown = Shown { at, facts, changes: 0, pressed_at: None };
    let state = DeleteDefault { diagram: id, replacement: None, create, name: String::new(), opened: true, refused: None, stale: None, shown };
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

/// Deletes the diagram `diagram`, with the replacement `with`, `diagram.remove`'s key and value for
/// it, when it is a default, as one undo step on the revision `at` the dialog showed: done, the
/// toast says `name` was deleted, with Undo, and the dialog closes; refused, the refusal stays in
/// the dialog with its choice. Gives whether the refusal is the engine's for a model changed since
/// `at`, which sends the keyboard back to the choice (AR-652).
///
/// Done on the diagram shown, its replacement opens in its tab's place, or is shown where it is
/// already open, and its canvas takes the keys (AR-654); else the tabs and the selection stay. Either
/// way the dialog lets go of the keyboard, so the model's Undo reaches the step at once.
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
            // The dialog lets go of the keyboard, so the model's Undo is at hand at once.
            if let Some(f) = ui.memory(|m| m.focused()) {
                ui.memory_mut(|m| m.surrender_focus(f));
            }
            if replacement.is_some() && shell.canvas.active == replacement {
                (shell.canvas.focused, shell.explorer.focused) = (true, false);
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

/// What the diagram is to the dialog: the default of the element `owner`, said by its `name`, whose
/// replacement it asks for; no element's default any longer, deleted without one; or kept by another element's binding
/// that now names it, for the reason given, which no replacement mends.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Role {
    Default { owner: Option<Uuid>, name: String },
    Plain,
    Kept(String),
}

/// What the dialog shows, read from the store each frame: the diagram's name, what it is, and the
/// diagrams that may replace it with their names.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Facts {
    name: String,
    role: Role,
    choices: Vec<(Uuid, String)>,
}

/// The facts of the dialog on `id`, a refusal said as the notations of `uis` say it; none once the
/// diagram is gone.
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

/// Draws the dialog over the window while it is open, on its own layer behind a veil, from facts
/// read again: what changed since the last frame keeps it open and is said in it, the keyboard back
/// on the select (AR-652). It closes when a version is being looked at, and when its diagram is
/// gone, with a notice under the tree.
pub(crate) fn dialog(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette) {
    let Some(open) = shell.diagrams.delete.clone() else {
        // Closed elsewhere, its diagram gone, it leaves no menu of its own open.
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
    // A choice that is no longer offered is no choice, and the dialog says so.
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
    // An open menu of other rows than those shown now goes, a pick pending in it with it, as does one
    // whose select is no longer drawn: a row no longer drawn takes no click.
    let listed = |f: &Facts| f.choices.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    let replacing = matches!(facts.role, Role::Default { .. });
    let dismissed = shell.panels.menu == Some(MENU) && (listed(&facts) != listed(was) || !replacing);
    if dismissed {
        shell.panels.menu = None;
    }
    // Confirm sends the revision of the frame the user saw; this frame's is kept for the next.
    let seen = open.shown.at;
    if let Some(state) = shell.diagrams.delete.as_mut() {
        if gone.is_some() {
            state.replacement = None;
        }
        // What changed takes the keyboard from any field about to take it.
        if changed {
            (state.stale, state.refused, state.opened) = (stale, None, false);
        }
        let changes = state.shown.changes.wrapping_add(u32::from(changed));
        state.shown = Shown { at, facts: facts.clone(), changes, pressed_at: state.shown.pressed_at };
    }
    // The keyboard goes back to the choice, or with none to make to Cancel deletion; Enter or Space
    // pressed for what was shown presses nothing of what is shown now.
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
        // Not modal: the dialog takes Tab round its own controls and gives the row behind it the
        // keyboard back itself (AR-656).
        let veil = widgets::catch(ui, window, widgets::egui_id(&format!("{ID}.veil")));
        body(shell, ui, &p, &paint, window, &facts, chosen, &veil, (seen, changed));
        // The layer covers the window, so the wheel over the card reaches the card's body.
        ui.expand_to_include_rect(window);
    });
}

/// The dialog's card in `window`: the question naming the diagram, whose default it is, what stays,
/// the replacement select, the new diagram's name under it when one is asked for, Confirm's reason
/// under them, or what confirming does once a choice or name is given, the last refusal, what Undo
/// does, then Cancel deletion and Replace default and delete diagram, off until then, at its foot;
/// in a window too short for it all, what is above the buttons scrolls, so no text runs under them.
/// Cancel, Escape with no menu open and a click on `veil` outside the card close it. A diagram no
/// longer anyone's default shows no select and Delete diagram deletes it alone; one another
/// element's binding keeps says why, Delete diagram off (AR-652). `confirm` holds the revision
/// Confirm sends and whether the facts changed in this frame, in which no press on Confirm begins;
/// a click on it confirms only when its press began on the facts shown now.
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
    // A new empty diagram is asked for once picked, as it is when the dialog opens with no other.
    let creating = replacing && shell.diagrams.delete.as_ref().is_some_and(|d| d.create);
    let new_name = shell.diagrams.delete.as_ref().map(|d| d.name.trim().to_string()).filter(|_| creating);
    // Under the choice: Confirm's reason while it is off, else what confirming does.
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
    // What changed while the dialog was open: Confirm's reason while it is off, as the design's
    // replacement no longer available says it, else on its tint under what confirming does.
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
    // The card's rows from its top: each block and the gap after it.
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
        let of_area = Rect::from_min_size(at(of_at), of.size());
        paint.galley(of_area.min, of, p.text.into());
        // No longer a default to replace: said to a screen reader as it changes.
        if !replacing {
            widgets::announce(ui, &mut shell.registry, &format!("{ID}.state"), of_area, &of_text);
        }
        paint.galley(at(stays_at), stays, p.text_secondary.into());
        let inner_w = width - 2.0 * INSET;
        if replacing {
            // The replacement: the diagrams that may take its place, by name, or a new one.
            let value = match chosen.and_then(|i| facts.choices.get(i)) {
                _ if creating => tr("Create empty replacement…"),
                Some((_, n)) => n.clone(),
                None => tr("Choose a diagram"),
            };
            let label = tr("Replacement");
            field = shell.cx(|cx| archforge_shell_api::panels::select_field_cx(cx, ui, p, at(select_at), inner_w, &select, &label, &value, MENU));
            // Ringed while it holds the keyboard or its menu is open, as the shared select is; a
            // combo box to a screen reader, open or shut with its menu.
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
    let confirm_at = Rect::from_min_size(pos2(dialog.right() - INSET - BUTTON, y), Vec2::splat(BUTTON));
    let cancel = confirm_at.translate(vec2(-(BUTTON + 16.0), 0.0));
    let cancelled = icon_button(shell, ui, p, paint, cancel, &cancel_id, &icons::CLOSE, &tr("Cancel deletion"), None);
    let confirm_name = if replacing { tr("Replace default and delete diagram") } else { tr("Delete diagram") };
    let (seen, settling) = confirm;
    // A press on Confirm, by the pointer, a key pressed (not repeated) while it has the keyboard, or
    // a screen reader, counts from the facts it began on; none begins in the frame that finds a
    // change, whose input was meant for what was shown before. The pointer's press is read from the
    // frame's events: egui forgets where a press began once it is let go, in the same frame for a
    // quick click (AR-913).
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
    // The select's menu over the rest: the diagrams, then Create empty replacement….
    if shell.panels.menu == Some(MENU) && replacing {
        let mut items: Vec<String> = facts.choices.iter().map(|(_, n)| n.clone()).collect();
        items.push(tr("Create empty replacement…"));
        if let Some(i) = crate::panels::menu(shell, ui, p, field, &select, &items)
            && let Some(state) = shell.diagrams.delete.as_mut()
        {
            let picked = facts.choices.get(i).map(|(id, _)| *id);
            // Another choice is another request: the last refusal, and what changed, was not about it.
            if picked != state.replacement || state.create != picked.is_none() {
                (state.refused, state.stale) = (None, None);
            }
            // A new diagram's name takes the keyboard, the name typed before kept.
            state.opened = picked.is_none();
            (state.replacement, state.create) = (picked, picked.is_none());
            ui.ctx().request_repaint();
        }
    }
    let d = shell.diagrams.delete.as_ref().map(|d| d.diagram);
    // What Confirm asks for: the diagram alone when it is no default, else with its replacement.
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
/// unless `pending` says the dialog is about to place it itself. Under a modal dialog, such as About
/// from the native menu, the keyboard is that one's.
fn keep_keyboard(shell: &mut Shell, ui: &egui::Ui, stops: &[egui::Id], pending: bool) {
    if !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return;
    }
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
        (state.refused, state.stale) = (None, None);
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
