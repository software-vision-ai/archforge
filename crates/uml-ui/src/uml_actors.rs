use archforge_mof::{Obj, Store};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::explorer::fresh_name;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::notation_ui::{Detail, Subject};
use archforge_shell_api::panels::{FIELD, PAD, PATH_SEP, name_field_cx, problems_section_cx, run_cx};
use egui::{Rect, pos2};
use serde_json::json;

use crate::uml_panel::{package_menu, package_parts, package_select};
use crate::uml_state::menus;
use crate::ux::Palette;

pub(crate) const OWNER_ID: &str = "workspace.properties.actor.owner";

pub(crate) fn free_name(store: &Store, package: Obj) -> Option<String> {
    let taken = archforge_uml::actors::actors(store, package).into_iter().map(|actor| archforge_core::name_of(store, actor));
    fresh_name("Actor", taken, false)
}

fn owner_path(store: &Store, actor: Obj) -> Vec<String> {
    archforge_uml::commands::package_of(store, actor).map(|p| package_parts(store, p)).unwrap_or_default()
}

pub(crate) fn detail(store: &Store, actor: Obj) -> Detail {
    Detail { kind: tr("Actor"), way: owner_path(store, actor), sep: PATH_SEP }
}

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let (Some(actor), Some(id)) = (subject.obj, subject.id) else { return };
    let Some(here) = cx.session.as_ref().map(|s| owner_path(s.doc(), actor)) else { return };
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    name_field_cx(cx, ui, p, pos2(left, y), width, subject, "uml.actor.rename", "actor");
    let at = pos2(left, y + 17.0 + FIELD + 12.0);
    let owner = package_select(cx, ui, p, at, width, OWNER_ID, &tr("Owner"), &here, menus::ACTOR_OWNER);
    let none = tr("This actor takes part in no use case yet.");
    let y = crate::uml_participation::section(cx, ui, p, r, owner.bottom() + 16.0, actor, &none);
    problems_section_cx(cx, ui, p, r, y, actor);
    if cx.panels.menu == Some(menus::ACTOR_OWNER)
        && let Some(to) = package_menu(cx, ui, p, owner, OWNER_ID)
    {
        cx.panels.notice = run_cx(cx, "uml.actor.move", json!({ "actor": id.to_string(), "package": to.to_string() })).err();
    }
}
