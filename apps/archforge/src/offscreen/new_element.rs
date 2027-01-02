use egui::{Event, vec2};

use super::{Screen, versions};
use archforge_ui_egui::{Shell, testing};

pub(super) const ACTOR_SCREENS: [Screen; 2] = [Screen::WorkspaceNewActor, Screen::WorkspaceNewActorNameTaken];
pub(super) const USE_CASE_SCREENS: [Screen; 2] = [Screen::WorkspaceNewUseCase, Screen::WorkspaceNewUseCaseOwners];
pub(super) const SYSTEM_SCREENS: [Screen; 4] =
    [Screen::WorkspaceSystemKinds, Screen::WorkspaceChooseSystem, Screen::WorkspaceNewClass, Screen::WorkspaceNewComponentNameTaken];

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    if SYSTEM_SCREENS.contains(&screen) {
        versions::click(h, "workspace.tools.system-boundary-kinds")?;
        match screen {
            Screen::WorkspaceChooseSystem => versions::click(h, "workspace.system-boundary.existing")?,
            Screen::WorkspaceNewClass => versions::click(h, "workspace.system-boundary.new-class")?,
            Screen::WorkspaceNewComponentNameTaken => versions::click(h, "workspace.system-boundary.new-component")?,
            _ => return pointer_gone(h),
        }
    } else {
        versions::click(h, if ACTOR_SCREENS.contains(&screen) { "workspace.tools.actor" } else { "workspace.tools.use-case" })?;
    }
    let canvas = h.state().widgets().iter().find(|w| w.id == "workspace.canvas").ok_or("no canvas is drawn")?.rect;
    let middle = egui::pos2((canvas[0] + canvas[2]) / 2.0, (canvas[1] + canvas[3]) / 2.0);
    testing::click(h, middle + vec2(-120.0, 60.0));
    let taken = match screen {
        Screen::WorkspaceNewActorNameTaken => Some(("Member", "workspace.new-actor.create")),
        Screen::WorkspaceNewComponentNameTaken => Some(("Kiosk", "workspace.new-component.create")),
        _ => None,
    };
    if let Some((name, create)) = taken {
        h.event(Event::Text(name.into()));
        h.run();
        versions::click(h, create)?;
    }
    if screen == Screen::WorkspaceNewUseCaseOwners {
        versions::click(h, "workspace.new-use-case.owner")?;
    }
    pointer_gone(h)
}

fn pointer_gone(h: &mut egui_kittest::Harness<'static, Shell>) -> Result<(), String> {
    h.event(Event::PointerGone);
    h.run();
    Ok(())
}
