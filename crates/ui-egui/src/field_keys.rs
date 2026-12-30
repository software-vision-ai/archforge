use egui::{Event, Key, RawInput};

struct NoLineChords;

impl egui::Plugin for NoLineChords {
    fn debug_name(&self) -> &'static str {
        "archforge.field-keys"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut RawInput) {
        for event in &mut input.events {
            if let Event::Key { key: Key::H | Key::K | Key::U | Key::W, modifiers, .. } = event
                && modifiers.command
                && !modifiers.mac_cmd
            {
                modifiers.ctrl = false;
            }
        }
    }
}

pub(crate) fn install(ctx: &egui::Context) {
    ctx.add_plugin(NoLineChords);
}
