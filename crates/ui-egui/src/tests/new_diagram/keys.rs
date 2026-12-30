use super::*;
use crate::diagrams::{Field, Step};
use egui::{Event, ImeEvent, Key, Modifiers};

fn down(key: Key, modifiers: Modifiers) -> Vec<Event> {
    let mut events = vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
    match key {
        Key::Space => events.push(Event::Text(" ".into())),
        Key::X => events.push(Event::Text("x".into())),
        _ => {}
    }
    events
}

fn up(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers }
}

fn hold(h: &mut Harness<'static, Shell>, key: Key, frames: usize) {
    for _ in 0..frames {
        h.input_mut().events.extend(down(key, Modifiers::NONE));
        h.step();
    }
    h.input_mut().events.push(up(key, Modifiers::NONE));
    h.run();
}

fn shown(h: &Harness<'static, Shell>) -> bool {
    h.state().widgets().iter().any(|w| w.id == "workspace.new-diagram.notice")
}

fn at(h: &Harness<'static, Shell>) -> Option<(Step, Option<Field>, Option<archforge_mof::Uuid>)> {
    h.state().diagrams.new.as_ref().map(|n| (n.step, n.menu, n.of.element()))
}

fn open_list(kinds: &'static [&'static dyn crate::kinds::DiagramKind]) -> Harness<'static, Shell> {
    let mut h = with_packages(ThemeKind::Light, kinds, &["Sales", "Billing"]);
    to_details(&mut h);
    focus(&mut h, "workspace.new-diagram.schema");
    key(&mut h, Key::Space, Modifiers::NONE);
    assert_eq!(at(&h).map(|a| a.1), Some(Some(Field::Owner)));
    h
}

#[test]
fn a_held_key_does_what_one_press_does() {
    for frames in [1, 2, 5] {
        let mut h = open_list(APART_THEN_SKETCH);
        h.event(Event::Text("bill".into()));
        h.run();
        hold(&mut h, Key::Space, frames);
        assert_eq!(at(&h).map(|a| a.1), Some(Some(Field::Owner)), "{frames} frames");
        h.event(Event::Text("p".into()));
        h.run();
        assert_eq!(painted(&h).iter().filter(|t| *t == "Filter: bill p").count(), 1, "{frames} frames: {:?}", painted(&h));
        for held in [Key::Enter, Key::Space] {
            let mut h = open_list(OUTLINE_THEN_SKETCH);
            key(&mut h, Key::ArrowDown, Modifiers::NONE);
            hold(&mut h, held, frames);
            assert_eq!(at(&h), Some((Step::Details, None, owner_named(&h, "Billing"))), "{held:?} on a row, {frames} frames");
            assert_eq!(name(&h), "Billing", "{held:?} on a row, {frames} frames");
            hold(&mut h, held, frames);
            assert_eq!(at(&h).map(|a| a.1), Some(Some(Field::Owner)), "{held:?} on the field, {frames} frames");
        }
        let mut h = open_list(OUTLINE_THEN_SKETCH);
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

type Corrected = (&'static str, fn(&mut Harness<'static, Shell>));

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

type Pressed = (Key, Modifiers, usize);

struct Numbers(u64);

impl Numbers {
    fn under(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Add,
    AddByKey,
    Group,
    GroupByKey,
    Continue,
    EnterOnCards,
    DoubleClick,
}

const TO_CARDS: [Way; 2] = [Way::Add, Way::AddByKey];
const TO_DETAILS: [Way; 5] = [Way::Group, Way::GroupByKey, Way::Continue, Way::EnterOnCards, Way::DoubleClick];

#[derive(Debug, Clone, Copy)]
struct Start {
    typed_kind_first: bool,
    told_apart: bool,
    removed: bool,
    way: Way,
}

impl Start {
    fn ready(self) -> (Harness<'static, Shell>, Vec<Event>, bool) {
        let kinds = match (self.typed_kind_first, self.told_apart) {
            (true, false) => SKETCH_THEN_OUTLINE,
            (false, false) => OUTLINE_THEN_SKETCH,
            (true, true) => SKETCH_THEN_APART,
            (false, true) => APART_THEN_SKETCH,
        };
        let mut h = with_packages(ThemeKind::Light, kinds, &["Sales", "Xenon"]);
        let add = "workspace.tabs.add".to_string();
        let group = crate::diagrams::add_id(archforge_notations::fake::OUTLINE);
        let card = format!("workspace.new-diagram.type.{}", archforge_notations::fake::OUTLINE);
        let by_key = |key: Key| [down(key, Modifiers::NONE), vec![up(key, Modifiers::NONE)]].concat();
        if matches!(self.way, Way::Group | Way::GroupByKey) {
            h.state_mut().state.show_explorer(crate::state::Explorer::Diagrams);
            h.run();
        }
        let last = match self.way {
            Way::Add => a_click(&h, &add),
            Way::Group => a_click(&h, &group),
            Way::AddByKey => {
                focus(&mut h, &add);
                by_key(Key::Enter)
            }
            Way::GroupByKey => {
                focus(&mut h, &group);
                by_key(Key::Space)
            }
            Way::Continue | Way::EnterOnCards | Way::DoubleClick => {
                focus(&mut h, &add);
                enter(&mut h);
                let click = a_click(&h, &card);
                h.input_mut().events.extend(click.clone());
                h.step();
                match self.way {
                    Way::Continue => a_click(&h, "workspace.new-diagram.continue"),
                    Way::EnterOnCards => by_key(Key::Enter),
                    _ => click,
                }
            }
        };
        let there = h.state().diagrams.new.is_some();
        (h, last, there)
    }
}

fn a_click(h: &Harness<'static, Shell>, id: &str) -> Vec<Event> {
    let at = rect_of(h, id).center();
    let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    vec![Event::PointerMoved(at), button(true), button(false)]
}

type Left = (
    Option<(Step, &'static str, Option<&'static str>, String, crate::diagrams::Of, Option<Field>, bool)>,
    (Vec<String>, Vec<String>),
    Option<String>,
    Option<(Option<String>, Option<usize>)>,
);

fn presses(keys: &[Pressed]) -> Vec<Vec<Event>> {
    let one = |(key, modifiers, held): &Pressed| {
        let mut sent = vec![down(*key, *modifiers); *held];
        sent[held - 1].push(up(*key, *modifiers));
        sent
    };
    keys.iter().flat_map(one).collect()
}

fn left_by(start: Start, sent: &[Vec<Event>], frames: Option<&[usize]>) -> (Left, usize) {
    let (mut h, last, there) = start.ready();
    h.input_mut().events.extend(last);
    if frames.is_none() {
        h.run();
        let details = TO_DETAILS.contains(&start.way);
        assert_eq!(at(&h).map(|a| a.0), Some(if details { Step::Details } else { Step::Kind }), "{start:?}");
        assert_eq!(has_keyboard(&h, "workspace.new-diagram.name"), details, "{start:?}: whose the keyboard is");
    } else if start.removed {
        h.run();
    } else if !there {
        h.step();
    }
    if start.removed {
        let of = at(&h).unwrap().2.expect("an element is chosen").to_string();
        run_in(&mut h, "element.remove", serde_json::json!({ "ids": [of] }));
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
    let dialog = h.state().diagrams.new.as_ref().map(|n| (n.step, n.kind, n.ty, n.name.clone(), n.of.clone(), n.menu, shown(&h)));
    let on = h.ctx.memory(|m| m.focused()).map(|on| {
        let ids = h.state().widgets().iter().map(|w| w.id.clone()).collect::<Vec<_>>();
        ids.into_iter().find(|id| crate::widgets::egui_id(id) == on).unwrap_or_else(|| format!("{on:?}"))
    });
    let open = h.state().diagrams.new.as_ref().is_some_and(|n| n.menu.is_some());
    let list = open.then(|| (crate::testing::said(&h, "workspace.new-diagram.schema.filter").map(|s| s.0), reached(&h)));
    ((dialog, made(&h), on, list), took)
}

fn differs(start: Start, keys: &[Pressed], frames: &[usize]) -> Option<String> {
    let sent = presses(keys);
    let (slow, took) = left_by(start, &sent, None);
    let (fast, _) = left_by(start, &sent[..took], Some(frames));
    (slow != fast).then(|| format!("one by one: {slow:?}\n     at once: {fast:?}"))
}

fn keys_at_random(first: u64, rounds: u64) {
    for seed in first..first + rounds {
        let mut n = Numbers(seed);
        let ways: &[Way] = if n.under(2) == 0 { &TO_DETAILS } else { &TO_CARDS };
        let start = Start {
            typed_kind_first: n.under(2) == 0,
            told_apart: n.under(2) == 0,
            removed: n.under(3) == 0,
            way: ways[n.under(ways.len() as u64) as usize],
        };
        let mut keys: Vec<Pressed> = (0..2 + n.under(7))
            .map(|_| {
                let key = match n.under(20) {
                    0..=3 => (Key::Tab, Modifiers::NONE),
                    4 | 5 => (Key::Tab, Modifiers::SHIFT),
                    6..=8 => (Key::Enter, Modifiers::NONE),
                    9 | 10 => (Key::Space, Modifiers::NONE),
                    11 => (Key::ArrowDown, Modifiers::NONE),
                    12 => (Key::ArrowUp, Modifiers::NONE),
                    13 => (Key::ArrowRight, Modifiers::NONE),
                    14 => (Key::ArrowLeft, Modifiers::NONE),
                    15 | 16 => (Key::X, Modifiers::NONE),
                    17 | 18 => (Key::Backspace, Modifiers::NONE),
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

fn known_runs(told_apart: bool) {
    use Key::{ArrowDown, ArrowLeft, ArrowRight, Backspace, Enter, Escape, Space, Tab, X};
    let runs: [(bool, &[Key]); 15] = [
        (true, &[Space, X, X, Enter]),
        (true, &[Tab, Space, ArrowDown, ArrowDown, Enter]),
        (true, &[Tab, Enter, Tab, Escape, Enter]),
        (true, &[Tab, Space, X, Enter, Tab, Enter]),
        (true, &[Tab, Enter, X, Space, X, Enter, Escape, X]),
        (true, &[Tab, Space, Backspace, X, X, Backspace, Enter]),
        (true, &[X, Backspace, Backspace, X, Enter]),
        (true, &[ArrowRight, Tab, ArrowRight, Tab, Enter, ArrowDown, Tab]),
        (true, &[Tab, Tab, Space, ArrowRight, Enter]),
        (false, &[ArrowRight, Enter, Tab]),
        (false, &[Enter, Space, ArrowLeft, ArrowLeft, Space]),
        (false, &[Enter, Enter, ArrowLeft, Space, Enter]),
        (false, &[Tab, Enter, Tab, Tab, Tab, Enter]),
        (true, &[Tab, Space, Escape, Escape, Tab]),
        (false, &[Escape, Enter]),
    ];
    for (details, run) in runs {
        let keys: Vec<Pressed> = run.iter().map(|key| (*key, Modifiers::NONE, 1)).collect();
        for way in if details { &TO_DETAILS[..] } else { &TO_CARDS } {
            for typed_kind_first in [false, true] {
                for (frames, removed) in [(&[usize::MAX][..], false), (&[1], false), (&[2, 1], false), (&[usize::MAX], true)] {
                    let start = Start { typed_kind_first, told_apart, removed, way: *way };
                    assert_eq!(differs(start, &keys, frames), None, "{run:?} from {start:?}, {frames:?}");
                }
            }
        }
    }
}

#[test]
fn keys_in_one_frame_end_as_one_by_one() {
    known_runs(false);
}

#[test]
fn keys_in_one_frame_in_a_list_typed_into() {
    known_runs(true);
}

#[test]
fn keys_in_one_frame_at_random() {
    keys_at_random(991, 80);
}

#[test]
fn a_click_and_what_is_typed_keep_their_order_in_one_frame() {
    let typed = |text: &str| text.chars().map(|c| Event::Text(c.into())).collect::<Vec<_>>();
    for typed_kind_first in [false, true] {
        let (mut h, click, _) = Start { typed_kind_first, told_apart: false, removed: false, way: Way::Continue }.ready();
        h.input_mut().events.extend([click, typed(" of")].concat());
        h.step();
        h.input_mut().events.extend(typed(" 2"));
        h.run();
        assert_eq!((at(&h).map(|a| a.0), name(&h)), (Some(Step::Details), "Sales of 2".into()));
        let click = a_click(&h, "workspace.new-diagram.create");
        h.input_mut().events.extend([typed("7"), click].concat());
        h.run();
        assert_eq!((at(&h), made(&h)), (None, names(&["Sales", "Xenon"], &["Sales of 27"])));
    }
}

#[test]
#[ignore = "a long run"]
fn long_run_new_diagram_keys() {
    let given = |name: &str, or: u64| std::env::var(name).map_or(or, |s| s.parse().unwrap());
    keys_at_random(given("LONG_SEED", 991), given("LONG_ROUNDS", 5000));
}
