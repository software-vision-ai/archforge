use std::collections::HashSet;

use egui::{Event, Key, PointerButton, Pos2, RawInput, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, vec2};

use crate::ux::{self, Palette, types};
use crate::widgets;

const ONCE: [Key; 3] = [Key::Enter, Key::Space, Key::Escape];

#[derive(Default, Clone, Copy, PartialEq)]
enum Dialog {
    #[default]
    None,
    Opened,
    Open(egui::Id),
    Closed(u8),
}

#[derive(Default)]
struct OneByOne {
    dialog: Dialog,
    there: bool,
    waiting: Vec<Event>,
    held: HashSet<Key>,
}

impl egui::Plugin for OneByOne {
    fn debug_name(&self) -> &'static str {
        "archforge.dialog-keys"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut RawInput) {
        let dialog = std::mem::take(&mut self.dialog);
        self.there = matches!(dialog, Dialog::Opened | Dialog::Open(_));
        if dialog == Dialog::None && self.waiting.is_empty() && self.held.is_empty() {
            return;
        }
        let down = ctx.input(|i| i.keys_down.clone());
        if dialog == Dialog::None {
            self.held.retain(|key| down.contains(key));
        } else {
            self.held = ONCE.into_iter().filter(|key| down.contains(key)).collect();
        }
        let mut events = std::mem::take(&mut self.waiting);
        let waited = !events.is_empty();
        events.append(&mut input.events);
        let counted = if dialog == Dialog::None { self.held.clone() } else { ONCE.into() };
        once(&mut events, &counted, down);
        let now = match dialog {
            Dialog::Closed(frames) => {
                if frames > 1 {
                    self.dialog = Dialog::Closed(frames - 1);
                }
                0
            }
            Dialog::Opened => 0,
            Dialog::Open(field) => this_frames(&events, ctx.memory(|m| m.has_focus(field))),
            Dialog::None if waited => this_frames(&events, false),
            Dialog::None => events.len(),
        };
        self.waiting = events.split_off(now);
        input.events = events;
        if !self.waiting.is_empty() {
            ctx.request_repaint();
        }
    }
}

fn this_frames(events: &[Event], typing: bool) -> usize {
    let click = events.iter().position(|e| matches!(e, Event::PointerButton { .. } | Event::AccessKitActionRequest(_)));
    let typed = events.iter().position(|e| matches!(e, Event::Key { pressed: true, .. } | Event::Text(_) | Event::Paste(_) | Event::Ime(_)));
    let events = &events[..click.zip(typed).map_or(events.len(), |(click, typed)| click.max(typed))];
    let Some(at) = events.iter().position(|e| has_its_own_frame(e, typing)) else { return events.len() };
    if events[..at].iter().any(|e| !matches!(e, Event::Key { pressed: false, .. })) {
        return at;
    }
    match &events[at..] {
        [Event::Key { key: Key::Space, .. }, Event::Text(_), ..] => at + 2,
        _ => at + 1,
    }
}

fn has_its_own_frame(e: &Event, typing: bool) -> bool {
    match e {
        Event::Key { key: Key::Tab | Key::Enter | Key::Escape, pressed: true, .. } => true,
        Event::Key { key: Key::Space | Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight, pressed: true, .. } => !typing,
        _ => false,
    }
}

fn once(events: &mut Vec<Event>, counted: &HashSet<Key>, mut down: HashSet<Key>) {
    widgets::drop_presses(events, |e| match e {
        Event::Key { key, pressed: true, .. } => !down.insert(*key) && counted.contains(key),
        Event::Key { key, .. } => {
            down.remove(key);
            false
        }
        Event::WindowFocused(false) => {
            down.clear();
            false
        }
        _ => false,
    });
}

#[derive(Default)]
struct DoubleClicks {
    drawn: Vec<egui::Id>,
    there: Vec<egui::Id>,
    last: Option<(f64, Pos2)>,
    spent: bool,
    dropped: Option<PointerButton>,
    waiting: Vec<Event>,
}

impl DoubleClicks {
    fn taken(&mut self, e: &Event, now: f64, by: &egui::InputOptions) -> bool {
        let Event::PointerButton { pos, button, pressed, .. } = e else { return false };
        if *pressed {
            let goes_on = self.last.is_some_and(|(at, from)| now - at < by.max_double_click_delay && from.distance(*pos) < by.max_click_dist);
            self.last = self.last.filter(|_| goes_on);
            self.spent &= goes_on;
            self.dropped = self.spent.then_some(*button);
            return self.spent;
        }
        let dropped = self.dropped.take_if(|of| of == button).is_some();
        if dropped {
            self.last = Some((now, *pos));
        }
        dropped
    }
}

impl egui::Plugin for DoubleClicks {
    fn debug_name(&self) -> &'static str {
        "archforge.double-clicks"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut RawInput) {
        let now = input.time.unwrap_or_else(|| ctx.input(|i| i.time) + f64::from(input.predicted_dt));
        let by = ctx.options(|o| o.input_options);
        let mut events = std::mem::take(&mut self.waiting);
        events.append(&mut input.events);
        let clicked = events.iter().position(|e| matches!(e, Event::PointerButton { pressed: false, .. }));
        let again = clicked.and_then(|from| {
            let pressed = |e: &Event| matches!(e, Event::PointerButton { pressed: true, .. });
            Some(from + events.get(from..)?.iter().position(pressed)?)
        });
        if let Some(again) = again {
            self.waiting = events.split_off(again);
            ctx.request_repaint();
        }
        events.retain(|e| !self.taken(e, now, &by));
        input.events = events;
    }

    fn on_begin_pass(&mut self, ui: &mut Ui) {
        let released = |e: &Event| if let Event::PointerButton { pos, pressed: false, .. } = e { Some(*pos) } else { None };
        let click = ui.input(|i| i.events.iter().rev().find_map(released).filter(|_| i.pointer.any_click()).map(|at| (i.time, at)));
        self.last = click.or(self.last);
    }

    fn on_end_pass(&mut self, _: &mut Ui) {
        let drawn = std::mem::take(&mut self.drawn);
        self.spent |= drawn != self.there;
        self.there = drawn;
    }
}

pub fn drawn(ctx: &egui::Context, id: egui::Id) {
    if let Some(clicks) = ctx.plugin_opt::<DoubleClicks>() {
        clicks.lock().drawn.push(id);
    }
}

pub fn install(ctx: &egui::Context) {
    ctx.add_plugin(OneByOne::default());
    ctx.add_plugin(DoubleClicks::default());
}

pub fn one_at_a_time(ctx: &egui::Context, field: Option<egui::Id>) {
    if let Some(keys) = ctx.plugin_opt::<OneByOne>() {
        let mut keys = keys.lock();
        keys.dialog = match field {
            Some(field) if keys.there => Dialog::Open(field),
            Some(_) => Dialog::Opened,
            None => Dialog::Closed(2),
        };
    }
}

pub fn walk(ui: &egui::Ui, stops: &[egui::Id]) {
    if !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return;
    }
    let Some(by) = take_step(ui, false) else { return };
    let focused = ui.memory(|m| m.focused());
    let from = stops.iter().position(|stop| Some(*stop) == focused).map_or(if by > 0 { -1 } else { 0 }, usize::cast_signed);
    let to = (from + by).rem_euclid(stops.len().cast_signed().max(1)).cast_unsigned();
    ui.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        if let Some(stop) = stops.get(to) {
            m.request_focus(*stop);
        }
    });
}

pub fn take_step(ui: &egui::Ui, list: bool) -> Option<isize> {
    let mut by = None;
    ui.input_mut(|i| {
        i.events.retain(|e| {
            let step = step(e, list);
            by = by.or(step);
            step.is_none()
        });
    });
    by
}

fn step(e: &egui::Event, list: bool) -> Option<isize> {
    use egui::Key;
    let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { return None };
    match key {
        Key::Tab if !modifiers.any() => Some(1),
        Key::Tab if modifiers.shift_only() => Some(-1),
        Key::ArrowDown if list => Some(1),
        Key::ArrowUp if list => Some(-1),
        _ => None,
    }
}

pub fn hold_keyboard(ui: &egui::Ui, id: egui::Id) {
    ui.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        if !m.has_focus(id) {
            m.request_focus(id);
        }
    });
}

pub fn frame(ui: &egui::Ui, p: &Palette, id: &str, window: Rect, size: Vec2, title: &str, line: &str) -> Rect {
    let dialog = card(ui, p, id, window, size, title);
    let drawn = ux::galley(ui.painter(), line, types::SMALL, p.text_secondary, Some((size.x - 40.0).max(0.0)));
    let at = Rect::from_min_size(dialog.min + vec2(20.0, LINE_AT), drawn.size());
    let said = widgets::name_text(ui.interact(at, widgets::egui_id(&format!("{id}.step")), Sense::hover()), line);
    if drawn.elided {
        said.on_hover_text(line);
    }
    ui.painter().galley(at.min, drawn, p.text_secondary.into());
    dialog
}

pub const LINE_AT: f32 = 46.0;

pub fn card(ui: &egui::Ui, p: &Palette, id: &str, window: Rect, size: Vec2, title: &str) -> Rect {
    let paint = ui.painter();
    let centre = window.center() - vec2(0.0, ((size.y - window.height()) / 2.0).max(0.0));
    let dialog = Rect::from_center_size(centre, size);
    ux::shadow(paint, dialog, 10.0, p.shadow);
    paint.rect_filled(dialog, 10.0, p.surface);
    paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    let set = ux::galley(paint, title, types::CARD_TITLE, p.text, Some((size.x - 40.0).max(0.0)));
    let (cut, drawn) = (set.elided, Rect::from_min_size(dialog.min + vec2(20.0, 20.0), set.size()));
    paint.galley(drawn.min, set, p.text.into());
    let heading = ui.interact(drawn, widgets::egui_id(&format!("{id}.title")), Sense::hover());
    heading.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Heading, true, title));
    if cut {
        heading.on_hover_text(title);
    }
    dialog
}
