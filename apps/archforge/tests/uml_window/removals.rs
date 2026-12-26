//! Deleting from the model, in the window (AR-992): the question before it and the toast after it say all
//! that the removal does, whichever way it was asked for and whatever goes together, and a key or a menu on
//! a diagram deletes what a person sees selected there and nothing else.

use super::effective::cut_short;
use super::links::merged;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, by_the_lines_menu, click_each, doc, drawn_library, library, owned, run, select, undo};
use super::*;
use archforge_mof::Uuid;
use archforge_uml as u;
use egui::{Key, Modifiers};
use serde_json::json;
use std::collections::BTreeMap;

const CONFIRM: &str = "workspace.explorer.delete.confirm";
const CANCEL: &str = "workspace.explorer.delete.cancel";

/// The lines of the question, in the order they stand; none when nothing is asked.
fn question(h: &Harness<'static, Shell>) -> Vec<String> {
    let line = |i: usize| archforge_ui_egui::testing::said(h, &format!("workspace.explorer.delete.line.{i}"));
    let lines: Vec<String> = (0..).map_while(line).map(|said| said.0).collect();
    assert_eq!(h.state().explorer.delete.is_some(), !lines.is_empty());
    lines
}

fn toast<'a>(h: &'a Harness<'static, Shell>) -> Option<&'a str> {
    h.state().canvas.toast.as_ref().map(|t| t.text.as_str())
}

fn there(h: &Harness<'static, Shell>, id: &str) -> bool {
    doc(h).by_uuid(Uuid::parse(id).unwrap()).is_some()
}

/// Applies the profile Audit, with the stereotype Marked of `metaclass`, to the package `to`, and Marked to
/// `element`.
fn mark(h: &mut Harness<'static, Shell>, metaclass: &str, to: &str, element: &str) {
    let profile = run(h, "uml.profile.add", json!({ "name": "Audit" }));
    let marked = run(h, "uml.stereotype.add", json!({ "profile": profile, "name": "Marked", "extends": [metaclass] }));
    run(h, "uml.profile.apply", json!({ "package": to, "profile": profile }));
    run(h, "uml.stereotype.apply", json!({ "element": element, "stereotype": marked }));
}

/// A generalization set goes with its last line, and is named: in the toast when the line goes at once,
/// and in the question and the toast when something else that goes with it makes Archforge ask.
#[test]
fn a_set_that_goes_with_its_last_line_is_named() {
    for (marked, by_menu) in [(false, true), (false, false), (true, true), (true, false)] {
        let (mut h, made, cards) = drawn_library();
        let set = run(&mut h, "uml.generalization-set.add", json!({ "generalizations": [made["line"]], "name": "method" }));
        if marked {
            mark(&mut h, "Generalization", &made["Shop"], &made["line"]);
        }
        let before = owned(doc(&h));
        click_each(&mut h, &cards, &["line"]);
        if by_menu {
            by_the_lines_menu(&mut h, &cards)
        } else {
            key(&mut h, Key::Delete, Modifiers::NONE)
        }
        let at = format!("marked: {marked}, by the menu: {by_menu}");
        if marked {
            let lines = question(&h);
            assert_eq!(
                lines,
                [
                    "It disappears from 1 diagram.",
                    "1 stereotype application goes with it: «Marked» on a generalization.",
                    "1 generalization set goes with it: method.",
                    "What it holds goes with it."
                ],
                "{at}"
            );
            assert!(there(&h, &set), "{at}: nothing goes unasked");
            press(&mut h, CONFIRM);
        } else {
            assert_eq!(question(&h), Vec::<String>::new(), "{at}: it goes at once");
        }
        assert!(!there(&h, &made["line"]) && !there(&h, &set), "{at}: both went");
        assert!(toast(&h).is_some_and(|t| t.ends_with(" removed · method had no other member and went too")), "{at}: {:?}", toast(&h));
        undo(&mut h);
        assert_eq!(owned(doc(&h)), before, "{at}: one Undo brings all back");
    }
}

/// What would be refused of one of them goes when what keeps it goes too: a package that applies a profile
/// for its one class goes with that class. Alone it stays, said at once and not asked.
#[test]
fn a_package_goes_with_the_one_class_that_needs_its_profile() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    let (rooms, held) = (made["Rooms"].clone(), made["Rooms.Services"].clone());
    mark(&mut h, "Class", &rooms, &held);
    let d = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Rooms" }));
    for (element, x) in [(&rooms, 50), (&held, 300)] {
        run(&mut h, "diagram.place", json!({ "diagram": d, "element": element, "x": x, "y": 50, "width": 160, "height": 80 }));
    }
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
    h.run();
    h.state_mut().canvas.focused = true;
    select(&mut h, &[&rooms]);
    key(&mut h, Key::Delete, Modifiers::SHIFT);
    assert_eq!(question(&h), Vec::<String>::new());
    let said = h.state().canvas.notice.clone();
    assert!(said.as_deref().is_some_and(|t| t.starts_with("Rooms applies the profiles its elements use: «Marked» on Services.")), "{said:?}");
    select(&mut h, &[&rooms, &held]);
    key(&mut h, Key::Delete, Modifiers::SHIFT);
    // All the package holds goes, so nothing is said to move.
    assert_eq!(
        question(&h),
        [
            "They disappear from 1 diagram.",
            "1 relationship goes with them.",
            "1 stereotype application goes with them: «Marked» on Services.",
            "What they hold goes with them."
        ]
    );
    press(&mut h, CONFIRM);
    assert_eq!(([&rooms, &held].map(|id| there(&h, id)), toast(&h)), ([false; 2], Some("2 elements removed")));
}

/// A class nested in an association class that goes with one of its ends is named as one nested in the
/// class itself is.
#[test]
fn what_goes_with_what_goes_along_is_named() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    run(&mut h, "uml.nested.add", json!({ "owner": made["Booking"], "kind": "class", "name": "Detail" }));
    for (selected, lines) in [
        (&["Loan"][..], ["1 relationship goes with it.", "1 nested classifier goes with it: Booking::Detail.", "What it holds goes with it."]),
        (
            &["Loan", "Shop.Desk"],
            ["1 relationship goes with them.", "1 nested classifier goes with them: Booking::Detail.", "What they hold goes with them."],
        ),
    ] {
        let elements: Vec<Uuid> = selected.iter().map(|n| Uuid::parse(&made[*n]).unwrap()).collect();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| archforge_shell_api::editing::ask_delete_of(cx, Vec::new(), &elements));
        h.run();
        assert_eq!(question(&h), lines, "{selected:?}");
        press(&mut h, CANCEL);
    }
}

/// [`drawn_library`] with the diagram Shop open, and a second one, Second, that alone shows the
/// generalization from Till to Top. Gives the ids of the elements, of the cards on Shop, and of the line on
/// Second.
fn two_diagrams() -> (Harness<'static, Shell>, BTreeMap<&'static str, String>, BTreeMap<&'static str, String>, String) {
    let (mut h, mut made, cards) = drawn_library();
    made.insert("other", run(&mut h, "uml.generalization.add", json!({ "specific": made["Till"], "general": made["Top"] })));
    let d = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": made["Shop"], "name": "Second" }));
    let [till, top] = [("Till", 300), ("Top", 50)]
        .map(|(name, y)| run(&mut h, "diagram.place", json!({ "diagram": d, "element": made[name], "x": 100, "y": y, "width": 160, "height": 60 })));
    let edge = run(&mut h, "diagram.connect", json!({ "diagram": d, "element": made["other"], "source": till, "target": top }));
    h.state_mut().canvas.focused = true;
    (h, made, cards, edge)
}

/// An agent selects any element, also one that only another diagram shows. Nobody sees that on the one
/// that is open, so its keys and its lines' menu leave it alone, in whichever order the two were selected
/// and whether by the element or by its line.
#[test]
fn a_diagram_s_keys_and_menus_act_on_what_it_shows() {
    let (delete, shift) = ((Key::Delete, Modifiers::NONE), (Key::Delete, Modifiers::SHIFT));
    for (first, by_its_line, way) in [
        (true, false, Some(delete)),
        (false, false, Some(delete)),
        (true, true, Some(delete)),
        (false, true, Some(delete)),
        (true, false, None),
        (false, true, None),
    ] {
        let (mut h, made, cards, edge) = two_diagrams();
        let at = format!("this one's first: {first}, by its line: {by_its_line}, {way:?}");
        let other = if by_its_line { &edge } else { &made["other"] };
        let both: [&str; 2] = if first { [&made["line"], other] } else { [other, &made["line"]] };
        select(&mut h, &both);
        match way {
            Some((pressed, held)) => key(&mut h, pressed, held),
            None => by_the_lines_menu(&mut h, &cards),
        }
        assert_eq!(question(&h), Vec::<String>::new(), "{at}");
        assert_eq!([&made["line"], &made["other"]].map(|id| there(&h, id)), [false, true], "{at}: what is on another diagram stays");
        assert_eq!(toast(&h), Some("Generalization removed"), "{at}");
    }
    // With nothing of this diagram selected, its keys do nothing.
    for (pressed, held) in [delete, shift] {
        for by_its_line in [false, true] {
            let (mut h, made, _, edge) = two_diagrams();
            let set = run(&mut h, "uml.generalization-set.add", json!({ "generalizations": [made["other"]], "name": "method" }));
            let before = owned(doc(&h));
            for selected in [if by_its_line { &edge } else { &made["other"] }, &set] {
                select(&mut h, &[selected]);
                key(&mut h, pressed, held);
                assert_eq!(question(&h), Vec::<String>::new(), "{held:?}, by its line: {by_its_line}");
                assert!(owned(doc(&h)) == before && there(&h, &edge), "{held:?}, by its line: {by_its_line}: nothing went");
            }
        }
    }
    // Grouped by its shortcut, the line of this diagram alone is in the new set.
    let (mut h, made, ..) = two_diagrams();
    select(&mut h, &[&made["line"], &made["other"]]);
    key(&mut h, Key::G, Modifiers::COMMAND | Modifiers::CTRL | Modifiers::ALT);
    let st = doc(&h);
    let sets: Vec<_> = st.alive().filter(|o| u::generalization_sets::is_set(st, *o)).map(|s| u::generalization_sets::members(st, s)).collect();
    assert_eq!(sets, [vec![at(st, &made["line"])]]);
}

/// [`two_diagrams`] with the generalization from Till to Top on Shop too, and on each diagram a note with a
/// link to the line on Shop, which no command draws from Second but a merge may leave. When `stray`, that line
/// ends at Top's card on Second, as a merge may leave it too.
/// Gives the ids of the elements, of the cards on Shop, of the line there, and of the links, Shop's first.
#[allow(clippy::type_complexity, reason = "what a test reads of the diagrams it opens")]
fn with_a_line_twice(stray: bool) -> (Harness<'static, Shell>, BTreeMap<&'static str, String>, BTreeMap<&'static str, String>, String, [String; 2]) {
    let (mut h, made, cards, on_second) = two_diagrams();
    let shop = h.state().canvas.active.unwrap().to_string();
    let ends = json!({ "diagram": shop, "element": made["other"], "source": cards["Till"], "target": cards["Top"] });
    let line = run(&mut h, "diagram.connect", ends);
    let st = doc(&h);
    let second = st.uuid(archforge_diagram::diagram_of(st, at(st, &on_second)).unwrap()).unwrap().to_string();
    let links = [(&shop, &line), (&second, &on_second)].map(|(d, line)| {
        let note = run(&mut h, "diagram.note", json!({ "diagram": d, "text": "why", "x": 700, "y": 50 }));
        run(&mut h, "diagram.link-note", json!({ "diagram": d, "note": note, "target": line }))
    });
    merged(&mut h, &BTreeMap::from([("diagram", shop.clone())]), |st, find| {
        let end = archforge_diagram::edge::TARGET;
        let there = st.get(find(st, &on_second), end).unwrap().as_ref().unwrap();
        if stray {
            st.set(find(st, &line), end, archforge_mof::Value::Ref(there)).unwrap();
        }
        st.set(find(st, &links[1]), end, archforge_mof::Value::Ref(find(st, &line))).unwrap();
    });
    let drawn = [&line, &links[0]].map(|id| ids(&h).contains(&format!("workspace.canvas.edge.{id}")));
    assert_eq!(drawn, [!stray; 2], "the canvas draws neither the stray line nor the note's link to it");
    h.state_mut().canvas.focused = true;
    (h, made, cards, line, links)
}

/// A line that ends at a card of another diagram is not drawn, so nobody sees it selected: Delete, the line's
/// menu and the shortcut act on the line drawn beside it alone, whether an agent selected the stray one by its
/// element or by itself.
#[test]
fn a_line_that_is_not_drawn_is_not_acted_on() {
    for (stray, by_itself) in [(true, false), (true, true), (false, false), (false, true)] {
        for way in ["the key", "the menu", "the shortcut"] {
            let at = format!("stray: {stray}, by itself: {by_itself}, {way}");
            let (mut h, made, cards, line, _) = with_a_line_twice(stray);
            select(&mut h, &[&made["line"], if by_itself { &line } else { &made["other"] }]);
            match way {
                "the key" => key(&mut h, Key::Delete, Modifiers::NONE),
                "the menu" => by_the_lines_menu(&mut h, &cards),
                _ => key(&mut h, Key::G, Modifiers::COMMAND | Modifiers::CTRL | Modifiers::ALT),
            }
            assert_eq!(question(&h), Vec::<String>::new(), "{at}");
            let left = [&made["line"], &made["other"]].map(|id| there(&h, id));
            let st = doc(&h);
            let is_set = |o: &archforge_mof::Obj| u::generalization_sets::is_set(st, *o);
            let sets: Vec<usize> = st.alive().filter(is_set).map(|s| u::generalization_sets::members(st, s).len()).collect();
            let grouped = way == "the shortcut";
            let expected = if grouped { ([true; 2], vec![if stray { 1 } else { 2 }]) } else { ([false, stray], vec![]) };
            assert_eq!((left, sets), expected, "{at}");
        }
    }
}

/// The label of a generalization set stands by the lines the canvas draws, as Delete acts on those: a set whose
/// only line there is not drawn has none, and one with a drawn line too has its label by that one, where it has
/// it with the line alone.
#[test]
fn a_set_has_its_label_by_the_lines_that_are_drawn() {
    let label = |h: &Harness<'static, Shell>, set: &str| {
        let id = format!("workspace.canvas.generalizationSet.{set}");
        ids(h).contains(&id).then(|| rect_of(h, &id))
    };
    let of = |h: &mut Harness<'static, Shell>, lines: &[&String]| {
        let set = run(h, "uml.generalization-set.add", json!({ "generalizations": lines, "name": "method" }));
        h.run();
        set
    };
    for stray in [true, false] {
        let (mut h, made, ..) = with_a_line_twice(stray);
        let set = of(&mut h, &[&made["other"]]);
        assert_eq!(label(&h, &set).is_some(), !stray, "stray: {stray}, its only line");
        select(&mut h, &[&set]);
        h.state_mut().canvas.focused = true;
        key(&mut h, Key::Delete, Modifiers::NONE);
        assert_eq!([&set, &made["other"]].map(|id| there(&h, id)), [stray, true], "stray: {stray}, Delete on the set");
    }
    let [with_the_stray, alone] = [true, false].map(|both| {
        let (mut h, made, ..) = with_a_line_twice(true);
        let lines = [&made["line"], &made["other"]];
        let set = of(&mut h, if both { &lines } else { &lines[..1] });
        label(&h, &set).expect("the line drawn has it")
    });
    assert_eq!(with_the_stray, alone);
}

/// A note's link to a line is drawn while that line is, and Delete takes it off then alone; a link that another
/// diagram has to that line stays.
#[test]
fn a_notes_link_is_deleted_while_the_line_it_ends_at_is_drawn() {
    for stray in [false, true] {
        for (nth, name) in ["Shop's", "Second's"].into_iter().enumerate() {
            let (mut h, made, _, line, links) = with_a_line_twice(stray);
            select(&mut h, &[&links[nth]]);
            key(&mut h, Key::Delete, Modifiers::NONE);
            let left = [&links[0], &links[1], &line, &made["other"]].map(|id| there(&h, id));
            assert_eq!(left, [stray || nth == 1, true, true, true], "stray: {stray}, {name}");
        }
    }
}

/// However much goes, all of it is read in the smallest window: the question scrolls, by the wheel and by
/// Page Down, under its title and above its buttons, which stay where they are.
#[test]
fn a_long_question_scrolls_in_a_small_window() {
    let small = egui::vec2(640.0, 400.0);
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, made) = library(theme, small);
        h.state_mut().state.language = "de".into();
        for n in 0..9 {
            let name = format!("Was am Schalter {n} geschieht, solange jemand auf ein Buch wartet");
            run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Desk"], "name": name }));
            run(&mut h, "uml.nested.add", json!({ "owner": made["Desk"], "kind": "class", "name": format!("Schublade {n} für Rückgaben") }));
        }
        mark(&mut h, "Class", &made["Services"], &made["Desk"]);
        let all = ["Desk", "Loan", "Catalogue", "Rooms"].map(|n| Uuid::parse(&made[n]).unwrap());
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| archforge_shell_api::editing::ask_delete_of(cx, Vec::new(), &all));
        h.run();
        let lines = question(&h);
        let line = |h: &Harness<'static, Shell>, i: usize| {
            h.ctx.read_response(archforge_ui_egui::widgets::egui_id(&format!("workspace.explorer.delete.line.{i}"))).unwrap().rect
        };
        let last = lines.len() - 1;
        let buttons = [CONFIRM, CANCEL].map(|id| rect_of(&h, id));
        let above = buttons[0].top();
        assert!(buttons.iter().all(|b| egui::Rect::from_min_size(egui::Pos2::ZERO, small).contains_rect(*b)), "{buttons:?}");
        assert!(line(&h, last).bottom() > above, "{lines:?}: more than fits");
        let first = line(&h, 0);
        for wheel in [true, false] {
            for _ in 0..12 {
                if wheel {
                    h.event(egui::Event::PointerMoved(first.center()));
                    h.event(egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -60.0),
                        phase: egui::TouchPhase::Move,
                        modifiers: Modifiers::NONE,
                        source: egui::MouseWheelSource::Wheel,
                    });
                    h.run();
                } else {
                    key(&mut h, Key::PageDown, Modifiers::NONE);
                }
            }
            assert!(line(&h, last).bottom() <= above, "{theme:?}, by the wheel: {wheel}: {:?}", line(&h, last));
            assert_eq!([CONFIRM, CANCEL].map(|id| rect_of(&h, id)), buttons, "{theme:?}: the buttons stay");
            for _ in 0..12 {
                key(&mut h, Key::PageUp, Modifiers::NONE);
            }
            assert_eq!(line(&h, 0), first, "{theme:?}: and back");
        }
        let cut = cut_short(&h);
        assert!(!lines.iter().any(|l| cut.contains(l)), "{theme:?}: {cut:?}");
        press(&mut h, CANCEL);
        assert!(h.state().explorer.delete.is_none());
        archforge_ui_egui::i18n::set_language("en");
    }
}

/// The model may change while the question stands, by an agent's hand: Delete then removes nothing that was
/// not said, but says what it would do now, and removes it once that is confirmed.
#[test]
fn a_question_the_model_changed_under_is_asked_again() {
    let (mut h, made, cards) = drawn_library();
    click_each(&mut h, &cards, &["Top"]);
    key(&mut h, Key::Delete, Modifiers::SHIFT);
    let first = ["It disappears from 1 diagram.", "1 relationship goes with it.", "What it holds goes with it."];
    assert_eq!(question(&h), first);
    run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Top"], "name": "Goals" }));
    press(&mut h, CONFIRM);
    assert!(there(&h, &made["Top"]), "not said yet, so not gone");
    let now = [first[0], first[1], "1 use case diagram goes with it: Goals.", first[2]];
    assert_eq!(question(&h), now);
    press(&mut h, CONFIRM);
    assert!(!there(&h, &made["Top"]) && h.state().explorer.delete.is_none());
    // Once one it asks about is gone, the question goes too.
    let (mut h, made, cards) = drawn_library();
    click_each(&mut h, &cards, &["Top"]);
    key(&mut h, Key::Delete, Modifiers::SHIFT);
    run(&mut h, "element.remove", json!({ "ids": [made["Top"]] }));
    assert!(h.state().explorer.delete.is_none());
}

/// A change that is no matter to the removal does not have it asked again; and with no change since it was
/// asked, it is not even worked out again, which the count of what the model went through would tell.
#[test]
fn a_question_nothing_changed_in_is_asked_once() {
    let [once, again, _] = ["nothing", "the state it was asked in", "the model"].map(|changed| {
        let (mut h, made, cards) = drawn_library();
        let before = doc(&h).changes();
        click_each(&mut h, &cards, &["Top"]);
        key(&mut h, Key::Delete, Modifiers::SHIFT);
        assert_eq!((question(&h).len(), doc(&h).changes()), (3, before), "asking changes nothing");
        match changed {
            "the model" => _ = run(&mut h, "uml.class.add", json!({ "package": made["Shop"], "name": "Till" })),
            "the state it was asked in" => h.state_mut().explorer.delete.as_mut().unwrap().at = (0, 0),
            _ => (),
        }
        press(&mut h, CONFIRM);
        assert!(!there(&h, &made["Top"]) && h.state().explorer.delete.is_none(), "{changed} changed");
        doc(&h).changes()
    });
    assert!(once < again, "{once} and {again}");
}

/// What goes is told by what it is and not by how it reads. Where an agent puts another diagram of the same
/// name in the place of the one that goes, or moves a package into another one of the name of the one that
/// was to take what it holds, Delete asks again, in the same words, before it removes anything. So it does
/// where more or something else is handed up to the same package, and where a set that stays loses a line.
/// Where two packages of one name each take what the other one was to, their paths change places in what it
/// says. A line that is only drawn another way has nothing asked again.
#[test]
fn a_question_that_reads_the_same_of_something_else_is_asked_again() {
    for (asked, change, again) in [
        ("Top", "its diagram", true),
        ("Rack", "its package", true),
        ("Rack", "a class more in it", true),
        ("Rack", "its own diagram", true),
        ("Rack and Attic", "the package of each", true),
        ("Below", "a set of its line", true),
        ("Top", "its line's way", false),
    ] {
        let (mut h, made, cards) = drawn_library();
        let goals = json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Top"], "name": "Goals" });
        let first = run(&mut h, "diagram.add", goals.clone());
        let rack = run(&mut h, "uml.package.add", json!({ "name": "Rack", "parent": made["Shop"] }));
        let shelf = run(&mut h, "uml.class.add", json!({ "package": rack, "name": "Shelf" }));
        run(&mut h, "uml.dependency.add", json!({ "client": rack, "supplier": made["Desk"] }));
        let plan = json!({ "kind": u::USE_CASE_DIAGRAM, "element": rack, "name": "Plan" });
        let planned = run(&mut h, "diagram.add", plan.clone());
        let shop = run(&mut h, "uml.package.add", json!({ "name": "Shop", "parent": made["Services"] }));
        let attic = run(&mut h, "uml.package.add", json!({ "name": "Attic", "parent": shop }));
        run(&mut h, "uml.class.add", json!({ "package": attic, "name": "Box" }));
        let other = run(&mut h, "uml.generalization.add", json!({ "specific": made["Loan"], "general": made["Top"] }));
        let of = made.get(asked).unwrap_or(&rack);
        let all: Vec<Uuid> = [of, &attic][..if asked.contains("Attic") { 2 } else { 1 }].iter().map(|id| Uuid::parse(id).unwrap()).collect();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| {
            archforge_shell_api::editing::ask_delete_of(cx, Vec::new(), &all);
        });
        h.run();
        let said = question(&h);
        let now = match change {
            "its diagram" => {
                run(&mut h, "diagram.remove", json!({ "diagram": first }));
                Some(run(&mut h, "diagram.add", goals))
            }
            "its package" => {
                run(&mut h, "uml.package.move", json!({ "package": rack, "to": shop }));
                None
            }
            "a class more in it" => {
                run(&mut h, "uml.class.add", json!({ "package": rack, "name": "Till" }));
                None
            }
            "its own diagram" => {
                run(&mut h, "diagram.remove", json!({ "diagram": planned }));
                run(&mut h, "diagram.add", plan);
                None
            }
            "the package of each" => {
                run(&mut h, "uml.package.move", json!({ "package": rack, "to": shop }));
                run(&mut h, "uml.package.move", json!({ "package": attic, "to": made["Shop"] }));
                None
            }
            "a set of its line" => {
                run(&mut h, "uml.generalization-set.add", json!({ "generalizations": [made["line"], other], "name": "method" }));
                None
            }
            _ => {
                let line = doc(&h).uuid(archforge_diagram::views_of(doc(&h), at(doc(&h), &made["line"])).1[0]).unwrap().to_string();
                run(&mut h, "diagram.route", json!({ "edge": line, "points": [{ "x": 300, "y": 200 }, { "x": 320, "y": 220 }] }));
                assert!(there(&h, &cards["Top"]));
                None
            }
        };
        press(&mut h, CONFIRM);
        assert_eq!(there(&h, of), again, "{asked}, {change}");
        if again {
            let swapped = |line: &String| {
                line.replace("platform › Services", "#").replace("platform › Shop", "platform › Services › Shop").replace('#', "platform")
            };
            let says = if change == "the package of each" { said.iter().map(swapped).collect() } else { said.clone() };
            assert_eq!((question(&h), says != said), (says.clone(), change == "the package of each"), "{asked}, {change}");
            press(&mut h, CONFIRM);
        }
        assert!(!there(&h, of) && h.state().explorer.delete.is_none(), "{asked}, {change}: gone");
        assert!(now.is_none_or(|diagram| !there(&h, &diagram)), "with the diagram that is there by now");
        assert!(there(&h, &shelf));
    }
}

/// What two packages hand up goes in one sentence where one package takes it, and in one each where two do,
/// though these have one name: the sentences then give their paths, and so does the message after one is
/// deleted that has the name of the one around it.
#[test]
fn what_is_handed_up_to_two_packages_of_one_name_is_not_said_as_if_to_one() {
    let (mut h, _) = library(ThemeKind::Light, SIZE);
    let mut made = 0;
    let mut package = |name: &str, parent: Option<&str>| {
        made += 1;
        let mut p = json!({ "name": name });
        if let Some(parent) = parent {
            p["parent"] = parent.into();
        }
        let id = run(&mut h, "uml.package.add", p);
        if parent.is_some() {
            run(&mut h, "uml.class.add", json!({ "package": id, "name": format!("Class {made}") }));
            run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": id, "name": format!("Plan {made}") }));
        }
        id
    };
    let [north, south] = ["North", "South"].map(|name| package(name, None));
    let [in_north, in_south] = [&north, &south].map(|parent| package("Market", Some(parent)));
    let rack = package("Rack", Some(&in_north));
    let attic = package("Attic", Some(&in_south));
    let cellar = package("Cellar", Some(&in_north));
    let inner = package("Market", Some(&in_south));
    let (a, b) = ("Commerce platform › North › Market", "Commerce platform › South › Market");
    for (removed, lines, after) in [
        (
            vec![&rack, &attic],
            vec![
                format!("What Rack holds moves to {a}."),
                format!("What Attic holds moves to {b}."),
                format!("1 diagram moves to {a}."),
                format!("1 diagram moves to {b}."),
            ],
            "2 elements removed".into(),
        ),
        (
            vec![&rack, &cellar],
            vec!["What Rack, Cellar hold moves to Market.".into(), "2 diagrams move to Market.".into()],
            "2 elements removed".into(),
        ),
        (
            vec![&inner],
            vec![format!("What it holds moves to {b}."), format!("1 diagram moves to {b}.")],
            format!("Market removed; what it held moved to {b} · 1 diagram moved to {b}"),
        ),
    ] {
        let ids: Vec<Uuid> = removed.iter().map(|id| Uuid::parse(id).unwrap()).collect();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| archforge_shell_api::editing::ask_delete_of(cx, Vec::new(), &ids));
        h.run();
        assert_eq!(question(&h), lines);
        press(&mut h, CONFIRM);
        assert_eq!(toast(&h), Some(after.as_str()));
        undo(&mut h);
    }
}

/// What is a diagram's alone, as a note or its link, is no element of the model: Delete in the line's menu
/// takes the line it is for and leaves it, and so does the key with a note's link.
#[test]
fn a_note_or_its_link_selected_with_a_line_does_not_keep_the_line() {
    for (by_menu, beside) in [(true, "link"), (false, "link"), (true, "note")] {
        let (mut h, made, cards) = drawn_library();
        let d = doc(&h).uuid(archforge_diagram::diagram_of(doc(&h), at(doc(&h), &cards["Top"])).unwrap()).unwrap().to_string();
        let note = run(&mut h, "diagram.note", json!({ "diagram": d, "text": "why", "x": 700, "y": 50 }));
        let link = run(&mut h, "diagram.link-note", json!({ "diagram": d, "note": note, "target": cards["Top"] }));
        h.run();
        let beside = if beside == "note" { &note } else { &link };
        select(&mut h, &[&made["line"], beside]);
        h.state_mut().canvas.focused = true;
        if by_menu {
            by_the_lines_menu(&mut h, &cards)
        } else {
            key(&mut h, Key::Delete, Modifiers::NONE)
        }
        let left = [&made["line"], &note, &link].map(|id| there(&h, id));
        assert_eq!(left, [false, true, true], "by the menu: {by_menu}, {:?}", h.state().canvas.notice);
    }
}

/// A set whose label a diagram keeps a place for, but draws no more, as its last line was taken off, is not
/// selected there: Delete leaves it, whether it is selected itself or by that place.
#[test]
fn a_set_whose_label_is_not_drawn_is_not_deleted() {
    for (by_place, drawn) in [(false, true), (true, true), (false, false), (true, false)] {
        let (mut h, made, cards) = drawn_library();
        let set = run(&mut h, "uml.generalization-set.add", json!({ "generalizations": [made["line"]], "name": "method" }));
        select(&mut h, &[]);
        let label = rect_of(&h, &format!("workspace.canvas.generalizationSet.{set}"));
        drag(&mut h, label.center(), label.center() + egui::vec2(40.0, -20.0));
        let st = doc(&h);
        let d = archforge_diagram::diagram_of(st, at(st, &cards["Top"])).unwrap();
        let place = st.uuid(u::generalization_sets::label_node(st, d, at(st, &set)).unwrap()).unwrap().to_string();
        let line = st.uuid(archforge_diagram::views_of(st, at(st, &made["line"])).1[0]).unwrap().to_string();
        if !drawn {
            run(&mut h, "diagram.disconnect", json!({ "edge": line }));
        }
        select(&mut h, &[if by_place { &place } else { &set }]);
        h.state_mut().canvas.focused = true;
        key(&mut h, Key::Delete, Modifiers::NONE);
        assert_eq!([&set, &made["line"]].map(|id| there(&h, id)), [!drawn, true], "by its place: {by_place}, drawn: {drawn}");
    }
}

/// A question starts with its first line in sight, wherever the last one was scrolled to or still scrolled:
/// another one, the same one asked again, one that says something else by now, and one that was out of sight
/// for a while.
#[test]
fn a_long_question_starts_at_its_top() {
    let (mut h, made) = library(ThemeKind::Light, egui::vec2(640.0, 400.0));
    for name in ["Desk", "Loan"] {
        for n in 0..30 {
            let long = format!("What happens at the {name} number {n} while somebody waits for a book");
            run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made[name], "name": long }));
            run(&mut h, "uml.nested.add", json!({ "owner": made[name], "kind": "class", "name": format!("Drawer {n} for returns") }));
        }
    }
    let top = |h: &Harness<'static, Shell>| {
        h.ctx.read_response(archforge_ui_egui::widgets::egui_id("workspace.explorer.delete.line.0")).unwrap().rect.top()
    };
    let ask = |h: &mut Harness<'static, Shell>, name: &str| {
        let id = Uuid::parse(&made[name]).unwrap();
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| archforge_shell_api::editing::ask_delete_of(cx, Vec::new(), &[id]));
        h.run();
    };
    ask(&mut h, "Desk");
    let first = top(&h);
    // The second page still scrolls by as this returns.
    let down = |h: &mut Harness<'static, Shell>| {
        key(h, Key::PageDown, Modifiers::NONE);
        assert!(top(h) < first);
        h.key_down(Key::PageDown);
        h.step();
    };
    for name in ["Desk", "Loan"] {
        down(&mut h);
        h.state_mut().explorer.delete = None;
        h.step();
        ask(&mut h, name);
        assert_eq!(top(&h), first, "{name}");
    }
    down(&mut h);
    run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Loan"], "name": "A new one" }));
    press(&mut h, CONFIRM);
    assert!(there(&h, &made["Loan"]));
    assert_eq!(top(&h), first, "asked again, as it says more now");
    down(&mut h);
    h.state_mut().go_home();
    h.run();
    h.state_mut().activate(0);
    h.run();
    assert!(h.state().explorer.delete.is_some());
    assert_eq!(top(&h), first, "back on the screen");
    down(&mut h);
    h.run();
    assert!(top(&h) < first, "one that stays on the screen stays where it is");
}
