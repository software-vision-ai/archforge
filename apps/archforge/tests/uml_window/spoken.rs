//! What a screen reader finds in the UML window's states no offscreen screen shows (AR-899): every
//! control it reaches has the name the interface shows, and one that is off says so.

use super::*;
use archforge_ui_egui::testing::{said, unnamed};

/// Nothing a screen reader reaches is without a name, and each control whose id starts with `stem`,
/// of which there is one at least, is called by words the window shows.
fn called_as_shown(h: &Harness<'static, Shell>, stem: &str) {
    let unnamed = unnamed(h);
    assert!(unnamed.is_empty(), "{stem}: a screen reader finds these controls with no name: {unnamed:?}");
    let shown = painted(h);
    let rows: Vec<String> = ids(h).into_iter().filter(|id| id.starts_with(stem)).collect();
    assert!(!rows.is_empty(), "{stem}: none is drawn");
    for id in rows {
        let (name, ..) = said(h, &id).unwrap_or_else(|| panic!("{id}: a screen reader does not find it"));
        assert!(shown.contains(&name), "{id}: called {name:?}, which the window does not show");
    }
}

/// A class's menu on the canvas and the question before it is deleted from the model, whose third
/// button keeps it there, are called by their words. In light and dark.
#[test]
fn a_class_s_menu_and_its_delete_question_are_called_by_their_words() {
    in_both_appearances(|theme| {
        let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let at = rect_of(&h, &format!("workspace.canvas.node.{}", nodes["Customer"])).center();
        right_click(&mut h, at);
        assert!(h.state().canvas.menu.is_some(), "{theme:?}: the menu opened");
        called_as_shown(&h, "workspace.canvas.menu.");
        let at = rect_of(&h, "workspace.canvas.menu.delete").center();
        click(&mut h, at);
        assert!(h.state().explorer.delete.is_some(), "{theme:?}: the dialog asks");
        called_as_shown(&h, "workspace.explorer.delete.");
        let unplace = said(&h, "workspace.explorer.delete.unplace").map(|(name, ..)| name);
        assert_eq!(unplace.as_deref(), Some("Remove from this diagram only"), "{theme:?}");
    });
}

/// The packages New diagram offers are called by the words of their rows. In light and dark.
#[test]
fn new_diagram_s_packages_are_called_by_their_words() {
    in_both_appearances(|theme| {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        for id in
            ["workspace.tabs.add", "workspace.new-diagram.type.uml.structure", "workspace.new-diagram.continue", "workspace.new-diagram.continue"]
        {
            let at = rect_of(&h, id).center();
            click(&mut h, at);
        }
        let at = rect_of(&h, "workspace.new-diagram.schema").center();
        click(&mut h, at);
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
        let (rows, shown) = (owner_rows(&h), painted(&h));
        assert!(rows.len() >= 2, "{theme:?}: a package and a new one, {rows:?}");
        assert!(rows.iter().all(|(_, said)| shown.contains(said)), "{theme:?}: {rows:?} in {shown:?}");
    });
}

/// A parameter's multiplicity is called Multiplicity, not by the 1 its empty field shows.
#[test]
fn a_parameter_s_multiplicity_is_called_so() {
    let (mut h, _) = class_properties("Payment");
    for id in ["workspace.properties.operations.add", "workspace.properties.member.parameter.add"] {
        let at = rect_of(&h, id).center();
        click(&mut h, at);
    }
    let name = |id: &str| said(&h, &format!("workspace.properties.member.parameter.0.{id}")).map(|(name, ..)| name);
    assert_eq!((name("name").as_deref(), name("multiplicity").as_deref()), (Some("Name"), Some("Multiplicity")));
    assert_eq!(unnamed(&h), Vec::<String>::new());
}

/// A relationship's ends in Properties, which are only read there, are said by their role and element
/// and as off; the package its panel names above them too. In light and dark.
#[test]
fn a_relationship_s_ends_are_said_with_their_elements_and_as_off() {
    in_both_appearances(|theme| {
        let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
        let line = {
            let st = h.state().session.as_ref().unwrap().doc();
            let line = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::GENERALIZATION)).unwrap();
            st.uuid(line).unwrap().to_string()
        };
        archforge_ui_egui::testing::run(h.state_mut(), "view.select", serde_json::json!({ "ids": [line] })).unwrap();
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let shown = painted(&h);
        for (end, role) in [("from", "Specific"), ("to", "General")] {
            let (name, off, why) = said(&h, &format!("workspace.properties.relationship.{end}")).unwrap();
            let element = name.strip_prefix(&format!("{role}: ")).unwrap_or_else(|| panic!("{theme:?}: {name:?} starts with its role"));
            assert!(shown.iter().any(|t| t == element), "{theme:?}: {element:?} is shown");
            assert_eq!((off, why.as_str()), (true, "Not available yet"), "{theme:?}: {end}");
        }
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{theme:?}");
    });
}
