#![cfg(target_os = "macos")]

pub const TITLE_BAR_INSET: f32 = 32.0;

pub fn style(viewport: egui::ViewportBuilder) -> egui::ViewportBuilder {
    viewport.with_fullsize_content_view(true).with_title_shown(false).with_titlebar_shown(false)
}
