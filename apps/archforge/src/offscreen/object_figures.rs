//! UML 2.5.1's five figures of objects, slots, values and links, 9.28 to 9.32 (AR-960), each built
//! by its screen's sample through the commands an agent uses, 9.30's link apart ([`link`]), and every
//! text `diagram.get` gives for it compared with what the specification prints.

use serde_json::{Value, json};

use super::*;

/// A card as the specification prints it: its header, the value under the header, and its rows.
type Card = (&'static str, Option<&'static str>, &'static [&'static str]);

/// A figure's number, the screen that builds it, its cards, and the texts at the two ends of each
/// line, copied from the specification's page 129. Each line runs from the first card to the second.
type Figure = (&'static str, Screen, &'static [Card], &'static [[Option<&'static str>; 2]]);

const FIGURES: [Figure; 5] = [
    ("9.28", Screen::WorkspaceObjectValue, &[("streetName : String", Some("“S. Crown Street”"), &[])], &[]),
    ("9.29", Screen::WorkspaceObjectSlots, &[("myAddress : Address", None, &["streetName = “S. Crown Street”", "streetNumber: Integer = 381"])], &[]),
    ("9.30", Screen::WorkspaceLinkFigure, &[("Don : Person", None, &[]), ("Josh : Person", None, &[])], &[[Some("father"), Some("son")]]),
    ("9.31", Screen::WorkspaceSlotRowFigure, &[(":Window", None, &["size = medium"]), ("medium : Area", None, &[])], &[]),
    ("9.32", Screen::WorkspaceSlotPathFigure, &[(":Window", None, &[]), ("medium : Area", None, &[])], &[[None, Some("size")]]),
];

/// `printed` as Archforge writes it: straight quotes, and a space on each side of the colon.
fn written(printed: &str) -> String {
    let straight = printed.replace(['“', '”'], "\"");
    match straight.split_once(':') {
        Some((name, of)) => format!("{} : {}", name.trim_end(), of.trim_start()).trim_start().to_string(),
        None => straight,
    }
}

/// Draws the figure's link as an agent does, `uml.link.add` then `diagram.connect`: the screen's
/// sample leaves it to the Link tool.
fn link(shell: &mut Shell, diagram: &str) {
    let drawn = shell.session.as_mut().unwrap().execute("diagram.get", &json!({ "diagram": diagram })).unwrap().value;
    let of = |key: &str| drawn["nodes"].as_array().unwrap().iter().map(|n| n[key].clone()).collect::<Vec<_>>();
    let st = shell.session.as_ref().unwrap().doc();
    let association = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::ASSOCIATION)).unwrap();
    let association = st.uuid(association).unwrap().to_string();
    let link = sample_run(shell, "uml.link.add", json!({ "association": association, "ends": of("element") })).unwrap();
    let nodes = of("id");
    sample_run(shell, "diagram.connect", json!({ "diagram": diagram, "element": link, "source": nodes[0], "target": nodes[1] })).unwrap();
}

/// Each figure has the specification's cards and lines, no other, and every text on them. The value
/// of Figure 9.28 is written after `=` behind the header, the other of the two forms §9.8.4 gives.
#[test]
fn the_specifications_object_figures_say_what_it_prints() {
    for (number, screen, cards, lines) in FIGURES {
        let (mut shell, _) = prepared(ThemeKind::Light, screen).unwrap();
        let diagram = shell.canvas.active.unwrap().to_string();
        if screen == Screen::WorkspaceLinkFigure {
            link(&mut shell, &diagram);
        }
        let drawn = shell.session.as_mut().unwrap().execute("diagram.get", &json!({ "diagram": diagram })).unwrap().value;
        let read = |list: &str, keys: &[&str]| -> Vec<Value> {
            drawn[list].as_array().unwrap().iter().map(|o| keys.iter().map(|k| o[*k].clone()).collect()).collect()
        };
        let cards: Vec<Value> = cards
            .iter()
            .map(|(header, value, rows)| {
                let title = [Some(*header), *value].into_iter().flatten().map(written).collect::<Vec<_>>().join(" = ");
                json!([title, rows.iter().map(|r| written(r)).collect::<Vec<_>>(), true])
            })
            .collect();
        assert_eq!(read("nodes", &["title", "rows", "rows_fit"]), cards, "Figure {number}: its cards, whole");
        let at = |card: usize| drawn["nodes"][card]["id"].clone();
        let lines: Vec<Value> = lines.iter().map(|ends| json!([null, ends, at(0), at(1)])).collect();
        let read = read("edges", &["title", "texts", "source", "target"]);
        assert_eq!(read, lines, "Figure {number}: its lines, none with a name, from the first card to the second");
    }
}
