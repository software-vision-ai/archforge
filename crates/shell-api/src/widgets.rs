//! The automation registry. Every interactive control is recorded each frame with an automation
//! identifier, its kind and its rectangle, so tests can find controls by id. The identifier is
//! also the control's toolkit id.

use egui::{Rect, Response, Ui};
use serde::Serialize;

/// One registered widget.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub id: String,
    pub kind: &'static str,
    pub rect: [f32; 4],
}

/// The widgets drawn in the last complete frame.
#[derive(Debug, Default)]
pub struct Registry {
    current: Vec<Entry>,
    last: Vec<Entry>,
    /// The lowest edge of any control laid out since `reach_from`, recorded or scrolled out of
    /// view: how far a scrolling body's content goes.
    reach: f32,
    /// Every control laid out between `reach_from` and `reach_end`, in view or scrolled out of
    /// it, and whether that stretch is being drawn: the keyboard can sit on any of them.
    laid: Vec<(String, Rect)>,
    measuring: bool,
}

impl Registry {
    /// Starts a frame: the controls recorded so far become the last frame's, and nothing is
    /// measured until a body calls `reach_from` again.
    pub fn begin_frame(&mut self) {
        self.last = std::mem::take(&mut self.current);
        self.measuring = false;
    }

    /// Records the control `id` of `kind` at `rect` in the frame in progress.
    pub fn record(&mut self, id: &str, kind: &'static str, rect: Rect) {
        self.current.push(Entry { id: id.to_string(), kind, rect: [rect.min.x, rect.min.y, rect.max.x, rect.max.y] });
    }

    /// Starts measuring how far the controls laid out from here reach, from `top`.
    pub fn reach_from(&mut self, top: f32) {
        self.reach = top;
        self.laid.clear();
        self.measuring = true;
    }

    /// Ends the stretch `reach_from` began: what is laid out after belongs to something else.
    pub fn reach_end(&mut self) {
        self.measuring = false;
    }

    /// Where the control with the toolkit id `id` was laid out between `reach_from` and
    /// `reach_end`, in view or scrolled out of it; none for any other control.
    pub fn laid_out(&self, id: egui::Id) -> Option<Rect> {
        self.laid.iter().find(|(name, _)| egui_id(name) == id).map(|(_, at)| *at)
    }

    /// The lowest edge of the controls laid out since `reach_from`.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// Counts `bottom`, the foot of something a body draws that is no control, such as a section's
    /// last line of text, in how far the body reaches, so the body scrolls down to it.
    pub fn reach_past(&mut self, bottom: f32) {
        if bottom.is_finite() {
            self.reach = self.reach.max(bottom);
        }
    }

    /// The widgets of the most recent frame (the frame in progress once it has drawn any).
    pub fn entries(&self) -> &[Entry] {
        if self.current.is_empty() { &self.last } else { &self.current }
    }
}

/// Records a widget only while it is inside its clip rectangle, so a control scrolled out of view
/// is neither listed nor clickable; the registry still knows where it was laid out
/// ([`Registry::laid_out`]).
pub fn record_visible(ui: &Ui, reg: &mut Registry, id: &str, kind: &'static str, rect: Rect) {
    if rect.bottom().is_finite() {
        reg.reach = reg.reach.max(rect.bottom());
    }
    if ui.clip_rect().intersects(rect) {
        reg.record(id, kind, rect);
    }
    if reg.measuring {
        reg.laid.push((id.to_string(), rect));
    }
}

/// Records `area` as the status `id` for automation and has a screen reader say `words` whole, as
/// a polite live status: announced when it appears, gone on the first frame it is not drawn.
pub fn announce(ui: &Ui, reg: &mut Registry, id: &str, area: Rect, words: &str) {
    record_visible(ui, reg, id, "status", area);
    ui.ctx().accesskit_node_builder(egui_id(id), |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_bounds(bounds(area));
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(words);
    });
}

/// The name a screen reader gives a row that shows the texts `shown` beside or under one another:
/// each as it is shown, in that order and with `·` between them as the interface writes it, and an
/// empty one left out.
pub fn row_name<'a>(shown: impl IntoIterator<Item = &'a str>) -> String {
    shown.into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Gives the control `resp` the accessible name `name`. One that is off says so to a screen reader
/// too: it is unavailable there, with why, the words in `off`, as its description; a control that is
/// off for no reason the interface gives has them empty, or its name again, which is not said twice.
pub fn name_control(resp: Response, name: &str, off: Option<&str>) -> Response {
    let resp = resp.accessible_name(name);
    if let Some(why) = off {
        resp.ctx.accesskit_node_builder(resp.id, |node| {
            node.set_bounds(bounds(resp.rect));
            node.set_disabled();
            if !why.is_empty() && why != name {
                node.set_description(why);
            }
        });
    }
    resp
}

/// Has a screen reader read `resp`, which shows `words` and takes no click, as the text it is: a row
/// that is only read is no control, so it is not one that is off either.
pub fn name_text(resp: Response, words: &str) -> Response {
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_role(egui::accesskit::Role::Label);
        node.set_bounds(bounds(resp.rect));
        node.set_value(words);
    });
    resp
}

/// Gives each control recorded in the frame in progress its place in the accessibility tree, where it
/// has a node there and no place yet. The toolkit places only what takes a click, so a screen reader
/// would find no text, row or picture under the pointer (AR-1016). Called as the frame ends, once
/// everything is drawn and recorded; it makes no node of its own.
pub fn place_recorded(ctx: &egui::Context, reg: &Registry) {
    if !ctx.has_accesskit_node(egui::accesskit_root_id()) {
        return;
    }
    for entry in &reg.current {
        let id = egui_id(&entry.id);
        if ctx.has_accesskit_node(id) {
            let [x0, y0, x1, y1] = entry.rect;
            ctx.accesskit_node_builder(id, |node| {
                if node.bounds().is_none() {
                    node.set_bounds(bounds(Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))));
                }
            });
        }
    }
}

/// `rect` as assistive technology takes it. The toolkit gives a shape that takes no click no place of
/// its own, so a screen reader would find nothing under the pointer there.
fn bounds(rect: Rect) -> egui::accesskit::Rect {
    egui::accesskit::Rect { x0: rect.min.x.into(), y0: rect.min.y.into(), x1: rect.max.x.into(), y1: rect.max.y.into() }
}

/// Keeps `resp` from a screen reader: a surface that shows nothing and does nothing of its own, such
/// as the veil behind a dialog and the dialog's frame, which only keep a click from what lies under
/// them. A person finds the dialog by its controls and leaves it by them or Escape, so a name for the
/// veil would only add a stop that leads nowhere.
pub fn unspoken(resp: Response) -> Response {
    resp.ctx.accesskit_node_builder(resp.id, |node| node.set_hidden());
    resp
}

/// The toolkit id for an automation identifier.
pub fn egui_id(id: &str) -> egui::Id {
    egui::Id::unique(("automation", id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row is named by the texts it shows, in their order; one it shows nothing for leaves no
    /// separator behind.
    #[test]
    fn a_row_is_named_by_the_texts_it_shows() {
        assert_eq!(row_name(["email", "Unique", "VARCHAR(255)"]), "email · Unique · VARCHAR(255)");
        assert_eq!(row_name(["name", "", "VARCHAR(120)"]), "name · VARCHAR(120)");
        assert_eq!(row_name(["Shop", " "]), "Shop");
    }

    /// A control that is off, a row that is only read and a status take no click, so the toolkit gives
    /// them no place; a screen reader finds each under the pointer all the same, where it is drawn.
    #[test]
    fn what_takes_no_click_has_its_place_for_a_screen_reader() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let at = |i: f32| Rect::from_min_size(egui::pos2(10.0, 40.0 * i), egui::vec2(120.0, 28.0));
        let mut reg = Registry::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let _ = name_control(ui.interact(at(1.0), egui_id("off"), egui::Sense::hover()), "Send", Some("Stop the reply first"));
            let _ = name_text(ui.interact(at(2.0), egui_id("text"), egui::Sense::hover()), "Shop");
            announce(ui, &mut reg, "status", at(3.0), "Saved");
        });
        out.textures_delta.clear();
        let nodes = out.platform_output.accesskit_update.expect("the accessibility tree").nodes;
        for (id, area) in [("off", at(1.0)), ("text", at(2.0)), ("status", at(3.0))] {
            let node = nodes.iter().find(|(n, _)| *n == egui_id(id).accesskit_id()).map(|(_, node)| node);
            assert_eq!(node.and_then(|n| n.bounds()), Some(bounds(area)), "{id}");
        }
    }
}
