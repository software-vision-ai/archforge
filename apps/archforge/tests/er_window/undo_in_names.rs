use super::edits_in_properties::{EDITORS, Window, press};
use super::escape::opened_by;
use super::*;
use egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT as _;

const MAPPING: &str = "workspace.mapping.name";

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
    let mut astray = Vec::new();
    for (_, of, clicks, field) in EDITORS {
        let mut h = opened_by(of == 0, clicks);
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

#[test]
fn undo_in_a_row_of_a_type_knows_nothing_of_the_row_that_was_there() {
    let mut astray = Vec::new();
    for (kind, rows, texts) in [(1, "enum.literal", ["Red", "Green"]), (0, "domain.check", ["VALUE > 0", "VALUE < 9"])] {
        for after in ["one removed above", "one added", "the type opened again", "the next type opened"] {
            let row = |i: usize| format!("workspace.properties.{rows}.{i}");
            let (add, new) = (format!("workspace.properties.{rows}.add"), format!("workspace.properties.types.add.{kind}"));
            let clicks = ["workspace.properties.types.add", &new];
            let mut h = opened_by(true, &clicks);
            typed(&mut h, "Colour");
            for (i, text) in texts.into_iter().enumerate() {
                press(&mut h, &add);
                press(&mut h, &row(i));
                typed(&mut h, text);
            }
            let (field, opened) = match after {
                "one removed above" => {
                    press(&mut h, &format!("{}.remove", row(0)));
                    (row(0), texts[1])
                }
                "one added" => {
                    press(&mut h, &format!("{}.remove", row(1)));
                    press(&mut h, &add);
                    (row(1), "")
                }
                "the next type opened" => {
                    for id in ["workspace.properties.type.cancel"].iter().chain(&clicks).chain(&[add.as_str()]) {
                        press(&mut h, id);
                    }
                    (row(0), "")
                }
                _ => {
                    press(&mut h, "workspace.properties.type.apply");
                    let edit = ids(&h).into_iter().find(|id| id.starts_with("workspace.properties.type.row.") && id.ends_with(".edit")).unwrap();
                    press(&mut h, &edit);
                    (row(1), texts[1])
                }
            };
            press(&mut h, &field);
            astray.extend(goes_astray(&mut h, &field, opened).map(|why| format!("{after}: {why}")));
        }
    }
    assert!(astray.is_empty(), "{astray:#?}");
}
