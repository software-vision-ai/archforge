//! An actor's Properties (AR-1072): its name, which renames it, and its Owner, the package that holds
//! it, a pick moving it there; its description is the shell's own field above them. The line under its
//! name says that it is an actor and the path of its package ([`detail`]), as the search does beside
//! it, which tells two actors of one name apart. Each change is one undo step through the
//! `uml.actor.*` commands, and a refusal, such as of a name that another actor of the package has, is
//! the panel's notice. Dragging the actor's row onto a package in Models runs the same move
//! (`drop_on`).

use archforge_mof::{Obj, Store};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::notation_ui::{Detail, Subject};
use archforge_shell_api::panels::{FIELD, PAD, PATH_SEP, name_field_cx, path_select_field_cx, problems_section_cx, run_cx};
use egui::{Rect, pos2};
use serde_json::json;

use crate::uml_panel::{package_menu, package_parts};
use crate::uml_state::menus;
use crate::ux::Palette;

/// The automation id of an actor's Owner select; its list's rows take it as their stem.
pub(crate) const OWNER_ID: &str = "workspace.properties.actor.owner";

/// The path of the package that holds `actor`, its names from the root down.
fn owner_path(store: &Store, actor: Obj) -> Vec<String> {
    archforge_uml::commands::package_of(store, actor).map(|p| package_parts(store, p)).unwrap_or_default()
}

/// What stands beside or under an actor's name to say what it is and where: `Actor · Commerce
/// platform › Services`.
pub(crate) fn detail(store: &Store, actor: Obj) -> Detail {
    Detail { kind: tr("Actor"), way: owner_path(store, actor), sep: PATH_SEP }
}

/// An actor's fields from `y`: its Name, then its Owner on a row of its own, so its path has the
/// panel's width, then its problems when it has any. The Owner's list holds every package by its
/// whole path; it is drawn last, over what is below it.
pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let (Some(actor), Some(id)) = (subject.obj, subject.id) else { return };
    let Some(here) = cx.session.as_ref().map(|s| owner_path(s.doc(), actor)) else { return };
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let left = r.left() + PAD;
    name_field_cx(cx, ui, p, pos2(left, y), width, subject, "uml.actor.rename", "actor");
    let at = pos2(left, y + 17.0 + FIELD + 12.0);
    let owner = path_select_field_cx(cx, ui, p, at, width, OWNER_ID, &tr("Owner"), &here, menus::ACTOR_OWNER);
    problems_section_cx(cx, ui, p, r, owner.bottom() + 16.0, actor);
    if cx.panels.menu == Some(menus::ACTOR_OWNER)
        && let Some(to) = package_menu(cx, ui, p, owner, OWNER_ID)
    {
        cx.panels.notice = run_cx(cx, "uml.actor.move", json!({ "actor": id.to_string(), "package": to.to_string() })).err();
    }
}
