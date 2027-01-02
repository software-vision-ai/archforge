use super::actor_figures::open;
use super::actor_properties::{begin_hold, end_hold, focus, outlined};
use super::actors::{agent, row};
use super::effective::cut_short;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, doc, library, run, select, slowest, tap, typed, undo, with_store};
use super::*;
use archforge_mof::{Obj, Store, Uuid, Value};
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::{said, unnamed};
use archforge_uml as u;
use egui::Key;
use serde_json::json;
use std::collections::BTreeMap;

type Window = Harness<'static, Shell>;
type Made = BTreeMap<&'static str, String>;

pub(super) const ACTOR: &str = "workspace.properties.association.actor";
pub(super) const GOAL: &str = "workspace.properties.association.use-case";
pub(super) const GO_ACTOR: &str = "workspace.properties.association.actor.go";
pub(super) const GO_GOAL: &str = "workspace.properties.association.use-case.go";
pub(super) const SAID: &str = "workspace.properties.association.said";
const REFUSED: &str = "workspace.properties.association.refused";
const CANCEL: &str = "workspace.properties.association.cancel";
pub(super) const APPLY: &str = "workspace.properties.association.apply";
const LISTED: &str = "workspace.properties.associations";
const AGAIN: &str = "This actor and this use case are associated already";

fn shown(h: &mut Window) {
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    h.run();
}

fn lending_in(theme: ThemeKind, size: egui::Vec2) -> (Window, Made) {
    let (mut h, mut made) = library(theme, size);
    shown(&mut h);
    for (name, package) in [("Member", "Services"), ("Librarian", "Services"), ("Shop.Member", "Shop")] {
        let called = name.rsplit('.').next().unwrap();
        made.insert(name, run(&mut h, "uml.actor.add", json!({ "package": made[package], "name": called })));
    }
    for (name, owner) in [("Lend a book", "Services"), ("Renew a loan", "Services"), ("Scan the book", "Desk"), ("Shop.Lend a book", "Shop")] {
        let called = name.rsplit('.').next().unwrap();
        made.insert(name, run(&mut h, "uml.use-case.add", json!({ "owner": made[owner], "name": called })));
    }
    for (line, name, actor, goal) in
        [("borrows", "borrows", "Member", "Lend a book"), ("lends", "", "Librarian", "Lend a book"), ("renews", "", "Member", "Renew a loan")]
    {
        made.insert(line, run(&mut h, "uml.association.add", json!({ "from": made[actor], "to": made[goal], "name": name })));
    }
    select(&mut h, &[]);
    (h, made)
}

fn lending(theme: ThemeKind) -> (Window, Made) {
    lending_in(theme, SIZE)
}

pub(super) fn called(h: &Window, id: &str) -> String {
    said(h, id).unwrap_or_else(|| panic!("no {id} in {:?}", ids(h))).0
}

pub(super) fn off(h: &Window, id: &str) -> bool {
    said(h, id).unwrap_or_else(|| panic!("no {id}")).1
}

pub(super) fn there(h: &Window, id: &str) -> bool {
    ids(h).iter().any(|i| i == id)
}

pub(super) fn rows_of(h: &Window, select: &str) -> Vec<(String, String)> {
    use egui_kittest::kittest::NodeT as _;
    let items = |n: &egui_kittest::Node| n.accesskit_node().role() == egui::accesskit::Role::MenuItem;
    let said: Vec<(egui::Rect, String)> =
        h.root().children_recursive().filter(items).map(|n| (n.rect(), n.accesskit_node().label().unwrap_or_default())).collect();
    let row = |id: &String| id.strip_prefix(&format!("{select}.")).is_some_and(|at| at.parse::<usize>().is_ok());
    let at = |id: &str| said.iter().find(|(place, _)| place.contains(rect_of(h, id).center())).map(|(_, said)| said.clone());
    ids(h).into_iter().filter(row).map(|id| (id.clone(), at(&id).unwrap_or_else(|| panic!("{id} says nothing")))).collect()
}

pub(super) fn listed(h: &mut Window, select: &str) -> Vec<String> {
    press(h, select);
    let rows = rows_of(h, select).into_iter().map(|(_, said)| said).collect();
    tap(h, Key::Escape);
    rows
}

pub(super) fn pick(h: &mut Window, select: &str, path: &str) {
    press(h, select);
    let rows = rows_of(h, select);
    let row = rows.iter().find(|(_, said)| said == path).unwrap_or_else(|| panic!("no {path}: {rows:?}")).0.clone();
    press(h, &row);
}

fn ends(h: &Window, line: &str) -> [String; 2] {
    let st = doc(h);
    let of = archforge_uml::participations::of(st, st.by_uuid(archforge_mof::Uuid::parse(line).unwrap()).unwrap()).unwrap();
    [of.actor, of.goal].map(|o| st.uuid(o).unwrap().to_string())
}

pub(super) fn has_keyboard(h: &Window, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(id)))
}

fn redo(h: &mut Window) {
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
}

fn selected(h: &Window) -> Vec<String> {
    let s = h.state().session.as_ref().unwrap();
    s.view().selection.iter().map(|o| s.doc().uuid(*o).unwrap().to_string()).collect()
}

fn at_rest(h: &Window) {
    assert!(off(h, CANCEL) && off(h, APPLY), "nothing was picked");
}

#[test]
fn an_association_shows_its_actor_its_use_case_and_what_they_do() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        agent(&mut h, "view.select", json!({ "ids": [made["lends"]] }));
        let painted_now = painted(&h);
        for text in [
            "Association",
            "Commerce platform › Services",
            "Name",
            "Actor",
            "Use case",
            "… › Services › Librarian",
            "… › Services › Lend a book",
            "Librarian participates in Lend a book.",
            "Cancel",
            "Apply",
        ] {
            assert!(painted_now.iter().any(|t| t == text), "{theme:?}: {text} in {painted_now:?}");
        }
        assert_eq!(called(&h, ACTOR), "Actor: Commerce platform › Services › Librarian", "{theme:?}");
        assert_eq!(called(&h, GOAL), "Use case: Commerce platform › Services › Lend a book", "{theme:?}");
        assert_eq!([GO_ACTOR, GO_GOAL].map(|id| called(&h, id)), ["Go to Librarian", "Go to Lend a book"], "{theme:?}");
        assert_eq!(called(&h, SAID), "Librarian participates in Lend a book.", "{theme:?}");
        let name = rect_of(&h, "workspace.properties.name");
        let heads = |(text, at): &(String, egui::Rect)| text == "Association" && (at.left() - name.left()).abs() < 2.0 && at.bottom() < name.top();
        let headed = text_boxes(&h).into_iter().filter(heads).count();
        assert_eq!(headed, 2, "{theme:?}: the kind stands where a name would, and over its section");
        at_rest(&h);
        assert!(unnamed(&h).is_empty(), "{theme:?}: {:?}", unnamed(&h));
        let order = [ACTOR, GOAL, SAID, CANCEL].map(|id| rect_of(&h, id));
        assert!(order.windows(2).all(|w| w[0].bottom() < w[1].top()), "{theme:?}: {order:?}");
        let [cancel, apply, goal_go] = [CANCEL, APPLY, GO_GOAL].map(|id| rect_of(&h, id));
        assert_eq!((cancel.width(), apply.width(), cancel.height()), (84.0, 88.0, 28.0), "{theme:?}");
        assert!(cancel.right() < apply.left() && (apply.right() - goal_go.right()).abs() < 1.0, "{theme:?}: {apply:?} {goal_go:?}");
        for part in ["role", "multiplicity", "modifiers", "navigable", "aggregation"] {
            assert!(!ids(&h).iter().any(|id| id.ends_with(part)), "{theme:?}: no {part}");
        }
        select(&mut h, &[&made["borrows"]]);
        for text in ["borrows", "Association · Commerce platform › Services", "Member participates in Lend a book."] {
            assert!(painted(&h).iter().any(|t| t == text), "{theme:?}: {text} in {:?}", painted(&h));
        }
    });
}

#[test]
fn an_end_picked_moves_with_apply_and_comes_back_with_undo() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        agent(&mut h, "uml.association.set-end", json!({ "association": made["borrows"], "end": 0, "role": "borrower", "multiplicity": "1..3" }));
        select(&mut h, &[&made["borrows"]]);
        let before = rows_now(&h);
        pick(&mut h, GOAL, "Commerce platform › Services › Desk › Scan the book");
        assert_eq!(rows_now(&h), before, "{theme:?}: a pick alone changes nothing");
        assert_eq!(called(&h, GOAL), "Use case: Commerce platform › Services › Desk › Scan the book", "{theme:?}");
        assert_eq!(called(&h, SAID), "After Apply, Member participates in Scan the book.", "{theme:?}");
        assert!(!off(&h, CANCEL) && !off(&h, APPLY), "{theme:?}");
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &made["borrows"]), [&made["Member"], &made["Scan the book"]].map(String::clone), "{theme:?}");
        assert_eq!(called(&h, SAID), "Member participates in Scan the book.", "{theme:?}");
        assert_eq!(selected(&h), [made["borrows"].clone()], "{theme:?}");
        at_rest(&h);
        let all = agent(&mut h, "uml.relationship.list", json!({ "class": made["Member"] }));
        let kept = all["relationships"].as_array().unwrap().iter().find(|r| r["id"] == json!(made["borrows"])).unwrap().clone();
        assert_eq!((&kept["ends"][0]["role"], &kept["ends"][0]["multiplicity"]), (&json!("borrower"), &json!("1..3")), "{theme:?}: {kept}");
        let after = rows_now(&h);
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one step back");
        assert_eq!(called(&h, SAID), "Member participates in Lend a book.", "{theme:?}");
        redo(&mut h);
        assert_eq!(rows_now(&h), after, "{theme:?}");
    });
}

#[test]
fn both_ends_picked_move_in_one_step_past_a_pair_there_already() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        run(&mut h, "uml.association.add", json!({ "from": made["Librarian"], "to": made["Scan the book"] }));
        select(&mut h, &[&made["renews"]]);
        let before = rows_now(&h);
        pick(&mut h, GOAL, "Commerce platform › Services › Lend a book · associated already");
        assert_eq!(called(&h, REFUSED), AGAIN, "{theme:?}: Member lends already");
        pick(&mut h, ACTOR, "Commerce platform › Shop › Member");
        assert_eq!(called(&h, SAID), "After Apply, Member participates in Lend a book.", "{theme:?}");
        assert!(!there(&h, REFUSED), "{theme:?}");
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &made["renews"]), [&made["Shop.Member"], &made["Lend a book"]].map(String::clone), "{theme:?}");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one step back");
    });
}

#[test]
fn a_pick_given_up_or_of_the_same_end_changes_nothing() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        select(&mut h, &[&made["borrows"]]);
        let before = rows_now(&h);
        let undone = h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
        pick(&mut h, ACTOR, "Commerce platform › Services › Member");
        at_rest(&h);
        for way in ["Cancel", "Escape", "Cancel by keyboard", "the same end again", "another element", "no element"] {
            pick(&mut h, ACTOR, "Commerce platform › Shop › Member");
            pick(&mut h, GOAL, "Commerce platform › Services › Renew a loan");
            assert!(!off(&h, APPLY), "{theme:?} {way}");
            match way {
                "Cancel" => press(&mut h, CANCEL),
                "Escape" => tap(&mut h, Key::Escape),
                "Cancel by keyboard" => {
                    focus(&mut h, CANCEL);
                    tap(&mut h, Key::Enter);
                    assert!(has_keyboard(&h, ACTOR), "{theme:?}: the keyboard stays in the panel");
                }
                "the same end again" => {
                    pick(&mut h, ACTOR, "Commerce platform › Services › Member · associated already");
                    assert!(!off(&h, APPLY), "{theme:?}: the use case is picked still");
                    pick(&mut h, GOAL, "Commerce platform › Services › Lend a book");
                }
                _ => {
                    select(&mut h, if way == "no element" { vec![] } else { vec![made["Member"].as_str()] }.as_slice());
                    select(&mut h, &[&made["borrows"]]);
                }
            }
            at_rest(&h);
            assert_eq!(called(&h, SAID), "Member participates in Lend a book.", "{theme:?} {way}");
            assert_eq!(rows_now(&h), before, "{theme:?} {way}");
            assert_eq!(selected(&h), [made["borrows"].clone()], "{theme:?} {way}");
        }
        assert_eq!(h.state().session.as_ref().unwrap().undo_label().map(str::to_string), undone, "{theme:?}: no step");
    });
}

#[test]
fn the_keyboard_alone_picks_applies_and_goes() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        select(&mut h, &[&made["borrows"]]);
        focus(&mut h, "workspace.properties.name");
        let mut stops = Vec::new();
        for _ in 0..4 {
            tap(&mut h, Key::Tab);
            stops.push([ACTOR, GO_ACTOR, GOAL, GO_GOAL].into_iter().find(|id| has_keyboard(&h, id)));
        }
        assert_eq!(stops, [Some(ACTOR), Some(GO_ACTOR), Some(GOAL), Some(GO_GOAL)], "{theme:?}");
        assert!(outlined(&h, GO_GOAL), "{theme:?}");
        focus(&mut h, GOAL);
        tap(&mut h, Key::Enter);
        typed(&mut h, "scan desk");
        assert_eq!(rows_of(&h, GOAL).into_iter().map(|(_, said)| said).collect::<Vec<_>>(), ["Commerce platform › Services › Desk › Scan the book"]);
        tap(&mut h, Key::Enter);
        assert!(has_keyboard(&h, GOAL), "{theme:?}");
        for id in [GO_GOAL, CANCEL, APPLY] {
            tap(&mut h, Key::Tab);
            assert!(has_keyboard(&h, id) && outlined(&h, id), "{theme:?}: {id}");
        }
        tap(&mut h, Key::Enter);
        assert_eq!(ends(&h, &made["borrows"])[1], made["Scan the book"], "{theme:?}");
        assert!(has_keyboard(&h, ACTOR), "{theme:?}: the keyboard stays in the panel");
        tap(&mut h, Key::Tab);
        tap(&mut h, Key::Enter);
        assert_eq!(selected(&h), [made["Member"].clone()], "{theme:?}");
    });
}

fn joined(st: &mut Store, package: Obj, types: [Obj; 2], name: &str) -> (Obj, [Obj; 2]) {
    let a = st.create(u::ASSOCIATION).unwrap();
    st.set(a, u::named_element::NAME, Value::Str(name.into())).unwrap();
    st.push(package, u::package::PACKAGED_ELEMENT, Value::Ref(a)).unwrap();
    let ends = types.map(|ty| {
        let end = st.create(u::PROPERTY).unwrap();
        st.set(end, u::typed_element::TYPE, Value::Ref(ty)).unwrap();
        st.push(a, u::association::MEMBER_END, Value::Ref(end)).unwrap();
        st.push(a, u::association::OWNED_END, Value::Ref(end)).unwrap();
        end
    });
    (a, ends)
}

fn from_a_file(h: &Window, theme: ThemeKind, made: &Made, change: impl FnOnce(&mut Store, &dyn Fn(&Store, &str) -> Obj) -> Obj) -> (Window, String) {
    let mut line = String::new();
    let mut h = with_store(h, theme, SIZE, |st| {
        let a = change(st, &|st, name| st.by_uuid(Uuid::parse(&made[name]).unwrap()).unwrap());
        line = st.uuid(a).unwrap().to_string();
    });
    shown(&mut h);
    (h, line)
}

#[test]
fn a_refused_pair_says_why_and_leaves_the_association_as_it_was() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        select(&mut h, &[&made["renews"]]);
        let before = rows_now(&h);
        pick(&mut h, GOAL, "Commerce platform › Services › Lend a book · associated already");
        assert_eq!(called(&h, REFUSED), AGAIN, "{theme:?}");
        assert!(!there(&h, SAID) && painted_has(&h, AGAIN), "{theme:?}");
        press(&mut h, APPLY);
        assert_eq!(called(&h, REFUSED), AGAIN, "{theme:?}: said again");
        assert!(!off(&h, CANCEL), "{theme:?}: the pick stays");
        assert_eq!((rows_now(&h), ends(&h, &made["renews"])), (before, [made["Member"].clone(), made["Renew a loan"].clone()]), "{theme:?}");
        agent(&mut h, "element.remove", json!({ "ids": [made["borrows"]] }));
        assert_eq!(called(&h, SAID), "After Apply, Member participates in Lend a book.", "{theme:?}: free now");
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        h.run();
        press(&mut h, APPLY);
        assert_eq!(called(&h, REFUSED), "The model cannot be changed at the moment; nothing was changed.", "{theme:?}");
        h.state_mut().session.as_mut().unwrap().set_read_only(false).unwrap();
        h.run();
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &made["renews"])[1], made["Lend a book"], "{theme:?}");
    });
}

#[test]
fn the_lists_offer_every_actor_and_every_use_case_told_apart() {
    in_both_appearances(|theme| {
        let (mut h, mut made) = lending(theme);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        for (name, owner) in [("貸出", "Rooms"), ("図書館の本を長い間にわたって借りて読み終えたら返却する", "Services")]
        {
            made.insert(name, run(&mut h, "uml.use-case.add", json!({ "owner": made[owner], "name": name })));
        }
        let long = "Lend every book that a reader of the library asks for before the end of the week in which it was asked for";
        run(&mut h, "uml.use-case.add", json!({ "owner": made["Scan the book"], "name": long }));
        select(&mut h, &[&made["borrows"]]);
        let root = "Commerce platform";
        assert_eq!(
            listed(&mut h, ACTOR),
            [format!("{root} › Services › Member"), format!("{root} › Shop › Member"), format!("{root} › Services › Librarian · associated already")],
            "{theme:?}"
        );
        let goals = listed(&mut h, GOAL);
        let mut sorted = goals.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(goals.len(), 7, "{theme:?}: {goals:?}");
        assert_eq!(sorted.len(), goals.len(), "{theme:?}: {goals:?}");
        for goal in [
            format!("{root} › Services › Rooms › 貸出"),
            format!("{root} › Services › 図書館の本を長い間にわたって借りて読み終えたら返却する"),
            format!("{root} › Services › Desk › Scan the book › {long}"),
            format!("{root} › Shop › Lend a book"),
        ] {
            assert!(goals.contains(&goal), "{theme:?}: {goal} in {goals:?}");
        }
        assert_eq!(goals.last().unwrap(), &format!("{root} › Services › Renew a loan · associated already"), "{theme:?}: {goals:?}");
        press(&mut h, GOAL);
        typed(&mut h, "shop lend");
        assert_eq!(rows_of(&h, GOAL).into_iter().map(|(_, said)| said).collect::<Vec<_>>(), [format!("{root} › Shop › Lend a book")], "{theme:?}");
        tap(&mut h, Key::Enter);
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &made["borrows"])[1], made["Shop.Lend a book"], "{theme:?}");
        pick(&mut h, GOAL, &format!("{root} › Services › Desk › Scan the book › {long}"));
        assert_eq!(called(&h, SAID), format!("After Apply, Member participates in {long}."), "{theme:?}");
        let [said, cancel] = [SAID, CANCEL].map(|id| rect_of(&h, id));
        assert!(said.height() > 30.0 && said.bottom() < cancel.top(), "{theme:?}: {said:?} over {cancel:?}");
    });
}

#[test]
fn an_agent_beside_a_pick_changes_what_the_panel_says() {
    in_both_appearances(|theme| {
        let meanwhile = "This changed while you were choosing, so nothing was written. Choose again.";
        let begin = || {
            let (mut h, made) = lending(theme);
            select(&mut h, &[&made["borrows"]]);
            pick(&mut h, ACTOR, "Commerce platform › Shop › Member");
            (h, made)
        };
        let (mut h, made) = begin();
        agent(&mut h, "uml.relationship.reconnect", json!({ "relationship": made["borrows"], "end": "target", "class": made["Scan the book"] }));
        assert_eq!(called(&h, SAID), "After Apply, Member participates in Scan the book.", "{theme:?}: the agent's end");
        agent(&mut h, "uml.actor.rename", json!({ "actor": made["Shop.Member"], "name": "Customer" }));
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": made["Scan the book"], "name": "Scan a book" }));
        assert_eq!(called(&h, SAID), "After Apply, Customer participates in Scan a book.", "{theme:?}");
        assert_eq!(called(&h, ACTOR), "Actor: Commerce platform › Shop › Customer", "{theme:?}");
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &made["borrows"]), [made["Shop.Member"].clone(), made["Scan the book"].clone()], "{theme:?}: the agent's end stays");

        let (mut h, made) = begin();
        let moved = json!({ "relationship": made["borrows"], "end": "source", "class": made["Shop.Member"] });
        agent(&mut h, "uml.relationship.reconnect", moved);
        at_rest(&h);
        assert_eq!(called(&h, SAID), "Member participates in Lend a book.", "{theme:?}: true already");

        let (mut h, made) = begin();
        let again = agent(&mut h, "uml.association.add", json!({ "from": made["Shop.Member"], "to": made["Lend a book"] }));
        select(&mut h, &[&made["borrows"]]);
        pick(&mut h, ACTOR, "Commerce platform › Shop › Member · associated already");
        assert_eq!(called(&h, REFUSED), AGAIN, "{theme:?}");
        agent(&mut h, "element.remove", json!({ "ids": [again["id"]] }));
        assert_eq!(called(&h, SAID), "After Apply, Member participates in Lend a book.", "{theme:?}");

        let (mut h, made) = begin();
        agent(&mut h, "element.remove", json!({ "ids": [made["Shop.Member"]] }));
        assert_eq!(h.state().panels.notice.as_deref(), Some(meanwhile), "{theme:?}");
        at_rest(&h);
        pick(&mut h, GOAL, "Commerce platform › Services › Desk › Scan the book");
        assert_eq!(h.state().panels.notice, None, "{theme:?}: chosen again");
        press(&mut h, CANCEL);
        assert_eq!(h.state().panels.notice, None, "{theme:?}");
        at_rest(&h);

        for (way, gone, notice) in [
            ("Cancel", "Shop.Member", "The actor you picked was removed in the meantime."),
            ("Escape", "Scan the book", "The use case you picked was removed in the meantime."),
            ("Apply", "Shop.Member", "The actor you picked was removed in the meantime."),
            ("both gone", "Shop.Member", meanwhile),
        ] {
            let (mut h, made) = begin();
            pick(&mut h, GOAL, "Commerce platform › Services › Desk › Scan the book");
            agent(&mut h, "element.remove", json!({ "ids": [made[gone]] }));
            let picked = if gone == "Scan the book" { ["Shop.Member", "Lend a book"] } else { ["Member", "Scan the book"] };
            assert_eq!(called(&h, SAID), format!("After Apply, Member participates in {}.", picked[1]), "{theme:?} {way}: the other is picked still");
            if way == "both gone" {
                agent(&mut h, "element.remove", json!({ "ids": [made["Scan the book"]] }));
                at_rest(&h);
            }
            assert!(h.state().panels.notice.as_deref() == Some(notice) && painted_has(&h, notice), "{theme:?} {way}: {:?}", painted(&h));
            match way {
                "Cancel" => press(&mut h, CANCEL),
                "Escape" => tap(&mut h, Key::Escape),
                "Apply" => press(&mut h, APPLY),
                _ => select(&mut h, &[&made["renews"]]),
            }
            assert_eq!(h.state().panels.notice, None, "{theme:?} {way}");
            at_rest(&h);
            let now = if way == "Apply" { picked } else { ["Member", "Lend a book"] };
            assert_eq!(ends(&h, &made["borrows"]), now.map(|name| made[name].clone()), "{theme:?} {way}");
        }

        for gone in ["borrows", "Member", "Lend a book"] {
            let (mut h, made) = begin();
            let before = rows_now(&h);
            agent(&mut h, "element.remove", json!({ "ids": [made[gone]] }));
            assert!(!there(&h, APPLY), "{theme:?} {gone}: the association went");
            if gone != "Member" {
                select(&mut h, &[&made["renews"]]);
                at_rest(&h);
            }
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?} {gone}: nothing else was written");
        }
    });
}

#[test]
fn cancel_and_apply_stay_in_sight_of_a_small_window_after_every_pick() {
    in_both_appearances(|theme| {
        let (mut h, mut made) = lending_in(theme, egui::vec2(1000.0, 600.0));
        let [actor, goal] = ["A member of the reading club for the children of the northern district", "Lend every book that the library has twice"];
        made.insert("long actor", run(&mut h, "uml.actor.add", json!({ "package": made["Services"], "name": actor })));
        made.insert("long goal", run(&mut h, "uml.use-case.add", json!({ "owner": made["Services"], "name": goal })));
        select(&mut h, &[&made["renews"]]);
        let in_sight = |h: &Window, what: &str| {
            let body = h.state().panels.body.unwrap();
            for id in [SAID, CANCEL, APPLY] {
                assert!(body.contains_rect(rect_of(h, id)), "{theme:?} {what}: {id} at {:?} in {body:?}", rect_of(h, id));
            }
        };
        pick(&mut h, ACTOR, "Commerce platform › Shop › Member");
        in_sight(&h, "one end");
        pick(&mut h, GOAL, &format!("Commerce platform › Services › {goal}"));
        in_sight(&h, "both ends");
        pick(&mut h, ACTOR, &format!("Commerce platform › Services › {actor}"));
        in_sight(&h, "another actor");
        agent(&mut h, "element.remove", json!({ "ids": [made["long goal"]] }));
        assert!(h.state().panels.notice.is_some(), "{theme:?}");
        in_sight(&h, "beside a notice");
    });
}

#[test]
fn a_list_follows_what_is_picked_for_the_other_end() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        select(&mut h, &[&made["borrows"]]);
        let [librarian, member] = ["Librarian", "Member"].map(|name| format!("Commerce platform › Services › {name}"));
        let taken = |row: &str| format!("{row} · associated already");
        assert!(listed(&mut h, ACTOR).contains(&taken(&librarian)), "{theme:?}");
        pick(&mut h, GOAL, &taken("Commerce platform › Services › Renew a loan"));
        let rows = listed(&mut h, ACTOR);
        assert!(rows.contains(&librarian) && rows.contains(&taken(&member)), "{theme:?}: {rows:?}");
        press(&mut h, CANCEL);
        let rows = listed(&mut h, ACTOR);
        assert!(rows.contains(&taken(&librarian)) && rows.contains(&member), "{theme:?}: the use case is the association's own again: {rows:?}");
    });
}

#[test]
fn select_all_leaves_the_diagram_alone_while_a_list_is_open() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        let d = diagram(&mut h, &made["Services"], "Lending");
        for (of, x) in [("Member", 100), ("Lend a book", 500)] {
            run(&mut h, "diagram.place", json!({ "diagram": d, "element": made[of], "x": x, "y": 100 }));
        }
        run(&mut h, "diagram.connect-all", json!({ "diagram": d }));
        open(&mut h, &d);
        select(&mut h, &[&made["borrows"]]);
        for id in [ACTOR, GOAL] {
            press(&mut h, id);
            let line = text_boxes(&h).into_iter().find(|(words, _)| words == "Type to filter").unwrap().1.center();
            for pressed in [true, false] {
                h.event(egui::Event::PointerButton { pos: line, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
                h.run();
            }
            assert!(h.ctx.memory(|m| m.focused().is_none()), "{theme:?} {id}: a click on its line takes the keyboard from the select");
            key(&mut h, Key::A, egui::Modifiers::COMMAND);
            assert!(h.state().panels.menu.is_some(), "{theme:?} {id}");
            assert_eq!(selected(&h), [made["borrows"].clone()], "{theme:?} {id}");
            tap(&mut h, Key::Escape);
        }
        key(&mut h, Key::A, egui::Modifiers::COMMAND);
        assert!(selected(&h).len() > 1, "{theme:?}: no list is open any more");
    });
}

#[test]
fn a_pick_goes_to_no_other_association() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        select(&mut h, &[&made["borrows"]]);
        pick(&mut h, ACTOR, "Commerce platform › Shop › Member");
        let before = rows_now(&h);
        agent(&mut h, "view.select", json!({ "ids": [made["renews"]] }));
        at_rest(&h);
        assert_eq!(called(&h, SAID), "Member participates in Renew a loan.", "{theme:?}");
        agent(&mut h, "view.select", json!({ "ids": [made["borrows"]] }));
        at_rest(&h);
        press(&mut h, ACTOR);
        assert!(!rows_of(&h, ACTOR).is_empty(), "{theme:?}");
        agent(&mut h, "view.select", json!({ "ids": [made["renews"]] }));
        assert!(h.state().panels.menu.is_none(), "{theme:?}: the list goes with its association");
        assert_eq!(rows_now(&h), before, "{theme:?}");
    });
}

fn diagram(h: &mut Window, package: &str, name: &str) -> String {
    run(h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": package, "name": name }))
}

#[test]
fn going_to_an_end_selects_it_and_brings_it_into_view() {
    in_both_appearances(|theme| {
        for by_key in [false, true] {
            let (mut h, made) = lending(theme);
            let [near, far] = ["Near", "Far"].map(|name| diagram(&mut h, &made["Services"], name));
            let place =
                |h: &mut Window, d: &str, of: &str, x: i32, y: i32| run(h, "diagram.place", json!({ "diagram": d, "element": of, "x": x, "y": y }));
            let scans = run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Scan the book"] }));
            let goal = place(&mut h, &near, &made["Scan the book"], 4000, 3000);
            let elsewhere = place(&mut h, &far, &made["Member"], 100, 100);
            open(&mut h, &near);
            let go = |h: &mut Window, id: &str| {
                if by_key {
                    focus(h, id);
                    tap(h, Key::Space);
                } else {
                    press(h, id);
                }
                h.run_steps(3);
            };
            let node = |node: &str| format!("workspace.canvas.node.{node}");
            (h.state_mut().canvas.pan, h.state_mut().canvas.zoom) = (egui::vec2(0.0, 0.0), 0.5);
            h.state_mut().explorer.expanded.clear();
            select(&mut h, &[&scans]);
            assert!(!there(&h, &node(&goal)) && !there(&h, &row(&made["Scan the book"])), "{theme:?}: out of sight");
            go(&mut h, GO_GOAL);
            assert_eq!(selected(&h), [made["Scan the book"].clone()], "{theme:?}");
            let off = rect_of(&h, &node(&goal)).center() - rect_of(&h, "workspace.canvas").center();
            assert!(off.length() < 2.0 && h.state().canvas.zoom >= 0.75, "{theme:?}: {off:?}");
            assert!(there(&h, &row(&made["Scan the book"])), "{theme:?}: its rows in Models open");
            assert!(there(&h, "workspace.properties.use-case.owner"), "{theme:?}");

            select(&mut h, &[&made["borrows"]]);
            let was = (h.state().canvas.pan, h.state().canvas.zoom, h.state().canvas.active);
            go(&mut h, GO_ACTOR);
            assert_eq!(selected(&h), [made["Member"].clone()], "{theme:?}");
            assert_eq!((h.state().canvas.pan, h.state().canvas.zoom, h.state().canvas.active), was, "{theme:?}: another diagram shows it");
            assert!(!there(&h, &node(&elsewhere)), "{theme:?}");

            select(&mut h, &[&made["borrows"]]);
            pick(&mut h, GOAL, "Commerce platform › Shop › Lend a book");
            go(&mut h, GO_GOAL);
            assert_eq!(selected(&h), [made["Shop.Lend a book"].clone()], "{theme:?}: the use case that the select shows");
        }
    });
}

fn listed_at(h: &Window) -> Vec<String> {
    let rows = ids(h).into_iter().filter(|id| id.starts_with(&format!("{LISTED}.")));
    rows.map(|id| called(h, &id)).collect()
}

#[test]
fn an_actor_and_a_use_case_list_their_associations() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        let row = |line: &str| format!("{LISTED}.{}", made[line]);
        let services = "Commerce platform › Services";
        select(&mut h, &[&made["Member"]]);
        assert!(painted_has(&h, "Relationships · 2"), "{theme:?}: {:?}", painted(&h));
        let lends = format!("Lend a book · Association · borrows · {services}");
        assert_eq!(listed_at(&h), [lends, format!("Renew a loan · Association · {services}")], "{theme:?}");
        assert!(painted(&h).iter().filter(|t| *t == "Association").count() == 2, "{theme:?}: {:?}", painted(&h));
        assert!(unnamed(&h).is_empty(), "{theme:?}: {:?}", unnamed(&h));

        press(&mut h, &row("borrows"));
        assert_eq!(selected(&h), [made["borrows"].clone()], "{theme:?}");
        press(&mut h, GO_GOAL);
        assert_eq!(
            listed_at(&h),
            [format!("Librarian · Association · {services}"), format!("Member · Association · borrows · {services}")],
            "{theme:?}"
        );
        focus(&mut h, "workspace.properties.use-case.subject.add");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, &row("lends")) && outlined(&h, &row("lends")), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert_eq!(selected(&h), [made["lends"].clone()], "{theme:?}");

        select(&mut h, &[&made["Shop.Member"]]);
        assert!(painted_has(&h, "Relationships · 0") && painted_has(&h, "This actor takes part in no use case yet."), "{theme:?}");
        select(&mut h, &[&made["Scan the book"]]);
        assert!(
            painted_has(&h, "Relationships · 0")
                && painted_has(&h, "No actor takes part in this use case yet, and no include joins it to another one."),
            "{theme:?}"
        );
        for actor in ["Member", "Shop.Member"] {
            agent(&mut h, "uml.association.add", json!({ "from": made[actor], "to": made["Scan the book"] }));
            select(&mut h, &[&made["Scan the book"]]);
        }
        assert!(painted_has(&h, "Relationships · 2"), "{theme:?}");
        for told in ["Commerce platform › Services", "Commerce platform › Shop"] {
            assert!(painted_has(&h, told), "{theme:?}: two of one name: {told} in {:?}", painted(&h));
        }
    });
}

#[test]
fn the_associations_listed_follow_the_language() {
    let (mut h, made) = lending(ThemeKind::Light);
    select(&mut h, &[&made["Librarian"]]);
    let place = "Commerce platform › Services";
    assert_eq!(listed_at(&h), [format!("Lend a book · Association · {place}")]);
    h.state_mut().state.language = "de".into();
    h.run();
    let german = listed_at(&h);
    archforge_ui_egui::i18n::set_language("en");
    assert_eq!(german, [format!("Lend a book · Assoziation · {place}")]);
}

#[test]
fn two_hundred_associations_are_all_listed_and_reached() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        let mut last = String::new();
        for n in 0..200 {
            let s = h.state_mut().session.as_mut().unwrap();
            let goal = s.execute("uml.use-case.add", &json!({ "owner": made["Shop"], "name": format!("Goal {n:03}") })).unwrap().value["id"].clone();
            last = s.execute("uml.association.add", &json!({ "from": made["Librarian"], "to": goal })).unwrap().value["id"].as_str().unwrap().into();
        }
        select(&mut h, &[&made["Librarian"]]);
        assert!(painted_has(&h, "Relationships · 201"), "{theme:?}");
        let id = format!("{LISTED}.{last}");
        let at = reached_in_properties(&mut h, &id);
        click(&mut h, at);
        assert_eq!(selected(&h), [last], "{theme:?}");
        assert_eq!(called(&h, SAID), "Librarian participates in Goal 199.", "{theme:?}");
    });
}

#[test]
fn associations_that_only_a_file_has_are_listed_and_read_true() {
    in_both_appearances(|theme| {
        let (mut h, mut made) = lending(theme);
        made.insert("Kiosk", run(&mut h, "uml.component.add", json!({ "package": made["Services"], "name": "Kiosk" })));
        let mut three = Vec::new();
        let (mut h, stands) = from_a_file(&h, theme, &made, |st, at| {
            let [kept, member, desk, lend, scan] = ["Services", "Member", "Desk", "Lend a book", "Scan the book"].map(|name| at(st, name));
            let [kiosk, librarian] = ["Kiosk", "Librarian"].map(|name| at(st, name));
            for (ends, name, onto) in [([member, lend], "helps with", librarian), ([kiosk, desk], "stand together", desk)] {
                let (line, _) = joined(st, kept, ends, name);
                let third = st.create(u::PROPERTY).unwrap();
                st.set(third, u::typed_element::TYPE, Value::Ref(onto)).unwrap();
                st.push(line, u::association::MEMBER_END, Value::Ref(third)).unwrap();
                st.push(line, u::association::OWNED_END, Value::Ref(third)).unwrap();
                three.push((st.uuid(line).unwrap().to_string(), name));
            }
            joined(st, kept, [kiosk, member], "serves");
            joined(st, kept, [lend, scan], "comes before");
            joined(st, kept, [member, lend], "borrows again");
            joined(st, kept, [member, desk], "stands at").0
        });
        let services = "Commerce platform › Services";
        select(&mut h, &[&made["Member"]]);
        let rows = listed_at(&h);
        for row in [
            format!("Desk · Association · stands at · {services}"),
            format!("Kiosk · Association · serves · {services}"),
            format!("Lend a book, Librarian · Association · helps with · {services}"),
        ] {
            assert!(rows.contains(&row), "{theme:?}: {row} in {rows:?}");
        }
        assert!(painted_has(&h, "Relationships · 6"), "{theme:?}");
        for told in ["borrows", "borrows again"] {
            assert!(painted(&h).iter().any(|t| t == told), "{theme:?}: two of one pair: {told} in {:?}", painted(&h));
        }
        select(&mut h, &[&made["Lend a book"]]);
        let rows = listed_at(&h);
        assert!(rows.contains(&format!("Scan the book · Association · comes before · {services} › Desk")), "{theme:?}: {rows:?}");

        press(&mut h, &format!("{LISTED}.{}", three[0].0));
        assert_eq!(selected(&h), [three[0].0.clone()], "{theme:?}");
        for ((id, name), first) in three.iter().zip(["Member", "Kiosk"]) {
            select(&mut h, &[id]);
            assert!(!painted_has(&h, "Selecting the diamond"), "{theme:?} {name}: no diagram draws it");
            press(&mut h, "workspace.properties.end.0.edit");
            assert_eq!(called(&h, "workspace.properties.end.0.type"), format!("Type: {first}"), "{theme:?} {name}");
            press(&mut h, "workspace.properties.end.0.cancel");
        }

        select(&mut h, &[&stands]);
        assert!(!there(&h, APPLY) && there(&h, "workspace.properties.end.0.navigable"), "{theme:?}");
        let before = rows_now(&h);
        for control in ["navigable", "aggregation"] {
            press(&mut h, &format!("workspace.properties.end.0.{control}"));
            if control == "aggregation" {
                press(&mut h, "workspace.properties.end.0.aggregation.1");
            }
            assert!(h.state().panels.notice.is_none(), "{theme:?} {control}: {:?}", h.state().panels.notice);
            assert!(rows_now(&h) != before, "{theme:?} {control}: what the panel offers is taken");
            undo(&mut h);
        }
        assert_eq!(rows_now(&h), before, "{theme:?}");
    });
}

#[test]
fn a_direction_or_an_aggregation_from_a_file_is_said_and_taken_away() {
    in_both_appearances(|theme| {
        let (h, made) = lending(theme);
        let (mut h, line) = from_a_file(&h, theme, &made, |st, at| {
            let (services, goal, actor) = (at(st, "Services"), at(st, "Scan the book"), at(st, "Shop.Member"));
            let (a, ends) = joined(st, services, [goal, actor], "");
            st.push(a, u::association::NAVIGABLE_OWNED_END, Value::Ref(ends[1])).unwrap();
            st.set(ends[1], u::property::AGGREGATION, Value::Enum(1)).unwrap();
            a
        });
        select(&mut h, &[&line]);
        let (direction, aggregation) = ("It has a direction, to Member.", "It is an aggregation: Scan the book is the whole, Member its part.");
        assert!(painted_has(&h, direction) && painted_has(&h, aggregation), "{theme:?}: {:?}", painted(&h));
        assert_eq!(called(&h, ACTOR), "Actor: Commerce platform › Shop › Member", "{theme:?}: the actor first whatever the file says");
        assert!(unnamed(&h).is_empty(), "{theme:?}: {:?}", unnamed(&h));
        let before = rows_now(&h);
        press(&mut h, "workspace.properties.association.direction.remove");
        assert!(!painted_has(&h, direction) && painted_has(&h, aggregation), "{theme:?}: {:?}", h.state().panels.notice);
        press(&mut h, "workspace.properties.association.aggregation.remove");
        assert!(!painted_has(&h, aggregation), "{theme:?}");
        undo(&mut h);
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: a step each");
        pick(&mut h, ACTOR, "Commerce platform › Services › Librarian");
        press(&mut h, APPLY);
        assert_eq!(ends(&h, &line), [made["Librarian"].clone(), made["Scan the book"].clone()], "{theme:?}: the use case stands first in the file");
        assert!(painted_has(&h, "It has a direction, to Librarian."), "{theme:?}");
    });
}

#[test]
fn an_actor_without_a_name_is_called_in_a_sentence_as_in_its_select() {
    in_both_appearances(|theme| {
        let (h, made) = lending(theme);
        let (mut h, line) = from_a_file(&h, theme, &made, |st, at| {
            let (services, actor, goal) = (at(st, "Services"), at(st, "Shop.Member"), at(st, "Scan the book"));
            st.set(actor, u::named_element::NAME, Value::Null).unwrap();
            let (a, ends) = joined(st, services, [actor, goal], "");
            st.push(a, u::association::NAVIGABLE_OWNED_END, Value::Ref(ends[0])).unwrap();
            st.set(ends[0], u::property::AGGREGATION, Value::Enum(1)).unwrap();
            a
        });
        select(&mut h, &[&line]);
        assert_eq!(called(&h, ACTOR), "Actor: Commerce platform › Shop › Unnamed", "{theme:?}");
        let said = ["It has a direction, to Unnamed.", "It is an aggregation: Scan the book is the whole, Unnamed its part."];
        for words in said {
            assert!(painted_has(&h, words), "{theme:?}: {words} in {:?}", painted(&h));
        }
        pick(&mut h, ACTOR, "Commerce platform › Services › Member");
        assert!(painted_has(&h, said[0]), "{theme:?}: as it is until Apply: {:?}", painted(&h));
    });
}

#[test]
fn an_older_version_shows_an_association_and_leads_on_but_changes_nothing() {
    in_both_appearances(|theme| {
        let (mut h, made) = lending(theme);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let earlier = rows_now(&h);
        select(&mut h, &[&made["borrows"]]);
        pick(&mut h, ACTOR, "Commerce platform › Shop › Member");
        archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), "yesterday".into());
        h.run_steps(30);
        assert!(painted_has(&h, "Finish or cancel your edit first.") && !h.state().is_held(), "{theme:?}: a pick is open");
        press(&mut h, CANCEL);
        begin_hold(&mut h, "a version not read");
        for id in [ACTOR, GOAL] {
            press(&mut h, id);
            assert!(h.state().panels.menu.is_none(), "{theme:?}: held");
        }
        end_hold(&mut h, &host, "a version not read");
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        let before = rows_now(&h);
        select(&mut h, &[&made["borrows"]]);
        h.run_steps(3);
        assert_eq!(called(&h, ACTOR), "Actor: Commerce platform › Services › Member", "{theme:?}");
        assert_eq!(called(&h, GOAL), "Use case: Commerce platform › Services › Lend a book", "{theme:?}");
        assert_eq!(called(&h, SAID), "Member participates in Lend a book.", "{theme:?}");
        assert!(!there(&h, APPLY) && !there(&h, CANCEL), "{theme:?}");
        press(&mut h, ACTOR);
        assert!(h.state().panels.menu.is_none(), "{theme:?}");
        assert!(!off(&h, GO_GOAL), "{theme:?}");
        press(&mut h, GO_GOAL);
        h.run_steps(3);
        assert_eq!(selected(&h), [made["Lend a book"].clone()], "{theme:?}");
        let lends = format!("{LISTED}.{}", made["lends"]);
        assert!(!off(&h, &lends), "{theme:?}");
        focus(&mut h, &lends);
        tap(&mut h, Key::Enter);
        h.run_steps(3);
        assert_eq!(selected(&h), [made["lends"].clone()], "{theme:?}");
        assert_eq!(rows_now(&h), before, "{theme:?}");
    });
}

#[test]
fn the_panels_are_whole_in_every_language() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let (h, made) = lending(ThemeKind::Light);
        let (mut h, line) = from_a_file(&h, ThemeKind::Light, &made, |st, at| {
            let (services, goal, actor) = (at(st, "Services"), at(st, "Scan the book"), at(st, "Member"));
            let (a, ends) = joined(st, services, [actor, goal], "");
            st.push(a, u::association::NAVIGABLE_OWNED_END, Value::Ref(ends[1])).unwrap();
            st.set(ends[1], u::property::AGGREGATION, Value::Enum(2)).unwrap();
            a
        });
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        h.state_mut().state.language = lang.code.into();
        select(&mut h, &[]);
        let elsewhere = cut_short(&h);
        let whole = |h: &Window, what: &str| {
            let cut: Vec<_> = cut_short(h).into_iter().filter(|c| !elsewhere.contains(c)).collect();
            assert_eq!((cut, unnamed(h)), (Vec::new(), Vec::new()), "{}: {what}", lang.code);
        };
        let english = ["participates in", "After Apply", "Go to ", "It has a direction", "It is a composition", "takes part", "Pick another"];
        let spoken = |h: &Window, what: &str| {
            let said: Vec<String> =
                ids(h).iter().filter_map(|id| archforge_ui_egui::testing::said(h, id)).map(|(name, _, why)| name + &why).collect();
            let all = [said, painted(h)].concat();
            let left: Vec<_> = all.iter().filter(|t| english.iter().any(|e| t.contains(e))).collect();
            assert!(lang.code == "en" || left.is_empty(), "{}: {what}: {left:?}", lang.code);
        };
        for (what, element) in [("association", &line), ("actor", &made["Member"]), ("alone", &made["Shop.Member"]), ("goal", &made["Lend a book"])] {
            select(&mut h, &[element]);
            whole(&h, what);
            spoken(&h, what);
        }
        select(&mut h, &[&made["borrows"]]);
        press(&mut h, GOAL);
        let taken = rows_of(&h, GOAL).pop().unwrap();
        assert!(lang.code == "en" || !taken.1.contains("associated already"), "{}: {taken:?}", lang.code);
        press(&mut h, &taken.0);
        whole(&h, "refused");
        spoken(&h, "refused");
        press(&mut h, CANCEL);
        press(&mut h, GOAL);
        let free = rows_of(&h, GOAL).swap_remove(1).0;
        press(&mut h, &free);
        whole(&h, "picked");
        spoken(&h, "picked");
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
#[ignore = "a measurement, in release"]
fn a_thousand_ends_and_associations_cost_no_screen_refresh() {
    let (mut h, made) = lending(ThemeKind::Light);
    for n in 0..1000 {
        let s = h.state_mut().session.as_mut().unwrap();
        let goal = s.execute("uml.use-case.add", &json!({ "owner": made["Shop"], "name": format!("Goal {n:04}") })).unwrap().value["id"].clone();
        s.execute("uml.association.add", &json!({ "from": made["Librarian"], "to": goal })).unwrap();
    }
    let mut times: Vec<(&str, f64)> = Vec::new();
    for _ in 0..5 {
        for (what, id) in [("1,001 associations listed", &made["Librarian"]), ("an association", &made["borrows"])] {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [id] })).unwrap();
            times.push((what, slowest(&mut h)));
        }
        press(&mut h, GOAL);
        times.push(("1,004 use cases offered", slowest(&mut h)));
        h.event(egui::Event::Text("999".into()));
        times.push(("narrowed", slowest(&mut h)));
        h.state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("uml.use-case.rename", &json!({ "use_case": made["Scan the book"], "name": "Scan" }))
            .unwrap();
        times.push(("read again", slowest(&mut h)));
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        tap(&mut h, Key::Escape);
    }
    println!("{times:#?}");
    let bar = if cfg!(debug_assertions) { 200.0 } else { 16.0 };
    assert!(times.iter().all(|(_, ms)| *ms <= bar), "{times:?}");
}
