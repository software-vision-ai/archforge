//! A name typed in place, in Models and on a card, and a note's text: what is written of it when an agent
//! changes the model meanwhile, and that nothing else writes it (AR-994), how F2 opens it, and what a drop from
//! Models that shows nothing says (AR-1073).

use super::*;
use archforge_mof::Uuid;
use egui::{Key, Modifiers};

const EMPTY: &str = "A name can't be empty.";

fn run_in(h: &mut Harness<'static, Shell>, cmd: &str, params: serde_json::Value) {
    h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap();
    h.run();
}

/// The name the model has for `id`; none once it is gone.
fn name_now(h: &Harness<'static, Shell>, id: Uuid) -> Option<String> {
    let store = h.state().session.as_ref().unwrap().doc();
    store.by_uuid(id).filter(|o| store.is_alive(*o)).map(|o| archforge_core::name_of(store, o))
}

/// A workspace with the packages Desk and Till and more than Models has room for, the name of Desk open in
/// Models as F2 opens it; gives both.
fn desk_open() -> (Harness<'static, Shell>, Uuid, Uuid) {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    for name in ["Desk".to_string(), "Till".to_string()].into_iter().chain((0..60).map(|n| format!("Filler {n:02}"))) {
        h.state_mut().session.as_mut().unwrap().execute("sketch.package.add", &serde_json::json!({ "name": name })).unwrap();
    }
    let store = h.state().session.as_ref().unwrap().doc();
    let packages = sketch_packages(store);
    let (desk, till) = (store.uuid(packages[0]).unwrap(), store.uuid(packages[1]).unwrap());
    h.run();
    // From the package made last back to the first.
    h.state_mut().explorer.scroll.offset = 0.0;
    h.run();
    click_id(&mut h, &format!("workspace.explorer.row.{desk}"));
    key(&mut h, Key::F2, Modifiers::NONE);
    assert_eq!(h.state().explorer.rename.as_ref().map(|r| (r.target, r.text.as_str())), Some((desk, "Desk")));
    (h, desk, till)
}

/// Selects what the open name holds and types `text` over it.
fn type_over(h: &mut Harness<'static, Shell>, text: &str) {
    key(h, Key::A, Modifiers::COMMAND);
    if text.is_empty() {
        key(h, Key::Backspace, Modifiers::NONE);
    } else {
        h.event(egui::Event::Text(text.into()));
        h.run();
    }
}

type Leave = fn(&mut Harness<'static, Shell>, Uuid);

/// Enter, a click on another row or on the canvas writes a name open in Models that the person changed, and
/// leaves an agent's name where they did not, blanks aside. One refused stays, to be corrected.
#[test]
fn a_name_left_as_it_was_takes_back_nothing() {
    let ways: [(&str, Leave); 3] = [
        ("Enter", |h, _| key(h, Key::Enter, Modifiers::NONE)),
        ("another row", |h, till| click_id(h, &format!("workspace.explorer.row.{till}"))),
        ("elsewhere", |h, _| click(h, egui::pos2(800.0, 500.0))),
    ];
    for (way, leave) in ways {
        for (typed, then) in
            [(None, "Counter"), (Some("Desk "), "Counter"), (Some("Desk"), "Counter"), (Some("Counter"), "Counter"), (Some("Shop"), "Shop")]
        {
            let (mut h, desk, till) = desk_open();
            if let Some(text) = typed {
                type_over(&mut h, text);
            }
            run_in(&mut h, "sketch.package.rename", serde_json::json!({ "package": desk.to_string(), "name": "Counter" }));
            let revision = h.state().session.as_ref().unwrap().revision();
            leave(&mut h, till);
            assert_eq!(name_now(&h, desk).as_deref(), Some(then), "{way}: {typed:?}");
            assert_eq!(h.state().session.as_ref().unwrap().revision(), revision + u64::from(then == "Shop"), "{way}: {typed:?}");
            assert!(h.state().explorer.rename.is_none(), "{way}: {typed:?}");
        }
        let (mut h, desk, till) = desk_open();
        type_over(&mut h, "");
        leave(&mut h, till);
        assert_eq!(name_now(&h, desk).as_deref(), Some("Desk"), "{way}");
        assert_eq!(h.state().explorer.rename.as_ref().and_then(|r| r.refused.as_deref()), Some(EMPTY), "{way}");
    }
}

/// On the canvas too: a card's name and a note's text left as they were opened write nothing over what an
/// agent wrote meanwhile, and what the person typed is written.
#[test]
fn a_text_on_the_canvas_left_as_it_was_takes_back_nothing() {
    for typed in [None, Some("Typed")] {
        let (mut h, customer, diagram) = diagram_harness();
        let customer = Uuid::parse(&customer).unwrap();
        let card = node_ids(&h).into_iter().min_by(|a, b| rect_of(&h, a).left().total_cmp(&rect_of(&h, b).left())).unwrap();
        let empty = egui::pos2(rect_of(&h, &card).left(), 900.0);
        let at = rect_of(&h, &card).left_top() + egui::vec2(60.0, 30.0);
        double_click(&mut h, at);
        assert_eq!(h.state().canvas.rename.as_ref().map(|r| r.element), Some(customer));
        if let Some(text) = typed {
            type_over(&mut h, text);
        }
        run_in(&mut h, "sketch.class.rename", serde_json::json!({ "class": customer.to_string(), "name": "Buyer" }));
        click(&mut h, empty);
        assert_eq!((name_now(&h, customer).as_deref(), h.state().canvas.rename.is_none()), (Some(typed.unwrap_or("Buyer")), true));

        let note = serde_json::json!({ "diagram": diagram, "text": "Why", "x": 100, "y": 320 });
        let note = h.state_mut().session.as_mut().unwrap().execute("diagram.note", &note).unwrap().value["id"].as_str().unwrap().to_string();
        h.run();
        let at = rect_of(&h, &format!("workspace.canvas.node.{note}")).center();
        (0..2).for_each(|_| click(&mut h, at));
        assert!(h.state().canvas.note_edit.is_some());
        if let Some(text) = typed {
            type_over(&mut h, text);
        }
        run_in(&mut h, "diagram.set-text", serde_json::json!({ "node": note, "text": "Because" }));
        click(&mut h, empty);
        let store = h.state().session.as_ref().unwrap().doc();
        let text = store.get(store.by_uuid(Uuid::parse(&note).unwrap()).unwrap(), archforge_diagram::node::TEXT).unwrap();
        assert_eq!((text.as_str(), h.state().canvas.note_edit.is_none()), (Some(typed.unwrap_or("Because")), true));
    }
}

/// The arrows pressed in the tree are the tree's: a card of the element selected stays where it is, though the
/// canvas had the keys before the click on the row.
#[test]
fn the_trees_arrows_move_no_card() {
    let (mut h, customer, _) = diagram_harness();
    let store = h.state().session.as_ref().unwrap().doc();
    let packages: Vec<Uuid> = sketch_packages(store).into_iter().map(|p| store.uuid(p).unwrap()).collect();
    h.state_mut().explorer.expanded.extend(packages);
    h.run();
    click(&mut h, egui::pos2(700.0, 900.0));
    click_id(&mut h, &format!("workspace.explorer.row.{customer}"));
    assert!(h.state().canvas.focused && h.state().explorer.focused);
    let revision = h.state().session.as_ref().unwrap().revision();
    for pressed in [Key::ArrowDown, Key::ArrowUp, Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
        key(&mut h, pressed, Modifiers::NONE);
        assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "{pressed:?}");
    }
}

/// Turns the wheel over Models until the row whose name is open is out of sight.
fn scroll_away(h: &mut Harness<'static, Shell>) {
    let over = rect_of(h, "workspace.explorer.filter").center() + egui::vec2(0.0, 300.0);
    wheel(h, over, -600.0);
    assert!(!has_id(h, "workspace.explorer.rename"));
}

/// An agent's selection far away and the wheel take the field of a typed name out of sight, and neither writes
/// it. Nor does what the person presses then: Escape and the Edit menu write nothing, and Backspace and Delete,
/// pressed to go on correcting, remove no element.
#[test]
fn a_typed_name_out_of_sight_is_not_written_and_its_element_stays() {
    let select_last: Leave = |h, _| {
        let store = h.state().session.as_ref().unwrap().doc();
        let last = store.uuid(*sketch_packages(store).last().unwrap()).unwrap();
        run_in(h, "view.select", serde_json::json!({ "ids": [last.to_string()] }));
        assert!(!has_id(h, "workspace.explorer.rename"));
    };
    let then: [(&str, Leave); 4] = [
        ("Escape", |h, _| key(h, Key::Escape, Modifiers::NONE)),
        ("the Edit menu", |h, _| click_id(h, "strip.menu.edit")),
        ("Backspace", |h, _| key(h, Key::Backspace, Modifiers::NONE)),
        ("Delete", |h, _| key(h, Key::Delete, Modifiers::NONE)),
    ];
    for (way, away) in [("an agent's selection", select_last), ("the wheel", |h, _| scroll_away(h))] {
        for (pressed, press) in then {
            let (mut h, desk, till) = desk_open();
            h.state_mut().in_window_menu = true;
            h.run();
            type_over(&mut h, "Shop");
            let revision = h.state().session.as_ref().unwrap().revision();
            away(&mut h, till);
            press(&mut h, till);
            h.run();
            assert_eq!(name_now(&h, desk).as_deref(), Some("Desk"), "{way}, {pressed}");
            assert_eq!(h.state().session.as_ref().unwrap().revision(), revision, "{way}, {pressed}");
            assert!(h.state().explorer.delete.is_none(), "{way}, {pressed}");
        }
    }
}

/// A host that keeps the order in which it is told to write and to close, and never says that it has closed.
#[derive(Default)]
struct Told {
    order: std::sync::Mutex<Vec<&'static str>>,
    closing: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<(), String>>>>,
}

impl crate::ProjectHost for Told {
    fn create(&self, _: &std::path::Path, _: &str) -> std::sync::mpsc::Receiver<Result<crate::Opened, crate::CreateError>> {
        std::sync::mpsc::channel().1
    }

    fn write_model(&self, _: &std::path::Path, _: archforge_mof::Frozen, _: &'static archforge_notations::Notations) {
        self.order.lock().unwrap().push("write");
    }

    fn close(&self, _: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.order.lock().unwrap().push("close");
        let (says, said) = std::sync::mpsc::channel();
        self.closing.lock().unwrap().push(says);
        said
    }
}

/// Closing a project and quitting, with a typed name out of sight in Models, write nothing once the close has
/// begun.
#[test]
fn nothing_is_written_after_a_close_has_begun() {
    for quits in [false, true] {
        let (mut h, _, _) = desk_open();
        type_over(&mut h, "Shop");
        scroll_away(&mut h);
        let host = std::sync::Arc::new(Told::default());
        h.state_mut().services.projects = Some(host.clone());
        h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        let revision = h.state().session.as_ref().unwrap().revision();
        if quits {
            h.state_mut().request_quit();
        } else {
            h.state_mut().close_project();
        }
        h.run_steps(4);
        let told = host.order.lock().unwrap().clone();
        assert_eq!((told.contains(&"close"), h.state().quit_confirmed()), (!quits, quits), "{told:?}");
        assert!(quits || told.last() == Some(&"close"), "{told:?}");
        let s = h.state();
        let work = s.session.as_ref().or_else(|| s.tabs[0].parked.as_ref()?.session.as_ref()).unwrap();
        assert_eq!(work.revision(), revision, "quits {quits}");
    }
}

/// F2 on the canvas opens the name of the one card selected in place, as a double click does, and brings a
/// card out of sight to the middle first. Without a card, with two, with a chord, on a note and in an older
/// version it opens nothing; pressed in Models it is the tree's alone (AR-1073).
#[test]
fn f2_on_the_canvas_opens_the_name_of_the_one_card_selected() {
    let (mut h, customer, diagram) = diagram_harness();
    let select = |h: &mut Harness<'static, Shell>, ids: &[&String]| run_in(h, "view.select", serde_json::json!({ "ids": ids }));
    let open = |h: &Harness<'static, Shell>| h.state().canvas.rename.as_ref().map(|r| (r.element.to_string(), r.text.clone()));
    let note = serde_json::json!({ "diagram": diagram, "text": "Why", "x": 100, "y": 320 });
    let note = h.state_mut().session.as_mut().unwrap().execute("diagram.note", &note).unwrap().value["id"].as_str().unwrap().to_string();
    let store = h.state().session.as_ref().unwrap().doc();
    let order = store.alive().find(|o| archforge_core::name_of(store, *o) == "Order").unwrap();
    let order = store.uuid(order).unwrap().to_string();
    let empty = egui::pos2(700.0, 900.0);
    click(&mut h, empty);
    for ids in [&[][..], &[&customer, &order], &[&note]] {
        select(&mut h, ids);
        key(&mut h, Key::F2, Modifiers::NONE);
        assert_eq!(open(&h), None, "{ids:?}");
    }
    select(&mut h, &[&customer]);
    for chord in [Modifiers::COMMAND, Modifiers::ALT] {
        key(&mut h, Key::F2, chord);
        assert_eq!(open(&h), None, "{chord:?}");
    }
    // Far out of sight: brought to the middle, typed over and written as one step.
    h.state_mut().canvas.pan = egui::vec2(-9000.0, 4000.0);
    h.run();
    key(&mut h, Key::F2, Modifiers::NONE);
    assert_eq!(open(&h), Some((customer.clone(), "Customer".into())));
    let canvas = rect_of(&h, "workspace.canvas");
    assert!(canvas.contains_rect(rect_of(&h, "workspace.canvas.rename")), "in sight");
    type_over(&mut h, "Buyer");
    key(&mut h, Key::Enter, Modifiers::NONE);
    let customer = Uuid::parse(&customer).unwrap();
    assert_eq!((name_now(&h, customer).as_deref(), open(&h)), (Some("Buyer"), None));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    assert_eq!(name_now(&h, customer).as_deref(), Some("Customer"), "one step");
    h.run();
    // In Models the same key opens the row's name and no card's.
    let store = h.state().session.as_ref().unwrap().doc();
    let packages: Vec<Uuid> = sketch_packages(store).into_iter().map(|p| store.uuid(p).unwrap()).collect();
    h.state_mut().explorer.expanded.extend(packages);
    h.run();
    click_id(&mut h, &format!("workspace.explorer.row.{customer}"));
    key(&mut h, Key::F2, Modifiers::NONE);
    assert_eq!((h.state().explorer.rename.as_ref().map(|r| r.target), open(&h)), (Some(customer), None));
}

/// The sketch kind of the diagram that shows classes and of the one that shows nothing.
static SHOWING_OR_NOT: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH), &SketchKind(archforge_notations::fake::OUTLINE)];

/// What a diagram does not show is refused aloud where a drag from Models lets it go, naming the element as
/// Models shows it, and nothing is made. What it shows is the kind's to place, and one
/// gone while it was held says nothing (AR-1073).
#[test]
fn a_drop_of_what_the_diagram_does_not_show_says_why() {
    let (mut h, customer, shows) = diagram_harness();
    h.state_mut().kinds = SHOWING_OR_NOT;
    let store = h.state().session.as_ref().unwrap().doc();
    let package = store.uuid(sketch_packages(store)[0]).unwrap();
    let outline = serde_json::json!({ "kind": archforge_notations::fake::OUTLINE, "element": package.to_string(), "name": "Outline" });
    let outline = h.state_mut().session.as_mut().unwrap().execute("diagram.add", &outline).unwrap().value["id"].as_str().unwrap().to_string();
    let customer = Uuid::parse(&customer).unwrap();
    h.state_mut().explorer.expanded.insert(package);
    let revision = h.state().session.as_ref().unwrap().revision();
    // `meanwhile` happens while the row is held over the canvas.
    let drop_there = |h: &mut Harness<'static, Shell>, on: &str, meanwhile: fn(&mut Harness<'static, Shell>, Uuid)| {
        crate::canvas::open(h.state_mut(), Uuid::parse(on).unwrap());
        h.run();
        h.state_mut().canvas.notice = None;
        let (from, to) = (rect_of(h, &format!("workspace.explorer.row.{customer}")).center(), egui::pos2(700.0, 800.0));
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for event in [egui::Event::PointerMoved(from), button(from, true), egui::Event::PointerMoved(to)] {
            h.event(event);
            h.run();
        }
        assert_eq!(h.state().explorer.dragging, Some(customer));
        meanwhile(h, customer);
        h.event(button(to, false));
        h.run();
        h.state().canvas.notice.clone()
    };
    let said = "A diagram of this kind does not show Customer.".to_string();
    assert_eq!(drop_there(&mut h, &outline, |_, _| {}).as_ref(), Some(&said));
    assert!(painted(&h).contains(&said), "at the canvas's top");
    assert_eq!(drop_there(&mut h, &shows, |_, _| {}), None, "a class is the kind's to place there");
    assert_eq!(h.state().session.as_ref().unwrap().revision(), revision);
    let gone = |h: &mut Harness<'static, Shell>, id: Uuid| run_in(h, "element.remove", serde_json::json!({ "ids": [id.to_string()] }));
    assert_eq!((drop_there(&mut h, &outline, gone), name_now(&h, customer)), (None, None), "gone while held");
}
