use crate::widgets;
use egui::{Event, Key, RawInput};
use std::collections::HashSet;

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

pub(crate) fn install(ctx: &egui::Context) {
    ctx.add_plugin(OneByOne::default());
}

pub(crate) fn one_at_a_time(ctx: &egui::Context, field: Option<egui::Id>) {
    if let Some(keys) = ctx.plugin_opt::<OneByOne>() {
        let mut keys = keys.lock();
        keys.dialog = match field {
            Some(field) if keys.there => Dialog::Open(field),
            Some(_) => Dialog::Opened,
            None => Dialog::Closed(2),
        };
    }
}
