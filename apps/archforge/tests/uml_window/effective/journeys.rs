//! The story's acceptance journeys (399-M), each run end to end as a modeller or an agent goes
//! through it, over the helpers of the tests of Effective contents: Decision 7's journeys 2 to 5,
//! which the earlier subtasks' tests prove only in parts, Decision 8's layout cases 5 and 6,
//! Decision 14's verification additions in the window, and one fixture read by an agent and in
//! the window alike. Journeys 1 and 6 and layout cases 1 to 4 are proved where their subtasks'
//! tests are.

use std::collections::BTreeSet;

use super::*;

/// How many objects the open project's model holds: what a temporary object would add to.
fn objects(h: &Harness<'static, Shell>) -> usize {
    h.state().session.as_ref().unwrap().doc().alive().count()
}

/// The model's rows, the history and the count of objects: what anything kept from a result would
/// change.
fn stored(h: &Harness<'static, Shell>) -> ((u64, u64, Option<String>, Option<String>), Arc<archforge_mof::rows::Rows>, usize) {
    (history(h), rows_now(h), objects(h))
}

/// The scene shown, card by card: each card's name, rows and origin, and each line's ends by name.
fn contents(h: &Harness<'static, Shell>) -> (Vec<(String, Vec<String>, Option<String>)>, Vec<(String, String)>) {
    let (scene, _) = scene(h);
    let cards = scene.cards();
    let lines =
        scene.lines().iter().map(|l| (cards[l.ends[0]].card.title.text().into_owned(), cards[l.ends[1]].card.title.text().into_owned())).collect();
    (cards.iter().map(|c| (c.card.title.text().into_owned(), rows_on(&scene, &c.card.title.text()), c.origin.clone())).collect(), lines)
}

/// Draws frames until the active tab publishes a scene other than `old`, calling `each` on every
/// frame drawn on the way, the last included.
fn frames_until_replaced(h: &mut Harness<'static, Shell>, old: &Arc<dyn Arranged>, each: impl Fn(&Harness<'static, Shell>)) {
    for _ in 0..2000 {
        h.run();
        each(h);
        if matches!(reading(h), Standing::Published { drawing: Drawing::Scene(ref s), .. } if !Arc::ptr_eq(s, old)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("no new scene published");
}

/// 399-M, in light and dark (Decision 7 journey 2): trying to drag, rename, delete, cut or paste a
/// result changes nothing in the model, its authored layout or its history, and each try says why
/// in the one sentence (AR-883). Order dragged with Select stays where the result put it, and the
/// view with it, the sentence said once as the drag starts; a double click on its name says it, and
/// the typing and Enter after it rename nothing and say nothing more, nor does a double click on a
/// row; Delete is refused saying it; ⌘V and ⌘X, by their keys and as the system sends them, make
/// nothing and say it, while Paste and Cut chosen as a menu chooses them are off and say nothing.
/// Throughout, the band says the contents are read only and Properties that the result is. A drag
/// on the empty canvas, panning, zooming and picking another result say nothing; opening Shared's
/// Order then returning still works, and leaving finds the model as it was.
#[test]
fn trying_to_edit_a_result_changes_nothing_and_inspecting_goes_on() {
    use archforge_ui_egui::actions::{CUT, PASTE};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, shared_order) = shared_placed(theme);
        inspecting(&mut h);
        let order = pick_card(&mut h, "Order");
        let before = stored(&h);
        let unchanged = |h: &Harness<'static, Shell>, what: &str| {
            assert_eq!(stored(h), before, "{theme:?}: {what} changed nothing");
            assert!(painted_in_turn(h, &[HEADING]), "{theme:?}: after {what} the band says the contents are read only");
            assert!(painted_in_turn(h, &["Order", "Effective result · Read only"]), "{theme:?}: after {what} Properties says the result is");
        };
        // Each try that says why it changed nothing is cleared for the next.
        let said = |h: &mut Harness<'static, Shell>, what: &str| {
            assert_eq!(h.state().canvas.notice.as_deref(), Some(READ_ONLY), "{theme:?}: {what} says why it changed nothing");
            h.state_mut().canvas.notice = None;
        };
        let silent = |h: &Harness<'static, Shell>, what: &str| assert_eq!(h.state().canvas.notice, None, "{theme:?}: {what} says nothing");
        let (at, shown) = (card_on_screen(&h, "Order"), view(&h));
        let (from, primary, none) = (at.center(), egui::PointerButton::Primary, egui::Modifiers::NONE);
        h.event(egui::Event::PointerMoved(from));
        h.event(egui::Event::PointerButton { pos: from, button: primary, pressed: true, modifiers: none });
        h.run();
        h.event(egui::Event::PointerMoved(from + egui::vec2(80.0, 40.0)));
        h.run();
        said(&mut h, "a drag on a card as it starts");
        let to = from + egui::vec2(160.0, 80.0);
        h.event(egui::Event::PointerMoved(to));
        h.run();
        silent(&h, "the drag going on");
        h.event(egui::Event::PointerButton { pos: to, button: primary, pressed: false, modifiers: none });
        h.run();
        silent(&h, "the drag let go");
        assert_eq!((card_on_screen(&h, "Order"), view(&h)), (at, shown), "{theme:?}: the card and the view stay");
        unchanged(&h, "a drag");
        double_click(&mut h, egui::pos2(at.center().x, at.top() + 24.0));
        said(&mut h, "a double click on the card's name");
        h.event(egui::Event::Text("Purchase".into()));
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        assert_eq!(card_key(&h, "Order").0, order, "{theme:?}: Order is still Order");
        silent(&h, "typing and Enter");
        double_click(&mut h, egui::pos2(at.center().x, at.bottom() - 12.0));
        silent(&h, "a double click on a row");
        unchanged(&h, "a rename in place");
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        said(&mut h, "Delete");
        unchanged(&h, "Delete");
        key(&mut h, egui::Key::V, egui::Modifiers::COMMAND);
        said(&mut h, "⌘V");
        h.event(egui::Event::Paste("Invoice".into()));
        h.run();
        said(&mut h, "a paste as the system sends it");
        key(&mut h, egui::Key::X, egui::Modifiers::COMMAND);
        said(&mut h, "⌘X");
        h.event(egui::Event::Cut);
        h.run();
        said(&mut h, "a cut as the system sends it");
        for (row, what) in [(PASTE, "Paste chosen"), (CUT, "Cut chosen")] {
            assert!(!archforge_ui_egui::actions::available(h.state(), row), "{theme:?}: {what} is off");
            archforge_ui_egui::actions::run(h.state_mut(), row);
            h.run();
            silent(&h, what);
        }
        unchanged(&h, "a paste");
        let canvas = rect_of(&h, "workspace.canvas");
        drag(&mut h, egui::pos2(canvas.left() + 24.0, canvas.bottom() - 120.0), egui::pos2(canvas.left() + 104.0, canvas.bottom() - 80.0));
        silent(&h, "a drag on the empty canvas");
        let centre = canvas.center();
        h.event(egui::Event::PointerMoved(centre));
        let (unit, delta, modifiers) = (egui::MouseWheelUnit::Point, egui::vec2(0.0, -60.0), egui::Modifiers::NONE);
        h.event(egui::Event::MouseWheel { unit, delta, modifiers, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
        h.run();
        assert_ne!(view(&h).0, shown.0, "{theme:?}: the wheel pans");
        silent(&h, "the wheel");
        let zoom = view(&h).1;
        h.event(egui::Event::Zoom(1.2));
        h.run();
        assert!(view(&h).1 > zoom, "{theme:?}: a pinch zooms");
        silent(&h, "a pinch");
        pick_card(&mut h, "Invoice");
        pick_card(&mut h, "Order");
        silent(&h, "picking Invoice and Order");
        open_source(&mut h, shared_order);
        assert_eq!((h.state().canvas.active, selection(&h)), (Some(shared_d), vec![shared_order]), "{theme:?}: the source opened");
        let back = rect_of(&h, RETURN).center();
        click(&mut h, back);
        h.run();
        assert_eq!((h.state().canvas.active, scene(&h).1), (Some(sales_d), Some(order)), "{theme:?}: back on Order");
        unchanged(&h, "inspecting");
        toggle(&mut h);
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!(stored(&h), before, "{theme:?}: the model, its layout and its history as they were");
    }
}

/// 399-M, in light and dark (Decision 7 journey 3): an edit of Shared's Order made through its
/// source action updates the result's contents and its findings together. Shared's Order gains
/// placedAt with no type, where Sales's Order types it Date. On Return, while the request is held,
/// the band says the findings are pending over the last scene and never says its findings; once
/// it answers, Order's placedAt reads Type unresolved in the same frame as the band says one check
/// is unresolved, naming placedAt, and never one without the other. Undone on Shared's tab, the
/// authored workflow's, and inspected again, the result and its findings are those of the
/// revision the Undo left: placedAt : Date, and no unresolved check.
#[test]
fn a_source_edit_updates_contents_and_findings_together_and_its_undo_inspects_as_that_revision() {
    let (row_new, status_new, status_old) = ("+ placedAt : Type unresolved", "Not fully verified · 1 unresolved check", "No unresolved checks");
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, order) = shared_placed(theme);
        let (gate, _) = gated(&mut h, true);
        gate.store(true, Ordering::SeqCst);
        inspecting(&mut h);
        let result = pick_card(&mut h, "Order");
        let (first, _) = scene(&h);
        let rows = rows_on(&first, "Order");
        assert!(rows.contains(&"+ placedAt : Date".to_string()) && painted_has(&h, status_old), "{theme:?}: {:?}", painted(&h));
        gate.store(false, Ordering::SeqCst);
        open_source(&mut h, order);
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}: on Shared's diagram");
        made(&mut h, "uml.attribute.add", json!({ "class": order.to_string(), "name": "placedAt" }));
        h.run();
        let back = rect_of(&h, RETURN).center();
        click(&mut h, back);
        h.run();
        assert_eq!(h.state().canvas.active, Some(sales_d), "{theme:?}: back on Sales's tab");
        assert!(matches!(reading(&h), Standing::Updating { last: Some(ref s) } if Arc::ptr_eq(s, &first)), "{theme:?}: {:?}", reading(&h));
        let texts = painted(&h);
        assert!(texts.iter().any(|t| t == "Refreshing · Findings pending"), "{theme:?}: findings pending in {texts:?}");
        assert!(!texts.iter().any(|t| t == status_old), "{theme:?}: the last findings are not said while it updates");
        gate.store(true, Ordering::SeqCst);
        // While it updates, the findings are pending whatever scene is drawn under them; once it
        // answers, the edit's row and its finding come in the same frame.
        let together = |h: &Harness<'static, Shell>| {
            let texts = painted(h);
            let has = |want: &str| texts.iter().any(|t| t == want);
            if matches!(reading(h), Standing::Updating { .. }) {
                let pending = has("Refreshing · Findings pending") && !has(status_new) && !has(status_old);
                assert!(pending, "{theme:?}: findings pending alone while it updates: {texts:?}");
            } else {
                assert_eq!(has(row_new), has(status_new), "{theme:?}: the row and its finding in the same frame: {texts:?}");
            }
        };
        frames_until_replaced(&mut h, &first, together);
        h.run();
        together(&h);
        let (edited, selected) = scene(&h);
        assert!(rows_on(&edited, "Order").contains(&row_new.to_string()), "{theme:?}: the edit in the result");
        assert_eq!(selected, Some(result.clone()), "{theme:?}: Order still selected");
        let Standing::Published { verification, .. } = reading(&h) else { panic!("{theme:?}: {:?}", reading(&h)) };
        assert_eq!(verification.checks, Checks::NotFullyVerified { unresolved: 1 }, "{theme:?}");
        assert!(verification.unsettled[0].contains("Sales › Order › placedAt"), "{theme:?}: {:?}", verification.unsettled);
        gate.store(false, Ordering::SeqCst);
        open_source(&mut h, order);
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}: on Shared's tab again");
        archforge_ui_egui::actions::run(h.state_mut(), archforge_ui_egui::actions::UNDO);
        h.run();
        let back = rect_of(&h, RETURN).center();
        click(&mut h, back);
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { .. }), "{theme:?}: asked again at the revision the Undo left");
        gate.store(true, Ordering::SeqCst);
        frames_until_replaced(&mut h, &edited, together);
        h.run();
        let (undone, selected) = scene(&h);
        assert_eq!((rows_on(&undone, "Order"), selected), (rows, Some(result)), "{theme:?}: Order as the Undo left it, still selected");
        let Standing::Published { verification, .. } = reading(&h) else { panic!("{theme:?}: {:?}", reading(&h)) };
        assert_eq!(verification, checked(), "{theme:?}: and its findings");
        assert!(painted_has(&h, status_old) && !painted_has(&h, status_new), "{theme:?}: {:?}", painted(&h));
    }
}

/// 399-M, in light and dark (Decision 7 journey 4, Decision 8 layout case 2): entering and leaving
/// Effective contents again and again, picking a result and moving the view each time, keeps the
/// authored diagram as stored, routed line and all, adds no object and no undo step, and each
/// leaving gives back the authored view and selection.
#[test]
fn changing_modes_again_and_again_keeps_the_authored_diagram_and_the_history() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d) = whole_package(theme);
        let [order, invoice] = ["Order", "Invoice"].map(|name| class_in(&h, "Sales", name));
        let at = json!({ "diagram": sales_d.to_string(), "element": invoice.to_string(), "x": 480, "y": 160, "width": 200, "height": 120 });
        made(&mut h, "diagram.place", at);
        let line = made(&mut h, "uml.association.add", json!({ "from": order.to_string(), "to": invoice.to_string() }));
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute("diagram.connect-all", &json!({ "diagram": sales_d.to_string() })).unwrap();
        let edge = s.doc().uuid(archforge_diagram::views_of(s.doc(), s.doc().by_uuid(line).unwrap()).1[0]).unwrap();
        s.execute("diagram.route", &json!({ "edge": edge.to_string(), "points": [{ "x": 400, "y": 120 }, { "x": 560, "y": 120 }] })).unwrap();
        h.run();
        let card = node_on_diagram(&h, order, sales_d);
        select(&mut h, &[card]);
        let authored_view = (egui::vec2(40.0, 30.0), 1.25);
        set_view(&mut h, authored_view);
        let before = (stored(&h), authored(&h));
        for round in 0..4 {
            toggle(&mut h);
            answered(&mut h);
            fitted(&mut h);
            pick_card(&mut h, ["Order", "Invoice", "Money"][round % 3]);
            set_view(&mut h, (egui::vec2(12.0 * round as f32, -8.0), 0.9));
            assert_eq!(stored(&h), before.0, "{theme:?}: round {round}, while the result shows");
            toggle(&mut h);
            assert!(!effective(&h, sales_d), "{theme:?}: round {round}, left");
            assert_eq!((view(&h), selection(&h)), (authored_view, vec![card]), "{theme:?}: round {round}, the authored view back");
            assert_eq!((stored(&h), authored(&h)), before, "{theme:?}: round {round}, the diagram as stored, nothing added");
        }
    }
}

/// 399-M, in light and dark (Decision 7 journey 5): Sales merging Shared, whose Orders each hold
/// `positive` with another expression, is not fully verified with one unresolved check, and the
/// band says so, never that nothing is unresolved, while each card is picked, the keyboard walks
/// the results, Properties lists Order's two sources, and Shared's Order is opened and returned
/// from. The merged structure drawn is no proof that the constraints agree.
#[test]
fn an_unverified_merge_keeps_its_unresolved_count_while_results_are_picked_and_sources_followed() {
    let status = "Not fully verified · 1 unresolved check";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, shared_order) = shared_placed(theme);
        let sales_order = class_in(&h, "Sales", "Order");
        for (class, expression) in [(sales_order, "total > 0"), (shared_order, "total >= 1")] {
            made(
                &mut h,
                "uml.constraint.add",
                json!({ "context": class.to_string(), "name": "positive", "expression": expression, "constrained": [] }),
            );
        }
        h.run();
        inspecting(&mut h);
        let unverified = |h: &Harness<'static, Shell>, after: &str| {
            let Standing::Published { verification, .. } = reading(h) else { panic!("{theme:?}: after {after}: {:?}", reading(h)) };
            assert_eq!(verification.checks, Checks::NotFullyVerified { unresolved: 1 }, "{theme:?}: after {after}");
            let texts = painted(h);
            assert!(texts.iter().any(|t| t == status), "{theme:?}: after {after}, said in {texts:?}");
            assert!(!texts.iter().any(|t| t == "No unresolved checks"), "{theme:?}: after {after}, never said verified");
            verified_said(h, status);
        };
        unverified(&h, "entering");
        assert!(rows_on(&scene(&h).0, "Order").iter().any(|r| r.contains("positive")), "{theme:?}: the merged constraint drawn");
        for name in ["Order", "Invoice", "Money"] {
            pick_card(&mut h, name);
            unverified(&h, &format!("picking {name}"));
        }
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, egui::pos2(canvas.left() + 24.0, canvas.bottom() - 120.0));
        tab_into_the_scene(&mut h, theme);
        unverified(&h, "Tab into the results");
        for _ in 0..2 {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
            unverified(&h, "an arrow");
        }
        let order = pick_card(&mut h, "Order");
        assert!(painted_in_turn(&h, &["Order", "Effective result · Read only", "Sources · 2"]), "{theme:?}: {:?}", painted(&h));
        unverified(&h, "reading Order's sources");
        open_source(&mut h, shared_order);
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}: on Shared's Order");
        let back = rect_of(&h, RETURN).center();
        click(&mut h, back);
        h.run();
        assert_eq!((h.state().canvas.active, scene(&h).1), (Some(sales_d), Some(order)), "{theme:?}: back on Order");
        unverified(&h, "following Shared's Order and returning");
    }
}

/// 399-M, in light and dark (Decision 8 layout case 5): disconnected and cyclic results are
/// arranged within the budget, and no outcome alters the authored document. A result past its
/// limit says the limit and offers no result; Sales holding A, B and C, whose dependencies run A to
/// B to C and back to A, beside Order and Invoice, which nothing joins, is drawn whole, its three
/// lines among the cards, no two cards over each other; Archive, empty, says it has no effective
/// contents. While each shows and after leaving it, the model's rows, its objects and the history
/// are as they were.
#[test]
fn disconnected_and_cyclic_results_are_arranged_and_no_outcome_alters_the_authored_document() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, _) = sales_open(theme);
        let [a, b, c] = ["A", "B", "C"].map(|name| made(&mut h, "uml.class.add", json!({ "package": sales.to_string(), "name": name })));
        for (client, supplier) in [(a, b), (b, c), (c, a)] {
            made(&mut h, "uml.dependency.add", json!({ "client": client.to_string(), "supplier": supplier.to_string() }));
        }
        let archive = made(&mut h, "uml.package.add", json!({ "name": "Archive" }));
        let archive_d = own_diagram(h.state_mut().session.as_mut().unwrap(), archive);
        h.run();
        let before = stored(&h);
        let kept = |h: &Harness<'static, Shell>, case: &str| assert_eq!(stored(h), before, "{theme:?}: {case}");
        let limit = LimitReached { resource: Resource::ResultRecords, attempted: 50_001, cap: 50_000 };
        let own = std::mem::replace(&mut uml_of_mut(h.state_mut()).effective, Worker::new(move |_, _| Err(Failure::Limit(limit))));
        toggle(&mut h);
        let texts = answered(&mut h);
        assert!(matches!(reading(&h), Standing::Failed(_)), "{theme:?}: {:?}", reading(&h));
        let named = "The result exceeds a supported limit: 50,001 records of the result, at most 50,000 allowed.";
        assert!(texts.iter().any(|t| t.starts_with(named)), "{theme:?}: the limit said in {texts:?}");
        kept(&h, "past the limit");
        toggle(&mut h);
        kept(&h, "leaving the limit");
        uml_of_mut(h.state_mut()).effective = own;
        toggle(&mut h);
        if matches!(reading(&h), Standing::Failed(_)) {
            let again = rect_of(&h, RETRY).center();
            click(&mut h, again);
        }
        answered(&mut h);
        fitted(&mut h);
        let (cards, lines) = contents(&h);
        let names: BTreeSet<&str> = cards.iter().map(|(name, ..)| name.as_str()).collect();
        assert_eq!(names, BTreeSet::from(["A", "B", "C", "Invoice", "Order"]), "{theme:?}: every element, joined or not");
        let cycle: BTreeSet<(&str, &str)> = lines.iter().map(|(from, to)| (from.as_str(), to.as_str())).collect();
        assert_eq!(cycle, BTreeSet::from([("A", "B"), ("B", "C"), ("C", "A")]), "{theme:?}: the cycle's lines");
        let (scene_now, _) = scene(&h);
        let places: Vec<_> = scene_now.cards().iter().map(|c| (c.card.title.text().into_owned(), c.place)).collect();
        for (i, (one, p)) in places.iter().enumerate() {
            for (other, q) in &places[i + 1..] {
                let apart = p.x + p.width <= q.x || q.x + q.width <= p.x || p.y + p.height <= q.y || q.y + q.height <= p.y;
                assert!(apart, "{theme:?}: {one} {p:?} and {other} {q:?} overlap");
            }
        }
        kept(&h, "the graph arranged");
        toggle(&mut h);
        kept(&h, "leaving the graph");
        archforge_ui_egui::canvas::open(h.state_mut(), archive_d);
        h.run();
        toggle(&mut h);
        answered(&mut h);
        assert!(matches!(reading(&h), Standing::Published { drawing: Drawing::Empty, .. }), "{theme:?}: {:?}", reading(&h));
        assert_eq!(said(&h), vec![EMPTY], "{theme:?}: said empty, no failure");
        kept(&h, "the empty result");
        toggle(&mut h);
        kept(&h, "leaving the empty result");
    }
}

/// 399-M, in light and dark (Decision 8 layout case 6): after Effective contents were entered and
/// left, entered again and the project saved while they show, the rows handed to be stored are
/// the authored model's, and nothing was handed over for the mode switches alone. The project
/// opened again from those rows holds them unchanged, draws the same result, and is not marked
/// unsaved after showing and leaving it; nor is it after the version kept from those rows shows
/// its result and current work is back.
#[test]
fn saved_reopened_and_versioned_after_a_mode_switch_the_stored_model_holds_no_temporary_layout() {
    use archforge_ui_egui::Saved;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, _, _) = shared_placed(theme);
        let host = Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        h.run();
        let (before, handed) = (stored(&h), host.written.lock().unwrap().len());
        inspecting(&mut h);
        let result = contents(&h);
        pick_card(&mut h, "Order");
        set_view(&mut h, (egui::vec2(37.0, -21.0), 0.8));
        toggle(&mut h);
        toggle(&mut h);
        answered(&mut h);
        assert_eq!((stored(&h), host.written.lock().unwrap().len()), (before.clone(), handed), "{theme:?}: nothing handed over to store");
        h.state_mut().save();
        h.run();
        host.saves.lock().unwrap().pop().expect("a save").0.send(Ok(Saved::Version { hash: Some("c1".into()) })).unwrap();
        h.run_steps(3);
        let dirty = |h: &Harness<'static, Shell>| h.state().session.as_ref().unwrap().is_dirty();
        assert!(!dirty(&h), "{theme:?}: saved");
        let written = host.written.lock().unwrap().last().map(|(_, rows)| Arc::new(rows.clone())).expect("rows written");
        assert_eq!(written, before.1, "{theme:?}: the rows stored are the authored model's");
        let again = archforge_ui_egui::Opened {
            name: "Commerce platform".into(),
            path: "/tmp/Again.archforge".into(),
            model: Some(written.clone()),
            ..Default::default()
        };
        h.state_mut().open_project(again);
        h.run();
        archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
        h.run();
        let reopened = (rows_now(&h), objects(&h));
        assert_eq!(reopened, (written.clone(), before.2), "{theme:?}: reopened as stored");
        inspecting(&mut h);
        answered(&mut h);
        assert_eq!(contents(&h), result, "{theme:?}: the same result from the stored model");
        toggle(&mut h);
        assert_eq!(((rows_now(&h), objects(&h)), dirty(&h)), (reopened.clone(), false), "{theme:?}: the reopened project unchanged, saved");
        let handed = host.written.lock().unwrap().len();
        assert!(archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), DATE.into()));
        h.run_steps(3);
        answer_read(&mut h, &host, Ok(written.clone()));
        assert_eq!((h.state().viewing(), h.state().canvas.active), (Some("c1"), Some(sales_d)), "{theme:?}: the version shows Sales");
        toggle(&mut h);
        let texts = published(&mut h);
        assert!(texts.iter().any(|t| t == "Version of 7 Nov 12:40 · Read only · Sources stay in this version."), "{theme:?}: {texts:?}");
        answered(&mut h);
        assert_eq!(contents(&h), result, "{theme:?}: the version's result is the same");
        toggle(&mut h);
        assert!(h.state_mut().back_to_current_work());
        h.run();
        assert_eq!(((rows_now(&h), objects(&h)), dirty(&h)), (reopened, false), "{theme:?}: current work unchanged, saved");
        assert_eq!(host.written.lock().unwrap().len(), handed, "{theme:?}: nothing handed over to store");
    }
}

/// 399-M, in light and dark (Decision 14's verification additions): two diagrams of Sales showing
/// different elements give the same result, and each keeps its own view, selection and way back.
/// Sales's own diagram shows Order; Sales overview shows Invoice and Ledger, a class of Billing,
/// which Sales neither imports nor merges. Both draw Order, Invoice and Money, Money imported
/// and on neither diagram, never Ledger, each with the same rows and origins; each scope sentence
/// names its own diagram. Each tab is left at its own view with its own result selected, and each
/// comes back to it; the source opened from Sales overview returns to Sales overview. After
/// leaving both, the authored model, its objects and the history are as they were.
#[test]
fn two_diagrams_of_one_package_show_the_same_result_and_keep_their_own_views() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, _, shared_order) = shared_placed(theme);
        let sales = named(&h, archforge_uml::PACKAGE, "Sales");
        let billing = made(&mut h, "uml.package.add", json!({ "name": "Billing" }));
        let ledger = made(&mut h, "uml.class.add", json!({ "package": billing.to_string(), "name": "Ledger" }));
        let overview =
            made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales overview" }));
        let invoice = class_in(&h, "Sales", "Invoice");
        for (class, x) in [(invoice, 120), (ledger, 480)] {
            let at = json!({ "diagram": overview.to_string(), "element": class.to_string(), "x": x, "y": 160, "width": 200, "height": 120 });
            made(&mut h, "diagram.place", at);
        }
        h.run();
        let money = class_in(&h, "Finance", "Money");
        let st = h.state().session.as_ref().unwrap().doc();
        assert!(archforge_diagram::views_of(st, st.by_uuid(money).unwrap()).2.is_empty(), "{theme:?}: Money has no appearance");
        let before = stored(&h);
        inspecting(&mut h);
        let texts = painted(&h);
        let on_sales = contents(&h);
        let sales_view = (egui::vec2(37.0, -21.0), 0.8);
        let order = pick_card(&mut h, "Order");
        set_view(&mut h, sales_view);
        archforge_ui_egui::canvas::open(h.state_mut(), overview);
        h.run();
        inspecting(&mut h);
        let overview_texts = painted(&h);
        let on_overview = contents(&h);
        assert_eq!(on_overview, on_sales, "{theme:?}: the same result on both diagrams");
        let names: BTreeSet<&str> = on_sales.0.iter().map(|(name, ..)| name.as_str()).collect();
        assert_eq!(names, BTreeSet::from(["Invoice", "Money", "Order"]), "{theme:?}: Ledger's appearance adds nothing");
        let origin = on_sales.0.iter().find(|(name, ..)| name == "Money").and_then(|(.., origin)| origin.clone());
        assert_eq!(origin.as_deref(), Some("Imported"), "{theme:?}: Money imported");
        for (said, diagram) in [(&texts, "Sales"), (&overview_texts, "Sales overview")] {
            let scope = format!("Includes available elements not placed on {diagram}");
            assert!(said.contains(&scope), "{theme:?}: {scope} in {said:?}");
        }
        let overview_view = (egui::vec2(-50.0, 18.0), 1.1);
        let invoice_key = pick_card(&mut h, "Invoice");
        set_view(&mut h, overview_view);
        for (tab, left, picked) in [(sales_d, sales_view, &order), (overview, overview_view, &invoice_key)] {
            let header = rect_of(&h, &format!("workspace.tabs.{tab}")).center();
            click(&mut h, header);
            h.run();
            assert_eq!((h.state().canvas.active, view(&h)), (Some(tab), left), "{theme:?}: each tab at its own view");
            assert_eq!(scene(&h).1.as_ref(), Some(picked), "{theme:?}: each tab with its own result selected");
        }
        pick_card(&mut h, "Order");
        open_source(&mut h, shared_order);
        h.get_by_label("Return to Effective contents · Sales overview");
        let back = rect_of(&h, RETURN).center();
        click(&mut h, back);
        h.run();
        assert_eq!((h.state().canvas.active, view(&h)), (Some(overview), overview_view), "{theme:?}: back on Sales overview");
        assert_eq!(stored(&h), before, "{theme:?}: nothing changed while both show");
        for tab in [overview, sales_d] {
            archforge_ui_egui::canvas::open(h.state_mut(), tab);
            h.run();
            toggle(&mut h);
            assert!(!effective(&h, tab), "{theme:?}: left");
        }
        assert_eq!(stored(&h), before, "{theme:?}: the authored model, its objects and the history as they were");
    }
}

/// Calls the control channel's `method` with `params` as an agent does; gives its answer.
fn call(h: &mut Harness<'static, Shell>, method: &str, params: serde_json::Value) -> serde_json::Value {
    archforge_ui_egui::control::answer(h.state_mut(), method, &params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

/// Asks for the state of `request` until it no longer reads pending; gives the last answer.
fn settled(h: &mut Harness<'static, Shell>, request: &serde_json::Value) -> serde_json::Value {
    for _ in 0..2000 {
        let status = call(h, "uml.package.effective.status", json!({ "request": request }));
        if status["state"] != "pending" {
            return status;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("request {request} still pending");
}

/// The name of the member a card's row or a source's contribution shows: the name between the
/// metaclass and the path of a generic row, else what comes before a type or parameters.
fn member_named(text: &str) -> String {
    let text = text.trim_start_matches(['+', '-', '#', '~', ' ']);
    match text.split(" · ").nth(1) {
        Some(name) => name.to_string(),
        None => text.split(['(', ' ', ':']).next().unwrap_or_default().to_string(),
    }
}

/// A path's segments, its names joined by `by`.
fn segments(path: &str, by: &str) -> Vec<String> {
    path.split(by).map(str::to_string).collect()
}

/// 399-M (agent/UI parity): one fixture, read by an agent through the control channel and in the
/// window, says the same, paths compared by their segments, the agent's joined by `::` and the
/// window's by ` › `. Sales merges Shared and imports Finance, its Order and Shared's each holding
/// `positive` with another expression. A request an agent cancels while the worker holds it reads
/// failed, cancelled, changing nothing. Asked again, it is ready at the revision shown, with
/// Sales's path, not fully verified: the band's path and status, one unresolved check apart
/// from the merge's own, which only repeats it. Each card is an element counted, named by its
/// members' owner and drawing a row for each of them, its origin theirs; Properties lists each
/// card's sources, by path and origin, each giving the members whose sources the agent finds
/// there, at the same revision.
#[test]
fn an_agent_and_the_window_read_the_same_result_of_one_fixture() {
    let (mut h, _, _, shared_order) = shared_placed(ThemeKind::Light);
    let sales = named(&h, archforge_uml::PACKAGE, "Sales");
    let sales_order = class_in(&h, "Sales", "Order");
    for (class, expression) in [(sales_order, "total > 0"), (shared_order, "total >= 1")] {
        made(&mut h, "uml.constraint.add", json!({ "context": class.to_string(), "name": "positive", "expression": expression, "constrained": [] }));
    }
    let merge = {
        let st = h.state().session.as_ref().unwrap().doc();
        let merge = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE_MERGE)).unwrap();
        st.uuid(merge).unwrap().to_string()
    };
    h.run();
    let before = stored(&h);
    let (gate, _) = gated(&mut h, true);
    let pending = call(&mut h, "uml.package.effective.request", json!({ "package": sales.to_string() }));
    assert_eq!(pending["state"], "pending", "{pending}");
    call(&mut h, "uml.package.effective.cancel", json!({ "request": pending["request"] }));
    let cancelled = settled(&mut h, &pending["request"]);
    assert_eq!((&cancelled["state"], &cancelled["reason"]), (&json!("failed"), &json!("cancelled")), "{cancelled}");
    assert_eq!(stored(&h), before, "a cancel changes nothing");
    gate.store(true, Ordering::SeqCst);
    let asked = call(&mut h, "uml.package.effective.request", json!({ "package": sales.to_string() }));
    let ready = settled(&mut h, &asked["request"]);
    assert_eq!(ready["state"], "ready", "{ready}");
    let at = expected(&h);
    assert_eq!((&ready["context"]["history"], &ready["context"]["revision"]), (&at["history"], &at["revision"]), "at the revision shown");
    let request = &ready["request"];
    let page = |h: &mut Harness<'static, Shell>, method: &str, cursor: &serde_json::Value| {
        let page = call(h, method, json!({ "request": request, "cursor": cursor, "page_size": 100 }));
        assert_eq!(page["complete"], true, "{page}");
        page
    };
    let members = page(&mut h, "uml.package.effective.members", &ready["pages"]["members"])["members"].as_array().unwrap().clone();
    let findings = page(&mut h, "uml.package.effective.findings", &ready["pages"]["findings"])["findings"].as_array().unwrap().clone();
    // Each member with the routes of its sources: their owners' paths, origins and revisions.
    let mut routes: Vec<(String, Vec<String>, Vec<(Vec<String>, &str, serde_json::Value)>)> = Vec::new();
    let said: Vec<(String, Vec<String>)> = members
        .iter()
        .map(|m| {
            (m["path"].as_str().unwrap().to_string(), m["origins"].as_array().unwrap().iter().map(|o| o.as_str().unwrap().to_string()).collect())
        })
        .collect();
    for m in &members {
        let sources = page(&mut h, "uml.package.effective.sources", &m["pages"]["sources"])["sources"].as_array().unwrap().clone();
        let owners = sources.iter().map(|s| {
            let mut path = segments(s["path"].as_str().unwrap(), "::");
            path.pop();
            let route: Vec<&str> = s["route"].as_array().unwrap().iter().map(|r| r.as_str().unwrap()).collect();
            let origin = match route.first() {
                None => "Local",
                Some(first) if *first == merge => "Merged",
                Some(_) => "Imported",
            };
            (path, origin, s["inspected"].clone())
        });
        let owner = segments(m["path"].as_str().unwrap(), "::");
        routes.push((m["names"][0].as_str().unwrap().to_string(), owner, owners.collect()));
    }
    let unresolved = findings.iter().filter(|f| f["status"] == "unresolved" && f["subjects"] != json!([merge])).count();
    assert_eq!(unresolved, 1, "{findings:?}");

    inspecting(&mut h);
    let texts = answered(&mut h);
    assert_eq!(segments(band_path(&texts), " › "), segments(ready["path"].as_str().unwrap(), "::"), "the band's path");
    assert_eq!(ready["status"], "notFullyVerified");
    assert!(texts.iter().any(|t| *t == format!("Not fully verified · {unresolved} unresolved check")), "the band's status: {texts:?}");
    let (cards, _) = contents(&h);
    assert_eq!(ready["counts"]["elements"], cards.len(), "an element a card");
    assert_eq!(ready["counts"]["members"], members.len());
    for (name, rows, origin) in &cards {
        let own: Vec<_> = routes.iter().filter(|(_, owner, _)| owner.last() == Some(name)).collect();
        let mut drawn: Vec<String> = rows.iter().map(|r| member_named(r)).collect();
        let mut listed: Vec<String> = own.iter().map(|(member, ..)| member.clone()).collect();
        drawn.sort();
        listed.sort();
        assert_eq!(drawn, listed, "{name}: a row for each member");
        let words = ["Local", "Imported", "Merged"].into_iter().filter(|w| own.iter().any(|(.., by)| by.iter().any(|(_, o, _)| o == w)));
        let words = words.collect::<Vec<_>>().join(" + ");
        assert_eq!(origin.as_deref(), Some(words.as_str()), "{name}: its origin, as its members' sources are reached");
        let stated = ["local", "imported", "merged"]
            .into_iter()
            .filter(|w| said.iter().any(|(path, origins)| segments(path, "::").last() == Some(name) && origins.iter().any(|o| o == w)));
        let stated: Vec<String> = stated.map(|w| w[..1].to_uppercase() + &w[1..]).collect();
        assert_eq!(stated.join(" + "), words, "{name}: its origin, as the agent states its members'");
        pick_card(&mut h, name);
        let inspection = inspected(&h, 1);
        assert_eq!(inspection.sources.total, inspection.sources.sources.len(), "{name}: every source listed");
        let mut by_owner: Vec<(Vec<String>, &str)> = own.iter().flat_map(|(.., by)| by.iter().map(|(path, o, _)| (path.clone(), *o))).collect();
        by_owner.sort();
        by_owner.dedup();
        let mut shown: Vec<(Vec<String>, &str)> = inspection.sources.sources.iter().map(|s| (s.path.clone(), s.origin.as_str())).collect();
        shown.sort();
        assert_eq!(shown, by_owner, "{name}: its sources by path and origin");
        for s in &inspection.sources.sources {
            let mut gives: Vec<String> = s.contributions.iter().map(|c| member_named(&c.text)).collect();
            let mut found: Vec<String> =
                own.iter().filter(|(.., by)| by.iter().any(|(path, ..)| *path == s.path)).map(|(member, ..)| member.clone()).collect();
            gives.sort();
            found.sort();
            assert_eq!(gives, found, "{name}: what {:?} gives", s.path);
        }
    }
    let read_at = json!({ "history": at["history"], "revision": at["revision"] });
    assert!(routes.iter().flat_map(|(.., by)| by).all(|(.., inspected)| *inspected == read_at), "every source at the revision shown");
    assert_eq!(stored(&h), before, "reading changes nothing");
}

/// Agent/UI parity: an agent's request and a tab's are kept apart. While Sales's tab updates on a
/// worker held back, an agent asks for Shared. Each frame the tab draws while it updates leaves the
/// agent's request pending, and the tab keeps its own. Once the worker is let go, both complete:
/// the tab publishes Sales, and the agent's status answers Shared, ready.
#[test]
fn an_agents_request_for_another_package_completes_beside_a_tab_that_updates() {
    let (mut h, _, _, _) = sales_open(ThemeKind::Light);
    let shared = id(h.state_mut().session.as_mut().unwrap().execute("uml.package.add", &json!({ "name": "Shared" })).unwrap().value);
    h.run();
    let (gate, _) = gated(&mut h, true);
    toggle(&mut h);
    let tab = request_held(&h);
    let asked = call(&mut h, "uml.package.effective.request", json!({ "package": shared.to_string() }));
    assert_eq!(asked["state"], "pending", "{asked}");
    for _ in 0..5 {
        h.run();
    }
    let status = call(&mut h, "uml.package.effective.status", json!({ "request": asked["request"] }));
    assert_eq!(status["state"], "pending", "the agent's request, still its own: {status}");
    assert_eq!(request_held(&h), tab, "the tab keeps its request");
    assert!(matches!(reading(&h), Standing::Updating { .. }), "the tab updates: {:?}", reading(&h));
    gate.store(true, Ordering::SeqCst);
    let texts = answered(&mut h);
    assert_eq!(band_path(&texts), sales_path(&h), "the tab publishes Sales");
    let ready = settled(&mut h, &asked["request"]);
    assert_eq!((&ready["state"], &ready["context"]["package"]), (&json!("ready"), &json!(shared.to_string())), "{ready}");
    assert!(ready["path"].as_str().is_some_and(|path| path.ends_with("::Shared")), "Shared's own result: {ready}");
}

/// AR-876, in light and dark (Decision 7, 399-L): a constraint, a member with no row of its own, is
/// a generic row that names its owner by a path joined by ` › `, as every path in the window is,
/// on its card and under each source in Properties, where each source names its own owner. Sales
/// merging Shared, whose Orders each hold `positive`, draws one `positive` on Order's card under
/// Sales's Order, the result's owner; Properties lists it under Sales's Order as Sales's and under
/// Shared's Order as Shared's, never Sales's. The two `positive`s are one check that could not be
/// evaluated, which Properties lists as the Problems section words it, each path joined by ` › `
/// too: nothing in the window joins a path by `::`. An agent reads the same member and its sources
/// with `::`.
#[test]
fn a_constraints_row_joins_its_path_as_the_window_does_and_each_source_names_its_own_owner() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, shared_order) = shared_placed(theme);
        let (root, sales, sales_order) = (root_name(&h), named(&h, archforge_uml::PACKAGE, "Sales"), class_in(&h, "Sales", "Order"));
        for (class, expression) in [(sales_order, "total > 0"), (shared_order, "total >= 1")] {
            let p = json!({ "context": class.to_string(), "name": "positive", "expression": expression, "constrained": [] });
            made(&mut h, "uml.constraint.add", p);
        }
        h.run();
        let (in_sales, in_shared) = (format!("{root} › Sales › Order"), format!("{root} › Shared › Order"));
        let row = |owner: &str| format!("Constraint · positive · {owner}");
        inspecting(&mut h);
        let rows = rows_on(&scene(&h).0, "Order");
        assert!(rows.contains(&row(&in_sales)), "{theme:?}: on Order's card under the result's owner: {rows:?}");
        assert!(!rows.iter().any(|r| r.contains("::")), "{theme:?}: no path joined by `::` on the card: {rows:?}");
        pick_card(&mut h, "Order");
        let gives = |path: &str| {
            let source = inspected(&h, 1).sources.sources.into_iter().find(|s| s.path.join(" › ") == path);
            source.map(|s| s.contributions.into_iter().map(|c| c.text).collect::<Vec<_>>())
        };
        let own = vec!["placedAt : Date".to_string(), "total() : Money".to_string(), row(&in_sales)];
        assert_eq!(gives(&in_sales), Some(own), "{theme:?}: Sales's Order gives Sales's constraint");
        assert_eq!(gives(&in_shared), Some(vec!["id : Integer".to_string(), row(&in_shared)]), "{theme:?}: Shared's Order gives Shared's");
        let (local, merged) =
            ([&in_sales[..], "placedAt : Date", "total() : Money", &row(&in_sales)], [&in_shared[..], "id : Integer", &row(&in_shared)]);
        assert!(painted_in_turn(&h, &local) && painted_in_turn(&h, &merged), "{theme:?}: each under its own path: {:?}", painted(&h));
        let Standing::Published { verification, .. } = reading(&h) else { panic!("{theme:?}: {:?}", reading(&h)) };
        let check = format!("Package merge rule UML 2.5.1 §12.2.3.10 C1 could not be checked: {in_sales} › positive · {in_shared} › positive");
        assert_eq!(verification.unresolved, std::slice::from_ref(&check), "{theme:?}: the unresolved check joins its paths by ` › `");
        let texts = painted(&h);
        assert!(texts.contains(&check), "{theme:?}: Properties lists it whole: {texts:?}");
        assert!(!texts.iter().any(|t| t.contains("::")), "{theme:?}: no path joined by `::` anywhere in the window: {texts:?}");

        let asked = call(&mut h, "uml.package.effective.request", json!({ "package": sales.to_string() }));
        let ready = settled(&mut h, &asked["request"]);
        assert_eq!(ready["state"], "ready", "{theme:?}: {ready}");
        let page = |h: &mut Harness<'static, Shell>, method: &str, cursor: &serde_json::Value| {
            let page = call(h, method, json!({ "request": ready["request"], "cursor": cursor, "page_size": 100 }));
            assert_eq!(page["complete"], true, "{theme:?}: {page}");
            page
        };
        let members = page(&mut h, "uml.package.effective.members", &ready["pages"]["members"])["members"].clone();
        let positive = members.as_array().unwrap().iter().find(|m| m["names"] == json!(["positive"])).expect("the constraint's member");
        assert_eq!(positive["path"], format!("{root}::Sales::Order"), "{theme:?}: the agent reads its owner with `::`");
        let sources = page(&mut h, "uml.package.effective.sources", &positive["pages"]["sources"])["sources"].clone();
        let mut paths: Vec<&str> = sources.as_array().unwrap().iter().map(|s| s["path"].as_str().unwrap()).collect();
        paths.sort();
        assert_eq!(
            paths,
            [format!("{root}::Sales::Order::positive"), format!("{root}::Shared::Order::positive")],
            "{theme:?}: its sources' own paths"
        );
    }
}
