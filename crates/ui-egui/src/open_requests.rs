//! A screen reader's request to open or to close a control is a press on it (AR-1021). A select and
//! a title of the menu bar say whether they are open, and Windows then offers no press for them, only
//! opening and closing, which the toolkit answers for no control. It asks to open what is closed and
//! to close what is open, so a press does either.
//! The one exception is a select that is typed in: it says so on its text field, where a press takes
//! the keyboard, and the chevron beside it opens it.

use egui::accesskit::Action;
use egui::{Event, RawInput};

/// Turns those requests into presses as a frame's input arrives.
struct OpenByPress;

impl egui::Plugin for OpenByPress {
    /// The hook's name, for the toolkit's profiling.
    fn debug_name(&self) -> &'static str {
        "archforge.open-requests"
    }

    /// Runs before anything reads the frame's requests.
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

/// Registers the hook; later calls are ignored.
pub(crate) fn install(ctx: &egui::Context) {
    ctx.add_plugin(OpenByPress);
}
