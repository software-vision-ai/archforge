//! The list that gives an object's attribute another object (AR-963), each screen the same object,
//! rex : Dog on the object diagram of the package Family, [`sample`], with a list opened by the
//! steps a person takes ([`reach`]).

use archforge_mof::Uuid;
use serde_json::json;

use super::{Screen, sample_open, sample_run, slot_editor, versions};
use archforge_ui_egui::Shell;
use archforge_ui_egui::state::{Explorer, Panel};
use archforge_ui_egui::testing;

/// The screens built here.
pub(super) const SCREENS: [Screen; 6] = [
    Screen::WorkspaceObjectPicker,
    Screen::WorkspaceObjectPickerFiltered,
    Screen::WorkspaceObjectPickerSeveral,
    Screen::WorkspaceObjectPickerNone,
    Screen::WorkspaceObjectPickerAlike,
    Screen::WorkspaceObjectPickerNarrow,
];

/// The package Family with the classes Person, Employee that specializes it, Vet, which has no
/// object, and Dog with owner : Person, walkers : Person `[0..*]` and vet : Vet; jim and tom of
/// Person and one of Person without a name, ann and sue of Employee; and rex : Dog, owned by jim and
/// walked by ann and the one without a name, on Family's object diagram at 100 % and selected. The
/// screens of objects that read alike have a jim of the package Neighbours in Family and a second
/// without a name too.
pub(super) fn sample(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let family = sample_run(shell, "uml.package.add", json!({ "name": "Family" }))?;
    let mut classes = Vec::new();
    for name in ["Person", "Employee", "Vet", "Dog"] {
        classes.push(sample_run(shell, "uml.class.add", json!({ "package": family, "name": name }))?);
    }
    let [person, employee, vet, dog] = classes.as_slice() else { return Err("the sample's classes".into()) };
    sample_run(shell, "uml.generalization.add", json!({ "specific": employee, "general": person }))?;
    for (name, ty, multiplicity) in [("owner", person, "1"), ("walkers", person, "0..*"), ("vet", vet, "0..1")] {
        sample_run(shell, "uml.attribute.add", json!({ "class": dog, "name": name, "type": ty, "multiplicity": multiplicity }))?;
    }
    let mut made =
        |package: &str, name: &str, of: &str| sample_run(shell, "uml.object.add", json!({ "package": package, "name": name, "classifiers": [of] }));
    let rex = made(&family, "rex", dog)?;
    let (jim, ann) = (made(&family, "jim", person)?, made(&family, "ann", employee)?);
    made(&family, "sue", employee)?;
    let unnamed = made(&family, "", person)?;
    made(&family, "tom", person)?;
    let narrow = screen == Screen::WorkspaceObjectPickerNarrow;
    if narrow || screen == Screen::WorkspaceObjectPickerAlike {
        made(&family, "", person)?;
        let neighbours = sample_run(shell, "uml.package.add", json!({ "parent": family, "name": "Neighbours" }))?;
        sample_run(shell, "uml.object.add", json!({ "package": neighbours, "name": "jim", "classifiers": [person] }))?;
    }
    let diagram = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": family, "name": "Family", "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    sample_run(shell, "diagram.place", json!({ "diagram": diagram, "element": rex, "x": 60, "y": 60, "width": 300 }))?;
    for (feature, values) in [("owner", json!([jim])), ("walkers", json!([ann, unnamed]))] {
        let session = shell.session.as_mut().ok_or("the sample needs a session")?;
        let params = json!({ "object": rex, "feature": feature, "values": values });
        session.execute("uml.slot.set", &params).map_err(|e| format!("uml.slot.set {feature}: {e:?}"))?;
    }
    sample_open(shell, &diagram, 1.0, egui::Vec2::ZERO)?;
    testing::run(shell, "view.select", json!({ "ids": [rex] }))?;
    if narrow {
        shell.state.panel_width = slot_editor::NARROWEST;
    }
    shell.explorer.expanded.extend(Uuid::parse(&family));
    shell.state.show_explorer(Explorer::Models);
    shell.state.show_panel(Panel::Properties);
    Ok(())
}

/// Takes the drawn sample to what `screen` shows: the list of owner open, `emp` typed in it on the
/// filtered screen; that of one more walker; or that of vet, which says there is no object to pick.
pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    let (name, part) = match screen {
        Screen::WorkspaceObjectPickerSeveral => ("walkers", "add"),
        Screen::WorkspaceObjectPickerNone => ("vet", "value.0"),
        _ => ("owner", "value.0"),
    };
    versions::click(h, &slot_editor::control(h, name, part)?)?;
    if screen == Screen::WorkspaceObjectPickerFiltered {
        h.event(egui::Event::Text("emp".into()));
        h.run();
    }
    h.event(egui::Event::PointerGone);
    h.run();
    Ok(())
}
