//! Text typed into a field of Properties that the model hasn't got, being typed or refused, is unsaved
//! work as a description draft is: an object's value, a stereotype's value and an association end's
//! multiplicity, in the project shown or in a parked one.

use serde_json::json;

use super::*;
use archforge_ui_egui::CloseError;
use archforge_ui_egui::close_ask::Ask;
use archforge_uml_ui::snapshot::uml_slots::SLOT_ID;

type Window = Harness<'static, Shell>;

/// Runs `cmd`; gives the id it answers.
fn made(h: &mut Window, cmd: &str, params: serde_json::Value) -> String {
    let out = h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd}: {e:?}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// Shows `element` in Properties with nothing unsaved.
fn shown_saved(h: &mut Window, element: &str) {
    made(h, "view.select", json!({ "ids": [element] }));
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
    h.run_steps(4);
    let first = h.state().active.unwrap();
    assert!(!h.state().tab_unsaved(first) && h.state().ask.is_none(), "nothing unsaved yet");
}

/// The saved project Commerce platform with rex : Dog in Properties, whose age : Integer is 3. Gives
/// the window, its host and the id of the field of age.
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

/// Types `text` over what the field `id` holds, leaving the keyboard in it.
fn retype(h: &mut Window, id: &str, text: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
    h.event(egui::Event::Key { key: egui::Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.event(egui::Event::Text(text.into()));
    h.run_steps(2);
}

/// Presses `pressed` alone.
fn press(h: &mut Window, pressed: egui::Key) {
    h.key_press(pressed);
    h.run_steps(3);
}

/// What `document.inspect` says of unsaved work.
fn inspected(h: &mut Window) -> bool {
    archforge_ui_egui::control::answer(h.state_mut(), "document.inspect", &json!({})).unwrap()["unsaved"] == true
}

/// Asserts that the model has nothing unsaved, and that the tab, the status bar and an agent say that
/// the project does, or that it doesn't (`unsaved`).
fn says(h: &mut Window, unsaved: bool, when: &str) {
    assert!(!h.state().session.as_ref().unwrap().is_dirty(), "{when}: the model has no change");
    let first = h.state().active.unwrap();
    let bar = painted(h).iter().any(|t| t.starts_with("Unsaved changes"));
    assert_eq!((h.state().tab_unsaved(first), bar, inspected(h)), (unsaved, unsaved, unsaved), "{when}");
}

/// Asserts that closing the project shown asks about its unsaved work.
fn close_asks(h: &mut Window, host: &SavingHost, when: &str) {
    h.state_mut().close_project();
    h.run_steps(2);
    assert!(matches!(h.state().ask, Some(Ask::Unsaved { .. })), "{when}: {:?}", h.state().ask);
    assert!(h.state().tabs.len() == 1 && host.closed.lock().unwrap().is_empty(), "{when}: it stays open");
}

/// `old` typed for a whole number is refused and stays in its field: closing the project asks first.
#[test]
fn closing_asks_about_an_objects_refused_value() {
    let (mut h, host, age) = rex();
    retype(&mut h, &age, "old");
    press(&mut h, egui::Key::Enter);
    assert!(ids(&h).contains(&format!("{age}.refusal")), "refused");
    says(&mut h, true, "refused");
    close_asks(&mut h, &host, "refused");
}

/// The same in a project whose tab is parked behind another: its tab is marked, and quitting asks.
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

/// What is being typed counts before it is entered. What equals the value the object has doesn't:
/// typed back, given up with Escape, or given to the object by an agent meanwhile. The project then
/// closes without a question.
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

/// Save, from the question, saves the model and keeps the project open, the tab saying why, as no save
/// takes a refused value: it is neither closed away nor asked about again. Closed again, the same
/// question comes; the value given up, the tab no longer says so.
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

/// Save while quitting, with the project in a parked tab: the quit ends there, the project shown with
/// the reason.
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

/// A stereotype's value and an association end's multiplicity are typed and refused in their fields as
/// an object's value is, and count alike.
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
        // Escape gives it up, refused or only typed, as the reason a project stays open says.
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

/// Closes rex's project over a refused value and answers Save: the tab stays, saying why.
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

/// A value typed while the host saves, for a closing that waits for it, and not entered yet keeps the
/// project open too. Nothing refused it, so the reason says only that it is not kept yet; entered, it is
/// a change like any other and the reason goes.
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

/// Another interface language changes the words of the reason and nothing else: closing still asks
/// about unsaved work, and giving the value up still takes the reason away.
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

/// While an earlier version shows, the refused value waits with the work set aside, and so does the
/// reason. A value refused stops a version from being opened; one that comes back as the version is
/// read is put there by the test.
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

/// An end's role and multiplicity typed, and given to it by an agent before Properties draws again,
/// are no unsaved work; another role, or a multiplicity that reads otherwise, is.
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
