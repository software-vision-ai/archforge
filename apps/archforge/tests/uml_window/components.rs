use super::actor_properties::{begin_hold, end_hold, focus};
use super::actors::{added, agent, row};
use super::effective::cut_short;
use super::models::search_found;
use super::move_use_case::{MOVE, Window, listed, path_of, propose};
use super::toolbars::press;
use super::use_case_contexts::{CREATE, OF, SIZE, asked, at, doc, field, reopened, run, select, tap, to_details, typed, undo};
use super::use_cases::{Made, NEW, goal, goals, has_keyboard, models_in, new_inside, open_name, under, undo_label, write};
use super::*;
use archforge_mof::Uuid;
use archforge_ui_egui::i18n::{fmt, tr, tr_ctx};
use archforge_ui_egui::testing::{models_rows, notation_uis, said, unnamed};
use archforge_uml as u;
use egui::{Key, Modifiers};
use serde_json::{Value as Json, json};

const NAME: &str = "workspace.properties.name";
const DESCRIPTION: &str = "workspace.properties.description";
const OWNER: &str = "workspace.properties.component.owner";
const OWNED: &str = "workspace.properties.component.owned";
const OFFERED: &str = "workspace.properties.component.offered";
const NOTICE: &str = "workspace.properties.notice";
const SMALL: egui::Vec2 = egui::vec2(1280.0, 800.0);
const SERVICES: &str = "Commerce platform › Services";
const SHOP: &str = "Commerce platform › Shop";

fn component(h: &mut Window, package: &str, name: &str) -> String {
    agent(h, "uml.component.add", json!({ "package": package, "name": name }))["id"].as_str().unwrap().to_string()
}

fn kiosk_in(theme: ThemeKind, size: egui::Vec2) -> (Window, Made, String) {
    let (mut h, mut made) = models_in(theme, size);
    for package in ["Shop", "Rooms"] {
        h.state_mut().explorer.expanded.insert(Uuid::parse(&made[package]).unwrap());
    }
    let kiosk = component(&mut h, &made["Services"], "Kiosk");
    made.insert("Kiosk", kiosk.clone());
    select(&mut h, &[&kiosk]);
    (h, made, kiosk)
}

fn kiosk(theme: ThemeKind) -> (Window, Made, String) {
    kiosk_in(theme, SIZE)
}

fn components(h: &mut Window, package: Option<&str>) -> Vec<Json> {
    let asked = package.map_or(json!({}), |p| json!({ "package": p }));
    agent(h, "uml.component.list", asked)["components"].as_array().unwrap().clone()
}

fn names(h: &mut Window, package: &str) -> Vec<String> {
    components(h, Some(package)).iter().map(|c| c["name"].as_str().unwrap().to_string()).collect()
}

fn read(h: &mut Window, id: &str) -> [String; 3] {
    let all = components(h, None);
    let found: Vec<&Json> = all.iter().filter(|c| c["id"] == json!(id)).collect();
    let [one] = found[..] else { panic!("{id} is listed once: {all:?}") };
    let path = one["path"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect::<Vec<_>>().join(" › ");
    [path, one["name"].as_str().unwrap().into(), one["description"].as_str().unwrap().into()]
}

fn home(h: &mut Window, id: &str) -> String {
    let [path, ..] = read(h, id);
    path
}

fn pick(h: &mut Window, path: &str) {
    press(h, OWNER);
    let rows = listed(h, OWNER);
    let (id, _) = rows.iter().find(|(_, said)| said == path).unwrap_or_else(|| panic!("no {path}: {rows:?}")).clone();
    press(h, &id);
}

fn notice(h: &Window) -> Option<String> {
    h.state().panels.notice.clone()
}

fn redo(h: &mut Window) {
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
}

fn taken(what: &str, name: &str) -> String {
    fmt(&tr("There is {what} named {name} already."), &[("what", &tr_ctx("refusal", what)), ("name", name)])
}

fn goal_rows(h: &Window, list: &str) -> Vec<String> {
    let rows = ids(h).into_iter().filter(|id| id.starts_with(&format!("{list}.")));
    rows.map(|id| said(h, &id).unwrap().0).collect()
}

fn offer(h: &mut Window, goal: &str, subject: &str) {
    agent(h, "uml.use-case.subject.add", json!({ "use_case": goal, "subject": subject }));
}

fn place(h: &Window, id: &str) -> egui::Pos2 {
    rect_of(h, &row(id)).center()
}

fn line(h: &Window) -> Vec<String> {
    let kinds = ["Component · ", "Class · "];
    painted(h).into_iter().filter(|t| kinds.iter().any(|kind| t.starts_with(kind))).collect()
}

#[test]
fn a_component_an_agent_adds_shows_among_the_classes_in_the_order_made() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let services = made["Services"].clone();
        let before = rows_now(&h);
        let kiosk = component(&mut h, &services, "Kiosk");
        assert!(ids(&h).contains(&row(&kiosk)), "{theme:?}: no click needed");
        let after = rows_now(&h);
        agent(&mut h, "uml.class.add", json!({ "package": services, "name": "Shelf" }));
        added(&mut h, &services, "Member");
        goal(&mut h, &services, "Lend a book");
        let order: Vec<String> = under(&h, "Services").into_iter().filter(|(depth, _)| *depth == 1).map(|(_, name)| name).collect();
        let wanted = ["Rooms", "Member", "Lend a book", "Desk", "Loan", "Booking", "Catalogue", "Kiosk", "Shelf"];
        assert_eq!(order, wanted, "{theme:?}");
        let rows = models_rows(notation_uis(h.state()), doc(&h), &h.state().explorer);
        let of: Vec<_> = rows.iter().filter(|r| r.label == "Kiosk").collect();
        let [one] = of[..] else { panic!("{theme:?}: once, not {}", of.len()) };
        assert_eq!((one.id.to_string(), one.kind, one.draggable, one.expandable), (kiosk.clone(), "component", true, false), "{theme:?}");
        assert!(rows.iter().filter(|r| r.label != "Kiosk").all(|r| !std::ptr::eq(r.icon, one.icon)), "{theme:?}: its own icon");
        assert_eq!(one.icon, &archforge_uml_ui::snapshot::icons::COMPONENT, "{theme:?}: a component's");
        assert_eq!(said(&h, &row(&kiosk)).unwrap().0, "Kiosk", "{theme:?}");
        (0..3).for_each(|_| undo(&mut h));
        assert_eq!(rows_now(&h), after, "{theme:?}");
        undo(&mut h);
        assert!(rows_now(&h) == before && !ids(&h).contains(&row(&kiosk)), "{theme:?}: its add undone in one step");
        redo(&mut h);
        assert!(rows_now(&h) == after && ids(&h).contains(&row(&kiosk)), "{theme:?}: the same component again");
    });
}

#[test]
fn a_package_that_holds_a_component_alone_opens_onto_it() {
    use egui_kittest::kittest::Queryable as _;
    let (mut h, made) = models_in(ThemeKind::Light, SIZE);
    let counter = run(&mut h, "uml.package.add", json!({ "parent": made["Services"], "name": "Counter" }));
    let fold = |h: &Window| h.query_by_label("Expand Counter").map(|n| n.rect().center());
    assert_eq!(fold(&h), None, "nothing to open yet");
    let lamp = component(&mut h, &counter, "Lamp");
    h.state_mut().explorer.expanded.remove(&Uuid::parse(&counter).unwrap());
    h.run();
    let at = fold(&h).expect("it opens");
    click(&mut h, at);
    assert!(ids(&h).contains(&row(&lamp)), "{:?}", ids(&h));
}

#[test]
fn a_component_made_in_models_has_its_name_open_for_typing() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let services = made["Services"].clone();
        agent(&mut h, "uml.class.add", json!({ "package": services, "name": "component 1" }));
        let offered: Vec<String> = new_inside(&mut h, &services).into_iter().map(|(key, ..)| key).collect();
        let at = offered.iter().position(|key| key == "component").expect("offered");
        assert_eq!(offered[at - 1..=at + 1], ["primitive-type", "component", "actor"], "{theme:?}: after the classifiers");
        let before = revision(&h);
        press(&mut h, &format!("{NEW}.component"));
        assert_eq!((revision(&h), undo_label(&h).as_deref()), (before + 1, Some("Add component")), "{theme:?}: one step");
        let (first, name, refused) = open_name(&h).expect("its name is open");
        assert_eq!((name.as_str(), refused), ("Component 2", None), "{theme:?}: a class has the first number");
        tap(&mut h, Key::Escape);
        assert_eq!((open_name(&h), names(&mut h, &services)), (None, vec!["Component 2".to_string()]), "{theme:?}: Escape keeps it");
        assert!(ids(&h).contains(&row(&first)), "{theme:?}");
        for selected in [&services, &made["Drawer"], &first] {
            select(&mut h, &[selected]);
            press(&mut h, "workspace.explorer.add");
            press(&mut h, "workspace.explorer.add.component");
            assert!(open_name(&h).is_some(), "{theme:?}");
            tap(&mut h, Key::Escape);
        }
        let four = ["Component 2", "Component 3", "Component 4", "Component 5"];
        assert_eq!(names(&mut h, &services), four, "{theme:?}: in the package that holds what is selected");
        new_inside(&mut h, &services);
        press(&mut h, &format!("{NEW}.component"));
        typed(&mut h, "Kiosk");
        tap(&mut h, Key::Enter);
        assert_eq!(names(&mut h, &services)[4], "Kiosk", "{theme:?}: typing replaces the name");
        for holder in [&made["Desk"], &made["Catalogue"], &first] {
            let offered = new_inside(&mut h, holder);
            assert!(!offered.iter().any(|(key, ..)| key == "component"), "{theme:?}: {offered:?}");
            tap(&mut h, Key::Escape);
            tap(&mut h, Key::Escape);
        }
    });
}

#[test]
fn a_new_element_takes_no_name_a_component_has() {
    let (mut h, made) = models_in(ThemeKind::Light, SIZE);
    let services = made["Services"].clone();
    component(&mut h, &services, "Class 1");
    for (how, wanted) in [(NEW, "Class 2"), ("workspace.explorer.add", "Class 3")] {
        if how == NEW {
            new_inside(&mut h, &services);
        } else {
            select(&mut h, &[&services]);
            press(&mut h, how);
        }
        press(&mut h, &format!("{how}.class"));
        assert_eq!(open_name(&h).expect("its name is open").1, wanted, "{how}: {:?}", h.state().explorer.notice);
        tap(&mut h, Key::Escape);
    }
}

#[test]
fn a_class_made_on_the_canvas_takes_no_name_a_component_has() {
    let (mut h, made) = models_in(ThemeKind::Light, SIZE);
    let (services, desk) = (made["Services"].clone(), made["Desk"].clone());
    for name in ["Class 1", "Class 3", "Class 5", "Class 7", "AssociationClass 1"] {
        component(&mut h, &services, name);
    }
    let d = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": services, "name": "Desks" }));
    let card = run(&mut h, "diagram.place", json!({ "diagram": d, "element": desk, "x": 80, "y": 60 }));
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
    h.run();
    let place = |h: &Window, x: f32, y: f32| rect_of(h, "workspace.canvas").min + egui::vec2(x, y);
    press(&mut h, "workspace.tools.classifier");
    let empty = place(&h, 560.0, 120.0);
    click(&mut h, empty);
    let named = |h: &mut Window| {
        let text = h.state().canvas.rename.as_ref().map(|r| r.text.clone());
        h.state_mut().canvas.rename = None;
        h.run();
        text.unwrap_or_else(|| panic!("its name is open: {:?}", h.state().canvas.notice))
    };
    assert_eq!(named(&mut h), "Class 2", "the Class tool");
    let card = format!("workspace.canvas.node.{card}");
    for (kind, (x, y), wanted) in [
        (uml_relate::Relate::Association, (560.0, 300.0), "Class 4"),
        (uml_relate::Relate::AssociationClass, (560.0, 480.0), "Class 6"),
        (uml_relate::Relate::Dependency, (200.0, 480.0), "Class 8"),
    ] {
        let (from, to) = (rect_of(&h, &card).center(), place(&h, x, y));
        relate_from(&mut h, kind, from, to);
        if kind == uml_relate::Relate::Dependency {
            press(&mut h, "workspace.canvas.dependency.create.class");
        }
        assert_eq!(named(&mut h), wanted, "{kind:?}");
    }
    let st = doc(&h);
    let classes = st.alive().filter(|o| st.class_of(*o).ok() == Some(u::ASSOCIATION_CLASS));
    assert!(classes.map(|o| archforge_core::name_of(st, o)).any(|name| name == "AssociationClass 2"));
}

#[test]
fn a_name_a_classifier_has_is_refused_in_models_and_in_properties() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        let services = made["Services"].clone();
        component(&mut h, &services, "Scanner");
        added(&mut h, &services, "Member");
        goal(&mut h, &services, "Lend a book");
        let f2 = |h: &mut Window, id: &str, name: &str| {
            select(h, &[id]);
            h.state_mut().explorer.focused = true;
            tap(h, Key::F2);
            key(h, Key::A, Modifiers::COMMAND);
            typed(h, name);
            tap(h, Key::Enter);
        };
        let empty = tr("A name can't be empty.");
        let clashes = [
            (&kiosk, "  ", empty.clone()),
            (&kiosk, "scanner", taken("a component", "Scanner")),
            (&kiosk, "DESK", taken("a class", "Desk")),
            (&kiosk, "catalogue", taken("an interface", "Catalogue")),
            (&kiosk, "Booking", taken("an association class", "Booking")),
            (&made["Loan"], "KIOSK", taken("a component", "Kiosk")),
            (&made["Catalogue"], "kiosk", taken("a component", "Kiosk")),
        ];
        let model = rows_now(&h);
        for (id, name, why) in &clashes {
            f2(&mut h, id, name);
            assert_eq!(open_name(&h), Some((id.to_string(), name.to_string(), Some(why.clone()))), "{theme:?}");
            read_out(&h, why, "workspace.explorer.rename.notice");
            tap(&mut h, Key::Escape);
            select(&mut h, &[id]);
            write(&mut h, NAME, name);
            assert_eq!(notice(&h).as_ref(), Some(why), "{theme:?}: in Properties");
            read_out(&h, why, NOTICE);
            assert_eq!(rows_now(&h), model, "{theme:?}: {name:?} changed nothing");
        }
        for name in ["Member", "Lend a book", "Rooms", "Drawer"] {
            for in_models in [true, false] {
                if in_models {
                    f2(&mut h, &kiosk, name);
                } else {
                    select(&mut h, &[&kiosk]);
                    write(&mut h, NAME, name);
                }
                assert_eq!((open_name(&h), notice(&h), read(&mut h, &kiosk)[1].as_str()), (None, None, name), "{theme:?}: another kind's");
                assert_eq!(undo_label(&h).as_deref(), Some("Rename component"), "{theme:?}");
                undo(&mut h);
                assert_eq!(rows_now(&h), model, "{theme:?}");
            }
        }
        f2(&mut h, &kiosk, "Terminal");
        assert_eq!(read(&mut reopened(&h), &kiosk)[1], "Terminal", "{theme:?}: opened again");
    });
}

#[test]
fn properties_shows_a_component_with_the_use_cases_it_owns_and_offers() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        select(&mut h, &[]);
        press(&mut h, &row(&kiosk));
        let shown = painted(&h);
        let texts = ["Kiosk", "Name", "Owner", "Description", "Owned use cases", "No owned use cases", "Use cases offered", "No use cases offered"];
        for text in texts {
            assert!(shown.iter().any(|t| t == text), "{theme:?}: {text} in {shown:?}");
        }
        assert_eq!(line(&h), [format!("Component · {SERVICES}")], "{theme:?}");
        for never in ["Attributes", "Operations", "Stereotypes", "Constraints", "Template", "Abstract", "Diagrams"] {
            assert!(!shown.iter().any(|t| t.contains(never)), "{theme:?}: {never}");
        }
        assert_eq!((said(&h, OWNER).unwrap().0, unnamed(&h)), (format!("Owner: {SERVICES}"), vec![]), "{theme:?}");
        let pay = goal(&mut h, &kiosk, "Pay a fine");
        let lend = goal(&mut h, &made["Services"], "Lend a book");
        let scan = goal(&mut h, &made["Desk"], "Scan");
        let again = goal(&mut h, &made["Shop"], "lend a BOOK");
        for goal in [&scan, &pay, &lend, &again] {
            offer(&mut h, goal, &kiosk);
        }
        let inner = goal(&mut h, &pay, "Show the sum");
        select(&mut h, &[&kiosk]);
        assert!(!painted_has(&h, "No owned use cases") && !painted_has(&h, "No use cases offered"), "{theme:?}: an agent changed them");
        let pays = format!("Pay a fine · {SERVICES} › Kiosk");
        assert_eq!(goal_rows(&h, OWNED), [pays.as_str()], "{theme:?}: not the use case inside one");
        let all = [&format!("Lend a book · {SERVICES}"), &format!("lend a BOOK · {SHOP}"), &pays, &format!("Scan · {SERVICES} › Desk")];
        assert_eq!(goal_rows(&h, OFFERED).iter().collect::<Vec<_>>(), all, "{theme:?}: by name");
        for (id, name, owner) in [(format!("{OWNED}.{pay}"), "Pay a fine", "Kiosk"), (format!("{OFFERED}.{scan}"), "Scan", "Desk")] {
            let place = rect_of(&h, &id);
            let row = texts_in(&h, place);
            assert_eq!(row.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), [name, owner], "{theme:?}");
            let boxes = text_boxes(&h).into_iter().filter(|(_, at)| place.contains_rect(*at)).collect::<Vec<_>>();
            let end = boxes.iter().find(|(t, _)| t == owner).expect("its owner").1.right();
            assert!((place.right() - end - 10.0).abs() < 1.0, "{theme:?}: {owner} at the right edge: {boxes:?} in {place:?}");
        }
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": scan, "name": "A scan" }));
        agent(&mut h, "uml.use-case.subject.remove", json!({ "use_case": again, "subject": kiosk }));
        agent(&mut h, "uml.use-case.move", json!({ "use_case": inner, "owner": kiosk }));
        select(&mut h, &[&kiosk]);
        assert_eq!(goal_rows(&h, OWNED), [pays.clone(), format!("Show the sum · {SERVICES} › Kiosk")], "{theme:?}");
        let now = [format!("A scan · {SERVICES} › Desk"), format!("Lend a book · {SERVICES}"), pays];
        assert_eq!(goal_rows(&h, OFFERED), now, "{theme:?}: the lists follow an agent");
        for (list, goal) in [(OWNED, &pay), (OFFERED, &scan)] {
            let id = format!("{list}.{goal}");
            h.event(egui::Event::PointerMoved(rect_of(&h, &id).center()));
            rest(&mut h);
            let whole = said(&h, &id).unwrap().0;
            assert!(painted(&h).contains(&whole), "{theme:?}: {whole} under the pointer: {:?}", painted(&h));
            press(&mut h, &id);
            assert_eq!(selection(&h), [at(doc(&h), goal)], "{theme:?}");
            assert!(ids(&h).contains(&row(goal)), "{theme:?}: its row shows");
            select(&mut h, &[&kiosk]);
        }
        focus(&mut h, DESCRIPTION);
        for id in [NAME.to_string(), OWNER.to_string(), format!("{OWNED}.{pay}"), format!("{OWNED}.{inner}"), format!("{OFFERED}.{scan}")] {
            tap(&mut h, Key::Tab);
            assert!(has_keyboard(&h, &id), "{theme:?}: {id}");
        }
        tap(&mut h, Key::Enter);
        assert_eq!(selection(&h), [at(doc(&h), &scan)], "{theme:?}: by the keyboard");
    });
}

#[test]
fn a_description_of_a_component_is_typed_and_an_agent_reads_it() {
    let (mut h, made, kiosk) = kiosk(ThemeKind::Light);
    let before = revision(&h);
    write(&mut h, DESCRIPTION, "Stands at the door.");
    assert_eq!((read(&mut h, &kiosk)[2].as_str(), revision(&h)), ("Stands at the door.", before + 1));
    agent(&mut h, "element.describe", json!({ "element": kiosk, "text": "Lends books\nat night." }));
    assert_eq!(archforge_ui_egui::testing::description_now(h.state(), at(doc(&h), &kiosk)), "Lends books\nat night.");
    agent(&mut h, "uml.component.move", json!({ "component": kiosk, "package": made["Shop"] }));
    let whole = [SHOP, "Kiosk", "Lends books\nat night."];
    assert_eq!(read(&mut h, &kiosk), whole);
    assert_eq!(read(&mut reopened(&h), &kiosk), whole);
    undo(&mut h);
    undo(&mut h);
    assert_eq!(read(&mut h, &kiosk), [SERVICES, "Kiosk", "Stands at the door."]);
}

#[test]
fn a_component_moves_by_its_owner_and_by_its_row() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        let pay = goal(&mut h, &kiosk, "Pay a fine");
        let lend = goal(&mut h, &made["Services"], "Lend a book");
        offer(&mut h, &lend, &kiosk);
        let access = run(&mut h, "uml.profile.add", json!({ "name": "Access", "package": made["Shop"] }));
        let member = added(&mut h, &made["Shop"], "Member");
        select(&mut h, &[&kiosk]);
        let before = revision(&h);
        pick(&mut h, SERVICES);
        assert_eq!((revision(&h), h.state().panels.menu), (before, None), "{theme:?}: it is there already");
        let model = rows_now(&h);
        pick(&mut h, SHOP);
        assert_eq!((home(&mut h, &kiosk).as_str(), revision(&h), undo_label(&h).as_deref()), (SHOP, before + 1, Some("Move component")), "{theme:?}");
        assert_eq!((selection(&h), notice(&h)), (vec![at(doc(&h), &kiosk)], None), "{theme:?}");
        assert_eq!(said(&h, OWNER).unwrap().0, format!("Owner: {SHOP}"), "{theme:?}");
        assert_eq!(goal_rows(&h, OWNED), [format!("Pay a fine · {SHOP} › Kiosk")], "{theme:?}");
        assert_eq!(goal_rows(&h, OFFERED), [format!("Lend a book · {SERVICES}")], "{theme:?}");
        assert!(ids(&h).contains(&row(&kiosk)) && under(&h, "Shop").iter().any(|(_, name)| name == "Kiosk"), "{theme:?}");
        undo(&mut h);
        assert_eq!(rows_now(&h), model, "{theme:?}: one step");
        select(&mut h, &[]);
        let mut dropped = |on: &str| {
            let before = rows_now(&h);
            let (from, to) = (place(&h, &kiosk), place(&h, on));
            drag(&mut h, from, to);
            assert_eq!(h.state().explorer.notice, None, "{theme:?}");
            (home(&mut h, &kiosk), rows_now(&h) != before)
        };
        let (services, shop) = (SERVICES.to_string(), SHOP.to_string());
        for on in [&made["Services"], &made["Desk"], &lend, &member, &access, &kiosk] {
            assert_eq!(dropped(on), (services.clone(), false), "{theme:?}: {on}");
        }
        assert_eq!(dropped(&made["Shop"]), (shop.clone(), true), "{theme:?}");
        for on in [&made["Shop"], &made["Shop.Desk"], &member, &access] {
            assert_eq!(dropped(on), (shop.clone(), false), "{theme:?}: {on}");
        }
        assert_eq!(dropped(&made["Rooms.Services"]), (format!("{SERVICES} › Rooms"), true), "{theme:?}: a class in another package");
        assert_eq!(goals(&mut h, &kiosk), ["Pay a fine"], "{theme:?}");
        assert!(doc(&h).is_alive(at(doc(&h), &pay)), "{theme:?}");
        assert_eq!(home(&mut reopened(&h), &kiosk), format!("{SERVICES} › Rooms"), "{theme:?}");
    });
}

#[test]
fn a_component_stays_where_its_name_is_taken() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        let theirs = agent(&mut h, "uml.data-type.add", json!({ "package": made["Shop"], "name": "KIOSK" }))["id"].clone();
        let why = taken("a data type", "KIOSK");
        let before = rows_now(&h);
        select(&mut h, &[&kiosk]);
        pick(&mut h, SHOP);
        assert_eq!((rows_now(&h) == before, notice(&h)), (true, Some(why.clone())), "{theme:?}");
        read_out(&h, &why, NOTICE);
        assert_eq!(said(&h, OWNER).unwrap().0, format!("Owner: {SERVICES}"), "{theme:?}");
        select(&mut h, &[]);
        let (from, to) = (place(&h, &kiosk), place(&h, &made["Shop"]));
        drag(&mut h, from, to);
        assert_eq!((rows_now(&h) == before, h.state().explorer.notice.clone()), (true, Some(why)), "{theme:?}: by its row");
        agent(&mut h, "element.remove", json!({ "ids": [theirs] }));
        component(&mut h, &made["Shop"], "Kiosk");
        let (from, to) = (place(&h, &made["Desk"]), place(&h, &made["Shop"]));
        drag(&mut h, from, to);
        assert_eq!(h.state().explorer.notice.clone(), Some(taken("a class", "Desk")), "{theme:?}");
        let till = agent(&mut h, "uml.class.add", json!({ "package": made["Rooms"], "name": "kiosk" }))["id"].as_str().unwrap().to_string();
        let (from, to) = (place(&h, &till), place(&h, &made["Shop"]));
        let before = rows_now(&h);
        drag(&mut h, from, to);
        assert_eq!(h.state().explorer.notice.clone(), Some(taken("a component", "Kiosk")), "{theme:?}: a class to a component's name");
        assert_eq!(rows_now(&h), before, "{theme:?}");
        let (st, shop) = (doc(&h), &made["Shop"]);
        let rows = uml_nesting::owner_rows(st, at(st, &till));
        let why = rows.iter().find(|r| r.id.to_string() == *shop).and_then(|r| r.why.as_ref());
        assert_eq!(why.map(|(short, _)| short.as_str()), Some("component Kiosk already holds that name"), "{theme:?}: in the list of owners");
    });
}

#[test]
fn a_components_owner_is_found_by_typing_and_its_list_closes_with_it() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk_in(theme, SMALL);
        for n in 0..40 {
            run(&mut h, "uml.package.add", json!({ "name": format!("Work package {n} Customer service and collections for Europe") }));
        }
        select(&mut h, &[&kiosk]);
        focus(&mut h, OWNER);
        tap(&mut h, Key::Enter);
        typed(&mut h, "package 39");
        let whole = "Commerce platform › Work package 39 Customer service and collections for Europe";
        assert_eq!(listed(&h, OWNER).into_iter().map(|(_, said)| said).collect::<Vec<_>>(), [whole], "{theme:?}");
        let list = rect_of(&h, &format!("{OWNER}.0"));
        assert!(h.ctx.content_rect().contains_rect(list) && painted_has(&h, whole), "{theme:?}: {list:?}");
        tap(&mut h, Key::Enter);
        assert_eq!((home(&mut h, &kiosk).as_str(), has_keyboard(&h, OWNER)), (whole, true), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert!(h.state().panels.menu.is_some(), "{theme:?}: open again");
        select(&mut h, &[&made["Desk"]]);
        assert!(h.state().panels.menu.is_none(), "{theme:?}: another element closes it");
        select(&mut h, &[&kiosk]);
        press(&mut h, OWNER);
        agent(&mut h, "element.remove", json!({ "ids": [kiosk] }));
        assert!(h.state().panels.menu.is_none() && !ids(&h).iter().any(|id| id.starts_with(OWNER)), "{theme:?}: gone");
    });
}

#[test]
fn a_component_is_only_read_in_an_older_version_and_during_a_hold() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        goal(&mut h, &kiosk, "Pay a fine");
        let lend = goal(&mut h, &made["Services"], "Lend a book");
        offer(&mut h, &lend, &kiosk);
        agent(&mut h, "element.describe", json!({ "element": kiosk, "text": "Stands at the door." }));
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let earlier = rows_now(&h);
        agent(&mut h, "uml.component.rename", json!({ "component": kiosk, "name": "Terminal" }));
        select(&mut h, &[&kiosk]);
        let only_read = |h: &mut Window, what: &str, name: &str| {
            let before = rows_now(h);
            let shown = painted(h);
            for text in [name, "Stands at the door.", "Owned use cases", "Pay a fine", "Use cases offered", "Lend a book"] {
                assert!(shown.iter().any(|t| t == text), "{theme:?}: {what}: {text} in {shown:?}");
            }
            assert_eq!(said(h, OWNER).unwrap().0, format!("Owner: {SERVICES}"), "{theme:?}: {what}");
            for id in [NAME, DESCRIPTION, OWNER] {
                let at = rect_of(h, id).center();
                click(h, at);
                assert!(!has_keyboard(h, id) && said(h, id).unwrap().1, "{theme:?}: {what}: {id}");
                assert!(h.state().panels.menu.is_none(), "{theme:?}: {what}");
                h.event(egui::Event::Text("x".into()));
                tap(h, Key::Enter);
            }
            assert_eq!(rows_now(h), before, "{theme:?}: {what}");
        };
        begin_hold(&mut h, "a version not read");
        only_read(&mut h, "held", "Terminal");
        end_hold(&mut h, &host, "a version not read");
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}");
        let root = h.state().widgets().iter().find_map(|w| w.id.strip_prefix("workspace.explorer.row.").map(str::to_string)).unwrap();
        for owner in [&root, &made["Services"], &made["Shop"], &kiosk] {
            h.state_mut().explorer.expanded.insert(Uuid::parse(owner).unwrap());
        }
        h.run();
        press(&mut h, &row(&kiosk));
        h.run_steps(3);
        only_read(&mut h, "older", "Kiosk");
        let before = rows_now(&h);
        let (from, to) = (place(&h, &kiosk), place(&h, &made["Shop"]));
        drag(&mut h, from, to);
        assert_eq!(rows_now(&h), before, "{theme:?}: its row stays in an older version");
        let on = place(&h, &kiosk);
        right_click(&mut h, on);
        assert!(!ids(&h).iter().any(|id| id.starts_with(NEW)), "{theme:?}: nothing is made in an older version");
    });
}

#[test]
fn a_long_list_of_use_cases_scrolls_to_its_last() {
    let (mut h, made, kiosk) = kiosk_in(ThemeKind::Light, SMALL);
    let long = "Hand a book back that another branch of the region has lent out";
    let all: Vec<String> = (0..30).map(|n| goal(&mut h, &kiosk, &format!("{long} {n:02}"))).collect();
    let other = goal(&mut h, &made["Desk"], &format!("{long} again"));
    for goal in all.iter().chain([&other]) {
        offer(&mut h, goal, &kiosk);
    }
    select(&mut h, &[&kiosk]);
    let panel = rect_of(&h, NAME);
    for (list, goal) in [(OWNED, &all[29]), (OFFERED, &all[29]), (OFFERED, &other)] {
        let id = format!("{list}.{goal}");
        reached_in_properties(&mut h, &id);
        let at = rect_of(&h, &id);
        assert!(at.left() >= panel.left() - 1.0 && at.right() <= panel.right() + 1.0, "{at:?} in {panel:?}");
        let row = texts_in(&h, at);
        assert!(matches!(&row[..], [(name, _), _] if name.starts_with("Hand a book") && cut_short(&h).contains(name)), "{row:?}");
        press(&mut h, &id);
        assert_eq!(selection(&h), [super::use_case_contexts::at(doc(&h), goal)]);
        select(&mut h, &[&kiosk]);
    }
}

#[test]
fn a_use_case_is_made_in_a_component_and_moves_in_and_out() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        let offered = new_inside(&mut h, &kiosk);
        assert_eq!(offered, [("use-case".to_string(), true, String::new())], "{theme:?}: a use case only");
        press(&mut h, &format!("{NEW}.use-case"));
        assert_eq!(open_name(&h).expect("its name is open").1, "Use case 1", "{theme:?}");
        typed(&mut h, "Pay a fine");
        tap(&mut h, Key::Enter);
        assert_eq!(goals(&mut h, &kiosk), ["Pay a fine"], "{theme:?}");
        assert_eq!(under(&h, "Kiosk"), [(1, "Pay a fine".to_string())], "{theme:?}: its row opened");
        let lend = goal(&mut h, &made["Services"], "Lend a book");
        let home = |h: &Window| path_of(h, &lend);
        select(&mut h, &[&lend]);
        propose(&mut h, super::move_use_case::IN_PROPERTIES, &kiosk);
        assert_eq!(super::move_use_case::proposed(&h), format!("{SERVICES} › Kiosk · Component"), "{theme:?}");
        press(&mut h, MOVE);
        assert_eq!(home(&h), format!("{SERVICES} › Kiosk › Lend a book"), "{theme:?}");
        let st = doc(&h);
        let held = st.list(at(st, &kiosk), u::classifier::OWNED_USE_CASE).unwrap().len();
        assert_eq!((held, st.list(at(st, &kiosk), u::component::PACKAGED_ELEMENT).unwrap().len()), (2, 0), "{theme:?}");
        let (from, to) = (place(&h, &lend), place(&h, &made["Shop"]));
        drag(&mut h, from, to);
        press(&mut h, MOVE);
        assert_eq!(home(&h), format!("{SHOP} › Lend a book"), "{theme:?}: out again by its row");
        let (from, to) = (place(&h, &lend), place(&h, &kiosk));
        drag(&mut h, from, to);
        press(&mut h, MOVE);
        assert_eq!(home(&h), format!("{SERVICES} › Kiosk › Lend a book"), "{theme:?}: in by its row");
        for _ in 0..3 {
            undo(&mut h);
        }
        assert_eq!((home(&h), goals(&mut h, &kiosk)), (format!("{SERVICES} › Lend a book"), vec!["Pay a fine".to_string()]), "{theme:?}");
    });
}

#[test]
fn a_use_case_a_component_offers_names_it_among_its_subjects() {
    let (mut h, made, kiosk) = kiosk(ThemeKind::Light);
    let lend = goal(&mut h, &made["Services"], "Lend a book");
    offer(&mut h, &lend, &kiosk);
    select(&mut h, &[&lend]);
    let id = format!("workspace.properties.use-case.subject.{kiosk}");
    assert_eq!(said(&h, &id).unwrap().0, format!("Kiosk · Component · {SERVICES}"));
    press(&mut h, &id);
    assert_eq!((selection(&h), ids(&h).contains(&row(&kiosk))), (vec![at(doc(&h), &kiosk)], true), "its row shows");
    assert_eq!(goal_rows(&h, OFFERED), [format!("Lend a book · {SERVICES}")]);
}

#[test]
fn a_use_case_diagram_is_of_a_component_wherever_it_goes() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        to_details(&mut h);
        assert_eq!(field(&h), "Kiosk · Component", "{theme:?}: the one selected");
        press(&mut h, OF);
        let wanted = format!("{SERVICES} › Kiosk · Component");
        assert!(owner_rows(&h).iter().any(|(_, said)| *said == wanted), "{theme:?}: {:?}", owner_rows(&h));
        tap(&mut h, Key::Escape);
        press(&mut h, CREATE);
        let d = h.state().canvas.active.expect("it opens").to_string();
        let context = |h: &mut Window| {
            select(h, &[&d]);
            said(h, "workspace.properties.context").map(|(said, ..)| said).unwrap_or_default()
        };
        assert!(context(&mut h).ends_with(&wanted), "{theme:?}: {}", context(&mut h));
        press(&mut h, "workspace.explorers.diagrams");
        assert!(ids(&h).contains(&format!("workspace.diagrams.row.{d}")), "{theme:?}");
        agent(&mut h, "uml.component.rename", json!({ "component": kiosk, "name": "Terminal" }));
        agent(&mut h, "uml.component.move", json!({ "component": kiosk, "package": made["Shop"] }));
        let moved = format!("{SHOP} › Terminal · Component");
        let mut again = reopened(&h);
        for h in [&mut h, &mut again] {
            assert!(context(h).ends_with(&moved), "{theme:?}: {}", context(h));
            let shown = "workspace.properties.context.show";
            press(h, shown);
            assert!(ids(h).contains(&row(&kiosk)), "{theme:?}: shown in Models");
        }
    });
}

#[test]
fn no_list_of_types_classifiers_or_ends_offers_a_component() {
    let (mut h, made, kiosk) = kiosk(ThemeKind::Light);
    let services = made["Services"].clone();
    let object = run(&mut h, "uml.object.add", json!({ "package": services, "name": "ada" }));
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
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
        assert!(!shown.iter().any(|t| t.contains("Kiosk")), "{what}: {shown:?}");
        h.state_mut().panels.menu = None;
        let uml = uml_of_mut(h.state_mut());
        (uml.member, uml.constraint) = (None, None);
        h.run();
    }
    let st = doc(&h);
    let (desk, kiosk) = (at(st, &made["Desk"]), at(st, &kiosk));
    assert!(uml_panel::type_choices(st, Some(desk)).iter().all(|(name, _)| name != "Kiosk"));
    assert!(uml_nesting::owner_rows(st, desk).iter().all(|r| r.owner != kiosk), "no owner of a class");
    let d = run(&mut h, "diagram.add", json!({ "kind": u::STRUCTURE_DIAGRAM, "element": services, "name": "Desks" }));
    run(&mut h, "diagram.place", json!({ "diagram": d, "element": made["Desk"], "x": 80, "y": 80 }));
    archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
    h.run();
    let desk = Uuid::parse(&made["Desk"]).unwrap();
    assert!(archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_inline::open(cx, desk, uml_panel::MemberKind::Attribute, None)));
    h.run();
    let line = uml_of_mut(h.state_mut()).inline.as_mut().unwrap();
    (line.edit.name, line.ty) = ("holder".into(), "Kiosk".into());
    let before = revision(&h);
    tap(&mut h, Key::Enter);
    assert!(uml_of(h.state()).inline.as_ref().is_some_and(|line| line.refused.is_some()), "no type of that name");
    assert_eq!(revision(&h), before);
}

#[test]
fn the_skills_panel_says_that_a_component_carries_none() {
    let (mut h, _, kiosk) = kiosk(ThemeKind::Light);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Skills);
    h.run();
    for text in ["Kiosk", "On this component · 0", "Components carry no skills"] {
        assert!(painted_has(&h, text), "{text} in {:?}", painted(&h));
    }
    assert!(!ids(&h).iter().any(|id| id == "workspace.skills.add"));
    let added = h.state_mut().session.as_mut().unwrap().execute("skill.add", &json!({ "subject": kiosk, "name": "Probe", "body": "x" }));
    let why = added.map(|_| ()).map_err(|e| e.to_string());
    assert!(why.as_ref().is_err_and(|e| e.contains("a skill cannot sit on Component")), "{why:?}");
}

#[test]
fn a_component_dropped_on_a_diagram_is_refused_aloud() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        let schema = run(&mut h, "er.schema.add", json!({ "name": "shop" }));
        let kinds = [
            (u::STRUCTURE_DIAGRAM, &made["Services"]),
            (u::USE_CASE_DIAGRAM, &made["Services"]),
            (u::USE_CASE_DIAGRAM, &kiosk),
            (archforge_er::DIAGRAM_KIND, &schema),
        ];
        for (n, (kind, of)) in kinds.into_iter().enumerate() {
            let d = run(&mut h, "diagram.add", json!({ "kind": kind, "element": of, "name": format!("Drawn {n}") }));
            archforge_ui_egui::canvas::open(h.state_mut(), Uuid::parse(&d).unwrap());
            h.run_steps(3);
            let before = rows_now(&h);
            let (from, to) = (place(&h, &kiosk), rect_of(&h, "workspace.canvas").center());
            drag(&mut h, from, to);
            let says = "A diagram of this kind does not show Kiosk.";
            assert_eq!((h.state().canvas.notice.as_deref(), rows_now(&h) == before), (Some(says), true), "{theme:?}: {kind}");
            assert!(painted_has(&h, says), "{theme:?}: {kind}: on the canvas");
        }
    });
}

#[test]
fn the_question_before_a_component_goes_names_its_use_cases_and_diagrams() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk(theme);
        let pay = goal(&mut h, &kiosk, "Pay a fine");
        goal(&mut h, &pay, "Show the sum");
        let lend = goal(&mut h, &made["Services"], "Lend a book");
        offer(&mut h, &lend, &kiosk);
        let diagram =
            |h: &mut Window, of: &str, name: &str| run(h, "diagram.add", json!({ "kind": u::USE_CASE_DIAGRAM, "element": of, "name": name }));
        diagram(&mut h, &kiosk, "At the kiosk");
        let at_home = diagram(&mut h, &made["Services"], "At home");
        for goal in [&pay, &lend] {
            run(&mut h, "diagram.place", json!({ "diagram": at_home, "element": goal, "x": 80, "y": 80 }));
        }
        let before = rows_now(&h);
        let lines = asked(&mut h, &kiosk, None).expect("a question");
        for line in ["2 use cases go with it: Kiosk::Pay a fine, Kiosk::Pay a fine::Show the sum.", "1 use case diagram goes with it: At the kiosk."]
        {
            assert!(lines.contains(&line.to_string()), "{theme:?}: {line} in {lines:?}");
        }
        press(&mut h, "workspace.explorer.delete.cancel");
        assert_eq!(rows_now(&h), before, "{theme:?}: cancelled");
        asked(&mut h, &kiosk, None).expect("a question");
        press(&mut h, "workspace.explorer.delete.confirm");
        assert_eq!((goals(&mut h, &made["Services"]), names(&mut h, &made["Services"])), (vec!["Lend a book".to_string()], vec![]), "{theme:?}");
        let shown = agent(&mut h, "diagram.get", json!({ "diagram": at_home }))["nodes"].as_array().unwrap().len();
        assert_eq!(shown, 1, "{theme:?}: the figure of a use case it owned went too");
        let after = rows_now(&h);
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: one Undo brings all back");
        redo(&mut h);
        assert_eq!(rows_now(&h), after, "{theme:?}");
        let scanner = component(&mut h, &made["Services"], "Scanner");
        assert_eq!(asked(&mut h, &scanner, None), None, "{theme:?}: one that holds nothing goes without a question");
        assert!(!ids(&h).contains(&row(&scanner)), "{theme:?}");
    });
}

#[test]
fn a_package_hands_its_components_up() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let package = run(&mut h, "uml.package.add", json!({ "name": "Halls", "parent": made["Services"] }));
        let kiosk = component(&mut h, &package, "Kiosk");
        goal(&mut h, &kiosk, "Pay a fine");
        let above = agent(&mut h, "uml.class.add", json!({ "package": made["Services"], "name": "KIOSK" }))["id"].clone();
        let before = rows_now(&h);
        delete_in_models(&mut h, Uuid::parse(&package).unwrap());
        let said = h.state().explorer.notice.clone().unwrap_or_default();
        assert!(said.contains("a class named KIOSK already"), "{theme:?}: {said}");
        assert_eq!(rows_now(&h), before, "{theme:?}");
        agent(&mut h, "element.remove", json!({ "ids": [above] }));
        if let Some(lines) = asked(&mut h, &package, None) {
            assert!(!lines.concat().contains("with it"), "{theme:?}: {lines:?}");
            press(&mut h, "workspace.explorer.delete.confirm");
        }
        assert_eq!((home(&mut h, &kiosk).as_str(), goals(&mut h, &kiosk)), (SERVICES, vec!["Pay a fine".to_string()]), "{theme:?}");
    });
}

#[test]
fn the_search_and_the_filter_find_a_component() {
    in_both_appearances(|theme| {
        let (mut h, made, kiosk) = kiosk_in(theme, SMALL);
        let other = component(&mut h, &made["Rooms"], "Kiosk");
        goal(&mut h, &kiosk, "Pay a fine");
        let found = |path: &str| ("Kiosk".to_string(), format!("Component · {path}"));
        let inside = ("Pay a fine".to_string(), format!("Use case · {SERVICES} › Kiosk"));
        assert_eq!(search_found(&h, "kiosk"), [found(SERVICES), found(&format!("{SERVICES} › Rooms")), inside], "{theme:?}");
        assert_eq!(search_found(&h, "component rooms"), [found(&format!("{SERVICES} › Rooms"))], "{theme:?}: by its kind and path");
        for (downs, id) in [&kiosk, &other].into_iter().enumerate() {
            select(&mut h, &[]);
            h.state_mut().explorer.expanded.clear();
            h.run();
            assert!(!ids(&h).contains(&row(id)), "{theme:?}: hidden");
            archforge_ui_egui::testing::open_home_search(h.state_mut(), "kiosk");
            h.run();
            (0..downs).for_each(|_| tap(&mut h, Key::ArrowDown));
            tap(&mut h, Key::Enter);
            assert_eq!(selection(&h), [at(doc(&h), id)], "{theme:?}");
            assert!(ids(&h).contains(&row(id)), "{theme:?}: its row shows");
        }
        for (filter, wanted) in [
            ("kiosk", vec!["Commerce platform", "Services", "Rooms", "Kiosk", "Kiosk"]),
            ("fine", vec!["Commerce platform", "Services", "Kiosk", "Pay a fine"]),
        ] {
            h.state_mut().explorer.filter = filter.into();
            h.run();
            let rows = models_rows(notation_uis(h.state()), doc(&h), &h.state().explorer);
            assert_eq!(rows.into_iter().map(|r| r.label).collect::<Vec<_>>(), wanted, "{theme:?}: {filter}");
        }
    });
}

#[test]
fn a_component_is_whole_in_every_language() {
    let mut words = std::collections::BTreeSet::new();
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let (mut h, made, kiosk) = kiosk_in(ThemeKind::Light, SMALL);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        h.state_mut().state.language = lang.code.into();
        h.run();
        new_inside(&mut h, &made["Services"]);
        let word = tr("Component");
        assert!(painted_has(&h, &word) && !cut_short(&h).contains(&word), "{}: {word}", lang.code);
        tap(&mut h, Key::Escape);
        tap(&mut h, Key::Escape);
        select(&mut h, &[&kiosk]);
        write(&mut h, NAME, "desk");
        let refused = taken("a class", "Desk");
        let texts = ["Owned use cases", "No owned use cases", "Use cases offered", "No use cases offered"].map(tr);
        let (shown, cut) = (painted(&h), cut_short(&h));
        assert!(line_in(&shown, &word), "{}: {shown:?}", lang.code);
        for text in texts.iter().chain([&refused]) {
            let flat = |t: &str| t.replace(char::is_whitespace, "");
            assert!(flat(&shown.concat()).contains(&flat(text)) && !cut.contains(text), "{}: {text} in {shown:?}, cut: {cut:?}", lang.code);
        }
        write(&mut h, NAME, "Loan");
        select(&mut h, &[&made["Loan"]]);
        write(&mut h, NAME, "kiosk");
        let refused = taken("a component", "Kiosk");
        assert_eq!(notice(&h).as_ref(), Some(&refused), "{}", lang.code);
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{}", lang.code);
        words.insert((texts, refused));
    }
    archforge_ui_egui::i18n::set_language("en");
    assert_eq!(words.len(), archforge_ui_egui::i18n::LANGUAGES.len(), "each its own: {words:?}");
}

fn line_in(shown: &[String], word: &str) -> bool {
    shown.iter().any(|t| t.starts_with(&format!("{word} · ")))
}

#[test]
#[ignore = "a measurement, in release"]
fn a_component_with_200_use_cases_draws_within_one_screen_refresh() {
    let (mut h, _, _) = super::use_case_contexts::elements_10_000();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    let package = run(&mut h, "uml.package.add", json!({ "name": "Kiosks" }));
    let kiosk = component(&mut h, &package, "Kiosk");
    for n in 0..200 {
        let goal = goal(&mut h, &kiosk, &format!("Goal {n:03}"));
        offer(&mut h, &goal, &kiosk);
    }
    select(&mut h, &[&kiosk]);
    assert!(goal_rows(&h, OWNED).len() + goal_rows(&h, OFFERED).len() > 10);
    let mut times: Vec<f64> = (0..120).map(|_| super::use_case_contexts::slowest(&mut h)).collect();
    times.sort_by(f64::total_cmp);
    let judged = times[times.len() * 95 / 100];
    let build = if cfg!(debug_assertions) { "debug" } else { "release" };
    println!("A COMPONENT WITH 200 USE CASES ({build}), 10,000 elements: median {:.3} ms, judged {judged:.3} ms, the bar is 16 ms", times[60]);
    assert!(judged <= 16.0, "{judged:.3} ms, longer than one screen refresh");
}
