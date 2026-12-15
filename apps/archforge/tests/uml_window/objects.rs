//! An object's card on a structure diagram (AR-942): placed by a command it shows its title whole;
//! renamed in place by its name alone; taken off the diagram or deleted from the model from its
//! card; gone to from the search; and its values the card's rows (AR-953).

use serde_json::json;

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
