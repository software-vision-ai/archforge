//! The automation registry. Every interactive control is recorded each frame with an automation
//! identifier, its kind and its rectangle, so tests can find controls by id. The identifier is
//! also the control's toolkit id.

use archforge_engine::Revision;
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
    /// Every control of the frame in progress by its toolkit id, in the order they were drawn, one
    /// scrolled out of view among them.
    drawn: Vec<egui::Id>,
    /// The kind and what shows of each control of the frame in progress ([`shown`]), by toolkit id, one scrolled
    /// out of view among them, which is not recorded and which a screen reader reads all the same.
    /// Kept only while one may be listening.
    places: Vec<(egui::Id, &'static str, Rect)>,
}

impl Registry {
    /// Starts a frame: the controls recorded so far become the last frame's, and nothing is
    /// measured until a body calls `reach_from` again.
    pub fn begin_frame(&mut self) {
        self.last = std::mem::take(&mut self.current);
        self.measuring = false;
        self.places.clear();
        self.drawn.clear();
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

    /// How many controls the frame in progress has drawn so far: what is drawn next counts from here
    /// ([`Registry::drew_since`]).
    pub fn drawn(&self) -> usize {
        self.drawn.len()
    }

    /// Whether the control with the toolkit id `id` was drawn in this frame since `from`, in view or
    /// scrolled out of it.
    pub fn drew_since(&self, from: usize, id: egui::Id) -> bool {
        self.drawn.iter().skip(from).any(|drawn| *drawn == id)
    }

    /// The lowest edge of the controls laid out since `reach_from`.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// Counts `bottom`, the foot of something a body draws that is no control, such as a section's
    /// last line of text, in how far the body reaches, so the body scrolls down to it. The right panels
    /// count the text drawn straight in their body themselves.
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
    reg.drawn.push(egui_id(id));
    if ui.ctx().has_accesskit_node(egui::accesskit_root_id()) {
        reg.places.push((egui_id(id), kind, shown(ui.clip_rect().intersect(rect))));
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
        node.set_bounds(bounds(shown(ui.clip_rect().intersect(area))));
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
            node.set_bounds(bounds(shown(resp.interact_rect)));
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
        node.set_bounds(bounds(shown(resp.interact_rect)));
        node.set_value(words);
    });
    resp
}

/// Gives each control recorded in the frame in progress, or laid out scrolled out of view, its place
/// in the accessibility tree, where it has a node there and no place yet. The toolkit places only what takes a click, so a screen reader
/// would find no text, row or picture under the pointer (AR-1016). One whose role nothing gave yet
/// gets the role of its kind, so a screen reader says that a button is one (AR-1020). Called as the
/// frame ends, once everything is drawn and recorded; it makes no node of its own.
pub fn place_recorded(ctx: &egui::Context, reg: &Registry) {
    if !ctx.has_accesskit_node(egui::accesskit_root_id()) {
        return;
    }
    let recorded = reg.current.iter().map(|e| {
        let [x0, y0, x1, y1] = e.rect;
        (egui_id(&e.id), e.kind, Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1)))
    });
    for (id, kind, rect) in reg.places.iter().copied().chain(recorded) {
        if ctx.has_accesskit_node(id) {
            ctx.accesskit_node_builder(id, |node| {
                if node.bounds().is_none() {
                    node.set_bounds(bounds(rect));
                }
                if node.role() == egui::accesskit::Role::Unknown {
                    node.set_role(role(kind, node));
                    // A text is read by its value.
                    if node.role() == egui::accesskit::Role::Label
                        && node.value().is_none()
                        && let Some(words) = node.label().map(str::to_string)
                    {
                        node.set_value(words);
                    }
                }
            });
        }
    }
}

/// The role of a recorded control of `kind`, whose node is `node`. A tab, a switch or a choice is one
/// only where its node says whether it is on, as its role alone would have a screen reader say that it
/// is off; it is a button otherwise. So is a select: Windows takes the press from a combo box and gives it
/// opening and closing instead, which the toolkit answers for none. What only shows words is a text, unless it takes a click.
fn role(kind: &str, node: &egui::accesskit::Node) -> egui::accesskit::Role {
    use egui::accesskit::{Action, Role};
    let (toggled, selected) = (node.toggled().is_some(), node.is_selected().is_some());
    match kind {
        "link" => Role::Link,
        "row" => Role::Row,
        "menu-item" => Role::MenuItem,
        "slider" => Role::Slider,
        "divider" => Role::Splitter,
        "image" | "map" => Role::Image,
        "canvas" => Role::Canvas,
        "toolbar" => Role::Toolbar,
        "dialog" => Role::Dialog,
        "panel" | "menu" | "node" | "edge" | "line" => Role::Group,
        "tab" if selected => Role::Tab,
        "option" if selected => Role::ListBoxOption,
        "toggle" if toggled => Role::Switch,
        "check" if toggled => Role::CheckBox,
        "radio" if toggled => Role::RadioButton,
        "text" | "label" | "status" | "toast" | "badge" | "chip" | "mark" | "field" if !node.supports_action(Action::Click) => Role::Label,
        _ => Role::Button,
    }
}

/// Has a screen reader find the words painted at `area`, which are no control, as a text, or as a
/// heading of the level `heading`, 1 for the page's; `id` is the node's own. Nothing is recorded for automation.
pub fn say(ui: &Ui, id: &str, area: Rect, words: &str, heading: Option<usize>) {
    ui.ctx().accesskit_node_builder(egui_id(id), |node| {
        node.set_bounds(bounds(shown(ui.clip_rect().intersect(area))));
        if let Some(level) = heading {
            node.set_role(egui::accesskit::Role::Heading);
            // The tree counts levels from 0.
            node.set_level(level.saturating_sub(1));
            node.set_label(words);
        } else {
            node.set_role(egui::accesskit::Role::Label);
            node.set_value(words);
        }
    });
}

/// Has a screen reader say whether the tab `resp` is the one shown (AR-1021).
pub fn say_shown(resp: &Response, on: bool) {
    resp.ctx.accesskit_node_builder(resp.id, |node| node.set_selected(on));
}

/// Has a screen reader say whether the switch, the check or the choice `resp` is on (AR-1021).
pub fn say_on(resp: &Response, on: bool) {
    resp.ctx.accesskit_node_builder(resp.id, |node| node.set_toggled(on.into()));
}

/// Has a screen reader say `words`, what a card shows under its name, as the description of `resp`,
/// before why it is off, if it is.
pub fn describe(resp: &Response, words: &str) {
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        let why = node.description().unwrap_or_default().to_string();
        node.set_description(row_name([words, why.as_str()]));
    });
}

/// The place a screen reader finds what shows as `cut`, its rectangle cut to its clip: nothing of it is
/// found where it is scrolled under something else. One wholly out of view has an empty place, which
/// is found nowhere.
fn shown(cut: Rect) -> Rect {
    if cut.is_positive() { cut } else { Rect::from_min_size(cut.min, egui::Vec2::ZERO) }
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

/// A surface over `rect` that only keeps clicks and drags from what lies under it, such as a dialog's
/// frame: a screen reader does not find it ([`unspoken`]), and Tab does not stop on it, as there is
/// nothing there to use (AR-1014). The first in a dialog's layer, its veil, is the dialog's place.
pub fn catch(ui: &Ui, rect: Rect, id: egui::Id) -> Response {
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        if node.role() == egui::accesskit::Role::Dialog && node.bounds().is_none() {
            node.set_bounds(bounds(rect));
        }
    });
    unspoken(ui.interact(rect, id, egui::Sense::CLICK | egui::Sense::DRAG))
}

/// The veil over `window` behind the dialog drawn in `ui`'s layer: it takes every click outside the
/// dialog, as [`catch`] does, and the dialog is modal, so Tab goes round what it holds and never to
/// what the veil covers. What had the keyboard as it opened has it again after ([`unveiled`]). Called
/// before the dialog reads a key: the Enter or Space that opened it, on the control behind that had the
/// keyboard, is still in that frame's input, and answers nothing in it, nor as it repeats while it is held down;
/// the next press is the dialog's (AR-1019).
pub fn veil(ui: &Ui, window: Rect, id: egui::Id) -> Response {
    let (pass, focus) = (ui.ctx().cumulative_pass_nr(), ui.memory(|m| m.focused()));
    let slot = egui_id("veils");
    let kept = ui.data_mut(|d| d.get_temp_mut_or_default::<Vec<Veil>>(slot).iter().find(|v| v.id == id).map(|v| v.held));
    let mut held = kept.unwrap_or_else(|| HeldPress::now(ui.ctx()));
    if kept.is_some() {
        held.drop_repeats(ui.ctx());
    } else {
        ui.input_mut(|i| drop_presses(&mut i.events, |e| presses(e).is_some()));
    }
    ui.data_mut(|d| {
        let veils = d.get_temp_mut_or_default::<Vec<Veil>>(slot);
        match veils.iter_mut().find(|v| v.id == id) {
            Some(v) => (v.pass, v.held) = (pass, held),
            None => veils.push(Veil { id, focus, opened: pass, pass, over: None, held }),
        }
    });
    ui.ctx().memory_mut(|m| m.set_modal_layer(ui.layer_id()));
    catch(ui, window, id)
}

/// Whether `e` presses Enter or Space, the keys that press a control, and whether that only repeats a key
/// held down.
fn presses(e: &egui::Event) -> Option<bool> {
    match e {
        egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, repeat, .. } => Some(*repeat),
        _ => None,
    }
}

/// Whether the Enter or Space that pressed a control is still held down once that led elsewhere, to a dialog
/// or to a tree that has the keys then: what the key repeats meanwhile is for nothing there. Kept by what was
/// led to, from the frame of the press on ([`HeldPress::now`]), and asked at the start of each frame after,
/// before anything reads a key ([`HeldPress::drop_repeats`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeldPress(bool);

impl HeldPress {
    /// As one of the two keys is down in this frame, or neither.
    pub fn now(ctx: &egui::Context) -> Self {
        Self(ctx.input(|i| i.key_down(egui::Key::Enter) || i.key_down(egui::Key::Space)))
    }

    /// As if one of the two keys were down already, for where nothing that a key repeats counts: also in the
    /// frame in which it is let go, where [`now`](Self::now) finds it up and a last repeat may have come.
    pub fn any() -> Self {
        Self(true)
    }

    /// Takes what the key repeats out of this frame's input, until it is let go or one of the two is pressed
    /// anew, which counts.
    pub fn drop_repeats(&mut self, ctx: &egui::Context) {
        if self.0 {
            let fresh = ctx.input(|i| i.events.iter().any(|e| presses(e) == Some(false)));
            ctx.input_mut(|i| drop_presses(&mut i.events, |e| presses(e) == Some(true)));
            self.0 = !fresh && Self::now(ctx).0;
        }
    }
}

/// Takes the key presses that `drop` names out of `events`, a press of Space with the space it types,
/// which the window sends right after it: a field that has the keyboard by then would take it.
pub fn drop_presses(events: &mut Vec<egui::Event>, mut drop: impl FnMut(&egui::Event) -> bool) {
    let mut space = false;
    events.retain(|e| {
        let gone = match e {
            egui::Event::Text(text) if std::mem::take(&mut space) && text.trim().is_empty() => true,
            _ => drop(e),
        };
        space = gone && matches!(e, egui::Event::Key { key: egui::Key::Space, .. });
        !gone
    });
}

/// A dialog's [`veil`]: what had the keyboard as the dialog opened, and the first and the last pass
/// that drew it.
#[derive(Clone, Copy)]
struct Veil {
    id: egui::Id,
    focus: Option<egui::Id>,
    opened: u64,
    pass: u64,
    /// The revision of the model shown, none for no model, as the frame after the one it opened in
    /// ended: in that one a field behind has lost the keyboard and saved what was typed in it, which
    /// is no change of the dialog's.
    over: Option<Revision>,
    /// The Enter or Space that opened the dialog, while it is held down.
    held: HeldPress,
}

/// Gives the keyboard back to what had it before a dialog opened, once its [`veil`] is no longer
/// drawn: a modal dialog takes it from everything behind. What has it by then keeps it, unless that
/// went with the dialog, as the button that closed it does; what is no longer drawn gets nothing. Nor
/// is it given back once `shown`, the revision of the model shown, is another than as the dialog
/// opened: what the dialog changed can be undone at once, as Undo is the model's while no control has
/// the keyboard, and in another project the same id is another control. A dialog closed under
/// another one leaves that one to give it back. Called as a frame ends.
pub fn unveiled(ctx: &egui::Context, shown: Option<Revision>) {
    let (slot, pass) = (egui_id("veils"), ctx.cumulative_pass_nr());
    let mut back = None;
    ctx.data_mut(|d| {
        let veils = d.get_temp_mut_or_default::<Vec<Veil>>(slot);
        for v in veils.iter_mut().filter(|v| v.pass == pass && pass <= v.opened + 1) {
            v.over = shown;
        }
        while let Some(at) = veils.iter().position(|v| v.pass != pass) {
            let closed = veils.remove(at);
            match veils.get_mut(at) {
                Some(above) => (above.focus, above.over, above.opened) = (closed.focus, closed.over, closed.opened),
                None => back = closed.focus.filter(|_| closed.over == shown),
            }
        }
    });
    let drawn = |id: egui::Id| ctx.viewport(|v| v.this_pass.widgets.contains(id));
    let kept = ctx.memory(|m| m.focused()).is_some_and(drawn);
    if let Some(id) = back.filter(|id| !kept && drawn(*id)) {
        ctx.memory_mut(|m| m.request_focus(id));
        ctx.request_repaint();
    }
}

/// The toolkit id for an automation identifier.
pub fn egui_id(id: &str) -> egui::Id {
    egui::Id::unique(("automation", id))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A control is said to be what its kind is, and a switch, a tab or a choice only where its node
    /// says whether it is on; one that is off is still a button (AR-1020).
    #[test]
    fn a_control_has_the_role_of_its_kind() {
        use egui::accesskit::{Action, Node, Role, Toggled};
        let plain = Node::new(Role::Unknown);
        let mut on = Node::new(Role::Unknown);
        on.set_toggled(Toggled::True);
        on.set_selected(true);
        let mut pressed = Node::new(Role::Unknown);
        pressed.add_action(Action::Click);
        for (kind, node, is) in [
            ("button", &plain, Role::Button),
            ("link", &plain, Role::Link),
            ("row", &plain, Role::Row),
            ("select", &plain, Role::Button),
            ("tab", &plain, Role::Button),
            ("tab", &on, Role::Tab),
            ("toggle", &plain, Role::Button),
            ("toggle", &on, Role::Switch),
            ("text", &plain, Role::Label),
            ("text", &pressed, Role::Button),
        ] {
            assert_eq!(super::role(kind, node), is, "{kind}");
        }
    }

    /// Space held as a dialog opens types nothing into the field that has the keyboard in it, however
    /// long it is held: each repeat goes with the space it types, and what else is typed stays. Let
    /// go and pressed again, it types (AR-991).
    #[test]
    fn a_space_held_as_a_dialog_opens_types_nothing() {
        use egui::{Event, Key, Modifiers};
        let space = |repeat| Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE };
        let up = Event::Key { key: Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE };
        let text = |t: &str| Event::Text(t.into());
        let ctx = egui::Context::default();
        let typed = |events: Vec<Event>| {
            let mut left = String::new();
            let mut out = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
                veil(ui, Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(100.0, 100.0)), egui_id("dialog"));
                ui.input(|i| {
                    i.events.iter().for_each(|e| {
                        if let Event::Text(t) = e {
                            left.push_str(t)
                        }
                    })
                });
            });
            out.textures_delta.clear();
            left
        };
        assert_eq!(typed(vec![space(false), text(" ")]), "", "the press that opens it");
        assert_eq!(typed(vec![space(true), text(" "), space(true), text(" ")]), "", "held");
        assert_eq!(typed(vec![space(true), text(" "), text("a b"), text(" ")]), "a b ", "what is typed beside it");
        assert_eq!(typed(vec![up, space(false), text(" ")]), " ", "pressed again");
        assert_eq!(typed(vec![space(true), text(" ")]), " ", "and held in the dialog, as a field takes it");
    }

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
            // One in view, one half and one wholly scrolled out of it, placed as the frame ends
            // where they show, so none is found under what covers the rest (AR-1016).
            ui.set_clip_rect(Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(200.0, 190.0)));
            for (id, i) in [("row", 4.0), ("half", 4.5), ("below", 6.0)] {
                record_visible(ui, &mut reg, id, "row", at(i));
                let _ = ui.interact(at(i), egui_id(id), egui::Sense::hover()).accessible_name(id);
            }
            place_recorded(ui.ctx(), &reg);
        });
        out.textures_delta.clear();
        let half = at(4.5).with_max_y(190.0);
        let below = Rect::from_min_size(at(6.0).min, egui::Vec2::ZERO);
        let nodes = out.platform_output.accesskit_update.expect("the accessibility tree").nodes;
        for (id, area) in [("off", at(1.0)), ("text", at(2.0)), ("status", at(3.0)), ("row", at(4.0)), ("half", half), ("below", below)] {
            let node = nodes.iter().find(|(n, _)| *n == egui_id(id).accesskit_id()).map(|(_, node)| node);
            assert_eq!(node.and_then(|n| n.bounds()), Some(bounds(area)), "{id}");
        }
    }
}
