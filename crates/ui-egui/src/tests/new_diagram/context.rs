//! What Properties say of a diagram whose kind tells what it may be of apart (AR-994), and the way from
//! there to its row in Models, with the fake notation's outline and Models tree.

use super::*;
use egui::{Key, Modifiers};

const CONTEXT: &str = "workspace.properties.context";
const SHOW: &str = "workspace.properties.context.show";

fn run_in(h: &mut Harness<'static, Shell>, cmd: &str, params: serde_json::Value) -> String {
    let made = h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap().value;
    h.run();
    made["id"].as_str().unwrap_or_default().to_string()
}

/// A workspace with the packages Sales and Billing, a class Desk in each, and an outline of Billing's Desk
/// selected; gives the ids of Sales, of that Desk and of the outline.
fn outline_of_desk() -> (Harness<'static, Shell>, String, String, String) {
    let mut h = with_packages(ThemeKind::Light, APART_THEN_SKETCH, &["Sales", "Billing"]);
    let packages: Vec<String> = {
        let store = h.state().session.as_ref().unwrap().doc();
        sketch_packages(store).into_iter().map(|p| store.uuid(p).unwrap().to_string()).collect()
    };
    let mut desk = String::new();
    for package in &packages {
        desk = run_in(&mut h, "sketch.class.add", serde_json::json!({ "package": package, "name": "Desk" }));
    }
    let outline = serde_json::json!({ "kind": archforge_notations::fake::OUTLINE, "element": desk, "name": "Goals" });
    let d = run_in(&mut h, "diagram.add", outline);
    select(&mut h, &d);
    (h, packages[0].clone(), desk, d)
}

fn select(h: &mut Harness<'static, Shell>, id: &str) {
    run_in(h, "view.select", serde_json::json!({ "ids": [id] }));
}

/// Whether the row of `id` is selected and whole in sight in Models.
fn in_sight(h: &Harness<'static, Shell>, id: &str) -> bool {
    let selected = h.state().session.as_ref().unwrap().view().selection.first().copied();
    let store = h.state().session.as_ref().unwrap().doc();
    let row = h.state().widgets().iter().find(|w| w.id == format!("workspace.explorer.row.{id}"));
    selected.and_then(|o| store.uuid(o).ok()).map(|u| u.to_string()).as_deref() == Some(id) && row.is_some_and(|w| w.rect[3] - w.rect[1] >= 31.9)
}

/// The kind's word stands under the diagram's title, and its context by path and kind. A diagram of a kind
/// that does not tell its elements apart has its Properties as they were.
#[test]
fn a_kind_that_tells_its_elements_apart_has_them_in_properties() {
    let (mut h, sales, ..) = outline_of_desk();
    let shown = painted(&h);
    for text in ["Outline", "Context", "Billing › Desk", "Class", "Show in Models"] {
        assert!(shown.iter().any(|t| t == text), "{text}: {shown:?}");
    }
    assert!(!shown.iter().any(|t| t.starts_with("Diagram · of")), "{shown:?}");
    assert_eq!(crate::testing::said(&h, CONTEXT).unwrap().0, "Context: Billing › Desk · Class");
    let sketch = run_in(&mut h, "diagram.add", serde_json::json!({ "kind": SKETCH, "element": sales, "name": "Plan" }));
    select(&mut h, &sketch);
    let has = |id: &str| ids(&h).iter().any(|i| i == id);
    assert!(has("workspace.properties.schema") && !has(CONTEXT) && !has(SHOW), "{:?}", ids(&h));
    assert!(painted(&h).iter().any(|t| t == "Diagram · of Sales"), "{:?}", painted(&h));
}

/// Show in Models brings the row into sight each time: from another explorer, with Models folded away, with
/// its package folded since, with a filter that hides it, and scrolled away, though it was the row last shown.
#[test]
fn show_in_models_finds_the_row_whatever_hides_it() {
    let (mut h, sales, desk, d) = outline_of_desk();
    for n in 0..60 {
        run_in(&mut h, "sketch.class.add", serde_json::json!({ "package": sales, "name": format!("Filler {n:02}") }));
    }
    type Hide = fn(&mut Shell);
    let ways: [(&str, Hide); 8] = [
        ("another explorer", |shell| shell.state.show_explorer(crate::state::Explorer::Diagrams)),
        ("folded away", |shell| shell.state.explorer_collapsed = true),
        ("rows folded", |shell| shell.explorer.expanded.clear()),
        // Billing, made last, and not Sales.
        ("its package alone folded", |shell| {
            shell.explorer.expanded.pop_last();
        }),
        ("filtered", |shell| shell.explorer.filter = "filler".into()),
        ("scrolled away", |shell| shell.explorer.scroll.offset = 0.0),
        ("scrolled away, then left", |shell| {
            shell.explorer.scroll.offset = 0.0;
            shell.state.show_explorer(crate::state::Explorer::Diagrams);
        }),
        ("all at once", |shell| {
            shell.explorer.expanded.clear();
            shell.explorer.filter = "filler".into();
            shell.explorer.scroll.offset = 0.0;
            shell.state.show_explorer(crate::state::Explorer::Diagrams);
        }),
    ];
    let open: Vec<_> = sketch_packages(h.state().session.as_ref().unwrap().doc()).into_iter().collect();
    for (way, hide) in ways {
        let all: Vec<_> = open.iter().map(|p| h.state().session.as_ref().unwrap().doc().uuid(*p).unwrap()).collect();
        h.state_mut().explorer.expanded.extend(all);
        // The row last shown is the one asked for, so nothing newly selected brings it back.
        select(&mut h, &desk);
        hide(h.state_mut());
        h.run();
        select(&mut h, &d);
        assert!(!in_sight(&h, &desk), "{way}");
        let open = h.state().explorer.expanded.clone();
        click_id(&mut h, SHOW);
        assert!(in_sight(&h, &desk), "{way}: {:?}", h.state().explorer.scroll);
        assert!(h.state().explorer.expanded.is_superset(&open), "{way}: what was open stays open");
        assert_eq!(h.state().explorer.filter, "", "{way}");
        // The tree has the keys.
        key(&mut h, Key::ArrowUp, Modifiers::NONE);
        assert!(!in_sight(&h, &desk), "{way}: the arrow goes on from it");
    }
}

/// However it was pressed, the tree has the keys after, as after a click on the row: the arrows move the
/// selection and F2 opens the name, though the canvas had the keys before.
#[test]
fn show_in_models_gives_the_tree_its_keys() {
    for pressed in [None, Some(Key::Enter), Some(Key::Space)] {
        let (mut h, _, desk, d) = outline_of_desk();
        h.state_mut().explorer.expanded.clear();
        h.state_mut().canvas.focused = true;
        select(&mut h, &d);
        match pressed {
            None => click_id(&mut h, SHOW),
            Some(pressed) => {
                focus(&mut h, SHOW);
                key(&mut h, pressed, Modifiers::NONE);
            }
        }
        assert!(in_sight(&h, &desk), "{pressed:?}");
        key(&mut h, Key::ArrowUp, Modifiers::NONE);
        assert!(!in_sight(&h, &desk), "{pressed:?}: up");
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        assert!(in_sight(&h, &desk), "{pressed:?}: down");
        key(&mut h, Key::F2, Modifiers::NONE);
        let open = h.state().explorer.rename.as_ref().map(|r| r.target.to_string());
        assert_eq!(open, Some(desk), "{pressed:?}: F2");
    }
}

/// Show in Models, and Open in Models on a card, end a name open in Models, on whichever element and wherever its
/// field is: what the person typed is written, once, whatever an agent called the element meanwhile, and a name
/// left as it was, one refused and one whose element is gone are not. No name stays open and nothing is said, so
/// the arrows go from row to row.
#[test]
fn showing_an_element_in_models_ends_the_name_open_there() {
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Meanwhile {
        Nothing,
        Renamed,
        Removed,
    }
    const OPEN: &str = "workspace.canvas.menu.open";
    let mut cases = Vec::new();
    for act in [SHOW, OPEN] {
        for away in ["", "the rail", "the wheel"] {
            for typed in [None, Some("Shop"), Some("")] {
                // An element removed is not there to be shown, so its name was open on another row.
                for (meanwhile, itself) in [
                    (Meanwhile::Nothing, true),
                    (Meanwhile::Nothing, false),
                    (Meanwhile::Renamed, true),
                    (Meanwhile::Renamed, false),
                    (Meanwhile::Removed, false),
                ] {
                    cases.push((act, away, typed, meanwhile, itself));
                }
            }
        }
    }
    for (act, away, typed, meanwhile, itself) in cases {
        let at = format!("{act}, away by {away:?}, typed {typed:?}, meanwhile {meanwhile:?}, the one shown {itself}");
        let (mut h, sales, desk, d) = outline_of_desk();
        let billing = h.state().session.as_ref().unwrap().doc();
        let billing = billing.uuid(sketch_packages(billing)[1]).unwrap().to_string();
        let plan = run_in(&mut h, "diagram.add", serde_json::json!({ "kind": SKETCH, "element": billing, "name": "Plan" }));
        let card = serde_json::json!({ "diagram": plan, "element": desk, "x": 100, "y": 100, "width": 240, "height": 166 });
        let card = run_in(&mut h, "diagram.place", card);
        crate::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&plan).unwrap());
        for n in 0..40 {
            run_in(&mut h, "sketch.class.add", serde_json::json!({ "package": billing, "name": format!("Filler {n:02}") }));
        }
        let packages = [&sales, &billing].map(|p| archforge_mof::Uuid::parse(p).unwrap());
        h.state_mut().explorer.expanded.extend(packages);
        let named = if itself { desk.clone() } else { run_in(&mut h, "sketch.class.add", serde_json::json!({ "package": sales, "name": "Till" })) };
        select(&mut h, &named);
        click_id(&mut h, &format!("workspace.explorer.row.{named}"));
        assert_eq!(h.state().explorer.rename.as_ref().map(|r| r.target.to_string()).as_ref(), Some(&named), "{at}");
        if let Some(text) = typed {
            key(&mut h, Key::A, Modifiers::COMMAND);
            key(&mut h, Key::Backspace, Modifiers::NONE);
            h.event(egui::Event::Text(text.into()));
            h.run();
        }
        let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
        let mut before = revision(&h);
        match away {
            "the rail" => click_id(&mut h, "workspace.explorers.diagrams"),
            "the wheel" => {
                let over = rect_of(&h, "workspace.explorer.filter").center() + egui::vec2(0.0, 300.0);
                wheel(&mut h, over, -900.0);
            }
            _ => {}
        }
        assert_eq!(ids(&h).iter().any(|i| i == "workspace.explorer.rename"), away.is_empty(), "{at}");
        match meanwhile {
            Meanwhile::Nothing => {}
            Meanwhile::Renamed => {
                run_in(&mut h, "sketch.class.rename", serde_json::json!({ "class": named, "name": "Counter" }));
                before += 1;
            }
            Meanwhile::Removed => {
                run_in(&mut h, "element.remove", serde_json::json!({ "ids": [named] }));
                before += 1;
            }
        }
        if act == SHOW {
            select(&mut h, &d);
        } else {
            let at = rect_of(&h, &format!("workspace.canvas.node.{card}")).left_top() + egui::vec2(60.0, 100.0);
            right_click(&mut h, at);
            // The fake kind has a menu for some cards alone, by their names, which the cases change.
            let [node, element] = [&card, &desk].map(|id| archforge_mof::Uuid::parse(id).unwrap());
            h.state_mut().canvas.menu = Some(crate::editing::ElementMenu { node, element, at });
            h.run();
        }
        click_id(&mut h, act);
        assert!(in_sight(&h, &desk), "{at}");
        let store = h.state().session.as_ref().unwrap().doc();
        let name =
            store.by_uuid(archforge_mof::Uuid::parse(&named).unwrap()).filter(|o| store.is_alive(*o)).map(|o| archforge_core::name_of(store, o));
        let kept = match meanwhile {
            Meanwhile::Nothing if itself => Some("Desk"),
            Meanwhile::Nothing => Some("Till"),
            Meanwhile::Renamed => Some("Counter"),
            Meanwhile::Removed => None,
        };
        let written = typed == Some("Shop") && kept.is_some();
        assert_eq!(name.as_deref(), if written { Some("Shop") } else { kept }, "{at}");
        assert_eq!(revision(&h), before + u64::from(written), "{at}");
        assert!(h.state().explorer.rename.is_none(), "{at}");
        assert_eq!((&h.state().explorer.notice, &h.state().canvas.notice), (&None, &None), "{at}");
        // Show in Models gives the tree the keys. Open in Models leaves them with the canvas it was picked on, so
        // a click on a row comes first, its package's, which the one shown follows.
        let on = match act {
            SHOW => Key::ArrowUp,
            _ => {
                click_id(&mut h, &format!("workspace.explorer.row.{billing}"));
                Key::ArrowDown
            }
        };
        key(&mut h, on, Modifiers::NONE);
        assert_eq!(in_sight(&h, &desk), act == OPEN, "{at}: the arrow goes on");
    }
}

/// The key that pressed Show in Models opens no name while it is held down and repeats, however long and from
/// whichever explorer; what is typed then goes nowhere, and Enter pressed anew opens the name, as after a click.
#[test]
fn a_key_held_on_show_in_models_opens_no_name() {
    use crate::state::Explorer;
    let event = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    for (held, from) in [Key::Enter, Key::Space].into_iter().flat_map(|key| [Explorer::Models, Explorer::Diagrams].map(|from| (key, from))) {
        for (idle, repeats) in [(0, 1), (0, 2), (0, 6), (3, 1), (3, 5)] {
            let at = format!("{held:?} from {from:?}, {repeats} times after {idle} frames");
            let (mut h, _, desk, d) = outline_of_desk();
            h.state_mut().state.show_explorer(from);
            select(&mut h, &d);
            focus(&mut h, SHOW);
            h.event(event(held, true));
            h.step();
            h.run_steps(idle);
            for n in 0..repeats {
                h.event(event(held, true));
                if held == Key::Space {
                    h.event(egui::Event::Text(" ".into()));
                }
                h.step();
                assert!(h.state().explorer.rename.is_none(), "{at}: {n}");
            }
            h.event(event(held, false));
            h.event(egui::Event::Text("Note".into()));
            h.run();
            assert!(h.state().explorer.rename.is_none() && in_sight(&h, &desk), "{at}: let go");
            key(&mut h, Key::Enter, Modifiers::NONE);
            assert_eq!(h.state().explorer.rename.as_ref().map(|r| (r.target.to_string(), r.text.as_str())), Some((desk, "Desk")), "{at}");
        }
    }
}

/// Skills, which show nothing of the context below, say in the line under the name what the diagram is of, so
/// two of one name and kind are told apart there; Properties say the kind there.
#[test]
fn skills_say_what_a_diagram_is_of() {
    let (mut h, sales, _, of_desk) = outline_of_desk();
    let outline = serde_json::json!({ "kind": archforge_notations::fake::OUTLINE, "element": sales, "name": "Goals" });
    let of_sales = run_in(&mut h, "diagram.add", outline);
    for (d, of) in [(of_desk, "Desk"), (of_sales, "Sales")] {
        select(&mut h, &d);
        for (panel, line, not) in [
            (crate::state::Panel::Skills, format!("Diagram · of {of}"), "Outline"),
            (crate::state::Panel::Properties, "Outline".into(), "Diagram · of"),
        ] {
            h.state_mut().state.show_panel(panel);
            h.run();
            let shown = painted(&h);
            assert!(shown.contains(&line) && !shown.iter().any(|t| t.starts_with(not)), "{panel:?}: {shown:?}");
        }
    }
}

/// With more rows open than Models draws, the others fold so that the one asked for shows.
#[test]
fn a_row_past_the_most_models_draws_is_shown() {
    let (mut h, sales, desk, d) = outline_of_desk();
    {
        let session = h.state_mut().session.as_mut().unwrap();
        for n in 0..2001 {
            session.execute("sketch.class.add", &serde_json::json!({ "package": sales, "name": format!("Filler {n}") })).unwrap();
        }
    }
    let sales = archforge_mof::Uuid::parse(&sales).unwrap();
    h.state_mut().explorer.expanded.insert(sales);
    select(&mut h, &d);
    click_id(&mut h, SHOW);
    assert!(in_sight(&h, &desk));
    assert!(!h.state().explorer.expanded.contains(&sales));
}

/// Where Models has no row for what a diagram is of, nothing offers to go there.
#[test]
fn what_models_does_not_list_is_not_shown_there() {
    let (mut h, ..) = outline_of_desk();
    h.state_mut().notation_uis = NO_UIS;
    // Another revision of the model, as what was read of this one is kept.
    run_in(&mut h, "sketch.package.add", serde_json::json!({ "name": "Stock" }));
    let d = h.state().session.as_ref().unwrap().doc();
    let d = d.alive().find(|o| d.class_of(*o) == Ok(archforge_diagram::DIAGRAM)).and_then(|o| d.uuid(o).ok()).unwrap().to_string();
    select(&mut h, &d);
    assert!(ids(&h).iter().any(|i| i == CONTEXT) && !ids(&h).iter().any(|i| i == SHOW), "{:?}", ids(&h));
}

/// What the context reads as is worked out once for each state of the model, and not for each frame.
#[test]
fn the_context_is_read_once_for_a_state_of_the_model() {
    let (mut h, _, _, d) = outline_of_desk();
    // The Models tree, which asks for rows too, is not shown.
    h.state_mut().state.show_explorer(crate::state::Explorer::Diagrams);
    h.run();
    let asked = |h: &mut Harness<'static, Shell>| {
        SKETCH_TREES.set(0);
        h.run_steps(3);
        SKETCH_TREES.get()
    };
    assert_eq!(asked(&mut h), 0);
    let rename = serde_json::json!({ "diagram": d, "name": "Aims" });
    h.state_mut().session.as_mut().unwrap().execute("diagram.rename", &rename).unwrap();
    assert_eq!(asked(&mut h), 2, "each package once");
}
