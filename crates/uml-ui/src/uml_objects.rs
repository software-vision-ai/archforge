use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::objects;
use egui::{Rect, pos2, vec2};
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_state::{menus, uml, uml_mut};
use crate::uml_values::{Field, Typed};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::{Row, Subject, Tree, Words};
use archforge_shell_api::panels::{FIELD, PAD, PATH_SEP, ROW, control_cx, run_cx, section_cx};
use archforge_shell_api::widgets::row_name;

pub(crate) const TOOL: &str = "object";
const TOOL_CARD_WIDTH: f64 = 180.0;

pub const PACKAGE_ID: &str = "workspace.properties.object.package";
pub const CLASSIFIER_ADD_ID: &str = "workspace.properties.object.classifiers.add";
pub const CLASSIFIER_ROW_ID: &str = "workspace.properties.object.classifier";
pub const INSTANCE_ROW_ID: &str = "workspace.properties.class.instance";
pub const VALUE_ID: &str = "workspace.properties.object.value";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueTyped {
    pub object: Uuid,
    pub text: String,
    pub refused: Option<String>,
}

fn value_text(store: &Store, o: Obj) -> String {
    objects::specification(store, o).map(|v| archforge_uml::values::text(store, v)).unwrap_or_default()
}

pub(crate) fn value_unkept(store: &Store, typed: &ValueTyped) -> bool {
    store.by_uuid(typed.object).is_some_and(|o| value_text(store, o).trim() != typed.text.trim())
}

fn write_value(cx: &mut Ctx, object: Uuid, text: String) {
    let typed = match run_cx(cx, "uml.object.set", json!({ "object": object.to_string(), "specification": text })) {
        Ok(_) => {
            cx.panels.notice = None;
            None
        }
        Err(why) => Some(ValueTyped { object, text, refused: Some(why) }),
    };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.object_value = typed;
    }
}

pub(crate) fn finish_value(cx: &mut Ctx, subject: Option<Uuid>) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let object = subject.map(|id| store.by_uuid(id).and_then(|s| objects::object_of(store, s)).and_then(|o| store.uuid(o).ok()).unwrap_or(id));
    let Some(typed) = uml_mut(cx.notation_states).and_then(|uml| uml.object_value.take_if(|v| Some(v.object) != object)) else { return };
    let unkept = cx.session.as_ref().is_some_and(|s| value_unkept(s.doc(), &typed));
    if cx.looking_only || typed.refused.is_some() || !unkept {
        return;
    }
    if let Err(why) = run_cx(cx, "uml.object.set", json!({ "object": typed.object.to_string(), "specification": typed.text })) {
        cx.panels.notice = Some(archforge_shell_api::panels::refused_on_cx(&cx.cx_ref(), typed.object, why));
    }
}

fn value_field(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, id: Uuid) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let current = value_text(store, o);
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    let paint = ui.painter().clone();
    let label = tr("Value");
    ux::text(&paint, pos2(left, y), &label, types::CAPTION, p.text_secondary, Some(width));
    let at = Rect::from_min_size(pos2(left, y + 17.0), vec2(width, FIELD));
    let editing = uml(cx.notation_states).and_then(|uml| uml.object_value.clone()).filter(|v| v.object == id);
    let mut text = editing.as_ref().map_or_else(|| current.clone(), |v| v.text.clone());
    let refused = editing.as_ref().and_then(|v| v.refused.clone());
    paint.rect_filled(at, 6.0, p.field);
    crate::uml_values::forget_edit_unless_focused(ui, archforge_shell_api::widgets::egui_id(VALUE_ID));
    let hint = tr("No value");
    let look = Field {
        id: VALUE_ID,
        at,
        right: at.right() - 8.0,
        hint: &hint,
        refused: refused.as_deref(),
        said: label,
        most: archforge_uml::values::MAX_TEXT,
    };
    let typed = crate::uml_values::field(cx, ui, p, look, &mut text);
    if editing.is_some() {
        archforge_shell_api::panels::reveal_cx(cx, ui, crate::uml_state::OBJECT_VALUE, at.with_min_y(y));
    }
    let changed = editing.as_ref().is_none_or(|v| v.text != text);
    let kept = match typed {
        Typed::Cancelled => None,
        Typed::Left { enter } if editing.is_some() && (enter || !cx.looking_only) => {
            if text.trim() != current.trim() || refused.is_some() {
                write_value(cx, id, text);
            } else if let Some(uml) = uml_mut(cx.notation_states) {
                uml.object_value = None;
            }
            return under_value(cx, ui, p, at, id);
        }
        _ if text != current || refused.is_some() => Some(ValueTyped { object: id, text, refused: refused.filter(|_| !changed) }),
        _ => None,
    };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.object_value = kept;
    }
    under_value(cx, ui, p, at, id)
}

fn under_value(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, id: Uuid) -> f32 {
    let why = uml(cx.notation_states).and_then(|uml| uml.object_value.as_ref()).filter(|v| v.object == id).and_then(|v| v.refused.clone());
    why.map_or(at.bottom() + 6.0, |why| crate::uml_values::refusal_under(cx, ui, p, at, VALUE_ID, &why))
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

pub(crate) fn is_object(store: &Store, o: Obj) -> bool {
    objects::is_object(store, o)
}

pub(crate) fn has_slots(store: &Store, o: Obj) -> bool {
    !objects::slots(store, o).is_empty()
}

pub(crate) fn home_of(store: &Store, o: Obj) -> Option<Obj> {
    let object = objects::object_of(store, o).unwrap_or(o);
    is_object(store, object).then(|| archforge_uml::commands::package_of(store, object)).flatten()
}

pub(crate) fn rows(store: &Store, package: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    objects::objects(store, package).into_iter().flat_map(|o| object_rows(store, o, depth, t)).collect()
}

fn object_rows(store: &Store, o: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    let mut under = Vec::new();
    if t.filtering() || t.open(o) {
        for s in objects::slots(store, o) {
            let label = objects::slot_text(store, s);
            if t.matches(&label) {
                under.extend(t.row(s, depth.saturating_add(1), "slot", &icons::ATTRIBUTE, label));
            }
        }
    }
    let label = objects::header(store, o);
    if !t.matches(&label) && under.is_empty() {
        return Vec::new();
    }
    let expandable = if t.filtering() { !under.is_empty() } else { has_slots(store, o) };
    let expanded = expandable && t.open(o);
    let mut out: Vec<Row> =
        t.row(o, depth, "object", &icons::OBJECT, label).map(|row| Row { expandable, expanded, draggable: true, ..row }).into_iter().collect();
    if expanded {
        out.extend(under);
    }
    out
}

pub(crate) fn words(store: &Store, o: Obj) -> Words {
    let package = archforge_uml::commands::package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
    Words {
        kind: fmt(&tr("Object · in package {package} · model"), &[("package", &package)]),
        word: tr("Object"),
        this: tr("This object"),
        on_this: tr("On this object · {n}"),
        name: objects::header(store, o),
    }
}

pub(crate) fn slot_words(store: &Store, s: Obj) -> Words {
    Words {
        kind: tr("Slot · model"), word: tr("Slot"), this: tr("This slot"), on_this: tr("On this slot · {n}"), name: objects::slot_text(store, s)
    }
}

pub(crate) fn slot_refusal(store: &Store, s: Obj) -> Option<String> {
    objects::object_of(store, s).map(|_| tr("A slot goes with its object, or when its attribute is cleared."))
}

pub(crate) fn classifier_choices(store: &Store, o: Obj) -> Vec<(Obj, String, String)> {
    let has = objects::classifiers_of(store, o);
    let mut out: Vec<(Obj, String, String)> = store
        .alive()
        .filter(|c| store.class_of(*c).is_ok_and(archforge_uml::is_classifier) && !has.contains(c))
        .filter(|c| !archforge_uml::templates::is_parameter_element(store, *c) && !archforge_uml::profiles::in_library(store, *c))
        .filter_map(|c| Some((c, name(store, c), Classifier::of(store, c)?.word())))
        .filter(|(_, label, _)| !label.is_empty())
        .collect();
    out.sort_by_key(|(_, label, _)| label.to_lowercase());
    let shared = |i: usize| {
        let at = |j: usize| out.get(j).map(|(_, l, _)| l.to_lowercase());
        let here = at(i);
        (i > 0 && at(i - 1) == here) || at(i + 1) == here
    };
    let clashing: Vec<bool> = (0..out.len()).map(shared).collect();
    for ((c, _, note), clash) in out.iter_mut().zip(clashing) {
        if clash {
            let home = archforge_uml::nesting::home_package(store, *c).map(|p| crate::uml_panel::package_parts(store, p)).unwrap_or_default();
            *note = format!("{note} · {}", home.join(PATH_SEP));
        }
    }
    out
}

fn set_classifiers(cx: &mut Ctx, object: Uuid, classifiers: Vec<Uuid>) {
    let ids: Vec<String> = classifiers.iter().map(Uuid::to_string).collect();
    match run_cx(cx, "uml.object.set", json!({ "object": object.to_string(), "classifiers": ids })) {
        Ok(_) => cx.panels.notice = None,
        Err(e) => cx.panels.notice = Some(e),
    }
}

pub(crate) fn place_object(cx: &mut Ctx, d: Obj, x: f64, y: f64) {
    cx.canvas.notice = None;
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(package) = archforge_shell_api::editing::owner_of(store, d) else {
        cx.canvas.notice = Some(tr("The diagram is of no package"));
        return;
    };
    let (Ok(package_id), Ok(diagram_id)) = (store.uuid(package), store.uuid(d)) else { return };
    let out = session.batch(&tr("Add object"), |b| {
        let made = b.execute("uml.object.add", &json!({ "package": package_id.to_string() }))?;
        let id = made.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        let made = Uuid::parse(id).and_then(|id| b.doc().by_uuid(id));
        let (w, h) = made.map_or(archforge_uml::CLASS_SIZE, |o| archforge_uml::figures::object_size(b.doc(), o, d));
        let w = w.max(TOOL_CARD_WIDTH);
        let (px, py) = ((x - w / 2.0).round(), (y - h / 2.0).round());
        b.execute("diagram.place", &json!({ "diagram": diagram_id.to_string(), "element": id, "x": px, "y": py, "width": w, "height": h }))?;
        Ok(())
    });
    match out {
        Ok(o) => {
            let id_at = |i: usize| o.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(Uuid::parse);
            if let (Some(object), Some(node)) = (id_at(0), id_at(1)) {
                archforge_shell_api::editing::select_cx(cx, vec![object]);
                cx.canvas.rename = Some(archforge_shell_api::editing::NodeRename::new(node, object, String::new()));
                cx.canvas.focused = true;
            }
            cx.canvas.tool = archforge_shell_api::canvas::Tool::Select;
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

pub(crate) fn drop_object(cx: &mut Ctx, d: Obj, o: Obj, at: (f64, f64)) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    if archforge_shell_api::editing::on_diagram(store, d, o) {
        cx.canvas.notice = Some(tr("Already on this diagram"));
        return;
    }
    let lines = archforge_uml::links::links_of(store, o).into_iter().flat_map(|l| {
        if !archforge_uml::links::is_nary(store, l) {
            return vec![l];
        }
        let at_object = archforge_uml::links::link_ends(store, l).into_iter().map(|(_, at)| at == Some(o));
        archforge_uml::links::end_slots(store, l).into_iter().zip(at_object).filter_map(|(slot, here)| slot.filter(|_| here)).collect()
    });
    let mut lines: Vec<Obj> = lines.collect();
    if archforge_uml::links::is_link_object(store, o) && archforge_diagram::commands::edges_showing(store, d, o).is_empty() {
        lines.push(o);
    }
    archforge_shell_api::editing::place_with_lines_cx(cx, d, o, at, None, &lines, &archforge_uml::UmlNotation, &tr("Place object"));
}

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, subject: &Subject) {
    let (Some(o), Some(id)) = (subject.obj, subject.id) else { return };
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    let half = ((width - 8.0) / 2.0).max(0.0);
    let own = name(store, o);
    let here = archforge_uml::commands::package_of(store, o).map(|pk| crate::uml_panel::package_parts(store, pk)).unwrap_or_default();
    let classifiers: Vec<(Uuid, String, Option<Classifier>)> =
        objects::classifiers_of(store, o).into_iter().filter_map(|c| Some((store.uuid(c).ok()?, name(store, c), Classifier::of(store, c)))).collect();
    let named = Subject { name: own, ..subject.clone() };
    archforge_shell_api::panels::name_field_cx(cx, ui, p, pos2(left, y), half, &named, "uml.object.rename", "object");
    let package =
        crate::uml_panel::package_select(cx, ui, p, pos2(left + half + 8.0, y), half, PACKAGE_ID, &tr("Package"), &here, menus::OBJECT_PACKAGE);
    y += 17.0 + FIELD + 18.0;
    let title = fmt(&tr("Classifiers · {n}"), &[("n", &classifiers.len().to_string())]);
    let add = Rect::from_min_size(pos2(r.right() - PAD - 28.0, y + 11.0), vec2(28.0, 28.0));
    match section_cx(cx, ui, p, r, y, &title, Some((CLASSIFIER_ADD_ID, "Add classifier"))) {
        Some(next) => y = next - 6.0,
        None => {
            cx.panels.menu = if cx.panels.menu == Some(menus::OBJECT_CLASSIFIER) { None } else { Some(menus::OBJECT_CLASSIFIER) };
            y += 44.0;
        }
    }
    if classifiers.is_empty() {
        let paint = ui.painter().clone();
        let none = tr("None yet. Add the classifiers it is an instance of with +.");
        let g = ux::galley_rows(&paint, &none, types::CAPTION, p.text_muted, Some(width), 3);
        let tall = g.size().y;
        paint.galley(pos2(left, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    let ids: Vec<Uuid> = classifiers.iter().map(|(c, _, _)| *c).collect();
    for (c, label, kind) in &classifiers {
        let row = Rect::from_min_size(pos2(left, y), vec2(width, ROW));
        let text = kind.map_or_else(|| label.clone(), |k| format!("{label} · {}", k.word()));
        let (edit, remove) = crate::uml_sets::list_row(cx, ui, p, row, &format!("{CLASSIFIER_ROW_ID}.{c}"), &text, "Remove classifier");
        if remove {
            set_classifiers(cx, id, ids.iter().copied().filter(|x| x != c).collect());
        } else if edit {
            archforge_shell_api::panels::select_element_cx(cx, *c);
        }
        y += ROW;
    }
    let y = value_field(cx, ui, p, r, y + 10.0, o, id);
    crate::uml_slots::section(cx, ui, p, r, y + 4.0, o, id);
    if cx.panels.menu == Some(menus::OBJECT_CLASSIFIER) {
        let choices = cx.session.as_ref().map(|s| classifier_choices(s.doc(), o)).unwrap_or_default();
        let items: Vec<String> = choices.iter().map(|(_, l, _)| l.clone()).collect();
        let notes: Vec<String> = choices.iter().map(|(_, _, n)| n.clone()).collect();
        let picked = archforge_shell_api::panels::menu_noted_cx(cx, ui, p, add, CLASSIFIER_ADD_ID, &items, &notes, &[]);
        let picked = picked.and_then(|i| choices.get(i)).and_then(|(c, _, _)| cx.session.as_ref().and_then(|s| s.doc().uuid(*c).ok()));
        if let Some(c) = picked {
            set_classifiers(cx, id, ids.iter().copied().chain([c]).collect());
        }
    }
    if cx.panels.menu == Some(menus::OBJECT_PACKAGE)
        && let Some(to) = crate::uml_panel::package_menu(cx, ui, p, package, PACKAGE_ID)
    {
        cx.panels.notice = run_cx(cx, "uml.object.move", json!({ "object": id.to_string(), "package": to.to_string() })).err();
    }
}

#[allow(clippy::too_many_arguments, reason = "a row is drawn at its place, from its name, its path and what it is called aloud")]
pub(crate) fn placed_row(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    row: Rect,
    id: &str,
    icon: &ux::Icon,
    label: &str,
    path: &[String],
    said: &str,
) -> egui::Response {
    let paint = ui.painter();
    let resp = control_cx(cx, ui, id, "row", row, true).accessible_name(said);
    if resp.contains_pointer() {
        paint.rect_filled(row, 6.0, p.page);
    }
    let mid = row.center().y;
    ux::icon_mid(paint, pos2(row.left() + 17.0, mid), icon, p.text_secondary);
    let room = (row.width() - 44.0).max(0.0);
    let label_room = if path.is_empty() {
        room
    } else {
        let path = ux::galley(paint, &path.join(PATH_SEP), types::UI, p.text_muted, None).size().x;
        (room - path - 8.0).max(room * 0.6)
    };
    let shown = ux::text_mid(paint, row.left() + 34.0, mid, label, types::UI, p.text, Some(label_room));
    let rest = row.right() - 10.0 - (shown.right() + 8.0);
    if !path.is_empty() && rest > 24.0 {
        ux::text_mid_front(paint, shown.right() + 8.0, mid, path, PATH_SEP, types::UI, p.text_muted, rest);
    }
    resp
}

pub(crate) fn instances_section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, classifier: Obj) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let home = archforge_uml::nesting::home_package(store, classifier);
    let rows: Vec<(Uuid, String, Option<Vec<String>>)> = objects::instances_of(store, classifier)
        .into_iter()
        .filter_map(|o| {
            let elsewhere = archforge_uml::commands::package_of(store, o).filter(|pk| Some(*pk) != home);
            Some((store.uuid(o).ok()?, objects::header(store, o), elsewhere.map(|pk| crate::uml_panel::path_below_root(store, pk))))
        })
        .collect();
    let none = fmt(&tr("No object is an instance of {name}."), &[("name", &name(store, classifier))]);
    let title = fmt(&tr("Instances · {n}"), &[("n", &rows.len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if rows.is_empty() {
        let g = ux::galley_rows(&paint, &none, types::CAPTION, p.text_muted, Some(width), 3);
        let tall = g.size().y;
        paint.galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    for (id, header, package) in &rows {
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        let path = package.as_deref().unwrap_or_default();
        let said = row_name([header.as_str(), &path.join(PATH_SEP)]);
        if placed_row(cx, ui, p, row, &format!("{INSTANCE_ROW_ID}.{id}"), &icons::OBJECT, header, path, &said).clicked() {
            archforge_shell_api::panels::select_element_cx(cx, *id);
        }
        y += ROW;
    }
    cx.registry.reach_past(y);
    y + 10.0
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    ["Add classifier", "Remove classifier"].into_iter()
}
