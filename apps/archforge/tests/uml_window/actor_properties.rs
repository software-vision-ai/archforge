//! An actor in Properties and moved in Models (AR-1072): what its panel shows, its name, its description
//! and its Owner changed there, by the pointer and the keyboard, each one step; what is refused, and why;
//! the Owner's list told apart by whole paths in a small window, and used while an agent changes the
//! packages, moves the actor or removes it; its row dragged onto a package, a class and what takes none, and
//! onto a diagram; and all of it only read in an older version. Each test names the cases it covers,
//! `case:…`.

use super::actors::{added, agent, row};
use super::effective::cut_short;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, library, name, reopened, run, select, tap, to_details, typed, undo};
use super::*;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::i18n::{fmt, tr, tr_ctx};
use archforge_ui_egui::testing::{description_now, said, unnamed};
use egui::{Key, Modifiers};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

const NAME: &str = "workspace.properties.name";
const DESCRIPTION: &str = "workspace.properties.description";
const OWNER: &str = "workspace.properties.actor.owner";
const NOTICE: &str = "workspace.properties.notice";
/// The smallest window in which the design is drawn.
const SMALL: egui::Vec2 = egui::vec2(1280.0, 800.0);

type Made = BTreeMap<&'static str, String>;

/// [`library`] with Member in Services selected, Models beside Properties and every package open.
fn member_in(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, Made, String) {
    let (mut h, made) = library(theme, size);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    for package in ["Services", "Shop", "Rooms"] {
        h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&made[package]).unwrap());
    }
    let member = added(&mut h, &made["Services"], "Member");
    select(&mut h, &[&member]);
    (h, made, member)
}

fn member(theme: ThemeKind) -> (Harness<'static, Shell>, Made, String) {
    member_in(theme, SIZE)
}

/// What an agent reads of the actor `id`: the path of its package, its name and its description.
fn read(h: &mut Harness<'static, Shell>, id: &str) -> [String; 3] {
    let all = agent(h, "uml.actor.list", json!({}));
    let found: Vec<&Json> = all["actors"].as_array().unwrap().iter().filter(|a| a["id"] == json!(id)).collect();
    let [one] = found[..] else { panic!("{id} is listed once: {all}") };
    let path = one["path"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join(" › ");
    [path, one["name"].as_str().unwrap().into(), one["description"].as_str().unwrap().into()]
}

/// The path of the package that holds the actor `id`, as an agent reads it.
fn home(h: &mut Harness<'static, Shell>, id: &str) -> String {
    let [path, ..] = read(h, id);
    path
}

/// What a screen reader says the control `id` is called.
fn called(h: &Harness<'static, Shell>, id: &str) -> String {
    said(h, id).unwrap_or_else(|| panic!("no {id}")).0
}

/// The rows of the open Owner's list, each by its id and as a screen reader says it: a row is known to the
/// toolkit by what it says, so it is found where it stands.
fn owners(h: &Harness<'static, Shell>) -> Vec<(String, String)> {
    use egui_kittest::kittest::NodeT as _;
    let items = |n: &egui_kittest::Node| n.accesskit_node().role() == egui::accesskit::Role::MenuItem;
    let said: Vec<(egui::Rect, String)> =
        h.root().children_recursive().filter(items).map(|n| (n.rect(), n.accesskit_node().label().unwrap_or_default())).collect();
    let rows = ids(h).into_iter().filter(|id| id.starts_with(&format!("{OWNER}.")));
    let at = |id: &str| said.iter().find(|(place, _)| place.contains(rect_of(h, id).center())).map(|(_, said)| said.clone());
    rows.map(|id| (id.clone(), at(&id).unwrap_or_else(|| panic!("{id} says nothing")))).collect()
}

/// The row of the open Owner's list that says `path`.
fn owner_row(h: &Harness<'static, Shell>, path: &str) -> String {
    let rows = owners(h);
    rows.iter().find(|(_, said)| said == path).unwrap_or_else(|| panic!("no {path}: {rows:?}")).0.clone()
}

/// Picks the package at `path` under Owner with the pointer.
fn pick(h: &mut Harness<'static, Shell>, path: &str) {
    press(h, OWNER);
    let id = owner_row(h, path);
    press(h, &id);
}

/// The row of the open Owner's list that the arrows reached, as a screen reader says it.
fn reached(h: &Harness<'static, Shell>) -> Option<String> {
    let at = h.state().panels.menu_reached.as_ref().filter(|(menu, _)| menu == OWNER)?.1;
    owners(h).into_iter().find(|(id, _)| *id == format!("{OWNER}.{at}")).map(|(_, said)| said)
}

/// Gives the control `id` the keyboard, as Tab does.
pub(super) fn focus(h: &mut Harness<'static, Shell>, id: &str) {
    h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(id)));
    h.run();
}

fn has_keyboard(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(id)))
}

/// Draws a class diagram of `package` and opens it.
fn diagram_of(h: &mut Harness<'static, Shell>, package: &str) {
    let d = run(h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Drawn" }));
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&d).unwrap());
    h.run();
}

/// Whether the control `id` is drawn with an outline round it in the colour of what has the keyboard.
pub(super) fn outlined(h: &Harness<'static, Shell>, id: &str) -> bool {
    let at = rect_of(h, id);
    let focus = egui::Color32::from(archforge_ui_egui::ux::palette(h.state().state.theme.is_dark()).focus);
    let round = |r: egui::Rect| r.min.distance(at.min) < 2.0 && r.max.distance(at.max) < 2.0;
    h.output().shapes.iter().any(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.stroke.color == focus && r.stroke.width > 0.0 && round(r.rect)))
}

/// Makes the text of the field `id` `text`, typed over all of it, and presses Enter.
fn write(h: &mut Harness<'static, Shell>, id: &str, text: &str) {
    press(h, id);
    key(h, Key::A, Modifiers::COMMAND);
    tap(h, Key::Backspace);
    typed(h, text);
    tap(h, Key::Enter);
}

fn undo_label(h: &Harness<'static, Shell>) -> Option<String> {
    h.state().session.as_ref().unwrap().undo_label().map(str::to_string)
}

fn notice(h: &Harness<'static, Shell>) -> Option<String> {
    h.state().panels.notice.clone()
}

fn taken(name: &str) -> String {
    fmt(&tr("There is {what} named {name} already."), &[("what", &tr_ctx("refusal", "an actor")), ("name", name)])
}

/// Selecting an actor in Models shows its name, what it is with its package's path, and its three fields; an
/// agent that renames, moves and describes it is followed at once, with nothing touched. Reached with Tab
/// alone, each says its name to a screen reader, in both themes.
#[test]
fn an_actor_selected_shows_its_name_its_owner_and_its_description() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        select(&mut h, &[]);
        press(&mut h, &row(&member));
        let shown = painted(&h);
        for text in ["Member", "Actor · Commerce platform › Services", "Name", "Owner", "Description", "Commerce platform › Services"] {
            assert!(shown.iter().any(|t| t == text), "{theme:?}: {text} in {shown:?}");
        }
        assert_eq!((called(&h, OWNER).as_str(), unnamed(&h)), ("Owner: Commerce platform › Services", vec![]), "{theme:?}");
        // Name and Owner have the panel's width, as in the design.
        let [name, owner, description] = [NAME, OWNER, DESCRIPTION].map(|id| rect_of(&h, id));
        assert_eq!((name.x_range(), owner.x_range()), (description.x_range(), description.x_range()), "{theme:?}");
        assert!(name.bottom() < owner.top(), "{theme:?}");
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": "Reader" }));
        agent(&mut h, "uml.actor.move", json!({ "actor": member, "package": made["Rooms"] }));
        agent(&mut h, "element.describe", json!({ "element": member, "text": "Reads books." }));
        let shown = painted(&h);
        for text in ["Reader", "Actor · Commerce platform › Services › Rooms", "Reads books."] {
            assert!(shown.iter().any(|t| t == text), "{theme:?}: {text} in {shown:?}");
        }
        assert_eq!(called(&h, OWNER), "Owner: Commerce platform › Services › Rooms", "{theme:?}");
        // Tab goes from field to field.
        focus(&mut h, DESCRIPTION);
        for id in [NAME, OWNER] {
            tap(&mut h, Key::Tab);
            assert!(has_keyboard(&h, id), "{theme:?}: {id}");
        }
    });
}

/// `case:properties-name-blank`, `case:properties-name-taken`: a name typed in Properties renames the actor in
/// one step; blank, or one that another actor of the package has by now, whatever its case, it is refused at the
/// foot of the panel in the words Models uses, and the actor keeps its name. The names of a class there and of
/// an actor elsewhere are free.
#[test]
fn a_name_typed_in_properties_renames_the_actor_or_says_why_not() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        added(&mut h, &made["Shop"], "Courier");
        select(&mut h, &[&member]);
        for name in ["", "   "] {
            write(&mut h, NAME, name);
            assert_eq!(read(&mut h, &member)[1], "Member", "{theme:?}: {name:?}");
            read_out(&h, &tr("A name can't be empty."), NOTICE);
        }
        // An agent takes the name while it is being typed.
        press(&mut h, NAME);
        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, "clerk");
        agent(&mut h, "uml.actor.add", json!({ "package": made["Services"], "name": "Clerk" }));
        select(&mut h, &[&member]);
        write(&mut h, NAME, "clerk");
        assert_eq!((read(&mut h, &member)[1].as_str(), notice(&h)), ("Member", Some(taken("Clerk"))), "{theme:?}");
        read_out(&h, &taken("Clerk"), NOTICE);
        for name in ["Desk", "Courier", "COURIER"] {
            let before = revision(&h);
            write(&mut h, NAME, name);
            assert_eq!((read(&mut h, &member)[1].as_str(), revision(&h), notice(&h)), (name, before + 1, None), "{theme:?}");
            assert_eq!(undo_label(&h).as_deref(), Some("Rename actor"));
        }
        undo(&mut h);
        assert_eq!(read(&mut h, &member)[1], "Courier", "{theme:?}");
    });
}

/// `case:actor-description`: a description typed in Properties is what an agent reads, and one an agent sets,
/// of several lines, shows there; emptied it is gone. Each is one step, and all of it is there when the project
/// is opened again. One being typed when the actor is no longer selected goes to the actor.
#[test]
fn a_description_is_the_same_in_properties_and_for_an_agent() {
    let (mut h, made, member) = member(ThemeKind::Light);
    let before = revision(&h);
    write(&mut h, DESCRIPTION, "A reader with a library account.");
    assert_eq!((read(&mut h, &member)[2].as_str(), revision(&h)), ("A reader with a library account.", before + 1));
    let lines = "A reader with a library account.\n\nBorrows books.";
    agent(&mut h, "element.describe", json!({ "element": member, "text": lines }));
    let shows = |h: &Harness<'static, Shell>| description_now(h.state(), at(doc(h), &member));
    assert_eq!(shows(&h), lines);
    // Looked at and left, the lines stay as they are.
    press(&mut h, DESCRIPTION);
    let before = revision(&h);
    tap(&mut h, Key::Enter);
    assert_eq!((shows(&h).as_str(), revision(&h)), (lines, before));
    let mut again = reopened(&h);
    assert_eq!(read(&mut again, &member), ["Commerce platform › Services", "Member", lines]);
    write(&mut h, DESCRIPTION, "");
    assert_eq!(read(&mut h, &member)[2], "");
    undo(&mut h);
    assert_eq!(read(&mut h, &member)[2], lines);
    // Typed and not entered as another row is pressed.
    write(&mut h, DESCRIPTION, "");
    press(&mut h, DESCRIPTION);
    typed(&mut h, "Left in the middle");
    press(&mut h, &row(&made["Desk"]));
    assert_eq!(read(&mut h, &member)[2], "Left in the middle");
    assert_eq!(read(&mut reopened(&h), &member)[2], "Left in the middle");
}

/// `case:owner-changed`: another package picked under Owner moves the actor there in one step, with its id, its
/// name and its description, and Models shows it only there, a folded package staying folded as for a class.
/// It stays selected and the panel says its new path. Its own package picked again changes nothing. Undone it is
/// back; opened again it is where it was put.
#[test]
fn an_owner_picked_moves_the_actor() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        agent(&mut h, "element.describe", json!({ "element": member, "text": "Reads books." }));
        let shop = archforge_mof::Uuid::parse(&made["Shop"]).unwrap();
        h.state_mut().explorer.expanded.remove(&shop);
        h.run();
        let before = revision(&h);
        pick(&mut h, "Commerce platform › Services");
        assert_eq!((revision(&h), h.state().panels.menu), (before, None), "{theme:?}: it is there already");
        pick(&mut h, "Commerce platform › Shop");
        assert_eq!(read(&mut h, &member), ["Commerce platform › Shop", "Member", "Reads books."], "{theme:?}");
        assert_eq!((revision(&h), undo_label(&h).as_deref(), notice(&h)), (before + 1, Some("Move actor"), None), "{theme:?}");
        assert_eq!(selection(&h), [at(doc(&h), &member)], "{theme:?}");
        assert_eq!(called(&h, OWNER), "Owner: Commerce platform › Shop", "{theme:?}");
        let rows = |h: &Harness<'static, Shell>| ids(h).into_iter().filter(|id| *id == row(&member)).count();
        assert_eq!(rows(&h), 0, "{theme:?}: gone from Services");
        h.state_mut().explorer.expanded.insert(shop);
        h.run();
        assert_eq!(rows(&h), 1, "{theme:?}");
        assert!(rect_of(&h, &row(&member)).top() > rect_of(&h, &row(&made["Shop"])).top(), "{theme:?}");
        assert_eq!(home(&mut reopened(&h), &member), "Commerce platform › Shop", "{theme:?}");
        undo(&mut h);
        assert_eq!(home(&mut h, &member), "Commerce platform › Services", "{theme:?}");
        assert_eq!(called(&h, OWNER), "Owner: Commerce platform › Services", "{theme:?}");
    });
}

/// `case:owner-has-the-name`, under Owner: a package that has an actor of the name, whatever its case, takes
/// none; the panel says why, for a screen reader too, and the actor stays. Another package picked after it
/// moves the actor and takes the words away.
#[test]
fn an_owner_that_has_the_name_is_refused_with_the_reason() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        added(&mut h, &made["Shop"], "MEMBER");
        select(&mut h, &[&member]);
        let before = revision(&h);
        pick(&mut h, "Commerce platform › Shop");
        assert_eq!((home(&mut h, &member).as_str(), revision(&h)), ("Commerce platform › Services", before), "{theme:?}");
        read_out(&h, &taken("MEMBER"), NOTICE);
        assert_eq!(called(&h, OWNER), "Owner: Commerce platform › Services", "{theme:?}");
        pick(&mut h, "Commerce platform › Services › Rooms");
        assert_eq!((home(&mut h, &member).as_str(), notice(&h)), ("Commerce platform › Services › Rooms", None), "{theme:?}");
    });
}

/// `case:owner-list-same-package-names`: two packages Counter, their paths alike to the last names and far
/// longer than the panel, each have a whole row in a window of 1280 by 800, and the one picked, by the pointer
/// or the keyboard, is the one the actor moves to. Closed, the field cuts the path at its front and says it whole
/// to a screen reader and under the pointer, and so does the line under the actor's name.
#[test]
fn the_owners_list_tells_packages_of_one_name_apart_in_a_small_window() {
    in_both_appearances(|theme| {
        let (mut h, _, member) = member_in(theme, SMALL);
        let mut path = |number: &str| {
            let area = format!("Work package {number} Customer service and collections for Europe");
            let package = run(&mut h, "uml.package.add", json!({ "name": area }));
            run(&mut h, "uml.package.add", json!({ "name": "Counter", "parent": package }));
            format!("Commerce platform › {area} › Counter")
        };
        let [first, second] = ["1.1", "1.1.1"].map(&mut path);
        select(&mut h, &[&member]);
        press(&mut h, OWNER);
        let (window, shown) = (h.ctx.content_rect(), painted(&h));
        for path in [&first, &second] {
            let place = rect_of(&h, &owner_row(&h, path));
            assert!(shown.contains(path) && !cut_short(&h).contains(path), "{theme:?}: {path} is whole: {shown:?}");
            assert!(window.contains_rect(place), "{theme:?}: {place:?} in {window:?}");
        }
        tap(&mut h, Key::Escape);
        pick(&mut h, &second);
        assert_eq!(home(&mut h, &member), second, "{theme:?}");
        assert_eq!(called(&h, OWNER), format!("Owner: {second}"), "{theme:?}");
        let shown = painted(&h);
        assert!(shown.iter().any(|t| t == "… › Counter") && shown.iter().any(|t| t == "Actor · … › Counter"), "{theme:?}: {shown:?}");
        let title = text_boxes(&h).into_iter().find(|(text, _)| text == "Actor · … › Counter").unwrap().1;
        for (place, whole) in [(rect_of(&h, OWNER), second.clone()), (title, format!("Actor · {second}"))] {
            h.event(egui::Event::PointerMoved(place.center()));
            h.run_steps(60);
            assert!(painted(&h).concat().contains(&whole), "{theme:?}: {whole} under the pointer: {:?}", painted(&h));
        }
        // By the keyboard: down to the first Counter's row and no further.
        focus(&mut h, OWNER);
        tap(&mut h, Key::Enter);
        for _ in 0..12 {
            if reached(&h).as_ref() == Some(&first) {
                break;
            }
            tap(&mut h, Key::ArrowDown);
        }
        tap(&mut h, Key::Enter);
        assert_eq!(home(&mut h, &member), first, "{theme:?}");
        assert!(has_keyboard(&h, OWNER), "{theme:?}: the keyboard stays on Owner");
    });
}

/// `case:owner-removed`: while the list is open an agent adds, renames and removes packages. The row the arrows
/// reached stays on its package wherever that moves to, and goes with it, so Enter moves the actor there or
/// nowhere; a press held on the row of a package that goes moves it nowhere either.
#[test]
fn the_owners_list_stays_with_its_packages_while_an_agent_changes_them() {
    let (mut h, made, member) = member(ThemeKind::Light);
    let stays = "Commerce platform › Services";
    let to_shop = |h: &mut Harness<'static, Shell>| {
        focus(h, OWNER);
        tap(h, Key::Enter);
        for _ in 0..12 {
            if reached(h).as_deref() == Some("Commerce platform › Shop") {
                return;
            }
            tap(h, Key::ArrowDown);
        }
        panic!("the arrows never reach Shop: {:?}", owners(h));
    };
    // A package comes before the one reached.
    to_shop(&mut h);
    agent(&mut h, "uml.package.add", json!({ "name": "Archive", "parent": made["Services"] }));
    select(&mut h, &[&member]);
    // Selecting ends the list of whatever was selected before.
    assert_eq!((h.state().panels.menu, home(&mut h, &member).as_str()), (None, stays));
    to_shop(&mut h);
    agent(&mut h, "element.remove", json!({ "ids": [made["Rooms"]] }));
    assert_eq!(reached(&h).as_deref(), Some("Commerce platform › Shop"), "still on its package, a row higher");
    tap(&mut h, Key::Enter);
    assert_eq!(home(&mut h, &member), "Commerce platform › Shop");
    undo(&mut h);
    // The one reached is called something else: it is the same package still.
    select(&mut h, &[&member]);
    to_shop(&mut h);
    agent(&mut h, "uml.package.rename", json!({ "package": made["Shop"], "name": "Store" }));
    assert_eq!(reached(&h).as_deref(), Some("Commerce platform › Store"));
    tap(&mut h, Key::Enter);
    assert_eq!(home(&mut h, &member), "Commerce platform › Store");
    undo(&mut h);
    undo(&mut h);
    // The one reached goes, and in the second round its own nested Shop moves up to the very same path.
    for nested in [false, true] {
        if nested {
            run(&mut h, "uml.package.add", json!({ "name": "Shop", "parent": made["Shop"] }));
        }
        select(&mut h, &[&member]);
        to_shop(&mut h);
        agent(&mut h, "element.remove", json!({ "ids": [made["Shop"]] }));
        let before = revision(&h);
        assert_eq!(owners(&h).iter().any(|(_, path)| path == "Commerce platform › Shop"), nested, "another Shop is there");
        assert_eq!(reached(&h), None, "nested {nested}");
        tap(&mut h, Key::Enter);
        assert_eq!((home(&mut h, &member).as_str(), revision(&h)), (stays, before), "nested {nested}");
        undo(&mut h);
    }
    // Pressed on the row, and the package gone before the button is up.
    select(&mut h, &[&member]);
    h.state_mut().panels.menu = None;
    press(&mut h, OWNER);
    let place = rect_of(&h, &owner_row(&h, "Commerce platform › Shop")).center();
    let button = |pressed| egui::Event::PointerButton { pos: place, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    h.event(egui::Event::PointerMoved(place));
    h.event(button(true));
    h.run();
    agent(&mut h, "element.remove", json!({ "ids": [made["Shop"]] }));
    let before = revision(&h);
    h.event(button(false));
    h.run();
    assert_eq!((home(&mut h, &member).as_str(), revision(&h)), (stays, before));
}

/// `case:owner-list-open-and-actor-removed`: an actor that an agent removes, or whose place in the panel another
/// takes, closes its open list, and Enter on the row reached moves nothing, least of all the actor that shows
/// then. The same goes for the lists that give an object, a class and a package another owner.
#[test]
fn an_owners_list_goes_with_the_element_it_was_opened_on() {
    let (mut h, made, member) = member(ThemeKind::Light);
    let services = made["Services"].clone();
    let clerk = added(&mut h, &services, "Clerk");
    let [ada, bo] = ["ada", "bo"].map(|name| run(&mut h, "uml.object.add", json!({ "package": services, "name": name })));
    let kinds = [
        (OWNER, &member, &clerk),
        ("workspace.properties.object.package", &ada, &bo),
        ("workspace.properties.class.owner", &made["Desk"], &made["Loan"]),
        ("workspace.properties.package.parent", &made["Rooms"], &made["Shop"]),
    ];
    for (list, one, other) in kinds {
        for removed in [false, true] {
            select(&mut h, &[one]);
            focus(&mut h, list);
            tap(&mut h, Key::Enter);
            tap(&mut h, Key::ArrowDown);
            assert!(h.state().panels.menu.is_some() && ids(&h).contains(&format!("{list}.0")), "{list}: open");
            if removed {
                agent(&mut h, "element.remove", json!({ "ids": [one] }));
            }
            agent(&mut h, "view.select", json!({ "ids": [other] }));
            assert!(h.state().panels.menu.is_none() && !ids(&h).contains(&format!("{list}.0")), "{list}: closed, removed: {removed}");
            let before = revision(&h);
            tap(&mut h, Key::Enter);
            assert_eq!(revision(&h), before, "{list}: nothing moved, removed: {removed}");
            h.state_mut().panels.menu = None;
        }
    }
    // Removed with nothing selected after it, the panel is the project's and the list gone.
    select(&mut h, &[&clerk]);
    press(&mut h, OWNER);
    agent(&mut h, "element.remove", json!({ "ids": [clerk] }));
    assert!(h.state().panels.menu.is_none() && !ids(&h).iter().any(|id| id.starts_with(OWNER)));
}

/// `case:actor-dragged-to-package`, `case:actor-dragged-onto-class`: its row dropped on a package moves the
/// actor there, and on a class, one nested in another among them, into that class's package, each one step.
/// Dropped on its own package or a class of it, on another actor, on a profile, on itself or beside the rows it
/// stays, with no step and no words.
#[test]
fn an_actor_dragged_in_models_moves_to_the_package_it_is_dropped_on() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        let clerk = added(&mut h, &made["Shop"], "Clerk");
        let access = run(&mut h, "uml.profile.add", json!({ "name": "Access", "package": made["Shop"] }));
        h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&made["Desk"]).unwrap());
        select(&mut h, &[]);
        let place = |h: &Harness<'static, Shell>, id: &str| rect_of(h, &row(id)).center();
        let mut dropped = |on: &str| {
            let before = revision(&h);
            let (from, to) = (place(&h, &member), place(&h, on));
            drag(&mut h, from, to);
            assert_eq!(h.state().explorer.notice, None, "{theme:?}");
            (home(&mut h, &member), revision(&h) - before)
        };
        let [services, rooms, shop] = ["Services", "Services › Rooms", "Shop"].map(|below| format!("Commerce platform › {below}"));
        for on in [&made["Services"], &made["Desk"], &made["Drawer"], &clerk, &access, &member] {
            assert_eq!(dropped(on), (services.clone(), 0), "{theme:?}: {on}");
        }
        assert_eq!(dropped(&made["Shop"]), (shop.clone(), 1), "{theme:?}");
        for on in [&made["Shop"], &made["Shop.Desk"], &clerk, &access] {
            assert_eq!(dropped(on), (shop.clone(), 0), "{theme:?}: {on}");
        }
        assert_eq!(dropped(&made["Drawer"]), (services, 1), "{theme:?}: a class nested in Desk");
        assert_eq!(dropped(&made["Rooms.Services"]), (rooms, 1), "{theme:?}: a class in another package");
        assert_eq!((undo_label(&h).as_deref(), selection(&h)), (Some("Move actor"), vec![at(doc(&h), &member)]), "{theme:?}");
    });
}

/// `case:owner-has-the-name`, in Models: dropped on a package that has an actor of its name the actor stays, and
/// Models says why under the tree. A drop that goes through takes back what Owner refused before it, and a move
/// by Owner what the tree refused. One an agent removes while it is dragged moves nothing.
#[test]
fn an_actor_dropped_where_its_name_is_taken_stays() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        let theirs = added(&mut h, &made["Shop"], "member");
        let place = |h: &Harness<'static, Shell>, id: &str| rect_of(h, &row(id)).center();
        select(&mut h, &[&member]);
        pick(&mut h, "Commerce platform › Shop");
        assert_eq!(notice(&h), Some(taken("member")), "{theme:?}");
        let (from, to) = (place(&h, &member), place(&h, &made["Rooms"]));
        drag(&mut h, from, to);
        assert_eq!((home(&mut h, &member).as_str(), notice(&h)), ("Commerce platform › Services › Rooms", None), "{theme:?}");
        undo(&mut h);
        select(&mut h, &[]);
        let before = revision(&h);
        for on in [&made["Shop"], &made["Shop.Desk"]] {
            let (from, to) = (place(&h, &member), place(&h, on));
            drag(&mut h, from, to);
            assert_eq!((home(&mut h, &member).as_str(), revision(&h)), ("Commerce platform › Services", before), "{theme:?}");
            assert_eq!(h.state().explorer.notice.clone(), Some(taken("member")), "{theme:?}");
        }
        select(&mut h, &[&member]);
        pick(&mut h, "Commerce platform › Shop");
        assert_eq!(h.state().explorer.notice.clone(), Some(taken("member")), "{theme:?}: refused there as well");
        pick(&mut h, "Commerce platform › Services › Rooms");
        assert_eq!((h.state().explorer.notice.clone(), notice(&h)), (None, None), "{theme:?}");
        undo(&mut h);
        select(&mut h, &[]);
        let (from, to) = (place(&h, &member), place(&h, &made["Rooms"]));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        h.event(egui::Event::PointerMoved(from));
        h.event(button(from, true));
        h.run();
        h.event(egui::Event::PointerMoved(to));
        h.run();
        agent(&mut h, "element.remove", json!({ "ids": [member] }));
        let before = revision(&h);
        h.event(button(to, false));
        h.run();
        assert_eq!((revision(&h), home(&mut h, &theirs).as_str()), (before, "Commerce platform › Shop"), "{theme:?}");
        assert!(h.state().explorer.dragging.is_none(), "{theme:?}");
    });
}

/// No diagram shows an actor yet: dragged onto one of any kind it is not placed and stays in its package, and
/// a use case diagram says so, as it does of every element.
#[test]
fn an_actor_dropped_on_a_diagram_is_not_placed() {
    let (mut h, made, member) = member(ThemeKind::Light);
    let schema = run(&mut h, "er.schema.add", json!({ "name": "shop" }));
    let kinds = [
        (archforge_uml::STRUCTURE_DIAGRAM, &made["Services"], None),
        (archforge_uml::USE_CASE_DIAGRAM, &made["Services"], Some("A diagram of this kind does not show Member.")),
        (archforge_er::DIAGRAM_KIND, &schema, None),
    ];
    for (kind, of, says) in kinds {
        let d = run(&mut h, "diagram.add", json!({ "kind": kind, "element": of, "name": format!("On {kind}") }));
        archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&d).unwrap());
        h.run_steps(3);
        let before = revision(&h);
        let (from, to) = (rect_of(&h, &row(&member)).center(), rect_of(&h, "workspace.canvas").center());
        drag(&mut h, from, to);
        assert_eq!(h.state().canvas.notice.as_deref(), says, "{kind}");
        assert_eq!((revision(&h), home(&mut h, &member).as_str()), (before, "Commerce platform › Services"), "{kind}");
    }
}

/// A name and a description being typed are of the actor wherever an agent puts it meanwhile: entered, they are
/// written on it in its new package. What an agent wrote in the meantime is not what was typed.
#[test]
fn what_is_typed_stays_with_the_actor_an_agent_moves() {
    for (field, at_end) in [(NAME, 1), (DESCRIPTION, 2)] {
        let (mut h, made, member) = member(ThemeKind::Light);
        press(&mut h, field);
        key(&mut h, Key::A, Modifiers::COMMAND);
        typed(&mut h, "Reader");
        agent(&mut h, "uml.actor.move", json!({ "actor": member, "package": made["Rooms"] }));
        agent(&mut h, "element.describe", json!({ "element": member, "text": "By an agent" }));
        assert!(has_keyboard(&h, field), "{field}");
        typed(&mut h, "s");
        tap(&mut h, Key::Enter);
        let now = read(&mut h, &member);
        assert_eq!((now[0].as_str(), now[at_end].as_str()), ("Commerce platform › Services › Rooms", "Readers"), "{field}: {now:?}");
        assert_eq!(notice(&h), None, "{field}");
    }
}

/// A filter in Models keeps showing the actor it finds, in its new package's rows, when Owner moves it, and one
/// dragged from what a filter shows moves the same.
#[test]
fn an_actor_found_by_a_filter_moves_the_same() {
    let (mut h, made, member) = member(ThemeKind::Light);
    h.state_mut().explorer.filter = "member".into();
    h.run();
    pick(&mut h, "Commerce platform › Shop");
    let (shop, actor) = (rect_of(&h, &row(&made["Shop"])), rect_of(&h, &row(&member)));
    assert!(shop.bottom() <= actor.top() + 1.0 && !has_id(&h, &row(&made["Services"])), "only its package's rows");
    h.state_mut().explorer.filter = "s".into();
    h.run();
    assert!(!has_id(&h, &row(&member)) && has_id(&h, &row(&made["Services"])));
    h.state_mut().explorer.filter = "e".into();
    h.run();
    let (from, to) = (rect_of(&h, &row(&member)).center(), rect_of(&h, &row(&made["Services"])).center());
    drag(&mut h, from, to);
    assert_eq!(home(&mut h, &member), "Commerce platform › Services");
}

/// `case:actor-in-older-version`: with the Owner's list open the project is held to read an older version, and
/// then shows it: Properties says the actor's name, owner and description of then, none of them takes the
/// keyboard, a press or a key, the list is shut and picks nothing, and the row in Models is not dragged. Back in
/// current work all three are on again.
#[test]
fn an_actor_of_an_older_version_is_only_read() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        agent(&mut h, "element.describe", json!({ "element": member, "text": "Reads books." }));
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let earlier = rows_now(&h);
        agent(&mut h, "uml.actor.rename", json!({ "actor": member, "name": "Reader" }));
        agent(&mut h, "uml.actor.move", json!({ "actor": member, "package": made["Shop"] }));
        press(&mut h, OWNER);
        let place = rect_of(&h, &owner_row(&h, "Commerce platform › Services › Rooms")).center();
        tap(&mut h, Key::ArrowDown);
        let tries = |h: &mut Harness<'static, Shell>, what: &str| {
            let before = rows_now(h);
            for _ in 0..2 {
                click(h, place);
                tap(h, Key::Enter);
            }
            for id in [NAME, DESCRIPTION, OWNER] {
                let at = rect_of(h, id).center();
                click(h, at);
                assert!(!has_keyboard(h, id), "{theme:?}: {what}: {id}");
                h.event(egui::Event::Text("x".into()));
                tap(h, Key::Enter);
                assert!(owners(h).is_empty(), "{theme:?}: {what}: {id}");
            }
            let (from, to) = (rect_of(h, &row(&member)).center(), rect_of(h, &row(&made["Shop"])).center());
            drag(h, from, to);
            assert_eq!(rows_now(h), before, "{theme:?}: {what}");
        };
        start_viewing(&mut h, "c1");
        let held = rows_now(&h);
        click(&mut h, place);
        tap(&mut h, Key::Enter);
        assert_eq!(rows_now(&h), held, "{theme:?}: while the version is read");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}");
        // A version opens with every row folded and nothing selected.
        let root = h.state().widgets().iter().find_map(|w| w.id.strip_prefix("workspace.explorer.row.").map(str::to_string)).unwrap();
        for package in [&root, &made["Services"], &made["Shop"]] {
            h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(package).unwrap());
        }
        h.run();
        press(&mut h, &row(&member));
        h.run_steps(3);
        let shown = painted(&h);
        for text in ["Member", "Actor · Commerce platform › Services", "Reads books."] {
            assert!(shown.iter().any(|t| t == text), "{theme:?}: {text} in {shown:?}");
        }
        for (id, name) in [(NAME, "Name"), (OWNER, "Owner: Commerce platform › Services"), (DESCRIPTION, "Description")] {
            let (says, off, _) = said(&h, id).unwrap_or_else(|| panic!("{theme:?}: no {id}"));
            assert_eq!((says.as_str(), off), (name, true), "{theme:?}: {id}");
        }
        tries(&mut h, "in the older version");
        press(&mut h, "workspace.banner.back");
        h.run_steps(3);
        select(&mut h, &[&member]);
        assert_eq!(read(&mut h, &member), ["Commerce platform › Shop", "Reader", "Reads books."], "{theme:?}");
        pick(&mut h, "Commerce platform › Services");
        assert_eq!(home(&mut h, &member), "Commerce platform › Services", "{theme:?}");
    });
}

/// `case:actor-in-older-version`: while a branch switch is under way, begun with the Owner's list open on a row
/// the arrows reached, an actor and a class are only read: neither the list nor a field takes a press or a key,
/// and nothing typed meanwhile is on the other branch, whose element of the same id keeps its description with
/// nothing to undo. There it can be changed again.
#[test]
fn while_a_branch_switch_runs_nothing_can_be_typed() {
    in_both_appearances(|theme| {
        for actor in [true, false] {
            let (mut h, made, member) = member(theme);
            let (element, owner) = if actor { (member, OWNER) } else { (made["Loan"].clone(), "workspace.properties.class.owner") };
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            agent(&mut h, "element.describe", json!({ "element": element, "text": "On the other branch." }));
            let there = rows_now(&h);
            agent(&mut h, "element.describe", json!({ "element": element, "text": "Here." }));
            select(&mut h, &[&element]);
            press(&mut h, owner);
            assert!(h.state().panels.menu.is_some(), "{theme:?}: {owner} opens");
            tap(&mut h, Key::ArrowDown);
            tap(&mut h, Key::ArrowDown);
            let here = rows_now(&h);
            h.state_mut().switch_branch("elsewhere".into()).unwrap();
            h.run_steps(4);
            assert!(h.state().is_held() && h.state().panels.menu.is_none(), "{theme:?}: {owner} is shut");
            tap(&mut h, Key::Enter);
            for id in [NAME, DESCRIPTION, owner] {
                let at = rect_of(&h, id).center();
                click(&mut h, at);
                assert!(!has_keyboard(&h, id) && said(&h, id).unwrap().1, "{theme:?}: {id} is off");
                h.event(egui::Event::Text("Typed while held".into()));
                h.run();
                tap(&mut h, Key::Enter);
                let panels = &h.state().panels;
                assert!(panels.menu.is_none() && panels.name.is_none() && panels.description.is_none(), "{theme:?}: {id}");
            }
            assert_eq!(rows_now(&h), here, "{theme:?}: {owner}");
            other_branch(&mut h, &host, there.clone());
            select(&mut h, &[&element]);
            tap(&mut h, Key::Enter);
            assert_eq!((rows_now(&h) == there, undo_label(&h)), (true, None), "{theme:?}: {owner}: the other branch is as it was");
            write(&mut h, DESCRIPTION, "Typed there.");
            let st = doc(&h);
            assert_eq!(description_now(h.state(), at(st, &element)), "Typed there.", "{theme:?}: {owner}");
        }
    });
}

/// The ways a project is held and then shows the state it showed before.
const ENDS_AS_IT_WAS: [&str; 3] = ["a switch refused", "a version not read", "a reading called off"];

/// Holds the project the way `ending` is about, for [`end_hold`] to end. What the harness was sent before is
/// typed in the frame in which the hold begins.
fn begin_hold(h: &mut Harness<'static, Shell>, ending: &str) {
    if ending == "a switch refused" {
        h.state_mut().switch_branch("elsewhere".into()).unwrap();
    } else {
        h.state_mut().view_version("c1").unwrap();
    }
    h.run_steps(3);
    assert!(h.state().is_held(), "{ending}");
}

fn end_hold(h: &mut Harness<'static, Shell>, host: &SavingHost, ending: &str) {
    match ending {
        "a switch refused" => host.switches.lock().unwrap().remove(0).check.send(Err("It can't be read.".to_string().into())).unwrap(),
        "a version not read" => host.reads.lock().unwrap().remove(0).1.send(Err("It can't be read.".to_string().into())).unwrap(),
        _ => assert!(h.state_mut().back_to_current_work()),
    }
    h.steps(4);
    assert!(!h.state().is_held() && h.state().viewing().is_none(), "{ending}");
}

/// The other branch arrives, as `rows`, and is switched to.
fn other_branch(h: &mut Harness<'static, Shell>, host: &SavingHost, rows: std::sync::Arc<archforge_mof::rows::Rows>) {
    let ends = host.switches.lock().unwrap().remove(0);
    ends.check.send(Ok(rows)).unwrap();
    h.steps(4);
    ends.moved.0.send(Ok(())).unwrap();
    h.steps(8);
    assert!(!h.state().is_held());
}

/// A key pressed in the very frame in which a hold begins does nothing either, whichever field it was for: it
/// makes no draft, no refusal and no change, on the state held or on the one that takes its place. Only Escape
/// has a select give up the keyboard, as it does at any time.
#[test]
fn a_key_of_the_frame_a_hold_begins_in_does_nothing() {
    let pressed = |key| egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let keys = [
        ("a letter", egui::Event::Text("X".into())),
        ("a paste", egui::Event::Paste("X".into())),
        ("Backspace", pressed(Key::Backspace)),
        ("Enter", pressed(Key::Enter)),
        ("Escape", pressed(Key::Escape)),
    ];
    for (what, event) in keys {
        for control in [DESCRIPTION, NAME, OWNER] {
            for ending in ENDS_AS_IT_WAS.into_iter().chain(["another branch"]) {
                let at = format!("{what} for {control}, {ending}");
                let (mut h, _, member) = member(ThemeKind::Light);
                let host = std::sync::Arc::new(SavingHost::default());
                h.state_mut().services.projects = Some(host.clone());
                agent(&mut h, "element.describe", json!({ "element": member, "text": "Reads." }));
                select(&mut h, &[&member]);
                let rows = rows_now(&h);
                focus(&mut h, control);
                h.event(event.clone());
                begin_hold(&mut h, if ending == "another branch" { "a switch refused" } else { ending });
                let nothing = |h: &Harness<'static, Shell>| {
                    let p = &h.state().panels;
                    (p.description.is_none(), p.name.is_none(), p.menu.is_none(), p.notice.clone(), rows_now(h) == rows)
                };
                assert_eq!(nothing(&h), (true, true, true, None, true), "{at}: held");
                if ending == "another branch" {
                    other_branch(&mut h, &host, rows.clone());
                    assert!(!has_keyboard(&h, control), "{at}");
                } else {
                    end_hold(&mut h, &host, ending);
                    assert_eq!(has_keyboard(&h, control), (what, control) != ("Escape", OWNER), "{at}: the keyboard is back");
                }
                h.run_steps(60);
                assert_eq!(nothing(&h), (true, true, true, None, true), "{at}: over");
            }
        }
    }
}

/// Asks the field `id` for `action` with `text`, as an accessibility program does, which needs no keyboard for it.
fn asks(h: &mut Harness<'static, Shell>, id: &str, action: egui::accesskit::Action, text: &str) {
    let (target_tree, target_node) = (egui::accesskit::TreeId::ROOT, archforge_ui_egui::widgets::egui_id(id).accesskit_id());
    let data = Some(egui::accesskit::ActionData::Value(text.into()));
    h.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest { action, target_tree, target_node, data }));
}

/// An accessibility program sets a field's text without the keyboard, and the toolkit's field takes it though it
/// is off. While the project is held, Name and Description do not, in the frame in which the hold begins either:
/// nothing of it is on the state held or on another branch, whose actor has the same id, or once something else
/// is selected there. Nor do they in an older version. Before and after, they do.
#[test]
fn a_text_set_by_an_accessibility_program_is_not_taken_while_the_panel_is_off() {
    use egui::accesskit::Action::{ReplaceSelectedText, SetValue};
    let nothing = |h: &Harness<'static, Shell>| {
        let p = &h.state().panels;
        (p.description.clone(), p.name.clone(), p.notice.clone(), undo_label(h)) == (None, None, None, None)
    };
    for (action, control) in [(SetValue, DESCRIPTION), (SetValue, NAME), (ReplaceSelectedText, DESCRIPTION), (ReplaceSelectedText, NAME)] {
        for ending in ENDS_AS_IT_WAS.into_iter().chain(["another branch", "an older version"]) {
            let at = format!("{action:?} for {control}, {ending}");
            let (mut h, _, member) = member(ThemeKind::Light);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            agent(&mut h, "element.describe", json!({ "element": member, "text": "Reads." }));
            let rows = rows_now(&h);
            // The same model as it is read, with nothing to undo.
            let fresh = archforge_ui_egui::testing::build_session(h.state(), &rows).unwrap();
            archforge_ui_egui::testing::install_session(h.state_mut(), fresh, false);
            select(&mut h, &[&member]);
            focus(&mut h, control);
            asks(&mut h, control, action, "Set");
            begin_hold(
                &mut h,
                match ending {
                    "another branch" => "a switch refused",
                    "an older version" => "a version not read",
                    same => same,
                },
            );
            assert!(nothing(&h), "{at}: the first frame");
            asks(&mut h, control, action, "Set");
            h.run_steps(3);
            assert!(nothing(&h), "{at}: held");
            match ending {
                "another branch" => other_branch(&mut h, &host, rows.clone()),
                "an older version" => answer_read(&mut h, &host, Ok(rows.clone())),
                same => end_hold(&mut h, &host, same),
            }
            select(&mut h, &[&member]);
            if ending == "an older version" {
                asks(&mut h, control, action, "Set");
                h.run_steps(3);
                assert!(h.state().viewing().is_some() && nothing(&h), "{at}: shown");
                assert!(h.state_mut().back_to_current_work());
            }
            select(&mut h, &[]);
            h.run_steps(5);
            assert!(nothing(&h) && rows_now(&h) == rows, "{at}: over");
            select(&mut h, &[&member]);
            asks(&mut h, control, SetValue, "Set");
            h.run_steps(3);
            select(&mut h, &[]);
            h.run_steps(5);
            let taken = if control == DESCRIPTION { read(&mut h, &member)[2] == "Set" } else { h.state().panels.name.is_some() };
            assert!(taken, "{at}: on again");
        }
    }
}

/// Only the panel's own fields are off: a text set during a hold in Models, drawn before the panel, or in New
/// diagram, drawn after it, is taken there.
#[test]
fn a_text_set_elsewhere_during_a_hold_is_taken() {
    let (mut h, ..) = member(ThemeKind::Light);
    h.state_mut().services.projects = Some(std::sync::Arc::new(SavingHost::default()));
    begin_hold(&mut h, "a switch refused");
    to_details(&mut h);
    for id in ["workspace.explorer.filter", "workspace.new-diagram.name"] {
        asks(&mut h, id, egui::accesskit::Action::SetValue, "Memb");
    }
    h.run_steps(3);
    assert_eq!((h.state().explorer.filter.as_str(), name(&h).as_str()), ("Memb", "Memb"));
}

/// What Properties refused is about the state it was refused on. It does not show again on another branch, when
/// the panel was folded away with it during the switch and the same actor is selected before it is opened, nor
/// with nothing selected on either side. If the hold ends on the same state, it is still there.
#[test]
fn a_refusal_stays_with_the_state_it_was_made_on() {
    for folded in [true, false] {
        for ending in ENDS_AS_IT_WAS.into_iter().chain(["another branch"]) {
            let at = format!("folded: {folded}, {ending}");
            let (mut h, made, member) = member(ThemeKind::Light);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            agent(&mut h, "uml.actor.add", json!({ "package": made["Shop"], "name": "member" }));
            let rows = rows_now(&h);
            select(&mut h, &[&member]);
            pick(&mut h, "Commerce platform › Shop");
            let refused = notice(&h);
            assert!(refused.is_some(), "{at}");
            h.state_mut().state.panel_collapsed = folded;
            h.run_steps(3);
            begin_hold(&mut h, if ending == "another branch" { "a switch refused" } else { ending });
            if ending == "another branch" {
                other_branch(&mut h, &host, rows);
            } else {
                end_hold(&mut h, &host, ending);
            }
            select(&mut h, &[&member]);
            h.state_mut().state.panel_collapsed = false;
            h.run_steps(3);
            assert_eq!(notice(&h), refused.filter(|_| ending != "another branch"), "{at}");
        }
    }
}

/// The text cursor and what is selected come back with the keyboard: what is typed next goes where it would
/// have gone.
#[test]
fn a_hold_leaves_the_text_cursor_where_it_was() {
    for ending in ENDS_AS_IT_WAS {
        for (keys, reads) in [
            (vec![(Key::A, Modifiers::COMMAND)], "New"),
            (vec![(Key::Home, Modifiers::NONE)], "NewOld text"),
            (vec![(Key::Home, Modifiers::NONE), (Key::ArrowRight, Modifiers::SHIFT), (Key::ArrowRight, Modifiers::SHIFT)], "Newd text"),
        ] {
            let (mut h, _, member) = member(ThemeKind::Light);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            agent(&mut h, "element.describe", json!({ "element": member, "text": "Old text" }));
            select(&mut h, &[&member]);
            press(&mut h, DESCRIPTION);
            for (pressed, with) in keys {
                key(&mut h, pressed, with);
            }
            begin_hold(&mut h, ending);
            end_hold(&mut h, &host, ending);
            typed(&mut h, "New");
            tap(&mut h, Key::Enter);
            assert_eq!(read(&mut h, &member)[2], reads, "{ending}");
        }
    }
}

/// Whoever types when a hold begins loses no text and goes on where they were once it ends on the same state:
/// what was typed is written, the control has the keyboard again and the text goes on at its end. What is typed
/// meanwhile goes nowhere, though Models had the keys before Tab brought them into Properties: it selects
/// nothing else and asks to delete nothing.
#[test]
fn a_hold_that_changes_nothing_gives_the_keyboard_back() {
    for ending in ENDS_AS_IT_WAS {
        for control in [DESCRIPTION, NAME, OWNER] {
            let (mut h, _, member) = member(ThemeKind::Light);
            let host = std::sync::Arc::new(SavingHost::default());
            h.state_mut().services.projects = Some(host.clone());
            press(&mut h, &row(&member));
            for _ in 0..200 {
                if has_keyboard(&h, control) {
                    break;
                }
                tap(&mut h, Key::Tab);
            }
            assert!(has_keyboard(&h, control) && h.state().explorer.focused, "{control}");
            if control == DESCRIPTION {
                typed(&mut h, "Reads");
            }
            begin_hold(&mut h, ending);
            assert!(!has_keyboard(&h, control), "{ending}: {control}");
            for pressed in [Key::Backspace, Key::ArrowUp, Key::F2, Key::Delete, Key::Enter] {
                tap(&mut h, pressed);
            }
            typed(&mut h, "lost");
            let explorer = &h.state().explorer;
            assert!(explorer.delete.is_none() && explorer.rename.is_none(), "{ending}: {control}: Models does nothing with them");
            let selected = &h.state().session.as_ref().unwrap().view().selection;
            assert_eq!(*selected, [at(doc(&h), &member)], "{ending}: {control}");
            end_hold(&mut h, &host, ending);
            assert!(has_keyboard(&h, control), "{ending}: {control} has the keyboard again");
            if control == DESCRIPTION {
                assert_eq!(read(&mut h, &member)[2], "Reads", "{ending}");
                typed(&mut h, " books.");
                tap(&mut h, Key::Enter);
                assert_eq!(read(&mut h, &member), ["Commerce platform › Services", "Member", "Reads books."], "{ending}");
            }
        }
    }
}

/// The keyboard comes back only to who left it there: not after a press elsewhere, not on another element, not
/// once Tab has moved it on, not with the panel folded away meanwhile, and not on another branch or in an older
/// version.
#[test]
fn a_hold_gives_the_keyboard_back_to_nobody_who_moved_on() {
    for moved in ["a press on the canvas", "another element", "Tab", "the panel folded", "another branch", "an older version"] {
        let (mut h, made, member) = member(ThemeKind::Light);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        diagram_of(&mut h, &made["Shop"]);
        let rows = rows_now(&h);
        press(&mut h, &row(&member));
        focus(&mut h, DESCRIPTION);
        let ending = if moved == "an older version" { "a version not read" } else { "a switch refused" };
        begin_hold(&mut h, ending);
        match moved {
            "a press on the canvas" => {
                let at = rect_of(&h, "workspace.canvas").center();
                click(&mut h, at);
            }
            "another element" => press(&mut h, &row(&made["Loan"])),
            "Tab" => tap(&mut h, Key::Tab),
            "the panel folded" => {
                h.state_mut().state.panel_collapsed = true;
                h.run_steps(2);
                end_hold(&mut h, &host, ending);
                h.state_mut().state.panel_collapsed = false;
                h.run_steps(3);
            }
            "another branch" => other_branch(&mut h, &host, rows),
            _ => {
                answer_read(&mut h, &host, Ok(rows));
                assert_eq!(h.state().viewing(), Some("c1"));
                h.state_mut().back_to_current_work();
                h.run_steps(3);
            }
        }
        if h.state().is_held() {
            end_hold(&mut h, &host, ending);
        }
        assert!(!has_keyboard(&h, DESCRIPTION), "{moved}");
    }
}

/// Only what the panel would have taken is lost to a hold: a key for a control drawn after it still does its work.
#[test]
fn a_key_for_something_else_than_the_panel_works_during_a_hold() {
    let (mut h, ..) = member(ThemeKind::Light);
    h.state_mut().services.projects = Some(std::sync::Arc::new(SavingHost::default()));
    focus(&mut h, "workspace.panels.agent");
    begin_hold(&mut h, "a switch refused");
    assert!(has_keyboard(&h, "workspace.panels.agent"));
    tap(&mut h, Key::Enter);
    assert!(h.state().state.panel == Panel::Agent && h.state().is_held());
}

/// Tab goes from Description to Name to Owner, and each shows by an outline that it has the keyboard. So does
/// every other field of Properties that lists paths: a class's Owner, a package's Parent and its Default diagram,
/// and an object's Package.
#[test]
fn each_field_with_the_keyboard_has_an_outline() {
    in_both_appearances(|theme| {
        let (mut h, made, member) = member(theme);
        diagram_of(&mut h, &made["Shop"]);
        let object = run(&mut h, "uml.object.add", json!({ "package": made["Services"], "name": "copy", "classifiers": [made["Loan"]] }));
        let of = |id: &String, fields: &[&'static str]| (id.clone(), fields.to_vec());
        for (element, fields) in [
            of(&member, &[DESCRIPTION, NAME, OWNER]),
            of(&made["Loan"], &["workspace.properties.class.owner"]),
            of(&made["Shop"], &["workspace.properties.package.parent", "workspace.properties.package.defaultDiagram"]),
            of(&object, &["workspace.properties.object.package"]),
        ] {
            select(&mut h, &[&element]);
            for (i, id) in fields.iter().enumerate() {
                if i > 0 && element == member {
                    tap(&mut h, Key::Tab)
                } else {
                    focus(&mut h, id)
                }
                assert!(has_keyboard(&h, id), "{theme:?}: {id} is next");
                assert!(outlined(&h, id), "{theme:?}: {id}");
            }
            let last = fields[fields.len() - 1];
            assert!(fields.iter().all(|id| outlined(&h, id) == (*id == last)), "{theme:?}: {last} alone");
        }
    });
}

/// In every language the panel's words are translated, whole at the smallest window, and each of its controls
/// has a name a screen reader says; so are the words of a name that is taken.
#[test]
fn an_actors_panel_is_whole_in_every_language() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let (mut h, made, member) = member_in(ThemeKind::Light, SMALL);
        // The test fonts hold no Japanese or Chinese glyph: a box stands for each.
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        h.state_mut().state.language = lang.code.into();
        h.run();
        added(&mut h, &made["Shop"], "Member");
        select(&mut h, &[&member]);
        pick(&mut h, "Commerce platform › Shop");
        let words = [tr("Name"), tr("Owner"), tr("Description"), format!("{} · Commerce platform › Services", tr("Actor")), taken("Member")];
        let (shown, cut) = (painted(&h).concat(), cut_short(&h));
        for word in &words {
            assert!(shown.contains(word.as_str()) && !cut.contains(word), "{}: {word} in {shown}, cut: {cut:?}", lang.code);
        }
        if lang.code != "en" {
            assert!(words.iter().all(|w| !w.contains("Owner") && !w.contains("There is")), "{}: {words:?}", lang.code);
        }
        assert_eq!(called(&h, OWNER), format!("{}: Commerce platform › Services", tr("Owner")), "{}", lang.code);
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{}", lang.code);
    }
    archforge_ui_egui::i18n::set_language("en");
}
