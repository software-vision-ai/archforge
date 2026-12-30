use super::actor_figures::{Actors, RENAME, Window, figures, id, node_id, open, place, revision, structure};
use super::actors::{added, agent, row};
use super::toolbars::press;
use super::use_case_contexts::{run, select, tap, typed};
use super::*;
use egui::{Key, Modifiers};
use egui_kittest::kittest::NodeT as _;
use serde_json::json;

const IN_MODELS: &str = "workspace.explorer.rename";
const NOTE: &str = "workspace.canvas.note";
const PROPERTIES: &str = "workspace.properties.name";
const ON_CARD: &str = "workspace.canvas.member.name";
const TYPE_ON_CARD: &str = "workspace.canvas.member.type";
const MEMBER: &str = "workspace.properties.member.name";
const PARAMETER: &str = "workspace.properties.member.parameter.0.name";
const NEXT_PARAMETER: &str = "workspace.properties.member.parameter.1.name";
const MULTIPLICITY: &str = "workspace.properties.member.parameter.0.multiplicity";
const NEXT_MULTIPLICITY: &str = "workspace.properties.member.parameter.1.multiplicity";
const ATTRIBUTE_MULTIPLICITY: &str = "workspace.properties.member.multiplicity";
const DEFAULT: &str = "workspace.properties.member.default";
const ROLE: &str = "workspace.properties.end.0.role";
const SKILL: &str = "workspace.skill.name";

pub(super) fn shown(h: &Window, field: &str) -> String {
    let id = archforge_ui_egui::widgets::egui_id(field).accesskit_id();
    let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id).unwrap_or_else(|| panic!("no field {field}"));
    node.accesskit_node().value().unwrap_or_default()
}

const STEPS_TO_AN_UNDO_POINT: usize = 70;

fn a_while(h: &mut Window) {
    for _ in 0..STEPS_TO_AN_UNDO_POINT {
        h.step();
    }
}

fn back(h: &mut Window) {
    key(h, Key::Z, Modifiers::COMMAND);
}

fn retyped(h: &mut Window, field: &str, text: &str) {
    a_while(h);
    key(h, Key::A, Modifiers::COMMAND);
    typed(h, text);
    a_while(h);
    assert_eq!(shown(h, field), text);
}

fn goes_astray(h: &mut Window, field: &str, opened: &str) -> Option<String> {
    let before = revision(h);
    assert_eq!(shown(h, field), opened, "{field}");
    assert!(h.ctx.memory(|m| m.has_focus(archforge_ui_egui::widgets::egui_id(field))), "{field} has the keyboard");
    for n in 1..4 {
        back(h);
        let now = shown(h, field);
        if now != opened {
            return Some(format!("{now:?} after {n} Ctrl+Z in {opened:?}"));
        }
    }
    typed(h, "x");
    assert_ne!(shown(h, field), opened, "{field}");
    back(h);
    let now = shown(h, field);
    if now != opened {
        return Some(format!("{now:?} after typing and one Ctrl+Z in {opened:?}"));
    }
    a_while(h);
    typed(h, "yz");
    a_while(h);
    back(h);
    back(h);
    let now = shown(h, field);
    assert_eq!(revision(h), before, "{field}: the model did not move");
    (now != opened).then(|| format!("{now:?} after typing twice in {opened:?}"))
}

struct World {
    h: Window,
    actors: [String; 2],
    figures: [String; 2],
    notes: [String; 2],
    loan: String,
    attributes: [String; 2],
    pay: [String; 2],
    skills: [String; 2],
    classes: String,
}

fn world() -> World {
    let (Actors { mut h, made, member, lending, .. }, [figure, _]) = figures(ThemeKind::Light);
    let guest = added(&mut h, &made["Services"], "Guest");
    let beside = place(&mut h, &lending, &guest, 560, 200);
    let notes = [("Asks first", 300), ("Pays later", 560)].map(|(text, x)| {
        let p = json!({ "diagram": lending, "text": text, "x": x, "y": 420 });
        agent(&mut h, "diagram.note", p)["id"].as_str().unwrap().to_string()
    });
    let loan = made["Loan"].clone();
    let attributes = ["due", "fee"].map(|name| run(&mut h, "uml.attribute.add", json!({ "class": loan, "name": name, "type": "" })));
    let pay = [("pay", ["sum", "on"]), ("end", ["why", "who"])].map(|(name, of)| {
        let of = of.map(|name| json!({ "name": name }));
        run(&mut h, "uml.operation.add", json!({ "class": loan, "name": name, "parameters": of }))
    });
    let skills = ["Lending rules", "Paying rules"].map(|name| run(&mut h, "skill.add", json!({ "name": name, "body": "Be kind." })));
    let classes = structure(&mut h, &made["Services"], "Classes");
    place(&mut h, &classes, &loan, 300, 200);
    open(&mut h, &lending);
    World { h, actors: [member, guest], figures: [figure, beside], notes, loan, attributes, pay, skills, classes }
}

type Opens = fn(&mut World, usize) -> &'static str;

const FIELDS: [(&str, &str, Opens); 9] = [
    ("a name on the canvas", RENAME, |w, n| {
        press(&mut w.h, &node_id(&w.figures[n].clone()));
        tap(&mut w.h, Key::F2);
        ["Member", "Guest"][n]
    }),
    ("a note", NOTE, |w, n| {
        let at = rect_of(&w.h, &node_id(&w.notes[n])).center();
        double_click(&mut w.h, at);
        ["Asks first", "Pays later"][n]
    }),
    ("a name in Models", IN_MODELS, |w, n| {
        press(&mut w.h, &row(&w.actors[n].clone()));
        tap(&mut w.h, Key::F2);
        ["Member", "Guest"][n]
    }),
    ("a name in Properties", PROPERTIES, |w, n| {
        press(&mut w.h, &row(&w.actors[n].clone()));
        press(&mut w.h, PROPERTIES);
        ["Member", "Guest"][n]
    }),
    ("a member's name on a card", ON_CARD, |w, n| {
        on_card(w, Some(n));
        ["due", "fee"][n]
    }),
    ("a member's type on a card", TYPE_ON_CARD, |w, n| {
        on_card(w, Some(n));
        tap(&mut w.h, Key::Tab);
        ""
    }),
    ("a member's name in Properties", MEMBER, |w, n| {
        in_properties(w, uml_panel::MemberKind::Attribute, w.attributes[n].clone());
        ["due", "fee"][n]
    }),
    ("a parameter's name", PARAMETER, |w, n| {
        in_properties(w, uml_panel::MemberKind::Operation, w.pay[n].clone());
        press(&mut w.h, PARAMETER);
        ["sum", "why"][n]
    }),
    ("a skill's name", SKILL, |w, n| {
        skill_shown(w, n);
        press(&mut w.h, SKILL);
        ["Lending rules", "Paying rules"][n]
    }),
];

fn on_card(w: &mut World, n: Option<usize>) {
    open(&mut w.h, &w.classes.clone());
    let (class, member) = (id(&w.loan), n.map(|n| id(&w.attributes[n])));
    assert!(archforge_ui_egui::testing::cx(w.h.state_mut(), |cx| uml_inline::open(cx, class, uml_panel::MemberKind::Attribute, member)));
    w.h.run_steps(3);
}

fn in_properties(w: &mut World, kind: uml_panel::MemberKind, member: String) {
    select(&mut w.h, &[&w.loan.clone()]);
    w.h.run_steps(2);
    let class = id(&w.loan);
    archforge_ui_egui::testing::cx(w.h.state_mut(), |cx| uml_panel::open(cx, class, kind, Some(id(&member))));
    w.h.run_steps(3);
}

fn skill_shown(w: &mut World, n: usize) {
    archforge_ui_egui::skill_tab::open(w.h.state_mut(), id(&w.skills[n]));
    w.h.run_steps(3);
}

fn enter(h: &mut Window, field: &str) {
    key(h, Key::Enter, if field == NOTE { Modifiers::COMMAND } else { Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn undo_in_a_name_knows_nothing_of_the_element_before() {
    let mut astray = Vec::new();
    for (what, field, opens) in FIELDS {
        for after in ["Enter", "Escape"] {
            let mut w = world();
            opens(&mut w, 0);
            retyped(&mut w.h, field, "Boolean");
            if after == "Enter" {
                enter(&mut w.h, field);
            } else {
                tap(&mut w.h, Key::Escape);
            }
            let opened = opens(&mut w, 1);
            astray.extend(goes_astray(&mut w.h, field, opened).map(|why| format!("{what}, after {after}: {why}")));
        }
    }
    assert!(astray.is_empty(), "{astray:#?}");
}

#[test]
fn undo_in_a_name_opened_again_knows_nothing_of_the_time_before() {
    let mut astray = Vec::new();
    for (what, field, opens) in FIELDS.into_iter().filter(|(_, field, _)| ![PROPERTIES, SKILL].contains(field)) {
        let mut w = world();
        opens(&mut w, 0);
        retyped(&mut w.h, field, "Boolean");
        enter(&mut w.h, field);
        opens(&mut w, 0);
        astray.extend(goes_astray(&mut w.h, field, "Boolean").map(|why| format!("{what}: {why}")));
    }
    assert!(astray.is_empty(), "{astray:#?}");
}

#[test]
fn undo_in_a_name_that_keeps_the_keyboard_goes_by_the_element_shown() {
    let mut astray = Vec::new();
    let mut w = world();
    select(&mut w.h, &[&w.actors[0].clone()]);
    press(&mut w.h, PROPERTIES);
    retyped(&mut w.h, PROPERTIES, "Boolean");
    select(&mut w.h, &[&w.actors[1].clone()]);
    w.h.run_steps(3);
    astray.extend(goes_astray(&mut w.h, PROPERTIES, "Guest"));

    skill_shown(&mut w, 1);
    skill_shown(&mut w, 0);
    press(&mut w.h, SKILL);
    retyped(&mut w.h, SKILL, "Boolean");
    skill_shown(&mut w, 1);
    astray.extend(goes_astray(&mut w.h, SKILL, "Paying rules"));
    assert!(astray.is_empty(), "{astray:#?}");
}

#[test]
fn undo_in_the_next_new_member_knows_nothing_of_the_one_before() {
    let mut astray = Vec::new();
    for field in [ON_CARD, TYPE_ON_CARD] {
        let mut w = world();
        on_card(&mut w, None);
        retyped(&mut w.h, ON_CARD, "rating");
        tap(&mut w.h, Key::Tab);
        retyped(&mut w.h, TYPE_ON_CARD, "Integer");
        enter(&mut w.h, TYPE_ON_CARD);
        if field == TYPE_ON_CARD {
            tap(&mut w.h, Key::Tab);
        }
        astray.extend(goes_astray(&mut w.h, field, "").map(|why| format!("{field}: {why}")));
    }
    assert!(astray.is_empty(), "{astray:#?}");
}

#[test]
fn undo_in_a_parameters_fields_knows_nothing_of_the_parameter_that_was_there() {
    let mut astray = Vec::new();
    for (first, next, typed) in [(PARAMETER, NEXT_PARAMETER, ["Reader", "Writer"]), (MULTIPLICITY, NEXT_MULTIPLICITY, ["0..1", "2..5"])] {
        let mut w = world();
        let pay = w.pay[0].clone();
        in_properties(&mut w, uml_panel::MemberKind::Operation, pay);
        for (field, text) in [first, next].into_iter().zip(typed) {
            press(&mut w.h, field);
            retyped(&mut w.h, field, text);
        }
        press(&mut w.h, "workspace.properties.member.parameter.0.remove");
        press(&mut w.h, first);
        astray.extend(goes_astray(&mut w.h, first, typed[1]).map(|why| format!("{first}, one removed above: {why}")));
        press(&mut w.h, "workspace.properties.member.parameter.add");
        press(&mut w.h, next);
        astray.extend(goes_astray(&mut w.h, next, "").map(|why| format!("{next}, one added: {why}")));
    }
    assert!(astray.is_empty(), "{astray:#?}");
}

#[test]
fn undo_in_an_attributes_fields_knows_nothing_of_the_attribute_before() {
    let mut astray = Vec::new();
    for (field, opened) in [(ATTRIBUTE_MULTIPLICITY, ""), (DEFAULT, "")] {
        let mut w = world();
        let [due, fee] = w.attributes.clone();
        in_properties(&mut w, uml_panel::MemberKind::Attribute, due);
        press(&mut w.h, field);
        retyped(&mut w.h, field, "0..1");
        enter(&mut w.h, field);
        in_properties(&mut w, uml_panel::MemberKind::Attribute, fee);
        press(&mut w.h, field);
        astray.extend(goes_astray(&mut w.h, field, opened).map(|why| format!("{field}: {why}")));
    }
    assert!(astray.is_empty(), "{astray:#?}");
}

#[test]
fn undo_in_a_role_knows_nothing_of_the_association_of_three_shown_between() {
    let mut w = world();
    let loan = w.loan.clone();
    let line = run(&mut w.h, "uml.association.add", json!({ "from": loan, "to": loan }));
    let three = run(&mut w.h, "uml.association.add-nary", json!({ "classes": [loan, loan, loan] }));
    select(&mut w.h, &[&line]);
    w.h.run_steps(3);
    assert_eq!(shown(&w.h, ROLE), "");
    select(&mut w.h, &[&three]);
    w.h.run_steps(3);
    archforge_ui_egui::testing::cx(w.h.state_mut(), |cx| uml_nary::open(cx, id(&three), 0));
    w.h.run_steps(3);
    retyped(&mut w.h, ROLE, "Boolean");
    tap(&mut w.h, Key::Escape);
    select(&mut w.h, &[&line]);
    w.h.run_steps(3);
    press(&mut w.h, ROLE);
    assert_eq!(goes_astray(&mut w.h, ROLE, ""), None);
}

#[test]
fn undo_after_a_refused_enter_still_knows_what_was_typed() {
    for (_, field, opens) in FIELDS.into_iter().filter(|(_, field, _)| [RENAME, NOTE, IN_MODELS, TYPE_ON_CARD].contains(field)) {
        let mut w = world();
        let opened = opens(&mut w, 0);
        retyped(&mut w.h, field, "Boolean");
        retyped(&mut w.h, field, if field == TYPE_ON_CARD { "Currency" } else { " " });
        let before = revision(&w.h);
        enter(&mut w.h, field);
        assert_eq!(revision(&w.h), before, "{field}: refused");
        if field == IN_MODELS {
            press(&mut w.h, "workspace.explorers.diagrams");
            assert!(!has_id(&w.h, field));
            assert!(archforge_ui_egui::testing::clear_to_leave(w.h.state_mut(), None).is_err(), "it is brought back");
            w.h.run_steps(4);
        }
        let mut seen = Vec::new();
        for _ in 0..4 {
            back(&mut w.h);
            seen.push(shown(&w.h, field));
        }
        assert!(seen.contains(&"Boolean".to_string()) && seen[3] == opened, "{field}: {seen:?}");
    }
}

#[test]
fn undo_in_the_edit_menu_still_knows_what_was_typed_in_the_name_shown() {
    for (field, opened) in [(PROPERTIES, "Member"), (SKILL, "Lending rules")] {
        let mut w = world();
        w.h.state_mut().in_window_menu = true;
        select(&mut w.h, &[&w.actors[0].clone()]);
        if field == SKILL {
            skill_shown(&mut w, 0);
        }
        press(&mut w.h, field);
        retyped(&mut w.h, field, "Boolean");
        press(&mut w.h, "strip.menu.edit");
        press(&mut w.h, "strip.menu.row.edit.undo");
        w.h.run_steps(4);
        assert_eq!(shown(&w.h, field), opened);
    }
}
