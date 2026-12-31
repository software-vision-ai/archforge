use egui::{Event, vec2};

use super::{Screen, versions};
use archforge_ui_egui::{Shell, testing};

pub(super) const ACTOR_SCREENS: [Screen; 2] = [Screen::WorkspaceNewActor, Screen::WorkspaceNewActorNameTaken];
pub(super) const USE_CASE_SCREENS: [Screen; 2] = [Screen::WorkspaceNewUseCase, Screen::WorkspaceNewUseCaseOwners];

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    versions::click(h, if ACTOR_SCREENS.contains(&screen) { "workspace.tools.actor" } else { "workspace.tools.use-case" })?;
    let canvas = h.state().widgets().iter().find(|w| w.id == "workspace.canvas").ok_or("no canvas is drawn")?.rect;
    let middle = egui::pos2((canvas[0] + canvas[2]) / 2.0, (canvas[1] + canvas[3]) / 2.0);
    testing::click(h, middle + vec2(-120.0, 60.0));
    if screen == Screen::WorkspaceNewActorNameTaken {
        h.event(Event::Text("Member".into()));
        h.run();
        versions::click(h, "workspace.new-actor.create")?;
    }
    if screen == Screen::WorkspaceNewUseCaseOwners {
        versions::click(h, "workspace.new-use-case.owner")?;
    }
    h.event(Event::PointerGone);
    h.run();
    Ok(())
}
