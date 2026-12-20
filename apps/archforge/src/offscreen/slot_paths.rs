//! A slot drawn as a path (AR-951): `: Window` whose size is `medium : Area` drawn as a path, beside
//! a link of frames between the same two objects, which writes its name for the path; the path
//! selected with its Properties; the object selected, its slot editor ticking Show as path on this
//! diagram; and the same with a dash for panes, one of whose two values is drawn as a path. Without
//! the link they are UML 2.5.1's Figures 9.31, the size a row of the card, and 9.32, the size a path
//! (AR-960).

use serde_json::json;

use super::{Screen, sample_open, sample_run};
use archforge_ui_egui::Shell;
use archforge_ui_egui::state::{Explorer, Panel};
use archforge_ui_egui::testing;

pub(super) const SCREENS: [Screen; 6] = [
    Screen::WorkspaceSlotRowFigure,
    Screen::WorkspaceSlotPathFigure,
    Screen::WorkspaceSlotPath,
    Screen::WorkspaceSlotPathProperties,
    Screen::WorkspaceSlotPathCheck,
    Screen::WorkspaceSlotPathMixed,
];

/// The package Shapes with Window, whose size is an Area, and Area, the association frames between
/// them naming neither end, the objects `: Window` and `medium : Area` on its object diagram, the
/// Window's size set to medium and drawn as a path, and a link of frames between the two. The
/// figures have no frames and no link, and Figure 9.31 lists the size on the card.
pub(super) fn sample(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let package = sample_run(shell, "uml.package.add", json!({ "name": "Shapes" }))?;
    let window = sample_run(shell, "uml.class.add", json!({ "package": package, "name": "Window" }))?;
    let area = sample_run(shell, "uml.class.add", json!({ "package": package, "name": "Area" }))?;
    sample_run(shell, "uml.attribute.add", json!({ "class": window, "name": "size", "type": area }))?;
    let figure = matches!(screen, Screen::WorkspaceSlotRowFigure | Screen::WorkspaceSlotPathFigure);
    let frames = json!({ "from": window, "to": area, "name": "frames" });
    let frames = if figure { None } else { Some(sample_run(shell, "uml.association.add", frames)?) };
    let called = if figure { "Window and area" } else { "Shapes" };
    let diagram = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": called, "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    let object = |shell: &mut Shell, name: &str, of: &str| {
        sample_run(shell, "uml.object.add", json!({ "package": package, "name": name, "classifiers": [of] }))
    };
    let (a_window, medium) = (object(shell, "", &window)?, object(shell, "medium", &area)?);
    sample_run(shell, "uml.slot.set", json!({ "object": a_window, "feature": "size", "values": [medium] }))?;
    let ([left, right], y) = if figure { ([60, 440], 90) } else { ([80, 520], 140) };
    let place = |shell: &mut Shell, element: &str, x: i32| {
        sample_run(shell, "diagram.place", json!({ "diagram": diagram, "element": element, "x": x, "y": y, "width": 180 }))
    };
    let (from, to) = (place(shell, &a_window, left)?, place(shell, &medium, right)?);
    if screen == Screen::WorkspaceSlotRowFigure {
        return sample_open(shell, &diagram, 2.0, egui::Vec2::ZERO);
    }
    if let Some(frames) = frames {
        let link = sample_run(shell, "uml.link.add", json!({ "association": frames, "ends": [a_window, medium] }))?;
        sample_run(shell, "diagram.connect", json!({ "diagram": diagram, "element": link, "source": from, "target": to }))?;
    }
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    let shown = json!({ "diagram": diagram, "object": a_window, "feature": "size", "show": true });
    let out = session.execute("uml.slot.show-path", &shown).map_err(|e| format!("uml.slot.show-path: {e:?}"))?;
    let path = out.value["paths"][0].as_str().ok_or("the path drawn")?.to_string();
    if screen == Screen::WorkspaceSlotPathMixed {
        let small = object(shell, "small", &area)?;
        sample_run(shell, "diagram.place", json!({ "diagram": diagram, "element": small, "x": 520, "y": 400, "width": 180 }))?;
        sample_run(shell, "uml.attribute.add", json!({ "class": window, "name": "panes", "type": area, "multiplicity": "*" }))?;
        sample_run(shell, "uml.slot.set", json!({ "object": a_window, "feature": "panes", "values": [medium, small] }))?;
        let session = shell.session.as_mut().ok_or("the sample needs a session")?;
        let panes = json!({ "diagram": diagram, "object": a_window, "feature": "panes", "show": true });
        let out = session.execute("uml.slot.show-path", &panes).map_err(|e| format!("uml.slot.show-path: {e:?}"))?;
        let to_small = out.value["paths"][1].as_str().ok_or("the path to small")?.to_string();
        sample_run(shell, "diagram.disconnect", json!({ "edge": to_small }))?;
        sample_run(shell, "diagram.resize", json!({ "node": from, "width": 180, "height": 120 }))?;
    } else {
        make_as_high_as(shell, &from, &to)?;
    }
    let zoom = match screen {
        Screen::WorkspaceSlotPathFigure => 2.0,
        Screen::WorkspaceSlotPath => 1.6,
        _ => 1.0,
    };
    sample_open(shell, &diagram, zoom, egui::Vec2::ZERO)?;
    if figure || screen == Screen::WorkspaceSlotPath {
        return Ok(());
    }
    let st = shell.session.as_ref().ok_or("the sample needs a session")?.doc();
    let edge = st.by_uuid(archforge_mof::Uuid::parse(&path).ok_or("the path's id")?).ok_or("the path")?;
    let value = st.get(edge, archforge_diagram::edge::ELEMENT).ok().and_then(|v| v.as_ref()).ok_or("the path's value")?;
    let value = st.uuid(value).map_err(|e| e.to_string())?.to_string();
    let selected = if screen == Screen::WorkspaceSlotPathProperties { value } else { a_window };
    testing::run(shell, "view.select", json!({ "ids": [selected] }))?;
    shell.explorer.expanded.extend(archforge_mof::Uuid::parse(&package));
    shell.state.show_explorer(Explorer::Models);
    shell.state.show_panel(Panel::Properties);
    Ok(())
}

/// Gives the card `node` the height of the card `other`, as Figure 9.32 draws `: Window` and
/// `medium : Area`.
fn make_as_high_as(shell: &mut Shell, node: &str, other: &str) -> Result<(), String> {
    let st = shell.session.as_ref().ok_or("the sample needs a session")?.doc();
    let card = st.by_uuid(archforge_mof::Uuid::parse(other).ok_or("the other card's id")?).ok_or("the other card")?;
    let height = archforge_diagram::grid::bounds_of(st, card).height;
    sample_run(shell, "diagram.resize", json!({ "node": node, "width": 180, "height": height }))?;
    Ok(())
}
