//! A name typed in place, in Models and on a card, and a note's text: what is written of it when an agent
//! changes the model meanwhile, and what becomes of it when its field goes (AR-994).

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

/// A workspace with two packages, the name of the first, Desk, open in Models as F2 opens it; gives both.
fn desk_open() -> (Harness<'static, Shell>, Uuid, Uuid) {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    for name in ["Desk", "Till"] {
        run_in(&mut h, "sketch.package.add", serde_json::json!({ "name": name }));
    }
    let store = h.state().session.as_ref().unwrap().doc();
    let [desk, till] = sketch_packages(store)[..] else { panic!("two packages") };
    let (desk, till) = (store.uuid(desk).unwrap(), store.uuid(till).unwrap());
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

/// Every way the field of a name open in Models goes.
const LEFT_BY: [(&str, Leave); 8] = [
    ("the rail", |h, _| click_id(h, "workspace.explorers.diagrams")),
    ("folding Models away", |h, _| h.state_mut().state.explorer_collapsed = true),
    ("another element shown", |h, till| crate::explorer::show(h.state_mut(), till)),
    ("another element shown from Diagrams", |h, till| {
        click_id(h, "workspace.explorers.diagrams");
        crate::explorer::show(h.state_mut(), till);
    }),
    ("a filter without its row", |h, _| h.state_mut().explorer.filter = "till".into()),
    ("a filter typed", |h, _| {
        click_id(h, "workspace.explorer.filter");
        h.event(egui::Event::Text("till".into()));
    }),
    ("Home and back", |h, _| {
        h.state_mut().go_home();
        h.run();
        h.state_mut().activate(0);
    }),
    ("Home by its tab, and back", |h, _| {
        click_id(h, "workspace.header.home");
        h.state_mut().activate(0);
    }),
];

/// However its field goes, a name open in Models ends: what the person typed is written, once, whatever an
/// agent called the element meanwhile; a name left as it was writes nothing over that; one refused is given
/// up, and why is said. Nothing stays open out of sight, so the arrow keys and a switch of branches are free.
#[test]
fn a_name_open_in_models_ends_as_its_field_goes() {
    #[derive(Debug, Clone, Copy)]
    enum Meanwhile {
        Nothing,
        Renamed,
        Removed,
    }
    for (way, leave) in LEFT_BY {
        for typed in [None, Some("Shop"), Some("")] {
            for meanwhile in [Meanwhile::Nothing, Meanwhile::Renamed, Meanwhile::Removed] {
                let at = format!("{way}, typed {typed:?}, meanwhile {meanwhile:?}");
                let (mut h, desk, till) = desk_open();
                if let Some(text) = typed {
                    type_over(&mut h, text);
                }
                match meanwhile {
                    Meanwhile::Nothing => {}
                    Meanwhile::Renamed => {
                        run_in(&mut h, "sketch.package.rename", serde_json::json!({ "package": desk.to_string(), "name": "Counter" }))
                    }
                    Meanwhile::Removed => run_in(&mut h, "element.remove", serde_json::json!({ "ids": [desk.to_string()] })),
                }
                let (before, revision) = (name_now(&h, desk), h.state().session.as_ref().unwrap().revision());
                assert!(h.state().explorer.rename.is_some() || matches!(meanwhile, Meanwhile::Removed), "{at}");
                leave(&mut h, till);
                h.run();
                let written = typed == Some("Shop") && before.is_some();
                assert_eq!(name_now(&h, desk), if written { Some("Shop".into()) } else { before.clone() }, "{at}");
                assert_eq!(h.state().session.as_ref().unwrap().revision(), revision + u64::from(written), "{at}");
                assert!(h.state().explorer.rename.is_none() && !h.state().editing(), "{at}");
                let said = [&h.state().explorer.notice, &h.state().canvas.notice].into_iter().flatten().next().cloned();
                assert_eq!(said.as_deref(), (typed == Some("") && before.is_some()).then_some(EMPTY), "{at}");
            }
        }
    }
}

/// So does a name in sight: Enter, a click on another row or on the canvas writes one that the person changed,
/// and leaves an agent's name where they did not, blanks aside. One refused stays, to be corrected.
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
