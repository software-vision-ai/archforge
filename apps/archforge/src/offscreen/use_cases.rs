use egui::Event;
use serde_json::{Value, json};

use super::{Screen, versions};
use archforge_ui_egui::{Shell, testing};

pub(super) const SCREENS: [Screen; 2] = [Screen::WorkspaceUseCases, Screen::WorkspaceUseCaseNewInside];

const KINDS: &str = "Reminder kinds";

pub(super) fn sample(shell: &mut Shell, services: archforge_mof::Uuid, member: &Value, screen: Screen) -> Result<(), String> {
    let services = services.to_string();
    let mut run = |command: &str, params: Value| testing::run(shell, command, params).map(|made| made["id"].clone());
    let listed = |classes: Value, name: &str| {
        let classes = classes["classes"].as_array().cloned().unwrap_or_default();
        classes.into_iter().find(|c| c["name"] == name).map(|c| c["id"].clone()).ok_or_else(|| format!("the class {name}"))
    };
    let kiosk = run("uml.class.add", json!({ "package": services, "name": "Kiosk" }))?;
    run("uml.enumeration.add", json!({ "package": services, "name": KINDS }))?;
    let lend = run("uml.use-case.add", json!({ "owner": services, "name": "Lend a book" }))?;
    run("uml.use-case.add", json!({ "owner": member, "name": "Renew my card" }))?;
    let check = run("uml.use-case.add", json!({ "owner": kiosk, "name": "Check a book out" }))?;
    let scan = run("uml.use-case.add", json!({ "owner": check, "name": "Scan the book" }))?;
    run("element.describe", json!({ "element": scan, "text": "The reader holds the book's code under the scanner." }))?;
    let desk = listed(testing::run(shell, "uml.class.list", json!({ "package": services }))?, "Desk")?;
    for subject in [&desk, &kiosk] {
        testing::run(shell, "uml.use-case.subject.add", json!({ "use_case": scan, "subject": subject }))?;
    }
    let selected = if screen == Screen::WorkspaceUseCases { &scan } else { &lend };
    testing::run(shell, "view.select", json!({ "ids": [selected] }))?;
    let opened = [&check, &kiosk, member].map(|id| id.as_str().and_then(archforge_mof::Uuid::parse));
    shell.explorer.expanded.extend(opened.into_iter().flatten());
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    let store = h.state().session.as_ref().ok_or("no project is open")?.doc();
    let kinds = store.alive().find(|o| archforge_core::name_of(store, *o) == KINDS).and_then(|o| store.uuid(o).ok());
    let row = format!("workspace.explorer.row.{}", kinds.ok_or("the enumeration")?);
    let row = h.state().widgets().iter().find(|w| w.id == row).ok_or("the enumeration's row")?.rect;
    let at = egui::pos2(row[0] + 80.0, (row[1] + row[3]) / 2.0);
    h.event(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
    versions::click(h, "workspace.explorer.contextMenu.newInside")
}
