use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::VisibilityKind;
use egui::{Rect, pos2};
use serde_json::json;

use crate::uml_state::{menus, uml, uml_mut};
use crate::ux::Palette;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::notation_ui::Subject;
use archforge_shell_api::panels::{PAD, menu_cx, path_field_cx, problems_list_cx, run_cx, select_field_cx};

pub const ID: &str = "workspace.properties.package-import";

const VISIBILITIES: [&str; 2] = ["public", "private"];

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, subject: &Subject) {
    let (Some(o), Some(id)) = (subject.obj, subject.id) else { return };
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let ends = archforge_uml::figures::ends(store, o)
        .map(|(a, b)| [a, b].map(|e| (crate::uml_relate::end_kind(store, e), crate::uml_relate::end_parts(store, e))));
    let shown = visibility_word(store, o);
    let found = findings(cx, o, id);
    if let Some([importing, imported]) = ends {
        for (key, label, (kind, parts)) in [("importing", tr("Importing package"), importing), ("imported", tr("Imported package"), imported)] {
            let field = path_field_cx(cx, ui, p, pos2(r.left() + PAD, y), width, &format!("{ID}.{key}"), &label, &kind, &parts);
            y = field.bottom() + 12.0;
        }
        y = crate::uml_convert::entry(cx, ui, p, (pos2(r.left() + PAD, y), &format!("{ID}.change-kind")), id);
    }
    let visibility = format!("{ID}.visibility");
    let field = select_field_cx(cx, ui, p, pos2(r.left() + PAD, y), width, &visibility, &tr("Visibility"), &shown, menus::IMPORT_VISIBILITY);
    y = field.bottom() + 12.0;
    if let Some(why) = uml(cx.notation_states).and_then(|u| u.import_refused.clone()) {
        y = crate::uml_stereotypes::refusal(cx, ui, p, r.left() + PAD, y, width, &why, &format!("{ID}.refusal"));
    }
    let top = y;
    let below = problems_list_cx(cx, ui, p, r, y + 4.0, &format!("{ID}.findings"), &found, Some(id));
    if !found.is_empty() {
        archforge_shell_api::widgets::record_visible(
            ui,
            cx.registry,
            &format!("{ID}.findings"),
            "panel",
            Rect::from_x_y_ranges(r.x_range(), top..=below),
        );
    }
    if cx.panels.menu == Some(menus::IMPORT_VISIBILITY) {
        let words = [tr("Public"), tr("Private")];
        if let Some(&to) = menu_cx(cx, ui, p, field, &visibility, &words).and_then(|i| VISIBILITIES.get(i)) {
            let refusal = set_visibility(cx, ui, ("uml.package-import.set", "relationship"), id, to);
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.import_refused = refusal;
            }
        }
    }
}

fn visibility_word(store: &Store, o: Obj) -> String {
    match visibility_of(store, o) {
        Some(VisibilityKind::Public) => tr("Public"),
        Some(VisibilityKind::Private) => tr("Private"),
        _ => String::new(),
    }
}

fn visibility_of(store: &Store, o: Obj) -> Option<VisibilityKind> {
    match store.get(o, archforge_uml::package_import::VISIBILITY) {
        Ok(archforge_mof::Value::Enum(v)) => VisibilityKind::from_index(v),
        _ => None,
    }
}

pub(crate) fn set_visibility(cx: &mut Ctx, ui: &egui::Ui, (command, key): (&str, &str), id: Uuid, to: &str) -> Option<String> {
    let session = cx.session.as_ref()?;
    let at = session.token();
    let params = json!({
        key: id.to_string(),
        "visibility": to,
        "expected_revision": { "history": at.history, "revision": at.revision },
    });
    ui.ctx().request_repaint();
    run_cx(cx, command, params).err()
}

fn findings(cx: &Ctx, o: Obj, id: Uuid) -> Vec<(Option<Uuid>, String)> {
    let Some(session) = cx.session.as_ref() else { return Vec::new() };
    let store = session.doc();
    let found = crate::uml_ui::findings_at(store, session.token());
    found
        .iter()
        .filter(|f| f.names(id))
        .filter_map(|f| {
            let first = f.subjects.first().copied();
            let element = first.and_then(|u| store.by_uuid(u)).unwrap_or(o);
            Some((first, crate::uml_findings::said(store, f, element)?))
        })
        .collect()
}
