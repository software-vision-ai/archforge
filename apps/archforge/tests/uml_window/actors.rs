//! Actors in Models (AR-1071): one an agent adds shows at once and a person renames it there; New ▸
//! Actor and + make one with its name open for typing, + by the keyboard too; a name refused keeps its
//! field; Delete removes one at once; the filter, Expand all and the search find actors, told apart by
//! their paths, and the search opens Models for one; no list of types, classifiers, owners or constrained
//! elements offers one; Properties asks for a description where one is taken; and all of it is said in each language. The
//! menus an actor is made from, the +'s and a row's own with New's list, have one mark between them; a test
//! names the cases of it that it covers, `case:…`.

use super::diagrams_list::{found, listed};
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
/// Before the ids of the rows of a row's own menu, and of those of the list its New ▸ opens.
const ROW_MENU: &str = "workspace.explorer.contextMenu.";
const NEW_LIST: &str = "workspace.explorer.contextMenu.newInside.";

/// [`library`] with Models shown and Services open in it.
fn models(theme: ThemeKind) -> (Harness<'static, Shell>, BTreeMap<&'static str, String>) {
    let (mut h, made) = library(theme, SIZE);
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
    h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&made["Services"]).unwrap());
    h.run();
    (h, made)
}

/// Asks the app as an agent does, through its control channel; the window shows it in its next frame.
pub(super) fn agent(h: &mut Harness<'static, Shell>, command: &str, params: Json) -> Json {
    let answer = archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &json!({ "command": command, "params": params }));
    let answer = answer.unwrap_or_else(|e| panic!("{command}: {e}"))["result"].clone();
    h.run();
    answer
}

/// The id of an actor of `name` that an agent adds to `package`.
pub(super) fn added(h: &mut Harness<'static, Shell>, package: &str, name: &str) -> String {
    agent(h, "uml.actor.add", json!({ "package": package, "name": name }))["id"].as_str().unwrap().to_string()
}

/// The actors an agent reads of `package`: the id and the name of each.
fn actors(h: &mut Harness<'static, Shell>, package: &str) -> Vec<(String, String)> {
    let answer = agent(h, "uml.actor.list", json!({ "package": package }));
    let word = |a: &Json, key: &str| a[key].as_str().unwrap().to_string();
    answer["actors"].as_array().unwrap().iter().map(|a| (word(a, "id"), word(a, "name"))).collect()
}

pub(super) fn row(id: &str) -> String {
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

/// What each row of the search shows beside its name, letter by letter as drawn, each cut in it.
fn drawn_details(h: &Harness<'static, Shell>) -> Vec<String> {
    fn walk(s: &egui::Shape, out: &mut Vec<(egui::Rect, String)>) {
        match s {
            egui::Shape::Text(t) => {
                let letters = t.galley.rows.iter().flat_map(|row| row.glyphs.iter().map(|glyph| glyph.chr)).collect();
                out.push((t.galley.rect.translate(t.pos.to_vec2()), letters));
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
        let inside: Vec<_> = texts.iter().filter(|(at, _)| row.contains(at.center())).collect();
        let [.., (name, _), (at, detail)] = inside[..] else { panic!("{id}: {inside:?}") };
        assert!(name.right() < at.left() && at.right() <= row.right(), "{id}: {detail} has no room");
        detail.clone()
    })
    .collect()
}

/// Where the search's list is, from the first of its rows to the last: inside the window, and with its right
/// edge under the field's.
fn search_list(h: &Harness<'static, Shell>) -> egui::Rect {
    let rows = ids(h).into_iter().filter(|id| id.starts_with("workspace.header.search.result."));
    let list = rows.map(|id| rect_of(h, &id)).reduce(egui::Rect::union).expect("a row").expand2(egui::vec2(4.0, 0.0));
    let (window, field) = (h.ctx.content_rect(), rect_of(h, "workspace.header.search"));
    assert!(list.left() >= window.left() + 8.0 && (list.right() - field.right()).abs() < 0.1, "{list:?} in {window:?} under {field:?}");
    list
}

/// What the pointer reads when it rests on row `n` of the search: the texts painted then.
fn resting(h: &mut Harness<'static, Shell>, n: usize) -> Vec<String> {
    let at = rect_of(h, &format!("workspace.header.search.result.{n}")).center();
    h.event(egui::Event::PointerMoved(at));
    (0..90).for_each(|_| h.step());
    let texts = painted(h);
    h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
    h.run();
    texts
}

/// The package at `way` in Services, made with those above it where they are not there yet.
fn package_at(h: &mut Harness<'static, Shell>, made: &mut BTreeMap<&'static str, String>, way: &[&str]) -> String {
    way.iter().fold(made["Services"].clone(), |parent, name| {
        let there = agent(h, "uml.package.list", json!({}))["packages"].as_array().unwrap().iter().find_map(|p| {
            let here = p["name"] == *name && p["parent"] == json!(parent);
            here.then(|| p["id"].as_str().unwrap().to_string())
        });
        there.unwrap_or_else(|| run(h, "uml.package.add", json!({ "name": name, "parent": parent })))
    })
}

/// The rows of the menu whose ids start with `menu` that are drawn as marked.
fn filled(h: &Harness<'static, Shell>, menu: &str) -> Vec<String> {
    drawn_in(h, menu, archforge_ui_egui::ux::palette(h.state().state.theme == ThemeKind::Dark).accent_tint.into())
}

/// The rows of the menu whose ids start with `menu` that are drawn on `colour`.
fn drawn_in(h: &Harness<'static, Shell>, menu: &str, colour: egui::Color32) -> Vec<String> {
    fn walk(s: &egui::Shape, colour: egui::Color32, out: &mut Vec<egui::Rect>) {
        match s {
            egui::Shape::Rect(r) if r.fill == colour => out.push(r.rect),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, colour, out)),
            _ => {}
        }
    }
    let mut filled = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, colour, &mut filled));
    let rows = ids(h).into_iter().filter_map(|id| Some((rect_of(h, &id), id.strip_prefix(menu)?.to_string())));
    rows.filter(|(rect, _)| filled.contains(rect)).map(|(_, row)| row).collect()
}

/// The one menu of Models that is open and the one row marked in all of it, by its id there, `-` for none: the
/// +'s as `add class`, a row's own as `row rename` and, with New's list beside it, as `list newInside.actor`.
/// Panics at two menus or two marks, and where a screen reader is told another row of the +'s.
fn shows(h: &Harness<'static, Shell>) -> String {
    let there = ids(h);
    let any = |menu: &str| there.iter().any(|id| id.starts_with(menu));
    let plus = format!("{PLUS}.");
    let open = match (any(&plus), any(ROW_MENU), any(NEW_LIST)) {
        (false, false, false) => return "closed".into(),
        (true, false, false) => "add",
        (false, true, false) => "row",
        (false, true, true) => "list",
        more => panic!("one menu at a time: {more:?}"),
    };
    let marks = [filled(h, &plus), filled(h, ROW_MENU)].concat();
    let mark = match &marks[..] {
        [] => "-",
        [row] => row,
        more => panic!("one mark at a time: {more:?}"),
    };
    if open == "add" {
        assert_eq!(marked(h), said(h, &format!("{PLUS}.{mark}")), "a screen reader is told the same row");
    }
    format!("{open} {mark}")
}

/// What a screen reader says the control `id` is called, where there is one.
fn said(h: &Harness<'static, Shell>, id: &str) -> Option<String> {
    archforge_ui_egui::testing::said(h, id).map(|(name, ..)| name)
}

/// What a person does in an open menu of Models, a row by its id there.
#[derive(Debug, Clone, Copy)]
enum Does {
    Key(Key),
    /// Moves the pointer onto the middle of the row.
    Onto(&'static str),
    /// Moves the pointer to so far above the row, where no row is.
    Above(&'static str, f32),
    /// Moves the pointer out of every menu.
    Off,
    Clicks(&'static str),
}

/// Where the row `id` of the open menu is.
fn menu_row(h: &Harness<'static, Shell>, id: &str) -> egui::Rect {
    let menu = if h.state().explorer.adding() { format!("{PLUS}.") } else { ROW_MENU.to_string() };
    rect_of(h, &format!("{menu}{id}"))
}

/// Moves the pointer to `at`.
fn point(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    h.run();
}

/// Takes each of `steps` in turn; what [`shows`] says after it is what stands beside it.
fn goes(h: &mut Harness<'static, Shell>, case: &str, steps: &[(Does, &str)]) {
    for (n, (does, then)) in steps.iter().enumerate() {
        match *does {
            Does::Key(key) => tap(h, key),
            Does::Onto(id) => {
                let at = menu_row(h, id).center();
                point(h, at);
            }
            Does::Above(id, by) => {
                let at = menu_row(h, id).center_top() - egui::vec2(0.0, by);
                point(h, at);
            }
            Does::Off => point(h, egui::pos2(5.0, 5.0)),
            Does::Clicks(id) => {
                let at = menu_row(h, id).center();
                click(h, at);
            }
        }
        assert_eq!(shows(h), *then, "{case}, step {n}: {does:?}");
    }
}

/// Selects `id` with the pointer away and the keyboard in the tree, every menu closed.
fn at_row(h: &mut Harness<'static, Shell>, id: &str) {
    // New's list closes before its menu.
    for _ in 0..2 {
        if shows(h) != "closed" {
            tap(h, Key::Escape);
        }
    }
    assert_eq!(shows(h), "closed");
    if open_name(h).is_some() {
        tap(h, Key::Escape);
    }
    hold(h, None);
    point(h, egui::pos2(5.0, 5.0));
    select(h, &[id]);
    h.state_mut().explorer.focused = true;
    h.run();
}

/// Opens the +'s menu with `id` selected, by Enter on the button.
fn plus_by_keys(h: &mut Harness<'static, Shell>, id: &str) {
    at_row(h, id);
    hold(h, Some(PLUS));
    tap(h, Key::Enter);
}

/// Opens the +'s menu with `id` selected, by a click.
fn plus_by_pointer(h: &mut Harness<'static, Shell>, id: &str) {
    at_row(h, id);
    press(h, PLUS);
}

/// Opens the own menu of the row of `id` by Shift+F10.
fn menu_by_keys(h: &mut Harness<'static, Shell>, id: &str) {
    at_row(h, id);
    key(h, Key::F10, egui::Modifiers::SHIFT);
}

/// Opens the own menu of the row of `id` by a right click on it.
fn menu_by_pointer(h: &mut Harness<'static, Shell>, id: &str) {
    at_row(h, id);
    let place = rect_of(h, &row(id)).center();
    right_click(h, place);
}

/// The events of `key` pressed and let go.
fn pressed(key: Key, modifiers: egui::Modifiers) -> [egui::Event; 2] {
    [true, false].map(|pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers })
}

/// Lets all of `events` come in one frame.
fn in_one_frame(h: &mut Harness<'static, Shell>, events: impl IntoIterator<Item = egui::Event>) {
    h.input_mut().events.extend(events);
    h.step();
}

/// Presses `key` until `word` is marked in the +'s menu.
fn walk_to(h: &mut Harness<'static, Shell>, key: Key, word: &str) {
    for _ in 0..30 {
        if marked(h).as_deref() == Some(word) {
            return;
        }
        tap(h, key);
    }
    panic!("{key:?} never marks {word}");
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
            assert!(h.state().explorer.adding() && focused(&h), "{theme:?} {opens:?}: open");
            assert_eq!(marked(&h).as_deref(), Some("Class"), "{theme:?} {opens:?}");
            tap(&mut h, Key::Enter);
            assert_eq!(open_name(&h).expect("Enter picks").1, "Class 1", "{theme:?} {opens:?}: the row marked");
            tap(&mut h, Key::Escape);
            assert_eq!(revision(&h), before + 1, "{theme:?} {opens:?}: one step");
            select(&mut h, &[&made["Services"]]);
            hold(&mut h, Some(PLUS));
            tap(&mut h, opens);
            let mut walked = Vec::new();
            for _ in 0..30 {
                if walked.last() == marked(&h).as_ref() {
                    break;
                }
                walked.extend(marked(&h));
                tap(&mut h, Key::ArrowDown);
            }
            assert!(walked.contains(&"Actor".to_string()), "{theme:?} {opens:?}: {walked:?}");
            assert_eq!(walked.last().map(String::as_str), Some("Package"), "{theme:?} {opens:?}: Folder can't be added yet");
            walk_to(&mut h, Key::ArrowUp, "Actor");
            assert!(focused(&h) && selection(&h) == [at(doc(&h), &made["Services"])], "{theme:?} {opens:?}: nothing else moved");
            tap(&mut h, Key::Escape);
            assert!(!h.state().explorer.adding() && focused(&h) && marked(&h).is_none(), "{theme:?} {opens:?}: closed onto +");
            assert_eq!(revision(&h), before + 1, "{theme:?} {opens:?}: nothing added");
            tap(&mut h, opens);
            walk_to(&mut h, Key::ArrowDown, "Actor");
            tap(&mut h, Key::Enter);
            assert_eq!(open_name(&h).expect("its name is open").1, "Actor 1", "{theme:?} {opens:?}");
            typed(&mut h, "Member");
            tap(&mut h, Key::Enter);
            let names: Vec<_> = actors(&mut h, &made["Services"]).into_iter().map(|(_, name)| name).collect();
            assert_eq!(names, ["Member"], "{theme:?} {opens:?}");
        }
    });
}

/// Opened by a click, + marks no row, Enter adds nothing before an arrow marks one, and the arrows leave the
/// tree's selection. Once Tab has gone on to another control no row is marked, and Enter presses that control
/// and adds nothing.
#[test]
fn the_plus_adds_nothing_that_was_not_picked() {
    let (mut h, made) = models(ThemeKind::Light);
    select(&mut h, &[&made["Services"]]);
    let before = revision(&h);
    h.state_mut().explorer.focused = true;
    press(&mut h, PLUS);
    tap(&mut h, Key::Enter);
    assert!(h.state().explorer.adding() && open_name(&h).is_none() && revision(&h) == before, "no row is marked");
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

/// Presses `key` and holds it down for some frames: the press in the first, a repeat in each one after, a Space
/// with the text it types, as the window sends them. `after` looks at each frame, as what a repeat undoes the
/// next one may do again.
fn hold_down(h: &mut Harness<'static, Shell>, key: Key, after: impl Fn(&Harness<'static, Shell>)) {
    key_down(h, key, &[false, true, true, true, true, true], after);
}

/// Holds `key` down for some frames more.
fn repeat(h: &mut Harness<'static, Shell>, key: Key, after: impl Fn(&Harness<'static, Shell>)) {
    key_down(h, key, &[true; 5], after);
}

fn key_down(h: &mut Harness<'static, Shell>, key: Key, repeats: &[bool], after: impl Fn(&Harness<'static, Shell>)) {
    for &repeat in repeats {
        let events = &mut h.input_mut().events;
        events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat, modifiers: egui::Modifiers::NONE });
        if key == Key::Space {
            events.push(egui::Event::Text(" ".into()));
        }
        h.step();
        after(h);
    }
}

/// Lets go of `key`, held down until now, in the frame in which it repeats once more, as a slow frame has both:
/// that does nothing either.
fn let_go(h: &mut Harness<'static, Shell>, key: Key) {
    let stands = |h: &Harness<'static, Shell>| (shows(h), open_name(h), revision(h), selection(h));
    let before = stands(h);
    in_one_frame(h, pressed(key, egui::Modifiers::NONE));
    h.run();
    assert_eq!(stands(h), before, "{key:?} repeated as it was let go");
}

/// Enter or Space held down does one thing in Models, and what it repeats does nothing to what that opened or
/// closed (`case:key-held-after-menu`, for a row's menu in the next test). The + stays open with nothing added,
/// also closed and opened again at once; the Enter that picks there leaves the new name open to be typed over,
/// and + closed.
#[test]
fn a_key_held_down_on_the_plus_does_one_thing() {
    for opens in [Key::Enter, Key::Space] {
        let (mut h, made) = models(ThemeKind::Light);
        select(&mut h, &[&made["Services"]]);
        hold(&mut h, Some(PLUS));
        let before = revision(&h);
        for time in ["opened", "opened again at once"] {
            hold_down(&mut h, opens, |h| {
                assert!(h.state().explorer.adding() && open_name(h).is_none() && revision(h) == before, "{opens:?}: {time}");
            });
            let_go(&mut h, opens);
            tap(&mut h, Key::Escape);
            assert!(!h.state().explorer.adding(), "{opens:?}: {time}, closed");
        }
        tap(&mut h, opens);
        walk_to(&mut h, Key::ArrowDown, "Actor");
        hold_down(&mut h, Key::Enter, |h| {
            assert_eq!(open_name(h).expect("the name stays open").1, "Actor 1", "{opens:?}");
            assert!(!h.state().explorer.adding() && revision(h) == before + 1, "{opens:?}: one actor");
        });
        let_go(&mut h, Key::Enter);
        typed(&mut h, "Member");
        tap(&mut h, Key::Enter);
        let names: Vec<_> = actors(&mut h, &made["Services"]).into_iter().map(|(_, name)| name).collect();
        assert_eq!(names, ["Member"], "{opens:?}");
    }
}

/// Nor does what a held Enter repeats do anything after it has opened or closed a name on a row, opened the
/// submenu of a row's own menu, picked in either, or made something in Properties whose name opens in Models: the
/// next press does.
#[test]
fn enter_held_down_on_a_row_of_models_does_one_thing() {
    let (mut h, made) = models(ThemeKind::Light);
    select(&mut h, &[&made["Services"]]);
    h.state_mut().explorer.focused = true;
    h.run();
    let before = revision(&h);
    let name = |h: &Harness<'static, Shell>| open_name(h).map(|open| open.1);
    hold_down(&mut h, Key::Enter, |h| assert_eq!(name(h).as_deref(), Some("Services"), "opened"));
    let_go(&mut h, Key::Enter);
    hold_down(&mut h, Key::Enter, |h| assert_eq!(name(h), None, "closed"));
    let_go(&mut h, Key::Enter);
    key(&mut h, Key::F10, egui::Modifiers::SHIFT);
    tap(&mut h, Key::ArrowDown);
    hold_down(&mut h, Key::Enter, |h| assert_eq!(name(h).as_deref(), Some("Services"), "Rename"));
    let_go(&mut h, Key::Enter);
    tap(&mut h, Key::Escape);
    key(&mut h, Key::F10, egui::Modifiers::SHIFT);
    hold_down(&mut h, Key::Enter, |h| {
        assert_eq!((shows(h).as_str(), name(h), revision(h)), ("list newInside.package", None, before), "New shows what it makes");
    });
    let_go(&mut h, Key::Enter);
    hold_down(&mut h, Key::Enter, |h| assert!(name(h).is_some() && revision(h) == before + 1, "one made, its name open"));
    let_go(&mut h, Key::Enter);
    tap(&mut h, Key::Escape);
    let profile = run(&mut h, "uml.profile.add", json!({ "package": made["Shop"], "name": "Desk work" }));
    select(&mut h, &[&profile]);
    let before = revision(&h);
    hold(&mut h, Some("workspace.properties.profile.stereotypes.add"));
    let made_once = (Some("Stereotype 1"), before + 1);
    hold_down(&mut h, Key::Enter, |h| assert_eq!((name(h).as_deref(), revision(h)), made_once, "made in Properties, its name open in Models"));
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
        assert!(h.state().explorer.adding());
    };
    let first = |h: &Harness<'static, Shell>| {
        let rows = ids(h).into_iter().filter(|id| id.starts_with(&format!("{PLUS}.")));
        rows.min_by(|a, b| rect_of(h, a).top().total_cmp(&rect_of(h, b).top())).unwrap()
    };
    let services = json!(made["Services"]);
    select(&mut h, &[&made["Services"]]);
    hold(&mut h, Some(PLUS));
    tap(&mut h, Key::Enter);
    walk_to(&mut h, Key::ArrowDown, "Object");
    let was = first(&h);
    selects(&mut h, &kinds);
    assert_ne!(first(&h), was, "the offers moved");
    assert_eq!(marked(&h).as_deref(), Some("Object"));
    walk_to(&mut h, Key::ArrowUp, "Literal");
    let before = revision(&h);
    selects(&mut h, &services);
    assert_eq!(marked(&h), None, "a package holds no literal");
    tap(&mut h, Key::Enter);
    assert_eq!((revision(&h), open_name(&h)), (before, None), "nothing is marked");
    walk_to(&mut h, Key::ArrowDown, "Object");
    selects(&mut h, &kinds);
    tap(&mut h, Key::Enter);
    let object = open_name(&h).expect("Enter picks").0;
    let objects = agent(&mut h, "uml.object.list", json!({ "package": services }));
    assert!(objects.to_string().contains(&object), "{object} in {objects}");
    // The pointer resting where the marked entry was marks nothing either, until it moves.
    tap(&mut h, Key::Escape);
    select(&mut h, &[kinds.as_str().unwrap()]);
    press(&mut h, PLUS);
    let literal = rect_of(&h, &format!("{PLUS}.literal")).center();
    let menu = format!("{PLUS}.");
    point(&mut h, literal);
    assert_eq!(filled(&h, &menu), ["literal"]);
    let before = revision(&h);
    selects(&mut h, &services);
    assert_eq!(filled(&h, &menu), Vec::<String>::new(), "another entry came under the pointer");
    tap(&mut h, Key::Enter);
    assert_eq!((revision(&h), open_name(&h)), (before, None));
    point(&mut h, literal + egui::vec2(3.0, 0.0));
    assert_eq!(filled(&h, &menu), ["class"]);
    tap(&mut h, Key::Enter);
    assert_eq!(open_name(&h).expect("the marked row").1, "Class 1");
}

/// One row of the +'s menu is marked at a time, though the pointer rests on another where the menu opened: the
/// one the arrows reached, until the pointer moves onto a row, which then is the marked one that Enter picks.
/// The same in New ▸ on a row.
#[test]
fn one_row_of_a_menu_is_marked_by_the_keys_or_by_the_pointer() {
    let (mut h, made) = models(ThemeKind::Light);
    select(&mut h, &[&made["Services"]]);
    press(&mut h, PLUS);
    let [class, object, actor] = ["class", "object", "actor"].map(|kind| rect_of(&h, &format!("{PLUS}.{kind}")).center());
    tap(&mut h, Key::Escape);
    point(&mut h, object);
    hold(&mut h, Some(PLUS));
    tap(&mut h, Key::Enter);
    let menu = format!("{PLUS}.");
    assert_eq!(filled(&h, &menu), ["class"], "the pointer rests on Object");
    tap(&mut h, Key::ArrowDown);
    assert_eq!(filled(&h, &menu), ["interface"]);
    // Also in the frame in which the pointer moves, as none may follow.
    h.event(egui::Event::PointerMoved(actor));
    h.step();
    assert_eq!((filled(&h, &menu), marked(&h).as_deref()), (vec!["actor".to_string()], Some("Actor")), "the pointer moved");
    tap(&mut h, Key::ArrowDown);
    assert_eq!(filled(&h, &menu), ["object"], "on from there, the pointer resting");
    point(&mut h, actor + egui::vec2(3.0, 0.0));
    tap(&mut h, Key::Enter);
    assert_eq!(open_name(&h).expect("the marked row").1, "Actor 1");
    tap(&mut h, Key::Escape);
    point(&mut h, class);
    let menu = NEW_LIST;
    let place = rect_of(&h, &row(&made["Services"])).center();
    right_click(&mut h, place);
    press(&mut h, "workspace.explorer.contextMenu.newInside");
    let to = rect_of(&h, &format!("{menu}actor")).center();
    point(&mut h, to);
    point(&mut h, to + egui::vec2(3.0, 0.0));
    assert_eq!(filled(&h, menu), ["actor"]);
    tap(&mut h, Key::ArrowUp);
    assert_eq!(filled(&h, menu).len(), 1, "the pointer rests on Actor");
    assert_ne!(filled(&h, menu), ["actor"]);
}

/// The marked row is the one Enter picks, also when the pointer moves onto it in the frame of the press, in the
/// +'s menu, a row's own menu and its submenu, and while the pointer rests on another row than the arrows
/// reached.
#[test]
fn enter_picks_the_row_that_is_marked_in_its_frame() {
    let (mut h, made) = models(ThemeKind::Light);
    let context = ROW_MENU;
    let middle = |h: &Harness<'static, Shell>, id: String| rect_of(h, &id).center();
    let onto_and_enter = |h: &mut Harness<'static, Shell>, at: egui::Pos2| {
        in_one_frame(h, [egui::Event::PointerMoved(at)].into_iter().chain(pressed(Key::Enter, egui::Modifiers::NONE)));
        h.run();
    };
    let name = |h: &Harness<'static, Shell>| open_name(h).map(|open| open.1);
    let open = |h: &mut Harness<'static, Shell>| {
        tap(h, Key::Escape);
        h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
        select(h, &[&made["Services"]]);
        h.state_mut().explorer.focused = true;
        key(h, Key::F10, egui::Modifiers::SHIFT);
        assert_eq!(filled(h, context), ["newInside"]);
    };
    h.event(egui::Event::PointerMoved(egui::pos2(5.0, 5.0)));
    select(&mut h, &[&made["Services"]]);
    hold(&mut h, Some(PLUS));
    tap(&mut h, Key::Enter);
    assert_eq!(marked(&h).as_deref(), Some("Class"));
    let actor = middle(&h, format!("{PLUS}.actor"));
    onto_and_enter(&mut h, actor);
    assert_eq!(name(&h).as_deref(), Some("Actor 1"), "+");
    // A row's own menu: from New ▸ onto Rename, and back onto New ▸, whose first row Enter then marks.
    open(&mut h);
    let [inside, rename] = ["newInside", "rename"].map(|row| middle(&h, format!("{context}{row}")));
    onto_and_enter(&mut h, rename);
    assert_eq!(name(&h).as_deref(), Some("Services"), "Rename");
    open(&mut h);
    tap(&mut h, Key::ArrowDown);
    assert_eq!(filled(&h, context), ["rename"]);
    onto_and_enter(&mut h, inside);
    assert_eq!(shows(&h), "list newInside.package", "New shows what it makes, its first row marked");
    // In the submenu, and from it back onto a row beside it.
    let actor = middle(&h, format!("{context}newInside.actor"));
    onto_and_enter(&mut h, actor);
    assert_eq!(name(&h).as_deref(), Some("Actor 2"), "New ▸ Actor");
    open(&mut h);
    tap(&mut h, Key::Enter);
    assert_eq!(shows(&h), "list newInside.package");
    onto_and_enter(&mut h, rename);
    assert_eq!(name(&h).as_deref(), Some("Services"), "Rename beside the submenu");
    // The pointer rests on Rename, and the arrows go on from there.
    open(&mut h);
    point(&mut h, rename);
    tap(&mut h, Key::ArrowDown);
    assert_eq!(filled(&h, context), ["delete"], "no diagram shows Services");
    tap(&mut h, Key::Enter);
    assert!(name(&h).is_none() && !ids(&h).contains(&row(&made["Services"])), "Delete from model");
}

/// `case:menu-opened-by-keys`: the first row that can be picked is marked, Rename where New is grey, wherever the
/// pointer rests. The menu reads no key in the frame in which it opens, so one that comes with it does nothing.
#[test]
fn a_menu_the_keys_open_has_its_first_row_marked() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let kinds = run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }));
        let before = revision(&h);
        for opens in [Key::Enter, Key::Space] {
            at_row(&mut h, &made["Services"]);
            hold(&mut h, Some(PLUS));
            tap(&mut h, opens);
            assert_eq!(shows(&h), "add class", "{theme:?} {opens:?}");
        }
        menu_by_keys(&mut h, &made["Services"]);
        assert_eq!(shows(&h), "row newInside", "{theme:?}");
        let rename = menu_row(&h, "rename").center();
        at_row(&mut h, &made["Services"]);
        point(&mut h, rename);
        key(&mut h, Key::F10, egui::Modifiers::SHIFT);
        assert_eq!(shows(&h), "row newInside", "{theme:?}: the pointer rests where Rename came to stand");
        menu_by_keys(&mut h, &kinds);
        assert_eq!(shows(&h), "row rename", "{theme:?}: an enumeration holds nothing");
        at_row(&mut h, &made["Services"]);
        let both = pressed(Key::F10, egui::Modifiers::SHIFT).into_iter().chain(pressed(Key::Enter, egui::Modifiers::NONE));
        in_one_frame(&mut h, both);
        h.run();
        assert_eq!(shows(&h), "row newInside", "{theme:?}: Enter came with ⇧F10");
        at_row(&mut h, &made["Services"]);
        hold(&mut h, Some(PLUS));
        in_one_frame(&mut h, [Key::Space, Key::Enter].into_iter().flat_map(|key| pressed(key, egui::Modifiers::NONE)));
        h.run();
        assert_eq!((shows(&h).as_str(), revision(&h)), ("add class", before), "{theme:?}: Enter came with Space");
    });
}

/// `case:menu-opened-by-keys`, where Delete from model is the first row that can be picked, as on an attribute
/// and an operation: nothing is marked, so Enter right after ⇧F10 deletes nothing, also held down. An arrow
/// marks it, and then Enter does it.
#[test]
fn a_menu_the_keys_open_has_no_row_marked_that_deletes() {
    use Does::{Key as Press, Onto};
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let open = run(&mut h, "uml.operation.add", json!({ "class": made["Desk"], "name": "open" }));
        let before = revision(&h);
        for (n, member) in [&made["number"], &open].into_iter().enumerate() {
            menu_by_keys(&mut h, member);
            assert_eq!(shows(&h), "row -", "{theme:?}");
            hold_down(&mut h, Key::Enter, |h| assert_eq!((shows(h).as_str(), revision(h)), ("row -", before + n as u64), "{theme:?}"));
            let_go(&mut h, Key::Enter);
            goes(&mut h, "by the pointer", &[(Onto("delete"), "row delete"), (Press(Key::Escape), "closed")]);
            menu_by_keys(&mut h, member);
            goes(&mut h, "by an arrow", &[(Press(Key::ArrowDown), "row delete"), (Press(Key::Enter), "closed")]);
            assert_eq!(revision(&h), before + n as u64 + 1, "{theme:?}: deleted once");
            assert!(!ids(&h).contains(&row(member)), "{theme:?}");
        }
    });
}

/// `case:menu-opened-by-pointer`: nothing is marked, so Enter does nothing (`case:enter-without-mark`).
#[test]
fn a_menu_the_pointer_opens_has_no_mark() {
    let (mut h, made) = models(ThemeKind::Light);
    let before = revision(&h);
    for (open, shown) in [(plus_by_pointer as fn(&mut Harness<'static, Shell>, &str), "add -"), (menu_by_pointer, "row -")] {
        open(&mut h, &made["Services"]);
        assert_eq!(shows(&h), shown);
        tap(&mut h, Key::Enter);
        assert_eq!((shows(&h).as_str(), revision(&h), open_name(&h)), (shown, before, None));
    }
}

/// The pointer marks the row it moves onto, `case:pointer-onto-live-row`, also from New ▸, whose list then
/// closes, and `case:pointer-onto-new` opens that list, which has no mark until the pointer or a key goes into
/// it. `case:pointer-onto-grey-row` takes the mark away, and the list with it where the grey row is beside New.
/// `case:pointer-off-the-rows`, over an edge, a line or the heading or outside, it changes nothing.
#[test]
fn the_pointer_marks_the_row_it_moves_onto() {
    use Does::{Above, Key as Press, Off, Onto};
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        plus_by_pointer(&mut h, &made["Services"]);
        goes(
            &mut h,
            "+",
            &[
                (Onto("actor"), "add actor"),
                (Off, "add actor"),
                (Onto("package"), "add package"),
                (Onto("folder"), "add -"),
                (Press(Key::Enter), "add -"),
                (Off, "add -"),
                (Onto("actor"), "add actor"),
                (Above("class", 2.0), "add actor"),
            ],
        );
        menu_by_pointer(&mut h, &made["Services"]);
        goes(
            &mut h,
            "a row's menu",
            &[
                (Onto("rename"), "row rename"),
                (Onto("newInside"), "list newInside"),
                (Onto("newInside.actor"), "list newInside.actor"),
                (Above("newInside.package", 12.0), "list newInside.actor"),
                (Above("newInside.class", 3.0), "list newInside.actor"),
                (Above("newInside", 2.0), "list newInside.actor"),
                (Off, "list newInside.actor"),
                (Onto("newInside"), "list newInside"),
                (Onto("rename"), "row rename"),
                (Above("delete", 3.0), "row rename"),
                (Above("newInside", 2.0), "row rename"),
                (Off, "row rename"),
                (Onto("show"), "row -"),
                (Press(Key::Enter), "row -"),
                (Onto("newInside"), "list newInside"),
                (Onto("show"), "row -"),
            ],
        );
        menu_by_pointer(&mut h, &made["Desk"]);
        goes(
            &mut h,
            "a class's menu",
            &[
                (Onto("newInside"), "list newInside"),
                (Onto("newInside.interface"), "list newInside.interface"),
                (Onto("newInside.package"), "list -"),
                (Press(Key::Enter), "list -"),
                (Press(Key::ArrowDown), "list newInside.class"),
            ],
        );
        // New ▸ shows what is open and does not read as marked while the mark is in its list.
        let quiet = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).page.into();
        assert_eq!(drawn_in(&h, ROW_MENU, quiet), ["newInside"], "{theme:?}");
    });
}

/// The pointer marks the row it moves onto with its button held down too: pressed on one row and let go on
/// another it picks neither, and Enter does the one marked.
#[test]
fn the_mark_follows_the_pointer_with_its_button_down() {
    let (mut h, made) = models(ThemeKind::Light);
    let member = added(&mut h, &made["Services"], "Member");
    let before = revision(&h);
    let button = |at: egui::Pos2, pressed: bool| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let (services, member) = (made["Services"].as_str(), member.as_str());
    for (open, on, from, onto, marks) in [
        (menu_by_pointer as fn(&mut Harness<'static, Shell>, &str), member, "delete", "show", "row -"),
        (menu_by_pointer, member, "delete", "rename", "row rename"),
        (menu_by_pointer, services, "delete", "newInside", "list newInside"),
        (plus_by_pointer, services, "class", "folder", "add -"),
        (plus_by_pointer, services, "class", "actor", "add actor"),
    ] {
        open(&mut h, on);
        let [from, onto] = [from, onto].map(|id| menu_row(&h, id).center());
        point(&mut h, from);
        h.event(button(from, true));
        h.run();
        point(&mut h, onto);
        assert_eq!(shows(&h), marks, "the button down");
        h.event(button(onto, false));
        h.run();
        assert_eq!((shows(&h).as_str(), revision(&h), open_name(&h)), (marks, before, None), "let go");
    }
    tap(&mut h, Key::Enter);
    assert_eq!(open_name(&h).map(|open| open.1).as_deref(), Some("Actor 1"), "the row marked, not the one pressed");
}

/// The rows of what is open whose ids start with `menu`, each by its id there and where it is, from the top.
fn rows_in(h: &Harness<'static, Shell>, menu: &str) -> Vec<(String, egui::Rect)> {
    let own = |id: &String| id.starts_with(menu) && (menu == NEW_LIST || !id.starts_with(NEW_LIST));
    let mut rows: Vec<_> = ids(h).into_iter().filter(own).map(|id| (id[menu.len()..].to_string(), rect_of(h, &id))).collect();
    rows.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    rows
}

/// On the edge that two rows share, the row marked is the one that a click there picks, in all three menus and
/// beside a grey row too.
#[test]
fn the_row_marked_on_an_edge_is_the_one_a_click_picks() {
    let (mut h, made) = models(ThemeKind::Light);
    let list = |h: &mut Harness<'static, Shell>, id: &str| {
        menu_by_pointer(h, id);
        goes(h, "New's list", &[(Does::Onto("newInside"), "list newInside")]);
    };
    let plus = format!("{PLUS}.");
    let button = |pos: egui::Pos2, pressed: bool| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let before = revision(&h);
    let mut edges = BTreeMap::new();
    for on in ["Services", "Desk"] {
        let menus: [(&dyn Fn(&mut Harness<'static, Shell>, &str), &str); 3] =
            [(&plus_by_pointer, &plus), (&menu_by_pointer, ROW_MENU), (&list, NEW_LIST)];
        for (open, menu) in menus {
            open(&mut h, &made[on]);
            let rows = rows_in(&h, menu);
            for pair in rows.windows(2).filter(|pair| pair[0].1.bottom() == pair[1].1.top()) {
                let edge = pair[0].1.center_bottom();
                open(&mut h, &made[on]);
                point(&mut h, edge);
                let mark = [filled(&h, menu), filled(&h, &plus)].concat();
                h.event(button(edge, true));
                h.run();
                let down = |id: &String| h.ctx.read_response(archforge_ui_egui::widgets::egui_id(id)).is_some_and(|r| r.is_pointer_button_down_on());
                let pressed: Vec<_> = rows.iter().map(|(id, _)| id.clone()).filter(|id| down(&format!("{menu}{id}"))).collect();
                assert_eq!(mark.first(), pressed.first(), "{on}: between {} and {} of {menu}", pair[0].0, pair[1].0);
                *edges.entry(menu.to_string()).or_insert(0) += 1;
                // Let go elsewhere, so nothing is picked.
                point(&mut h, egui::pos2(5.0, 5.0));
                h.event(button(egui::pos2(5.0, 5.0), false));
                h.run();
            }
        }
    }
    assert_eq!((revision(&h), edges.len()), (before, 3), "{edges:?}");
    assert!(edges.values().all(|n| *n > 3), "{edges:?}");
    // And a click all through.
    plus_by_pointer(&mut h, &made["Services"]);
    let edge = menu_row(&h, "actor").center_top();
    click(&mut h, edge);
    assert_eq!(open_name(&h).map(|open| open.1).as_deref(), Some("Actor 1"));
}

/// In a narrow window New's list lies over a part of its own menu. There the pointer is in the list: over that
/// one's heading it changes nothing, though New ▸ is under it.
#[test]
fn a_row_that_the_list_of_new_covers_takes_no_mark() {
    use Does::Onto;
    let (mut h, made) = models(ThemeKind::Light);
    h.set_size(egui::vec2(700.0, 700.0));
    h.run();
    at_row(&mut h, &made["Services"]);
    // Where neither side of the menu has room for the list.
    let place = egui::pos2(228.0, rect_of(&h, &row(&made["Services"])).center().y);
    right_click(&mut h, place);
    goes(&mut h, "New's list", &[(Onto("newInside"), "list newInside"), (Onto("newInside.actor"), "list newInside.actor")]);
    let (new, first) = (menu_row(&h, "newInside"), menu_row(&h, "newInside.package"));
    let heading = egui::pos2(first.right() + 1.0, new.center().y - 5.0);
    assert!(new.contains(heading) && first.left() < new.left() && heading.y < first.top(), "{new:?} {first:?}");
    point(&mut h, heading);
    assert_eq!(shows(&h), "list newInside.actor");
}

/// An agent selects another element in the very frame in which the pointer moves onto a row of the +'s menu, so
/// other rows stand there: the one there now is marked, and Enter in that frame does it.
#[test]
fn the_pointer_marks_the_row_that_stands_there_now() {
    let (mut h, made) = models(ThemeKind::Light);
    let kinds = run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }));
    let selects = |h: &mut Harness<'static, Shell>| {
        let select = json!({ "command": "view.select", "params": { "ids": [kinds] } });
        archforge_ui_egui::control::answer(h.state_mut(), "engine.execute", &select).unwrap();
    };
    let plus = format!("{PLUS}.");
    plus_by_pointer(&mut h, &kinds);
    let there = rows_in(&h, &plus);
    let before = revision(&h);
    let mut others = 0;
    for (stands, place) in there {
        plus_by_pointer(&mut h, &made["Services"]);
        others += usize::from(rows_in(&h, &plus).iter().all(|(id, at)| *at != place || *id != stands));
        selects(&mut h);
        in_one_frame(&mut h, [egui::Event::PointerMoved(place.center())]);
        let marks = if stands == "folder" { "-" } else { &stands };
        assert_eq!(shows(&h), format!("add {marks}"));
    }
    assert!(others > 3 && revision(&h) == before, "{others} rows moved");
    plus_by_pointer(&mut h, &kinds);
    let first = menu_row(&h, "literal").center();
    plus_by_pointer(&mut h, &made["Services"]);
    selects(&mut h);
    in_one_frame(&mut h, [egui::Event::PointerMoved(first)].into_iter().chain(pressed(Key::Enter, egui::Modifiers::NONE)));
    h.run();
    assert_eq!(open_name(&h).map(|open| open.1).as_deref(), Some("Literal 1"), "not the class that stood there");
}

/// In a window 400 high, also with the interface enlarged, the +'s menu moves up as a row's own does: every row
/// that can be picked is whole in the window. It never lies over its button, so a second click on that closes it
/// and picks nothing, as a press outside does.
#[test]
fn the_plus_shows_all_it_offers_in_a_low_window() {
    let (mut h, made) = models(ThemeKind::Light);
    let kinds = run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }));
    let plus = format!("{PLUS}.");
    for zoom in [1.0, 1.1, 1.2, 1.3] {
        for explorer in [240.0, 368.0] {
            for on in [&made["Services"], &kinds] {
                let case = format!("{zoom} {explorer} {on}");
                h.set_size(egui::vec2(1440.0, 400.0) / zoom);
                h.state_mut().state.explorer_width = explorer;
                h.run();
                let window = h.ctx.content_rect();
                let before = revision(&h);
                let button = rect_of(&h, PLUS);
                plus_by_pointer(&mut h, on);
                assert_eq!(shows(&h), "add -", "{case}: the click that opens it picks nothing");
                let rows = rows_in(&h, &plus);
                let whole = |(_, row): &&(String, egui::Rect)| row.height() == 30.0 && window.contains_rect(*row);
                let cut: Vec<_> = rows.iter().filter(|row| !whole(row)).map(|(id, _)| id.as_str()).collect();
                let high = 8.0 + rows.len() as f32 * 30.0;
                assert_eq!(cut, if high + 16.0 > window.height() { vec!["folder"] } else { vec![] }, "{case}");
                assert!(rows.iter().all(|(_, row)| !row.intersects(button)), "{case}: over its button");
                click(&mut h, button.center());
                assert_eq!((shows(&h).as_str(), revision(&h)), ("closed", before), "{case}: a second click");
                plus_by_pointer(&mut h, on);
                click(&mut h, window.right_bottom() - egui::vec2(60.0, 60.0));
                assert_eq!((shows(&h).as_str(), revision(&h)), ("closed", before), "{case}: a press outside");
                plus_by_pointer(&mut h, on);
                let last = menu_row(&h, "package").center();
                click(&mut h, last);
                assert_eq!(open_name(&h).map(|open| open.1).as_deref(), Some("Package 1"), "{case}: the last one");
                tap(&mut h, Key::Escape);
                agent_history(&mut h, "undo");
            }
        }
    }
}

/// `case:arrow-from-mark`: an arrow goes to the next row that can be picked, past a grey one, and stops at the
/// ends. `case:arrow-without-mark`: it marks the first one of what opened last, so of New's list also while the
/// mark is on New.
#[test]
fn an_arrow_walks_the_rows_of_the_menu_opened_last() {
    use Does::{Key as Press, Onto};
    use Key::{ArrowDown, ArrowUp};
    let (mut h, made) = models(ThemeKind::Light);
    for first in [ArrowDown, ArrowUp] {
        plus_by_pointer(&mut h, &made["Services"]);
        goes(&mut h, "+", &[(Press(first), "add class"), (Press(ArrowUp), "add class"), (Press(ArrowDown), "add interface")]);
        goes(&mut h, "+", &[(Onto("package"), "add package"), (Press(ArrowDown), "add package")]);
        menu_by_pointer(&mut h, &made["Services"]);
        goes(
            &mut h,
            "a row's menu",
            &[
                (Press(first), "row newInside"),
                (Press(ArrowUp), "row newInside"),
                (Press(ArrowDown), "row rename"),
                (Press(ArrowDown), "row delete"),
                (Press(ArrowDown), "row delete"),
                (Press(ArrowUp), "row rename"),
                (Onto("newInside"), "list newInside"),
                (Press(first), "list newInside.package"),
                (Press(ArrowUp), "list newInside.package"),
                (Press(ArrowDown), "list newInside.profile"),
                (Onto("newInside.object"), "list newInside.object"),
                (Press(ArrowDown), "list newInside.object"),
            ],
        );
    }
}

/// `case:enter-or-right-on-new` opens New's list with its first row marked and makes nothing, whether the list
/// was open already; `case:enter-on-live-row` does the marked row and closes the menu, in all three;
/// `case:enter-without-mark` does nothing. `case:left-or-escape-in-submenu` goes back onto New, and
/// `case:escape-closes-menu` closes the menu otherwise.
#[test]
fn the_keys_do_what_is_marked_in_a_menu() {
    use Does::{Clicks, Key as Press, Onto};
    use Key::{ArrowDown, ArrowLeft, ArrowRight, Enter, Escape};
    let (mut h, made) = models(ThemeKind::Light);
    let before = revision(&h);
    for opens in [Enter, ArrowRight] {
        for back in [ArrowLeft, Escape] {
            menu_by_keys(&mut h, &made["Services"]);
            goes(&mut h, "by the keys", &[(Press(opens), "list newInside.package"), (Press(back), "row newInside")]);
            goes(&mut h, "by the pointer", &[(Onto("rename"), "row rename"), (Onto("newInside"), "list newInside"), (Press(back), "row newInside")]);
            // Finding of the PR agent: back on New ▸ from its list, where the mark was left in there.
            let again = [
                (Onto("rename"), "row rename"),
                (Onto("newInside"), "list newInside"),
                (Onto("newInside.actor"), "list newInside.actor"),
                (Onto("newInside"), "list newInside"),
                (Press(opens), "list newInside.package"),
                (Clicks("newInside"), "list newInside"),
                (Press(opens), "list newInside.package"),
                (Press(back), "row newInside"),
                (Press(Escape), "closed"),
            ];
            goes(&mut h, "back from the list", &again);
        }
    }
    plus_by_pointer(&mut h, &made["Services"]);
    goes(&mut h, "+", &[(Press(Enter), "add -"), (Press(ArrowRight), "add -"), (Press(Escape), "closed")]);
    menu_by_pointer(&mut h, &made["Services"]);
    goes(&mut h, "a row's menu", &[(Press(Enter), "row -"), (Press(ArrowRight), "row -"), (Press(ArrowLeft), "row -"), (Press(Escape), "closed")]);
    assert_eq!((revision(&h), open_name(&h)), (before, None), "nothing was made");
    let name = |h: &Harness<'static, Shell>| open_name(h).map(|open| open.1);
    plus_by_keys(&mut h, &made["Services"]);
    goes(&mut h, "+", &[(Press(ArrowDown), "add interface"), (Press(Enter), "closed")]);
    assert_eq!(name(&h).as_deref(), Some("Interface 1"));
    menu_by_keys(&mut h, &made["Services"]);
    goes(&mut h, "a row's menu", &[(Press(ArrowDown), "row rename"), (Press(ArrowRight), "row rename"), (Press(Enter), "closed")]);
    assert_eq!(name(&h).as_deref(), Some("Services"));
    menu_by_keys(&mut h, &made["Services"]);
    goes(&mut h, "New's list", &[(Press(Enter), "list newInside.package"), (Press(ArrowRight), "list newInside.package"), (Press(Enter), "closed")]);
    assert_eq!((name(&h).as_deref(), revision(&h)), (Some("Package 1"), before + 2), "one of each");
}

/// The keys, the pointer and Enter of one frame count in that order, in all three menus: the row the pointer
/// moved onto, not the one an arrow reached, and a grey one is none.
#[test]
fn enter_takes_the_mark_as_the_frame_leaves_it() {
    let (mut h, made) = models(ThemeKind::Light);
    let name = |h: &Harness<'static, Shell>| open_name(h).map(|open| open.1);
    let all = |h: &mut Harness<'static, Shell>, onto: &str| {
        let at = menu_row(h, onto).center();
        let [down, enter] = [Key::ArrowDown, Key::Enter].map(|key| pressed(key, egui::Modifiers::NONE));
        // Enter first, as the order in which they came is not the order in which they count.
        in_one_frame(h, enter.into_iter().chain([egui::Event::PointerMoved(at)]).chain(down));
        h.run();
    };
    plus_by_keys(&mut h, &made["Services"]);
    all(&mut h, "folder");
    assert_eq!((shows(&h).as_str(), name(&h)), ("add -", None));
    all(&mut h, "actor");
    assert_eq!((shows(&h).as_str(), name(&h).as_deref()), ("closed", Some("Actor 1")));
    menu_by_keys(&mut h, &made["Services"]);
    all(&mut h, "show");
    assert_eq!((shows(&h).as_str(), name(&h)), ("row -", None));
    all(&mut h, "rename");
    assert_eq!((shows(&h).as_str(), name(&h).as_deref()), ("closed", Some("Services")));
    menu_by_keys(&mut h, &made["Services"]);
    all(&mut h, "newInside");
    assert_eq!((shows(&h).as_str(), name(&h)), ("list newInside.package", None));
    all(&mut h, "newInside.actor");
    assert_eq!((shows(&h).as_str(), name(&h).as_deref()), ("closed", Some("Actor 2")));
}

/// A mark goes with its row. In an actor's own menu the pointer goes from Delete onto the grey Show in diagram,
/// and Enter deletes nothing. `case:marked-row-goes`: an agent deletes the diagram that shows a class while Show
/// in diagram is marked, and Enter does nothing; an agent deletes the element itself, and its menu goes.
#[test]
fn a_row_gone_grey_or_gone_holds_no_mark() {
    use Does::{Key as Press, Onto};
    let (mut h, made) = models(ThemeKind::Light);
    let member = added(&mut h, &made["Services"], "Member");
    menu_by_pointer(&mut h, &member);
    let before = revision(&h);
    goes(&mut h, "an actor's menu", &[(Onto("delete"), "row delete"), (Onto("show"), "row -"), (Press(Key::Enter), "row -")]);
    assert!(revision(&h) == before && ids(&h).contains(&row(&member)), "it is still there");
    // The first is the default one of Services, which only goes for another.
    let [_, d] = ["Overview", "Desks"]
        .map(|name| run(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": name })));
    run(&mut h, "diagram.place", json!({ "diagram": d, "element": made["Loan"], "x": 80, "y": 80 }));
    menu_by_keys(&mut h, &made["Loan"]);
    goes(&mut h, "a class's menu", &[(Press(Key::ArrowDown), "row rename"), (Press(Key::ArrowDown), "row show")]);
    agent(&mut h, "diagram.remove", json!({ "diagram": d }));
    assert_eq!(shows(&h), "row -", "no diagram shows it any more");
    let before = revision(&h);
    goes(
        &mut h,
        "a class's menu",
        &[(Press(Key::Enter), "row -"), (Press(Key::ArrowDown), "row newInside"), (Press(Key::Enter), "list newInside.class")],
    );
    agent(&mut h, "element.remove", json!({ "ids": [made["Loan"]] }));
    assert_eq!(shows(&h), "closed", "its row is gone");
    tap(&mut h, Key::Enter);
    assert_eq!((revision(&h), open_name(&h)), (before + 1, None), "the agent's step alone");
}

/// `case:second-menu-opens`: one menu of Models is open at a time, and one that opens closes the other, both ways
/// round, by the keys and by the pointer, and starts as it does alone.
#[test]
fn a_menu_that_opens_closes_the_other() {
    use Does::Key as Press;
    let (mut h, made) = models(ThemeKind::Light);
    let before = revision(&h);
    let services = made["Services"].as_str();
    plus_by_pointer(&mut h, services);
    key(&mut h, Key::F10, egui::Modifiers::SHIFT);
    goes(
        &mut h,
        "⇧F10 over +",
        &[(Press(Key::ArrowDown), "row rename"), (Press(Key::ArrowUp), "row newInside"), (Press(Key::Enter), "list newInside.package")],
    );
    press(&mut h, PLUS);
    assert_eq!(shows(&h), "add -", "a click on + beside a row's menu");
    // On the row's part that the +'s menu leaves free.
    let place = egui::pos2(menu_row(&h, "class").left() - 12.0, rect_of(&h, &row(services)).center().y);
    right_click(&mut h, place);
    assert_eq!(shows(&h), "row -", "a right click with + open");
    for opens in [Key::Enter, Key::Space] {
        menu_by_keys(&mut h, services);
        hold(&mut h, Some(PLUS));
        hold_down(&mut h, opens, |h| assert_eq!(shows(h), "add class", "{opens:?} on + beside a row's menu"));
        let_go(&mut h, opens);
    }
    assert_eq!((revision(&h), open_name(&h)), (before, None), "nothing was made");
    // With another explorer shown there is none to read a key, nor once Models is back.
    for open in [plus_by_keys as fn(&mut Harness<'static, Shell>, &str), menu_by_keys] {
        open(&mut h, services);
        for shown in [archforge_shell_api::state::Explorer::Diagrams, archforge_shell_api::state::Explorer::Models] {
            h.state_mut().state.show_explorer(shown);
            h.run();
            assert_eq!(shows(&h), "closed", "{shown:?}");
        }
    }
    let other = rect_of(&h, &row(&made["Shop"])).center();
    menu_by_pointer(&mut h, services);
    right_click(&mut h, other);
    assert_eq!((shows(&h).as_str(), h.state().explorer.row_menu()), ("row -", archforge_mof::Uuid::parse(&made["Shop"])));
}

/// `case:plus-pressed-again` closes the +'s menu, by a click and by Space, and `case:press-outside` closes any:
/// nothing is picked. A click on the line between two rows of a menu picks neither.
#[test]
fn a_press_beside_the_rows_picks_nothing() {
    use Does::{Clicks, Key as Press, Onto};
    let (mut h, made) = models(ThemeKind::Light);
    let before = revision(&h);
    plus_by_pointer(&mut h, &made["Services"]);
    goes(&mut h, "+", &[(Onto("actor"), "add actor")]);
    press(&mut h, PLUS);
    assert_eq!(shows(&h), "closed", "a second click");
    plus_by_keys(&mut h, &made["Services"]);
    goes(&mut h, "+", &[(Press(Key::Space), "closed")]);
    let away = h.ctx.content_rect().center();
    for (open, marks) in [(plus_by_keys as fn(&mut Harness<'static, Shell>, &str), "add class"), (menu_by_keys, "row newInside")] {
        open(&mut h, &made["Services"]);
        assert_eq!(shows(&h), marks);
        click(&mut h, away);
        assert_eq!(shows(&h), "closed", "{marks}: a press outside");
    }
    menu_by_keys(&mut h, &made["Services"]);
    goes(&mut h, "New's list", &[(Clicks("newInside"), "list newInside"), (Onto("newInside.actor"), "list newInside.actor")]);
    click(&mut h, away);
    assert_eq!(shows(&h), "closed", "a press outside the list");
    let member = added(&mut h, &made["Services"], "Member");
    menu_by_pointer(&mut h, &member);
    let line = menu_row(&h, "delete").center_top() - egui::vec2(0.0, 3.0);
    click(&mut h, line);
    assert_eq!((shows(&h).as_str(), revision(&h)), ("row -", before + 1), "on the line above Delete");
}

/// `case:press-outside` in one frame with a key: the menu closes and nothing is picked, whichever came first, for
/// Enter on a marked row and for Enter or an arrow that opens New's list, in all three.
#[test]
fn a_press_outside_closes_a_menu_whatever_key_comes_with_it() {
    use Does::Onto;
    let (mut h, made) = models(ThemeKind::Light);
    let before = revision(&h);
    let away = h.ctx.content_rect().center();
    let press = |button: egui::PointerButton| {
        [true, false].map(|pressed| egui::Event::PointerButton { pos: away, button, pressed, modifiers: egui::Modifiers::NONE })
    };
    let list = |h: &mut Harness<'static, Shell>, id: &str| {
        menu_by_pointer(h, id);
        goes(h, "New's list", &[(Onto("newInside"), "list newInside"), (Onto("newInside.actor"), "list newInside.actor")]);
    };
    let on_delete = |h: &mut Harness<'static, Shell>, id: &str| {
        menu_by_pointer(h, id);
        goes(h, "a row's menu", &[(Onto("delete"), "row delete")]);
    };
    for (n, open) in [&plus_by_keys as &dyn Fn(&mut Harness<'static, Shell>, &str), &menu_by_keys, &on_delete, &list].into_iter().enumerate() {
        for key in [Key::Enter, Key::ArrowRight] {
            for button in [egui::PointerButton::Primary, egui::PointerButton::Secondary] {
                for key_first in [true, false] {
                    open(&mut h, &made["Services"]);
                    let (typed, press) = (pressed(key, egui::Modifiers::NONE), press(button));
                    let events = if key_first { [typed, press] } else { [press, typed] };
                    in_one_frame(&mut h, [egui::Event::PointerMoved(away)].into_iter().chain(events.into_iter().flatten()));
                    h.run();
                    let stands = (shows(&h), revision(&h), open_name(&h));
                    assert_eq!(stands, ("closed".into(), before, None), "{n}, {key:?}, {button:?}, {key_first}");
                }
            }
        }
    }
}

/// `case:key-held-in-menu`: what a held Enter or Space repeats does nothing while a menu is open, whatever its
/// press did: opened New's list with the pointer resting on New ▸, met a menu without a mark, or came before the
/// menu. A new press counts, once.
#[test]
fn a_key_held_down_in_a_menu_does_one_thing() {
    use Does::{Off, Onto};
    let (mut h, made) = models(ThemeKind::Light);
    let before = revision(&h);
    let name = |h: &Harness<'static, Shell>| open_name(h).map(|open| open.1);
    // Finding of the review: the pointer on New ▸ and Enter held, also with its list not drawn yet.
    for drawn in [true, false] {
        menu_by_pointer(&mut h, &made["Services"]);
        let new = menu_row(&h, "newInside").center();
        if drawn {
            point(&mut h, new);
        } else {
            h.input_mut().events.push(egui::Event::PointerMoved(new));
        }
        hold_down(&mut h, Key::Enter, |h| {
            assert_eq!((shows(h).as_str(), name(h), revision(h)), ("list newInside.package", None, before), "{drawn}");
        });
        let_go(&mut h, Key::Enter);
    }
    hold_down(&mut h, Key::Enter, |h| assert_eq!((name(h).as_deref(), revision(h)), (Some("Package 1"), before + 1), "one package"));
    let_go(&mut h, Key::Enter);
    // The key goes down before anything is marked, and a row is marked while it is held.
    for (open, onto, marks) in
        [(plus_by_pointer as fn(&mut Harness<'static, Shell>, &str), "actor", "add actor"), (menu_by_pointer, "delete", "row delete")]
    {
        for held in [Key::Enter, Key::Space] {
            open(&mut h, &made["Services"]);
            hold(&mut h, None);
            hold_down(&mut h, held, |h| assert!(shows(h).ends_with(" -"), "{held:?}: {}", shows(h)));
            goes(&mut h, "the key down", &[(Onto(onto), marks), (Off, marks)]);
            repeat(&mut h, held, |h| assert_eq!((shows(h).as_str(), revision(h)), (marks, before + 1), "{held:?}"));
            let_go(&mut h, held);
        }
    }
    // And before the menu: with nothing selected Enter does nothing in the tree.
    select(&mut h, &[]);
    tap(&mut h, Key::Escape);
    hold(&mut h, None);
    h.state_mut().explorer.focused = true;
    hold_down(&mut h, Key::Enter, |h| assert_eq!((shows(h).as_str(), name(h)), ("closed", None)));
    let place = rect_of(&h, &row(&made["Services"])).center();
    right_click(&mut h, place);
    goes(&mut h, "the key down", &[(Onto("rename"), "row rename")]);
    repeat(&mut h, Key::Enter, |h| assert_eq!((shows(h).as_str(), name(h)), ("row rename", None)));
    let_go(&mut h, Key::Enter);
    tap(&mut h, Key::Enter);
    assert_eq!((shows(&h).as_str(), name(&h).as_deref()), ("closed", Some("Services")), "pressed anew");
}

/// A menu left open takes no key of a text field that has the keyboard: Space held down there types one space
/// for each repeat, in the filter that Tab goes on to and in the search, over either menu.
#[test]
fn a_text_field_beside_an_open_menu_takes_what_a_held_space_repeats() {
    let (mut h, made) = models(ThemeKind::Light);
    let before = revision(&h);
    for (open, stands) in [(plus_by_keys as fn(&mut Harness<'static, Shell>, &str), "add -"), (menu_by_keys, "row newInside")] {
        open(&mut h, &made["Services"]);
        hold(&mut h, Some("workspace.explorer.filter"));
        hold_down(&mut h, Key::Space, |h| assert_eq!(shows(h), stands));
        let_go(&mut h, Key::Space);
        assert_eq!(h.state().explorer.filter, " ".repeat(6), "{stands}: the filter");
        key(&mut h, Key::A, egui::Modifiers::COMMAND);
        tap(&mut h, Key::Backspace);
        open(&mut h, &made["Services"]);
        key(&mut h, Key::K, egui::Modifiers::COMMAND);
        hold_down(&mut h, Key::Space, |h| assert_eq!(shows(h), stands));
        let_go(&mut h, Key::Space);
        assert_eq!(h.state().home_search.query, " ".repeat(6), "{stands}: the search");
        tap(&mut h, Key::Escape);
    }
    assert_eq!((revision(&h), open_name(&h)), (before, None));
}

/// The search opened over a row's own menu goes to its result and nothing else: Enter held down on that leaves
/// the row marked in the menu alone, Delete from model here, and the menu closes.
#[test]
fn enter_held_down_on_a_result_picks_nothing_in_a_menu_left_open() {
    use Does::Key as Press;
    let (mut h, made) = models(ThemeKind::Light);
    let member = added(&mut h, &made["Services"], "Member");
    menu_by_keys(&mut h, &member);
    goes(&mut h, "an actor's menu", &[(Press(Key::ArrowDown), "row delete")]);
    let before = revision(&h);
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "catalogue");
    h.run();
    hold_down(&mut h, Key::Enter, |h| {
        assert_eq!((selection(h), revision(h)), (vec![at(doc(h), &made["Catalogue"])], before));
        assert!(ids(h).contains(&row(&member)), "the actor stays");
    });
    let_go(&mut h, Key::Enter);
    assert_eq!((shows(&h).as_str(), open_name(&h)), ("closed", None));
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

/// The window the app opens with. The tests here use a larger one otherwise.
const OPENS: egui::Vec2 = egui::vec2(1280.0, 800.0);

/// Two actors of one name each show their whole path in the search (`case:actor-same-name-in-another-package`),
/// however long the names on it are and wherever they differ: the list is as wide as its longest path needs.
#[test]
fn the_search_shows_the_whole_paths_of_actors_of_one_name() {
    let customer = ["Customer relationship North", "Customer relationship South"];
    let last = ["North", "South"].map(|end| format!("{}{end}", &"Customer relationship management of the whole region and ".repeat(3)[..123]));
    let work = ["1.1", "1.1.1"].map(|number| format!("Work package {number} Customer service and collections for Europe"));
    let floors = ["Ground floor", "Children's corner", "Reading room for the youngest", "Counter"];
    let deep = ["East branch", "West branch"].map(|branch| [&[branch][..], &floors].concat());
    let parts = ["North", "South", "East", "West", "Centre", "Harbour", "Airport", "Old town", "New town", "Campus"];
    let ten = parts.map(|part| format!("Customer relationship {part}"));
    let coordinator = "Interlibrary loan coordinator";
    let longest = "Coordinator of the interlibrary loans of a whole region";
    let cases: Vec<(&str, Vec<Vec<&str>>)> = vec![
        (coordinator, customer.map(|name| vec![name]).into()),
        (coordinator, customer.map(|name| vec![name, "Counter"]).into()),
        (longest, customer.map(|name| vec![name]).into()),
        (coordinator, ten.each_ref().map(|name| vec![name.as_str()]).into()),
        ("Member", ["Eastern", "Western"].map(|start| vec![start, "customer relationship"]).into()),
        ("Member", vec![vec!["Eastern customer relationship management"], vec!["Western customer relationship management"]]),
        ("Member", vec![vec!["Regional centre North for service in Hamburg"], vec!["Regional centre South for service in Hamburg"]]),
        ("Member", last.each_ref().map(|name| vec![name.as_str()]).into()),
        ("Branch manager", work.each_ref().map(|name| vec![name.as_str(), "Counter"]).into()),
        ("Branch manager", vec![vec!["Loans", "Europe", "Orders", "Closing"], vec!["Loans", "Orders", "Europe", "Closing"]]),
        ("Clerk", deep.into()),
    ];
    in_both_appearances(|theme| {
        let (mut h, mut made) = models(theme);
        h.set_size(OPENS);
        h.run();
        for (who, ways) in &cases {
            let mut there = Vec::new();
            for way in ways {
                let package = package_at(&mut h, &mut made, way);
                there.push(added(&mut h, &package, who));
            }
            let said = found(&mut h, who);
            let drawn = drawn_details(&h);
            let mut whole: Vec<String> = ways.iter().map(|way| format!("Actor · Commerce platform › Services › {}", way.join(" › "))).collect();
            assert!(said.iter().zip(&drawn).all(|(said, drawn)| said.ends_with(drawn.as_str())), "{theme:?} {who}: {said:?}");
            let mut shown = drawn.clone();
            shown.sort();
            whole.sort();
            assert_eq!(shown, whole, "{theme:?} {who}");
            search_list(&h);
            let times = |texts: Vec<String>| texts.iter().filter(|text| **text == drawn[0]).count();
            assert_eq!(times(resting(&mut h, 0)), 1, "{theme:?} {who}: read whole, so no tooltip says it again");
            tap(&mut h, Key::Escape);
            run(&mut h, "element.remove", json!({ "ids": there }));
        }
    });
}

/// A path that the window has no room for, also one that gets narrower while the list is open, is cut at its
/// front, so the package nearest the actor stays; a nested class's owners are cut the same way, and a name
/// too long alone at its end. Each is whole for a screen reader and where the pointer rests on it, and the
/// list stays in the window.
#[test]
fn the_search_cuts_a_path_that_the_window_has_no_room_for_at_its_front() {
    let (mut h, mut made) = models(ThemeKind::Light);
    let halls = ["Regional customer service centre", "Interlibrary loans and returns", "Reading room for the youngest"];
    let long = format!("{}end", "Customer relationship management of the whole region and ".repeat(3).split_at(125).0);
    for counter in ["Counter North", "Counter South"] {
        let package = package_at(&mut h, &mut made, &[&halls[..], &[counter]].concat());
        added(&mut h, &package, "Clerk");
    }
    let package = package_at(&mut h, &mut made, &[&long]);
    added(&mut h, &package, "Reader");
    let owners = ["Reservation of a meeting room", "Waiting list of all the readers", "Entry of a reader in the list", "Notice by letter or message"];
    let mut owner = run(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": owners[0] }));
    for name in &owners[1..] {
        owner = run(&mut h, "uml.nested.add", json!({ "owner": owner, "kind": "class", "name": name }));
    }
    for name in ["Address", "Envelope"] {
        let owner = run(&mut h, "uml.nested.add", json!({ "owner": owner, "kind": "class", "name": name }));
        run(&mut h, "uml.nested.add", json!({ "owner": owner, "kind": "enumeration", "name": "Size" }));
    }
    let services = "Actor · Commerce platform › Services ›";
    for (query, whole, ends) in [
        (
            "clerk",
            ["North", "South"].map(|end| format!("{services} {} › Counter {end}", halls.join(" › "))).to_vec(),
            ["Counter North", "Counter South"].to_vec(),
        ),
        ("size", ["Address", "Envelope"].map(|end| format!("Enumeration · {}::{end}", owners.join("::"))).to_vec(), ["Address", "Envelope"].to_vec()),
        ("reader", vec![format!("{services} {long}")], vec!["…"]),
    ] {
        h.set_size(OPENS);
        h.run();
        found(&mut h, query);
        let rows = |drawn: Vec<String>| drawn.into_iter().take(whole.len()).collect::<Vec<_>>();
        assert_eq!(rows(drawn_details(&h)), whole);
        let wide = search_list(&h);
        h.set_size(egui::vec2(800.0, 600.0));
        h.run();
        assert!(h.state().home_search.open && search_list(&h).width() < wide.width(), "{query}: narrower with the window");
        let drawn = rows(drawn_details(&h));
        for (n, ((drawn, whole), end)) in drawn.iter().zip(&whole).zip(&ends).enumerate() {
            let (kind, way) = drawn.split_once(" · ").unwrap();
            assert!(whole.starts_with(kind) && way.ends_with(end), "{query}: {drawn}");
            assert!(way.starts_with('…') || (*end == "…" && whole.contains(way.trim_end_matches('…'))), "{query}: {drawn}");
            assert!(listed(&h)[n].ends_with(whole.as_str()), "{query}: {:?}", listed(&h));
            assert!(resting(&mut h, n).contains(whole), "{query}: the tooltip of {drawn}");
        }
        tap(&mut h, Key::Escape);
    }
}

/// The list is as wide as ever while the paths in it are short, and wider only as long as a longer one is
/// listed, its right edge and its rows' height staying where they are. All of it is the list: a row is picked
/// by a click in the part it grew by too, and by the keys, and a press beside a row there leaves it open.
#[test]
fn the_search_list_is_as_wide_as_its_longest_path_and_picked_from_in_all_of_it() {
    let (mut h, mut made) = models(ThemeKind::Light);
    h.set_size(OPENS);
    h.run();
    let mut both = Vec::new();
    for end in ["North", "South"] {
        let package = package_at(&mut h, &mut made, &["Regional customer service centre for Hamburg and Bremen", end]);
        both.push(added(&mut h, &package, "Member"));
    }
    added(&mut h, &made["Services"], "Memo");
    let least = rect_of(&h, "workspace.header.search").width().max(420.0);
    // The pointer rests where the list will grow to, and picks nothing there until it moves.
    let rest = rect_of(&h, "workspace.header.search").left_bottom() + egui::vec2(-330.0, 95.0);
    h.event(egui::Event::PointerMoved(rest));
    h.run();
    key(&mut h, Key::K, egui::Modifiers::COMMAND);
    typed(&mut h, "mem");
    assert!(rect_of(&h, "workspace.header.search.result.1").contains(rest), "{rest:?}");
    assert_eq!(h.state().home_search.highlight, 0, "the first row, as typed");
    [Key::ArrowDown, Key::ArrowDown].into_iter().for_each(|down| tap(&mut h, down));
    assert_eq!(h.state().home_search.highlight, 2, "the keys go on from there");
    h.event(egui::Event::PointerMoved(rest + egui::vec2(2.0, 0.0)));
    h.run();
    assert_eq!(h.state().home_search.highlight, 1, "the row the pointer moved on");
    let (wide, first) = (search_list(&h), rect_of(&h, "workspace.header.search.result.0"));
    assert!(wide.width() > least + 40.0, "{wide:?}");
    typed(&mut h, "o");
    let (short, now) = (search_list(&h), rect_of(&h, "workspace.header.search.result.0"));
    assert_eq!((short.width(), short.right(), now.top()), (least, wide.right(), first.top()), "short rows alone");
    tap(&mut h, Key::Backspace);
    assert_eq!(search_list(&h), wide, "the long ones again");
    tap(&mut h, Key::Escape);
    let clicked = |h: &mut Harness<'static, Shell>, at: egui::Pos2| {
        h.event(egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.run();
    };
    select(&mut h, &[]);
    found(&mut h, "member");
    let (list, second) = (search_list(&h), rect_of(&h, "workspace.header.search.result.1"));
    let x = list.left() + 8.0;
    assert!(x < list.right() - least, "in the part it grew by");
    clicked(&mut h, egui::pos2(x, list.top() - 14.0));
    assert!(h.state().home_search.open && selection(&h).is_empty(), "its heading's line");
    clicked(&mut h, egui::pos2(x, second.center().y));
    assert_eq!(selection(&h), [at(doc(&h), &both[1])]);
    assert!(!h.state().home_search.open);
    for (downs, id) in both.iter().enumerate() {
        found(&mut h, "member");
        (0..downs).for_each(|_| tap(&mut h, Key::ArrowDown));
        tap(&mut h, Key::Enter);
        assert_eq!(selection(&h), [at(doc(&h), id)], "{downs} down");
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

/// Models stays as the person left it for what a diagram draws, which the search shows there: the filter stays,
/// though it hides the row, and so do the packages opened. Its row comes into sight where the filter lists it,
/// also for one selected already, its package folded or the tree scrolled away since. What no diagram draws
/// shows in Models alone, so just there a filter that hides it goes.
#[test]
fn the_search_keeps_the_filter_of_models_for_what_a_diagram_draws() {
    use archforge_shell_api::state::Explorer::{Diagrams, Models};
    let uuid = |id: &str| archforge_mof::Uuid::parse(id).unwrap();
    let (mut h, made) = models(ThemeKind::Light);
    let member = added(&mut h, &made["Rooms"], "Member");
    for n in 0..60 {
        agent(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": format!("Filler {n}") }));
    }
    let last = run(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": "Zone" }));
    let d = run(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": made["Services"], "name": "Desks" }));
    for (n, id) in [&made["Loan"], &last].into_iter().enumerate() {
        run(&mut h, "diagram.place", json!({ "diagram": d, "element": id, "x": 80, "y": 80 + 200 * n }));
    }
    let choose = |h: &mut Harness<'static, Shell>, query: &str, id: &str| {
        archforge_ui_egui::testing::open_home_search(h.state_mut(), query);
        h.run();
        tap(h, Key::Enter);
        assert_eq!(selection(h), [at(doc(h), id)], "{query}");
    };
    for (shown, folded) in [(Models, false), (Diagrams, false), (Models, true)] {
        let cases = [("loan", &made["Loan"], "desk", "desk"), ("loan", &made["Loan"], "loan", "loan"), ("loan", &made["Loan"], "", "")];
        for (query, id, filter, left) in cases.into_iter().chain([("member", &member, "desk", ""), ("member", &member, "memb", "memb")]) {
            select(&mut h, &[]);
            h.state_mut().explorer.filter = filter.into();
            h.state_mut().explorer.expanded = [uuid(&made["Shop"])].into();
            h.state_mut().state.show_explorer(shown);
            h.state_mut().state.explorer_collapsed = folded;
            h.run();
            choose(&mut h, query, id);
            let what = format!("{query}, {shown:?}, folded {folded}, filter {filter:?}");
            assert_eq!(h.state().explorer.filter, left, "{what}");
            assert!(h.state().explorer.expanded.contains(&uuid(&made["Shop"])), "{what}: what was open stays open");
            h.state_mut().state.show_explorer(Models);
            h.run();
            assert_eq!(ids(&h).contains(&row(id)), left != "desk", "{what}: its row");
        }
    }
    h.state_mut().explorer.filter.clear();
    choose(&mut h, "zone", &last);
    assert!(ids(&h).contains(&row(&last)), "selected");
    h.state_mut().explorer.expanded.clear();
    h.run();
    assert!(!ids(&h).contains(&row(&last)), "its package folded");
    choose(&mut h, "zone", &last);
    assert!(ids(&h).contains(&row(&last)), "chosen again");
    h.state_mut().explorer.scroll.offset = 0.0;
    h.run();
    assert!(!ids(&h).contains(&row(&last)), "scrolled away");
    choose(&mut h, "zone", &last);
    assert!(ids(&h).contains(&row(&last)), "chosen once more");
}

/// Properties has a Description field for just the elements that take one, whatever UML has in the model:
/// typed on another, a text would be refused for good and keep the project from being saved.
#[test]
fn properties_asks_for_a_description_just_where_one_is_taken() {
    let (mut h, made) = models(ThemeKind::Light);
    let services = made["Services"].clone();
    added(&mut h, &services, "Member");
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
    for kind in ["Package", "Class", "Actor", "Association", "Dependency", "Enumeration", "EnumerationLiteral", "Operation", "GeneralizationSet"] {
        assert!(with.contains(kind), "{kind}: {with:?}");
    }
    for kind in ["InstanceSpecification", "Slot", "Constraint", "Profile"] {
        assert!(without.contains(kind), "{kind}: {without:?}");
    }
    // Its section follows the heading at once, where the field would be.
    let head = |h: &mut Harness<'static, Shell>, id: &str| {
        select(h, &[id]);
        h.state().panels.body.unwrap().top()
    };
    assert!(head(&mut h, &ada) < head(&mut h, &made["Desk"]));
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

/// The panel of an actor selected names it, says it is one and where it lives, and asks for no stereotype.
#[test]
fn an_actor_selected_is_titled_an_actor() {
    in_both_appearances(|theme| {
        let (mut h, made) = models(theme);
        let member = added(&mut h, &made["Services"], "Member");
        select(&mut h, &[&member]);
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "Actor · Commerce platform › Services"), "{theme:?}: {shown:?}");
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
