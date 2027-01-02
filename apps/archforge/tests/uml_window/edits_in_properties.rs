use super::actor_figures::{Window, id, open};
use super::actors::row;
use super::toolbars::press;
use super::use_case_contexts::{run, select, tap, typed};
use super::*;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::clear_to_leave;
use archforge_uml_ui::snapshot::uml_objects::VALUE_ID;
use archforge_uml_ui::snapshot::uml_slots::SLOT_ID;
use egui::Key;
use serde_json::json;
use std::collections::BTreeMap;

const NAME: &str = "workspace.properties.name";
const BINDING: &str = "workspace.properties.templateBinding";

type Made = BTreeMap<&'static str, String>;

fn shop() -> (Window, Made) {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 640.0));
    let mut made = Made::new();
    let mut add = |name: &'static str, cmd: &str, params: serde_json::Value| {
        let id = run(&mut h, cmd, params);
        made.insert(name, id.clone());
        id
    };
    let shop = add("Shop", "uml.package.add", json!({ "name": "Shop" }));
    let [order, item, extra, pair, repository] =
        ["Order", "Item", "Extra", "Pair", "Repository"].map(|name| add(name, "uml.class.add", json!({ "package": shop, "name": name })));
    let age = add("age", "uml.attribute.add", json!({ "class": item, "name": "age", "type": "Integer" }));
    let rex = add("rex", "uml.object.add", json!({ "package": shop, "name": "rex", "classifiers": [item] }));
    add("slot", "uml.slot.set", json!({ "object": rex, "feature": age, "values": ["3"] }));
    let integer = named(&h, archforge_uml::PRIMITIVE_TYPE, "Integer").to_string();
    let mut add = |name: &'static str, cmd: &str, params: serde_json::Value| {
        let id = run(&mut h, cmd, params);
        made.insert(name, id.clone());
        id
    };
    add("n", "uml.object.add", json!({ "package": shop, "name": "n", "classifiers": [integer] }));
    add("holds", "uml.association.add", json!({ "from": order, "to": item }));
    add("uses", "uml.dependency.add", json!({ "client": order, "supplier": extra }));
    add("sold", "uml.association.add-nary", json!({ "classes": [order, item, extra], "name": "sold" }));
    let profile = add("Storage", "uml.profile.add", json!({ "name": "Storage" }));
    let entity = add("Entity", "uml.stereotype.add", json!({ "profile": profile, "name": "Entity", "extends": ["Class"] }));
    add("size", "uml.attribute.add", json!({ "class": entity, "name": "size", "type": "Integer" }));
    add("applied", "uml.profile.apply", json!({ "package": shop, "profile": profile }));
    add("stereotyped", "uml.stereotype.apply", json!({ "element": order, "stereotype": entity }));
    for (parameter, class) in [("T", &repository), ("A", &pair)] {
        add(parameter, "uml.template-parameter.add", json!({ "classifier": class, "name": parameter }));
    }
    add("binding", "uml.template-binding.add", json!({ "bound": order, "template": repository, "arguments": { "T": item } }));
    for (diagram, cards) in [("Classes", vec![(&order, 100), (&repository, 400), (&extra, 700)]), ("Result", vec![(&order, 100)])] {
        let d = add(diagram, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": shop, "name": diagram }));
        for (class, x) in cards {
            add("card", "diagram.place", json!({ "diagram": d, "element": class, "x": x, "y": 100 }));
        }
    }
    for (name, cmd) in [("Member", "uml.actor.add"), ("Lend", "uml.use-case.add"), ("Renew", "uml.use-case.add")] {
        let home = if name == "Member" { "package" } else { "owner" };
        made.insert(name, run(&mut h, cmd, json!({ home: shop, "name": name })));
    }
    made.insert("lends", run(&mut h, "uml.association.add", json!({ "from": made["Member"], "to": made["Lend"] })));
    made.insert("takes in", run(&mut h, "uml.include.add", json!({ "including": made["Lend"], "included": made["Renew"] })));
    made.insert("skill", run(&mut h, "skill.add", json!({ "name": "Lending rules", "body": "Be kind." })));
    select(&mut h, &[]);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().explorer.expanded.insert(id(&shop));
    open(&mut h, &made["Result"]);
    press(&mut h, "workspace.canvas.effective.toggle");
    h.run_steps(3);
    assert!(h.state().canvas.effective.contains_key(&id(&made["Result"])));
    open(&mut h, &made["Classes"]);
    h.run();
    (h, made)
}

fn shown(h: &mut Window, element: &str) {
    select(h, &[element]);
    h.state_mut().state.show_panel(Panel::Properties);
    h.run();
}

fn pressed(h: &mut Window, id: &str) {
    let at = reached_in_properties(h, id);
    click(h, at);
}

fn overtyped(h: &mut Window, text: &str) {
    key(h, Key::A, egui::Modifiers::COMMAND);
    typed(h, text);
}

fn refused(h: &mut Window, field: &str, text: &str) {
    reached_in_properties(h, field);
    retype(h, field, text);
    tap(h, Key::Enter);
}

const EDITS: [&str; 18] = [
    "a name",
    "a dependency's name",
    "a new attribute",
    "a new constraint",
    "a new qualifier",
    "a new template parameter",
    "an applied profile",
    "an end of an n-ary association",
    "the question on removing such an end",
    "a refused value of a slot",
    "a refused value of an object",
    "a refused value of a stereotype",
    "a refused multiplicity of an end",
    "the modifiers of an end",
    "another use case of an association",
    "another use case of an include",
    "another template of a binding",
    "a new binding",
];

struct Open {
    h: Window,
    made: Made,
    field: String,
    text: &'static str,
}

fn opened(what: &str) -> Open {
    let (mut h, made) = shop();
    let (field, text): (String, &str) = match what {
        "a name" => {
            shown(&mut h, &made["Order"]);
            retype(&mut h, NAME, "Ordered");
            (NAME.into(), "Ordered")
        }
        "a dependency's name" => {
            shown(&mut h, &made["uses"]);
            retype(&mut h, "workspace.properties.dependency.name", "needs");
            ("workspace.properties.dependency.name".into(), "needs")
        }
        "a new attribute" => {
            shown(&mut h, &made["Order"]);
            pressed(&mut h, "workspace.properties.attributes.add");
            overtyped(&mut h, "total");
            ("workspace.properties.member.name".into(), "total")
        }
        "a new constraint" => {
            shown(&mut h, &made["Order"]);
            pressed(&mut h, "workspace.properties.constraints.add");
            overtyped(&mut h, "paid");
            ("workspace.properties.constraint.name".into(), "paid")
        }
        "a new qualifier" => {
            shown(&mut h, &made["holds"]);
            pressed(&mut h, "workspace.properties.end.0.qualifiers.add");
            overtyped(&mut h, "number");
            ("workspace.properties.end.0.qualifier.0.name".into(), "number")
        }
        "a new template parameter" => {
            shown(&mut h, &made["Repository"]);
            pressed(&mut h, "workspace.properties.class.templateParameters.add");
            overtyped(&mut h, "Key");
            ("workspace.properties.class.templateParameter.1.name".into(), "Key")
        }
        "an applied profile" => {
            shown(&mut h, &made["Shop"]);
            let applied = format!("workspace.properties.package.profile.{}.edit", made["Storage"]);
            pressed(&mut h, &applied);
            ("workspace.properties.package.profileEditor.cancel".into(), "")
        }
        "an end of an n-ary association" => {
            shown(&mut h, &made["sold"]);
            pressed(&mut h, "workspace.properties.end.0.edit");
            overtyped(&mut h, "buyer");
            ("workspace.properties.end.0.role".into(), "buyer")
        }
        "the question on removing such an end" => {
            shown(&mut h, &made["sold"]);
            pressed(&mut h, "workspace.properties.end.0.edit");
            pressed(&mut h, "workspace.properties.end.0.remove");
            ("workspace.properties.association.ends.removeConfirm.keep".into(), "Keep 3 ends")
        }
        "a refused value of a slot" => {
            shown(&mut h, &made["rex"]);
            let value = format!("{SLOT_ID}.{}.value.0", made["age"]);
            refused(&mut h, &value, "old");
            (value, "old")
        }
        "a refused value of an object" => {
            shown(&mut h, &made["n"]);
            refused(&mut h, VALUE_ID, "old");
            (VALUE_ID.into(), "old")
        }
        "a refused value of a stereotype" => {
            shown(&mut h, &made["Order"]);
            let value = format!("workspace.properties.stereotypes.applied.{}.value.{}", made["Entity"], made["size"]);
            refused(&mut h, &value, "many");
            (value, "many")
        }
        "a refused multiplicity of an end" => {
            shown(&mut h, &made["holds"]);
            refused(&mut h, "workspace.properties.end.1.multiplicity", "many");
            ("workspace.properties.end.1.multiplicity".into(), "many")
        }
        "the modifiers of an end" => {
            shown(&mut h, &made["holds"]);
            pressed(&mut h, "workspace.properties.end.1.modifiers");
            pressed(&mut h, "workspace.properties.end.1.read-only");
            ("workspace.properties.end.1.read-only".into(), "")
        }
        "another use case of an association" | "another use case of an include" => {
            let (line, goal) = match what {
                "another use case of an include" => ("takes in", "workspace.properties.include.included"),
                _ => ("lends", "workspace.properties.association.use-case"),
            };
            shown(&mut h, &made[line]);
            pressed(&mut h, goal);
            pressed(&mut h, &format!("{goal}.1"));
            (goal.into(), "")
        }
        "another template of a binding" => {
            shown(&mut h, &made["binding"]);
            pressed(&mut h, &format!("{BINDING}.template"));
            pressed(&mut h, &format!("{BINDING}.template.0"));
            (format!("{BINDING}.cancel"), "")
        }
        _ => {
            let nodes = [&made["Extra"], &made["Repository"]].map(|class| id(&node_on(&h, class, &made["Classes"])));
            let d = h.state().session.as_ref().unwrap().doc().by_uuid(id(&made["Classes"])).unwrap();
            uml_of_mut(h.state_mut()).relation = uml_relate::Relate::TemplateBinding;
            archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_relate::connect(cx, d, nodes[0], nodes[1]));
            h.run();
            (format!("{BINDING}.cancel"), "")
        }
    };
    h.run();
    let open = Open { h, made, field, text };
    assert!(open.seen(), "{what}: open");
    open
}

impl Open {
    fn seen(&self) -> bool {
        let state = &self.h.state().state;
        let shows = !state.panel_collapsed && state.panel == Panel::Properties;
        let field = self.h.state().widgets().iter().any(|w| w.id == self.field).then(|| rect_of(&self.h, &self.field).center());
        let view = if self.field.starts_with(BINDING) { None } else { self.h.state().panels.body };
        let text = self.text.is_empty() || painted(&self.h).iter().any(|t| t == self.text);
        shows && text && field.is_some_and(|at| view.unwrap_or(self.h.ctx.content_rect()).contains(at))
    }

    fn edits(&self) -> String {
        let (name, uml) = (&self.h.state().panels.name, uml_of(self.h.state()));
        let unwritten = |e: &&uml_relate::EndsEdit| e.role != e.written_role || e.multiplicity != e.written || e.modifiers != e.written_modifiers;
        let ends = uml.ends.as_ref().filter(unwritten).map(|e| (e.association, &e.role, &e.multiplicity, &e.modifiers));
        let cards = (&uml.member, &uml.constraint, &uml.qualifier, &uml.template, &uml.profile_edit, &uml.nary_end, &uml.nary_remove);
        format!("{name:?} {cards:?} {:?}", (&uml.slots, &uml.object_value, &uml.stereotypes.value, ends, &uml.role_pick, &uml.binding))
    }

    fn refused(&mut self) -> bool {
        clear_to_leave(self.h.state_mut(), None).is_err()
    }

    fn back_in_sight(&mut self) -> Result<(), &'static str> {
        let was = self.edits();
        if self.seen() {
            return Err("never out of sight");
        }
        if !self.refused() {
            return Err("not refused");
        }
        self.h.run_steps(5);
        match () {
            () if self.edits() != was => Err("the edit changed"),
            () if !self.seen() => Err("refused, and no field in sight"),
            () if !self.refused() => Err("not refused again"),
            () => Ok(()),
        }
    }
}

fn all_back(cases: impl IntoIterator<Item = (String, Open)>) {
    let failed: Vec<String> = cases.into_iter().filter_map(|(case, mut open)| Some(format!("{case}: {}", open.back_in_sight().err()?))).collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

fn shows_skill(h: &mut Window, made: &Made) {
    archforge_ui_egui::skill_tab::open(h.state_mut(), id(&made["skill"]));
    h.run_steps(3);
}

const PROPERTIES: &str = "workspace.panels.properties";
const SKILLS: &str = "workspace.panels.skills";
const NAMES: &[&str] = &["a name", "a dependency's name"];
const VALUES: &[&str] = &["a refused value of a slot", "a refused value of an object", "a refused multiplicity of an end", "the modifiers of an end"];
const BINDINGS: &[&str] = &["another template of a binding", "a new binding"];

fn except(ended: &[&[&str]]) -> Vec<&'static str> {
    EDITS.into_iter().filter(|what| !ended.concat().contains(what)).collect()
}

type Way = fn(&mut Window, &Made);
type Ways = Vec<(&'static str, Vec<&'static str>, Way)>;

fn after(ways: Ways) {
    all_back(ways.into_iter().flat_map(|(way, edits, go)| {
        edits.into_iter().map(move |what| {
            let mut open = opened(what);
            go(&mut open.h, &open.made);
            open.h.run_steps(3);
            (format!("{way}, {what}"), open)
        })
    }));
}

fn closed() -> Ways {
    vec![("Properties folded", except(&[NAMES]), |h, _| press(h, PROPERTIES)), ("Skills open", except(&[NAMES]), |h, _| press(h, SKILLS))]
}

#[test]
fn a_refusal_opens_properties_on_the_edit_it_means() {
    after(closed());
}

const NEVER_SCROLLED: &[&str] =
    &["a dependency's name", "a refused value of a slot", "a refused value of an object", "another use case of an include"];

fn scrolled_away(open: &mut Open) {
    for by in [-5000.0, 5000.0] {
        if open.seen() {
            wheel_properties(&mut open.h, by);
        }
    }
}

#[test]
fn a_refusal_scrolls_properties_back_to_the_edit_it_means() {
    all_back(except(&[NEVER_SCROLLED, BINDINGS]).into_iter().map(|what| {
        let mut open = opened(what);
        if what == "another use case of an association" {
            open.h.set_size(egui::vec2(1600.0, 420.0));
            open.h.run();
        }
        scrolled_away(&mut open);
        (what.to_string(), open)
    }));
}

fn on_another_element() -> Ways {
    vec![
        ("folded, another selected", except(&[NAMES]), |h, made| {
            press(h, PROPERTIES);
            press(h, &row(&made["Pair"]));
        }),
        ("Skills open, another selected", except(&[NAMES, VALUES]), |h, made| {
            press(h, SKILLS);
            press(h, &row(&made["Pair"]));
        }),
        ("another selected", vec!["a dependency's name"], |h, made| press(h, &row(&made["Pair"]))),
        ("an agent selects another", NAMES.to_vec(), |h, made| select(h, &[&made["Pair"]])),
    ]
}

#[test]
fn a_refusal_goes_back_to_the_element_of_the_edit_it_means() {
    after(on_another_element());
}

fn on_another_tab() -> Ways {
    vec![
        ("Effective contents", except(&[VALUES, BINDINGS]), |h, made| open(h, &made["Result"])),
        ("folded, Effective contents", except(&[NAMES]), |h, made| {
            press(h, PROPERTIES);
            open(h, &made["Result"]);
        }),
        ("Skills open, a skill's tab", except(&[NAMES]), |h, made| {
            press(h, SKILLS);
            shows_skill(h, made);
        }),
    ]
}

#[test]
fn a_refusal_goes_back_from_another_tab_to_the_edit_it_means() {
    after(on_another_tab());
}

fn with_modifiers_closed() -> Ways {
    vec![("closed", vec!["the modifiers of an end"], |h, _| press(h, "workspace.properties.end.1.modifiers"))]
}

#[test]
fn a_refusal_opens_the_modifiers_it_means() {
    after(with_modifiers_closed());
}

fn no_room() -> Ways {
    vec![("a narrow window", EDITS.to_vec(), |h, _| {
        h.set_size(egui::vec2(800.0, 640.0));
        h.run();
    })]
}

#[test]
fn a_refusal_makes_room_for_the_edit_it_means() {
    after(no_room());
}

#[test]
fn a_refusal_shows_an_edit_that_never_had_room() {
    let (mut h, made) = shop();
    let order = id(&made["Order"]);
    select(&mut h, &[&made["Pair"]]);
    h.state_mut().state.show_panel(Panel::Properties);
    h.run_steps(2);
    h.set_size(egui::vec2(800.0, 640.0));
    h.run_steps(2);
    assert!(archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_inline::open(cx, order, uml_panel::MemberKind::Attribute, None)));
    h.run_steps(2);
    overtyped(&mut h, "total");
    press(&mut h, "workspace.canvas.member.details");
    h.run_steps(3);
    let mut open = Open { h, made, field: "workspace.properties.member.name".into(), text: "total" };
    assert!(!open.seen() && open.refused(), "sent on to Properties, which had no room");
    open.h.run_steps(5);
    assert!(open.seen() && open.refused(), "in sight, with its text");
}

#[test]
fn a_refused_step_says_so_beside_the_edit_it_means() {
    let mut open = opened("a new attribute");
    press(&mut open.h, SKILLS);
    let pair = row(&open.made["Pair"]);
    press(&mut open.h, &pair);
    let was = open.edits();
    press(&mut open.h, "workspace.canvas.effective.toggle");
    assert!(painted_has(&open.h, "Finish or cancel your edit first."), "refused");
    assert!(open.seen() && open.edits() == was, "with the attribute in sight");
}

const EDIT_OPEN: &str = "Finish or cancel your edit first.";

fn refuses_a_step(open: &mut Open) -> bool {
    archforge_ui_egui::testing::view_version(open.h.state_mut(), "c1".into(), "yesterday".into());
    open.h.run_steps(30);
    painted_has(&open.h, EDIT_OPEN) && open.seen()
}

fn as_it_goes_out_of_sight(mut open: Open, hides: impl FnOnce(&mut Open)) -> Option<&'static str> {
    if !refuses_a_step(&mut open) {
        return Some("not said beside its field");
    }
    let was = open.edits();
    hides(&mut open);
    open.h.run_steps(3);
    match () {
        () if open.seen() => Some("never out of sight"),
        () if painted_has(&open.h, EDIT_OPEN) => Some("stays"),
        () if open.edits() != was => Some("the edit changed"),
        () if !refuses_a_step(&mut open) => Some("not shown and said again"),
        () => None,
    }
}

#[test]
fn what_a_refused_step_says_goes_as_its_edit_goes_out_of_sight() {
    let other_panels: Ways = vec![
        ("Chat open", except(&[NAMES]), |h, _| press(h, "workspace.panels.agent")),
        ("Appearance open", except(&[NAMES]), |h, _| press(h, "workspace.panels.appearance")),
    ];
    let mut wrong = Vec::new();
    for (way, edits, go) in [closed(), other_panels, on_another_element(), on_another_tab(), with_modifiers_closed(), no_room()].concat() {
        for what in edits {
            wrong.extend(as_it_goes_out_of_sight(opened(what), |open| go(&mut open.h, &open.made)).map(|why| format!("{way}, {what}: {why}")));
        }
    }
    for what in except(&[NEVER_SCROLLED, BINDINGS]) {
        let mut open = opened(what);
        let tall = ["the question on removing such an end", "the modifiers of an end"].contains(&what);
        open.h.set_size(egui::vec2(1600.0, if tall { 500.0 } else { 420.0 }));
        wrong.extend(as_it_goes_out_of_sight(open, scrolled_away).map(|why| format!("scrolled, {what}: {why}")));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_refusal_in_a_window_with_no_room_shows_the_edit_it_means_once_there_is_room() {
    let mut wrong = Vec::new();
    for what in EDITS {
        let mut open = opened(what);
        open.h.set_size(egui::vec2(640.0, 640.0));
        open.h.run_steps(3);
        archforge_ui_egui::testing::view_version(open.h.state_mut(), "c1".into(), "yesterday".into());
        open.h.run_steps(30);
        assert!(!open.seen() && painted_has(&open.h, EDIT_OPEN), "{what}: said, with no room for its field");
        open.h.set_size(egui::vec2(800.0, 640.0));
        open.h.run_steps(5);
        wrong.extend((!open.seen() || !painted_has(&open.h, EDIT_OPEN)).then_some(what));
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn what_a_refused_step_says_ends_with_the_edit_it_means() {
    let mut stays = Vec::new();
    for what in EDITS {
        let mut open = opened(what);
        archforge_ui_egui::testing::view_version(open.h.state_mut(), "c1".into(), "yesterday".into());
        open.h.run_steps(30);
        assert!(painted_has(&open.h, EDIT_OPEN) && open.refused(), "{what}: said while it is open");
        for _ in 0..4 {
            if open.refused() {
                tap(&mut open.h, Key::Escape);
            }
            if open.refused() {
                let field = open.field.clone();
                press(&mut open.h, &field);
            }
        }
        assert!(!open.refused(), "{what}: ended");
        open.h.run_steps(2);
        stays.extend(painted_has(&open.h, EDIT_OPEN).then_some(what));
    }
    assert!(stays.is_empty(), "{stays:#?}");
}
