use archforge_engine::{Accepted, AppliedTo, LiteralValued, ValueMisfit, Values};
use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::applications::{self, Offer, ValueProblem};
use archforge_uml::profiles;
use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use crate::uml_state::menus;
use crate::uml_state::{uml, uml_mut};
use crate::uml_values::{Field, Typed};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr, tr_ctx, trn};
use archforge_shell_api::menu_filter::{MenuFilter, input_method_at};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::{FIELD, PAD, ROW, control_cx, run_cx, section_cx};

pub(crate) const PREFIX: &str = "workspace.properties.stereotypes";
#[cfg(feature = "snapshot")]
pub const ADD_ID: &str = "workspace.properties.stereotypes.add";
#[cfg(feature = "snapshot")]
pub const APPLIED_ID: &str = "workspace.properties.stereotypes.applied";
pub const SHOW_ID: &str = "workspace.properties.stereotypes.showValues";

const VALUES_HELP: &str = "Values you set are stored on {name}; a default shows the tag until you change it. Remove takes «{stereotype}» off {name} and keeps its definition.";
const NONE_HELP: &str = "None applied yet. + offers the stereotypes of the profiles applied to {package} or a package around it.";

fn kind_words(metaclass: &str) -> String {
    match metaclass {
        "Class" => tr("classes"),
        "Interface" => tr("interfaces"),
        "Enumeration" => tr("enumerations"),
        "DataType" => tr("data types"),
        "Property" => tr("properties"),
        "Operation" => tr("operations"),
        "Association" => tr("associations"),
        "Generalization" => tr("generalizations"),
        "Package" => tr("packages"),
        other => other.to_string(),
    }
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueEdit {
    pub element: Uuid,
    pub stereotype: Uuid,
    pub property: Uuid,
    pub text: String,
    pub refused: Option<String>,
}

fn entered(text: &str, single: bool) -> Vec<String> {
    if text.trim().is_empty() {
        Vec::new()
    } else if single {
        vec![text.to_string()]
    } else {
        text.split(',').map(|v| v.trim().to_string()).collect()
    }
}

pub(crate) fn unkept(store: &Store, edit: &ValueEdit) -> bool {
    let of = |id| store.by_uuid(id);
    let (Some(element), Some(stereotype), Some(property)) = (of(edit.element), of(edit.stereotype), of(edit.property)) else { return false };
    let single = archforge_uml::modifiers::bounds(store, property).1 == Some(1);
    applications::application(store, element, stereotype)
        .is_some_and(|instance| applications::value_texts(store, instance, property) != entered(&edit.text, single))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stereotypes {
    pub value: Option<ValueEdit>,
    pub filter: MenuFilter,
    pub refused: Option<(Uuid, String)>,
    pub menu_for: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heading {
    Own,
    Member,
    End(usize),
}

impl Heading {
    fn prefix(self) -> String {
        match self {
            Heading::Own | Heading::Member => PREFIX.to_string(),
            Heading::End(i) => format!("workspace.properties.end.{i}.stereotypes"),
        }
    }
}

pub(crate) fn retain_valid(state: &mut Stereotypes, store: &Store) {
    if state.value.as_ref().is_some_and(|v| store.by_uuid(v.element).is_none() || store.by_uuid(v.property).is_none()) {
        state.value = None;
    }
    if state.refused.as_ref().is_some_and(|(e, _)| store.by_uuid(*e).is_none()) {
        state.refused = None;
    }
}

pub(crate) fn takes(store: &Store, element: Obj) -> bool {
    applications::element_problem(store, element).is_none()
}

struct Pick {
    stereotype: Uuid,
    label: String,
    detail: String,
    live: bool,
    ticked: bool,
    why: Option<String>,
}

fn picks(store: &Store, element: Obj, filter: &str) -> Vec<Pick> {
    let wanted = archforge_shell_api::search::Typed::trimmed(filter);
    let mut open = Vec::new();
    let mut shut = Vec::new();
    for (s, offer) in applications::choices(store, element) {
        let label = name(store, s);
        if !wanted.in_any(&[label.as_str()]) {
            continue;
        }
        let Ok(id) = store.uuid(s) else { continue };
        let profile = profiles::profile_of(store, s).map(|p| name(store, p)).unwrap_or_default();
        let pick = |live, ticked, detail, why| Pick { stereotype: id, label: label.clone(), detail, live, ticked, why };
        match offer {
            Offer::Open => open.push(pick(true, false, profile, None)),
            Offer::Applied => open.push(pick(false, true, profile, Some(tr("Applied already")))),
            Offer::Extends(metaclasses) => {
                let short = match metaclasses.as_slice() {
                    [] => tr("extends nothing yet"),
                    [one] => fmt(&tr("{kinds} only"), &[("kinds", &kind_words(one))]),
                    [a, b] => fmt(
                        &tr("{kinds} only"),
                        &[("kinds", &fmt(&tr("{first} and {second}"), &[("first", &kind_words(a)), ("second", &kind_words(b))]))],
                    ),
                    many => fmt(&tr("{kinds} only"), &[("kinds", &many.iter().map(|m| kind_words(m)).collect::<Vec<_>>().join(", "))]),
                };
                let why = unextended(&label, profiles::metaclass_name(store, element), &metaclasses);
                shut.push(pick(false, false, short, Some(why)));
            }
            Offer::OutOfScope => {
                let home = profiles::home_of(store, element).map(|p| name(store, p)).unwrap_or_default();
                let why = out_of_scope(&profile, &home);
                shut.push(pick(false, false, fmt(&tr("{profile} not applied"), &[("profile", &profile)]), Some(why)));
            }
        }
    }
    open.into_iter().chain(shut).collect()
}

fn unextended(stereotype: &str, metaclass: &str, extends: &[String]) -> String {
    if extends.is_empty() {
        return fmt(&tr("«{stereotype}» extends no metaclass yet."), &[("stereotype", stereotype)]);
    }
    let template = tr("«{stereotype}» does not extend {metaclass}: it extends {metaclasses}.");
    fmt(&template, &[("stereotype", stereotype), ("metaclass", metaclass), ("metaclasses", &extends.join(", "))])
}

fn out_of_scope(profile: &str, package: &str) -> String {
    fmt(&tr("Its profile {profile} is not applied to {package} or a package around it."), &[("profile", profile), ("package", package)])
}

fn literal_valued(uis: &[&'static dyn NotationUi], v: &LiteralValued) -> String {
    let valued = [("literal", v.literal.as_str()), ("property", v.property.as_str()), ("stereotype", v.stereotype.as_str())];
    let AppliedTo::Element(e) = &v.element else {
        let text = tr("The literal {literal} is the value of {property} in «{stereotype}» on no element. Change that value in the file first.");
        return fmt(&text, &valued);
    };
    let element = crate::uml_profiles::element_text(uis, e);
    let text = tr("The literal {literal} is the value of {property} in «{stereotype}» on {element}. Set another value there first.");
    fmt(&text, &[valued.as_slice(), &[("element", element.as_str())]].concat())
}

pub(crate) fn said(uis: &[&'static dyn NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
    use archforge_engine::Reason;
    let offered = || profiles::METACLASSES.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ");
    Some(match reason {
        Reason::IsApplication => tr("A stereotype application takes no stereotype. Stereotypes apply to the model's elements."),
        Reason::NotInModel => tr("This is no element of the model, so no stereotype applies to it."),
        Reason::InProfile { name } => fmt(&tr("{name} belongs to a profile, which defines stereotypes and takes none."), &[("name", name)]),
        Reason::TakesNoStereotype { name } => {
            fmt(&tr("{name} takes no stereotype. A stereotype extends {metaclasses}."), &[("name", name), ("metaclasses", &offered())])
        }
        Reason::StereotypeApplied { stereotype, element } => {
            fmt(&tr("«{stereotype}» is applied to {name} already."), &[("stereotype", stereotype), ("name", element)])
        }
        Reason::TooMany { kind: "applied stereotype", max } => {
            fmt(&tr("An element carries at most {max} stereotypes."), &[("max", &max.to_string())])
        }
        Reason::Unextended(u) => unextended(&u.stereotype, u.metaclass, &u.extends),
        Reason::ProfileOutOfScope { profile, package } => out_of_scope(profile, package),
        Reason::NotApplied { stereotype, element } => {
            fmt(&tr("«{stereotype}» is not applied to {name}."), &[("stereotype", stereotype), ("name", element)])
        }
        Reason::NoProperty(no) => fmt(
            &tr("«{stereotype}» has no property {name}. It has {properties}."),
            &[("stereotype", &no.stereotype), ("name", &no.name), ("properties", &no.has.join(", "))],
        ),
        Reason::NoProperties { stereotype, name } => {
            fmt(&tr("«{stereotype}» has no property {name}. It has no properties yet."), &[("stereotype", stereotype), ("name", name)])
        }
        Reason::NotA { kind: "stereotype", name } => fmt(&tr("{name} is not a stereotype."), &[("name", name)]),
        Reason::NotA { kind: "UML structure diagram", name } => fmt(&tr("{name} is not a UML structure diagram."), &[("name", name)]),
        Reason::ValuesExpected => tr("Give the values as a list of texts."),
        Reason::IdEmpty { kind: "stereotype" } => tr("No stereotype is given. Give its id."),
        Reason::IdEmpty { kind: "UML structure diagram" } => tr("No UML structure diagram is given. Give its id."),
        Reason::IdEmpty { kind: "property" } => tr("No property is given. Give its name or id."),
        Reason::Gone => tr("This element is gone."),
        Reason::ParameterElement { name, template } => {
            fmt(&tr("{name} is a template parameter of {template} and types only its members."), &[("name", name), ("template", template)])
        }
        Reason::Values(values) => values_said(uis, values)?,
        Reason::ValuesMisfit { name, elements, bounds } => {
            let n = u64::try_from(*elements).ok()?;
            fmt(
                &trn("Values on {n} element don't fit {name} [{bounds}].", "Values on {n} elements don't fit {name} [{bounds}].", n),
                &[("name", name), ("bounds", bounds)],
            )
        }
        Reason::ValuesRepeat { name, elements } => {
            let n = u64::try_from(*elements).ok()?;
            fmt(&trn("{n} element sets {name} to one value twice.", "{n} elements set {name} to one value twice.", n), &[("name", name)])
        }
        Reason::LiteralValued(v) => literal_valued(uis, v),
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments, reason = "a section is drawn into the panel for its element")]
pub(crate) fn section_of(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, element: Obj, heading: Heading) -> f32 {
    let prefix = heading.prefix();
    let add_id = format!("{prefix}.add");
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let Ok(element_id) = store.uuid(element) else { return y };
    let own = name(store, element);
    let applied: Vec<(Obj, Obj)> = applications::applied_to(store, element);
    let n = applied.len().to_string();
    let title = match heading {
        Heading::Own => fmt(&tr("Stereotypes · {n}"), &[("n", &n)]),
        Heading::End(_) if own.is_empty() => fmt(&tr("Stereotypes of this end · {n}"), &[("n", &n)]),
        Heading::Member | Heading::End(_) => fmt(&tr("Stereotypes of {name} · {n}"), &[("name", &own), ("n", &n)]),
    };
    let add = Rect::from_min_size(pos2(r.right() - PAD - 28.0, y + 11.0), vec2(28.0, 28.0));
    let picking =
        cx.panels.menu == Some(menus::STEREOTYPE_PICK) && uml(cx.notation_states).and_then(|uml| uml.stereotypes.menu_for) == Some(element_id);
    match section_cx(cx, ui, p, r, y, &title, Some((&add_id, "Apply stereotype"))) {
        Some(next) => y = next - 6.0,
        None => {
            cx.panels.menu = if picking { None } else { Some(menus::STEREOTYPE_PICK) };
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.stereotypes.menu_for = Some(element_id);
                uml.stereotypes.filter.clear();
            }
            cx.panels.menu_reached = None;
            y += 44.0;
        }
    }
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    let mut row_index = 0usize;
    for (s, instance) in &applied {
        y = applied_rows(cx, ui, p, (left, width), y, &prefix, element, element_id, *s, *instance, &mut row_index);
    }
    if let Some((_, why)) = uml(cx.notation_states).and_then(|uml| uml.stereotypes.refused.clone()).filter(|(e, _)| *e == element_id) {
        y = refusal(cx, ui, p, left, y + 4.0, width, &why, &format!("{prefix}.refusal"));
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let said = match applied.first() {
        Some((s, _)) => fmt(&tr(VALUES_HELP), &[("name", &own), ("stereotype", &name(store, *s))]),
        None => {
            let home = profiles::home_of(store, element).map(|p| name(store, p)).unwrap_or_default();
            fmt(&tr(NONE_HELP), &[("package", &home)])
        }
    };
    y = help(ui, p, left, y + 4.0, width, &said);
    if !matches!(heading, Heading::End(_)) {
        y = show_values_check(cx, ui, p, left, y);
    }
    if cx.panels.menu == Some(menus::STEREOTYPE_PICK) && uml(cx.notation_states).and_then(|uml| uml.stereotypes.menu_for) == Some(element_id) {
        picker(cx, ui, p, add, &add_id, element, element_id);
    }
    y + 6.0
}

pub(crate) fn section_for(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, owner: Obj) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let selected = archforge_shell_api::panels::selected_id_cx(&cx.cx_ref()).and_then(|id| store.by_uuid(id));
    let member = selected.filter(|m| {
        *m != owner
            && store.class_of(*m).is_ok_and(|c| c == archforge_uml::PROPERTY || c == archforge_uml::OPERATION)
            && store.container(*m).ok().flatten().is_some_and(|(c, _)| c == owner)
    });
    let target = member.unwrap_or(owner);
    if !takes(store, target) || (applications::all_stereotypes(store).is_empty() && applications::applied_to(store, target).is_empty()) {
        return y;
    }
    section_of(cx, ui, p, r, y, target, if member.is_some() { Heading::Member } else { Heading::Own })
}

pub(crate) fn end_section(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, end: Obj, i: usize) -> f32 {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    if !takes(store, end) || (applications::all_stereotypes(store).is_empty() && applications::applied_to(store, end).is_empty()) {
        return y;
    }
    section_of(cx, ui, p, r, y, end, Heading::End(i))
}

fn help(ui: &egui::Ui, p: &Palette, left: f32, y: f32, width: f32, text: &str) -> f32 {
    let paint = ui.painter();
    let g = ux::galley_rows(paint, text, types::CAPTION, p.text_muted, Some(width.max(0.0)), 6);
    let tall = g.size().y;
    paint.galley(pos2(left, y), g, p.text_muted.into());
    y + tall + 12.0
}

#[allow(clippy::too_many_arguments, reason = "a refusal is drawn at its place with its id")]
pub(crate) fn refusal(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, left: f32, y: f32, width: f32, why: &str, id: &str) -> f32 {
    let paint = ui.painter().clone();
    let text = ux::galley_rows(&paint, why, types::SMALL, p.text, Some((width - 42.0).max(0.0)), 8);
    let card = Rect::from_min_size(pos2(left, y), vec2(width, text.size().y + 20.0));
    paint.rect_filled(card, 6.0, p.danger_tint);
    ux::icon_in(&paint, Rect::from_min_size(pos2(left + 10.0, y + 11.5), vec2(14.0, 14.0)), &icons::WARNING, p.danger);
    paint.galley(pos2(left + 32.0, y + 10.0), text, p.text.into());
    archforge_shell_api::widgets::record_visible(ui, cx.registry, id, "text", card);
    card.bottom() + 12.0
}

#[allow(clippy::too_many_arguments, reason = "the rows are drawn for their element, stereotype and place")]
fn applied_rows(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    (left, width): (f32, f32),
    mut y: f32,
    prefix: &str,
    element: Obj,
    element_id: Uuid,
    s: Obj,
    instance: Obj,
    row_index: &mut usize,
) -> f32 {
    let Some(store) = cx.session.as_ref().map(|x| x.doc()) else { return y };
    let Ok(s_id) = store.uuid(s) else { return y };
    let label = format!("«{}»", name(store, s));
    let profile = profiles::profile_of(store, s).map(|x| name(store, x)).unwrap_or_default();
    let properties: Vec<Obj> = profiles::properties(store, s);
    let key = format!("{prefix}.applied.{s_id}");
    let paint = ui.painter().clone();
    let r = Rect::from_min_size(pos2(left, y), vec2(width, ROW));
    archforge_shell_api::widgets::record_visible(ui, cx.registry, &key, "row", r);
    ui.ctx().accesskit_node_builder(archforge_shell_api::widgets::egui_id(&key), |node| {
        node.set_role(egui::accesskit::Role::Row);
        node.set_label(format!("{label} {profile}"));
    });
    let g = ux::text_mid(&paint, r.left() + 10.0, r.center().y, &label, types::SMALL_STRONG, p.text, Some((width - 140.0).max(0.0)));
    ux::text_mid(
        &paint,
        g.right() + 10.0,
        r.center().y,
        &profile,
        types::CAPTION,
        p.text_muted,
        Some((r.right() - 40.0 - g.right() - 10.0).max(0.0)),
    );
    let bin = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(24.0, 24.0));
    ux::icon_in(&paint, Rect::from_center_size(bin.center(), vec2(14.0, 14.0)), &icons::TRASH, p.text_secondary);
    let hint = fmt(&tr("Remove «{stereotype}» from {name}"), &[("stereotype", &name(store, s)), ("name", &name(store, element))]);
    if control_cx(cx, ui, &format!("{key}.remove"), "button", bin, true).on_hover_text(hint.as_str()).accessible_name(hint.as_str()).clicked() {
        match run_cx(cx, "uml.stereotype.unapply", json!({ "element": element_id.to_string(), "stereotype": s_id.to_string() })) {
            Ok(_) => {
                cx.panels.notice = None;
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.stereotypes.refused = None;
                }
            }
            Err(e) => {
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.stereotypes.refused = Some((element_id, e));
                }
            }
        }
        return y + ROW;
    }
    y += ROW;
    for property in properties {
        y = value_line(cx, ui, p, (left, width), y, &key, element_id, s_id, instance, property, *row_index);
        *row_index = row_index.saturating_add(1);
    }
    y + 4.0
}

fn default_tag(paint: &egui::Painter, p: &Palette, right: f32, mid: f32) -> f32 {
    let word = tr_ctx("value", "default");
    let g = ux::galley(paint, &word, types::CAPTION, p.text_muted, None);
    let tag = Rect::from_min_size(pos2(right - g.size().x - 12.0, mid - 9.0), vec2(g.size().x + 12.0, 18.0));
    paint.rect_stroke(tag, 4.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    paint.galley(pos2(tag.left() + 6.0, tag.center().y - g.size().y / 2.0), g, p.text_muted.into());
    tag.left()
}

#[allow(clippy::too_many_arguments, reason = "a value's line is drawn for its element, stereotype and property")]
fn value_line(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    (left, width): (f32, f32),
    y: f32,
    row_key: &str,
    element_id: Uuid,
    s_id: Uuid,
    instance: Obj,
    property: Obj,
    index: usize,
) -> f32 {
    let Some(store) = cx.session.as_ref().map(|x| x.doc()) else { return y };
    let Ok(p_id) = store.uuid(property) else { return y };
    let paint = ui.painter().clone();
    let label_w = (width * 0.38).max(0.0);
    let field = Rect::from_min_size(pos2(left + label_w, y + 4.0), vec2((width - label_w).max(0.0), FIELD));
    let p_name = name(store, property);
    ux::text_mid(&paint, left + 10.0, field.center().y, &p_name, types::SMALL, p.text_secondary, Some((label_w - 14.0).max(0.0)));
    let id = format!("{row_key}.value.{p_id}");
    let set = applications::is_set(store, instance, property);
    let typed = applications::value_texts(store, instance, property);
    let default = archforge_uml::modifiers::default_text(store, property);
    let single = archforge_uml::modifiers::bounds(store, property).1 == Some(1);
    let choices = crate::uml_values::choices(store, property).filter(|_| single);
    let state = if set { typed.join(", ") } else { fmt(&tr("{value} (default)"), &[("value", if default.is_empty() { "—" } else { &default })]) };
    let said = format!("{p_name}: {state}");
    let mut below = field.bottom() + 6.0;
    match choices {
        Some(choices) => {
            let shown = if set { typed.join(", ") } else { default.clone() };
            paint.rect_filled(field, 6.0, p.field);
            let mut room = field.right() - 28.0;
            if !set && !default.is_empty() {
                room = default_tag(&paint, p, room, field.center().y) - 6.0;
            }
            let ink = if set { p.text } else { p.text_secondary };
            let menu = menus::STEREOTYPE_VALUE.at(index);
            let open = cx.panels.menu == Some(menu) && uml(cx.notation_states).and_then(|uml| uml.stereotypes.menu_for) == Some(element_id);
            if crate::uml_values::select(cx, ui, p, field, room, &id, (&shown, ink), said).clicked() {
                cx.panels.menu = if open { None } else { Some(menu) };
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.stereotypes.menu_for = Some(element_id);
                }
                cx.panels.menu_reached = None;
            }
            if open {
                let mut items = vec![if default.is_empty() { tr("No value") } else { fmt(&tr("Default ({value})"), &[("value", &default)]) }];
                items.extend(choices.iter().cloned());
                if let Some(i) = archforge_shell_api::panels::menu_cx(cx, ui, p, field, &id, &items) {
                    let values: Vec<String> = if i == 0 { Vec::new() } else { choices.get(i - 1).cloned().into_iter().collect() };
                    write_values(cx, element_id, s_id, p_id, values, None);
                }
            }
        }
        None => {
            let editing = uml(cx.notation_states)
                .and_then(|uml| uml.stereotypes.value.clone())
                .filter(|v| v.element == element_id && v.stereotype == s_id && v.property == p_id);
            let current = typed.join(", ");
            let mut text = editing.as_ref().map_or_else(|| current.clone(), |v| v.text.clone());
            let refused = editing.as_ref().and_then(|v| v.refused.clone());
            paint.rect_filled(field, 6.0, p.field);
            let eid = archforge_shell_api::widgets::egui_id(&id);
            let focused = ui.memory(|m| m.has_focus(eid));
            let mut inner_right = field.right() - 8.0;
            if !set && text.is_empty() && !focused && !default.is_empty() {
                inner_right = default_tag(&paint, p, field.right() - 6.0, field.center().y) - 6.0;
            }
            let hint = if default.is_empty() { "—" } else { &default };
            let look =
                Field { id: &id, at: field, right: inner_right, hint, refused: refused.as_deref(), said, most: archforge_uml::values::MAX_TEXT };
            let left = crate::uml_values::field(cx, ui, p, look, &mut text);
            if editing.is_some() {
                archforge_shell_api::panels::reveal_cx(cx, ui, crate::uml_state::STEREOTYPE_VALUE, field);
            }
            if left == Typed::Cancelled {
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.stereotypes.value = None;
                }
                return below;
            }
            if matches!(left, Typed::Left { .. }) && editing.is_some() {
                let values = entered(&text, single);
                if values == typed && refused.is_none() {
                    if let Some(uml) = uml_mut(cx.notation_states) {
                        uml.stereotypes.value = None;
                    }
                } else {
                    write_values(cx, element_id, s_id, p_id, values, Some(text));
                }
            } else if text != current || refused.is_some() {
                let changed = editing.as_ref().is_none_or(|v| v.text != text);
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.stereotypes.value = Some(ValueEdit {
                        element: element_id,
                        stereotype: s_id,
                        property: p_id,
                        text,
                        refused: if changed && editing.is_some() { None } else { refused.clone() },
                    });
                }
            } else if editing.is_some()
                && let Some(uml) = uml_mut(cx.notation_states)
            {
                uml.stereotypes.value = None;
            }
            if let Some(why) = refused {
                below = crate::uml_values::refusal_under(cx, ui, p, field, &id, &why);
            }
        }
    }
    below
}

fn value_refusal(uis: &[&'static dyn NotationUi], store: &Store, property: Obj, problem: &ValueProblem) -> String {
    values_said(uis, &problem.typed(store, property)).unwrap_or_else(|| problem.said(store, property))
}

fn values_said(uis: &[&'static dyn NotationUi], values: &Values) -> Option<String> {
    let p_name = values.property.as_str();
    Some(match &values.misfit {
        ValueMisfit::TooMany { max } => fmt(&tr("{name} holds at most {n} values."), &[("name", p_name), ("n", &max.to_string())]),
        ValueMisfit::Empty => tr("A value is empty. Clear the field to show the default."),
        ValueMisfit::TooLong { max } => fmt(&tr("A value is longer than {n} characters."), &[("n", &max.to_string())]),
        ValueMisfit::Unread { value, accepted } => {
            let accepted = match accepted {
                Accepted::Integer => tr("A whole number, such as 42 or -7."),
                Accepted::Real => tr("A number, such as 2.5 or -1e3."),
                Accepted::Boolean => tr("true or false."),
                Accepted::UnlimitedNatural => tr("A whole number of 0 or more, or *."),
                Accepted::Text => tr("Any text."),
                Accepted::Literals(names) => fmt(&tr("One of {literals}."), &[("literals", &names.join(", "))]),
                Accepted::NoLiterals { enumeration } => fmt(&tr("The enumeration {name} has no literals yet."), &[("name", enumeration)]),
            };
            fmt(&tr("{value} is no value of {name}. {accepted}"), &[("value", value), ("name", p_name), ("accepted", &accepted)])
        }
        ValueMisfit::PastLimit { value, limit } => crate::uml_panel::past_limit_said(value, *limit),
        ValueMisfit::Count { given, lower, upper } => {
            let bounds = applications::bounds_text(*lower, *upper);
            let given = u64::try_from(*given).unwrap_or(u64::MAX);
            fmt(
                &trn("{name} holds [{bounds}] values; {n} is given.", "{name} holds [{bounds}] values; {n} are given.", given),
                &[("name", p_name), ("bounds", &bounds)],
            )
        }
        ValueMisfit::Twice { value } => fmt(&tr("{name} holds each value once, and {value} is there twice."), &[("name", p_name), ("value", value)]),
        ValueMisfit::Missing => fmt(&tr("No value of {name} is given. Give one, or clear its slot."), &[("name", p_name)]),
        ValueMisfit::NullAmongValues => fmt(&tr("Null stands alone: {name} is null or holds values, never both."), &[("name", p_name)]),
        ValueMisfit::NoObject { value } => {
            fmt(&tr("No object has the name or the id {value}. Give an object without a name by its id."), &[("value", value)])
        }
        ValueMisfit::SeveralObjects { name, count } => {
            fmt(&tr("{name} takes {n} objects named {object}. Give the id of one."), &[("name", p_name), ("n", &count.to_string()), ("object", name)])
        }
        ValueMisfit::NotAnObject { name, kind } => {
            let what = archforge_shell_api::panels::a_kind(uis, kind)?;
            fmt(&tr("{name} is {what}, not an object."), &[("name", name), ("what", &what)])
        }
        ValueMisfit::NoInstance { object, ty } => {
            fmt(&tr("{object} is not an instance of {type}, the type of {name}."), &[("object", object), ("type", ty), ("name", p_name)])
        }
        ValueMisfit::NoField { field, data_type, fields } => fmt(
            &tr("{field} is no field of {type}. Its fields are {fields}."),
            &[("field", field), ("type", data_type), ("fields", &fields.join(", "))],
        ),
        ValueMisfit::NotHeld { value } => {
            fmt(&tr("{value} is no value {name} holds. Give a new one by its fields."), &[("value", value), ("name", p_name)])
        }
    })
}

fn write_values(cx: &mut Ctx, element: Uuid, s_id: Uuid, p_id: Uuid, values: Vec<String>, typed: Option<String>) {
    let problem = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        let property = store.by_uuid(p_id)?;
        applications::read_values(store, property, &values).err().map(|e| value_refusal(cx.notation_uis, store, property, &e))
    });
    if let Some(why) = problem {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.stereotypes.value =
                Some(ValueEdit { element, stereotype: s_id, property: p_id, text: typed.unwrap_or_else(|| values.join(", ")), refused: Some(why) });
        }
        return;
    }
    let params = json!({ "element": element.to_string(), "stereotype": s_id.to_string(), "property": p_id.to_string(), "values": values });
    let Some(session) = cx.session.as_mut() else { return };
    let out = session.execute("uml.stereotype.set-value", &params);
    match out {
        Ok(_) => {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.stereotypes.value = None;
            }
            cx.panels.notice = None;
        }
        Err(e) => {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.stereotypes.value = Some(ValueEdit {
                    element,
                    stereotype: s_id,
                    property: p_id,
                    text: typed.unwrap_or_else(|| values.join(", ")),
                    refused: Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
                });
            }
        }
    }
}

pub(crate) fn open_class_diagram(cx: &Ctx) -> Option<(Uuid, Obj)> {
    let id = cx.canvas.active?;
    let store = cx.session.as_ref()?.doc();
    let d = store.by_uuid(id)?;
    let kind = store.get(d, archforge_diagram::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string));
    (kind.as_deref() == Some(archforge_uml::STRUCTURE_DIAGRAM)).then_some((id, d))
}

fn show_values_check(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, left: f32, y: f32) -> f32 {
    let Some((d_id, d)) = open_class_diagram(cx) else { return y };
    let was = cx.session.as_ref().is_some_and(|s| applications::values_shown(s.doc(), d));
    let mut on = was;
    archforge_shell_api::panels::check_cx(cx, ui, p, pos2(left, y), SHOW_ID, &tr("Show stereotype values on this diagram"), &mut on);
    if on != was
        && let Err(e) = show_values(cx, d_id, on)
    {
        cx.panels.notice = Some(e);
    }
    y + 28.0
}

pub fn show_values(cx: &mut Ctx, d: Uuid, on: bool) -> Result<(), String> {
    let session = cx.session.as_mut().ok_or_else(|| tr("The model could not be opened"))?;
    session
        .execute("uml.stereotype.show-values", &json!({ "diagram": d.to_string(), "show": on }))
        .map(|_| cx.panels.notice = None)
        .map_err(|e| archforge_shell_api::panels::refusal(cx.notation_uis, &e))
}

fn picker(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, anchor: Rect, add_id: &str, element: Obj, element_id: Uuid) {
    if uml_mut(cx.notation_states).is_some_and(|uml| uml.stereotypes.filter.take(ui)) {
        cx.panels.menu_reached = None;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let filter = uml(cx.notation_states).map(|uml| uml.stereotypes.filter.text().to_string()).unwrap_or_default();
    let rows = picks(store, element, &filter);
    let heading = fmt(&tr("Apply to {name}"), &[("name", &name(store, element))]);
    let split = rows.iter().position(|r| !r.live && !r.ticked);
    let window = ui.ctx().content_rect();
    let width = 280.0_f32.max(anchor.width()).min((window.width() - 16.0).max(anchor.width()));
    let head = if filter.is_empty() { 28.0 } else { 46.0 };
    let gap = if split.is_some_and(|s| s > 0) { 9.0 } else { 0.0 };
    let empty = if rows.is_empty() { 30.0 } else { 0.0 };
    let full = 8.0 + head + rows.len() as f32 * 30.0 + gap + empty;
    let below = window.bottom() - 8.0 - (anchor.bottom() + 4.0);
    let height = full.min(below.max(8.0 + head + 30.0));
    let left = (anchor.right() - width).min(window.right() - 8.0 - width).max(window.left() + 8.0);
    let m = Rect::from_min_size(pos2(left, anchor.bottom() + 4.0), vec2(width, height));
    let live: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.live).map(|(i, _)| i).collect();
    let picked = ux::overlay(ui, archforge_shell_api::widgets::egui_id(&format!("{add_id}.layer")), m, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, m, 8.0, p.shadow);
        paint.rect_filled(m, 8.0, p.surface);
        paint.rect_stroke(m, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        ux::text(
            &paint,
            pos2(m.left() + 14.0, m.top() + 12.0),
            &archforge_shell_api::canvas::eyebrow_case(&heading),
            types::EYEBROW,
            p.text_muted,
            Some(m.width() - 28.0),
        );
        let line = Rect::from_min_max(pos2(m.left(), m.top() + 28.0), pos2(m.right(), m.top() + 46.0));
        let mut end = line.left() + 14.0;
        if !filter.is_empty() {
            let said = fmt(&tr("Filter: {text}"), &[("text", &filter)]);
            end = ux::text(&paint, pos2(end, m.top() + 30.0), &said, types::CAPTION, p.text_secondary, Some(m.width() - 28.0)).right();
        }
        input_method_at(ui, line, end);
        archforge_shell_api::widgets::record_visible(ui, cx.registry, &format!("{add_id}.menu"), "menu", m);
        let mut reached = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == add_id).map(|(_, i)| *i);
        let (down, up, enter) = ui.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        });
        if !live.is_empty() && (down || up) {
            let at = reached.and_then(|r| live.iter().position(|l| *l == r));
            let next = match at {
                None => 0,
                Some(i) if down => (i + 1).min(live.len() - 1),
                Some(i) => i.saturating_sub(1),
            };
            reached = live.get(next).copied();
        }
        let reached_for_enter = reached.or_else(|| live.first().copied());
        cx.panels.menu_reached = reached.map(|i| (add_id.to_string(), i));
        let list = Rect::from_min_max(pos2(m.left(), m.top() + 4.0 + head), pos2(m.right(), m.bottom() - 4.0));
        let clipped = paint.with_clip_rect(list);
        if rows.is_empty() {
            let said = if filter.is_empty() {
                tr("No stereotype yet. Make one in a profile from Models ▸ New ▸ Stereotype.")
            } else {
                tr("No stereotype matches.")
            };
            ux::text_mid(&clipped, list.left() + 14.0, list.top() + 15.0, &said, types::SMALL, p.text_muted, Some(list.width() - 28.0));
        }
        let mut picked = None;
        for (i, row) in rows.iter().enumerate() {
            let past = if split.is_some_and(|s| s > 0 && i >= s) { gap } else { 0.0 };
            if split == Some(i) && i > 0 {
                let line_y = list.top() + i as f32 * 30.0 + gap / 2.0;
                clipped.rect_filled(Rect::from_min_size(pos2(m.left() + 12.0, line_y), vec2(m.width() - 24.0, 1.0)), 0.0, p.border);
            }
            let r = Rect::from_min_size(pos2(m.left() + 4.0, list.top() + i as f32 * 30.0 + past), vec2(m.width() - 8.0, 30.0));
            if !list.intersects(r) {
                continue;
            }
            let rid = format!("{add_id}.{}", row.stereotype);
            let resp = if row.live {
                control_cx(cx, ui, &rid, "menu-item", r.intersect(list), true).accessible_name(format!("{} {}", row.label, row.detail))
            } else {
                archforge_shell_api::widgets::record_visible(ui, cx.registry, &rid, "menu-item", r.intersect(list));
                let resp = ui.interact(r.intersect(list), archforge_shell_api::widgets::egui_id(&rid), Sense::hover());
                let why = row.why.clone().unwrap_or_else(|| row.detail.clone());
                let ticked = row.ticked;
                ui.ctx().accesskit_node_builder(archforge_shell_api::widgets::egui_id(&rid), |node| {
                    node.set_role(egui::accesskit::Role::MenuItem);
                    node.set_disabled();
                    if ticked {
                        node.set_toggled(egui::accesskit::Toggled::True);
                    }
                    node.set_description(why.clone());
                });
                resp.on_hover_text(why).accessible_name(row.label.as_str())
            };
            if row.live && (resp.hovered() || reached == Some(i)) {
                clipped.rect_filled(r, 5.0, p.page);
            } else if row.ticked {
                clipped.rect_filled(r, 5.0, p.accent_tint);
            }
            let ink = if row.ticked {
                p.accent
            } else if row.live {
                p.text
            } else {
                p.text_muted
            };
            let tick = if row.ticked { 22.0 } else { 0.0 };
            let detail = ux::galley(&clipped, &row.detail, types::CAPTION, p.text_muted, Some(m.width() / 2.0));
            let dw = detail.size().x;
            clipped.galley(pos2(r.right() - 10.0 - tick - dw, r.center().y - detail.size().y / 2.0), detail, p.text_muted.into());
            if row.ticked {
                ux::icon_mid(&clipped, pos2(r.right() - 16.0, r.center().y), &icons::TICK, p.accent);
            }
            ux::text_mid(&clipped, r.left() + 10.0, r.center().y, &row.label, types::SMALL, ink, Some((r.width() - 30.0 - tick - dw).max(0.0)));
            if row.live && (resp.clicked() || (enter && reached_for_enter == Some(i))) {
                picked = Some(row.stereotype);
            }
        }
        picked
    });
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos) || anchor.contains(pos)));
    if picked.is_some() || outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        cx.panels.menu = None;
        cx.panels.menu_reached = None;
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.stereotypes.filter.clear();
        }
    }
    if let Some(s) = picked {
        match run_cx(cx, "uml.stereotype.apply", json!({ "element": element_id.to_string(), "stereotype": s.to_string() })) {
            Ok(_) => {
                cx.panels.notice = None;
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.stereotypes.refused = None;
                }
            }
            Err(e) => {
                if let Some(uml) = uml_mut(cx.notation_states) {
                    uml.stereotypes.refused = Some((element_id, e));
                }
            }
        }
    }
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    ["Apply stereotype", VALUES_HELP, NONE_HELP].into_iter()
}
