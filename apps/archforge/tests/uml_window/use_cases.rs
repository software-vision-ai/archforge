use super::actor_properties::{begin_hold, end_hold, focus};
use super::actors::{agent, row};
use super::effective::cut_short;
use super::models::search_found;
use super::toolbars::press;
use super::use_case_contexts::{SIZE, asked, at, doc, library, put, run, select, tap, typed, undo, with_store};
use super::*;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::i18n::{fmt, tr, tr_ctx};
use archforge_ui_egui::testing::{models_rows, notation_uis, said, unnamed};
use archforge_uml as u;
use egui::{Key, Modifiers};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

pub(super) const NEW: &str = "workspace.explorer.contextMenu.newInside";
const NOTICE: &str = "workspace.explorer.rename.notice";
const NAME: &str = "workspace.properties.name";
const DESCRIPTION: &str = "workspace.properties.description";
const OWNER: &str = "workspace.properties.use-case.owner";
const SUBJECT: &str = "workspace.properties.use-case.subject";
const SMALL: egui::Vec2 = egui::vec2(1280.0, 800.0);

pub(super) type Made = BTreeMap<&'static str, String>;

pub(super) fn models_in(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, Made) {
    let (mut h, made) = library(theme, size);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().state.show_panel(Panel::Properties);
    h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&made["Services"]).unwrap());
    h.run();
    (h, made)
}

pub(super) fn goal(h: &mut Harness<'static, Shell>, owner: &str, name: &str) -> String {
    agent(h, "uml.use-case.add", json!({ "owner": owner, "name": name }))["id"].as_str().unwrap().to_string()
}

pub(super) fn goals(h: &mut Harness<'static, Shell>, owner: &str) -> Vec<String> {
    let all = agent(h, "uml.use-case.list", json!({ "owner": owner }));
    all["use_cases"].as_array().unwrap().iter().map(|g| g["name"].as_str().unwrap().to_string()).collect()
}

fn tree(h: &Harness<'static, Shell>) -> Vec<(u8, String)> {
    models_rows(notation_uis(h.state()), doc(h), &h.state().explorer).into_iter().map(|r| (r.depth, r.label)).collect()
}

pub(super) fn under(h: &Harness<'static, Shell>, owner: &str) -> Vec<(u8, String)> {
    let rows = tree(h);
    let start = rows.iter().position(|(_, name)| name == owner).unwrap_or_else(|| panic!("{owner} in {rows:?}"));
    let depth = rows[start].0;
    rows[start + 1..].iter().take_while(|(d, _)| *d > depth).map(|(d, name)| (d - depth, name.clone())).collect()
}

pub(super) fn open_name(h: &Harness<'static, Shell>) -> Option<(String, String, Option<String>)> {
    h.state().explorer.rename.as_ref().map(|r| (r.target.to_string(), r.text.clone(), r.refused.clone()))
}

pub(super) fn undo_label(h: &Harness<'static, Shell>) -> Option<String> {
    h.state().session.as_ref().unwrap().undo_label().map(str::to_string)
}

pub(super) fn new_inside(h: &mut Harness<'static, Shell>, id: &str) -> Vec<(String, bool, String)> {
    let place = rect_of(h, &row(id)).center();
    right_click(h, place);
    press(h, NEW);
    let rows = ids(h).into_iter().filter(|id| id.starts_with(&format!("{NEW}.")));
    rows.map(|id| {
        let (_, off, why) = said(h, &id).unwrap();
        (id[NEW.len() + 1..].to_string(), !off, why)
    })
    .collect()
}

fn room_under_the_last_row(h: &Harness<'static, Shell>) -> f32 {
    let rows = ids(h).into_iter().filter(|id| id.starts_with(&format!("{NEW}."))).map(|id| rect_of(h, &id));
    let last = rows.max_by(|a, b| a.bottom().total_cmp(&b.bottom())).expect("a row");
    let lists =
        rect_shapes(h).into_iter().map(|(rect, ..)| rect).filter(|rect| rect.contains_rect(last) && rect.x_range() == last.x_range().expand(4.0));
    lists.map(|rect| rect.bottom()).min_by(f32::total_cmp).expect("the list") - last.bottom()
}

fn inks(h: &Harness<'static, Shell>) -> Vec<(String, egui::Rect)> {
    let texts = h.output().shapes.iter().filter_map(|clipped| match &clipped.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.galley.mesh_bounds.translate(t.pos.to_vec2()))),
        _ => None,
    });
    texts.collect()
}

pub(super) fn write(h: &mut Harness<'static, Shell>, id: &str, text: &str) {
    press(h, id);
    key(h, Key::A, Modifiers::COMMAND);
    tap(h, Key::Backspace);
    typed(h, text);
    tap(h, Key::Enter);
}

pub(super) fn has_keyboard(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(id)))
}

fn kind_line(h: &Harness<'static, Shell>, path: &str) -> bool {
    let start = format!("{} · ", tr("Use case"));
    painted(h).iter().any(|t| {
        let way = t.strip_prefix(&start);
        way.is_some_and(|way| way == path || way.strip_prefix('…').is_some_and(|end| end.contains('›') && path.ends_with(end)))
    })
}

fn steps(depths: &[(u8, &str)]) -> Vec<(u8, String)> {
    depths.iter().map(|(d, name)| (*d, name.to_string())).collect()
}

#[test]
fn a_use_case_shows_once_under_its_owner_at_any_depth() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let services = made["Services"].clone();
        let member = run(&mut h, "uml.actor.add", json!({ "package": services, "name": "Member" }));
        let lend = goal(&mut h, &services, "Lend a book");
        assert!(ids(&h).contains(&row(&lend)), "{theme:?}: one an agent adds shows at once");
        let scan = goal(&mut h, &made["Desk"], "Scan the book");
        let read = goal(&mut h, &scan, "Read the code");
        let ask = goal(&mut h, &member, "Ask");
        agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": made["Shop.Desk"] }));
        for id in [&scan, &read, &ask] {
            assert!(ids(&h).contains(&row(id)), "{theme:?}: its owners opened");
        }
        let services_rows = under(&h, "Services");
        let member_at = services_rows.iter().position(|(_, name)| name == "Member").unwrap();
        let wanted =
            [(1, "Member"), (2, "Ask"), (1, "Lend a book"), (1, "Desk"), (2, "Scan the book"), (3, "Read the code"), (2, "Drawer"), (2, "number")];
        assert_eq!(services_rows[member_at..][..wanted.len()], steps(&wanted), "{theme:?}");
        assert_eq!(services_rows[0], (1, "Rooms".into()), "{theme:?}: packages first");
        let rows = models_rows(notation_uis(h.state()), doc(&h), &h.state().explorer);
        for (id, name) in [(&lend, "Lend a book"), (&scan, "Scan the book"), (&read, "Read the code"), (&ask, "Ask")] {
            let of: Vec<_> = rows.iter().filter(|r| r.label == name).collect();
            let [one] = of[..] else { panic!("{theme:?}: {name} once, not {}", of.len()) };
            assert_eq!((one.id.to_string(), one.kind, one.draggable), (id.clone(), "use-case", true), "{theme:?}: {name}");
            assert_eq!(said(&h, &row(id)).unwrap().0, name, "{theme:?}");
        }
        let icon = |name: &str| rows.iter().find(|r| r.label == name).unwrap().icon;
        assert!(["Member", "Desk", "Rooms"].iter().all(|other| !std::ptr::eq(icon(other), icon("Lend a book"))), "{theme:?}: its own icon");
        press(&mut h, "workspace.explorer.fold-all");
        assert!(![&lend, &scan, &read, &ask].iter().any(|id| ids(&h).contains(&row(id))), "{theme:?}: Collapse all");
        press(&mut h, "workspace.explorer.fold-all");
        assert!([&lend, &scan, &read, &ask].iter().all(|id| ids(&h).contains(&row(id))), "{theme:?}: Expand all");
    });
}

#[test]
fn an_owner_of_use_cases_alone_opens_and_folds() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let package = run(&mut h, "uml.package.add", json!({ "name": "Goals", "parent": made["Services"] }));
        let kinds = run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }));
        let empty = |h: &Harness<'static, Shell>, id: &str| {
            let rows = models_rows(notation_uis(h.state()), doc(h), &h.state().explorer);
            rows.into_iter().find(|r| r.id.to_string() == id).map(|r| !r.expandable).unwrap()
        };
        assert_eq!([empty(&h, &package), empty(&h, &kinds)], [true, true], "{theme:?}");
        for owner in [&package, &kinds] {
            let made = goal(&mut h, owner, "Lend a book");
            assert!(!empty(&h, owner), "{theme:?}");
            assert!(ids(&h).contains(&row(&made)), "{theme:?}");
            select(&mut h, &[owner]);
            h.state_mut().explorer.focused = true;
            tap(&mut h, Key::ArrowLeft);
            assert!(!ids(&h).contains(&row(&made)), "{theme:?}: folded by the keyboard");
            tap(&mut h, Key::ArrowRight);
            assert!(ids(&h).contains(&row(&made)), "{theme:?}: opened by the keyboard");
        }
    });
}

#[test]
fn a_use_case_is_made_inside_every_element_that_may_own_one() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let services = made["Services"].clone();
        let add = |h: &mut Harness<'static, Shell>, cmd: &str, name: &str| run(h, cmd, json!({ "package": services, "name": name }));
        let kinds = add(&mut h, "uml.enumeration.add", "Kinds");
        let period = add(&mut h, "uml.data-type.add", "Period");
        let isbn = add(&mut h, "uml.primitive-type.add", "Isbn");
        let member = add(&mut h, "uml.actor.add", "Member");
        let lend = goal(&mut h, &services, "Lend a book");
        let nests =
            |name: &str, kind: &str| format!("{name} is {kind}, which owns no classifiers: only a class, an interface or an association class does.");
        let opened = h.state().explorer.expanded.clone();
        for (owner, refused) in [
            (&made["Desk"], None),
            (&made["Catalogue"], None),
            (&made["Booking"], None),
            (&kinds, Some(nests("Kinds", "an enumeration"))),
            (&period, Some(nests("Period", "a data type"))),
            (&isbn, Some(nests("Isbn", "a primitive type"))),
            (&member, Some(String::new())),
            (&lend, Some(String::new())),
        ] {
            h.state_mut().explorer.expanded = opened.clone();
            h.run();
            let offered = new_inside(&mut h, owner);
            let row_of = |key: &str, live: bool, why: &str| (key.to_string(), live, why.to_string());
            let four = ["class", "interface", "enumeration", "data-type"];
            let wanted: Vec<_> = match &refused {
                None => {
                    let kinds = four.into_iter().chain(["use-case"]).map(|key| row_of(key, true, ""));
                    kinds.chain([row_of("package", false, "not inside a class")]).collect()
                }
                Some(why) if why.is_empty() => vec![row_of("use-case", true, "")],
                Some(why) => [row_of("use-case", true, "")].into_iter().chain(four.map(|key| row_of(key, false, why))).collect(),
            };
            assert_eq!(offered, wanted, "{theme:?}");
            assert_eq!(room_under_the_last_row(&h), 4.0, "{theme:?}: no line without a row under it");
            let before = revision(&h);
            press(&mut h, &format!("{NEW}.use-case"));
            assert_eq!((revision(&h), undo_label(&h).as_deref()), (before + 1, Some("Add use case")), "{theme:?}: one step");
            let (first, name, refused) = open_name(&h).expect("its name is open");
            assert_eq!((name.as_str(), refused), ("Use case 1", None), "{theme:?}");
            tap(&mut h, Key::Escape);
            assert_eq!((open_name(&h), goals(&mut h, owner)), (None, vec!["Use case 1".to_string()]), "{theme:?}: Escape keeps it");
            assert!(ids(&h).contains(&row(&first)), "{theme:?}: its owner opened");
            select(&mut h, &[owner]);
            h.state_mut().explorer.focused = true;
            key(&mut h, Key::F10, Modifiers::SHIFT);
            tap(&mut h, Key::Enter);
            for _ in 0..6 {
                if archforge_ui_egui::testing::said(&h, &format!("{NEW}.use-case")).is_some() && marked_use_case(&h) {
                    break;
                }
                tap(&mut h, Key::ArrowDown);
            }
            tap(&mut h, Key::Enter);
            assert_eq!(open_name(&h).expect("made by the keyboard").1, "Use case 2", "{theme:?}: the next free number");
            typed(&mut h, "Renew a loan");
            tap(&mut h, Key::Enter);
            assert_eq!(goals(&mut h, owner), ["Use case 1", "Renew a loan"], "{theme:?}: typing replaces the name");
        }
    });
}

fn marked_use_case(h: &Harness<'static, Shell>) -> bool {
    let tint: egui::Color32 = archforge_ui_egui::ux::palette(h.state().state.theme.is_dark()).accent_tint.into();
    let at = rect_of(h, &format!("{NEW}.use-case"));
    rect_shapes(h).iter().any(|(rect, fill, _)| *rect == at && *fill == tint)
}

#[test]
fn a_kind_that_nests_nothing_leaves_a_refused_row_off() {
    let (mut h, made) = models_in(ThemeKind::Light, SIZE);
    let kinds = run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }));
    new_inside(&mut h, &kinds);
    let before = rows_now(&h);
    press(&mut h, &format!("{NEW}.class"));
    assert_eq!((rows_now(&h), open_name(&h)), (before, None));
}

#[test]
fn a_use_case_is_made_in_a_package_by_new_and_by_the_plus() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let services = made["Services"].clone();
        let offered: Vec<String> = new_inside(&mut h, &services).into_iter().map(|(key, ..)| key).collect();
        let at = offered.iter().position(|key| key == "use-case").expect("offered");
        assert_eq!(offered[at - 1..=at + 1], ["actor", "use-case", "object"], "{theme:?}");
        press(&mut h, &format!("{NEW}.use-case"));
        assert_eq!(open_name(&h).expect("its name is open").1, "Use case 1", "{theme:?}");
        tap(&mut h, Key::Escape);
        for selected in [&services, &made["Drawer"]] {
            select(&mut h, &[selected]);
            press(&mut h, "workspace.explorer.add");
            press(&mut h, "workspace.explorer.add.use-case");
            assert!(open_name(&h).is_some(), "{theme:?}");
            tap(&mut h, Key::Escape);
        }
        assert_eq!(goals(&mut h, &services), ["Use case 1", "Use case 2", "Use case 3"], "{theme:?}: the package that holds what is selected");
    });
}

#[test]
fn a_name_refused_keeps_its_field_open_and_one_shared_with_another_kind_is_taken() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let desk = made["Desk"].clone();
        goal(&mut h, &desk, "Lend a book");
        let renew = goal(&mut h, &desk, "Renew a loan");
        goal(&mut h, &made["Services"], "Return a book");
        for (name, why) in [("   ", "A name can't be empty."), ("LEND A BOOK", "There is a use case named Lend a book already.")] {
            select(&mut h, &[&renew]);
            h.state_mut().explorer.focused = true;
            tap(&mut h, Key::F2);
            key(&mut h, Key::A, Modifiers::COMMAND);
            typed(&mut h, name);
            tap(&mut h, Key::Enter);
            assert_eq!(open_name(&h), Some((renew.clone(), name.to_string(), Some(why.to_string()))), "{theme:?}");
            read_out(&h, why, NOTICE);
            let inks = inks(&h);
            let refusal = inks.iter().find(|(text, _)| text == why).expect("the refusal is drawn").1;
            let under: Vec<_> = inks.iter().filter(|(text, ink)| text != why && ink.intersects(refusal)).collect();
            assert!(under.is_empty(), "{theme:?}: {why} lies over {under:?}");
            assert_eq!(goals(&mut h, &desk), ["Lend a book", "Renew a loan"], "{theme:?}");
            tap(&mut h, Key::Escape);
            write(&mut h, NAME, name);
            assert_eq!(goals(&mut h, &desk), ["Lend a book", "Renew a loan"], "{theme:?}: in Properties");
            let said = h.state().panels.notice.clone().unwrap_or_default();
            assert!(said.contains(why), "{theme:?}: {said}");
            read_out(&h, &said, "workspace.properties.notice");
        }
        for name in ["Drawer", "Return a book", "number"] {
            write(&mut h, NAME, name);
            assert_eq!(goals(&mut h, &desk), ["Lend a book", name], "{theme:?}: another kind's name or another owner's");
        }
    });
}

#[test]
fn properties_shows_the_owner_and_the_subjects_of_a_use_case() {
    in_both_appearances(|theme| {
        let (h, made) = models_in(theme, SIZE);
        let mut owners = Vec::new();
        let mut h = with_store(&h, theme, SIZE, |st| {
            let kinds = [(u::COMPONENT, "Kiosk"), (u::ACTIVITY, "Sort returns"), (u::INTERACTION, "Greeting"), (u::SIGNAL, "Book is due")];
            owners.extend(kinds.map(|(class, name)| put(st, &made["Services"], u::package::PACKAGED_ELEMENT, class, name)));
        });
        h.state_mut().state.show_explorer(Explorer::Models);
        h.state_mut().state.show_panel(Panel::Properties);
        for (owner, says) in
            owners.iter().zip(["{}Kiosk · Component", "{}Sort returns · Activity", "{}Greeting · Interaction", "{}Book is due · Element"])
        {
            let owned = goal(&mut h, owner, "Lend a book");
            select(&mut h, &[&owned]);
            let says = says.replace("{}", "Commerce platform › Services › ");
            assert_eq!(said(&h, OWNER).unwrap().0, format!("Owner: {says}"), "{theme:?}");
        }
        let kiosk = &owners[0];
        let outer = goal(&mut h, &made["Desk"], "Scan the book");
        let inner = goal(&mut h, &outer, "Read the code");
        press(&mut h, &row(&inner));
        let shown = painted(&h);
        let path = "Commerce platform › Services › Desk › Scan the book";
        let none = "No system offers this use case yet.";
        for text in ["Read the code", "Name", "Owner", "Description", "Subjects · 0"] {
            assert!(shown.iter().any(|t| t == text), "{theme:?}: {text} in {shown:?}");
        }
        assert!(kind_line(&h, path), "{theme:?}: {shown:?}");
        assert!(shown.concat().contains(none), "{theme:?}: {shown:?}");
        assert_eq!((said(&h, OWNER).unwrap().0, unnamed(&h)), (format!("Owner: {path} · Use case"), vec![]), "{theme:?}");
        let before = rows_now(&h);
        let subjects = [&made["Shop.Desk"], &made["Drawer"], kiosk];
        for subject in subjects {
            agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": inner, "subject": subject }));
        }
        assert_ne!(rows_now(&h), before, "{theme:?}");
        assert!(painted_has(&h, "Subjects · 3") && !painted(&h).concat().contains(none), "{theme:?}");
        for (subject, says) in subjects.into_iter().zip([
            "Desk · Class · Commerce platform › Shop",
            "Drawer · Class · Commerce platform › Services › Desk",
            "Kiosk · Component · Commerce platform › Services",
        ]) {
            let id = format!("{SUBJECT}.{subject}");
            assert_eq!(said(&h, &id).unwrap().0, says, "{theme:?}");
            reached_in_properties(&mut h, &id);
            press(&mut h, &id);
            assert_eq!(selection(&h), [at(doc(&h), subject)], "{theme:?}: {says}");
            if subject != kiosk {
                assert!(ids(&h).contains(&row(subject)), "{theme:?}: {says}: its row shows");
            }
            select(&mut h, &[&inner]);
        }
        agent(&mut h, "uml.use-case.subject.remove", json!({ "use_case": inner, "subject": kiosk }));
        assert!(painted_has(&h, "Subjects · 2") && !ids(&h).contains(&format!("{SUBJECT}.{kiosk}")), "{theme:?}");
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": outer, "name": "Scan" }));
        agent(&mut h, "uml.use-case.move", json!({ "use_case": outer, "owner": made["Shop"] }));
        select(&mut h, &[&inner]);
        assert_eq!(said(&h, OWNER).unwrap().0, "Owner: Commerce platform › Shop › Scan · Use case", "{theme:?}: an agent moved its owner");
        focus(&mut h, DESCRIPTION);
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, NAME), "{theme:?}");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, OWNER), "{theme:?}");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, &format!("{SUBJECT}.add")), "{theme:?}");
        tap(&mut h, Key::Tab);
        assert!(has_keyboard(&h, &format!("{SUBJECT}.{}", made["Shop.Desk"])), "{theme:?}");
        tap(&mut h, Key::Enter);
        assert_eq!(selection(&h), [at(doc(&h), &made["Shop.Desk"])], "{theme:?}: by the keyboard");
    });
}

#[test]
fn a_description_is_typed_and_an_agent_reads_it() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let lend = goal(&mut h, &made["Desk"], "Lend a book");
        press(&mut h, &row(&lend));
        press(&mut h, DESCRIPTION);
        typed(&mut h, "A member takes a book home.");
        press(&mut h, &row(&made["Desk"]));
        let listed = agent(&mut h, "uml.use-case.list", json!({ "owner": made["Desk"] }));
        assert_eq!(listed["use_cases"][0]["description"], json!("A member takes a book home."), "{theme:?}");
        undo(&mut h);
        agent(&mut h, "element.describe", json!({ "element": lend, "text": "Books go out." }));
        press(&mut h, &row(&lend));
        assert!(painted_has(&h, "Books go out."), "{theme:?}");
    });
}

#[test]
fn a_use_case_is_only_read_in_an_older_version_and_during_a_hold() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let lend = goal(&mut h, &made["Desk"], "Lend a book");
        agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": made["Loan"] }));
        agent(&mut h, "element.describe", json!({ "element": lend, "text": "Books go out." }));
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let earlier = rows_now(&h);
        agent(&mut h, "uml.use-case.rename", json!({ "use_case": lend, "name": "Renew a loan" }));
        select(&mut h, &[&lend]);
        let only_read = |h: &mut Harness<'static, Shell>, what: &str, name: &str, owner: &str| {
            let before = rows_now(h);
            let shown = painted(h);
            for text in [name, "Books go out.", "Subjects · 1", "Loan"] {
                assert!(shown.iter().any(|t| t == text), "{theme:?}: {what}: {text} in {shown:?}");
            }
            assert!(kind_line(h, "Commerce platform › Services › Desk"), "{theme:?}: {what}: {shown:?}");
            assert_eq!(said(h, OWNER).unwrap().0, format!("Owner: {owner}"), "{theme:?}: {what}");
            for id in [NAME, DESCRIPTION] {
                let place = rect_of(h, id).center();
                click(h, place);
                assert!(!has_keyboard(h, id) && said(h, id).unwrap().1, "{theme:?}: {what}: {id}");
                h.event(egui::Event::Text("x".into()));
                tap(h, Key::Enter);
            }
            assert_eq!(rows_now(h), before, "{theme:?}: {what}");
        };
        begin_hold(&mut h, "a version not read");
        only_read(&mut h, "held", "Renew a loan", "Commerce platform › Services › Desk · Class");
        end_hold(&mut h, &host, "a version not read");
        start_viewing(&mut h, "c1");
        answer_read(&mut h, &host, Ok(earlier));
        assert_eq!(h.state().viewing(), Some("c1"), "{theme:?}");
        let root = h.state().widgets().iter().find_map(|w| w.id.strip_prefix("workspace.explorer.row.").map(str::to_string)).unwrap();
        for owner in [&root, &made["Services"], &made["Desk"]] {
            h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(owner).unwrap());
        }
        h.run();
        press(&mut h, &row(&lend));
        h.run_steps(3);
        only_read(&mut h, "older", "Lend a book", "Class · Commerce platform › Services › Desk");
        press(&mut h, OWNER);
        assert!(h.state().panels.menu.is_none(), "{theme:?}: no owner is picked in an older version");
        let place = rect_of(&h, &row(&lend)).center();
        right_click(&mut h, place);
        assert!(!ids(&h).iter().any(|id| id.starts_with(NEW)), "{theme:?}: nothing is made in an older version");
    });
}

#[test]
fn the_search_finds_a_use_case_by_its_name_and_opens_every_owner() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SMALL);
        let scan = goal(&mut h, &made["Desk"], "Scan the book");
        let inner = goal(&mut h, &scan, "Read the code");
        let other = goal(&mut h, &made["Shop"], "Read the code");
        let found = |detail: &str| ("Read the code".to_string(), detail.to_string());
        let inside = "Use case · Commerce platform › Services › Desk › Scan the book";
        assert_eq!(search_found(&h, "read the code"), [found(inside), found("Use case · Commerce platform › Shop")], "{theme:?}");
        for (downs, id) in [&inner, &other].into_iter().enumerate() {
            select(&mut h, &[]);
            h.state_mut().explorer.expanded.clear();
            h.run();
            assert!(!ids(&h).contains(&row(id)), "{theme:?}: hidden");
            archforge_ui_egui::testing::open_home_search(h.state_mut(), "read the code");
            h.run();
            (0..downs).for_each(|_| tap(&mut h, Key::ArrowDown));
            tap(&mut h, Key::Enter);
            assert_eq!(selection(&h), [at(doc(&h), id)], "{theme:?}");
            assert!(ids(&h).contains(&row(id)), "{theme:?}: its row shows");
        }
        press(&mut h, "workspace.explorer.filter");
        typed(&mut h, "code");
        let wanted =
            [(0, "Commerce platform"), (1, "Services"), (2, "Desk"), (3, "Scan the book"), (4, "Read the code"), (1, "Shop"), (2, "Read the code")];
        assert_eq!(tree(&h), steps(&wanted), "{theme:?}: the filter keeps the owners of what it finds");
    });
}

#[test]
fn another_kinds_row_let_go_on_a_use_case_goes_nowhere() {
    let (mut h, made) = models_in(ThemeKind::Light, SIZE);
    let lend = goal(&mut h, &made["Services"], "Lend a book");
    let member = run(&mut h, "uml.actor.add", json!({ "package": made["Rooms"], "name": "Member" }));
    let before = rows_now(&h);
    for (from, to) in [(&made["Loan"], &lend), (&member, &lend), (&made["Rooms"], &lend)] {
        let (from, to) = (rect_of(&h, &row(from)).center(), rect_of(&h, &row(to)).center());
        drag(&mut h, from, to);
        assert_eq!(rows_now(&h), before);
    }
}

#[test]
fn the_question_before_an_owner_goes_names_its_use_cases() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let desk = made["Desk"].clone();
        let scan = goal(&mut h, &desk, "Scan the book");
        goal(&mut h, &scan, "Read the code");
        goal(&mut h, &made["Drawer"], "Lock up");
        let member = run(&mut h, "uml.actor.add", json!({ "package": made["Services"], "name": "Member" }));
        goal(&mut h, &member, "Ask");
        let kept = goal(&mut h, &made["Services"], "Lend a book");
        agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": kept, "subject": desk }));
        let before = rows_now(&h);
        let lines = asked(&mut h, &desk, None).expect("a question");
        let line = "3 use cases go with it: Desk::Scan the book, Desk::Scan the book::Read the code, Desk::Drawer::Lock up.";
        assert!(lines.contains(&line.to_string()), "{theme:?}: {lines:?}");
        press(&mut h, "workspace.explorer.delete.confirm");
        assert!(goals(&mut h, &made["Services"]) == ["Lend a book"], "{theme:?}: one it only offers stays");
        select(&mut h, &[&kept]);
        assert!(painted_has(&h, "Subjects · 0"), "{theme:?}");
        undo(&mut h);
        assert_eq!(rows_now(&h), before, "{theme:?}: all back");
        for (owner, line) in
            [(&member, "1 use case goes with it: Member::Ask."), (&scan, "1 use case goes with it: Desk::Scan the book::Read the code.")]
        {
            assert_eq!(asked(&mut h, owner, None), Some(vec![line.to_string()]), "{theme:?}");
            press(&mut h, "workspace.explorer.delete.confirm");
            undo(&mut h);
            assert_eq!(rows_now(&h), before, "{theme:?}: all back");
        }
        assert_eq!(asked(&mut h, &kept, None), None, "{theme:?}: one that holds nothing goes without a question");
    });
}

#[test]
fn a_package_hands_its_use_cases_up() {
    in_both_appearances(|theme| {
        let (mut h, made) = models_in(theme, SIZE);
        let package = run(&mut h, "uml.package.add", json!({ "name": "Goals", "parent": made["Services"] }));
        let lend = goal(&mut h, &package, "Lend a book");
        goal(&mut h, &lend, "Read the code");
        let above = goal(&mut h, &made["Services"], "LEND A BOOK");
        let before = rows_now(&h);
        delete_in_models(&mut h, archforge_mof::Uuid::parse(&package).unwrap());
        let said = h.state().explorer.notice.clone().unwrap_or_default();
        assert!(said.contains("a use case named LEND A BOOK already"), "{theme:?}: {said}");
        assert_eq!(rows_now(&h), before, "{theme:?}");
        agent(&mut h, "element.remove", json!({ "ids": [above] }));
        if let Some(lines) = asked(&mut h, &package, None) {
            assert!(!lines.concat().contains("goes with it") && !lines.concat().contains("go with it"), "{theme:?}: {lines:?}");
            press(&mut h, "workspace.explorer.delete.confirm");
        }
        assert_eq!((goals(&mut h, &made["Services"]), goals(&mut h, &lend)), (vec!["Lend a book".into()], vec!["Read the code".into()]), "{theme:?}");
    });
}

#[test]
fn a_name_being_typed_closes_when_an_agent_removes_or_keeps_when_it_moves_the_use_case() {
    let (mut h, made) = models_in(ThemeKind::Light, SIZE);
    let lend = goal(&mut h, &made["Services"], "Lend a book");
    let rename = |h: &mut Harness<'static, Shell>, text: &str| {
        select(h, &[&lend]);
        h.state_mut().explorer.focused = true;
        tap(h, Key::F2);
        key(h, Key::A, Modifiers::COMMAND);
        typed(h, text);
    };
    rename(&mut h, "Renew a loan");
    agent(&mut h, "uml.use-case.move", json!({ "use_case": lend, "owner": made["Desk"] }));
    assert_eq!(open_name(&h), Some((lend.clone(), "Renew a loan".into(), None)));
    tap(&mut h, Key::Enter);
    assert_eq!(goals(&mut h, &made["Desk"]), ["Renew a loan"], "under its new owner");
    assert_eq!(tree(&h).iter().filter(|(_, name)| name == "Renew a loan").count(), 1);
    rename(&mut h, "Return a book");
    agent(&mut h, "element.remove", json!({ "ids": [made["Desk"]] }));
    assert_eq!(open_name(&h), None, "gone with the class");
    let before = rows_now(&h);
    tap(&mut h, Key::Enter);
    assert_eq!(rows_now(&h), before);
}

#[test]
fn a_use_case_is_whole_in_every_language() {
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        let (mut h, made) = models_in(ThemeKind::Light, SMALL);
        h.ctx.set_missing_glyph_policy(egui::MissingGlyphPolicy::Tofu);
        h.state_mut().state.language = lang.code.into();
        h.run();
        let kinds = run(&mut h, "uml.enumeration.add", json!({ "package": made["Services"], "name": "Kinds" }));
        new_inside(&mut h, &kinds);
        let (shown, cut) = (painted(&h), cut_short(&h));
        for word in [tr("Use case"), tr("Class"), tr("Interface"), tr("Enumeration"), tr("Data type")] {
            assert!(shown.contains(&word) && !cut.contains(&word), "{}: {word} in {shown:?}, cut: {cut:?}", lang.code);
        }
        tap(&mut h, Key::Escape);
        tap(&mut h, Key::Escape);
        let lend = goal(&mut h, &kinds, "Lend a book");
        goal(&mut h, &kinds, "Renew a loan");
        select(&mut h, &[&lend]);
        write(&mut h, NAME, "renew a loan");
        let taken = fmt(&tr("There is {what} named {name} already."), &[("what", &tr_ctx("refusal", "a use case")), ("name", "Renew a loan")]);
        let none = tr("No system offers this use case yet. Add the classes and components that offer it with +.");
        let words = [tr("Name"), tr("Owner"), tr("Description"), fmt(&tr("Subjects · {n}"), &[("n", "0")]), none.clone(), taken.clone()];
        assert!(kind_line(&h, "Commerce platform › Services › Kinds"), "{}: {:?}", lang.code, painted(&h));
        let (shown, cut) = (painted(&h).concat().replace(char::is_whitespace, ""), cut_short(&h));
        for word in &words {
            let word = word.replace(char::is_whitespace, "");
            assert!(
                shown.contains(&word) && !cut.iter().any(|c| c.replace(char::is_whitespace, "") == word),
                "{}: {word} in {shown}, cut: {cut:?}",
                lang.code
            );
        }
        if lang.code != "en" {
            assert!(!none.contains("system offers") && !taken.contains("There is"), "{}: {words:?}", lang.code);
        }
        assert_eq!(unnamed(&h), Vec::<String>::new(), "{}", lang.code);
        let lines = asked(&mut h, &kinds, None).unwrap();
        assert!(lines.iter().any(|l| l.contains("Kinds::Lend a book, Kinds::Renew a loan")), "{}: {lines:?}", lang.code);
        assert!(lang.code == "en" || !lines.concat().contains("use case"), "{}: {lines:?}", lang.code);
        assert_eq!(cut_short(&h).iter().filter(|c| lines.contains(c)).count(), 0, "{}", lang.code);
    }
    archforge_ui_egui::i18n::set_language("en");
}

#[test]
fn a_list_of_subjects_longer_than_the_window_scrolls_to_its_last() {
    let (mut h, made) = models_in(ThemeKind::Light, SMALL);
    let lend = goal(&mut h, &made["Services"], "Lend a book");
    let long = "Interlibrary loan desk of the whole customer relationship region";
    let subjects: Vec<Json> =
        (0..30).map(|n| agent(&mut h, "uml.class.add", json!({ "package": made["Rooms"], "name": format!("{long} {n}") }))["id"].clone()).collect();
    for subject in &subjects {
        agent(&mut h, "uml.use-case.subject.add", json!({ "use_case": lend, "subject": subject }));
    }
    select(&mut h, &[&lend]);
    let panel = rect_of(&h, NAME);
    let last = format!("{SUBJECT}.{}", subjects[29].as_str().unwrap());
    reached_in_properties(&mut h, &last);
    let place = rect_of(&h, &last);
    assert!(place.left() >= panel.left() - 1.0 && place.right() <= panel.right() + 1.0, "{place:?} in {panel:?}");
    press(&mut h, &last);
    assert_eq!(selection(&h), [at(doc(&h), subjects[29].as_str().unwrap())]);
}
