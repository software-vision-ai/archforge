use super::effective::cut_short;
use super::toolbars::press;
use super::use_case_contexts::{CREATE, OF, SIZE, doc, drawn, field, library, name, reopened, run, select, tap, to_details, typed, undo};
use super::*;
use archforge_ui_egui::diagrams::{Of, Step};
use archforge_uml::USE_CASE_DIAGRAM;
use egui::{Event, Key};
use serde_json::{Value as Json, json};

const NAME: &str = "workspace.new-diagram.name";
const NOTICE: &str = "workspace.new-diagram.notice";

fn agent(h: &mut Harness<'static, Shell>, command: &str, params: Json) {
    archforge_ui_egui::testing::run(h.state_mut(), command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
}

fn notice(h: &Harness<'static, Shell>) -> Option<String> {
    archforge_ui_egui::testing::said(h, NOTICE).map(|said| said.0)
}

fn removed(called: &str) -> Option<String> {
    Some(format!("{called} was removed. Choose another context."))
}

fn holds(h: &Harness<'static, Shell>) -> (Vec<String>, Vec<(String, String)>) {
    let st = doc(h);
    let mut packages: Vec<String> =
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE)).map(|p| archforge_core::name_of(st, p)).collect();
    packages.sort();
    (packages, drawn(st))
}

fn create(h: &mut Harness<'static, Shell>, by_enter: bool) {
    if by_enter {
        h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(NAME)));
        let enter = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE };
        h.input_mut().events.extend([enter(true), enter(false)]);
        h.run();
    } else {
        let at = rect_of(h, CREATE).center();
        let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        h.input_mut().events.extend([Event::PointerMoved(at), button(true), button(false)]);
        h.run();
    }
}

#[test]
fn a_context_removed_is_never_swapped_for_another() {
    for (n, (chosen, gone, called)) in [
        ("Shop", "Shop", "Shop"),
        ("Services", "Services", "Commerce platform › Services · Package"),
        ("Desk", "Desk", "Commerce platform › Services › Desk · Class"),
        ("Drawer", "Drawer", "Drawer"),
        ("Drawer", "Desk", "Drawer"),
        ("Booking", "Loan", "Booking"),
        ("Catalogue", "Catalogue", "Catalogue"),
    ]
    .into_iter()
    .enumerate()
    {
        for by_hand in [false, true] {
            let at = format!("{chosen} with {gone}, typed: {by_hand}");
            let theme = if by_hand { ThemeKind::Dark } else { ThemeKind::Light };
            let (mut h, made) = library(theme, SIZE);
            select(&mut h, &[&made[chosen]]);
            to_details(&mut h);
            if by_hand {
                typed(&mut h, " goals");
            }
            let name_is = if by_hand { format!("{chosen} goals") } else { chosen.to_string() };
            assert_eq!((name(&h), notice(&h)), (name_is.clone(), None), "{at}");
            agent(&mut h, "element.remove", json!({ "ids": [made[gone]] }));
            let before = holds(&h);
            if n % 2 == 0 {
                h.run();
            }
            for by_enter in [by_hand, !by_hand] {
                create(&mut h, by_enter);
                assert_eq!(holds(&h), before, "{at}, by Enter: {by_enter}");
                assert_eq!((name(&h), field(&h).as_str(), notice(&h)), (name_is.clone(), "Choose a context", removed(called)), "{at}");
                let keyboard = h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(OF)));
                assert!(keyboard, "{at}: the field that asks has it");
            }
            let shown = painted(&h);
            assert!(shown.iter().any(|t| t == "Choose a context"), "{at}: {shown:?}");
            tap(&mut h, Key::Enter);
            typed(&mut h, if gone == "Shop" { "loan" } else { "shop desk" });
            tap(&mut h, Key::Enter);
            let (of, given) = if gone == "Shop" { ("Loan", "Loan") } else { ("Shop.Desk", "Desk") };
            let name_is = if by_hand { name_is } else { given.to_string() };
            assert_eq!((name(&h), notice(&h)), (name_is.clone(), None), "{at}");
            create(&mut h, by_hand);
            assert!(h.state().diagrams.new.is_none(), "{at}");
            let wanted = (before.0.clone(), vec![(name_is, made[of].clone())]);
            assert_eq!(holds(&h), wanted, "{at}");
            undo(&mut h);
            assert_eq!(holds(&h), before, "{at}: undone");
            h.state_mut().session.as_mut().unwrap().redo().unwrap();
            h.run();
            assert_eq!(holds(&h), wanted, "{at}: redone");
            assert_eq!(holds(&reopened(&h)), wanted, "{at}: opened again");
        }
    }
}

#[test]
fn the_dialog_asks_again_and_an_undo_chooses_nothing() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    select(&mut h, &[&made["Drawer"]]);
    to_details(&mut h);
    agent(&mut h, "element.remove", json!({ "ids": [made["Drawer"]] }));
    h.run();
    let pick = |h: &mut Harness<'static, Shell>, text: &str| {
        press(h, OF);
        typed(h, text);
        tap(h, Key::Enter);
    };
    pick(&mut h, "loan");
    agent(&mut h, "element.remove", json!({ "ids": [made["Loan"]] }));
    h.run();
    let asks = |h: &Harness<'static, Shell>| (name(h), field(h), notice(h));
    let wanted = ("Loan".to_string(), "Choose a context".to_string(), removed("Loan"));
    assert_eq!(asks(&h), wanted);
    for _ in 0..2 {
        undo(&mut h);
        assert_eq!(asks(&h), wanted);
    }
    press(&mut h, CREATE);
    assert_eq!((asks(&h), drawn(doc(&h))), (wanted, vec![]));
    pick(&mut h, "drawer");
    assert_eq!(asks(&h), ("Drawer".into(), "Drawer · Class".into(), None));
    press(&mut h, CREATE);
    assert_eq!(drawn(doc(&h)), [("Drawer".to_string(), made["Drawer"].clone())]);
    select(&mut h, &[&made["Desk"]]);
    to_details(&mut h);
    agent(&mut h, "element.remove", json!({ "ids": [made["Desk"]] }));
    h.run();
    let before = holds(&h);
    tap(&mut h, Key::Escape);
    assert_eq!((h.state().diagrams.new.is_none(), holds(&h)), (true, before));
}

#[test]
fn a_context_moved_or_renamed_stays_chosen() {
    for by_hand in [false, true] {
        let (mut h, made) = library(ThemeKind::Light, SIZE);
        select(&mut h, &[&made["Desk"]]);
        to_details(&mut h);
        if by_hand {
            typed(&mut h, " goals");
        }
        agent(&mut h, "uml.class.move", json!({ "class": made["Desk"], "package": made["Rooms"] }));
        h.run();
        let first = if by_hand { "Desk goals" } else { "Desk" };
        assert_eq!((name(&h).as_str(), field(&h).as_str()), (first, "Desk · Class · Commerce platform › Services › Rooms"));
        agent(&mut h, "uml.package.rename", json!({ "package": made["Rooms"], "name": "Halls" }));
        h.run();
        assert_eq!((name(&h).as_str(), field(&h).as_str()), (first, "Desk · Class · Commerce platform › Services › Halls"));
        agent(&mut h, "element.remove", json!({ "ids": [made["Rooms"]] }));
        h.run();
        assert_eq!((name(&h).as_str(), field(&h).as_str()), (first, "Desk · Class · Commerce platform › Services"));
        agent(&mut h, "uml.class.rename", json!({ "class": made["Desk"], "name": "Counter" }));
        h.run();
        let name_is = if by_hand { "Desk goals" } else { "Counter" };
        assert_eq!((name(&h).as_str(), field(&h).as_str(), notice(&h)), (name_is, "Counter · Class", None));
        press(&mut h, CREATE);
        assert_eq!(drawn(doc(&h)), [(name_is.to_string(), made["Desk"].clone())]);
    }
}

#[test]
fn one_named_like_a_numbered_row_is_called_by_its_own_row() {
    let (mut h, made) = library(ThemeKind::Light, SIZE);
    for (package, name) in [("Services", "Rooms"), ("Services", "Rooms (Class)"), ("Rooms", "Chair")] {
        let class = run(&mut h, "uml.class.add", json!({ "package": made[package], "name": name }));
        if package == "Services" {
            run(&mut h, "uml.nested.add", json!({ "owner": class, "kind": "class", "name": "Chair" }));
        }
    }
    let one = run(&mut h, "uml.class.add", json!({ "package": made["Shop"], "name": "Chair (1)" }));
    select(&mut h, &[&one]);
    to_details(&mut h);
    press(&mut h, OF);
    typed(&mut h, "chair 1");
    let listed: Vec<String> = owner_rows(&h).into_iter().map(|(_, said)| said).collect();
    let row = "Commerce platform › Shop › Chair (1) · Class";
    assert_eq!(listed, ["Commerce platform › Services › Rooms (Class) › Chair (1) · Class", row]);
    tap(&mut h, Key::Escape);
    agent(&mut h, "element.remove", json!({ "ids": [one] }));
    h.run();
    assert_eq!((name(&h).as_str(), notice(&h)), ("Chair (1)", removed(row)));
}

#[test]
fn the_name_suggested_is_the_first_one_an_element_gets() {
    for named in ["Desk → Loan", "Lending"] {
        let (mut h, made) = library(ThemeKind::Light, SIZE);
        let rename = |h: &mut Harness<'static, Shell>, name: &str| {
            agent(h, "uml.association-class.rename", json!({ "association_class": made["Booking"], "name": name }));
            h.run();
        };
        rename(&mut h, "");
        select(&mut h, &[&made["Booking"]]);
        to_details(&mut h);
        let unnamed = ("Diagram 1".to_string(), "Desk → Loan · Association class".to_string());
        assert_eq!((name(&h), field(&h)), unnamed);
        rename(&mut h, named);
        assert_eq!((name(&h), field(&h)), (named.to_string(), format!("{named} · Association class")));
        rename(&mut h, "");
        assert_eq!((name(&h), field(&h)), unnamed, "{named}");
    }
}

#[test]
fn the_other_kinds_take_a_new_one_as_they_did() {
    for (kind, add, new) in
        [(archforge_er::DIAGRAM_KIND, "er.schema.add", "New schema"), (archforge_uml::STRUCTURE_DIAGRAM, "uml.package.add", "New package")]
    {
        let (mut h, _) = library(ThemeKind::Light, SIZE);
        let of = run(&mut h, add, json!({ "name": "Orders" }));
        select(&mut h, &[]);
        press(&mut h, "workspace.tabs.add");
        press(&mut h, &format!("workspace.new-diagram.type.{kind}"));
        while h.state().diagrams.new.as_ref().unwrap().step != Step::Details {
            press(&mut h, "workspace.new-diagram.continue");
        }
        press(&mut h, OF);
        let (row, _) = owner_rows(&h).into_iter().find(|(_, said)| said == "Orders").unwrap_or_else(|| panic!("{kind}: {:?}", owner_rows(&h)));
        press(&mut h, &row);
        press(&mut h, NAME);
        key(&mut h, Key::A, egui::Modifiers::COMMAND);
        typed(&mut h, "Billing");
        agent(&mut h, "element.remove", json!({ "ids": [of] }));
        h.run();
        assert_eq!((h.state().diagrams.new.as_ref().unwrap().of.clone(), name(&h).as_str(), notice(&h)), (Of::New, "Billing", None), "{kind}");
        let said = archforge_ui_egui::testing::said(&h, OF).unwrap().0;
        assert!(said.ends_with(new), "{kind}: {said}");
        press(&mut h, CREATE);
        let st = doc(&h);
        let [(name, of)] = &drawn(st)[..] else { panic!("{kind}: one diagram, {:?}", drawn(st)) };
        let owner = archforge_core::name_of(st, super::use_case_contexts::at(st, of));
        assert_eq!((name.as_str(), owner.as_str()), ("Billing", "Billing"), "{kind}");
    }
}

#[test]
fn the_context_removed_is_said_in_every_language() {
    let kinds = SCREENS.kinds();
    let kind = *kinds.iter().find(|k| k.kind() == USE_CASE_DIAGRAM).unwrap();
    for lang in archforge_ui_egui::i18n::LANGUAGES {
        archforge_ui_egui::i18n::set_language(lang.code);
        let words = kind.owner_gone("Loan").unwrap();
        assert!(words.why.contains("Loan"), "{}: {}", lang.code, words.why);
        let english = (words.ask == "Choose a context", words.why == "Loan was removed. Choose another context.");
        assert_eq!(english, (lang.code == "en", lang.code == "en"), "{}: {words:?}", lang.code);
        if ["ja", "zh-Hans"].contains(&lang.code) {
            continue;
        }
        for (theme, size) in [(ThemeKind::Light, SIZE), (ThemeKind::Dark, egui::vec2(640.0, 400.0))] {
            let at = format!("{}, {size:?}", lang.code);
            let (mut h, made) = library(theme, SIZE);
            h.state_mut().state.language = lang.code.into();
            select(&mut h, &[&made["Loan"]]);
            archforge_ui_egui::testing::open_new_diagram(h.state_mut(), USE_CASE_DIAGRAM);
            h.set_size(size);
            h.run();
            agent(&mut h, "element.remove", json!({ "ids": [made["Loan"]] }));
            h.run();
            let (cut, shown) = (cut_short(&h), painted(&h));
            for text in [&words.ask, &words.why] {
                assert!(shown.contains(text) && !cut.contains(text), "{at}: {text} in {shown:?}, cut {cut:?}");
            }
            assert_eq!(notice(&h).as_ref(), Some(&words.why), "{at}");
            let said = archforge_ui_egui::testing::said(&h, OF).unwrap().0;
            assert_eq!(said, format!("{}: {}", kind.owner_word(), words.ask), "{at}");
            assert!(archforge_ui_egui::testing::unnamed(&h).is_empty(), "{at}");
        }
    }
    archforge_ui_egui::i18n::set_language("en");
}
