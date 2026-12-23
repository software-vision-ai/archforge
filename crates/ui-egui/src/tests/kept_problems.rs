use serde_json::json;

use super::*;

/// How often one more frame asks the sketch for its problems.
fn asked(h: &mut Harness<'static, Shell>) -> u32 {
    SKETCH_PROBLEMS.set(0);
    h.step();
    SKETCH_PROBLEMS.get()
}

/// Runs `command`, no frame drawn after it.
fn execute(h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value) {
    h.state_mut().session.as_mut().unwrap().execute(command, &params).unwrap();
}

/// Names the class of the card `node`, no frame drawn after it.
fn name(h: &mut Harness<'static, Shell>, node: &str, name: &str) {
    let class = {
        let st = h.state().session.as_ref().unwrap().doc();
        let node = st.by_uuid(archforge_mof::Uuid::parse(node).unwrap()).unwrap();
        st.uuid(crate::canvas::element_of(st, node, archforge_diagram::node::ELEMENT).unwrap()).unwrap()
    };
    execute(h, "sketch.class.rename", json!({ "class": class.to_string(), "name": name }));
}

/// Whether the last frame drew a problem's badge on the card `node`.
fn badged(h: &Harness<'static, Shell>, node: &str) -> bool {
    ids(h).contains(&format!("workspace.canvas.problem.{node}"))
}

/// The problems are looked for once a change (AR-912): a frame over the model as it was, panned,
/// zoomed or with another selection asks no notation for them, and a change, an undo, a redo and
/// another language ask once each, the badge and the words following in that same frame.
#[test]
fn a_frame_over_the_model_as_it_was_looks_for_no_problem() {
    let (mut h, d, a, _, _) = sketch_harness();
    assert_eq!([asked(&mut h), asked(&mut h), asked(&mut h)], [0; 3], "frames over the model as it was");
    h.state_mut().canvas.pan += egui::vec2(-40.0, -25.0);
    h.state_mut().canvas.zoom = 0.8;
    assert_eq!(asked(&mut h), 0, "panned and zoomed");
    execute(&mut h, "view.select", json!({ "ids": [a] }));
    assert_eq!(asked(&mut h), 0, "selected");
    assert!(!badged(&h, &a));
    name(&mut h, &a, "Faulty Party");
    assert_eq!((asked(&mut h), badged(&h, &a), asked(&mut h)), (1, true, 0), "a change");
    h.state_mut().session.as_mut().unwrap().undo().unwrap();
    assert_eq!((asked(&mut h), badged(&h, &a), asked(&mut h)), (1, false, 0), "undone");
    h.state_mut().session.as_mut().unwrap().redo().unwrap();
    assert_eq!((asked(&mut h), badged(&h, &a), asked(&mut h)), (1, true, 0), "redone");
    execute(&mut h, "view.select", json!({ "ids": [d] }));
    assert_eq!(asked(&mut h), 0, "the diagram selected");
    assert!(painted_has(&h, "Faulty Party: No description"), "listed in the diagram's Properties: {:?}", painted(&h));
    h.state_mut().state.language = "de".into();
    assert_eq!(asked(&mut h), 1, "another language");
    assert!(painted_has(&h, "Faulty Party: Keine Beschreibung"), "in its words: {:?}", painted(&h));
    assert_eq!(asked(&mut h), 0, "once");
    crate::i18n::set_language("en");
}

/// A project's rows as the host reads them, its diagram and the card on it of the class `named`.
fn stored(named: &str) -> (std::sync::Arc<archforge_mof::rows::Rows>, archforge_mof::Uuid, String) {
    let ids = test_ids();
    let mut s = NOTATIONS.new_project_session("Commerce platform", Box::new(move || ids())).unwrap();
    let mut run = |command: &str, p: serde_json::Value| s.execute(command, &p).unwrap().value["id"].as_str().unwrap().to_string();
    let package = run("sketch.package.add", json!({ "name": "sales" }));
    let class = run("sketch.class.add", json!({ "package": package, "name": named }));
    let d = run("diagram.add", json!({ "kind": SKETCH, "element": package }));
    let card = run("diagram.place", json!({ "diagram": d, "element": class, "x": 100, "y": 100, "width": 240, "height": 166 }));
    let (tables, junctions) = NOTATIONS.storage();
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    (std::sync::Arc::new(rows), archforge_mof::Uuid::parse(&d).unwrap(), card)
}

/// The problems shown are the shown model's own (AR-912), in every frame that shows it, the first
/// among them: a version whose class is in the place of the work's faulty one shows no badge, and
/// neither does another project; the work has its badge back with it, and a project closed leaves
/// none behind.
#[test]
fn another_model_shown_shows_none_of_the_problems_of_the_one_before() {
    let (rows, d, party) = stored("Party");
    let (mut h, host) = saving_harness(Some(crate::Opened { model: Some(rows.clone()), ..commerce() }), None);
    crate::canvas::open(h.state_mut(), d);
    let class = |h: &Harness<'static, Shell>| {
        let st = h.state().session.as_ref().unwrap().doc();
        crate::canvas::element_of(st, st.by_uuid(archforge_mof::Uuid::parse(&party).unwrap()).unwrap(), archforge_diagram::node::ELEMENT)
    };
    let (work, problems) = (class(&h), |h: &mut Harness<'static, Shell>| h.state_mut().cx(|cx| cx.problems.len()));
    name(&mut h, &party, "Faulty Party");
    h.step();
    assert!(badged(&h, &party), "the work's class has a problem");
    start_viewing(&mut h, "c1");
    host.reads.lock().unwrap().remove(0).1.send(Ok(rows)).unwrap();
    let mut frames = 0;
    for _ in 0..8 {
        h.step();
        if h.state().viewing().is_some() {
            frames += 1;
            assert_eq!(class(&h), work, "the version's class is where the work's is, so a problem kept of the work would badge it");
            assert!(painted_has(&h, "Party") && !badged(&h, &party), "frame {frames}: the version's card, no problem: {:?}", painted(&h));
        }
    }
    assert!(frames > 1, "the version shows");
    assert!(h.state_mut().back_to_current_work());
    h.step();
    assert!(badged(&h, &party), "back at the work");
    h.state_mut().open_project(project_named("Other"));
    for frame in 0..3 {
        assert_eq!(problems(&mut h), 0, "another project after {frame} frames");
        h.step();
    }
    h.state_mut().activate(0);
    h.step();
    assert!(badged(&h, &party), "the project again");
    h.state_mut().discard_tab(0, true);
    for frame in 0..3 {
        assert_eq!((shown_project(&h), problems(&mut h)), (Some(OTHER.into()), 0), "closed, the other project after {frame} frames");
        h.step();
    }
}

/// A version shown has its own problems from the first frame that shows it (AR-912), though it takes
/// the session's place late in that frame.
#[test]
fn a_version_shown_has_its_problems_in_its_first_frame() {
    let (rows, d, party) = stored("Faulty Party");
    let (mut h, host) = saving_harness(Some(crate::Opened { model: Some(rows.clone()), ..commerce() }), None);
    crate::canvas::open(h.state_mut(), d);
    h.step();
    assert!(badged(&h, &party), "the work");
    start_viewing(&mut h, "c1");
    host.reads.lock().unwrap().remove(0).1.send(Ok(rows)).unwrap();
    let mut frames = 0;
    for _ in 0..8 {
        h.step();
        if h.state().viewing().is_some() {
            frames += 1;
            assert!(badged(&h, &party), "frame {frames} of the version");
        }
    }
    assert!(frames > 1, "the version shows");
}
