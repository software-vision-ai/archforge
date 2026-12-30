use super::toolbars::press;
use super::*;
use archforge_ui_egui::testing::said;
use egui::accesskit::{Node, Role};

const LIST: &str = "workspace.explorers.diagrams";

fn group(kind: &str) -> String {
    format!("workspace.diagrams.group.{kind}")
}

fn diagram(h: &mut Harness<'static, Shell>, kind: &str, package: &str, name: &str) -> archforge_mof::Uuid {
    let mut id = |cmd: &str, p: serde_json::Value| {
        let made = archforge_ui_egui::testing::run(h.state_mut(), cmd, p).unwrap();
        made["id"].as_str().unwrap().to_string()
    };
    let package = id("uml.package.add", serde_json::json!({ "name": package }));
    let made = id("diagram.add", serde_json::json!({ "kind": kind, "element": package, "name": name }));
    archforge_mof::Uuid::parse(&made).unwrap()
}

fn node(h: &Harness<'static, Shell>, id: &str) -> Option<Node> {
    use egui_kittest::kittest::NodeT as _;
    let id = archforge_shell_api::widgets::egui_id(id).accesskit_id();
    h.root().children_recursive().map(|n| n.accesskit_node()).find(|n| n.locate().0 == id).map(|n| n.data().clone())
}

pub(super) fn found(h: &mut Harness<'static, Shell>, query: &str) -> Vec<String> {
    archforge_ui_egui::testing::open_home_search(h.state_mut(), query);
    h.run();
    listed(h)
}

pub(super) fn listed(h: &Harness<'static, Shell>) -> Vec<String> {
    use egui_kittest::kittest::NodeT as _;
    h.root().children_recursive().map(|n| n.accesskit_node()).filter(|n| n.role() == Role::MenuItem).filter_map(|n| n.label()).collect()
}

#[test]
fn two_diagrams_of_one_name_are_told_apart_in_the_tabs_and_in_the_search() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let classes = diagram(&mut h, archforge_uml::STRUCTURE_DIAGRAM, "Sales", "Overview");
    let cases = diagram(&mut h, archforge_uml::USE_CASE_DIAGRAM, "Billing", "Overview");
    for d in [classes, cases] {
        archforge_ui_egui::canvas::open(h.state_mut(), d);
    }
    h.run();
    press(&mut h, LIST);
    for (language, words) in [
        ("en", ["Overview · Class diagram", "Overview · UML use case diagram"]),
        ("de", ["Overview · Klassendiagramm", "Overview · UML-Anwendungsfalldiagramm"]),
    ] {
        h.state_mut().state.language = language.into();
        h.run();
        for (d, words) in [classes, cases].into_iter().zip(words) {
            for control in ["tabs", "diagrams.row"] {
                assert_eq!(said(&h, &format!("workspace.{control}.{d}")).map(|(name, ..)| name).as_deref(), Some(words), "{language}: {control}");
            }
        }
        let mut rows = found(&mut h, "Overview");
        rows.sort();
        assert_eq!(rows, words, "{language}: the search");
        archforge_ui_egui::testing::open_home_search(h.state_mut(), "");
    }
    press(&mut h, &format!("workspace.tabs.{classes}.close"));
    assert_eq!(said(&h, &format!("workspace.tabs.{cases}")).map(|(name, ..)| name).as_deref(), Some("Overview"));
}

#[test]
fn a_diagram_without_a_name_is_found_by_the_words_shown_for_it() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let d = diagram(&mut h, archforge_uml::USE_CASE_DIAGRAM, "Billing", "Overview");
    archforge_ui_egui::testing::run(h.state_mut(), "diagram.rename", serde_json::json!({ "diagram": d.to_string(), "name": "" })).unwrap();
    press(&mut h, LIST);
    let row = format!("workspace.diagrams.row.{d}");
    for (language, typed, name) in [("en", "unnamed", "Unnamed diagram"), ("de", "unbenannt", "Unbenanntes Diagramm")] {
        h.state_mut().state.language = language.into();
        h.state_mut().diagrams.filter = typed.into();
        h.run();
        assert!(said(&h, &row).is_some_and(|(said, ..)| said.starts_with(name)), "{language}: {:?}", said(&h, &row));
        h.state_mut().diagrams.filter = "Overview".into();
        h.run();
        assert_eq!(said(&h, &row), None, "{language}: another word finds nothing");
        assert!(found(&mut h, typed).iter().any(|row| row.starts_with(name)), "{language}: {:?}", found(&mut h, typed));
        archforge_ui_egui::testing::open_home_search(h.state_mut(), "");
    }
}

#[test]
fn a_filtered_list_folds_no_group() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let d = diagram(&mut h, archforge_uml::USE_CASE_DIAGRAM, "Billing", "Overview");
    press(&mut h, LIST);
    let (group, row) = (group(archforge_uml::USE_CASE_DIAGRAM), format!("workspace.diagrams.row.{d}"));
    let shown = |h: &Harness<'static, Shell>| ids(h).contains(&row);
    for filter in ["Over", "  Over "] {
        h.state_mut().diagrams.filter = filter.into();
        h.run();
        press(&mut h, &group);
        assert!(shown(&h), "{filter:?}: open while it is filtered");
        h.state_mut().diagrams.filter.clear();
        h.run();
        assert!(shown(&h), "{filter:?}: open still once the filter is cleared");
    }
    h.state_mut().diagrams.filter = "  ".into();
    h.run();
    press(&mut h, &group);
    assert!(!shown(&h), "folded: spaces filter nothing");
    press(&mut h, &group);
    assert!(shown(&h), "open again");
}

#[test]
fn a_group_in_diagrams_says_whether_it_is_open() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1600.0, 1000.0));
    let d = diagram(&mut h, archforge_uml::USE_CASE_DIAGRAM, "Billing", "Overview");
    press(&mut h, LIST);
    let cases = group(archforge_uml::USE_CASE_DIAGRAM);
    let open = |h: &Harness<'static, Shell>, id: &str| node(h, id).expect("a control a screen reader finds").is_expanded();
    assert_eq!(open(&h, &cases), Some(true));
    assert_eq!(open(&h, &format!("workspace.diagrams.row.{d}")), None, "a diagram does not fold");
    assert_eq!(open(&h, &group(archforge_uml::STRUCTURE_DIAGRAM)), None, "an empty group does not fold");
    for (action, is) in [(egui::accesskit::Action::Collapse, false), (egui::accesskit::Action::Expand, true)] {
        let target = archforge_shell_api::widgets::egui_id(&cases).accesskit_id();
        h.event(egui::Event::AccessKitActionRequest(egui::accesskit::ActionRequest {
            action,
            target_tree: egui::accesskit::TreeId::ROOT,
            target_node: target,
            data: None,
        }));
        h.run();
        assert_eq!(open(&h, &cases), Some(is), "{action:?}");
    }
    h.state_mut().diagrams.filter = "Over".into();
    h.run();
    assert_eq!(open(&h, &cases), None, "filtered, it stays open");
}
