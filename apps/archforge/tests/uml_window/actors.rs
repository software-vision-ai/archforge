//! Actors in Models (AR-1071): one an agent adds shows at once and a person renames it there; New ▸
//! Actor and + make one with its name open for typing, + by the keyboard too; a name refused keeps its
//! field; Delete removes one at once; the filter, Expand all and the search find actors, told apart by
//! their paths, and the search opens Models for one; no list of types, classifiers, owners or constrained
//! elements offers one; Properties asks for no description; and all of it is said in each language.

use super::diagrams_list::found;
use super::effective::cut_short;
use super::escape::hold;
use super::models::search_found;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, library, run, select, tap, typed};
use super::*;
use archforge_ui_egui::i18n::{fmt, tr, tr_ctx};
use egui::Key;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const PLUS: &str = "workspace.explorer.add";
const RENAME: &str = "workspace.explorer.rename";
const NOTICE: &str = "workspace.explorer.rename.notice";

/// [`library`] with Models shown and Services open in it.
fn models(theme: ThemeKind) -> (Harness<'static, Shell>, BTreeMap<&'static str, String>) {
    let (mut h, made) = library(theme, SIZE);
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
    h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&made["Services"]).unwrap());
    h.run();
    (h, made)
}

/// Asks the app as an agent does, through its control channel; the window shows it in its next frame.
fn agent(h: &mut Harness<'static, Shell>, command: &str, params: Json) -> Json {
    let answer = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &json!({ "command": command, "params": params }));
    let answer = answer.unwrap_or_else(|e| panic!("{command}: {e}"))["result"].clone();
    h.run();
    answer
}

/// The id of an actor of `name` that an agent adds to `package`.
fn added(h: &mut Harness<'static, Shell>, package: &str, name: &str) -> String {
    agent(h, "uml.actor.add", json!({ "package": package, "name": name }))["id"].as_str().unwrap().to_string()
}

/// The actors an agent reads of `package`: the id and the name of each.
fn actors(h: &mut Harness<'static, Shell>, package: &str) -> Vec<(String, String)> {
    let answer = agent(h, "uml.actor.list", json!({ "package": package }));
    let word = |a: &Json, key: &str| a[key].as_str().unwrap().to_string();
    answer["actors"].as_array().unwrap().iter().map(|a| (word(a, "id"), word(a, "name"))).collect()
}

fn row(id: &str) -> String {
    format!("workspace.explorer.row.{id}")
}

/// The names of the rows Models draws, from the top.
fn drawn_rows(h: &Harness<'static, Shell>) -> Vec<String> {
    let st = doc(h);
    let rows = ids(h).into_iter().filter_map(|id| id.strip_prefix("workspace.explorer.row.").map(str::to_string));
    rows.map(|id| archforge_core::name_of(st, at(st, &id))).collect()
}

/// The row of the +'s menu that is marked, as a screen reader is told while the + has the keyboard.
fn marked(h: &Harness<'static, Shell>) -> Option<String> {
    use egui_kittest::kittest::NodeT as _;
    let plus = archforge_ui_egui::widgets::egui_id(PLUS).accesskit_id();
    let node = h.root().children_recursive().map(|n| n.accesskit_node()).find(|n| n.locate().0 == plus);
    node.and_then(|n| n.active_descendant()).and_then(|row| row.label())
}

/// What each row of the search shows beside its name, letter by letter as drawn. It fits as it is: a row that
/// were cut once more at its end would not show what it was chosen for.
fn drawn_details(h: &Harness<'static, Shell>) -> Vec<String> {
    fn walk(s: &egui::Shape, out: &mut Vec<(egui::Rect, String, bool)>) {
        match s {
            egui::Shape::Text(t) => {
                let letters = t.galley.rows.iter().flat_map(|row| row.glyphs.iter().map(|glyph| glyph.chr)).collect();
                out.push((t.galley.rect.translate(t.pos.to_vec2()), letters, t.galley.elided));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut texts = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
    let there = ids(h);
    let rows = (0..).map(|n| format!("workspace.header.search.result.{n}")).take_while(|id| there.contains(id));
    rows.map(|id| {
        let row = rect_of(h, &id);
        // Painted last, over what the list covers.
        let inside: Vec<_> = texts.iter().filter(|(at, ..)| row.contains(at.center())).collect();
        let [.., (name, ..), (at, detail, cut)] = inside[..] else { panic!("{id}: {inside:?}") };
        assert!(!cut && name.right() < at.left() && at.right() <= row.right(), "{id}: {detail} has no room");
        detail.clone()
    })
    .collect()
}

/// The name open for typing: the element's id, what the field holds and why it was refused.
fn open_name(h: &Harness<'static, Shell>) -> Option<(String, String, Option<String>)> {
    h.state().explorer.rename.as_ref().map(|r| (r.target.to_string(), r.text.clone(), r.refused.clone()))
}

/// Selects `id` and opens its name with F2.
fn f2(h: &mut Harness<'static, Shell>, id: &str) {
    select(h, &[id]);
    h.state_mut().explorer.focused = true;
    tap(h, Key::F2);
}

/// Makes the open name `text`, as typed, and presses Enter.
fn enter(h: &mut Harness<'static, Shell>, text: &str) {
    key(h, Key::A, egui::Modifiers::COMMAND);
    tap(h, Key::Backspace);
    typed(h, text);
    tap(h, Key::Enter);
}

/// The kind picked from New ▸ on the row of `id`.
fn new_inside(h: &mut Harness<'static, Shell>, id: &str, kind: &str) {
    let place = rect_of(h, &row(id)).center();
    right_click(h, place);
    press(h, "workspace.explorer.contextMenu.newInside");
    press(h, &format!("workspace.explorer.contextMenu.newInside.{kind}"));
}

/// An agent adds Member to Services while Models shows it: its row is there in the next frame, after the
/// packages and before the classes, with an icon of its own. A person renames it with F2, and the agent
/// reads the new name under the same id. Each is one step, undone and redone in the row.
#[test]
fn an_actor_an_agent_adds_shows_at_once_and_a_person_renames_it() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let member = added(&mut h, &made["Services"], "Member");
        assert!(ids(&h).contains(&row(&member)), "{theme:?}: no click needed");
        assert_eq!(archforge_ui_egui::testing::said(&h, &row(&member)).unwrap().0, "Member", "{theme:?}");
        let rows = archforge_ui_egui::testing::models_rows(archforge_ui_egui::testing::notation_uis(h.state()), doc(&h), &h.state().explorer);
        let place = |name: &str| rows.iter().position(|r| r.label == name).unwrap_or_else(|| panic!("{name}"));
        let (package, actor, class) = (place("Rooms"), place("Member"), place("Desk"));
        assert!(package < actor && actor < class, "{theme:?}: {package} {actor} {class}");
        assert!([package, class].iter().all(|other| !std::ptr::eq(rows[*other].icon, rows[actor].icon)), "{theme:?}: its own icon");
        f2(&mut h, &member);
        enter(&mut h, "Reader");
        assert_eq!(open_name(&h), None, "{theme:?}");
        let (was, now) = (vec![(member.clone(), "Member".to_string())], vec![(member.clone(), "Reader".to_string())]);
        assert_eq!(actors(&mut h, &made["Services"]), now, "{theme:?}");
        for (menu, wanted, shown) in [("undo", &was, "Member"), ("redo", &now, "Reader")] {
            agent_history(&mut h, menu);
            assert_eq!(&actors(&mut h, &made["Services"]), wanted, "{theme:?}: {menu}");
            assert!(drawn_rows(&h).contains(&shown.to_string()), "{theme:?}: {menu}");
        }
        agent_history(&mut h, "undo");
        agent_history(&mut h, "undo");
        assert!(actors(&mut h, &made["Services"]).is_empty() && !ids(&h).contains(&row(&member)), "{theme:?}: its add undone");
        agent_history(&mut h, "redo");
        assert_eq!(actors(&mut h, &made["Services"]), was, "{theme:?}: the same actor again");
    });
}

/// Steps the open model's history, `undo` or `redo`.
fn agent_history(h: &mut Harness<'static, Shell>, step: &str) {
    archforge_ui_egui::control::answer(h.state_mut(), &format!("engine.{step}"), &json!({})).unwrap();
    h.run();
}

/// New ▸ on a package offers Actor, and so does + with the package selected: one click makes `Actor 1`,
/// then the next free number, in one step, with its name open and selected whole. Escape keeps that name,
/// typing replaces it. On a class neither offers one inside it, as + adds beside it.
#[test]
fn an_actor_made_in_models_has_its_name_open_for_typing() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let before = revision(&h);
        new_inside(&mut h, &made["Services"], "actor");
        assert_eq!(revision(&h), before + 1, "{theme:?}: one step");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add actor"), "{theme:?}");
        let (first, name, refused) = open_name(&h).expect("its name is open");
        assert_eq!((name.as_str(), refused), ("Actor 1", None), "{theme:?}");
        tap(&mut h, Key::Escape);
        assert_eq!(open_name(&h), None, "{theme:?}");
        assert_eq!(actors(&mut h, &made["Services"]), [(first.clone(), "Actor 1".to_string())], "{theme:?}: Escape keeps it");
        select(&mut h, &[&made["Services"]]);
        press(&mut h, "workspace.explorer.add");
        press(&mut h, "workspace.explorer.add.actor");
        let (second, name, _) = open_name(&h).expect("its name is open");
        assert_eq!(name, "Actor 2", "{theme:?}: the next free number");
        typed(&mut h, "Librarian");
        tap(&mut h, Key::Enter);
        let wanted = [(first, "Actor 1".to_string()), (second, "Librarian".to_string())];
        assert_eq!(actors(&mut h, &made["Services"]), wanted, "{theme:?}: typing replaces the name");
        let place = rect_of(&h, &row(&made["Desk"])).center();
        right_click(&mut h, place);
        assert!(!ids(&h).iter().any(|id| id.ends_with("newInside.actor")), "{theme:?}: a class owns no actor");
    });
}

/// A name that is blank or that another actor of the package has, whatever its case, is refused under the
/// field, which stays open as typed; Escape brings the old name back. A class's name and that of an actor
/// in another package are taken.
#[test]
fn a_name_refused_keeps_the_field_open_and_the_old_name() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let services = made["Services"].clone();
        added(&mut h, &services, "Member");
        let guest = added(&mut h, &services, "Guest");
        added(&mut h, &made["Shop"], "Buyer");
        let kept = actors(&mut h, &services);
        for (name, why) in [("   ", "A name can't be empty."), ("member", "There is an actor named Member already.")] {
            f2(&mut h, &guest);
            enter(&mut h, name);
            assert_eq!(open_name(&h), Some((guest.clone(), name.to_string(), Some(why.to_string()))), "{theme:?}");
            read_out(&h, why, NOTICE);
            assert_eq!(actors(&mut h, &services), kept, "{theme:?}: {name:?} changed nothing");
            tap(&mut h, Key::Escape);
            assert_eq!(open_name(&h), None, "{theme:?}");
            assert!(drawn_rows(&h).contains(&"Guest".to_string()), "{theme:?}");
        }
        for name in ["Desk", "Buyer"] {
            f2(&mut h, &guest);
            enter(&mut h, name);
            assert_eq!(open_name(&h), None, "{theme:?}: {name}");
            assert!(actors(&mut h, &services).contains(&(guest.clone(), name.to_string())), "{theme:?}: {name}");
        }
    });
}

/// Delete removes an actor at once, in one step that undo takes back. One an agent removes while its name
/// is being typed closes the field, and nothing else gets the name.
#[test]
fn an_actor_goes_by_delete_and_a_name_open_on_one_removed_closes() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let services = made["Services"].clone();
        let member = added(&mut h, &services, "Member");
        added(&mut h, &services, "Guest");
        let both = actors(&mut h, &services);
        delete_in_models(&mut h, archforge_mof::Uuid::parse(&member).unwrap());
        assert!(h.state().explorer.delete.is_none() && !ids(&h).contains(&row(&member)), "{theme:?}: gone without a question");
        agent_history(&mut h, "undo");
        assert_eq!(actors(&mut h, &services), both, "{theme:?}");
        f2(&mut h, &member);
        typed(&mut h, "Reader");
        agent(&mut h, "element.remove", json!({ "ids": [member] }));
        assert_eq!(open_name(&h), None, "{theme:?}: the field closed");
        assert!(!ids(&h).contains(&RENAME.to_string()), "{theme:?}");
        let names = drawn_rows(&h);
        tap(&mut h, Key::Enter);
        assert_eq!(drawn_rows(&h), names, "{theme:?}: nothing was renamed");
        assert!(!names.iter().any(|name| name.contains("Reader")), "{theme:?}: {names:?}");
    });
}

/// A package that holds actors alone does not read as empty: one added in it shows at once, Collapse all
/// and Expand all fold and open it, and the filter shows an actor under it. Deleted, a nested one hands its
/// actors up and says so; while the package around has an actor of that name it stays, and Models names the
/// actor.
#[test]
fn a_package_of_actors_alone_opens_and_hands_them_up() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let visitors =
            agent(&mut h, "uml.package.add", json!({ "name": "Visitors", "parent": made["Services"] }))["id"].as_str().unwrap().to_string();
        let member = added(&mut h, &visitors, "Member");
        assert!(ids(&h).contains(&row(&member)), "{theme:?}: one added shows at once, though its package was folded");
        for (does, shows) in [("Collapse all folds it", false), ("Expand all opens it", true)] {
            press(&mut h, "workspace.explorer.fold-all");
            assert_eq!(ids(&h).contains(&row(&member)), shows, "{theme:?}: {does}");
        }
        press(&mut h, "workspace.explorer.filter");
        typed(&mut h, "memb");
        assert_eq!(drawn_rows(&h), ["Commerce platform", "Services", "Visitors", "Member"], "{theme:?}");
        // The row clicked takes the keys from the filter's field.
        h.state_mut().explorer.filter.clear();
        h.run();
        let place = rect_of(&h, &row(&visitors)).center();
        click(&mut h, place);
        let above = added(&mut h, &made["Services"], "MEMBER");
        let before = revision(&h);
        delete_in_models(&mut h, archforge_mof::Uuid::parse(&visitors).unwrap());
        let said = h.state().explorer.notice.clone().unwrap_or_default();
        assert!(said.contains("an actor named MEMBER already"), "{theme:?}: {said}");
        read_out(&h, &said, "workspace.explorer.notice");
        assert_eq!(revision(&h), before, "{theme:?}: nothing changed");
        agent(&mut h, "element.remove", json!({ "ids": [above] }));
        delete_in_models(&mut h, archforge_mof::Uuid::parse(&visitors).unwrap());
        assert_eq!(actors(&mut h, &made["Services"]), [(member.clone(), "Member".to_string())], "{theme:?}: handed up");
        agent_history(&mut h, "undo");
        assert_eq!(actors(&mut h, &visitors), [(member, "Member".to_string())], "{theme:?}: back in its package");
    });
}

/// The + makes an actor by the keyboard alone, opened with Enter or Space on it: the key opens it with its first
/// row marked and picks nothing, not even as it repeats; the arrows walk the rows it can add and stop at the
/// last, while the keyboard stays on + and the tree's selection where it is; Enter picks the marked row alone.
/// A screen reader is told the row. Escape closes the menu onto +.
#[test]
fn the_plus_makes_an_actor_by_the_keyboard() {
    let focused = |h: &Harness<'static, Shell>| h.ctx.memory(|m| m.focused()) == Some(archforge_ui_egui::widgets::egui_id(PLUS));
    in_both_appearances(|theme| {
        for opens in [Key::Enter, Key::Space] {
            let (mut h, made) = models(theme);
            select(&mut h, &[&made["Services"]]);
            h.state_mut().explorer.focused = true;
            hold(&mut h, Some(PLUS));
            let before = revision(&h);
            tap(&mut h, opens);
            assert!(h.state().explorer.menu_open && focused(&h), "{theme:?} {opens:?}: open");
            assert_eq!(marked(&h).as_deref(), Some("Class"), "{theme:?} {opens:?}");
            tap(&mut h, Key::Enter);
            assert_eq!(open_name(&h).expect("Enter picks").1, "Class 1", "{theme:?} {opens:?}: the row marked");
            tap(&mut h, Key::Escape);
            assert_eq!(revision(&h), before + 1, "{theme:?} {opens:?}: one step");
            select(&mut h, &[&made["Services"]]);
            hold(&mut h, Some(PLUS));
            tap(&mut h, opens);
            let mut walked = Vec::new();
            while walked.last() != marked(&h).as_ref() {
                walked.extend(marked(&h));
                tap(&mut h, Key::ArrowDown);
            }
            assert!(walked.contains(&"Actor".to_string()), "{theme:?} {opens:?}: {walked:?}");
            assert_eq!(walked.last().map(String::as_str), Some("Package"), "{theme:?} {opens:?}: Folder can't be added yet");
            while marked(&h).as_deref() != Some("Actor") {
                tap(&mut h, Key::ArrowUp);
            }
            assert!(focused(&h) && selection(&h) == [at(doc(&h), &made["Services"])], "{theme:?} {opens:?}: nothing else moved");
            tap(&mut h, Key::Escape);
            assert!(!h.state().explorer.menu_open && focused(&h) && marked(&h).is_none(), "{theme:?} {opens:?}: closed onto +");
            assert_eq!(revision(&h), before + 1, "{theme:?} {opens:?}: nothing added");
            tap(&mut h, opens);
            while marked(&h).as_deref() != Some("Actor") {
                tap(&mut h, Key::ArrowDown);
            }
            tap(&mut h, Key::Enter);
            assert_eq!(open_name(&h).expect("its name is open").1, "Actor 1", "{theme:?} {opens:?}");
            typed(&mut h, "Member");
            tap(&mut h, Key::Enter);
            let names: Vec<_> = actors(&mut h, &made["Services"]).into_iter().map(|(_, name)| name).collect();
            assert_eq!(names, ["Member"], "{theme:?} {opens:?}");
        }
    });
}

/// The key that opens + adds nothing while it is held down. Opened by a click, + marks no row, Enter adds
/// nothing before an arrow marks one, and the arrows leave the tree's selection. Once Tab has gone on to
/// another control no row is marked, and Enter presses that control and adds nothing.
#[test]
fn the_plus_adds_nothing_that_was_not_picked() {
    let press_down = |repeat| egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat, modifiers: egui::Modifiers::NONE };
    let (mut h, made) = models(ThemeKind::Light);
    select(&mut h, &[&made["Services"]]);
    let before = revision(&h);
    hold(&mut h, Some(PLUS));
    for repeat in [false, true, true] {
        h.event(press_down(repeat));
        h.run();
        assert!(h.state().explorer.menu_open && revision(&h) == before, "held down");
    }
    h.event(egui::Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run();
    tap(&mut h, Key::Escape);
    hold(&mut h, None);
    h.state_mut().explorer.focused = true;
    press(&mut h, PLUS);
    tap(&mut h, Key::Enter);
    assert!(h.state().explorer.menu_open && open_name(&h).is_none() && revision(&h) == before, "no row is marked");
    tap(&mut h, Key::ArrowDown);
    assert_eq!(selection(&h), [at(doc(&h), &made["Services"])], "the tree's selection stays");
    tap(&mut h, Key::Enter);
    assert_eq!(open_name(&h).expect("the row marked").1, "Class 1");
    tap(&mut h, Key::Escape);
    let before = revision(&h);
    hold(&mut h, Some(PLUS));
    tap(&mut h, Key::Enter);
    tap(&mut h, Key::Tab);
    let next = h.ctx.memory(|m| m.focused());
    assert!(next.is_some_and(|id| id != archforge_ui_egui::widgets::egui_id(PLUS)), "Tab goes on");
    tap(&mut h, Key::Enter);
    assert_eq!((revision(&h), open_name(&h)), (before, None), "Enter is the next control's");
}

/// An agent that selects another element while the +'s menu is open changes what that offers. The mark stays
/// on its entry, wherever that moves to, and goes when its entry goes, so Enter adds what was marked or
/// nothing.
#[test]
fn the_mark_in_the_plus_stays_on_its_entry_while_an_agent_selects() {
    let (mut h, made) = models(ThemeKind::Light);
    let kinds = agent(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }))["id"].clone();
    let selects = |h: &mut Harness<'static, Shell>, id: &Json| {
        agent(h, "view.select", json!({ "ids": [id] }));
        assert!(h.state().explorer.menu_open);
    };
    let first = |h: &Harness<'static, Shell>| {
        let rows = ids(h).into_iter().filter(|id| id.starts_with(&format!("{PLUS}.")));
        rows.min_by(|a, b| rect_of(h, a).top().total_cmp(&rect_of(h, b).top())).unwrap()
    };
    let services = json!(made["Services"]);
    select(&mut h, &[&made["Services"]]);
    hold(&mut h, Some(PLUS));
    tap(&mut h, Key::Enter);
    while marked(&h).as_deref() != Some("Object") {
        tap(&mut h, Key::ArrowDown);
    }
    let was = first(&h);
    selects(&mut h, &kinds);
    assert_ne!(first(&h), was, "the offers moved");
    assert_eq!(marked(&h).as_deref(), Some("Object"));
    while marked(&h).as_deref() != Some("Literal") {
        tap(&mut h, Key::ArrowUp);
    }
    let before = revision(&h);
    selects(&mut h, &services);
    assert_eq!(marked(&h), None, "a package holds no literal");
    tap(&mut h, Key::Enter);
    assert_eq!((revision(&h), open_name(&h)), (before, None), "nothing is marked");
    while marked(&h).as_deref() != Some("Object") {
        tap(&mut h, Key::ArrowDown);
    }
    selects(&mut h, &kinds);
    tap(&mut h, Key::Enter);
    let object = open_name(&h).expect("Enter picks").0;
    let objects = agent(&mut h, "uml.object.list", json!({ "package": services }));
    assert!(objects.to_string().contains(&object), "{object} in {objects}");
}

/// One row of the +'s menu is marked at a time, though the pointer rests on another where the menu opened: the
/// one the arrows reached, until the pointer moves onto a row, which then is the marked one that Enter picks.
/// The same in New ▸ on a row.
#[test]
fn one_row_of_a_menu_is_marked_by_the_keys_or_by_the_pointer() {
    let (mut h, made) = models(ThemeKind::Light);
    select(&mut h, &[&made["Services"]]);
    // The rows of a menu that are filled, by where they are.
    let marked = |h: &Harness<'static, Shell>, rows: &str| -> Vec<String> {
        fn walk(s: &egui::Shape, out: &mut Vec<egui::Rect>) {
            match s {
                egui::Shape::Rect(r) if r.fill != egui::Color32::TRANSPARENT => out.push(r.rect),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut filled = Vec::new();
        h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut filled));
        let rows = ids(h).into_iter().filter_map(|id| Some((rect_of(h, &id), id.strip_prefix(rows)?.to_string())));
        rows.filter(|(rect, _)| filled.contains(rect)).map(|(_, row)| row).collect()
    };
    let point = |h: &mut Harness<'static, Shell>, at: egui::Pos2| {
        h.event(egui::Event::PointerMoved(at));
        h.run();
    };
    press(&mut h, PLUS);
    let [class, object, actor] = ["class", "object", "actor"].map(|kind| rect_of(&h, &format!("{PLUS}.{kind}")).center());
    tap(&mut h, Key::Escape);
    point(&mut h, object);
    hold(&mut h, Some(PLUS));
    tap(&mut h, Key::Enter);
    let menu = format!("{PLUS}.");
    assert_eq!(marked(&h, &menu), ["class"], "the pointer rests on Object");
    tap(&mut h, Key::ArrowDown);
    assert_eq!(marked(&h, &menu), ["interface"]);
    // Also in the frame in which the pointer moves, as none may follow.
    h.event(egui::Event::PointerMoved(actor));
    h.step();
    assert_eq!(marked(&h, &menu), ["actor"], "the pointer moved");
    tap(&mut h, Key::ArrowDown);
    assert_eq!(marked(&h, &menu), ["object"], "on from there, the pointer resting");
    point(&mut h, actor + egui::vec2(3.0, 0.0));
    tap(&mut h, Key::Enter);
    assert_eq!(open_name(&h).expect("the marked row").1, "Actor 1");
    tap(&mut h, Key::Escape);
    point(&mut h, class);
    let menu = "workspace.explorer.contextMenu.newInside.";
    let place = rect_of(&h, &row(&made["Services"])).center();
    right_click(&mut h, place);
    press(&mut h, "workspace.explorer.contextMenu.newInside");
    let to = rect_of(&h, &format!("{menu}actor")).center();
    point(&mut h, to);
    point(&mut h, to + egui::vec2(3.0, 0.0));
    assert_eq!(marked(&h, menu), ["actor"]);
    tap(&mut h, Key::ArrowUp);
    assert_eq!(marked(&h, menu).len(), 1, "the pointer rests on Actor");
    assert_ne!(marked(&h, menu), ["actor"]);
}

/// The + adds an actor beside whatever is selected in a package, an actor too, and offers none in an empty model,
/// which has no package to put one in.
#[test]
fn the_plus_offers_an_actor_wherever_a_package_takes_one() {
    let mut h = workspace_harness(ThemeKind::Light, SIZE);
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
    h.run();
    let offered = |h: &mut Harness<'static, Shell>| {
        press(h, PLUS);
        let kinds: Vec<String> = ids(h).iter().filter_map(|id| id.strip_prefix("workspace.explorer.add.")).map(str::to_string).collect();
        tap(h, Key::Escape);
        kinds
    };
    assert_eq!(offered(&mut h), ["schema", "package", "folder"], "an empty model");
    let services = run(&mut h, "uml.package.add", json!({ "name": "Services" }));
    let member = added(&mut h, &services, "Member");
    select(&mut h, &[&member]);
    assert!(offered(&mut h).contains(&"actor".to_string()));
    press(&mut h, PLUS);
    press(&mut h, &format!("{PLUS}.actor"));
    tap(&mut h, Key::Escape);
    let names: Vec<_> = actors(&mut h, &services).into_iter().map(|(_, name)| name).collect();
    assert_eq!(names, ["Member", "Actor 1"], "beside the one selected");
}

/// The search finds an actor by its name with the word Actor and its whole path, which tells two of one
/// name apart. Enter on one selects it and brings its row into sight in Models, also when it was selected
/// already and its package folded, or a filter hid it.
#[test]
fn the_search_tells_actors_of_one_name_apart_by_their_paths() {
    let (mut h, made) = models(ThemeKind::Light);
    let (first, second) = (added(&mut h, &made["Rooms"], "Member"), added(&mut h, &made["Shop"], "Member"));
    let found = |detail: &str| ("Member".to_string(), detail.to_string());
    let hits = search_found(&h, "member");
    assert_eq!(hits, [found("Actor · Commerce platform › Services › Rooms"), found("Actor · Commerce platform › Shop")]);
    for (downs, (id, hit)) in [&first, &second].into_iter().zip(&hits).enumerate() {
        select(&mut h, &[]);
        for (when, filter) in [("not selected yet", ""), ("selected and folded", ""), ("selected and filtered out", "desk")] {
            h.state_mut().explorer.expanded.clear();
            h.state_mut().explorer.filter = filter.into();
            h.run();
            assert!(!ids(&h).contains(&row(id)), "{}, {when}: hidden", hit.1);
            archforge_ui_egui::testing::open_home_search(h.state_mut(), "member");
            h.run();
            assert!(painted(&h).contains(&hit.1), "{}: {:?}", hit.1, painted(&h));
            (0..downs).for_each(|_| tap(&mut h, Key::ArrowDown));
            tap(&mut h, Key::Enter);
            assert_eq!(selection(&h), [at(doc(&h), id)], "{}, {when}", hit.1);
            assert!(ids(&h).contains(&row(id)), "{}, {when}: its row shows", hit.1);
        }
    }
}

/// Where a path is too long for its row in the search, its front is left out, so the packages nearest the
/// actor tell two of one name apart, and where those are named alike the packages that differ show instead.
/// A screen reader hears the whole path. A nested class's owners are cut the same way.
#[test]
fn the_search_cuts_a_long_path_at_its_front() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let loans = run(&mut h, "uml.package.add", json!({ "name": "Loans and returns", "parent": made["Services"] }));
        let mut deep = run(&mut h, "uml.class.add", json!({ "package": loans, "name": "Reservation" }));
        for name in ["Waiting list", "Entry of a reader", "Notice by letter"] {
            deep = run(&mut h, "uml.nested.add", json!({ "owner": deep, "kind": "class", "name": name }));
        }
        for owner in ["Address", "Envelope"] {
            let owner = run(&mut h, "uml.nested.add", json!({ "owner": deep, "kind": "class", "name": owner }));
            run(&mut h, "uml.nested.add", json!({ "owner": owner, "kind": "enumeration", "name": "Size" }));
        }
        for name in ["East branch", "West branch"] {
            let mut branch = run(&mut h, "uml.package.add", json!({ "name": name, "parent": loans }));
            added(&mut h, &branch, "Member");
            for name in ["Ground floor", "Children's corner", "Reading room for the youngest", "Counter"] {
                branch = run(&mut h, "uml.package.add", json!({ "name": name, "parent": branch }));
            }
            added(&mut h, &branch, "Clerk");
        }
        let whole = |branch: &str| format!("Commerce platform › Services › Loans and returns › {branch}");
        let owners = "Reservation::Waiting list::Entry of a reader::Notice by letter";
        let deeper = "Ground floor › Children's corner › Reading room for the youngest › Counter";
        for (query, kind, tells, last, says) in [
            ("member", "Actor", ["› East branch", "› West branch"], "", ["East branch", "West branch"].map(whole)),
            (
                "clerk",
                "Actor",
                ["› East branch ›", "› West branch ›"],
                "Counter",
                ["East branch", "West branch"].map(|b| format!("{} › {deeper}", whole(b))),
            ),
            ("size", "Enumeration", ["::Address", "::Envelope"], "", ["Address", "Envelope"].map(|o| format!("{owners}::{o}"))),
        ] {
            let said = found(&mut h, query);
            let shown = painted(&h);
            for (tells, says) in tells.iter().zip(&says) {
                let cut = |t: &&String| t.starts_with(&format!("{kind} · ")) && t.contains('…');
                let row = shown.iter().filter(cut).find(|t| t.contains(tells)).unwrap_or_else(|| panic!("{theme:?}: {tells} in {shown:?}"));
                assert!(row.ends_with(if last.is_empty() { tells } else { last }), "{theme:?}: {row}");
                assert!(said.iter().any(|said| said.ends_with(&format!("{kind} · {says}"))), "{theme:?}: {says} in {said:?}");
            }
            assert!(!cut_short(&h).iter().any(|t| t.contains(" · ")), "{theme:?}: {:?}", cut_short(&h));
            tap(&mut h, Key::Escape);
        }
    });
}

/// Two actors of one name in packages whose long names differ only at their end, in the middle or at their
/// start never read alike in the search: each row shows the part that differs, as drawn, in a narrow and a
/// wide window, beside a short and a long name, and deeper down too. The whole path stays for a screen
/// reader and on hover.
#[test]
fn the_search_shows_the_part_in_which_two_long_paths_differ() {
    let (mut h, made) = models(ThemeKind::Light);
    let mut tops = 0;
    for size in [egui::vec2(800.0, 600.0), SIZE, egui::vec2(2560.0, 1440.0)] {
        h.set_size(size);
        h.run();
        for (names, tells) in [
            (["Customer relationship North", "Customer relationship South"], ["North", "South"]),
            (["Regional customer service centre for Hamburg North", "Regional customer service centre for Hamburg South"], ["North", "South"]),
            (["Regional centre North for customer service in Hamburg", "Regional centre South for customer service in Hamburg"], ["North", "South"]),
            (["Eastern customer relationship management of the region", "Western customer relationship management of the region"], ["East", "West"]),
        ] {
            // The list is as wide in each window; the longer the name, the narrower the room beside it.
            let longest = "Coordinator of the interlibrary loans of a whole region";
            for (who, below) in [
                ("Member", None),
                ("Interlibrary loan coordinator", None),
                ("Interlibrary loan coordinator", Some("Counter")),
                (longest, None),
                (longest, Some("Counter")),
            ] {
                let what = format!("{size:?}: {who} in {names:?}, {below:?}");
                tops += 1;
                let loans = format!("Loans and returns {tops}");
                let top = run(&mut h, "uml.package.add", json!({ "name": loans, "parent": made["Services"] }));
                let mut both = Vec::new();
                for name in names {
                    let mut package = run(&mut h, "uml.package.add", json!({ "name": name, "parent": top }));
                    if let Some(below) = below {
                        package = run(&mut h, "uml.package.add", json!({ "name": below, "parent": package }));
                    }
                    both.push(added(&mut h, &package, who));
                }
                let said = found(&mut h, who);
                let drawn = drawn_details(&h);
                assert_eq!((said.len(), drawn.len()), (2, 2), "{what}: {said:?}");
                for (n, tell) in tells.iter().enumerate() {
                    let row = drawn.iter().position(|text| text.contains(tell)).unwrap_or_else(|| panic!("{what}: {tell} in {drawn:?}"));
                    assert!(!drawn[row].contains(tells[1 - n]) && drawn[1 - row] != drawn[row], "{what}: {drawn:?}");
                    let end = below.map(|below| format!(" › {below}")).unwrap_or_default();
                    let whole = format!("Actor · Commerce platform › Services › {loans} › {}{end}", names[n]);
                    assert!(said[row].ends_with(&whole), "{what}: {said:?}");
                    if drawn[row].contains('…') {
                        let at = rect_of(&h, &format!("workspace.header.search.result.{row}")).center();
                        h.event(egui::Event::PointerMoved(at));
                        (0..90).for_each(|_| h.step());
                        assert!(painted(&h).contains(&whole), "{what}: the tooltip");
                    }
                }
                tap(&mut h, Key::Escape);
                h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
                run(&mut h, "element.remove", json!({ "ids": both }));
            }
        }
    }
}

/// The search shows what no diagram draws in Models, whatever stood there before: the diagrams, source
/// control, or nothing with the explorer folded away. What a diagram draws opens on it instead, and the
/// explorer stays as it was.
#[test]
fn the_search_opens_models_for_an_actor() {
    use archforge_shell_api::state::Explorer::{Diagrams, Models, SourceControl};
    let (mut h, made) = models(ThemeKind::Light);
    let member = added(&mut h, &made["Rooms"], "Member");
    let d = run(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Desks" }));
    run(&mut h, "diagram.place", json!({ "diagram": d, "element": made["Loan"], "x": 80, "y": 80 }));
    for (before, folded) in [(Models, false), (Diagrams, false), (SourceControl, false), (Models, true), (Diagrams, true)] {
        for (query, id, drawn) in [("member", &member, false), ("catalogue", &made["Catalogue"], false), ("loan", &made["Loan"], true)] {
            select(&mut h, &[]);
            h.state_mut().explorer.expanded.clear();
            h.state_mut().state.show_explorer(before);
            h.state_mut().state.explorer_collapsed = folded;
            h.state_mut().canvas.active = None;
            h.run();
            archforge_ui_egui::testing::open_home_search(h.state_mut(), query);
            h.run();
            tap(&mut h, Key::Enter);
            let what = format!("{query} from {before:?}, folded {folded}");
            assert_eq!(selection(&h), [at(doc(&h), id)], "{what}");
            let state = &h.state().state;
            if drawn {
                assert_eq!((state.explorer, state.explorer_collapsed), (before, folded), "{what}: as it was");
                assert_eq!(h.state().canvas.active.map(|a| a.to_string()).as_ref(), Some(&d), "{what}: on its diagram");
            } else {
                assert_eq!((state.explorer, state.explorer_collapsed), (Models, false), "{what}");
                assert!(ids(&h).contains(&row(id)), "{what}: its row shows");
            }
        }
    }
}

/// Properties has a Description field for just the elements that take one, whatever UML has in the model:
/// typed on another, a text would be refused for good and keep the project from being saved.
#[test]
fn properties_asks_for_a_description_just_where_one_is_taken() {
    let (mut h, made) = models(ThemeKind::Light);
    let services = made["Services"].clone();
    let member = added(&mut h, &services, "Member");
    let [ada, bo] = [("ada", "Desk"), ("bo", "Loan")]
        .map(|(name, class)| run(&mut h, "uml.object.add", json!({ "package": services, "name": name, "classifiers": [made[class]] })));
    let line = run(&mut h, "uml.association.add", json!({ "from": made["Desk"], "to": made["Loan"] }));
    run(&mut h, "uml.link.add", json!({ "association": line, "ends": [ada, bo] }));
    run(&mut h, "uml.slot.set", json!({ "object": ada, "feature": "number", "values": ["7"] }));
    run(&mut h, "uml.qualifier.add", json!({ "association": line, "end": 0, "name": "shelf" }));
    run(&mut h, "uml.operation.add", json!({ "class": made["Desk"], "name": "open", "parameters": [{ "name": "by" }] }));
    run(&mut h, "uml.constraint.add", json!({ "context": made["Desk"], "expression": "number > 0" }));
    run(&mut h, "uml.template-parameter.add", json!({ "classifier": made["Loan"], "name": "T" }));
    run(&mut h, "uml.dependency.add", json!({ "client": made["Desk"], "supplier": made["Shop"] }));
    let general = run(&mut h, "uml.generalization.add", json!({ "specific": made["Loan"], "general": made["Desk"] }));
    run(&mut h, "uml.generalization-set.add", json!({ "generalizations": [general], "name": "by use" }));
    let status = run(&mut h, "uml.enumeration.add", json!({ "package": services, "name": "Status" }));
    run(&mut h, "uml.literal.add", json!({ "enumeration": status, "name": "Open" }));
    let profile = run(&mut h, "uml.profile.add", json!({ "name": "Access" }));
    let entity = run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    run(&mut h, "uml.profile.apply", json!({ "package": services, "profile": profile }));
    run(&mut h, "uml.stereotype.apply", json!({ "element": made["Desk"], "stereotype": entity }));
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    let all: Vec<(String, String)> = {
        let st = doc(&h);
        let kind = |o| st.universe().class_name(st.class_of(o).unwrap());
        st.alive().map(|o| (st.uuid(o).unwrap().to_string(), kind(o))).collect()
    };
    let (mut with, mut without) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for (id, kind) in all {
        let session = h.state_mut().session.as_mut().unwrap();
        let taken = session.execute("element.describe", &json!({ "element": id, "text": "Kept." })).is_ok();
        if taken {
            session.execute("edit.undo", &json!({})).unwrap();
        }
        select(&mut h, &[&id]);
        assert_eq!(has_id(&h, "workspace.properties.description"), taken, "{kind} {id}");
        if taken {
            with.insert(kind)
        } else {
            without.insert(kind)
        };
    }
    for kind in ["Package", "Class", "Association", "Dependency", "Enumeration", "EnumerationLiteral", "Operation", "GeneralizationSet"] {
        assert!(with.contains(kind), "{kind}: {with:?}");
    }
    for kind in ["Actor", "InstanceSpecification", "Slot", "Constraint", "Profile"] {
        assert!(without.contains(kind), "{kind}: {without:?}");
    }
    // Its section follows the heading at once, where the field would be.
    let head = |h: &mut Harness<'static, Shell>, id: &str| {
        select(h, &[id]);
        h.state().panels.body.unwrap().top()
    };
    assert!(head(&mut h, &member) < head(&mut h, &made["Desk"]));
}

/// No list offers an actor where a type, a classifier, a constrained element or an owner is picked, though
/// each offers the class Loan beside it, and a type typed on a class's card does not find it.
#[test]
fn no_list_of_types_or_classifiers_offers_an_actor() {
    let (mut h, made) = models(ThemeKind::Light);
    let services = made["Services"].clone();
    let actor = added(&mut h, &services, "Member");
    let object = run(&mut h, "uml.object.add", json!({ "package": services, "name": "ada" }));
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    let lists: [(&str, &str, &[&str]); 3] = [
        ("Desk", "a type", &["workspace.properties.attributes.add", "workspace.properties.member.type"]),
        ("Desk", "a constrained element", &["workspace.properties.constraints.add", "workspace.properties.constraint.elements.add"]),
        ("", "an object's classifier", &["workspace.properties.object.classifiers.add"]),
    ];
    for (of, what, way) in lists {
        select(&mut h, &[]);
        select(&mut h, &[made.get(of).unwrap_or(&object)]);
        for id in way {
            let place = reached_in_properties(&mut h, id);
            click(&mut h, place);
        }
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t.contains("Loan")), "{what}: the list is open: {shown:?}");
        assert!(!shown.iter().any(|t| t.contains("Member")), "{what}: {shown:?}");
        h.state_mut().panels.menu = None;
        let uml = uml_of_mut(h.state_mut());
        (uml.member, uml.constraint) = (None, None);
        h.run();
    }
    let st = doc(&h);
    let desk = at(st, &made["Desk"]);
    assert!(uml_panel::type_choices(st, Some(desk)).iter().all(|(name, _)| name != "Member"));
    assert!(uml_nesting::owner_rows(st, desk).iter().all(|r| r.owner != at(st, &actor)), "no owner of a class");
    // Typed on the card, the name is no type's.
    let d = run(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": services, "name": "Desks" }));
    run(&mut h, "diagram.place", json!({ "diagram": d, "element": made["Desk"], "x": 80, "y": 80 }));
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&d).unwrap());
    h.run();
    let desk = archforge_mof::Uuid::parse(&made["Desk"]).unwrap();
    assert!(archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_inline::open(cx, desk, uml_panel::MemberKind::Attribute, None)));
    h.run();
    let line = uml_of_mut(h.state_mut()).inline.as_mut().unwrap();
    (line.edit.name, line.ty) = ("holder".into(), "Member".into());
    let before = revision(&h);
    tap(&mut h, Key::Enter);
    assert!(uml_of(h.state()).inline.as_ref().is_some_and(|line| line.refused.is_some()), "no type of that name");
    assert_eq!(revision(&h), before);
}

/// The panel of an actor selected names it and says it is one, and asks for no stereotype.
#[test]
fn an_actor_selected_is_titled_an_actor() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let member = added(&mut h, &made["Services"], "Member");
        select(&mut h, &[&member]);
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "Actor · model"), "{theme:?}: {shown:?}");
        assert!(!shown.iter().any(|t| t.contains("tereotype")), "{theme:?}: {shown:?}");
        assert_eq!(archforge_ui_egui::testing::unnamed(&h), Vec::<String>::new(), "{theme:?}");
    });
}

/// New ▸ and a name refused read in each language's own words, whole and with a name for a screen reader.
#[test]
fn actors_are_said_in_every_language() {
    let mut words = std::collections::BTreeSet::new();
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        archforge_ui_egui::i18n::set_language(lang.code);
        let refused = fmt(&tr("There is {what} named {name} already."), &[("what", &tr_ctx("refusal", "an actor")), ("name", "Member")]);
        words.insert(refused.clone());
        // The test fonts hold no Japanese or Chinese glyph, and the toolkit draws no text without.
        if ["ja", "zh-Hans"].contains(&lang.code) {
            continue;
        }
        let actor = tr("Actor");
        for theme in [ThemeKind::Light, ThemeKind::Dark] {
            let (mut h, made) = models(theme);
            h.state_mut().state.language = lang.code.into();
            added(&mut h, &made["Services"], "Member");
            let place = rect_of(&h, &row(&made["Services"])).center();
            right_click(&mut h, place);
            press(&mut h, "workspace.explorer.contextMenu.newInside");
            let offered = "workspace.explorer.contextMenu.newInside.actor";
            assert_eq!(archforge_ui_egui::testing::said(&h, offered).unwrap().0, actor, "{}", lang.code);
            assert!(painted(&h).contains(&actor) && !cut_short(&h).contains(&actor), "{}: {actor}", lang.code);
            press(&mut h, offered);
            enter(&mut h, "Member");
            assert_eq!(open_name(&h).and_then(|(.., why)| why).as_ref(), Some(&refused), "{}", lang.code);
            read_out(&h, &refused, NOTICE);
            assert_eq!(archforge_ui_egui::testing::unnamed(&h), Vec::<String>::new(), "{}", lang.code);
        }
    }
    archforge_ui_egui::i18n::set_language("en");
    assert_eq!(words.len(), archforge_ui_egui::i18n::LANGUAGES.len(), "each its own: {words:?}");
}
