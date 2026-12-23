//! The default-deletion dialog keeps the keyboard (AR-656): Tab and Shift+Tab go round its own
//! controls alone, Enter in its select's open menu picks and never confirms, Escape closes the menu
//! before the dialog, and no key reaches the canvas or the Diagrams explorer behind it.

use egui::{Key, Modifiers};

use super::*;

/// [`defaulted`] with the sketch's screens, a class [`SKETCH_HELD`] of sales placed on Sales
/// details, which is open with the class selected and the canvas holding the keys, so the sketch
/// writes down any Delete or K the canvas is given; checked to reach it before the dialog opens.
fn behind_the_dialog(theme: ThemeKind) -> (Harness<'static, Shell>, [archforge_mof::Uuid; 4]) {
    let (mut h, made) = defaulted(theme, false);
    h.state_mut().kinds = SKETCH_KINDS;
    h.state_mut().notation_uis = SKETCH_UIS;
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let sales = st.uuid(crate::diagrams::owner_of(st, st.by_uuid(made[0]).unwrap()).unwrap()).unwrap().to_string();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let held = run("sketch.class.add", serde_json::json!({ "package": sales, "name": SKETCH_HELD }));
    let details = made[1].to_string();
    run("diagram.place", serde_json::json!({ "diagram": details, "element": held, "x": 100, "y": 100, "width": 240, "height": 166 }));
    crate::canvas::open(h.state_mut(), made[1]);
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [held] })).unwrap();
    h.run();
    let at = rect_of(&h, "workspace.canvas").center();
    h.event(egui::Event::PointerMoved(at));
    h.state_mut().canvas.focused = true;
    key(&mut h, Key::K, Modifiers::NONE);
    assert_eq!(sketch_calls(), ["sketch key"], "{theme:?}: the canvas takes K before the dialog opens");
    SKETCH_CALLS.with_borrow_mut(Vec::clear);
    (h, made)
}

/// What a key behind the dialog would change: the revision, the step to undo, unsaved work, the
/// selection, and what the canvas was given.
fn untouched(h: &Harness<'static, Shell>) -> ((u64, Option<String>, bool), Vec<archforge_mof::Obj>, Vec<String>) {
    (written(h), h.state().session.as_ref().unwrap().view().selection.clone(), sketch_calls())
}

/// Presses `k` with `m`, then, unless the name field has the keyboard, whose keys they are, the
/// keys the canvas and the explorer would take; says which of the dialog's parts has the keyboard
/// after `k`.
fn press(h: &mut Harness<'static, Shell>, k: Key, m: Modifiers) -> Option<String> {
    key(h, k, m);
    let on = focused(h);
    if on.as_deref() == Some(delete_default("newName").as_str()) {
        return Some("newName".into());
    }
    for behind in [Key::K, Key::Delete, Key::Backspace] {
        key(h, behind, Modifiers::NONE);
    }
    h.event(egui::Event::Text("k".into()));
    h.run();
    assert_eq!(focused(h), on, "the keys behind move no keyboard");
    on.and_then(|id| id.strip_prefix(&delete_default("")).map(str::to_string))
}

/// How a screen reader reads the control named `label`: its role, and whether it is open, for a
/// select.
fn read_as(h: &Harness<'static, Shell>, label: &str) -> (egui::accesskit::Role, Option<bool>) {
    use egui_kittest::kittest::{NodeT, Queryable};
    let node = h.get_by_label(label).accesskit_node().data().clone();
    (node.role(), node.is_expanded())
}

/// A key-by-key journey: Tab and Shift+Tab go round the select and Cancel deletion while Confirm is
/// off, then also the name field and Confirm once it is on, wrapping at both ends; Enter opens the
/// select's menu, which then holds the keys, the arrows reaching a row and Enter picking it, never
/// confirming, also once Confirm is on; Escape closes the menu, the next Escape
/// the dialog; Enter on Confirm runs it. Until then the canvas and the rows behind get nothing:
/// the revision, the undo step, the selection and the canvas's keys stay as they were. Each stop
/// has its accessible name and role: the select its label and value, as a button open or shut
/// with its menu, the name field its label, and the buttons their words (AR-656).
#[test]
fn the_default_deletion_dialog_keeps_the_keyboard_key_by_key() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, _]) = behind_the_dialog(theme);
        let before = untouched(&h);
        let row = format!("workspace.diagrams.row.{sales}");
        focus_on(&mut h, &row);
        key(&mut h, Key::Delete, Modifiers::NONE);
        assert!(h.state().diagrams.delete.is_some(), "{theme:?}: Delete on the default's row opens the dialog");
        assert_eq!(focused(&h).as_deref(), Some(delete_default("replacement").as_str()), "{theme:?}: the select has it");
        use egui::accesskit::Role::{Button, TextInput};
        assert_eq!(read_as(&h, "Replacement: Choose a diagram"), (Button, Some(false)), "{theme:?}");
        assert_eq!(read_as(&h, "Cancel deletion"), (Button, None), "{theme:?}");
        assert_eq!(read_as(&h, "Replace default and delete diagram"), (Button, None), "{theme:?}");
        let tab = Modifiers::NONE;
        let back = Modifiers::SHIFT;
        let walked = |h: &mut Harness<'static, Shell>, keys: &[Modifiers]| keys.iter().map(|m| press(h, Key::Tab, *m)).collect::<Vec<_>>();
        let on = |parts: &[&str]| parts.iter().map(|p| Some(p.to_string())).collect::<Vec<_>>();
        // Confirm off: the select and Cancel deletion alone, round both ways.
        assert_eq!(walked(&mut h, &[tab, tab, back, back]), on(&["cancel", "replacement", "cancel", "replacement"]), "{theme:?}");
        let confirm = |h: &Harness<'static, Shell>| h.get_by_label("Replace default and delete diagram").accesskit_node().data().clone();
        let why = "Choose the diagram that takes its place.";
        assert!(painted_times(&h, why) == 1 && confirm(&h).description() == Some(why), "{theme:?}: its reason is text and its description");
        // Enter opens the menu, the arrow reaches Sales details and Enter picks it, confirming nothing.
        assert_eq!(press(&mut h, Key::Enter, Modifiers::NONE), None, "{theme:?}: the open menu holds the keys");
        assert!(h.state().panels.menu.is_some(), "{theme:?}: Enter opens the menu");
        assert_eq!(read_as(&h, "Replacement: Choose a diagram"), (Button, Some(true)), "{theme:?}: read as open");
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        key(&mut h, Key::Enter, Modifiers::NONE);
        let open = h.state().diagrams.delete.clone().expect("Enter in the menu keeps the dialog");
        assert_eq!((open.replacement, h.state().panels.menu), (Some(details), None), "{theme:?}");
        assert_eq!(focused(&h).as_deref(), Some(delete_default("replacement").as_str()), "{theme:?}: back on the select");
        // Confirm on: Tab reaches it; in the menu opened by a click, Enter picks Sales notes alone.
        assert_eq!(walked(&mut h, &[tab, tab]), on(&["cancel", "confirm"]), "{theme:?}");
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        key(&mut h, Key::ArrowDown, Modifiers::NONE);
        key(&mut h, Key::Enter, Modifiers::NONE);
        let open = h.state().diagrams.delete.clone().expect("Enter in the menu never confirms");
        assert_eq!((open.replacement, untouched(&h)), (Some(notes), before.clone()), "{theme:?}");
        assert_eq!(walked(&mut h, &[back, back, tab]), on(&["confirm", "cancel", "confirm"]), "{theme:?}: round the back way");
        // Escape closes the open menu first, the next Escape the dialog.
        click(&mut h, select);
        assert_eq!(press(&mut h, Key::Escape, Modifiers::NONE).as_deref(), Some("replacement"), "{theme:?}: the menu goes, the dialog stays");
        assert!(h.state().panels.menu.is_none() && h.state().diagrams.delete.is_some(), "{theme:?}");
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert!(h.state().diagrams.delete.is_none(), "{theme:?}: the next Escape cancels");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing reached what is behind");
        // With the name field: Create empty replacement…, the last of four items, by the keyboard.
        focus_on(&mut h, &row);
        key(&mut h, Key::Delete, Modifiers::NONE);
        key(&mut h, Key::Enter, Modifiers::NONE);
        for _ in 0..4 {
            key(&mut h, Key::ArrowDown, Modifiers::NONE);
        }
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert_eq!(focused(&h).as_deref(), Some(delete_default("newName").as_str()), "{theme:?}: the name field has it");
        assert_eq!(read_as(&h, "New diagram name"), (TextInput, None), "{theme:?}");
        assert_eq!(read_as(&h, "Replacement: Create empty replacement…"), (Button, Some(false)), "{theme:?}");
        assert_eq!(walked(&mut h, &[tab, tab, tab, back]), on(&["cancel", "replacement", "newName", "replacement"]), "{theme:?}");
        assert_eq!(walked(&mut h, &[tab]), on(&["newName"]), "{theme:?}");
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        assert_eq!(walked(&mut h, &[tab, tab, tab, back]), on(&["cancel", "confirm", "replacement", "confirm"]), "{theme:?}");
        assert_eq!(h.state().diagrams.delete.as_ref().map(|d| d.name.as_str()), Some("Sales 2"), "{theme:?}: typing on Confirm adds nothing");
        assert_eq!(untouched(&h), before, "{theme:?}: nothing reached what is behind");
        // Enter on Confirm runs it, one step.
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert!(h.state().diagrams.delete.is_none() && diagrams_named(&h, "Sales 2") == 1, "{theme:?}: confirmed");
        assert_eq!((written(&h).0, sketch_calls()), (before.0.0 + 1, vec![]), "{theme:?}: one step, the canvas given nothing");
    }
}

/// In a narrow window the dialog's actions stay inside it and the window, side by side, and Tab
/// reaches both, with the name field shown; in light and dark (AR-656).
#[test]
fn the_default_deletion_dialogs_actions_stay_in_a_narrow_window() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        h.set_size(egui::vec2(400.0, 760.0));
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 3);
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 760.0));
        let (cancel, confirm) = (rect_of(&h, &delete_default("cancel")), rect_of(&h, &delete_default("confirm")));
        assert!(window.contains_rect(cancel) && window.contains_rect(confirm) && cancel.right() < confirm.left(), "{theme:?}");
        let field = rect_of(&h, &delete_default("newName"));
        assert!(field.right() >= confirm.right() - 1.0 && field.left() <= cancel.left(), "{theme:?}: inside the card's width");
        assert!(field.bottom() < cancel.top(), "{theme:?}: under the field");
        for part in ["cancel", "confirm"] {
            key(&mut h, Key::Tab, Modifiers::NONE);
            assert_eq!(focused(&h).as_deref(), Some(delete_default(part).as_str()), "{theme:?}");
        }
    }
}

/// A screen reader's request to open a select or a title of the menu bar opens it, and one to close
/// it closes it: Windows offers these in place of a press for what says whether it is open (AR-1021).
#[test]
fn a_request_to_open_or_to_close_presses_what_says_whether_it_is_open() {
    use egui::accesskit::{Action, ActionRequest, TreeId};
    let ask = |h: &mut Harness<'static, Shell>, id: &str, action| {
        let request = ActionRequest { action, target_tree: TreeId::ROOT, target_node: crate::widgets::egui_id(id).accesskit_id(), data: None };
        h.input_mut().events.push(egui::Event::AccessKitActionRequest(request));
        h.run();
    };
    let (mut h, [sales, ..]) = behind_the_dialog(ThemeKind::Light);
    h.state_mut().in_window_menu = true;
    h.run();
    let title = |h: &Harness<'static, Shell>| h.state().menu_bar.open;
    ask(&mut h, "strip.menu.file", Action::Expand);
    assert_eq!(title(&h), Some("file"));
    ask(&mut h, "strip.menu.file", Action::Collapse);
    assert_eq!(title(&h), None);
    focus_on(&mut h, &format!("workspace.diagrams.row.{sales}"));
    key(&mut h, Key::Delete, Modifiers::NONE);
    let select = delete_default("replacement");
    let open = |h: &Harness<'static, Shell>| h.state().panels.menu.is_some();
    ask(&mut h, &select, Action::Expand);
    assert!(open(&h), "the select opens");
    ask(&mut h, &select, Action::Collapse);
    assert!(!open(&h), "and closes");
}
