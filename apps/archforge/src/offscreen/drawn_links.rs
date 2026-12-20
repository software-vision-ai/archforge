//! Links drawn between objects with the Link tool (AR-965), each on an object diagram [`sample`]
//! fills and drawn there by the presses, drags and clicks a person makes ([`reach`]); and the
//! Properties of one so drawn (AR-966).

use serde_json::json;

use super::{Screen, sample_open, sample_run, versions};
use archforge_ui_egui::Shell;
use archforge_ui_egui::state::{Explorer, Panel};

type Harness = egui_kittest::Harness<'static, Shell>;

pub(super) const SCREENS: [Screen; 8] = [
    Screen::WorkspaceLinkFigure,
    Screen::WorkspaceLinkAdorned,
    Screen::WorkspaceLinkNary,
    Screen::WorkspaceLinkChoosing,
    Screen::WorkspaceLinkDrawing,
    Screen::WorkspaceLinkProperties,
    Screen::WorkspaceLinkNaryProperties,
    Screen::WorkspaceLinkEnd,
];

const IN_PROPERTIES: [Screen; 3] = [Screen::WorkspaceLinkProperties, Screen::WorkspaceLinkNaryProperties, Screen::WorkspaceLinkEnd];

/// An association's name, the classes it joins and the roles of its ends.
type Association = (&'static str, &'static [&'static str], &'static [&'static str]);
/// An object's name, its class and its card's place and width.
type Object = (&'static str, &'static str, [i32; 3]);

/// Don and Josh of UML 2.5.1's Figure 9.30, two Persons.
const PERSONS: &[Object] = &[("Don", "Person", [60, 90, 200]), ("Josh", "Person", [440, 90, 200])];
const PARENTHOOD: Association = ("", &["Person", "Person"], &["father", "son"]);
const FRAMES: Association = ("frames", &["Window", "Area"], &["", "outline"]);
const RECORD: Association = ("Record", &["Year", "Team", "Player"], &["season", "team", "goalie"]);

/// The objects and associations of `screen`'s diagram, and the zoom it is shown at.
fn parts(screen: Screen) -> (&'static [Object], &'static [Association], f32) {
    match screen {
        Screen::WorkspaceLinkAdorned => (&[("", "Window", [60, 90, 200]), ("medium", "Area", [440, 90, 220])], &[FRAMES], 2.0),
        Screen::WorkspaceLinkNary | Screen::WorkspaceLinkDrawing => {
            (&[("y2025", "Year", [100, 100, 200]), ("bears", "Team", [640, 100, 200]), ("ana", "Player", [370, 380, 200])], &[RECORD], 1.4)
        }
        Screen::WorkspaceLinkProperties => (&[("", "Window", [60, 120, 200]), ("medium", "Area", [420, 120, 200])], &[FRAMES], 1.0),
        Screen::WorkspaceLinkNaryProperties => {
            (&[("y2025", "Year", [40, 100, 180]), ("bears", "Team", [440, 100, 180]), ("ana", "Player", [240, 360, 180])], &[RECORD], 1.0)
        }
        Screen::WorkspaceLinkEnd => (
            &[
                ("Don", "Person", [60, 100, 180]),
                ("Josh", "Person", [420, 100, 180]),
                ("Amy", "Employee", [60, 300, 220]),
                ("Rex", "Dog", [420, 300, 180]),
            ],
            &[("parenthood", &["Person", "Person"], &["father", "son"])],
            1.0,
        ),
        Screen::WorkspaceLinkChoosing => (
            PERSONS,
            &[PARENTHOOD, ("mentoring", &["Person", "Person"], &["mentor", "pupil"]), ("friendship", &["Person", "Person"], &["", ""])],
            1.4,
        ),
        _ => (PERSONS, &[PARENTHOOD], 2.0),
    }
}

/// The package Links with the classes, associations and objects of `screen`, the objects' cards on
/// its object diagram, and no link yet.
pub(super) fn sample(shell: &mut Shell, screen: Screen) -> Result<(), String> {
    let (objects, associations, zoom) = parts(screen);
    let package = sample_run(shell, "uml.package.add", json!({ "name": "Links" }))?;
    let mut classes = std::collections::BTreeMap::new();
    for (_, class, _) in objects {
        if !classes.contains_key(class) {
            classes.insert(*class, sample_run(shell, "uml.class.add", json!({ "package": package, "name": class }))?);
        }
    }
    if let (Some(employee), Some(person)) = (classes.get("Employee"), classes.get("Person")) {
        sample_run(shell, "uml.generalization.add", json!({ "specific": employee, "general": person }))?;
    }
    for (name, joined, roles) in associations {
        let ends: Vec<&String> = joined.iter().filter_map(|c| classes.get(c)).collect();
        let a = match ends[..] {
            [from, to] => sample_run(shell, "uml.association.add", json!({ "from": from, "to": to, "name": name }))?,
            _ => sample_run(shell, "uml.association.add-nary", json!({ "classes": ends, "name": name }))?,
        };
        for (end, role) in roles.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
            sample_run(shell, "uml.association.set-end", json!({ "association": a, "end": end, "role": role }))?;
        }
        if screen == Screen::WorkspaceLinkAdorned {
            sample_run(shell, "uml.association.set-end", json!({ "association": a, "end": 1, "navigable": true }))?;
        }
    }
    let called = if screen == Screen::WorkspaceLinkFigure { "Father and son" } else { "Links" };
    let diagram = sample_run(
        shell,
        "diagram.add",
        json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": called, "type": archforge_uml::OBJECT_DIAGRAM_TYPE }),
    )?;
    for (name, class, [x, y, width]) in objects {
        let o = sample_run(shell, "uml.object.add", json!({ "package": package, "name": name, "classifiers": [classes.get(class)] }))?;
        sample_run(shell, "diagram.place", json!({ "diagram": diagram, "element": o, "x": x, "y": y, "width": width }))?;
    }
    sample_open(shell, &diagram, zoom, egui::Vec2::ZERO)?;
    if IN_PROPERTIES.contains(&screen) {
        shell.explorer.expanded.extend(archforge_mof::Uuid::parse(&package));
        shell.state.show_explorer(Explorer::Models);
        shell.state.show_panel(Panel::Properties);
    }
    Ok(())
}

fn card(h: &Harness, name: &str) -> Result<egui::Pos2, String> {
    let st = h.state().session.as_ref().ok_or("the screen needs a session")?.doc();
    let object = st
        .alive()
        .find(|o| archforge_uml::objects::is_object(st, *o) && archforge_core::name_of(st, *o) == name)
        .ok_or_else(|| format!("no object {name:?}"))?;
    let node = archforge_diagram::views_of(st, object).2.into_iter().next().ok_or("its card")?;
    let id = format!("workspace.canvas.node.{}", st.uuid(node).map_err(|e| e.to_string())?);
    let w = h.state().widgets().iter().find(|w| w.id == id).cloned().ok_or_else(|| format!("no control {id} was drawn"))?;
    Ok(egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0))
}

fn button(h: &mut Harness, at: egui::Pos2, pressed: bool) {
    h.event(egui::Event::PointerMoved(at));
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
}

/// A click at `at`, both its events in one frame: frames between them would make it a long press.
fn click(h: &mut Harness, at: egui::Pos2) {
    button(h, at, true);
    button(h, at, false);
    h.run();
}

pub(super) fn reach(h: &mut Harness, screen: Screen) -> Result<(), String> {
    versions::click(h, "workspace.tools.object-link")?;
    let cards = parts(screen).0.iter().map(|(name, ..)| card(h, name)).collect::<Result<Vec<_>, _>>()?;
    match (screen, &cards[..]) {
        (Screen::WorkspaceLinkNary | Screen::WorkspaceLinkNaryProperties | Screen::WorkspaceLinkDrawing, [first, .., last]) => {
            let picked = if screen == Screen::WorkspaceLinkDrawing { &cards[..cards.len() - 1] } else { &cards[..] };
            for at in picked {
                click(h, *at);
            }
            if screen == Screen::WorkspaceLinkDrawing {
                h.event(egui::Event::PointerMoved(*last));
                h.run();
                return Ok(());
            }
            h.key_press(egui::Key::Enter);
            h.run();
            if screen == Screen::WorkspaceLinkNary {
                click(h, egui::pos2(first.x, last.y));
            }
        }
        (_, [from, to, ..]) => {
            button(h, *from, true);
            h.run();
            h.event(egui::Event::PointerMoved(*to));
            h.run();
            button(h, *to, false);
            h.run();
            if screen == Screen::WorkspaceLinkEnd {
                versions::click(h, "workspace.properties.link.end.1")?;
            } else if matches!(screen, Screen::WorkspaceLinkFigure | Screen::WorkspaceLinkAdorned) {
                click(h, egui::pos2((from.x + to.x) / 2.0, from.y + 260.0));
            }
        }
        _ => return Err("the sample's cards".into()),
    }
    h.event(egui::Event::PointerGone);
    h.run();
    Ok(())
}
