use egui::{Key, Modifiers};
use serde_json::json;

use super::*;

fn agent(h: &mut Harness<'static, Shell>, cmd: &str, params: serde_json::Value) {
    h.state_mut().session.as_mut().unwrap().execute(cmd, &params).unwrap();
}

fn token(h: &Harness<'static, Shell>) -> serde_json::Value {
    let at = h.state().session.as_ref().unwrap().token();
    json!({ "history": at.history, "revision": at.revision })
}

fn alive(h: &Harness<'static, Shell>, d: archforge_mof::Uuid) -> bool {
    let st = h.state().session.as_ref().unwrap().doc();
    st.by_uuid(d).is_some_and(|o| st.is_alive(o))
}

fn enter_now(h: &mut Harness<'static, Shell>) {
    h.event(egui::Event::Key { key: Key::Enter, pressed: true, repeat: false, modifiers: Modifiers::NONE, physical_key: None });
    h.step();
    h.event(egui::Event::Key { key: Key::Enter, pressed: false, repeat: false, modifiers: Modifiers::NONE, physical_key: None });
    h.run();
}

fn on(h: &Harness<'static, Shell>) -> Option<String> {
    focused(h).and_then(|id| id.strip_prefix(&delete_default("")).map(str::to_string))
}

fn model(h: &Harness<'static, Shell>) -> (std::sync::Arc<archforge_mof::rows::Rows>, (u64, Option<String>, bool)) {
    (rows_now(h), written(h))
}

fn reread(h: &mut Harness<'static, Shell>, d: archforge_mof::Uuid, of: &str, owner: &str) {
    reread_and(h, d, of, owner, |_| {});
}

fn reread_and(h: &mut Harness<'static, Shell>, d: archforge_mof::Uuid, of: &str, owner: &str, edit: impl FnOnce(&mut archforge_mof::Store)) {
    use archforge_diagram::default_diagram_binding::OWNER_ELEMENT;
    let (tables, junctions) = NOTATIONS.storage();
    let mut st = NOTATIONS.store(Box::new(|| archforge_mof::Uuid::v7(1_761_670_800_000, [0xdd; 10]))).unwrap();
    archforge_mof::rows::restore(&mut st, &rows_now(h), &tables, &junctions).unwrap();
    let package = |st: &archforge_mof::Store, name: &str| st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap();
    let (diagram, of, owner) = (st.by_uuid(d).unwrap(), package(&st, of), package(&st, owner));
    st.set(diagram, archforge_diagram::diagram::ELEMENT, archforge_mof::Value::Ref(of)).unwrap();
    let binding = archforge_diagram::defaults::bindings(&st)[0];
    st.set(binding, OWNER_ELEMENT, archforge_mof::Value::Ref(owner)).unwrap();
    edit(&mut st);
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    let n = std::sync::atomic::AtomicU64::new(2 << 32);
    let ids = Box::new(move || {
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&n.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    });
    h.state_mut().session = Some(NOTATIONS.session_from_rows(&rows, ids).unwrap());
}

#[test]
fn a_replacement_removed_before_confirm_is_cleared_and_said() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, _]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 0);
        key(&mut h, Key::Tab, Modifiers::NONE);
        assert_eq!(on(&h).as_deref(), Some("cancel"), "{theme:?}");
        agent(&mut h, "diagram.remove", json!({ "diagram": details.to_string() }));
        let after = model(&h);
        h.run();
        let open = h.state().diagrams.delete.clone().expect("it stays open");
        assert_eq!((open.diagram, open.replacement), (sales, None), "{theme:?}: cleared");
        let why = "Sales details is no longer available. Choose another owned diagram or create an empty replacement.";
        assert_eq!(painted_times(&h, why), 1, "{theme:?}: {:?}", painted(&h));
        let confirm = h.get_by_label("Replace default and delete diagram").accesskit_node().data().clone();
        assert!(confirm.is_disabled() && confirm.description() == Some(why), "{theme:?}");
        assert_eq!(h.get_by_label(why).accesskit_node().data().role(), egui::accesskit::Role::Status, "{theme:?}: read out");
        assert_eq!(on(&h).as_deref(), Some("replacement"), "{theme:?}: the keyboard back on the select");
        let offered = |h: &Harness<'static, Shell>| ids(h).into_iter().filter(|i| i.starts_with(&delete_default("replacement."))).count();
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        assert_eq!(offered(&h), 2, "{theme:?}: Sales notes and Create empty replacement… are left");
        assert!(alive(&h, sales) && model(&h) == after, "{theme:?}: Sales stays, nothing written");
        key(&mut h, Key::Escape, Modifiers::NONE);
        agent(&mut h, "diagram.remove", json!({ "diagram": notes.to_string() }));
        crate::diagram_delete::open(h.state_mut(), sales);
        reread(&mut h, sales, "other", "other");
        h.run();
        assert!(ids(&h).contains(&delete_default("newName")), "{theme:?}: {:?}", ids(&h));
        assert_eq!(on(&h).as_deref(), Some("replacement"), "{theme:?}: the select keeps the keyboard");
    }
}

#[test]
fn a_diagram_no_longer_default_is_offered_a_plain_delete() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, _]) = defaulted(theme, false);
        agent(&mut h, "diagram.remove", json!({ "diagram": notes.to_string() }));
        let at = token(&h);
        agent(&mut h, "diagram.remove", json!({ "diagram": sales.to_string(), "replacement_diagram": details.to_string(), "expected_revision": at }));
        crate::diagram_delete::open(h.state_mut(), details);
        h.run();
        h.event(egui::Event::Text("Sales 3".into()));
        h.run();
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        assert!(h.state().panels.menu.is_some(), "{theme:?}: Create empty replacement… alone in it");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        let after = model(&h);
        enter_now(&mut h);
        assert_eq!(h.state().diagrams.delete.as_ref().map(|d| d.diagram), Some(details), "{theme:?}: still open");
        assert_eq!(h.state().panels.menu, None, "{theme:?}: no menu left of a select not drawn");
        assert!(alive(&h, details) && model(&h) == after, "{theme:?}: nothing written");
        let said = "Sales details is no longer the default diagram of any element. It can be deleted without a replacement.";
        assert_eq!(painted_times(&h, said), 1, "{theme:?}: {:?}", painted(&h));
        assert_eq!(h.get_by_label(said).accesskit_node().data().role(), egui::accesskit::Role::Status, "{theme:?}");
        assert!(!ids(&h).contains(&delete_default("replacement")), "{theme:?}: no replacement asked for");
        assert_eq!((painted_times(&h, "Sales details will be deleted."), on(&h).as_deref()), (1, Some("cancel")), "{theme:?}");
        let delete = h.get_by_label("Delete diagram").accesskit_node().data().clone();
        assert!(!delete.is_disabled(), "{theme:?}: {delete:?}");
        let confirm = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, confirm);
        assert!(h.state().diagrams.delete.is_none() && !alive(&h, details), "{theme:?}: deleted, closed");
        assert_eq!(written(&h).1.as_deref(), Some("Remove diagram"), "{theme:?}: its own step");
        assert_eq!((bound_defaults(&h), h.state().diagrams.notice.clone()), (vec![sales], None), "{theme:?}: Sales stays the default");
        let undo = rect_of(&h, "workspace.toast.undo").center();
        click(&mut h, undo);
        assert!(alive(&h, details) && model(&h) == after, "{theme:?}: Undo brings it back");
    }
}

#[test]
fn the_diagram_deleted_while_open_closes_the_dialog_with_a_notice() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, _]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        assert!(h.state().panels.menu.is_some(), "{theme:?}");
        let at = token(&h);
        agent(&mut h, "diagram.remove", json!({ "diagram": sales.to_string(), "replacement_diagram": details.to_string(), "expected_revision": at }));
        let after = model(&h);
        h.run();
        assert_eq!((h.state().diagrams.delete.clone(), h.state().panels.menu), (None, None), "{theme:?}");
        let notice = "Sales was already deleted.";
        assert_eq!(h.state().diagrams.notice.as_deref(), Some(notice), "{theme:?}");
        assert!(ids(&h).contains(&"workspace.diagrams.notice".to_string()) && painted_times(&h, notice) == 1, "{theme:?}");
        assert_eq!((model(&h), bound_defaults(&h)), (after, vec![details]), "{theme:?}: the agent's step alone");
        crate::diagram_delete::open(h.state_mut(), details);
        let mut state = crate::diagrams::State { notice: None, ..h.state().diagrams.clone() };
        let at = token(&h);
        agent(&mut h, "diagram.remove", json!({ "diagram": details.to_string(), "replacement_diagram": notes.to_string(), "expected_revision": at }));
        crate::diagrams::retain_valid(&mut state, h.state().session.as_ref().unwrap().doc());
        assert_eq!(state.delete, None, "{theme:?}");
        assert_eq!(state.notice.as_deref(), Some("Sales details was already deleted."), "{theme:?}");
    }
}

#[test]
fn a_stale_revision_is_refused_in_the_dialog_and_writes_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, ..]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_replacement(&mut h, 0);
        for _ in 0..2 {
            key(&mut h, Key::Tab, Modifiers::NONE);
        }
        let other = {
            let st = h.state().session.as_ref().unwrap().doc();
            let other = st.alive().find(|o| archforge_core::name_of(st, *o) == "other").unwrap();
            st.uuid(other).unwrap().to_string()
        };
        agent(&mut h, "sketch.package.rename", json!({ "package": other, "name": "other 2" }));
        let after = model(&h);
        enter_now(&mut h);
        let open = h.state().diagrams.delete.clone().expect("still open");
        let why = "The model has changed since it was read, or another project was read. Read it again and retry. Nothing was changed.";
        assert_eq!((open.replacement, open.refused.as_deref()), (Some(details), Some(why)), "{theme:?}");
        assert!(ids(&h).contains(&delete_default("refusal")) && painted_times(&h, why) == 1, "{theme:?}");
        assert_eq!(on(&h).as_deref(), Some("replacement"), "{theme:?}: the keyboard back on the select");
        assert_eq!((model(&h), bound_defaults(&h)), (after.clone(), vec![sales]), "{theme:?}: nothing written");
        let confirm = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, confirm);
        assert!(h.state().diagrams.delete.is_none() && !alive(&h, sales), "{theme:?}: confirmed again");
        assert_eq!((written(&h).0, written(&h).1.as_deref()), (after.1.0 + 1, Some("Remove diagram")), "{theme:?}");
        key(&mut h, Key::Z, Modifiers::COMMAND);
        assert_eq!(model(&h).0, after.0, "{theme:?}: Undo brings Sales and its default back");
        key(&mut h, Key::Z, Modifiers::COMMAND | Modifiers::SHIFT);
        assert!(!alive(&h, sales) && bound_defaults(&h) == [details], "{theme:?}: Redo replaces it again");
    }
}

#[test]
fn an_owner_moved_while_open_refreshes_the_dialog_and_keeps_the_name() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, elsewhere]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 3);
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        let (at, primary, none) = (rect_of(&h, &delete_default("confirm")).center(), egui::PointerButton::Primary, Modifiers::NONE);
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: true, modifiers: none });
        h.run();
        reread(&mut h, sales, "other", "other");
        let after = model(&h);
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: false, modifiers: none });
        h.run();
        assert_eq!((alive(&h, sales), diagrams_named(&h, "Sales 2"), model(&h)), (true, 0, after.clone()), "{theme:?}: nothing made");
        let open = h.state().diagrams.delete.clone().expect("still open");
        assert_eq!((open.diagram, open.name.as_str()), (sales, "Sales 2"), "{theme:?}: the name typed stays");
        let said = "Sales is now the default diagram of other. Check its replacement before confirming.";
        for text in
            ["This is the default diagram of other.", said, "A new diagram Sales 2 becomes the default diagram of other. Sales will be deleted."]
        {
            assert_eq!(painted_times(&h, text), 1, "{theme:?}: {text} in {:?}", painted(&h));
        }
        assert_eq!(h.get_by_label(said).accesskit_node().data().role(), egui::accesskit::Role::Status, "{theme:?}");
        assert_eq!(on(&h).as_deref(), Some("replacement"), "{theme:?}");
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with(&delete_default("replacement."))).collect();
        assert_eq!(offered, ["replacement.0", "replacement.1"].map(delete_default), "{theme:?}: Elsewhere, then a new one");
        key(&mut h, Key::Escape, Modifiers::NONE);
        reread(&mut h, sales, "other", "sales");
        h.run();
        assert_eq!(painted_times(&h, "Sales can no longer be deleted here."), 1, "{theme:?}: {:?}", painted(&h));
        let delete = h.get_by_label("Delete diagram").accesskit_node().data().clone();
        assert!(delete.is_disabled() && delete.description().is_some_and(|d| d.contains("another element's")), "{theme:?}: {delete:?}");
        assert!(!ids(&h).contains(&delete_default("replacement")) && on(&h).as_deref() == Some("cancel"), "{theme:?}");
        reread(&mut h, sales, "sales", "sales");
        h.run();
        let preview = "A new diagram Sales 2 becomes the default diagram of sales. Sales will be deleted.";
        assert_eq!(painted_times(&h, preview), 1, "{theme:?}: the name kept through every refresh");
        assert_eq!(model(&h).1, after.1, "{theme:?}: nothing written");
        let confirm = rect_of(&h, &delete_default("confirm")).center();
        click(&mut h, confirm);
        assert!(!alive(&h, sales) && [details, notes, elsewhere].iter().all(|d| alive(&h, *d)), "{theme:?}: Sales alone goes");
        assert_eq!((diagrams_named(&h, "Sales 2"), written(&h).0), (1, after.1.0 + 1), "{theme:?}: one step");
    }
}

#[test]
fn a_menu_row_let_go_after_the_list_changed_picks_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, ..]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        let (at, primary, none) = (rect_of(&h, &delete_default("replacement.0")).center(), egui::PointerButton::Primary, Modifiers::NONE);
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: true, modifiers: none });
        h.run();
        agent(&mut h, "diagram.remove", json!({ "diagram": details.to_string() }));
        let after = model(&h);
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: false, modifiers: none });
        h.run();
        let open = h.state().diagrams.delete.clone().expect("still open");
        assert_eq!((open.replacement, open.create, h.state().panels.menu), (None, false, None), "{theme:?}: Sales notes not taken");
        assert_eq!(model(&h), after, "{theme:?}: nothing written");
    }
}

#[test]
fn an_owner_of_the_same_name_is_another_owner() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        reread_and(&mut h, sales, "other", "other", |st| {
            let named = |st: &archforge_mof::Store, name: &str| st.alive().find(|o| archforge_core::name_of(st, *o) == name).unwrap();
            let (sales, other) = (named(st, "sales"), named(st, "other"));
            st.set(sales, archforge_mof::toy::NAMED_ELEMENT_NAME, archforge_mof::Value::str("sales old")).unwrap();
            st.set(other, archforge_mof::toy::NAMED_ELEMENT_NAME, archforge_mof::Value::str("sales")).unwrap();
        });
        h.run();
        let said = "Sales is now the default diagram of sales. Check its replacement before confirming.";
        assert_eq!(painted_times(&h, said), 1, "{theme:?}: {:?}", painted(&h));
        let select = rect_of(&h, &delete_default("replacement")).center();
        click(&mut h, select);
        let offered: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with(&delete_default("replacement."))).collect();
        assert_eq!(offered, ["replacement.0", "replacement.1"].map(delete_default), "{theme:?}: Elsewhere, then a new one");
    }
}

#[test]
fn the_last_choice_gone_asks_for_a_choice_not_a_new_diagram() {
    use egui_kittest::kittest::{NodeT, Queryable};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, details, notes, _]) = defaulted(theme, false);
        agent(&mut h, "diagram.remove", json!({ "diagram": details.to_string() }));
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 2);
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        choose_replacement(&mut h, 0);
        agent(&mut h, "diagram.remove", json!({ "diagram": notes.to_string() }));
        let after = model(&h);
        h.run();
        let open = h.state().diagrams.delete.clone().expect("still open");
        assert_eq!((open.replacement, open.create, open.name.as_str()), (None, false, "Sales 2"), "{theme:?}");
        let why = "Sales notes is no longer available. Choose another owned diagram or create an empty replacement.";
        let confirm = h.get_by_label("Replace default and delete diagram").accesskit_node().data().clone();
        assert!(confirm.is_disabled() && confirm.description() == Some(why), "{theme:?}: {confirm:?}");
        assert!(!ids(&h).contains(&delete_default("newName")), "{theme:?}: no new diagram asked for");
        choose_create(&mut h, 1);
        let preview = "A new diagram Sales 2 becomes the default diagram of sales. Sales will be deleted.";
        assert_eq!(painted_times(&h, preview), 1, "{theme:?}: {:?}", painted(&h));
        assert_eq!(model(&h), after, "{theme:?}: nothing written");
    }
}

#[test]
fn a_press_held_across_a_change_confirms_nothing() {
    use egui_kittest::kittest::Queryable;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 3);
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        let (at, primary, none) = (rect_of(&h, &delete_default("confirm")).center(), egui::PointerButton::Primary, Modifiers::NONE);
        h.event(egui::Event::PointerMoved(at));
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: true, modifiers: none });
        h.run();
        reread(&mut h, sales, "other", "other");
        h.run();
        let after = model(&h);
        assert_eq!(painted_times(&h, "This is the default diagram of other."), 1, "{theme:?}: refreshed before the release");
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: false, modifiers: none });
        h.run();
        assert_eq!((alive(&h, sales), diagrams_named(&h, "Sales 2"), model(&h)), (true, 0, after.clone()), "{theme:?}: nothing made");
        let at = rect_of(&h, &delete_default("confirm")).center();
        h.event(egui::Event::PointerMoved(at));
        h.run();
        reread(&mut h, sales, "sales", "sales");
        let after = model(&h);
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: true, modifiers: none });
        h.step();
        h.event(egui::Event::PointerButton { pos: at, button: primary, pressed: false, modifiers: none });
        h.run();
        assert_eq!(painted_times(&h, "This is the default diagram of sales."), 1, "{theme:?}");
        assert_eq!((alive(&h, sales), diagrams_named(&h, "Sales 2"), model(&h)), (true, 0, after.clone()), "{theme:?}: nothing made");
        let enter = |pressed: bool| egui::Event::Key { key: Key::Enter, pressed, repeat: false, modifiers: none, physical_key: None };
        key(&mut h, Key::Tab, Modifiers::NONE);
        assert_eq!(on(&h).as_deref(), Some("newName"), "{theme:?}");
        h.event(enter(true));
        h.run();
        for _ in 0..2 {
            key(&mut h, Key::Tab, Modifiers::NONE);
        }
        assert_eq!(on(&h).as_deref(), Some("confirm"), "{theme:?}");
        h.event(enter(true));
        h.run();
        assert_eq!((h.state().diagrams.delete.is_some(), model(&h)), (true, after.clone()), "{theme:?}: nothing made");
        h.event(enter(false));
        h.run();
        h.get_by_label("Replace default and delete diagram").click_accesskit();
        h.run();
        assert!(!alive(&h, sales) && diagrams_named(&h, "Sales 2") == 1, "{theme:?}: a fresh press confirms");
        assert_eq!(bound_defaults(&h).len(), 1, "{theme:?}");
    }
}

#[test]
fn a_quick_click_in_the_frame_that_finds_a_change_confirms_nothing() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [sales, ..]) = defaulted(theme, false);
        crate::diagram_delete::open(h.state_mut(), sales);
        h.run();
        choose_create(&mut h, 3);
        h.event(egui::Event::Text("Sales 2".into()));
        h.run();
        reread(&mut h, sales, "other", "other");
        h.run();
        let at = rect_of(&h, &delete_default("confirm")).center();
        reread(&mut h, sales, "sales", "sales");
        let after = model(&h);
        quick_click(&mut h, at);
        let said = "Sales is now the default diagram of sales. Check its replacement before confirming.";
        assert_eq!(painted_times(&h, said), 1, "{theme:?}: {:?}", painted(&h));
        assert_eq!((alive(&h, sales), diagrams_named(&h, "Sales 2"), model(&h)), (true, 0, after), "{theme:?}: nothing made");
        quick_click(&mut h, at);
        assert!(!alive(&h, sales) && diagrams_named(&h, "Sales 2") == 1, "{theme:?}: the next one confirms");
    }
}
