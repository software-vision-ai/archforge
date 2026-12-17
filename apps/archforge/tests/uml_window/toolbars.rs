//! A UML structure diagram's toolbar by its type, the classifier tool's menu and More tools
//! (AR-961, AR-945).

use super::*;

/// A package Sales with a diagram of each type, the class diagram's first; their ids.
pub(super) fn diagram_of_each_type(h: &mut Harness<'static, Shell>) -> [archforge_mof::Uuid; 3] {
    let s = h.state_mut().session.as_mut().unwrap();
    let sales = s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value["id"].as_str().unwrap().to_string();
    [archforge_uml::CLASS_DIAGRAM_TYPE, archforge_uml::PACKAGE_DIAGRAM_TYPE, archforge_uml::OBJECT_DIAGRAM_TYPE].map(|ty| {
        let add = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales, "name": ty, "type": ty });
        archforge_mof::Uuid::parse(s.execute("diagram.add", &add).unwrap().value["id"].as_str().unwrap()).unwrap()
    })
}

/// The ids of the toolbar's buttons the last frame drew, in order, and the bar's width: from the
/// left of Select to the right of Arrange diagram.
fn toolbar(h: &Harness<'static, Shell>) -> (Vec<String>, f32) {
    let buttons: Vec<_> = h.state().widgets().iter().filter(|w| w.kind == "button" && w.id.starts_with("workspace.tools.")).collect();
    let ids = buttons.iter().map(|w| w.id.trim_start_matches("workspace.tools.").to_string()).collect();
    let left = rect_of(h, "workspace.tools.select").left();
    let right = rect_of(h, "workspace.tools.arrange").right();
    (ids, right - left)
}

/// Clicks the control `id`.
pub(super) fn press(h: &mut Harness<'static, Shell>, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

/// The rows of the classifier tool's menu, by what each is.
fn classifier_rows(h: &Harness<'static, Shell>) -> Vec<String> {
    h.state().widgets().iter().filter_map(|w| w.id.strip_prefix("workspace.classifier.")).map(str::to_string).collect()
}

/// The rows More tools shows, by their Model menu ids.
fn more_rows(h: &Harness<'static, Shell>) -> Vec<String> {
    let prefix = "workspace.tools.more-tools.";
    h.state().widgets().iter().filter_map(|w| w.id.strip_prefix(prefix)).map(str::to_string).collect()
}

/// The row of More tools that holds the keyboard's focus, by its Model menu id.
fn focused_row(h: &Harness<'static, Shell>) -> Option<String> {
    let focused = h.ctx.memory(|m| m.focused())?;
    let prefix = "workspace.tools.more-tools.";
    let id = |row: &str| archforge_shell_api::widgets::egui_id(&format!("{prefix}{row}"));
    more_rows(h).into_iter().find(|row| id(row) == focused)
}

/// The tool armed and the kind of classifier it places.
fn armed(h: &Harness<'static, Shell>) -> (archforge_shell_api::canvas::Tool, uml_classifier::Classifier) {
    (h.state().canvas.tool, uml_of(h.state()).classifier)
}

/// A wheel of `dy` points with the pointer at `at`.
fn wheel(h: &mut Harness<'static, Shell>, at: egui::Pos2, dy: f32) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run();
}

/// At 1440 × 900, as the design's frame, with Models and Properties open: a class diagram's toolbar
/// holds the classifier tool, Package and Relationship and no More; a package diagram's Package and
/// Relationship, an object diagram's Object, Link and classifier tool, each then More tools. No type's
/// bar is wider than the class diagram's, so the minimap and its zoom stay open beside each. More
/// lists every tool its type's bar leaves out, as the Model menu's rows with each kind, and only
/// those. In light and dark.
#[test]
fn each_types_toolbar_holds_its_tools_no_wider_than_a_class_diagrams_and_more_holds_the_rest() {
    let classifiers = ["model.class", "model.interface", "model.enumeration", "model.data-type", "model.primitive-type"];
    let relationships = [
        "model.relate.association",
        "model.relate.directed",
        "model.relate.aggregation",
        "model.relate.composition",
        "model.relate.generalization",
        "model.relate.dependency",
        "model.relate.realization",
        "model.relate.association-class",
        "model.relate.n-ary",
        "model.relate.template-binding",
        "model.relate.package-import",
        "model.relate.package-access",
        "model.relate.package-merge",
    ];
    let shared = ["select", "pan", "note", "link", "grid", "arrange"];
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let [class, package, object] = diagram_of_each_type(&mut h);
        h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
        let mut class_width = None;
        let types: [(_, &[&str], Vec<&str>); 3] = [
            (class, &["classifier", "classifier-kinds", "package", "relationship", "relationship-kinds"], vec![]),
            (
                package,
                &["package", "relationship", "relationship-kinds", "more-tools"],
                classifiers.into_iter().chain(["model.object", "model.object-link"]).collect(),
            ),
            (
                object,
                &["object", "object-link", "classifier", "classifier-kinds", "more-tools"],
                ["model.package"].into_iter().chain(relationships).collect(),
            ),
        ];
        for (d, own, more) in types {
            archforge_ui_egui::canvas::open(h.state_mut(), d);
            h.run();
            let (ids, width) = toolbar(&h);
            let kinds: std::collections::BTreeSet<&str> = ids.iter().map(String::as_str).filter(|id| !shared.contains(id)).collect();
            assert_eq!(kinds, own.iter().copied().collect(), "{theme:?} {d}: the type's own tools");
            let class_width = *class_width.get_or_insert(width);
            assert_eq!(class_width, 406.0, "{theme:?}: a class diagram's bar is as wide as before Object and Link, which its menus hold");
            assert!(width <= class_width, "{theme:?} {d}: {width} wide, a class diagram's {class_width}");
            for open in ["workspace.minimap.fit", "workspace.zoom.in", "workspace.zoom.out"] {
                assert!(h.state().widgets().iter().any(|w| w.id == open), "{theme:?} {d}: {open} shows beside the toolbar");
            }
            if more.is_empty() {
                continue;
            }
            assert!(more_rows(&h).is_empty(), "{theme:?} {d}: More is closed until pressed");
            press(&mut h, "workspace.tools.more-tools");
            assert_eq!(more_rows(&h), more, "{theme:?} {d}: More lists every tool the bar leaves out");
            key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
            assert!(more_rows(&h).is_empty(), "{theme:?} {d}: Escape closes More");
        }
    }
}

/// The classifier tool's menu lists Object under its kinds on a class diagram, whose bar has no
/// Object button, and only its kinds on an object diagram, whose bar has one. Every row is on the
/// canvas, in the smallest window too, and the last one picks there.
#[test]
fn the_classifier_tools_menu_has_object_where_the_bar_has_no_object_button() {
    let kinds = ["class", "interface", "enumeration", "data-type", "primitive-type"];
    for size in [egui::vec2(1440.0, 900.0), egui::vec2(640.0, 400.0)] {
        let mut h = workspace_harness(ThemeKind::Light, size);
        let [class, _, object] = diagram_of_each_type(&mut h);
        for (d, also) in [(class, &["object"][..]), (object, &[])] {
            archforge_ui_egui::canvas::open(h.state_mut(), d);
            h.run();
            press(&mut h, "workspace.tools.classifier-kinds");
            let rows = classifier_rows(&h);
            assert_eq!(rows, [&kinds, also].concat(), "{size:?}");
            let canvas = rect_of(&h, "workspace.canvas");
            for row in &rows {
                let at = rect_of(&h, &format!("workspace.classifier.{row}"));
                assert!(canvas.contains_rect(at), "{size:?}: {row} at {at:?} is on the canvas {canvas:?}");
            }
            let last = rows.last().unwrap();
            press(&mut h, &format!("workspace.classifier.{last}"));
            assert!(classifier_rows(&h).is_empty(), "{size:?}: {last} picks and closes the menu");
        }
    }
}

/// A class diagram's Relationship tool has Link under its kinds: picked, it is armed, shown and
/// ticked in that tool's place; a kind picked after it arms the Relationship tool again. An object
/// diagram has its own Link button. In light and dark.
#[test]
fn the_relationship_tools_menu_has_link_where_the_bar_has_no_link_button() {
    use archforge_shell_api::canvas::Tool;
    use egui_kittest::kittest::Queryable as _;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let [class, _, _] = diagram_of_each_type(&mut h);
        archforge_ui_egui::canvas::open(h.state_mut(), class);
        h.run();
        let called_link = |h: &Harness<'static, Shell>| h.query_all_by_label("Link").count();
        assert_eq!(called_link(&h), 0, "{theme:?}");
        press(&mut h, "workspace.tools.relationship-kinds");
        let rows: Vec<String> = h.state().widgets().iter().filter_map(|w| w.id.strip_prefix("workspace.relate.")).map(str::to_string).collect();
        assert_eq!((rows.len(), rows.last().map(String::as_str)), (uml_relate::Relate::ALL.len() + 1, Some("object-link")), "{theme:?}");
        let (canvas, last) = (rect_of(&h, "workspace.canvas"), rect_of(&h, "workspace.relate.object-link"));
        assert!(canvas.contains_rect(last), "{theme:?}: {last:?} on {canvas:?}");
        press(&mut h, "workspace.relate.object-link");
        assert_eq!((h.state().canvas.tool, h.state().canvas.popover), (Tool::Connect("object-link"), None), "{theme:?}");
        assert_eq!(called_link(&h), 1, "{theme:?}: the tool's place shows Link");
        press(&mut h, "workspace.tools.relationship-kinds");
        press(&mut h, "workspace.relate.composition");
        assert_eq!(
            (h.state().canvas.tool, uml_of(h.state()).relation),
            (Tool::Connect("relationship"), uml_relate::Relate::Composition),
            "{theme:?}"
        );
    }
}

/// On a package diagram a class picked in More is placed by a click on the canvas, in the
/// diagram's package, More in the accent while its tool is armed; one Undo takes the class and its
/// card back. A data type picked there arms the same tool with its kind. In light and dark.
#[test]
fn a_class_picked_in_more_on_a_package_diagram_is_placed_as_one_undo_step() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let [_, package, _] = diagram_of_each_type(&mut h);
        archforge_ui_egui::canvas::open(h.state_mut(), package);
        h.run();
        let classes_and_nodes = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            let count = |class| st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).count();
            (count(archforge_uml::CLASS), count(archforge_diagram::NODE))
        };
        let before = classes_and_nodes(&h);
        press(&mut h, "workspace.tools.more-tools");
        press(&mut h, "workspace.tools.more-tools.model.class");
        assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Place(uml_classifier::TOOL), "{theme:?}: Class armed");
        assert_eq!(uml_of(h.state()).classifier, uml_classifier::Classifier::Class, "{theme:?}: as a class");
        assert!(more_rows(&h).is_empty(), "{theme:?}: the pick closes More");
        press(&mut h, "workspace.canvas");
        assert_eq!(classes_and_nodes(&h), (before.0 + 1, before.1 + 1), "{theme:?}: a class and its card");
        let s = h.state().session.as_ref().unwrap();
        assert_eq!(s.undo_label(), Some("Add class"), "{theme:?}: one step");
        let placed = s.doc().by_uuid(h.state().canvas.rename.as_ref().expect("named in place").element).unwrap();
        let sales = s.doc().get(s.doc().by_uuid(package).unwrap(), archforge_diagram::diagram::ELEMENT).unwrap().as_ref();
        assert_eq!(archforge_uml::commands::package_of(s.doc(), placed), sales, "{theme:?}: in the diagram's package");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!(classes_and_nodes(&h), before, "{theme:?}: one Undo takes both back");
        // Another kind from More arms the same tool with it.
        press(&mut h, "workspace.tools.more-tools");
        press(&mut h, "workspace.tools.more-tools.model.data-type");
        assert_eq!(uml_of(h.state()).classifier, uml_classifier::Classifier::DataType, "{theme:?}: as a data type");
        assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Place(uml_classifier::TOOL), "{theme:?}: armed");
    }
}

/// On a canvas too short for an object diagram's More tools in one column, the rows go on in a
/// column beside: every row is drawn whole on the canvas, above the button, and each still picks.
/// The mid-height window has no room left over for the fifteen rows of one column.
#[test]
fn more_tools_on_a_short_canvas_goes_on_in_a_column_beside_and_hides_no_row() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 640.0));
        let [_, _, object] = diagram_of_each_type(&mut h);
        archforge_ui_egui::canvas::open(h.state_mut(), object);
        h.run();
        press(&mut h, "workspace.tools.more-tools");
        let canvas = rect_of(&h, "workspace.canvas");
        let button = rect_of(&h, "workspace.tools.more-tools");
        let rows = more_rows(&h);
        assert_eq!(rows.len(), 14, "{theme:?}: Package and the thirteen relationships");
        let mut lefts = std::collections::BTreeSet::new();
        for row in &rows {
            let at = rect_of(&h, &format!("workspace.tools.more-tools.{row}"));
            assert!(canvas.contains_rect(at), "{theme:?}: {row} at {at:?} is on the canvas {canvas:?}");
            assert!(at.bottom() <= button.top(), "{theme:?}: {row} at {at:?} is above the button {button:?}");
            lefts.insert(at.left() as i32);
        }
        assert!(lefts.len() > 1, "{theme:?}: the rows go on in a second column");
        let last = rows.last().unwrap().clone();
        press(&mut h, &format!("workspace.tools.more-tools.{last}"));
        assert!(more_rows(&h).is_empty(), "{theme:?}: the last row picks and closes More");
    }
}

/// A tool's menu of kinds open on a class diagram closes when the diagram becomes a package
/// diagram, whose bar has no such tool: hidden, it would still take the keys its menu takes.
#[test]
fn a_tools_menu_open_when_its_diagram_changes_type_closes_with_its_focus() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [class, _, _] = diagram_of_each_type(&mut h);
    archforge_ui_egui::canvas::open(h.state_mut(), class);
    h.run();
    press(&mut h, "workspace.tools.classifier-kinds");
    assert!(h.state().canvas.popover.is_some(), "the classifier's menu of kinds is open");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    let retype = serde_json::json!({ "diagram": class.to_string(), "type": archforge_uml::PACKAGE_DIAGRAM_TYPE });
    h.state_mut().session.as_mut().unwrap().execute("diagram.set-type", &retype).unwrap();
    h.run();
    assert!(!toolbar(&h).0.iter().any(|id| id == "classifier-kinds"), "a package diagram's bar has no classifier tool");
    assert_eq!(h.state().canvas.popover, None, "its menu closes");
    assert_eq!(h.state().canvas.menu_focus, None, "and holds no key");
}

/// In the smallest window, with Properties open, an object diagram's More tools stays on the
/// canvas: no wider than it, no taller than the room above its button, its rows scrolling with
/// the wheel over it until the last is wholly in sight and picks. In light and dark.
#[test]
fn more_tools_in_the_smallest_window_stays_on_the_canvas_and_scrolls_to_its_last_row() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(640.0, 400.0));
        let [_, _, object] = diagram_of_each_type(&mut h);
        h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
        archforge_ui_egui::canvas::open(h.state_mut(), object);
        h.run();
        press(&mut h, "workspace.tools.more-tools");
        // The canvas under the band of its path and Effective contents.
        let canvas = rect_of(&h, "workspace.canvas");
        let canvas = egui::Rect::from_min_max(canvas.min + egui::vec2(0.0, 44.0), canvas.max);
        let in_sight = |h: &Harness<'static, Shell>| -> Vec<(String, egui::Rect)> {
            more_rows(h).into_iter().map(|row| (row.clone(), rect_of(h, &format!("workspace.tools.more-tools.{row}")))).collect()
        };
        let first = in_sight(&h);
        assert!(first.len() < 14, "{theme:?}: {} rows in sight, so some wait for the wheel", first.len());
        let last = "model.relate.package-merge";
        let mut reached = false;
        for _ in 0..40 {
            for (row, at) in in_sight(&h) {
                assert!(canvas.contains_rect(at), "{theme:?}: {row} at {at:?} is on the canvas {canvas:?}");
            }
            if in_sight(&h).iter().any(|(row, at)| row == last && at.height() >= 33.0) {
                reached = true;
                break;
            }
            let menu = first[0].1.center();
            h.event(egui::Event::PointerMoved(menu));
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -40.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
            });
            h.run();
        }
        assert!(reached, "{theme:?}: the wheel brings {last} wholly into sight");
        press(&mut h, &format!("workspace.tools.more-tools.{last}"));
        assert!(more_rows(&h).is_empty(), "{theme:?}: the last row picks and closes More");
    }
}

/// In the smallest window the arrow keys move the keyboard's focus down More tools to its last row,
/// which the list scrolls wholly into sight, and Enter presses it; the canvas takes none of those
/// keys.
#[test]
fn the_arrow_keys_walk_more_tools_to_a_row_out_of_sight_and_enter_picks_it() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(640.0, 400.0));
    let [_, _, object] = diagram_of_each_type(&mut h);
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    archforge_ui_egui::canvas::open(h.state_mut(), object);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    let last = "model.relate.package-merge";
    assert!(!more_rows(&h).iter().any(|row| row == last), "{last} waits out of sight");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(focused_row(&h).as_deref(), Some("model.package"), "the first press reaches the first row");
    for _ in 0..13 {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    }
    assert_eq!(focused_row(&h).as_deref(), Some(last), "one press moves one row, to the fourteenth");
    let at = rect_of(&h, &format!("workspace.tools.more-tools.{last}"));
    assert!(at.height() >= 33.0, "{last} at {at:?} is wholly in sight");
    let before = armed(&h);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(more_rows(&h).is_empty(), "Enter picks and closes More");
    assert_ne!(armed(&h).0, before.0, "the pick arms its tool");
}

/// A row with the keyboard's focus that the wheel, or a window shrinking under the menu, takes out
/// of sight lets the focus go: Enter then presses no hidden row. One still in sight keeps it, and
/// shows it.
#[test]
fn a_row_of_more_tools_out_of_sight_holds_no_focus_and_enter_picks_nothing_hidden() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(640.0, 400.0));
    let [_, _, object] = diagram_of_each_type(&mut h);
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    archforge_ui_egui::canvas::open(h.state_mut(), object);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(focused_row(&h).as_deref(), Some("model.package"), "Package has the focus");
    let menu = rect_of(&h, "workspace.tools.more-tools.model.package").center();
    for _ in 0..10 {
        wheel(&mut h, menu, -60.0);
    }
    assert!(!more_rows(&h).iter().any(|row| row == "model.package"), "the wheel takes Package out of sight");
    assert_eq!(focused_row(&h), None, "and its focus with it");
    let before = armed(&h);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(armed(&h), before, "Enter arms nothing");
    assert!(!more_rows(&h).is_empty(), "and More stays open");

    // The last row reached in a large window, the window shrinks: it is in sight and has the
    // focus, or it has none.
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [_, _, object] = diagram_of_each_type(&mut h);
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    archforge_ui_egui::canvas::open(h.state_mut(), object);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    for _ in 0..14 {
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    }
    assert_eq!(focused_row(&h).as_deref(), Some("model.relate.package-merge"), "the last row has the focus");
    h.set_size(egui::vec2(640.0, 400.0));
    h.run();
    match focused_row(&h) {
        Some(row) => assert!(more_rows(&h).contains(&row), "{row}, with the focus, is in sight"),
        None => {
            let before = armed(&h);
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
            assert_eq!(armed(&h), before, "with no row's focus, Enter arms nothing");
        }
    }
}

/// More tools open on a package diagram closes when the diagram becomes an object diagram, whose
/// More lists other rows, and its row lets the focus go: Enter then arms nothing. Opened again, it
/// lists the object diagram's rows from the top.
#[test]
fn more_tools_open_when_its_diagram_changes_type_closes_and_lets_its_row_go() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [_, package, _] = diagram_of_each_type(&mut h);
    archforge_ui_egui::canvas::open(h.state_mut(), package);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(focused_row(&h).as_deref(), Some("model.class"), "Class has the focus");
    let retype = serde_json::json!({ "diagram": package.to_string(), "type": archforge_uml::OBJECT_DIAGRAM_TYPE });
    h.state_mut().session.as_mut().unwrap().execute("diagram.set-type", &retype).unwrap();
    h.run();
    assert!(more_rows(&h).is_empty(), "More closes");
    assert_eq!(h.state().canvas.popover, None, "nothing is open");
    assert_eq!(h.ctx.memory(|m| m.focused()), None, "and no row keeps the focus");
    let before = armed(&h);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(armed(&h), before, "Enter arms nothing");
    press(&mut h, "workspace.tools.more-tools");
    assert_eq!(more_rows(&h).first().map(String::as_str), Some("model.package"), "opened again, it lists the object diagram's rows from the top");
}

/// Reached with Tab and opened with Enter, More tools gives its first row the focus, and the next
/// Enter picks it: the button does not keep the focus and press itself closed. Escape from a row gives the
/// focus back to the button.
#[test]
fn more_tools_opened_with_enter_from_the_keyboard_picks_its_row_with_the_next_enter() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [_, package, _] = diagram_of_each_type(&mut h);
    archforge_ui_egui::canvas::open(h.state_mut(), package);
    h.run();
    let id = archforge_shell_api::widgets::egui_id("workspace.tools.more-tools");
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!more_rows(&h).is_empty(), "Enter on the focused button opens More");
    assert_eq!(focused_row(&h).as_deref(), Some("model.class"), "with the focus on its first row");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(more_rows(&h).is_empty(), "the next Enter picks and closes More");
    assert_eq!(
        armed(&h),
        (archforge_shell_api::canvas::Tool::Place(uml_classifier::TOOL), uml_classifier::Classifier::Class),
        "Class, the first row, is armed"
    );

    // Escape from a row closes More and hands the focus back to its button, where Enter opens it
    // again.
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(focused_row(&h).as_deref(), Some("model.class"), "a row has the focus");
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(more_rows(&h).is_empty(), "Escape closes More");
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(id), "and gives the focus back to its button");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(!more_rows(&h).is_empty(), "where Enter opens it again");
}

/// The arrows walk on from a row of More tools Tab reached, and Enter presses the row that has the
/// focus, never one left behind; focus Tab moves out of the menu leaves no row for Enter, and the
/// arrows do not pull it back.
#[test]
fn the_arrows_from_a_row_tab_reached_in_more_tools_move_the_focus_that_enter_picks() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [_, package, _] = diagram_of_each_type(&mut h);
    archforge_ui_egui::canvas::open(h.state_mut(), package);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    let row = |key: &str| archforge_shell_api::widgets::egui_id(&format!("workspace.tools.more-tools.{key}"));
    h.ctx.memory_mut(|m| m.request_focus(row("model.class")));
    h.run();
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(focused_row(&h).as_deref(), Some("model.interface"), "the arrows walk on from Class to Interface");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert!(more_rows(&h).is_empty(), "Enter picks and closes More");
    assert_eq!(armed(&h).1, uml_classifier::Classifier::Interface, "the focused Interface is armed, not Class");

    // Focus moved out of the menu leaves no row for Enter.
    press(&mut h, "workspace.tools.more-tools");
    h.ctx.memory_mut(|m| m.request_focus(row("model.enumeration")));
    h.run();
    h.ctx.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id("workspace.tools.note")));
    h.run();
    assert_eq!(focused_row(&h), None, "no row has the focus");
    let note = archforge_shell_api::widgets::egui_id("workspace.tools.note");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(focused_row(&h), None, "an arrow does not pull the focus back into the menu");
    h.ctx.memory_mut(|m| m.request_focus(note));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Note, "Enter presses Note, which has the focus");
    assert_ne!(armed(&h).1, uml_classifier::Classifier::Enumeration, "and arms no row the focus left");
}

/// In the smallest window a row of More tools cut off at the menu's foot that gets the focus by
/// Tab, not by the arrows, scrolls wholly into sight: Enter never arms a row whose word is hidden.
#[test]
fn a_row_of_more_tools_cut_off_that_tab_reaches_scrolls_wholly_into_sight() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(640.0, 400.0));
    let [_, _, object] = diagram_of_each_type(&mut h);
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    archforge_ui_egui::canvas::open(h.state_mut(), object);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    let cut = more_rows(&h)
        .into_iter()
        .find(|row| rect_of(&h, &format!("workspace.tools.more-tools.{row}")).height() < 33.0)
        .expect("a row cut off at the menu's foot");
    let id = archforge_shell_api::widgets::egui_id(&format!("workspace.tools.more-tools.{cut}"));
    h.ctx.memory_mut(|m| m.request_focus(id));
    h.run();
    assert_eq!(focused_row(&h).as_deref(), Some(cut.as_str()), "{cut} has the focus");
    let at = rect_of(&h, &format!("workspace.tools.more-tools.{cut}"));
    assert!(at.height() >= 33.0, "{cut} at {at:?} is wholly in sight");
}

/// On a package diagram, whose More tools shows all its rows, a wheel over the menu moves nothing
/// and the row with the focus keeps it: Enter still picks it.
#[test]
fn a_wheel_that_scrolls_nothing_in_more_tools_keeps_the_rows_focus() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [_, package, _] = diagram_of_each_type(&mut h);
    archforge_ui_egui::canvas::open(h.state_mut(), package);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(focused_row(&h).as_deref(), Some("model.interface"), "Interface has the focus");
    let at = rect_of(&h, "workspace.tools.more-tools.model.interface").center();
    wheel(&mut h, at, -20.0);
    assert_eq!(focused_row(&h).as_deref(), Some("model.interface"), "a wheel that moves nothing keeps it");
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(armed(&h).1, uml_classifier::Classifier::Interface, "and Enter picks Interface");
}

/// In the smallest window a slow wheel over More tools, a fraction of a point a frame, adds up and
/// scrolls the list.
#[test]
fn a_slow_wheel_over_more_tools_adds_up_and_scrolls_it() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(640.0, 400.0));
    let [_, _, object] = diagram_of_each_type(&mut h);
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    archforge_ui_egui::canvas::open(h.state_mut(), object);
    h.run();
    press(&mut h, "workspace.tools.more-tools");
    // Its foot: a row is recorded clipped to the list, so its top stays at the list's top.
    let foot = |h: &Harness<'static, Shell>| rect_of(h, "workspace.tools.more-tools.model.package").bottom();
    let (start, at) = (foot(&h), rect_of(&h, "workspace.tools.more-tools.model.package").center());
    for _ in 0..40 {
        wheel(&mut h, at, -0.25);
    }
    assert!(foot(&h) < start - 5.0, "forty slow wheels move Package up: its foot at {} from {start}", foot(&h));
}
