use egui::{Key, Modifiers};

pub struct Keys {
    pub modifiers: Modifiers,
    pub key: Key,
}

pub fn held_exactly(held: Modifiers, wanted: Modifiers) -> bool {
    held.matches_exact(wanted) && !(held.ctrl && held.mac_cmd)
}

pub fn take(input: &mut egui::InputState, keys: &Keys) -> bool {
    let mut hit = false;
    input.events.retain(|e| match e {
        egui::Event::Key { key, pressed: true, modifiers, .. } if *key == keys.key && modifiers.matches_exact(keys.modifiers) => {
            hit |= held_exactly(*modifiers, keys.modifiers);
            false
        }
        _ => true,
    });
    hit
}

pub fn take_alone(input: &mut egui::InputState, key: Key) -> bool {
    take(input, &Keys { modifiers: Modifiers::NONE, key })
}

pub fn plain_press(input: &egui::InputState, key: Key) -> bool {
    input.events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && plain(modifiers)))
}

pub fn fresh_press(input: &egui::InputState, key: Key) -> bool {
    let fresh =
        |e: &egui::Event| matches!(e, egui::Event::Key { key: k, pressed: true, repeat: false, modifiers, .. } if *k == key && modifiers.is_none());
    input.events.iter().any(fresh)
}

fn plain(held: &Modifiers) -> bool {
    !(held.command || held.ctrl || held.mac_cmd || held.alt)
}

pub fn take_plain(input: &mut egui::InputState, key: Key) -> bool {
    take_held(input, key, plain)
}

pub fn take_with_any_modifiers(input: &mut egui::InputState, key: Key) -> bool {
    take_held(input, key, |_| true)
}

fn take_held(input: &mut egui::InputState, key: Key, held: fn(&Modifiers) -> bool) -> bool {
    let before = input.events.len();
    input.events.retain(|e| !matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && held(modifiers)));
    input.events.len() != before
}

pub fn chord_press(input: &egui::InputState, key: Key, wanted: Modifiers) -> bool {
    input
        .events
        .iter()
        .any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. } if *k == key && held_exactly(*modifiers, wanted)))
}
