use archforge_mof::Uuid;

use super::*;

fn tabs_open(h: &mut Harness<'static, Shell>, tabs: &[Uuid], shown: Uuid) {
    for t in tabs {
        crate::canvas::open(h.state_mut(), *t);
    }
    crate::canvas::open(h.state_mut(), shown);
    h.run();
}

fn strip(h: &Harness<'static, Shell>) -> (Vec<Uuid>, Option<Uuid>) {
    (h.state().canvas.tabs.clone(), h.state().canvas.active)
}

fn chosen(h: &Harness<'static, Shell>) -> Vec<Uuid> {
    let s = h.state().session.as_ref().unwrap();
    s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect()
}

fn canvas_keys(h: &Harness<'static, Shell>) -> bool {
    h.state().canvas.focused && h.ctx.memory(|m| m.focused()).is_none()
}

fn replace(h: &mut Harness<'static, Shell>, d: Uuid, index: usize) {
    crate::diagram_delete::open(h.state_mut(), d);
    h.run();
    choose_replacement(h, index);
    confirm(h);
}

fn confirm(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, &delete_default("confirm")).center();
    click(h, at);
}

fn command_z(h: &mut Harness<'static, Shell>) {
    key(h, egui::Key::Z, egui::Modifiers::COMMAND);
}

fn undo(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, "workspace.toast.undo").center();
    click(h, at);
}

#[test]
fn the_shown_default_hands_over_to_its_open_replacement_where_it_is() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, _, elsewhere]) = defaulted(theme, false);
        tabs_open(&mut h, &[details, elsewhere], sales);
        assert_eq!(strip(&h), (vec![details, elsewhere, sales], Some(sales)), "{theme:?}");
        let before = written(&h).0;
        replace(&mut h, sales, 0);
        assert_eq!(strip(&h), (vec![details, elsewhere], Some(details)), "{theme:?}: shown in its own tab");
        assert_eq!(chosen(&h), [details], "{theme:?}");
        assert!(canvas_keys(&h), "{theme:?}: on {:?}", focused(&h));
        assert_eq!(written(&h).0, before + 1, "{theme:?}: one step, opening writes nothing");
        command_z(&mut h);
        assert_eq!(bound_defaults(&h), [sales], "{theme:?}: ⌘Z undoes it at once");
    }
}

#[test]
fn a_replacement_not_open_takes_the_deleted_tabs_place_and_undo_opens_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, elsewhere]) = defaulted(theme, false);
        tabs_open(&mut h, &[elsewhere, sales, notes], sales);
        replace(&mut h, sales, 0);
        let after = (vec![elsewhere, details, notes], Some(details));
        assert_eq!(strip(&h), after, "{theme:?}: in Sales's place");
        assert_eq!(chosen(&h), [details], "{theme:?}");
        assert!(canvas_keys(&h), "{theme:?}: on {:?}", focused(&h));
        undo(&mut h);
        assert_eq!(bound_defaults(&h), [sales], "{theme:?}: Sales is back");
        assert_eq!(strip(&h), after, "{theme:?}: no tab opened, none shown");
        assert!(h.state().canvas.focused, "{theme:?}: the canvas keeps the keys");
    }
}

#[test]
fn a_created_replacement_takes_the_place_and_its_undo_falls_back() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, _, notes, elsewhere]) = defaulted(theme, false);
        tabs_open(&mut h, &[elsewhere, sales, notes], sales);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 2);
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        confirm(&mut h);
        let made = h.state().canvas.active.expect("the new diagram shown");
        assert_eq!(bound_defaults(&h), [made], "{theme:?}: the new default");
        assert_eq!(strip(&h).0, [elsewhere, made, notes], "{theme:?}: in Sales's place");
        assert!(canvas_keys(&h), "{theme:?}: on {:?}", focused(&h));
        undo(&mut h);
        assert_eq!(bound_defaults(&h), [sales], "{theme:?}");
        assert_eq!(strip(&h), (vec![elsewhere, notes], Some(notes)), "{theme:?}: the last tab, no tab for Sales");
    }
}

#[test]
fn deleting_a_default_not_shown_leaves_the_tabs_and_the_selection() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, elsewhere]) = defaulted(theme, false);
        tabs_open(&mut h, &[sales, notes], elsewhere);
        h.state_mut().canvas.focused = false;
        replace(&mut h, sales, 0);
        assert_eq!(bound_defaults(&h), [details], "{theme:?}");
        assert_eq!(strip(&h), (vec![notes, elsewhere], Some(elsewhere)), "{theme:?}: Sales's tab alone goes");
        assert_eq!(chosen(&h), [elsewhere], "{theme:?}");
        assert!(!h.state().canvas.focused, "{theme:?}");
        assert_eq!(focused(&h), None, "{theme:?}: the keyboard let go");
        command_z(&mut h);
        assert_eq!(bound_defaults(&h), [sales], "{theme:?}: ⌘Z undoes it at once");
        assert_eq!(strip(&h), (vec![notes, elsewhere], Some(elsewhere)), "{theme:?}: and opens no tab");
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 0);
        focus_on(&mut h, &delete_default("confirm"));
        h.event(egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE, physical_key: None });
        h.step();
        assert_eq!(bound_defaults(&h), [details], "{theme:?}: confirmed by Enter");
        h.event(egui::Event::Key { key: egui::Key::Enter, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE, physical_key: None });
        h.event(egui::Event::Key { key: egui::Key::Z, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND, physical_key: None });
        h.step();
        assert_eq!(bound_defaults(&h), [sales], "{theme:?}: ⌘Z in the next frame undoes it");
        h.event(egui::Event::Key { key: egui::Key::Z, pressed: false, repeat: false, modifiers: egui::Modifiers::COMMAND, physical_key: None });
        h.run();
    }
}

#[test]
fn cancel_and_a_refusal_leave_the_tabs_and_the_selection() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, ..]) = defaulted(theme, false);
        tabs_open(&mut h, &[details], sales);
        h.state_mut().canvas.focused = true;
        let was = (strip(&h), chosen(&h), written(&h));
        let now = |h: &Harness<'static, Shell>| (strip(h), chosen(h), written(h));
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 0);
        let cancel = rect_of(&h, &delete_default("cancel")).center();
        click(&mut h, cancel);
        assert_eq!(now(&h), was, "{theme:?}: Cancel");
        assert!(h.state().canvas.focused, "{theme:?}");
        h.state_mut().session.as_mut().unwrap().set_read_only(true).unwrap();
        replace(&mut h, sales, 0);
        assert!(h.state().diagrams.delete.as_ref().is_some_and(|d| d.refused.is_some()), "{theme:?}: refused");
        assert_eq!(now(&h), was, "{theme:?}: a refusal");
        assert!(h.state().canvas.focused, "{theme:?}");
    }
}

#[test]
fn a_plain_delete_of_the_diagram_shown_lets_undo_reach_it_at_once() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, elsewhere]) = defaulted(theme, false);
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute("diagram.remove", &serde_json::json!({ "diagram": notes.to_string() })).unwrap();
        let at = s.token();
        let at = serde_json::json!({ "history": at.history, "revision": at.revision });
        let p = serde_json::json!({ "diagram": sales.to_string(), "replacement_diagram": details.to_string(), "expected_revision": at });
        s.execute("diagram.remove", &p).unwrap();
        tabs_open(&mut h, &[elsewhere], details);
        crate::diagram_delete::open(h.state_mut(), details);
        h.run();
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        confirm(&mut h);
        assert_eq!(bound_defaults(&h), [sales], "{theme:?}: Sales details deleted alone");
        assert_eq!(strip(&h), (vec![elsewhere], Some(elsewhere)), "{theme:?}");
        assert_eq!(focused(&h), None, "{theme:?}: the keyboard let go");
        command_z(&mut h);
        let st = h.state().session.as_ref().unwrap().doc();
        assert!(st.by_uuid(details).is_some_and(|d| st.is_alive(d)), "{theme:?}: ⌘Z brings it back at once");
    }
}
