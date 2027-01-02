use egui::Event;
use serde_json::{Value, json};

use super::{Screen, use_cases, versions};
use archforge_ui_egui::{Shell, testing};

pub(super) const SCREENS: [Screen; 6] = [
    Screen::WorkspaceIncludeLines,
    Screen::WorkspaceIncludeDragged,
    Screen::WorkspaceIncludeCycle,
    Screen::WorkspaceIncludeTarget,
    Screen::WorkspaceIncludeProperties,
    Screen::WorkspaceIncludeGoal,
];

const RESERVE: &str = "Reserve a book";
const RENEW: &str = "Renew a loan";
const CHECK: &str = "Check availability";

pub(super) fn sample(shell: &mut Shell, services: archforge_mof::Uuid, member: &Value, screen: Screen) -> Result<(), String> {
    let diagram = shell.canvas.active.ok_or("the use case diagram")?.to_string();
    let note = testing::run(shell, "diagram.get", json!({ "diagram": diagram }))?["nodes"][0]["id"].clone();
    testing::run(shell, "diagram.unplace", json!({ "nodes": [note] }))?;
    testing::run(shell, "diagram.place", json!({ "diagram": diagram, "element": member, "x": 60, "y": 200 }))?;
    let mut goal = |name: &str, x: i32, y: i32| {
        let made = testing::run(shell, "uml.use-case.add", json!({ "owner": services.to_string(), "name": name }))?["id"].clone();
        testing::run(shell, "diagram.place", json!({ "diagram": diagram, "element": made, "x": x, "y": y }))?;
        Ok::<Value, String>(made)
    };
    let (reserve, renew) = (goal(RESERVE, 220, 80)?, goal(RENEW, 220, 360)?);
    let (check, find) = (goal(CHECK, 520, 220)?, goal("Find a copy", 520, 440)?);
    let target = screen == Screen::WorkspaceIncludeTarget;
    if target {
        goal("Look up a shelf", 800, 440)?;
        goal("Send receipt", 800, 80)?;
    }
    let taken_too = (screen == Screen::WorkspaceIncludeGoal).then_some(&check);
    for goal in [&reserve, &renew].into_iter().chain(taken_too) {
        testing::run(shell, "uml.association.add", json!({ "from": member, "to": goal }))?;
    }
    let again = (screen != Screen::WorkspaceIncludeDragged).then_some((&renew, if target { &reserve } else { &check }));
    let mut lines = Vec::new();
    for (including, included) in [(&reserve, &check), (&check, &find)].into_iter().chain(again) {
        lines.push(testing::run(shell, "uml.include.add", json!({ "including": including, "included": included }))?["id"].clone());
    }
    testing::run(shell, "diagram.connect-all", json!({ "diagram": diagram }))?;
    let selected = match screen {
        Screen::WorkspaceIncludeProperties => lines.into_iter().take(1).collect(),
        Screen::WorkspaceIncludeGoal => vec![check],
        Screen::WorkspaceIncludeTarget => vec![reserve],
        _ => Vec::new(),
    };
    testing::run(shell, "view.select", json!({ "ids": selected }))?;
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    session.mark_saved().map_err(|e| format!("mark_saved: {e:?}"))
}

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    let ends = match screen {
        Screen::WorkspaceIncludeDragged => Some([RENEW, CHECK]),
        Screen::WorkspaceIncludeCycle => Some([CHECK, RESERVE]),
        Screen::WorkspaceIncludeTarget => None,
        _ => return Ok(()),
    };
    versions::click(h, "workspace.tools.relationship-kinds")?;
    versions::click(h, "workspace.relate.include")?;
    let Some(ends) = ends else {
        h.key_press(egui::Key::Enter);
        h.run();
        return Ok(());
    };
    let at = use_cases::drag_between(h, ends)?;
    if screen == Screen::WorkspaceIncludeCycle {
        h.event(Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
        h.event(Event::PointerGone);
        h.run();
    }
    Ok(())
}
