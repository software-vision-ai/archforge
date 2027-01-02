use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::explorer::fresh_name;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::notation_ui::{Detail, Subject};
use archforge_shell_api::panels::{FIELD, PAD, PATH_SEP, ROW, name_field_cx, problems_section_cx, run_cx, section_cx, select_element_cx};
use archforge_shell_api::widgets::row_name;
use archforge_uml::{nesting, use_cases};
use egui::{Align, Rect, pos2, vec2};
use serde_json::json;

use crate::uml_panel::{package_menu, package_parts, package_select};
use crate::uml_state::menus;
use crate::ux::{self, Icon, Palette, icons, types};

pub(crate) const KIND: &str = "component";
const OWNER_ID: &str = "workspace.properties.component.owner";
const OWNED_ID: &str = "workspace.properties.component.owned";
const OFFERED_ID: &str = "workspace.properties.component.offered";

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

pub(crate) fn offer() -> (&'static str, String, &'static Icon) {
    (KIND, tr("Component"), &icons::COMPONENT)
}

pub(crate) fn free_name(store: &Store, package: Obj) -> Option<String> {
    free_classifier_name(store, package, "Component")
}

pub(crate) fn free_classifier_name(store: &Store, package: Obj, stem: &str) -> Option<String> {
    fresh_name(stem, archforge_uml::names::classifiers(store, package).into_iter().map(|c| name(store, c)), false)
}

fn owner_path(store: &Store, component: Obj) -> Vec<String> {
    archforge_uml::commands::package_of(store, component).map(|p| package_parts(store, p)).unwrap_or_default()
}

pub(crate) fn detail(store: &Store, component: Obj) -> Detail {
    Detail { kind: tr("Component"), way: owner_path(store, component), sep: PATH_SEP }
}

struct GoalRow {
    id: Uuid,
    name: String,
    path: Vec<String>,
}

fn goal_rows(store: &Store, goals: Vec<Obj>) -> Vec<GoalRow> {
    let row = |goal: Obj| {
        let path = nesting::owners(store, goal).into_iter().map(|owner| name(store, owner)).collect();
        Some(GoalRow { id: store.uuid(goal).ok()?, name: name(store, goal), path })
    };
    goals.into_iter().filter_map(row).collect()
}

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let (Some(component), Some(id), Some(store)) = (subject.obj, subject.id, cx.session.as_ref().map(|s| s.doc())) else { return };
    let here = owner_path(store, component);
    let owned = goal_rows(store, use_cases::owned(store, component));
    let offered = goal_rows(store, use_cases::offered(store, component));
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let at = pos2(r.left() + PAD, y);
    name_field_cx(cx, ui, p, at, width, subject, "uml.component.rename", "component");
    let below_name = at + vec2(0.0, 17.0 + FIELD + 12.0);
    let owner = package_select(cx, ui, p, below_name, width, OWNER_ID, &tr("Owner"), &here, menus::COMPONENT_OWNER);
    let y = goals_section(cx, ui, p, r, owner.bottom() + 16.0, OWNED_ID, (&tr("Owned use cases"), &tr("No owned use cases")), &owned);
    let y = goals_section(cx, ui, p, r, y, OFFERED_ID, (&tr("Use cases offered"), &tr("No use cases offered")), &offered);
    problems_section_cx(cx, ui, p, r, y, component);
    if cx.panels.menu == Some(menus::COMPONENT_OWNER)
        && let Some(to) = package_menu(cx, ui, p, owner, OWNER_ID)
    {
        cx.panels.notice = run_cx(cx, "uml.component.move", json!({ "component": id.to_string(), "package": to.to_string() })).err();
    }
}

#[allow(clippy::too_many_arguments, reason = "a section is drawn as the shell draws one, with its rows and the words for none")]
fn goals_section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, id: &str, (title, none): (&str, &str), goals: &[GoalRow]) -> f32 {
    let mut y = section_cx(cx, ui, p, r, y, title, None).unwrap_or(y + 50.0) - 6.0;
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if goals.is_empty() {
        let g = ux::galley_rows(ui.painter(), none, types::CAPTION, p.text_muted, Some(width), 3);
        let tall = g.size().y;
        ui.painter().galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    for goal in goals {
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        let said = row_name([goal.name.as_str(), &goal.path.join(PATH_SEP)]);
        let owner = goal.path.last().map(std::slice::from_ref).unwrap_or_default();
        let id = format!("{id}.{}", goal.id);
        let resp = crate::uml_objects::placed_row(cx, ui, p, row, &id, &icons::USE_CASE_DIAGRAM, &goal.name, (owner, Align::Max), &said);
        if resp.on_hover_text(&said).clicked() {
            select_element_cx(cx, goal.id);
        }
        y += ROW;
    }
    cx.registry.reach_past(y);
    y + 10.0
}
