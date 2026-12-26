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
    selected.and_then(|o| store.uuid(o).ok()).map(|u| u.to_string()).as_deref() == Some(id) && row.is_some_and(|w| w.rect[3] - w.rect[1] > 20.0)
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

/// By the keyboard it does the same, and the row has the keyboard then.
#[test]
fn show_in_models_by_the_keyboard_leaves_it_on_the_row() {
    for pressed in [Key::Enter, Key::Space] {
        let (mut h, _, desk, d) = outline_of_desk();
        h.state_mut().explorer.expanded.clear();
        select(&mut h, &d);
        focus(&mut h, SHOW);
        key(&mut h, pressed, Modifiers::NONE);
        assert!(in_sight(&h, &desk) && has_keyboard(&h, &format!("workspace.explorer.row.{desk}")), "{pressed:?}");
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
