use egui::Event;
use serde_json::{Value, json};

use super::{Screen, new_element, versions};
use archforge_ui_egui::{Shell, testing};

pub(super) const SCREENS: [Screen; 12] = [
    Screen::WorkspaceComponentProperties,
    Screen::WorkspaceUseCases,
    Screen::WorkspaceUseCaseNewInside,
    Screen::WorkspaceUseCaseFigures,
    Screen::WorkspaceSystemBoundaries,
    Screen::WorkspaceUseCaseOwners,
    Screen::WorkspaceMoveUseCase,
    Screen::WorkspaceCannotMoveUseCase,
    Screen::WorkspaceUseCaseLines,
    Screen::WorkspaceUseCaseLineDragged,
    Screen::WorkspaceUseCaseAssociation,
    Screen::WorkspaceUseCaseActors,
];
const LINES: [Screen; 2] = [Screen::WorkspaceUseCaseLines, Screen::WorkspaceUseCaseLineDragged];
const MOVED: [Screen; 3] = [Screen::WorkspaceUseCaseOwners, Screen::WorkspaceMoveUseCase, Screen::WorkspaceCannotMoveUseCase];
const ASSOCIATED: [Screen; 2] = [Screen::WorkspaceUseCaseAssociation, Screen::WorkspaceUseCaseActors];

const KINDS: &str = "Reminder kinds";

pub(super) fn sample(shell: &mut Shell, services: archforge_mof::Uuid, member: &Value, screen: Screen) -> Result<(), String> {
    let (services, moved, component) = (services.to_string(), MOVED.contains(&screen), screen == Screen::WorkspaceComponentProperties);
    let mut run = |command: &str, params: Value| testing::run(shell, command, params).map(|made| made["id"].clone());
    let listed = |classes: Value, name: &str| {
        let classes = classes["classes"].as_array().cloned().unwrap_or_default();
        classes.into_iter().find(|c| c["name"] == name).map(|c| c["id"].clone()).ok_or_else(|| format!("the class {name}"))
    };
    let kiosk = run(if component { "uml.component.add" } else { "uml.class.add" }, json!({ "package": services, "name": "Kiosk" }))?;
    run("uml.enumeration.add", json!({ "package": services, "name": KINDS }))?;
    let lend = run("uml.use-case.add", json!({ "owner": services, "name": "Lend a book" }))?;
    run("uml.use-case.add", json!({ "owner": member, "name": "Renew my card" }))?;
    let check = run("uml.use-case.add", json!({ "owner": kiosk, "name": "Check a book out" }))?;
    let scan = run("uml.use-case.add", json!({ "owner": check, "name": "Scan the book" }))?;
    run("element.describe", json!({ "element": scan, "text": "The reader holds the book's code under the scanner." }))?;
    if component {
        run("uml.use-case.add", json!({ "owner": kiosk, "name": "Pay a fine" }))?;
        run("element.describe", json!({ "element": kiosk, "text": "Stands at the door, for members who come after closing time." }))?;
    }
    if new_element::SYSTEM_SCREENS.contains(&screen) {
        run("uml.component.add", json!({ "package": services, "name": "Member services" }))?;
    }
    let desk = listed(testing::run(shell, "uml.class.list", json!({ "package": services }))?, "Desk")?;
    for (goal, subject) in [(&scan, &desk), (&scan, &kiosk), (&lend, &desk), (&lend, &kiosk)].into_iter().take(if moved || component { 4 } else { 2 })
    {
        testing::run(shell, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": subject }))?;
    }
    if moved {
        let other =
            testing::run(shell, "diagram.add", json!({ "kind": archforge_uml::USE_CASE_DIAGRAM, "element": services, "name": "Desk services" }))?;
        testing::run(shell, "diagram.place", json!({ "diagram": other["id"], "element": lend, "x": 120, "y": 120 }))?;
    }
    if moved || screen == Screen::WorkspaceUseCaseFigures {
        figures(shell, &services, member, [&lend, &check])?;
    }
    let line = if LINES.contains(&screen) { Some(lines(shell, &services, member, [&lend, &check])?) } else { None };
    let associated = if ASSOCIATED.contains(&screen) { Some(associations(shell, &services, member, [&lend, &scan])?) } else { None };
    let system = if screen == Screen::WorkspaceSystemBoundaries { Some(boundaries(shell, &services, member, &desk)?) } else { None };
    let selected = match screen {
        Screen::WorkspaceUseCaseLineDragged => None,
        Screen::WorkspaceUseCaseLines => line.as_ref(),
        Screen::WorkspaceUseCaseAssociation => associated.as_ref(),
        Screen::WorkspaceSystemBoundaries => system.as_ref(),
        Screen::WorkspaceComponentProperties => Some(&kiosk),
        Screen::WorkspaceUseCases => Some(&scan),
        _ => Some(&lend),
    };
    testing::run(shell, "view.select", json!({ "ids": selected.into_iter().collect::<Vec<_>>() }))?;
    let opened = [&check, &kiosk, member].map(|id| id.as_str().and_then(archforge_mof::Uuid::parse));
    shell.explorer.expanded.extend(opened.into_iter().flatten());
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

fn associations(shell: &mut Shell, services: &str, member: &Value, [lend, scan]: [&Value; 2]) -> Result<Value, String> {
    let mut run = |command: &str, params: Value| testing::run(shell, command, params).map(|made| made["id"].clone());
    let librarian = run("uml.actor.add", json!({ "package": services, "name": "Librarian at the desk" }))?;
    run("uml.association.add", json!({ "from": librarian, "to": lend }))?;
    run("uml.association.add", json!({ "from": member, "to": scan }))?;
    run("uml.association.add", json!({ "from": member, "to": lend, "name": "borrows" }))
}

fn figures(shell: &mut Shell, services: &str, member: &Value, [lend, check]: [&Value; 2]) -> Result<(), String> {
    let diagram = shell.canvas.active.ok_or("the use case diagram")?.to_string();
    let long = "Remind the members of the reading club of every book that is due back this week or overdue";
    let remind = testing::run(shell, "uml.use-case.add", json!({ "owner": services, "name": long }))?["id"].clone();
    let note = testing::run(shell, "diagram.get", json!({ "diagram": diagram }))?["nodes"][0]["id"].clone();
    for (element, x, y) in [(member, 120, 300), (lend, 360, 240), (check, 360, 380), (&remind, 70, 440)] {
        let node = testing::run(shell, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y }))?["id"].clone();
        if element == lend {
            testing::run(shell, "diagram.link-note", json!({ "diagram": diagram, "note": note, "target": node }))?;
        }
    }
    Ok(())
}

fn boundaries(shell: &mut Shell, services: &str, member: &Value, desk: &Value) -> Result<Value, String> {
    let diagram = shell.canvas.active.ok_or("the use case diagram")?.to_string();
    let system = testing::run(shell, "uml.component.add", json!({ "package": services, "name": "Member services" }))?["id"].clone();
    let note = testing::run(shell, "diagram.get", json!({ "diagram": diagram }))?["nodes"][0]["id"].clone();
    testing::run(shell, "diagram.unplace", json!({ "nodes": [note] }))?;
    let mut place = |element: &Value, [x, y]: [i32; 2], [width, height]: [i32; 2]| {
        let params = json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": width, "height": height });
        testing::run(shell, "diagram.place", params).map(|node| node["id"].clone())
    };
    place(&system, [230, 40], [0, 0])?;
    place(member, [50, 180], [0, 0])?;
    let filled = place(desk, [230, 470], [260, 130])?;
    for (name, y) in [("Reserve a book", 140), ("Renew a loan", 290)] {
        let goal = testing::run(shell, "uml.use-case.add", json!({ "owner": system, "name": name }))?["id"].clone();
        let params = json!({ "diagram": diagram, "element": goal, "x": 350, "y": y });
        testing::run(shell, "diagram.place", params)?;
        testing::run(shell, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": system }))?;
        testing::run(shell, "uml.association.add", json!({ "from": member, "to": goal }))?;
    }
    testing::run(shell, "diagram.connect-all", json!({ "diagram": diagram }))?;
    testing::run(shell, "diagram.style", json!({ "ids": [filled], "fill": "#EBF0FE" }))?;
    Ok(system)
}

fn lines(shell: &mut Shell, services: &str, member: &Value, [lend, check]: [&Value; 2]) -> Result<Value, String> {
    let diagram = shell.canvas.active.ok_or("the use case diagram")?.to_string();
    let note = testing::run(shell, "diagram.get", json!({ "diagram": diagram }))?["nodes"][0]["id"].clone();
    testing::run(shell, "diagram.unplace", json!({ "nodes": [note] }))?;
    let librarian = testing::run(shell, "uml.actor.add", json!({ "package": services, "name": "Librarian" }))?["id"].clone();
    let renew = testing::run(shell, "uml.use-case.add", json!({ "owner": services, "name": "Renew a loan" }))?["id"].clone();
    for (element, x, y) in [(member, 130, 130), (&librarian, 130, 390), (lend, 380, 80), (&renew, 380, 230), (check, 380, 380)] {
        testing::run(shell, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y }))?;
    }
    let mut lent = Value::Null;
    for (actor, goal) in [(member, &renew), (&librarian, lend), (&librarian, &renew), (member, lend)] {
        lent = testing::run(shell, "uml.association.add", json!({ "from": actor, "to": goal }))?["id"].clone();
    }
    testing::run(shell, "diagram.connect-all", json!({ "diagram": diagram }))?;
    Ok(lent)
}

pub(super) fn drag_between(h: &mut egui_kittest::Harness<'static, Shell>, [from, to]: [&str; 2]) -> Result<egui::Pos2, String> {
    let middle = |name: &str| {
        let shell = h.state();
        let store = shell.session.as_ref().ok_or("no project is open")?.doc();
        let shown = |o: &archforge_mof::Obj| archforge_core::name_of(store, *o) == name && !archforge_diagram::views_of(store, *o).2.is_empty();
        let node = store.alive().find(shown).and_then(|o| store.uuid(archforge_diagram::views_of(store, o).2[0]).ok()).ok_or("the figure")?;
        let id = format!("workspace.canvas.node.{node}");
        let at = shell.widgets().iter().find(|w| w.id == id).ok_or("the figure on the canvas")?.rect;
        Ok::<_, String>(egui::pos2((at[0] + at[2]) / 2.0, (at[1] + at[3]) / 2.0))
    };
    let (from, to) = (middle(from)?, middle(to)?);
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    h.event(Event::PointerMoved(to));
    h.run();
    Ok(to)
}

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    if MOVED.contains(&screen) {
        versions::click(h, "workspace.properties.use-case.owner")?;
        if screen != Screen::WorkspaceUseCaseOwners {
            let owner = if screen == Screen::WorkspaceMoveUseCase { "Services Kiosk Class" } else { "Lend a book" };
            h.event(Event::Text(owner.into()));
            h.run();
            h.key_press(egui::Key::Enter);
            h.run();
        }
        h.event(Event::PointerGone);
        h.run();
    }
    if screen == Screen::WorkspaceUseCaseLineDragged {
        versions::click(h, "workspace.tools.relationship")?;
        return drag_between(h, ["Member", "Check a book out"]).map(|_| ());
    }
    if screen != Screen::WorkspaceUseCaseNewInside {
        return Ok(());
    }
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
