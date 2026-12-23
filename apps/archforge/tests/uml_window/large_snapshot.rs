use std::time::Instant;

use serde_json::json;

use super::*;

const OBJECTS: usize = 500;
const ROW: usize = 25;

fn open_snapshot(h: &mut Harness<'static, Shell>) -> archforge_mof::Uuid {
    let id = |v: serde_json::Value| v["id"].as_str().unwrap_or_default().to_string();
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |c: &str, p: serde_json::Value| id(s.execute(c, &p).unwrap_or_else(|e| panic!("{c}: {e:?}")).value);
    let package = run("uml.package.add", json!({ "name": "Snapshot" }));
    let person = run("uml.class.add", json!({ "package": package, "name": "Person" }));
    for (name, ty) in [("name", "String"), ("age", "Integer"), ("email", "String")] {
        run("uml.attribute.add", json!({ "class": person, "name": name, "type": ty }));
    }
    let knows = run("uml.association.add", json!({ "from": person, "to": person, "name": "knows" }));
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let d = run("diagram.add", json!({ "kind": kind, "element": package, "name": "Snapshot", "type": archforge_uml::OBJECT_DIAGRAM_TYPE }));
    let mut objects = Vec::with_capacity(OBJECTS);
    for i in 0..OBJECTS {
        let o = run("uml.object.add", json!({ "package": package, "name": format!("p{i}"), "classifiers": [person] }));
        for (feature, value) in [("name", format!("Person {i}")), ("age", format!("{}", 20 + i % 50)), ("email", format!("p{i}@example.com"))] {
            run("uml.slot.set", json!({ "object": o, "feature": feature, "values": [value] }));
        }
        let (x, y) = ((i % ROW) * 340, (i / ROW) * 220);
        run("diagram.place", json!({ "diagram": d, "element": o, "x": x, "y": y, "width": 260 }));
        objects.push(o);
    }
    for i in 0..OBJECTS {
        for j in [(i + 1) % OBJECTS, (i + ROW) % OBJECTS] {
            run("uml.link.add", json!({ "association": knows, "ends": [objects[i], objects[j]] }));
        }
    }
    run("diagram.connect-all", json!({ "diagram": d }));
    let d = archforge_mof::Uuid::parse(&d).unwrap();
    archforge_ui_egui::canvas::open(h.state_mut(), d);
    (h.state_mut().state.explorer_collapsed, h.state_mut().state.panel_collapsed) = (true, true);
    h.run();
    d
}

fn cards(h: &Harness<'static, Shell>, d: archforge_mof::Uuid) -> Vec<archforge_diagram::Rect> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_shell_api::canvas::refs(st, st.by_uuid(d).unwrap(), archforge_diagram::diagram::NODE)
        .into_iter()
        .map(|n| archforge_diagram::grid::bounds_of(st, n))
        .collect()
}

#[test]
fn arrange_and_whole_diagram_show_a_large_snapshot_whole() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let d = open_snapshot(&mut h);
    let placed = cards(&h, d);
    let arrange = rect_of(&h, "workspace.tools.arrange").center();
    click(&mut h, arrange);
    h.run();
    let arranged = cards(&h, d);
    let (left, top) = arranged.iter().fold((f64::MAX, f64::MAX), |m, c| (m.0.min(c.x), m.1.min(c.y)));
    let (right, bottom) = arranged.iter().fold((f64::MIN, f64::MIN), |m, c| (m.0.max(c.x + c.width), m.1.max(c.y + c.height)));
    let (width, height) = (right - left, bottom - top);
    assert!(height <= 3.0 * width, "{width} wide, {height} tall");
    for (i, a) in arranged.iter().enumerate() {
        for b in &arranged[i + 1..] {
            assert!(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y, "{a:?} over {b:?}");
        }
    }
    let c = &h.state().canvas;
    assert!(c.zoom < archforge_shell_api::canvas::ZOOM_RANGE.0 && c.zoom >= archforge_shell_api::canvas::FIT_LEAST, "fitted at {}", c.zoom);
    assert_eq!(c.notice, None);
    let canvas = rect_of(&h, "workspace.canvas");
    let view = archforge_shell_api::canvas::View { origin: canvas.min, pan: c.pan, zoom: c.zoom };
    assert!(arranged.iter().all(|card| canvas.contains_rect(view.rect(card))), "every card inside {canvas:?}");
    key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
    assert_eq!(cards(&h, d), placed, "undone in one step");
}

#[test]
fn the_zoom_buttons_step_back_out_to_the_fitted_zoom_and_no_further() {
    use archforge_shell_api::canvas::{ZOOM_RANGE, ZOOM_STEP};
    for (window, steps, past_ten) in [(egui::vec2(1000.0, 620.0), 2, false), (egui::vec2(1440.0, 900.0), 1, true)] {
        let mut h = workspace_harness(ThemeKind::Light, window);
        open_snapshot(&mut h);
        let arrange = rect_of(&h, "workspace.tools.arrange").center();
        click(&mut h, arrange);
        h.run();
        let fitted = h.state().canvas.zoom;
        assert!(fitted < ZOOM_RANGE.0 && (fitted * ZOOM_STEP.powi(steps) > ZOOM_RANGE.0) == past_ten, "{window:?}: {fitted}");
        let press = |h: &mut Harness<'static, Shell>, button: &str| {
            let at = rect_of(h, button).center();
            click(h, at);
            h.run();
            h.state().canvas.zoom
        };
        for _ in 0..steps {
            press(&mut h, "workspace.zoom.in");
        }
        for _ in 1..steps {
            press(&mut h, "workspace.zoom.out");
        }
        assert_eq!(h.state().canvas.notice, None, "{window:?}: above the fitted zoom the package stays open");
        let back = press(&mut h, "workspace.zoom.out");
        assert!((back - fitted).abs() < 1e-6, "{window:?}: back on {fitted}: {back}");
        let again = press(&mut h, "workspace.zoom.out");
        assert!((again - fitted).abs() < 1e-6, "{window:?}: no further than {fitted}: {again}");
    }
}

#[test]
fn a_diagram_too_large_to_show_whole_says_why() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |c: &str, p: serde_json::Value| {
            s.execute(c, &p).unwrap_or_else(|e| panic!("{c}: {e:?}")).value["id"].as_str().unwrap_or_default().to_string()
        };
        let package = run("uml.package.add", json!({ "name": "Far" }));
        let d = run("diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Far apart" }));
        for x in [0, 400_000] {
            run("diagram.note", json!({ "diagram": d, "text": "far", "x": x, "y": 0 }));
        }
        archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&d).unwrap());
        h.run();
        let fit = rect_of(&h, "workspace.minimap.fit").center();
        click(&mut h, fit);
        h.run();
        assert_eq!(h.state().canvas.zoom, archforge_shell_api::canvas::FIT_LEAST, "{theme:?}");
        let said = "This diagram is too large to show whole even at 1 %, so what is nearest its middle is shown.";
        assert_eq!(h.state().canvas.notice.as_deref(), Some(said), "{theme:?}");
        assert!(rect_of(&h, "workspace.canvas.notice").width() > 0.0, "{theme:?}: drawn");
        // One of the notes in sight, not the empty space between them (AR-762).
        let c = &h.state().canvas;
        let seen = [0.0, 400_000.0].map(|x| (0.0..=c.size.x).contains(&(c.pan.x + x * c.zoom)));
        assert!(seen.contains(&true), "{theme:?}: {:?}", (c.pan, c.zoom));
    }
}

fn picture(h: &mut Harness<'static, Shell>, dir: &std::path::Path, name: &str) {
    let path = dir.join(format!("{name}.png"));
    h.render().unwrap().save(&path).unwrap();
    println!("{}", path.display());
}

#[test]
#[ignore = "writes pictures to the folder ARCHFORGE_PICTURES names"]
fn pictures_of_a_large_snapshot_arranged() {
    let dir = std::path::PathBuf::from(std::env::var("ARCHFORGE_PICTURES").expect("ARCHFORGE_PICTURES names a folder"));
    std::fs::create_dir_all(&dir).unwrap();
    for (theme, tag) in [(ThemeKind::Light, "light"), (ThemeKind::Dark, "dark")] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        open_snapshot(&mut h);
        picture(&mut h, &dir, &format!("placed-fitted-{tag}"));
        let arrange = rect_of(&h, "workspace.tools.arrange").center();
        click(&mut h, arrange);
        h.run();
        picture(&mut h, &dir, &format!("arranged-fitted-{tag}"));
        println!("{tag}: fitted at {:.3}, notice {:?}", h.state().canvas.zoom, h.state().canvas.notice);
        let near = h.state().session.as_ref().zip(h.state().canvas.active).and_then(|(s, d)| {
            let st = s.doc();
            archforge_shell_api::canvas::diagram_bounds(st, s.view(), st.by_uuid(d)?)
        });
        let top_left = near.map_or(egui::Vec2::ZERO, |b| b.min.to_vec2());
        (h.state_mut().canvas.zoom, h.state_mut().canvas.pan) = (0.5, egui::vec2(40.0, 80.0) - top_left * 0.5);
        h.run();
        picture(&mut h, &dir, &format!("arranged-near-{tag}"));
    }
}

#[test]
#[ignore = "a timing, to run with --release"]
fn arranging_a_large_snapshot_is_timed() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let d = open_snapshot(&mut h);
    let placed = cards(&h, d);
    let mut runs = Vec::new();
    for _ in 0..7 {
        let s = h.state_mut().session.as_mut().unwrap();
        let t = Instant::now();
        let out = s.execute("diagram.arrange", &json!({ "diagram": d.to_string() })).unwrap();
        runs.push(t.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(out.value["arranged"], OBJECTS, "every card arranged");
        let arranged = cards(&h, d);
        let moved = arranged.iter().zip(&placed).filter(|(a, b)| (a.x, a.y) != (b.x, b.y)).count();
        assert!(moved > OBJECTS * 9 / 10, "the cards moved: {moved}");
        h.state_mut().session.as_mut().unwrap().undo().unwrap();
        assert_eq!(cards(&h, d), placed, "undone in one step");
    }
    let mut sorted = runs.clone();
    sorted.sort_by(f64::total_cmp);
    println!(
        "diagram.arrange on {OBJECTS} cards and {} lines: median {:.1} ms, range {:.1} to {:.1} ms, runs {runs:.1?}",
        2 * OBJECTS,
        sorted[3],
        sorted[0],
        sorted[6]
    );
}
