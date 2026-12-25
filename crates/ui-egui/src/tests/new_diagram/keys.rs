//! The two rules of New diagram's keys and the rule of its refusals (AR-991): keys that come in one
//! frame end as the same keys pressed one by one, a key held down counts once, and a refusal stands
//! for the name and the context it was given for, however either comes to be another.

use super::*;
use crate::diagrams::{Field, Step};
use egui::{Event, ImeEvent, Key, Modifiers};

/// A press of `key` as the window sends it: the key and, for Space, what it types.
fn down(key: Key, modifiers: Modifiers) -> Vec<Event> {
    let mut events = vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
    if key == Key::Space {
        events.push(Event::Text(" ".into()));
    }
    events
}

/// `key` let go.
fn up(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }
}

/// `key` held down over `frames` frames, let go, and the window left to settle.
fn hold(h: &mut Harness<'static, Shell>, key: Key, frames: usize) {
    for _ in 0..frames {
        h.input_mut().events.extend(down(key, Modifiers::NONE));
        h.step();
    }
    h.input_mut().events.push(up(key, Modifiers::NONE));
    h.run();
}

/// The refusal the dialog shows, from what is drawn of it.
fn shown(h: &Harness<'static, Shell>) -> bool {
    h.state().widgets().iter().any(|w| w.id == "workspace.new-diagram.notice")
}

/// Where the open dialog is: its step, the open list and what the diagram is of.
fn at(h: &Harness<'static, Shell>) -> Option<(Step, Option<Field>, Option<archforge_mof::Uuid>)> {
    h.state().diagrams.new.as_ref().map(|n| (n.step, n.menu, n.owner))
}

/// The dialog at the details of an outline, with its list of packages open and the keyboard on the
/// field, as Space opens it.
fn open_list() -> Harness<'static, Shell> {
    let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales", "Billing"]);
    to_details(&mut h);
    focus(&mut h, "workspace.new-diagram.schema");
    key(&mut h, Key::Space, Modifiers::NONE);
    assert_eq!(at(&h).map(|a| a.1), Some(Some(Field::Owner)));
    h
}

/// A key held down does what one press of it does, whatever has the keyboard once it has acted: Enter
/// or Space on a row of the list picks it and does not open the list again, on the list's field opens
/// it and does not shut it, and Escape in the open list closes the list and not the dialog with it.
#[test]
fn a_held_key_does_what_one_press_does() {
    for frames in [1, 2, 5] {
        for held in [Key::Enter, Key::Space] {
            let mut h = open_list();
            focus(&mut h, "workspace.new-diagram.schema.1");
            hold(&mut h, held, frames);
            assert_eq!(at(&h), Some((Step::Details, None, owner_named(&h, "Billing"))), "{held:?} on a row, {frames} frames");
            assert_eq!(name(&h), "Billing", "{held:?} on a row, {frames} frames");
            hold(&mut h, held, frames);
            assert_eq!(at(&h).map(|a| a.1), Some(Some(Field::Owner)), "{held:?} on the field, {frames} frames");
        }
        let mut h = open_list();
        type_name(&mut h, "Goals");
        focus(&mut h, "workspace.new-diagram.schema");
        key(&mut h, Key::Space, Modifiers::NONE);
        hold(&mut h, Key::Escape, frames);
        assert_eq!(at(&h).map(|a| (a.0, a.1)), Some((Step::Details, None)), "Escape in the list, {frames} frames");
        assert_eq!(name(&h), "Goals", "the typed name is not lost");
        hold(&mut h, Key::Escape, frames);
        assert_eq!(at(&h), None, "the next press closes the dialog");
    }
}

/// A key held down as it closes the dialog does nothing in the window behind, where the + that opened
/// the dialog has the keyboard again: Enter or Space on Cancel, Escape anywhere. Pressed anew, Enter
/// opens the dialog from there.
#[test]
fn a_key_held_as_the_dialog_closes_opens_it_no_more() {
    for (on, held) in [("cancel", Key::Enter), ("cancel", Key::Space), ("continue", Key::Escape)] {
        let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
        focus(&mut h, "workspace.tabs.add");
        enter(&mut h);
        focus(&mut h, &format!("workspace.new-diagram.{on}"));
        hold(&mut h, held, 8);
        assert_eq!(at(&h), None, "{held:?} on {on}");
        assert!(has_keyboard(&h, "workspace.tabs.add"), "{held:?} on {on}");
        enter(&mut h);
        assert_eq!(at(&h).map(|a| a.0), Some(Step::Kind), "{held:?} on {on}: pressed anew");
    }
}

/// Space held on a control that leads to the details types nothing into the name there: on a group's
/// +, which opens the dialog at them, and on Continue. The name is still the one suggested, and
/// follows the package chosen next. In the name itself it types one space.
#[test]
fn a_held_space_types_nothing_into_the_name_it_leads_to() {
    for from_group in [true, false] {
        let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales", "Billing"]);
        if from_group {
            h.state_mut().state.show_explorer(crate::state::Explorer::Diagrams);
            h.run();
            focus(&mut h, &crate::diagrams::add_id(archforge_notations::fake::OUTLINE));
        } else {
            click_id(&mut h, "workspace.tabs.add");
            focus(&mut h, "workspace.new-diagram.continue");
        }
        hold(&mut h, Key::Space, 6);
        assert_eq!(at(&h).map(|a| a.0), Some(Step::Details), "from a group: {from_group}");
        assert_eq!(name(&h), "Sales", "from a group: {from_group}");
        pick_owner(&mut h, 1);
        assert_eq!(name(&h), "Billing", "from a group: {from_group}: it still follows");
        focus(&mut h, "workspace.new-diagram.name");
        key(&mut h, Key::End, Modifiers::NONE);
        hold(&mut h, Key::Space, 6);
        assert_eq!(name(&h), "Billing ", "from a group: {from_group}");
    }
}

/// The ways a refused name is made another.
type Corrected = (&'static str, fn(&mut Harness<'static, Shell>));

/// A refusal is shown while the name and the context refused are the dialog's, and at no other time:
/// it goes when the name is typed, pasted or composed with an input method, when another context is
/// chosen, and with Back; it stays over a key or a space that leaves the name as it was; and
/// the refused name, there again, is refused again.
#[test]
fn a_refusal_stands_for_the_name_and_the_context_refused() {
    let compose = |text: &str| Event::Ime(ImeEvent::Preedit { text: text.into(), active_range_chars: None });
    let ways: [Corrected; 6] = [
        ("typed", |h| h.event(Event::Text("2".into()))),
        ("pasted", |h| h.event(Event::Paste("2".into()))),
        ("composed", |h| {
            h.event(Event::Ime(ImeEvent::Preedit { text: "é".into(), active_range_chars: None }));
            h.event(Event::Ime(ImeEvent::Commit("é".into())));
        }),
        ("another context", |h| pick_owner(h, 0)),
        ("another context and back to another name", |h| {
            pick_owner(h, 0);
            type_name(h, "Goals");
            pick_owner(h, 1);
        }),
        ("Back and on again", |h| {
            click_id(h, "workspace.new-diagram.back");
            click_id(h, "workspace.new-diagram.continue");
            assert_eq!(at(h).map(|a| a.0), Some(Step::Details));
        }),
    ];
    for typed in ["", "Sales"] {
        for (how, correct) in ways {
            let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
            to_details(&mut h);
            pick_owner(&mut h, 1);
            type_name(&mut h, typed);
            enter(&mut h);
            let at = format!("{typed:?}, {how}");
            assert!(shown(&h), "{at}: refused");
            key(&mut h, Key::End, Modifiers::NONE);
            h.event(Event::Text(" ".into()));
            h.run();
            assert!(shown(&h), "{at}: a space at its end names nothing else");
            key(&mut h, Key::Backspace, Modifiers::NONE);
            correct(&mut h);
            h.run();
            assert!(!shown(&h), "{at}: {:?}", name(&h));
        }
        // The refused name again, by whichever way.
        let mut h = with_packages(ThemeKind::Light, OUTLINE_THEN_SKETCH, &["Sales"]);
        to_details(&mut h);
        pick_owner(&mut h, 1);
        type_name(&mut h, typed);
        enter(&mut h);
        h.event(compose("é"));
        h.run();
        assert!(!shown(&h), "{typed:?}: while it is composed");
        h.event(compose(""));
        h.run();
        assert!(shown(&h), "{typed:?}: the composition called off");
        type_name(&mut h, "Goals");
        assert!(!shown(&h), "{typed:?}");
        type_name(&mut h, typed);
        assert!(shown(&h), "{typed:?}: refused still");
    }
}

/// A key of a run: which, with what held, and for how many frames it is held down.
type Pressed = (Key, Modifiers, usize);

/// Numbers that look random, the same for the same seed.
struct Numbers(u64);

impl Numbers {
    /// The next of them under `n`.
    fn under(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

/// Where a run of keys starts: the kinds, and whether the dialog is at its cards or its details.
#[derive(Debug, Clone, Copy)]
struct Start {
    typed_kind_first: bool,
    details: bool,
}

/// What a run of keys leaves: the dialog, what is made and what has the keyboard.
type Left = (
    Option<(Step, &'static str, Option<&'static str>, String, Option<archforge_mof::Uuid>, Option<Field>, bool)>,
    (Vec<String>, Vec<String>),
    Option<String>,
);

/// What each press of `keys` sends, those a key held down repeats among them.
fn presses(keys: &[Pressed]) -> Vec<Vec<Event>> {
    let one = |(key, modifiers, held): &Pressed| {
        let mut sent = vec![down(*key, *modifiers); *held];
        sent[held - 1].push(up(*key, *modifiers));
        sent
    };
    keys.iter().flat_map(one).collect()
}

/// `sent` from `start`: `frames` says how many presses come in each frame, over and over; with none of
/// it the window settles after each, up to the first press after the dialog closed, since from there on
/// the window behind has the keys, with its own ways. What it leaves, and how many presses it took.
fn left_by(start: Start, sent: &[Vec<Event>], frames: Option<&[usize]>) -> (Left, usize) {
    let kinds = if start.typed_kind_first { SKETCH_THEN_OUTLINE } else { OUTLINE_THEN_SKETCH };
    let mut h = with_packages(ThemeKind::Light, kinds, &["Sales", "Billing"]);
    if start.details {
        on_to_details(&mut h);
    } else {
        click_id(&mut h, "workspace.tabs.add");
    }
    let mut took = 0;
    let mut sizes = frames.unwrap_or(&[1]).iter().cycle();
    while took < sent.len() {
        let next = took.saturating_add(*sizes.next().unwrap()).min(sent.len());
        let closed = h.state().diagrams.new.is_none();
        h.input_mut().events.extend(sent[took..next].concat());
        took = next;
        if frames.is_some() {
            h.step();
            continue;
        }
        h.run();
        if closed {
            break;
        }
    }
    h.run();
    let dialog = h.state().diagrams.new.as_ref().map(|n| (n.step, n.kind, n.ty, n.name.clone(), n.owner, n.menu, shown(&h)));
    let on = h.ctx.memory(|m| m.focused()).map(|on| {
        let ids = h.state().widgets().iter().map(|w| w.id.clone()).collect::<Vec<_>>();
        ids.into_iter().find(|id| crate::widgets::egui_id(id) == on).unwrap_or_else(|| format!("{on:?}"))
    });
    ((dialog, made(&h), on), took)
}

/// How `keys` from `start` end otherwise with the frames `frames` than one by one, in words; none when
/// they end the same.
fn differs(start: Start, keys: &[Pressed], frames: &[usize]) -> Option<String> {
    let sent = presses(keys);
    let (slow, took) = left_by(start, &sent, None);
    let (fast, _) = left_by(start, &sent[..took], Some(frames));
    (slow != fast).then(|| format!("one by one: {slow:?}\n     at once: {fast:?}"))
}

/// Tries `rounds` runs of keys at random, from the seed `first` on, a seed for each: from the cards or
/// the details, the keys of the dialog, some of them held, all in one frame or spread over frames that
/// never let the window settle. Each must end as the same keys pressed one by one, with the window
/// settled after each. One that does not is made as short as it still differs, and said with its seed.
fn keys_at_random(first: u64, rounds: u64) {
    for seed in first..first + rounds {
        let mut n = Numbers(seed);
        let start = Start { typed_kind_first: n.under(2) == 0, details: n.under(2) == 0 };
        let mut keys: Vec<Pressed> = (0..2 + n.under(7))
            .map(|_| {
                let key = match n.under(16) {
                    0..=3 => (Key::Tab, Modifiers::NONE),
                    4 | 5 => (Key::Tab, Modifiers::SHIFT),
                    6..=8 => (Key::Enter, Modifiers::NONE),
                    9 | 10 => (Key::Space, Modifiers::NONE),
                    11 => (Key::ArrowDown, Modifiers::NONE),
                    12 => (Key::ArrowUp, Modifiers::NONE),
                    13 => (Key::ArrowRight, Modifiers::NONE),
                    14 => (Key::ArrowLeft, Modifiers::NONE),
                    _ => (Key::Escape, Modifiers::NONE),
                };
                (key.0, key.1, if n.under(5) == 0 { 3 } else { 1 })
            })
            .collect();
        let frames: Vec<usize> = if n.under(2) == 0 { vec![usize::MAX] } else { (0..4).map(|_| 1 + n.under(3) as usize).collect() };
        if differs(start, &keys, &frames).is_none() {
            continue;
        }
        let shorter =
            |keys: &[Pressed]| (0..keys.len()).map(|i| [&keys[..i], &keys[i + 1..]].concat()).find(|k| differs(start, k, &frames).is_some());
        while let Some(fewer) = shorter(&keys) {
            keys = fewer;
        }
        let how = differs(start, &keys, &frames).unwrap_or_default();
        panic!("seed {seed}: {start:?}, {keys:?} in frames of {frames:?}\n  {how}\nagain with LONG_SEED={seed} LONG_ROUNDS=1");
    }
}

/// Keys that come in one frame, as quick typing does over a slow one, end as the same keys pressed one
/// by one: runs that once ended otherwise, and some at random.
#[test]
fn keys_in_one_frame_end_as_one_by_one() {
    use Key::{ArrowDown, ArrowLeft, ArrowRight, Enter, Escape, Space, Tab};
    let runs: [(bool, &[Key]); 10] = [
        // The list opened, walked and a row picked.
        (true, &[Tab, Space, ArrowDown, ArrowDown, Enter]),
        (true, &[Tab, Enter, Tab, Escape, Enter]),
        // Back, whose own control the cards do not have, and an arrow there.
        (true, &[ArrowRight, Tab, ArrowRight, Tab, Enter, ArrowDown, Tab]),
        (true, &[Tab, Tab, Space, ArrowRight, Enter]),
        // From the cards on to the name, and what goes there.
        (false, &[ArrowRight, Enter, Tab]),
        (false, &[Enter, Space, ArrowLeft, ArrowLeft, Space]),
        (false, &[Enter, Enter, ArrowLeft, Space, Enter]),
        (false, &[Tab, Enter, Tab, Tab, Tab, Enter]),
        // Out of the dialog, and a key for the window behind.
        (true, &[Tab, Space, Escape, Escape, Tab]),
        (false, &[Escape, Enter]),
    ];
    for (details, run) in runs {
        for typed_kind_first in [false, true] {
            let keys: Vec<Pressed> = run.iter().map(|key| (*key, Modifiers::NONE, 1)).collect();
            for frames in [&[usize::MAX][..], &[1], &[2, 1]] {
                let how = differs(Start { typed_kind_first, details }, &keys, frames);
                assert_eq!(how, None, "{run:?} from the details: {details}, a kind with types first: {typed_kind_first}, {frames:?}");
            }
        }
    }
    keys_at_random(991, 60);
}

/// The same with many more runs, and others every day.
#[test]
#[ignore = "a long run"]
fn long_run_new_diagram_keys() {
    let given = |name: &str, or: u64| std::env::var(name).map_or(or, |s| s.parse().unwrap());
    keys_at_random(given("LONG_SEED", 991), given("LONG_ROUNDS", 5000));
}
