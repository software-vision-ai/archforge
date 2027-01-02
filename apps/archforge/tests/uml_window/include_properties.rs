use super::actor_figures::{Window, added_goal, node_id, notice, open, place, redo, selected, undo_label};
use super::actor_properties::{begin_hold, end_hold, focus, outlined};
use super::actors::{agent, row};
use super::effective::cut_short;
use super::include_lines::{drawn_include, included, includes, reserving};
use super::participation_lines::{Lending, edges, middle, text};
use super::participation_properties::{called, has_keyboard, listed, off, pick, rows_of, there};
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, run, select, slowest, tap, typed, undo, with_store};
use super::*;
use archforge_mof::{Uuid, Value};
use archforge_ui_egui::testing::{said, unnamed};
use archforge_uml as u;
use egui::Key;
use serde_json::json;

const INCLUDING: &str = "workspace.properties.include.including";
const INCLUDED: &str = "workspace.properties.include.included";
const GO_INCLUDING: &str = "workspace.properties.include.including.go";
const GO_INCLUDED: &str = "workspace.properties.include.included.go";
const SAID: &str = "workspace.properties.include.said";
const REFUSED: &str = "workspace.properties.include.refused";
const CANCEL: &str = "workspace.properties.include.cancel";
const APPLY: &str = "workspace.properties.include.apply";
const ASSOCIATIONS: &str = "workspace.properties.associations.";
const INCLUDES: &str = "workspace.properties.includes.";
const MEANWHILE: &str = "This changed while you were choosing, so nothing was written. Choose again.";
const RESERVES: [&str; 2] = ["Reserve a book", "Check availability"];

fn goal(name: &str) -> String {
    let held = match name {
        "Find a copy" => "Desk › ",
        "Look up a shelf" => "Rooms › ",
        _ => "",
    };
    format!("Commerce platform › Services › {held}{name}")
}

fn because(name: &str, why: &str) -> String {
    format!("{} · {why}", goal(name))
}

fn ends(h: &Window, line: &str) -> [String; 2] {
    let st = doc(h);
    let (including, included) = u::inclusions::ends(st, st.by_uuid(Uuid::parse(line).unwrap()).unwrap());
    [including, included].map(|o| archforge_core::name_of(st, o.unwrap()))
}

fn at_rest(h: &Window) {
    assert!(off(h, CANCEL) && off(h, APPLY), "nothing was picked");
}

fn begun(theme: ThemeKind, size: egui::Vec2) -> (Lending, String) {
    let mut l = reserving(theme, size);
    let (line, _) = included(&mut l, RESERVES[0], RESERVES[1]);
    select(&mut l.h, &[&line]);
    (l, line)
}

#[test]
fn an_include_shows_its_two_use_cases_and_what_the_one_takes_from_the_other() {
    in_both_appearances(|theme| {
        for by_agent in [false, true] {
            let mut l = reserving(theme, SIZE);
            let (line, edge) = included(&mut l, RESERVES[0], RESERVES[1]);
            select(&mut l.h, &[]);
            let Lending { mut h, d, .. } = l;
            if by_agent {
                agent(&mut h, "view.select", json!({ "ids": [line] }));
            } else {
                let at = middle(&drawn_include(&h, &d, &edge).0);
                click(&mut h, at);
            }
            assert_eq!(selected(&h), vec![line.clone()], "{theme:?}");
            let drawn = painted(&h);
            for words in [
                "Include",
                "Commerce platform › Services",
                "Including use case",
                "… › Services › Reserve a book",
                "Included use case",
                "… › Check availability",
                "Reserve a book uses the behaviour of Check availability.",
                "Cancel",
                "Apply",
                "Drag a line end onto another use case.",
            ] {
                assert!(drawn.iter().any(|t| t == words), "{theme:?}: {words} in {drawn:?}");
            }
            assert_eq!(called(&h, INCLUDING), format!("Including use case: {}", goal(RESERVES[0])), "{theme:?}");
            assert_eq!(called(&h, INCLUDED), format!("Included use case: {}", goal(RESERVES[1])), "{theme:?}");
            assert_eq!([GO_INCLUDING, GO_INCLUDED].map(|id| called(&h, id)), ["Go to Reserve a book", "Go to Check availability"], "{theme:?}");
            assert_eq!(called(&h, SAID), "Reserve a book uses the behaviour of Check availability.", "{theme:?}");
            assert_eq!(said(&h, APPLY).unwrap().2, "Pick another use case first", "{theme:?}");
            at_rest(&h);
            assert!(unnamed(&h).is_empty(), "{theme:?}: {:?}", unnamed(&h));
            for none in ["workspace.properties.name", "workspace.properties.relationship.from", "workspace.properties.association.actor"] {
                assert!(!there(&h, none), "{theme:?}: an include has no {none}");
            }
            let order = [INCLUDING, INCLUDED, SAID, CANCEL].map(|id| rect_of(&h, id));
            assert!(order.windows(2).all(|w| w[0].bottom() < w[1].top()), "{theme:?}: {order:?}");
            let [cancel, apply, go] = [CANCEL, APPLY, GO_INCLUDED].map(|id| rect_of(&h, id));
            assert_eq!((cancel.width(), apply.width(), cancel.height()), (84.0, 88.0, 28.0), "{theme:?}");
            assert!(cancel.right() < apply.left() && (apply.right() - go.right()).abs() < 1.0, "{theme:?}: {apply:?} {go:?}");
        }
    });
}

#[test]
fn an_end_picked_moves_with_apply_and_comes_back_with_undo() {
    in_both_appearances(|theme| {
        for (select, to, now) in
            [(INCLUDED, "Look up a shelf", ["Reserve a book", "Look up a shelf"]), (INCLUDING, "Find a copy", ["Find a copy", "Check availability"])]
        {
            let (Lending { mut h, d, .. }, line) = begun(theme, SIZE);
            let before = rows_now(&h);
            pick(&mut h, select, &goal(to));
            assert_eq!(rows_now(&h), before, "{theme:?}: a pick alone changes nothing");
            assert_eq!(called(&h, SAID), format!("After Apply, {} uses the behaviour of {}.", now[0], now[1]), "{theme:?}");
            assert!(!off(&h, CANCEL) && !off(&h, APPLY), "{theme:?}");
            press(&mut h, APPLY);
            assert_eq!(ends(&h, &line), now, "{theme:?}");
            assert_eq!(called(&h, SAID), format!("{} uses the behaviour of {}.", now[0], now[1]), "{theme:?}");
            assert_eq!((selected(&h), includes(&h)), (vec![line.clone()], 1), "{theme:?}: the same include");
            at_rest(&h);
            let drawn = edges(&mut h, &d);
            assert!(drawn.len() == 1 && text(&drawn[0]["element"]) == line, "{theme:?}: its line goes along: {drawn:?}");
            let after = rows_now(&h);
            undo(&mut h);
            assert_eq!((rows_now(&h), ends(&h, &line)), (before, RESERVES.map(String::from)), "{theme:?}: one step back");
            redo(&mut h);
            assert_eq!(rows_now(&h), after, "{theme:?}");
        }
    });
}

#[test]
fn both_ends_picked_turn_an_include_round_in_one_step() {
    in_both_appearances(|theme| {
        let (Lending { mut h, .. }, line) = begun(theme, SIZE);
        let before = rows_now(&h);
        pick(&mut h, INCLUDING, &because("Check availability", "itself"));
        assert_eq!(called(&h, REFUSED), "A use case cannot include itself", "{theme:?}");
        let goals = listed(&mut h, INCLUDED);
        assert!(goals.contains(&because("Check availability", "itself")), "{theme:?}: beside the end picked, not the written one: {goals:?}");
        pick(&mut h, INCLUDED, &goal("Reserve a book"));
        assert_eq!(called(&h, SAID), "After Apply, Check availability uses the behaviour of Reserve a book.", "{theme:?}");
        assert!(!there(&h, REFUSED), "{theme:?}: the pair that results counts");
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &line), ["Check availability", "Reserve a book"], "{theme:?}");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one step back");
    });
}

#[test]
fn a_pick_given_up_or_of_the_same_end_changes_nothing() {
    in_both_appearances(|theme| {
        let (Lending { mut h, made, .. }, line) = begun(theme, SIZE);
        let (before, undone) = (rows_now(&h), undo_label(&h));
        pick(&mut h, INCLUDED, &goal("Check availability"));
        at_rest(&h);
        for way in ["Cancel", "Escape", "Cancel by keyboard", "the same ends again", "another element", "no element"] {
            pick(&mut h, INCLUDING, &goal("Renew a loan"));
            pick(&mut h, INCLUDED, &goal("Find a copy"));
            assert!(!off(&h, APPLY), "{theme:?} {way}");
            match way {
                "Cancel" => press(&mut h, CANCEL),
                "Escape" => tap(&mut h, Key::Escape),
                "Cancel by keyboard" => {
                    focus(&mut h, CANCEL);
                    tap(&mut h, Key::Enter);
                    assert!(has_keyboard(&h, INCLUDING), "{theme:?}: the keyboard stays in the panel");
                }
                "the same ends again" => {
                    pick(&mut h, INCLUDING, &goal("Reserve a book"));
                    assert!(!off(&h, APPLY), "{theme:?}: the included use case is picked still");
                    pick(&mut h, INCLUDED, &goal("Check availability"));
                }
                _ => {
                    select(&mut h, if way == "no element" { vec![] } else { vec![made["Member"].as_str()] }.as_slice());
                    select(&mut h, &[&line]);
                }
            }
            at_rest(&h);
            assert_eq!(called(&h, SAID), "Reserve a book uses the behaviour of Check availability.", "{theme:?} {way}");
            assert_eq!(rows_now(&h), before, "{theme:?} {way}");
            assert_eq!(selected(&h), vec![line.clone()], "{theme:?} {way}");
        }
        assert_eq!(undo_label(&h), undone, "{theme:?}: no step");
    });
}

#[test]
fn a_refused_pair_says_why_and_leaves_the_include_as_it_was() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (line, _) = included(&mut l, "Reserve a book", "Check availability");
        let (shelf, _) = included(&mut l, "Reserve a book", "Look up a shelf");
        let (looks, _) = included(&mut l, "Check availability", "Find a copy");
        let (copies, _) = included(&mut l, "Find a copy", "Look up a shelf");
        let Lending { mut h, .. } = l;
        let refusals = [
            (&line, INCLUDED, because("Look up a shelf", "included already"), "Reserve a book includes Look up a shelf already", &shelf),
            (&shelf, INCLUDING, because("Find a copy", "includes it already"), "Find a copy includes Look up a shelf already", &copies),
            (
                &copies,
                INCLUDED,
                because("Reserve a book", "would create a cycle"),
                "Reserve a book already includes Find a copy through Check availability. A use case cannot include itself, even through another use case.",
                &looks,
            ),
            (
                &line,
                INCLUDING,
                because("Find a copy", "would create a cycle"),
                "Check availability already includes Find a copy. A use case cannot include itself, even through another use case.",
                &looks,
            ),
        ];
        for (of, end, row, why, freed) in refusals {
            select(&mut h, &[of]);
            let (before, was) = (rows_now(&h), ends(&h, of));
            pick(&mut h, end, &row);
            assert_eq!(called(&h, REFUSED), why, "{theme:?}");
            assert!(!there(&h, SAID), "{theme:?}: {:?}", painted(&h));
            press(&mut h, APPLY);
            assert_eq!(called(&h, REFUSED), why, "{theme:?}: said again");
            assert!(!off(&h, CANCEL), "{theme:?}: the pick stays");
            assert_eq!((rows_now(&h), ends(&h, of)), (before.clone(), was), "{theme:?}");
            agent(&mut h, "element.remove", json!({ "ids": [freed] }));
            assert!(called(&h, SAID).starts_with("After Apply, "), "{theme:?}: free now");
            press(&mut h, APPLY);
            at_rest(&h);
            assert!(called(&h, SAID).contains(" uses the behaviour of "), "{theme:?}");
            undo(&mut h);
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}");
        }
    });
}

#[test]
fn the_lists_offer_every_use_case_told_apart_with_the_reason_where_one_cannot_be_taken() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        for (name, owner) in
            [("Shop.Check availability", "Shop"), ("貸出", "Rooms"), ("図書館の本を長い間にわたって借りて読み終えたら返却する", "Services")]
        {
            let id = added_goal(&mut l.h, &l.made[owner], name.rsplit('.').next().unwrap());
            l.made.insert(name, id);
        }
        let (line, _) = included(&mut l, "Reserve a book", "Check availability");
        included(&mut l, "Reserve a book", "Find a copy");
        included(&mut l, "Check availability", "Look up a shelf");
        included(&mut l, "Renew a loan", "Reserve a book");
        let Lending { mut h, made, .. } = l;
        select(&mut h, &[&line]);
        let free = ["Commerce platform › Services › Rooms › 貸出", "Commerce platform › Shop › Check availability"].map(String::from);
        let taken =
            [because("Renew a loan", "would create a cycle"), because("Reserve a book", "itself"), because("Find a copy", "included already")];
        let goals = listed(&mut h, INCLUDED);
        assert_eq!(goals.len(), 8, "{theme:?}: {goals:?}");
        let (open, shut) = goals.split_at(5);
        for goal in
            free.iter().chain(&[goal("Check availability"), goal("Look up a shelf"), goal("図書館の本を長い間にわたって借りて読み終えたら返却する")])
        {
            assert!(open.contains(goal), "{theme:?}: {goal} in {open:?}");
        }
        assert!(taken.iter().all(|row| shut.contains(row)), "{theme:?}: last in the list: {goals:?}");

        let goals = listed(&mut h, INCLUDING);
        let shut = &goals[goals.len() - 2..];
        for row in [because("Check availability", "itself"), because("Look up a shelf", "would create a cycle")] {
            assert!(shut.contains(&row), "{theme:?}: {row} in {goals:?}");
        }
        assert!(goals.contains(&goal("Renew a loan")), "{theme:?}: it includes the including one, which is no circle: {goals:?}");

        pick(&mut h, INCLUDING, &goal("Renew a loan"));
        let goals = listed(&mut h, INCLUDED);
        assert!(goals.contains(&because("Renew a loan", "itself")) && goals.contains(&because("Reserve a book", "included already")), "{goals:?}");
        assert!(goals.contains(&goal("Find a copy")), "{theme:?}: what the picked one includes counts: {goals:?}");
        press(&mut h, CANCEL);

        press(&mut h, INCLUDED);
        typed(&mut h, "shop check");
        assert_eq!(rows_of(&h, INCLUDED).into_iter().map(|(_, said)| said).collect::<Vec<_>>(), [free[1].clone()], "{theme:?}");
        tap(&mut h, Key::Enter);
        press(&mut h, APPLY);
        let of = |h: &Window| u::inclusions::ends(doc(h), doc(h).by_uuid(Uuid::parse(&line).unwrap()).unwrap()).1.map(|o| doc(h).uuid(o).unwrap());
        assert_eq!(of(&h).unwrap().to_string(), made["Shop.Check availability"], "{theme:?}: the one of two alike that was chosen");
    });
}

#[test]
fn an_agent_beside_a_pick_changes_what_the_panel_says() {
    in_both_appearances(|theme| {
        let begin = || {
            let (Lending { mut h, made, .. }, line) = begun(theme, SIZE);
            pick(&mut h, INCLUDED, &goal("Find a copy"));
            (h, made, line)
        };
        let (mut h, made, line) = begin();
        agent(&mut h, "uml.relationship.reconnect", json!({ "relationship": line, "end": "source", "class": made["Renew a loan"] }));
        assert_eq!(called(&h, SAID), "After Apply, Renew a loan uses the behaviour of Find a copy.", "{theme:?}: the agent's end");
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": made["Find a copy"], "name": "Fetch a copy" }));
        assert_eq!(called(&h, SAID), "After Apply, Renew a loan uses the behaviour of Fetch a copy.", "{theme:?}");
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &line), ["Renew a loan", "Fetch a copy"], "{theme:?}: the agent's end stays");

        let (mut h, made, line) = begin();
        agent(&mut h, "uml.relationship.reconnect", json!({ "relationship": line, "end": "target", "class": made["Find a copy"] }));
        at_rest(&h);
        assert_eq!(called(&h, SAID), "Reserve a book uses the behaviour of Find a copy.", "{theme:?}: true already");

        let (mut h, made, line) = begin();
        let back = agent(&mut h, "uml.include.add", json!({ "including": made["Find a copy"], "included": made["Reserve a book"] }));
        select(&mut h, &[&line]);
        pick(&mut h, INCLUDED, &because("Find a copy", "would create a cycle"));
        assert!(called(&h, REFUSED).starts_with("Find a copy already includes Reserve a book."), "{theme:?}: {}", called(&h, REFUSED));
        agent(&mut h, "element.remove", json!({ "ids": [back["id"]] }));
        assert_eq!(called(&h, SAID), "After Apply, Reserve a book uses the behaviour of Find a copy.", "{theme:?}");

        for (way, gone, told) in [
            ("Cancel", "Renew a loan", "The including use case you picked was removed in the meantime."),
            ("Escape", "Find a copy", "The included use case you picked was removed in the meantime."),
            ("Apply", "Renew a loan", "The including use case you picked was removed in the meantime."),
            ("both gone", "Renew a loan", MEANWHILE),
        ] {
            let (mut h, made, line) = begin();
            pick(&mut h, INCLUDING, &goal("Renew a loan"));
            agent(&mut h, "element.remove", json!({ "ids": [made[gone]] }));
            let picked = if gone == "Find a copy" { ["Renew a loan", "Check availability"] } else { ["Reserve a book", "Find a copy"] };
            let after = format!("After Apply, {} uses the behaviour of {}.", picked[0], picked[1]);
            assert_eq!(called(&h, SAID), after, "{theme:?} {way}: the other is picked still");
            if way == "both gone" {
                agent(&mut h, "element.remove", json!({ "ids": [made["Find a copy"]] }));
                at_rest(&h);
            }
            assert!(h.state().panels.notice.as_deref() == Some(told) && painted_has(&h, told), "{theme:?} {way}: {:?}", painted(&h));
            match way {
                "Cancel" => press(&mut h, CANCEL),
                "Escape" => tap(&mut h, Key::Escape),
                "Apply" => press(&mut h, APPLY),
                _ => select(&mut h, &[&made["Member"]]),
            }
            assert_eq!(h.state().panels.notice, None, "{theme:?} {way}: settled");
            select(&mut h, &[&line]);
            at_rest(&h);
            assert_eq!(ends(&h, &line), if way == "Apply" { picked } else { RESERVES }, "{theme:?} {way}");
        }

        for gone in ["the include", "Reserve a book", "Check availability"] {
            let (mut h, made, line) = begin();
            let before = rows_now(&h);
            agent(&mut h, "element.remove", json!({ "ids": [if gone == "the include" { &line } else { &made[gone] }] }));
            assert!(!there(&h, APPLY), "{theme:?} {gone}: the include went");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?} {gone}: nothing else was written");
            select(&mut h, &[&line]);
            at_rest(&h);
        }
    });
}

#[test]
fn a_pick_goes_to_no_other_relationship() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (line, _) = included(&mut l, "Reserve a book", "Check availability");
        let (other, _) = included(&mut l, "Renew a loan", "Check availability");
        let Lending { mut h, made, .. } = l;
        let joins = run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Renew a loan"] }));
        for next in [&other, &joins] {
            select(&mut h, &[&line]);
            pick(&mut h, INCLUDED, &goal("Find a copy"));
            let before = rows_now(&h);
            agent(&mut h, "view.select", json!({ "ids": [next] }));
            let base = if *next == joins { "association" } else { "include" };
            assert!(off(&h, &format!("workspace.properties.{base}.apply")), "{theme:?}");
            agent(&mut h, "view.select", json!({ "ids": [line] }));
            at_rest(&h);
            press(&mut h, INCLUDED);
            assert!(!rows_of(&h, INCLUDED).is_empty(), "{theme:?}");
            agent(&mut h, "view.select", json!({ "ids": [next] }));
            assert!(h.state().panels.menu.is_none(), "{theme:?}: the list goes with its include");
            assert_eq!(rows_now(&h), before, "{theme:?}");
        }
    });
}

#[test]
fn cancel_and_apply_stay_in_sight_of_a_small_window_after_every_pick() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, egui::vec2(1000.0, 600.0));
        let [first, second] =
            ["Hold every book that a reader of the library asks for until the week has ended", "Look whether each of the books asked for is there"];
        for name in [first, second] {
            let id = added_goal(&mut l.h, &l.made["Services"], name);
            l.made.insert(name, id);
        }
        let (line, _) = included(&mut l, "Reserve a book", "Check availability");
        let Lending { mut h, made, .. } = l;
        select(&mut h, &[&line]);
        let in_sight = |h: &Window, what: &str| {
            let body = h.state().panels.body.unwrap();
            for id in [CANCEL, APPLY] {
                assert!(body.contains_rect(rect_of(h, id)), "{theme:?} {what}: {id} at {:?} in {body:?}", rect_of(h, id));
            }
        };
        pick(&mut h, INCLUDING, &goal("Renew a loan"));
        in_sight(&h, "one end");
        pick(&mut h, INCLUDED, &goal(second));
        in_sight(&h, "both ends");
        pick(&mut h, INCLUDING, &goal(first));
        in_sight(&h, "another including use case");
        agent(&mut h, "uml.include.add", json!({ "including": made[second], "included": made[first] }));
        select(&mut h, &[&line]);
        pick(&mut h, INCLUDING, &goal(first));
        pick(&mut h, INCLUDED, &because(second, "would create a cycle"));
        assert!(there(&h, REFUSED), "{theme:?}");
        in_sight(&h, "refused");
        agent(&mut h, "element.remove", json!({ "ids": [made[second]] }));
        assert!(h.state().panels.notice.is_some(), "{theme:?}");
        in_sight(&h, "beside a notice");
    });
}

#[test]
fn the_keyboard_alone_picks_applies_and_goes() {
    in_both_appearances(|theme| {
        let (Lending { mut h, made, .. }, line) = begun(theme, SIZE);
        focus(&mut h, INCLUDING);
        let mut stops = Vec::new();
        for _ in 0..3 {
            tap(&mut h, Key::Tab);
            stops.push([GO_INCLUDING, INCLUDED, GO_INCLUDED].into_iter().find(|id| has_keyboard(&h, id)));
        }
        assert_eq!(stops, [Some(GO_INCLUDING), Some(INCLUDED), Some(GO_INCLUDED)], "{theme:?}");
        assert!(outlined(&h, GO_INCLUDED), "{theme:?}");
        focus(&mut h, INCLUDED);
        tap(&mut h, Key::Enter);
        typed(&mut h, "copy desk");
        assert_eq!(rows_of(&h, INCLUDED).into_iter().map(|(_, said)| said).collect::<Vec<_>>(), [goal("Find a copy")], "{theme:?}");
        tap(&mut h, Key::Enter);
        assert!(has_keyboard(&h, INCLUDED), "{theme:?}");
        for id in [GO_INCLUDED, CANCEL, APPLY] {
            tap(&mut h, Key::Tab);
            assert!(has_keyboard(&h, id) && outlined(&h, id), "{theme:?}: {id}");
        }
        tap(&mut h, Key::Enter);
        assert_eq!(ends(&h, &line), ["Reserve a book", "Find a copy"], "{theme:?}");
        assert!(has_keyboard(&h, INCLUDING), "{theme:?}: the keyboard stays in the panel");
        tap(&mut h, Key::Tab);
        tap(&mut h, Key::Enter);
        assert_eq!(selected(&h), [made["Reserve a book"].clone()], "{theme:?}");
    });
}

#[test]
fn going_to_an_end_selects_it_and_brings_it_into_view() {
    in_both_appearances(|theme| {
        let (Lending { mut h, made, .. }, _) = begun(theme, SIZE);
        let far = run(&mut h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": made["Services"], "name": "Far" }));
        let node = place(&mut h, &far, &made["Look up a shelf"], 4000, 3000);
        open(&mut h, &far);
        let line = run(&mut h, "uml.include.add", json!({ "including": made["Reserve a book"], "included": made["Look up a shelf"] }));
        (h.state_mut().canvas.pan, h.state_mut().canvas.zoom) = (egui::vec2(0.0, 0.0), 0.5);
        h.state_mut().explorer.expanded.clear();
        select(&mut h, &[&line]);
        assert!(!there(&h, &node_id(&node)) && !there(&h, &row(&made["Look up a shelf"])), "{theme:?}: out of sight");
        press(&mut h, GO_INCLUDED);
        h.run_steps(3);
        assert_eq!(selected(&h), [made["Look up a shelf"].clone()], "{theme:?}");
        assert!(there(&h, &node_id(&node)) && there(&h, &row(&made["Look up a shelf"])), "{theme:?}: on the canvas and in Models");
        select(&mut h, &[&line]);
        pick(&mut h, INCLUDING, &goal("Renew a loan"));
        press(&mut h, GO_INCLUDING);
        h.run_steps(3);
        assert_eq!(selected(&h), [made["Renew a loan"].clone()], "{theme:?}: the use case that the select shows");
    });
}

#[test]
fn an_older_version_shows_an_include_and_leads_on_but_changes_nothing() {
    in_both_appearances(|theme| {
        let (Lending { mut h, made, .. }, line) = begun(theme, SIZE);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let earlier = rows_now(&h);
        pick(&mut h, INCLUDED, &goal("Find a copy"));
        archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), "yesterday".into());
        h.run_steps(30);
        assert!(painted_has(&h, "Finish or cancel your edit first.") && !h.state().is_held(), "{theme:?}: a pick is open");
        press(&mut h, CANCEL);
        begin_hold(&mut h, "a version not read");
        press(&mut h, INCLUDED);
        assert!(h.state().panels.menu.is_none(), "{theme:?}: held");
        end_hold(&mut h, &host, "a version not read");
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        let before = rows_now(&h);
        select(&mut h, &[&line]);
        h.run_steps(3);
        assert_eq!(called(&h, INCLUDING), format!("Including use case: {}", goal(RESERVES[0])), "{theme:?}");
        assert_eq!(called(&h, INCLUDED), format!("Included use case: {}", goal(RESERVES[1])), "{theme:?}");
        assert_eq!(called(&h, SAID), "Reserve a book uses the behaviour of Check availability.", "{theme:?}");
        assert!(!there(&h, APPLY) && !there(&h, CANCEL) && !painted_has(&h, "Drag a line end onto another use case."), "{theme:?}");
        press(&mut h, INCLUDING);
        assert!(h.state().panels.menu.is_none(), "{theme:?}");
        press(&mut h, GO_INCLUDED);
        h.run_steps(3);
        assert_eq!(selected(&h), [made["Check availability"].clone()], "{theme:?}");
        press(&mut h, &format!("{INCLUDES}{line}"));
        h.run_steps(3);
        assert_eq!(selected(&h), vec![line.clone()], "{theme:?}: its rows lead on too");
        assert_eq!(rows_now(&h), before, "{theme:?}");
    });
}

#[test]
fn a_circle_and_a_pair_twice_from_a_file_are_opened_by_moving_an_end() {
    in_both_appearances(|theme| {
        let Lending { h, made, .. } = reserving(theme, SIZE);
        let mut lines = Vec::new();
        let mut h = with_store(&h, theme, SIZE, |st| {
            let [reserve, check, renew, shelf] =
                [RESERVES[0], RESERVES[1], "Renew a loan", "Look up a shelf"].map(|name| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap());
            for (including, included, name) in [(reserve, check, "looks first"), (check, reserve, ""), (renew, shelf, ""), (renew, shelf, "twice")] {
                let i = st.create(u::INCLUDE).unwrap();
                st.set(i, u::named_element::NAME, Value::Str(name.into())).unwrap();
                st.set(i, u::include::ADDITION, Value::Ref(included)).unwrap();
                st.push(including, u::use_case::INCLUDE, Value::Ref(i)).unwrap();
                lines.push(st.uuid(i).unwrap().to_string());
            }
        });
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        select(&mut h, &[&lines[0]]);
        for words in ["looks first", "Include · Commerce platform › Services", "Reserve a book uses the behaviour of Check availability."] {
            assert!(painted(&h).iter().any(|t| t == words), "{theme:?}: {words} in {:?}", painted(&h));
        }
        for (line, now) in [(&lines[0], RESERVES), (&lines[3], ["Renew a loan", "Look up a shelf"])] {
            select(&mut h, &[line]);
            for (end, name) in [INCLUDING, INCLUDED].into_iter().zip(now) {
                let goals = listed(&mut h, end);
                assert!(goals.contains(&goal(name)), "{theme:?}: no reason against the end that is there: {goals:?}");
            }
        }
        select(&mut h, &[&lines[0]]);
        pick(&mut h, INCLUDED, &goal("Find a copy"));
        press(&mut h, APPLY);
        assert_eq!(
            (ends(&h, &lines[0]), notice(&h)),
            (["Reserve a book", "Find a copy"].map(String::from), None),
            "{theme:?}: the way out of a circle"
        );
        undo(&mut h);
    });
}

#[test]
fn a_use_case_without_a_name_reads_the_same_in_the_lists_the_sentence_and_the_rows() {
    let Lending { h, made, .. } = reserving(ThemeKind::Light, SIZE);
    let mut h = with_store(&h, ThemeKind::Light, SIZE, |st| {
        let [check, member] = ["Check availability", "Member"].map(|name| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap());
        for o in [check, member] {
            st.set(o, u::named_element::NAME, Value::Str("".into())).unwrap();
        }
    });
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    let line = run(&mut h, "uml.include.add", json!({ "including": made["Reserve a book"], "included": made["Check availability"] }));
    run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Reserve a book"] }));
    select(&mut h, &[&line]);
    assert_eq!(called(&h, INCLUDED), "Included use case: Commerce platform › Services › Unnamed");
    assert_eq!(called(&h, SAID), "Reserve a book uses the behaviour of Unnamed.");
    select(&mut h, &[&made["Reserve a book"]]);
    let services = "Commerce platform › Services";
    assert_eq!(rows(&h), [format!("Unnamed · Association · {services}"), format!("Unnamed · Include · {services}")]);
}

fn rows(h: &Window) -> Vec<String> {
    let listed = |id: &String| id.starts_with(ASSOCIATIONS) || id.starts_with(INCLUDES);
    ids(h).into_iter().filter(listed).map(|id| called(h, &id)).collect()
}

#[test]
fn a_goal_lists_what_it_includes_and_what_includes_it_beside_its_actors() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        let (first, _) = included(&mut l, "Reserve a book", "Check availability");
        let (second, _) = included(&mut l, "Renew a loan", "Check availability");
        let (third, _) = included(&mut l, "Check availability", "Find a copy");
        let Lending { mut h, made, .. } = l;
        let joins = run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Check availability"] }));
        select(&mut h, &[&made["Check availability"]]);
        let services = "Commerce platform › Services";
        let want = [
            format!("Find a copy · Include · {services} › Desk"),
            format!("Member · Association · {services}"),
            format!("Renew a loan · Included by · {services}"),
            format!("Reserve a book · Included by · {services}"),
        ];
        assert_eq!(rows(&h), want, "{theme:?}");
        let drawn = painted(&h);
        let words = |word: &str| drawn.iter().filter(|t| *t == word).count();
        assert_eq!(["Include", "Included by", "Association"].map(words), [1, 2, 1], "{theme:?}: {drawn:?}");
        assert!(painted_has(&h, "Relationships · 4") && unnamed(&h).is_empty(), "{theme:?}: {:?}", unnamed(&h));

        for (line, said) in
            [(&third, "Check availability uses the behaviour of Find a copy."), (&second, "Renew a loan uses the behaviour of Check availability.")]
        {
            select(&mut h, &[&made["Check availability"]]);
            press(&mut h, &format!("{INCLUDES}{line}"));
            assert_eq!((selected(&h), called(&h, SAID)), (vec![line.clone()], said.to_string()), "{theme:?}");
        }
        press(&mut h, GO_INCLUDED);
        focus(&mut h, &format!("{ASSOCIATIONS}{joins}"));
        tap(&mut h, Key::Tab);
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, &format!("{INCLUDES}{first}")) && outlined(&h, &format!("{INCLUDES}{first}")), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert_eq!(selected(&h), vec![first.clone()], "{theme:?}");

        select(&mut h, &[&made["Member"]]);
        assert_eq!(rows(&h), [format!("Check availability · Association · {services}")], "{theme:?}");
        select(&mut h, &[&made["Look up a shelf"]]);
        let none = "No actor takes part in this use case yet, and no include joins it to another one.";
        assert!(rows(&h).is_empty() && painted_has(&h, none) && painted_has(&h, "Relationships · 0"), "{theme:?}: {:?}", painted(&h));
        agent(&mut h, "uml.include.add", json!({ "including": made["Look up a shelf"], "included": made["Find a copy"] }));
        select(&mut h, &[&made["Look up a shelf"]]);
        assert!(!painted_has(&h, "No actor takes part") && painted_has(&h, "Relationships · 1"), "{theme:?}: {:?}", painted(&h));
    });
}

#[test]
fn rows_of_one_name_say_where_each_is_and_keep_their_word() {
    in_both_appearances(|theme| {
        let mut l = reserving(theme, SIZE);
        for (key, owner) in [("Shop.Check availability", "Shop"), ("Rooms.Check availability", "Rooms")] {
            let id = added_goal(&mut l.h, &l.made[owner], "Check availability");
            l.made.insert(key, id);
        }
        let Lending { h, made, .. } = l;
        let twice = ["Look up a shelf", "looks twice"];
        let mut h = with_store(&h, theme, SIZE, |st| {
            let of = |st: &archforge_mof::Store, name: &str| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap();
            for (including, included, name) in [
                ("Reserve a book", "Check availability", ""),
                ("Reserve a book", "Shop.Check availability", ""),
                ("Rooms.Check availability", "Reserve a book", ""),
                ("Reserve a book", twice[0], ""),
                ("Reserve a book", twice[0], twice[1]),
            ] {
                let (including, included) = (of(st, including), of(st, included));
                let i = st.create(u::INCLUDE).unwrap();
                st.set(i, u::named_element::NAME, Value::Str(name.into())).unwrap();
                st.set(i, u::include::ADDITION, Value::Ref(included)).unwrap();
                st.push(including, u::use_case::INCLUDE, Value::Ref(i)).unwrap();
            }
        });
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        select(&mut h, &[&made["Reserve a book"]]);
        let drawn = painted(&h);
        for told in ["Commerce platform › Services", "Commerce platform › Shop", "… › Services › Rooms", twice[1]] {
            assert!(drawn.iter().any(|t| t == told), "{theme:?}: {told} in {drawn:?}");
        }
        let words = |word: &str| drawn.iter().filter(|t| *t == word).count();
        assert_eq!(["Include", "Included by"].map(words), [4, 1], "{theme:?}: each keeps its word: {drawn:?}");
        let listed: Vec<egui::Rect> = ids(&h).iter().filter(|id| id.starts_with(INCLUDES)).map(|id| rect_of(&h, id)).collect();
        assert!(listed.len() == 5 && listed.windows(2).all(|w| (w[0].bottom() - w[1].top()).abs() < 0.5), "{theme:?}: {listed:?}");
    });
}

#[test]
fn two_hundred_use_cases_that_include_one_are_all_listed_and_reached() {
    in_both_appearances(|theme| {
        let Lending { mut h, made, .. } = reserving(theme, SIZE);
        let mut last = String::new();
        for n in 0..200 {
            let s = h.state_mut().session.as_mut().unwrap();
            let goal = s.execute("uml.use-case.add", &json!({ "owner": made["Shop"], "name": format!("Goal {n:03}") })).unwrap().value["id"].clone();
            let line = s.execute("uml.include.add", &json!({ "including": goal, "included": made["Check availability"] })).unwrap();
            last = line.value["id"].as_str().unwrap().into();
        }
        select(&mut h, &[&made["Check availability"]]);
        assert!(painted_has(&h, "Relationships · 200"), "{theme:?}");
        let at = reached_in_properties(&mut h, &format!("{INCLUDES}{last}"));
        click(&mut h, at);
        assert_eq!(called(&h, SAID), "Goal 199 uses the behaviour of Check availability.", "{theme:?}");
    });
}

#[test]
fn the_panel_is_whole_in_every_language() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let mut l = reserving(ThemeKind::Light, SIZE);
        let (line, _) = included(&mut l, "Reserve a book", "Check availability");
        included(&mut l, "Reserve a book", "Look up a shelf");
        included(&mut l, "Renew a loan", "Reserve a book");
        let Lending { mut h, made, .. } = l;
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        h.state_mut().state.language = lang.code.into();
        select(&mut h, &[]);
        let elsewhere = cut_short(&h);
        let english = [
            "Included by",
            "Relationships",
            "takes part",
            "uses the behaviour",
            "use case",
            "After Apply",
            "Go to ",
            "includes",
            "itself",
            "already",
            "create a cycle",
            "Pick another",
            "Drag a line",
        ];
        let whole = |h: &Window, what: &str| {
            let cut: Vec<_> = cut_short(h).into_iter().filter(|c| !elsewhere.contains(c)).collect();
            assert_eq!((cut, unnamed(h)), (Vec::new(), Vec::new()), "{}: {what}", lang.code);
            let said: Vec<String> = ids(h).iter().filter_map(|id| said(h, id)).map(|(name, _, why)| name + &why).collect();
            let all = [said, painted(h)].concat();
            let left: Vec<_> = all.iter().filter(|t| english.iter().any(|e| t.contains(e))).collect();
            assert!(lang.code == "en" || left.is_empty(), "{}: {what}: {left:?}", lang.code);
        };
        for goal in ["Reserve a book", "Check availability", "Find a copy"] {
            select(&mut h, &[&made[goal]]);
            whole(&h, goal);
        }
        select(&mut h, &[&line]);
        whole(&h, "at rest");
        let row_called = |h: &Window, end: &str, name: &str| rows_of(h, end).into_iter().find(|(_, said)| said.contains(name)).unwrap();
        for (end, name) in [(INCLUDED, "Look up a shelf"), (INCLUDED, "Renew a loan"), (INCLUDED, "Reserve a book"), (INCLUDED, "Find a copy")] {
            press(&mut h, end);
            whole(&h, "the list");
            let at = row_called(&h, end, name).0;
            press(&mut h, &at);
            whole(&h, name);
            press(&mut h, CANCEL);
        }
        for (end, name) in [(INCLUDING, "Renew a loan"), (INCLUDED, "Find a copy")] {
            press(&mut h, end);
            let at = row_called(&h, end, name).0;
            press(&mut h, &at);
            agent(&mut h, "element.remove", json!({ "ids": [made[name]] }));
            assert!(h.state().panels.notice.is_some(), "{}: {name}", lang.code);
            whole(&h, "gone");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn select_all_and_delete_leave_the_diagram_alone_while_a_list_is_open() {
    in_both_appearances(|theme| {
        let (Lending { mut h, .. }, line) = begun(theme, SIZE);
        let before = rows_now(&h);
        for id in [INCLUDING, INCLUDED] {
            press(&mut h, id);
            key(&mut h, Key::A, egui::Modifiers::COMMAND);
            tap(&mut h, Key::Delete);
            assert!(h.state().panels.menu.is_some(), "{theme:?} {id}");
            assert_eq!((selected(&h), rows_now(&h)), (vec![line.clone()], before.clone()), "{theme:?} {id}");
            tap(&mut h, Key::Escape);
            assert!(h.state().panels.menu.is_none() && selected(&h) == [line.clone()], "{theme:?} {id}");
        }
    });
}

#[test]
#[ignore = "a measurement, in release"]
fn a_thousand_goals_in_a_chain_cost_no_screen_refresh() {
    let (Lending { mut h, made, .. }, line) = begun(ThemeKind::Light, SIZE);
    let mut last = made["Check availability"].clone();
    for n in 0..1000 {
        let s = h.state_mut().session.as_mut().unwrap();
        let goal = s.execute("uml.use-case.add", &json!({ "owner": made["Shop"], "name": format!("Goal {n:04}") })).unwrap().value["id"].clone();
        s.execute("uml.include.add", &json!({ "including": last, "included": goal })).unwrap();
        last = goal.as_str().unwrap().into();
    }
    let mut times: Vec<(&str, f64)> = Vec::new();
    for _ in 0..5 {
        h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [line] })).unwrap();
        times.push(("the include", slowest(&mut h)));
        for end in [INCLUDING, INCLUDED] {
            press(&mut h, end);
            times.push(("1,005 use cases offered", slowest(&mut h)));
            h.event(egui::Event::Text("999".into()));
            times.push(("narrowed", slowest(&mut h)));
            tap(&mut h, Key::Enter);
            times.push(("picked", slowest(&mut h)));
            press(&mut h, CANCEL);
        }
    }
    println!("{times:#?}");
    let bar = if cfg!(debug_assertions) { 200.0 } else { 16.0 };
    assert!(times.iter().all(|(_, ms)| *ms <= bar), "{times:?}");
}
