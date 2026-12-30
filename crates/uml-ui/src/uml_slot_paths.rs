use archforge_mof::{Obj, Store, Uuid};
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

pub const OBJECT_ID: &str = "workspace.properties.path.object";
pub const VALUE_ID: &str = "workspace.properties.path.value";
pub const SHOWN_ID: &str = "workspace.properties.path.shown";

struct Path {
    owner: Obj,
    feature: Obj,
    named: Obj,
}

fn path(store: &Store, v: Obj) -> Option<Path> {
    let (owner, named) = slot_paths::ends(store, v)?;
    Some(Path { owner, feature: slot_paths::feature(store, v)?, named })
}

pub(crate) fn is_path(store: &Store, o: Obj) -> bool {
    path(store, o).is_some()
}

pub(crate) fn words(store: &Store, v: Obj) -> Option<Words> {
    let Path { owner, .. } = path(store, v)?;
    let feature = objects::row_name(store, slot_paths::slot_of(store, v)?);
    let name = fmt(&tr("Slot {feature} of {object}"), &[("feature", &feature), ("object", &objects::header(store, owner))]);
    Some(Words { kind: tr("Slot · model"), word: tr("Slot"), this: tr("This slot"), on_this: tr("On this slot · {n}"), name })
}

pub(crate) fn words_on(store: &Store, v: Obj, open: Option<Obj>) -> Option<Words> {
    let mut words = words(store, v)?;
    if open.is_some_and(|d| slot_paths::is_drawn(store, d, v))
        && let Some((_, named)) = slot_paths::ends(store, v)
    {
        words.kind = fmt(&tr("Slot as a path · to {object} · this diagram"), &[("object", &objects::header(store, named))]);
    }
    Some(words)
}

pub(crate) fn body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: egui::Rect, mut y: f32, v: Obj) {
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(Path { owner, feature, named }) = path(store, v) else { return };
    let (Ok(object), Ok(feature), Ok(value)) = (store.uuid(owner), store.uuid(feature), store.uuid(v)) else { return };
    let rows = [(OBJECT_ID, tr("Object"), owner, objects::header(store, owner)), (VALUE_ID, tr("Value"), named, objects::header(store, named))];
    let drawn = open.is_some_and(|(_, d)| slot_paths::is_drawn(store, d, v));
    let offered = open.filter(|(_, d)| drawn || slot_paths::can_show(store, *d, v));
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

pub(crate) fn remove_selected(cx: &mut Ctx) -> bool {
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some((session, (_, d))) = cx.session.as_ref().zip(open) else { return false };
    let store = session.doc();
    let path_of = |o: Obj| {
        let line = store.class_of(o).ok()? == archforge_diagram::EDGE;
        if line && archforge_diagram::diagram_of(store, o) != Some(d) {
            return None;
        }
        let v = if line { store.get(o, archforge_diagram::edge::ELEMENT).ok()?.as_ref()? } else { o };
        slot_paths::is_drawn(store, d, v).then_some(v)
    };
    let (mut values, mut rest) = (Vec::new(), Vec::new());
    for o in session.view().selection.iter().copied() {
        match path_of(o) {
            Some(v) if values.contains(&v) => {}
            Some(v) => values.push(v),
            None => rest.extend(store.uuid(o).ok()),
        }
    }
    let said = match values.as_slice() {
        [] => return false,
        [v] => fmt(&tr("{name} taken off the diagram; its value stays"), &[("name", &words(store, *v).map(|w| w.name).unwrap_or_default())]),
        several => {
            let n = u64::try_from(several.len()).unwrap_or(u64::MAX);
            trn("{n} path taken off the diagram; its value stays", "{n} paths taken off the diagram; their values stay", n)
        }
    };
    let edges = values.iter().flat_map(|v| archforge_diagram::commands::edges_showing(store, d, *v));
    let edges: Vec<String> = edges.filter_map(|e| store.uuid(e).ok()).map(|e| e.to_string()).collect();
    let Some(session) = cx.session.as_mut() else { return false };
    let out = session.batch(&tr("Remove from this diagram"), |b| {
        for edge in &edges {
            b.execute("diagram.disconnect", &json!({ "edge": edge }))?;
        }
        Ok(())
    });
    if let Err(e) = out {
        cx.canvas.notice = Some(panels::refusal(cx.notation_uis, &e));
        return true;
    }
    cx.canvas.toast = Some(archforge_shell_api::canvas::Toast {
        text: said,
        until: cx.frames.saturating_add(archforge_shell_api::canvas::TOAST_FRAMES),
        undo_label: cx.session.as_ref().and_then(|s| s.undo_label().map(str::to_string)),
    });
    rest.retain(|id| cx.session.as_ref().is_some_and(|s| s.doc().by_uuid(*id).is_some()));
    match rest.as_slice() {
        [one] => panels::select_element_cx(cx, *one),
        none_or_several => {
            let ids: Vec<String> = none_or_several.iter().map(Uuid::to_string).collect();
            if let Err(e) = run_cx(cx, "view.select", json!({ "ids": ids })) {
                cx.panels.notice = Some(e);
            }
        }
    }
    true
}

pub(crate) fn is_value(store: &Store, o: Obj) -> bool {
    store.container(o).ok().flatten().is_some_and(|(_, prop)| prop == archforge_uml::slot::VALUE)
}
