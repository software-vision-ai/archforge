//! A diagram's type within its kind in the window (AR-957): New diagram asks for it after the kind
//! for a kind with types and skips it for one without, the Diagrams explorer says each diagram's,
//! Properties changes it in one undo step, and Versions says a change of it in the kind's words.
//! The sketch kind has types, a rough sketch and a neat one ([`SKETCH_TYPES`]), as the fake
//! notation has ([`archforge_notations::fake::TYPES`]); the second sketch's kind has none.

use super::*;

/// The sketch's kind, which has types, then the second sketch's, which has none.
static TYPED_THEN_NOT: &[&dyn crate::kinds::DiagramKind] = &[&SketchKind(SKETCH), &SECOND_SKETCH_KINDS[0]];

/// A workspace with a sketch package, Sales, and the kinds [`TYPED_THEN_NOT`]; gives Sales's id.
fn with_sales(theme: ThemeKind) -> (Harness<'static, Shell>, String) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    h.state_mut().kinds = TYPED_THEN_NOT;
    let sales = sketch_run(&mut h, "sketch.package.add", serde_json::json!({ "name": "Sales" }));
    h.run();
    (h, sales)
}

/// Runs `cmd` on the open session; gives the id it answers, if any.
fn sketch_run(h: &mut Harness<'static, Shell>, cmd: &str, params: serde_json::Value) -> String {
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute(cmd, &params).unwrap().value["id"].as_str().unwrap_or_default().to_string()
}

/// The step New diagram is at, if it is open.
fn step(h: &Harness<'static, Shell>) -> Option<crate::diagrams::Step> {
    h.state().diagrams.new.as_ref().map(|n| n.step)
}

/// The type `diagram.get` answers for the diagram `d`.
fn type_of(h: &mut Harness<'static, Shell>, d: &str) -> serde_json::Value {
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("diagram.get", &serde_json::json!({ "diagram": d })).unwrap().value["type"].clone()
}

/// New diagram asks a kind with types for its type after the kind: step 1 counts three steps, step
/// 2 has a card for each type, the default chosen, and the title names the kind; the type picked
/// names step 3, Back from there keeps it, and Create makes a diagram of it, as `diagram.get` reads.
#[test]
fn new_diagram_asks_the_type_after_the_kind_and_makes_a_diagram_of_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = with_sales(theme);
        click_id(&mut h, "workspace.tabs.add");
        assert_eq!(step(&h), Some(crate::diagrams::Step::Kind), "{theme:?}");
        assert!(painted_has(&h, "Step 1 of 3 · Choose what the diagram shows"), "{theme:?}: {:?}", painted(&h));
        click_id(&mut h, "workspace.new-diagram.continue");
        assert_eq!(step(&h), Some(crate::diagrams::Step::Type), "{theme:?}");
        for text in ["New sketch", "Step 2 of 3 · Choose the type of diagram", "Rough sketch", "Lines drawn in haste.", "Neat sketch"] {
            assert!(painted_has(&h, text), "{theme:?}: {text} in {:?}", painted(&h));
        }
        assert!(super::spoken::dialog_called(&h, "New sketch"), "{theme:?}: said by the step's title (AR-1014)");
        assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.ty), Some("rough"), "{theme:?}: the default chosen");
        click_id(&mut h, "workspace.new-diagram.diagram-type.neat");
        click_id(&mut h, "workspace.new-diagram.continue");
        assert_eq!(step(&h), Some(crate::diagrams::Step::Details), "{theme:?}");
        assert!(painted_has(&h, "New neat sketch") && painted_has(&h, "Step 3 of 3 · Name it and say what it is of"), "{theme:?}: {:?}", painted(&h));
        assert!(super::spoken::dialog_called(&h, "New neat sketch"), "{theme:?}: and by this one's");
        click_id(&mut h, "workspace.new-diagram.back");
        assert_eq!(step(&h), Some(crate::diagrams::Step::Type), "{theme:?}: Back goes to the types");
        assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.ty), Some("neat"), "{theme:?}: the type kept");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(step(&h), Some(crate::diagrams::Step::Details), "{theme:?}: Enter goes on");
        click_id(&mut h, "workspace.new-diagram.create");
        assert_eq!(step(&h), None, "{theme:?}: made");
        let d = h.state().canvas.active.unwrap().to_string();
        assert_eq!(type_of(&mut h, &d), "neat", "{theme:?}: of the type chosen");
    }
}

/// A kind without types goes from the kind to its details, step 1 counting two steps, and Back
/// returns to the kinds; a double click on a card with types goes on to its types.
#[test]
fn new_diagram_skips_the_type_for_a_kind_without_types() {
    let (mut h, _) = with_sales(ThemeKind::Light);
    click_id(&mut h, "workspace.tabs.add");
    click_id(&mut h, "workspace.new-diagram.type.test.second");
    assert!(painted_has(&h, "Step 1 of 2 · Choose what the diagram shows"), "{:?}", painted(&h));
    click_id(&mut h, "workspace.new-diagram.continue");
    assert_eq!(step(&h), Some(crate::diagrams::Step::Details), "no type step");
    assert!(painted_has(&h, "Step 2 of 2 · Name it and say what it is of"), "{:?}", painted(&h));
    assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.ty), None, "no type");
    click_id(&mut h, "workspace.new-diagram.back");
    assert_eq!(step(&h), Some(crate::diagrams::Step::Kind), "Back goes to the kinds");
    // Half a second on, so Back's click and the two that follow are no triple click.
    for _ in 0..30 {
        h.step();
    }
    let at = rect_of(&h, &format!("workspace.new-diagram.type.{SKETCH}")).center();
    double_click(&mut h, at);
    assert_eq!(step(&h), Some(crate::diagrams::Step::Type), "a double click on a kind with types goes on to them");
    assert_eq!(h.state().diagrams.new.as_ref().and_then(|n| n.ty), Some("rough"), "its default chosen");
}

/// A group's `+` of a kind with types opens New diagram on the type step, Back before it.
#[test]
fn a_groups_plus_opens_on_the_type_step() {
    let (mut h, _) = with_sales(ThemeKind::Light);
    h.state_mut().state.explorer = crate::state::Explorer::Diagrams;
    h.run();
    click_id(&mut h, &crate::diagrams::add_id(SKETCH));
    assert_eq!(step(&h), Some(crate::diagrams::Step::Type));
    click_id(&mut h, "workspace.new-diagram.back");
    assert_eq!(step(&h), Some(crate::diagrams::Step::Kind));
}

/// The Diagrams explorer says each diagram's type at its row's right, in its kind's words, its
/// default too; a diagram of a kind without types says none. In both appearances.
#[test]
fn the_explorer_row_says_the_diagrams_type() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales) = with_sales(theme);
        let rough = sketch_run(&mut h, "diagram.add", serde_json::json!({ "kind": SKETCH, "element": sales, "name": "Quick" }));
        let neat = sketch_run(&mut h, "diagram.add", serde_json::json!({ "kind": SKETCH, "element": sales, "name": "Careful", "type": "neat" }));
        h.state_mut().state.explorer = crate::state::Explorer::Diagrams;
        h.run();
        let row = |h: &Harness<'static, Shell>, d: &str| {
            let texts: Vec<String> =
                texts_in(h, rect_of(h, &format!("workspace.diagrams.row.{d}")).expand2(egui::vec2(0.0, 8.0))).into_iter().map(|(t, _)| t).collect();
            texts
        };
        assert_eq!(row(&h, &rough), ["Rough sketch", "Quick"], "{theme:?}: the default's type");
        assert_eq!(row(&h, &neat), ["Neat sketch", "Careful"], "{theme:?}");
        sketch_run(&mut h, "diagram.set-type", serde_json::json!({ "diagram": rough, "type": "neat" }));
        h.run();
        assert_eq!(row(&h, &rough), ["Neat sketch", "Quick"], "{theme:?}: follows the model");
    }
}

/// Properties shows a diagram's type in a select of its kind's types; another picked changes it
/// through `diagram.set-type` in one undo step, which changes nothing else; the one it has, picked
/// again, changes nothing.
#[test]
fn properties_changes_a_diagrams_type_in_one_undo_step() {
    let (mut h, sales) = with_sales(ThemeKind::Light);
    let d = sketch_run(&mut h, "diagram.add", serde_json::json!({ "kind": SKETCH, "element": sales, "name": "Quick" }));
    sketch_run(&mut h, "view.select", serde_json::json!({ "ids": [d] }));
    h.state_mut().state.show_panel(crate::state::Panel::Properties);
    h.run();
    let field = rect_of(&h, "workspace.properties.type");
    let shown: Vec<String> =
        texts_in(&h, field.expand2(egui::vec2(0.0, 18.0)).translate(egui::vec2(0.0, -9.0))).into_iter().map(|(t, _)| t).collect();
    assert_eq!(shown, ["Type", "Rough sketch"], "its label and its type");
    let undo_label = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().undo_label().map(str::to_string);
    let undo_before = undo_label(&h);
    let alive = h.state().session.as_ref().unwrap().doc().alive().count();
    click_id(&mut h, "workspace.properties.type");
    let rows: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with("workspace.properties.type.")).collect();
    assert_eq!(rows.len(), 2, "a row for each type: {rows:?}");
    click_id(&mut h, &rows[1]);
    assert_eq!(type_of(&mut h, &d), "neat", "changed");
    assert_eq!(undo_label(&h).as_deref(), Some("Set diagram type"), "one step of its own");
    assert_eq!(h.state().panels.notice, None);
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(type_of(&mut h, &d), "rough", "one undo brings the old type back");
    assert_eq!(undo_label(&h), undo_before, "and nothing before it");
    assert_eq!(h.state().session.as_ref().unwrap().doc().alive().count(), alive, "nothing else made or left");
    // The one it has, picked again, changes nothing.
    click_id(&mut h, "workspace.properties.type");
    click_id(&mut h, &rows[0]);
    assert_eq!(undo_label(&h), undo_before, "no step for the type it has");
}

/// New diagram opened from + and gone through by keyboard alone: once it is made nothing has the
/// keyboard, so Undo is the model's at once and takes it back; cancelled, + has the keyboard again.
/// In light and dark (AR-1014).
#[test]
fn a_diagram_made_by_keyboard_can_be_undone_at_once() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = with_sales(theme);
        let add = "workspace.tabs.add";
        focus_on(&mut h, add);
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        assert_eq!(step(&h), Some(crate::diagrams::Step::Kind), "{theme:?}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.run();
        assert!(step(&h).is_none() && focused_on(&h, add), "{theme:?}: cancelled, + has the keyboard again");
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        for _ in 0..2 {
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        }
        assert_eq!(step(&h), Some(crate::diagrams::Step::Details), "{theme:?}");
        focus_on(&mut h, "workspace.new-diagram.create");
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        h.run();
        assert!(step(&h).is_none() && h.state().canvas.active.is_some(), "{theme:?}: made");
        assert_eq!(h.ctx.memory(|m| m.focused()), None, "{theme:?}: nothing has the keyboard");
        assert!(crate::actions::available(h.state(), crate::actions::UNDO), "{theme:?}: Undo takes it back");
    }
}

/// Enter on a + opens New diagram and is not read again by the dialog it opens: from the tab strip at
/// the kinds, from a group of Diagrams whose kind has no types at the details, with nothing asked of the
/// model; nor does it while it is held down, and the next Enter is the dialog's. In light and dark (AR-1019).
#[test]
fn enter_on_a_plus_only_opens_new_diagram() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = with_sales(theme);
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        h.run();
        let made = h.state().session.as_ref().unwrap().token();
        let plain = h.state().kinds.iter().find(|k| k.types().is_empty()).map(|k| format!("workspace.diagrams.group.{}.add", k.kind()));
        for (plus, at) in [("workspace.tabs.add".to_string(), crate::diagrams::Step::Kind), (plain.unwrap(), crate::diagrams::Step::Details)] {
            focus_on(&mut h, &plus);
            let enter =
                |pressed, repeat| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat, modifiers: egui::Modifiers::NONE };
            for repeat in [false, true, true, true] {
                h.event(enter(true, repeat));
                h.step();
                assert_eq!(step(&h), Some(at), "{theme:?}: {plus}, held: {repeat}");
            }
            if at == crate::diagrams::Step::Kind {
                // Let go and pressed again within one frame, it is a new press.
                h.input_mut().events.extend([enter(false, false), enter(true, false)]);
                h.step();
                assert_ne!(step(&h), Some(at), "{theme:?}: pressed again");
                h.event(enter(false, false));
                h.run();
                key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
                h.run();
                focus_on(&mut h, &plus);
                key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
                assert_eq!(step(&h), Some(at), "{theme:?}: open again");
            }
            h.event(enter(false, false));
            h.run();
            // The engine refuses the kind without types, so an answered step shows as a refusal.
            assert_eq!(h.state().diagrams.new.as_ref().unwrap().refusal(), None, "{theme:?}: {plus} asked for nothing");
            assert_eq!(h.state().session.as_ref().unwrap().token(), made, "{theme:?}: {plus} made nothing");
            if at == crate::diagrams::Step::Kind {
                key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
                assert_ne!(step(&h), Some(at), "{theme:?}: the next Enter goes on");
            }
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            h.run();
        }
    }
}

/// Enter in New diagram's name field makes the diagram under the name typed, as Create does; without
/// a name it is refused and the field keeps the keyboard. In light and dark (AR-1017).
#[test]
fn enter_in_the_name_field_makes_the_diagram() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = with_sales(theme);
        focus_on(&mut h, "workspace.tabs.add");
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        for _ in 0..2 {
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        }
        h.run();
        let name = "workspace.new-diagram.name";
        assert!(step(&h) == Some(crate::diagrams::Step::Details) && focused_on(&h, name), "{theme:?}: the name has the keyboard");
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        let refused = h.state().diagrams.new.as_ref().and_then(|n| n.refusal().map(str::to_string));
        assert!(refused.is_some() && focused_on(&h, name), "{theme:?}: without a name it is refused, and can be typed");
        h.event(egui::Event::Text("Typed".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        assert_eq!(step(&h), None, "{theme:?}: made");
        let s = h.state().session.as_ref().unwrap();
        let shown = h.state().canvas.active.and_then(|d| s.doc().by_uuid(d)).map(|d| archforge_core::name_of(s.doc(), d));
        assert_eq!(shown.as_deref(), Some("Typed"), "{theme:?}: opened under the name typed");
    }
}
