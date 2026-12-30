use super::escape::opened_by;
use super::*;
use egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT as _;

type Window = Harness<'static, Shell>;

const MAPPING: &str = "workspace.mapping.name";

fn press(h: &mut Window, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

const STEPS_TO_AN_UNDO_POINT: usize = 70;

fn a_while(h: &mut Window) {
    for _ in 0..STEPS_TO_AN_UNDO_POINT {
        h.step();
    }
}

fn typed(h: &mut Window, text: &str) {
    a_while(h);
    h.event(egui::Event::Text(text.into()));
    a_while(h);
}

fn shown(h: &Window, field: &str) -> String {
    let id = archforge_ui_egui::widgets::egui_id(field).accesskit_id();
    let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id).unwrap_or_else(|| panic!("no field {field}"));
    node.accesskit_node().value().unwrap_or_default()
}

fn goes_astray(h: &mut Window, field: &str, opened: &str) -> Option<String> {
    assert_eq!(shown(h, field), opened, "{field}");
    assert!(h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(field))), "{field} has the keyboard");
    for more in ["", "x"] {
        if !more.is_empty() {
            typed(h, more);
            assert_ne!(shown(h, field), opened, "{field}");
        }
        key(h, Key::Z, Modifiers::COMMAND);
        let now = shown(h, field);
        if now != opened {
            return Some(format!("{field}: {now:?} after typing {more:?} and Ctrl+Z in {opened:?}"));
        }
    }
    None
}

#[test]
fn undo_in_the_next_new_editor_knows_nothing_of_the_one_before() {
    let editors: [(&str, bool, &[&str]); 6] = [
        ("workspace.properties.column.name", false, &["workspace.properties.columns.add"]),
        ("workspace.properties.key.name", false, &["workspace.properties.keys.add"]),
        ("workspace.properties.index.name", false, &["workspace.properties.indexes.add"]),
        ("workspace.properties.check.name", false, &["workspace.properties.checks.add"]),
        ("workspace.properties.type.name", true, &["workspace.properties.types.add", "workspace.properties.types.add.0"]),
        ("workspace.properties.object.name", true, &["workspace.properties.sequences.add"]),
    ];
    let mut astray = Vec::new();
    for (field, schema, clicks) in editors {
        let mut h = opened_by(schema, clicks);
        let opened = shown(&h, field);
        typed(&mut h, "before");
        assert_eq!(shown(&h, field), format!("{opened}before"));
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert!(!ids(&h).iter().any(|id| id == field), "{field}: given up");
        for id in clicks {
            press(&mut h, id);
        }
        astray.extend(goes_astray(&mut h, field, &opened));
    }
    assert!(astray.is_empty(), "{astray:#?}");
}

#[test]
fn undo_in_a_mapping_tables_name_knows_nothing_of_the_line_before() {
    let mut astray = Vec::new();
    for closed in [true, false] {
        let (mut h, customer, order) = two_tables_harness();
        let offers = ["Orders", "Baskets"].map(|name| {
            let ends = serde_json::json!({ "from": customer, "to": order, "from_end": "zero-or-more", "to_end": "zero-or-more" });
            let line = h.state_mut().session.as_mut().unwrap().execute("er.relationship.add", &ends).unwrap();
            let relationship = archforge_mof::Uuid::parse(line.value["id"].as_str().unwrap()).unwrap();
            er_connect::MappingOffer { relationship, name: name.into(), refused: None }
        });
        let [first, second] = offers;
        er_of_mut(h.state_mut()).mapping = Some(first);
        h.run();
        press(&mut h, MAPPING);
        typed(&mut h, "s");
        if closed {
            press(&mut h, "workspace.mapping.keep");
            assert!(er_of(h.state()).mapping.is_none());
        }
        er_of_mut(h.state_mut()).mapping = Some(second);
        h.run();
        press(&mut h, MAPPING);
        astray.extend(goes_astray(&mut h, MAPPING, "Baskets"));
    }
    assert!(astray.is_empty(), "{astray:#?}");
}
