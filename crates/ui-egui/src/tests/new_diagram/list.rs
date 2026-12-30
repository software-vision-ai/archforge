use super::*;
use crate::diagrams::Field;
use egui::{Event, Key, Modifiers};

pub(super) const OF: &str = "workspace.new-diagram.schema";

pub(super) fn desks(kinds: &'static [&'static dyn crate::kinds::DiagramKind], size: egui::Vec2) -> Harness<'static, Shell> {
    let mut h = with_packages(ThemeKind::Light, kinds, &["Sales", "Billing"]);
    let packages: Vec<String> = {
        let store = h.state().session.as_ref().unwrap().doc();
        sketch_packages(store).into_iter().map(|p| store.uuid(p).unwrap().to_string()).collect()
    };
    for (package, name) in [(0, "Desk"), (1, "Desk"), (0, "Billing")] {
        run_in(&mut h, "sketch.class.add", serde_json::json!({ "package": packages[package], "name": name }));
    }
    run_in(&mut h, "view.select", serde_json::json!({ "ids": [] }));
    h.set_size(size);
    h.run();
    h
}

pub(super) fn rows(h: &Harness<'static, Shell>) -> Vec<String> {
    use egui_kittest::kittest::NodeT as _;
    let nodes = h.root().children_recursive();
    let items = nodes.filter(|n| n.accesskit_node().role() == egui::accesskit::Role::MenuItem);
    items.map(|n| n.accesskit_node().label().unwrap_or_default()).collect()
}

pub(super) fn active(h: &Harness<'static, Shell>) -> Option<String> {
    use egui_kittest::kittest::NodeT as _;
    let field = crate::widgets::egui_id(OF).accesskit_id();
    let field = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == field)?;
    field.accesskit_node().active_descendant()?.label()
}

fn told_of_a_row(h: &Harness<'static, Shell>) -> bool {
    use egui_kittest::kittest::NodeT as _;
    let field = crate::widgets::egui_id(OF).accesskit_id();
    h.root().children_recursive().any(|n| n.accesskit_node().locate().0 == field && n.accesskit_node().data().active_descendant().is_some())
}

pub(super) fn field(h: &Harness<'static, Shell>) -> String {
    crate::testing::said(h, OF).unwrap().0.strip_prefix("Context: ").unwrap().to_string()
}

pub(super) fn typed(h: &mut Harness<'static, Shell>, text: &str) {
    for c in text.chars() {
        h.event(Event::Text(c.into()));
    }
    h.run();
}

fn wheel(h: &mut Harness<'static, Shell>, over: egui::Pos2, by: f32) {
    for _ in 0..40 {
        h.event(Event::PointerMoved(over));
        h.event(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            modifiers: Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run();
    }
}

pub(super) fn list_open(h: &Harness<'static, Shell>) -> bool {
    h.state().diagrams.new.as_ref().is_some_and(|n| n.menu == Some(Field::Owner))
}

#[test]
fn a_kind_that_tells_its_elements_apart_shows_their_paths_and_words() {
    let mut h = desks(APART_THEN_SKETCH, egui::vec2(1600.0, 1000.0));
    to_details(&mut h);
    click_id(&mut h, OF);
    let all = ["Sales · Package", "Sales › Desk · Class", "Sales › Billing · Class", "Billing · Package", "Billing › Desk · Class", "New package"];
    assert_eq!(rows(&h), all);
    let shown = painted(&h);
    for text in ["Type to filter", "Sales › Desk", "Class", "Package", "New package"] {
        assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
    }
    click_id(&mut h, OF);
    assert!(!list_open(&h), "a second press of the field closes it");
    let fields = ["Sales · Package", "Desk · Class · Sales", "Billing · Class", "Billing · Package", "Desk · Class · Billing", "New package"];
    for (n, said) in fields.into_iter().enumerate() {
        pick_owner(&mut h, n);
        assert_eq!(field(&h), said, "row {n}");
        assert!(painted(&h).iter().any(|t| t == said), "{said}: {:?}", painted(&h));
    }
    pick_owner(&mut h, 4);
    assert_eq!(name(&h), "Desk");
    click_id(&mut h, "workspace.new-diagram.create");
    let store = h.state().session.as_ref().unwrap().doc();
    let open = store.by_uuid(h.state().canvas.active.expect("it opens")).unwrap();
    let of = store.get(open, archforge_diagram::diagram::ELEMENT).unwrap().as_ref().unwrap();
    let holder = store.container(of).unwrap().unwrap().0;
    assert_eq!((archforge_core::name_of(store, of), archforge_core::name_of(store, holder)), ("Desk".into(), "Billing".into()), "the one picked");
}

#[test]
fn a_composition_that_ends_picks_nothing_and_the_next_enter_does() {
    use egui::ImeEvent;
    let composing = |text: &str| Event::Ime(ImeEvent::Preedit { text: text.into(), active_range_chars: None });
    let mut h = desks(APART_THEN_SKETCH, egui::vec2(1600.0, 1000.0));
    to_details(&mut h);
    key(&mut h, Key::Tab, Modifiers::NONE);
    key(&mut h, Key::Space, Modifiers::NONE);
    h.event(composing("Bill"));
    h.run();
    h.input_mut().events.extend([composing(""), Event::Ime(ImeEvent::Commit("Billing".into()))]);
    h.run();
    assert!(list_open(&h));
    assert_eq!((active(&h).as_deref(), field(&h).as_str()), (Some("Sales › Billing · Class"), "Sales · Package"));
    enter(&mut h);
    assert!(!list_open(&h));
    assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Billing", "Billing · Class"));
}

#[test]
fn typing_narrows_the_list_and_enter_picks_the_first_left() {
    let mut h = desks(APART_THEN_SKETCH, egui::vec2(1600.0, 1000.0));
    to_details(&mut h);
    key(&mut h, Key::Tab, Modifiers::NONE);
    key(&mut h, Key::Space, Modifiers::NONE);
    assert_eq!((active(&h).as_deref(), name(&h).as_str()), (Some("Sales · Package"), "Sales"), "it opens at what is chosen");
    typed(&mut h, "BILL");
    assert_eq!(rows(&h), ["Sales › Billing · Class", "Billing · Package", "Billing › Desk · Class"]);
    assert!(painted(&h).iter().any(|t| t == "Filter: BILL"), "{:?}", painted(&h));
    typed(&mut h, " class desk");
    assert_eq!(rows(&h), ["Billing › Desk · Class"], "each word is looked for");
    assert_eq!(active(&h).as_deref(), Some("Billing › Desk · Class"));
    typed(&mut h, "x");
    assert_eq!((rows(&h), active(&h)), (vec![], None));
    assert!(painted(&h).iter().any(|t| t == "No matches"));
    enter(&mut h);
    assert!(list_open(&h), "nothing to pick");
    key(&mut h, Key::Backspace, Modifiers::NONE);
    enter(&mut h);
    assert_eq!((list_open(&h), name(&h).as_str(), field(&h).as_str()), (false, "Desk", "Desk · Class · Billing"));
    assert!(has_keyboard(&h, OF));
    enter(&mut h);
    assert_eq!((rows(&h).len(), active(&h).as_deref()), (6, Some("Billing › Desk · Class")), "whole again, at what is chosen");
    typed(&mut h, "new");
    enter(&mut h);
    assert_eq!((field(&h).as_str(), h.state().diagrams.new.as_ref().unwrap().of.element()), ("New package", None));
    enter(&mut h);
    typed(&mut h, "desk");
    key(&mut h, Key::Escape, Modifiers::NONE);
    typed(&mut h, "desk");
    assert_eq!((list_open(&h), field(&h).as_str(), name(&h).as_str()), (false, "New package", "Diagram 1"));
}

#[test]
fn the_list_and_the_name_each_keep_what_is_typed_there() {
    let mut h = desks(APART_THEN_SKETCH, egui::vec2(1600.0, 1000.0));
    to_details(&mut h);
    click_id(&mut h, OF);
    typed(&mut h, "desk");
    assert_eq!((rows(&h).len(), name(&h).as_str()), (2, "Sales"));
    click_id(&mut h, "workspace.new-diagram.name");
    assert!(!list_open(&h));
    key(&mut h, Key::End, Modifiers::NONE);
    typed(&mut h, "s");
    assert_eq!(name(&h), "Saless");
    click_id(&mut h, OF);
    assert_eq!(rows(&h).len(), 6);
    typed(&mut h, "billing");
    click_id(&mut h, &format!("{OF}.1"));
    assert_eq!((name(&h).as_str(), field(&h).as_str()), ("Saless", "Billing · Package"), "a name typed stays");
}

#[test]
fn a_kind_that_does_not_lists_names_alone() {
    let mut h = desks(OUTLINE_THEN_SKETCH, egui::vec2(1600.0, 1000.0));
    to_details(&mut h);
    let before = painted(&h);
    click_id(&mut h, OF);
    assert_eq!(rows(&h), ["Sales", "Billing", "New package"]);
    let more: Vec<String> = painted(&h).into_iter().skip(before.len()).collect();
    assert_eq!(more, ["Sales", "Billing", "New package"], "no line and nothing beside a name");
    typed(&mut h, "bill");
    assert_eq!((rows(&h).len(), name(&h).as_str()), (3, "Sales"));
    click_id(&mut h, &format!("{OF}.1"));
    assert_eq!(field(&h), "Billing");
}

#[test]
fn a_long_list_scrolls_to_every_row() {
    for (kinds, size) in [
        (OUTLINE_THEN_SKETCH, egui::vec2(1440.0, 900.0)),
        (APART_THEN_SKETCH, egui::vec2(1440.0, 900.0)),
        (OUTLINE_THEN_SKETCH, egui::vec2(640.0, 400.0)),
        (APART_THEN_SKETCH, egui::vec2(640.0, 400.0)),
    ] {
        let at = format!("told apart: {}, {size:?}", kinds[0].owner_face().is_some());
        let many: Vec<String> = (0..60).map(|n| format!("Package {n}")).collect();
        let mut h = with_packages(ThemeKind::Light, kinds, &many.iter().map(String::as_str).collect::<Vec<_>>());
        h.set_size(size);
        h.run();
        to_details(&mut h);
        click_id(&mut h, OF);
        let whole = |h: &Harness<'static, Shell>, n: usize| {
            let id = format!("{OF}.{n}");
            let row = h.state().widgets().iter().any(|w| w.id == id).then(|| rect_of(h, &id));
            row.is_some_and(|r| r.height() > 29.0 && r.top() >= 0.0 && r.bottom() <= size.y)
        };
        assert!(whole(&h, 0) && !whole(&h, 60), "{at}");
        let over = rect_of(&h, &format!("{OF}.0")).center();
        wheel(&mut h, over, -200.0);
        assert!(whole(&h, 60), "{at}: the new one is in sight");
        click_id(&mut h, &format!("{OF}.60"));
        assert_eq!((list_open(&h), field(&h).as_str()), (false, "New package"), "{at}");
        enter(&mut h);
        for n in (0..=60).rev() {
            assert_eq!(reached(&h), Some(n), "{at}");
            assert!(whole(&h, n), "{at}: {n} is in sight");
            key(&mut h, Key::ArrowUp, Modifiers::NONE);
        }
        assert_eq!(reached(&h), Some(60), "{at}: round");
        for _ in 0..31 {
            key(&mut h, Key::ArrowDown, Modifiers::NONE);
        }
        enter(&mut h);
        assert!(field(&h).starts_with("Package 30"), "{at}: {}", field(&h));
        click_id(&mut h, OF);
        assert!(whole(&h, 30), "{at}: it opens at what is chosen");
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert!(h.state().diagrams.new.is_some() && !list_open(&h), "{at}");
    }
}

#[test]
fn enter_picks_the_row_marked_in_sight_or_not() {
    for (kinds, size) in [(OUTLINE_THEN_SKETCH, egui::vec2(1440.0, 900.0)), (APART_THEN_SKETCH, egui::vec2(640.0, 400.0))] {
        for steps in [0, 2] {
            let at = format!("told apart: {}, {steps} on", kinds[0].owner_face().is_some());
            let many: Vec<String> = (0..60).map(|n| format!("Package {n}")).collect();
            let mut h = with_packages(ThemeKind::Light, kinds, &many.iter().map(String::as_str).collect::<Vec<_>>());
            h.set_size(size);
            h.run();
            to_details(&mut h);
            click_id(&mut h, OF);
            let over = rect_of(&h, &format!("{OF}.0")).center();
            click_id(&mut h, &format!("{OF}.1"));
            let was = field(&h);
            click_id(&mut h, OF);
            for _ in 0..steps {
                key(&mut h, Key::ArrowDown, Modifiers::NONE);
            }
            let marked = 1 + steps;
            let told =
                |h: &Harness<'static, Shell>| (told_of_a_row(h), active(h).map(|said| said.split(" · ").next().unwrap_or_default().to_string()));
            let whole = (true, Some(format!("Package {marked}")));
            assert_eq!(told(&h), whole, "{at}");
            wheel(&mut h, over, -200.0);
            assert!(!ids(&h).contains(&format!("{OF}.{marked}")) && reached(&h) == Some(marked), "{at}: out of sight and still marked");
            assert_eq!(told(&h), (false, None), "{at}");
            wheel(&mut h, over, 200.0);
            assert_eq!(told(&h), whole, "{at}: back in sight");
            wheel(&mut h, over, -200.0);
            assert_eq!(field(&h), was, "{at}: nothing is picked by the wheel");
            enter(&mut h);
            assert!(!list_open(&h) && field(&h).starts_with(&format!("Package {marked}")), "{at}: {}", field(&h));
        }
    }
}

#[test]
fn a_long_path_is_cut_from_its_front_and_said_whole() {
    let long = "The department for everything that has to do with lending, returning and reserving";
    let mut h = with_packages(ThemeKind::Light, APART_THEN_SKETCH, &[long, "Billing"]);
    let packages: Vec<String> = {
        let store = h.state().session.as_ref().unwrap().doc();
        sketch_packages(store).into_iter().map(|p| store.uuid(p).unwrap().to_string()).collect()
    };
    for (package, name) in [(0, "Desk"), (1, "Desk"), (1, long)] {
        run_in(&mut h, "sketch.class.add", serde_json::json!({ "package": packages[package], "name": name }));
    }
    run_in(&mut h, "view.select", serde_json::json!({ "ids": [] }));
    h.run();
    to_details(&mut h);
    click_id(&mut h, OF);
    assert_eq!(rows(&h)[1], format!("{long} › Desk · Class"));
    assert!(painted(&h).iter().any(|t| t == "… › Desk"), "{:?}", painted(&h));
    let at = rect_of(&h, &format!("{OF}.1")).center();
    h.event(Event::PointerMoved(at));
    h.run_steps(60);
    assert!(painted(&h).iter().any(|t| t.replace('\n', " ") == format!("{long} › Desk · Class")), "{:?}", painted(&h));
    click_id(&mut h, &format!("{OF}.1"));
    assert_eq!(field(&h), format!("Desk · Class · {long}"));
    pick_owner(&mut h, 4);
    assert_eq!(field(&h), format!("{long} · Class"));
    let field_at = rect_of(&h, OF);
    let inside: Vec<(String, egui::Rect)> = text_boxes(&h).into_iter().filter(|(_, r)| field_at.contains(r.center())).collect();
    assert!(inside.iter().any(|(t, _)| t == " · Class"), "{inside:?}");
    assert!(inside.iter().all(|(_, r)| r.right() <= field_at.right() - 20.0), "{inside:?}");
}

#[test]
fn it_starts_with_the_element_selected() {
    for kinds in [APART_THEN_SKETCH, SKETCH_THEN_APART] {
        let mut h = desks(kinds, egui::vec2(1600.0, 1000.0));
        let desk = {
            let store = h.state().session.as_ref().unwrap().doc();
            let desk = store.alive().filter(|o| archforge_core::name_of(store, *o) == "Desk").last().unwrap();
            store.uuid(desk).unwrap().to_string()
        };
        for (selected, said) in [(vec![desk.clone()], "Desk · Class · Billing"), (vec![], "Sales · Package"), (vec![desk], "Desk · Class · Billing")]
        {
            run_in(&mut h, "view.select", serde_json::json!({ "ids": selected }));
            h.run();
            click_id(&mut h, "workspace.tabs.add");
            click_id(&mut h, &format!("workspace.new-diagram.type.{}", archforge_notations::fake::OUTLINE));
            click_id(&mut h, "workspace.new-diagram.continue");
            assert_eq!(field(&h), said);
            assert!(said.starts_with(&name(&h)), "{}", name(&h));
            enter(&mut h);
            assert!(h.state().diagrams.new.is_none());
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
        }
    }
}
