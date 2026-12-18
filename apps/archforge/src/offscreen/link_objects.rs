use serde_json::json;

use super::{Screen, sample_open, sample_run, versions};
use archforge_ui_egui::Shell;

type Harness = egui_kittest::Harness<'static, Shell>;

pub(super) const SCREENS: [Screen; 1] = [Screen::WorkspaceLinkObject];

pub(super) fn sample(shell: &mut Shell, _screen: Screen) -> Result<(), String> {
    let package = sample_run(shell, "uml.package.add", json!({ "name": "Jobs" }))?;
    let person = sample_run(shell, "uml.class.add", json!({ "package": package, "name": "Person" }))?;
    let company = sample_run(shell, "uml.class.add", json!({ "package": package, "name": "Company" }))?;
    let job = sample_run(shell, "uml.association-class.add", json!({ "from": person, "to": company, "name": "Job" }))?;
    for (end, role) in [(0, "employee"), (1, "employer")] {
        sample_run(shell, "uml.association.set-end", json!({ "association": job, "end": end, "role": role, "multiplicity": "*" }))?;
    }
    sample_run(shell, "uml.attribute.add", json!({ "class": job, "name": "salary", "type": "Integer" }))?;
    let d = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "type": archforge_uml::OBJECT_DIAGRAM_TYPE, "element": package, "name": "Jobs" }),
    )?;
    let place = |shell: &mut Shell, element: &str, x: i32, y: i32| {
        sample_run(shell, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": y, "width": 200 }))
    };
    let (from, to) = (place(shell, &person, 60, 200)?, place(shell, &company, 560, 200)?);
    sample_run(shell, "diagram.connect", json!({ "diagram": d, "element": job, "source": from, "target": to }))?;
    sample_run(shell, "diagram.place", json!({ "diagram": d, "element": job, "x": 310, "y": 40 }))?;
    for (name, class, x) in [("don", &person, 60), ("acme", &company, 560)] {
        let o = sample_run(shell, "uml.object.add", json!({ "package": package, "name": name, "classifiers": [class] }))?;
        place(shell, &o, x, 560)?;
    }
    sample_open(shell, &d, 1.0, egui::vec2(40.0, 20.0))
}

fn card_centre(h: &Harness, name: &str) -> Result<egui::Pos2, String> {
    let st = h.state().session.as_ref().ok_or("the screen needs a session")?.doc();
    let object = st
        .alive()
        .find(|o| archforge_uml::objects::is_object(st, *o) && archforge_core::name_of(st, *o) == name)
        .ok_or_else(|| format!("no object {name:?}"))?;
    let node = archforge_diagram::views_of(st, object).2.into_iter().next().ok_or("its card")?;
    let id = format!("workspace.canvas.node.{}", st.uuid(node).map_err(|e| e.to_string())?);
    let w = h.state().widgets().iter().find(|w| w.id == id).cloned().ok_or_else(|| format!("no control {id} was drawn"))?;
    Ok(egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0))
}

fn button(h: &mut Harness, at: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
}

pub(super) fn reach(h: &mut Harness, _screen: Screen) -> Result<(), String> {
    versions::click(h, "workspace.tools.object-link")?;
    let (from, to) = (card_centre(h, "don")?, card_centre(h, "acme")?);
    button(h, from, true);
    h.run();
    h.event(egui::Event::PointerMoved(to));
    h.run();
    button(h, to, false);
    h.run();
    let shell = h.state_mut();
    let made = shell.session.as_ref().ok_or("a session")?.view().selection.first().copied().ok_or("the link object drawn is selected")?;
    let id = shell.session.as_ref().ok_or("a session")?.doc().uuid(made).map_err(|e| e.to_string())?.to_string();
    sample_run(shell, "uml.slot.set", json!({ "object": id, "feature": "salary", "values": ["52000"] }))?;
    let st = shell.session.as_ref().ok_or("a session")?.doc();
    let node = archforge_diagram::views_of(st, made).2.into_iter().next().ok_or("the link object's card")?;
    let height = archforge_diagram::grid::bounds_of(st, node).height;
    let node = st.uuid(node).map_err(|e| e.to_string())?.to_string();
    sample_run(shell, "diagram.resize", json!({ "node": node, "width": 180, "height": height }))?;
    h.run();
    let empty = egui::pos2(from.x, from.y - 200.0);
    button(h, empty, true);
    button(h, empty, false);
    h.run();
    h.event(egui::Event::PointerGone);
    h.run();
    Ok(())
}
