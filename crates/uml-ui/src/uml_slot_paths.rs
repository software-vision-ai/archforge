//! A slot drawn as a path in the shell (AR-951): the path is the appearance of one value of the slot,
//! `archforge_uml::slot_paths`, so selecting it selects that value. Its Properties say what it is,
//! `Slot size of : Window`, under `Slot as a path · to medium : Area · this diagram`; then the object
//! holding the slot and the one the value names, a row each that selects it, and the check that draws
//! the slot as a path on this diagram, unticked to list it on the card again. Delete takes the path
//! off the diagram and keeps the value, Shift held or not.

use archforge_mof::{Obj, Store};
use archforge_uml::{objects, slot_paths};
use egui::pos2;
use serde_json::json;

use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::Words;
use archforge_shell_api::panels::{self, PAD, ROW, run_cx};

/// The rows of the object holding the slot and of the object its value names, and the check that
/// draws the slot as a path.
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

/// Whether `o` is a value a slot's path is drawn for, whose Properties are a path's.
pub(crate) fn is_path(store: &Store, o: Obj) -> bool {
    path(store, o).is_some()
}

/// How Properties names the path of the value `v`: `Slot size of : Window`.
pub(crate) fn words(store: &Store, v: Obj) -> Option<Words> {
    let Path { owner, feature, named } = path(store, v)?;
    let name =
        fmt(&tr("Slot {feature} of {object}"), &[("feature", &archforge_core::name_of(store, feature)), ("object", &objects::header(store, owner))]);
    Some(Words {
        kind: fmt(&tr("Slot as a path · to {object} · this diagram"), &[("object", &objects::header(store, named))]),
        word: tr("Slot"),
        this: tr("This slot"),
        on_this: tr("On this slot · {n}"),
        name,
    })
}

/// The path's panel at `y`: the object holding the slot, the object its value names, and the check
/// that draws the slot as a path on the open diagram.
pub(crate) fn body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: egui::Rect, mut y: f32, v: Obj) {
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(Path { owner, feature, named }) = path(store, v) else { return };
    let (Ok(object), Ok(feature)) = (store.uuid(owner), store.uuid(feature)) else { return };
    let rows = [(OBJECT_ID, tr("Object"), owner, objects::header(store, owner)), (VALUE_ID, tr("Value"), named, objects::header(store, named))];
    let drawn = open.is_some_and(|(_, d)| !archforge_diagram::commands::edges_showing(store, d, v).is_empty());
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    for (id, caption, o, label) in rows {
        ux::text(ui.painter(), pos2(left, y), &caption, types::CAPTION, p.text_secondary, Some(width));
        let (clicked, _) = crate::uml_profiles::row(cx, ui, p, pos2(left, y + 17.0), width, id, &label, &icons::OBJECT, false, false);
        if clicked && let Some(o) = cx.session.as_ref().and_then(|s| s.doc().uuid(o).ok()) {
            panels::select_element_cx(cx, o);
        }
        y += 17.0 + ROW + 10.0;
    }
    if let Some((diagram, _)) = open {
        let mut on = drawn;
        panels::check_cx(cx, ui, p, pos2(left, y + 2.0), SHOWN_ID, &tr("Show as path on this diagram"), &mut on);
        if on != drawn {
            let params = json!({ "diagram": diagram.to_string(), "object": object.to_string(), "feature": feature.to_string(), "show": on });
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

/// The selected path taken off the diagram with Delete, Shift held or not, its value kept: an edge,
/// which `diagram.disconnect` takes away, as one undo step. Gives whether a path was selected.
pub(crate) fn remove_selected(cx: &mut Ctx) -> bool {
    let Some((_, d)) = crate::uml_stereotypes::open_class_diagram(cx) else { return false };
    let Some(session) = cx.session.as_ref() else { return false };
    let store = session.doc();
    let Some(v) = session.view().selection.iter().copied().find(|o| is_path(store, *o)) else { return false };
    let Some(edge) = archforge_diagram::commands::edges_showing(store, d, v).first().and_then(|e| store.uuid(*e).ok()) else { return false };
    let said = words(store, v).map(|w| w.name).unwrap_or_default();
    match run_cx(cx, "diagram.disconnect", json!({ "edge": edge.to_string() })) {
        Ok(_) => {
            let text = fmt(&tr("{name} taken off the diagram; its value stays"), &[("name", &said)]);
            let undo_label = cx.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
            cx.canvas.toast = Some(archforge_shell_api::canvas::Toast {
                text,
                until: cx.frames.saturating_add(archforge_shell_api::canvas::TOAST_FRAMES),
                undo_label,
            });
        }
        Err(e) => cx.canvas.notice = Some(e),
    }
    true
}
