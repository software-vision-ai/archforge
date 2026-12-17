//! Links on a structure diagram (AR-965): a link's name underlined at the middle of its line, or
//! over its diamond, where its association's name would be.

use serde_json::json;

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
