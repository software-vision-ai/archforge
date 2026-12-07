//! Effective contents on a UML structure diagram's tab (399-A): the toggle enters and leaves them,
//! the band says what shows, each tab keeps its own views, and only the active tab asks for them.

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
/// path once the result is published, and the scope sentence naming the diagram. Leaving puts back
/// the authored pan, zoom and selection; entering again, the effective pan and zoom last left.
/// Neither makes an undo step nor changes the revision.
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
        assert_eq!(view(&h), (egui::Vec2::ZERO, 1.0), "{theme:?}: the first entry's view");
        let texts = published(&mut h);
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
        set_view(&mut h, left);
        toggle(&mut h);
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!((view(&h), selection(&h)), (authored, cards.to_vec()), "{theme:?}: the authored view back");
        assert!(!ids(&h).iter().any(|i| i == STATUS), "{theme:?}: the band gone");
        toggle(&mut h);
        assert_eq!(view(&h), left, "{theme:?}: the effective view back");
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
