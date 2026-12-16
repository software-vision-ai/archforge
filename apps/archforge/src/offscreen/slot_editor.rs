//! An object's Slots in its Properties (AR-954), each screen the same object, rex : Dog on the
//! object diagram of the package Kennel, [`sample`], taken to what it shows by the steps a person
//! takes ([`reach`]).

use archforge_mof::{Obj, Store, Uuid, Value};
use archforge_uml::expression;
use archforge_uml::values::{Value as Said, make};
use serde_json::json;

use super::{Screen, sample_filed, sample_open, sample_run, sample_slot, versions};
use archforge_ui_egui::Shell;
use archforge_ui_egui::state::{Explorer, Panel};
use archforge_ui_egui::testing;
use archforge_uml_ui::snapshot::uml_slots::SLOT_ID;

/// The screens built here.
pub(super) const SCREENS: [Screen; 4] =
    [Screen::WorkspaceSlotEditor, Screen::WorkspaceSlotEditorTyping, Screen::WorkspaceSlotEditorReplace, Screen::WorkspaceSlotEditorNarrow];

/// The narrowest Properties may be.
pub(super) const NARROWEST: f32 = 240.0;

/// The package Kennel with the enumeration Status, the class Being with alive : Boolean, Dog that
/// specializes it, and rex : Dog on its object diagram at 100 %, Models folded and rex selected.
/// rex's name and status have a value, tags two, one with a comma in it; its nickname is null; its
/// risk holds an Expression and its chip is a slot left over for an attribute of Tagged, both as a
/// file may give them; its age, owner and alive are left out. The diagram shows the type of its name.
pub(super) fn sample(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let kennel = sample_run(shell, "uml.package.add", json!({ "name": "Kennel" }))?;
    let status = sample_run(shell, "uml.enumeration.add", json!({ "package": kennel, "name": "Status" }))?;
    for literal in ["Boarding", "AtHome"] {
        sample_run(shell, "uml.literal.add", json!({ "enumeration": status, "name": literal }))?;
    }
    let mut classes = Vec::new();
    for name in ["Being", "Dog", "Tagged"] {
        classes.push(sample_run(shell, "uml.class.add", json!({ "package": kennel, "name": name }))?);
    }
    let [being, dog, tagged] = classes.as_slice() else { return Err("the sample's classes".into()) };
    sample_run(shell, "uml.generalization.add", json!({ "specific": dog, "general": being }))?;
    let mut features = Vec::new();
    for (class, name, ty, multiplicity) in [
        (dog, "name", "String", "1"),
        (dog, "age", "Integer", "1"),
        (dog, "status", status.as_str(), "1"),
        (dog, "nickname", "String", "1"),
        (dog, "tags", "String", "0..*"),
        (dog, "risk", "Integer", "1"),
        (being, "alive", "Boolean", "1"),
        (tagged, "chip", "String", "1"),
    ] {
        features.push(sample_run(shell, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty, "multiplicity": multiplicity }))?);
    }
    // The narrow screen's own: names and values no line of it holds whole.
    let long = screen == Screen::WorkspaceSlotEditorNarrow;
    if long {
        for (name, ty) in [("emergencyContactAddress", "String"), ("lastVeterinaryExaminationOutcome", status.as_str())] {
            sample_run(shell, "uml.attribute.add", json!({ "class": dog, "name": name, "type": ty }))?;
        }
    }
    let diagram = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": kennel, "name": "Kennel", "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    let rex = sample_run(shell, "uml.object.add", json!({ "package": kennel, "name": "rex", "classifiers": [dog] }))?;
    sample_run(shell, "diagram.place", json!({ "diagram": diagram, "element": rex, "x": 60, "y": 60, "width": 300 }))?;
    let mut values = vec![
        ("name", json!(["Rex"])),
        ("status", json!(["Boarding"])),
        ("nickname", json!([null])),
        ("tags", json!(["good with children, cats", "loud"])),
    ];
    if long {
        values.push(("emergencyContactAddress", json!(["Crown Street South 14, the house behind the church"])));
    }
    // The last slot's row is the one selected in Models on the narrow screen.
    let mut last = String::new();
    for (feature, values) in values {
        let session = shell.session.as_mut().ok_or("the sample needs a session")?;
        let params = json!({ "object": rex, "feature": feature, "values": values });
        let out = session.execute("uml.slot.set", &params).map_err(|e| format!("uml.slot.set {feature}: {e:?}"))?;
        last = out.value.get("slot").and_then(|i| i.as_str()).unwrap_or_default().to_string();
    }
    sample_run(shell, "uml.slot.show-type", json!({ "diagram": diagram, "object": rex, "feature": "name", "show": true }))?;
    sample_filed(shell, |st| {
        let of = |st: &Store, id: &str| Uuid::parse(id).and_then(|id| st.by_uuid(id)).ok_or("the sample's ids".to_string());
        let (object, risk) = (of(st, &rex)?, of(st, features.get(5).ok_or("risk")?)?);
        let sum = st.create(archforge_uml::EXPRESSION).map_err(|e| e.to_string())?;
        st.set(sum, expression::SYMBOL, Value::str("bites / visits")).map_err(|e| e.to_string())?;
        sample_slot(st, object, risk, sum)?;
        let chip = of(st, features.get(7).ok_or("chip")?)?;
        let number = make(st, &Said::String("CH-7731".into()), None).map_err(|e| e.to_string())?;
        sample_slot(st, object, chip, number)
    })?;
    sample_open(shell, &diagram, 1.0, egui::Vec2::ZERO)?;
    testing::run(shell, "view.select", json!({ "ids": [if long { &last } else { &rex }] }))?;
    if long {
        shell.state.panel_width = NARROWEST;
    }
    if let Some(id) = Uuid::parse(&rex).filter(|_| long) {
        shell.explorer.expanded.insert(id);
    }
    shell.state.show_explorer(Explorer::Models);
    shell.state.show_panel(Panel::Properties);
    Ok(())
}

/// The automation id of `part` of the line of the attribute named `name`, in the Slots `h` shows.
pub(super) fn control(h: &egui_kittest::Harness<'static, Shell>, name: &str, part: &str) -> Result<String, String> {
    let store = h.state().session.as_ref().ok_or("the screen needs a session")?.doc();
    let named = |f: &Obj| store.class_of(*f).ok() == Some(archforge_uml::PROPERTY) && archforge_core::name_of(store, *f) == name;
    let feature = store.alive().find(named).and_then(|f| store.uuid(f).ok()).ok_or_else(|| format!("no attribute {name}"))?;
    Ok(format!("{SLOT_ID}.{feature}.{part}"))
}

/// Takes the drawn sample to what `screen` shows: `old` typed for age and refused, then a third tag
/// being typed; or `Replace…` pressed on risk, its field open.
pub(super) fn reach(h: &mut egui_kittest::Harness<'static, Shell>, screen: Screen) -> Result<(), String> {
    let types = |h: &mut egui_kittest::Harness<'static, Shell>, text: &str| {
        h.event(egui::Event::Text(text.into()));
        h.run();
    };
    match screen {
        Screen::WorkspaceSlotEditorTyping => {
            versions::click(h, &control(h, "age", "value.0")?)?;
            types(h, "old");
            h.key_press(egui::Key::Enter);
            h.run();
            versions::click(h, &control(h, "tags", "add")?)?;
            types(h, "\"Big\" Rex");
        }
        Screen::WorkspaceSlotEditorReplace => {
            versions::click(h, &control(h, "risk", "replace")?)?;
            types(h, "12");
        }
        _ => {}
    }
    h.event(egui::Event::PointerGone);
    h.run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use archforge_ui_egui::theme::ThemeKind;

    /// Every word of the panel stays within its margins in each language the bundled faces can
    /// write, at the width Properties opens with and at its narrowest, where a field or a select cuts
    /// a value too long for it, and so does every word of an open list of objects (AR-963). Japanese
    /// and Chinese, whose faces the system gives, say the same in fewer columns.
    #[test]
    fn the_editors_words_fit_the_panel_in_every_language() {
        // Each screen with the fewest words it has to show, so the check cannot pass on an empty panel.
        for (screen, least) in [
            (Screen::WorkspaceSlotEditorTyping, 40),
            (Screen::WorkspaceSlotEditorNarrow, 40),
            (Screen::WorkspaceObjectPickerNone, 20),
            (Screen::WorkspaceObjectPickerNarrow, 20),
        ] {
            let mut h = super::super::drawn(1440.0, 900.0, 1.0, ThemeKind::Light, screen).unwrap();
            for language in ["en", "de", "es", "fr", "pt-PT"] {
                h.state_mut().state.language = language.into();
                h.run();
                let margin = h.ctx.content_rect().right() - 16.0;
                let panel = h.ctx.content_rect().right() - h.state().state.panel_width;
                let mut words = 0;
                for c in &h.output().shapes {
                    let egui::Shape::Text(text) = &c.shape else { continue };
                    let drawn = text.galley.rect.translate(text.pos.to_vec2());
                    if drawn.left() > panel && text.pos.y < h.ctx.content_rect().bottom() - 40.0 {
                        words += 1;
                        assert!(
                            drawn.right().min(c.clip_rect.right()) < margin + 0.5,
                            "{screen:?} in {language}: {:?} {drawn:?}",
                            text.galley.text()
                        );
                    }
                }
                assert!(words > least, "{screen:?} in {language}: {words}");
            }
        }
    }
}
