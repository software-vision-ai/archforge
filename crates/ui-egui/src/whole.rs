use egui::text_selection::LabelSelectionState;
use egui::{Pos2, Rect, Sense, Stroke, vec2};

use crate::ux::{Colour, types};

pub(crate) fn scrolls(height: f32, room: f32) -> bool {
    height > room + 0.5
}

pub(crate) fn selectable(ui: &egui::Ui, (at, text, ink): (Pos2, std::sync::Arc<egui::Galley>, Colour), salt: impl std::hash::Hash + std::fmt::Debug) {
    let words = ui.interact(Rect::from_min_size(at, text.size()), ui.scope_id().with(("whole.text", salt)), Sense::CLICK | Sense::DRAG);
    words.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Label, true, text.text()));
    LabelSelectionState::label_text_selection(ui, &words, at, text, ink.into(), Stroke::NONE);
}

pub(crate) fn scrolled(
    ui: &mut egui::Ui,
    place: Rect,
    (at, text, ink): (Pos2, std::sync::Arc<egui::Galley>, Colour),
    salt: impl std::hash::Hash + std::fmt::Debug,
    keys: bool,
) {
    let (text_at, height) = (at - place.min, text.size().y + 2.0 * (at.y - place.top()));
    let _ = ui.interact(place, ui.scope_id().with(("whole.words", &salt)), Sense::CLICK | Sense::DRAG);
    let mut part = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::top_down(egui::Align::Min)));
    part.set_clip_rect(place.intersect(ui.clip_rect()));
    part.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    let pages = |i: &mut egui::InputState| {
        f32::from(crate::actions::take_alone(i, egui::Key::PageUp)) - f32::from(crate::actions::take_alone(i, egui::Key::PageDown))
    };
    let pages = if keys { ui.input_mut(pages) } else { 0.0 };
    let by = (place.height() - 2.0 * types::SMALL.line).max(types::SMALL.line) * pages;
    let scroll = egui::ScrollArea::vertical().id_salt(("whole", &salt)).min_scrolled_height(0.0).auto_shrink([false, false]);
    scroll.show(&mut part, |ui| {
        let (r, _) = ui.allocate_exact_size(vec2(place.width(), height), Sense::hover());
        selectable(ui, (r.min + text_at, text, ink), &salt);
        if by != 0.0 {
            ui.scroll_with_delta(vec2(0.0, by));
        }
    });
}
