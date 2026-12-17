//! Links on a structure diagram (AR-965): a link's name underlined at the middle of its line, or
//! over its diamond, where its association's name would be.

use serde_json::json;

use super::toolbars::press;
use super::*;

/// What [`family`] made, by name, each with its id; the objects' cards under `card:<name>`.
type Ids = std::collections::BTreeMap<&'static str, String>;

/// Runs `cmd` in the model shown and gives the id it made.
fn run(h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value) -> String {
    let out = h.state_mut().session.as_mut().unwrap().execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// An object diagram of the package Family, open at 100 %, with the cards of don and jim, two
/// Persons far apart on one level, and of rex, a Dog, under them. Person and Dog have no
/// association yet.
fn family(theme: ThemeKind) -> (Harness<'static, Shell>, Ids) {
    let mut h = workspace_harness(theme, egui::vec2(1728.0, 1080.0));
    let mut ids = Ids::new();
    let package = run(&mut h, "uml.package.add", json!({ "name": "Family" }));
    for class in ["Person", "Dog"] {
        ids.insert(class, run(&mut h, "uml.class.add", json!({ "package": package, "name": class })));
    }
    let d = run(
        &mut h,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "type": archforge_uml::OBJECT_DIAGRAM_TYPE, "element": package, "name": "Family tree" }),
    );
    for (name, card, class, x, y) in
        [("don", "card:don", "Person", 60, 120), ("jim", "card:jim", "Person", 560, 120), ("rex", "card:rex", "Dog", 310, 400)]
    {
        let o = run(&mut h, "uml.object.add", json!({ "package": package, "name": name, "classifiers": [ids[class]] }));
        ids.insert(card, run(&mut h, "diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": y })));
        ids.insert(name, o);
    }
    ids.extend([("package", package), ("diagram", d)]);
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&ids["diagram"]).unwrap());
    h.run();
    let canvas = &mut h.state_mut().canvas;
    (canvas.zoom, canvas.pan, canvas.fit_pending) = (1.0, egui::vec2(0.0, 40.0), false);
    h.run();
    (h, ids)
}

/// An association `name` from `from` to `to`, its ends named `roles`.
fn associate(h: &mut Harness<'static, Shell>, ids: &Ids, name: &str, [from, to]: [&str; 2], roles: [&str; 2]) -> String {
    let a = run(h, "uml.association.add", json!({ "from": ids[from], "to": ids[to], "name": name }));
    for (end, role) in roles.into_iter().enumerate().filter(|(_, r)| !r.is_empty()) {
        run(h, "uml.association.set-end", json!({ "association": a, "end": end, "role": role }));
    }
    a
}

/// The line under the text `said`, when the last frame drew both: its box and the line's colour.
fn underlined(h: &Harness<'static, Shell>, said: &str) -> Option<(egui::Rect, egui::Color32)> {
    let (_, r) = text_boxes(h).into_iter().find(|(t, _)| t == said)?;
    let (.., colour) = level_lines(h).into_iter().find(|(left, right, y, ..)| {
        (left - r.left()).abs() < 1.0 && (right - r.right()).abs() < 1.0 && (r.center().y..r.bottom() + 1.0).contains(y)
    })?;
    Some((r, colour))
}

/// The labels the model's diagrams keep.
fn labels(h: &Harness<'static, Shell>) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::LABEL)).count()
}

/// A link with one end adorned says `: parenthood` underlined over the middle of its line, its end's
/// name below the line; with both ends named the two names alone. The name is drawn and never kept:
/// the diagram has no label for it. Over an n-ary link's diamond it is underlined as well, the
/// association's own over its diamond never. In light and dark.
#[test]
fn a_links_name_is_underlined_where_its_associations_would_be() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = family(theme);
        let a = associate(&mut h, &ids, "parenthood", ["Person", "Person"], ["", "son"]);
        let link = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["jim"]] }));
        let edge = run(
            &mut h,
            "diagram.connect",
            json!({ "diagram": ids["diagram"], "element": link, "source": ids["card:don"], "target": ids["card:jim"] }),
        );
        h.run();
        let line = rect_of(&h, &format!("workspace.canvas.edge.{edge}"));
        let (name, _) = underlined(&h, ": parenthood").unwrap_or_else(|| panic!("{theme:?}: the link's name is underlined"));
        assert_eq!(rect_of(&h, &format!("workspace.canvas.edge.{edge}.title")), name, "{theme:?}");
        assert!((name.center().x - line.center().x).abs() < 1.0 && name.bottom() < line.center().y, "{theme:?}: {name:?} over {line:?}");
        let son = text_boxes(&h).into_iter().find(|(t, _)| t == "son").expect("the end's name").1;
        assert!(son.top() > line.center().y && son.right() < rect_of(&h, &format!("workspace.canvas.node.{}", ids["card:jim"])).left(), "{theme:?}");
        assert_eq!(labels(&h), 0, "{theme:?}: nothing kept");

        run(&mut h, "uml.association.set-end", json!({ "association": a, "end": 0, "role": "father" }));
        h.run();
        let said: Vec<String> = text_boxes(&h).into_iter().map(|(t, _)| t).collect();
        assert!(!said.iter().any(|t| t == ": parenthood") && said.iter().any(|t| t == "father"), "{theme:?}: both ends named: {said:?}");

        // Of three ends: the diamond's title underlined, with one leg shown, its end named.
        let walk = run(&mut h, "uml.association.add-nary", json!({ "classes": [ids["Person"], ids["Dog"], ids["Dog"]], "name": "walk" }));
        let l = h
            .state_mut()
            .session
            .as_mut()
            .unwrap()
            .execute("uml.link.add", &json!({ "association": walk, "ends": [ids["don"], ids["rex"], ids["rex"]] }));
        let l = l.unwrap().value;
        let diamond = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": l["id"], "x": 200, "y": 300 }));
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": l["slots"][0], "source": diamond, "target": ids["card:don"] }));
        h.run();
        let (title, _) = underlined(&h, ": walk").unwrap_or_else(|| panic!("{theme:?}: the diamond's title is underlined"));
        assert!(title.bottom() <= rect_of(&h, &format!("workspace.canvas.node.{diamond}")).top() + 8.0, "{theme:?}: over it");
        let of = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 60, "y": 520 }));
        h.run();
        assert!(text_boxes(&h).iter().any(|(t, _)| t == "walk") && underlined(&h, "walk").is_none(), "{theme:?}: {of}, the association's own is not");
    }
}

/// The middle of the card `key` of [`family`] (`card:don`), low enough to miss its texts.
fn card(h: &Harness<'static, Shell>, ids: &Ids, key: &str) -> egui::Pos2 {
    rect_of(h, &format!("workspace.canvas.node.{}", ids[key])).center()
}

/// Draws with the Link tool from the card `from` to the card `to`, both by [`card`].
fn draw(h: &mut Harness<'static, Shell>, ids: &Ids, from: &str, to: &str) {
    press(h, "workspace.tools.object-link");
    let (from, to) = (card(h, ids, from), card(h, ids, to));
    drag(h, from, to);
}

/// The links of the model, in Models' order, as their rows say them.
fn links(h: &Harness<'static, Shell>) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::links::all_links(st).into_iter().map(|l| archforge_uml::links::row_text(st, l)).collect()
}

/// The rows of the menu of several links, each with its note.
fn choices(h: &Harness<'static, Shell>) -> Vec<Vec<String>> {
    let rows = h.state().widgets().iter().filter(|w| w.id.starts_with(&format!("{CHOICES}."))).map(|w| w.id.clone()).collect::<Vec<_>>();
    rows.iter().map(|id| texts_in(h, rect_of(h, id)).into_iter().map(|(t, _)| t).collect()).collect()
}

const CHOICES: &str = "workspace.canvas.link.association";

/// The id of the link made last: the one selected.
fn selected(h: &Harness<'static, Shell>) -> Option<String> {
    let s = h.state().session.as_ref().unwrap();
    s.view().selection.first().and_then(|o| s.doc().uuid(*o).ok()).map(|u| u.to_string())
}

fn notice(h: &Harness<'static, Shell>) -> Option<String> {
    h.state().canvas.notice.clone()
}

/// Dragged between two objects that one association fits, the Link tool draws the link at once: one
/// undo step, the link selected, Select back in hand. Undone, neither the link nor its line is left.
#[test]
fn a_drag_between_two_objects_draws_the_one_link_that_fits() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = family(theme);
        associate(&mut h, &ids, "owns", ["Person", "Dog"], ["owner", "pet"]);
        let edges = edge_count(&h);
        draw(&mut h, &ids, "card:don", "card:rex");
        assert_eq!((notice(&h), links(&h)), (None, vec!["don —owner/pet— rex".to_string()]), "{theme:?}");
        assert_eq!(edge_count(&h), edges + 1, "{theme:?}: its line");
        assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Select, "{theme:?}");
        let s = h.state().session.as_ref().unwrap();
        assert_eq!(s.undo_label(), Some("Add link"), "{theme:?}");
        let made = selected(&h).expect("the link is selected");
        assert!(archforge_uml::links::is_link(s.doc(), s.doc().by_uuid(archforge_mof::Uuid::parse(&made).unwrap()).unwrap()), "{theme:?}");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!((links(&h), edge_count(&h)), (vec![], edges), "{theme:?}: one step takes both back");
    }
}

/// The direction of the drag says which object sits at which end where both ends fit either: the
/// first end is the object it began on. Where only one order fits, a drag either way gives that one.
#[test]
fn the_drags_direction_says_which_object_is_at_which_end() {
    let (mut h, ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    draw(&mut h, &ids, "card:don", "card:jim");
    draw(&mut h, &ids, "card:jim", "card:don");
    assert_eq!(links(&h), ["don —father/son— jim", "jim —father/son— don"]);
    associate(&mut h, &ids, "owns", ["Person", "Dog"], ["owner", "pet"]);
    draw(&mut h, &ids, "card:rex", "card:jim");
    assert_eq!(links(&h).last().map(String::as_str), Some("jim —owner/pet— rex"));
}

/// Where several associations fit, the drag opens a menu at the object it ended on: a row for each,
/// its name, or its ends' words when it has none, and which object would sit at which end. A row
/// picked draws that link. Escape, or a press outside, closes the menu and adds nothing. In light
/// and dark.
#[test]
fn several_associations_that_fit_are_asked_in_a_menu_at_the_target() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = family(theme);
        associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
        associate(&mut h, &ids, "mentoring", ["Person", "Person"], ["mentor", "pupil"]);
        draw(&mut h, &ids, "card:don", "card:jim");
        assert_eq!(links(&h), [""; 0], "{theme:?}: nothing until one is picked");
        assert_eq!(choices(&h), [["father/son", "father = don, son = jim"], ["mentoring", "mentor = don, pupil = jim"]], "{theme:?}");
        let (row, target) = (rect_of(&h, &format!("{CHOICES}.0")), rect_of(&h, &format!("workspace.canvas.node.{}", ids["card:jim"])));
        assert!((row.left() - target.left()).abs() < 16.0 && row.top() >= target.bottom(), "{theme:?}: {row:?} under {target:?}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!((choices(&h).len(), links(&h).len()), (0, 0), "{theme:?}: Escape adds nothing");
        draw(&mut h, &ids, "card:don", "card:jim");
        let outside = rect_of(&h, "workspace.canvas").right_bottom() - egui::vec2(260.0, 260.0);
        click(&mut h, outside);
        assert_eq!((choices(&h).len(), links(&h).len()), (0, 0), "{theme:?}: a press outside adds nothing");
        draw(&mut h, &ids, "card:don", "card:jim");
        press(&mut h, &format!("{CHOICES}.1"));
        let st = h.state().session.as_ref().unwrap().doc();
        let link = archforge_uml::links::all_links(st)[0];
        let of = archforge_uml::links::association_of(st, link).map(|a| archforge_core::name_of(st, a));
        assert_eq!((links(&h).len(), of.as_deref(), choices(&h).len()), (1, Some("mentoring"), 0), "{theme:?}");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add link"), "{theme:?}");
    }
}

/// Where no association fits the tool says so and names both objects; where only an association class
/// would, it says why that is not made. Nothing is added.
#[test]
fn a_drag_no_association_fits_is_said_and_adds_nothing() {
    let (mut h, ids) = family(ThemeKind::Light);
    let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
    let before = revision(&h);
    draw(&mut h, &ids, "card:don", "card:rex");
    assert_eq!(notice(&h).as_deref(), Some("No association joins don : Person and rex : Dog. Draw one between their classes first."));
    assert_eq!((revision(&h), links(&h).len()), (before, 0));
    run(&mut h, "uml.association-class.add", json!({ "name": "Ownership", "from": ids["Person"], "to": ids["Dog"] }));
    draw(&mut h, &ids, "card:don", "card:rex");
    let said = "Ownership is an association class. Its link would be an object too, which Archforge does not make yet.";
    assert_eq!((notice(&h).as_deref(), links(&h).len()), (Some(said), 0));
}

/// The Link tool let go on empty canvas, and started or ended at a class, adds nothing and says what
/// a link joins; the Relationship tool started or ended at an object says which tool joins those.
#[test]
fn each_tool_says_what_it_joins() {
    let (mut h, ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    let class = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": ids["Person"], "x": 800, "y": 400 }));
    let mut ids = ids;
    ids.insert("card:Person", class);
    h.run();
    let relationships = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION)).count()
    };
    let links_join = "A link joins objects; the Relationship tool joins classes";
    draw(&mut h, &ids, "card:don", "card:Person");
    assert_eq!((notice(&h).as_deref(), links(&h).len()), (Some(links_join), 0));
    draw(&mut h, &ids, "card:Person", "card:don");
    assert_eq!((notice(&h).as_deref(), links(&h).len()), (Some(links_join), 0));
    press(&mut h, "workspace.tools.object-link");
    let (from, empty) = (card(&h, &ids, "card:don"), card(&h, &ids, "card:don") + egui::vec2(0.0, 300.0));
    drag(&mut h, from, empty);
    assert_eq!((notice(&h).as_deref(), links(&h).len()), (Some("A link joins two objects: let it go on an object"), 0));
    let classes_join = "A relationship joins classes; the Link tool joins objects";
    for (from, to) in [("card:don", "card:Person"), ("card:Person", "card:don")] {
        h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Connect("relationship");
        let (from, to) = (card(&h, &ids, from), card(&h, &ids, to));
        drag(&mut h, from, to);
        assert_eq!((notice(&h).as_deref(), relationships(&h)), (Some(classes_join), 1));
    }
}

/// A selected card's Connect handle draws what its element takes part in, on a class diagram too: a
/// link from an object, a relationship from a class.
#[test]
fn the_connect_handle_draws_a_link_from_an_object_and_a_relationship_from_a_class() {
    let (mut h, mut ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    let d = run(
        &mut h,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "type": archforge_uml::CLASS_DIAGRAM_TYPE, "element": ids["package"], "name": "Classes" }),
    );
    for (name, key, x, y) in [("don", "on:don", 60, 120), ("jim", "on:jim", 560, 120), ("Person", "on:Person", 60, 400), ("Dog", "on:Dog", 560, 400)]
    {
        let node = run(&mut h, "diagram.place", json!({ "diagram": d, "element": ids[name], "x": x, "y": y }));
        ids.insert(key, node);
    }
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&d).unwrap());
    h.run();
    let canvas = &mut h.state_mut().canvas;
    (canvas.zoom, canvas.pan, canvas.fit_pending) = (1.0, egui::vec2(0.0, 40.0), false);
    h.run();
    let handle = |h: &mut Harness<'static, Shell>, from: &str, to: &str| {
        let at = card(h, &ids, from);
        click(h, at);
        let (from, to) = (rect_of(h, "workspace.canvas.adorn.connect").center(), card(h, &ids, to));
        drag(h, from, to);
    };
    handle(&mut h, "on:don", "on:jim");
    assert_eq!((notice(&h), links(&h)), (None, vec!["don —father/son— jim".to_string()]));
    handle(&mut h, "on:Person", "on:Dog");
    assert_eq!((notice(&h), links(&h).len()), (None, 1));
    assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Add association"));
}
