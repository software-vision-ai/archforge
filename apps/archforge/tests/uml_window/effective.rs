//! Effective contents on a UML structure diagram's tab (399-A): the toggle enters and leaves them,
//! the band says what shows, each tab keeps its own views, and only the active tab asks for them;
//! the result's cards are drawn, fitted into view on the first entry (399-C1).

use archforge_mof::Uuid;
use archforge_shell_api::effective::Showing;
use archforge_uml_ui::snapshot::effective::{Failure, Progress, Worker};
use serde_json::json;

use super::*;

const TOGGLE: &str = "workspace.canvas.effective.toggle";
const STATUS: &str = "workspace.canvas.effective.status";
const SCOPE: &str = "workspace.canvas.effective.scope";
const HEADING: &str = "Effective contents · Whole package · Read only";

/// The id a command made.
fn id(v: serde_json::Value) -> Uuid {
    Uuid::parse(v["id"].as_str().unwrap()).unwrap()
}

/// A project whose package Sales holds Order and Invoice, placed on Sales's own diagram, which is
/// open: gives the harness, Sales, its diagram and the two cards.
fn sales_open(theme: ThemeKind) -> (Harness<'static, Shell>, Uuid, Uuid, [Uuid; 2]) {
    let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
    let (_, _, sales, sales_d) = first_and_sales(&mut h);
    let s = h.state_mut().session.as_mut().unwrap();
    let cards = [("Order", 120), ("Invoice", 480)].map(|(name, x)| {
        let class = id(s.execute("uml.class.add", &json!({ "package": sales.to_string(), "name": name })).unwrap().value);
        let at = json!({ "diagram": sales_d.to_string(), "element": class.to_string(), "x": x, "y": 160, "width": 200, "height": 120 });
        id(s.execute("diagram.place", &at).unwrap().value)
    });
    archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
    h.run();
    rest(&mut h);
    (h, sales, sales_d, cards)
}

/// Selects `ids`, as a click on them would.
fn select(h: &mut Harness<'static, Shell>, ids: &[Uuid]) {
    let ids: Vec<String> = ids.iter().map(Uuid::to_string).collect();
    archforge_ui_egui::testing::run(h.state_mut(), "view.select", json!({ "ids": ids })).unwrap();
    h.run();
}

/// What is selected, by id.
fn selection(h: &Harness<'static, Shell>) -> Vec<Uuid> {
    let s = h.state().session.as_ref().unwrap();
    s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect()
}

/// The canvas's pan and zoom.
fn view(h: &Harness<'static, Shell>) -> (egui::Vec2, f32) {
    (h.state().canvas.pan, h.state().canvas.zoom)
}

/// Sets the canvas's pan and zoom, as a drag and a pinch would, and draws them.
fn set_view(h: &mut Harness<'static, Shell>, (pan, zoom): (egui::Vec2, f32)) {
    (h.state_mut().canvas.pan, h.state_mut().canvas.zoom) = (pan, zoom);
    h.run();
}

/// Whether the tab `tab` shows Effective contents.
fn effective(h: &Harness<'static, Shell>, tab: Uuid) -> bool {
    h.state().canvas.effective.get(&tab).is_some_and(|v| matches!(v.showing, Showing::Effective { .. }))
}

/// Presses the toggle.
fn toggle(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, TOGGLE).center();
    click(h, at);
}

/// Draws frames until the active tab has a result published, UML's worker answering on its own
/// thread; gives the texts the last frame painted.
fn published(h: &mut Harness<'static, Shell>) -> Vec<String> {
    let tab = h.state().canvas.active.unwrap();
    for _ in 0..2000 {
        h.run();
        if h.state().canvas.effective.get(&tab).is_some_and(|v| v.published.is_some()) {
            return painted(h);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("no result published");
}

/// The band's path: the text painted after its heading.
fn band_path(texts: &[String]) -> &str {
    let at = texts.iter().position(|t| t == HEADING).unwrap_or_else(|| panic!("no heading in {texts:?}"));
    &texts[at + 1]
}

/// Sales's path as the model's root names it.
fn sales_path(h: &Harness<'static, Shell>) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let root = archforge_uml::commands::model(st).unwrap();
    format!("{}::Sales", archforge_core::name_of(st, root))
}

/// 399-A, in light and dark: the toggle on Sales's own diagram enters Effective contents. Nothing is
/// selected, the authored cards are gone, and the band is painted and recorded: what shows, Sales's
/// path once the result is published, and the scope sentence naming the diagram. The first entry
/// shows the result fitted into view, never the authored view. Leaving puts back the authored pan,
/// zoom and selection; entering again, the effective pan and zoom last left, which the result
/// published to that entry does not fit again. Neither makes an undo step nor changes the revision.
#[test]
fn entering_and_leaving_effective_contents_keeps_each_view() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, sales_d, cards) = sales_open(theme);
        select(&mut h, &cards);
        let authored = (egui::vec2(40.0, 30.0), 1.25);
        set_view(&mut h, authored);
        let before = (revision(&h), h.state().session.as_ref().unwrap().undo_label().map(str::to_string));
        assert!(!ids(&h).iter().any(|i| i == STATUS), "{theme:?}: no band on the authored diagram");
        toggle(&mut h);
        assert!(effective(&h, sales_d), "{theme:?}: entered");
        assert_eq!(selection(&h), Vec::<Uuid>::new(), "{theme:?}: nothing selected");
        // UML's worker may publish within the toggle's own frames: the view is read once fitted.
        fitted(&mut h);
        let first = view(&h);
        assert_ne!(first, authored, "{theme:?}: the first entry's view its own");
        let texts = painted(&h);
        assert_eq!(band_path(&texts), sales_path(&h), "{theme:?}: the path");
        assert!(texts.iter().any(|t| t == "Includes available elements not placed on Sales"), "{theme:?}: the scope in {texts:?}");
        let recorded = ids(&h);
        for want in [TOGGLE, STATUS, SCOPE] {
            assert!(recorded.iter().any(|i| i == want), "{theme:?}: {want} recorded");
        }
        assert!(!recorded.iter().any(|i| *i == format!("workspace.canvas.node.{}", cards[0])), "{theme:?}: the authored cards not drawn");
        h.state_mut().canvas.focused = true;
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        assert_eq!(selection(&h), Vec::<Uuid>::new(), "{theme:?}: Select all takes no authored card");
        let left = (egui::vec2(-60.0, 20.0), 0.8);
        assert_ne!(left, first, "{theme:?}: the view left differs from the fit");
        set_view(&mut h, left);
        toggle(&mut h);
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!((view(&h), selection(&h)), (authored, cards.to_vec()), "{theme:?}: the authored view back");
        assert!(!ids(&h).iter().any(|i| i == STATUS), "{theme:?}: the band gone");
        toggle(&mut h);
        fitted(&mut h);
        assert_eq!(view(&h), left, "{theme:?}: the effective view back, its result not fitted again");
        let after = (revision(&h), h.state().session.as_ref().unwrap().undo_label().map(str::to_string));
        assert_eq!(after, before, "{theme:?}: no undo step, the revision unchanged");
    }
}

/// 399-A, in light and dark: a card removed from the diagram while Effective contents show, as an
/// agent or another view may, is no longer selected on the way back; the other card is.
#[test]
fn leaving_effective_contents_selects_what_the_diagram_still_has() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, [kept, removed]) = sales_open(theme);
        select(&mut h, &[kept, removed]);
        toggle(&mut h);
        archforge_ui_egui::testing::run(h.state_mut(), "diagram.unplace", json!({ "nodes": [removed.to_string()] })).unwrap();
        h.run();
        toggle(&mut h);
        assert_eq!(selection(&h), vec![kept], "{theme:?}: the card left");
        assert!(ids(&h).iter().any(|i| *i == format!("workspace.canvas.node.{kept}")), "{theme:?}: the diagram as it is now");
    }
}

/// 399-A, in light and dark: the band's path is the one the published result read, so Sales renamed
/// in the live model after it leaves the band as it was.
#[test]
fn the_band_shows_the_path_the_result_published_after_a_rename() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, _) = sales_open(theme);
        toggle(&mut h);
        let path = band_path(&published(&mut h)).to_string();
        assert_eq!(path, sales_path(&h), "{theme:?}");
        let renamed = json!({ "package": sales.to_string(), "name": "Retail" });
        archforge_ui_egui::testing::run(h.state_mut(), "uml.package.rename", renamed).unwrap();
        // Long enough for the worker to have answered a request for Retail, had one been made.
        for _ in 0..100 {
            h.run();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(band_path(&painted(&h)), path, "{theme:?}: as published, not {}", sales_path(&h));
    }
}

/// 399-A, in light and dark: entering needs an inline edit finished or cancelled, and the toggle never applies one
/// unasked. A name typed in place on a card stays open through the press, with its text and its
/// keyboard: the refusal is said, and the model, its undo history and the authored view are as
/// they were.
#[test]
fn entering_effective_contents_with_a_name_typed_in_place_is_refused() {
    let typed = |h: &Harness<'static, Shell>| h.state().canvas.rename.as_ref().map(|r| r.text.clone());
    let history = |h: &Harness<'static, Shell>| {
        let s = h.state().session.as_ref().unwrap();
        (s.revision(), s.undo_label().map(str::to_string), s.redo_label().map(str::to_string))
    };
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, sales_d, cards) = sales_open(theme);
        let card = rect_of(&h, &format!("workspace.canvas.node.{}", cards[0]));
        double_click(&mut h, egui::pos2(card.center().x, card.top() + 24.0));
        let order = h.state().canvas.rename.as_ref().map(|r| r.element).expect("the card's name field open");
        let name = |h: &Harness<'static, Shell>| {
            let st = h.state().session.as_ref().unwrap().doc();
            archforge_core::name_of(st, st.by_uuid(order).unwrap()).to_string()
        };
        // The name opens selected, so what is typed replaces it.
        h.event(egui::Event::Text("Purchase".into()));
        h.run();
        assert_eq!(typed(&h).as_deref(), Some("Purchase"), "{theme:?}: typed in place");
        let before = history(&h);
        toggle(&mut h);
        assert_eq!(h.state().canvas.notice.as_deref(), Some("Finish or cancel your edit first."), "{theme:?}");
        assert!(painted(&h).iter().any(|t| t == "Finish or cancel your edit first."), "{theme:?}: said");
        assert_eq!(typed(&h).as_deref(), Some("Purchase"), "{theme:?}: the field still open with its text");
        assert_eq!((name(&h), history(&h)), ("Order".to_string(), before), "{theme:?}: applied nowhere, no undo step");
        assert!(!effective(&h, sales_d) && !ids(&h).iter().any(|i| i == STATUS), "{theme:?}: still the authored view");
        // The keyboard is the field's again: what is typed next lands in it.
        h.event(egui::Event::Text("s".into()));
        h.run();
        assert_eq!(typed(&h).as_deref(), Some("Purchases"), "{theme:?}: the keyboard back in the field");
    }
}

/// 399-A (Q9): each tab keeps its own Effective contents and only the active tab asks for them, so
/// the worker's pending request is always the active tab's package. A tab that leaves cancels its
/// request only when no other tab shows the same package: two diagrams of Sales share one request.
#[test]
fn only_the_active_tab_asks_and_leaving_cancels_only_what_no_other_tab_shows() {
    let (mut h, sales, sales_d, _) = sales_open(ThemeKind::Light);
    // A resolver that answers only when cancelled, so each request stays pending.
    uml_of_mut(h.state_mut()).effective = Worker::new(|_, cancel| {
        let started = std::time::Instant::now();
        while !cancel.load(std::sync::atomic::Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::yield_now();
        }
        Err(Failure::Cancelled)
    });
    let (detail, shared, shared_d) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let detail = json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales detail" });
        let detail = id(s.execute("diagram.add", &detail).unwrap().value);
        let shared = id(s.execute("uml.package.add", &json!({ "name": "Shared" })).unwrap().value);
        (detail, shared, own_diagram(s, shared))
    };
    let pending = |h: &Harness<'static, Shell>| uml_of(h.state()).effective.pending().map(|(n, c)| (n, c.package));
    let show = |h: &mut Harness<'static, Shell>, d: Uuid| {
        archforge_ui_egui::canvas::open(h.state_mut(), d);
        h.run();
    };
    toggle(&mut h);
    assert_eq!(pending(&h).map(|(_, p)| p), Some(sales), "Sales's tab asks for Sales");
    show(&mut h, shared_d);
    toggle(&mut h);
    assert_eq!(pending(&h).map(|(_, p)| p), Some(shared), "Shared's tab asks for Shared");
    show(&mut h, sales_d);
    assert!(effective(&h, sales_d) && effective(&h, shared_d), "each tab keeps its own");
    assert_eq!(pending(&h).map(|(_, p)| p), Some(sales), "back on Sales's tab, it asks again");
    show(&mut h, detail);
    toggle(&mut h);
    let (asked, package) = pending(&h).unwrap();
    assert_eq!(package, sales, "Sales detail asks for Sales too");
    toggle(&mut h);
    assert_eq!(pending(&h), Some((asked, sales)), "left on Sales detail: Sales's tab still shows it");
    show(&mut h, sales_d);
    toggle(&mut h);
    assert!(
        matches!(uml_of(h.state()).effective.progress(asked), Progress::Failed(Failure::Cancelled)),
        "left on the last tab showing Sales: cancelled"
    );
}

const READ_ONLY: &str = "Effective contents are read only; nothing was changed.";

/// The model with its layout, and the history: what any change would move.
fn history(h: &Harness<'static, Shell>) -> (u64, u64, Option<String>, Option<String>) {
    let s = h.state().session.as_ref().unwrap();
    (s.doc().changes(), s.revision(), s.undo_label().map(str::to_string), s.redo_label().map(str::to_string))
}

/// The element the card `node` shows, and its name now.
fn shown_by(h: &Harness<'static, Shell>, node: Uuid) -> (Uuid, String) {
    let st = h.state().session.as_ref().unwrap().doc();
    let element = st.get(st.by_uuid(node).unwrap(), archforge_diagram::node::ELEMENT).unwrap().as_ref().unwrap();
    (st.uuid(element).unwrap(), archforge_core::name_of(st, element))
}

/// 399-B, in light and dark: on a tab showing Effective contents nothing done on the canvas changes
/// the model, its layout or its history, even with a tool that makes things forced on. A press and
/// a drag with such a tool, the keys that edit with a source revealed in Models selected, an element
/// let go from Models, a Model menu row and an Appearance change are each refused in one sentence,
/// and Select is the tool again.
#[test]
fn what_the_effective_canvas_would_change_is_refused() {
    use archforge_shell_api::canvas::Tool;
    use egui::{Key, Modifiers as M};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, [card, _]) = sales_open(theme);
        let (order, _) = shown_by(&h, card);
        let loose =
            id(archforge_ui_egui::testing::run(h.state_mut(), "uml.class.add", json!({ "package": sales.to_string(), "name": "Payment" })).unwrap());
        let root = id(archforge_ui_egui::testing::run(h.state_mut(), "uml.model.root", json!({})).unwrap());
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
        h.state_mut().explorer.expanded.extend([root, sales]);
        toggle(&mut h);
        published(&mut h);
        let before = history(&h);
        let refused = |h: &mut Harness<'static, Shell>, what: &str| {
            assert_eq!(h.state().canvas.notice.as_deref(), Some(READ_ONLY), "{theme:?}: {what}");
            assert_eq!((history(h), h.state().canvas.tool), (before.clone(), Tool::Select), "{theme:?}: {what} changed nothing");
            h.state_mut().canvas.notice = None;
        };
        let at = rect_of(&h, "workspace.canvas").center() + egui::vec2(0.0, 120.0);
        h.state_mut().canvas.tool = Tool::Place(uml_classifier::TOOL);
        click(&mut h, at);
        refused(&mut h, "a press with the class tool");
        h.state_mut().canvas.tool = Tool::Connect("relationship");
        drag(&mut h, at, at + egui::vec2(160.0, 0.0));
        refused(&mut h, "a drag with the relationship tool");
        select(&mut h, &[order]);
        click(&mut h, at);
        for (k, m) in [(Key::Delete, M::NONE), (Key::Delete, M::SHIFT), (Key::ArrowRight, M::NONE), (Key::Enter, M::COMMAND)] {
            key(&mut h, k, m);
            refused(&mut h, &format!("{m:?} {k:?} on Order"));
        }
        let row = rect_of(&h, &format!("workspace.explorer.row.{loose}")).center();
        drag(&mut h, row, at);
        refused(&mut h, "Payment let go from Models");
        assert!(!archforge_ui_egui::actions::available(h.state(), "model.class"), "{theme:?}: the Model menu's rows are off");
        assert_eq!(archforge_ui_egui::testing::why_model_menu_off(h.state()), READ_ONLY, "{theme:?}");
        select(&mut h, &[]);
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Appearance);
        h.run();
        let curved = rect_of(&h, "workspace.appearance.routing.curved").center();
        click(&mut h, curved);
        assert_eq!((h.state().panels.notice.as_deref(), history(&h)), (Some(READ_ONLY), before.clone()), "{theme:?}: the diagram's routing");
    }
}

/// 399-B, in light and dark: a source revealed while Effective contents show edits as anywhere:
/// Order selected from Models and renamed in Properties is renamed, in one undo step.
#[test]
fn a_source_revealed_in_properties_edits_in_one_step() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, sales_d, [card, _]) = sales_open(theme);
        let (order, _) = shown_by(&h, card);
        toggle(&mut h);
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        select(&mut h, &[order]);
        let at = revision(&h);
        let name = rect_of(&h, "workspace.properties.name").center();
        click(&mut h, name);
        key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
        h.event(egui::Event::Text("Purchase".into()));
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let s = h.state().session.as_ref().unwrap();
        assert_eq!(shown_by(&h, card).1, "Purchase", "{theme:?}: renamed");
        assert_eq!((s.undo_label(), s.undo_revision()), (Some("Rename class"), Some(at)), "{theme:?}: one step");
        assert!(effective(&h, sales_d), "{theme:?}: still Effective contents");
    }
}

/// 399-B: an agent's change applies while the tab shows Effective contents.
#[test]
fn an_agents_change_applies_while_effective_contents_show() {
    let (mut h, _, sales_d, [card, _]) = sales_open(ThemeKind::Light);
    let (order, _) = shown_by(&h, card);
    toggle(&mut h);
    let rename = json!({ "command": "uml.class.rename", "params": { "class": order.to_string(), "name": "Purchase" } });
    let request = archforge_ui_egui::control::ControlRequest {
        method: "engine.execute".into(),
        params: rename,
        origin: None,
        conversation: None,
        reply: std::sync::mpsc::channel().0,
        state: Default::default(),
        read_only: false,
        live: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        generation: h.state().session_generation(),
    };
    archforge_ui_egui::control::answer_request(h.state_mut(), &request).unwrap();
    h.run();
    assert_eq!(shown_by(&h, card).1, "Purchase");
    assert!(effective(&h, sales_d), "still Effective contents");
}

/// 399-B (Decision 7), in light and dark: Undo on a tab showing Effective contents is no edit of
/// the result. It undoes the last authored step on the project's history, a notice names the step
/// and the source path it touched, and the tab asks again for the revision it left: Updating, the
/// band keeping the path last published. Redo alike.
#[test]
fn undo_on_effective_contents_steps_the_history_and_names_what_it_touched() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, sales_d, [card, _]) = sales_open(theme);
        let (order, _) = shown_by(&h, card);
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.rename", json!({ "class": order.to_string(), "name": "Purchase" })).unwrap();
        toggle(&mut h);
        let path = band_path(&published(&mut h)).to_string();
        // From here a resolver that answers only when cancelled, so a request asked stays pending.
        uml_of_mut(h.state_mut()).effective = Worker::new(|_, cancel| {
            let started = std::time::Instant::now();
            while !cancel.load(std::sync::atomic::Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::yield_now();
            }
            Err(Failure::Cancelled)
        });
        let canvas = rect_of(&h, "workspace.canvas").center();
        click(&mut h, canvas);
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(shown_by(&h, card).1, "Order", "{theme:?}: undone");
        let said = format!("Undid Rename class: {}::Order", sales_path(&h));
        assert_eq!(h.state().canvas.notice.as_deref(), Some(said.as_str()), "{theme:?}");
        let Showing::Effective { request: Some(request), .. } = h.state().canvas.effective[&sales_d].showing else { panic!("{theme:?}: no request") };
        assert!(matches!(uml_of(h.state()).effective.progress(request), Progress::Pending), "{theme:?}: Updating");
        assert_eq!(band_path(&painted(&h)), path, "{theme:?}: the path last published");
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
        let said = format!("Redid Rename class: {}::Purchase", sales_path(&h));
        assert_eq!((shown_by(&h, card).1, h.state().canvas.notice.clone()), ("Purchase".to_string(), Some(said)), "{theme:?}: redone");
    }
}

/// 399-B: pan and zoom stay the canvas's while it shows Effective contents, refusing nothing: the
/// wheel pans, a pinch zooms and the Pan tool drags the view.
#[test]
fn pan_and_zoom_work_on_effective_contents() {
    let (mut h, _, _, _) = sales_open(ThemeKind::Light);
    toggle(&mut h);
    // The first result is fitted into view (399-C1) before the view the gestures move is read.
    fitted(&mut h);
    let centre = rect_of(&h, "workspace.canvas").center();
    h.event(egui::Event::PointerMoved(centre));
    let (pan, zoom) = view(&h);
    let (unit, delta, modifiers) = (egui::MouseWheelUnit::Point, egui::vec2(0.0, -60.0), egui::Modifiers::NONE);
    h.event(egui::Event::MouseWheel { unit, delta, modifiers, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel });
    h.run();
    assert_ne!(view(&h).0, pan, "the wheel pans");
    h.event(egui::Event::Zoom(1.2));
    h.run();
    assert!(view(&h).1 > zoom, "a pinch zooms");
    h.state_mut().canvas.tool = archforge_shell_api::canvas::Tool::Pan;
    let pan = view(&h).0;
    drag(&mut h, centre, centre + egui::vec2(80.0, 40.0));
    assert!((view(&h).0 - pan - egui::vec2(80.0, 40.0)).length() < 1.0, "the Pan tool drags the view: {:?}", view(&h).0 - pan);
    assert_eq!(h.state().canvas.notice, None, "nothing refused");
}

/// Runs `command` with `params` on the open project; gives the id it made, if any.
fn made(h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value) -> Uuid {
    let s = h.state_mut().session.as_mut().unwrap();
    id(s.execute(command, &params).unwrap_or_else(|e| panic!("{command}: {e:?}")).value)
}

/// The project state's revision, as the package relationship commands expect it.
fn expected(h: &Harness<'static, Shell>) -> serde_json::Value {
    let at = h.state().session.as_ref().unwrap().token();
    json!({ "history": at.history, "revision": at.revision })
}

/// The E2 fixture (FigCraft E2 116087, 116297): Sales holds Order, with placedAt : Date and
/// total() : Money, placed on Sales's own diagram, and Invoice, with number : String, placed
/// nowhere; Sales merges Shared, whose Order has id : Integer, and imports Finance, which holds
/// Money with amount : Real. Date is the root's own primitive type, outside the result. Gives the
/// harness and Sales's diagram, open.
fn whole_package(theme: ThemeKind) -> (Harness<'static, Shell>, Uuid) {
    let (mut h, sales, sales_d, [order, invoice]) = sales_open(theme);
    let (classes, root) = {
        let st = h.state().session.as_ref().unwrap().doc();
        let class = |n: Uuid| archforge_shell_api::canvas::element_of(st, st.by_uuid(n).unwrap(), archforge_diagram::node::ELEMENT).unwrap();
        let classes = [class(order), class(invoice)].map(|c| st.uuid(c).unwrap().to_string());
        (classes, st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap().to_string())
    };
    archforge_ui_egui::testing::run(h.state_mut(), "diagram.unplace", json!({ "nodes": [invoice.to_string()] })).unwrap();
    let date = made(&mut h, "uml.primitive-type.add", json!({ "package": root, "name": "Date" }));
    let [shared, finance] = ["Shared", "Finance"].map(|name| made(&mut h, "uml.package.add", json!({ "name": name })).to_string());
    let shared_order = made(&mut h, "uml.class.add", json!({ "package": shared, "name": "Order" }));
    let money = made(&mut h, "uml.class.add", json!({ "package": finance, "name": "Money" })).to_string();
    for (class, name, ty) in [
        (shared_order.to_string(), "id", "Integer"),
        (classes[0].clone(), "placedAt", &date.to_string()[..]),
        (classes[1].clone(), "number", "String"),
        (money.clone(), "amount", "Real"),
    ] {
        made(&mut h, "uml.attribute.add", json!({ "class": class, "name": name, "type": ty }));
    }
    made(&mut h, "uml.operation.add", json!({ "class": classes[0], "name": "total", "returns": money }));
    let merge = json!({ "receiving_package": sales.to_string(), "merged_package": shared, "expected_revision": expected(&h) });
    made(&mut h, "uml.package-merge.add", merge);
    let import =
        json!({ "importing_package": sales.to_string(), "imported_package": finance, "visibility": "public", "expected_revision": expected(&h) });
    made(&mut h, "uml.package-import.add", import);
    h.run();
    (h, sales_d)
}

/// What the open diagram holds as stored: each node's id with its place and size, the revision and
/// the undo step offered.
fn authored(h: &Harness<'static, Shell>) -> (Vec<(String, (f64, f64, f64, f64))>, u64, Option<String>) {
    let s = h.state().session.as_ref().unwrap();
    let d = s.doc().by_uuid(h.state().canvas.active.unwrap()).unwrap();
    let nodes = archforge_shell_api::canvas::refs(s.doc(), d, archforge_diagram::diagram::NODE).into_iter().map(|n| {
        let b = archforge_diagram::grid::bounds_of(s.doc(), n);
        (s.doc().uuid(n).unwrap().to_string(), (b.x, b.y, b.width, b.height))
    });
    (nodes.collect(), revision(h), s.undo_label().map(str::to_string))
}

/// Draws frames until the active tab's first scene is published and fitted into view; gives the
/// texts the last frame painted wholly inside the canvas, with their boxes.
fn fitted(h: &mut Harness<'static, Shell>) -> Vec<(String, egui::Rect)> {
    let tab = h.state().canvas.active.unwrap();
    for _ in 0..2000 {
        h.run();
        if h.state().canvas.effective.get(&tab).is_some_and(|v| matches!(v.showing, Showing::Effective { scene: Some(_), fit: false, .. })) {
            h.run();
            let canvas = rect_of(h, "workspace.canvas");
            return text_boxes(h).into_iter().filter(|(_, r)| canvas.contains_rect(*r)).collect();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("no scene fitted");
}

/// The box of the text `t` painted, the first painted.
fn boxed<'a>(texts: &'a [(String, egui::Rect)], t: &str) -> &'a egui::Rect {
    texts
        .iter()
        .find(|(s, _)| s == t)
        .map(|(_, r)| r)
        .unwrap_or_else(|| panic!("{t} not painted in {:?}", texts.iter().map(|(s, _)| s).collect::<Vec<_>>()))
}

/// 399-C1, in light and dark (FigCraft E2): Effective contents draw the whole package's cards, each
/// as an authored card is drawn: the combined Order with Shared's id beside Sales's placedAt and
/// total(), Invoice, placed on no diagram, and Money, imported, on the theme's card surface. The
/// first entry fits them into the canvas between the band and the toolbar. The authored diagram is
/// left as it was:
/// its nodes, their places and sizes, the revision and the undo step, and leaving draws it again.
#[test]
fn the_whole_package_is_drawn_as_cards_fitted_into_view() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = whole_package(theme);
        let before = authored(&h);
        toggle(&mut h);
        let texts = fitted(&mut h);
        let cards = [
            ("Order", &["+ id : Integer", "+ placedAt : Date", "+ total() : Money"][..]),
            ("Invoice", &["+ number : String"][..]),
            ("Money", &["+ amount : Real"][..]),
        ];
        let canvas = rect_of(&h, "workspace.canvas");
        let (band, foot) = (rect_of(&h, STATUS).bottom(), rect_of(&h, "workspace.tools.select").top());
        let mut drawn = egui::Rect::NOTHING;
        for (name, rows) in cards {
            let at = *boxed(&texts, name);
            assert!(at.top() > band, "{theme:?}: {name} under the band, at {at:?}");
            for row in rows {
                let r = boxed(&texts, row);
                assert!(r.top() > at.bottom() && (r.left() - at.left()).abs() < 40.0, "{theme:?}: {row} on {name}'s card");
                assert!(r.bottom() < foot, "{theme:?}: {row} above the toolbar");
            }
            drawn = drawn.union(at);
        }
        let middle = (canvas.center().x - drawn.center().x).abs();
        assert!(middle < 60.0, "{theme:?}: the cards centred across the canvas, {middle} off");
        assert_eq!(texts.iter().filter(|(t, _)| t == "CLASS").count(), 3, "{theme:?}: three class cards");
        let surface = egui::Color32::from(archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).surface);
        let order = *boxed(&texts, "Order");
        assert!(
            rect_shapes(&h).iter().any(|(r, fill, _)| r.contains_rect(order) && *fill == surface && r.width() < canvas.width() / 2.0),
            "{theme:?}: Order on the theme's card surface"
        );
        assert_eq!(authored(&h), before, "{theme:?}: the authored diagram unchanged");
        toggle(&mut h);
        let back: Vec<String> = text_boxes(&h).into_iter().filter(|(_, r)| canvas.contains_rect(*r)).map(|(t, _)| t).collect();
        assert!(
            back.iter().any(|t| t == "Order") && !back.iter().any(|t| t == "Invoice" || t == "Money"),
            "{theme:?}: the authored diagram drawn, {back:?}"
        );
        assert_eq!(authored(&h), before, "{theme:?}: unchanged after leaving");
    }
}

/// 399-C1, in light and dark: a package Sales holds is drawn as a package card, a nested scope its
/// result never flattens: its name in its body under a tab joined to the card's top left, as an
/// authored package shown by its name alone, with no eyebrow; the class it holds is not drawn.
#[test]
fn a_nested_package_is_drawn_as_a_package_card() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, _) = sales_open(theme);
        let payments = made(&mut h, "uml.package.add", json!({ "name": "Payments", "parent": sales.to_string() }));
        made(&mut h, "uml.class.add", json!({ "package": payments.to_string(), "name": "Payment" }));
        h.run();
        toggle(&mut h);
        let texts = fitted(&mut h);
        let name = *boxed(&texts, "Payments");
        assert!(!texts.iter().any(|(t, _)| t == "Payment" || t == "PACKAGE"), "{theme:?}: neither flattened nor an eyebrow");
        let (canvas, z) = (rect_of(&h, "workspace.canvas"), h.state().canvas.zoom);
        let surface = egui::Color32::from(archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).surface);
        let rects = rect_shapes(&h);
        let card = rects.iter().find(|(r, fill, _)| *fill == surface && r.contains_rect(name) && r.width() < canvas.width() / 2.0);
        let (card, _, _) = card.unwrap_or_else(|| panic!("{theme:?}: no card around Payments"));
        let tab = rects.iter().any(|(r, fill, _)| {
            *fill == surface
                && (r.left() - card.left()).abs() < 0.5
                && (r.height() - 22.0 * z).abs() < 0.5
                && (r.bottom() - (card.top() + z)).abs() < 0.5
        });
        assert!(tab, "{theme:?}: a tab over the card's top left");
    }
}

/// The authored pan and zoom the active tab set aside on entering Effective contents.
fn aside(h: &Harness<'static, Shell>) -> (egui::Vec2, f32) {
    let tab = h.state().canvas.active.unwrap();
    match h.state().canvas.effective.get(&tab).map(|v| &v.showing) {
        Some(Showing::Effective { authored, .. }) => (authored.pan, authored.zoom),
        _ => panic!("not showing Effective contents"),
    }
}

/// 399-C1, in light and dark: View ▸ Whole diagram, while Effective contents show, fits their
/// result, never the authored diagram: after the view was moved off every card, each comes back
/// wholly inside the canvas, at the view the first entry fitted. The authored diagram's nodes, the
/// revision and the authored view set aside stay as they were, and leaving brings that view back.
#[test]
fn whole_diagram_in_effective_contents_fits_the_result() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = whole_package(theme);
        let (before, shown) = (authored(&h), view(&h));
        toggle(&mut h);
        fitted(&mut h);
        let (first, set_aside) = (view(&h), aside(&h));
        set_view(&mut h, (egui::vec2(-4000.0, -3000.0), 1.0));
        archforge_ui_egui::actions::run(h.state_mut(), "view.whole");
        let texts = fitted(&mut h);
        for name in ["Order", "Invoice", "Money"] {
            boxed(&texts, name);
        }
        let (pan, zoom) = view(&h);
        assert!((pan - first.0).length() < 0.5 && (zoom - first.1).abs() < 1e-4, "{theme:?}: {:?} fitted as on entry, {first:?}", (pan, zoom));
        assert!(!h.state().canvas.fit_pending, "{theme:?}: the fit asked for is done");
        assert_eq!((authored(&h), aside(&h)), (before.clone(), set_aside), "{theme:?}: the authored diagram and its view unchanged");
        toggle(&mut h);
        assert_eq!((authored(&h), view(&h)), (before, shown), "{theme:?}: the authored view back on leaving");
    }
}

/// 399-C1, in light and dark: an element the search finds while Effective contents show leaves
/// their view as it is: the search brings an authored node to the centre, and the result draws no
/// authored node, so neither the effective nor the authored view set aside moves to its place.
#[test]
fn an_element_searched_in_effective_contents_leaves_their_view() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, sales_d, _) = sales_open(theme);
        toggle(&mut h);
        fitted(&mut h);
        let moved = (egui::vec2(310.0, -140.0), 0.5);
        set_view(&mut h, moved);
        let set_aside = aside(&h);
        archforge_ui_egui::testing::open_home_search(h.state_mut(), "Invoice");
        h.run();
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        h.run();
        assert!(!h.state().home_search.open && h.state().canvas.centre_on.is_none(), "{theme:?}: the search went to Invoice");
        assert!(effective(&h, sales_d), "{theme:?}: still Effective contents");
        assert_eq!((view(&h), aside(&h)), (moved, set_aside), "{theme:?}: neither view moved");
    }
}
