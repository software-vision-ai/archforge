//! An object's card on a structure diagram (AR-942): placed by a command it shows its title whole;
//! renamed in place by its name alone; taken off the diagram or deleted from the model from its
//! card; gone to from the search; and its values the card's rows (AR-953). Placed by the Object tool
//! and dragged from Models (AR-945).

use serde_json::json;

use super::toolbars::{diagram_of_each_type, press};
use super::*;

/// A structure diagram of a package of its own, open at 100 %, with `don : Person` and `: Party`
/// on it, Party abstract. Gives the harness and the ids of the package, the diagram,
/// Person, don and don's card.
fn objects_shown(theme: ThemeKind) -> (Harness<'static, Shell>, [String; 5]) {
    let mut h = workspace_harness(theme, egui::vec2(1728.0, 1080.0));
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let package = run("uml.package.add", json!({ "name": "Snapshots" }));
    let person = run("uml.class.add", json!({ "package": package, "name": "Person" }));
    let party = run("uml.class.add", json!({ "package": package, "name": "Party" }));
    run("uml.class.set", json!({ "class": party, "abstract": true }));
    let don = run("uml.object.add", json!({ "package": package, "name": "don", "classifiers": [person] }));
    let someone = run("uml.object.add", json!({ "package": package, "classifiers": [party] }));
    let d = run("diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Objects" }));
    let card = run("diagram.place", json!({ "diagram": d, "element": don, "x": 80, "y": 80 }));
    run("diagram.place", json!({ "diagram": d, "element": someone, "x": 80, "y": 240 }));
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&d).unwrap());
    h.run();
    at_zoom(&mut h, 1.0);
    (h, [package, d, person, don, card])
}

/// Shows the diagram at `zoom` from its top left.
fn at_zoom(h: &mut Harness<'static, Shell>, zoom: f32) {
    let canvas = &mut h.state_mut().canvas;
    (canvas.zoom, canvas.pan) = (zoom, egui::vec2(0.0, 0.0));
    h.run();
}

/// The name the model holds for `element`.
fn name_of(h: &Harness<'static, Shell>, element: &str) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_core::name_of(st, st.by_uuid(archforge_mof::Uuid::parse(element).unwrap()).unwrap())
}

/// The texts drawn on the card `node`, its title among them.
fn on_card(h: &Harness<'static, Shell>, node: &str) -> Vec<String> {
    texts_in(h, rect_of(h, &format!("workspace.canvas.node.{node}"))).into_iter().map(|(t, _)| t).collect()
}

/// A double click on an object's card, with its details or from afar, opens its name alone, never
/// its classifiers: typed and committed it is the object's name in one step, and emptied it makes
/// the object anonymous. A name another object of its package has is refused and stays open. In
/// light and dark.
#[test]
fn an_objects_card_renames_its_name_alone_in_place() {
    for (theme, zoom) in [(ThemeKind::Light, 1.0), (ThemeKind::Dark, 1.0), (ThemeKind::Light, 0.45)] {
        let (mut h, [package, _, person, don, card]) = objects_shown(theme);
        at_zoom(&mut h, zoom);
        let what = format!("{theme:?} at {zoom}");
        let retype = |h: &mut Harness<'static, Shell>, was: &str, text: &str| {
            let at = rect_of(h, &format!("workspace.canvas.node.{card}"));
            double_click(h, at.center());
            let rename = h.state().canvas.rename.clone().unwrap_or_else(|| panic!("{what}: renaming"));
            assert_eq!((rename.text.as_str(), rename.element.to_string()), (was, don.clone()), "{what}: the name alone");
            h.state_mut().canvas.rename.as_mut().unwrap().text = text.into();
            h.run();
            key(h, egui::Key::Enter, egui::Modifiers::NONE);
            // Past a double click's time, so the next starts anew.
            (0..45).for_each(|_| h.step());
        };
        let before = revision(&h);
        retype(&mut h, "don", "ron");
        assert_eq!((name_of(&h, &don).as_str(), revision(&h), h.state().canvas.rename.is_none()), ("ron", before + 1, true), "{what}");
        assert!(on_card(&h, &card).contains(&"ron : Person".into()) || zoom < 0.5, "{what}: {:?}", on_card(&h, &card));
        retype(&mut h, "ron", "");
        assert_eq!(name_of(&h, &don), "", "{what}: anonymous");
        assert!(on_card(&h, &card).contains(&": Person".into()), "{what}: {:?}", on_card(&h, &card));
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute("uml.object.add", &json!({ "package": package, "name": "jim", "classifiers": [person] })).unwrap();
        h.run();
        retype(&mut h, "", "jim");
        assert!(h.state().canvas.rename.as_ref().is_some_and(|r| r.refused.is_some()), "{what}: jim's name is taken");
        assert_eq!(name_of(&h, &don), "", "{what}: unchanged");
    }
}

/// Delete takes an object's card off the diagram and keeps the object; Shift+Delete asks and
/// takes it from the model, its card with it.
#[test]
fn an_objects_card_leaves_the_diagram_or_the_model() {
    let (mut h, [_, d, _, don, card]) = objects_shown(ThemeKind::Light);
    let shown = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.list(st.by_uuid(archforge_mof::Uuid::parse(&d).unwrap()).unwrap(), archforge_diagram::diagram::NODE).unwrap().len()
    };
    let select = |h: &mut Harness<'static, Shell>| {
        // Past a double click's time, so the click is one alone.
        (0..45).for_each(|_| h.step());
        let at = rect_of(h, &format!("workspace.canvas.node.{card}")).center();
        click(h, at);
        let st = h.state().session.as_ref().unwrap().doc();
        assert_eq!(selection(h), [st.by_uuid(archforge_mof::Uuid::parse(&don).unwrap()).unwrap()], "a click selects the object");
    };
    select(&mut h);
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!((shown(&h), name_of(&h, &don).as_str()), (1, "don"), "off the diagram, in the model");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    select(&mut h);
    key(&mut h, egui::Key::Delete, egui::Modifiers::SHIFT);
    assert_eq!(delete_title(&h), "Delete don from the model?");
    let at = rect_of(&h, "workspace.explorer.delete.confirm").center();
    click(&mut h, at);
    let st = h.state().session.as_ref().unwrap().doc();
    assert!(st.by_uuid(archforge_mof::Uuid::parse(&don).unwrap()).is_none(), "gone from the model");
    assert_eq!(shown(&h), 1, "and its card with it");
}

/// The search goes to an object on the diagram that shows it: opened, its card in view and
/// selected.
#[test]
fn the_search_goes_to_an_objects_card() {
    let (mut h, [_, d, _, don, card]) = objects_shown(ThemeKind::Light);
    let d = archforge_mof::Uuid::parse(&d).unwrap();
    h.state_mut().canvas.pan = egui::vec2(-9000.0, -9000.0);
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "don");
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert_eq!(h.state().canvas.active, Some(d));
    let st = h.state().session.as_ref().unwrap().doc();
    assert_eq!(selection(&h), [st.by_uuid(archforge_mof::Uuid::parse(&don).unwrap()).unwrap()]);
    let at = rect_of(&h, &format!("workspace.canvas.node.{card}"));
    assert!(h.ctx.content_rect().contains(at.center()), "in view: {at:?}");
}

/// A card placed without a size shows its whole title, whatever it is called: with its details, and
/// alone one zoom step below them, where it no longer shrinks with the card.
#[test]
fn a_placed_objects_card_shows_its_whole_title() {
    let (mut h, [_, d, person, ..]) = objects_shown(ThemeKind::Light);
    let names = ["theCustomerOfTheYear", "Größenänderung_j", "WWWWWW", "illilli", "a", "клиент", "X 1 (old)"];
    let s = h.state_mut().session.as_mut().unwrap();
    let package = s.execute("uml.package.add", &json!({ "name": "More" })).unwrap().value["id"].clone();
    let mut cards = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let o = s.execute("uml.object.add", &json!({ "package": package, "name": name, "classifiers": [person] })).unwrap().value["id"].clone();
        let at = json!({ "diagram": d, "element": o, "x": 400, "y": 80 * i });
        cards.push(s.execute("diagram.place", &at).unwrap().value["id"].as_str().unwrap().to_string());
    }
    for zoom in [0.41, 0.5, 0.8, 1.0, 1.25] {
        at_zoom(&mut h, zoom);
        for (card, name) in cards.iter().zip(names) {
            let title = format!("{name} : Person");
            let drawn = texts_in(&h, rect_of(&h, &format!("workspace.canvas.node.{card}")));
            // Cut, it would be laid out in other glyphs, the ellipsis among them.
            assert!(drawn.contains(&(title.clone(), title.chars().count())), "{title} at {zoom}: {drawn:?}");
        }
    }
}

/// An object's values are the rows of its card (AR-953), as an agent's commands set them: `feature
/// = value` at the card's inset under its title, the type where the diagram shows it, and the card
/// grown to hold them at the width it had. Undo takes a row and its growth back and redo brings
/// both again. Selected, the card offers no member to add, as an object has none. From afar it is
/// its title alone. In light and dark.
#[test]
fn an_objects_card_shows_its_values() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [_, d, person, don, card]) = objects_shown(theme);
        let run = |h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value| {
            h.state_mut().session.as_mut().unwrap().execute(cmd, &p).unwrap();
            h.run();
        };
        run(&mut h, "uml.attribute.add", json!({ "class": person, "name": "name", "type": "String" }));
        run(&mut h, "uml.attribute.add", json!({ "class": person, "name": "age", "type": "Integer" }));
        let node = format!("workspace.canvas.node.{card}");
        let bare = rect_of(&h, &node);
        assert_eq!(on_card(&h, &card), ["OBJECT", "don : Person"], "{theme:?}: bare");
        run(&mut h, "uml.slot.set", json!({ "object": don, "feature": "name", "values": ["Don"] }));
        run(&mut h, "uml.slot.set", json!({ "object": don, "feature": "age", "values": ["42"] }));
        run(&mut h, "uml.slot.show-type", json!({ "diagram": d, "object": don, "feature": "age", "show": true }));
        let rows = ["name = \"Don\"", "age : Integer = 42"];
        let shown = |h: &Harness<'static, Shell>| -> Vec<String> { on_card(h, &card).into_iter().filter(|t| t.contains(" = ")).collect() };
        assert_eq!(shown(&h), rows, "{theme:?}");
        let grown = rect_of(&h, &node);
        assert_eq!(grown.width(), bare.width(), "{theme:?}: as wide as it was");
        assert!(grown.height() >= bare.height() + archforge_shell_api::canvas::CARD_ROW, "{theme:?}: {bare:?} grown to {grown:?}");
        for row in rows {
            let (_, at) = text_boxes(&h).into_iter().find(|(t, at)| t == row && grown.contains_rect(*at)).unwrap();
            assert!((at.left() - grown.left() - archforge_shell_api::canvas::CARD_INSET).abs() < 1.0, "{theme:?}: {row} at {at:?} in {grown:?}");
        }
        click(&mut h, grown.center());
        assert!(h.state().widgets().iter().all(|w| !w.id.contains(".add-")), "{theme:?}: nothing to add on a selected object's card");
        for _ in 0..2 {
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
        }
        h.run();
        assert_eq!(shown(&h), rows[..1], "{theme:?}: undone");
        assert!(rect_of(&h, &node).height() < grown.height(), "{theme:?}: and the growth with it");
        for _ in 0..2 {
            h.state_mut().session.as_mut().unwrap().redo().unwrap();
        }
        h.run();
        assert_eq!((shown(&h), rect_of(&h, &node)), (rows.map(String::from).to_vec(), grown), "{theme:?}: redone");
        at_zoom(&mut h, 0.45);
        assert_eq!(on_card(&h, &card), ["don : Person"], "{theme:?}: from afar");
    }
}

/// The ids of the objects in the model, in no order that matters, and of the diagrams that show one.
fn objects_and_shown_on(h: &Harness<'static, Shell>) -> (Vec<archforge_mof::Uuid>, Vec<archforge_mof::Uuid>) {
    let st = h.state().session.as_ref().unwrap().doc();
    let objects: Vec<_> = st.alive().filter(|o| archforge_uml::objects::is_object(st, *o)).collect();
    let cards = objects.iter().flat_map(|o| archforge_diagram::views_of(st, *o).2);
    let on = cards.map(|n| st.uuid(archforge_diagram::diagram_of(st, n).unwrap()).unwrap()).collect();
    (objects.iter().map(|o| st.uuid(*o).unwrap()).collect(), on)
}

/// Where the diagram `d` shows `element`: its card's centre and size, in the diagram's own units.
fn card_on(h: &Harness<'static, Shell>, d: archforge_mof::Uuid, element: archforge_mof::Uuid) -> ((f64, f64), (f64, f64)) {
    let st = h.state().session.as_ref().unwrap().doc();
    let (d, e) = (st.by_uuid(d).unwrap(), st.by_uuid(element).unwrap());
    let n = archforge_diagram::views_of(st, e).2.into_iter().find(|n| archforge_diagram::diagram_of(st, *n) == Some(d)).expect("a card");
    let b = archforge_diagram::grid::bounds_of(st, n);
    ((b.x + b.width / 2.0, b.y + b.height / 2.0), (b.width, b.height))
}

/// Opens the diagram `d` at 100 % from its top left, and gives the screen point at (400, 300) of it.
fn shown_at_100(h: &mut Harness<'static, Shell>, d: archforge_mof::Uuid) -> egui::Pos2 {
    archforge_ui_egui::canvas::open(h.state_mut(), d);
    h.run();
    at_zoom(h, 1.0);
    rect_of(h, "workspace.canvas").min + egui::vec2(400.0, 300.0)
}

/// Whether `centre` is (400, 300) to the unit a card's corner is rounded to.
fn at_400_300(centre: (f64, f64)) -> bool {
    (centre.0 - 400.0).abs() <= 0.5 && (centre.1 - 300.0).abs() <= 0.5
}

/// The Object tool on an object diagram: a click makes an object of no name and no classifier in the
/// diagram's package with its card, centred under the click, as high as an agent's `diagram.place`
/// makes it and 180 wide, selected, its name open and empty, the tool back to Select. A name typed
/// is its name. One Undo of the placement takes the object and its card back, one Redo gives both
/// again. In light and dark.
#[test]
fn the_object_tool_places_an_object_named_in_place_as_one_undo_step() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let [class, _, object] = diagram_of_each_type(&mut h);
        let at = shown_at_100(&mut h, object);
        press(&mut h, "workspace.tools.object");
        click(&mut h, at);
        let (made, on) = objects_and_shown_on(&h);
        let [made] = made[..] else { panic!("{theme:?}: one object: {made:?}, {:?}", h.state().canvas.notice) };
        assert_eq!(on, [object], "{theme:?}: with its card");
        let s = h.state().session.as_ref().unwrap();
        let (st, placed) = (s.doc(), s.doc().by_uuid(made).unwrap());
        let sales = st.get(st.by_uuid(object).unwrap(), archforge_diagram::diagram::ELEMENT).unwrap().as_ref();
        assert_eq!(archforge_uml::commands::package_of(st, placed), sales, "{theme:?}: in the diagram's package");
        assert_eq!(archforge_uml::objects::header(st, placed), ":", "{theme:?}: of no name and no classifier");
        assert_eq!((s.undo_label(), selection(&h)), (Some("Add object"), vec![placed]), "{theme:?}");
        assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Select, "{theme:?}: handed back to Select");
        assert_eq!(h.state().canvas.rename.as_ref().map(|r| (r.element, r.text.as_str())), Some((made, "")), "{theme:?}: its name open");
        let (centre, size) = card_on(&h, object, made);
        assert!(at_400_300(centre), "{theme:?}: centred under the click, not at {centre:?}");
        h.event(egui::Event::Text("don".into()));
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!((name_of(&h, &made.to_string()).as_str(), h.state().canvas.rename.is_none()), ("don", true), "{theme:?}");
        let undo = |h: &mut Harness<'static, Shell>| key(h, egui::Key::Z, egui::Modifiers::COMMAND);
        undo(&mut h);
        assert_eq!(
            (objects_and_shown_on(&h), name_of(&h, &made.to_string()).as_str()),
            ((vec![made], vec![object]), ""),
            "{theme:?}: the name alone"
        );
        undo(&mut h);
        assert_eq!(objects_and_shown_on(&h), (vec![], vec![]), "{theme:?}: one Undo takes the object and its card");
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
        assert_eq!(objects_and_shown_on(&h), (vec![made], vec![object]), "{theme:?}: one Redo gives both back");
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute("diagram.place", &json!({ "diagram": class.to_string(), "element": made.to_string(), "x": 0, "y": 0 })).unwrap();
        assert_eq!(size, (180.0, card_on(&h, class, made).1.1), "{theme:?}: as high as its header needs");
    }
}

/// More tools on a package diagram opens Object, which a click on the canvas places as the Object
/// tool of an object diagram does.
#[test]
fn an_object_picked_in_more_is_placed_on_a_package_diagram() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [_, package, _] = diagram_of_each_type(&mut h);
    let at = shown_at_100(&mut h, package);
    press(&mut h, "workspace.tools.more-tools");
    press(&mut h, "workspace.tools.more-tools.model.object");
    click(&mut h, at);
    let (objects, on) = objects_and_shown_on(&h);
    assert_eq!((objects.len(), on), (1, vec![package]), "{:?}", h.state().canvas.notice);
    assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add object"));
}

/// What the control `id` shows and says: the textures of the icons drawn on it in the accent, and
/// whether a screen reader reads it as `name`.
fn shows(h: &Harness<'static, Shell>, theme: ThemeKind, id: &str, name: &str) -> (Vec<egui::TextureId>, bool) {
    use egui_kittest::kittest::{NodeT, Queryable};
    /// Collects the texture of every mesh of `s` in `r` tinted `accent` throughout.
    fn walk(s: &egui::Shape, r: egui::Rect, accent: egui::Color32, out: &mut Vec<egui::TextureId>) {
        match s {
            egui::Shape::Mesh(m) if !m.vertices.is_empty() && m.vertices.iter().all(|v| r.contains(v.pos) && v.color == accent) => {
                out.push(m.texture_id)
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, r, accent, out)),
            _ => {}
        }
    }
    let accent = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).accent.into();
    let (r, mut icons) = (rect_of(h, id), Vec::new());
    h.output().shapes.iter().for_each(|c| walk(&c.shape, r, accent, &mut icons));
    let node = archforge_ui_egui::widgets::egui_id(id).accesskit_id();
    (icons, h.query_all_by_label(name).any(|n| n.accesskit_node().locate().0 == node))
}

/// On a class diagram Object is a row of the Class tool's menu, under the kinds. Picked with a click
/// or the keys, it turns the Class button into Object's, icon and name, and the menu marks it alone;
/// a click on the canvas places an object as the Object tool does. Placed, or put down with Escape,
/// it gives the button back the kind of classifier it had. In light and dark.
#[test]
fn the_class_tools_menu_places_an_object_on_a_class_diagram_and_keeps_its_kind() {
    const CLASS_TOOL: &str = "workspace.tools.classifier";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let [class, _, object] = diagram_of_each_type(&mut h);
        shown_at_100(&mut h, object);
        press(&mut h, "workspace.tools.object");
        let objects_own = shows(&h, theme, "workspace.tools.object", "Object");
        assert_eq!((objects_own.0.len(), objects_own.1), (1, true), "{theme:?}: the Object button of an object diagram");
        let at = shown_at_100(&mut h, class);
        press(&mut h, "workspace.tools.classifier-kinds");
        press(&mut h, "workspace.classifier.interface");
        assert!(shows(&h, theme, CLASS_TOOL, "Interface").1, "{theme:?}: the tool places interfaces");
        press(&mut h, "workspace.tools.classifier-kinds");
        press(&mut h, "workspace.classifier.object");
        assert!(!ids(&h).iter().any(|id| id.starts_with("workspace.classifier.")), "{theme:?}: the pick closes the menu");
        assert_eq!(shows(&h, theme, CLASS_TOOL, "Object"), objects_own, "{theme:?}: the button is Object's");
        press(&mut h, "workspace.tools.classifier-kinds");
        let ticked: Vec<String> =
            ids(&h).into_iter().filter(|id| id.starts_with("workspace.classifier.") && shows(&h, theme, id, "").0.len() == 2).collect();
        assert_eq!(ticked, ["workspace.classifier.object"], "{theme:?}: its icon and its tick in the accent");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(shows(&h, theme, CLASS_TOOL, "Object").1, "{theme:?}: Object stays armed");
        press(&mut h, CLASS_TOOL);
        click(&mut h, at);
        let (made, on) = objects_and_shown_on(&h);
        assert_eq!((made.len(), on), (1, vec![class]), "{theme:?}: {:?}", h.state().canvas.notice);
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add object"), "{theme:?}");
        assert!(shows(&h, theme, CLASS_TOOL, "Interface").1, "{theme:?}: placed, the button is the interface's again");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        let pick_with_keys = |h: &mut Harness<'static, Shell>| {
            press(h, "workspace.tools.classifier-kinds");
            (0..4).for_each(|_| key(h, egui::Key::ArrowDown, egui::Modifiers::NONE));
            key(h, egui::Key::Enter, egui::Modifiers::NONE);
            assert!(shows(h, theme, CLASS_TOOL, "Object").1, "{theme:?}: four down from Interface is Object");
        };
        pick_with_keys(&mut h);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert!(shows(&h, theme, CLASS_TOOL, "Interface").1, "{theme:?}: put down");
        let beside = at + egui::vec2(0.0, 150.0);
        click(&mut h, beside);
        assert_eq!(objects_and_shown_on(&h).0.len(), 1, "{theme:?}: and the click places nothing");
        pick_with_keys(&mut h);
        click(&mut h, beside);
        assert_eq!(objects_and_shown_on(&h).0.len(), 2, "{theme:?}: {:?}", h.state().canvas.notice);
    }
}

/// An object placed by the tool, named as it is typed and given its class in Properties, shows
/// `don : Person` whole at 100 %: its card, made while its header was empty, has the room.
#[test]
fn an_object_placed_by_the_tool_shows_the_name_and_class_given_next_uncut() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let [_, _, object] = diagram_of_each_type(&mut h);
    let sales = named(&h, archforge_uml::PACKAGE, "Sales");
    let person = json!({ "package": sales.to_string(), "name": "Person" });
    h.state_mut().session.as_mut().unwrap().execute("uml.class.add", &person).unwrap();
    h.state_mut().state.show_panel(archforge_ui_egui::state::Panel::Properties);
    let at = shown_at_100(&mut h, object);
    press(&mut h, "workspace.tools.object");
    click(&mut h, at);
    h.event(egui::Event::Text("don".into()));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    press(&mut h, "workspace.properties.object.classifiers.add");
    press(&mut h, "workspace.properties.object.classifiers.add.0");
    let card = node_ids(&h).pop().expect("its card");
    let drawn = texts_in(&h, rect_of(&h, &card));
    let title = "don : Person";
    // Cut, it would be laid out in other glyphs, the ellipsis among them.
    assert!(drawn.contains(&(title.into(), title.chars().count())), "{drawn:?}");
}

/// The package Sales, its row open in Models, with a diagram of each type and the object
/// don : Person; the harness, the class and the object diagram, and don.
fn don_in_models(theme: ThemeKind) -> (Harness<'static, Shell>, [archforge_mof::Uuid; 2], archforge_mof::Uuid) {
    let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
    let [class, _, object] = diagram_of_each_type(&mut h);
    let sales = named(&h, archforge_uml::PACKAGE, "Sales");
    let s = h.state_mut().session.as_mut().unwrap();
    let person = s.execute("uml.class.add", &json!({ "package": sales.to_string(), "name": "Person" })).unwrap().value["id"].clone();
    let don = json!({ "package": sales.to_string(), "name": "don", "classifiers": [person] });
    let don = s.execute("uml.object.add", &don).unwrap().value["id"].as_str().and_then(archforge_mof::Uuid::parse).unwrap();
    h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
    h.state_mut().explorer.expanded.insert(sales);
    h.run();
    (h, [class, object], don)
}

/// The middle of `element`'s row in Models.
fn row_of(h: &Harness<'static, Shell>, element: archforge_mof::Uuid) -> egui::Pos2 {
    rect_of(h, &format!("workspace.explorer.row.{element}")).center()
}

/// An object dragged from Models onto two diagrams has a card on each, centred where it was let go,
/// each one undo step. Onto a diagram that shows it already it is said so and nothing changes. One
/// card deleted from its diagram, the object and its other card stay. In light and dark.
#[test]
fn an_object_dragged_from_models_is_shown_on_each_diagram_and_one_card_goes_alone() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, [class, object], don) = don_in_models(theme);
        for d in [class, object] {
            let at = shown_at_100(&mut h, d);
            let row = row_of(&h, don);
            let before = revision(&h);
            drag(&mut h, row, at);
            assert!(objects_and_shown_on(&h).1.contains(&d), "{theme:?}: {:?}", h.state().canvas.notice);
            assert!(at_400_300(card_on(&h, d, don).0), "{theme:?}: {:?}", card_on(&h, d, don));
            let s = h.state().session.as_ref().unwrap();
            assert_eq!((s.undo_label(), revision(&h)), (Some("Place object"), before + 1), "{theme:?}: one step");
            assert_eq!(selection(&h), [s.doc().by_uuid(don).unwrap()], "{theme:?}: selected");
        }
        let both = objects_and_shown_on(&h);
        assert_eq!((both.0.as_slice(), both.1.len()), (&[don][..], 2), "{theme:?}: one object, two cards");
        let (row, before) = (row_of(&h, don), revision(&h));
        let beside = rect_of(&h, "workspace.canvas").min + egui::vec2(400.0, 500.0);
        drag(&mut h, row, beside);
        assert_eq!(h.state().canvas.notice.as_deref(), Some("Already on this diagram"), "{theme:?}");
        assert_eq!((objects_and_shown_on(&h), revision(&h)), (both, before), "{theme:?}: nothing changed");
        let at = rect_of(&h, "workspace.canvas").min + egui::vec2(400.0, 300.0);
        click(&mut h, at);
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!(objects_and_shown_on(&h), (vec![don], vec![class]), "{theme:?}: off one diagram, on the other and in the model");
    }
}

/// An object dragged onto a package's row in Models moves there, its cards kept.
#[test]
fn an_object_dragged_onto_a_package_in_models_moves_there() {
    let (mut h, [class, _], don) = don_in_models(ThemeKind::Light);
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("diagram.place", &json!({ "diagram": class.to_string(), "element": don.to_string(), "x": 0, "y": 0 })).unwrap();
    let billing = s.execute("uml.package.add", &json!({ "name": "Billing" })).unwrap().value["id"].clone();
    let billing = archforge_mof::Uuid::parse(billing.as_str().unwrap()).unwrap();
    h.run();
    let (from, to) = (row_of(&h, don), row_of(&h, billing));
    drag(&mut h, from, to);
    let s = h.state().session.as_ref().unwrap();
    let home = archforge_uml::commands::package_of(s.doc(), s.doc().by_uuid(don).unwrap());
    assert_eq!((home, s.undo_label()), (s.doc().by_uuid(billing), Some("Move object")), "{:?}", h.state().explorer.notice);
    assert_eq!(objects_and_shown_on(&h).1, [class], "still on its diagram");
}

/// An object dragged onto a class's row in Models moves to that class's package and keeps its
/// classifiers; onto a class of its own package it stays, with no undo step.
#[test]
fn an_object_dragged_onto_a_class_in_models_moves_to_its_package() {
    let (mut h, _, don) = don_in_models(ThemeKind::Light);
    let person = named(&h, archforge_uml::CLASS, "Person");
    let s = h.state_mut().session.as_mut().unwrap();
    let billing = s.execute("uml.package.add", &json!({ "name": "Billing" })).unwrap().value["id"].clone();
    let invoice = s.execute("uml.class.add", &json!({ "package": billing, "name": "Invoice" })).unwrap().value["id"].clone();
    let [billing, invoice] = [billing, invoice].map(|id| archforge_mof::Uuid::parse(id.as_str().unwrap()).unwrap());
    h.state_mut().explorer.expanded.insert(billing);
    h.run();
    let before = revision(&h);
    let (from, own) = (row_of(&h, don), row_of(&h, person));
    drag(&mut h, from, own);
    assert_eq!(revision(&h), before, "a class of its own package changes nothing");
    let (from, to) = (row_of(&h, don), row_of(&h, invoice));
    drag(&mut h, from, to);
    let s = h.state().session.as_ref().unwrap();
    let (st, object) = (s.doc(), s.doc().by_uuid(don).unwrap());
    let home = archforge_uml::commands::package_of(st, object);
    assert_eq!((home, s.undo_label()), (st.by_uuid(billing), Some("Move object")), "{:?}", h.state().explorer.notice);
    assert_eq!(archforge_uml::objects::header(st, object), "don : Person", "its class is kept");
}

/// A profile's diagram shows no object: the Object tool's click and an object dragged there from
/// Models are each refused with the reason, and leave no object, no card and no undo step behind. An
/// object without a name is called what its row in Models says.
#[test]
fn a_profiles_diagram_refuses_an_object_and_keeps_nothing_of_it() {
    let (mut h, _, don) = don_in_models(ThemeKind::Light);
    let s = h.state_mut().session.as_mut().unwrap();
    let profile = s.execute("uml.profile.add", &json!({ "name": "Persistence" })).unwrap().value["id"].clone();
    let d = s.execute("uml.profile.diagram", &json!({ "profile": profile })).unwrap().value["id"].clone();
    let at = shown_at_100(&mut h, archforge_mof::Uuid::parse(d.as_str().unwrap()).unwrap());
    let before = (objects_and_shown_on(&h), revision(&h));
    press(&mut h, "workspace.tools.classifier-kinds");
    press(&mut h, "workspace.classifier.object");
    click(&mut h, at);
    assert_eq!(h.state().canvas.notice.as_deref(), Some("Persistence is not a package."), "by its name");
    assert_eq!((objects_and_shown_on(&h), revision(&h)), before, "{:?}", h.state().canvas.notice);
    let row = row_of(&h, don);
    drag(&mut h, row, at);
    assert_eq!(h.state().canvas.notice.as_deref(), Some("don is outside what this diagram shows."));
    assert_eq!((objects_and_shown_on(&h), revision(&h)), before, "{:?}", h.state().canvas.notice);
    h.state_mut().session.as_mut().unwrap().execute("uml.object.rename", &json!({ "object": don.to_string(), "name": "" })).unwrap();
    h.run();
    drag(&mut h, row, at);
    assert_eq!(h.state().canvas.notice.as_deref(), Some(": Person is outside what this diagram shows."));
}
