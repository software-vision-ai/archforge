use egui::{Key, Modifiers};

use super::*;

const CONTROL: Modifiers = Modifiers::CTRL.plus(Modifiers::COMMAND);

fn name_field(theme: ThemeKind) -> Harness<'static, Shell> {
    let (mut h, _) = table_harness();
    h.state_mut().state.theme = theme;
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let package = id(s.execute("sketch.package.add", &serde_json::json!({ "name": "Fields" })).unwrap().value);
        let class = id(s.execute("sketch.class.add", &serde_json::json!({ "package": package, "name": "column_1" })).unwrap().value);
        s.execute("view.select", &serde_json::json!({ "ids": [class] })).unwrap();
    }
    h.run();
    click_id(&mut h, "workspace.properties.name");
    h
}

fn name(h: &Harness<'static, Shell>) -> String {
    h.state().panels.name.as_ref().map(|n| n.text.clone()).unwrap_or_else(|| selected_name(h))
}

fn after(theme: ThemeKind, at: Key, chord: Key, modifiers: Modifiers) -> String {
    let mut h = name_field(theme);
    key(&mut h, at, Modifiers::NONE);
    assert_eq!(name(&h), "column_1", "{theme:?}: the field holds the name before {chord:?}");
    key(&mut h, chord, modifiers);
    name(&h)
}

const CHORDS: [(Key, Key, &str, &str); 4] =
    [(Key::Home, Key::K, "", ""), (Key::End, Key::H, "column_", "column_"), (Key::End, Key::U, "", ""), (Key::End, Key::W, "", "column_1")];

#[test]
fn the_control_chords_delete_nothing_in_a_field_on_windows_and_linux() {
    in_both_appearances(|theme| {
        for (at, chord, alone, with_command) in CHORDS {
            for modifiers in [CONTROL, CONTROL.plus(Modifiers::SHIFT)] {
                assert_eq!(after(theme, at, chord, modifiers), "column_1", "{theme:?}: {chord:?} with {modifiers:?}");
            }
            let mac = [(Modifiers::CTRL, alone), (Modifiers::CTRL.plus(Modifiers::MAC_CMD).plus(Modifiers::COMMAND), with_command)];
            for (modifiers, left) in mac {
                assert_eq!(after(theme, at, chord, modifiers), left, "{theme:?}: a Mac's control key and {chord:?} with {modifiers:?}");
            }
        }
    });
}

#[test]
fn the_plain_deletions_stay() {
    in_both_appearances(|theme| {
        assert_eq!(after(theme, Key::End, Key::Backspace, Modifiers::NONE), "column_", "{theme:?}");
        assert_eq!(after(theme, Key::Home, Key::Delete, Modifiers::NONE), "olumn_1", "{theme:?}");
        assert_eq!(after(theme, Key::End, Key::Backspace, CONTROL), "", "{theme:?}: a word back");
        assert_eq!(after(theme, Key::Home, Key::Delete, CONTROL), "", "{theme:?}: a word on");
        let mut h = name_field(theme);
        key(&mut h, Key::End, Modifiers::NONE);
        key(&mut h, Key::K, CONTROL);
        h.event(egui::Event::Text("abc".into()));
        h.run();
        assert_eq!(name(&h), "column_1abc", "{theme:?}: the field still has the keyboard after the chord");
    });
}

#[test]
fn the_chords_still_run_their_actions() {
    in_both_appearances(|theme| {
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        host.version_reads.lock().unwrap().clear();
        key(&mut h, Key::K, CONTROL);
        assert!(h.state().home_search.open, "{theme:?}: Ctrl+K is Find…'s");
        h.event(egui::Event::Text("order".into()));
        h.run();
        key(&mut h, Key::Home, Modifiers::NONE);
        key(&mut h, Key::K, CONTROL);
        assert_eq!(h.state().home_search.query, "order", "{theme:?}: Find… is off in its own field, so nothing happens");
        key(&mut h, Key::K, Modifiers::CTRL);
        assert_eq!(h.state().home_search.query, "", "{theme:?}: the field had the keyboard, as a Mac's control key shows");
        key(&mut h, Key::Escape, Modifiers::NONE);
        h.run();
        key(&mut h, Key::H, CONTROL.plus(Modifiers::SHIFT));
        assert_eq!(host.version_reads.lock().unwrap().len(), 1, "{theme:?}: Ctrl+Shift+H opens History");
        key(&mut h, Key::K, CONTROL);
        h.event(egui::Event::Text("order".into()));
        h.run();
        key(&mut h, Key::W, CONTROL);
        assert!(h.state().project.is_none(), "{theme:?}: Ctrl+W closes the project from the search's field");
    });
}

#[test]
fn a_macs_control_with_an_actions_chord_does_nothing_in_a_field() {
    in_both_appearances(|theme| {
        let history = Modifiers::MAC_CMD.plus(Modifiers::COMMAND).plus(Modifiers::SHIFT);
        let (mut h, host) = saving_harness(Some(commerce()), None);
        h.state_mut().state.theme = theme;
        key(&mut h, Key::K, Modifiers::MAC_CMD.plus(Modifiers::COMMAND));
        h.event(egui::Event::Text("order".into()));
        h.run();
        key(&mut h, Key::H, Modifiers::CTRL);
        assert_eq!(h.state().home_search.query, "orde", "{theme:?}: the field has the keyboard, and Control with H deletes");
        host.version_reads.lock().unwrap().clear();
        assert!(crate::actions::available(h.state(), crate::actions::VERSIONS), "{theme:?}: History can open");
        key(&mut h, Key::H, history.plus(Modifiers::CTRL));
        assert_eq!(h.state().home_search.query, "orde", "{theme:?}: nothing is deleted");
        assert_eq!(host.version_reads.lock().unwrap().len(), 0, "{theme:?}: and History stays shut");
        key(&mut h, Key::H, history);
        assert_eq!(host.version_reads.lock().unwrap().len(), 1, "{theme:?}: the chord itself opens History from there");
        assert_eq!(h.state().home_search.query, "orde", "{theme:?}");
    });
}
