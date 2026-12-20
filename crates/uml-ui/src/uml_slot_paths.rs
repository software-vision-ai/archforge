//! A slot drawn as a path in the shell (AR-951): the path is the appearance of one value of the slot,
//! `archforge_uml::slot_paths`, so selecting it selects that value. Its Properties say what it is,
//! `Slot size of : Window`, under `Slot as a path · to medium : Area · this diagram` while the open
//! diagram draws it and `Slot · model` while it does not; then the object holding the slot and the
//! one the value names, a row each that selects it, and the check that draws this value as a path on
//! the open diagram, unticked to list it on the card again, offered while the diagram shows both; the
//! slot's other values keep their paths either way.
//! Delete takes the path off the diagram and keeps the value, Shift held or not.

use archforge_mof::{Obj, Store};
use archforge_uml::{objects, slot_paths};
use egui::accesskit::{Role, Toggled};
use egui::pos2;
use serde_json::json;

use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::notation_ui::Words;
use archforge_shell_api::panels::{self, PAD, ROW, run_cx};
use archforge_shell_api::widgets::egui_id;

/// The rows of the object holding the slot and of the object its value names, and the check that
/// draws the value as a path.
pub const OBJECT_ID: &str = "workspace.properties.path.object";
pub const VALUE_ID: &str = "workspace.properties.path.value";
pub const SHOWN_ID: &str = "workspace.properties.path.shown";

/// What a path of the value `v` says: the object holding its slot, the slot's feature and the object
/// it names; none for anything else.
struct Path {
    owner: Obj,
    feature: Obj,
    named: Obj,
}

fn path(store: &Store, v: Obj) -> Option<Path> {
    let (owner, named) = slot_paths::ends(store, v)?;
    Some(Path { owner, feature: slot_paths::feature(store, v)?, named })
}

/// Whether `o` is a slot's value a path may be drawn for, drawn or not, whose Properties are a
/// path's panel: said to be a path only where the open diagram draws it ([`words_on`]).
pub(crate) fn is_path(store: &Store, o: Obj) -> bool {
    path(store, o).is_some()
}

/// How Properties names the path of the value `v`, `Slot size of : Window`, as a slot of the model
/// wherever no diagram is said to draw it.
pub(crate) fn words(store: &Store, v: Obj) -> Option<Words> {
    let Path { owner, feature, .. } = path(store, v)?;
    let name =
        fmt(&tr("Slot {feature} of {object}"), &[("feature", &archforge_core::name_of(store, feature)), ("object", &objects::header(store, owner))]);
    Some(Words { kind: tr("Slot · model"), word: tr("Slot"), this: tr("This slot"), on_this: tr("On this slot · {n}"), name })
}

/// [`words`], under `Slot as a path · to medium : Area · this diagram` while the diagram `open` draws
/// `v` as a path; none for anything but a value a path may be drawn for.
pub(crate) fn words_on(store: &Store, v: Obj, open: Option<Obj>) -> Option<Words> {
    let mut words = words(store, v)?;
    if open.is_some_and(|d| slot_paths::is_drawn(store, d, v))
        && let Some((_, named)) = slot_paths::ends(store, v)
    {
        words.kind = fmt(&tr("Slot as a path · to {object} · this diagram"), &[("object", &objects::header(store, named))]);
    }
    Some(words)
}

/// The path's panel at `y`: the object holding the slot, the object its value names, and the check
/// that draws the value `v` alone as a path on the open diagram.
pub(crate) fn body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: egui::Rect, mut y: f32, v: Obj) {
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(Path { owner, feature, named }) = path(store, v) else { return };
    let (Ok(object), Ok(feature), Ok(value)) = (store.uuid(owner), store.uuid(feature), store.uuid(v)) else { return };
    let rows = [(OBJECT_ID, tr("Object"), owner, objects::header(store, owner)), (VALUE_ID, tr("Value"), named, objects::header(store, named))];
    let drawn = open.is_some_and(|(_, d)| slot_paths::is_drawn(store, d, v));
    let offered = open.filter(|(_, d)| drawn || slot_paths::can_draw(store, *d, v));
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    for (id, caption, o, label) in rows {
        ux::text(ui.painter(), pos2(left, y), &caption, types::CAPTION, p.text_secondary, Some(width));
        let (clicked, _) = crate::uml_profiles::row(cx, ui, p, pos2(left, y + 17.0), width, id, &label, &icons::OBJECT, false, false);
        if clicked && let Some(o) = cx.session.as_ref().and_then(|s| s.doc().uuid(o).ok()) {
            panels::select_element_cx(cx, o);
        }
        y += 17.0 + ROW + 10.0;
    }
    if let Some((diagram, _)) = offered {
        let mut on = drawn;
        panels::check_cx(cx, ui, p, pos2(left, y + 2.0), SHOWN_ID, &tr("Show as path on this diagram"), &mut on);
        ui.ctx().accesskit_node_builder(egui_id(SHOWN_ID), |node| {
            node.set_role(Role::CheckBox);
            node.set_toggled(if drawn { Toggled::True } else { Toggled::False });
        });
        if on != drawn {
            let id = |u: archforge_mof::Uuid| u.to_string();
            let params = json!({ "diagram": id(diagram), "object": id(object), "feature": id(feature), "value": id(value), "show": on });
            if run_cx(cx, "uml.slot.show-path", params).is_ok() && !on {
                panels::select_element_cx(cx, object);
            }
        }
        y += 24.0;
    }
    let said = tr("The path is this diagram's layout: the value stays when it is hidden or taken off the diagram.");
    let paint = ui.painter();
    let g = ux::galley_rows(paint, &said, types::CAPTION, p.text_muted, Some(width), 6);
    let tall = g.size().y;
    paint.galley(pos2(left, y + 6.0), g, p.text_muted.into());
    cx.registry.reach_past(y + 6.0 + tall);
}

/// Every selected path the open diagram draws taken off it with Delete, Shift held or not, their
/// values kept: edges, which `diagram.disconnect` takes away, together as one undo step. A path is
/// selected by its value, or by its own edge, as an agent may select it. Any other element selected
/// beside them stays as it is, and so does the value of a path the diagram does not draw, which Delete
/// on the canvas never takes from the model. Gives whether a slot's value was selected.
pub(crate) fn remove_selected(cx: &mut Ctx) -> bool {
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some(session) = cx.session.as_ref() else { return false };
    let (store, selection) = (session.doc(), &session.view().selection);
    let values = |selection: &[Obj]| {
        let mut values = crate::uml_sets::elements(store, selection);
        values.retain(|o| store.container(*o).ok().flatten().is_some_and(|(_, prop)| prop == archforge_uml::slot::VALUE));
        values
    };
    if values(selection).is_empty() {
        return false;
    }
    let Some((_, d)) = open else { return true };
    // A line of another diagram never stands for this one's.
    let elsewhere = |o: &Obj| store.class_of(*o).ok() == Some(archforge_diagram::EDGE) && archforge_diagram::diagram_of(store, *o) != Some(d);
    let mut paths = values(&selection.iter().copied().filter(|o| !elsewhere(o)).collect::<Vec<_>>());
    paths.retain(|v| slot_paths::is_drawn(store, d, *v));
    let edges = paths.iter().flat_map(|v| archforge_diagram::commands::edges_showing(store, d, *v));
    let edges: Vec<String> = edges.filter_map(|e| store.uuid(e).ok()).map(|e| e.to_string()).collect();
    let said = match paths.as_slice() {
        [] => return true,
        [v] => fmt(&tr("{name} taken off the diagram; its value stays"), &[("name", &words(store, *v).map(|w| w.name).unwrap_or_default())]),
        several => {
            let n = u64::try_from(several.len()).unwrap_or(u64::MAX);
            trn("{n} path taken off the diagram; its value stays", "{n} paths taken off the diagram; their values stay", n)
        }
    };
    let Some(session) = cx.session.as_mut() else { return false };
    let out = session.batch(&tr("Remove from this diagram"), |b| {
        for edge in &edges {
            b.execute("diagram.disconnect", &json!({ "edge": edge }))?;
        }
        Ok(())
    });
    match out {
        Ok(_) => {
            let undo_label = cx.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
            cx.canvas.toast = Some(archforge_shell_api::canvas::Toast {
                text: said,
                until: cx.frames.saturating_add(archforge_shell_api::canvas::TOAST_FRAMES),
                undo_label,
            });
        }
        Err(e) => cx.canvas.notice = Some(panels::refusal(cx.notation_uis, &e)),
    }
    true
}
