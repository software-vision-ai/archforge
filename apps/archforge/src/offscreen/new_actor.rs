use egui::{Event, vec2};

use super::{Screen, versions};
use archforge_ui_egui::{Shell, testing};

pub(super) const SCREENS: [Screen; 2] = [Screen::WorkspaceNewActor, Screen::WorkspaceNewActorNameTaken];

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    versions::click(h, "workspace.tools.actor")?;
    let canvas = h.state().widgets().iter().find(|w| w.id == "workspace.canvas").ok_or("no canvas is drawn")?.rect;
    let middle = egui::pos2((canvas[0] + canvas[2]) / 2.0, (canvas[1] + canvas[3]) / 2.0);
    testing::click(h, middle + vec2(-120.0, 60.0));
    if screen == Screen::WorkspaceNewActorNameTaken {
        h.event(Event::Text("Member".into()));
        h.run();
        versions::click(h, "workspace.new-actor.create")?;
    }
    h.event(Event::PointerGone);
    h.run();
    Ok(())
}
