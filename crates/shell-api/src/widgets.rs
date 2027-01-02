use archforge_engine::Revision;
use archforge_mof::Uuid;
use egui::text::{CCursor, CCursorRange};
use egui::{Rect, Response, Ui};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub id: String,
    pub kind: &'static str,
    pub rect: [f32; 4],
}

#[derive(Debug, Default)]
pub struct Registry {
    current: Vec<Entry>,
    last: Vec<Entry>,
    reach: f32,
    laid: Vec<(String, Rect)>,
    measuring: bool,
    drawn: Vec<egui::Id>,
    edit_in_sight: bool,
    places: Vec<(egui::Id, &'static str, Rect)>,
}

impl Registry {
    pub fn begin_frame(&mut self) {
        self.last = std::mem::take(&mut self.current);
        self.measuring = false;
        self.places.clear();
        self.drawn.clear();
        self.edit_in_sight = false;
    }

    pub fn record(&mut self, id: &str, kind: &'static str, rect: Rect) {
        self.current.push(Entry { id: id.to_string(), kind, rect: [rect.min.x, rect.min.y, rect.max.x, rect.max.y] });
    }

    pub fn reach_from(&mut self, top: f32) {
        self.reach = top;
        self.laid.clear();
        self.measuring = true;
    }

    pub fn reach_end(&mut self) {
        self.measuring = false;
    }

    pub fn laid_out(&self, id: egui::Id) -> Option<Rect> {
        self.laid.iter().find(|(name, _)| egui_id(name) == id).map(|(_, at)| *at)
    }

    pub fn drawn(&self) -> usize {
        self.drawn.len()
    }

    pub fn drew_since(&self, from: usize, id: egui::Id) -> bool {
        self.drawn.iter().skip(from).any(|drawn| *drawn == id)
    }

    pub fn edit_in_sight(&self) -> bool {
        self.edit_in_sight
    }

    pub fn reach(&self) -> f32 {
        self.reach
    }

    pub fn reach_past(&mut self, bottom: f32) {
        if bottom.is_finite() {
            self.reach = self.reach.max(bottom);
        }
    }

    pub fn entries(&self) -> &[Entry] {
        if self.current.is_empty() { &self.last } else { &self.current }
    }
}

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

pub fn record_edit(ui: &Ui, reg: &mut Registry, at: Rect) {
    reg.edit_in_sight |= ui.clip_rect().intersect(at).is_positive();
}

pub fn announce(ui: &Ui, reg: &mut Registry, id: &str, area: Rect, words: &str) {
    record_visible(ui, reg, id, "status", area);
    ui.ctx().accesskit_node_builder(egui_id(id), |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_bounds(bounds(shown(ui.clip_rect().intersect(area))));
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(words);
    });
}

pub fn row_name<'a>(shown: impl IntoIterator<Item = &'a str>) -> String {
    shown.into_iter().filter(|t| !t.trim().is_empty()).collect::<Vec<_>>().join(" · ")
}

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

pub fn name_text(resp: Response, words: &str) -> Response {
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        node.set_role(egui::accesskit::Role::Label);
        node.set_bounds(bounds(shown(resp.interact_rect)));
        node.set_value(words);
    });
    resp
}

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

pub fn say(ui: &Ui, id: &str, area: Rect, words: &str, heading: Option<usize>) {
    ui.ctx().accesskit_node_builder(egui_id(id), |node| {
        node.set_bounds(bounds(shown(ui.clip_rect().intersect(area))));
        if let Some(level) = heading {
            node.set_role(egui::accesskit::Role::Heading);
            node.set_level(level.saturating_sub(1));
            node.set_label(words);
        } else {
            node.set_role(egui::accesskit::Role::Label);
            node.set_value(words);
        }
    });
}

pub fn say_shown(resp: &Response, on: bool) {
    resp.ctx.accesskit_node_builder(resp.id, |node| node.set_selected(on));
}

pub fn say_on(resp: &Response, on: bool) {
    resp.ctx.accesskit_node_builder(resp.id, |node| node.set_toggled(on.into()));
}

pub fn describe(resp: &Response, words: &str) {
    resp.ctx.accesskit_node_builder(resp.id, |node| {
        let why = node.description().unwrap_or_default().to_string();
        node.set_description(row_name([words, why.as_str()]));
    });
}

fn shown(cut: Rect) -> Rect {
    if cut.is_positive() { cut } else { Rect::from_min_size(cut.min, egui::Vec2::ZERO) }
}

fn bounds(rect: Rect) -> egui::accesskit::Rect {
    egui::accesskit::Rect { x0: rect.min.x.into(), y0: rect.min.y.into(), x1: rect.max.x.into(), y1: rect.max.y.into() }
}

pub fn unspoken(resp: Response) -> Response {
    resp.ctx.accesskit_node_builder(resp.id, |node| node.set_hidden());
    resp
}

pub fn catch(ui: &Ui, rect: Rect, id: egui::Id) -> Response {
    ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
        if node.role() == egui::accesskit::Role::Dialog && node.bounds().is_none() {
            node.set_bounds(bounds(rect));
        }
    });
    unspoken(ui.interact(rect, id, egui::Sense::CLICK | egui::Sense::DRAG))
}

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
    crate::dialog::drawn(ui.ctx(), id);
    catch(ui, window, id)
}

fn presses(e: &egui::Event) -> Option<bool> {
    match e {
        egui::Event::Key { key: egui::Key::Enter | egui::Key::Space, pressed: true, repeat, .. } => Some(*repeat),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HeldPress(bool);

impl HeldPress {
    pub fn now(ctx: &egui::Context) -> Self {
        Self(ctx.input(|i| i.key_down(egui::Key::Enter) || i.key_down(egui::Key::Space)))
    }

    pub fn drop_repeats(&mut self, ctx: &egui::Context) {
        if self.0 {
            let fresh = ctx.input(|i| i.events.iter().any(|e| presses(e) == Some(false)));
            ctx.input_mut(|i| drop_presses(&mut i.events, |e| presses(e) == Some(true)));
            self.0 = !fresh && Self::now(ctx).0;
        }
    }
}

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

#[derive(Clone, Copy)]
struct Veil {
    id: egui::Id,
    focus: Option<egui::Id>,
    opened: u64,
    pass: u64,
    over: Option<Revision>,
    held: HeldPress,
}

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

pub fn forget_typing(ctx: &egui::Context, field: egui::Id) {
    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, field) {
        state.clear_undoer();
        state.store(ctx, field);
    }
}

pub fn keep_selected(ctx: &egui::Context, field: egui::Id, before: &str, after: &str) {
    if let Some(mut state) = egui::text_edit::TextEditState::load(ctx, field) {
        let selected = state.cursor.char_range().filter(|_| ctx.memory(|m| m.has_focus(field)));
        state.cursor.set_char_range(selected.map(|range| selected_in(range, before, after)));
        state.store(ctx, field);
    }
}

fn selected_in(range: CCursorRange, before: &str, after: &str) -> CCursorRange {
    let [was, is] = [before, after].map(|name| CCursor::end_of_str(name).index);
    let at = |end: CCursor| CCursor::new(if end.index < was { end.index.min(is) } else { is });
    CCursorRange::two(at(range.secondary), at(range.primary))
}

pub fn typing_for(ctx: &egui::Context, field: egui::Id, of: Option<Uuid>) {
    let was = ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or(field.with("typing-for"), of), of));
    if was != of {
        forget_typing(ctx, field);
    }
}

pub fn egui_id(id: &str) -> egui::Id {
    egui::Id::unique(("automation", id))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_row_is_named_by_the_texts_it_shows() {
        assert_eq!(row_name(["email", "Unique", "VARCHAR(255)"]), "email · Unique · VARCHAR(255)");
        assert_eq!(row_name(["name", "", "VARCHAR(120)"]), "name · VARCHAR(120)");
        assert_eq!(row_name(["Shop", " "]), "Shop");
    }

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
