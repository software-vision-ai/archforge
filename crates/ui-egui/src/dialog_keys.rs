//! One key at a time, for a dialog whose controls hand the keyboard on (AR-991). Quick typing over a
//! slow frame puts several keys into one frame, and each control reads that frame's keys for itself:
//! which of them an Enter after a Tab was meant for could then only be guessed. So the keys wait here,
//! before the toolkit takes the keyboard anywhere for them, and reach the dialog a key a frame, in the
//! order they came, as if each had been pressed once the one before it was done. Enter, Space and
//! Escape held down count once, so that what a press has led to is not pressed too, be it in the
//! dialog or, once a press has closed it, in the window behind.

use crate::widgets;
use egui::{Event, Key, RawInput};
use std::collections::HashSet;

/// The keys that count once however long they are held down: each presses a control or leaves.
const ONCE: [Key; 3] = [Key::Enter, Key::Space, Key::Escape];

/// What the last frame drew of a dialog that takes its keys one at a time.
#[derive(Default, Clone, Copy, PartialEq)]
enum Dialog {
    #[default]
    None,
    /// The dialog, for the first time. The window behind has a frame to finish in, as a field there
    /// saves what was typed in it once it has lost the keyboard, before a key changes anything here.
    Opened,
    /// The dialog, with its text field.
    Open(egui::Id),
    /// The dialog has closed, and the window behind takes its keys again only so many frames later.
    Closed(u8),
}

/// Holds a frame's keys back until it is their turn.
#[derive(Default)]
struct OneByOne {
    dialog: Dialog,
    /// Whether the frame before drew the dialog too.
    there: bool,
    /// What came with a key or after it, in order, for the frames to come.
    waiting: Vec<Event>,
    /// Those of [`ONCE`] held down since the dialog was there.
    held: HashSet<Key>,
}

impl egui::Plugin for OneByOne {
    /// The hook's name, for the toolkit's profiling.
    fn debug_name(&self) -> &'static str {
        "archforge.dialog-keys"
    }

    /// Runs before the toolkit or anything drawn reads the frame's events. Everything keeps its place
    /// behind the key it came after, the pointer too, so that nothing overtakes it.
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

/// How many of `events` are this frame's: those before the first key that has a frame of its own, or
/// that key, with the space it types, once nothing but keys let go comes before it. Nor is a click, by the
/// mouse or a screen reader, in one frame with what is typed: it may lead on, and what is typed after it
/// is for what it leads to; and it takes the keyboard from a field, which has what was typed before it.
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

/// Whether `e` presses a control, takes the keyboard to another or leaves, so that what comes with it
/// is for what it leads to. While the dialog's field has the keyboard, `typing`, Space and the arrows
/// are its text's, as every letter is.
fn has_its_own_frame(e: &Event, typing: bool) -> bool {
    match e {
        Event::Key { key: Key::Tab | Key::Enter | Key::Escape, pressed: true, .. } => true,
        Event::Key { key: Key::Space | Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight, pressed: true, .. } => !typing,
        _ => false,
    }
}

/// Takes out of `events` what the keys of `counted` repeat while they are held down, `down` being the
/// keys held as `events` begin. The toolkit says what repeats only once it has read them.
fn once(events: &mut Vec<Event>, counted: &HashSet<Key>, mut down: HashSet<Key>) {
    widgets::drop_presses(events, |e| match e {
        Event::Key { key, pressed: true, .. } => !down.insert(*key) && counted.contains(key),
        Event::Key { key, .. } => {
            down.remove(key);
            false
        }
        // The toolkit forgets the keys held then, as nothing says when they are let go.
        Event::WindowFocused(false) => {
            down.clear();
            false
        }
        _ => false,
    });
}

/// Registers the hook; later calls are ignored.
pub(crate) fn install(ctx: &egui::Context) {
    ctx.add_plugin(OneByOne::default());
}

/// Gives the dialog the next frame's keys one at a time. Called in every frame that draws the dialog
/// with the keyboard its own, once it is drawn: with its text field, or none as it has just closed.
pub(crate) fn one_at_a_time(ctx: &egui::Context, field: Option<egui::Id>) {
    if let Some(keys) = ctx.plugin_opt::<OneByOne>() {
        let mut keys = keys.lock();
        keys.dialog = match field {
            Some(field) if keys.there => Dialog::Open(field),
            Some(_) => Dialog::Opened,
            // In the first frame after it the toolkit still keeps the keyboard from what the dialog
            // covered, and in the second it learns of the control Shift+Tab goes to, the last one there.
            None => Dialog::Closed(2),
        };
    }
}
