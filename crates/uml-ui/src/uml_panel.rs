use std::collections::HashMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, PropId, Store, TypeRef, Uuid, Value, same_name};
use archforge_uml::members::{BUILT_IN, attributes, operations, parameters};
use egui::{Rect, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_state::menus;
use crate::uml_state::{uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, language, tr, trn};
use archforge_shell_api::kinds::OwnerFace;
use archforge_shell_api::notation_ui::{MenuId, NotationUi, Subject};
use archforge_shell_api::panels::{
    self, FIELD, PAD, PATH_SEP, ROW, check_cx, control_cx, field_inner, focus_ring, icon_button_cx, menu_cx, run_cx, section_cx, select_field_cx,
    text_field_cx,
};
use archforge_shell_api::search::{Folded, Typed, fold};
use archforge_shell_api::widgets;

const VISIBILITIES: [&str; 4] = ["public", "private", "protected", "package"];
const MAX_MULTIPLICITY: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    Attribute,
    Operation,
    Literal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamEdit {
    pub name: String,
    pub ty: String,
    pub multiplicity: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberEdit {
    pub kind: MemberKind,
    pub target: Option<Uuid>,
    pub class: Uuid,
    pub visibility: usize,
    pub name: String,
    pub ty: String,
    pub multiplicity: String,
    pub is_static: bool,
    pub is_abstract: bool,
    pub is_leaf: bool,
    pub params: Vec<ParamEdit>,
    pub default: String,
    pub written_default: String,
    pub derived: bool,
    pub read_only: bool,
    pub ordered: bool,
    pub unique: bool,
    pub subsets: Vec<Uuid>,
    pub redefines: Vec<Uuid>,
    pub refused: Option<String>,
    pub refused_at: Option<&'static str>,
    pub opened: bool,
}

fn one(store: &Store, o: Obj, prop: PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

fn flag(store: &Store, o: Obj, prop: PropId) -> bool {
    store.get(o, prop).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

fn built_in(store: &Store, t: Obj) -> bool {
    archforge_uml::members::is_built_in(store, t)
}

fn type_value(store: &Store, o: Obj) -> String {
    match one(store, o, archforge_uml::typed_element::TYPE) {
        Some(t) if built_in(store, t) => name(store, t),
        Some(t) => store.uuid(t).map(|u| u.to_string()).unwrap_or_default(),
        None => String::new(),
    }
}

pub(crate) fn type_label(store: &Store, ty: &str) -> String {
    if ty.is_empty() {
        return tr("None");
    }
    match Uuid::parse(ty).and_then(|u| store.by_uuid(u)) {
        Some(t) => name(store, t),
        None => ty.to_string(),
    }
}

fn model_types(store: &Store) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = store
        .alive()
        .filter(|t| is_own_type(store, *t))
        .filter_map(|t| Some((store.uuid(t).ok()?.to_string(), name(store, t))))
        .filter(|(_, n)| !n.is_empty())
        .collect();
    out.sort_by_key(|a| a.1.to_lowercase());
    out
}

fn is_own_type(store: &Store, o: Obj) -> bool {
    let association = |c| store.universe().conforms(c, TypeRef::Class(archforge_uml::ASSOCIATION));
    archforge_uml::members::is_type(store, o) && !built_in(store, o) && !store.class_of(o).is_ok_and(association)
}

fn parameter_types(store: &Store, within: Option<Obj>) -> Vec<(String, String)> {
    within
        .map(|c| archforge_uml::templates::parameters(store, c))
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| {
            let e = archforge_uml::templates::element_of(store, p)?;
            Some((name(store, e), store.uuid(e).ok()?.to_string()))
        })
        .collect()
}

pub fn open(cx: &mut Ctx, class: Uuid, kind: MemberKind, target: Option<Uuid>) {
    let edit = edit_of(cx.session.as_ref().map(|s| s.doc()), class, kind, target);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.member = Some(edit);
    }
    cx.panels.menu = None;
}

pub fn edit_of(store: Option<&Store>, class: Uuid, kind: MemberKind, target: Option<Uuid>) -> MemberEdit {
    let mut edit = MemberEdit {
        kind,
        target,
        class,
        visibility: 0,
        name: String::new(),
        ty: String::new(),
        multiplicity: String::new(),
        is_static: false,
        is_abstract: false,
        is_leaf: false,
        params: Vec::new(),
        default: String::new(),
        written_default: String::new(),
        derived: false,
        read_only: false,
        ordered: false,
        unique: true,
        subsets: Vec::new(),
        redefines: Vec::new(),
        refused: None,
        refused_at: None,
        opened: true,
    };
    if let (Some(t), Some(store)) = (target, store)
        && let Some(o) = store.by_uuid(t)
    {
        edit.name = name(store, o);
        if kind == MemberKind::Literal {
            return edit;
        }
        edit.visibility = match store.get(o, archforge_uml::named_element::VISIBILITY) {
            Ok(Value::Enum(i)) => (i as usize).min(VISIBILITIES.len() - 1),
            _ => 0,
        };
        edit.is_static = flag(store, o, archforge_uml::feature::IS_STATIC);
        edit.is_leaf = archforge_uml::relations::is_leaf(store, o);
        match kind {
            MemberKind::Attribute => {
                edit.ty = type_value(store, o);
                edit.multiplicity = archforge_uml::figures::multiplicity(store, o);
                edit.default = archforge_uml::modifiers::default_text(store, o);
                edit.written_default = edit.default.clone();
                (edit.derived, edit.read_only, edit.ordered, edit.unique) = archforge_uml::modifiers::flags(store, o);
                let ids = |ts: Vec<Obj>| ts.into_iter().filter_map(|t| store.uuid(t).ok()).collect();
                edit.subsets = ids(archforge_uml::modifiers::subsets(store, o));
                edit.redefines = ids(archforge_uml::modifiers::redefines(store, o));
            }
            MemberKind::Literal => {}
            MemberKind::Operation => {
                edit.is_abstract = flag(store, o, archforge_uml::behavioral_feature::IS_ABSTRACT);
                let (params, ret) = parameters(store, o);
                edit.params = params
                    .into_iter()
                    .map(|p| ParamEdit {
                        name: name(store, p),
                        ty: type_value(store, p),
                        multiplicity: archforge_uml::figures::multiplicity(store, p),
                    })
                    .collect();
                edit.ty = ret.map(|r| type_value(store, r)).unwrap_or_default();
            }
        }
    }
    edit
}

pub(crate) fn member_of(store: &Store, o: Obj) -> Option<(Obj, MemberKind)> {
    let (c, _) = store.container(o).ok()??;
    let owner = store.class_of(c).ok()?;
    if !archforge_uml::is_classifier(owner) && owner != archforge_uml::STEREOTYPE {
        return None;
    }
    match store.class_of(o).ok()? {
        k if k == archforge_uml::PROPERTY && one(store, o, archforge_uml::property::ASSOCIATION).is_none() => Some((c, MemberKind::Attribute)),
        k if k == archforge_uml::OPERATION => Some((c, MemberKind::Operation)),
        k if k == archforge_uml::ENUMERATION_LITERAL && store.class_of(c).ok() == Some(archforge_uml::ENUMERATION) => Some((c, MemberKind::Literal)),
        _ => None,
    }
}

pub(crate) fn class_body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let (Some(class), Some(class_id)) = (subject.obj, subject.id) else { return };
    let kind = cx.session.as_ref().and_then(|s| Classifier::of(s.doc(), class)).unwrap_or_default();
    if kind == Classifier::AssociationClass {
        return crate::uml_relate::body(cx, ui, p, r, y, subject);
    }
    let width = r.width() - 2.0 * PAD;
    let half = ((width - 8.0) / 2.0).max(0.0);
    let (rename, key) = kind.rename_command();
    archforge_shell_api::panels::name_field_cx(cx, ui, p, pos2(r.left() + PAD, y), half, subject, rename, key);
    let field = crate::uml_nesting::owner_field(cx, ui, p, pos2(r.left() + PAD + half + 8.0, y), half, class);
    let mut y = y + 17.0 + FIELD + 12.0;
    if let Some(help) = cx.session.as_ref().and_then(|s| crate::uml_nesting::owner_help(s.doc(), class)) {
        let paint = ui.painter().clone();
        let g = ux::galley_rows(&paint, &help, types::CAPTION, p.text_muted, Some(width.max(0.0)), 4);
        let tall = g.size().y;
        paint.galley(pos2(r.left() + PAD, y), g, p.text_muted.into());
        y += tall + 14.0;
    }
    let visibility = if cx.session.as_ref().is_some_and(|s| !archforge_uml::members::is_built_in(s.doc(), class)) {
        let field = visibility_field(cx, ui, p, r, y, class, CLASS_VISIBILITY_ID);
        y = visibility_refusal(cx, ui, p, r, field.bottom() + 12.0, CLASS_VISIBILITY_ID);
        Some(field)
    } else {
        None
    };
    if kind == Classifier::Class {
        let was = cx.session.as_ref().is_some_and(|s| flag(s.doc(), class, archforge_uml::class::IS_ABSTRACT));
        let mut is_abstract = was;
        check_cx(cx, ui, p, pos2(r.left() + PAD, y), "workspace.properties.class.abstract", &tr("Abstract"), &mut is_abstract);
        y += 16.0 + 16.0;
        if is_abstract != was {
            match run_cx(cx, "uml.class.set", json!({ "class": class_id.to_string(), "abstract": is_abstract })) {
                Ok(_) => cx.panels.notice = None,
                Err(e) => cx.panels.notice = Some(e),
            }
        }
    }
    y = final_check(cx, ui, p, r, y, class, class_id);
    y = leaf_check(cx, ui, p, r, y, class, class_id);
    y = crate::uml_stereotypes::section_for(cx, ui, p, r, y, class);
    if cx.session.as_ref().is_some_and(|s| crate::uml_nesting::owns(s.doc(), class)) {
        y = crate::uml_nesting::nested_section(cx, ui, p, r, y, class, class_id);
    }
    if cx.session.as_ref().is_some_and(|s| s.doc().class_of(class).is_ok_and(archforge_uml::templates::can_be_template)) {
        y = crate::uml_templates::section_of(cx, ui, p, r, y, class, class_id);
    }
    if kind == Classifier::Enumeration {
        y = members_section(cx, ui, p, r, y, class, class_id, MemberKind::Literal);
    }
    if kind.takes_members() {
        let below = members_section(cx, ui, p, r, y, class, class_id, MemberKind::Attribute);
        y = members_section(cx, ui, p, r, below + 4.0, class, class_id, MemberKind::Operation);
    }
    if cx.session.as_ref().is_some_and(|s| archforge_uml::constraints::is_context(s.doc(), class)) {
        y = crate::uml_constraints::section_of(cx, ui, p, r, y + 4.0, class, class_id);
    }
    crate::uml_objects::instances_section(cx, ui, p, r, y + 4.0, class);
    crate::uml_nesting::owner_menu(cx, ui, p, field, class, class_id);
    if let Some(field) = visibility {
        visibility_menu(cx, ui, p, field, CLASS_VISIBILITY_ID, ("uml.classifier.set", "classifier"), class_id);
    }
}

pub const CLASS_VISIBILITY_ID: &str = "workspace.properties.class.visibility";
pub const PACKAGE_VISIBILITY_ID: &str = "workspace.properties.package.visibility";

const PACKAGED_VISIBILITIES: [&str; 2] = ["public", "private"];

fn visibility_field(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, id: &str) -> Rect {
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let shown = match cx.session.as_ref().and_then(|s| archforge_uml::commands::packaged_visibility(s.doc(), o)) {
        Some(archforge_uml::VisibilityKind::Public) => tr("Public"),
        Some(archforge_uml::VisibilityKind::Private) => tr("Private"),
        _ => String::new(),
    };
    select_field_cx(cx, ui, p, pos2(r.left() + PAD, y), width, id, &tr("Visibility"), &shown, menus::PACKAGED_VISIBILITY)
}

fn visibility_refusal(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, id: &str) -> f32 {
    match uml(cx.notation_states).and_then(|u| u.visibility_refused.clone()) {
        Some(why) => crate::uml_stereotypes::refusal(cx, ui, p, r.left() + PAD, y, (r.width() - 2.0 * PAD).max(0.0), &why, &format!("{id}.refusal")),
        None => y,
    }
}

fn visibility_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str, (command, key): (&str, &str), of: Uuid) {
    if cx.panels.menu != Some(menus::PACKAGED_VISIBILITY) {
        return;
    }
    let words = [tr("Public"), tr("Private")];
    let Some(&to) = menu_cx(cx, ui, p, field, id, &words).and_then(|i| PACKAGED_VISIBILITIES.get(i)) else { return };
    let refusal = crate::uml_imports::set_visibility(cx, ui, (command, key), of, to);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.visibility_refused = refusal;
    }
}

pub const FINAL_ID: &str = "workspace.properties.classifier.isFinalSpecialization";

fn final_check(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, class: Obj, class_id: Uuid) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    if archforge_uml::members::is_built_in(store, class) {
        return y;
    }
    let own = name(store, class);
    let was = archforge_uml::relations::is_final(store, class);
    let below: Vec<(Uuid, String)> = archforge_uml::relations::specializations(store, class)
        .into_iter()
        .filter_map(|(g, s)| Some((store.uuid(g).ok()?, name(store, s))))
        .collect();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    let explained = fmt(&tr("Nothing may specialise {name}. Shown as {final} after its name."), &[("name", &own)]);
    let refused = (uml(cx.notation_states).and_then(|uml| uml.final_refused) == Some(class_id) && !was && !below.is_empty())
        .then(|| final_refusal(&own, &below));
    let mut on = was;
    check_cx(cx, ui, p, pos2(left, y), FINAL_ID, &tr("No subclasses (final)"), &mut on);
    let described = match &refused {
        Some(why) => format!("{explained} {why}"),
        None => explained.clone(),
    };
    ui.ctx().accesskit_node_builder(archforge_shell_api::widgets::egui_id(FINAL_ID), |node| {
        node.set_role(egui::accesskit::Role::CheckBox);
        node.set_toggled(if was { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False });
        node.set_description(described);
        if refused.is_some() {
            node.set_invalid(egui::accesskit::Invalid::True);
        }
    });
    let paint = ui.painter().clone();
    let said = ux::galley_rows(&paint, &explained, types::CAPTION, p.text_muted, Some((width - 24.0).max(0.0)), 3);
    let tall = said.size().y;
    paint.galley(pos2(left + 24.0, y + 22.0), said, p.text_muted.into());
    y += 22.0 + tall + 12.0;
    if on != was {
        if on && !below.is_empty() {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.final_refused = Some(class_id);
            }
            ui.ctx().request_repaint();
        } else {
            match run_cx(cx, "uml.classifier.set", json!({ "classifier": class_id.to_string(), "final": on })) {
                Ok(_) => {
                    cx.panels.notice = None;
                    if let Some(uml) = uml_mut(cx.notation_states) {
                        uml.final_refused = None;
                    }
                }
                Err(e) => cx.panels.notice = Some(e),
            }
        }
    }
    if let Some(why) = refused {
        let text = ux::galley_rows(&paint, &why, types::SMALL, p.text, Some((width - 42.0).max(0.0)), 8);
        let card = Rect::from_min_size(pos2(left, y), vec2(width, text.size().y + 20.0));
        paint.rect_filled(card, 6.0, p.danger_tint);
        ux::icon_in(&paint, Rect::from_min_size(pos2(left + 10.0, y + 11.5), vec2(14.0, 14.0)), &icons::WARNING, p.danger);
        paint.galley(pos2(left + 32.0, y + 10.0), text, p.text.into());
        archforge_shell_api::widgets::record_visible(ui, cx.registry, &format!("{FINAL_ID}.refusal"), "text", card);
        y = card.bottom() + 12.0;
        let n = u64::try_from(below.len()).unwrap_or(u64::MAX);
        let label = trn("Select the generalization", "Select the {n} generalizations", n);
        let g = ux::galley(&paint, &label, types::UI, p.text, None);
        let b = Rect::from_min_size(pos2(left, y), vec2((g.size().x + 24.0).min(width), FIELD));
        paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        paint.galley(pos2(b.left() + 12.0, b.center().y - g.size().y / 2.0), g, p.text.into());
        if control_cx(cx, ui, &format!("{FINAL_ID}.select"), "button", b, true).accessible_name(label).clicked() {
            let ids: Vec<String> = below.iter().map(|(g, _)| g.to_string()).collect();
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.final_refused = None;
            }
            if let Err(e) = run_cx(cx, "view.select", json!({ "ids": ids })) {
                cx.panels.notice = Some(e);
            }
        }
        y = b.bottom() + 12.0;
    }
    y
}

pub(crate) fn final_refusal(name: &str, below: &[(Uuid, String)]) -> String {
    let names: Vec<&str> = below.iter().map(|(_, n)| n.as_str()).collect();
    let listed = match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => fmt(&tr("{names} and {last}"), &[("names", &rest.join(", ")), ("last", last)]),
        _ => names.join(", "),
    };
    let n = u64::try_from(below.len()).unwrap_or(u64::MAX);
    let has = fmt(
        &trn("{name} has {n} subclass: {subclasses}.", "{name} has {n} subclasses: {subclasses}.", n),
        &[("name", name), ("subclasses", &listed)],
    );
    let remove = trn("Remove that generalization before making it final.", "Remove those generalizations before making it final.", n);
    format!("{has} {remove}")
}

pub const LEAF_ID: &str = "workspace.properties.element.isLeaf";
pub const MEMBER_LEAF_ID: &str = "workspace.properties.member.isLeaf";

#[allow(clippy::too_many_arguments, reason = "a check box is drawn with its explanation and refusal")]
pub(crate) fn explained_check(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    was: bool,
    explained: &str,
    refused: Option<&str>,
) -> (bool, f32) {
    let mut on = was;
    check_cx(cx, ui, p, at, id, label, &mut on);
    let described = match refused {
        Some(why) => format!("{explained} {why}"),
        None => explained.to_string(),
    };
    ui.ctx().accesskit_node_builder(archforge_shell_api::widgets::egui_id(id), |node| {
        node.set_role(egui::accesskit::Role::CheckBox);
        node.set_toggled(if was { egui::accesskit::Toggled::True } else { egui::accesskit::Toggled::False });
        node.set_description(described);
        if refused.is_some() {
            node.set_invalid(egui::accesskit::Invalid::True);
        }
    });
    let paint = ui.painter().clone();
    let said = ux::galley_rows(&paint, explained, types::CAPTION, p.text_muted, Some((width - 24.0).max(0.0)), 3);
    let tall = said.size().y;
    paint.galley(pos2(at.x + 24.0, at.y + 22.0), said, p.text_muted.into());
    let mut y = at.y + 22.0 + tall + 12.0;
    if let Some(why) = refused {
        let text = ux::galley_rows(&paint, why, types::SMALL, p.text, Some((width - 42.0).max(0.0)), 8);
        let card = Rect::from_min_size(pos2(at.x, y), vec2(width, text.size().y + 20.0));
        paint.rect_filled(card, 6.0, p.danger_tint);
        ux::icon_in(&paint, Rect::from_min_size(pos2(at.x + 10.0, y + 11.5), vec2(14.0, 14.0)), &icons::WARNING, p.danger);
        paint.galley(pos2(at.x + 32.0, y + 10.0), text, p.text.into());
        archforge_shell_api::widgets::record_visible(ui, cx.registry, &format!("{id}.refusal"), "text", card);
        y = card.bottom() + 12.0;
    }
    (on, y)
}

pub fn leaf_refusal(by: &[String]) -> String {
    let listed = match by.split_last() {
        Some((last, rest)) if !rest.is_empty() => fmt(&tr("{names} and {last}"), &[("names", &rest.join(", ")), ("last", last)]),
        _ => by.join(", "),
    };
    let n = u64::try_from(by.len()).unwrap_or(u64::MAX);
    fmt(
        &trn("{names} redefines it. Remove that redefinition first.", "{names} redefine it. Remove those redefinitions first.", n),
        &[("names", &listed)],
    )
}

pub(crate) fn redefiner_names(store: &Store, o: Obj) -> Vec<String> {
    archforge_uml::relations::redefiners(store, o).into_iter().map(|r| archforge_uml::relations::redefiner_name(store, r)).collect()
}

fn leaf_check(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, class: Obj, class_id: Uuid) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    if archforge_uml::members::is_built_in(store, class) {
        return y;
    }
    let was = archforge_uml::relations::is_leaf(store, class);
    let by = redefiner_names(store, class);
    let explained = fmt(&tr("A subclass could not redefine {name} where it is inherited. Shown as {leaf}."), &[("name", &name(store, class))]);
    let refused = (uml(cx.notation_states).and_then(|uml| uml.leaf_refused) == Some(class_id) && !was && !by.is_empty()).then(|| leaf_refusal(&by));
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let (on, y) =
        explained_check(cx, ui, p, pos2(r.left() + PAD, y), width, LEAF_ID, &tr("No redefinition (leaf)"), was, &explained, refused.as_deref());
    if on != was {
        if on && !by.is_empty() {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.leaf_refused = Some(class_id);
            }
            ui.ctx().request_repaint();
        } else {
            match run_cx(cx, "uml.classifier.set", json!({ "classifier": class_id.to_string(), "leaf": on })) {
                Ok(_) => {
                    cx.panels.notice = None;
                    if let Some(uml) = uml_mut(cx.notation_states) {
                        uml.leaf_refused = None;
                    }
                }
                Err(e) => cx.panels.notice = Some(e),
            }
        }
    }
    y
}

pub(crate) fn package_body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let (Some(package), Some(package_id)) = (subject.obj, subject.id) else { return };
    let width = r.width() - 2.0 * PAD;
    archforge_shell_api::panels::name_field_cx(cx, ui, p, pos2(r.left() + PAD, y), width, subject, "uml.package.rename", "package");
    let (here, choices) = match cx.session.as_ref() {
        Some(s) => {
            let store = s.doc();
            let here = archforge_uml::commands::package_of(store, package).map(|p| package_parts(store, p)).unwrap_or_default();
            let choices: Vec<(Uuid, Vec<String>)> = archforge_uml::commands::all_packages(store)
                .into_iter()
                .filter(|o| !archforge_uml::commands::is_within(store, *o, package))
                .filter_map(|o| Some((store.uuid(o).ok()?, package_parts(store, o))))
                .collect();
            (here, choices)
        }
        None => (Vec::new(), Vec::new()),
    };
    let parent_id = "workspace.properties.package.parent";
    let field = archforge_shell_api::panels::path_select_field_cx(
        cx,
        ui,
        p,
        pos2(r.left() + PAD, y + 17.0 + FIELD + 12.0),
        width,
        parent_id,
        &tr("Parent package"),
        &here,
        menus::PACKAGE_PARENT,
    );
    let visibility = visibility_field(cx, ui, p, r, field.bottom() + 12.0, package, PACKAGE_VISIBILITY_ID);
    let below = visibility_refusal(cx, ui, p, r, visibility.bottom() + 12.0, PACKAGE_VISIBILITY_ID);
    if let Some(id) = subject.id {
        let below = default_diagram_field(cx, ui, p, r, below, package, id);
        let below = crate::uml_stereotypes::section_for(cx, ui, p, r, below + 4.0, package);
        let below = crate::uml_profiles::applied_section(cx, ui, p, r, below, package, id);
        let below = crate::uml_constraints::section_of(cx, ui, p, r, below, package, id);
        archforge_shell_api::panels::problems_section_cx(cx, ui, p, r, below + 4.0, package);
    }
    if cx.panels.menu == Some(menus::PACKAGE_PARENT) {
        let (ids, paths): (Vec<Uuid>, Vec<Vec<String>>) = choices.iter().cloned().unzip();
        if let Some(i) = archforge_shell_api::panels::menu_paths_cx(cx, ui, p, field, parent_id, &paths, &ids)
            && let Some((to, _)) = choices.get(i)
        {
            let to = cx.session.as_ref().and_then(|s| s.doc().by_uuid(*to));
            if let Some(to) = to {
                cx.panels.notice = crate::uml_package_nav::move_package(cx, package, to).err();
            }
        }
    }
    visibility_menu(cx, ui, p, visibility, PACKAGE_VISIBILITY_ID, ("uml.package.set", "package"), package_id);
}

pub const DEFAULT_DIAGRAM_ID: &str = "workspace.properties.package.defaultDiagram";

pub(crate) fn default_diagram_field(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, package: Obj, id: Uuid) -> f32 {
    use archforge_uml::defaults::{BindingProblem, DefaultDiagram, resolve};
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let now = resolve(store, package);
    let bound = match now {
        Ok(DefaultDiagram::Bound(d)) => Some(d),
        _ => None,
    };
    let shown = match &now {
        Ok(DefaultDiagram::Bound(d)) => name(store, *d),
        Ok(DefaultDiagram::NoDiagramYet | DefaultDiagram::DoesNotApply) => crate::uml_said::no_structure_diagram(),
        Err(BindingProblem::Missing) => tr("No default diagram"),
        Err(_) => tr("No valid default diagram"),
    };
    let package_name = name(store, package);
    let nothing = match &now {
        Ok(DefaultDiagram::Bound(_)) | Err(BindingProblem::Missing) => false,
        Ok(DefaultDiagram::NoDiagramYet | DefaultDiagram::DoesNotApply) => true,
        Err(_) => !archforge_uml::defaults::has_eligible(store, package),
    };
    let mend = now.is_err() && !cx.looking_only;
    let none_said = nothing
        .then(|| fmt(&tr("{package} has no UML structure diagram of its own to choose. Create one for it first."), &[("package", &package_name)]));
    let off = cx.looking_only.then(|| archforge_shell_api::panels::off_words_cx(&cx.cx_ref()));
    let why_off = off.clone().or_else(|| none_said.clone());
    let refused = uml(cx.notation_states).and_then(|u| u.default_refused.clone()).filter(|(of, _)| *of == id).map(|(_, why)| why);
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let label = tr("Default diagram");
    let at = pos2(r.left() + PAD, y);
    let field = match &why_off {
        Some(why) => disabled_select(cx, ui, p, at, width, &label, &shown, why),
        None => archforge_shell_api::panels::path_select_field_cx(
            cx,
            ui,
            p,
            at,
            width,
            DEFAULT_DIAGRAM_ID,
            &label,
            std::slice::from_ref(&shown),
            menus::PACKAGE_DEFAULT,
        ),
    };
    let said = fmt(&tr("Default diagram of {package}: {diagram}"), &[("package", &package_name), ("diagram", &shown)]);
    ui.ctx().accesskit_node_builder(widgets::egui_id(DEFAULT_DIAGRAM_ID), |node| {
        node.set_label(said);
        if why_off.is_some() {
            node.set_disabled();
        }
        if let Some(why) = &refused {
            node.set_description(why.as_str());
            node.set_invalid(egui::accesskit::Invalid::True);
        } else if let Some(why) = &why_off {
            node.set_description(why.as_str());
        }
    });
    let mut below = field.bottom() + 12.0;
    if mend {
        below = default_fixes(cx, ui, p, pos2(field.left(), field.bottom() + 6.0), package, id, !nothing);
    } else if let Some(none) = none_said.as_ref().filter(|_| off.is_none()) {
        let paint = ui.painter().clone();
        let text = ux::galley_rows(&paint, none, types::CAPTION, p.text_muted, Some(width), 6);
        let at = Rect::from_min_size(pos2(field.left(), field.bottom() + 6.0), text.size());
        paint.galley(at.min, text, p.text_muted.into());
        widgets::record_visible(ui, cx.registry, &format!("{DEFAULT_DIAGRAM_ID}.none"), "text", at);
        below = at.bottom() + 12.0;
    }
    if let Some(why) = &refused {
        let paint = ui.painter().clone();
        let text = ux::galley_rows(&paint, why, types::SMALL, p.text, Some((width - 42.0).max(0.0)), 8);
        let card = Rect::from_min_size(pos2(field.left(), below), vec2(width, text.size().y + 20.0));
        paint.rect_filled(card, 6.0, p.danger_tint);
        ux::icon_in(&paint, Rect::from_min_size(pos2(card.left() + 10.0, card.top() + 11.5), vec2(14.0, 14.0)), &icons::WARNING, p.danger);
        paint.galley(pos2(card.left() + 32.0, card.top() + 10.0), text, p.text.into());
        widgets::record_visible(ui, cx.registry, &format!("{DEFAULT_DIAGRAM_ID}.refusal"), "text", card);
        below = card.bottom() + 12.0;
    }
    if cx.panels.menu != Some(menus::PACKAGE_DEFAULT) {
        return below;
    }
    let open = cx.session.as_ref().filter(|_| !cx.looking_only).map(|s| (default_choices(s.doc(), package), package_parts(s.doc(), package)));
    let Some((choices, owner)) = open.filter(|(choices, _)| !choices.is_empty()) else {
        cx.panels.menu = None;
        return below;
    };
    let names: Vec<String> = choices.iter().map(|(_, n)| n.clone()).collect();
    let notes = vec![owner.join(archforge_shell_api::panels::PATH_SEP); names.len()];
    let note_parts = vec![owner; names.len()];
    let picked = archforge_shell_api::panels::menu_noted_cx(cx, ui, p, field, DEFAULT_DIAGRAM_ID, &names, &notes, &note_parts);
    let Some(&(chosen, _)) = picked.and_then(|i| choices.get(i)) else { return below };
    if Some(chosen) == bound {
        return below;
    }
    let Some(session) = cx.session.as_ref() else { return below };
    let (Ok(diagram), at) = (session.doc().uuid(chosen), session.token()) else { return below };
    let revision = json!({ "history": at.history, "revision": at.revision });
    let params = json!({ "package": id.to_string(), "diagram": diagram.to_string(), "expected_revision": revision });
    let refusal = run_cx(cx, "uml.package.default.set", params).err();
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.default_refused = refusal.map(|why| (id, why));
    }
    ui.ctx().request_repaint();
    below
}

fn default_fixes(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, package: Obj, id: Uuid, choose: bool) -> f32 {
    let mut x = at.x - 6.0;
    let choose_id = format!("{DEFAULT_DIAGRAM_ID}.choose");
    if choose {
        let words = tr("Choose…");
        if archforge_shell_api::panels::ghost_button_cx(cx, ui, p, pos2(x, at.y), &choose_id, &icons::CHEVRON_DOWN, &words) {
            cx.panels.menu = Some(menus::PACKAGE_DEFAULT);
        }
        x += 6.0 + 14.0 + 7.0 + ux::galley(ui.painter(), &words, types::UI, p.text, None).size().x + 8.0 + 8.0;
        ui.ctx().accesskit_node_builder(widgets::egui_id(&choose_id), |node| node.set_label(words));
    }
    let new_id = format!("{DEFAULT_DIAGRAM_ID}.new");
    let words = tr("New diagram");
    let made = archforge_shell_api::panels::ghost_button_cx(cx, ui, p, pos2(x, at.y), &new_id, &icons::PLUS, &words);
    ui.ctx().accesskit_node_builder(widgets::egui_id(&new_id), |node| node.set_label(words));
    if made && let Some(session) = cx.session.as_mut() {
        let own: String = name(session.doc(), package).chars().take(archforge_diagram::rules::MAX_NAME).collect();
        let at = session.token();
        let revision = json!({ "history": at.history, "revision": at.revision });
        let out = session.batch(&tr("New default diagram"), |b| {
            let made = b.execute("diagram.add", &json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": id.to_string(), "name": own }))?;
            let diagram = made.get("id").cloned().unwrap_or_default();
            b.execute("uml.package.default.set", &json!({ "package": id.to_string(), "diagram": diagram, "expected_revision": revision }))?;
            Ok(())
        });
        let refusal = out.err().map(|e| archforge_shell_api::panels::refusal(cx.notation_uis, &e));
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.default_refused = refusal.map(|why| (id, why));
        }
        ui.ctx().request_repaint();
    }
    at.y + 24.0 + 12.0
}

#[allow(clippy::too_many_arguments, reason = "a field is drawn at its place and width with its words")]
fn disabled_select(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, width: f32, label: &str, value: &str, why: &str) -> Rect {
    let paint = ui.painter();
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width, FIELD));
    paint.rect_filled(field, 6.0, p.field);
    ux::text_mid(paint, field.left() + 8.0, field.center().y, value, types::SMALL, p.text, Some((width - 36.0).max(0.0)));
    ux::icon_mid(paint, pos2(field.right() - 14.0, field.center().y), &icons::CHEVRON_DOWN, p.text_muted);
    widgets::record_visible(ui, cx.registry, DEFAULT_DIAGRAM_ID, "select", field);
    let _ = ui.interact(field, widgets::egui_id(DEFAULT_DIAGRAM_ID), egui::Sense::hover()).on_hover_text(why);
    field
}

#[cfg(test)]
thread_local! {
    pub(crate) static DEFAULT_CHOICES_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn default_choices(store: &Store, package: Obj) -> Vec<(Obj, String)> {
    #[cfg(test)]
    DEFAULT_CHOICES_BUILT.with(|n| n.set(n.get() + 1));
    archforge_uml::defaults::eligible(store, package).into_iter().map(|d| (d, name(store, d))).collect()
}

pub(crate) fn path_below_root(store: &Store, package: Obj) -> Vec<String> {
    let root = archforge_uml::commands::root_package(store);
    let parent = |p: Obj| archforge_uml::commands::package_of(store, p).filter(|up| Some(*up) != root);
    path_parts(package, parent, |p| name(store, p))
}

pub fn package_parts(store: &Store, package: Obj) -> Vec<String> {
    path_parts(package, |p| archforge_uml::commands::package_of(store, p), |p| name(store, p))
}

#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place, from its label and what is chosen")]
pub(crate) fn package_select(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    path: &[String],
    menu: MenuId,
) -> Rect {
    owner_select(cx, ui, p, at, width, id, label, path, "", menu)
}

#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place, from its label and what is chosen")]
pub(crate) fn owner_select(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    id: &str,
    label: &str,
    path: &[String],
    kind: &str,
    menu: MenuId,
) -> Rect {
    let was_open = cx.panels.menu == Some(menu);
    if was_open {
        crate::uml_object_pick::take_keys(cx, ui);
    }
    let field = panels::owner_select_field_cx(cx, ui, p, at, width, id, label, path, kind, menu);
    if cx.panels.menu == Some(menu) && !was_open {
        crate::uml_object_pick::open(cx);
        ui.memory_mut(|m| m.request_focus(widgets::egui_id(id)));
        ui.ctx().request_repaint();
    }
    field
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OwnerRow {
    pub id: Uuid,
    pub path: Vec<String>,
    pub face: Option<OwnerFace>,
    pub why: Option<String>,
}

impl OwnerRow {
    pub(crate) fn kind(&self) -> &str {
        self.face.as_ref().map_or("", |face| face.word.as_str())
    }

    fn notes(&self) -> [&str; 2] {
        [self.kind(), self.why.as_deref().unwrap_or_default()]
    }

    fn said(&self) -> String {
        widgets::row_name([self.path.join(PATH_SEP).as_str()].into_iter().chain(self.notes()))
    }

    fn texts(&self) -> impl Iterator<Item = &str> {
        self.path.iter().map(String::as_str).chain([self.kind()])
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Left {
    of: Vec<Uuid>,
    ids: Vec<String>,
    paths: Vec<Vec<String>>,
    items: Vec<String>,
    notes: Vec<String>,
    refused: Vec<bool>,
    icons: Vec<&'static ux::Icon>,
    telling: Vec<Vec<usize>>,
}

#[derive(Debug, Default)]
pub(crate) struct OwnerList {
    rows: Vec<OwnerRow>,
    read_for: Option<(Revision, &'static str)>,
    folded: HashMap<String, Folded>,
    telling: Vec<Vec<usize>>,
    narrowed: Option<(String, Left)>,
    listed: Option<(String, Vec<String>)>,
}

pub(crate) struct Listed<'a> {
    pub id: &'a str,
    pub field: egui::Id,
    pub typed: &'a str,
    pub none: &'a str,
    pub off: bool,
}

impl OwnerList {
    pub(crate) fn of(rows: Vec<OwnerRow>) -> OwnerList {
        OwnerList { rows, ..OwnerList::default() }
    }

    pub(crate) fn follow(&mut self, token: Revision, rows: impl FnOnce() -> Vec<OwnerRow>) {
        let now = (token, language());
        if self.read_for == Some(now) {
            return;
        }
        if self.read_for.is_some_and(|(_, spoken)| spoken != now.1) {
            self.folded.clear();
        }
        self.rows = rows();
        self.telling.clear();
        self.narrowed = None;
        self.read_for = Some(now);
    }

    pub(crate) fn row(&self, id: Uuid) -> Option<&OwnerRow> {
        self.rows.iter().find(|row| row.id == id)
    }

    fn left(&mut self, by: &str) -> Left {
        let wanted = Typed::words(&by.replace(['›', '·'], " "));
        for text in self.rows.iter().filter(|_| !wanted.is_empty()).flat_map(OwnerRow::texts) {
            if !self.folded.contains_key(text) {
                self.folded.insert(text.to_string(), fold(text));
            }
        }
        let found = |row: &&OwnerRow| wanted.in_folded(&row.texts().filter_map(|text| self.folded.get(text)).collect::<Vec<_>>());
        let mut left = Left::default();
        for (i, row) in self.rows.iter().enumerate().filter(|(_, row)| found(row)) {
            left.of.push(row.id);
            left.ids.push(row.id.to_string());
            left.items.push(row.path.join(PATH_SEP));
            left.paths.push(row.path.clone());
            left.notes.push(widgets::row_name(row.notes()));
            left.refused.push(row.why.is_some());
            left.icons.extend(row.face.as_ref().map(|face| face.icon));
            left.telling.extend(self.telling.get(i).cloned());
        }
        left
    }

    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(crate) fn listed(&mut self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, by: &Listed<'_>) -> Option<Uuid> {
        let Listed { id, field, typed, none, off } = *by;
        if self.telling.is_empty() {
            self.telling = telling(&self.rows);
        }
        if self.narrowed.as_ref().is_none_or(|(narrowed, _)| narrowed != typed) {
            let left = self.left(typed);
            match self.listed.take().filter(|(before, _)| before == typed) {
                Some((_, before)) => panels::menu_list_changed(cx.panels, id, r.height(), &before, &left.ids),
                None => panels::menu_reach(cx.panels, id, (!left.of.is_empty()).then_some(0)),
            }
            self.listed = Some((typed.to_string(), left.ids.clone()));
            self.narrowed = Some((typed.to_string(), left));
        }
        let (_, left) = self.narrowed.as_ref()?;
        let list = panels::Filtered {
            items: &left.items,
            ids: &left.ids,
            item_parts: &left.paths,
            item_telling: &left.telling,
            notes: &left.notes,
            notes_kept: true,
            refused: &left.refused,
            icons: &left.icons,
            none,
            off,
            ..panels::Filtered::default()
        };
        let picked = panels::menu_list_cx(cx, ui, p, r, id, &list);
        if let Some(row) = panels::menu_active(cx.panels, id) {
            ui.ctx().accesskit_node_builder(field, |node| node.set_active_descendant(row.accesskit_id()));
        }
        picked.and_then(|row| left.of.get(row)).copied()
    }

    pub(crate) fn menu(&mut self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str, current: Option<Uuid>) -> Option<Uuid> {
        let (filter, changed) = crate::uml_object_pick::narrowed_by(cx)?;
        let kept = self.narrowed.take().filter(|(by, _)| *by == filter);
        let (_, left) = &*match kept {
            Some(kept) => self.narrowed.insert(kept),
            None => {
                let left = self.left(&filter);
                self.narrowed.insert((filter.clone(), left))
            }
        };
        let current = current.and_then(|id| left.of.iter().position(|of| *of == id));
        if changed {
            panels::menu_reach(cx.panels, id, if filter.is_empty() { current } else { (!left.of.is_empty()).then_some(0) });
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        }
        let line = if filter.is_empty() { tr("Type to filter") } else { fmt(&tr("Filter: {text}"), &[("text", &filter)]) };
        let menu = panels::Filtered {
            line: &line,
            typed: !filter.is_empty(),
            items: &left.items,
            ids: &left.ids,
            item_parts: &left.paths,
            notes: &left.notes,
            notes_kept: true,
            refused: &left.refused,
            current,
            icons: &left.icons,
            widest: panels::widest(ui, p, self.rows.iter().map(OwnerRow::said)),
            none: &tr("No matches"),
            ..panels::Filtered::default()
        };
        match panels::menu_held_cx(cx, ui, p, field, id, &menu) {
            panels::Headed::Picked(row) => left.of.get(row).copied(),
            panels::Headed::Open | panels::Headed::Closed { .. } => None,
        }
    }
}

fn telling(rows: &[OwnerRow]) -> Vec<Vec<usize>> {
    let (mut next, mut ways) = (HashMap::new(), vec![0_usize]);
    let mut walked = Vec::with_capacity(rows.len());
    for row in rows {
        let (mut at, mut forks) = (0, Vec::with_capacity(row.path.len() + 2));
        let from_the_end = [row.kind()].into_iter().chain(row.path.iter().rev().map(String::as_str));
        for name in from_the_end.map(Some).chain([None]) {
            forks.push(at);
            at = *next.entry((at, name)).or_insert_with(|| {
                ways.iter_mut().skip(at).take(1).for_each(|n| *n += 1);
                ways.push(0);
                ways.len() - 1
            });
        }
        walked.push(forks);
    }
    let forked = |from: &usize| ways.get(*from).is_some_and(|n| *n > 1);
    let parts = |(row, forks): (&OwnerRow, &Vec<usize>)| {
        let parts = forks.iter().skip(1).zip((0..row.path.len()).rev());
        parts.filter(|(from, _)| forked(from)).map(|(_, part)| part).collect()
    };
    rows.iter().zip(&walked).map(parts).collect()
}

pub(crate) fn package_rows(store: &Store) -> Vec<OwnerRow> {
    let row = |package| Some(OwnerRow { id: store.uuid(package).ok()?, path: package_parts(store, package), face: None, why: None });
    archforge_uml::commands::all_packages(store).into_iter().filter_map(row).collect()
}

pub(crate) fn package_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str) -> Option<Uuid> {
    let rows = package_rows(cx.session.as_ref()?.doc());
    OwnerList::of(rows).menu(cx, ui, p, field, id, None)
}

pub fn path_parts<T: Copy + Eq + std::hash::Hash>(start: T, parent: impl Fn(T) -> Option<T>, name: impl Fn(T) -> String) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut names = Vec::new();
    let mut at = Some(start);
    while let Some(p) = at.filter(|p| seen.insert(*p)) {
        names.push(name(p));
        at = parent(p);
    }
    names.reverse();
    names
}

#[allow(clippy::too_many_arguments, reason = "a section is drawn into the panel for its class and kind")]
pub(crate) fn members_section(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    r: Rect,
    mut y: f32,
    class: Obj,
    class_id: Uuid,
    kind: MemberKind,
) -> f32 {
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let plain = ux::Marks::default();
    let rows: Vec<(Uuid, String, ux::Marks)> = match kind {
        MemberKind::Attribute => attributes(store, class)
            .into_iter()
            .filter_map(|a| {
                let marks = ux::Marks { underlined: archforge_uml::figures::is_static(store, a), ..plain };
                Some((store.uuid(a).ok()?, archforge_uml::figures::member_text(store, a), marks))
            })
            .collect(),
        MemberKind::Operation => operations(store, class)
            .into_iter()
            .filter_map(|o| {
                let marks = ux::Marks {
                    slanted: flag(store, o, archforge_uml::behavioral_feature::IS_ABSTRACT),
                    underlined: archforge_uml::figures::is_static(store, o),
                    ..plain
                };
                Some((store.uuid(o).ok()?, archforge_uml::figures::member_text(store, o), marks))
            })
            .collect(),
        MemberKind::Literal => {
            archforge_uml::commands::literals(store, class).into_iter().filter_map(|l| Some((store.uuid(l).ok()?, name(store, l), plain))).collect()
        }
    };
    let (title, add, hint, row_id) = match kind {
        MemberKind::Attribute => (tr("Attributes · {n}"), "workspace.properties.attributes.add", "Add attribute", "workspace.properties.attribute"),
        MemberKind::Operation => (tr("Operations · {n}"), "workspace.properties.operations.add", "Add operation", "workspace.properties.operation"),
        MemberKind::Literal => (tr("Literals · {n}"), "workspace.properties.literals.add", "Add literal", "workspace.properties.literal"),
    };
    let stereotype = archforge_uml::profiles::is_stereotype(store, class);
    let (title, hint) = if stereotype && kind == MemberKind::Attribute { (tr("Properties · {n}"), "Add property") } else { (title, hint) };
    let title = fmt(&title, &[("n", &rows.len().to_string())]);
    let Some(next) = section_cx(cx, ui, p, r, y, &title, Some((add, hint))) else {
        open(cx, class_id, kind, None);
        return y + 50.0;
    };
    y = next - 6.0;
    let editing =
        |cx: &Ctx| uml(cx.notation_states).and_then(|uml| uml.member.as_ref()).filter(|e| e.kind == kind && e.class == class_id).map(|e| e.target);
    let chosen = archforge_shell_api::panels::selected_id_cx(&cx.cx_ref());
    if rows.is_empty() && kind == MemberKind::Literal && editing(cx) != Some(None) {
        ux::text(&paint, pos2(r.left() + PAD + 10.0, y + 9.0), &tr("No literals yet"), types::UI, p.text_muted, Some(width));
        y += ROW;
    }
    for (id, text, marks) in &rows {
        if editing(cx) == Some(Some(*id)) {
            y = editor(cx, ui, p, r, y);
            continue;
        }
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        let key = format!("{row_id}.{id}");
        let resp = control_cx(cx, ui, &key, "row", row, true).accessible_name(text.as_str());
        let resp = if kind == MemberKind::Literal { resp.on_hover_text(text.as_str()) } else { resp };
        if Some(*id) == chosen {
            paint.rect_filled(row, 6.0, p.accent_tint);
        } else if resp.contains_pointer() {
            paint.rect_filled(row, 6.0, p.page);
        }
        let at = pos2(row.left() + 10.0, row.top() + 9.0);
        let room = Some((width - 50.0).max(0.0));
        ux::text_marked(&paint, at, text, types::UI, p.text, room, *marks);
        if archforge_shell_api::panels::edit_button_cx(cx, ui, p, row, &key, resp.contains_pointer()) || resp.double_clicked() {
            archforge_shell_api::panels::select_element_cx(cx, *id);
            open(cx, class_id, kind, Some(*id));
        } else if resp.clicked() {
            archforge_shell_api::panels::select_element_cx(cx, *id);
        }
        y += ROW;
    }
    if editing(cx) == Some(None) {
        y = editor(cx, ui, p, r, y);
    }
    y + 10.0
}

pub fn type_choices(store: &Store, within: Option<Obj>) -> Vec<(String, String)> {
    std::iter::once((tr("None"), String::new()))
        .chain(parameter_types(store, within))
        .chain(BUILT_IN.iter().map(|b| (b.to_string(), b.to_string())))
        .chain(model_types(store).into_iter().map(|(id, n)| (n, id)))
        .collect()
}

pub fn type_notes(store: &Store, choices: &[(String, String)]) -> Vec<Vec<String>> {
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (label, value) in choices {
        if !value.is_empty() {
            *counts.entry(label.to_lowercase()).or_default() += 1;
        }
    }
    choices
        .iter()
        .map(|(label, value)| {
            if Uuid::parse(value).and_then(|u| store.by_uuid(u)).is_some_and(|t| archforge_uml::templates::is_parameter_element(store, t)) {
                return vec![tr("template parameter")];
            }
            if value.is_empty() || counts.get(&label.to_lowercase()).copied().unwrap_or(0) < 2 {
                return Vec::new();
            }
            match Uuid::parse(value).and_then(|u| store.by_uuid(u)) {
                Some(t) => {
                    let mut parts = archforge_uml::nesting::home_package(store, t).map(|p| path_below_root(store, p)).unwrap_or_default();
                    parts.extend(archforge_uml::nesting::owner_chain(store, t).into_iter().map(|o| name(store, o)));
                    parts
                }
                None => vec![tr("built-in")],
            }
        })
        .collect()
}

pub(crate) fn types_named(store: &Store, name: &str, within: Option<Obj>) -> Vec<String> {
    let own = store
        .alive()
        .filter(|t| is_own_type(store, *t) && same_name(&self::name(store, *t), name))
        .filter_map(|t| store.uuid(t).ok().map(|u| u.to_string()));
    let builtin = BUILT_IN.iter().find(|b| same_name(b, name)).map(|b| b.to_string());
    let params = parameter_types(store, within).into_iter().filter(|(n, _)| same_name(n, name)).map(|(_, id)| id);
    params.chain(builtin).chain(own).collect()
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TypeChoices {
    pub project: Option<Uuid>,
    pub history: u64,
    pub revision: u64,
    pub language: &'static str,
    pub within: Option<Uuid>,
    pub labels: Vec<String>,
    pub values: Vec<String>,
    pub notes: Vec<String>,
    pub note_parts: Vec<Vec<String>>,
}

pub fn choices_for_menu(cx: &mut Ctx, within: Option<Uuid>) -> TypeChoices {
    let Some(session) = cx.session.as_ref() else { return TypeChoices::default() };
    let store = session.doc();
    let project = archforge_uml::commands::model(store).ok().and_then(|m| store.uuid(m).ok());
    let (history, revision) = (session.history(), session.revision());
    let language = archforge_shell_api::i18n::language();
    match uml_mut(cx.notation_states).and_then(|uml| uml.type_choices.take()) {
        Some(kept)
            if kept.project == project
                && kept.history == history
                && kept.revision == revision
                && kept.language == language
                && kept.within == within =>
        {
            kept
        }
        _ => {
            let choices = type_choices(store, within.and_then(|w| store.by_uuid(w)));
            let note_parts = type_notes(store, &choices);
            let notes = note_parts.iter().map(|parts| parts.join(archforge_shell_api::panels::PATH_SEP)).collect();
            let (labels, values) = choices.into_iter().unzip();
            TypeChoices { project, history, revision, language, within, labels, values, notes, note_parts }
        }
    }
}

pub fn keep_choices(cx: &mut Ctx, choices: TypeChoices) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.type_choices = Some(choices);
    }
}

#[allow(clippy::too_many_arguments, reason = "a menu is drawn for its field, id, value and the classifier typed in")]
pub(crate) fn type_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str, ty: &mut String, which: MenuId, within: Option<Uuid>) {
    if cx.panels.menu != Some(which) {
        return;
    }
    let choices = choices_for_menu(cx, within);
    let stereotype = uml(cx.notation_states)
        .and_then(|uml| uml.member.as_ref())
        .and_then(|e| cx.session.as_ref().and_then(|s| s.doc().by_uuid(e.class).map(|c| archforge_uml::profiles::is_stereotype(s.doc(), c))))
        .unwrap_or(false);
    let offered: Vec<usize> = (0..choices.values.len())
        .filter(|i| {
            !stereotype
                || choices.values.get(*i).is_none_or(|v| {
                    cx.session.as_ref().is_none_or(|s| match Uuid::parse(v).and_then(|u| s.doc().by_uuid(u)) {
                        Some(t) => s
                            .doc()
                            .class_of(t)
                            .is_ok_and(|c| c == archforge_uml::PRIMITIVE_TYPE || c == archforge_uml::ENUMERATION || c == archforge_uml::DATA_TYPE),
                        None => true,
                    })
                })
        })
        .collect();
    let pick = |v: &[String]| offered.iter().filter_map(|i| v.get(*i).cloned()).collect::<Vec<String>>();
    let (labels, notes) = (pick(&choices.labels), pick(&choices.notes));
    let note_parts: Vec<Vec<String>> = offered.iter().filter_map(|i| choices.note_parts.get(*i).cloned()).collect();
    if let Some(i) = archforge_shell_api::panels::menu_noted_cx(cx, ui, p, field, id, &labels, &notes, &note_parts) {
        *ty = offered.get(i).and_then(|i| choices.values.get(*i)).cloned().unwrap_or_default();
    }
    keep_choices(cx, choices);
}

#[allow(clippy::too_many_arguments, reason = "a field is drawn with its text and limit")]
fn bare_field(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    field: Rect,
    id: &str,
    (name, hint): (&str, &str),
    text: &mut String,
    limit: usize,
) -> bool {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 6.0, p.field);
    widgets::record_visible(ui, cx.registry, id, "field", field);
    let inner = field_inner(ui, field);
    let edit = egui::TextEdit::singleline(text)
        .id(widgets::egui_id(id))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .char_limit(limit)
        .hint_text(egui::RichText::new(hint).color(p.text_muted).font(types::SMALL.font()))
        .desired_width(inner.width());
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let _ = (*out.response).clone().accessible_name(name);
    if out.response.has_focus() {
        paint.rect_stroke(field, 6.0, Stroke::new(1.0, p.focus), StrokeKind::Inside);
    }
    (out.response.has_focus() || out.response.lost_focus()) && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

#[allow(clippy::too_many_arguments, reason = "the select is drawn at its place, under its id, with its name, its value and its menu")]
fn bare_select(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str, label: &str, value: &str, which: MenuId) {
    let paint = ui.painter();
    paint.rect_filled(field, 6.0, p.field);
    ux::text_mid(paint, field.left() + 8.0, field.center().y, value, types::SMALL, p.text, Some((field.width() - 30.0).max(0.0)));
    ux::icon_mid(paint, pos2(field.right() - 12.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    let resp = control_cx(cx, ui, id, "select", field, true).accessible_name(format!("{label}: {value}"));
    focus_ring(paint, p, field, 6.0, &resp);
    if resp.clicked() {
        cx.panels.menu = if cx.panels.menu == Some(which) { None } else { Some(which) };
    }
}

pub(crate) fn visibility_word(v: &str) -> String {
    match v {
        "public" => tr("Public"),
        "private" => tr("Private"),
        "protected" => tr("Protected"),
        "package" => tr("Package"),
        other => other.to_string(),
    }
}

fn editor(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> f32 {
    let own = cx.registry.drawn();
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let Some(mut edit) = uml(cx.notation_states).and_then(|uml| uml.member.clone()) else { return y };
    let background = paint.add(egui::Shape::Noop);
    let left = r.left() + PAD;
    let inner = (width - 24.0).max(0.0);
    let at = |x: f32, dy: f32| pos2(left + 12.0 + x, y + dy);
    let row = 17.0 + FIELD + 10.0;
    let take = std::mem::take(&mut edit.opened);
    if take {
        for part in ["multiplicity", "default"] {
            widgets::forget_typing(ui.ctx(), widgets::egui_id(&format!("workspace.properties.member.{part}")));
        }
    }
    let mut cy = 12.0;
    let mut enter = false;
    let literal = edit.kind == MemberKind::Literal;
    let narrow = 112.0_f32.min(inner / 2.0);
    let wide = (inner - narrow - 8.0).max(0.0);
    let public_only = cx
        .session
        .as_ref()
        .and_then(|s| s.doc().by_uuid(edit.class).and_then(|c| Classifier::of(s.doc(), c)))
        .is_some_and(|k| k == Classifier::Interface);
    let offered = if public_only { &VISIBILITIES[..1] } else { &VISIBILITIES[..] };
    let words: Vec<String> = offered.iter().map(|v| visibility_word(v)).collect();
    edit.visibility = edit.visibility.min(words.len().saturating_sub(1));
    let vis_id = "workspace.properties.member.visibility";
    let shown = words.get(edit.visibility).cloned().unwrap_or_default();
    let vis = if literal {
        Rect::NOTHING
    } else {
        select_field_cx(cx, ui, p, at(0.0, cy), narrow, vis_id, &tr("Visibility"), &shown, menus::MEMBER_VISIBILITY)
    };
    let name_id = "workspace.properties.member.name";
    let (name_x, name_w) = if literal { (0.0, inner) } else { (narrow + 8.0, wide) };
    enter |= text_field_cx(cx, ui, p, at(name_x, cy), name_w, name_id, &tr("Name"), &mut edit.name, archforge_uml::commands::MAX_NAME, take, false);
    cy += row;
    let mut type_selects: Vec<(Rect, String, MenuId)> = Vec::new();
    let mut modifier_menus: Option<ModifierMenus> = None;
    let type_id = "workspace.properties.member.type";
    match edit.kind {
        MemberKind::Literal => {}
        MemberKind::Attribute => {
            let half = ((inner - 8.0) / 2.0).max(0.0);
            let value = cx.session.as_ref().map(|s| type_label(s.doc(), &edit.ty)).unwrap_or_default();
            let field = select_field_cx(cx, ui, p, at(0.0, cy), half, type_id, &tr("Type"), &value, menus::MEMBER_TYPE);
            type_selects.push((field, type_id.into(), menus::MEMBER_TYPE));
            let m_id = "workspace.properties.member.multiplicity";
            enter |=
                text_field_cx(cx, ui, p, at(half + 8.0, cy), half, m_id, &tr("Multiplicity"), &mut edit.multiplicity, MAX_MULTIPLICITY, false, false);
            cy += row;
            cy = refusal_under(&paint, p, at(0.0, cy), inner, &edit, &["type", "multiplicity"]) - y;
            let drawn = modifiers(cx, ui, p, at(0.0, cy), inner, &mut edit);
            enter |= drawn.enter;
            modifier_menus = Some(drawn.menus);
            cy += drawn.height;
        }
        MemberKind::Operation => {
            let value = cx.session.as_ref().map(|s| type_label(s.doc(), &edit.ty)).unwrap_or_default();
            let field = select_field_cx(cx, ui, p, at(0.0, cy), inner, type_id, &tr("Return type"), &value, menus::MEMBER_TYPE);
            type_selects.push((field, type_id.into(), menus::MEMBER_TYPE));
            cy += row;
            let right = check_cx(cx, ui, p, at(0.0, cy), "workspace.properties.member.static", &tr("Static"), &mut edit.is_static);
            check_cx(cx, ui, p, pos2(right + 4.0, y + cy), "workspace.properties.member.abstract", &tr("Abstract"), &mut edit.is_abstract);
            cy += 26.0;
            cy = member_leaf(cx, ui, p, at(0.0, cy), inner, &mut edit) - y + 4.0;
            ux::text(&paint, at(0.0, cy), &tr("Parameters"), types::CAPTION, p.text_secondary, Some(inner));
            cy += 20.0;
            let narrow = 56.0_f32.min(inner / 4.0);
            let wide = (inner - FIELD - 8.0).max(0.0);
            let ty_width = (inner - narrow - 8.0).max(0.0);
            let mut gone = None;
            for i in 0..edit.params.len() {
                let id = format!("workspace.properties.member.parameter.{i}");
                let mut param = edit.params[i].clone();
                let n = Rect::from_min_size(at(0.0, cy), vec2(wide, FIELD));
                let name = tr("Name");
                enter |= bare_field(cx, ui, p, n, &format!("{id}.name"), (&name, &name), &mut param.name, archforge_uml::commands::MAX_NAME);
                if icon_button_cx(
                    cx,
                    ui,
                    p,
                    at(inner - FIELD, cy),
                    &format!("{id}.remove"),
                    &icons::CLOSE,
                    p.text_secondary,
                    None,
                    "Remove parameter",
                ) {
                    gone = Some(i);
                }
                cy += FIELD + 6.0;
                let field = Rect::from_min_size(at(0.0, cy), vec2(ty_width, FIELD));
                let value = cx.session.as_ref().map(|s| type_label(s.doc(), &param.ty)).unwrap_or_default();
                bare_select(cx, ui, p, field, &format!("{id}.type"), &tr("Type"), &value, menus::PARAM_TYPE.at(i));
                type_selects.push((field, format!("{id}.type"), menus::PARAM_TYPE.at(i)));
                let m = Rect::from_min_size(at(ty_width + 8.0, cy), vec2(narrow, FIELD));
                enter |=
                    bare_field(cx, ui, p, m, &format!("{id}.multiplicity"), (&tr("Multiplicity"), "1"), &mut param.multiplicity, MAX_MULTIPLICITY);
                edit.params[i] = param;
                cy += FIELD + 12.0;
            }
            let mut anew = if take { 0 } else { edit.params.len() };
            if let Some(i) = gone {
                edit.params.remove(i);
                cx.panels.menu = None;
                anew = i;
            }
            let add_id = "workspace.properties.member.parameter.add";
            if edit.params.len() < archforge_uml::members::MAX_PARAMETERS
                && archforge_shell_api::panels::ghost_button_cx(cx, ui, p, at(-6.0, cy), add_id, &icons::PLUS, &tr("Add parameter"))
            {
                edit.params.push(ParamEdit { name: String::new(), ty: String::new(), multiplicity: String::new() });
            }
            for i in anew..edit.params.len() {
                for part in ["name", "multiplicity"] {
                    widgets::forget_typing(ui.ctx(), widgets::egui_id(&format!("workspace.properties.member.parameter.{i}.{part}")));
                }
            }
            cy += 24.0 + 12.0;
        }
    }
    let (mut remove, mut up, mut down) = (false, false, false);
    if edit.target.is_some() {
        remove = icon_button_cx(cx, ui, p, at(0.0, cy), "workspace.properties.member.remove", &icons::TRASH, p.danger, None, "Remove");
        up = icon_button_cx(cx, ui, p, at(FIELD + 8.0, cy), "workspace.properties.member.up", &icons::MOVE_UP, p.text_secondary, None, "Move up");
        down = icon_button_cx(
            cx,
            ui,
            p,
            at(2.0 * (FIELD + 8.0), cy),
            "workspace.properties.member.down",
            &icons::MOVE_DOWN,
            p.text_secondary,
            None,
            "Move down",
        );
    }
    let cancel = icon_button_cx(
        cx,
        ui,
        p,
        at(inner - 2.0 * FIELD - 8.0, cy),
        "workspace.properties.member.cancel",
        &icons::CLOSE,
        p.text_secondary,
        None,
        "Cancel",
    );
    let apply = icon_button_cx(
        cx,
        ui,
        p,
        at(inner - FIELD, cy),
        "workspace.properties.member.apply",
        &icons::TICK,
        p.on_accent,
        Some(p.accent_fill),
        "Apply",
    );
    cy += FIELD + 12.0;
    cy += refusal_at_foot(&paint, p, at(0.0, cy), inner, edit.refused.as_deref().filter(|_| edit.refused_at.is_none()));
    let card = Rect::from_min_size(pos2(left, y), vec2(width, cy));
    paint.set(background, egui::Shape::rect_filled(card, 8.0, p.surface));
    paint.rect_stroke(card, 8.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    archforge_shell_api::panels::reveal_cx(cx, ui, crate::uml_state::MEMBER, card);
    if cx.panels.menu == Some(menus::MEMBER_VISIBILITY)
        && !literal
        && let Some(i) = menu_cx(cx, ui, p, vis, vis_id, &words)
    {
        edit.visibility = i;
    }
    let within = edit.class;
    for (field, id, which) in type_selects {
        let slot = match which.index_in(menus::PARAM_TYPE) {
            Some(i) => edit.params.get_mut(i).map(|p| &mut p.ty),
            None => Some(&mut edit.ty),
        };
        if let Some(ty) = slot {
            type_menu(cx, ui, p, field, &id, ty, which, Some(within));
        }
    }
    if let Some(m) = modifier_menus {
        modifier_menu_picks(cx, ui, p, m, &mut edit);
    }
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.member = Some(edit.clone());
    }
    if cancel || archforge_shell_api::panels::escape_gives_up(cx, ui, own) {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.member = None;
        }
    } else if remove {
        let member: Vec<Obj> = cx.session.as_ref().zip(edit.target).and_then(|(s, t)| s.doc().by_uuid(t)).into_iter().collect();
        match archforge_shell_api::editing::remove_or_ask_cx(cx, &member) {
            Some(Err(e)) => refuse(cx, Some(e)),
            asked_or_gone => {
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.member = None;
                }
                if let Some(Ok(removal)) = asked_or_gone {
                    reselect(cx, edit.class);
                    archforge_shell_api::notation_ui::say_after_cx(cx, removal.after, &fmt(&tr("{name} deleted"), &[("name", &edit.name)]));
                }
            }
        }
    } else if up || down {
        move_member(cx, &edit, up);
    } else if apply || enter {
        commit(cx, &edit);
    }
    card.bottom() + 8.0
}

fn member_leaf(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, edit: &mut MemberEdit) -> f32 {
    let refused = edit.refused.clone().filter(|_| edit.refused_at == Some("leaf"));
    let explained = tr("A subclass could not redefine this member. Shown as {leaf} after it.");
    let label = tr("No redefinition (leaf)");
    let (on, y) = explained_check(cx, ui, p, at, width, MEMBER_LEAF_ID, &label, edit.is_leaf, &explained, refused.as_deref());
    if on != edit.is_leaf {
        match cx.session.as_ref().and_then(|s| member_leaf_refusal(s.doc(), edit, on)) {
            Some(why) => {
                edit.refused = Some(why);
                edit.refused_at = Some("leaf");
                ui.ctx().request_repaint();
            }
            None => {
                edit.is_leaf = on;
                if edit.refused_at == Some("leaf") {
                    edit.refused = None;
                    edit.refused_at = None;
                }
            }
        }
    }
    y
}

pub fn member_leaf_refusal(store: &Store, edit: &MemberEdit, leaf: bool) -> Option<String> {
    if !leaf || edit.kind == MemberKind::Literal {
        return None;
    }
    let o = edit.target.and_then(|t| store.by_uuid(t))?;
    if archforge_uml::relations::is_leaf(store, o) {
        return None;
    }
    let by = redefiner_names(store, o);
    (!by.is_empty()).then(|| leaf_refusal(&by))
}

pub(crate) fn refusal_at_foot(paint: &egui::Painter, p: &Palette, at: egui::Pos2, width: f32, refused: Option<&str>) -> f32 {
    let Some(why) = refused else { return 0.0 };
    let said = ux::galley_rows(paint, why, types::CAPTION, p.amber, Some(width), usize::MAX);
    let height = said.size().y + 8.0;
    paint.galley(at - vec2(0.0, 4.0), said, p.amber.into());
    height
}

fn refusal_under(paint: &egui::Painter, p: &Palette, at: egui::Pos2, width: f32, edit: &MemberEdit, fields: &[&str]) -> f32 {
    match (&edit.refused, edit.refused_at) {
        (Some(why), Some(field)) if fields.contains(&field) => {
            let said = ux::galley_rows(paint, why, types::CAPTION, p.amber, Some(width), 4);
            let height = said.size().y;
            paint.galley(at - vec2(0.0, 4.0), said, p.amber.into());
            at.y + height + 6.0
        }
        _ => at.y,
    }
}

pub(crate) struct ModifierMenus {
    default: Option<Rect>,
    subsets: (Rect, TargetChoices),
    redefines: Rect,
    name: String,
}

struct Drawn {
    height: f32,
    enter: bool,
    menus: ModifierMenus,
}

fn modifiers(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: egui::Pos2, width: f32, edit: &mut MemberEdit) -> Drawn {
    let paint = ui.painter().clone();
    let half = ((width - 8.0) / 2.0).max(0.0);
    let row = 17.0 + FIELD + 10.0;
    let mut y = at.y;
    let mut enter = false;
    let key = format!("attribute|{}|{:?}|{}|{}", edit.class, edit.target, edit.ty, edit.multiplicity.trim());
    let (class, target, ty, multiplicity) = (edit.class, edit.target, edit.ty.clone(), edit.multiplicity.clone());
    let ty_for_literals = ty.clone();
    let targets = take_targets(
        cx,
        &key,
        |store| {
            let bounds = archforge_uml::members::parse_multiplicity(&multiplicity).ok()?;
            let edit = MemberEdit { class, target, ty, multiplicity, ..edit_of(None, class, MemberKind::Attribute, target) };
            edit_shape(store, &edit, bounds)
        },
        |store| edit_type(store, &ty_for_literals).0,
    );
    let default_id = "workspace.properties.member.default";
    let default = match &targets.literals {
        Some(_) => {
            let shown = if edit.default.trim().is_empty() { tr("None") } else { edit.default.clone() };
            Some(select_field_cx(cx, ui, p, pos2(at.x, y), width, default_id, &tr("Default value"), &shown, menus::MEMBER_DEFAULT))
        }
        None => {
            let limit = archforge_uml::values::MAX_TEXT;
            enter |= text_field_cx(cx, ui, p, pos2(at.x, y), width, default_id, &tr("Default value"), &mut edit.default, limit, false, false);
            None
        }
    };
    y += row;
    y = refusal_under(&paint, p, pos2(at.x, y), width, edit, &["default"]);
    let right = at.x + half + 8.0;
    let flags = [
        ("static", tr("Static"), &mut edit.is_static),
        ("derived", tr("Derived"), &mut edit.derived),
        ("read-only", tr("Read only"), &mut edit.read_only),
        ("ordered", tr("Ordered"), &mut edit.ordered),
        ("unique", tr("Unique"), &mut edit.unique),
    ];
    y = property_flags(cx, ui, p, pos2(at.x, y), width, "workspace.properties.member", flags);
    y = member_leaf(cx, ui, p, pos2(at.x, y), width, edit) + 4.0;
    let (subsets_shown, redefines_shown) = match cx.session.as_ref() {
        Some(s) => (chosen_names(s.doc(), &edit.subsets), chosen_names(s.doc(), &edit.redefines)),
        None => (tr("None"), tr("None")),
    };
    let subsets =
        select_field_cx(cx, ui, p, pos2(at.x, y), half, "workspace.properties.member.subsets", &tr("Subsets"), &subsets_shown, menus::MEMBER_SUBSETS);
    let redefines = select_field_cx(
        cx,
        ui,
        p,
        pos2(right, y),
        half,
        "workspace.properties.member.redefines",
        &tr("Redefines"),
        &redefines_shown,
        menus::MEMBER_REDEFINES,
    );
    y += 17.0 + FIELD + 6.0;
    let mut said = 0.0_f32;
    let no_subsets = offered_subsets(&targets, &edit.name).is_empty();
    for (empty, x, text) in [
        (no_subsets, at.x, tr("No property to subset")),
        (targets.redefines.is_empty() && targets.leaf.is_empty(), right, tr("No property to redefine")),
    ] {
        if empty {
            let g = ux::galley_rows(&paint, &text, types::CAPTION, p.text_muted, Some(half), 2);
            said = said.max(g.size().y);
            paint.galley(pos2(x, y), g, p.text_muted.into());
        }
    }
    if said > 0.0 {
        y += said + 6.0;
    }
    y = refusal_under(&paint, p, pos2(at.x, y + 4.0), width, edit, &["subsets", "redefines"]);
    let name = edit.name.clone();
    Drawn { height: y - at.y + 4.0, enter, menus: ModifierMenus { default, subsets: (subsets, targets), redefines, name } }
}

pub(crate) fn property_flags(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    width: f32,
    key: &str,
    flags: [(&str, String, &mut bool); 5],
) -> f32 {
    let half = ((width - 8.0) / 2.0).max(0.0);
    let fits = |label: &String| CHECK_LABEL + ux::galley(ui.painter(), label, types::SMALL, p.text, None).size().x <= half;
    let columns = if flags.iter().all(|(_, label, _)| fits(label)) { 2 } else { 1 };
    let rows = flags.len().div_ceil(columns);
    for (i, (id, label, on)) in flags.into_iter().enumerate() {
        let place = vec2((i % columns) as f32 * (half + 8.0), (i / columns) as f32 * CHECK_ROW);
        check_cx(cx, ui, p, at + place, &format!("{key}.{id}"), &label, on);
    }
    at.y + rows as f32 * CHECK_ROW
}

const CHECK_LABEL: f32 = 24.0;
const CHECK_ROW: f32 = 26.0;

fn chosen_names(store: &Store, ids: &[Uuid]) -> String {
    if ids.is_empty() {
        return tr("None");
    }
    ids.iter().filter_map(|u| store.by_uuid(*u)).map(|o| name(store, o)).collect::<Vec<_>>().join(", ")
}

fn modifier_menu_picks(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, m: ModifierMenus, edit: &mut MemberEdit) {
    let ModifierMenus { default, subsets: (subsets_field, targets), redefines: redefines_field, name } = m;
    match cx.panels.menu {
        Some(menus::MEMBER_DEFAULT) => {
            if let (Some(field), Some(names)) = (default, targets.literals.as_ref())
                && let Some(pick) = literal_menu(cx, ui, p, field, "workspace.properties.member.default", names)
            {
                edit.default = pick;
            }
        }
        Some(menus::MEMBER_SUBSETS) => {
            if let Some(pick) = target_menu(cx, ui, p, subsets_field, "workspace.properties.member.subsets", &offered_subsets(&targets, &name)) {
                edit.subsets = pick;
            }
        }
        Some(menus::MEMBER_REDEFINES) => match redefines_menu(cx, ui, p, redefines_field, "workspace.properties.member.redefines", &targets) {
            Some(Ok(pick)) => {
                edit.redefines = pick;
                if edit.refused_at == Some("redefines") {
                    edit.refused = None;
                    edit.refused_at = None;
                }
            }
            Some(Err(why)) => {
                edit.refused = Some(why);
                edit.refused_at = Some("redefines");
            }
            None => {}
        },
        _ => {}
    }
    keep_targets(cx, targets);
}

pub(crate) fn literal_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str, names: &[String]) -> Option<String> {
    let items: Vec<String> = std::iter::once(tr("None")).chain(names.iter().cloned()).collect();
    let i = menu_cx(cx, ui, p, field, id, &items)?;
    Some(i.checked_sub(1).and_then(|i| names.get(i)).cloned().unwrap_or_default())
}

pub(crate) fn target_menu(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, id: &str, offered: &[&Target]) -> Option<Vec<Uuid>> {
    let items: Vec<String> = std::iter::once(tr("None")).chain(offered.iter().map(|t| t.label.clone())).collect();
    let i = menu_cx(cx, ui, p, field, id, &items)?;
    Some(i.checked_sub(1).and_then(|i| offered.get(i)).map(|t| vec![t.id]).unwrap_or_default())
}

pub(crate) fn redefines_menu(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    field: Rect,
    id: &str,
    targets: &TargetChoices,
) -> Option<Result<Vec<Uuid>, String>> {
    let items: Vec<String> = std::iter::once(tr("None")).chain(targets.redefines.iter().chain(&targets.leaf).map(|t| t.label.clone())).collect();
    let notes: Vec<String> = std::iter::repeat_n(String::new(), 1 + targets.redefines.len())
        .chain(std::iter::repeat_n("{leaf}".to_string(), targets.leaf.len()))
        .collect();
    let i = archforge_shell_api::panels::menu_noted_cx(cx, ui, p, field, id, &items, &notes, &[])?;
    let Some(i) = i.checked_sub(1) else { return Some(Ok(Vec::new())) };
    if let Some(t) = targets.redefines.get(i) {
        return Some(Ok(vec![t.id]));
    }
    let t = targets.leaf.get(i.saturating_sub(targets.redefines.len()))?;
    Some(Err(target_refusal(&t.name, archforge_engine::TargetRule::Leaf, true)))
}

pub(crate) fn offered_subsets<'a>(targets: &'a TargetChoices, name: &str) -> Vec<&'a Target> {
    let named = name.trim().to_lowercase();
    targets.subsets.iter().filter(|t| t.name.to_lowercase() != named).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub id: Uuid,
    pub name: String,
    pub label: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TargetChoices {
    pub key: String,
    pub subsets: Vec<Target>,
    pub redefines: Vec<Target>,
    pub leaf: Vec<Target>,
    pub literals: Option<Vec<String>>,
}

const KEPT_TARGETS: usize = 4;

pub fn take_targets(
    cx: &mut Ctx,
    what: &str,
    shape: impl FnOnce(&Store) -> Option<archforge_uml::modifiers::Shape>,
    enumeration: impl FnOnce(&Store) -> Option<Obj>,
) -> TargetChoices {
    let Some(session) = cx.session.as_ref() else { return TargetChoices::default() };
    let store = session.doc();
    let project = archforge_uml::commands::model(store).ok().and_then(|m| store.uuid(m).ok());
    let key = format!("{project:?}|{}|{}|{}|{what}", session.history(), session.revision(), archforge_shell_api::i18n::language());
    if let Some(kept) = uml_mut(cx.notation_states).map(|uml| &mut uml.targets)
        && let Some(i) = kept.iter().position(|t| t.key == key)
    {
        return kept.remove(i);
    }
    let labelled = |objs: Vec<Obj>| -> Vec<Target> {
        let mut out: Vec<Target> = objs
            .into_iter()
            .filter_map(|t| {
                let owner = archforge_uml::modifiers::context_of(store, t).first().map(|c| name(store, *c)).unwrap_or_default();
                let named = name(store, t);
                Some(Target { id: store.uuid(t).ok()?, label: format!("{named} · {owner}"), name: named })
            })
            .collect();
        out.sort_by_key(|t| t.label.to_lowercase());
        out
    };
    let literals = enumeration(store).filter(|e| store.class_of(*e).ok() == Some(archforge_uml::ENUMERATION)).map(|e| {
        archforge_uml::commands::literals(store, e).into_iter().take(archforge_uml::members::MAX_LITERALS).map(|l| name(store, l)).collect()
    });
    match shape(store) {
        Some(sh) => TargetChoices {
            key,
            subsets: labelled(archforge_uml::modifiers::subsets_candidates_named(store, &sh, false)),
            redefines: labelled(archforge_uml::modifiers::redefines_candidates(store, &sh)),
            leaf: labelled(archforge_uml::modifiers::redefines_leaf(store, &sh)),
            literals,
        },
        None => TargetChoices { key, literals, ..TargetChoices::default() },
    }
}

pub fn keep_targets(cx: &mut Ctx, targets: TargetChoices) {
    let Some(kept) = uml_mut(cx.notation_states).map(|uml| &mut uml.targets) else { return };
    kept.push(targets);
    if kept.len() > KEPT_TARGETS {
        kept.remove(0);
    }
}

pub(crate) fn edit_type(store: &Store, ty: &str) -> (Option<Obj>, archforge_uml::values::ValueForm) {
    use archforge_uml::values::ValueForm;
    if ty.is_empty() {
        return (None, ValueForm::Opaque);
    }
    if let Some(form) = ValueForm::built_in(ty) {
        let made = archforge_uml::members::types_package(store)
            .and_then(|p| archforge_uml::commands::primitive_types(store, p).into_iter().find(|t| built_in(store, *t) && name(store, *t) == ty));
        return (made, form);
    }
    match Uuid::parse(ty).and_then(|u| store.by_uuid(u)) {
        Some(t) => (Some(t), ValueForm::of(store, Some(t))),
        None => (None, ValueForm::Opaque),
    }
}

fn edit_shape(store: &Store, edit: &MemberEdit, bounds: Option<(u64, Option<u64>)>) -> Option<archforge_uml::modifiers::Shape> {
    let class = store.by_uuid(edit.class)?;
    let (ty, _) = edit_type(store, &edit.ty);
    let (lower, upper) = bounds.unwrap_or((1, Some(1)));
    Some(archforge_uml::modifiers::Shape {
        itself: edit.target.and_then(|t| store.by_uuid(t)),
        context: vec![class],
        ty,
        lower,
        upper,
        composite: false,
        name: edit.name.trim().to_string(),
    })
}

pub(crate) fn modifier_refusal(uis: &[&'static dyn NotationUi], store: &Store, edit: &MemberEdit) -> Option<(&'static str, String)> {
    if edit.kind != MemberKind::Attribute {
        return None;
    }
    let bounds = match archforge_uml::members::parse_multiplicity(&edit.multiplicity) {
        Ok(b) => b,
        Err(e) => return Some(("multiplicity", crate::uml_relate::multiplicity_problem(&e))),
    };
    let (_, form) = edit_type(store, &edit.ty);
    let kept = (edit.default == edit.written_default)
        .then(|| edit.target.and_then(|t| store.by_uuid(t)))
        .flatten()
        .and_then(|o| store.get(o, archforge_uml::property::DEFAULT_VALUE).ok().and_then(|v| v.as_ref()));
    let read = match kept {
        Some(v) => archforge_uml::values::reread(store, form, v),
        None => archforge_uml::values::parse(store, form, &edit.default),
    };
    if let Err(e) = read {
        let was = edit.target.and_then(|t| store.by_uuid(t)).map(|o| (type_value(store, o), archforge_uml::modifiers::default_text(store, o)));
        if let Some((was_ty, was_default)) = was
            && was_ty != edit.ty
            && !was_default.trim().is_empty()
            && was_default.trim() == edit.default.trim()
        {
            let ty = type_label(store, &edit.ty);
            let said = fmt(
                &tr("The default value {value} does not fit {type}; change or clear it first."),
                &[("value", edit.default.trim()), ("type", &ty)],
            );
            return Some(("type", said));
        }
        return Some(("default", default_refusal(uis, store, &e)));
    }
    let shape = edit_shape(store, edit, bounds)?;
    let current = edit.target.and_then(|t| store.by_uuid(t));
    let ids = |ts: Vec<Obj>| -> Vec<Uuid> { ts.into_iter().filter_map(|t| store.uuid(t).ok()).collect() };
    let had_subsets = current.map(|c| ids(archforge_uml::modifiers::subsets(store, c))).unwrap_or_default();
    let had_redefines = current.map(|c| ids(archforge_uml::modifiers::redefines(store, c))).unwrap_or_default();
    let was = current.map(|c| archforge_uml::modifiers::Shape::of(store, c));
    target_refusals(store, &shape, was.as_ref(), (&edit.subsets, &had_subsets), (&edit.redefines, &had_redefines))
}

pub(crate) fn target_refusals(
    store: &Store,
    shape: &archforge_uml::modifiers::Shape,
    was: Option<&archforge_uml::modifiers::Shape>,
    subsets: (&[Uuid], &[Uuid]),
    redefines: (&[Uuid], &[Uuid]),
) -> Option<(&'static str, String)> {
    let problem_of = |sh: &archforge_uml::modifiers::Shape, t: Obj, redefining: bool| {
        if redefining { archforge_uml::modifiers::redefines_problem(store, sh, t) } else { archforge_uml::modifiers::subsets_problem(store, sh, t) }
    };
    for ((ids, had), redefining, field) in [(subsets, false, "subsets"), (redefines, true, "redefines")] {
        for id in ids {
            let Some(t) = store.by_uuid(*id).filter(|t| store.is_alive(*t)) else {
                return Some((field, tr("A property chosen here is gone; choose again.")));
            };
            let stale = had.contains(id) && was.is_some_and(|w| problem_of(w, t, redefining).is_some());
            if let Some(problem) = problem_of(shape, t, redefining).filter(|_| !stale) {
                return Some((field, target_refusal(&name(store, t), problem.rule(), redefining)));
            }
        }
    }
    None
}

pub(crate) fn default_refusal(uis: &[&'static dyn NotationUi], store: &Store, e: &archforge_uml::values::ValueError) -> String {
    archforge_shell_api::panels::said(uis, &e.reason(store)).unwrap_or_else(|| e.said(store))
}

pub(crate) fn default_said(reason: &archforge_engine::Reason) -> Option<String> {
    use archforge_engine::{DefaultKind as K, Reason};
    let (value, kind) = match reason {
        Reason::DefaultTooLong { max } => return Some(fmt(&tr("A default value is at most {n} characters."), &[("n", &max.to_string())])),
        Reason::DefaultUnfit { value, ty } => {
            let ty = ty.as_deref().map_or_else(|| tr("None"), str::to_string);
            return Some(fmt(&tr("The default value {value} does not fit {type}; change or clear it first."), &[("value", value), ("type", &ty)]));
        }
        Reason::DefaultUnread { value, kind } => (value.as_ref(), kind),
        Reason::DefaultPastLimit { value, limit } => return Some(past_limit_said(value, *limit)),
        _ => return None,
    };
    let said = match kind {
        K::Integer => tr("{value} is not a whole number, which an Integer's default is, such as 42."),
        K::Real => tr("{value} is not a number, which a Real's default is, such as 2.5."),
        K::Boolean => tr("{value} is neither true nor false, which a Boolean's default is."),
        K::UnlimitedNatural => tr("{value} is neither a whole number of 0 or more nor *, which an UnlimitedNatural's default is."),
        K::Literal(_) => return None,
        K::Text => tr("{value} cannot be read as a default."),
    };
    Some(fmt(&said, &[("value", value)]))
}

pub(crate) fn past_limit_said(value: &str, limit: archforge_engine::WholeLimit) -> String {
    use archforge_engine::WholeLimit as L;
    let (said, n) = match limit {
        L::IntegerMax { max } => (tr("{value} is larger than the largest Integer, {n}."), max),
        L::IntegerMin { min } => (tr("{value} is smaller than the smallest Integer, {n}."), min),
        L::UnlimitedNaturalMax { max } => (tr("{value} is larger than the largest UnlimitedNatural, {n}. * stands for no limit."), max),
    };
    fmt(&said, &[("value", value), ("n", &n.to_string())])
}

pub(crate) fn target_refusal(name: &str, problem: archforge_engine::TargetRule, redefining: bool) -> String {
    use archforge_engine::TargetRule as P;
    let said = match (problem, redefining) {
        (P::Unnamed, _) => return tr("A property without a name cannot be named here."),
        (P::NotAProperty | P::Itself | P::OutOfReach, false) => tr("{name} is not a property this one can subset."),
        (P::NotAProperty | P::Itself | P::OutOfReach, true) => tr("{name} is not a property this one can redefine."),
        (P::SameName, _) => tr("{name} has this property's name; a subset takes another."),
        (P::Cycle, _) => tr("{name} subsets this property already."),
        (P::Type, _) => tr("{name} has a type this property's type does not conform to."),
        (P::Upper, _) => tr("{name} holds fewer values than this property."),
        (P::Multiplicity, _) => tr("This property's multiplicity does not lie within {name}'s."),
        (P::Composite, _) => tr("{name} is composite; only a composite end redefines it."),
        (P::Leaf, _) => tr("{name} is leaf: nothing may redefine it. Clear \"No redefinition\" on it first."),
    };
    fmt(&said, &[("name", name)])
}

fn refuse(cx: &mut Ctx, why: Option<String>) {
    if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.member.as_mut()) {
        e.refused = why;
        e.refused_at = None;
    }
}

fn reselect(cx: &mut Ctx, class: Uuid) {
    if let Err(e) = run_cx(cx, "view.select", json!({ "ids": [class.to_string()] })) {
        cx.panels.notice = Some(e);
    }
}

fn move_member(cx: &mut Ctx, edit: &MemberEdit, up: bool) {
    let Some(target) = edit.target else { return };
    let at = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        let (c, o) = (store.by_uuid(edit.class)?, store.by_uuid(target)?);
        let (list, prop) = match edit.kind {
            MemberKind::Attribute => (attributes(store, c), archforge_uml::members::member_lists(store, c)?.0),
            MemberKind::Operation => (operations(store, c), archforge_uml::members::member_lists(store, c)?.1),
            MemberKind::Literal => (archforge_uml::commands::literals(store, c), archforge_uml::enumeration::OWNED_LITERAL),
        };
        let i = list.iter().position(|x| *x == o)?;
        let neighbour = if up { list.get(i.checked_sub(1)?) } else { list.get(i + 1) }?;
        store.list(c, prop).ok()?.iter().position(|v| v.as_ref() == Some(*neighbour))
    });
    let Some(at) = at else { return };
    let (cmd, key) = match edit.kind {
        MemberKind::Attribute => ("uml.attribute.move", "attribute"),
        MemberKind::Operation => ("uml.operation.move", "operation"),
        MemberKind::Literal => ("uml.literal.move", "literal"),
    };
    match run_cx(cx, cmd, json!({ key: target.to_string(), "at": at })) {
        Ok(_) => refuse(cx, None),
        Err(e) => refuse(cx, Some(e)),
    }
}

fn commit(cx: &mut Ctx, edit: &MemberEdit) {
    let refusal = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        member_leaf_refusal(store, edit, edit.is_leaf).map(|why| ("leaf", why)).or_else(|| modifier_refusal(cx.notation_uis, store, edit))
    });
    if let Some((field, why)) = refusal {
        refuse(cx, Some(why));
        if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.member.as_mut()) {
            e.refused_at = Some(field);
        }
        return;
    }
    let (cmd, params) = command_of(edit);
    match write_in_sight(cx, edit, cmd, params) {
        Ok(_) => {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.member = None;
            }
            cx.panels.notice = None;
            reselect(cx, edit.class);
        }
        Err(e) => refuse(cx, Some(e)),
    }
}

pub fn command_of(edit: &MemberEdit) -> (&'static str, serde_json::Value) {
    let visibility = VISIBILITIES[edit.visibility.min(VISIBILITIES.len() - 1)];
    let (cmd, mut params, key) = match edit.kind {
        MemberKind::Attribute => (
            if edit.target.is_some() { "uml.attribute.set" } else { "uml.attribute.add" },
            json!({
                "name": edit.name.trim(), "visibility": visibility, "type": edit.ty,
                "multiplicity": edit.multiplicity.trim(), "static": edit.is_static, "leaf": edit.is_leaf,
                "default": edit.default, "derived": edit.derived, "read_only": edit.read_only, "ordered": edit.ordered, "unique": edit.unique,
                "subsets": edit.subsets.iter().map(Uuid::to_string).collect::<Vec<_>>(),
                "redefines": edit.redefines.iter().map(Uuid::to_string).collect::<Vec<_>>(),
            }),
            "attribute",
        ),
        MemberKind::Operation => (
            if edit.target.is_some() { "uml.operation.set" } else { "uml.operation.add" },
            json!({
                "name": edit.name.trim(), "visibility": visibility, "returns": edit.ty, "static": edit.is_static, "abstract": edit.is_abstract,
                "leaf": edit.is_leaf,
                "parameters": edit.params.iter().map(|p| json!({ "name": p.name.trim(), "type": p.ty, "multiplicity": p.multiplicity.trim() })).collect::<Vec<_>>(),
            }),
            "operation",
        ),
        MemberKind::Literal => {
            (if edit.target.is_some() { "uml.literal.rename" } else { "uml.literal.add" }, json!({ "name": edit.name.trim() }), "literal")
        }
    };
    if edit.kind == MemberKind::Attribute
        && edit.target.is_some()
        && edit.default == edit.written_default
        && let Some(fields) = params.as_object_mut()
    {
        fields.remove("default");
    }
    let (key, id) = match (edit.target, edit.kind) {
        (Some(t), _) => (key, t.to_string()),
        (None, MemberKind::Literal) => ("enumeration", edit.class.to_string()),
        (None, _) => ("class", edit.class.to_string()),
    };
    if let Some(fields) = params.as_object_mut() {
        fields.insert(key.to_string(), json!(id));
    }
    (cmd, params)
}

pub(crate) fn literal_refusal(store: &Store, edit: &MemberEdit) -> Option<String> {
    if edit.kind != MemberKind::Literal {
        return None;
    }
    let enumeration = store.by_uuid(edit.class)?;
    let max = archforge_uml::members::MAX_LITERALS;
    if edit.target.is_none() && archforge_uml::commands::literals(store, enumeration).len() >= max {
        return Some(fmt(&tr("An enumeration holds at most {n} literals."), &[("n", &max.to_string())]));
    }
    let except = edit.target.and_then(|t| store.by_uuid(t));
    let clash = archforge_uml::members::literal_clash(store, enumeration, edit.name.trim(), except)?;
    Some(fmt(&tr("There is a literal named {name} already."), &[("name", &name(store, clash))]))
}

pub(crate) fn attribute_refusal(store: &Store, edit: &MemberEdit) -> Option<String> {
    if edit.kind != MemberKind::Attribute {
        return None;
    }
    let class = store.by_uuid(edit.class)?;
    let end = archforge_uml::members::end_role_clash(store, class, edit.name.trim())?;
    Some(fmt(&tr("An end of this association class has the role {name}; an attribute takes another name."), &[("name", &name(store, end))]))
}

pub fn write_in_sight(cx: &mut Ctx, edit: &MemberEdit, cmd: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    let uis = cx.notation_uis;
    let Some(session) = cx.session.as_mut() else { return Err(tr("The model could not be opened")) };
    let store = session.doc();
    if let Some(why) = literal_refusal(store, edit)
        .or_else(|| attribute_refusal(store, edit))
        .or_else(|| member_leaf_refusal(store, edit, edit.is_leaf))
        .or_else(|| modifier_refusal(uis, store, edit).map(|(_, w)| w))
    {
        return Err(why);
    }
    session.execute(cmd, &params).map(|o| o.value).map_err(|e| archforge_shell_api::panels::refusal(cx.notation_uis, &e))
}

pub(crate) fn retain_valid(edit: &mut Option<MemberEdit>, store: &Store) {
    if edit.as_ref().is_some_and(|e| store.by_uuid(e.class).is_none() || e.target.is_some_and(|t| store.by_uuid(t).is_none())) {
        *edit = None;
    }
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    ["Add attribute", "Add property", "Add operation", "Add literal", "Remove", "Remove parameter", "Move up", "Move down", "Cancel", "Apply"]
        .into_iter()
}
