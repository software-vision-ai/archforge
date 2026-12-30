use egui::accesskit::Action;
use egui::{Event, RawInput};

struct OpenByPress;

impl egui::Plugin for OpenByPress {
    fn debug_name(&self) -> &'static str {
        "archforge.open-requests"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut RawInput) {
        for event in &mut input.events {
            if let Event::AccessKitActionRequest(request) = event
                && matches!(request.action, Action::Expand | Action::Collapse)
            {
                request.action = Action::Click;
            }
        }
    }
}

pub(crate) fn install(ctx: &egui::Context) {
    ctx.add_plugin(OpenByPress);
}
