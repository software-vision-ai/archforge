//! Escape and the editors of ER in Properties (AR-1022): it gives a draft up only from the draft's
//! own controls or from nowhere; a menu and another field keep it.

use super::*;

const FILTER: &str = "workspace.explorer.filter";

/// An editor of Properties: how to reach it, its own name field, what of its own opens a menu, and
/// what it holds while it is open.
struct Editor {
    name: &'static str,
    open: fn() -> Harness<'static, Shell>,
    own: &'static str,
    menu: Option<&'static str>,
    draft: fn(&er_state::ErState) -> Option<String>,
}

const EDITORS: [Editor; 6] = [
    Editor {
        name: "a column",
        open: || opened_by(false, &["workspace.properties.columns.add"]),
        own: "workspace.properties.column.name",
        menu: Some("workspace.properties.column.generation"),
        draft: |er| er.column.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a key",
        open: || opened_by(false, &["workspace.properties.keys.add"]),
        own: "workspace.properties.key.name",
        menu: Some("workspace.properties.key.column.add"),
        draft: |er| er.key.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "an index",
        open: || opened_by(false, &["workspace.properties.indexes.add"]),
        own: "workspace.properties.index.name",
        menu: Some("workspace.properties.index.column.add"),
        draft: |er| er.index.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a check",
        open: || opened_by(false, &["workspace.properties.checks.add"]),
        own: "workspace.properties.check.name",
        menu: None,
        draft: |er| er.check.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a domain",
        open: || opened_by(true, &["workspace.properties.types.add", "workspace.properties.types.add.0"]),
        own: "workspace.properties.type.name",
        menu: None,
        draft: |er| er.type_edit.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a sequence",
        open: || opened_by(true, &["workspace.properties.sequences.add"]),
        own: "workspace.properties.object.name",
        menu: Some("workspace.properties.sequence.owned-by"),
        draft: |er| er.object_edit.as_ref().map(|e| format!("{e:?}")),
    },
];

/// A table's Properties, or its schema's, with `clicks` clicked in turn.
fn opened_by(schema: bool, clicks: &[&str]) -> Harness<'static, Shell> {
    let (mut h, _) = table_harness();
    if schema {
        let s = h.state_mut().session.as_mut().unwrap();
        let st = s.doc();
        let id = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::SCHEMA)).unwrap()).unwrap().to_string();
        s.execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
        h.run();
    }
    for id in clicks {
        let at = rect_of(&h, id).center();
        click(&mut h, at);
    }
    h
}

/// For every editor: Escape with its menu open closes the menu, in Models' filter it leaves the
/// draft, and from the editor's name, or with nothing holding the keyboard, it gives it up.
#[test]
fn escape_gives_a_draft_up_only_from_its_own_editor() {
    for Editor { name, open, own, menu, draft } in EDITORS {
        let mut h = open();
        let now = |h: &Harness<'static, Shell>| draft(er_of(h.state()));
        let typed = now(&h);
        assert!(typed.is_some(), "{name}: open: {:?}", ids(&h));
        if let Some(menu) = menu {
            let at = rect_of(&h, menu).center();
            click(&mut h, at);
            assert!(h.state().panels.menu.is_some(), "{name}: its menu opens");
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert_eq!((h.state().panels.menu, now(&h)), (None, typed.clone()), "{name}: Escape closes the menu alone");
        }
        let at = rect_of(&h, FILTER).center();
        click(&mut h, at);
        assert!(h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(FILTER))), "{name}: the filter has the keyboard");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(now(&h), typed, "{name}: Escape in Models' filter is the filter's");
        for held in [Some(own), None] {
            let mut h = open();
            let id = archforge_ui_egui::widgets::egui_id(own);
            h.ctx.memory_mut(|m| if held.is_some() { m.request_focus(id) } else { m.surrender_focus(id) });
            h.run();
            assert_eq!((now(&h).is_some(), h.ctx.memory(|m| m.focused())), (true, held.map(|_| id)), "{name}: still open");
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert_eq!(now(&h), None, "{name}: Escape from {held:?} gives it up");
        }
    }
}

/// Escape in a check's expression longer than its editor gives the check up, not the index under it.
#[test]
fn escape_in_a_long_expression_gives_up_its_own_check() {
    let mut h = opened_by(false, &["workspace.properties.checks.add"]);
    er_of_mut(h.state_mut()).check.as_mut().unwrap().expression = "a > 0\n".repeat(30);
    let id = |id| archforge_ui_egui::widgets::egui_id(id);
    h.ctx.memory_mut(|m| m.request_focus(id("workspace.properties.indexes.add")));
    h.run();
    let at = rect_of(&h, "workspace.properties.indexes.add").center();
    click(&mut h, at);
    h.ctx.memory_mut(|m| m.request_focus(id("workspace.properties.check.expression")));
    h.run();
    let open = |h: &Harness<'static, Shell>| (er_of(h.state()).check.is_some(), er_of(h.state()).index.is_some());
    assert_eq!(open(&h), (true, true));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(open(&h), (false, true));
}

/// Escape on the canvas that turns the mapping table down leaves the column being typed.
#[test]
fn escape_at_the_mapping_table_offer_keeps_the_column() {
    let (mut h, customer, order) = two_tables_harness();
    let relationship = {
        let s = h.state_mut().session.as_mut().unwrap();
        let ends = serde_json::json!({ "from": customer, "to": order, "from_end": "zero-or-more", "to_end": "zero-or-more" });
        let line = s.execute("er.relationship.add", &ends).unwrap().value["id"].as_str().unwrap().to_string();
        s.execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        archforge_mof::Uuid::parse(&line).unwrap()
    };
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    let at = rect_of(&h, "workspace.properties.columns.add").center();
    click(&mut h, at);
    er_of_mut(h.state_mut()).mapping = Some(er_connect::MappingOffer { relationship, name: "Orders".into(), refused: None });
    h.ctx.memory_mut(|m| {
        if let Some(held) = m.focused() {
            m.surrender_focus(held);
        }
    });
    h.state_mut().canvas.focused = true;
    h.run();
    let open = |h: &Harness<'static, Shell>| (er_of(h.state()).mapping.is_some(), er_of(h.state()).column.is_some());
    assert_eq!(open(&h), (true, true));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!(open(&h), (false, true), "the offer alone");
}

/// Escape in a view's query longer than its editor gives the view up, not the domain above it.
#[test]
fn escape_in_a_long_query_gives_up_its_own_view() {
    for lines in [45, 60] {
        let mut h = opened_by(true, &["workspace.properties.types.add", "workspace.properties.types.add.0"]);
        let at = reached_in_properties(&mut h, "workspace.properties.views.add");
        click(&mut h, at);
        let at = reached_in_properties(&mut h, "workspace.properties.view.query");
        click(&mut h, at);
        h.event(egui::Event::Paste("select 1\n".repeat(lines)));
        h.run();
        let open = |h: &Harness<'static, Shell>| (er_of(h.state()).type_edit.is_some(), er_of(h.state()).object_edit.is_some());
        assert_eq!(open(&h), (true, true), "{lines} lines");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!(open(&h), (true, false), "{lines} lines");
    }
}

/// The column menu of an index cancelled from the keyboard goes with it: Escape still gives up the
/// check left open, the first press at most ending the menu.
#[test]
fn a_menu_left_by_a_cancelled_editor_keeps_escape_from_no_other() {
    let mut h = opened_by(false, &["workspace.properties.checks.add"]);
    let at = reached_in_properties(&mut h, "workspace.properties.indexes.add");
    click(&mut h, at);
    let id = archforge_ui_egui::widgets::egui_id;
    for control in ["workspace.properties.index.column.add", "workspace.properties.index.cancel"] {
        h.ctx.memory_mut(|m| m.request_focus(id(control)));
        h.run();
        key(&mut h, egui::Key::Space, egui::Modifiers::NONE);
        assert!(h.state().panels.menu.is_some(), "{control}");
    }
    let open = |h: &Harness<'static, Shell>| (er_of(h.state()).check.is_some(), er_of(h.state()).index.is_some());
    assert_eq!(open(&h), (true, false));
    h.ctx.memory_mut(|m| m.request_focus(id("workspace.properties.check.name")));
    h.run();
    for _ in 0..2 {
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    }
    assert_eq!((open(&h), h.state().panels.menu), ((false, false), None));
}

/// Every select of every editor shows by an outline that it has the keyboard (AR-1072).
#[test]
fn each_select_of_an_editor_with_the_keyboard_has_an_outline() {
    let mut seen = std::collections::BTreeSet::new();
    for editor in EDITORS {
        let mut h = (editor.open)();
        let selects = |h: &Harness<'static, Shell>| {
            let of_properties = h.state().widgets().iter().filter(|w| w.kind == "select" && w.id.starts_with("workspace.properties."));
            of_properties.map(|w| w.id.clone()).collect::<Vec<_>>()
        };
        for id in selects(&h) {
            // The keyboard leads, as when Tab brought it here.
            h.key_press(egui::Key::F24);
            h.ctx.memory_mut(|m| m.request_focus(archforge_ui_egui::widgets::egui_id(&id)));
            h.run();
            if h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(&id))) {
                assert!(outlined(&h, &id), "{}: {id}", editor.name);
                seen.insert(id);
            }
        }
    }
    for id in ["key.column.add", "index.column.add"] {
        assert!(seen.contains(&format!("workspace.properties.{id}")), "{id} has the keyboard: {seen:?}");
    }
}

/// Whether the control `id` is drawn with an outline round it in the colour of what has the keyboard.
pub(super) fn outlined(h: &Harness<'static, Shell>, id: &str) -> bool {
    let at = rect_of(h, id);
    let focus = egui::Color32::from(archforge_ui_egui::ux::palette(h.state().state.theme.is_dark()).focus);
    let round = |r: egui::Rect| r.min.distance(at.min) < 2.0 && r.max.distance(at.max) < 2.0;
    h.output().shapes.iter().any(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.stroke.color == focus && r.stroke.width > 0.0 && round(r.rect)))
}

/// Each editor of Properties goes with the state it was opened on when another takes its place, a branch
/// switched to or a version restored, what is typed in it with it; whether More is open stays, and so does an
/// offer on the canvas (AR-1072).
#[test]
fn no_editor_outlives_the_state_it_was_opened_on() {
    for editor in EDITORS {
        let mut h = (editor.open)();
        assert!((editor.draft)(er_of(h.state())).is_some(), "{}: open", editor.name);
        let er = er_of_mut(h.state_mut());
        er.more_open = true;
        er.mapping = Some(er_connect::MappingOffer { relationship: archforge_mof::Uuid::v7(0, [0; 10]), name: "Orders".into(), refused: None });
        archforge_ui_egui::testing::notation_states(h.state_mut()).history_replaced();
        let er = er_of(h.state());
        assert_eq!(((editor.draft)(er), er.more_open, er.mapping.is_some()), (None, true, true), "{}", editor.name);
        h.run();
    }
}
