use super::*;
use archforge_shell_api::state::{Explorer, Panel};
use archforge_ui_egui::testing::clear_to_leave;

pub(super) type Window = Harness<'static, Shell>;

pub(super) fn press(h: &mut Window, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

fn typed(h: &mut Window, text: &str) {
    h.event(egui::Event::Text(text.into()));
    h.run();
}

fn agent_selects(h: &mut Window, id: &str) {
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
    h.run();
}

fn shop() -> (Window, [String; 4]) {
    let (mut h, _, order) = two_tables_harness();
    h.set_size(egui::vec2(1600.0, 560.0));
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let id = |o| st.uuid(o).unwrap().to_string();
    let of = |c| st.alive().find(|o| st.class_of(*o).ok() == Some(c)).map(id);
    let schema = of(archforge_er::SCHEMA).unwrap();
    let customer = st.alive().find(|o| archforge_core::name_of(st, *o) == "Customer").map(id).unwrap();
    let rel = s.execute("er.relationship.add", &serde_json::json!({ "from": customer, "to": order, "name": "places" })).unwrap().value;
    let rel = rel["id"].as_str().unwrap().to_string();
    h.state_mut().state.show_panel(Panel::Properties);
    h.state_mut().state.show_explorer(Explorer::Models);
    h.state_mut().explorer.expanded.insert(archforge_mof::Uuid::parse(&schema).unwrap());
    h.run();
    (h, [schema, customer, order, rel])
}

fn seen(h: &Window, field: &str) -> bool {
    let state = &h.state().state;
    let shows = !state.panel_collapsed && state.panel == Panel::Properties;
    shows && in_view(h, field).is_some() && painted(h).iter().any(|t| t == "typed")
}

fn edits(h: &Window) -> String {
    format!("{:?} {:?}", h.state().panels.name, er_of(h.state()))
}

const NAMES: [Edit; 3] = [
    ("a name", 1, &["workspace.properties.name"], "workspace.properties.name"),
    ("a relationship's name", 3, &["workspace.properties.name"], "workspace.properties.name"),
    ("a role", 3, &["workspace.properties.role.to"], "workspace.properties.role.to"),
];

pub(super) const EDITORS: [Edit; 6] = [
    ("a column", 1, &["workspace.properties.columns.add"], "workspace.properties.column.name"),
    ("a key", 1, &["workspace.properties.keys.add"], "workspace.properties.key.name"),
    ("an index", 1, &["workspace.properties.indexes.add"], "workspace.properties.index.name"),
    ("a check", 1, &["workspace.properties.checks.add"], "workspace.properties.check.name"),
    ("a domain", 0, &["workspace.properties.types.add", "workspace.properties.types.add.0"], "workspace.properties.type.name"),
    ("a sequence", 0, &["workspace.properties.sequences.add"], "workspace.properties.object.name"),
];

type Way = fn(&mut Window, &[String; 4], &str);
type Edit = (&'static str, usize, &'static [&'static str], &'static str);

fn opened((what, of, clicks, field): &Edit) -> (Window, [String; 4]) {
    let (mut h, made) = shop();
    agent_selects(&mut h, &made[*of]);
    for id in *clicks {
        let at = reached_in_properties(&mut h, id);
        click(&mut h, at);
    }
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    typed(&mut h, "typed");
    assert!(seen(&h, field), "{what}: open");
    (h, made)
}

fn all_back(cases: &[Edit], ways: &[(&str, Way)]) {
    let mut failed = Vec::new();
    for (edit, (way, go)) in cases.iter().flat_map(|edit| ways.iter().map(move |way| (edit, way))) {
        let ((mut h, made), (what, _, _, field)) = (opened(edit), edit);
        go(&mut h, &made, field);
        h.run_steps(3);
        assert!(!seen(&h, field), "{way}, {what}: out of sight");
        let was = edits(&h);
        assert!(clear_to_leave(h.state_mut(), None).is_err(), "{way}, {what}: refused");
        h.run_steps(5);
        if edits(&h) != was {
            failed.push(format!("{way}, {what}: the edit changed"));
        } else if !seen(&h, field) {
            failed.push(format!("{way}, {what}: refused, and no field in sight"));
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

fn another(h: &mut Window, made: &[String; 4]) {
    press(h, &format!("workspace.explorer.row.{}", made[2]));
}

#[test]
fn a_refusal_opens_properties_on_the_edit_it_means() {
    all_back(
        &EDITORS,
        &[("Properties folded", |h, _, _| press(h, "workspace.panels.properties")), ("Skills open", |h, _, _| press(h, "workspace.panels.skills"))],
    );
}

#[test]
fn a_refusal_scrolls_properties_back_to_the_edit_it_means() {
    let scrolled: Way = |h, _, field| {
        for by in [-5000.0, 5000.0] {
            if in_view(h, field).is_some() {
                wheel_properties(h, by);
            }
        }
    };
    all_back(&[&NAMES[..], &EDITORS[..]].concat(), &[("scrolled", scrolled)]);
}

#[test]
fn a_refusal_goes_back_to_the_element_of_a_name_left_open() {
    all_back(&NAMES, &[("an agent selects another", |h, made, _| agent_selects(h, &made[2]))]);
}

#[test]
fn a_refusal_goes_back_to_the_relationship_of_a_role_left_open() {
    all_back(&NAMES[2..], &[("another selected", |h, made, _| another(h, made))]);
}

#[test]
fn a_refusal_goes_back_to_the_element_of_the_edit_it_means() {
    let ways: [(&str, Way); 2] = [
        ("folded, another selected", |h, made, _| {
            press(h, "workspace.panels.properties");
            another(h, made);
        }),
        ("Skills open, another selected", |h, made, _| {
            press(h, "workspace.panels.skills");
            another(h, made);
        }),
    ];
    all_back(&EDITORS, &ways);
}

#[test]
fn what_a_refused_step_says_goes_as_its_edit_goes_out_of_sight() {
    let folds: Way = |h, _, _| press(h, "workspace.panels.properties");
    let selects: Way = |h, made, _| agent_selects(h, &made[2]);
    let said = |h: &Window| painted(h).iter().any(|t| t == "Finish or cancel your edit first.");
    let cases = EDITORS.map(|edit| (edit, folds)).into_iter().chain(NAMES.map(|edit| (edit, selects)));
    let mut stays = Vec::new();
    for (edit, hides) in cases {
        let ((mut h, made), (what, _, _, field)) = (opened(&edit), edit);
        archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), "yesterday".into());
        h.run_steps(5);
        assert!(said(&h) && seen(&h, field), "{what}: said beside its field");
        hides(&mut h, &made, field);
        h.run_steps(3);
        assert!(!seen(&h, field), "{what}: out of sight");
        stays.extend(said(&h).then_some(what));
    }
    assert!(stays.is_empty(), "{stays:#?}");
}
