//! What a screen reader finds in the ER window's states no offscreen screen shows (AR-899): every
//! control it reaches has the name the interface shows, and one that is off says so.

use super::*;
use archforge_ui_egui::testing::{said, unnamed};

/// Nothing a screen reader reaches is without a name, and the controls `named` are called so.
fn called(h: &Harness<'static, Shell>, named: &[(&str, &str)]) {
    let unnamed = unnamed(h);
    assert!(unnamed.is_empty(), "a screen reader finds these controls with no name: {unnamed:?}");
    for (id, name) in named {
        assert_eq!(said(h, id), Some((name.to_string(), false, String::new())), "{id}");
    }
}

/// The menus of a foreign key's actions are called by the words of their rows.
#[test]
fn a_foreign_key_s_actions_are_called_by_their_words() {
    let (mut h, _) = relationship_harness();
    for field in ["on-delete", "on-update"] {
        let id = format!("workspace.properties.{field}");
        let at = rect_of(&h, &id).center();
        click(&mut h, at);
        called(&h, &[]);
        let rows: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with(&format!("{id}."))).collect();
        let names: Vec<String> = rows.iter().filter_map(|i| said(&h, i)).map(|(name, ..)| name).collect();
        assert_eq!(names, ["No action", "Restrict", "Cascade", "Set null", "Set default"], "{field}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
}

/// The card for a parent without a primary key: its two offers are called by their words.
#[test]
fn the_offers_for_a_parent_without_a_key_are_called_by_their_words() {
    let (mut h, _customer, order) = two_tables_harness();
    let schema = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::SCHEMA)).unwrap()).unwrap().to_string()
    };
    let mut run = |cmd: &str, p: serde_json::Value| archforge_ui_egui::testing::run(h.state_mut(), cmd, p).unwrap()["id"].clone();
    let payment = run("er.entity.add", serde_json::json!({ "schema": schema, "name": "Payment" }));
    let settles = run("er.relationship.add", serde_json::json!({ "from": payment, "to": order, "name": "settles" }));
    run("view.select", serde_json::json!({ "ids": [settles] }));
    h.run();
    let at = rect_of(&h, "workspace.properties.foreign-key").center();
    click(&mut h, at);
    called(&h, &[("workspace.properties.add-id", "Add id column"), ("workspace.properties.choose-keys", "Choose key columns")]);
}

/// The card offering a mapping table: its field and its two answers are called by their words. In
/// light and dark.
#[test]
fn the_mapping_table_offer_is_called_by_its_words() {
    in_both_appearances(|theme| {
        let (mut h, _, _) = diagram_harness_in(theme);
        let rel = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).unwrap()).unwrap()
        };
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| er_connect::offer_mapping(cx, rel));
        h.run();
        let words = [
            ("workspace.mapping.add", "Add mapping table"),
            ("workspace.mapping.keep", "Keep the line"),
            ("workspace.mapping.name", "Mapping table"),
        ];
        called(&h, &words);
    });
}

/// A table's menu on the canvas: what it does not offer yet is off and says so, by its own words. In
/// light and dark.
#[test]
fn a_table_s_menu_says_what_is_not_offered_yet() {
    in_both_appearances(|theme| {
        let (mut h, _, _) = diagram_harness_in(theme);
        let node = ids(&h).into_iter().find(|i| i.starts_with("workspace.canvas.node.")).unwrap();
        let at = rect_of(&h, &node).center();
        right_click(&mut h, at);
        called(&h, &[]);
        let related = said(&h, "workspace.canvas.menu.related");
        assert_eq!(related, Some(("Show related tables".into(), true, "Not available yet".into())), "{theme:?}");
    });
}
