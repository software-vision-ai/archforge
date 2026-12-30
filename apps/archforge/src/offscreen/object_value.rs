use serde_json::json;

use super::{Screen, sample_open, sample_run, versions};
use archforge_ui_egui::Shell;
use archforge_ui_egui::state::{Explorer, Panel};
use archforge_uml_ui::snapshot::uml_objects::VALUE_ID;

pub(super) const SCREENS: [Screen; 3] = [Screen::WorkspaceObjectValue, Screen::WorkspaceObjectValues, Screen::WorkspaceObjectValueRefused];

type Object = (&'static str, &'static str, &'static str, [i32; 3]);

const FIGURE: Object = ("streetName", "String", "S. Crown Street", [60, 60, 0]);

fn parts(screen: Screen) -> (&'static [Object], f32) {
    match screen {
        Screen::WorkspaceObjectValue => (&[FIGURE], 2.0),
        _ => (
            &[
                FIGURE,
                ("deliveryStreetName", "String", "S. Crown Street", [60, 160, 300]),
                ("streetNumber", "Integer", "381", [60, 260, 0]),
                ("delivered", "Boolean", "true", [60, 360, 0]),
                ("", "Colour", "red", [520, 60, 0]),
                ("total", "", "price * quantity", [520, 160, 0]),
            ],
            1.0,
        ),
    }
}

pub(super) fn sample(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let places = sample_run(shell, "uml.package.add", json!({ "name": "Places" }))?;
    let colour = sample_run(shell, "uml.enumeration.add", json!({ "package": places, "name": "Colour" }))?;
    for literal in ["red", "green"] {
        sample_run(shell, "uml.literal.add", json!({ "enumeration": colour, "name": literal }))?;
    }
    let address = sample_run(shell, "uml.class.add", json!({ "package": places, "name": "Address" }))?;
    for (name, ty) in [("streetName", "String"), ("streetNumber", "Integer"), ("delivered", "Boolean")] {
        sample_run(shell, "uml.attribute.add", json!({ "class": address, "name": name, "type": ty }))?;
    }
    let session = shell.session.as_mut().ok_or("the sample needs a session")?;
    let types = session.execute("uml.type.list", &json!({})).map_err(|e| format!("uml.type.list: {e:?}"))?.value;
    let type_id = |name: &str| -> Result<String, String> {
        if name == "Colour" {
            return Ok(colour.clone());
        }
        let listed = types.get("types").and_then(|t| t.as_array()).ok_or("uml.type.list gave no types")?;
        let found = listed.iter().find(|t| t.get("name").and_then(|n| n.as_str()) == Some(name));
        found.and_then(|t| t.get("id")).and_then(|i| i.as_str()).map(str::to_string).ok_or_else(|| format!("no type {name}"))
    };
    let diagram = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": places, "name": "Values", "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    let (objects, zoom) = parts(screen);
    let mut selected = String::new();
    for (name, classifier, value, [x, y, width]) in objects {
        let classifiers = if classifier.is_empty() { Vec::new() } else { vec![type_id(classifier)?] };
        let object = sample_run(shell, "uml.object.add", json!({ "package": places, "name": name, "classifiers": classifiers }))?;
        sample_run(shell, "uml.object.set", json!({ "object": object, "specification": value }))?;
        let mut at = json!({ "diagram": diagram, "element": object, "x": x, "y": y });
        if *width > 0 {
            at["width"] = json!(width);
        }
        sample_run(shell, "diagram.place", at)?;
        if *name == "streetNumber" {
            selected = object;
        }
    }
    if screen == Screen::WorkspaceObjectValueRefused {
        sample_open(shell, &diagram, zoom, egui::Vec2::ZERO)?;
        archforge_ui_egui::testing::run(shell, "view.select", json!({ "ids": [selected] }))?;
        shell.state.show_explorer(Explorer::Models);
        shell.state.show_panel(Panel::Properties);
        return Ok(());
    }
    sample_open(shell, &diagram, zoom, egui::Vec2::ZERO)
}

pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    if screen != Screen::WorkspaceObjectValueRefused {
        return Ok(());
    }
    versions::click(h, VALUE_ID)?;
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.run();
    h.event(egui::Event::Text("three hundred".into()));
    h.run();
    h.key_press(egui::Key::Enter);
    h.run();
    h.event(egui::Event::PointerGone);
    h.run();
    Ok(())
}
