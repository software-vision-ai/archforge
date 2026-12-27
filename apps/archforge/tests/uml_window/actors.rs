//! Actors in Models (AR-1071): one an agent adds shows at once and a person renames it there; New ▸
//! Actor and + make one with its name open for typing; a name refused keeps its field; Delete removes
//! one at once; the filter, Expand all and the search find actors, told apart by their paths; no list
//! of types, classifiers, owners or constrained elements offers one; and all of it is said in each
//! language.

use super::effective::cut_short;
use super::models::search_found;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, at, doc, library, run, select, tap, typed};
use super::*;
use archforge_ui_egui::i18n::{fmt, tr, tr_ctx};
use egui::Key;
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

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
