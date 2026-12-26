//! What a new diagram is of is changed by an agent while the dialog is open: removed, it is asked for
//! anew and never swapped for another (AR-993); renamed or moved, it stays chosen under its new name.
//! For an outline that asks ([`OUTLINE_APART`]); every other kind takes a new one, as it did.

use super::list::{OF, active, desks, field, list_open, rows, typed};
use super::*;
use crate::diagrams::{Of, Step};
use egui::{Key, Modifiers};

const CREATE: &str = "workspace.new-diagram.create";
const LARGE: egui::Vec2 = egui::vec2(1600.0, 1000.0);

/// The rows [`desks`] offers, from the top: each with what it is called once it is gone. Desk and Billing
/// are two each, so theirs is all their row says.
const DESKS: [(usize, &str, &str); 4] =
    [(0, "Sales", "Sales"), (1, "Desk", "Sales › Desk · Class"), (2, "Billing", "Sales › Billing · Class"), (4, "Desk", "Billing › Desk · Class")];

/// The dialog's details with the row `n` of [`desks`] chosen.
fn chosen(n: usize) -> Harness<'static, Shell> {
    let mut h = desks(APART_THEN_SKETCH, LARGE);
    to_details(&mut h);
    pick_owner(&mut h, n);
    h
}

/// An agent removes the element the diagram is of. The dialog has not been drawn since.
fn remove_chosen(h: &mut Harness<'static, Shell>) {
    let of = h.state().diagrams.new.as_ref().unwrap().of.element().expect("an element is chosen").to_string();
    run_in(h, "element.remove", serde_json::json!({ "ids": [of] }));
}

/// What the dialog says about Create, from what is drawn.
fn notice(h: &Harness<'static, Shell>) -> Option<String> {
    crate::testing::said(h, "workspace.new-diagram.notice").map(|said| said.0)
}

fn removed(called: &str) -> Option<String> {
    Some(format!("{called} was removed. Choose another context."))
}

/// The packages and the diagrams, and where the session is, which nothing made leaves as it was.
fn untouched(h: &Harness<'static, Shell>) -> (Vec<String>, Vec<String>, String) {
    let (packages, diagrams) = made(h);
    (packages, diagrams, format!("{:?}", h.state().session.as_ref().unwrap().token()))
}

/// The diagram that opened, by its name, and what it is of.
fn opened(h: &Harness<'static, Shell>) -> (String, archforge_mof::Uuid) {
    let store = h.state().session.as_ref().unwrap().doc();
    let open = store.by_uuid(h.state().canvas.active.expect("it opens")).unwrap();
    let of = store.get(open, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().unwrap();
    (crate::diagrams::diagram_name(store, open), store.uuid(of).unwrap())
}

/// Whichever element was chosen, whether its name was typed over and whatever the dialog was doing, its
/// removal leaves the name, says what was removed and chooses nothing. Create, by the button and by
/// Enter, makes nothing then and gives the keyboard to the field that asks.
#[test]
fn a_context_removed_is_named_and_nothing_is_made_until_another_is_chosen() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum While {
        Shown,
        OnTheCards,
        ListOpen,
        Filtered,
    }
    for (n, suggested, called) in DESKS {
        for by_hand in [false, true] {
            for during in [While::Shown, While::OnTheCards, While::ListOpen, While::Filtered] {
                let at = format!("{called}, typed: {by_hand}, {during:?}");
                let mut h = chosen(n);
                if by_hand {
                    type_name(&mut h, "Goals");
                }
                match during {
                    While::Shown => {}
                    While::OnTheCards => click_id(&mut h, "workspace.new-diagram.back"),
                    While::ListOpen | While::Filtered => click_id(&mut h, OF),
                }
                if during == While::Filtered {
                    typed(&mut h, "desk");
                }
                let listed = rows(&h);
                remove_chosen(&mut h);
                h.run();
                match during {
                    While::Shown => {}
                    While::OnTheCards => {
                        assert_eq!(h.state().diagrams.new.as_ref().map(|new| new.step), Some(Step::Kind), "{at}");
                        click_id(&mut h, "workspace.new-diagram.continue");
                    }
                    While::ListOpen | While::Filtered => {
                        assert!(list_open(&h), "{at}: the list stays");
                        assert_eq!(listed.len(), if during == While::Filtered { 2 } else { 6 }, "{at}: {listed:?}");
                        // Sales takes along the two in it, whose rows begin with its name.
                        let left: Vec<String> = listed.into_iter().filter(|row| !row.starts_with(called)).collect();
                        assert_eq!(rows(&h), left, "{at}: narrowed as it was");
                        key(&mut h, Key::Escape, Modifiers::NONE);
                    }
                }
                let name_is = if by_hand { "Goals" } else { suggested };
                let before = untouched(&h);
                for by_enter in [true, false] {
                    let said = (name(&h), field(&h), notice(&h));
                    assert_eq!(said, (name_is.to_string(), "Choose a context".to_string(), removed(called)), "{at}");
                    assert_eq!(painted_times(&h, "Choose a context"), 1, "{at}");
                    if by_enter {
                        focus(&mut h, "workspace.new-diagram.name");
                        enter(&mut h);
                    } else {
                        click_id(&mut h, CREATE);
                    }
                    assert!(h.state().diagrams.new.is_some() && untouched(&h) == before, "{at}, by Enter: {by_enter}");
                    assert!(has_keyboard(&h, OF) && !list_open(&h), "{at}, by Enter: {by_enter}");
                }
                key(&mut h, Key::Escape, Modifiers::NONE);
                assert!(h.state().diagrams.new.is_none() && untouched(&h) == before, "{at}: Escape closes it");
            }
        }
    }
}

/// The element is removed after the dialog last looked, so the dialog shows it still as the person asks for
/// Create. By the button and by Enter it learns of that in the frames the tests draw on the way, before
/// Create; asked for with no frame at all in between, Create itself looks once more.
#[test]
fn a_context_removed_right_before_create_makes_nothing() {
    for (n, suggested, called) in DESKS {
        for by in ["button", "enter", "at once"] {
            let mut h = chosen(n);
            focus(&mut h, "workspace.new-diagram.name");
            remove_chosen(&mut h);
            let before = untouched(&h);
            assert_eq!(h.state().diagrams.new.as_ref().unwrap().refusal(), None, "{called} by {by}: it has not noticed");
            match by {
                "button" => click_id(&mut h, CREATE),
                "enter" => enter(&mut h),
                _ => {
                    let ctx = h.ctx.clone();
                    crate::diagrams::create(h.state_mut(), &ctx);
                    assert_eq!(untouched(&h), before, "{called}");
                    let why = h.state().diagrams.new.as_ref().unwrap().refusal().map(str::to_string);
                    assert_eq!(why, removed(called), "{called}: not the engine's words for an element it does not find");
                    h.run();
                }
            }
            assert_eq!(untouched(&h), before, "{called} by {by}");
            assert_eq!((name(&h).as_str(), field(&h).as_str(), notice(&h)), (suggested, "Choose a context", removed(called)), "{called} by {by}");
        }
    }
}

/// While nothing is chosen the list opens with no row marked, so Enter picks none; the arrows go in from
/// either end. The one picked takes the message away and gives its name, unless a name was typed, and
/// Create makes the diagram of it, by the button and by Enter, in one undo step.
#[test]
fn another_context_chosen_is_what_the_diagram_is_of() {
    for (by_hand, by_enter) in [(false, false), (true, true)] {
        let mut h = chosen(1);
        if by_hand {
            type_name(&mut h, "Goals");
        }
        remove_chosen(&mut h);
        h.run();
        focus(&mut h, OF);
        enter(&mut h);
        assert_eq!((list_open(&h), active(&h), rows(&h).len()), (true, None, 5));
        enter(&mut h);
        assert!(list_open(&h) && notice(&h).is_some(), "nothing is picked");
        key(&mut h, Key::ArrowUp, Modifiers::NONE);
        assert_eq!(active(&h).as_deref(), Some("New package"));
        key(&mut h, Key::ArrowUp, Modifiers::NONE);
        assert_eq!(active(&h).as_deref(), Some("Billing › Desk · Class"));
        enter(&mut h);
        let name_is = if by_hand { "Goals" } else { "Desk" };
        assert_eq!((name(&h).as_str(), field(&h).as_str(), notice(&h)), (name_is, "Desk · Class", None));
        let of = h.state().diagrams.new.as_ref().unwrap().of.element().unwrap();
        if by_enter {
            focus(&mut h, "workspace.new-diagram.name");
            enter(&mut h);
        } else {
            click_id(&mut h, CREATE);
        }
        assert!(h.state().diagrams.new.is_none());
        assert_eq!(opened(&h), (name_is.to_string(), of));
        let after = made(&h);
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(made(&h), names(&["Sales", "Billing"], &[]));
        h.state_mut().session.as_mut().unwrap().redo().unwrap();
        h.run();
        assert_eq!(made(&h), after);
    }
}

/// A second one removed is asked for again, by its own name. One brought back by an undo is not chosen by
/// that: the dialog asks still, and offers it.
#[test]
fn a_second_removal_asks_again_and_an_undo_chooses_nothing() {
    let mut h = chosen(1);
    let first = h.state().diagrams.new.as_ref().unwrap().of.element();
    remove_chosen(&mut h);
    h.run();
    pick_owner(&mut h, 1);
    assert_eq!((field(&h).as_str(), notice(&h)), ("Billing · Class", None));
    remove_chosen(&mut h);
    h.run();
    let asks = |h: &Harness<'static, Shell>| (name(h), field(h), notice(h));
    let second = ("Billing".to_string(), "Choose a context".to_string(), removed("Sales › Billing · Class"));
    assert_eq!(asks(&h), second);
    for _ in 0..2 {
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(asks(&h), second, "an undo chooses nothing");
    }
    pick_owner(&mut h, 1);
    assert_eq!((name(&h).as_str(), field(&h).as_str(), notice(&h)), ("Desk", "Desk · Class · Sales", None));
    assert_eq!(h.state().diagrams.new.as_ref().unwrap().of.element(), first, "the one brought back");
}

/// Another kind chosen on the cards picks what it is of anew, as it always does; the same card does not.
#[test]
fn the_kind_chosen_again_asks_still_and_another_kind_does_not() {
    let mut h = chosen(1);
    remove_chosen(&mut h);
    h.run();
    click_id(&mut h, "workspace.new-diagram.back");
    let card = |kind: &str| format!("workspace.new-diagram.type.{kind}");
    click_id(&mut h, &card(archforge_notations::fake::OUTLINE));
    assert!(matches!(h.state().diagrams.new.as_ref().unwrap().of, Of::Gone(_)));
    click_id(&mut h, &card(SKETCH));
    assert_eq!(h.state().diagrams.new.as_ref().unwrap().of.element(), owner_named(&h, "Sales"));
}

/// A name refused for a new package is not what the dialog says once the element chosen after it is
/// removed: the removal is.
#[test]
fn an_earlier_refusal_does_not_come_back() {
    let mut h = desks(APART_THEN_SKETCH, LARGE);
    to_details(&mut h);
    pick_owner(&mut h, 5);
    type_name(&mut h, "Sales");
    click_id(&mut h, CREATE);
    let refused = notice(&h).expect("two packages of one name are refused");
    pick_owner(&mut h, 4);
    remove_chosen(&mut h);
    h.run();
    assert_eq!(notice(&h), removed("Billing › Desk · Class"));
    assert_ne!(notice(&h), Some(refused));
}

/// A refusal is said of the model it was judged against. Once an agent has changed that, or the language is
/// another, one that is not on screen is not said again, by whichever way what was refused is wanted again: no
/// package is called Billing by then, and Create makes one.
#[test]
fn a_refusal_is_not_said_again_of_another_model() {
    type Step = fn(&mut Harness<'static, Shell>);
    let remove: Step = |h| {
        let billing = owner_named(h, "Billing").unwrap().to_string();
        run_in(h, "element.remove", serde_json::json!({ "ids": [billing] }));
        h.run();
    };
    let rename: Step = |h| {
        let billing = owner_named(h, "Billing").unwrap().to_string();
        run_in(h, "sketch.package.rename", serde_json::json!({ "package": billing, "name": "Till" }));
        h.run();
    };
    let new_again: Step = |h| {
        click_id(h, OF);
        let new = rows(h).iter().position(|row| row == "New package").unwrap();
        click_id(h, &format!("{OF}.{new}"));
    };
    let ways: [(&str, [Step; 3]); 5] = [
        ("Billing chosen and removed", [|h| pick_owner(h, 3), remove, new_again]),
        ("another chosen, Billing renamed", [|h| pick_owner(h, 0), rename, new_again]),
        ("another name typed, Billing removed", [|h| type_name(h, "Goals"), remove, |h| type_name(h, "Billing")]),
        ("Billing removed, another name typed", [remove, |h| type_name(h, "Goals"), |h| type_name(h, "Billing")]),
        ("Billing removed, another chosen", [remove, |h| pick_owner(h, 0), new_again]),
    ];
    let refused = || {
        let mut h = desks(APART_THEN_SKETCH, LARGE);
        to_details(&mut h);
        pick_owner(&mut h, 5);
        type_name(&mut h, "Billing");
        click_id(&mut h, CREATE);
        assert_eq!(notice(&h).as_deref(), Some("There is a package named Billing already."));
        h
    };
    for (way, steps) in ways {
        let mut h = refused();
        for step in steps {
            step(&mut h);
        }
        assert_eq!((name(&h).as_str(), field(&h).as_str(), notice(&h)), ("Billing", "New package", None), "{way}");
        click_id(&mut h, CREATE);
        assert_eq!((h.state().diagrams.new.is_none(), made(&h).1), (true, vec!["Billing".to_string()]), "{way}");
    }
    let mut h = refused();
    type_name(&mut h, "Goals");
    h.state_mut().state.language = "de".into();
    h.run();
    type_name(&mut h, "Billing");
    let said = notice(&h);
    crate::i18n::set_language("en");
    assert_eq!(said, None, "words of another language");
}

/// Whatever Create was refused for, the refusal on screen stays there while the same is wanted: an agent's
/// change beside it, taken back and made again, takes no word of it away.
#[test]
fn a_refusal_on_screen_stays_over_a_change_beside_it() {
    for (kinds, typed, why) in [
        (OUTLINE_THEN_SKETCH, "", "Name the diagram"),
        (OUTLINE_THEN_SKETCH, "Sales", "There is a package named Sales already."),
        (UNKNOWN_OUTLINE, "Billing", "test.unknown"),
        (SKETCH_THEN_OUTLINE, "Billing", "the sketch makes no package"),
    ] {
        let mut h = with_packages(ThemeKind::Light, kinds, &["Sales"]);
        on_to_details(&mut h);
        pick_owner(&mut h, 1);
        type_name(&mut h, typed);
        click_id(&mut h, CREATE);
        let refused = notice(&h);
        assert!(refused.as_ref().is_some_and(|said| said.contains(why)), "{typed:?}: {refused:?}");
        let sales = owner_named(&h, "Sales").unwrap().to_string();
        run_in(&mut h, "sketch.class.add", serde_json::json!({ "package": sales, "name": "Desk" }));
        h.run();
        assert_eq!(notice(&h), refused, "{typed:?}: a class added");
        for back in [true, false] {
            let session = h.state_mut().session.as_mut().unwrap();
            if back {
                session.undo().unwrap()
            } else {
                session.redo().unwrap()
            };
            h.run();
            assert_eq!(notice(&h), refused, "{typed:?}: undone: {back}");
        }
        click_id(&mut h, CREATE);
        assert_eq!((notice(&h), made(&h)), (refused, names(&["Sales"], &[])), "{typed:?}: refused still");
    }
}

/// Renamed by an agent, the element stays chosen and the name goes along while it is the one suggested,
/// whether the list is open or not; one that was typed or emptied stays. One above it renamed changes
/// its path alone.
#[test]
fn a_context_renamed_stays_chosen_and_the_name_suggested_goes_along() {
    for (typed_name, open, name_is) in [(None, false, "Counter"), (None, true, "Counter"), (Some("Goals"), false, "Goals"), (Some(""), false, "")] {
        let at = format!("{typed_name:?}, list open: {open}");
        let mut h = chosen(1);
        if let Some(text) = typed_name {
            type_name(&mut h, text);
        }
        if open {
            click_id(&mut h, OF);
        }
        let of = h.state().diagrams.new.as_ref().unwrap().of.clone();
        run_in(&mut h, "sketch.class.rename", serde_json::json!({ "class": of.element().unwrap().to_string(), "name": "Counter" }));
        h.run();
        assert_eq!((name(&h).as_str(), field(&h).as_str(), notice(&h), list_open(&h)), (name_is, "Counter · Class", None, open), "{at}");
        assert_eq!(h.state().diagrams.new.as_ref().unwrap().of, of, "{at}");
    }
    let mut h = chosen(1);
    let sales = owner_named(&h, "Sales").unwrap().to_string();
    run_in(&mut h, "sketch.package.rename", serde_json::json!({ "package": sales, "name": "Shop" }));
    h.run();
    assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Desk", "Desk · Class · Shop"));
    remove_chosen(&mut h);
    h.run();
    assert_eq!(notice(&h), removed("Shop › Desk · Class"), "called as it was last");
}

/// Renames the class chosen, as an agent does, which the dialog learns of in its next frame.
fn rename_chosen(h: &mut Harness<'static, Shell>, to: &str) {
    let class = h.state().diagrams.new.as_ref().unwrap().of.element().unwrap().to_string();
    run_in(h, "sketch.class.rename", serde_json::json!({ "class": class, "name": to }));
}

/// An agent renames the class while the person is at the name suggested. What they have selected in it stays
/// selected in the new one, from its start to its end where that was so, and the cursor stays where it is, so
/// what they type next goes where they meant it to. With the keyboard elsewhere it goes on at the end.
#[test]
fn a_rename_leaves_what_is_selected_in_the_name() {
    const NONE: Modifiers = Modifiers::NONE;
    const SHIFT: Modifiers = Modifiers::SHIFT;
    let cases: [(&str, &[(Key, Modifiers)], &str, &str, &str); 9] = [
        ("the cursor at its end", &[], "Counter", " 2", "Counter 2"),
        ("the cursor at its start", &[(Key::Home, NONE)], "Counter", "My ", "My Counter"),
        ("all of it", &[(Key::A, Modifiers::COMMAND)], "Counter", "Goals", "Goals"),
        ("all of it, the new one shorter", &[(Key::A, Modifiers::COMMAND)], "Bar", "Goals", "Goals"),
        ("all of it, from its end", &[(Key::Home, SHIFT)], "Counter", "Goals", "Goals"),
        ("its last two letters", &[(Key::ArrowLeft, SHIFT), (Key::ArrowLeft, SHIFT)], "Counter", "al", "Coal"),
        ("its first letter", &[(Key::Home, NONE), (Key::ArrowRight, SHIFT)], "Counter", "c", "counter"),
        ("the cursor past a shorter one", &[(Key::ArrowLeft, NONE)], "HR", "!", "HR!"),
        ("the keyboard elsewhere", &[(Key::Home, NONE), (Key::Tab, NONE)], "Counter", "!", "Counter!"),
    ];
    for (what, keys, to, text, wanted) in cases {
        for in_one_frame in [false, true] {
            let mut h = chosen(1);
            focus(&mut h, "workspace.new-diagram.name");
            for (pressed, modifiers) in keys {
                key(&mut h, *pressed, *modifiers);
            }
            rename_chosen(&mut h, to);
            if !in_one_frame {
                h.run();
                assert_eq!(name(&h), to, "{what}");
            }
            if has_keyboard(&h, OF) {
                key(&mut h, Key::Tab, SHIFT);
            }
            typed(&mut h, text);
            assert_eq!((name(&h).as_str(), field(&h)), (wanted, format!("{to} · Class")), "{what}, in one frame: {in_one_frame}");
        }
    }
    // The end that moves with Shift is the same one still.
    let mut h = chosen(1);
    focus(&mut h, "workspace.new-diagram.name");
    key(&mut h, Key::Home, SHIFT);
    rename_chosen(&mut h, "Counter");
    key(&mut h, Key::ArrowRight, SHIFT);
    typed(&mut h, "ar");
    assert_eq!(name(&h), "Car");
}

/// While the person is composing a character in the name suggested, an agent's rename does not get in the way.
/// Called off, however the system says so, nothing was typed, and the name is what the class is called by then,
/// also for a Create at once and where the class is gone. Confirmed, or called off over all of the name, the
/// name is what the person made of it.
#[test]
fn a_name_being_composed_goes_along_once_that_is_called_off() {
    use egui::{Event, ImeEvent};
    let composed = |text: &str| Event::Ime(ImeEvent::Preedit { text: text.into(), active_range_chars: None });
    let commit = |text: &str| Event::Ime(ImeEvent::Commit(text.into()));
    let sent = |h: &mut Harness<'static, Shell>, event: Event| {
        h.event(event);
        h.run();
    };
    let composing = |over_all: bool| {
        let mut h = chosen(1);
        focus(&mut h, "workspace.new-diagram.name");
        if over_all {
            key(&mut h, Key::A, Modifiers::COMMAND);
        }
        sent(&mut h, composed("k"));
        for to in ["Till", "Counter"] {
            rename_chosen(&mut h, to);
            h.run();
            assert_eq!((name(&h).as_str(), field(&h)), (if over_all { "k" } else { "Deskk" }, format!("{to} · Class")));
        }
        h
    };
    for (over_all, ended, wanted) in [
        (false, composed(""), "Counter"),
        (false, commit(""), "Counter"),
        (false, commit("k"), "Deskk"),
        (true, composed(""), ""),
        (true, commit("k"), "k"),
    ] {
        let mut h = composing(over_all);
        sent(&mut h, ended.clone());
        assert_eq!(name(&h), wanted, "over all of it: {over_all}, {ended:?}");
        rename_chosen(&mut h, "Desk");
        h.run();
        assert_eq!(name(&h), if wanted == "Counter" { "Desk" } else { wanted }, "over all of it: {over_all}, {ended:?}: renamed again");
    }
    let mut h = composing(false);
    let of = h.state().diagrams.new.as_ref().unwrap().of.element().unwrap();
    h.event(composed(""));
    h.step();
    let ctx = h.ctx.clone();
    crate::diagrams::create(h.state_mut(), &ctx);
    assert_eq!(opened(&h), ("Counter".to_string(), of), "a Create at once");
    let mut h = composing(false);
    remove_chosen(&mut h);
    h.run();
    assert_eq!((name(&h).as_str(), notice(&h)), ("Deskk", removed("Counter")));
    sent(&mut h, composed(""));
    assert_eq!((name(&h).as_str(), notice(&h)), ("Counter", removed("Counter")), "called as it was last");
}

/// A project read anew, as one replaced by what a branch holds, is followed as an agent's change is: an
/// element that is there no more is asked for.
#[test]
fn a_context_missing_from_a_replaced_project_is_asked_for() {
    let mut h = chosen(1);
    let mut other = with_packages(ThemeKind::Light, APART_THEN_SKETCH, &["Sales"]);
    let session = other.state_mut().session.take().unwrap();
    crate::testing::install_session(h.state_mut(), session, false);
    h.run();
    assert_eq!((name(&h).as_str(), field(&h).as_str(), notice(&h)), ("Desk", "Choose a context", removed("Sales › Desk · Class")));
}

/// Every kind that does not ask takes a new one for the one removed, as it did, and says nothing.
#[test]
fn a_kind_that_does_not_ask_takes_a_new_one() {
    for kinds in [OUTLINE_THEN_SKETCH, SKETCH_THEN_OUTLINE] {
        let kind = kinds[0].kind();
        let mut h = desks(kinds, LARGE);
        click_id(&mut h, "workspace.tabs.add");
        while h.state().diagrams.new.as_ref().unwrap().step != Step::Details {
            click_id(&mut h, "workspace.new-diagram.continue");
        }
        let suggested = name(&h);
        remove_chosen(&mut h);
        h.run();
        let now = (h.state().diagrams.new.as_ref().unwrap().of.clone(), notice(&h), name(&h));
        assert_eq!(now, (Of::New, None, suggested), "{kind}");
        type_name(&mut h, "Goals");
        // The sketch of these tests makes no package.
        if kind != SKETCH {
            click_id(&mut h, CREATE);
            assert_eq!(made(&h), names(&["Billing", "Goals"], &["Goals"]));
        }
    }
}
