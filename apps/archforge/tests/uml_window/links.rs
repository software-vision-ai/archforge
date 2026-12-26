//! Links on a structure diagram (AR-965): a link's name underlined at the middle of its line, or
//! over its diamond, where its association's name would be. And a drawn link's Properties (AR-966).

use serde_json::json;

use super::toolbars::press;
use super::*;

/// What [`family`] made, by name, each with its id; the objects' cards under `card:<name>`.
type Ids = std::collections::BTreeMap<&'static str, String>;

fn run(h: &mut Harness<'static, Shell>, cmd: &str, p: serde_json::Value) -> String {
    let out = h.state_mut().session.as_mut().unwrap().execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    out.value["id"].as_str().unwrap_or_default().to_string()
}

/// An object diagram of the package Family, open at 100 %, with don and jim, two Persons, far apart
/// on one level, and rex, a Dog, under them; no association yet.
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

fn labels(h: &Harness<'static, Shell>) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_diagram::LABEL)).count()
}

/// A link's name is underlined over its line while one end alone is adorned, and over its diamond,
/// with no label kept of it; its association's own is never underlined.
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

fn card(h: &Harness<'static, Shell>, ids: &Ids, key: &str) -> egui::Pos2 {
    rect_of(h, &format!("workspace.canvas.node.{}", ids[key])).center()
}

fn draw(h: &mut Harness<'static, Shell>, ids: &Ids, from: &str, to: &str) {
    press(h, "workspace.tools.object-link");
    let (from, to) = (card(h, ids, from), card(h, ids, to));
    drag(h, from, to);
}

fn links(h: &Harness<'static, Shell>) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::links::all_links(st).into_iter().map(|l| archforge_uml::links::row_text(st, l)).collect()
}

fn choices(h: &Harness<'static, Shell>) -> Vec<Vec<String>> {
    let rows = h.state().widgets().iter().filter(|w| w.id.starts_with(&format!("{CHOICES}."))).map(|w| w.id.clone()).collect::<Vec<_>>();
    rows.iter().map(|id| texts_in(h, rect_of(h, id)).into_iter().map(|(t, _)| t).collect()).collect()
}

const CHOICES: &str = "workspace.canvas.link.association";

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

/// Where several associations fit, the drag opens a menu at the object it ended on, a row for each
/// with the object it puts at each end; Escape or a press outside adds nothing.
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

/// Where no association fits the tool says so and names both objects. Nothing is added.
#[test]
fn a_drag_no_association_fits_is_said_and_adds_nothing() {
    let (mut h, ids) = family(ThemeKind::Light);
    let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
    let before = revision(&h);
    draw(&mut h, &ids, "card:don", "card:rex");
    assert_eq!(notice(&h).as_deref(), Some("No association joins don : Person and rex : Dog. Draw one between their classes first."));
    assert_eq!((revision(&h), links(&h).len()), (before, 0));
}

fn cards_and_lines(h: &Harness<'static, Shell>) -> [usize; 2] {
    let st = h.state().session.as_ref().unwrap().doc();
    [archforge_diagram::NODE, archforge_diagram::EDGE].map(|class| st.alive().filter(|o| st.class_of(*o).ok() == Some(class)).count())
}

fn ownership(h: &mut Harness<'static, Shell>, ids: &Ids) -> String {
    let a = run(h, "uml.association-class.add", json!({ "name": "Ownership", "from": ids["Person"], "to": ids["Dog"] }));
    run(h, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "pet" }));
    run(h, "uml.attribute.add", json!({ "class": a, "name": "since", "type": "Integer" }));
    a
}

/// Dragged between two objects an association class fits, the Link tool draws its link object (AR-946):
/// its line, and its card on neither end card (the place above the line's middle lies on don's, so it
/// goes beside them), Link object in its eyebrow and `: Ownership` its header, tied to the line by a
/// dashed line and no name at the line's middle; one undo step, the link object selected.
#[test]
fn a_drag_draws_a_link_object_with_its_card_tied_to_its_line() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = family(theme);
        ownership(&mut h, &ids);
        let before = cards_and_lines(&h);
        draw(&mut h, &ids, "card:don", "card:rex");
        assert_eq!((notice(&h), links(&h)), (None, vec!["don —/pet— rex".to_string()]), "{theme:?}");
        assert_eq!(cards_and_lines(&h), [before[0] + 1, before[1] + 1], "{theme:?}: its card and its line");
        let made = selected(&h).expect("the link object is selected");
        let s = h.state().session.as_ref().unwrap();
        assert!(archforge_uml::links::is_link_object(s.doc(), s.doc().by_uuid(archforge_mof::Uuid::parse(&made).unwrap()).unwrap()), "{theme:?}");
        assert_eq!(s.undo_label(), Some("Add link"), "{theme:?}");
        let (edge, card) = (
            edge_on(&h, &made, &ids["diagram"]),
            rect_of(&h, &format!("workspace.canvas.node.{}", node_of(&h, archforge_mof::Uuid::parse(&made).unwrap()))),
        );
        let tie = rect_of(&h, &format!("workspace.canvas.edge.{edge}.tie"));
        let line = rect_of(&h, &format!("workspace.canvas.edge.{edge}"));
        let end = |key: &str| rect_of(&h, &format!("workspace.canvas.node.{}", ids[key]));
        let (don, rex) = (end("card:don"), end("card:rex"));
        assert!(!card.intersects(don) && !card.intersects(rex), "{theme:?}: {card:?} on {don:?} or {rex:?}");
        let on_card = [tie.left_top(), tie.right_top(), tie.left_bottom(), tie.right_bottom()].into_iter().any(|p| card.expand(1.0).contains(p));
        assert!(on_card && line.expand(1.0).intersects(tie), "{theme:?}: {card:?} tied to {line:?} by {tie:?}");
        let said: Vec<String> = texts_in(&h, card).into_iter().map(|(t, _)| t).collect();
        assert!(said.iter().any(|t| t == "LINK OBJECT") && said.iter().any(|t| t == ": Ownership"), "{theme:?}: {said:?}");
        assert!(!h.state().widgets().iter().any(|w| w.id == format!("workspace.canvas.edge.{edge}.title")), "{theme:?}: its card names it");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!((links(&h), cards_and_lines(&h)), (vec![], before), "{theme:?}: one step takes both back");
    }
}

/// A link object's line drawn without its card names it at the middle, underlined, as a link's name
/// rule says; its object row dragged from Models onto the diagram brings its card, and its line where
/// the diagram has none, in one step.
#[test]
fn a_link_objects_line_names_it_until_its_card_is_drawn() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    h.run();
    let (name, _) = underlined(&h, ": Ownership").expect("the line names its link object");
    assert_eq!(rect_of(&h, &format!("workspace.canvas.edge.{edge}.title")), name);
    run(&mut h, "diagram.disconnect", json!({ "edge": edge }));
    let before = cards_and_lines(&h);
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [job] })).unwrap();
    h.state_mut().explorer.focused = true;
    h.run();
    let row = rect_of(&h, &format!("workspace.explorer.row.{job}")).center();
    let empty = rect_of(&h, "workspace.canvas").left_top() + egui::vec2(900.0, 160.0);
    drag(&mut h, row, empty);
    assert_eq!((notice(&h), cards_and_lines(&h)), (None, [before[0] + 1, before[1] + 1]), "its card and its line");
    let edge = edge_on(&h, &job, &ids["diagram"]);
    assert!(rect_of(&h, &format!("workspace.canvas.edge.{edge}.tie")).width() > 0.0, "tied");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(cards_and_lines(&h), before, "one step");
}

/// A link object dragged from Models onto a diagram that shows both its ends and not its line brings
/// its line and its card in one step, the card as tall as its own rows ask once that line says its
/// ends: no row of an end held for the line to hide (AR-946).
#[test]
fn a_link_object_dragged_from_models_is_as_tall_as_its_own_rows_beside_its_new_line() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.slot.set", json!({ "object": job, "feature": "since", "values": ["2020"] }));
    let before = cards_and_lines(&h);
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [job] })).unwrap();
    h.state_mut().explorer.focused = true;
    h.run();
    let row = rect_of(&h, &format!("workspace.explorer.row.{job}")).center();
    let empty = rect_of(&h, "workspace.canvas").left_top() + egui::vec2(900.0, 160.0);
    drag(&mut h, row, empty);
    assert_eq!((notice(&h), cards_and_lines(&h)), (None, [before[0] + 1, before[1] + 1]), "its card and its line");
    let s = h.state().session.as_ref().unwrap();
    assert_eq!(s.undo_label(), Some("Place object"), "one step");
    let st = s.doc();
    let of = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let card = archforge_uml::figures::card(st, of(&job), of(&ids["diagram"])).unwrap();
    let rows: Vec<&str> = card.compartments.iter().flatten().map(|r| r.text.as_str()).collect();
    assert_eq!(rows, ["since = 2020"], "its line says its ends");
    let node = of(&node_of(&h, archforge_mof::Uuid::parse(&job).unwrap()));
    assert_eq!(archforge_diagram::grid::bounds_of(st, node).height, f64::from(card.height()), "as tall as its own rows ask");
}

/// Where the canvas centres the figure `figure` it brings into view, on screen: a card's middle; a
/// line's point halfway along its route as the frame drew it, which lies on the line however it
/// bends (AR-946).
fn centre_point(h: &Harness<'static, Shell>, figure: &str) -> egui::Pos2 {
    let Some(edge) = figure.strip_prefix("workspace.canvas.edge.") else { return rect_of(h, figure).center() };
    let st = h.state().session.as_ref().unwrap().doc();
    let e = st.by_uuid(archforge_mof::Uuid::parse(edge).unwrap()).unwrap();
    let route = h.state().canvas.kept_grid.as_ref().expect("the diagram drawn").grid().line(e).expect("its line drawn").to_vec();
    let (x, y) = archforge_diagram::grid::middle_of(&route);
    let (canvas, pan, zoom) = (rect_of(h, "workspace.canvas"), h.state().canvas.pan, h.state().canvas.zoom);
    canvas.min + pan + egui::vec2(x as f32, y as f32) * zoom
}

/// A link object whose card no diagram shows, found by the search, comes to the canvas's centre by
/// the point halfway along its line where a diagram draws it alone, and else by its first end's card,
/// as a link does; selected either way (AR-946).
#[test]
fn a_link_object_drawn_as_its_line_alone_is_brought_to_the_centre_by_the_search() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.object.rename", json!({ "object": job, "name": "bond" }));
    let found_at_centre = |h: &mut Harness<'static, Shell>, figure: &str| {
        h.state_mut().canvas.pan = egui::vec2(-3000.0, -3000.0);
        h.run();
        assert!(!h.state().widgets().iter().any(|w| w.id == figure), "{figure} out of sight");
        archforge_ui_egui::testing::open_home_search(h.state_mut(), "bond");
        h.run();
        key(h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        assert!(!h.state().home_search.open, "the search went to it");
        assert!(h.state().widgets().iter().any(|w| w.id == figure), "{figure} brought into sight");
        let (at, centre) = (centre_point(h, figure), rect_of(h, "workspace.canvas").center());
        assert!((at - centre).length() < 2.0, "{figure} at the centre: {at:?} for {centre:?}");
        assert_eq!(selected(h).as_deref(), Some(job.as_str()), "selected");
    };
    found_at_centre(&mut h, &format!("workspace.canvas.node.{}", ids["card:don"]));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    found_at_centre(&mut h, &format!("workspace.canvas.edge.{edge}"));
}

/// A line the search finds comes to the canvas's centre by the point halfway along its route, which
/// lies on the line however it bends, never by the middle of the box around it (AR-946): routed as a
/// U, down from don's card, along and back up to rex's, the box's middle lies between its arms, off
/// the line, while the point halfway along lies on its route, which comes to the canvas's centre with
/// the stretch it lies on in view.
#[test]
fn a_line_found_by_the_search_comes_to_the_centre_halfway_along_its_route() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.object.rename", json!({ "object": job, "name": "bond" }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    run(&mut h, "diagram.route", json!({ "edge": edge, "points": [{ "x": 100, "y": 3000 }, { "x": 350, "y": 3000 }] }));
    h.state_mut().canvas.pan = egui::vec2(-3000.0, -3000.0);
    h.run();
    let figure = format!("workspace.canvas.edge.{edge}");
    assert!(!h.state().widgets().iter().any(|w| w.id == figure), "out of sight");
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "bond");
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert!(!h.state().home_search.open, "the search went to it");
    let route = {
        let st = h.state().session.as_ref().unwrap().doc();
        let e = st.by_uuid(archforge_mof::Uuid::parse(&edge).unwrap()).unwrap();
        h.state().canvas.kept_grid.as_ref().expect("the diagram drawn").grid().line(e).expect("its line drawn").to_vec()
    };
    let (canvas, pan, zoom) = (rect_of(&h, "workspace.canvas"), h.state().canvas.pan, h.state().canvas.zoom);
    let screen = |(x, y): (f64, f64)| canvas.min + pan + egui::vec2(x as f32, y as f32) * zoom;
    let near_line = |p: (f64, f64)| route.windows(2).map(|s| archforge_diagram::grid::distance(s[0], s[1], p)).fold(f64::INFINITY, f64::min);
    let (x0, x1) = route.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.0), b.max(p.0)));
    let (y0, y1) = route.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), p| (a.min(p.1), b.max(p.1)));
    assert!(near_line(((x0 + x1) / 2.0, (y0 + y1) / 2.0)) > 100.0, "the box's middle lies off the line");
    let middle = archforge_diagram::grid::middle_of(&route);
    assert!(near_line(middle) < 0.01, "halfway along lies on the line");
    let at = screen(middle);
    assert!((at - canvas.center()).length() < 2.0, "halfway along at the centre: {at:?} for {:?}", canvas.center());
    let stretch = route.windows(2).find(|s| archforge_diagram::grid::distance(s[0], s[1], middle) < 0.01).expect("the stretch it lies on");
    assert!(canvas.intersects(egui::Rect::from_two_pos(screen(stretch[0]), screen(stretch[1]))), "the stretch it lies on in view");
    assert_eq!(selected(&h).as_deref(), Some(job.as_str()), "selected");
}

/// The search goes to a link object on the open diagram first: there its line, the tab kept, though
/// another diagram, Pets, has its card. From a diagram that draws neither, its card on Pets before its
/// line on the first, Pets opening (AR-946).
#[test]
fn the_search_goes_to_a_line_on_the_open_diagram_before_a_card_on_another() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.object.rename", json!({ "object": job, "name": "bond" }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    let diagram = |h: &mut Harness<'static, Shell>, name: &str| {
        let kind = archforge_uml::STRUCTURE_DIAGRAM;
        run(h, "diagram.add", json!({ "kind": kind, "type": archforge_uml::OBJECT_DIAGRAM_TYPE, "element": ids["package"], "name": name }))
    };
    let pets = diagram(&mut h, "Pets");
    let card = run(&mut h, "diagram.place", json!({ "diagram": pets, "element": job, "x": 100, "y": 100 }));
    let neither = diagram(&mut h, "Neither");
    let id = |s: &str| archforge_mof::Uuid::parse(s).unwrap();
    let search_from = |h: &mut Harness<'static, Shell>, open: &str| {
        archforge_ui_egui::canvas::open(h.state_mut(), id(open));
        h.run();
        h.state_mut().canvas.pan = egui::vec2(-3000.0, -3000.0);
        h.run();
        archforge_ui_egui::testing::open_home_search(h.state_mut(), "bond");
        h.run();
        key(h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        assert!(!h.state().home_search.open, "the search went to it");
        h.state().canvas.active
    };
    let centred = |h: &Harness<'static, Shell>, figure: &str| {
        assert!(h.state().widgets().iter().any(|w| w.id == figure), "{figure} brought into sight");
        let (at, centre) = (centre_point(h, figure), rect_of(h, "workspace.canvas").center());
        assert!((at - centre).length() < 2.0, "{figure} at the centre: {at:?} for {centre:?}");
    };
    assert_eq!(search_from(&mut h, &ids["diagram"]), Some(id(&ids["diagram"])), "the open diagram's line, its tab kept");
    centred(&h, &format!("workspace.canvas.edge.{edge}"));
    assert_eq!(search_from(&mut h, &neither), Some(id(&pets)), "from a diagram drawing neither, its card on Pets");
    centred(&h, &format!("workspace.canvas.node.{card}"));
    assert_eq!(selected(&h).as_deref(), Some(job.as_str()), "selected");
}

/// A link object dropped from Models onto a diagram that has a line of it, which a merge left at jim's
/// card at the end that names don, and no card of it: its node takes the height of its own rows alone,
/// and the canvas draws the card taller by that end's row, which it lists while the line does not say
/// it, so that once the line is mended the card is at its own height (AR-946).
#[test]
fn a_link_object_dropped_beside_its_stale_line_keeps_its_own_height() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.slot.set", json!({ "object": job, "feature": "since", "values": ["2020"] }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    merged(&mut h, &ids, |st, by_id| {
        st.set(by_id(st, &edge), archforge_diagram::edge::SOURCE, archforge_mof::Value::Ref(by_id(st, &ids["card:jim"]))).unwrap();
    });
    let before = cards_and_lines(&h);
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [job] })).unwrap();
    h.state_mut().explorer.focused = true;
    h.run();
    let row = rect_of(&h, &format!("workspace.explorer.row.{job}")).center();
    let empty = rect_of(&h, "workspace.canvas").left_top() + egui::vec2(900.0, 160.0);
    drag(&mut h, row, empty);
    assert_eq!((notice(&h), cards_and_lines(&h)), (None, [before[0] + 1, before[1]]), "its card, beside the line it has");
    let st = h.state().session.as_ref().unwrap().doc();
    let of = |s: &str| st.by_uuid(archforge_mof::Uuid::parse(s).unwrap()).unwrap();
    let (l, d) = (of(&job), of(&ids["diagram"]));
    let own = archforge_uml::figures::own_card(st, l, d).unwrap();
    let rows: Vec<&str> = own.compartments.iter().flatten().map(|r| r.text.as_str()).collect();
    assert_eq!(rows, ["since = 2020"], "its own rows");
    let back = archforge_uml::figures::rows_given_back(st, l, d);
    assert!(back > 0.0, "the line gives the end's row back");
    let node = node_of(&h, archforge_mof::Uuid::parse(&job).unwrap());
    let stored = archforge_diagram::grid::bounds_of(st, of(&node)).height;
    assert_eq!(stored, f64::from(own.height()), "its node as tall as its own rows");
    let drawn = rect_of(&h, &format!("workspace.canvas.node.{node}")).height();
    assert!((drawn - (own.height() + back)).abs() < 1.0, "drawn {drawn} with the end's row past its node");
}

/// The row of `id` in Models dragged onto an empty place of the canvas.
fn from_models(h: &mut Harness<'static, Shell>, id: &str) {
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [id] })).unwrap();
    h.state_mut().explorer.focused = true;
    h.run();
    let row = rect_of(h, &format!("workspace.explorer.row.{id}")).center();
    let empty = rect_of(h, "workspace.canvas").left_top() + egui::vec2(900.0, 160.0);
    drag(h, row, empty);
}

/// rex's card nested in a package's card, Kennel: rex dragged from Models onto the diagram is said to
/// be on it already, and a link object of don and rex dragged from Models brings its card and its
/// line, which joins don's card to rex's nested one (AR-946).
#[test]
fn a_link_object_dragged_from_models_draws_its_line_to_an_end_nested_in_a_package() {
    let (mut h, ids) = family(ThemeKind::Light);
    let kennel = run(&mut h, "uml.package.add", json!({ "name": "Kennel", "parent": ids["package"] }));
    run(&mut h, "diagram.unplace", json!({ "nodes": [ids["card:rex"]] }));
    let holder =
        run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": kennel, "x": 300, "y": 380, "width": 320, "height": 220 }));
    let rex = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": ids["rex"], "x": 320, "y": 430, "parent": holder }));
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    let before = cards_and_lines(&h);
    from_models(&mut h, &ids["rex"]);
    assert_eq!((notice(&h).as_deref(), cards_and_lines(&h)), (Some("Already on this diagram"), before), "rex is on it, nested");
    h.state_mut().canvas.notice = None;
    from_models(&mut h, &job);
    assert_eq!((notice(&h), cards_and_lines(&h)), (None, [before[0] + 1, before[1] + 1]), "its card and its line");
    let st = h.state().session.as_ref().unwrap().doc();
    let line = st.by_uuid(archforge_mof::Uuid::parse(&edge_on(&h, &job, &ids["diagram"])).unwrap()).unwrap();
    let joins = |side| st.uuid(st.get(line, side).unwrap().as_ref().unwrap()).unwrap().to_string();
    let ends = [joins(archforge_diagram::edge::SOURCE), joins(archforge_diagram::edge::TARGET)];
    assert_eq!(ends, [ids["card:don"].clone(), rex], "from don's card to rex's nested one");
}

/// bond, a link object no diagram has a card of, its one line on the open diagram moved by a merge to
/// rex's card on another, Pets, so that the canvas cannot draw it: the search brings its first end's
/// card, don's, to the centre, as for a link, and selects it (AR-946).
#[test]
fn a_link_object_whose_one_line_cannot_be_drawn_is_found_at_its_first_ends_card() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.object.rename", json!({ "object": job, "name": "bond" }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let pets =
        run(&mut h, "diagram.add", json!({ "kind": kind, "type": archforge_uml::OBJECT_DIAGRAM_TYPE, "element": ids["package"], "name": "Pets" }));
    let elsewhere = run(&mut h, "diagram.place", json!({ "diagram": pets, "element": ids["rex"], "x": 100, "y": 100 }));
    merged(&mut h, &ids, |st, by_id| {
        st.set(by_id(st, &edge), archforge_diagram::edge::TARGET, archforge_mof::Value::Ref(by_id(st, &elsewhere))).unwrap();
    });
    h.state_mut().canvas.pan = egui::vec2(-3000.0, -3000.0);
    h.run();
    let don = format!("workspace.canvas.node.{}", ids["card:don"]);
    assert!(!h.state().widgets().iter().any(|w| w.id == don), "don's card out of sight");
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "bond");
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert!(!h.state().home_search.open, "the search went to it");
    assert_eq!(h.state().canvas.active, archforge_mof::Uuid::parse(&ids["diagram"]), "the open diagram kept");
    assert!(h.state().widgets().iter().any(|w| w.id == don), "don's card brought into sight");
    let (at, centre) = (rect_of(&h, &don).center(), rect_of(&h, "workspace.canvas").center());
    assert!((at - centre).length() < 2.0, "don's card at the centre: {at:?} for {centre:?}");
    assert_eq!(selected(&h).as_deref(), Some(job.as_str()), "selected");
}

/// bond, a link object whose card Pets shows, its line on the open diagram left by a merge at another
/// line, which the canvas does not draw: the search passes that line for the card on Pets, which
/// opens with the card at the centre (AR-946).
#[test]
fn the_search_passes_a_line_the_canvas_cannot_draw_for_a_card_on_another_diagram() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.object.rename", json!({ "object": job, "name": "bond" }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    let knows = associate(&mut h, &ids, "knows", ["Person", "Person"], ["friend", "pal"]);
    let pair = run(&mut h, "uml.link.add", json!({ "association": knows, "ends": [ids["don"], ids["jim"]] }));
    let other =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": pair, "source": ids["card:don"], "target": ids["card:jim"] }));
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let pets =
        run(&mut h, "diagram.add", json!({ "kind": kind, "type": archforge_uml::OBJECT_DIAGRAM_TYPE, "element": ids["package"], "name": "Pets" }));
    let card = run(&mut h, "diagram.place", json!({ "diagram": pets, "element": job, "x": 100, "y": 100 }));
    merged(&mut h, &ids, |st, by_id| {
        st.set(by_id(st, &edge), archforge_diagram::edge::TARGET, archforge_mof::Value::Ref(by_id(st, &other))).unwrap();
    });
    h.state_mut().canvas.pan = egui::vec2(-3000.0, -3000.0);
    h.run();
    archforge_ui_egui::testing::open_home_search(h.state_mut(), "bond");
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert!(!h.state().home_search.open, "the search went to it");
    assert_eq!(h.state().canvas.active, archforge_mof::Uuid::parse(&pets), "Pets opened for its card");
    let figure = format!("workspace.canvas.node.{card}");
    assert!(h.state().widgets().iter().any(|w| w.id == figure), "its card brought into sight");
    let (at, centre) = (rect_of(&h, &figure).center(), rect_of(&h, "workspace.canvas").center());
    assert!((at - centre).length() < 2.0, "its card at the centre: {at:?} for {centre:?}");
    assert_eq!(selected(&h).as_deref(), Some(job.as_str()), "selected");
}

/// bond, a link object no diagram draws, and a plain link of walks, both from don, whose card no
/// diagram has, to rex, whose card the open diagram has: the search brings rex's card to the centre
/// for each, the first end whose object a diagram shows, and selects the link (AR-946).
#[test]
fn the_search_goes_to_the_first_end_a_diagram_shows_of_a_link_drawn_nowhere() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "uml.object.rename", json!({ "object": job, "name": "bond" }));
    let walks = associate(&mut h, &ids, "walks", ["Person", "Dog"], ["keeper", "ward"]);
    let walk = run(&mut h, "uml.link.add", json!({ "association": walks, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "diagram.unplace", json!({ "nodes": [ids["card:don"]] }));
    let rex = format!("workspace.canvas.node.{}", ids["card:rex"]);
    for (query, link) in [("bond", &job), ("keeper", &walk)] {
        h.state_mut().canvas.pan = egui::vec2(-3000.0, -3000.0);
        h.run();
        assert!(!h.state().widgets().iter().any(|w| w.id == rex), "{query}: rex's card out of sight");
        archforge_ui_egui::testing::open_home_search(h.state_mut(), query);
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        assert!(!h.state().home_search.open, "{query}: the search went to it");
        assert!(h.state().widgets().iter().any(|w| w.id == rex), "{query}: rex's card brought into sight");
        let (at, centre) = (rect_of(&h, &rex).center(), rect_of(&h, "workspace.canvas").center());
        assert!((at - centre).length() < 2.0, "{query}: rex's card at the centre: {at:?} for {centre:?}");
        assert_eq!(selected(&h).as_deref(), Some(link.as_str()), "{query}: the link selected");
    }
}

/// A link object selected shows its line's end handles only where the open diagram draws its line:
/// none while the diagram has its card alone, and once its line is drawn there, one at each end of
/// the route the canvas drew it along, at don's card and at rex's (AR-946).
#[test]
fn a_link_object_selected_shows_line_handles_only_where_its_line_is_drawn() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = ownership(&mut h, &ids);
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": job, "x": 900, "y": 120 }));
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [job] })).unwrap();
    h.run();
    let handles = |h: &Harness<'static, Shell>| {
        let ids = ["workspace.canvas.line-end.source", "workspace.canvas.line-end.target"];
        ids.map(|id| h.state().widgets().iter().find(|w| w.id == id).map(|_| rect_of(h, id).center()))
    };
    assert_eq!(handles(&h), [None, None], "its card alone: no line, no handles");
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:rex"] }));
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [job] })).unwrap();
    h.run();
    let [Some(source), Some(target)] = handles(&h) else { panic!("its line drawn: both handles, {:?}", handles(&h)) };
    let line = rect_of(&h, &format!("workspace.canvas.edge.{edge}")).expand(8.0);
    assert!(line.contains(source) && line.contains(target), "on the route drawn, {line:?}: {source:?}, {target:?}");
    let card = |key: &str| rect_of(&h, &format!("workspace.canvas.node.{}", ids[key]));
    let near = |at: egui::Pos2, key: &str| card(key).expand(16.0).contains(at);
    assert!(near(source, "card:don") && near(target, "card:rex"), "at don's card and at rex's: {source:?}, {target:?}");
}

/// A link object's line between two close cards keeps its title clear of them: side by side, a long
/// association class name is cut to the room between them, as a card's title is cut to its card; beside
/// an upright stretch that passes close to a card, to the room left of that card.
#[test]
fn a_link_objects_title_keeps_clear_of_close_cards() {
    let (mut h, ids) = family(ThemeKind::Light);
    let name = "GuardianshipRegisteredWithTheCityCouncil";
    let a = run(&mut h, "uml.association-class.add", json!({ "name": name, "from": ids["Person"], "to": ids["Person"] }));
    run(&mut h, "uml.association.set-end", json!({ "association": a, "end": 1, "role": "ward" }));
    let job = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["jim"]] }));
    let node = |h: &Harness<'static, Shell>, card: &str| rect_of(h, &format!("workspace.canvas.node.{}", ids[card]));
    let gap = node(&h, "card:jim").left() - node(&h, "card:don").right();
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:jim"]], "dx": 90.0 - gap, "dy": 0 }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:jim"] }));
    h.run();
    let (don, jim, title) = (node(&h, "card:don"), node(&h, "card:jim"), rect_of(&h, &format!("workspace.canvas.edge.{edge}.title")));
    assert!((jim.left() - don.right() - 90.0).abs() < 1.0, "close: {don:?} {jim:?}");
    assert!(title.width() > 0.0 && don.right() < title.left() && title.right() < jim.left(), "{title:?} between {don:?} and {jim:?}");
    // The galley keeps the whole name as its text and paints it cut.
    let (_, painted) = text_boxes(&h).into_iter().find(|(t, _)| *t == format!(": {name}")).expect("the title");
    assert!(don.right() < painted.left() && painted.right() < jim.left(), "cut: {painted:?}");
    // Below and right of don, jim is joined by a line down from don's foot and across to jim's side, its
    // middle on the upright stretch, level with jim and 80 points left of it.
    run(&mut h, "diagram.disconnect", json!({ "edge": edge }));
    let origin = don.min - egui::vec2(60.0, 120.0);
    let (across, level) = (don.center().x + 80.0, don.bottom() + 120.0);
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:jim"]], "dx": across - jim.left(), "dy": level - jim.center().y }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": job, "source": ids["card:don"], "target": ids["card:jim"] }));
    let bend = egui::pos2(don.center().x, level) - origin;
    run(&mut h, "diagram.route", json!({ "edge": edge, "points": [{ "x": bend.x, "y": bend.y }] }));
    h.run();
    let jim = node(&h, "card:jim");
    let title = rect_of(&h, &format!("workspace.canvas.edge.{edge}.title"));
    assert!(title.left() > don.center().x && (jim.top()..jim.bottom()).contains(&title.center().y), "beside the upright stretch: {title:?}");
    assert!(!title.intersects(don) && title.right() < jim.left(), "{title:?} clear of {don:?} and {jim:?}");
}

/// A link's name, which the diagram writes while a slot's path joins its two objects (AR-951), keeps
/// clear of close cards as a link object's title does: a long association name is cut to the room
/// between them.
#[test]
fn a_links_name_beside_a_path_keeps_clear_of_close_cards() {
    let (mut h, ids) = family(ThemeKind::Light);
    let name = "GuardianshipRegisteredWithTheCityCouncil";
    let a = run(&mut h, "uml.association.add", json!({ "from": ids["Person"], "to": ids["Person"], "name": name }));
    run(&mut h, "uml.attribute.add", json!({ "class": ids["Person"], "name": "guardian", "type": ids["Person"] }));
    run(&mut h, "uml.slot.set", json!({ "object": ids["don"], "feature": "guardian", "values": [ids["jim"]] }));
    let link = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["jim"]] }));
    let node = |h: &Harness<'static, Shell>, card: &str| rect_of(h, &format!("workspace.canvas.node.{}", ids[card]));
    let gap = node(&h, "card:jim").left() - node(&h, "card:don").right();
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:jim"]], "dx": 90.0 - gap, "dy": 0 }));
    let edge =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": link, "source": ids["card:don"], "target": ids["card:jim"] }));
    h.run();
    let key = format!("workspace.canvas.edge.{edge}.title");
    assert!(!h.state().widgets().iter().any(|w| w.id == key), "no end adorned and no path: no name");
    run(&mut h, "uml.slot.show-path", json!({ "diagram": ids["diagram"], "object": ids["don"], "feature": "guardian", "show": true }));
    h.run();
    let (don, jim, title) = (node(&h, "card:don"), node(&h, "card:jim"), rect_of(&h, &key));
    assert!((jim.left() - don.right() - 90.0).abs() < 1.0, "close: {don:?} {jim:?}");
    assert!(title.width() > 0.0 && don.right() < title.left() && title.right() < jim.left(), "{title:?} between {don:?} and {jim:?}");
    let (_, painted) = text_boxes(&h).into_iter().find(|(t, _)| *t == format!(": {name}")).expect("the link's name");
    assert!(don.right() < painted.left() && painted.right() < jim.left(), "cut: {painted:?}");
}

/// The project opened again from its rows as `edit` leaves them, as a merge or a file may, with its
/// diagram open as [`family`] opens it; `edit` given the store and a lookup of an element by id. Each
/// opens at a path of its own, as the window adopts a project once per path.
pub(super) fn merged(
    h: &mut Harness<'static, Shell>,
    ids: &Ids,
    edit: impl FnOnce(&mut archforge_mof::Store, &dyn Fn(&archforge_mof::Store, &str) -> archforge_mof::Obj),
) {
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let next = || archforge_mof::Uuid::v7(1_761_670_850_000 + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed), [7; 10]);
    let mut st = archforge_notations::NOTATIONS.store(Box::new(next)).unwrap();
    archforge_mof::rows::restore(&mut st, &rows_now(h), &tables, &junctions).unwrap();
    edit(&mut st, &|st, id| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap());
    let rows = archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap();
    static OPENED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let path = format!("/tmp/Merged-{}.archforge", OPENED.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    h.state_mut().open_project(archforge_ui_egui::Opened {
        name: "Family".into(),
        path: path.into(),
        model: Some(std::sync::Arc::new(rows)),
        ..Default::default()
    });
    h.run();
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&ids["diagram"]).unwrap());
    h.run();
    let canvas = &mut h.state_mut().canvas;
    (canvas.zoom, canvas.pan, canvas.fit_pending) = (1.0, egui::vec2(0.0, 40.0), false);
    h.run();
}

/// A link object's card whose end its line does not show there, as a merge leaves it when one side
/// moved the end and the other drew the line to the old object, is drawn tall enough for the row it
/// lists for that end, though its node keeps the height it had while the line said the end; an
/// object's card shortened by hand keeps the height it was given.
#[test]
fn a_link_objects_card_holds_the_end_row_its_line_gives_back() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = run(&mut h, "uml.association-class.add", json!({ "name": "Walk", "from": ids["Person"], "to": ids["Dog"] }));
    for (end, role) in [(0, "walker"), (1, "pet")] {
        run(&mut h, "uml.association.set-end", json!({ "association": a, "end": end, "role": role }));
    }
    let walk = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": walk, "source": ids["card:don"], "target": ids["card:rex"] }));
    let card = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 700, "y": 400 }));
    run(&mut h, "uml.attribute.add", json!({ "class": ids["Person"], "name": "nickname", "type": "String" }));
    run(&mut h, "uml.slot.set", json!({ "object": ids["jim"], "feature": "nickname", "values": ["Jimbo"] }));
    h.run();
    let node = |h: &Harness<'static, Shell>, n: &str| rect_of(h, &format!("workspace.canvas.node.{n}"));
    let (before, tall) = (node(&h, &card), node(&h, &ids["card:jim"]));
    run(&mut h, "diagram.resize", json!({ "node": ids["card:jim"], "width": tall.width(), "height": tall.height() - 20.0 }));
    merged(&mut h, &ids, |st, by_id| {
        let (l, jim) = (by_id(st, &walk), by_id(st, &ids["jim"]));
        let walker = archforge_uml::nary::ends(st, by_id(st, &a))[0];
        let held = archforge_uml::objects::slots(st, l)
            .into_iter()
            .find(|s| st.get(*s, archforge_uml::slot::DEFINING_FEATURE).unwrap().as_ref() == Some(walker))
            .unwrap();
        let value = st.list(held, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, archforge_uml::instance_value::INSTANCE, archforge_mof::Value::Ref(jim)).unwrap();
    });
    let st = h.state().session.as_ref().unwrap().doc();
    let stored = |n: &str| archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(n).unwrap()).unwrap()).height as f32;
    assert!((stored(&card) - before.height()).abs() < 1.0, "its node keeps its height: {} against {before:?}", stored(&card));
    let drawn = node(&h, &card);
    let row = text_boxes(&h).into_iter().find(|(t, r)| t.contains("jim") && (drawn.left()..drawn.right()).contains(&r.center().x));
    assert!(
        row.as_ref().is_some_and(|(_, r)| drawn.contains_rect(*r)),
        "the walker's row {row:?} in its card {drawn:?}, its node {} high",
        stored(&card)
    );
    assert!((node(&h, &ids["card:jim"]).height() - stored(&ids["card:jim"])).abs() < 1.0, "jim's card keeps the height given it");
    assert!(stored(&ids["card:jim"]) < tall.height(), "shortened by hand");
}

/// A link object's line that a merge left at jim's card, where its end names don, goes back to don's
/// card when that end of it is dragged onto don's card, in one step; dropped there again, it changes
/// nothing (AR-946).
#[test]
fn a_stale_links_end_dragged_onto_its_own_objects_card_goes_back() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = run(&mut h, "uml.association-class.add", json!({ "name": "Walk", "from": ids["Person"], "to": ids["Dog"] }));
    let walk = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["rex"]] }));
    let p = json!({ "diagram": ids["diagram"], "element": walk, "source": ids["card:don"], "target": ids["card:rex"] });
    let line = run(&mut h, "diagram.connect", p);
    run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 700, "y": 400 }));
    merged(&mut h, &ids, |st, by_id| {
        st.set(by_id(st, &line), archforge_diagram::edge::SOURCE, archforge_mof::Value::Ref(by_id(st, &ids["card:jim"]))).unwrap();
    });
    let source = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        let e = st.by_uuid(archforge_mof::Uuid::parse(&line).unwrap()).unwrap();
        let card = st.get(e, archforge_diagram::edge::SOURCE).unwrap().as_ref().unwrap();
        st.uuid(card).unwrap().to_string()
    };
    assert_eq!(source(&h), ids["card:jim"], "a merge left it at jim's card");
    for changes in [true, false] {
        h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [walk] })).unwrap();
        h.run();
        let revision = h.state().session.as_ref().unwrap().revision();
        let (handle, don) = (rect_of(&h, "workspace.canvas.line-end.source").center(), card(&h, &ids, "card:don"));
        drag(&mut h, handle, don);
        assert_eq!(source(&h), ids["card:don"], "back at don's card; notice {:?}", notice(&h));
        let now = h.state().session.as_ref().unwrap().revision();
        assert_eq!(now != revision, changes, "changed the model");
        if changes {
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
            h.run();
            assert_eq!(source(&h), ids["card:jim"], "one step");
            h.state_mut().session.as_mut().unwrap().redo().unwrap();
            h.run();
        }
    }
}

/// A link object's card drawn taller than its node, for the end row its line gives back, is tied to
/// its line from where it is drawn: with the card above the line, the tie leaves the card's drawn foot,
/// not its node's foot inside it (AR-946).
#[test]
fn a_link_objects_tie_leaves_its_card_where_it_is_drawn() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = run(&mut h, "uml.association-class.add", json!({ "name": "Friendship", "from": ids["Person"], "to": ids["Person"] }));
    for (end, role) in [(0, "friend"), (1, "mate")] {
        run(&mut h, "uml.association.set-end", json!({ "association": a, "end": end, "role": role }));
    }
    let pals = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["jim"]] }));
    let line =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": pals, "source": ids["card:don"], "target": ids["card:jim"] }));
    let card = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": pals, "x": 300, "y": 0 }));
    merged(&mut h, &ids, |st, by_id| {
        let (l, jim) = (by_id(st, &pals), by_id(st, &ids["jim"]));
        let friend = archforge_uml::nary::ends(st, by_id(st, &a))[0];
        let held = archforge_uml::objects::slots(st, l)
            .into_iter()
            .find(|s| st.get(*s, archforge_uml::slot::DEFINING_FEATURE).unwrap().as_ref() == Some(friend))
            .unwrap();
        let value = st.list(held, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, archforge_uml::instance_value::INSTANCE, archforge_mof::Value::Ref(jim)).unwrap();
    });
    let st = h.state().session.as_ref().unwrap().doc();
    let stored = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap()).height as f32;
    let (drawn, tie) = (rect_of(&h, &format!("workspace.canvas.node.{card}")), rect_of(&h, &format!("workspace.canvas.edge.{line}.tie")));
    assert!(drawn.height() > stored + 1.0, "drawn {drawn:?} taller than its node, {stored} high");
    assert!((tie.top() - drawn.bottom()).abs() < 1.0, "the tie {tie:?} leaves the card's drawn foot, {drawn:?}");
}

/// A link object's title on its line keeps clear of an end card drawn taller than its node: the line
/// from the card of the link object pals, drawn taller for the end row its stale line gives back, runs
/// down and across to rex, and the title above the level stretch, beside that card's grown foot, is cut
/// to the room the card leaves it (AR-946).
#[test]
fn a_link_objects_title_keeps_clear_of_an_end_card_drawn_taller() {
    let (mut h, ids) = family(ThemeKind::Light);
    let f = run(&mut h, "uml.association-class.add", json!({ "name": "Friendship", "from": ids["Person"], "to": ids["Person"] }));
    for (end, role) in [(0, "friend"), (1, "mate")] {
        run(&mut h, "uml.association.set-end", json!({ "association": f, "end": end, "role": role }));
    }
    let pals = run(&mut h, "uml.link.add", json!({ "association": f, "ends": [ids["don"], ids["jim"]] }));
    run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": pals, "source": ids["card:don"], "target": ids["card:jim"] }));
    let card = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": pals, "x": 100, "y": 560 }));
    let name = "WalkedTogetherOnSundayAfternoons";
    let g = run(&mut h, "uml.association-class.add", json!({ "name": name, "from": f, "to": ids["Dog"] }));
    run(&mut h, "uml.association.set-end", json!({ "association": g, "end": 1, "role": "dog" }));
    let walk = run(&mut h, "uml.link.add", json!({ "association": g, "ends": [pals, ids["rex"]] }));
    let line = run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": walk, "source": card, "target": ids["card:rex"] }));
    merged(&mut h, &ids, |st, by_id| {
        let (l, jim) = (by_id(st, &pals), by_id(st, &ids["jim"]));
        let friend = archforge_uml::nary::ends(st, by_id(st, &f))[0];
        let held = archforge_uml::objects::slots(st, l)
            .into_iter()
            .find(|s| st.get(*s, archforge_uml::slot::DEFINING_FEATURE).unwrap().as_ref() == Some(friend))
            .unwrap();
        let value = st.list(held, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, archforge_uml::instance_value::INSTANCE, archforge_mof::Value::Ref(jim)).unwrap();
    });
    let node = |h: &Harness<'static, Shell>, n: &str| rect_of(h, &format!("workspace.canvas.node.{n}"));
    // Far from the card, the whole title, to measure its height.
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:rex"]], "dx": 500, "dy": 200 }));
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let stored = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap()).height as f32;
    let (drawn, high) = (node(&h, &card), rect_of(&h, &format!("workspace.canvas.edge.{line}.title")).height());
    let (foot, grown) = (drawn.top() + stored, drawn.bottom() - drawn.top() - stored);
    assert!(grown > 4.0, "drawn {drawn:?} taller than its node, {stored} high");
    // The level stretch so low that the title above it is level with the grown foot alone.
    let level = foot + 12.0 + high + grown / 2.0;
    let down = level - foot;
    let across = drawn.width() + 60.0 + down;
    let rex = node(&h, &ids["card:rex"]);
    let origin = node(&h, &ids["card:don"]).min - egui::vec2(60.0, 120.0);
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:rex"]], "dx": drawn.center().x + across - rex.left(), "dy": level - rex.center().y }));
    let bend = egui::pos2(drawn.center().x, level) - origin;
    run(&mut h, "diagram.route", json!({ "edge": line, "points": [{ "x": bend.x, "y": bend.y }] }));
    h.run();
    let (drawn, title) = (node(&h, &card), rect_of(&h, &format!("workspace.canvas.edge.{line}.title")));
    assert!(title.width() > 0.0 && title.left() > drawn.center().x && title.bottom() < level, "above the level stretch: {title:?}");
    assert!(!title.intersects(drawn), "{title:?} clear of the card as drawn, {drawn:?}");
}

/// A link object's card nested in a package's card and drawn past the package's foot, for the end
/// row its stale line gives back, is met where it lies outside the package: a marquee over that strip
/// alone selects it, and a note's link let go on the strip ends at it (AR-946). Within the package,
/// the package is met, as before.
#[test]
fn a_nested_card_drawn_past_its_package_is_met_where_it_lies_outside_it() {
    let (mut h, ids) = family(ThemeKind::Light);
    let f = run(&mut h, "uml.association-class.add", json!({ "name": "Friendship", "from": ids["Person"], "to": ids["Person"] }));
    for (end, role) in [(0, "friend"), (1, "mate")] {
        run(&mut h, "uml.association.set-end", json!({ "association": f, "end": end, "role": role }));
    }
    let pals = run(&mut h, "uml.link.add", json!({ "association": f, "ends": [ids["don"], ids["jim"]] }));
    run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": pals, "source": ids["card:don"], "target": ids["card:jim"] }));
    let yard = run(&mut h, "uml.package.add", json!({ "name": "Yard", "parent": ids["package"] }));
    let frame = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": yard, "x": 820, "y": 120, "width": 360, "height": 420 }));
    let nested = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": pals, "x": 860, "y": 220, "parent": frame }));
    // The package's foot at the card's node's foot.
    let st = h.state().session.as_ref().unwrap().doc();
    let bounds = |id: &str| archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap());
    let (at, node) = (bounds(&frame), bounds(&nested));
    run(&mut h, "diagram.resize", json!({ "node": frame, "width": at.width, "height": node.y + node.height - at.y }));
    let note = run(&mut h, "diagram.note", json!({ "diagram": ids["diagram"], "text": "Sundays", "x": 60, "y": 560 }));
    merged(&mut h, &ids, |st, by_id| {
        let (l, jim) = (by_id(st, &pals), by_id(st, &ids["jim"]));
        let friend = archforge_uml::nary::ends(st, by_id(st, &f))[0];
        let held = archforge_uml::objects::slots(st, l)
            .into_iter()
            .find(|s| st.get(*s, archforge_uml::slot::DEFINING_FEATURE).unwrap().as_ref() == Some(friend))
            .unwrap();
        let value = st.list(held, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, archforge_uml::instance_value::INSTANCE, archforge_mof::Value::Ref(jim)).unwrap();
    });
    // The middle of the strip the card is drawn past its package's foot, on screen as drawn now.
    let strip = |h: &Harness<'static, Shell>| {
        let (package, drawn) = (rect_of(h, &format!("workspace.canvas.node.{frame}")), rect_of(h, &format!("workspace.canvas.node.{nested}")));
        assert!(drawn.bottom() > package.bottom() + 4.0 && drawn.top() > package.top(), "{drawn:?} drawn past the foot of {package:?}");
        (package, drawn, egui::pos2(drawn.center().x, (package.bottom() + drawn.bottom()) / 2.0))
    };
    // A note's link let go on the strip.
    press(&mut h, "workspace.tools.link");
    let (from, (_, _, at)) = (rect_of(&h, &format!("workspace.canvas.node.{note}")).center(), strip(&h));
    drag(&mut h, from, at);
    let st = h.state().session.as_ref().unwrap().doc();
    let by = |id: &str| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    let linked: Vec<_> = st
        .referrers(by(&note))
        .into_iter()
        .filter(|(_, prop)| *prop == archforge_diagram::edge::SOURCE)
        .filter_map(|(e, _)| st.get(e, archforge_diagram::edge::TARGET).ok()?.as_ref())
        .collect();
    assert_eq!(linked, [by(&nested)], "the note's link ends at the card");
    let selected = |h: &Harness<'static, Shell>| {
        let s = h.state().session.as_ref().unwrap();
        s.view().selection.iter().map(|o| s.doc().uuid(*o).unwrap().to_string()).collect::<Vec<_>>()
    };
    for (into, selects, said) in
        [(false, &pals, "the marquee over the strip selects the card"), (true, &yard, "a marquee into the package selects it")]
    {
        let (package, drawn, at) = strip(&h);
        let y = if into { package.bottom() - 2.0 } else { package.bottom() + 2.0 };
        drag(&mut h, egui::pos2(drawn.left() - 30.0, y), at);
        assert_eq!(selected(&h), std::slice::from_ref(selects), "{said}");
    }
}

/// A slot's path a merge left at another card than its value names, jim's in place of rex's, is kept
/// but neither drawn nor hit, so no line says `pet` where don's card lists `pet = rex`; a click where
/// it runs selects no path, and Delete with it or its value selected changes nothing. `uml.slot.show-path` runs it to rex's card again, its id kept, and it is
/// drawn.
#[test]
fn a_path_left_at_another_card_is_neither_drawn_nor_hit_until_it_is_mended() {
    let (mut h, ids) = family(ThemeKind::Light);
    run(&mut h, "uml.attribute.add", json!({ "class": ids["Person"], "name": "pet", "type": ids["Dog"] }));
    run(&mut h, "uml.slot.set", json!({ "object": ids["don"], "feature": "pet", "values": [ids["rex"]] }));
    let show = json!({ "diagram": ids["diagram"], "object": ids["don"], "feature": "pet", "show": true });
    let out = h.state_mut().session.as_mut().unwrap().execute("uml.slot.show-path", &show).unwrap();
    let path = out.value["paths"][0].as_str().unwrap().to_string();
    h.run();
    let edge = format!("workspace.canvas.edge.{path}");
    let drawn = |h: &Harness<'static, Shell>| {
        let texts = texts_in(h, rect_of(h, "workspace.canvas"));
        (h.state().widgets().iter().any(|w| w.id == edge), texts.iter().any(|(t, _)| t == "pet"), texts.iter().any(|(t, _)| t == "pet = rex"))
    };
    assert_eq!(drawn(&h), (true, true, false), "drawn to rex, its name at rex, no row");
    merged(&mut h, &ids, |st, by_id| {
        st.set(by_id(st, &path), archforge_diagram::edge::TARGET, archforge_mof::Value::Ref(by_id(st, &ids["card:jim"]))).unwrap()
    });
    assert_eq!(drawn(&h), (false, false, true), "left at jim's card: not drawn, the row says the value");
    let (at, value) = {
        let s = h.state();
        let st = s.session.as_ref().unwrap().doc();
        let e = st.by_uuid(archforge_mof::Uuid::parse(&path).unwrap()).unwrap();
        let line = archforge_diagram::Grid::build(st, st.by_uuid(s.canvas.active.unwrap()).unwrap()).line(e).unwrap().to_vec();
        let (a, b) = (line[0], line[1]);
        let c = egui::vec2(((a.0 + b.0) / 2.0) as f32, ((a.1 + b.1) / 2.0) as f32);
        let value = st.get(e, archforge_diagram::edge::ELEMENT).unwrap().as_ref().unwrap();
        (rect_of(&h, "workspace.canvas").min + s.canvas.pan + c * s.canvas.zoom, value)
    };
    archforge_ui_egui::testing::click(&mut h, at);
    assert!(!h.state().session.as_ref().unwrap().view().selection.contains(&value), "a click where it runs selects no path");
    let value = h.state().session.as_ref().unwrap().doc().uuid(value).unwrap().to_string();
    let delete = |h: &mut Harness<'static, Shell>, id: &str| {
        h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [id] })).unwrap();
        h.run();
        let revision = h.state().session.as_ref().unwrap().revision();
        key(h, egui::Key::Delete, egui::Modifiers::NONE);
        (h.state().session.as_ref().unwrap().revision() - revision, notice(h))
    };
    for id in [&value, &path] {
        assert_eq!(delete(&mut h, id), (0, None), "Delete takes away no line that is not drawn, nor tries to delete the value");
    }
    run(&mut h, "uml.slot.show-path", show);
    h.run();
    assert_eq!(drawn(&h), (true, true, false), "run to rex again, its id kept");
    assert_eq!(delete(&mut h, &path), (1, None), "drawn, its line selected by its own id goes as its value's does");
    assert_eq!(drawn(&h), (false, false, true), "and its value stays");
}

/// What [`family`] makes with don's pet set to rex and drawn as a path, the same on a second diagram,
/// and a link between don and jim drawn on the first: the attribute's id, the value's and the link's
/// under `pet`, `value` and `link`.
fn with_a_path() -> (Harness<'static, Shell>, Ids) {
    let (mut h, mut ids) = family(ThemeKind::Light);
    let pet = run(&mut h, "uml.attribute.add", json!({ "class": ids["Person"], "name": "pet", "type": ids["Dog"] }));
    run(&mut h, "uml.slot.set", json!({ "object": ids["don"], "feature": "pet", "values": [ids["rex"]] }));
    let other = run(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": ids["package"], "name": "Other" }));
    for (o, x) in [("don", 0), ("rex", 400)] {
        run(&mut h, "diagram.place", json!({ "diagram": other, "element": ids[o], "x": x, "y": 0 }));
    }
    for d in [&ids["diagram"], &other] {
        run(&mut h, "uml.slot.show-path", json!({ "diagram": d, "object": ids["don"], "feature": "pet", "show": true }));
    }
    let a = associate(&mut h, &ids, "parenthood", ["Person", "Person"], ["", "son"]);
    let link = run(&mut h, "uml.link.add", json!({ "association": a, "ends": [ids["don"], ids["jim"]] }));
    let line = json!({ "diagram": ids["diagram"], "element": link, "source": ids["card:don"], "target": ids["card:jim"] });
    run(&mut h, "diagram.connect", line);
    let value = {
        let st = h.state().session.as_ref().unwrap().doc();
        let don = st.by_uuid(archforge_mof::Uuid::parse(&ids["don"]).unwrap()).unwrap();
        let slot = archforge_uml::objects::slots(st, don)[0];
        st.uuid(st.list(slot, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap()).unwrap().to_string()
    };
    ids.extend([("pet", pet), ("link", link), ("value", value), ("other", other)]);
    h.run();
    (h, ids)
}

/// Delete, Shift held or not, with the things named `selected` in `ids` selected, each press its own:
/// after each, whether the value is in the model, drawn on the first diagram and on the other, whether
/// the link is in the model, what is selected, the undo steps made and what the canvas or a dialog says.
#[allow(clippy::type_complexity, reason = "one row of a table of presses")]
fn deletes(selected: &[&'static str], shift: bool, presses: usize) -> Vec<([bool; 4], Vec<&'static str>, u64, Option<String>, bool)> {
    let (mut h, ids) = with_a_path();
    let chosen: Vec<&String> = selected.iter().filter(|key| **key != "undrawn").map(|key| &ids[key]).collect();
    if selected.contains(&"undrawn") {
        run(&mut h, "uml.slot.show-path", json!({ "diagram": ids["diagram"], "object": ids["don"], "feature": "pet", "show": false }));
    }
    let select = json!({ "ids": chosen });
    h.state_mut().session.as_mut().unwrap().execute("view.select", &select).unwrap();
    h.state_mut().canvas.focused = true;
    h.run();
    let press = |h: &mut Harness<'static, Shell>| {
        let was = h.state().session.as_ref().unwrap().revision();
        key(h, egui::Key::Delete, if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE });
        let session = h.state().session.as_ref().unwrap();
        let st = session.doc();
        let by_id = |id: &String| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap());
        let drawn = |d: &str| by_id(&ids["value"]).is_some_and(|v| archforge_uml::slot_paths::is_drawn(st, by_id(&ids[d]).unwrap(), v));
        let left = [by_id(&ids["value"]).is_some(), drawn("diagram"), drawn("other"), by_id(&ids["link"]).is_some()];
        let name = |o: &archforge_mof::Obj| ids.iter().find(|(_, id)| by_id(id) == Some(*o)).map_or("?", |(name, _)| *name);
        let dialog = h.state().explorer.delete.is_some();
        (left, session.view().selection.iter().map(name).collect(), session.revision() - was, notice(h), dialog)
    };
    (0..presses).map(|_| press(&mut h)).collect()
}

/// Delete takes the selected paths off the diagram, one undo step for them all, and the next press is
/// for what else is selected, which stays selected: a link goes from the model, as it does alone. With
/// nothing else, nothing is. With a card selected the card goes first, as ever, and the path by the next press. A value the diagram does not draw takes no
/// press: alone nothing happens, and a link beside it goes. Whatever is selected and Shift held or not,
/// the value stays in the model and another diagram's path on it.
#[test]
fn delete_takes_paths_off_and_goes_on_to_the_rest_of_the_selection() {
    let (kept, off, unlinked) = ([true, true, true, true], [true, false, true, true], [true, false, true, false]);
    for shift in [false, true] {
        assert_eq!(deletes(&["value"], shift, 1), [(off, vec![], 1, None, false)], "a path, shift {shift}");
        assert_eq!(deletes(&["value", "undrawn"], shift, 2), vec![(off, vec!["value"], 0, None, false); 2], "an undrawn value, shift {shift}");
    }
    for selected in [["value", "link"], ["link", "value"]] {
        let [first, second] = &deletes(&selected, false, 2)[..] else { panic!("two presses") };
        assert_eq!(*first, (off, vec!["link"], 1, None, false), "{selected:?}: the path off, the link still selected");
        assert_eq!((second.0, second.2, second.3.as_ref()), (unlinked, 1, None), "{selected:?}: and the next press removes the link");
        let undrawn = [selected[0], selected[1], "undrawn"];
        let [only] = &deletes(&undrawn, false, 1)[..] else { panic!("one press") };
        assert_eq!((only.0, only.2, only.3.as_ref()), (unlinked, 1, None), "{undrawn:?}: the link goes, the value stays");
    }
    let shifted = deletes(&["value", "link"], true, 2);
    assert_eq!(shifted[0], (off, vec!["link"], 1, None, false), "Shift held, the path off alone");
    assert_eq!(shifted[1], (off, vec!["link"], 0, None, false), "and the link is asked about nowhere, as with Shift alone");
    let [card, path] = &deletes(&["value", "jim"], false, 2)[..] else { panic!("two presses") };
    assert_eq!((card.0, card.2, card.3.as_ref()), (kept, 1, None), "jim's card first, the path still drawn");
    assert_eq!((path.0, path.1.as_slice(), path.2), (off, &["jim"][..], 1), "then the path");
    let [asked] = &deletes(&["value", "jim"], true, 1)[..] else { panic!("one press") };
    assert_eq!((asked.0, asked.2, asked.4), (kept, 0, true), "Shift held, the card's object asked about");
}

/// Delete in the menu of a generalization's line passes over a value drawn as a path that is selected too
/// (AR-992): the line goes, the value and its path stay. (The Delete key takes the path off first.)
#[test]
fn delete_in_a_lines_menu_passes_over_a_path() {
    for by_its_line in [false, true] {
        let (mut h, ids) = with_a_path();
        let [below, top] = [("Below", 700), ("Top", 400)].map(|(name, y)| {
            let class = run(&mut h, "uml.class.add", json!({ "package": ids["package"], "name": name }));
            let place = json!({ "diagram": ids["diagram"], "element": class, "x": 700, "y": y, "width": 160, "height": 60 });
            (run(&mut h, "diagram.place", place), class)
        });
        let g = run(&mut h, "uml.generalization.add", json!({ "specific": below.1, "general": top.1 }));
        let line = run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": g, "source": below.0, "target": top.0 }));
        let obj = |h: &Harness<'static, Shell>, id: &str| h.state().session.as_ref().unwrap().doc().by_uuid(archforge_mof::Uuid::parse(id).unwrap());
        let drawn = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            obj(h, &ids["value"]).is_some_and(|v| archforge_uml::slot_paths::is_drawn(st, obj(h, &ids["diagram"]).unwrap(), v))
        };
        let path = {
            let st = h.state().session.as_ref().unwrap().doc();
            let [d, v] = ["diagram", "value"].map(|name| obj(&h, &ids[name]).unwrap());
            st.uuid(archforge_diagram::commands::edges_showing(st, d, v)[0]).unwrap().to_string()
        };
        let select = json!({ "ids": [&g, if by_its_line { &path } else { &ids["value"] }] });
        h.state_mut().session.as_mut().unwrap().execute("view.select", &select).unwrap();
        h.run();
        let at = point_on_edge(&h, archforge_mof::Uuid::parse(&line).unwrap());
        right_click(&mut h, at);
        press(&mut h, "workspace.canvas.contextMenu.delete");
        assert_eq!((obj(&h, &g).is_some(), drawn(&h), notice(&h)), (false, true, None), "by its line: {by_its_line}");
        let said = h.state().canvas.toast.as_ref().map(|t| t.text.clone());
        assert_eq!(said.as_deref(), Some("Generalization removed"), "what went, and no more");
    }
}

/// Delete, Shift held or not, pressed three times or held so that the key repeats, with a path alone
/// selected, takes the path off in one undo step and does nothing more: nothing is selected for the next
/// press, so don's card and its other lines stay on the diagram, don stays in the model and no dialog asks
/// about him.
#[test]
fn delete_repeated_on_a_path_takes_the_path_alone() {
    for (shift, held) in [(false, false), (false, true), (true, false), (true, true)] {
        let (mut h, ids) = with_a_path();
        let said = format!("shift {shift}, held {held}");
        let modifiers = if shift { egui::Modifiers::SHIFT } else { egui::Modifiers::NONE };
        let on = |h: &Harness<'static, Shell>, id: &str| {
            let st = h.state().session.as_ref().unwrap().doc();
            st.by_uuid(archforge_mof::Uuid::parse(&ids[id]).unwrap()).is_some_and(|o| st.is_alive(o))
        };
        h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [ids["value"]] })).unwrap();
        h.state_mut().canvas.focused = true;
        h.run();
        let was = h.state().session.as_ref().unwrap().revision();
        for _ in 0..3 {
            if held {
                h.key_down_modifiers(modifiers, egui::Key::Delete);
                h.run();
            } else {
                key(&mut h, egui::Key::Delete, modifiers);
            }
            let session = h.state().session.as_ref().unwrap();
            let edges =
                archforge_diagram::views_of(session.doc(), session.doc().by_uuid(archforge_mof::Uuid::parse(&ids["value"]).unwrap()).unwrap()).1;
            assert_eq!((edges.len(), session.revision() - was), (1, 1), "{said}: the path gone, the other diagram's kept, one undo step");
            assert!(["card:don", "don", "link", "card:rex"].iter().all(|id| on(&h, id)), "{said}: the cards, don and his link stay");
            assert!(h.state().explorer.delete.is_none(), "{said}: no dialog");
            assert_eq!(notice(&h), None, "{said}");
        }
        assert!(h.state().session.as_ref().unwrap().view().selection.is_empty(), "{said}: nothing selected");
    }
}

/// A path left at another card by a merge, its value's object off the diagram: no card lists it as
/// drawn, Appearance has no line to style for it, and its Properties and don's slot editor offer the
/// check that draws it, unticked, which takes the edge away here, where nothing can be drawn.
#[test]
fn a_path_left_at_another_card_is_offered_to_be_seen_to() {
    for by_slot in [false, true] {
        let (mut h, ids) = with_a_path();
        let edge = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            let at = |id: &String| st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
            let edges = archforge_diagram::commands::edges_showing(st, at(&ids["diagram"]), at(&ids["value"]));
            edges.into_iter().map(|e| st.uuid(e).unwrap().to_string()).collect::<Vec<_>>()
        };
        let path = edge(&h).remove(0);
        let select = |h: &mut Harness<'static, Shell>, id: &str, panel: archforge_shell_api::state::Panel| {
            h.state_mut().session.as_mut().unwrap().execute("view.select", &json!({ "ids": [id] })).unwrap();
            h.state_mut().state.panel = panel;
            h.run();
            h.state().widgets().iter().map(|w| w.id.clone()).collect::<Vec<_>>()
        };
        let styles = |ids: &[String]| ids.iter().any(|id| id.starts_with("workspace.appearance.line"));
        use archforge_shell_api::state::Panel::{Appearance, Properties};
        assert!(styles(&select(&mut h, &ids["value"], Appearance)), "drawn, its line has a look");
        merged(&mut h, &ids, |st, by_id| {
            st.set(by_id(st, &path), archforge_diagram::edge::TARGET, archforge_mof::Value::Ref(by_id(st, &ids["card:jim"]))).unwrap()
        });
        run(&mut h, "diagram.unplace", json!({ "nodes": [ids["card:rex"]] }));
        assert_eq!(edge(&h), std::slice::from_ref(&path), "left at jim's card");
        for id in [&ids["value"], &path] {
            assert!(!styles(&select(&mut h, id, Appearance)), "no line drawn, none to style");
        }
        let (of, check) = if by_slot {
            (&ids["don"], format!("workspace.properties.slot.{}.path", ids["pet"]))
        } else {
            (&ids["value"], "workspace.properties.path.shown".to_string())
        };
        assert!(select(&mut h, of, Properties).contains(&check), "{check} offered");
        press(&mut h, &check);
        h.run();
        assert_eq!((edge(&h), notice(&h)), (vec![], None), "{check}: the edge is gone");
        assert!(!select(&mut h, of, Properties).contains(&check), "{check}: nothing more to do");
    }
}

/// The Link tool between two stacked objects puts the link object's card beside them, where the place
/// above its line's middle would lie on the upper one, and on no other card.
#[test]
fn a_link_objects_card_drawn_between_stacked_objects_clears_every_card() {
    let (mut h, ids) = family(ThemeKind::Light);
    let a = run(&mut h, "uml.association-class.add", json!({ "name": "Guardianship", "from": ids["Person"], "to": ids["Person"] }));
    run(&mut h, "uml.attribute.add", json!({ "class": a, "name": "since", "type": "Integer" }));
    let node = |h: &Harness<'static, Shell>, card: &str| rect_of(h, &format!("workspace.canvas.node.{}", ids[card]));
    let (don, jim) = (node(&h, "card:don"), node(&h, "card:jim"));
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:jim"]], "dx": don.left() - jim.left(), "dy": don.bottom() + 120.0 - jim.top() }));
    h.run();
    draw(&mut h, &ids, "card:don", "card:jim");
    assert_eq!(notice(&h), None);
    let st = h.state().session.as_ref().unwrap().doc();
    let made = *h.state().session.as_ref().unwrap().view().selection.first().expect("the link object drawn is selected");
    let card = archforge_diagram::views_of(st, made).2.into_iter().next().expect("its card");
    let card = format!("workspace.canvas.node.{}", st.uuid(card).unwrap());
    let placed = rect_of(&h, &card);
    let others: Vec<(String, egui::Rect)> = h
        .state()
        .widgets()
        .iter()
        .filter(|w| w.id.starts_with("workspace.canvas.node.") && w.id != card)
        .map(|w| (w.id.clone(), egui::Rect::from_min_max(egui::pos2(w.rect[0], w.rect[1]), egui::pos2(w.rect[2], w.rect[3]))))
        .collect();
    assert_eq!(others.len(), 3, "don, jim and rex");
    for (id, other) in others {
        assert!(!placed.intersects(other), "{placed:?} lies on {id} {other:?}");
    }
}

/// The Link tool keeps a link object's new card off another card as that card is drawn: the place
/// above the new line's middle, clear of the card walk's node but under the end row its stale line
/// gives back, is taken, so the card goes beside the ends (AR-946).
#[test]
fn a_link_objects_card_drawn_by_the_link_tool_clears_a_card_drawn_taller() {
    let (mut h, ids) = family(ThemeKind::Light);
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:don"], ids["card:jim"]], "dx": 0, "dy": 300 }));
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:rex"]], "dx": 450, "dy": 300 }));
    let w = run(&mut h, "uml.association-class.add", json!({ "name": "Walk", "from": ids["Person"], "to": ids["Dog"] }));
    for (end, role) in [(0, "walker"), (1, "pet")] {
        run(&mut h, "uml.association.set-end", json!({ "association": w, "end": end, "role": role }));
    }
    let walk = run(&mut h, "uml.link.add", json!({ "association": w, "ends": [ids["don"], ids["rex"]] }));
    run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": walk, "source": ids["card:don"], "target": ids["card:rex"] }));
    let card = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 700, "y": 40 }));
    run(&mut h, "uml.association-class.add", json!({ "name": "Friendship", "from": ids["Person"], "to": ids["Person"] }));
    merged(&mut h, &ids, |st, by_id| {
        let (l, jim) = (by_id(st, &walk), by_id(st, &ids["jim"]));
        let walker = archforge_uml::nary::ends(st, by_id(st, &w))[0];
        let held = archforge_uml::objects::slots(st, l)
            .into_iter()
            .find(|s| st.get(*s, archforge_uml::slot::DEFINING_FEATURE).unwrap().as_ref() == Some(walker))
            .unwrap();
        let value = st.list(held, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, archforge_uml::instance_value::INSTANCE, archforge_mof::Value::Ref(jim)).unwrap();
    });
    let placed = |h: &Harness<'static, Shell>| {
        let s = h.state().session.as_ref().unwrap();
        let made = *s.view().selection.first().expect("the link object drawn is selected");
        let node = archforge_diagram::views_of(s.doc(), made).2.into_iter().next().expect("its card");
        rect_of(h, &format!("workspace.canvas.node.{}", s.doc().uuid(node).unwrap()))
    };
    // Where the card goes with nothing in the way: above the line's middle.
    draw(&mut h, &ids, "card:don", "card:jim");
    assert_eq!(notice(&h), None);
    let above = placed(&h);
    assert!(above.bottom() < rect_of(&h, &format!("workspace.canvas.node.{}", ids["card:don"])).center().y, "above the line: {above:?}");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    // walk's card just over that place: its node clear of it, the row its line gives back on it.
    let st = h.state().session.as_ref().unwrap().doc();
    let stored = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap()).height as f32;
    let drawn = rect_of(&h, &format!("workspace.canvas.node.{card}"));
    let grown = drawn.height() - stored;
    assert!(grown > 4.0, "drawn {drawn:?} taller than its node, {stored} high");
    let top = above.top() - grown / 2.0 - stored;
    run(&mut h, "diagram.move", json!({ "nodes": [card], "dx": above.center().x - drawn.center().x, "dy": top - drawn.top() }));
    h.run();
    let drawn = rect_of(&h, &format!("workspace.canvas.node.{card}"));
    let node = egui::Rect::from_min_size(drawn.min, egui::vec2(drawn.width(), stored));
    assert!(!node.intersects(above) && drawn.intersects(above), "its node {node:?} clear of {above:?}, drawn {drawn:?} on it");
    draw(&mut h, &ids, "card:don", "card:jim");
    assert_eq!(notice(&h), None);
    let made = placed(&h);
    assert!(!made.intersects(drawn), "{made:?} lies on walk's card as drawn, {drawn:?}");
}

/// The link object walk of Walk, don to rex, its line drawn, and the merge that set its walker to jim
/// while the line stayed at don: walk's id, with `place` putting its card on the diagram before the
/// merge, so the card is drawn taller than its node by the walker row its line gives back.
fn walk_given_back(h: &mut Harness<'static, Shell>, ids: &Ids, place: impl FnOnce(&mut Harness<'static, Shell>, &str)) -> String {
    let w = run(h, "uml.association-class.add", json!({ "name": "Walk", "from": ids["Person"], "to": ids["Dog"] }));
    for (end, role) in [(0, "walker"), (1, "pet")] {
        run(h, "uml.association.set-end", json!({ "association": w, "end": end, "role": role }));
    }
    let walk = run(h, "uml.link.add", json!({ "association": w, "ends": [ids["don"], ids["rex"]] }));
    run(h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": walk, "source": ids["card:don"], "target": ids["card:rex"] }));
    place(h, &walk);
    merged(h, ids, |st, by_id| {
        let (l, jim) = (by_id(st, &walk), by_id(st, &ids["jim"]));
        let walker = archforge_uml::nary::ends(st, by_id(st, &w))[0];
        let held = archforge_uml::objects::slots(st, l)
            .into_iter()
            .find(|s| st.get(*s, archforge_uml::slot::DEFINING_FEATURE).unwrap().as_ref() == Some(walker))
            .unwrap();
        let value = st.list(held, archforge_uml::slot::VALUE).unwrap()[0].as_ref().unwrap();
        st.set(value, archforge_uml::instance_value::INSTANCE, archforge_mof::Value::Ref(jim)).unwrap();
    });
    walk
}

/// The card of `element` on the family's diagram, and the rect it is drawn in, on screen.
fn drawn_card(h: &Harness<'static, Shell>, element: &str) -> (String, egui::Rect) {
    let st = h.state().session.as_ref().unwrap().doc();
    let card = archforge_diagram::views_of(st, st.by_uuid(archforge_mof::Uuid::parse(element).unwrap()).unwrap()).2[0];
    let card = st.uuid(card).unwrap().to_string();
    let rect = rect_of(h, &format!("workspace.canvas.node.{card}"));
    (card, rect)
}

/// A screen rect of the family's diagram in diagram units, the diagram drawn at 100 %.
fn in_units(h: &Harness<'static, Shell>, ids: &Ids, r: egui::Rect) -> egui::Rect {
    let st = h.state().session.as_ref().unwrap().doc();
    let don = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&ids["card:don"]).unwrap()).unwrap());
    let origin = rect_of(h, &format!("workspace.canvas.node.{}", ids["card:don"])).min - egui::vec2(don.x as f32, don.y as f32);
    r.translate(-origin.to_vec2())
}

/// A link object's card nested in a package's card at its foot, drawn taller than its node for the
/// end row its line gives back, so it reaches past the package's card, is fitted whole: the diagram's
/// rect around every card holds the card as drawn (AR-946).
#[test]
fn a_nested_card_drawn_past_its_package_is_inside_the_diagrams_bounds() {
    let (mut h, ids) = family(ThemeKind::Light);
    let kennel = run(&mut h, "uml.package.add", json!({ "name": "Kennel", "parent": ids["package"] }));
    let holder =
        run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": kennel, "x": 600, "y": 420, "width": 320, "height": 200 }));
    walk_given_back(&mut h, &ids, |h, walk| {
        let p = json!({ "diagram": ids["diagram"], "element": walk, "x": 620, "y": 470, "parent": holder });
        let card = run(h, "diagram.place", p);
        let st = h.state().session.as_ref().unwrap().doc();
        let stored = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap());
        run(h, "diagram.move", json!({ "nodes": [card], "dx": 0, "dy": 620.0 - 2.0 - stored.y - stored.height }));
    });
    let (_, drawn) = drawn_card(&h, &walk_of(&h));
    let package = rect_of(&h, &format!("workspace.canvas.node.{holder}"));
    assert!(drawn.bottom() > package.bottom() + 4.0, "the card {drawn:?} reaches past its package's {package:?}");
    let s = h.state().session.as_ref().unwrap();
    let d = s.doc().by_uuid(archforge_mof::Uuid::parse(&ids["diagram"]).unwrap()).unwrap();
    let bounds = archforge_shell_api::canvas::diagram_bounds(s.doc(), s.view(), d).expect("the diagram's bounds");
    let drawn = in_units(&h, &ids, drawn);
    assert!(bounds.contains_rect(drawn.shrink(0.5)), "{bounds:?} holds the card as drawn, {drawn:?}");
}

/// walk's id, the one link object of Walk.
fn walk_of(h: &Harness<'static, Shell>) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let walk = archforge_uml::links::all_links(st).into_iter().find(|l| archforge_uml::links::is_link_object(st, *l)).unwrap();
    st.uuid(walk).unwrap().to_string()
}

/// The Link tool keeps a link object's new card off a card nested in a package's card where it
/// reaches past that package: the place above the new line's middle, clear of the package's card but
/// under the nested card's grown foot, is taken, so the card goes beside the ends (AR-946).
#[test]
fn a_link_objects_card_drawn_by_the_link_tool_clears_a_nested_card() {
    let (mut h, ids) = family(ThemeKind::Light);
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:don"], ids["card:jim"]], "dx": 0, "dy": 300 }));
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:rex"]], "dx": 450, "dy": 300 }));
    run(&mut h, "uml.association-class.add", json!({ "name": "Friendship", "from": ids["Person"], "to": ids["Person"] }));
    let kennel = run(&mut h, "uml.package.add", json!({ "name": "Kennel", "parent": ids["package"] }));
    let placed = |h: &Harness<'static, Shell>| {
        let s = h.state().session.as_ref().unwrap();
        let made = *s.view().selection.first().expect("the link object drawn is selected");
        let node = archforge_diagram::views_of(s.doc(), made).2.into_iter().next().expect("its card");
        rect_of(h, &format!("workspace.canvas.node.{}", s.doc().uuid(node).unwrap()))
    };
    // Where the card goes with nothing in the way: above the line's middle.
    draw(&mut h, &ids, "card:don", "card:jim");
    assert_eq!(notice(&h), None);
    let above = in_units(&h, &ids, placed(&h));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    // The package's card just over that place, walk's card nested in it at its foot.
    let foot = above.top() - 8.0;
    let (x, y) = (above.left() - 20.0, foot - 160.0);
    let p = json!({ "diagram": ids["diagram"], "element": kennel, "x": x, "y": y, "width": above.width() + 40.0, "height": 160 });
    let holder = run(&mut h, "diagram.place", p);
    walk_given_back(&mut h, &ids, |h, walk| {
        let p = json!({ "diagram": ids["diagram"], "element": walk, "x": x + 20.0, "y": y + 40.0, "parent": holder });
        let card = run(h, "diagram.place", p);
        let st = h.state().session.as_ref().unwrap().doc();
        let stored = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap());
        run(h, "diagram.move", json!({ "nodes": [card], "dx": 0, "dy": f64::from(foot) - 2.0 - stored.y - stored.height }));
    });
    let (_, drawn) = drawn_card(&h, &walk_of(&h));
    let (drawn_units, package) = (in_units(&h, &ids, drawn), in_units(&h, &ids, rect_of(&h, &format!("workspace.canvas.node.{holder}"))));
    assert!(!package.intersects(above) && drawn_units.intersects(above), "{package:?} clear of {above:?}, walk's card {drawn_units:?} on it");
    draw(&mut h, &ids, "card:don", "card:jim");
    assert_eq!(notice(&h), None);
    let made = placed(&h);
    assert!(!made.intersects(drawn), "{made:?} lies on walk's card as drawn, {drawn:?}");
}

/// The bottom right handle of a link object's card drawn taller than its node, dragged down by less
/// than the rows its line gives back, takes the card's foot with the pointer: the resize starts from
/// the card as drawn, and writes the height that draws it there (AR-946).
#[test]
fn a_card_drawn_taller_resizes_from_where_its_handle_is_drawn() {
    let (mut h, ids) = family(ThemeKind::Light);
    let walk = walk_given_back(&mut h, &ids, |h, walk| {
        run(h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 700, "y": 40 }));
    });
    let (card, before) = drawn_card(&h, &walk);
    let st = h.state().session.as_ref().unwrap().doc();
    let stored = archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap()).height as f32;
    let grown = before.height() - stored;
    assert!(grown > 12.0, "drawn {before:?} taller than its node, {stored} high");
    run(&mut h, "view.select", json!({ "ids": [walk] }));
    h.run();
    let handle = before.expand(4.0).right_bottom();
    let down = (grown / 2.0).round();
    drag(&mut h, handle, handle + egui::vec2(0.0, down));
    let (_, after) = drawn_card(&h, &walk);
    assert!((after.bottom() - (before.bottom() + down)).abs() < 1.0, "the foot {after:?} {down} below {before:?}");
    assert!((after.top() - before.top()).abs() < 1.0 && (after.width() - before.width()).abs() < 1.0, "only its foot moves: {after:?}");
}

/// A card drawn at the height its card asks, its node between that less the rows its line gives back
/// and that, keeps its node's height when its handle is dragged across alone: several stored heights
/// draw it so tall, and the one it had is the one it goes back to once its line gives nothing back
/// (AR-946).
#[test]
fn a_card_drawn_taller_dragged_across_keeps_its_stored_height() {
    let (mut h, ids) = family(ThemeKind::Light);
    let walk = walk_given_back(&mut h, &ids, |h, walk| {
        run(h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 700, "y": 40 }));
    });
    let (card, drawn) = drawn_card(&h, &walk);
    let stored = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap())
    };
    let grown = drawn.height() - stored(&h).height as f32;
    assert!(grown > 12.0, "drawn {drawn:?} taller than its node, {:?}", stored(&h));
    let between = (stored(&h).height + f64::from(grown / 2.0)).round();
    run(&mut h, "diagram.resize", json!({ "node": card, "width": drawn.width(), "height": between }));
    h.run();
    let (_, before) = drawn_card(&h, &walk);
    assert!((before.height() - drawn.height()).abs() < 1.0, "still drawn as its card asks: {before:?}");
    run(&mut h, "view.select", json!({ "ids": [walk] }));
    h.run();
    let handle = before.expand(4.0).right_bottom();
    drag(&mut h, handle, handle + egui::vec2(30.0, 0.0));
    let after = stored(&h);
    assert_eq!(after.height, between, "its node keeps its height");
    assert!((after.width - f64::from(before.width() + 30.0)).abs() < 1.0, "only wider: {after:?}");
}

/// A card drawn taller than its node, its node as short as a node may be, keeps its foot where it is
/// drawn when its top handle is dragged down: the card is drawn no shorter than that, so the drag
/// stops at once and nothing moves (AR-946).
#[test]
fn a_card_drawn_taller_at_its_least_keeps_its_foot_when_its_top_is_dragged_down() {
    let (mut h, ids) = family(ThemeKind::Light);
    let walk = walk_given_back(&mut h, &ids, |h, walk| {
        run(h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 700, "y": 40 }));
    });
    let (card, drawn) = drawn_card(&h, &walk);
    run(&mut h, "diagram.resize", json!({ "node": card, "width": drawn.width(), "height": archforge_diagram::rules::MIN_SIZE }));
    h.run();
    let stored = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(&card).unwrap()).unwrap())
    };
    let (kept, (_, before)) = (stored(&h), drawn_card(&h, &walk));
    assert!(f64::from(before.height()) > kept.height + 12.0, "drawn {before:?} taller than its node, {kept:?}");
    run(&mut h, "view.select", json!({ "ids": [walk] }));
    h.run();
    let handle = before.expand(4.0).left_top();
    drag(&mut h, handle, handle + egui::vec2(0.0, 30.0));
    let (_, after) = drawn_card(&h, &walk);
    assert_eq!(stored(&h), kept, "its node as it was");
    assert!((after.bottom() - before.bottom()).abs() < 1.0, "its foot where it was: {before:?} then {after:?}");
}

/// The Link tool between two objects at the top of the diagram's reach, where the place above their
/// line's middle lies past it, draws the link object's card beside them, in reach, rather than have
/// `diagram.place` refuse the card and the link with it (AR-946).
#[test]
fn a_link_objects_card_drawn_at_the_top_of_the_diagrams_reach_stays_in_it() {
    let (mut h, ids) = family(ThemeKind::Light);
    run(&mut h, "uml.association-class.add", json!({ "name": "Friendship", "from": ids["Person"], "to": ids["Person"] }));
    let top = 30.0 - archforge_diagram::rules::MAX_COORD;
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:don"], ids["card:jim"]], "dx": 0, "dy": top - 120.0 }));
    h.state_mut().canvas.pan = egui::vec2(0.0, (40.0 + 120.0 - top) as f32);
    h.run();
    draw(&mut h, &ids, "card:don", "card:jim");
    assert_eq!(notice(&h), None);
    let s = h.state().session.as_ref().unwrap();
    let made = *s.view().selection.first().expect("the link object drawn is selected");
    let node = archforge_diagram::views_of(s.doc(), made).2.into_iter().next().expect("its card");
    let at = archforge_diagram::grid::bounds_of(s.doc(), node);
    assert!(at.y >= -archforge_diagram::rules::MAX_COORD && at.y < top + 100.0, "{at:?} in reach, beside the objects");
}

/// An avoiding line between two objects goes around a link object's card nested in a package's card
/// where the card is drawn past the package's foot for the end row its line gives back, as the canvas
/// paints it and as it hits it (AR-946).
#[test]
fn an_avoiding_line_goes_around_a_nested_card_drawn_past_its_package() {
    let (mut h, ids) = family(ThemeKind::Light);
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:don"], ids["card:jim"]], "dx": 0, "dy": 300 }));
    run(&mut h, "diagram.move", json!({ "nodes": [ids["card:rex"]], "dx": -250, "dy": 450 }));
    let knows = associate(&mut h, &ids, "knows", ["Person", "Person"], ["", ""]);
    let link = run(&mut h, "uml.link.add", json!({ "association": knows, "ends": [ids["don"], ids["jim"]] }));
    let line =
        run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": link, "source": ids["card:don"], "target": ids["card:jim"] }));
    run(&mut h, "diagram.style", json!({ "ids": [line], "routing": "right-angled", "avoid": true }));
    let at = |h: &Harness<'static, Shell>, id: &str| {
        let st = h.state().session.as_ref().unwrap().doc();
        archforge_diagram::grid::bounds_of(st, st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap())
    };
    let don = at(&h, &ids["card:don"]);
    let y = don.y + don.height / 2.0;
    // The package's card clear of the line by the router's margin, walk's card at its foot, both
    // midway between don and jim, clear of their ways out.
    let foot = y - archforge_diagram::route::MARGIN - 0.5;
    let kennel = run(&mut h, "uml.package.add", json!({ "name": "Kennel", "parent": ids["package"] }));
    let p = json!({ "diagram": ids["diagram"], "element": kennel, "x": 320, "y": foot - 160.0, "width": 220, "height": 160 });
    let holder = run(&mut h, "diagram.place", p);
    walk_given_back(&mut h, &ids, |h, walk| {
        let card = run(h, "diagram.place", json!({ "diagram": ids["diagram"], "element": walk, "x": 360, "y": foot - 120.0, "parent": holder }));
        let stored = at(h, &card);
        run(h, "diagram.move", json!({ "nodes": [card], "dx": 0, "dy": foot - 1.0 - stored.y - stored.height }));
    });
    h.run();
    let drawn = in_units(&h, &ids, drawn_card(&h, &walk_of(&h)).1);
    assert!(f64::from(drawn.bottom()) > y + 1.0, "walk's card {drawn:?} reaches past the line's height {y}");
    let s = h.state().session.as_ref().unwrap();
    let (st, d, e) = (
        s.doc(),
        s.doc().by_uuid(archforge_mof::Uuid::parse(&ids["diagram"]).unwrap()).unwrap(),
        s.doc().by_uuid(archforge_mof::Uuid::parse(&line).unwrap()).unwrap(),
    );
    let grid = archforge_shell_api::canvas::grid(st, s.view(), d);
    let crossing = (0..=40)
        .map(|i| f64::from(drawn.left() + drawn.width() * i as f32 / 40.0))
        .find(|x| grid.hit_keeping(*x, y, |_| false) == Some(archforge_diagram::Hit::Edge(e)));
    assert_eq!(crossing, None, "the line as hit crosses walk's card {drawn:?} at its height {y}");
    let painted = rect_of(&h, &format!("workspace.canvas.edge.{line}"));
    assert!(painted.height() > 30.0, "the line as painted goes around walk's card: {painted:?}");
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

fn hint(h: &Harness<'static, Shell>) -> Option<String> {
    let bar = h.state().widgets().iter().find(|w| w.id == "workspace.canvas.gestureHint")?.id.clone();
    texts_in(h, rect_of(h, &bar)).into_iter().next().map(|(t, _)| t)
}

fn adoption(h: &mut Harness<'static, Shell>, ids: &Ids) -> String {
    let a = run(h, "uml.association.add-nary", json!({ "name": "Adoption", "classes": [ids["Person"], ids["Person"], ids["Dog"]] }));
    for (end, role) in ["keeper", "witness", "pet"].into_iter().enumerate() {
        run(h, "uml.association.set-end", json!({ "association": a, "end": end, "role": role }));
    }
    a
}

/// Clicks the cards `keys` in turn with the Link tool, each a click of its own.
fn pick(h: &mut Harness<'static, Shell>, ids: &Ids, keys: &[&str]) {
    press(h, "workspace.tools.object-link");
    for key in keys {
        let at = card(h, ids, key);
        click(h, at);
        rest(h);
    }
}

/// Objects clicked in turn are a draft with nothing in the model, which Backspace shortens; Enter
/// on three draws the link, its diamond and its legs as one undo step.
#[test]
fn objects_clicked_in_turn_draw_a_link_of_three() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = family(theme);
        adoption(&mut h, &ids);
        let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
        let (before, edges, cards) = (revision(&h), edge_count(&h), node_ids(&h).len());
        press(&mut h, "workspace.tools.object-link");
        assert_eq!(hint(&h).as_deref(), Some("Link: drag from one object to another, or click each in turn"), "{theme:?}");
        pick(&mut h, &ids, &["card:don"]);
        assert_eq!(hint(&h).as_deref(), Some("Link · 1 end — click an object for the next end"), "{theme:?}");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(notice(&h).as_deref(), Some("A link joins two objects or more: click another object"), "{theme:?}: one is too few");
        pick(&mut h, &ids, &["card:jim", "card:jim", "card:rex"]);
        assert_eq!(hint(&h).as_deref(), Some("Link · 4 ends — click an object for the next end"), "{theme:?}");
        key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
        key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
        assert_eq!(hint(&h).as_deref(), Some("Link · 2 ends — click an object for the next end"), "{theme:?}");
        pick(&mut h, &ids, &["card:rex"]);
        assert_eq!(revision(&h), before, "{theme:?}: nothing in the model yet");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!((notice(&h), links(&h)), (None, vec!["Adoption(don, jim, rex)".to_string()]), "{theme:?}");
        assert_eq!((edge_count(&h), node_ids(&h).len()), (edges + 3, cards + 1), "{theme:?}: a diamond and three legs");
        assert_eq!((h.state().canvas.tool, hint(&h)), (archforge_shell_api::canvas::Tool::Select, None), "{theme:?}");
        let s = h.state().session.as_ref().unwrap();
        assert_eq!(s.undo_label(), Some("Add link"), "{theme:?}");
        let link = selected(&h).expect("the link is selected");
        let diamond = node_bounds(&h, &node_on(&h, &link, &ids["diagram"]));
        let centroid = ["card:don", "card:jim", "card:rex"].map(|k| node_bounds(&h, &ids[k]).center());
        let mean = |f: fn(&(f64, f64)) -> f64| centroid.iter().map(f).sum::<f64>() / 3.0;
        assert!((diamond.center().0 - mean(|c| c.0)).abs() <= 1.0 && (diamond.center().1 - mean(|c| c.1)).abs() <= 1.0, "{theme:?}: {diamond:?}");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        h.run();
        assert_eq!((links(&h).len(), edge_count(&h), node_ids(&h).len()), (0, edges, cards), "{theme:?}: one step takes all back");
    }
}

/// Two objects clicked and Enter, or a double click on the second, draw the binary link a drag
/// between them does; an object clicked twice is linked to itself.
#[test]
fn two_objects_clicked_draw_a_binary_link() {
    let (mut h, ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    pick(&mut h, &ids, &["card:don", "card:jim"]);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(links(&h), ["don —father/son— jim"]);
    pick(&mut h, &ids, &["card:jim"]);
    let don = card(&h, &ids, "card:don");
    double_click(&mut h, don);
    assert_eq!(links(&h).last().map(String::as_str), Some("jim —father/son— don"));
    pick(&mut h, &ids, &["card:don", "card:don"]);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(links(&h).last().map(String::as_str), Some("don —father/son— don"));
    assert_eq!(h.state().canvas.tool, archforge_shell_api::canvas::Tool::Select);
}

/// Escape, a click on empty canvas and another tool drop the draft. A class, or objects no
/// association has ends for, are refused in words and leave it; several that fit open the menu.
#[test]
fn a_links_draft_is_dropped_refused_or_asked_about() {
    let (mut h, mut ids) = family(ThemeKind::Light);
    let class = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": ids["Person"], "x": 800, "y": 400 }));
    ids.insert("card:Person", class);
    h.run();
    let empty = card(&h, &ids, "card:don") + egui::vec2(0.0, 300.0);
    pick(&mut h, &ids, &["card:don", "card:jim"]);
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert_eq!((hint(&h), h.state().canvas.tool), (None, archforge_shell_api::canvas::Tool::Select));
    pick(&mut h, &ids, &["card:don"]);
    click(&mut h, empty);
    assert_eq!((hint(&h), h.state().canvas.tool), (None, archforge_shell_api::canvas::Tool::Select));
    pick(&mut h, &ids, &["card:don"]);
    press(&mut h, "workspace.tools.object");
    press(&mut h, "workspace.tools.object-link");
    assert_eq!(hint(&h).as_deref(), Some("Link: drag from one object to another, or click each in turn"), "another tool drops it");
    pick(&mut h, &ids, &["card:don", "card:Person"]);
    assert_eq!(notice(&h).as_deref(), Some("A link joins objects; the Relationship tool joins classes"));
    assert_eq!(hint(&h).as_deref(), Some("Link · 1 end — click an object for the next end"));
    pick(&mut h, &ids, &["card:jim", "card:rex"]);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(notice(&h).as_deref(), Some("No association has an end for each of don : Person, jim : Person, rex : Dog."));
    assert_eq!(hint(&h).as_deref(), Some("Link · 3 ends — click an object for the next end"), "the draft stays");
    adoption(&mut h, &ids);
    let guard = run(&mut h, "uml.association.add-nary", json!({ "name": "Walk", "classes": [ids["Dog"], ids["Person"], ids["Person"]] }));
    h.run();
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!(
        choices(&h),
        [["Adoption", "keeper = don, witness = jim, pet = rex"], ["Walk", "dog = rex, person = don, person2 = jim"]],
        "asked at the last object"
    );
    press(&mut h, &format!("{CHOICES}.1"));
    let st = h.state().session.as_ref().unwrap().doc();
    let of = archforge_uml::links::all_links(st).first().and_then(|l| archforge_uml::links::association_of(st, *l)).and_then(|a| st.uuid(a).ok());
    assert_eq!(of.map(|a| a.to_string()), Some(guard));
}

/// The paths stroked in the accent among the cards of [`family`]: each one's points, and whether it
/// is closed.
fn accent_paths(h: &Harness<'static, Shell>, theme: ThemeKind, ids: &Ids) -> Vec<(Vec<egui::Pos2>, bool)> {
    let accent = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).accent;
    let cards = ["card:don", "card:jim", "card:rex"].map(|k| rect_of(h, &format!("workspace.canvas.node.{}", ids[k])));
    let among = cards[0].union(cards[1]).union(cards[2]);
    fn walk(s: &egui::Shape, accent: egui::Color32, within: egui::Rect, out: &mut Vec<(Vec<egui::Pos2>, bool)>) {
        match s {
            egui::Shape::Path(p) if matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if c == accent) => {
                if p.points.iter().all(|at| within.contains(*at)) {
                    out.push((p.points.clone(), p.closed));
                }
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, accent, within, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, accent.into(), among, &mut out));
    out
}

/// While objects are clicked the canvas shows what the link will be: two are joined by a line, three
/// by a diamond with a leg to each. In light and dark.
#[test]
fn a_links_draft_is_previewed_as_the_link_it_will_be() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ids) = family(theme);
        let drawn = |h: &Harness<'static, Shell>| {
            let (closed, open): (Vec<_>, Vec<_>) = accent_paths(h, theme, &ids).into_iter().partition(|(_, closed)| *closed);
            (closed.len(), open.into_iter().map(|(points, _)| points).collect::<Vec<_>>())
        };
        pick(&mut h, &ids, &["card:don"]);
        assert_eq!(drawn(&h), (0, vec![]), "{theme:?}: one alone");
        pick(&mut h, &ids, &["card:jim"]);
        let [don, jim] = ["card:don", "card:jim"].map(|k| rect_of(&h, &format!("workspace.canvas.node.{}", ids[k])));
        assert_eq!(drawn(&h), (0, vec![vec![don.right_center(), jim.left_center()]]), "{theme:?}: a line between the two");
        pick(&mut h, &ids, &["card:rex"]);
        let (diamonds, legs) = drawn(&h);
        assert_eq!((diamonds, legs.len()), (1, 3), "{theme:?}: a diamond and a leg to each");
    }
}

fn with_tom(h: &mut Harness<'static, Shell>, ids: &mut Ids) {
    let tom = run(h, "uml.object.add", json!({ "package": ids["package"], "name": "tom", "classifiers": [ids["Person"]] }));
    let node = run(h, "diagram.place", json!({ "diagram": ids["diagram"], "element": tom, "x": 800, "y": 400 }));
    ids.extend([("tom", tom), ("card:tom", node)]);
    h.run();
}

fn drag_handle(h: &mut Harness<'static, Shell>, ids: &Ids, id: &str, to: &str) {
    let (from, to) = (rect_of(h, id).center(), card(h, ids, to));
    drag(h, from, to);
}

/// The ends of a selected link's line drag onto another object, one undo step each; a class, or an
/// object the end's type does not take, is refused in words.
#[test]
fn a_links_end_drags_onto_another_object() {
    use archforge_shell_api::kinds::DiagramKind as _;
    let (mut h, mut ids) = family(ThemeKind::Light);
    with_tom(&mut h, &mut ids);
    let class = run(&mut h, "diagram.place", json!({ "diagram": ids["diagram"], "element": ids["Person"], "x": 60, "y": 560 }));
    ids.insert("card:Person", class);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    draw(&mut h, &ids, "card:don", "card:jim");
    let hint = {
        let st = h.state().session.as_ref().unwrap().doc();
        uml_ui::UmlKind.reconnects(st, archforge_uml::links::all_links(st)[0])
    };
    assert_eq!(hint.as_deref(), Some("Drag onto another object to move this end"));
    let [source, target] = ["source", "target"].map(|end| format!("workspace.canvas.line-end.{end}"));
    drag_handle(&mut h, &ids, &target, "card:tom");
    assert_eq!((notice(&h), links(&h)), (None, vec!["don —father/son— tom".to_string()]));
    assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Reconnect link"));
    drag_handle(&mut h, &ids, &source, "card:jim");
    assert_eq!((notice(&h), links(&h)), (None, vec!["jim —father/son— tom".to_string()]));
    let revision = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().revision();
    let before = revision(&h);
    drag_handle(&mut h, &ids, &source, "card:jim");
    assert_eq!((notice(&h), revision(&h)), (None, before), "its own object");
    drag_handle(&mut h, &ids, &source, "card:Person");
    assert_eq!((notice(&h).as_deref(), revision(&h)), (Some("A link joins objects; the Relationship tool joins classes"), before));
    drag_handle(&mut h, &ids, &source, "card:rex");
    let said = "rex is not an instance of Person, the type of the end father.";
    assert_eq!((notice(&h).as_deref(), revision(&h)), (Some(said), before));
}

/// A change made while a link's end is dragged, as an agent's, makes the drop stale: it is refused
/// and the agent's change stays, for a link of two and for a leg of one of three.
#[test]
fn a_links_end_dropped_after_the_model_changed_is_refused() {
    let (mut h, mut ids) = family(ThemeKind::Light);
    with_tom(&mut h, &mut ids);
    let parenthood = associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    let two = run(&mut h, "uml.link.add", json!({ "association": parenthood, "ends": [ids["don"], ids["jim"]] }));
    run(&mut h, "diagram.connect-all", json!({ "diagram": ids["diagram"] }));
    adoption(&mut h, &ids);
    pick(&mut h, &ids, &["card:don", "card:jim", "card:rex"]);
    h.key_press(egui::Key::Enter);
    h.run();
    let three = selected(&h).unwrap();
    for (link, handle) in [(&two, "workspace.canvas.line-end.target"), (&three, "workspace.canvas.leg-end.1")] {
        run(&mut h, "view.select", json!({ "ids": [link] }));
        h.run();
        let handle = rect_of(&h, handle).center();
        let to = card(&h, &ids, "card:don");
        let press = |h: &mut Harness<'static, Shell>, pos, pressed| {
            h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            h.run();
        };
        h.event(egui::Event::PointerMoved(handle));
        press(&mut h, handle, true);
        h.event(egui::Event::PointerMoved(handle + egui::vec2(0.0, 40.0)));
        h.run();
        assert!(matches!(h.state().canvas.gesture, Some(archforge_shell_api::editing::Gesture::Reconnect { .. })), "dragging the end");
        run(&mut h, "uml.link.reconnect", json!({ "link": link, "end": 1, "object": ids["tom"] }));
        let (agents, revision) = (links(&h), h.state().session.as_ref().unwrap().revision());
        h.event(egui::Event::PointerMoved(to));
        h.run();
        press(&mut h, to, false);
        let stale = "The model has changed since it was read, or another project was read. Read it again and retry. Nothing was changed.";
        assert_eq!(notice(&h).as_deref(), Some(stale));
        assert_eq!((links(&h), h.state().session.as_ref().unwrap().revision()), (agents, revision), "the agent's change stays");
    }
}

/// A 3-ary link's diamond and legs select it, its legs' ends drag onto other objects, and its menu
/// and keys are its association's, without Add end.
#[test]
fn a_link_of_three_is_selected_moved_removed_and_deleted_as_its_association_is() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, mut ids) = family(theme);
        with_tom(&mut h, &mut ids);
        adoption(&mut h, &ids);
        pick(&mut h, &ids, &["card:don", "card:jim", "card:rex"]);
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let link = selected(&h).unwrap();
        let (edges, cards) = (edge_count(&h), node_ids(&h).len());
        let slot = {
            let st = h.state().session.as_ref().unwrap().doc();
            let l = st.by_uuid(archforge_mof::Uuid::parse(&link).unwrap()).unwrap();
            st.uuid(archforge_uml::links::end_slots(st, l)[0].unwrap()).unwrap().to_string()
        };
        let leg = archforge_mof::Uuid::parse(&edge_on(&h, &slot, &ids["diagram"])).unwrap();
        let diamond = rect_of(&h, &format!("workspace.canvas.node.{}", node_on(&h, &link, &ids["diagram"]))).center();
        for at in [point_on_edge(&h, leg), diamond] {
            archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [] })).unwrap();
            h.run();
            click(&mut h, at);
            assert_eq!(selected(&h), Some(link.clone()), "{theme:?}: {at:?}");
        }
        drag_handle(&mut h, &ids, "workspace.canvas.leg-end.1", "card:tom");
        assert_eq!((notice(&h), links(&h)), (None, vec!["Adoption(don, tom, rex)".to_string()]), "{theme:?}");
        assert_eq!(edge_count(&h), edges, "{theme:?}: its leg with it");
        right_click(&mut h, diamond);
        let menu = |h: &Harness<'static, Shell>| -> Vec<String> {
            h.state().widgets().iter().filter_map(|w| w.id.strip_prefix("workspace.canvas.menu.")).map(str::to_string).collect()
        };
        assert_eq!(menu(&h), ["reconnect-end", "remove", "delete"], "{theme:?}");
        press(&mut h, "workspace.canvas.menu.remove");
        assert_eq!((links(&h).len(), edge_count(&h), node_ids(&h).len()), (1, edges - 3, cards - 1), "{theme:?}: off the diagram alone");
        let undo = |h: &mut Harness<'static, Shell>| {
            h.state_mut().session.as_mut().unwrap().undo().unwrap();
            h.run();
        };
        undo(&mut h);
        click(&mut h, diamond);
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        assert_eq!((links(&h).len(), edge_count(&h), node_ids(&h).len()), (1, edges - 3, cards - 1), "{theme:?}: Delete does the same");
        undo(&mut h);
        for by_key in [false, true] {
            if by_key {
                click(&mut h, diamond);
                key(&mut h, egui::Key::Delete, egui::Modifiers::SHIFT);
            } else {
                right_click(&mut h, diamond);
                press(&mut h, "workspace.canvas.menu.delete");
            }
            assert_eq!(links(&h).len(), 1, "{theme:?}: asked first");
            assert_eq!(delete_title(&h), "Delete Adoption(don, tom, rex) from the model?", "{theme:?}");
            press(&mut h, "workspace.explorer.delete.confirm");
            assert_eq!((links(&h).len(), edge_count(&h), node_ids(&h).len()), (0, edges - 3, cards - 1), "{theme:?}: gone with its figure");
            undo(&mut h);
        }
    }
}

/// A link of three, don, jim and rex, drawn with the Link tool, selected; its id.
fn adopted(h: &mut Harness<'static, Shell>, ids: &Ids) -> String {
    adoption(h, ids);
    pick(h, ids, &["card:don", "card:jim", "card:rex"]);
    h.key_press(egui::Key::Enter);
    h.run();
    selected(h).unwrap()
}

/// The ids of the end handles the canvas shows, line ends and leg ends, in the order it records them.
fn end_handles(h: &Harness<'static, Shell>) -> Vec<String> {
    let handle = |id: &str| id.starts_with("workspace.canvas.line-end.") || id.starts_with("workspace.canvas.leg-end.");
    h.state().widgets().iter().filter(|w| handle(&w.id)).map(|w| w.id.clone()).collect()
}

/// The card the target of the line `e` is at.
fn target_of(h: &Harness<'static, Shell>, e: &str) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let e = st.by_uuid(archforge_mof::Uuid::parse(e).unwrap()).unwrap();
    st.uuid(st.get(e, archforge_diagram::edge::TARGET).unwrap().as_ref().unwrap()).unwrap().to_string()
}

/// A line of `element` on the diagram `d` from `source` to `target`, made in the store as a file or a
/// merge may draw an element twice on one diagram, which no command does.
fn edge_in(st: &mut archforge_mof::Store, d: archforge_mof::Obj, element: archforge_mof::Obj, ends: [archforge_mof::Obj; 2]) -> archforge_mof::Obj {
    use archforge_diagram::edge;
    let e = st.create(archforge_diagram::EDGE).unwrap();
    for (prop, at) in [(edge::ELEMENT, element), (edge::SOURCE, ends[0]), (edge::TARGET, ends[1])] {
        st.set(e, prop, archforge_mof::Value::Ref(at)).unwrap();
    }
    st.push(d, archforge_diagram::diagram::EDGE, archforge_mof::Value::Ref(e)).unwrap();
    e
}

/// A leg of a link of three whose slot a merge emptied, or gave a second value, keeps its handle while
/// the link is selected, and dragged onto an object's card sets that end to the object, the same leg
/// following onto the card, in one step (AR-946).
#[test]
fn a_legs_handle_stays_and_mends_a_slot_a_merge_emptied_or_gave_a_second_value() {
    for second in [false, true] {
        let (mut h, mut ids) = family(ThemeKind::Light);
        with_tom(&mut h, &mut ids);
        let link = adopted(&mut h, &ids);
        let slot = {
            let st = h.state().session.as_ref().unwrap().doc();
            let l = st.by_uuid(archforge_mof::Uuid::parse(&link).unwrap()).unwrap();
            st.uuid(archforge_uml::links::end_slots(st, l)[1].unwrap()).unwrap().to_string()
        };
        let leg = edge_on(&h, &slot, &ids["diagram"]);
        merged(&mut h, &ids, |st, by_id| {
            let s = by_id(st, &slot);
            if second {
                let v = st.create(archforge_uml::INSTANCE_VALUE).unwrap();
                st.set(v, archforge_uml::instance_value::INSTANCE, archforge_mof::Value::Ref(by_id(st, &ids["rex"]))).unwrap();
                st.push(s, archforge_uml::slot::VALUE, archforge_mof::Value::Ref(v)).unwrap();
            } else {
                for v in st.list(s, archforge_uml::slot::VALUE).unwrap() {
                    st.destroy(v.as_ref().unwrap()).unwrap();
                }
            }
        });
        run(&mut h, "view.select", json!({ "ids": [link] }));
        h.run();
        let legs = ["workspace.canvas.leg-end.0", "workspace.canvas.leg-end.1", "workspace.canvas.leg-end.2"];
        assert_eq!(end_handles(&h), legs, "second value {second}: a handle on each leg");
        drag_handle(&mut h, &ids, "workspace.canvas.leg-end.1", "card:tom");
        assert_eq!((notice(&h), links(&h)), (None, vec!["Adoption(don, tom, rex)".to_string()]), "second value {second}");
        assert_eq!(target_of(&h, &leg), ids["card:tom"], "second value {second}: the same leg at tom's card");
        assert_eq!(h.state().session.as_ref().unwrap().undo_label(), Some("Reconnect link"), "second value {second}");
    }
}

/// A link a merge drew twice on one diagram keeps a handle at each end of each of its lines, the
/// first's under the usual ids and the next's under the same with `.1` after them; and a link of three
/// drawn twice keeps both of each leg's handles, none taking another's place. Dragged, either moves
/// the end, every line of it following (AR-946).
#[test]
fn a_link_drawn_twice_on_one_diagram_keeps_a_handle_on_each_drawing() {
    let (mut h, mut ids) = family(ThemeKind::Light);
    with_tom(&mut h, &mut ids);
    let parenthood = associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    let two = run(&mut h, "uml.link.add", json!({ "association": parenthood, "ends": [ids["don"], ids["jim"]] }));
    run(&mut h, "diagram.connect", json!({ "diagram": ids["diagram"], "element": two, "source": ids["card:don"], "target": ids["card:jim"] }));
    merged(&mut h, &ids, |st, by_id| {
        let (d, l) = (by_id(st, &ids["diagram"]), by_id(st, &two));
        let second = edge_in(st, d, l, [by_id(st, &ids["card:don"]), by_id(st, &ids["card:jim"])]);
        let bend = st.create(archforge_diagram::POINT).unwrap();
        st.set(bend, archforge_diagram::point::X, archforge_mof::Value::Real(310.0)).unwrap();
        st.set(bend, archforge_diagram::point::Y, archforge_mof::Value::Real(700.0)).unwrap();
        st.push(second, archforge_diagram::edge::WAYPOINT, archforge_mof::Value::Ref(bend)).unwrap();
    });
    run(&mut h, "view.select", json!({ "ids": [two] }));
    h.run();
    let ends = ["source", "target", "source.1", "target.1"].map(|k| format!("workspace.canvas.line-end.{k}"));
    assert_eq!(end_handles(&h), ends, "a handle at each end of each line");
    drag_handle(&mut h, &ids, "workspace.canvas.line-end.target.1", "card:tom");
    assert_eq!((notice(&h), links(&h)), (None, vec!["don —father/son— tom".to_string()]));
    let three = adopted(&mut h, &ids);
    merged(&mut h, &ids, |st, by_id| {
        let (d, l) = (by_id(st, &ids["diagram"]), by_id(st, &three));
        let shown = archforge_diagram::grid::bounds_of(st, archforge_diagram::commands::nodes_showing(st, d, l)[0]);
        let diamond = st.create(archforge_diagram::NODE).unwrap();
        st.set(diamond, archforge_diagram::node::ELEMENT, archforge_mof::Value::Ref(l)).unwrap();
        let (x, y, width, height) = (300.0, 700.0, shown.width, shown.height);
        for (prop, v) in [
            (archforge_diagram::node::X, x),
            (archforge_diagram::node::Y, y),
            (archforge_diagram::node::WIDTH, width),
            (archforge_diagram::node::HEIGHT, height),
        ] {
            st.set(diamond, prop, archforge_mof::Value::Real(v)).unwrap();
        }
        st.push(d, archforge_diagram::diagram::NODE, archforge_mof::Value::Ref(diamond)).unwrap();
        let slots = archforge_uml::links::end_slots(st, l);
        let cards = ["card:don", "card:jim", "card:rex"].map(|c| by_id(st, &ids[c]));
        for (slot, card) in slots.into_iter().zip(cards) {
            edge_in(st, d, slot.unwrap(), [diamond, card]);
        }
    });
    run(&mut h, "view.select", json!({ "ids": [three] }));
    h.run();
    let mut legs = end_handles(&h);
    legs.sort();
    let each = ["0", "0.1", "1", "1.1", "2", "2.1"].map(|k| format!("workspace.canvas.leg-end.{k}"));
    assert_eq!(legs, each, "both of each leg's handles");
    drag_handle(&mut h, &ids, "workspace.canvas.leg-end.1.1", "card:tom");
    assert_eq!((notice(&h), links(&h).contains(&"Adoption(don, tom, rex)".to_string())), (None, true));
}

/// Delete on a link's line takes the link from the model and leaves its objects; an object's card
/// taken off a diagram takes its links' lines there and leaves the links.
#[test]
fn delete_on_a_links_line_takes_the_link() {
    let (mut h, ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    let before = edge_count(&h);
    draw(&mut h, &ids, "card:don", "card:jim");
    let edge = edge_on(&h, &selected(&h).unwrap(), &ids["diagram"]);
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [] })).unwrap();
    h.run();
    let at = point_on_edge(&h, archforge_mof::Uuid::parse(&edge).unwrap());
    click(&mut h, at);
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!((links(&h).len(), edge_count(&h), node_ids(&h).len()), (0, before, 3));
    assert!(painted_has(&h, "Link removed"), "{:?}", painted(&h));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    let don = card(&h, &ids, "card:don");
    click(&mut h, don);
    key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    assert_eq!((links(&h).len(), edge_count(&h), node_ids(&h).len()), (1, before, 2));
}

/// An object dragged from Models onto a diagram brings the lines of its links to the objects the
/// diagram shows, and its leg of a 3-ary link whose diamond is there, in the one step that places it.
#[test]
fn an_object_dropped_on_a_diagram_brings_its_links() {
    let (mut h, ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    adoption(&mut h, &ids);
    draw(&mut h, &ids, "card:don", "card:jim");
    pick(&mut h, &ids, &["card:don", "card:jim", "card:rex"]);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let edges = edge_count(&h);
    run(&mut h, "diagram.unplace", json!({ "nodes": [ids["card:don"]] }));
    h.run();
    assert_eq!(edge_count(&h), edges - 2, "its line and its leg went with its card");
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [ids["don"]] })).unwrap();
    h.state_mut().explorer.focused = true;
    h.run();
    let row = rect_of(&h, &format!("workspace.explorer.row.{}", ids["don"])).center();
    let empty = rect_of(&h, "workspace.canvas").left_top() + egui::vec2(160.0, 600.0);
    drag(&mut h, row, empty);
    assert_eq!((notice(&h), edge_count(&h)), (None, edges));
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(edge_count(&h), edges - 2, "one step");
}

const END: &str = "workspace.properties.link.end";

fn in_properties(h: &mut Harness<'static, Shell>) {
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
}

/// The objects Properties shows at the ends of the link selected.
fn at_ends(h: &Harness<'static, Shell>) -> Vec<String> {
    let selects: Vec<String> = h.state().widgets().iter().filter(|w| w.kind == "select" && w.id.starts_with(END)).map(|w| w.id.clone()).collect();
    selects.iter().filter_map(|id| texts_in(h, rect_of(h, id)).into_iter().next()).map(|(t, _)| t).collect()
}

/// The cards the line of `element` joins.
fn joined(h: &Harness<'static, Shell>, element: &str, ids: &Ids) -> [String; 2] {
    let edge = edge_on(h, element, &ids["diagram"]);
    let st = h.state().session.as_ref().unwrap().doc();
    let e = st.by_uuid(archforge_mof::Uuid::parse(&edge).unwrap()).unwrap();
    [archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET]
        .map(|end| st.uuid(st.get(e, end).unwrap().as_ref().unwrap()).unwrap().to_string())
}

/// An object typed and picked in the list of an end goes there in one undo step, its line with it, and
/// undo and redo take both back and forth. A comparison shows the one change, the link's. Backspace in
/// the open list corrects what is typed and never deletes the link.
#[test]
fn an_end_picked_in_properties_moves_with_its_line() {
    use archforge_notations::differences::{Area, ChangeKind, classified};
    let (mut h, mut ids) = family(ThemeKind::Light);
    with_tom(&mut h, &mut ids);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    draw(&mut h, &ids, "card:don", "card:jim");
    in_properties(&mut h);
    let link = selected(&h).unwrap();
    let (before, was) = (rows_now(&h), h.state().session.as_ref().unwrap().revision());
    press(&mut h, &format!("{END}.1"));
    super::use_case_contexts::reads_as_a_text_field(&mut h);
    for c in "tomb".chars() {
        h.event(egui::Event::Text(c.into()));
        h.run();
    }
    h.ctx.memory_mut(|m| m.focused().into_iter().for_each(|id| m.surrender_focus(id)));
    h.state_mut().canvas.focused = true;
    key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let moved = (["don : Person", "tom : Person"].map(str::to_string).to_vec(), [ids["card:don"].clone(), ids["card:tom"].clone()]);
    let unmoved = (["don : Person", "jim : Person"].map(str::to_string).to_vec(), [ids["card:don"].clone(), ids["card:jim"].clone()]);
    let now = |h: &Harness<'static, Shell>| (at_ends(h), joined(h, &link, &ids));
    assert_eq!(now(&h), moved);
    assert_eq!(h.state().session.as_ref().unwrap().revision(), was + 1);
    let found = classified(&archforge_notations::NOTATIONS, &before, &rows_now(&h), |_| {}).unwrap();
    let in_the_model: Vec<_> = found.iter().filter(|d| d.area == Area::Model).map(|d| (d.id.to_string(), d.kind, d.name.as_deref())).collect();
    assert_eq!(in_the_model, [(link.clone(), ChangeKind::Changed, Some("don —father/son— tom"))]);
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(now(&h), unmoved);
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    h.run();
    assert_eq!(now(&h), moved);
}

#[test]
fn a_links_line_diamond_and_legs_show_its_panel() {
    let (mut h, ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    adoption(&mut h, &ids);
    draw(&mut h, &ids, "card:don", "card:jim");
    let binary = selected(&h).unwrap();
    pick(&mut h, &ids, &["card:don", "card:jim", "card:rex"]);
    key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let walk = selected(&h).unwrap();
    in_properties(&mut h);
    let slots: Vec<String> = {
        let st = h.state().session.as_ref().unwrap().doc();
        let l = st.by_uuid(archforge_mof::Uuid::parse(&walk).unwrap()).unwrap();
        archforge_uml::links::end_slots(st, l).into_iter().map(|s| st.uuid(s.unwrap()).unwrap().to_string()).collect()
    };
    let on_line =
        |h: &Harness<'static, Shell>, element: &str| point_on_edge(h, archforge_mof::Uuid::parse(&edge_on(h, element, &ids["diagram"])).unwrap());
    let diamond = rect_of(&h, &format!("workspace.canvas.node.{}", node_on(&h, &walk, &ids["diagram"]))).center();
    let two = (binary.clone(), "Link · in package Family · model", vec!["don : Person", "jim : Person"]);
    let three = (walk, "Link of Adoption · in package Family · model", vec!["don : Person", "jim : Person", "rex : Dog"]);
    let mut places = vec![(on_line(&h, &binary), &two), (diamond, &three)];
    places.extend(slots.iter().map(|s| (on_line(&h, s), &three)));
    for (at, (link, kind, objects)) in places {
        archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [] })).unwrap();
        h.run();
        click(&mut h, at);
        assert_eq!((selected(&h).as_ref(), at_ends(&h)), (Some(link), objects.iter().map(|o| o.to_string()).collect()), "{at:?}");
        assert!(painted_has(&h, kind), "{kind}: {:?}", painted(&h));
    }
}

#[test]
fn a_links_ends_only_read_while_a_version_shows() {
    let (mut h, ids) = family(ThemeKind::Light);
    associate(&mut h, &ids, "", ["Person", "Person"], ["father", "son"]);
    draw(&mut h, &ids, "card:don", "card:jim");
    in_properties(&mut h);
    let link = selected(&h).unwrap();
    let host = std::sync::Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let earlier = rows_now(&h);
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(earlier.clone()));
    assert_eq!(h.state().viewing(), Some("c1"));
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": [link] })).unwrap();
    h.run_steps(3);
    assert_eq!(at_ends(&h), ["don : Person", "jim : Person"]);
    press(&mut h, &format!("{END}.1"));
    assert!(h.state().panels.menu.is_none() && !h.state().widgets().iter().any(|w| w.id.starts_with(&format!("{END}.1."))), "no list");
    assert_eq!(*rows_now(&h), *earlier);
}

/// An attribute retyped below a value an object sets goes through: the object's card gets a badge, and
/// its package's Properties list what is wrong; undone, both go (AR-939).
#[test]
fn retyping_an_attribute_badges_the_object_whose_value_no_longer_fits() {
    let (mut h, made) = family(ThemeKind::Light);
    let age = run(&mut h, "uml.attribute.add", json!({ "class": made["Person"], "name": "age", "type": "Integer" }));
    run(&mut h, "uml.slot.set", json!({ "object": made["don"], "feature": age, "values": ["42"] }));
    run(&mut h, "view.select", json!({ "ids": [made["package"]] }));
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    let marked = |h: &Harness<'static, Shell>| -> (Vec<String>, Vec<String>) {
        let badges = ids(h).into_iter().filter_map(|i| i.strip_prefix("workspace.canvas.problem.").map(String::from)).collect();
        (badges, painted(h).into_iter().filter(|t| t.starts_with("Problems") || t.contains("which is no")).collect())
    };
    assert_eq!(marked(&h), (vec![], vec![]));
    run(&mut h, "uml.attribute.set", json!({ "attribute": age, "type": "Boolean" }));
    h.run();
    let (badges, said) = marked(&h);
    assert_eq!(badges, [made["card:don"].clone()], "don's card, not jim's");
    assert_eq!(said, ["Problems · 1", "Commerce platform › Family › don sets Commerce platform › Family › Person › age to 42, which is no Boolean"]);
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    h.run();
    assert_eq!(marked(&h), (vec![], vec![]));
}
