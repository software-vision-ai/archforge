use serde_json::{Value, json};

use super::{Screen, versions};
use archforge_ui_egui::{Shell, testing};

pub(super) const SCREENS: [Screen; 4] =
    [Screen::WorkspaceChooseSubject, Screen::WorkspaceSubjectDepicted, Screen::WorkspaceNewUseCaseInside, Screen::WorkspaceNewUseCaseSubjects];

pub(super) fn sample(shell: &mut Shell, services: archforge_mof::Uuid, member: &Value) -> Result<(), String> {
    let diagram = json!(shell.canvas.active.ok_or("the use case diagram")?.to_string());
    let services = services.to_string();
    let mut run = |command: &str, params: Value| testing::run(shell, command, params).map(|made| made["id"].clone());
    let desk = run("uml.class.add", json!({ "package": services, "name": "Lending desk" }))?;
    let kiosk = run("uml.component.add", json!({ "package": services, "name": "Kiosk" }))?;
    let reserve = run("uml.use-case.add", json!({ "owner": services, "name": "Reserve a book" }))?;
    for subject in [&desk, &kiosk] {
        run("uml.use-case.subject.add", json!({ "use_case": reserve, "subject": subject }))?;
    }
    let other = run("diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": services, "name": "Desk services" }))?;
    let drawn = testing::run(shell, "diagram.get", json!({ "diagram": diagram }))?["nodes"].clone();
    let notes: Vec<Value> = drawn.as_array().into_iter().flatten().map(|note| note["id"].clone()).collect();
    testing::run(shell, "diagram.unplace", json!({ "nodes": notes }))?;
    for (on, element, [x, y]) in [
        (&diagram, member, [30, 180]),
        (&diagram, &desk, [150, 40]),
        (&diagram, &reserve, [270, 120]),
        (&other, &desk, [80, 80]),
        (&other, &reserve, [200, 180]),
    ] {
        testing::run(shell, "diagram.place", json!({ "diagram": on, "element": element, "x": x, "y": y }))?;
    }
    testing::run(shell, "view.select", json!({ "ids": [reserve] }))?;
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    let system = |h: &egui_kittest::Harness<'static, Shell>| {
        let store = h.state().session.as_ref().ok_or("no project is open")?.doc();
        let desk = store.alive().find(|o| archforge_core::name_of(store, *o) == "Lending desk").ok_or("the lending desk")?;
        let node = *archforge_diagram::views_of(store, desk).2.first().ok_or("its boundary")?;
        let id = |o| store.uuid(o).map(|id| id.to_string()).map_err(|e| format!("its id: {e:?}"));
        Ok::<_, String>([id(desk)?, id(node)?])
    };
    let [desk, boundary] = system(h)?;
    match screen {
        Screen::WorkspaceChooseSubject => versions::click(h, "workspace.properties.use-case.subject.add")?,
        Screen::WorkspaceSubjectDepicted => versions::click(h, &format!("workspace.properties.use-case.subject.{desk}.remove"))?,
        _ => {
            versions::click(h, "workspace.tools.use-case")?;
            let boundary = format!("workspace.canvas.node.{boundary}");
            let at = h.state().widgets().iter().find(|w| w.id == boundary).ok_or("the boundary on the canvas")?.rect;
            testing::click(h, egui::pos2((at[0] + at[2]) / 2.0, at[3] - 60.0));
            if screen == Screen::WorkspaceNewUseCaseSubjects {
                versions::click(h, "workspace.new-use-case.subject")?;
            }
        }
    }
    h.event(egui::Event::PointerGone);
    h.run();
    Ok(())
}
