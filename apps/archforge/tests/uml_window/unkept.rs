use serde_json::json;

use super::*;
use archforge_ui_egui::CloseError;
use archforge_ui_egui::close_ask::Ask;
use archforge_uml_ui::snapshot::uml_slots::SLOT_ID;

type Window = Harness<'static, Shell>;

fn made(h: &mut Window, cmd: &str, params: serde_json::Value) -> String {
    let out = h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd}: {e:?}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

fn shown_saved(h: &mut Window, element: &str) {
    made(h, "view.select", json!({ "ids": [element] }));
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
    h.run_steps(4);
    let first = h.state().active.unwrap();
    assert!(!h.state().tab_unsaved(first) && h.state().ask.is_none(), "nothing unsaved yet");
}

fn rex() -> (Window, std::sync::Arc<SavingHost>, String) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let zoo = made(&mut h, "uml.package.add", json!({ "name": "Zoo" }));
    let dog = made(&mut h, "uml.class.add", json!({ "package": zoo, "name": "Dog" }));
    let age = made(&mut h, "uml.attribute.add", json!({ "class": dog, "name": "age", "type": "Integer" }));
    let rex = made(&mut h, "uml.object.add", json!({ "package": zoo, "name": "rex", "classifiers": [dog] }));
    made(&mut h, "uml.slot.set", json!({ "object": rex, "feature": age, "values": ["3"] }));
    shown_saved(&mut h, &rex);
    (h, host, format!("{SLOT_ID}.{age}.value.0"))
}

fn retype(h: &mut Window, id: &str, text: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.event(egui::Event::Text(text.into()));
    h.run_steps(2);
}

fn press(h: &mut Window, pressed: egui::Key) {
    h.key_press(pressed);
    h.run_steps(3);
}

fn inspected(h: &mut Window) -> bool {
    archforge_ui_egui::control::answer(h.state_mut(), "document.inspect", &json!({})).unwrap()["unsaved"] == true
}

fn says(h: &mut Window, unsaved: bool, when: &str) {
    assert!(!h.state().session.as_ref().unwrap().is_dirty(), "{when}: the model has no change");
    let first = h.state().active.unwrap();
    let bar = painted(h).iter().any(|t| t.starts_with("Unsaved changes"));
    assert_eq!((h.state().tab_unsaved(first), bar, inspected(h)), (unsaved, unsaved, unsaved), "{when}");
}

fn close_asks(h: &mut Window, host: &SavingHost, when: &str) {
    h.state_mut().close_project();
    h.run_steps(2);
    assert!(matches!(h.state().ask, Some(Ask::Unsaved { .. })), "{when}: {:?}", h.state().ask);
    assert!(h.state().tabs.len() == 1 && host.closed.lock().unwrap().is_empty(), "{when}: it stays open");
}

#[test]
fn closing_asks_about_an_objects_refused_value() {
    let (mut h, host, age) = rex();
    retype(&mut h, &age, "old");
    press(&mut h, egui::Key::Enter);
    assert!(ids(&h).contains(&format!("{age}.refusal")), "refused");
    says(&mut h, true, "refused");
    close_asks(&mut h, &host, "refused");
}

#[test]
fn quitting_asks_about_a_refused_value_in_a_parked_tab() {
    let (mut h, _host, age) = rex();
    retype(&mut h, &age, "old");
    press(&mut h, egui::Key::Enter);
    let first = h.state().active.unwrap();
    h.state_mut().open_project(archforge_ui_egui::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(3);
    assert!(h.state().active != Some(first), "parked");
    assert!(h.state().tab_unsaved(first), "the parked tab holds the refused text");
    h.state_mut().request_quit();
    h.run_steps(3);
    assert!(!h.state().quit_confirmed(), "the window stays");
    assert!(matches!(&h.state().ask, Some(Ask::Unsaved { path }) if path.ends_with("Commerce platform.archforge")), "{:?}", h.state().ask);
    h.state_mut().ask = None;
    h.run_steps(2);
    assert!(ids(&h).contains(&format!("{age}.refusal")), "its field shows again with the reason");
}

#[test]
fn only_what_the_object_does_not_have_counts() {
    let (mut h, host, age) = rex();
    retype(&mut h, &age, "4");
    says(&mut h, true, "being typed");
    retype(&mut h, &age, "3");
    says(&mut h, false, "typed back while the field has the keyboard");
    retype(&mut h, &age, "old");
    press(&mut h, egui::Key::Enter);
    says(&mut h, true, "refused");
    let at = rect_of(&h, &age).center();
    click(&mut h, at);
    press(&mut h, egui::Key::Escape);
    says(&mut h, false, "given up");
    retype(&mut h, &age, "old");
    press(&mut h, egui::Key::Enter);
    retype(&mut h, &age, "3");
    press(&mut h, egui::Key::Enter);
    says(&mut h, false, "corrected to the value it had");

    retype(&mut h, &age, "5");
    let edit = uml_of(h.state()).slots[0].clone();
    made(&mut h, "uml.slot.set", json!({ "object": edit.object.to_string(), "feature": edit.feature.to_string(), "values": ["5"] }));
    h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
    assert!(uml_of(h.state()).slots.len() == 1 && !h.state().tab_unsaved(0), "the object has it already");

    h.state_mut().close_project();
    h.run_steps(2);
    assert!(h.state().ask.is_none() && host.closed.lock().unwrap().len() == 1, "nothing to ask about");
}

#[test]
fn save_from_the_question_keeps_a_refused_value() {
    let (mut h, host, age) = rex();
    retype(&mut h, &age, "old");
    press(&mut h, egui::Key::Enter);
    close_asks(&mut h, &host, "refused");
    h.state_mut().ask = None;
    let feature = uml_of(h.state()).slots[0].feature.to_string();
    made(&mut h, "element.describe", json!({ "element": feature, "text": "In years." }));
    h.state_mut().close_project();
    h.run_steps(2);
    let at = rect_of(&h, "close-ask.save").center();
    click(&mut h, at);
    h.run_steps(2);
    let answer = host.saves.lock().unwrap().pop().expect("the model is saved");
    answer.0.send(Ok(archforge_ui_egui::Saved::Version { hash: Some("c2".into()) })).unwrap();
    h.run_steps(4);
    assert!(h.state().ask.is_none() && h.state().tabs.len() == 1 && host.closed.lock().unwrap().is_empty(), "{:?}", h.state().ask);
    assert_eq!(h.state().close_error(), Some(&CloseError::ValueUnkept));
    assert!(ids(&h).contains(&format!("{age}.refusal")), "its field still holds it");
    assert!(
        painted(&h).iter().any(|t| t.starts_with("The project could not be closed: A value typed in Properties is not kept yet.")),
        "{:?}",
        painted(&h)
    );
    assert!(h.state().tab_unsaved(0) && inspected(&mut h), "still unsaved");
    close_asks(&mut h, &host, "closed again");
    h.state_mut().ask = None;
    h.run_steps(2);
    let at = rect_of(&h, &age).center();
    click(&mut h, at);
    press(&mut h, egui::Key::Escape);
    assert_eq!(h.state().close_error(), None, "nothing keeps it open any more");
    says(&mut h, false, "given up");
}

#[test]
fn save_while_quitting_stops_the_quit_on_a_refused_value() {
    let (mut h, host, age) = rex();
    retype(&mut h, &age, "old");
    press(&mut h, egui::Key::Enter);
    let first = h.state().active.unwrap();
    h.state_mut().open_project(archforge_ui_egui::Opened { name: "Library".into(), path: "/tmp/Library.archforge".into(), ..Default::default() });
    h.run_steps(3);
    h.state_mut().request_quit();
    h.run_steps(3);
    let at = rect_of(&h, "close-ask.save").center();
    click(&mut h, at);
    h.run_steps(2);
    let answer = host.saves.lock().unwrap().pop().expect("the host is asked");
    answer.0.send(Ok(archforge_ui_egui::Saved::Version { hash: None })).unwrap();
    h.run_steps(4);
    assert!(!h.state().quitting() && !h.state().quit_confirmed() && h.state().ask.is_none(), "{:?}", h.state().ask);
    assert!(h.state().active == Some(first) && h.state().close_error().is_some(), "it shows, saying why");
}

#[test]
fn a_stereotypes_value_and_an_ends_multiplicity_count_too() {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    let shop = made(&mut h, "uml.package.add", json!({ "name": "Shop" }));
    let order = made(&mut h, "uml.class.add", json!({ "package": shop, "name": "Order" }));
    let item = made(&mut h, "uml.class.add", json!({ "package": shop, "name": "Item" }));
    let holds = made(&mut h, "uml.association.add", json!({ "from": order, "to": item }));
    let profile = made(&mut h, "uml.profile.add", json!({ "name": "Storage" }));
    let entity = made(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    let size = made(&mut h, "uml.attribute.add", json!({ "class": entity, "name": "size", "type": "Integer" }));
    made(&mut h, "uml.profile.apply", json!({ "package": shop, "profile": profile }));
    made(&mut h, "uml.stereotype.apply", json!({ "element": order, "stereotype": entity }));

    let value = format!(".value.{size}");
    for (element, what) in [(order, value.as_str()), (holds, "workspace.properties.end.1.multiplicity")] {
        shown_saved(&mut h, &element);
        let field = ids(&h).into_iter().find(|id| id.ends_with(what)).unwrap_or_else(|| panic!("no field {what}: {:?}", ids(&h)));
        retype(&mut h, &field, "many");
        says(&mut h, true, what);
        press(&mut h, egui::Key::Enter);
        says(&mut h, true, what);
        close_asks(&mut h, &host, what);
        h.state_mut().ask = None;
        for typed in ["many", "7"] {
            retype(&mut h, &field, typed);
            press(&mut h, egui::Key::Escape);
            says(&mut h, false, what);
        }
        retype(&mut h, &field, "many");
        press(&mut h, egui::Key::Enter);
        retype(&mut h, &field, "");
        h.event(egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
        press(&mut h, egui::Key::Enter);
        says(&mut h, false, what);
    }
}

fn kept_open(h: &mut Window, host: &SavingHost, age: &str) {
    retype(h, age, "old");
    press(h, egui::Key::Enter);
    close_asks(h, host, "refused");
    let at = rect_of(h, "close-ask.save").center();
    click(h, at);
    h.run_steps(2);
    let answer = host.saves.lock().unwrap().pop().expect("the host is asked");
    answer.0.send(Ok(archforge_ui_egui::Saved::Version { hash: None })).unwrap();
    h.run_steps(4);
    assert_eq!(h.state().close_error(), Some(&CloseError::ValueUnkept));
}

#[test]
fn a_value_typed_while_the_project_saves_keeps_it_open() {
    let (mut h, host, age) = rex();
    let feature = age.split('.').rev().nth(2).unwrap().to_string();
    made(&mut h, "element.describe", json!({ "element": feature, "text": "In years." }));
    close_asks(&mut h, &host, "described");
    let at = rect_of(&h, "close-ask.save").center();
    click(&mut h, at);
    h.run_steps(2);
    retype(&mut h, &age, "4");
    let answer = host.saves.lock().unwrap().pop().expect("the model is saved");
    answer.0.send(Ok(archforge_ui_egui::Saved::Version { hash: Some("c2".into()) })).unwrap();
    h.run_steps(4);
    assert_eq!((h.state().tabs.len(), h.state().close_error()), (1, Some(&CloseError::ValueUnkept)));
    assert!(!ids(&h).contains(&format!("{age}.refusal")), "nothing refused it");
    assert!(painted(&h).iter().any(|t| t.contains("is not kept yet")) && !painted(&h).iter().any(|t| t.contains("says why")), "{:?}", painted(&h));
    press(&mut h, egui::Key::Enter);
    assert!(h.state().close_error().is_none() && h.state().session.as_ref().unwrap().is_dirty(), "entered");
}

#[test]
fn the_reason_outlives_a_change_of_language() {
    let (mut h, host, age) = rex();
    kept_open(&mut h, &host, &age);
    archforge_ui_egui::i18n::set_language("de");
    h.state_mut().state.language = "de".into();
    h.run_steps(3);
    let why = archforge_ui_egui::i18n::tr("A value typed in Properties is not kept yet. Enter or correct it, or press Escape in its field.");
    assert!(!why.starts_with("A value") && painted(&h).iter().any(|t| t.contains(&why[..20])), "{why}: {:?}", painted(&h));
    close_asks(&mut h, &host, "closed again");
    h.state_mut().ask = None;
    h.run_steps(2);
    let at = rect_of(&h, &age).center();
    click(&mut h, at);
    press(&mut h, egui::Key::Escape);
    let left = h.state().close_error().cloned();
    archforge_ui_egui::i18n::set_language("en");
    assert_eq!(left, None, "given up");
}

#[test]
fn the_reason_waits_while_a_version_shows() {
    let (mut h, host, age) = rex();
    kept_open(&mut h, &host, &age);
    assert!(h.state_mut().view_version("c1").is_err(), "an editor is open");
    let rows = rows_now(&h);
    let refused = std::mem::take(&mut uml_of_mut(h.state_mut()).slots);
    h.state_mut().view_version("c1").unwrap();
    uml_of_mut(h.state_mut()).slots = refused;
    h.run_steps(3);
    answer_read(&mut h, &host, Ok(rows));
    assert_eq!(h.state().viewing(), Some("c1"));
    assert!(h.state().tab_unsaved(0), "the work set aside holds the value");
    assert_eq!(h.state().close_error(), Some(&CloseError::ValueUnkept), "so its reason stays");
}

#[test]
fn what_an_agent_gave_an_end_meanwhile_does_not_count() {
    let (mut h, _host) = saving_harness(Some(commerce()), None);
    let shop = made(&mut h, "uml.package.add", json!({ "name": "Shop" }));
    let order = made(&mut h, "uml.class.add", json!({ "package": shop, "name": "Order" }));
    let item = made(&mut h, "uml.class.add", json!({ "package": shop, "name": "Item" }));
    let holds = made(&mut h, "uml.association.add", json!({ "from": order, "to": item }));
    for (what, typed, other) in [("role", "items", "lines"), ("multiplicity", "0..*", "1")] {
        shown_saved(&mut h, &holds);
        retype(&mut h, &format!("workspace.properties.end.1.{what}"), typed);
        for (given, unsaved) in [(other, true), (typed, false)] {
            made(&mut h, "uml.association.set-end", json!({ "association": holds, "end": 1, what: given }));
            h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
            assert_eq!(h.state().tab_unsaved(0), unsaved, "{what}: {typed} typed, {given} given");
        }
    }
}
