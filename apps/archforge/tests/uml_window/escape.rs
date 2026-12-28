//! Escape and the editors of UML in Properties (AR-1022): it gives a draft up only from the draft's
//! own controls or from nowhere; a menu, another field, the canvas and another draft keep it.

use egui::{Key, Modifiers};
use serde_json::json;

use super::*;

const FILTER: &str = "workspace.explorer.filter";

/// An editor of Properties: how to reach it, a control of its own that takes the keyboard, a select
/// or a `+` of its own that opens a menu, and what it holds while it is open.
struct Editor {
    name: &'static str,
    open: fn() -> Harness<'static, Shell>,
    own: &'static str,
    menu: &'static str,
    draft: fn(&uml_state::UmlState) -> Option<String>,
}

const EDITORS: [Editor; 7] = [
    Editor {
        name: "an attribute",
        open: || opened_by(class_properties("Customer").0, "workspace.properties.attributes.add"),
        own: "workspace.properties.member.name",
        menu: "workspace.properties.member.visibility",
        draft: |uml| uml.member.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a constraint",
        open: || opened_by(class_properties("Customer").0, "workspace.properties.constraints.add"),
        own: "workspace.properties.constraint.name",
        menu: "workspace.properties.constraint.elements.add",
        draft: |uml| uml.constraint.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a template parameter",
        open: || opened_by(class_properties("Customer").0, "workspace.properties.class.templateParameters.add"),
        own: "workspace.properties.class.templateParameter.0.name",
        menu: "workspace.properties.class.templateParameter.0.kind",
        draft: |uml| uml.template.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a qualifier",
        open: || opened_by(qualifiers_sample(ThemeKind::Light).0, "workspace.properties.end.0.qualifiers.add"),
        own: "workspace.properties.end.0.qualifier.0.name",
        menu: "workspace.properties.end.0.qualifier.0.type",
        draft: |uml| uml.qualifier.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "an end of three",
        open: end_of_three,
        own: "workspace.properties.end.0.role",
        menu: "workspace.properties.end.0.type",
        draft: |uml| uml.nary_end.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "an extension",
        open: extension,
        own: "workspace.properties.stereotype.extension.cancel",
        menu: "workspace.properties.stereotype.extension.metaclass",
        draft: |uml| uml.profile_edit.as_ref().map(|e| format!("{e:?}")),
    },
    Editor {
        name: "a template binding",
        open: binding_draft,
        own: "workspace.properties.templateBinding.cancel",
        menu: "workspace.properties.templateBinding.bound",
        draft: |uml| uml.binding.as_ref().map(|e| format!("{e:?}")),
    },
];

/// `h` with `id` of Properties clicked.
fn opened_by(mut h: Harness<'static, Shell>, id: &str) -> Harness<'static, Shell> {
    let at = reached(&mut h, id);
    click(&mut h, at);
    h
}

/// Selects `id` and shows it in Properties.
fn shown(h: &mut Harness<'static, Shell>, id: &str) {
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [id] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
}

/// The first of an association's three ends in its editor.
fn end_of_three() -> Harness<'static, Shell> {
    let (mut h, made) = modifiers_sample(ThemeKind::Light);
    let classes = json!([made["Order"], made["Item"], made["Item"]]);
    let a = archforge_ui_egui::testing::run(h.state_mut(), "uml.association.add-nary", json!({ "classes": classes })).unwrap();
    shown(&mut h, a["id"].as_str().unwrap());
    let row = rect_of(&h, "workspace.properties.end.0").center();
    double_click(&mut h, row);
    h
}

/// A stereotype's extension of Class in its editor.
fn extension() -> Harness<'static, Shell> {
    extension_in(workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0)))
}

/// [`extension`] of a stereotype made in the project of `h`.
fn extension_in(mut h: Harness<'static, Shell>) -> Harness<'static, Shell> {
    let run = |h: &mut Harness<'static, Shell>, command: &str, params| {
        archforge_ui_egui::testing::run(h.state_mut(), command, params).unwrap()["id"].as_str().unwrap_or_default().to_string()
    };
    let profile = run(&mut h, "uml.profile.add", json!({ "name": "Web" }));
    let page = run(&mut h, "uml.stereotype.add", json!({ "profile": profile, "name": "page", "extends": ["Class"] }));
    shown(&mut h, &page);
    uml_of_mut(h.state_mut()).profile_edit = Some(uml_profiles::ProfileEdit {
        owner: archforge_mof::Uuid::parse(&page).unwrap(),
        target: Some("Class".into()),
        choice: "Class".into(),
        opened: true,
    });
    h.run();
    h
}

/// A binding with another template picked, not applied yet.
fn binding_draft() -> Harness<'static, Shell> {
    let (mut h, made, _) = binding_sample(ThemeKind::Light);
    let params = json!({ "bound": made["OrderRepository"], "template": made["Repository"], "arguments": { "T": made["Order"] } });
    let b = archforge_ui_egui::testing::run(h.state_mut(), "uml.template-binding.add", params).unwrap()["id"].as_str().unwrap().to_string();
    let pair = {
        let st = h.state().session.as_ref().unwrap().doc();
        let of = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
        let package = st.uuid(archforge_uml::commands::package_of(st, of(&made["Repository"])).unwrap()).unwrap();
        json!({ "package": package.to_string(), "name": "Pair" })
    };
    let pair = archforge_ui_egui::testing::run(h.state_mut(), "uml.class.add", pair).unwrap()["id"].as_str().unwrap().to_string();
    archforge_ui_egui::testing::run(h.state_mut(), "uml.template-parameter.add", json!({ "classifier": pair, "name": "A" })).unwrap();
    shown(&mut h, &b);
    pick_entry(&mut h, "workspace.properties.templateBinding.template", "0");
    h
}

/// Gives the keyboard to the control `id`, or to none.
pub(super) fn hold(h: &mut Harness<'static, Shell>, id: Option<&str>) {
    h.ctx.memory_mut(|m| match id {
        Some(id) => m.request_focus(archforge_ui_egui::widgets::egui_id(id)),
        None => {
            if let Some(held) = m.focused() {
                m.surrender_focus(held);
            }
        }
    });
    h.run();
}

/// For every editor: Escape with its menu open closes the menu, in Models' filter it leaves the
/// draft, and from a control of the editor, or with nothing holding the keyboard, it gives it up.
#[test]
fn escape_gives_a_draft_up_only_from_its_own_editor() {
    for Editor { name, open, own, menu, draft } in EDITORS {
        let mut h = open();
        let now = |h: &Harness<'static, Shell>| draft(uml_of(h.state()));
        let typed = now(&h);
        assert!(typed.is_some(), "{name}: open: {:?}", ids(&h));
        let at = rect_of(&h, menu).center();
        click(&mut h, at);
        assert!(h.state().panels.menu.is_some(), "{name}: its menu opens");
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert_eq!((h.state().panels.menu, now(&h)), (None, typed.clone()), "{name}: Escape closes the menu alone");
        let at = rect_of(&h, FILTER).center();
        click(&mut h, at);
        assert!(h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(FILTER))), "{name}: the filter has the keyboard");
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert_eq!(now(&h), typed, "{name}: Escape in Models' filter is the filter's");
        for held in [Some(own), None] {
            let mut h = open();
            hold(&mut h, held);
            assert!(now(&h).is_some(), "{name}: still open");
            key(&mut h, Key::Escape, Modifiers::NONE);
            assert_eq!(now(&h), None, "{name}: Escape from {held:?} gives it up");
        }
    }
}

/// An attribute being typed stays while Escape closes a menu of the canvas or lets its tool go; the
/// next Escape gives it up.
#[test]
fn escape_on_the_canvas_leaves_the_draft_in_properties() {
    let class = || {
        let mut h = opened_by(modifiers_sample(ThemeKind::Light).0, "workspace.properties.attributes.add");
        uml_of_mut(h.state_mut()).member.as_mut().unwrap().name = "half".into();
        hold(&mut h, None);
        h
    };
    type Put = fn(&mut Harness<'static, Shell>);
    type Is = fn(&Shell) -> bool;
    let cases: [(&str, Put, Is); 3] = [
        (
            "a card's menu",
            |h| {
                let node = node_ids(h).remove(0);
                let at = rect_of(h, &node).left_top() + egui::vec2(60.0, 12.0);
                right_click(h, at);
            },
            |s| s.canvas.menu.is_some(),
        ),
        (
            "a tool",
            |h| {
                h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Pan;
                h.state_mut().canvas.focused = true;
                h.run();
            },
            |s| s.canvas.tool != archforge_shell_api::canvas::Tool::Select,
        ),
        (
            "Models' add menu",
            |h| {
                let at = rect_of(h, "workspace.explorer.add").center();
                click(h, at);
            },
            |s| s.explorer.adding(),
        ),
    ];
    for (what, put, on) in cases {
        let mut h = class();
        let name = |h: &Harness<'static, Shell>| uml_of(h.state()).member.as_ref().map(|m| m.name.clone());
        put(&mut h);
        // A press on a card selects it, which closes the editors of another selection.
        if name(&h).is_none() {
            panic!("{what}: the draft went before Escape");
        }
        assert!(on(h.state()), "{what}: on");
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert_eq!((on(h.state()), name(&h).as_deref()), (false, Some("half")), "{what}: Escape is its alone");
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert_eq!(name(&h), None, "{what}: the next Escape gives the draft up");
    }
}

/// Escape that cancels Add end, the class of a new end still to pick, leaves the end being typed.
#[test]
fn escape_that_cancels_add_end_keeps_the_end_being_typed() {
    let mut h = end_of_three();
    uml_of_mut(h.state_mut()).nary_end.as_mut().unwrap().role = "half".into();
    let at = reached(&mut h, "workspace.properties.association.ends.add");
    click(&mut h, at);
    // The canvas has the keys, with no widget holding the keyboard.
    hold(&mut h, None);
    assert!(h.state().canvas.focused);
    let adding = |h: &Harness<'static, Shell>| uml_of(h.state()).nary.is_some();
    let role = |h: &Harness<'static, Shell>| uml_of(h.state()).nary_end.as_ref().map(|e| e.role.clone());
    assert_eq!((adding(&h), role(&h).as_deref()), (true, Some("half")));
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!((adding(&h), role(&h).as_deref()), (false, Some("half")), "Escape cancels Add end alone");
}

/// Escape that closes a menu elsewhere leaves the draft also while the draft's own field has the
/// keyboard, as Tab gives it with the menu open.
#[test]
fn escape_closes_an_open_menu_before_the_editor_with_the_keyboard() {
    let mut h = opened_by(class_properties("Customer").0, "workspace.properties.attributes.add");
    let at = rect_of(&h, "workspace.explorer.add").center();
    click(&mut h, at);
    hold(&mut h, Some("workspace.properties.member.name"));
    let open = |h: &Harness<'static, Shell>| (h.state().explorer.adding(), uml_of(h.state()).member.is_some());
    assert_eq!(open(&h), (true, true));
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(open(&h), (false, true), "the menu alone");
}

/// Escape held down closes the menu it was pressed for and gives up no draft after it.
#[test]
fn escape_held_down_closes_the_menu_alone() {
    let mut h = opened_by(class_properties("Customer").0, "workspace.properties.attributes.add");
    let at = rect_of(&h, "workspace.properties.member.visibility").center();
    click(&mut h, at);
    let down = || egui::Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
    let open = |h: &Harness<'static, Shell>| (h.state().panels.menu.is_some(), uml_of(h.state()).member.is_some());
    assert_eq!(open(&h), (true, true));
    for _ in 0..4 {
        h.event(down());
        h.run_steps(1);
    }
    assert_eq!(open(&h), (false, true), "still held");
    h.event(egui::Event::Key { key: Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run();
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(open(&h), (false, false), "pressed again it gives the draft up");
}

/// A tool still armed on a canvas that no longer shows keeps Escape from no editor.
#[test]
fn a_tool_of_a_closed_diagram_leaves_escape_to_the_editor() {
    let mut h = opened_by(modifiers_sample(ThemeKind::Light).0, "workspace.properties.attributes.add");
    h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Pan;
    h.state_mut().canvas.focused = true;
    h.state_mut().canvas.popover = Some("more");
    h.state_mut().canvas.active = None;
    hold(&mut h, None);
    assert!(uml_of(h.state()).member.is_some());
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert!(uml_of(h.state()).member.is_none(), "one Escape gives it up");
}

/// Escape that answers a skill's Open this link? leaves the draft in Properties.
#[test]
fn escape_at_a_skill_s_link_keeps_the_draft() {
    let (mut h, owner) = class_properties("Customer");
    let owner = owner.to_string();
    let params = json!({ "subject": owner, "name": "Naming", "body": "See [it](https://example.com)." });
    let skill = h.state_mut().session.as_mut().unwrap().execute("skill.add", &params).unwrap().value["id"].as_str().unwrap().to_string();
    shown(&mut h, &owner);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Skills);
    h.run();
    let at = rect_of(&h, &format!("workspace.skills.row.{skill}")).left_center() + egui::vec2(40.0, 0.0);
    click(&mut h, at);
    shown(&mut h, &owner);
    let mut h = opened_by(h, "workspace.properties.attributes.add");
    h.state_mut().canvas.skills[0].preview = true;
    h.state_mut().canvas.skills[0].link = Some("https://example.com".into());
    hold(&mut h, None);
    let open = |h: &Harness<'static, Shell>| (h.state().canvas.skills[0].link.is_some(), uml_of(h.state()).member.is_some());
    assert_eq!(open(&h), (true, true));
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(open(&h), (false, true), "the question alone");
}

/// With an attribute and a constraint both being typed, one Escape gives up one of them.
#[test]
fn one_escape_gives_up_one_draft() {
    let mut h = opened_by(class_properties("Customer").0, "workspace.properties.attributes.add");
    let at = reached(&mut h, "workspace.properties.constraints.add");
    click(&mut h, at);
    let open = |h: &Harness<'static, Shell>| (uml_of(h.state()).member.is_some(), uml_of(h.state()).constraint.is_some());
    assert_eq!(open(&h), (true, true));
    hold(&mut h, Some("workspace.properties.constraint.name"));
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(open(&h), (true, false), "the one with the keyboard");
    let at = reached(&mut h, "workspace.properties.constraints.add");
    click(&mut h, at);
    hold(&mut h, None);
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_ne!(open(&h).0, open(&h).1, "one of the two");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(open(&h), (false, false), "then the other");
}

/// Where `id` of Properties is once the body has scrolled it into view.
fn reached(h: &mut Harness<'static, Shell>, id: &str) -> egui::Pos2 {
    hold(h, Some(id));
    rect_of(h, id).center()
}

/// The modifiers of an end changed and not applied stay while Escape closes one of their menus.
#[test]
fn escape_in_a_menu_of_an_end_keeps_its_modifiers() {
    let (mut h, made) = modifiers_sample(ThemeKind::Light);
    shown(&mut h, &made["holds"]);
    let at = reached(&mut h, "workspace.properties.end.1.modifiers");
    click(&mut h, at);
    let at = reached(&mut h, "workspace.properties.end.1.ordered");
    click(&mut h, at);
    let ordered = |h: &Harness<'static, Shell>| uml_of(h.state()).ends.as_ref().map(|e| e.modifiers[1].ordered);
    assert_eq!(ordered(&h), Some(true));
    let at = reached(&mut h, "workspace.properties.end.1.subsets");
    click(&mut h, at);
    assert!(h.state().panels.menu.is_some(), "Subsets' menu is open");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!((h.state().panels.menu, ordered(&h)), (None, Some(true)), "Escape closes the menu alone");
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(ordered(&h), Some(false), "the next one brings the model's back");
}

/// Escape on the panel's own Collapse button leaves the modifiers of an end that are scrolled behind
/// it, wherever they are.
#[test]
fn escape_at_the_panel_s_collapse_keeps_what_is_scrolled_behind_it() {
    let collapse = "workspace.panel.collapse";
    let ordered = |h: &Harness<'static, Shell>| uml_of(h.state()).ends.as_ref().map(|e| e.modifiers[0].ordered);
    let mut behind = false;
    for step in 0..20 {
        let (mut h, made) = modifiers_sample(ThemeKind::Light);
        h.set_size(egui::vec2(1280.0, 600.0));
        shown(&mut h, &made["holds"]);
        for id in ["workspace.properties.end.0.modifiers", "workspace.properties.end.0.ordered"] {
            let at = reached(&mut h, id);
            click(&mut h, at);
        }
        assert_eq!(ordered(&h), Some(true));
        hold(&mut h, None);
        h.state_mut().panels.scroll += 40.0 * step as f32;
        h.run();
        hold(&mut h, Some(collapse));
        let above =
            |id: &str| h.ctx.read_response(archforge_ui_egui::widgets::egui_id(id)).is_none_or(|r| r.rect.bottom() < rect_of(&h, collapse).top());
        behind |= above("workspace.properties.end.0.modifiers") && !above("workspace.properties.end.0.apply");
        key(&mut h, Key::Escape, Modifiers::NONE);
        assert_eq!(ordered(&h), Some(true), "scrolled {step} steps");
    }
    assert!(behind, "some step had them behind the button");
}

/// With a row refused on a card, Escape for the menu of an n-ary association's diamond closes the
/// menu alone: the end being edited in Properties keeps its role, though its field has the keyboard.
#[test]
fn escape_in_a_diamond_s_menu_beside_a_refused_row_keeps_the_end() {
    let (mut h, made) = modifiers_sample(ThemeKind::Light);
    let run = |h: &mut Harness<'static, Shell>, command: &str, params| {
        let done = archforge_ui_egui::testing::run(h.state_mut(), command, params).expect("runs");
        done["id"].as_str().expect("an id").to_string()
    };
    let nary = run(&mut h, "uml.association.add-nary", json!({ "classes": [made["Order"], made["Item"], made["Item"]] }));
    let place = json!({ "diagram": made["diagram"], "element": nary, "x": 560, "y": 420, "width": 44, "height": 28 });
    let node = run(&mut h, "diagram.place", place);
    h.run();
    shown(&mut h, &made["Order"]);
    h.state_mut().canvas.focused = true;
    key(&mut h, Key::Enter, Modifiers::COMMAND);
    for (text, then) in [("shipped", Key::Tab), ("Nowhere", Key::Enter)] {
        h.event(egui::Event::Text(text.into()));
        h.run();
        key(&mut h, then, Modifiers::NONE);
    }
    let diamond = |h: &Harness<'static, Shell>| rect_of(h, &format!("workspace.canvas.node.{node}")).center();
    let at = diamond(&h);
    click(&mut h, at);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    for id in ["workspace.properties.end.0.edit", "workspace.properties.end.0.role"] {
        let at = reached(&mut h, id);
        click(&mut h, at);
    }
    h.event(egui::Event::Text("buyer".into()));
    h.run();
    let at = diamond(&h);
    right_click(&mut h, at);
    hold(&mut h, Some("workspace.properties.end.0.role"));
    let open = |h: &Harness<'static, Shell>| {
        let uml = uml_of(h.state());
        (uml.inline.is_some(), uml.nary_menu.is_some(), uml.nary_end.as_ref().map(|e| e.role.clone()))
    };
    assert_eq!(open(&h), (true, true, Some("orderbuyer".into())));
    key(&mut h, Key::Escape, Modifiers::NONE);
    assert_eq!(open(&h), (true, false, Some("orderbuyer".into())));
}

/// Shift+Escape is no key of an open list: the list stays, and so does the editor it belongs to.
#[test]
fn shift_escape_leaves_an_open_list_as_it_is() {
    let mut h = opened_by(class_properties("Customer").0, "workspace.properties.constraints.add");
    hold(&mut h, Some("workspace.properties.constraint.language"));
    key(&mut h, Key::ArrowDown, Modifiers::ALT);
    let open = |h: &Harness<'static, Shell>| (h.state().panels.menu.is_some(), uml_of(h.state()).constraint.is_some());
    assert_eq!(open(&h), (true, true));
    key(&mut h, Key::Escape, Modifiers::SHIFT);
    h.run_steps(2);
    assert_eq!(open(&h), (true, true));
}

/// Another metaclass picked with the mouse in the editor of a stereotype's extension, not applied.
fn metaclass_picked(mut h: Harness<'static, Shell>) -> Harness<'static, Shell> {
    let field = "workspace.properties.stereotype.extension.metaclass";
    for id in [field.to_string(), format!("{field}.3")] {
        let at = reached(&mut h, &id);
        click(&mut h, at);
    }
    assert_eq!(extension_now(&h), (Some("DataType".into()), Some("Add stereotype".into())), "picked, not applied");
    h
}

/// The metaclass picked in the open editor of an extension, and what Undo would take back.
fn extension_now(h: &Harness<'static, Shell>) -> (Option<String>, Option<String>) {
    let undo = h.state().session.as_ref().unwrap().undo_label().map(|l| l.to_string());
    (uml_of(h.state()).profile_edit.as_ref().map(|e| e.choice.clone()), undo)
}

/// Enter in a field, a tree or a drawing elsewhere leaves the metaclass picked for an extension as it
/// is, not applied, held down or not; so do a chord and Enter while a menu elsewhere is open.
#[test]
fn enter_elsewhere_keeps_the_extension_being_edited() {
    let kept = (Some("DataType".to_string()), Some("Add stereotype".to_string()));
    let mut h = metaclass_picked(extension());
    let at = rect_of(&h, FILTER).center();
    click(&mut h, at);
    h.event(egui::Event::Text("p".into()));
    h.run();
    // Held down: the filter lets go of the keyboard with the first press.
    for _ in 0..3 {
        h.event(egui::Event::Key { key: Key::Enter, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.event(egui::Event::Key { key: Key::Enter, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    h.run();
    assert_eq!(extension_now(&h), kept, "Models' filter");
    // Back in the editor by the mouse, with nothing holding the keyboard, Enter applies.
    let mut h = metaclass_picked(class_picked(h));
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(extension_now(&h), (None, Some("Change stereotype".into())), "picked with the mouse, Enter applies it");

    let mut h = metaclass_picked(extension());
    h.state_mut().explorer.focused = true;
    h.run();
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert!(h.state().explorer.rename.is_some(), "Enter in the tree opens the name");
    assert_eq!(extension_now(&h), kept, "Models' tree");
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert!(h.state().explorer.rename.is_none(), "Enter commits the name");
    assert_eq!(extension_now(&h), kept, "a name in Models");

    let mut h = metaclass_picked(extension());
    key(&mut h, Key::Enter, Modifiers::COMMAND);
    assert_eq!(extension_now(&h), kept, "a chord");

    let mut h = metaclass_picked(extension_in(modifiers_sample(ThemeKind::Light).0));
    h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Connect("object-link");
    h.state_mut().canvas.focused = true;
    h.run();
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert!(h.state().canvas.notice.is_some(), "Enter asks the drawing to finish");
    assert_eq!(extension_now(&h), kept, "a drawing on the canvas");

    for add_menu in ["workspace.explorer.add", "workspace.tools.relationship-kinds"] {
        let mut h = metaclass_picked(extension_in(modifiers_sample(ThemeKind::Light).0));
        let at = rect_of(&h, add_menu).center();
        click(&mut h, at);
        hold(&mut h, None);
        assert!(h.state().explorer.adding() || h.state().canvas.popover.is_some(), "{add_menu}: open");
        key(&mut h, Key::Enter, Modifiers::NONE);
        assert_eq!(extension_now(&h), kept, "{add_menu}");
    }
}

/// With a tool armed that draws end by end, Enter picks the row reached in an open list of
/// Properties, and the drawing does not take it.
#[test]
fn enter_picks_in_a_list_of_properties_while_a_drawing_is_armed() {
    let mut h = extension_in(modifiers_sample(ThemeKind::Light).0);
    h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Connect("object-link");
    h.state_mut().canvas.focused = true;
    h.run();
    let at = reached(&mut h, "workspace.properties.stereotype.extension.metaclass");
    click(&mut h, at);
    hold(&mut h, None);
    for press in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        key(&mut h, press, Modifiers::NONE);
    }
    assert_eq!((h.state().panels.menu, h.state().canvas.notice.as_deref()), (None, None), "picked, and no word of the drawing");
    assert_eq!(extension_now(&h).0.as_deref(), Some("Enumeration"), "the row reached");
}

/// With such a tool armed, the chord that opens a new row on a card opens none beside an open list of
/// Properties: the attribute being typed there stays.
#[test]
fn a_new_row_s_chord_beside_an_open_list_keeps_the_attribute_while_a_drawing_is_armed() {
    let (mut h, made) = modifiers_sample(ThemeKind::Light);
    shown(&mut h, &made["Order"]);
    let mut h = opened_by(h, "workspace.properties.attributes.add");
    uml_of_mut(h.state_mut()).member.as_mut().unwrap().name = "half".into();
    h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Connect("object-link");
    h.state_mut().canvas.focused = true;
    h.run();
    let at = rect_of(&h, "workspace.properties.member.visibility").center();
    click(&mut h, at);
    hold(&mut h, None);
    assert!(h.state().panels.menu.is_some(), "the list is open");
    key(&mut h, Key::Enter, Modifiers::COMMAND);
    assert_eq!(uml_of(h.state()).member.as_ref().map(|m| m.name.as_str()), Some("half"));
}

/// `h` with Class picked again for the extension.
fn class_picked(mut h: Harness<'static, Shell>) -> Harness<'static, Shell> {
    uml_of_mut(h.state_mut()).profile_edit.as_mut().unwrap().choice = "Class".into();
    h.run();
    h
}

/// The editor of an extension opens from the keyboard and stays, and Enter on its Apply applies.
#[test]
fn the_extension_s_editor_opens_and_applies_with_enter() {
    let mut h = extension();
    uml_of_mut(h.state_mut()).profile_edit = None;
    h.run();
    hold(&mut h, Some(&format!("{}.Class.edit", uml_profiles::EXTENDS_ROW_ID)));
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(extension_now(&h).0.as_deref(), Some("Class"), "opened, and still open");
    let mut h = metaclass_picked(h);
    hold(&mut h, Some("workspace.properties.stereotype.extension.apply"));
    key(&mut h, Key::Enter, Modifiers::NONE);
    assert_eq!(extension_now(&h), (None, Some("Change stereotype".into())));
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
            super::actor_properties::focus(&mut h, &id);
            if h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(&id))) {
                assert!(super::actor_properties::outlined(&h, &id), "{}: {id}", editor.name);
                seen.insert(id);
            }
        }
    }
    for id in ["class.owner", "stereotype.extension.metaclass", "templateBinding.substitution.0.argument"] {
        assert!(seen.contains(&format!("workspace.properties.{id}")), "{id} has the keyboard: {seen:?}");
    }
}

/// Each editor of Properties goes with the state it was opened on when another takes its place, a branch
/// switched to or a version restored, what is typed in it with it; what the tools draw and place stays
/// (AR-1072).
#[test]
fn no_editor_outlives_the_state_it_was_opened_on() {
    for editor in EDITORS {
        let mut h = (editor.open)();
        assert!((editor.draft)(uml_of(h.state())).is_some(), "{}: open", editor.name);
        uml_of_mut(h.state_mut()).relation = uml_relate::Relate::Dependency;
        archforge_ui_egui::testing::notation_states(h.state_mut()).history_replaced();
        h.run();
        let uml = uml_of(h.state());
        assert_eq!(((editor.draft)(uml), uml.relation), (None, uml_relate::Relate::Dependency), "{}", editor.name);
    }
}

/// A name typed on a card is not of Properties and is not dropped with its editors.
#[test]
fn what_is_typed_on_a_card_does_not_go_with_the_editors() {
    use super::use_case_contexts::{drawn_library, spot, typed};
    let (mut h, _, cards) = drawn_library();
    let at = spot(&h, &cards, "Top");
    click(&mut h, at);
    key(&mut h, egui::Key::Enter, egui::Modifiers::COMMAND);
    typed(&mut h, "isbn");
    archforge_ui_egui::testing::notation_states(h.state_mut()).history_replaced();
    h.run();
    assert_eq!(uml_of(h.state()).inline.as_ref().map(|i| i.edit.name.as_str()), Some("isbn"));
}

/// A template binding drawn while a branch switch runs has its Apply in Properties alone: it goes with the
/// branch it was drawn on, so none is made on the other, and stays when the switch is refused.
#[test]
fn a_binding_drawn_while_a_switch_runs_is_not_made_on_the_other_branch() {
    for refused in [true, false] {
        let (mut h, _, (from, to)) = binding_sample(ThemeKind::Light);
        let host = std::sync::Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let there = rows_now(&h);
        h.state_mut().switch_branch("elsewhere".into()).unwrap();
        h.run_steps(4);
        let at = |h: &Harness<'static, Shell>, node| rect_of(h, &format!("workspace.canvas.node.{node}")).center();
        let (from, to) = (at(&h, from), at(&h, to));
        relate_from(&mut h, uml_relate::Relate::TemplateBinding, from, to);
        assert!(h.state().is_held() && uml_of(h.state()).binding.is_some(), "drawn while held");
        let ends = host.switches.lock().unwrap().remove(0);
        ends.check.send(if refused { Err("It can't be read.".to_string().into()) } else { Ok(there.clone()) }).unwrap();
        h.steps(4);
        if !refused {
            ends.moved.0.send(Ok(())).unwrap();
        }
        h.steps(8);
        let apply = h.state().widgets().iter().any(|w| w.id == "workspace.properties.templateBinding.apply");
        assert_eq!((h.state().is_held(), uml_of(h.state()).binding.is_some(), apply), (false, refused, refused));
    }
}
