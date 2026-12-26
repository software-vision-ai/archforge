//! Effective contents on a UML structure diagram's tab (399-A): the toggle enters and leaves them,
//! the band says what shows, each tab keeps its own views, and only the active tab asks for them;
//! the result's cards are drawn, fitted into view on the first entry (399-C1), with its lines and
//! each card's origin, and a card or a line is selected by the pointer or the keyboard apart from
//! the authored selection (399-C2). Under the band the canvas says how the request stands when it
//! draws no current result (399-E1): updating, an empty package, a scene past the canvas's limits,
//! or no result, with Try again only where asking again may finish; a model invalid as stored and
//! an import cycle without one stable answer each in their own words (399-E2). The band says how
//! far the result is verified and lists each type no rule gives, whatever is selected (399-E2).
//! Properties shows the result selected, with where it comes from and each source's contribution as
//! the published result has them, a page at a time, and nothing of the authored diagram to edit
//! while none is selected (399-D), and under a row no rule gives a type what each source alone
//! gives it (399-E2). Open editable source goes to a diagram that shows the source, or shows it in
//! Models and Properties, and Return to Effective contents comes back to the result as it was left
//! (399-H). A change of the project's revision while they show updates them to the revision shown,
//! the selection and the keyboard's focus following a result that outlasts it, and the alternatives
//! Properties shows with it, and a result that comes too late shows nowhere (399-F). While a version
//! shows, the band names it and says it is read only, its sources open read only in the version's
//! own tabs, its result is kept by its commit apart from current work's, and leaving it calls off
//! what its tabs asked for (399-J).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use archforge_mof::Uuid;
use archforge_notations::SnapshotError;
use archforge_shell_api::effective::{
    Arranged, Checks, Contribution, Drawing, Failed, Fit, Inspection, Key, Showing, Source, Sources, Standing, Verification,
};
use archforge_uml::effective::scene::Scene;
use archforge_uml::effective::{Inspected, ResolveError};
use archforge_uml::limits::{LimitReached, Resource, Stopped};
use archforge_uml_ui::snapshot::effective::{Failure, Progress, Requester, Worker, resolve_frozen};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::*;

// What a frame of a large result costs, measured (not run by default).
mod frames;
// The story's acceptance journeys, end to end over these helpers (399-M).
mod journeys;

const TOGGLE: &str = "workspace.canvas.effective.toggle";
const STATUS: &str = "workspace.canvas.effective.status";
const SCOPE: &str = "workspace.canvas.effective.scope";
const HEADING: &str = "Effective contents · Whole package · Read only";
const EMPTY: &str = "workspace.canvas.effective.empty";
const REFRESHING: &str = "workspace.canvas.effective.refreshing";
const UNAVAILABLE: &str = "workspace.canvas.effective.unavailable";
const RETRY: &str = "workspace.canvas.effective.retry";
const VERIFICATION: &str = "workspace.canvas.effective.verification";
/// What the id of a result's card or line starts with, the tab's id and the result's word following.
const RESULT: &str = "workspace.canvas.effective.result";
/// What a model the resolver refuses says (399-E1), which neither an invalid model nor an
/// unsettled resolution says.
const UNRESOLVABLE: &str = "This package's effective contents cannot be worked out from the model as it is. The authored diagram is unchanged.";
/// What the canvas says while a request updates (design E4).
const UPDATING: [&str; 2] = ["Refreshing effective contents…", "Updating the whole package. You can continue navigating or leave this view."];
/// What it says after a failure that asking again may finish (design E6).
const STOPPED: [&str; 2] =
    ["Could not update effective contents", "The calculation stopped before completion. Try again or return to the authored diagram."];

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
    format!("{} › Sales", archforge_core::name_of(st, root))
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

/// UML's own resolver, each job held until the gate it gives opens, which answers with the model
/// as it was asked of, and the revisions the jobs that answered were asked at, in the order they
/// answered. With `heed`, a job cancelled while held ends at once as cancelled; without, it waits
/// all the same, so a request replaced or left still answers, late.
fn gated(h: &mut Harness<'static, Shell>, heed: bool) -> (Arc<AtomicBool>, Arc<Mutex<Vec<Inspected>>>) {
    let (gate, answered) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Vec::new())));
    let (open, log) = (Arc::clone(&gate), Arc::clone(&answered));
    uml_of_mut(h.state_mut()).effective = Worker::new(move |job, cancel| {
        let started = std::time::Instant::now();
        while !open.load(Ordering::SeqCst) && started.elapsed() < std::time::Duration::from_secs(60) {
            if heed && cancel.load(Ordering::Relaxed) {
                return Err(Failure::Cancelled);
            }
            std::thread::yield_now();
        }
        let answer = resolve_frozen(&archforge_notations::NOTATIONS, job, &AtomicBool::new(false));
        log.lock().unwrap().push(job.context.inspected.clone());
        answer
    });
    (gate, answered)
}

/// The revision the project shows now, as UML's worker asks at it.
fn shown_now(h: &Harness<'static, Shell>) -> Inspected {
    h.state().session.as_ref().unwrap().token().into()
}

/// Runs `command` with `params` as an agent's `engine.execute` does.
fn agent(h: &mut Harness<'static, Shell>, command: &str, params: serde_json::Value) {
    let request = archforge_ui_egui::control::ControlRequest {
        method: "engine.execute".into(),
        params: json!({ "command": command, "params": params }),
        origin: None,
        conversation: None,
        reply: std::sync::mpsc::channel().0,
        state: Default::default(),
        read_only: false,
        live: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true)),
        generation: h.state().session_generation(),
    };
    archforge_ui_egui::control::answer_request(h.state_mut(), &request).unwrap();
}

/// 399-A, 399-F, in light and dark (design E4): the band's path is the one the last published
/// result read, and the tab follows the model's revision. Sales renamed Retail while it shows
/// Effective contents makes it ask again: it updates, saying so over the last scene, which no
/// screen reader is offered as current, with Sales's path kept in the band, until the result for
/// the revision shown publishes Retail's path. An agent's change does the same: Order renamed
/// Purchase by `engine.execute` updates the tab, and the next result draws Purchase in Order's
/// place.
#[test]
fn a_change_while_effective_contents_show_updates_them_to_the_revision_shown() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, [card, _]) = sales_open(theme);
        let (order, _) = shown_by(&h, card);
        let (gate, _) = gated(&mut h, true);
        gate.store(true, Ordering::SeqCst);
        toggle(&mut h);
        let path = band_path(&answered(&mut h)).to_string();
        assert_eq!(path, sales_path(&h), "{theme:?}");
        gate.store(false, Ordering::SeqCst);
        archforge_ui_egui::testing::run(h.state_mut(), "uml.package.rename", json!({ "package": sales.to_string(), "name": "Retail" })).unwrap();
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating over the last scene, {:?}", reading(&h));
        let texts = painted(&h);
        assert!(UPDATING.iter().all(|want| texts.iter().any(|t| t == want)), "{theme:?}: said in {texts:?}");
        assert_eq!(band_path(&texts), path, "{theme:?}: the last path kept while it updates");
        assert!(h.query_by_label("Class · Order · Local").is_none(), "{theme:?}: no card of the last result offered as current");
        gate.store(true, Ordering::SeqCst);
        let texts = answered(&mut h);
        let retail = path.replace(" › Sales", " › Retail");
        assert_eq!(band_path(&texts), retail, "{theme:?}: Retail's path, as the next result read it");
        gate.store(false, Ordering::SeqCst);
        agent(&mut h, "uml.class.rename", json!({ "class": order.to_string(), "name": "Purchase" }));
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: an agent's change updates, {:?}", reading(&h));
        assert_eq!(said(&h), vec![REFRESHING.to_string()], "{theme:?}: said");
        gate.store(true, Ordering::SeqCst);
        answered(&mut h);
        assert!(h.query_by_label("Class · Purchase · Local").is_some(), "{theme:?}: Purchase drawn");
        assert!(h.query_by_label("Class · Order · Local").is_none(), "{theme:?}: Order no more");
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

/// Presses the toggle from the keyboard, focused and Enter pressed: no press on the canvas comes
/// with it.
fn toggle_by_keys(h: &mut Harness<'static, Shell>) {
    h.get_by_label("Effective contents").focus();
    h.run();
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
}

/// In light and dark: entering Effective contents closes the canvas's context menus, as a press on
/// the canvas does. Entered from the keyboard, so that no press closes them first, neither a card's
/// menu nor UML's menu of generalization lines is open or marked open while the result shows, the
/// next press on a result's card selects it, and leaving brings neither menu back.
#[test]
fn entering_effective_contents_closes_the_canvas_context_menus() {
    let menu_rows = |h: &Harness<'static, Shell>| {
        ids(h).into_iter().filter(|i| i.starts_with("workspace.canvas.menu.") || i.starts_with("workspace.canvas.contextMenu.")).collect::<Vec<_>>()
    };
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, sales_d, cards) = sales_open(theme);
        let (order, invoice) = (shown_by(&h, cards[0]).0, shown_by(&h, cards[1]).0);
        let s = h.state_mut().session.as_mut().unwrap();
        let g = id(s.execute("uml.generalization.add", &json!({ "specific": order.to_string(), "general": invoice.to_string() })).unwrap().value);
        s.execute("diagram.connect-all", &json!({ "diagram": sales_d.to_string() })).unwrap();
        h.run();
        let card = rect_of(&h, &format!("workspace.canvas.node.{}", cards[0])).center();
        right_click(&mut h, card);
        assert!(h.state().canvas.menu.is_some(), "{theme:?}: Order's menu open");
        toggle_by_keys(&mut h);
        assert!(effective(&h, sales_d), "{theme:?}: entered");
        assert!(h.state().canvas.menu.is_none(), "{theme:?}: Order's menu closed on entering");
        fitted(&mut h);
        let result = card_on_screen(&h, "Order").center();
        click(&mut h, result);
        assert_eq!(selected(&h), Some(card_key(&h, "Order").0), "{theme:?}: the next press selects Order's result");
        toggle_by_keys(&mut h);
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!(menu_rows(&h), Vec::<String>::new(), "{theme:?}: Order's menu not back");
        let st = h.state().session.as_ref().unwrap().doc();
        let line = st.uuid(archforge_diagram::views_of(st, st.by_uuid(g).unwrap()).1[0]).unwrap();
        let at = point_on_edge(&h, line);
        right_click(&mut h, at);
        assert!(uml_of(h.state()).line_menu.is_some(), "{theme:?}: the line's menu open");
        toggle_by_keys(&mut h);
        assert!(uml_of(h.state()).line_menu.is_none(), "{theme:?}: the line's menu closed on entering");
        toggle_by_keys(&mut h);
        assert_eq!(menu_rows(&h), Vec::<String>::new(), "{theme:?}: the line's menu not back");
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
    let pending = |h: &Harness<'static, Shell>| uml_of(h.state()).effective.pending(Requester::View).map(|(n, c)| (n, c.package));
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
    agent(&mut h, "uml.class.rename", json!({ "class": order.to_string(), "name": "Purchase" }));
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
        let said = format!("Undid Rename class: {} › Order", sales_path(&h));
        assert_eq!(h.state().canvas.notice.as_deref(), Some(said.as_str()), "{theme:?}");
        let Showing::Effective { request: Some(request), .. } = h.state().canvas.effective[&sales_d].showing else { panic!("{theme:?}: no request") };
        assert!(matches!(uml_of(h.state()).effective.progress(request), Progress::Pending), "{theme:?}: Updating");
        assert_eq!(band_path(&painted(&h)), path, "{theme:?}: the path last published");
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
        let said = format!("Redid Rename class: {} › Purchase", sales_path(&h));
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
        if h.state()
            .canvas
            .effective
            .get(&tab)
            .is_some_and(|v| matches!(&v.showing, Showing::Effective { reading, fit, .. } if *fit != Fit::Next && reading.scene().is_some()))
        {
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
            drawn = drawn.union(card_on_screen(&h, name));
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

/// Searches for `query` and goes to the first thing found, as Enter in the search does.
fn searched(h: &mut Harness<'static, Shell>, query: &str) {
    archforge_ui_egui::testing::open_home_search(h.state_mut(), query);
    h.run();
    key(h, egui::Key::Enter, egui::Modifiers::NONE);
    h.run();
    assert!(!h.state().home_search.open, "the search went to {query}");
}

/// In light and dark (the E2 fixture, with Payment in Payments, a package Sales holds): an element
/// the search finds while Effective contents show brings the result that holds it to the centre of
/// the canvas, readable, and selects it there, each from a view moved off every card: Order, whose
/// result combines Sales's and Shared's, Money, imported, and Payment by the Payments card, the
/// result that holds what holds it. Nothing authored is selected and the authored view set aside,
/// the authored diagram and the revision stay as they were. Date, the root's own, outside the
/// result, changes nothing, Payments still selected where it was, and the canvas says it is not
/// among them, by its path.
#[test]
fn an_element_searched_in_effective_contents_brings_the_result_that_holds_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d) = whole_package(theme);
        let sales = named(&h, archforge_uml::PACKAGE, "Sales");
        let payments = made(&mut h, "uml.package.add", json!({ "name": "Payments", "parent": sales.to_string() }));
        made(&mut h, "uml.class.add", json!({ "package": payments.to_string(), "name": "Payment" }));
        h.run();
        let before = authored(&h);
        toggle(&mut h);
        fitted(&mut h);
        let set_aside = aside(&h);
        let found = [
            ("Order", "Order", "Class · Order · Local + Merged"),
            ("Money", "Money", "Class · Money · Imported"),
            ("Payment", "Payments", "Package · Payments · Local"),
        ];
        for (query, card, label) in found {
            set_view(&mut h, (egui::vec2(-4000.0, -3000.0), 0.3));
            searched(&mut h, query);
            assert_eq!(selected(&h), Some(card_key(&h, card).0), "{theme:?}: {query} selects {card}'s card");
            assert!(said_selected(&h, label), "{theme:?}: {card} said selected");
            let off = card_on_screen(&h, card).center() - rect_of(&h, "workspace.canvas").center();
            assert!(off.length() < 1.0 && h.state().canvas.zoom >= 0.75, "{theme:?}: {card} centred, readable, {off:?} off");
            assert!(selection(&h).is_empty(), "{theme:?}: nothing authored selected");
        }
        let shown = view(&h);
        searched(&mut h, "Date");
        let said = format!("{}{}Date is not among the effective contents shown.", root_name(&h), archforge_shell_api::panels::PATH_SEP);
        assert_eq!(h.state().canvas.notice.as_deref(), Some(&said[..]), "{theme:?}: says why");
        assert!(painted(&h).contains(&said), "{theme:?}: said on the canvas");
        assert_eq!((view(&h), selected(&h)), (shown, Some(card_key(&h, "Payments").0)), "{theme:?}: nothing moved");
        assert!(selection(&h).is_empty() && effective(&h, sales_d), "{theme:?}: nothing authored selected, still Effective contents");
        assert_eq!((authored(&h), aside(&h)), (before, set_aside), "{theme:?}: the authored diagram and its view unchanged");
    }
}

/// An element the search finds while something authored is selected in Effective contents, a
/// source revealed from Models in the result's place, selects the result that holds it all the
/// same: what was authored is let go, the result picked stays selected frames after.
#[test]
fn an_element_searched_with_something_authored_selected_selects_the_result_that_holds_it() {
    let (mut h, _) = whole_package(ThemeKind::Light);
    let invoice = class_in(&h, "Sales", "Invoice");
    toggle(&mut h);
    fitted(&mut h);
    select(&mut h, &[invoice]);
    assert_eq!((selection(&h), selected(&h)), (vec![invoice], None), "Invoice selected, no result");
    searched(&mut h, "Order");
    for _ in 0..5 {
        h.step();
    }
    assert_eq!((selection(&h), selected(&h)), (Vec::new(), Some(card_key(&h, "Order").0)), "Order's card selected, Invoice let go");
    assert!(said_selected(&h, "Class · Order · Local + Merged"), "Order said selected");
}

/// How the active tab's request last read, which it keeps.
fn reading(h: &Harness<'static, Shell>) -> Standing {
    let tab = h.state().canvas.active.unwrap();
    match &h.state().canvas.effective[&tab].showing {
        Showing::Effective { reading, .. } => reading.clone(),
        Showing::Authored { .. } => panic!("the tab shows the authored diagram"),
    }
}

/// Draws frames until the active tab's request no longer reads as updating, UML's worker answering
/// on its own thread; gives the texts the last frame painted.
fn answered(h: &mut Harness<'static, Shell>) -> Vec<String> {
    for _ in 0..2000 {
        h.run();
        if !matches!(reading(h), Standing::Updating { .. }) {
            h.run();
            return painted(h);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the request never answered");
}

/// Which of what the canvas says of the request the last frame recorded, by id.
fn said(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h).into_iter().filter(|i| [EMPTY, REFRESHING, UNAVAILABLE, RETRY].contains(&i.as_str())).collect()
}

/// UML's own resolver, which answers with `scene` in place of the one it arranged.
fn drawn_as(scene: Scene) -> Worker {
    Worker::new(move |job, cancel| {
        let mut resolved = resolve_frozen(&archforge_notations::NOTATIONS, job, cancel)?;
        resolved.scene = scene.clone();
        Ok(resolved)
    })
}

/// 399-E1 in German, in light and dark (design E5): a limit writes its count and its cap with the
/// language's digit grouping, 50.001 and 50.000.
#[test]
fn a_limit_groups_its_numbers_as_the_language_does() {
    let failure = Failure::Limit(LimitReached { resource: Resource::ResultRecords, attempted: 50_001, cap: 50_000 });
    #[rustfmt::skip]
    let want = "Das Ergebnis überschreitet eine unterstützte Grenze: 50.001 Datensätze des Ergebnisses, höchstens 50.000 erlaubt. Ein erneuter Versuch ohne Änderung erreicht dieselbe Grenze. Das erstellte Diagramm ist unverändert.";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ..) = sales_open(theme);
        h.state_mut().state.language = "de".into();
        h.run();
        let failure = failure.clone();
        uml_of_mut(h.state_mut()).effective = Worker::new(move |_, _| Err(failure.clone()));
        toggle(&mut h);
        let texts = answered(&mut h);
        assert!(texts.iter().any(|t| t == want), "{theme:?}: {want:?} in {texts:?}");
        archforge_ui_egui::i18n::set_language("en");
    }
}

/// 399-E1, in light and dark: a failure says what asking again can do (design E5, E6). Time run
/// out or work that could not run says the calculation stopped and offers Try again, its findings
/// unavailable; a limit names what reached it, reading the model, its nesting, the calculation or
/// the result, then what it counts, the count and the cap in the language's digit groups, a model
/// the resolver refuses says it gives none, and a model whose copy for the calculation does not
/// build says it could not be read, none of them with Try again and each not verified. The band
/// keeps the heading, and leaving gives back the authored diagram as it was: its cards where they
/// were, the selection, no undo step and the same revision.
#[test]
fn each_failure_says_what_asking_again_can_do() {
    let limit = |resource, attempted, cap| LimitReached { resource, attempted, cap };
    let unchanged = "Trying again unchanged reaches the same limit. The authored diagram is unchanged.";
    let cases = [
        (Failure::DeadlineExceeded, STOPPED[0].to_string(), STOPPED[1].to_string(), true),
        (Failure::Unavailable("no thread could start".into()), STOPPED[0].to_string(), STOPPED[1].to_string(), true),
        (
            Failure::Limit(limit(Resource::SnapshotRecords, 100_001, 100_000)),
            "Effective contents unavailable".to_string(),
            format!("Reading the model exceeds a supported limit: 100,001 records of the model read, at most 100,000 allowed. {unchanged}"),
            false,
        ),
        (
            Failure::Resolve(ResolveError::Stopped(Stopped::Limit(limit(Resource::Depth, 257, 256)))),
            "Effective contents unavailable".to_string(),
            format!("The model nests deeper than supported: 257 levels of ownership or nesting, at most 256 allowed. {unchanged}"),
            false,
        ),
        (
            Failure::Resolve(ResolveError::Stopped(Stopped::Limit(limit(Resource::Work, 2_000_001, 2_000_000)))),
            "Effective contents unavailable".to_string(),
            format!("The calculation exceeds a supported limit: 2,000,001 units of work, at most 2,000,000 allowed. {unchanged}"),
            false,
        ),
        (
            Failure::Limit(limit(Resource::ResultRecords, 50_001, 50_000)),
            "Effective contents unavailable".to_string(),
            format!("The result exceeds a supported limit: 50,001 records of the result, at most 50,000 allowed. {unchanged}"),
            false,
        ),
        (
            Failure::Resolve(ResolveError::NoPackage(Uuid::v7(0, [0; 10]))),
            "Effective contents unavailable".to_string(),
            UNRESOLVABLE.to_string(),
            false,
        ),
        (
            Failure::from(SnapshotError::Unbuildable("the rows do not match the project's tables".into())),
            "Effective contents unavailable".to_string(),
            "The model as it is could not be read for the calculation. Trying again unchanged fails the same way. The authored diagram is unchanged."
                .to_string(),
            false,
        ),
    ];
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (failure, heading, sentence, retry) in &cases {
            let (mut h, _, sales_d, cards) = sales_open(theme);
            let failure = failure.clone();
            uml_of_mut(h.state_mut()).effective = Worker::new(move |_, _| Err(failure.clone()));
            select(&mut h, &cards);
            let bounds = cards.map(|c| node_bounds(&h, &c.to_string()));
            let before = (revision(&h), h.state().session.as_ref().unwrap().undo_label().map(str::to_string));
            toggle(&mut h);
            let texts = answered(&mut h);
            let case = format!("{theme:?}, {heading}");
            assert!(matches!(reading(&h), Standing::Failed(_)), "{case}: {:?}", reading(&h));
            assert!(texts.iter().any(|t| t == HEADING), "{case}: the band's heading in {texts:?}");
            assert!(texts.contains(heading) && texts.contains(sentence), "{case}: said in {texts:?}");
            let want: Vec<&str> = if *retry { vec![UNAVAILABLE, RETRY] } else { vec![UNAVAILABLE] };
            assert_eq!(said(&h), want, "{case}: recorded");
            verified_said(&h, if *retry { "Update failed · Findings unavailable" } else { "Result unavailable · Not verified" });
            toggle(&mut h);
            assert!(!effective(&h, sales_d), "{case}: left");
            let recorded = ids(&h);
            assert!(cards.iter().all(|c| recorded.contains(&format!("workspace.canvas.node.{c}"))), "{case}: the authored cards drawn");
            assert_eq!(cards.map(|c| node_bounds(&h, &c.to_string())), bounds, "{case}: where they were");
            assert_eq!(selection(&h), cards.to_vec(), "{case}: the selection back");
            let after = (revision(&h), h.state().session.as_ref().unwrap().undo_label().map(str::to_string));
            assert_eq!(after, before, "{case}: no undo step, the revision unchanged");
            assert!(said(&h).is_empty(), "{case}: nothing said on the authored diagram");
        }
    }
}

/// 399-E1 in French, in light and dark (design E5): a limit's sentence agrees with what it counts,
/// whatever its gender and whatever reached the limit, the units of work and the lines of a view
/// (feminine) as the levels of nesting (masculine), its numbers grouped with no-break spaces.
#[test]
fn a_limit_reads_right_in_french_whatever_it_counts() {
    #[rustfmt::skip]
    let cases = [
        (Resource::SnapshotReferences, 100_001, 100_000, "La lecture du modèle dépasse une limite prise en charge : 100\u{a0}001 références du modèle lu, pour un maximum autorisé de 100\u{a0}000."),
        (Resource::Work, 1_000_001, 1_000_000, "Le calcul dépasse une limite prise en charge : 1\u{a0}000\u{a0}001 unités de travail, pour un maximum autorisé de 1\u{a0}000\u{a0}000."),
        (Resource::Depth, 257, 256, "L’imbrication du modèle dépasse la profondeur prise en charge : 257 niveaux de possession ou d’imbrication, pour un maximum autorisé de 256."),
        (Resource::CanvasLines, 5_001, 5_000, "Le résultat dépasse une limite prise en charge : 5\u{a0}001 lignes dans une vue, pour un maximum autorisé de 5\u{a0}000."),
    ];
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (resource, attempted, cap, named) in cases {
            let (mut h, ..) = sales_open(theme);
            h.state_mut().state.language = "fr".into();
            h.run();
            let failure = Failure::Limit(LimitReached { resource, attempted, cap });
            uml_of_mut(h.state_mut()).effective = Worker::new(move |_, _| Err(failure.clone()));
            toggle(&mut h);
            let texts = answered(&mut h);
            let want = format!("{named} Réessayer sans changement atteint la même limite. Le diagramme créé est inchangé.");
            assert!(texts.contains(&want), "{theme:?}, {resource:?}: {want:?} in {texts:?}");
            archforge_ui_egui::i18n::set_language("en");
        }
    }
}

/// 399-E1, in light and dark (design E3): a package with no effective contents publishes an empty
/// result, which says so under its path, offers no Try again and looks like no failure.
#[test]
fn an_empty_package_says_it_has_no_effective_contents() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let s = h.state_mut().session.as_mut().unwrap();
        let empty = id(s.execute("uml.package.add", &json!({ "name": "Archive" })).unwrap().value);
        let empty_d = own_diagram(s, empty);
        archforge_ui_egui::canvas::open(h.state_mut(), empty_d);
        h.run();
        toggle(&mut h);
        let texts = answered(&mut h);
        assert!(matches!(reading(&h), Standing::Published { drawing: Drawing::Empty, .. }), "{theme:?}: {:?}", reading(&h));
        let st = h.state().session.as_ref().unwrap().doc();
        let path = format!("{} › Archive", archforge_core::name_of(st, archforge_uml::commands::model(st).unwrap()));
        assert_eq!(band_path(&texts), path, "{theme:?}: the path");
        for want in ["No effective contents", "This package has no available elements. The authored diagram is unchanged."] {
            assert!(texts.iter().any(|t| t == want), "{theme:?}: {want} in {texts:?}");
        }
        assert_eq!(said(&h), vec![EMPTY], "{theme:?}: recorded, with no Try again");
    }
}

/// 399-E1, in light and dark: a result past the canvas's limits is published, so the band shows its
/// path and its members stay pageable, but no cards are drawn: the canvas says Canvas limit reached
/// with the result's counts and the cap passed, and offers no Try again.
#[test]
fn a_scene_past_the_canvas_limits_gives_its_counts_and_keeps_the_members_pageable() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, _) = sales_open(theme);
        let order = named(&h, archforge_uml::CLASS, "Order");
        let attribute = json!({ "class": order.to_string(), "name": "id", "type": "Integer" });
        h.state_mut().session.as_mut().unwrap().execute("uml.attribute.add", &attribute).unwrap();
        uml_of_mut(h.state_mut()).effective = drawn_as(Scene::CanvasLimit { resource: Resource::CanvasCards, cards: 5_001, lines: 7, bytes: 0 });
        toggle(&mut h);
        let texts = answered(&mut h);
        assert!(matches!(reading(&h), Standing::Published { drawing: Drawing::CanvasLimit { .. }, .. }), "{theme:?}: {:?}", reading(&h));
        assert_eq!(band_path(&texts), sales_path(&h), "{theme:?}: the path published");
        let sentence = "Cards: 5001 · Lines: 7. Drawing them would pass the limit of 5000 cards in one view. The result itself is whole.";
        for want in ["Canvas limit reached", sentence] {
            assert!(texts.iter().any(|t| t == want), "{theme:?}: {want} in {texts:?}");
        }
        assert_eq!(said(&h), vec![UNAVAILABLE], "{theme:?}: recorded, with no Try again");
        let tab = h.state().canvas.active.unwrap();
        let Showing::Effective { request: Some(n), .. } = h.state().canvas.effective[&tab].showing else { panic!("{theme:?}: no request") };
        let Progress::Ready(published) = uml_of(h.state()).effective.progress(n) else { panic!("{theme:?}: not published") };
        let page = archforge_uml::effective::pages::members(&published.result, n, None, 100).unwrap();
        assert_eq!(page.entries.len(), 1, "{theme:?}: Order's attribute is a page's member");
    }
}

/// 399-E1, in light and dark: after a result is published, a request that fails or updates never
/// shows it as current: only its path stays in the band, and the canvas says the request stopped,
/// with Try again. Try again asks once for the package as the project shows it now and says it is
/// updating, without Try again, so pressing again starts no other request; once it answers, the
/// new result shows. Nor do its findings (399-E2): the band says they are unavailable after the
/// failure and pending while updating, and the new result's own once it answers.
#[test]
fn trying_again_updates_once_and_never_shows_the_old_result_as_current() {
    const REAL: u8 = 0;
    const FAIL: u8 = 1;
    const HOLD: u8 = 2;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, _) = sales_open(theme);
        // UML's own resolver, failing past its deadline or held until told otherwise when asked to.
        let mode = Arc::new(AtomicU8::new(REAL));
        let told = Arc::clone(&mode);
        uml_of_mut(h.state_mut()).effective = Worker::new(move |job, cancel| {
            let started = std::time::Instant::now();
            while told.load(Ordering::SeqCst) == HOLD && !cancel.load(Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::yield_now();
            }
            match told.load(Ordering::SeqCst) {
                FAIL => Err(Failure::DeadlineExceeded),
                _ => resolve_frozen(&archforge_notations::NOTATIONS, job, cancel),
            }
        });
        toggle(&mut h);
        let path = band_path(&answered(&mut h)).to_string();
        assert!(
            matches!(reading(&h), Standing::Published { drawing: Drawing::Scene(_), verification, .. } if verification == checked()),
            "{theme:?}: published, {:?}",
            reading(&h)
        );
        assert!(said(&h).is_empty(), "{theme:?}: the scene says nothing");
        verified_said(&h, "No unresolved checks");
        // A change made on the authored diagram, so entering again resolves anew; it fails.
        toggle(&mut h);
        let invoice = named(&h, archforge_uml::CLASS, "Invoice");
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.rename", json!({ "class": invoice.to_string(), "name": "Bill" })).unwrap();
        mode.store(FAIL, Ordering::SeqCst);
        toggle(&mut h);
        let texts = answered(&mut h);
        assert_eq!(reading(&h), Standing::Failed(Failed::Transient), "{theme:?}: failed, not the old result");
        assert_eq!(band_path(&texts), path, "{theme:?}: only the path stays");
        assert!(STOPPED.iter().all(|want| texts.iter().any(|t| t == want)), "{theme:?}: said in {texts:?}");
        assert_eq!(said(&h), vec![UNAVAILABLE, RETRY], "{theme:?}: Try again offered");
        verified_said(&h, "Update failed · Findings unavailable");
        let before = uml_of(h.state()).effective.pending(Requester::View);
        assert_eq!(before, None, "{theme:?}: nothing pending");
        mode.store(HOLD, Ordering::SeqCst);
        let at = rect_of(&h, RETRY).center();
        click(&mut h, at);
        let asked = uml_of(h.state()).effective.pending(Requester::View).map(|(n, c)| (n, c.package)).expect("asked again");
        assert!(matches!(reading(&h), Standing::Updating { .. }), "{theme:?}: updating, {:?}", reading(&h));
        let texts = painted(&h);
        assert!(UPDATING.iter().all(|want| texts.iter().any(|t| t == want)), "{theme:?}: said in {texts:?}");
        assert_eq!(band_path(&texts), path, "{theme:?}: the path still");
        assert_eq!(said(&h), vec![REFRESHING], "{theme:?}: no Try again while updating");
        verified_said(&h, "Refreshing · Findings pending");
        click(&mut h, at);
        click(&mut h, at);
        assert_eq!(uml_of(h.state()).effective.pending(Requester::View).map(|(n, c)| (n, c.package)), Some(asked), "{theme:?}: the same request");
        // At most one job for the package, queued or already running, never a queue of retries.
        let counts = uml_of(h.state()).effective.counts();
        assert!(counts.queued + counts.running <= 1, "{theme:?}: one job at most: {counts:?}");
        mode.store(REAL, Ordering::SeqCst);
        let texts = answered(&mut h);
        assert!(
            matches!(reading(&h), Standing::Published { drawing: Drawing::Scene(_), verification, .. } if verification == checked()),
            "{theme:?}: the new result, {:?}",
            reading(&h)
        );
        assert_eq!(band_path(&texts), path, "{theme:?}: its path");
        assert!(said(&h).is_empty(), "{theme:?}: nothing said over the scene");
        verified_said(&h, "No unresolved checks");
    }
}

/// A result checked and finding nothing, nothing left unsettled.
fn checked() -> Verification {
    Verification { checks: Checks::NoViolations, unresolved: Vec::new(), unsettled: Vec::new(), unsettled_total: 0 }
}

/// The words the band reads out for how far the result is verified, recorded as [`VERIFICATION`].
fn verified_said(h: &Harness<'static, Shell>, words: &str) {
    read_out(h, words, VERIFICATION);
}

/// A project opened from rows whose stored merges close a cycle, as `merge_projects` in the models'
/// tests stores one: Sales and Shared each hold Order and merge each other, the merge back added
/// as no edit adds it; Sales's own diagram shows Sales's Order and is open. Gives the harness,
/// Sales's diagram and Order's card.
fn cycle_opened(theme: ThemeKind) -> (Harness<'static, Shell>, Uuid, Uuid) {
    let notations = &archforge_notations::NOTATIONS;
    let (tables, junctions) = notations.storage();
    let ids = test_ids();
    let mut s = notations.new_project_session("Commerce platform", Box::new(move || ids())).unwrap();
    let run = |s: &mut archforge_notations::Session, cmd: &str, p: serde_json::Value| id(s.execute(cmd, &p).unwrap().value);
    let [sales, shared] = ["Sales", "Shared"].map(|n| run(&mut s, "uml.package.add", json!({ "name": n })));
    let order = run(&mut s, "uml.class.add", json!({ "package": sales.to_string(), "name": "Order" }));
    run(&mut s, "uml.class.add", json!({ "package": shared.to_string(), "name": "Order" }));
    let sales_d = own_diagram(&mut s, sales);
    let at = json!({ "diagram": sales_d.to_string(), "element": order.to_string(), "x": 160, "y": 200, "width": 200, "height": 120 });
    let card = run(&mut s, "diagram.place", at);
    let at = s.token();
    let merge = json!({ "receiving_package": sales.to_string(), "merged_package": shared.to_string(),
        "expected_revision": { "history": at.history, "revision": at.revision } });
    run(&mut s, "uml.package-merge.add", merge);
    // The merge back takes an id of a later moment than the session's.
    let rows = archforge_mof::rows::snapshot(s.doc(), &tables, &junctions).unwrap();
    let mut st = notations.store(Box::new(|| Uuid::v7(1_761_670_900_000, [9; 10]))).unwrap();
    archforge_mof::rows::restore(&mut st, &rows, &tables, &junctions).unwrap();
    let back = st.create(archforge_uml::PACKAGE_MERGE).unwrap();
    st.set(back, archforge_uml::package_merge::MERGED_PACKAGE, archforge_mof::Value::Ref(st.by_uuid(sales).unwrap())).unwrap();
    st.push(st.by_uuid(shared).unwrap(), archforge_uml::package::PACKAGE_MERGE, archforge_mof::Value::Ref(back)).unwrap();
    let cycle = Arc::new(archforge_mof::rows::snapshot(&st, &tables, &junctions).unwrap());
    let (mut h, _) = saving_harness(Some(archforge_ui_egui::Opened { model: Some(cycle), ..commerce() }), None);
    h.state_mut().state.theme = theme;
    archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
    h.run();
    (h, sales_d, card)
}

/// 399-E2, in light and dark (design E14): a project whose stored merges close a cycle, Sales's
/// own diagram open with Order on it and selected, says on entering that the model is invalid and
/// what it breaks, in other words than a model the resolver refuses, with no Try again, and that
/// the result is not verified; leaving gives back the authored diagram, its card where it was and
/// the selection.
#[test]
fn a_model_invalid_as_stored_says_so_and_keeps_the_authored_contents() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, card) = cycle_opened(theme);
        assert!(h.state().session.as_ref().unwrap().invalid().is_some(), "{theme:?}: opened as invalid as stored");
        select(&mut h, &[card]);
        let bounds = node_bounds(&h, &card.to_string());
        toggle(&mut h);
        let texts = answered(&mut h);
        let found = "Merge cycle found.";
        assert_eq!(reading(&h), Standing::Failed(Failed::InvalidModel { found: found.into() }), "{theme:?}");
        let sentence = format!("{found} Effective contents are unavailable until the model is corrected. Authored contents remain available.");
        for want in ["Invalid model", &sentence] {
            assert!(texts.iter().any(|t| t == want), "{theme:?}: {want} in {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == UNRESOLVABLE), "{theme:?}: not said as a model the resolver refuses");
        assert_eq!(said(&h), vec![UNAVAILABLE], "{theme:?}: recorded, with no Try again");
        verified_said(&h, "Result unavailable · Not verified");
        toggle(&mut h);
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!(node_bounds(&h, &card.to_string()), bounds, "{theme:?}: the authored card where it was");
        assert_eq!(selection(&h), vec![card], "{theme:?}: the selection back");
        assert!(said(&h).is_empty() && !ids(&h).iter().any(|i| i == VERIFICATION), "{theme:?}: nothing said on the authored diagram");
    }
}

/// 399-E2, in light and dark: A imports Shared and B, B imports A back and D, and Shared and D each
/// hold an Order, so either could be A's: the cycle leaves no stable answer. Entering A's own
/// diagram says the effective contents are unresolved, how many elements the cycles leave
/// unsettled and the first, and that this is a case that cannot be settled, not an error in the
/// model, in other words than a model the resolver refuses or an invalid one, with no Try again;
/// leaving gives back the authored diagram.
#[test]
fn an_import_cycle_without_one_stable_answer_says_it_cannot_be_settled() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = workspace_harness(theme, egui::vec2(1440.0, 900.0));
        let s = h.state_mut().session.as_mut().unwrap();
        let [a, b, shared, d] = ["A", "B", "Shared", "D"].map(|n| id(s.execute("uml.package.add", &json!({ "name": n })).unwrap().value));
        for package in [shared, d] {
            s.execute("uml.class.add", &json!({ "package": package.to_string(), "name": "Order" })).unwrap();
        }
        for (from, to) in [(a, shared), (a, b), (b, a), (b, d)] {
            let at = s.token();
            let p = json!({ "importing_package": from.to_string(), "imported_package": to.to_string(), "visibility": "public",
                "expected_revision": { "history": at.history, "revision": at.revision } });
            s.execute("uml.package-import.add", &p).unwrap();
        }
        let a_d = own_diagram(s, a);
        archforge_ui_egui::canvas::open(h.state_mut(), a_d);
        h.run();
        toggle(&mut h);
        let texts = answered(&mut h);
        let unsettled = "The import cycles this package reaches leave 2 elements, Order first, without one stable answer.";
        assert_eq!(reading(&h), Standing::Failed(Failed::Undecided { said: unsettled.into() }), "{theme:?}");
        let sentence = format!("{unsettled} This case cannot be settled; it is not an error found in the model. The authored diagram is unchanged.");
        for want in ["Effective contents unresolved", &sentence] {
            assert!(texts.iter().any(|t| t == want), "{theme:?}: {want} in {texts:?}");
        }
        assert!(!texts.iter().any(|t| t == UNRESOLVABLE || t == "Invalid model"), "{theme:?}: said as neither a refusal nor an invalid model");
        assert_eq!(said(&h), vec![UNAVAILABLE], "{theme:?}: recorded, with no Try again");
        verified_said(&h, "Result unavailable · Not verified");
        toggle(&mut h);
        assert!(!effective(&h, a_d), "{theme:?}: left");
        assert!(said(&h).is_empty(), "{theme:?}: nothing said on the authored diagram");
    }
}

/// Sales's own diagram open with Order and Invoice on it ([`sales_open`]), Sales merging Shared,
/// whose Order gives `amount` the type Money of the package Lib where Sales's Order gives it none,
/// and neither gives `note` one. With `violated`, each Order also has `id`, Shared's static, which
/// breaks a merge rule about what the packages hold. Gives the harness, Sales's diagram and the
/// cards.
fn merging_sales(theme: ThemeKind, violated: bool) -> (Harness<'static, Shell>, Uuid, [Uuid; 2]) {
    let (mut h, sales, sales_d, cards) = sales_open(theme);
    let order = named(&h, archforge_uml::CLASS, "Order");
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| id(s.execute(cmd, &p).unwrap().value);
    let [shared, lib] = ["Shared", "Lib"].map(|n| run("uml.package.add", json!({ "name": n })));
    let money = run("uml.data-type.add", json!({ "package": lib.to_string(), "name": "Money" }));
    let theirs = run("uml.class.add", json!({ "package": shared.to_string(), "name": "Order" }));
    let attribute = |class: Uuid, name: &str, ty: Option<&str>, is_static: bool| {
        let mut p = json!({ "class": class.to_string(), "name": name, "static": is_static });
        if let Some(ty) = ty {
            p["type"] = json!(ty);
        }
        p
    };
    let money = money.to_string();
    let mut attributes = vec![attribute(order, "amount", None, false), attribute(theirs, "amount", Some(&money), false)];
    attributes.extend([attribute(order, "note", None, false), attribute(theirs, "note", None, false)]);
    if violated {
        attributes.extend([attribute(order, "id", Some("Integer"), false), attribute(theirs, "id", Some("Integer"), true)]);
    }
    for p in attributes {
        run("uml.attribute.add", p);
    }
    let at = s.token();
    let p = json!({ "receiving_package": sales.to_string(), "merged_package": shared.to_string(),
        "expected_revision": { "history": at.history, "revision": at.revision } });
    s.execute("uml.package-merge.add", &p).unwrap();
    h.run();
    (h, sales_d, cards)
}

/// What the band says of Order's `amount` in Sales merging Shared ([`merging_sales`]): no rule
/// gives it a type, Sales's Order giving none and Shared's Lib's Money, each source by the
/// classifier that owns it, by the paths the result read.
fn amount_unresolved(h: &Harness<'static, Shell>) -> String {
    let model = sales_path(h).trim_end_matches(" › Sales").to_string();
    format!(
        "Type unresolved for {model} › Sales › Order › amount: none in {model} › Sales › Order; {model} › Lib › Money in {model} › Shared › Order"
    )
}

/// How the check of Order's `amount` in Sales merging Shared ([`merging_sales`]) that could not be
/// evaluated is worded, as the Problems section words it: the merge rule on matching typed
/// elements' types, by its clause, before the sources it names.
const AMOUNT_UNCHECKED: &str = "Package merge rule UML 2.5.1 §12.2.3.3 C6 could not be checked: ";

/// 399-E2, in light and dark (design E2): a result some of whose checks could not be evaluated
/// says, in its band, that it is not fully verified and how many checks are unresolved, `amount`'s
/// type one, the merge's own validity, which only repeats it, none; and names each type no rule
/// gives with what each source gives, a source giving none said as none;
/// a type absent from every source is no unresolved type and is not named. It says so whatever is
/// selected: after the selection changes by a command, a click on the empty canvas and Select all,
/// the band reads the same.
#[test]
fn a_result_not_fully_verified_says_how_many_checks_are_unresolved_whatever_is_selected() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, cards) = merging_sales(theme, false);
        toggle(&mut h);
        let texts = answered(&mut h);
        let amount = amount_unresolved(&h);
        let Standing::Published { verification, .. } = reading(&h) else { panic!("{theme:?}: {:?}", reading(&h)) };
        let Verification { checks, unresolved, unsettled, unsettled_total } = verification;
        assert_eq!((checks, unsettled, unsettled_total), (Checks::NotFullyVerified { unresolved: 1 }, vec![amount.clone()], 1), "{theme:?}");
        let [check] = &unresolved[..] else { panic!("{theme:?}: one check worded: {unresolved:?}") };
        assert!(check.starts_with(AMOUNT_UNCHECKED), "{theme:?}: {check}");
        let status = "Not fully verified · 1 unresolved check";
        for want in [status, &amount] {
            assert!(texts.iter().any(|t| t == want), "{theme:?}: {want} in {texts:?}");
        }
        assert!(!texts.iter().any(|t| t.contains(" › note")), "{theme:?}: a type no source gives is not unresolved: {texts:?}");
        let words = format!("{status} · {amount}");
        verified_said(&h, &words);
        let empty = rect_of(&h, VERIFICATION).center() + egui::vec2(0.0, 320.0);
        let changes: [(&str, Box<dyn Fn(&mut Harness<'static, Shell>)>); 3] = [
            ("a command", Box::new(move |h: &mut Harness<'static, Shell>| select(h, &cards))),
            ("a click on the empty canvas", Box::new(move |h: &mut Harness<'static, Shell>| click(h, empty))),
            (
                "Select all",
                Box::new(|h: &mut Harness<'static, Shell>| {
                    h.event(egui::Event::Key {
                        key: egui::Key::A,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::COMMAND,
                    });
                    h.run();
                }),
            ),
        ];
        for (change, by) in changes {
            by(&mut h);
            h.run();
            assert!(painted_has(&h, status) && painted_has(&h, &amount), "{theme:?}: after {change}: {:?}", painted(&h));
            verified_said(&h, &words);
        }
    }
}

/// UML's Effective contents as a tab asks them, each read of a request counted.
#[derive(Default)]
struct Counted(std::sync::atomic::AtomicUsize);

impl Counted {
    fn reads(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl archforge_shell_api::effective::EffectiveContents for Counted {
    fn context(&self, store: &archforge_mof::Store, d: archforge_mof::Obj) -> Option<Uuid> {
        archforge_uml_ui::effective::VIEW.context(store, d)
    }

    fn request(&self, cx: &mut archforge_shell_api::cx::Ctx, egui: &egui::Context, context: Uuid) -> Option<u64> {
        archforge_uml_ui::effective::VIEW.request(cx, egui, context)
    }

    fn read(&self, cx: &mut archforge_shell_api::cx::Ctx, egui: &egui::Context, request: u64) -> archforge_shell_api::effective::Reading {
        self.0.fetch_add(1, Ordering::SeqCst);
        archforge_uml_ui::effective::VIEW.read(cx, egui, request)
    }

    fn cancel(&self, cx: &mut archforge_shell_api::cx::Ctx, request: u64) {
        archforge_uml_ui::effective::VIEW.cancel(cx, request);
    }

    fn source_path(&self, store: &archforge_mof::Store, touched: archforge_mof::Obj) -> Option<Vec<String>> {
        archforge_uml_ui::effective::VIEW.source_path(store, touched)
    }
}

/// Has the active tab, which shows Effective contents, ask them of a [`Counted`] from here on.
fn counting(h: &mut Harness<'static, Shell>) -> &'static Counted {
    let counted: &'static Counted = Box::leak(Box::default());
    let tab = h.state().canvas.active.unwrap();
    match &mut h.state_mut().canvas.effective.get_mut(&tab).unwrap().showing {
        Showing::Effective { by, .. } => *by = counted,
        Showing::Authored { .. } => panic!("the tab shows the authored diagram"),
    }
    counted
}

/// What Properties last read of the result selected, as it holds it.
fn listed(h: &Harness<'static, Shell>) -> Arc<Inspection> {
    h.state().panels.inspected.as_ref().and_then(|r| r.inspection.clone()).expect("Properties read a result")
}

/// A result published is read once, however many frames draw it: its request is not read again,
/// so how far it is verified is not worked out again, and Properties lists Order's sources as it
/// read them (399-D), the band still saying how far it is verified. A change of revision asks
/// again, read until the next result publishes, and that one is read once too. The counter goes in
/// after the toggle asked, whose own frames may already have read the first result, so only the
/// revision asked after it must be read.
#[test]
fn frames_read_a_published_result_once_until_the_revision_changes() {
    let (mut h, ..) = merging_sales(ThemeKind::Light, false);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    toggle(&mut h);
    let counted = counting(&mut h);
    fitted(&mut h);
    pick_card(&mut h, "Order");
    let (reads, sources) = (counted.reads(), listed(&h));
    let words = format!("Not fully verified · 1 unresolved check · {}", amount_unresolved(&h));
    for _ in 0..30 {
        h.step();
    }
    assert_eq!(counted.reads(), reads, "thirty frames read nothing more");
    assert!(Arc::ptr_eq(&listed(&h), &sources), "Properties read Order's sources once");
    verified_said(&h, &words);
    let (shown, _) = scene(&h);
    let sales = named(&h, archforge_uml::PACKAGE, "Sales");
    made(&mut h, "uml.class.add", json!({ "package": sales.to_string(), "name": "Payment" }));
    for _ in 0..2000 {
        h.step();
        if matches!(reading(&h), Standing::Published { drawing: Drawing::Scene(ref s), .. } if !Arc::ptr_eq(s, &shown)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let again = counted.reads();
    assert!(again > reads && !Arc::ptr_eq(&scene(&h).0, &shown), "the next revision asked for and read until it published");
    for _ in 0..30 {
        h.step();
    }
    assert_eq!(counted.reads(), again, "the next result read once too");
}

/// 399-E2, in light and dark (design E2, E3): a result with a known violation, the property rule
/// `id` breaks (the merge's own validity, which only repeats it, not counted), says so in place of
/// its unresolved checks, and still names the type no rule gives; a result with neither says no
/// check is unresolved.
#[test]
fn known_violations_dominate_unresolved_checks() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = merging_sales(theme, true);
        toggle(&mut h);
        let texts = answered(&mut h);
        let amount = amount_unresolved(&h);
        let Standing::Published { verification, .. } = reading(&h) else { panic!("{theme:?}: {:?}", reading(&h)) };
        assert_eq!(verification.checks, Checks::Violations { violations: 1 }, "{theme:?}");
        assert_eq!(verification.unsettled, std::slice::from_ref(&amount), "{theme:?}: the unresolved type still named");
        let status = "Violations found · 1 known violation";
        assert!(texts.iter().any(|t| t == status), "{theme:?}: {status} in {texts:?}");
        assert!(!texts.iter().any(|t| t.starts_with("Not fully verified")), "{theme:?}: {texts:?}");
        verified_said(&h, &format!("{status} · {amount}"));
        let (mut h, _, _, _) = sales_open(theme);
        toggle(&mut h);
        let texts = answered(&mut h);
        assert_eq!(band_path(&texts), sales_path(&h), "{theme:?}: its path");
        assert!(
            matches!(reading(&h), Standing::Published { drawing: Drawing::Scene(_), verification, .. } if verification == checked()),
            "{theme:?}: {:?}",
            reading(&h)
        );
        verified_said(&h, "No unresolved checks");
    }
}

/// Sales merging Shared, whose Orders each hold a constraint named `positive` with another
/// expression, a check UML cannot evaluate, on Sales's open diagram; gives the check as the
/// Problems section words it: the merge rule on constraints, by its clause, and the two
/// constraints by their paths, joined by ` › `.
fn constraints_merged(theme: ThemeKind) -> (Harness<'static, Shell>, String) {
    let (mut h, sales, _, _) = sales_open(theme);
    let order = named(&h, archforge_uml::CLASS, "Order");
    let s = h.state_mut().session.as_mut().unwrap();
    let shared = id(s.execute("uml.package.add", &json!({ "name": "Shared" })).unwrap().value);
    let theirs = id(s.execute("uml.class.add", &json!({ "package": shared.to_string(), "name": "Order" })).unwrap().value);
    for (class, expression) in [(order, "total > 0"), (theirs, "total >= 1")] {
        let p = json!({ "context": class.to_string(), "name": "positive", "expression": expression, "constrained": [] });
        s.execute("uml.constraint.add", &p).unwrap();
    }
    let at = s.token();
    let p = json!({ "receiving_package": sales.to_string(), "merged_package": shared.to_string(),
        "expected_revision": { "history": at.history, "revision": at.revision } });
    s.execute("uml.package-merge.add", &p).unwrap();
    h.run();
    let model = root_name(&h);
    let check = format!(
        "Package merge rule UML 2.5.1 §12.2.3.10 C1 could not be checked: {model} › Sales › Order › positive · {model} › Shared › Order › positive"
    );
    (h, check)
}

/// 399-E2, in light and dark (design E2): the constraints of [`constraints_merged`] say through
/// UML's own resolver that the result is not fully verified with one unresolved check, the merge's
/// own validity, which only repeats it, not counted, worded for Properties, and lists no unresolved
/// type.
#[test]
fn one_constraint_that_cannot_be_evaluated_is_one_unresolved_check() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, check) = constraints_merged(theme);
        toggle(&mut h);
        let texts = answered(&mut h);
        let Standing::Published { verification, .. } = reading(&h) else { panic!("{theme:?}: {:?}", reading(&h)) };
        let checks = Checks::NotFullyVerified { unresolved: 1 };
        let one = Verification { checks, unresolved: vec![check], unsettled: Vec::new(), unsettled_total: 0 };
        assert_eq!(verification, one, "{theme:?}");
        let status = "Not fully verified · 1 unresolved check";
        assert!(texts.iter().any(|t| t == status), "{theme:?}: {status} in {texts:?}");
        verified_said(&h, status);
    }
}

/// FigCraft E2, in light and dark (design "Validation state and edit contract"): while the result
/// is not fully verified, Properties lists each check that could not be evaluated under a section
/// counting them, as the Problems section words it, with no result selected and under the sources
/// of the one selected; a screen reader reads the list by its section, each check in its
/// description. A result whose checks leave none unresolved lists no such section.
#[test]
fn properties_lists_each_unresolved_check_of_a_result_not_fully_verified() {
    const UNRESOLVED: &str = "workspace.canvas.effective.unresolved";
    let title = "Unresolved checks · 1";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, check) = constraints_merged(theme);
        inspecting(&mut h);
        answered(&mut h);
        assert!(painted_in_turn(&h, &["Select a result to see its sources.", title, &check]), "{theme:?}: none selected: {:?}", painted(&h));
        pick_card(&mut h, "Order");
        let shown = painted(&h);
        let (sources, listed) = (shown.iter().position(|t| t == "Sources · 2"), shown.iter().position(|t| t == title));
        assert!(sources.is_some() && listed > sources, "{theme:?}: under Order's sources: {shown:?}");
        assert!(painted_in_turn(&h, &[title, &check]), "{theme:?}: {shown:?}");
        assert_eq!(kind_of(&h, UNRESOLVED), "panel", "{theme:?}");
        assert!(rect_of(&h, UNRESOLVED).top() > rect_of(&h, SOURCES).bottom(), "{theme:?}: the checks under the sources");
        let said = h.get_by_label(title).accesskit_node().description().map(|d| d.to_string());
        assert_eq!(said.as_deref(), Some(check.as_str()), "{theme:?}: said whole");
        let (mut h, _, _, _) = sales_open(theme);
        inspecting(&mut h);
        answered(&mut h);
        assert!(!painted(&h).iter().any(|t| t.starts_with("Unresolved checks")), "{theme:?}: {:?}", painted(&h));
        assert!(!ids(&h).iter().any(|id| id == UNRESOLVED), "{theme:?}");
    }
}

/// 399-E1 with 399-B and 399-C1, in light and dark: after an Undo, while the tab asks for the
/// revision it left, the cards last drawn stay on the canvas under the words that say the contents
/// are refreshing, with the band's path last published, so they never read as current, nor do
/// their findings (399-E2); once that request fails, they go, and only the path stays in the band.
#[test]
fn the_last_cards_stay_under_the_refreshing_words_until_a_failure_drops_them() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, [card, _]) = sales_open(theme);
        let (order, _) = shown_by(&h, card);
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.rename", json!({ "class": order.to_string(), "name": "Purchase" })).unwrap();
        toggle(&mut h);
        boxed(&fitted(&mut h), "Purchase");
        let path = band_path(&painted(&h)).to_string();
        // From here a resolver held until told to fail past its deadline.
        let fail = Arc::new(AtomicU8::new(0));
        let told = Arc::clone(&fail);
        uml_of_mut(h.state_mut()).effective = Worker::new(move |_, cancel| {
            let started = std::time::Instant::now();
            while told.load(Ordering::SeqCst) == 0 && !cancel.load(Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::yield_now();
            }
            Err(Failure::DeadlineExceeded)
        });
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, canvas.center());
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating over the last scene, {:?}", reading(&h));
        let drawn: Vec<String> = text_boxes(&h).into_iter().filter(|(_, r)| canvas.contains_rect(*r)).map(|(t, _)| t).collect();
        assert!(drawn.iter().any(|t| t == "Purchase"), "{theme:?}: the last cards drawn, {drawn:?}");
        assert!(UPDATING.iter().all(|want| drawn.iter().any(|t| t == want)), "{theme:?}: said over them, {drawn:?}");
        assert_eq!(
            (said(&h), band_path(&painted(&h)).to_string()),
            (vec![REFRESHING.to_string()], path.clone()),
            "{theme:?}: the path last published"
        );
        verified_said(&h, "Refreshing · Findings pending");
        fail.store(1, Ordering::SeqCst);
        let texts = answered(&mut h);
        assert_eq!(reading(&h), Standing::Failed(Failed::Transient), "{theme:?}: failed");
        let drawn: Vec<String> = text_boxes(&h).into_iter().filter(|(_, r)| canvas.contains_rect(*r)).map(|(t, _)| t).collect();
        assert!(!drawn.iter().any(|t| t == "Purchase" || t == "Order"), "{theme:?}: no cards after the failure, {drawn:?}");
        assert!(STOPPED.iter().all(|want| texts.iter().any(|t| t == want)), "{theme:?}: said in {texts:?}");
        assert_eq!(band_path(&texts), path, "{theme:?}: only the path stays");
    }
}

/// The E2 fixture, with Document in Sales, placed nowhere, which Invoice specializes: the result's
/// one line, from Invoice to Document. Gives the harness and Sales's diagram, open.
fn invoice_is_a_document(theme: ThemeKind) -> (Harness<'static, Shell>, Uuid) {
    let (mut h, sales_d) = whole_package(theme);
    let sales = named(&h, archforge_uml::PACKAGE, "Sales");
    let document = made(&mut h, "uml.class.add", json!({ "package": sales.to_string(), "name": "Document" }));
    let invoice = named(&h, archforge_uml::CLASS, "Invoice");
    made(&mut h, "uml.generalization.add", json!({ "specific": invoice.to_string(), "general": document.to_string() }));
    h.run();
    (h, sales_d)
}

/// The scene published to the active tab, and the result selected in it.
fn scene(h: &Harness<'static, Shell>) -> (Arc<dyn Arranged>, Option<Key>) {
    let tab = h.state().canvas.active.unwrap();
    match h.state().canvas.effective.get(&tab).map(|v| &v.showing) {
        Some(showing @ Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(scene), .. }, .. }) => {
            (Arc::clone(scene), showing.selected().cloned())
        }
        other => panic!("no scene shown: {other:?}"),
    }
}

/// The key of the scene's card named `name`, and its place in the drawing order.
fn card_key(h: &Harness<'static, Shell>, name: &str) -> (Key, usize) {
    let (scene, _) = scene(h);
    let cards = scene.cards();
    let at = cards.iter().position(|c| c.card.title.text() == name).unwrap_or_else(|| panic!("no card {name}"));
    (cards[at].key.clone(), at)
}

/// The cards of `scene` where the canvas shows them, its arrangement wrapped into rows as wide as
/// the canvas (AR-893).
fn cards_shown(h: &Harness<'static, Shell>, scene: &Arc<dyn Arranged>) -> Vec<archforge_shell_api::effective::ResultCard> {
    archforge_ui_egui::testing::effective_cards(scene, rect_of(h, "workspace.canvas"))
}

/// How the canvas maps the scene's diagram units to the screen.
fn screen(h: &Harness<'static, Shell>) -> archforge_shell_api::canvas::View {
    archforge_shell_api::canvas::View { origin: rect_of(h, "workspace.canvas").min, pan: h.state().canvas.pan, zoom: h.state().canvas.zoom }
}

/// The scene's card named `name` on the screen.
fn card_on_screen(h: &Harness<'static, Shell>, name: &str) -> egui::Rect {
    let (scene, _) = scene(h);
    let place = cards_shown(h, &scene).into_iter().find(|c| c.card.title.text() == name).unwrap_or_else(|| panic!("no card {name}")).place;
    screen(h).rect(&place)
}

/// The scene's one line: its key, and its ends and middle on the screen, from its source to its
/// target, routed straight between its cards' borders.
fn line_on_screen(h: &Harness<'static, Shell>) -> (Key, [egui::Pos2; 3]) {
    let (scene, _) = scene(h);
    let (cards, lines) = (cards_shown(h, &scene), scene.lines());
    assert_eq!(lines.len(), 1, "one line in the scene");
    let (from, to) = (&cards[lines[0].ends[0]].place, &cards[lines[0].ends[1]].place);
    let route = archforge_diagram::route(archforge_diagram::Way::Straight, from, to, (0.5, 0.5), &[], &[]);
    let [first, last] = [route[0], route[route.len() - 1]].map(|(x, y)| screen(h).to_screen(x, y));
    (lines[0].key.clone(), [first, first.lerp(last, 0.5), last])
}

/// The distance from `at` to the segment from `a` to `b`.
fn off_segment(a: egui::Pos2, b: egui::Pos2, at: egui::Pos2) -> f32 {
    let ab = b - a;
    let t = if ab.length_sq() > 0.0 { ((at - a).dot(ab) / ab.length_sq()).clamp(0.0, 1.0) } else { 0.0 };
    (a + ab * t).distance(at)
}

/// Whether the last frame stroked a segment, in `colour` when given, passing within a pixel of
/// `at`; with how the shape holding it was closed, so an end mark's outline tells from the line.
fn stroked_at(h: &Harness<'static, Shell>, at: egui::Pos2, colour: Option<egui::Color32>) -> Vec<bool> {
    /// Collects under `s` whether each stroked shape passing by `at` is closed.
    fn walk(s: &egui::Shape, at: egui::Pos2, colour: Option<egui::Color32>, out: &mut Vec<bool>) {
        let inked = |c: egui::Color32| colour.is_none_or(|want| c == want);
        match s {
            egui::Shape::LineSegment { points: [a, b], stroke } if inked(stroke.color) && off_segment(*a, *b, at) <= 1.0 => out.push(false),
            egui::Shape::Path(p) if matches!(p.stroke.color, egui::epaint::ColorMode::Solid(c) if inked(c)) => {
                let mut points = p.points.clone();
                if p.closed && !points.is_empty() {
                    points.push(points[0]);
                }
                if points.windows(2).any(|w| off_segment(w[0], w[1], at) <= 1.0) {
                    out.push(p.closed);
                }
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, at, colour, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, at, colour, &mut out));
    out
}

/// Whether the screen reader's node named `label` says it is selected; panics when there is none.
fn said_selected(h: &Harness<'static, Shell>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().data().is_selected() == Some(true)
}

/// What the authored view holds and has set aside: the selection by id, the selection set aside
/// while Effective contents show, the revision and the undo step offered.
fn authored_selection(h: &Harness<'static, Shell>) -> (Vec<Uuid>, Option<Vec<Uuid>>, u64, Option<String>) {
    let tab = h.state().canvas.active.unwrap();
    let aside = match h.state().canvas.effective.get(&tab).map(|v| &v.showing) {
        Some(Showing::Effective { authored, .. }) => Some(authored.selection.clone()),
        _ => None,
    };
    (selection(h), aside, revision(h), h.state().session.as_ref().unwrap().undo_label().map(str::to_string))
}

/// 399-C2, in light and dark (FigCraft E2): the scene's line from Invoice to the Document it
/// specializes is drawn as an authored generalization is, along its route with its hollow triangle
/// at Document, under the cards. Each card has where its result comes from written over it, in the
/// notation's words: Order "Local + Merged", Invoice "Local", Money "Imported".
#[test]
fn the_scenes_lines_and_each_cards_origin_are_drawn() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        let texts = fitted(&mut h);
        let (_, [from, middle, to]) = line_on_screen(&h);
        assert!(card_on_screen(&h, "Invoice").expand(1.0).contains(from), "{theme:?}: from Invoice's border");
        assert!(card_on_screen(&h, "Document").expand(1.0).contains(to), "{theme:?}: to Document's border");
        let ink = egui::Color32::from(archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).text_secondary);
        assert!(stroked_at(&h, middle, Some(ink)).contains(&false), "{theme:?}: the line stroked through its middle");
        assert!(stroked_at(&h, to, Some(ink)).contains(&true), "{theme:?}: the triangle's outline, its tip at Document");
        for (name, origin) in [("Order", "Local + Merged"), ("Invoice", "Local"), ("Money", "Imported"), ("Document", "Local")] {
            let card = card_on_screen(&h, name);
            let over = texts
                .iter()
                .any(|(t, r)| t == origin && r.bottom() <= card.top() && r.bottom() > card.top() - 40.0 && (r.left() - card.left()).abs() < 1.0);
            assert!(over, "{theme:?}: {origin} over {name}'s card at {card:?}");
        }
    }
}

/// Sales's own diagram, open, over a package whose result draws a line of each adornment: Order
/// bills Invoice, a named association, beside Order's unnamed dependency on Invoice; Customer's
/// association with Order, qualified at Customer's end by number : Integer; and Sales's packages
/// Billing, which imports Ledger and privately imports Archive, and Ledger, which merges Archive.
fn adorned(theme: ThemeKind) -> Harness<'static, Shell> {
    let (mut h, sales, _, _) = sales_open(theme);
    let sales = sales.to_string();
    let [order, invoice] = ["Order", "Invoice"].map(|name| class_in(&h, "Sales", name).to_string());
    let customer = made(&mut h, "uml.class.add", json!({ "package": sales, "name": "Customer" })).to_string();
    made(&mut h, "uml.association.add", json!({ "from": order, "to": invoice, "name": "bills" }));
    made(&mut h, "uml.dependency.add", json!({ "client": order, "supplier": invoice }));
    let places = made(&mut h, "uml.association.add", json!({ "from": customer, "to": order }));
    made(&mut h, "uml.qualifier.add", json!({ "association": places.to_string(), "end": 0, "name": "number", "type": "Integer" }));
    let [billing, ledger, archive] =
        ["Billing", "Ledger", "Archive"].map(|name| made(&mut h, "uml.package.add", json!({ "name": name, "parent": sales })).to_string());
    let import = json!({ "importing_package": billing, "imported_package": ledger, "visibility": "public", "expected_revision": expected(&h) });
    made(&mut h, "uml.package-import.add", import);
    let access = json!({ "importing_package": billing, "imported_package": archive, "visibility": "private", "expected_revision": expected(&h) });
    made(&mut h, "uml.package-import.add", access);
    let merge = json!({ "receiving_package": ledger, "merged_package": archive, "expected_revision": expected(&h) });
    made(&mut h, "uml.package-merge.add", merge);
    h.run();
    h
}

/// The middle on the screen of the scene's line from the card named `from` to the one named `to`,
/// routed straight between their borders; panics when there is none.
fn middle_of(h: &Harness<'static, Shell>, from: &str, to: &str) -> egui::Pos2 {
    let (scene, _) = scene(h);
    let (cards, lines) = (cards_shown(h, &scene), scene.lines());
    let line = lines.iter().find(|l| (&*cards[l.ends[0]].card.title.text(), &*cards[l.ends[1]].card.title.text()) == (from, to));
    let line = line.unwrap_or_else(|| panic!("no line from {from} to {to}"));
    let route =
        archforge_diagram::route(archforge_diagram::Way::Straight, &cards[line.ends[0]].place, &cards[line.ends[1]].place, (0.5, 0.5), &[], &[]);
    let [first, last] = [route[0], route[route.len() - 1]].map(|(x, y)| screen(h).to_screen(x, y));
    first.lerp(last, 0.5)
}

/// In light and dark: a result line is drawn with the adornments an authored line of its
/// relationship has. The import writes «import» at its middle, the private import «access», the
/// merge «merge», and bills its name; Customer's association has a qualifier box against Customer's
/// card holding number : Integer, on the surface and framed in the line's ink. A screen reader names
/// each line by its kind, its ends and where it comes from, so bills and the dependency, both from
/// Order to Invoice, read apart, and the private import is the Package access its line shows, as
/// the authored canvas names it.
#[test]
fn a_result_line_shows_its_keyword_name_and_qualifiers_and_says_its_kind() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let mut h = adorned(theme);
        toggle(&mut h);
        let texts = fitted(&mut h);
        for (text, from, to) in
            [("«import»", "Billing", "Ledger"), ("«access»", "Billing", "Archive"), ("«merge»", "Ledger", "Archive"), ("bills", "Order", "Invoice")]
        {
            let middle = middle_of(&h, from, to);
            assert!(boxed(&texts, text).expand(12.0).contains(middle), "{theme:?}: {text} at the middle {middle:?} of {from} to {to}");
        }
        let p = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark);
        let (surface, ink) = (egui::Color32::from(p.surface), egui::Color32::from(p.text_secondary));
        let row = *boxed(&texts, "number : Integer");
        let rects = rect_shapes(&h);
        let framed = rects.iter().find(|(r, _, stroke)| *stroke == ink && r.contains_rect(row) && r.width() < row.width() + 40.0);
        let (qualifier, _, _) = *framed.unwrap_or_else(|| panic!("{theme:?}: no box framed in the line's ink around number : Integer"));
        assert!(rects.iter().any(|(r, fill, _)| *r == qualifier && *fill == surface), "{theme:?}: the box on the surface");
        let customer = card_on_screen(&h, "Customer");
        let against = [
            qualifier.right() - customer.left(),
            qualifier.left() - customer.right(),
            qualifier.bottom() - customer.top(),
            qualifier.top() - customer.bottom(),
        ];
        assert!(against.iter().any(|gap| gap.abs() < 1.0), "{theme:?}: the box {qualifier:?} against Customer's card {customer:?}");
        let said: Vec<String> = stops_said(&h).into_iter().map(|(name, ..)| name).collect();
        for line in [
            "Association · Line from Order to Invoice · Local",
            "Dependency · Line from Order to Invoice · Local",
            "Package import · Line from Billing to Ledger · Local",
            "Package access · Line from Billing to Archive · Local",
            "Package merge · Line from Ledger to Archive · Local",
        ] {
            assert!(said.iter().any(|s| s == line), "{theme:?}: {line} said, in {said:?}");
        }
    }
}

/// 399-C2, in light and dark: a click with Select on Order's card selects Order's result by its
/// key, the notation's own, which names it to the screen reader as selected with where it comes
/// from, and rings the card in the accent; a click on Invoice selects Invoice instead, and one
/// on the line, the line. A click on neither selects nothing. The authored selection is never
/// touched: none while Effective contents show, the one set aside kept, no undo step and the
/// revision unchanged, and leaving puts the authored selection back.
#[test]
fn clicking_a_card_or_a_line_selects_its_key_and_leaves_the_authored_selection() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        let nodes = node_ids(&h);
        assert_eq!(nodes.len(), 1, "{theme:?}: Order's card alone on the diagram");
        let order_node = Uuid::parse(nodes[0].trim_start_matches("workspace.canvas.node.")).unwrap();
        select(&mut h, &[order_node]);
        toggle(&mut h);
        fitted(&mut h);
        let during = authored_selection(&h);
        assert_eq!((during.0.clone(), during.1.clone()), (Vec::new(), Some(vec![order_node])), "{theme:?}: set aside on entering");
        let accent = egui::Color32::from(archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).accent);
        let (order, _) = card_key(&h, "Order");
        let card = card_on_screen(&h, "Order");
        click(&mut h, card.center());
        assert_eq!(scene(&h).1.as_ref(), Some(&order), "{theme:?}: Order's key selected");
        assert!(order.of::<archforge_uml::effective::LocalKey>().is_some(), "{theme:?}: the notation's own key");
        assert!(said_selected(&h, "Class · Order · Local + Merged"), "{theme:?}: said selected, with its origin");
        assert!(!said_selected(&h, "Class · Invoice · Local"), "{theme:?}: Invoice not said selected");
        let ring = rect_shapes(&h).iter().any(|(r, _, stroke)| *stroke == accent && r.contains_rect(card) && r.width() < card.width() + 12.0);
        assert!(ring, "{theme:?}: Order ringed in the accent");
        let (invoice, _) = card_key(&h, "Invoice");
        let at = card_on_screen(&h, "Invoice").center();
        click(&mut h, at);
        assert_eq!(scene(&h).1.as_ref(), Some(&invoice), "{theme:?}: Invoice's key selected");
        let (line, [_, middle, _]) = line_on_screen(&h);
        click(&mut h, middle);
        assert_eq!(scene(&h).1.as_ref(), Some(&line), "{theme:?}: the line's key selected");
        assert!(said_selected(&h, "Generalization · Line from Invoice to Document · Local"), "{theme:?}: the line said selected");
        assert!(!stroked_at(&h, middle, Some(accent)).is_empty(), "{theme:?}: the line drawn in the accent");
        assert_eq!(authored_selection(&h), during, "{theme:?}: the authored selection untouched");
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, egui::pos2(canvas.left() + 24.0, canvas.bottom() - 120.0));
        assert_eq!(scene(&h).1, None, "{theme:?}: a click on neither selects nothing");
        assert_eq!(authored_selection(&h), during, "{theme:?}: still untouched");
        toggle(&mut h);
        assert_eq!(selection(&h), vec![order_node], "{theme:?}: the authored selection back");
        assert_eq!(
            (revision(&h), h.state().session.as_ref().unwrap().undo_label().map(str::to_string)),
            (during.2, during.3),
            "{theme:?}: no undo step"
        );
    }
}

/// 399-C2, in light and dark: the keyboard reaches each card and line in view in turn, the cards
/// first in their drawing order, and selects what it reaches: Tab moves on, Shift+Tab back, and a
/// screen reader's focus selects as Tab does. The authored selection is never touched.
#[test]
fn the_keyboard_selects_each_card_and_line_in_turn() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let before = authored_selection(&h);
        let (scene_now, _) = scene(&h);
        let keys: Vec<Key> = scene_now.cards().into_iter().map(|c| c.key).chain(scene_now.lines().into_iter().map(|l| l.key)).collect();
        let mut tabs = 0;
        while scene(&h).1.is_none() {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            tabs += 1;
            assert!(tabs < 400, "{theme:?}: Tab never reached the scene");
        }
        assert_eq!(scene(&h).1.as_ref(), Some(&keys[0]), "{theme:?}: the first card first");
        for (i, want) in keys.iter().enumerate().skip(1) {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            assert_eq!(scene(&h).1.as_ref(), Some(want), "{theme:?}: stop {i} by Tab");
        }
        key(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT);
        assert_eq!(scene(&h).1.as_ref(), Some(&keys[keys.len() - 2]), "{theme:?}: back by Shift+Tab");
        h.get_by_label("Class · Order · Local + Merged").focus();
        h.run();
        assert_eq!(scene(&h).1, Some(card_key(&h, "Order").0), "{theme:?}: a screen reader's focus selects");
        assert_eq!(authored_selection(&h), before, "{theme:?}: the authored selection untouched");
    }
}

/// 399-C2, in light and dark: what is selected goes with the result it was selected in, and a
/// result keeps its key in the next. After Address is added to Sales, which puts it before the
/// imported Money in the drawing order, leaving and entering again publishes another result, in
/// which nothing is selected and Money keeps its key where its place moved.
#[test]
fn the_selection_goes_with_its_result_and_keys_outlast_it() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let (money, place) = card_key(&h, "Money");
        let at = card_on_screen(&h, "Money").center();
        click(&mut h, at);
        assert_eq!(scene(&h).1.as_ref(), Some(&money), "{theme:?}: selected");
        let (first, _) = scene(&h);
        toggle(&mut h);
        let sales = named(&h, archforge_uml::PACKAGE, "Sales");
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.add", json!({ "package": sales.to_string(), "name": "Address" })).unwrap();
        toggle(&mut h);
        let tab = h.state().canvas.active.unwrap();
        let next = |h: &Harness<'static, Shell>| match h.state().canvas.effective.get(&tab).map(|v| &v.showing) {
            Some(Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(scene), .. }, .. }) => !Arc::ptr_eq(scene, &first),
            _ => false,
        };
        for _ in 0..2000 {
            h.run();
            if next(&h) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(next(&h), "{theme:?}: another result published");
        assert_eq!(scene(&h).1, None, "{theme:?}: nothing selected in it");
        let (again, moved) = card_key(&h, "Money");
        assert_eq!((again, moved == place), (money.clone(), false), "{theme:?}: Money's key kept where its place moved");
        let at = card_on_screen(&h, "Money").center();
        click(&mut h, at);
        assert_eq!(scene(&h).1.as_ref(), Some(&money), "{theme:?}: selected by the same key");
    }
}

/// The result selected on the active tab, as `Showing::selected` gives it whatever the request
/// stands at.
fn selected(h: &Harness<'static, Shell>) -> Option<Key> {
    let tab = h.state().canvas.active.unwrap();
    h.state().canvas.effective.get(&tab).and_then(|v| v.showing.selected().cloned())
}

/// Presses Tab until the keyboard's focus comes back to a widget it reached before, a whole turn
/// of the window, asserting at each stop that nothing is selected on the active tab.
fn tab_round_selects_nothing(h: &mut Harness<'static, Shell>, what: &str) {
    let mut reached = Vec::new();
    for _ in 0..400 {
        key(h, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(selected(h), None, "{what}: Tab selected a result");
        let Some(at) = h.ctx.memory(|m| m.focused()) else { continue };
        if reached.contains(&at) {
            return;
        }
        reached.push(at);
    }
    panic!("{what}: the keyboard's focus never came round");
}

/// 399-C2 with 399-E1 and 399-F, in light and dark: only the scene published is picked in. After an
/// Undo, while the tab asks for the revision it left, the last scene stays drawn under the
/// refreshing words, its line dimmed to the same 40 % as its cards; nothing is selected in it,
/// Order, selected before and held, included; neither a click on one of its cards nor a whole turn
/// of Tab selects anything, and a screen reader finds none of its cards or its line. After a
/// failure nothing is selected either. Once Try again publishes another result, Order, held all
/// along, is selected there as its counterpart, and a click there picks again, by key.
#[test]
fn only_the_scene_published_is_picked_in() {
    const REAL: u8 = 0;
    const FAIL: u8 = 1;
    const HOLD: u8 = 2;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let (order, _) = card_key(&h, "Order");
        let (order_card, invoice_at) = (card_on_screen(&h, "Order"), card_on_screen(&h, "Invoice").center());
        let (_, [_, middle, _]) = line_on_screen(&h);
        let (first, _) = scene(&h);
        click(&mut h, order_card.center());
        assert_eq!(selected(&h), Some(order.clone()), "{theme:?}: Order selected in the scene published");
        // From here UML's own resolver, held until told to answer or to fail past its deadline.
        let mode = Arc::new(AtomicU8::new(HOLD));
        let told = Arc::clone(&mode);
        uml_of_mut(h.state_mut()).effective = Worker::new(move |job, cancel| {
            let started = std::time::Instant::now();
            while told.load(Ordering::SeqCst) == HOLD && !cancel.load(Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::yield_now();
            }
            match told.load(Ordering::SeqCst) {
                FAIL => Err(Failure::DeadlineExceeded),
                _ => resolve_frozen(&archforge_notations::NOTATIONS, job, cancel),
            }
        });
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating over the last scene, {:?}", reading(&h));
        assert_eq!(selected(&h), None, "{theme:?}: nothing selected while updating");
        let palette = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark);
        let (ink, surface) = (egui::Color32::from(palette.text_secondary), egui::Color32::from(palette.surface));
        assert!(stroked_at(&h, middle, Some(ink.gamma_multiply(0.4))).contains(&false), "{theme:?}: the line dimmed to 40 %");
        assert!(stroked_at(&h, middle, Some(ink)).is_empty(), "{theme:?}: and never at its full ink");
        let dimmed =
            rect_shapes(&h).iter().any(|(r, fill, _)| *fill == surface.gamma_multiply(0.4) && (r.center() - order_card.center()).length() < 1.0);
        assert!(dimmed, "{theme:?}: Order's card dimmed to the same 40 %");
        for label in ["Class · Order · Local + Merged", "Class · Invoice · Local", "Generalization · Line from Invoice to Document · Local"] {
            assert!(h.query_by_label(label).is_none(), "{theme:?}: a screen reader finds no {label}");
        }
        click(&mut h, invoice_at);
        assert_eq!(selected(&h), None, "{theme:?}: a click on a dimmed card selects nothing");
        assert!(matches!(reading(&h), Standing::Updating { .. }), "{theme:?}: still updating");
        tab_round_selects_nothing(&mut h, &format!("{theme:?}, updating"));
        mode.store(FAIL, Ordering::SeqCst);
        answered(&mut h);
        assert_eq!((reading(&h), selected(&h)), (Standing::Failed(Failed::Transient), None), "{theme:?}: failed, nothing selected");
        mode.store(REAL, Ordering::SeqCst);
        let retry = rect_of(&h, RETRY).center();
        click(&mut h, retry);
        answered(&mut h);
        let (next, picked) = scene(&h);
        assert!(!Arc::ptr_eq(&next, &first), "{theme:?}: another result published");
        assert_eq!(picked, Some(order), "{theme:?}: Order, held, selected as its counterpart");
        let (invoice, _) = card_key(&h, "Invoice");
        let at = card_on_screen(&h, "Invoice").center();
        click(&mut h, at);
        assert_eq!(selected(&h), Some(invoice), "{theme:?}: a click picks again, by key");
    }
}

/// 399-C2 with 399-B, in light and dark: a click with Select on a card picks it and is refused
/// nothing. A press there with a tool that makes things is refused, as anywhere on the canvas:
/// Select is the tool again, and nothing is picked. A key that would edit the result the keyboard
/// brought into focus is refused alike, the result still selected. The model, its layout and its
/// history never change.
#[test]
fn a_pick_is_no_edit_and_an_edit_of_a_result_is_refused() {
    use archforge_shell_api::canvas::Tool;
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let before = history(&h);
        let (order, _) = card_key(&h, "Order");
        let at = card_on_screen(&h, "Order").center();
        h.state_mut().canvas.tool = Tool::Place(uml_classifier::TOOL);
        click(&mut h, at);
        let refused = (h.state().canvas.notice.as_deref(), h.state().canvas.tool, selected(&h));
        assert_eq!(refused, (Some(READ_ONLY), Tool::Select, None), "{theme:?}: a press with the class tool refused, picking nothing");
        h.state_mut().canvas.notice = None;
        click(&mut h, at);
        assert_eq!((h.state().canvas.notice.as_deref(), selected(&h)), (None, Some(order)), "{theme:?}: a click with Select picks");
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, egui::pos2(canvas.left() + 24.0, canvas.bottom() - 120.0));
        assert_eq!(selected(&h), None, "{theme:?}: a click on neither selects nothing");
        let mut tabs = 0;
        while selected(&h).is_none() {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            tabs += 1;
            assert!(tabs < 400, "{theme:?}: Tab never reached the scene");
        }
        let first = scene(&h).0.cards()[0].key.clone();
        assert_eq!(selected(&h), Some(first.clone()), "{theme:?}: the first card in focus");
        for (k, m) in
            [(egui::Key::Delete, egui::Modifiers::NONE), (egui::Key::Backspace, egui::Modifiers::NONE), (egui::Key::Enter, egui::Modifiers::COMMAND)]
        {
            key(&mut h, k, m);
            let after = (h.state().canvas.notice.as_deref(), selected(&h));
            assert_eq!(after, (Some(READ_ONLY), Some(first.clone())), "{theme:?}: {m:?} {k:?} on the result in focus refused");
            h.state_mut().canvas.notice = None;
        }
        assert_eq!(history(&h), before, "{theme:?}: nothing changed");
    }
}

/// 399-C2, in light and dark: where a line's end meets its card, the card is picked, as a press on
/// the authored canvas finds a node before a line (`Grid::hit`). A click one unit inside Invoice's
/// border, right on the end of its line to Document and within the line's reach, picks Invoice;
/// one unit outside, on the line, picks the line.
#[test]
fn where_a_line_meets_its_card_the_card_is_picked() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let (scene_now, _) = scene(&h);
        let (cards, lines) = (cards_shown(&h, &scene_now), scene_now.lines());
        let (invoice, line) = (card_key(&h, "Invoice").0, lines[0].key.clone());
        assert_eq!(cards[lines[0].ends[0]].key, invoice, "{theme:?}: the line starts at Invoice");
        let (from, to) = (&cards[lines[0].ends[0]].place, &cards[lines[0].ends[1]].place);
        let route = archforge_diagram::route(archforge_diagram::Way::Straight, from, to, (0.5, 0.5), &[], &[]);
        let (end, next) = (route[0], route[1]);
        let length = ((next.0 - end.0).powi(2) + (next.1 - end.1).powi(2)).sqrt();
        let along = ((next.0 - end.0) / length, (next.1 - end.1) / length);
        let unit = |sign: f64| screen(&h).to_screen(end.0 + sign * along.0, end.1 + sign * along.1);
        let (inside, outside) = (unit(-1.0), unit(1.0));
        assert!(from.contains(end.0 - along.0, end.1 - along.1) && !from.contains(end.0 + along.0, end.1 + along.1), "{theme:?}: one each side");
        click(&mut h, inside);
        assert_eq!(selected(&h), Some(invoice), "{theme:?}: one unit inside, the card");
        click(&mut h, outside);
        assert_eq!(selected(&h), Some(line), "{theme:?}: one unit outside, the line");
    }
}

/// AR-890, in light and dark: the words over a card that say where its result comes from are the
/// card's to click. A click on "Local + Merged" over Order's card, clear of the card itself,
/// selects Order as a click on the card does, and Properties lists Order's sources. Only the words
/// are the card's: the line where it comes into Document, level with Document's "Local" and beside
/// it, is still the line's.
#[test]
fn a_click_on_a_cards_origin_selects_its_result() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        toggle(&mut h);
        let texts = fitted(&mut h);
        let origin_over = |t: &str, name: &str| {
            let card = card_on_screen(&h, name);
            let over = |r: &egui::Rect| r.bottom() <= card.top() && r.bottom() > card.top() - 40.0 && (r.left() - card.left()).abs() < 1.0;
            texts.iter().find(|(s, r)| s == t && over(r)).map(|(_, r)| *r).unwrap_or_else(|| panic!("{theme:?}: no {t} over {name}'s card"))
        };
        let (origin, words) = (origin_over("Local + Merged", "Order").center(), origin_over("Local", "Document"));
        assert!(!card_on_screen(&h, "Order").contains(origin), "{theme:?}: the origin clear of the card");
        click(&mut h, origin);
        assert_eq!(scene(&h).1, Some(card_key(&h, "Order").0), "{theme:?}: Order selected");
        assert_eq!(inspected(&h, 1).name, "Order", "{theme:?}");
        assert!(painted_in_turn(&h, &["Order", "Effective result · Read only", "Sources · 2", "Local"]), "{theme:?}: Order's sources in Properties");
        let (line, [_, middle, end]) = line_on_screen(&h);
        let at = end + (middle - end).normalized() * 20.0 * h.state().canvas.zoom;
        assert!(words.y_range().contains(at.y) && at.x > words.right(), "{theme:?}: level with Document's origin, beside it");
        click(&mut h, at);
        assert_eq!(scene(&h).1, Some(line), "{theme:?}: the line selected");
    }
}

/// 399-C2: the words over each card that say where its result comes from read alike in French,
/// one gender for all: Invoice, Sales's own, is "Local", as Order is "Local + Fusionné", never the
/// metamodel's "Locale"; Money is "Importé".
#[test]
fn the_origin_words_agree_in_french() {
    let (mut h, _) = invoice_is_a_document(ThemeKind::Light);
    h.state_mut().state.language = "fr".into();
    h.run();
    toggle(&mut h);
    let texts = fitted(&mut h);
    for (name, origin) in [("Order", "Local + Fusionné"), ("Invoice", "Local"), ("Money", "Importé")] {
        let card = card_on_screen(&h, name);
        let over = texts
            .iter()
            .any(|(t, r)| t == origin && r.bottom() <= card.top() && r.bottom() > card.top() - 40.0 && (r.left() - card.left()).abs() < 1.0);
        assert!(over, "{origin} over {name}'s card at {card:?}");
    }
    assert!(!texts.iter().any(|(t, _)| t == "Locale"), "no feminine Local");
    archforge_ui_egui::i18n::set_language("en");
}

/// In light and dark: a screen reader names each result card by its kind as Models words it, never
/// by its eyebrow, so an interface's and an enumeration's cards read "Interface" and "Enumeration",
/// with no guillemets, as a class's reads "Class". Each card and line is a control of its own for
/// automation, at the card's place or along the line, its id the tab's and its result's: a card's
/// result by its source, a line's by its relationship, and its accessible node is the one named for
/// it.
#[test]
fn each_result_is_named_by_its_kind_and_has_an_automation_id_of_its_own() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, sales_d, _) = sales_open(theme);
        let shipping = made(&mut h, "uml.interface.add", json!({ "package": sales.to_string(), "name": "Shipping" }));
        let status = made(&mut h, "uml.enumeration.add", json!({ "package": sales.to_string(), "name": "Status" }));
        let (order, invoice) = (class_in(&h, "Sales", "Order"), class_in(&h, "Sales", "Invoice"));
        let general = made(&mut h, "uml.generalization.add", json!({ "specific": invoice.to_string(), "general": order.to_string() }));
        h.run();
        toggle(&mut h);
        fitted(&mut h);
        let said: Vec<String> = stops_said(&h).into_iter().map(|(name, ..)| name).collect();
        for name in ["Interface · Shipping · Local", "Enumeration · Status · Local", "Class · Order · Local"] {
            assert!(said.iter().any(|s| s == name), "{theme:?}: {name} said, among {said:?}");
        }
        assert!(!said.iter().any(|s| s.contains(['«', '»'])), "{theme:?}: no guillemets in {said:?}");
        let element = |of: Uuid| ("node", format!("{RESULT}.{sales_d}.element.{of}"));
        let mut want = vec![
            element(order),
            element(invoice),
            element(shipping),
            element(status),
            ("edge", format!("{RESULT}.{sales_d}.relationship.{general}")),
        ];
        let mut recorded: Vec<(&str, String)> =
            h.state().widgets().iter().filter(|w| w.id.starts_with(RESULT)).map(|w| (w.kind, w.id.clone())).collect();
        want.sort();
        recorded.sort();
        assert_eq!(recorded, want, "{theme:?}: each card and line by its result");
        let canvas = rect_of(&h, "workspace.canvas");
        for (name, of) in [("Shipping", shipping), ("Status", status), ("Order", order), ("Invoice", invoice)] {
            let at = rect_of(&h, &element(of).1);
            assert!(at.contains_rect(card_on_screen(&h, name).intersect(canvas)), "{theme:?}: {name}'s id at its card, {at:?}");
        }
        let line = format!("{RESULT}.{sales_d}.relationship.{general}");
        for (id, name) in [(element(shipping).1, "Interface · Shipping · Local"), (line, "Generalization · Line from Invoice to Order · Local")] {
            let node = archforge_ui_egui::widgets::egui_id(&id).accesskit_id();
            let found = h.query_all_by_label(name).any(|n| n.accesskit_node().locate().0 == node);
            assert!(found, "{theme:?}: {id} is the node named {name:?}");
        }
    }
}

/// What a screen reader finds of the scene's results, in order: each stop's name, whether it says
/// it is selected, and whether it has the keyboard's focus.
fn stops_said(h: &Harness<'static, Shell>) -> Vec<(String, bool, bool)> {
    h.query_all_by_role(egui::accesskit::Role::ListBoxOption)
        .map(|n| {
            let node = n.accesskit_node();
            (node.label().unwrap_or_default().to_string(), node.data().is_selected() == Some(true), node.is_focused())
        })
        .collect()
}

/// The scene's results in the order the keyboard reaches them, the cards first: each one's key
/// and the name a screen reader gives its stop.
fn results_in_turn(h: &Harness<'static, Shell>) -> Vec<(Key, String)> {
    let said: Vec<String> = stops_said(h).into_iter().map(|(name, ..)| name).collect();
    let (scene_now, _) = scene(h);
    let (cards, lines) = (scene_now.cards(), scene_now.lines());
    let card = |c: &archforge_shell_api::effective::ResultCard| {
        let name = said.iter().find(|s| s.split(" · ").nth(1) == Some(&*c.card.title.text()));
        (c.key.clone(), name.cloned().unwrap_or_else(|| panic!("no stop for {}", c.card.title.text())))
    };
    let line = |l: &archforge_shell_api::effective::ResultLine| {
        let (kind, origin) = (l.kind.as_deref().unwrap_or_default(), l.origin.as_deref().unwrap_or_default());
        (l.key.clone(), format!("{kind} · Line from {} to {} · {origin}", cards[l.ends[0]].card.title.text(), cards[l.ends[1]].card.title.text()))
    };
    cards.iter().map(card).chain(lines.iter().map(line)).collect()
}

/// Presses Tab until the keyboard reaches the scene's first result.
fn tab_into_the_scene(h: &mut Harness<'static, Shell>, theme: ThemeKind) {
    let mut tabs = 0;
    while selected(h).is_none() {
        key(h, egui::Key::Tab, egui::Modifiers::NONE);
        tabs += 1;
        assert!(tabs < 400, "{theme:?}: Tab never reached the scene");
    }
}

/// Asserts that the keyboard's focus is on the result `want` of `results`, which is the one
/// selected and the one a screen reader says is selected, and the only one.
fn focused_and_selected(h: &Harness<'static, Shell>, results: &[(Key, String)], want: usize, what: &str) {
    let (key, name) = &results[want];
    assert_eq!(selected(h).as_ref(), Some(key), "{what}: {name} selected");
    let said = stops_said(h);
    let focused: Vec<&str> = said.iter().filter(|s| s.2).map(|s| s.0.as_str()).collect();
    let chosen: Vec<&str> = said.iter().filter(|s| s.1).map(|s| s.0.as_str()).collect();
    assert_eq!((focused, chosen), (vec![name.as_str()], vec![name.as_str()]), "{what}: the screen reader's focus and selected option");
    assert_eq!(h.state().canvas.notice, None, "{what}: nothing refused");
}

/// 399-C2, in light and dark: with a result in the keyboard's focus, the arrows move among the
/// scene's results in the order Tab reaches them, and what they reach is selected, as a screen
/// reader is told: Down and Right to the next, Up and Left back.
#[test]
fn the_arrows_move_among_the_results_and_select_what_they_reach() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let before = authored_selection(&h);
        let results = results_in_turn(&h);
        assert!(results.len() >= 4, "{theme:?}: cards and a line to move among");
        tab_into_the_scene(&mut h, theme);
        focused_and_selected(&h, &results, 0, &format!("{theme:?}: Tab"));
        let steps = [(egui::Key::ArrowDown, 1), (egui::Key::ArrowRight, 2), (egui::Key::ArrowUp, 1), (egui::Key::ArrowLeft, 0)];
        for (k, want) in steps {
            key(&mut h, k, egui::Modifiers::NONE);
            focused_and_selected(&h, &results, want, &format!("{theme:?}: {k:?}"));
        }
        for want in 1..results.len() {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
            focused_and_selected(&h, &results, want, &format!("{theme:?}: ArrowDown to stop {want}"));
        }
        assert_eq!(authored_selection(&h), before, "{theme:?}: the authored selection untouched");
    }
}

/// 399-C2, in light and dark: the arrows stop at the ends of the scene's results. Up and Left on
/// the first card leave it in focus and selected; Down and Right on the line, the last, leave it.
#[test]
fn the_arrows_stop_at_the_ends_of_the_results() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let results = results_in_turn(&h);
        let last = results.len() - 1;
        tab_into_the_scene(&mut h, theme);
        for k in [egui::Key::ArrowUp, egui::Key::ArrowLeft, egui::Key::ArrowUp] {
            key(&mut h, k, egui::Modifiers::NONE);
            focused_and_selected(&h, &results, 0, &format!("{theme:?}: {k:?} on the first"));
        }
        for _ in 0..last {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        }
        for k in [egui::Key::ArrowDown, egui::Key::ArrowRight, egui::Key::ArrowDown] {
            key(&mut h, k, egui::Modifiers::NONE);
            focused_and_selected(&h, &results, last, &format!("{theme:?}: {k:?} on the last"));
        }
    }
}

/// 399-C2, in light and dark: the arrows never take the keyboard's focus out of the scene. From
/// each result, each arrow leaves the focus on a result, the one selected; Tab still leaves the
/// scene. With no result in focus, after a click on neither, an arrow is refused as before.
#[test]
fn the_arrows_never_leave_the_results() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let results = results_in_turn(&h);
        let last = results.len() - 1;
        let at_stop = |h: &Harness<'static, Shell>| results.iter().position(|(key, _)| Some(key) == selected(h).as_ref());
        tab_into_the_scene(&mut h, theme);
        for at in 0..=last {
            for k in [egui::Key::ArrowDown, egui::Key::ArrowUp, egui::Key::ArrowRight, egui::Key::ArrowLeft] {
                let from = at_stop(&h).unwrap();
                key(&mut h, k, egui::Modifiers::NONE);
                let now = at_stop(&h).unwrap_or_else(|| panic!("{theme:?}: {k:?} from stop {from} selected no result"));
                focused_and_selected(&h, &results, now, &format!("{theme:?}: {k:?} from stop {from}"));
            }
            for _ in 0..=last {
                if at_stop(&h) == Some((at + 1).min(last)) {
                    break;
                }
                key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
            }
        }
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        assert!(stops_said(&h).iter().all(|s| !s.2), "{theme:?}: Tab leaves the last result");
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, egui::pos2(canvas.left() + 24.0, canvas.bottom() - 120.0));
        assert_eq!(selected(&h), None, "{theme:?}: a click on neither");
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        let after = (h.state().canvas.notice.as_deref(), selected(&h), stops_said(&h).iter().any(|s| s.2));
        assert_eq!(after, (Some(READ_ONLY), None, false), "{theme:?}: an arrow with no result in focus refused");
    }
}

/// 399-C2, in light and dark: a click picks over the result in the keyboard's focus. With the line
/// in focus, a click one unit inside Invoice, where the line's end meets it, picks Invoice, and
/// Invoice stays selected; the line's stop keeps no focus.
#[test]
fn a_click_picks_over_the_result_in_focus() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        toggle(&mut h);
        fitted(&mut h);
        let results = results_in_turn(&h);
        let (line, at_line) = (scene(&h).0.lines()[0].key.clone(), results.len() - 1);
        tab_into_the_scene(&mut h, theme);
        for _ in 0..at_line {
            key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        }
        focused_and_selected(&h, &results, at_line, &format!("{theme:?}: the line in focus"));
        assert_eq!(selected(&h), Some(line), "{theme:?}: the line");
        let (scene_now, _) = scene(&h);
        let (cards, lines) = (cards_shown(&h, &scene_now), scene_now.lines());
        let (from, to) = (&cards[lines[0].ends[0]].place, &cards[lines[0].ends[1]].place);
        let route = archforge_diagram::route(archforge_diagram::Way::Straight, from, to, (0.5, 0.5), &[], &[]);
        let (end, next) = (route[0], route[1]);
        let length = ((next.0 - end.0).powi(2) + (next.1 - end.1).powi(2)).sqrt();
        let inside = screen(&h).to_screen(end.0 - (next.0 - end.0) / length, end.1 - (next.1 - end.1) / length);
        click(&mut h, inside);
        for _ in 0..5 {
            h.run();
        }
        let invoice = card_key(&h, "Invoice").0;
        assert_eq!(selected(&h), Some(invoice), "{theme:?}: Invoice picked and kept");
        assert!(stops_said(&h).iter().all(|s| !s.2), "{theme:?}: no result keeps the focus");
    }
}

/// The automation id of Properties' list of a result's sources, and the stem of each source's.
const SOURCES: &str = "workspace.canvas.effective.sources";
const SOURCE: &str = "workspace.canvas.effective.source";

/// The model root's name, which every path starts with.
fn root_name(h: &Harness<'static, Shell>) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_core::name_of(st, archforge_uml::commands::model(st).unwrap())
}

/// The class named `name` in the package named `package`.
fn class_in(h: &Harness<'static, Shell>, package: &str, name: &str) -> Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let package = st.by_uuid(named(h, archforge_uml::PACKAGE, package)).unwrap();
    let held = |o: &archforge_mof::Obj| st.container(*o).ok().flatten().is_some_and(|(holder, _)| holder == package);
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::CLASS) && archforge_core::name_of(st, *o) == name && held(o)).unwrap();
    st.uuid(o).unwrap()
}

/// Shows Properties, enters Effective contents and draws frames until the scene is fitted.
fn inspecting(h: &mut Harness<'static, Shell>) {
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    toggle(h);
    fitted(h);
}

/// Clicks the scene's card named `name`, which selects its result; gives its key.
fn pick_card(h: &mut Harness<'static, Shell>, name: &str) -> Key {
    let at = card_on_screen(h, name).center();
    click(h, at);
    let (want, _) = card_key(h, name);
    assert_eq!(scene(h).1.as_ref(), Some(&want), "{name} selected");
    want
}

/// What the scene answers Properties for the result selected, its sources listed to the end of
/// their `pages`th page.
fn inspected(h: &Harness<'static, Shell>, pages: usize) -> Inspection {
    let (scene, selected) = scene(h);
    scene.inspect(&selected.expect("a result selected"), pages).expect("the scene shows the result")
}

/// A source of a result, as the scene answers it, at `path` as Properties shows it, its names
/// joined by ` › `.
fn source(id: Uuid, origin: &str, path: &str, contributions: &[&str]) -> Source {
    let contributions = contributions.iter().map(|c| Contribution { text: c.to_string(), alternative: None }).collect();
    Source { id, origin: origin.into(), path: path.split(" › ").map(String::from).collect(), contributions }
}

/// Whether the last frame painted `want` one after the other, nothing between.
fn painted_in_turn(h: &Harness<'static, Shell>, want: &[&str]) -> bool {
    painted(h).windows(want.len()).any(|run| run.iter().zip(want).all(|(t, w)| t == w))
}

/// The automation ids the last frame recorded under Properties' fields.
fn properties_fields(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h).into_iter().filter(|id| id.starts_with("workspace.properties.")).collect()
}

/// The kind the last frame recorded the control `id` as.
fn kind_of(h: &Harness<'static, Shell>, id: &str) -> &'static str {
    h.state().widgets().iter().find(|w| w.id == id).unwrap_or_else(|| panic!("no control {id}")).kind
}

/// Scrolls Properties to its end.
fn to_the_end(h: &mut Harness<'static, Shell>) {
    for _ in 0..3 {
        h.state_mut().panels.scroll = f32::MAX;
        h.run();
    }
}

/// 399-D, in light and dark (FigCraft E2): Properties shows the result selected in Effective
/// contents, read only, never the authored diagram: Order's name, "Effective result · Read only",
/// its two sources in words, each by its path, with what it gives the result under it, Sales's
/// own Order with placedAt and total() and Shared's merged Order with id; Money, imported from
/// Finance, with amount; the line from Invoice to Document, Sales's own. The list and each source,
/// with the button that will open it, are recorded under stable ids and named for a screen reader
/// by where they come from and their paths, described by what they give.
#[test]
fn properties_lists_each_source_of_the_result_selected() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        let (root, sales, shared) = (root_name(&h), class_in(&h, "Sales", "Order"), class_in(&h, "Shared", "Order"));
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        let (in_sales, in_shared) = (format!("{root} › Sales › Order"), format!("{root} › Shared › Order"));
        let sources =
            vec![source(sales, "Local", &in_sales, &["placedAt : Date", "total() : Money"]), source(shared, "Merged", &in_shared, &["id : Integer"])];
        let order =
            Inspection { name: "Order".into(), kind: "Effective result · Read only".into(), sources: Sources { total: 2, more: false, sources } };
        assert_eq!(inspected(&h, 1), order, "{theme:?}");
        let shown =
            ["Order", "Effective result · Read only", "Sources · 2", "Local", &in_sales, "placedAt : Date", "total() : Money", "Merged", &in_shared];
        assert!(painted_in_turn(&h, &shown), "{theme:?}: Order's sources in Properties: {:?}", painted(&h));
        assert!(painted_in_turn(&h, &[&in_shared, "id : Integer"]), "{theme:?}: Shared's contribution under its path");
        assert_eq!(properties_fields(&h), Vec::<String>::new(), "{theme:?}: nothing of the authored diagram");
        assert_eq!(kind_of(&h, SOURCES), "panel", "{theme:?}");
        for id in [sales, shared] {
            assert_eq!((kind_of(&h, &format!("{SOURCE}.{id}")), kind_of(&h, &format!("{SOURCE}.{id}.open"))), ("row", "button"), "{theme:?}");
        }
        let label = format!("Local · {in_sales}");
        let said = h.get_by_label(&label).accesskit_node().description().map(|d| d.to_string());
        assert_eq!(said.as_deref(), Some("placedAt : Date\ntotal() : Money"), "{theme:?}: said whole");
        pick_card(&mut h, "Money");
        let money = vec![source(class_in(&h, "Finance", "Money"), "Imported", &format!("{root} › Finance › Money"), &["amount : Real"])];
        assert_eq!((inspected(&h, 1).name, inspected(&h, 1).sources.sources), ("Money".to_string(), money), "{theme:?}");
        let (line, [_, middle, _]) = line_on_screen(&h);
        click(&mut h, middle);
        assert_eq!(scene(&h).1, Some(line), "{theme:?}: the line selected");
        let generalization = inspected(&h, 1);
        assert_eq!((generalization.name.as_str(), generalization.kind.as_str()), ("Invoice → Document", "Effective result · Read only"), "{theme:?}");
        let words: Vec<_> = generalization.sources.sources.iter().map(|s| (s.origin.as_str(), s.contributions.len())).collect();
        assert_eq!((generalization.sources.total, words), (1, vec![("Local", 0)]), "{theme:?}: Sales's own, a line giving no rows");
        assert!(painted_in_turn(&h, &["Invoice → Document", "Effective result · Read only", "Sources · 1", "Local"]), "{theme:?}");
    }
}

/// 399-D (judge change 1) with 399-F: the paths Properties shows are those the published result was
/// resolved with, never the live model's. Shared renamed Common and Sales's Order Purchase, which
/// Models shows, while the next result is held: the tab updates, the result published before still
/// reads Sales::Order and Shared::Order, and no live name shows in the scene or Properties. Once the
/// next result publishes, Sales's Purchase no longer merges Common's Order, so the merged Order has
/// no one counterpart there: nothing is selected, the canvas says so, and Properties lists nothing
/// of the old scene's sources.
#[test]
fn the_sources_paths_are_the_published_results_not_the_live_models() {
    let (mut h, _) = whole_package(ThemeKind::Light);
    let root = root_name(&h);
    inspecting(&mut h);
    let picked = pick_card(&mut h, "Order");
    let (published, _) = scene(&h);
    let before = inspected(&h, 1);
    let (gate, _) = gated(&mut h, true);
    let shared = named(&h, archforge_uml::PACKAGE, "Shared");
    let order = class_in(&h, "Sales", "Order");
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("uml.package.rename", &json!({ "package": shared.to_string(), "name": "Common" })).unwrap();
    s.execute("uml.class.rename", &json!({ "class": order.to_string(), "name": "Purchase" })).unwrap();
    for _ in 0..10 {
        h.run();
    }
    assert!(matches!(reading(&h), Standing::Updating { .. }), "the change updates the tab: {:?}", reading(&h));
    assert_eq!(class_in(&h, "Common", "Order"), before.sources.sources[1].id, "the live model renamed Shared");
    assert_eq!(published.inspect(&picked, 1), Some(before), "the result published before reads as it was resolved");
    // Models, at the left, shows the live model.
    let right = rect_of(&h, "workspace.canvas").left();
    let shown: Vec<String> = text_boxes(&h).into_iter().filter(|(_, at)| at.left() >= right).map(|(t, _)| t).collect();
    assert!(!shown.iter().any(|t| t.contains("Common") || t.contains("Purchase")), "no live name in the scene or Properties: {shown:?}");
    gate.store(true, Ordering::SeqCst);
    answered(&mut h);
    for _ in 0..5 {
        h.run();
    }
    assert_eq!(scene(&h).1, None, "no one counterpart of the merged Order");
    assert_eq!(h.state().canvas.notice.as_deref(), Some("The selected result changed."), "the canvas says so");
    let old = [format!("{root} › Sales › Order"), format!("{root} › Shared › Order")];
    assert!(!painted(&h).iter().any(|t| old.contains(t)), "nothing of the old scene's sources: {:?}", painted(&h));
}

/// 399-D with 399-F: Properties follows the selection to its counterpart. Order picked lists
/// Sales::Order and Shared::Order; Shared renamed Common, Sales's Order still merging Common's, so
/// the next result's Order is the counterpart of the one picked: it stays selected, and Properties
/// lists its sources as that result has them, Sales::Order and Common::Order, and nothing of the old
/// scene's, Shared::Order.
#[test]
fn properties_lists_the_sources_of_the_selected_results_counterpart() {
    let (mut h, _) = whole_package(ThemeKind::Light);
    let root = root_name(&h);
    inspecting(&mut h);
    let picked = pick_card(&mut h, "Order");
    let (published, _) = scene(&h);
    assert!(painted_in_turn(&h, &["Merged", &format!("{root} › Shared › Order")]), "{:?}", painted(&h));
    let shared = named(&h, archforge_uml::PACKAGE, "Shared");
    let (gate, _) = gated(&mut h, true);
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("uml.package.rename", &json!({ "package": shared.to_string(), "name": "Common" })).unwrap();
    h.run();
    assert!(matches!(reading(&h), Standing::Updating { .. }), "the change updates the tab: {:?}", reading(&h));
    gate.store(true, Ordering::SeqCst);
    answered(&mut h);
    for _ in 0..5 {
        h.run();
    }
    let (now, selected) = scene(&h);
    assert!(!Arc::ptr_eq(&now, &published), "another result published");
    assert_eq!(selected, Some(picked), "Order's counterpart selected");
    let paths = [format!("{root} › Sales › Order"), format!("{root} › Common › Order")];
    let listed: Vec<String> = inspected(&h, 1).sources.sources.into_iter().map(|s| s.path.join(" › ")).collect();
    assert_eq!(listed.len(), 2, "{listed:?}");
    assert!(paths.iter().all(|p| listed.contains(p)), "read from the result published now: {listed:?}");
    assert!(painted_in_turn(&h, &["Local", &paths[0]]) && painted_in_turn(&h, &["Merged", &paths[1]]), "{:?}", painted(&h));
    let old = format!("{root} › Shared › Order");
    assert!(!painted(&h).contains(&old), "nothing of the old scene's sources: {:?}", painted(&h));
}

/// Adds the packages P001… named by `numbers` under the root, each holding a class Order, and has
/// Sales merge each: Sales's Order then has a source in each, and its own, last by path.
fn merge_orders(h: &mut Harness<'static, Shell>, sales: Uuid, numbers: std::ops::RangeInclusive<usize>) {
    for n in numbers {
        let package = made(h, "uml.package.add", json!({ "name": format!("P{n:03}") }));
        made(h, "uml.class.add", json!({ "package": package.to_string(), "name": "Order" }));
        let merge = json!({ "receiving_package": sales.to_string(), "merged_package": package.to_string(), "expected_revision": expected(h) });
        made(h, "uml.package-merge.add", merge);
    }
    h.run();
}

/// 399-D (398-G): Order's sources come a page of 100 at a time, with their count. Merged from 99
/// packages, its 100 fill one page, Sales's own last, and nothing follows; merged from 100, the
/// first page lists 100 of 101 without Sales's own, and Show more lists the rest under them. Picked
/// again after another while Properties was hidden, it lists its first page again.
#[test]
fn the_sources_come_a_hundred_at_a_time() {
    let (mut h, sales, sales_d, _) = sales_open(ThemeKind::Light);
    let (own, path) = (class_in(&h, "Sales", "Order"), format!("{} › Sales › Order", root_name(&h)));
    merge_orders(&mut h, sales, 1..=99);
    inspecting(&mut h);
    pick_card(&mut h, "Order");
    let all = inspected(&h, 1).sources;
    assert_eq!((all.total, all.more, all.sources.len()), (100, false, 100), "one page of 100");
    assert_eq!(all.sources.last().map(|s| (s.id, s.origin.as_str())), Some((own, "Local")), "Sales's own last, by path");
    assert!(painted(&h).contains(&"Sources · 100".to_string()));
    to_the_end(&mut h);
    assert!(painted_in_turn(&h, &["Local", &path]), "the last listed");
    assert!(!ids(&h).contains(&format!("{SOURCES}.more")), "nothing more");
    toggle(&mut h);
    merge_orders(&mut h, sales, 100..=100);
    toggle(&mut h);
    fitted(&mut h);
    let order = pick_card(&mut h, "Order");
    let first = inspected(&h, 1).sources;
    assert_eq!((first.total, first.more, first.sources.len()), (101, true, 100), "the first page of 101");
    assert!(first.sources.iter().all(|s| s.id != own), "Sales's own on the next page");
    assert!(painted(&h).contains(&"Sources · 101".to_string()));
    to_the_end(&mut h);
    assert!(!painted(&h).contains(&path), "not listed yet");
    let more = rect_of(&h, &format!("{SOURCES}.more")).center();
    click(&mut h, more);
    assert_eq!(h.state().panels.sources, Some((sales_d, order.clone(), 2)), "two pages listed");
    to_the_end(&mut h);
    assert!(painted_in_turn(&h, &["Local", &path]), "Sales's own listed under the first page");
    assert_eq!(kind_of(&h, &format!("{SOURCE}.{own}")), "row");
    let both = inspected(&h, 2).sources;
    assert_eq!((both.total, both.more, both.sources.len()), (101, false, 101), "all of them");
    assert!(!ids(&h).contains(&format!("{SOURCES}.more")), "nothing more");
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Skills);
    h.run();
    pick_card(&mut h, "Invoice");
    pick_card(&mut h, "Order");
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    assert_eq!(h.state().panels.sources, Some((sales_d, order, 1)), "picked again while Properties was hidden: the first page");
    to_the_end(&mut h);
    assert!(ids(&h).contains(&format!("{SOURCES}.more")), "the rest to show again");
}

/// 399-D: the pages Show more lists belong to the tab they were listed on. Hub holds Order and
/// merges a hundred packages, each with an Order, and Sales and Billing each import Hub, so the
/// Order each one's tab selects is one result by its key, with 101 sources. Billing's Order picked,
/// then Sales's, listed to its end: back on Billing's tab, Properties lists Billing's first page.
#[test]
fn another_tab_lists_its_first_page_of_a_result_with_the_same_key() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let (_, _, sales, sales_d) = first_and_sales(&mut h);
    let hub = made(&mut h, "uml.package.add", json!({ "name": "Hub" }));
    made(&mut h, "uml.class.add", json!({ "package": hub.to_string(), "name": "Order" }));
    merge_orders(&mut h, hub, 1..=100);
    let billing = made(&mut h, "uml.package.add", json!({ "name": "Billing" }));
    for importing in [sales, billing] {
        let import = json!({
            "importing_package": importing.to_string(), "imported_package": hub.to_string(), "visibility": "public", "expected_revision": expected(&h)
        });
        made(&mut h, "uml.package-import.add", import);
    }
    let billing_d = own_diagram(h.state_mut().session.as_mut().unwrap(), billing);
    let mut orders = Vec::new();
    for d in [billing_d, sales_d] {
        archforge_ui_egui::canvas::open(h.state_mut(), d);
        h.run();
        inspecting(&mut h);
        orders.push(pick_card(&mut h, "Order"));
    }
    assert_eq!(orders[0], orders[1], "one key on both tabs");
    to_the_end(&mut h);
    let more = rect_of(&h, &format!("{SOURCES}.more")).center();
    click(&mut h, more);
    to_the_end(&mut h);
    assert!(!ids(&h).contains(&format!("{SOURCES}.more")), "Sales's Order listed to its end");
    let at = rect_of(&h, &format!("workspace.tabs.{billing_d}")).center();
    click(&mut h, at);
    assert_eq!((h.state().canvas.active, scene(&h).1), (Some(billing_d), Some(orders[0].clone())), "Billing's tab, its Order still selected");
    to_the_end(&mut h);
    assert!(painted(&h).contains(&"Sources · 101".to_string()), "{:?}", painted(&h));
    assert!(ids(&h).contains(&format!("{SOURCES}.more")), "Billing's first page, the rest to show");
}

/// The sources Properties listed in the last frame, by their rows' automation ids.
fn rows_listed(h: &Harness<'static, Shell>) -> usize {
    ids(h).iter().filter(|id| id.starts_with(&format!("{SOURCE}.")) && !id.ends_with(".open")).count()
}

/// Has `receiving` merge `merged`.
fn merge(h: &mut Harness<'static, Shell>, receiving: Uuid, merged: Uuid) {
    let merge = json!({ "receiving_package": receiving.to_string(), "merged_package": merged.to_string(), "expected_revision": expected(h) });
    made(h, "uml.package-merge.add", merge);
}

/// 399-D: a source merged two ways is one row and counted once. Sales merges A and B, each merging
/// Base, and each holds an Order: Base's comes by A and by B, and the heading counts the four rows.
#[test]
fn a_source_merged_two_ways_is_one_row_counted_once() {
    let (mut h, sales, _, _) = sales_open(ThemeKind::Light);
    let [a, b, base] = ["A", "B", "Base"].map(|name| {
        let package = made(&mut h, "uml.package.add", json!({ "name": name }));
        made(&mut h, "uml.class.add", json!({ "package": package.to_string(), "name": "Order" }));
        package
    });
    for (receiving, merged) in [(a, base), (b, base), (sales, a), (sales, b)] {
        merge(&mut h, receiving, merged);
    }
    h.run();
    inspecting(&mut h);
    pick_card(&mut h, "Order");
    let sources = inspected(&h, 1).sources;
    let rows: Vec<_> = sources.sources.iter().map(|s| (s.id, s.origin.as_str())).collect();
    let order = |package: &str| class_in(&h, package, "Order");
    assert_eq!(rows, vec![(order("A"), "Merged"), (order("B"), "Merged"), (order("Base"), "Merged"), (order("Sales"), "Local")]);
    assert_eq!((sources.total, sources.more), (4, false), "four sources");
    assert!(painted_in_turn(&h, &["Order", "Effective result · Read only", "Sources · 4"]), "counted as listed");
    assert_eq!(rows_listed(&h), 4);
}

/// 399-D: a source imported two ways is one row and counted once. Sales imports Finance and Hub,
/// which imports Finance publicly: Money comes by both.
#[test]
fn a_source_imported_two_ways_is_one_row_counted_once() {
    let (mut h, sales, _, _) = sales_open(ThemeKind::Light);
    let [finance, hub] = ["Finance", "Hub"].map(|name| made(&mut h, "uml.package.add", json!({ "name": name })));
    let money = made(&mut h, "uml.class.add", json!({ "package": finance.to_string(), "name": "Money" }));
    for (importing, imported) in [(hub, finance), (sales, finance), (sales, hub)] {
        let import = json!({
            "importing_package": importing.to_string(),
            "imported_package": imported.to_string(),
            "visibility": "public",
            "expected_revision": expected(&h),
        });
        made(&mut h, "uml.package-import.add", import);
    }
    h.run();
    inspecting(&mut h);
    pick_card(&mut h, "Money");
    let sources = inspected(&h, 1).sources;
    let rows: Vec<_> = sources.sources.iter().map(|s| (s.id, s.origin.as_str())).collect();
    assert_eq!((rows, sources.total, sources.more), (vec![(money, "Imported")], 1, false), "one source");
    assert!(painted_in_turn(&h, &["Money", "Effective result · Read only", "Sources · 1"]), "counted as listed");
    assert_eq!(rows_listed(&h), 1);
}

/// 399-D (398-G): sources are paged by source, not by route. Sales merges A1 and B1, both merging
/// M1, which merges A2 and B2, and so on to M7, which holds an Order: it comes by 128 ways, more
/// than a page of routes holds, and is still one row, after which Sales's own follows on the same
/// page, and nothing more.
#[test]
fn a_source_reached_more_ways_than_a_page_holds_is_one_row() {
    let (mut h, sales, _, _) = sales_open(ThemeKind::Light);
    let mut top = sales;
    for level in 1..=7 {
        let [a, b, m] = ["A", "B", "M"].map(|name| made(&mut h, "uml.package.add", json!({ "name": format!("{name}{level}") })));
        for (receiving, merged) in [(top, a), (top, b), (a, m), (b, m)] {
            merge(&mut h, receiving, merged);
        }
        top = m;
    }
    made(&mut h, "uml.class.add", json!({ "package": top.to_string(), "name": "Order" }));
    h.run();
    inspecting(&mut h);
    pick_card(&mut h, "Order");
    let sources = inspected(&h, 1).sources;
    let rows: Vec<_> = sources.sources.iter().map(|s| (s.id, s.origin.as_str())).collect();
    let order = |package: &str| class_in(&h, package, "Order");
    assert_eq!(rows, vec![(order("M7"), "Merged"), (order("Sales"), "Local")]);
    assert_eq!((sources.total, sources.more), (2, false), "two sources, all on the first page");
    assert!(painted(&h).contains(&"Sources · 2".to_string()));
    to_the_end(&mut h);
    assert_eq!(rows_listed(&h), 2);
    assert!(!ids(&h).contains(&format!("{SOURCES}.more")), "nothing more");
}

/// 399-D: a result selected stays selected over a switch to another tab and back, though each
/// tab's opening selects its diagram: Sales's Order picked on its Effective contents, then First's
/// tab header clicked and Sales's, and Properties still shows Order's sources.
#[test]
fn a_result_selected_outlasts_a_switch_to_another_tab_and_back() {
    let mut h = workspace_harness(ThemeKind::Light, egui::vec2(1440.0, 900.0));
    let (_, first, sales, sales_d) = first_and_sales(&mut h);
    made(&mut h, "uml.class.add", json!({ "package": sales.to_string(), "name": "Order" }));
    for d in [first, sales_d] {
        archforge_ui_egui::canvas::open(h.state_mut(), d);
        h.run();
    }
    inspecting(&mut h);
    let order = pick_card(&mut h, "Order");
    let header = |h: &Harness<'static, Shell>, d: Uuid| rect_of(h, &format!("workspace.tabs.{d}")).center();
    let at = header(&h, first);
    click(&mut h, at);
    assert_eq!((h.state().canvas.active, selection(&h)), (Some(first), vec![first]), "First's tab, its diagram selected");
    let at = header(&h, sales_d);
    click(&mut h, at);
    h.run();
    assert_eq!((h.state().canvas.active, selection(&h)), (Some(sales_d), vec![sales_d]), "Sales's tab, its diagram selected");
    assert_eq!(scene(&h).1, Some(order), "the result still selected");
    assert!(painted_in_turn(&h, &["Order", "Effective result · Read only", "Sources · 1"]), "and shown in Properties");
}

/// 399-D (FigCraft E9), in light and dark: in Properties at its narrowest a source's long path wraps
/// onto lines of its own, whole, never cut short, beside the button that will open it.
#[test]
fn a_long_path_wraps_whole_in_a_narrow_panel() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, _) = sales_open(theme);
        let long = "International fulfilment and returns coordination";
        let package = made(&mut h, "uml.package.add", json!({ "name": long }));
        made(&mut h, "uml.class.add", json!({ "package": package.to_string(), "name": "Order" }));
        let merge = json!({ "receiving_package": sales.to_string(), "merged_package": package.to_string(), "expected_revision": expected(&h) });
        made(&mut h, "uml.package-merge.add", merge);
        h.state_mut().state.panel_width = 240.0;
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        let (path, merged) = (format!("{} › {long} › Order", root_name(&h)), class_in(&h, long, "Order"));
        let texts = text_boxes(&h);
        let (_, at) = texts.iter().find(|(t, _)| *t == path).unwrap_or_else(|| panic!("{theme:?}: the whole path painted"));
        let open = rect_of(&h, &format!("{SOURCE}.{merged}.open"));
        assert!(at.height() > 3.0 * 12.0, "{theme:?}: on several lines: {at:?}");
        assert!(rect_of(&h, SOURCES).contains_rect(*at) && at.right() < open.left(), "{theme:?}: within the list, beside the button: {at:?}");
        assert!(!texts.iter().any(|(t, _)| t.contains(long) && t.contains('…')), "{theme:?}: never cut");
        assert!(painted_in_turn(&h, &["Order", "Effective result · Read only"]), "{theme:?}: the name whole");
    }
}

/// 399-D, in light and dark: with no result selected in Effective contents, Properties offers
/// nothing of the authored diagram to edit, with nothing selected or with the tab's own diagram
/// selected, as Diagrams selects it; it says how to see a result's sources. A result picked takes
/// the place of what was selected; a source revealed from Models takes the result's, and shows and
/// edits as anywhere (399-B). Leaving, with a result selected or none, brings back the diagram the
/// tab's opening selected, its Name, Package and Type with it.
#[test]
fn with_no_result_selected_properties_offers_nothing_to_edit() {
    let diagram_fields = ["workspace.properties.name", "workspace.properties.schema", "workspace.properties.type"].map(String::from).to_vec();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, sales_d, _) = sales_open(theme);
        let order = class_in(&h, "Sales", "Order");
        h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
        h.run();
        assert_eq!(
            (selection(&h), properties_fields(&h)),
            (vec![sales_d], diagram_fields.clone()),
            "{theme:?}: the diagram's Name, Package and Type"
        );
        inspecting(&mut h);
        let hint = "Select a result to see its sources.".to_string();
        assert_eq!((properties_fields(&h), painted(&h).contains(&hint)), (Vec::new(), true), "{theme:?}: nothing selected");
        toggle(&mut h);
        assert_eq!((selection(&h), properties_fields(&h)), (vec![sales_d], diagram_fields.clone()), "{theme:?}: left with none, its fields back");
        inspecting(&mut h);
        select(&mut h, &[sales_d]);
        assert_eq!((properties_fields(&h), painted(&h).contains(&hint)), (Vec::new(), true), "{theme:?}: the tab's diagram selected");
        let key = pick_card(&mut h, "Order");
        assert_eq!(selection(&h), Vec::new(), "{theme:?}: the result in the diagram's place");
        assert!(painted_in_turn(&h, &["Order", "Effective result · Read only", "Sources · 1"]), "{theme:?}");
        select(&mut h, &[order]);
        h.run();
        assert_eq!(scene(&h).1, None, "{theme:?}: the source revealed in the result's place");
        assert!(properties_fields(&h).contains(&"workspace.properties.name".to_string()), "{theme:?}: Order's own Properties");
        pick_card(&mut h, "Order");
        assert_eq!((selection(&h), scene(&h).1), (Vec::new(), Some(key)), "{theme:?}: the result back");
        assert_eq!(properties_fields(&h), Vec::<String>::new(), "{theme:?}");
        toggle(&mut h);
        assert_eq!((selection(&h), properties_fields(&h)), (vec![sales_d], diagram_fields.clone()), "{theme:?}: left, the diagram's fields back");
    }
}

/// 399-D, in light and dark (design E4): while the tab updates over its last scene, dimmed, nothing
/// is selected, so Properties shows nothing of the result selected before: Order's sources give way
/// to how to see a result's sources, with nothing to edit. Once the next result is published, a
/// click lists them again.
#[test]
fn properties_shows_no_result_while_the_tab_updates() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        assert!(painted_in_turn(&h, &["Order", "Effective result · Read only", "Sources · 2"]), "{theme:?}: Order's sources");
        // From here UML's own resolver, held until told to answer.
        let held = Arc::new(AtomicU8::new(1));
        let told = Arc::clone(&held);
        uml_of_mut(h.state_mut()).effective = Worker::new(move |job, cancel| {
            let started = std::time::Instant::now();
            while told.load(Ordering::SeqCst) == 1 && !cancel.load(Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::yield_now();
            }
            resolve_frozen(&archforge_notations::NOTATIONS, job, cancel)
        });
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating over the last scene, {:?}", reading(&h));
        let hint = "Select a result to see its sources.".to_string();
        assert_eq!((properties_fields(&h), painted(&h).contains(&hint)), (Vec::new(), true), "{theme:?}: the hint, nothing to edit");
        assert!(!painted(&h).iter().any(|t| t.starts_with("Sources")), "{theme:?}: no sources: {:?}", painted(&h));
        assert!(!ids(&h).contains(&SOURCES.to_string()), "{theme:?}: no list of them");
        held.store(0, Ordering::SeqCst);
        answered(&mut h);
        pick_card(&mut h, "Order");
        assert!(painted_in_turn(&h, &["Order", "Effective result · Read only"]), "{theme:?}: listed again");
        assert!(ids(&h).contains(&SOURCES.to_string()), "{theme:?}: under their list");
    }
}

/// 399-D: over repaints with nothing changed, Properties keeps what it read of the result it lists
/// instead of reading it again: the published scene stays the one scene while it stands. Another
/// page reads it again.
#[test]
fn properties_keeps_what_it_read_of_a_result_over_repaints() {
    let (mut h, sales_d) = invoice_is_a_document(ThemeKind::Light);
    inspecting(&mut h);
    let order = pick_card(&mut h, "Order");
    let read = |h: &Harness<'static, Shell>| h.state().panels.inspected.as_ref().and_then(|r| r.inspection.clone()).expect("a result read");
    let first = read(&h);
    for _ in 0..10 {
        h.step();
    }
    h.run();
    assert!(Arc::ptr_eq(&first, &read(&h)), "repaints read nothing");
    assert!(painted_in_turn(&h, &["Order", "Effective result · Read only", "Sources · 2"]), "still listed");
    h.state_mut().panels.sources = Some((sales_d, order, 2));
    h.run();
    assert!(!Arc::ptr_eq(&first, &read(&h)), "another page reads it again");
}

/// 399-D: a result the keyboard picks lists its first page, as a click does, even while Properties
/// is hidden. Order, reached by Tab and the arrows, lists two pages; with Skills shown, an arrow to
/// the next result and one back pick Order again, and Properties lists its first page.
#[test]
fn a_result_the_keyboard_picks_lists_its_first_page() {
    let (mut h, sales, sales_d, _) = sales_open(ThemeKind::Light);
    merge_orders(&mut h, sales, 1..=100);
    inspecting(&mut h);
    tab_into_the_scene(&mut h, ThemeKind::Light);
    let order = card_key(&h, "Order").0;
    let results = results_in_turn(&h);
    let at = results.iter().position(|(k, _)| *k == order).expect("Order among the results");
    let [there, back] = if at == 0 { [egui::Key::ArrowRight, egui::Key::ArrowLeft] } else { [egui::Key::ArrowLeft, egui::Key::ArrowRight] };
    for _ in 0..results.len() {
        if selected(&h).as_ref() == Some(&order) {
            break;
        }
        key(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
    }
    assert_eq!(selected(&h), Some(order.clone()), "Order reached");
    h.state_mut().panels.sources = Some((sales_d, order.clone(), 2));
    h.run();
    assert_eq!(h.state().panels.sources, Some((sales_d, order.clone(), 2)), "two pages listed");
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Skills);
    h.run();
    key(&mut h, there, egui::Modifiers::NONE);
    assert_ne!(selected(&h), Some(order.clone()), "another result picked");
    key(&mut h, back, egui::Modifiers::NONE);
    assert_eq!(selected(&h), Some(order.clone()), "Order picked again");
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    assert_eq!(h.state().panels.sources, Some((sales_d, order, 1)), "its first page");
}

/// 399-D: with the keyboard's focus on a result, an element the person selects, as Models does,
/// takes the result's place and keeps it: the focus leaves the result, which is not picked again,
/// and Properties shows the element.
#[test]
fn an_element_selected_while_a_result_has_the_focus_keeps_its_place() {
    let (mut h, _, _, _) = sales_open(ThemeKind::Light);
    inspecting(&mut h);
    tab_into_the_scene(&mut h, ThemeKind::Light);
    let order = class_in(&h, "Sales", "Order");
    select(&mut h, &[order]);
    for _ in 0..3 {
        h.run();
    }
    assert_eq!((selected(&h), selection(&h)), (None, vec![order]), "the element in the result's place");
    assert!(stops_said(&h).iter().all(|s| !s.2), "no result keeps the focus");
    assert!(properties_fields(&h).contains(&"workspace.properties.name".to_string()), "the element's Properties");
}

/// 399-D, in light and dark: an agent's selection never takes the place of a result the person
/// picked; the person's own pick in Models does. With the keyboard on Order, an agent's
/// `uml.class.add` of Address, which selects it, updates the tab as any edit does, saying so, with
/// Address selected nowhere; the next result keeps Order selected, in the keyboard's
/// focus and listed in Properties with its source, and draws Address. An agent's `view.select` of
/// Invoice leaves Order as it is too. A press on Address's row in Models then puts Address in
/// Order's place: Properties shows it, and the focus leaves the result.
#[test]
fn an_agents_selection_never_takes_a_picked_results_place_but_a_pick_in_models_does() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, _) = sales_open(theme);
        let (gate, _) = gated(&mut h, true);
        gate.store(true, Ordering::SeqCst);
        inspecting(&mut h);
        let (order, _) = card_key(&h, "Order");
        let mut tabs = 0;
        while scene(&h).1.as_ref() != Some(&order) {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            tabs += 1;
            assert!(tabs < 400, "{theme:?}: Tab never reached Order");
        }
        let (order_said, listed) = ("Class · Order · Local", ["Order", "Effective result · Read only", "Sources · 1"]);
        let kept = |h: &Harness<'static, Shell>, what: &str| {
            assert_eq!((selection(h), scene(h).1), (Vec::new(), Some(order.clone())), "{theme:?}, {what}: Order selected, nothing authored");
            assert!(h.get_by_label(order_said).is_focused(), "{theme:?}, {what}: Order in the keyboard's focus");
            assert!(painted_in_turn(h, &listed), "{theme:?}, {what}: Order's source listed in {:?}", painted(h));
            assert_eq!(properties_fields(h), Vec::<String>::new(), "{theme:?}, {what}: nothing to edit");
        };
        kept(&h, "picked");
        gate.store(false, Ordering::SeqCst);
        agent(&mut h, "uml.class.add", json!({ "package": sales.to_string(), "name": "Address" }));
        h.run();
        assert_eq!((selection(&h), said(&h)), (Vec::new(), vec![REFRESHING.to_string()]), "{theme:?}: updating, Address selected nowhere");
        gate.store(true, Ordering::SeqCst);
        answered(&mut h);
        kept(&h, "after the agent's edit");
        assert!(scene(&h).0.cards().iter().any(|c| c.card.title.text() == "Address"), "{theme:?}: the agent's Address in the result");
        let invoice = class_in(&h, "Sales", "Invoice");
        agent(&mut h, "view.select", json!({ "ids": [invoice.to_string()] }));
        for _ in 0..3 {
            h.run();
        }
        kept(&h, "after the agent's view.select");
        let address = class_in(&h, "Sales", "Address");
        // Models opened down to Address, as presses on its folds open it.
        let folds: Vec<Uuid> = {
            let st = h.state().session.as_ref().unwrap().doc();
            let mut at = st.by_uuid(address).unwrap();
            std::iter::from_fn(|| {
                at = st.container(at).ok().flatten()?.0;
                st.uuid(at).ok()
            })
            .collect()
        };
        h.state_mut().explorer.expanded.extend(folds);
        h.run();
        let row = rect_of(&h, &format!("workspace.explorer.row.{address}")).center();
        click(&mut h, row);
        for _ in 0..3 {
            h.run();
        }
        assert_eq!((selection(&h), scene(&h).1), (vec![address], None), "{theme:?}: Address in Order's place");
        assert!(stops_said(&h).iter().all(|s| !s.2), "{theme:?}: no result keeps the focus");
        assert!(properties_fields(&h).contains(&"workspace.properties.name".to_string()), "{theme:?}: Address's Properties");
    }
}

/// 399-D: an agent's request that opens or adds another diagram never switches the tab, so the
/// result the person picked stays selected there. With Order picked on Sales's Effective tab, an
/// agent's `view.open-diagram` of First, then its `diagram.add` of Shipping, which selects
/// Shipping, leave Sales's tab active with Order selected, nothing authored, and Order's source
/// listed in Properties.
#[test]
fn an_agent_opening_another_diagram_keeps_the_picked_result_on_its_tab() {
    let (mut h, sales, sales_d, _) = sales_open(ThemeKind::Light);
    inspecting(&mut h);
    let order = pick_card(&mut h, "Order");
    let listed = ["Order", "Effective result · Read only", "Sources · 1"];
    let kept = |h: &Harness<'static, Shell>, what: &str| {
        assert_eq!(h.state().canvas.active, Some(sales_d), "{what}: Sales's tab still active");
        assert_eq!((selection(h), scene(h).1), (Vec::new(), Some(order.clone())), "{what}: Order selected, nothing authored");
        assert!(painted_in_turn(h, &listed), "{what}: Order's source listed in {:?}", painted(h));
    };
    let first = named(&h, archforge_diagram::DIAGRAM, "First");
    agent(&mut h, "view.open-diagram", json!({ "diagram": first.to_string() }));
    for _ in 0..3 {
        h.run();
    }
    kept(&h, "after the agent's view.open-diagram");
    agent(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Shipping" }));
    answered(&mut h);
    kept(&h, "after the agent's diagram.add");
}

/// 399-D: a result shown generically shows its metatype and its sources. Sales's Order depends on
/// Ledger, in a package Sales neither owns nor imports: the dependency, Sales's, is a generic card,
/// and Properties says it is a Dependency, read only, from Sales by its path, its card's path row
/// no contribution.
#[test]
fn a_generic_result_shows_its_metatype_and_its_sources() {
    let (mut h, _, _, _) = sales_open(ThemeKind::Light);
    let order = class_in(&h, "Sales", "Order");
    let elsewhere = made(&mut h, "uml.package.add", json!({ "name": "Elsewhere" }));
    let ledger = made(&mut h, "uml.class.add", json!({ "package": elsewhere.to_string(), "name": "Ledger" }));
    let uses = made(&mut h, "uml.dependency.add", json!({ "client": order.to_string(), "supplier": ledger.to_string(), "name": "uses" }));
    inspecting(&mut h);
    pick_card(&mut h, "uses");
    let path = format!("{} › Sales › uses", root_name(&h));
    let generic = Inspection {
        name: "uses".into(),
        kind: "Dependency · Effective result · Read only".into(),
        sources: Sources { total: 1, more: false, sources: vec![source(uses, "Local", &path, &[])] },
    };
    assert_eq!(inspected(&h, 1), generic);
    assert!(painted_in_turn(&h, &["uses", "Dependency · Effective result · Read only", "Sources · 1", "Local", &path]), "{:?}", painted(&h));
}

const RETURN: &str = "workspace.canvas.effective.return";
const LEAVE: &str = "workspace.canvas.effective.leave";
const RETAINED: &str = "workspace.canvas.effective.retained";
const NO_DIAGRAM: &str = "No diagram shows this source, so it is shown in Models and Properties.";

/// Presses Open editable source on the source `source` of the result selected.
fn open_source(h: &mut Harness<'static, Shell>, source: Uuid) {
    let at = rect_of(h, &format!("{SOURCE}.{source}.open")).center();
    click(h, at);
    h.run();
}

/// Places the class `class` on the diagram `d`; gives the node that shows it there.
fn place(h: &mut Harness<'static, Shell>, d: Uuid, class: Uuid) -> Uuid {
    let at = json!({ "diagram": d.to_string(), "element": class.to_string(), "x": 120, "y": 160, "width": 200, "height": 120 });
    made(h, "diagram.place", at)
}

/// Whether the card of the class `class` on the active tab's diagram is at the canvas's centre.
fn centred(h: &Harness<'static, Shell>, class: Uuid) -> bool {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.unwrap());
    let nodes = archforge_diagram::views_of(st, st.by_uuid(class).unwrap()).2;
    let node = st.uuid(nodes.into_iter().find(|n| archforge_diagram::diagram_of(st, *n) == d).unwrap()).unwrap();
    let (card, canvas) = (rect_of(h, &format!("workspace.canvas.node.{node}")), rect_of(h, "workspace.canvas"));
    (card.center() - canvas.center()).length() < 2.0
}

/// What stays as it was over a navigation: the revision and the undo step offered.
fn history_now(h: &Harness<'static, Shell>) -> (u64, Option<String>) {
    (revision(h), h.state().session.as_ref().unwrap().undo_label().map(str::to_string))
}

/// The E2 fixture with Shared's Order placed on Shared's own diagram, Shared's default, which has
/// no tab: gives the harness, Sales's diagram, open, Shared's diagram and Shared's Order.
fn shared_placed(theme: ThemeKind) -> (Harness<'static, Shell>, Uuid, Uuid, Uuid) {
    let (mut h, sales_d) = whole_package(theme);
    let shared = named(&h, archforge_uml::PACKAGE, "Shared");
    let shared_d = own_diagram(h.state_mut().session.as_mut().unwrap(), shared);
    let order = class_in(&h, "Shared", "Order");
    place(&mut h, shared_d, order);
    h.run();
    (h, sales_d, shared_d, order)
}

/// 399-H, in light and dark (FigCraft E7): Open editable source on Order's merged source opens
/// Shared's diagram, which shows it and had no tab, in a tab of its own, with Shared's Order
/// selected; Sales's tab keeps showing the result. Shared's tab offers Return to Effective contents,
/// named for Sales's diagram, and says Sales remains open in them. Return shows the result again at
/// the pan and zoom it was left with, the result still selected. Opening the source again focuses
/// Shared's tab, never a second one, and Sales's tab header is a way back too, to the same view.
/// None of it makes an undo step or changes the revision.
#[test]
fn open_editable_source_opens_its_diagram_once_and_returns_to_the_result() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, order) = shared_placed(theme);
        inspecting(&mut h);
        let result = pick_card(&mut h, "Order");
        let left = (egui::vec2(37.0, -21.0), 0.8);
        set_view(&mut h, left);
        let (tabs, before) = (h.state().canvas.tabs.len(), history_now(&h));
        open_source(&mut h, order);
        assert_eq!(
            (h.state().canvas.active, h.state().canvas.tabs.len()),
            (Some(shared_d), tabs + 1),
            "{theme:?}: Shared's diagram in a tab of its own"
        );
        assert_eq!(selection(&h), vec![order], "{theme:?}: Shared's Order selected");
        h.run();
        assert!(centred(&h, order), "{theme:?}: its card brought to the centre");
        assert!(effective(&h, sales_d) && !effective(&h, shared_d), "{theme:?}: Sales's tab still shows the result");
        assert_eq!(kind_of(&h, RETURN), "button", "{theme:?}");
        // Named for the tab it goes back to.
        h.get_by_label("Return to Effective contents · Sales");
        let said = "Editing the authored source. Sales remains open in Effective contents.";
        assert!(painted(&h).contains(&said.to_string()), "{theme:?}");
        read_out(&h, said, RETAINED);
        let at = rect_of(&h, RETURN).center();
        click(&mut h, at);
        h.run();
        assert_eq!((h.state().canvas.active, view(&h)), (Some(sales_d), left), "{theme:?}: back on the result as it was left");
        assert_eq!(scene(&h).1, Some(result.clone()), "{theme:?}: the result still selected");
        assert!(!ids(&h).contains(&RETURN.to_string()), "{theme:?}: no way back from the result itself");
        open_source(&mut h, order);
        assert_eq!((h.state().canvas.active, h.state().canvas.tabs.len()), (Some(shared_d), tabs + 1), "{theme:?}: focused, no second tab");
        assert_eq!(selection(&h), vec![order], "{theme:?}");
        let at = rect_of(&h, &format!("workspace.tabs.{sales_d}")).center();
        click(&mut h, at);
        h.run();
        assert_eq!((h.state().canvas.active, view(&h)), (Some(sales_d), left), "{theme:?}: the tab header goes back the same");
        assert!(effective(&h, sales_d), "{theme:?}");
        assert_eq!(history_now(&h), before, "{theme:?}: no undo step, no revision");
    }
}

/// 399-H, in light and dark: Open editable source brings the source's own card to the centre, not
/// the middle of its diagram. Shared's Order shares Shared's diagram with four other cards, at the
/// top left of them: opened from the result, its card is at the canvas's centre, where fitting the
/// diagram into view would put the middle of all five.
#[test]
fn open_editable_source_centres_its_card_among_several() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, shared_d, order) = shared_placed(theme);
        let shared = named(&h, archforge_uml::PACKAGE, "Shared");
        for (name, x, y) in [("Customer", 520, 160), ("Shipment", 920, 160), ("Payment", 120, 560), ("Refund", 920, 560)] {
            let class = made(&mut h, "uml.class.add", json!({ "package": shared.to_string(), "name": name }));
            let at = json!({ "diagram": shared_d.to_string(), "element": class.to_string(), "x": x, "y": y, "width": 200, "height": 120 });
            made(&mut h, "diagram.place", at);
        }
        h.run();
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        open_source(&mut h, order);
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}: Shared's diagram opened");
        h.run();
        assert!(centred(&h, order), "{theme:?}: Order's card at the centre, not the middle of the five");
    }
}

/// 399-H (Decision 23): a tab whose diagram shows the source while it shows Effective contents
/// itself is focused back on its authored diagram first, the source selected there. Shared's
/// diagram, open on its own Effective contents, then Sales's: Open editable source on Shared's
/// Order shows Shared's tab, no longer showing them.
#[test]
fn a_tab_showing_effective_contents_is_focused_on_its_authored_diagram() {
    let (mut h, sales_d, shared_d, order) = shared_placed(ThemeKind::Light);
    archforge_ui_egui::canvas::open(h.state_mut(), shared_d);
    h.run();
    inspecting(&mut h);
    archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
    h.run();
    inspecting(&mut h);
    pick_card(&mut h, "Order");
    let tabs = h.state().canvas.tabs.len();
    open_source(&mut h, order);
    assert_eq!((h.state().canvas.active, h.state().canvas.tabs.len()), (Some(shared_d), tabs), "Shared's tab focused");
    assert!(!effective(&h, shared_d), "back on its authored diagram");
    assert_eq!(selection(&h), vec![order], "Shared's Order selected there");
    assert!(effective(&h, sales_d), "Sales's tab still shows the result");
}

/// The words the tab of the diagram `d` shows, its pieces in the order they are drawn.
fn tab_said(h: &Harness<'static, Shell>, d: Uuid) -> String {
    texts_in(h, rect_of(h, &format!("workspace.tabs.{d}"))).into_iter().map(|(t, _)| t).collect()
}

/// What Properties says on Shared's tab, opened from Sales's Effective contents, of where its edits go.
const EDITS_GO: &str = "Changes here update the authored model. Return to Sales to inspect the refreshed effective contents.";

/// 399-H, in light and dark (FigCraft E7): a tab showing Effective contents says so after its
/// diagram's name, to the eye and to a screen reader, whether it is the active tab or not. The tab
/// a source opens on says its name alone, and Properties there says, above the source's fields,
/// that its changes update the authored model and that Sales's tab shows them refreshed. Back on
/// Sales's tab the note goes, and once Sales's tab leaves Effective contents it is its name alone.
#[test]
fn a_tab_showing_effective_contents_says_so_and_its_sources_tab_says_where_edits_go() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, order) = shared_placed(theme);
        assert_eq!(tab_said(&h, sales_d), "Sales", "{theme:?}: its name alone on the authored diagram");
        inspecting(&mut h);
        assert_eq!(tab_said(&h, sales_d), "Sales · Effective", "{theme:?}");
        h.get_by_label("Sales · Effective");
        pick_card(&mut h, "Order");
        assert!(!painted(&h).contains(&EDITS_GO.to_string()), "{theme:?}: nothing to edit on the result's tab");
        open_source(&mut h, order);
        h.run();
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}");
        assert_eq!((tab_said(&h, sales_d), tab_said(&h, shared_d)), ("Sales · Effective".into(), "Shared".into()), "{theme:?}");
        h.get_by_label("Sales · Effective");
        let note = h.get_by_label(EDITS_GO).rect();
        assert!(note.bottom() < rect_of(&h, "workspace.properties.name").top(), "{theme:?}: above the source's fields");
        assert!(painted(&h).contains(&EDITS_GO.to_string()), "{theme:?}");
        let at = rect_of(&h, RETURN).center();
        click(&mut h, at);
        h.run();
        assert!(!painted(&h).contains(&EDITS_GO.to_string()), "{theme:?}: gone back on the result");
        toggle(&mut h);
        h.run();
        assert_eq!(tab_said(&h, sales_d), "Sales", "{theme:?}: out of Effective contents, its name alone");
        assert!(h.query_by_label("Sales · Effective").is_none(), "{theme:?}");
    }
}

/// 399-H, in light and dark: a source no diagram shows is selected in Models and Properties, both
/// shown, and the canvas says why; no tab opens and nothing is placed for it. Shared's Order is
/// placed nowhere.
#[test]
fn a_source_no_diagram_shows_is_shown_in_models_and_properties() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d) = whole_package(theme);
        let order = class_in(&h, "Shared", "Order");
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Diagrams);
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        let (tabs, before) = (h.state().canvas.tabs.clone(), history_now(&h));
        open_source(&mut h, order);
        h.run();
        assert_eq!((h.state().canvas.active, &h.state().canvas.tabs), (Some(sales_d), &tabs), "{theme:?}: no tab opens");
        assert_eq!(selection(&h), vec![order], "{theme:?}: Shared's Order selected");
        let state = &h.state().state;
        assert_eq!((state.explorer, state.panel), (archforge_shell_api::state::Explorer::Models, archforge_shell_api::state::Panel::Properties));
        assert!(ids(&h).contains(&format!("workspace.explorer.row.{order}")), "{theme:?}: its row shown in Models");
        assert_eq!(h.state().canvas.notice.as_deref(), Some(NO_DIAGRAM), "{theme:?}");
        assert!(painted(&h).contains(&NO_DIAGRAM.to_string()), "{theme:?}: said on the canvas");
        assert_eq!(history_now(&h), before, "{theme:?}: nothing placed for it");
    }
}

/// 399-H in German, in light and dark: the sentences that say a source is shown in Models and
/// Properties name the two places in the dative, "in den Modellen und Eigenschaften": for Shared's
/// Order, which no diagram shows, and for Sales's Order, which only this diagram shows.
#[test]
fn the_sentences_naming_models_and_properties_read_right_in_german() {
    let shown = "daher wird sie in den Modellen und Eigenschaften angezeigt.";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (package, said) in [("Shared", "Kein Diagramm zeigt diese Quelle"), ("Sales", "Nur dieses Diagramm zeigt diese Quelle")] {
            let (mut h, _) = whole_package(theme);
            h.state_mut().state.language = "de".into();
            h.run();
            let order = class_in(&h, package, "Order");
            inspecting(&mut h);
            pick_card(&mut h, "Order");
            open_source(&mut h, order);
            h.run();
            let want = format!("{said}, {shown}");
            assert!(painted(&h).contains(&want), "{theme:?}, {package}: {want:?} in {:?}", painted(&h));
            archforge_ui_egui::i18n::set_language("en");
        }
    }
}

const CHOOSER: &str = "workspace.canvas.effective.chooser";

/// The E12 fixture (FigCraft E12 126712, 127165): the E2 fixture with Shared's Order placed on
/// Shared details, Shared's, then on Integration detail, the model root's, neither open; Shared's
/// own diagram, its default, does not show it. Sales's tab shows its Effective contents with
/// Order's result selected. Gives the harness, Sales's diagram, the two diagrams that show Shared's
/// Order, each with the node that shows it there, and Shared's Order.
fn several_show(theme: ThemeKind) -> (Harness<'static, Shell>, Uuid, [(Uuid, Uuid); 2], Uuid) {
    let (mut h, sales_d) = whole_package(theme);
    let order = class_in(&h, "Shared", "Order");
    let shared = named(&h, archforge_uml::PACKAGE, "Shared");
    let root = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap()
    };
    own_diagram(h.state_mut().session.as_mut().unwrap(), shared);
    let shown = [(shared, "Shared details"), (root, "Integration detail")].map(|(of, name)| {
        let d = made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of.to_string(), "name": name }));
        (d, place(&mut h, d, order))
    });
    archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
    h.run();
    inspecting(&mut h);
    pick_card(&mut h, "Order");
    (h, sales_d, shown, order)
}

/// The id of the chooser's row for the diagram `d`.
fn choice_row(d: Uuid) -> String {
    format!("{CHOOSER}.row.{d}")
}

/// Whether the chooser is drawn.
fn choosing(h: &Harness<'static, Shell>) -> bool {
    ids(h).iter().any(|i| i.starts_with(CHOOSER))
}

/// 399-I, in light and dark (FigCraft E12): Open editable source on a source several diagrams
/// show, none of them open or its package's default, goes nowhere yet and opens the chooser among
/// them: titled, then the source and the path of what holds it, then that no suitable diagram is
/// already open; each diagram a row by its name and the path of what it is of, in the order given;
/// and Cancel, named for a screen reader. Picking Shared details opens it in a tab of its own, Shared's
/// Order selected and its card centred, as a sole match would: the chooser goes, Sales's tab still
/// shows the result and the new tab offers the way back. None of it makes an undo step or changes
/// the revision.
#[test]
fn a_source_several_diagrams_show_opens_a_chooser_among_them() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, [(details, _), (integration, _)], order) = several_show(theme);
        let (tabs, kept, before) = (h.state().canvas.tabs.clone(), selection(&h), history_now(&h));
        open_source(&mut h, order);
        assert_eq!((h.state().canvas.active, &h.state().canvas.tabs), (Some(sales_d), &tabs), "{theme:?}: no tab opens yet");
        assert_eq!((selection(&h), h.state().canvas.notice.as_deref()), (kept, None), "{theme:?}: nothing shown in Models instead");
        let rows = [details, integration].map(choice_row);
        for row in &rows {
            assert_eq!(kind_of(&h, row), "menu-item", "{theme:?}: {row}");
        }
        assert!(rect_of(&h, &rows[0]).top() < rect_of(&h, &rows[1]).top(), "{theme:?}: in the order given");
        assert_eq!(kind_of(&h, &format!("{CHOOSER}.cancel")), "button", "{theme:?}");
        h.get_by_label("Cancel source selection");
        let root = root_name(&h);
        let shared = format!("{root} › Shared");
        assert!(
            painted_in_turn(&h, &["Choose source diagram", &format!("Order · {shared}"), "No suitable diagram is already open."]),
            "{theme:?}: {:?}",
            painted(&h)
        );
        for (row, words) in rows.iter().zip([["Shared details", &shared], ["Integration detail", &root]]) {
            let said: Vec<String> = texts_in(&h, rect_of(&h, row)).into_iter().map(|(t, _)| t).collect();
            assert!(words.iter().all(|w| said.iter().any(|t| t == w)), "{theme:?}: {words:?} in {said:?}");
        }
        let at = rect_of(&h, &rows[0]).center();
        click(&mut h, at);
        h.run();
        assert_eq!(
            (h.state().canvas.active, h.state().canvas.tabs.len()),
            (Some(details), tabs.len() + 1),
            "{theme:?}: Shared details in a tab of its own"
        );
        assert_eq!(selection(&h), vec![order], "{theme:?}: Shared's Order selected");
        assert!(centred(&h, order), "{theme:?}: its card brought to the centre");
        assert!(!choosing(&h), "{theme:?}: the chooser goes");
        assert!(effective(&h, sales_d), "{theme:?}: Sales's tab still shows the result");
        assert_eq!(kind_of(&h, RETURN), "button", "{theme:?}: the way back offered");
        assert_eq!(history_now(&h), before, "{theme:?}: no undo step, no revision");
    }
}

/// Where the chooser stands: its parts, with its card's margin.
fn chooser_at(h: &Harness<'static, Shell>) -> egui::Rect {
    let parts: Vec<egui::Rect> = ids(h).iter().filter(|i| i.starts_with(CHOOSER)).map(|i| rect_of(h, i)).collect();
    parts.iter().fold(parts[0], |all, r| all.union(*r)).expand(8.0)
}

/// Pans the scene so the card of the result named `name` stands at the middle of `at`.
fn card_to(h: &mut Harness<'static, Shell>, name: &str, at: egui::Rect) {
    let view = (h.state().canvas.pan + (at.center() - card_on_screen(h, name).center()), h.state().canvas.zoom);
    set_view(h, view);
}

/// 399-I, in light and dark, at 1440 × 900 (FigCraft E12 126712, 127165): the chooser covers
/// neither the result selected nor the words over its card saying where it comes from. Order's
/// card, panned to where the chooser opened, moves left clear of it as it opens again.
/// Each row holds its diagram's name at its left and the path of what that is of at its right.
#[test]
fn the_chooser_keeps_clear_of_the_result_selected_and_ends_each_row_with_its_path() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, [(details, _), (integration, _)], order) = several_show(theme);
        open_source(&mut h, order);
        h.run();
        let opens = chooser_at(&h);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        card_to(&mut h, "Order", opens);
        let under = card_on_screen(&h, "Order");
        open_source(&mut h, order);
        h.run();
        let chooser = chooser_at(&h);
        assert!(chooser.intersects(under), "{theme:?}: {under:?} where the chooser {chooser:?} opens");
        let card = card_on_screen(&h, "Order");
        let boxes = text_boxes(&h);
        let (_, origin) = boxes
            .iter()
            .find(|(t, r)| t == "Local + Merged" && r.bottom() <= card.top() && (r.left() - card.left()).abs() < 1.0)
            .unwrap_or_else(|| panic!("{theme:?}: Order's origin over its card at {card:?}"));
        assert!(!chooser.intersects(card) && !chooser.intersects(*origin), "{theme:?}: {card:?} and {origin:?} clear of {chooser:?}");
        let root = root_name(&h);
        for (d, name, path) in [(details, "Shared details", format!("{root} › Shared")), (integration, "Integration detail", root.clone())] {
            let row = rect_of(&h, &choice_row(d));
            let at = |want: &str| boxes.iter().find(|(t, r)| t == want && row.contains(r.min)).map(|(_, r)| *r);
            let (Some(name), Some(path)) = (at(name), at(&path)) else { panic!("{theme:?}: {name} and {path} in {row:?}") };
            assert!((name.left() - row.left() - 10.0).abs() < 1.0, "{theme:?}: {name:?} at {row:?}'s left");
            assert!((row.right() - 10.0 - path.right()).abs() < 1.0, "{theme:?}: {path:?} at {row:?}'s right");
        }
    }
}

/// 399-I, in light and dark, at 1024 × 768 with Models folded away (FigCraft E12, AR-893): the
/// chooser makes room for the result selected where the canvas draws it, wrapped to another row.
/// Money, shown on two diagrams, wraps under Order; panned to where the chooser opened, its card
/// and the words over it move left as the chooser opens again, clear of it or, on a canvas with
/// less room beside the chooser than the card takes, as far as the band's margin inside the
/// canvas's left.
#[test]
fn the_chooser_keeps_clear_of_a_result_the_canvas_wraps_to_another_row() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d) = whole_package(theme);
        let (money, finance) = (class_in(&h, "Finance", "Money"), named(&h, archforge_uml::PACKAGE, "Finance"));
        let root = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap()
        };
        own_diagram(h.state_mut().session.as_mut().unwrap(), finance);
        for (of, name) in [(finance, "Finance details"), (root, "Integration detail")] {
            let d = made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": of.to_string(), "name": name }));
            place(&mut h, d, money);
        }
        archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
        sized(&mut h, egui::vec2(1024.0, 768.0), true);
        inspecting(&mut h);
        let (scene, _) = scene(&h);
        let arranged = scene.cards().into_iter().find(|c| c.card.title.text() == "Money").unwrap().place;
        let shown = cards_shown(&h, &scene).into_iter().find(|c| c.card.title.text() == "Money").unwrap().place;
        assert_ne!((arranged.x, arranged.y), (shown.x, shown.y), "{theme:?}: Money wrapped to another row");
        pick_card(&mut h, "Money");
        open_source(&mut h, money);
        h.run();
        let opens = chooser_at(&h);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        card_to(&mut h, "Money", opens);
        let under = card_on_screen(&h, "Money");
        open_source(&mut h, money);
        h.run();
        let chooser = chooser_at(&h);
        assert!(chooser.intersects(under), "{theme:?}: {under:?} where the chooser {chooser:?} opens");
        let card = card_on_screen(&h, "Money");
        let (_, origin) = text_boxes(&h)
            .into_iter()
            .find(|(t, r)| t == "Imported" && r.bottom() <= card.top() && (r.left() - card.left()).abs() < 1.0)
            .unwrap_or_else(|| panic!("{theme:?}: Money's origin over its card at {card:?}"));
        let clear = !chooser.intersects(card) && !chooser.intersects(origin);
        let at_margin = card.left() < under.left() && (card.left() - rect_of(&h, "workspace.canvas").left() - 16.0).abs() < 1.0;
        assert!(clear || at_margin, "{theme:?}: {card:?} and {origin:?} moved from {under:?} for {chooser:?}");
    }
}

/// 399-I, in light and dark (FigCraft E12): the chooser makes room each time it opens, however it
/// last closed. Opened on Order's merged source, Shared details is picked, which opens it in a tab
/// of its own; Return goes back to Sales's tab and Shared details' tab is closed. With Order panned
/// to where the chooser stood, the chooser opens again and Order's card and its origin move clear of
/// it again.
#[test]
fn the_chooser_makes_room_each_time_it_opens_however_it_last_closed() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, [(details, _), _], order) = several_show(theme);
        open_source(&mut h, order);
        h.run();
        let opens = chooser_at(&h);
        for (at, what) in [(choice_row(details), "Shared details picked"), (RETURN.to_string(), "back on Sales")] {
            let at = rect_of(&h, &at).center();
            click(&mut h, at);
            h.run();
            assert!(!choosing(&h), "{theme:?}: {what}");
        }
        let at = rect_of(&h, &format!("workspace.tabs.{details}.close")).center();
        click(&mut h, at);
        h.run();
        let s = h.state();
        assert_eq!((s.canvas.active, s.canvas.tabs.contains(&details)), (Some(sales_d), false), "{theme:?}: Shared details closed");
        card_to(&mut h, "Order", opens);
        let under = card_on_screen(&h, "Order");
        open_source(&mut h, order);
        h.run();
        let chooser = chooser_at(&h);
        assert!(chooser.intersects(under), "{theme:?}: {under:?} where the chooser {chooser:?} opens");
        let card = card_on_screen(&h, "Order");
        let (_, origin) = text_boxes(&h)
            .into_iter()
            .find(|(t, r)| t == "Local + Merged" && r.bottom() <= card.top() && (r.left() - card.left()).abs() < 1.0)
            .unwrap_or_else(|| panic!("{theme:?}: Order's origin over its card at {card:?}"));
        assert!(!chooser.intersects(card) && !chooser.intersects(origin), "{theme:?}: {card:?} and {origin:?} clear of {chooser:?}");
    }
}

/// 399-I: the chooser takes the arrows, Enter and Escape before anything else does. Opened by the
/// pointer, the canvas keeping the keys from the click on Order's card, the canvas takes none of
/// them: an arrow walks the chooser and is not refused as an edit, and Escape closes the chooser
/// alone. Opened by Enter on Open editable source, which keeps the keyboard's focus, the arrows
/// walk its rows and move nothing else: neither the focus nor the result selected. Escape closes it,
/// the tab, its view and the result selected as they were. Opened again, no row is reached; Enter
/// picks the row the arrows reach, Integration detail, which opens with Shared's Order selected,
/// and never presses Open editable source again.
#[test]
fn the_chooser_takes_the_arrows_enter_and_escape_first() {
    use egui::Key::{ArrowDown, ArrowUp, Enter, Escape};
    let (mut h, sales_d, [_, (integration, _)], order) = several_show(ThemeKind::Light);
    let left = (egui::vec2(37.0, -21.0), 0.8);
    set_view(&mut h, left);
    let result = scene(&h).1;
    open_source(&mut h, order);
    assert!(h.state().canvas.focused && h.ctx.memory(|m| m.focused()).is_none(), "the canvas has the keys");
    key(&mut h, ArrowDown, egui::Modifiers::NONE);
    assert_eq!(h.state().panels.menu_reached, Some((CHOOSER.to_string(), 0)), "the arrow walks the chooser");
    assert_eq!((h.state().canvas.notice.as_deref(), scene(&h).1), (None, result.clone()), "the canvas takes no arrow");
    key(&mut h, Escape, egui::Modifiers::NONE);
    assert_eq!((choosing(&h), scene(&h).1), (false, result.clone()), "Escape closes the chooser alone");
    let open = archforge_ui_egui::widgets::egui_id(&format!("{SOURCE}.{order}.open"));
    h.ctx.memory_mut(|m| m.request_focus(open));
    h.run();
    key(&mut h, Enter, egui::Modifiers::NONE);
    assert!(choosing(&h), "Enter on Open editable source opens it");
    let focus = h.ctx.memory(|m| m.focused());
    assert_eq!(focus, Some(open), "the focus stays on Open editable source");
    for (k, reached) in [(ArrowDown, 0), (ArrowDown, 1), (ArrowUp, 0)] {
        key(&mut h, k, egui::Modifiers::NONE);
        assert_eq!(h.state().panels.menu_reached, Some((CHOOSER.to_string(), reached)), "{k:?}");
        assert_eq!((h.ctx.memory(|m| m.focused()), scene(&h).1), (focus, result.clone()), "{k:?} moves nothing else");
    }
    key(&mut h, Escape, egui::Modifiers::NONE);
    assert!(!choosing(&h), "Escape closes it");
    assert_eq!((h.state().canvas.active, view(&h), scene(&h).1), (Some(sales_d), left, result.clone()), "as they were");
    h.ctx.memory_mut(|m| m.request_focus(open));
    h.run();
    key(&mut h, Enter, egui::Modifiers::NONE);
    assert!(choosing(&h) && h.state().panels.menu_reached.is_none(), "opened anew, no row reached");
    for _ in 0..2 {
        key(&mut h, ArrowDown, egui::Modifiers::NONE);
    }
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(open));
    key(&mut h, Enter, egui::Modifiers::NONE);
    assert_eq!(h.state().canvas.active, Some(integration), "Enter picks the row reached");
    assert_eq!(selection(&h), vec![order]);
}

/// The chooser's Cancel is pressed by Enter once it has the keyboard, by Tab or as a screen reader gives it
/// straight away: it closes the chooser and opens nothing, though the arrows had reached a row before (AR-992).
#[test]
fn enter_on_the_choosers_cancel_cancels() {
    for (by_key, by_tab) in [(false, true), (true, true), (false, false), (true, false)] {
        let what = format!("opened by a key: {by_key}, Cancel by Tab: {by_tab}");
        let (mut h, sales_d, _, order) = several_show(ThemeKind::Light);
        let tabs = h.state().canvas.tabs.len();
        if by_key {
            let open = archforge_ui_egui::widgets::egui_id(&format!("{SOURCE}.{order}.open"));
            h.ctx.memory_mut(|m| m.request_focus(open));
            h.run();
            key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        } else {
            open_source(&mut h, order);
        }
        key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
        assert_eq!(h.state().panels.menu_reached, Some((CHOOSER.to_string(), 0)), "{what}");
        let cancel = archforge_ui_egui::widgets::egui_id(&format!("{CHOOSER}.cancel"));
        if by_tab {
            let reaches = (0..200).any(|_| {
                key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
                h.ctx.memory(|m| m.has_focus(cancel))
            });
            assert!(reaches, "{what}");
        } else {
            h.ctx.memory_mut(|m| m.request_focus(cancel));
            h.run();
        }
        assert!(choosing(&h), "{what}");
        key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
        let canvas = &h.state().canvas;
        assert_eq!((choosing(&h), canvas.active, canvas.tabs.len()), (false, Some(sales_d), tabs), "{what}");
    }
}

/// The chooser closes as another tab is shown. Opened again on the first, it has no row reached (AR-992).
#[test]
fn the_chooser_another_tab_closed_opens_with_no_row_reached() {
    let (mut h, sales_d, _, order) = several_show(ThemeKind::Light);
    let root = {
        let st = h.state().session.as_ref().unwrap().doc();
        st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap()
    };
    let other = made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Other" }));
    answered(&mut h);
    pick_card(&mut h, "Order");
    open_source(&mut h, order);
    key(&mut h, egui::Key::ArrowDown, egui::Modifiers::NONE);
    assert_eq!(h.state().panels.menu_reached, Some((CHOOSER.to_string(), 0)));
    archforge_ui_egui::canvas::open(h.state_mut(), other);
    h.run();
    assert!(!choosing(&h), "another tab closes it");
    archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
    answered(&mut h);
    open_source(&mut h, order);
    assert!(choosing(&h) && h.state().panels.menu_reached.is_none(), "{:?}", h.state().panels.menu_reached);
}

/// 399-I, in light and dark (Decision 23): a tab that comes to show the source while the chooser is
/// open is a row marked Already open, at its end and in its accessible name, and the sentence that
/// no suitable diagram is already open goes; picking it focuses that tab, never a second one. Third,
/// the root's diagram, is open in a tab without Shared's Order; it comes to show it by Undo of its
/// removal, or by an agent's place.
#[test]
fn an_open_tab_that_comes_to_show_the_source_is_marked_already_open() {
    const NONE_OPEN: &str = "No suitable diagram is already open.";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for undo in [true, false] {
            let case = format!("{theme:?}, {}", if undo { "Undo" } else { "an agent's place" });
            let (mut h, sales_d, shown, order) = several_show(theme);
            let root = {
                let st = h.state().session.as_ref().unwrap().doc();
                st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap()
            };
            let third =
                made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Third" }));
            if undo {
                let node = place(&mut h, third, order);
                archforge_ui_egui::testing::run(h.state_mut(), "diagram.unplace", json!({ "nodes": [node.to_string()] })).unwrap();
            }
            archforge_ui_egui::canvas::open(h.state_mut(), third);
            h.run();
            archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
            answered(&mut h);
            pick_card(&mut h, "Order");
            open_source(&mut h, order);
            assert!(choosing(&h) && !ids(&h).contains(&choice_row(third)), "{case}: Third not offered yet");
            assert!(painted(&h).iter().any(|t| t == NONE_OPEN), "{case}");
            if undo {
                key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
            } else {
                let at = json!({ "diagram": third.to_string(), "element": order.to_string(), "x": 120, "y": 160, "width": 200, "height": 120 });
                agent(&mut h, "diagram.place", at);
            }
            answered(&mut h);
            assert_eq!(kind_of(&h, &choice_row(third)), "menu-item", "{case}: Third offered");
            let marked = |h: &Harness<'static, Shell>, d: Uuid| texts_in(h, rect_of(h, &choice_row(d))).iter().any(|(t, _)| t == "Already open");
            assert!(marked(&h, third), "{case}: marked at its row's end");
            assert!(shown.iter().all(|(d, _)| !marked(&h, *d)), "{case}: the others are not");
            h.get_by_label(&format!("Third · {} · Already open", root_name(&h)));
            assert!(!painted(&h).iter().any(|t| t == NONE_OPEN), "{case}: the sentence goes");
            let tabs = h.state().canvas.tabs.len();
            let at = rect_of(&h, &choice_row(third)).center();
            click(&mut h, at);
            h.run();
            assert_eq!((h.state().canvas.active, h.state().canvas.tabs.len()), (Some(third), tabs), "{case}: focused, no second tab");
            assert_eq!(selection(&h), vec![order], "{case}");
        }
    }
}

/// 399-I: Cancel closes the chooser and changes nothing: the tab, the tabs, the view, the result
/// selected, the authored selection and the history as they were. A press outside it, on another
/// card, closes it alike and selects nothing: the press only closes it.
#[test]
fn cancel_or_a_press_outside_closes_the_chooser_and_keeps_the_view_and_the_selection() {
    let (mut h, _, _, order) = several_show(ThemeKind::Light);
    set_view(&mut h, (egui::vec2(37.0, -21.0), 0.8));
    let now = |h: &Harness<'static, Shell>| {
        let c = &h.state().canvas;
        (c.active, c.tabs.clone(), view(h), scene(h).1, selection(h), history_now(h))
    };
    let before = now(&h);
    open_source(&mut h, order);
    let at = rect_of(&h, &format!("{CHOOSER}.cancel")).center();
    click(&mut h, at);
    h.run();
    assert!(!choosing(&h), "Cancel closes it");
    assert_eq!(now(&h), before, "Cancel changes nothing");
    open_source(&mut h, order);
    let chooser = ids(&h).iter().filter(|i| i.starts_with(CHOOSER)).map(|i| rect_of(&h, i)).fold(egui::Rect::NOTHING, |a, b| a.union(b));
    let canvas = rect_of(&h, "workspace.canvas");
    let beside = |name: &String| {
        let at = card_on_screen(&h, name).center();
        name != "Order" && canvas.contains(at) && !chooser.expand(16.0).contains(at)
    };
    let cards: Vec<String> = scene(&h).0.cards().iter().map(|c| c.card.title.text().into_owned()).collect();
    let other = cards.into_iter().find(beside).expect("a card beside the chooser");
    let at = card_on_screen(&h, &other).center();
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        h.run();
    }
    assert!(!choosing(&h), "a press outside closes it");
    assert_eq!(now(&h), before, "{other} not selected");
}

/// 399-I, in light and dark (Decision 23): a diagram that stops showing the source while the
/// chooser is open goes from its rows, and the chooser says why, never another diagram in its
/// place, though Shared details, the one left, would open alone. While the result updates after
/// that change (399-F), the rows are off and the chooser says so, so nothing is picked from a
/// result the window no longer shows; once it publishes, Shared details picked opens. Integration
/// detail stops showing Shared's Order.
#[test]
fn a_diagram_that_no_longer_shows_the_source_goes_from_the_choices() {
    const DROPPED: &str = "A diagram no longer shows this source and is no longer offered.";
    let refusal = format!("{CHOOSER}.refusal");
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, [(details, _), (integration, node)], order) = several_show(theme);
        open_source(&mut h, order);
        let tabs = h.state().canvas.tabs.clone();
        // From here UML's own resolver, held until told to answer.
        let held = Arc::new(AtomicU8::new(1));
        let told = Arc::clone(&held);
        uml_of_mut(h.state_mut()).effective = Worker::new(move |job, cancel| {
            let started = std::time::Instant::now();
            while told.load(Ordering::SeqCst) == 1 && !cancel.load(Ordering::Relaxed) && started.elapsed() < std::time::Duration::from_secs(60) {
                std::thread::yield_now();
            }
            resolve_frozen(&archforge_notations::NOTATIONS, job, cancel)
        });
        archforge_ui_egui::testing::run(h.state_mut(), "diagram.unplace", json!({ "nodes": [node.to_string()] })).unwrap();
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating, {:?}", reading(&h));
        assert!(!ids(&h).contains(&choice_row(integration)), "{theme:?}: Integration detail offered no more");
        assert_eq!(kind_of(&h, &choice_row(details)), "menu-item", "{theme:?}: Shared details still offered");
        assert_eq!((h.state().canvas.active, &h.state().canvas.tabs), (Some(sales_d), &tabs), "{theme:?}: nothing opens in its place");
        let said = painted(&h);
        assert!(said.iter().any(|t| t == DROPPED), "{theme:?}: says why");
        assert!(!said.iter().any(|t| t == "No suitable diagram is already open."), "{theme:?}");
        assert!(said.iter().any(|t| t == "This result is updating. Choose a diagram once it shows."), "{theme:?}: {said:?}");
        assert_eq!(kind_of(&h, &refusal), "text", "{theme:?}: rows off while it updates");
        let at = rect_of(&h, &choice_row(details)).center();
        click(&mut h, at);
        assert_eq!((h.state().canvas.active, &h.state().canvas.tabs), (Some(sales_d), &tabs), "{theme:?}: an off row picks nothing");
        assert!(choosing(&h), "{theme:?}: still open");
        held.store(0, Ordering::SeqCst);
        answered(&mut h);
        assert!(!ids(&h).contains(&refusal) && painted(&h).iter().any(|t| t == DROPPED), "{theme:?}: on again, still saying why");
        let at = rect_of(&h, &choice_row(details)).center();
        click(&mut h, at);
        h.run();
        assert_eq!(h.state().canvas.active, Some(details), "{theme:?}: picked once it publishes, it opens");
        assert_eq!(selection(&h), vec![order], "{theme:?}");
    }
}

/// 399-I: with no diagram left that shows the source, the chooser closes and the source goes where
/// the rule sends it without a choice: after a change, nowhere, the result updating first, which the
/// canvas says. Neither Shared details nor Integration detail shows Shared's Order any more.
#[test]
fn with_no_diagram_left_the_chooser_closes_and_the_result_updates_first() {
    let (mut h, sales_d, [(_, first), (_, second)], order) = several_show(ThemeKind::Light);
    open_source(&mut h, order);
    let (tabs, kept) = (h.state().canvas.tabs.clone(), selection(&h));
    archforge_ui_egui::testing::run(h.state_mut(), "diagram.unplace", json!({ "nodes": [first.to_string(), second.to_string()] })).unwrap();
    h.run();
    assert!(!choosing(&h), "closed");
    assert_eq!((h.state().canvas.active, &h.state().canvas.tabs, selection(&h)), (Some(sales_d), &tabs, kept), "nothing opens or is selected");
    let said = "This result was worked out before the latest change. It is updating; open the source again once it shows.";
    assert_eq!(h.state().canvas.notice.as_deref(), Some(said));
}

/// 399-H, in light and dark (Decision 23, "Originating tab"): a source only the tab's own diagram
/// shows is selected in Models and Properties, and Leave Effective contents is offered under the
/// band, which shows it there: Sales's Order, on Sales's diagram alone. The scene, moved up to just
/// under the band, moves down from under the offer, none of it hidden there (399-L). Leaving shows Sales's Order selected, its card
/// brought to the canvas's centre; neither makes an undo step.
#[test]
fn a_source_only_this_diagram_shows_offers_to_leave_effective_contents() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d) = whole_package(theme);
        let order = class_in(&h, "Sales", "Order");
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        // The scene moved up to just under the band, where the offer will show.
        let band = [STATUS, SCOPE, VERIFICATION].map(|id| rect_of(&h, id).bottom()).into_iter().fold(f32::MIN, f32::max);
        let top = scene(&h).0.cards().iter().map(|c| card_on_screen(&h, &c.card.title.text()).top()).fold(f32::INFINITY, f32::min);
        let (pan, zoom) = view(&h);
        set_view(&mut h, (pan - egui::vec2(0.0, top - (band + 50.0)), zoom));
        let (tabs, before) = (h.state().canvas.tabs.clone(), history_now(&h));
        open_source(&mut h, order);
        h.run();
        assert_eq!((h.state().canvas.active, &h.state().canvas.tabs), (Some(sales_d), &tabs), "{theme:?}: the tab is never a destination");
        assert_eq!(selection(&h), vec![order], "{theme:?}");
        assert_eq!(h.state().state.explorer, archforge_shell_api::state::Explorer::Models, "{theme:?}");
        assert_eq!(kind_of(&h, LEAVE), "button", "{theme:?}: Leave Effective contents offered");
        assert!(painted(&h).contains(&"Only this diagram shows this source, so it is shown in Models and Properties.".to_string()), "{theme:?}");
        // 399-L: the scene moved down from under the offer, its cards and what they say clear of it.
        let offer = rect_of(&h, "workspace.canvas.effective.leave.said").union(rect_of(&h, LEAVE)).expand(12.0);
        let canvas = rect_of(&h, "workspace.canvas");
        for card in scene(&h).0.cards() {
            let at = card_on_screen(&h, &card.card.title.text());
            assert!(!at.intersects(offer), "{theme:?}: {} under the offer: {at:?} {offer:?}", card.card.title.text());
        }
        let under: Vec<_> =
            text_boxes(&h).into_iter().filter(|(_, r)| canvas.contains_rect(*r) && r.intersects(offer) && !offer.contains_rect(*r)).collect();
        assert!(under.is_empty(), "{theme:?}: nothing of the scene under the offer: {under:?}");
        let at = rect_of(&h, LEAVE).center();
        click(&mut h, at);
        h.run();
        h.run();
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!(selection(&h), vec![order], "{theme:?}: Sales's Order selected");
        assert!(centred(&h, order), "{theme:?}: its card brought to the centre");
        assert!(!ids(&h).contains(&LEAVE.to_string()), "{theme:?}: the offer goes");
        assert_eq!(history_now(&h), before, "{theme:?}");
    }
}

/// AR-892 with AR-893, in light and dark: a scene moved up to just under the band moves down from
/// under the Leave offer and never shrinks below 100 %, and no card or what it says lies under the
/// offer. The whole package at 1440 × 1000 fits between the offer and the toolbar at 100 %, its rows
/// wrapped again to the narrower canvas Models leaves as opening the source unfolds it: every card
/// stays in view and nothing reaches the toolbar, and zoomed in to 125 % it shrinks only as far as
/// its rows, as the canvas shows them, need. Sales's Order holding thirty more attributes does not
/// fit there at 100 %, at 1440 × 900 nor at 1024 × 768, where Models unfolds beside Properties and
/// so narrows the canvas under a band that wraps taller: the scene shows from its top left, just
/// under the offer, and the rest is a pan away.
#[test]
fn a_scene_moved_from_under_the_leave_offer_stays_clear_of_it_at_100_percent() {
    let cases = [
        (egui::vec2(1440.0, 1000.0), 0, 1.0),
        (egui::vec2(1440.0, 1000.0), 0, 1.25),
        (egui::vec2(1440.0, 900.0), 30, 1.0),
        (egui::vec2(1024.0, 768.0), 30, 1.0),
    ];
    for (size, more, zoomed) in cases {
        for theme in [ThemeKind::Light, ThemeKind::Dark] {
            let (mut h, _) = whole_package(theme);
            let order = class_in(&h, "Sales", "Order");
            for i in 1..=more {
                made(&mut h, "uml.attribute.add", json!({ "class": order.to_string(), "name": format!("line{i}"), "type": "String" }));
            }
            h.run();
            sized(&mut h, size, true);
            inspecting(&mut h);
            let case = format!("{size:?} {more} more at {zoomed} {theme:?}");
            // Order picked by its header, which shows at 100 % where its middle may lie under the
            // toolbar.
            let head = card_on_screen(&h, "Order");
            click(&mut h, egui::pos2(head.center().x, head.top() + 20.0));
            assert_eq!(scene(&h).1, Some(card_key(&h, "Order").0), "{case}: Order selected");
            let pan = view(&h).0;
            set_view(&mut h, (pan, zoomed));
            let band = [STATUS, SCOPE, VERIFICATION].map(|id| rect_of(&h, id).bottom()).into_iter().fold(f32::MIN, f32::max);
            let top = scene(&h).0.cards().iter().map(|c| card_on_screen(&h, &c.card.title.text()).top()).fold(f32::INFINITY, f32::min);
            set_view(&mut h, (pan - egui::vec2(0.0, top - (band + 50.0)), zoomed));
            open_source(&mut h, order);
            h.run();
            assert_eq!(kind_of(&h, LEAVE), "button", "{case}: Leave Effective contents offered");
            let found = ids(&h);
            assert!(found.iter().any(|i| i == "workspace.explorer.filter"), "{case}: Models shows");
            assert!(found.iter().any(|i| i == "workspace.panel.collapse"), "{case}: Properties shows beside it");
            let zoom = view(&h).1;
            assert!(zoom >= 1.0 && zoom <= zoomed, "{case}: never below 100 %, nor zoomed in: {zoom}");
            let offer = rect_of(&h, "workspace.canvas.effective.leave.said").union(rect_of(&h, LEAVE)).expand(12.0);
            let (canvas, toolbar) = (rect_of(&h, "workspace.canvas"), toolbar(&h, theme));
            let cards: Vec<_> =
                scene(&h).0.cards().iter().map(|c| (c.card.title.text().into_owned(), card_on_screen(&h, &c.card.title.text()))).collect();
            for (name, at) in &cards {
                assert!(!at.intersects(offer), "{case}: {name} under the offer: {at:?} {offer:?}");
            }
            let texts: Vec<_> = text_boxes(&h).into_iter().filter(|(_, r)| canvas.contains_rect(*r) && !offer.contains_rect(*r)).collect();
            let under: Vec<_> = texts.iter().filter(|(_, r)| r.intersects(offer)).collect();
            assert!(under.is_empty(), "{case}: nothing of the scene under the offer: {under:?}");
            let whole = cards.iter().map(|(_, at)| *at).reduce(egui::Rect::union).expect("cards drawn");
            if more == 0 {
                for (name, at) in &cards {
                    assert!(canvas.contains_rect(*at), "{case}: {name} in view: {at:?} {canvas:?}");
                    assert!(at.bottom() < toolbar.top(), "{case}: {name} reaches the toolbar: {at:?} {toolbar:?}");
                }
                let low: Vec<_> = texts.iter().filter(|(_, r)| r.bottom() > toolbar.top()).collect();
                assert!(low.is_empty(), "{case}: nothing of the scene under the toolbar: {low:?}");
                if zoomed > 1.0 {
                    assert!(zoom > 1.0 && zoom < zoomed, "{case}: shrunk only as far as its rows need: {zoom}");
                }
            } else {
                assert!(whole.height() > toolbar.top() - offer.bottom(), "{case}: taller at 100 % than the room: {whole:?} {offer:?} {toolbar:?}");
                assert!(
                    whole.top() > offer.bottom() && whole.top() < offer.bottom() + 60.0,
                    "{case}: its top just under the offer: {whole:?} {offer:?}"
                );
                assert!(canvas.contains(whole.left_top()), "{case}: its top left in view: {whole:?} {canvas:?}");
            }
        }
    }
}

/// The canvas toolbar's pill as painted in `theme`: the smallest rectangle on the theme's surface
/// around its Select tool that is wider than a few tools.
fn toolbar(h: &Harness<'static, Shell>, theme: ThemeKind) -> egui::Rect {
    let (select, surface) = (rect_of(h, "workspace.tools.select"), archforge_ui_egui::ux::palette(theme == ThemeKind::Dark).surface.into());
    let pills = rect_shapes(h).into_iter().filter(|(r, fill, _)| *fill == surface && r.contains_rect(select) && r.width() > 4.0 * select.width());
    pills.map(|(r, _, _)| r).min_by(|a, b| a.area().total_cmp(&b.area())).expect("the toolbar painted")
}

/// 399-H with 399-F: a source removed since the result was read goes nowhere and selects nothing:
/// the result updates first. Shared's Order, on Shared's diagram, is removed while Sales's tab shows
/// the result that lists it; the tab asks for the result again in the next frame, before Properties
/// draws, so nothing is selected in it while it updates and no Open editable source is offered: no
/// tab opens and the selection stays as it was. The result read anew no longer lists it.
#[test]
fn a_source_removed_since_goes_nowhere_and_the_result_updates() {
    let (mut h, sales_d, _, order) = shared_placed(ThemeKind::Light);
    inspecting(&mut h);
    pick_card(&mut h, "Order");
    let (old, _) = scene(&h);
    let open = format!("{SOURCE}.{order}.open");
    assert!(ids(&h).contains(&open), "offered while the result shows");
    let tabs = h.state().canvas.tabs.clone();
    let (gate, _) = gated(&mut h, true);
    archforge_ui_egui::testing::run(h.state_mut(), "element.remove", json!({ "ids": [order.to_string()] })).unwrap();
    let kept = selection(&h);
    h.run();
    assert!(matches!(reading(&h), Standing::Updating { last: Some(ref s) } if Arc::ptr_eq(s, &old)), "updating over the result read before");
    assert!(!ids(&h).contains(&open), "nothing selected while it updates, so the source is offered no more");
    assert_eq!((h.state().canvas.active, &h.state().canvas.tabs), (Some(sales_d), &tabs), "no tab opens");
    assert_eq!(selection(&h), kept, "nothing else selected");
    gate.store(true, Ordering::SeqCst);
    until(
        &mut h,
        "the result read anew",
        |h| matches!(reading(h), Standing::Published { drawing: Drawing::Scene(ref s), .. } if !Arc::ptr_eq(s, &old)),
    );
    pick_card(&mut h, "Order");
    assert!(inspected(&h, 1).sources.sources.iter().all(|s| s.id != order), "the result read anew no longer lists it");
}

/// 399-H with 399-F (Decision 22): an edit on the tab an editable source was opened on changes the
/// revision, so Return to Effective contents finds Sales's tab asking for its result again. It
/// shows updating over the result read before, then the result the edit made, at the pan and zoom
/// it was left with and never fitted into view again, the result selected there its counterpart.
#[test]
fn return_after_an_edit_on_the_source_updates_at_the_view_left() {
    let (mut h, sales_d, shared_d, order) = shared_placed(ThemeKind::Light);
    inspecting(&mut h);
    let result = pick_card(&mut h, "Order");
    let left = (egui::vec2(37.0, -21.0), 0.8);
    set_view(&mut h, left);
    let (old, _) = scene(&h);
    let (gate, _) = gated(&mut h, true);
    open_source(&mut h, order);
    assert_eq!(h.state().canvas.active, Some(shared_d), "on Shared's diagram");
    made(&mut h, "uml.attribute.add", json!({ "class": order.to_string(), "name": "placedAt", "type": "String" }));
    h.run();
    let at = rect_of(&h, RETURN).center();
    click(&mut h, at);
    h.run();
    assert_eq!(h.state().canvas.active, Some(sales_d), "back on Sales's tab");
    assert!(matches!(reading(&h), Standing::Updating { last: Some(ref s) } if Arc::ptr_eq(s, &old)), "updating: {:?}", reading(&h));
    let counts = uml_of(h.state()).effective.counts();
    assert_eq!(counts.queued + counts.running, 1, "asked again, at the revision the edit made");
    assert_eq!(view(&h), left, "as it was left while it updates");
    gate.store(true, Ordering::SeqCst);
    until(
        &mut h,
        "the result the edit made",
        |h| matches!(reading(h), Standing::Published { drawing: Drawing::Scene(ref s), .. } if !Arc::ptr_eq(s, &old)),
    );
    h.run();
    let fit = match &h.state().canvas.effective[&sales_d].showing {
        Showing::Effective { fit, .. } => *fit,
        Showing::Authored { .. } => panic!("left"),
    };
    assert_eq!((view(&h), fit), (left, Fit::Kept), "the view as it was left, never fitted again");
    assert_eq!(scene(&h).1, Some(result), "the result selected follows its counterpart");
}

/// Draws frames until `done` holds, UML's worker answering on its own thread; panics, saying
/// `what` never came, after ten seconds.
fn until(h: &mut Harness<'static, Shell>, what: &str, done: impl Fn(&Harness<'static, Shell>) -> bool) {
    for _ in 0..2000 {
        h.run();
        if done(h) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("{what} never came");
}

/// Draws frames until UML's worker has picked up the request pending, so it runs to its end: one
/// still waiting is dropped, never run, once another replaces it or its tab lets it go.
fn picked_up(h: &mut Harness<'static, Shell>) {
    until(h, "the worker picking up the request", |h| {
        let counts = uml_of(h.state()).effective.counts();
        counts.running == 1 && counts.queued == 0
    });
}

/// The request the active tab holds.
fn request_held(h: &Harness<'static, Shell>) -> u64 {
    let tab = h.state().canvas.active.unwrap();
    match h.state().canvas.effective[&tab].showing {
        Showing::Effective { request: Some(request), .. } => request,
        ref other => panic!("no request held: {other:?}"),
    }
}

/// The result the active tab holds while no scene published shows, for the next to select.
fn held(h: &Harness<'static, Shell>) -> Option<Key> {
    let tab = h.state().canvas.active.unwrap();
    match &h.state().canvas.effective[&tab].showing {
        Showing::Effective { held, .. } => held.clone(),
        Showing::Authored { .. } => panic!("the tab shows the authored diagram"),
    }
}

/// 399-F ("Background calculation"): an edit while a request is pending supersedes it and the tab
/// stays updating, never failed: no Try again, and a request asked again at the revision shown.
/// Once that answers, its result shows, with the edit in it.
#[test]
fn an_edit_while_a_request_is_pending_stays_updating_until_the_current_result() {
    let (mut h, _, _, _) = sales_open(ThemeKind::Light);
    let (gate, _) = gated(&mut h, true);
    toggle(&mut h);
    let first = request_held(&h);
    let invoice = named(&h, archforge_uml::CLASS, "Invoice");
    archforge_ui_egui::testing::run(h.state_mut(), "uml.class.rename", json!({ "class": invoice.to_string(), "name": "Bill" })).unwrap();
    h.run();
    assert!(matches!(reading(&h), Standing::Updating { .. }), "still updating, not failed: {:?}", reading(&h));
    assert_eq!(said(&h), vec![REFRESHING], "no Try again");
    let second = request_held(&h);
    let pending = uml_of(h.state()).effective.pending(Requester::View).map(|(n, c)| (n, c.inspected.clone()));
    assert_eq!(pending, Some((second, shown_now(&h))), "asked again at the revision shown");
    assert_ne!(second, first, "a request of its own");
    gate.store(true, Ordering::SeqCst);
    answered(&mut h);
    assert!(matches!(reading(&h), Standing::Published { drawing: Drawing::Scene(_), .. }), "published");
    assert!(h.query_by_label("Class · Bill · Local").is_some(), "with the edit in it");
}

/// 399-F ("Background calculation": two requests finish out of order): the result of a request
/// asked before an edit, which answers after the request for the edit was asked, never shows. Each
/// scene published has Address, added by the edit, and both requests answered, the earlier first.
#[test]
fn a_result_for_an_earlier_revision_never_shows_once_a_later_one_is_asked() {
    let (mut h, sales, _, _) = sales_open(ThemeKind::Light);
    let (gate, answered_at) = gated(&mut h, false);
    toggle(&mut h);
    picked_up(&mut h);
    let earlier = shown_now(&h);
    archforge_ui_egui::testing::run(h.state_mut(), "uml.class.add", json!({ "package": sales.to_string(), "name": "Address" })).unwrap();
    h.run();
    let later = shown_now(&h);
    assert!(matches!(reading(&h), Standing::Updating { .. }), "updating");
    gate.store(true, Ordering::SeqCst);
    let mut shown = Vec::new();
    for _ in 0..2000 {
        h.run();
        let now = reading(&h);
        if let Standing::Published { drawing: Drawing::Scene(scene), .. } = &now {
            shown.push(scene.cards().iter().map(|c| c.card.title.text().into_owned()).collect::<Vec<_>>());
        }
        if !matches!(now, Standing::Updating { .. }) && answered_at.lock().unwrap().len() == 2 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!shown.is_empty() && shown.iter().all(|cards| cards.iter().any(|c| c == "Address")), "only the later result shown: {shown:?}");
    assert_eq!(*answered_at.lock().unwrap(), vec![earlier, later], "the earlier answered too, after the later was asked");
}

/// 399-F (399-B's Undo, Decision 7), in light and dark: what Effective contents show after an Undo
/// is the revision it left. Order renamed Purchase while they show draws Purchase; Undo draws Order
/// again, from a result asked at the revision shown after the Undo; Redo draws Purchase.
#[test]
fn after_an_undo_effective_contents_show_the_revision_it_left() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, [card, _]) = sales_open(theme);
        let (order, _) = shown_by(&h, card);
        toggle(&mut h);
        answered(&mut h);
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.rename", json!({ "class": order.to_string(), "name": "Purchase" })).unwrap();
        until(&mut h, "Purchase", |h| h.query_by_label("Class · Purchase · Local").is_some());
        let canvas = rect_of(&h, "workspace.canvas");
        click(&mut h, egui::pos2(canvas.left() + 24.0, canvas.bottom() - 120.0));
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND);
        assert_eq!(shown_by(&h, card).1, "Order", "{theme:?}: undone");
        until(&mut h, "Order after the Undo", |h| h.query_by_label("Class · Order · Local").is_some());
        let asked = uml_of(h.state()).effective.context(request_held(&h)).map(|c| c.inspected.clone());
        assert_eq!(asked, Some(shown_now(&h)), "{theme:?}: asked at the revision the Undo left");
        assert!(h.query_by_label("Class · Purchase · Local").is_none(), "{theme:?}: Purchase no more");
        key(&mut h, egui::Key::Z, egui::Modifiers::COMMAND | egui::Modifiers::SHIFT);
        until(&mut h, "Purchase after the Redo", |h| h.query_by_label("Class · Purchase · Local").is_some());
    }
}

/// 399-F, in light and dark (Decision 13): the result selected is held while the tab updates,
/// apart from the scene, selected nowhere, and the next result keeps it only by its counterpart
/// there. Invoice selected, then renamed Bill, stays selected as Bill, said selected, with nothing
/// said; Bill removed leaves nothing selected, and the canvas says the selected result changed.
#[test]
fn the_selection_follows_its_counterpart_or_the_canvas_says_it_changed() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, _) = sales_open(theme);
        let (gate, _) = gated(&mut h, true);
        gate.store(true, Ordering::SeqCst);
        toggle(&mut h);
        fitted(&mut h);
        let (invoice, _) = card_key(&h, "Invoice");
        let at = card_on_screen(&h, "Invoice").center();
        click(&mut h, at);
        assert_eq!((scene(&h).1.as_ref(), held(&h)), (Some(&invoice), None), "{theme:?}: selected in the scene published");
        gate.store(false, Ordering::SeqCst);
        let class = named(&h, archforge_uml::CLASS, "Invoice");
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.rename", json!({ "class": class.to_string(), "name": "Bill" })).unwrap();
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating, {:?}", reading(&h));
        assert_eq!((selected(&h), held(&h)), (None, Some(invoice.clone())), "{theme:?}: held, selected in no scene");
        gate.store(true, Ordering::SeqCst);
        answered(&mut h);
        assert_eq!((scene(&h).1.as_ref(), held(&h)), (Some(&invoice), None), "{theme:?}: kept by its counterpart");
        assert!(said_selected(&h, "Class · Bill · Local"), "{theme:?}: said selected under its new name");
        assert_eq!(h.state().canvas.notice, None, "{theme:?}: nothing said");
        archforge_ui_egui::testing::run(h.state_mut(), "element.remove", json!({ "ids": [class.to_string()] })).unwrap();
        let texts = answered(&mut h);
        assert!(h.query_by_label("Class · Bill · Local").is_none(), "{theme:?}: Bill gone");
        assert_eq!((scene(&h).1, held(&h)), (None, None), "{theme:?}: no counterpart, nothing selected or held");
        assert_eq!(h.state().canvas.notice.as_deref(), Some("The selected result changed."), "{theme:?}");
        assert!(texts.iter().any(|t| t == "The selected result changed."), "{theme:?}: said in {texts:?}");
    }
}

/// 399-F, in light and dark: the keyboard's stop on a result is its key, so the focus stays on a
/// result that outlasts a change. Money reached by Tab keeps the focus once Address, added to
/// Sales, has moved Money's place in the drawing order and the next result is published, and is
/// the same stop to a screen reader; Tab then moves on from Money in the new order. Escape then
/// lets the focus go, and in the same scene it stays let go: only a scene published since gives it
/// back.
#[test]
fn the_keyboard_focus_stays_on_a_result_that_outlasts_a_change() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        let (gate, _) = gated(&mut h, true);
        gate.store(true, Ordering::SeqCst);
        toggle(&mut h);
        fitted(&mut h);
        let (money, place) = card_key(&h, "Money");
        let mut tabs = 0;
        while scene(&h).1.as_ref() != Some(&money) {
            key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
            tabs += 1;
            assert!(tabs < 400, "{theme:?}: Tab never reached Money");
        }
        let money_said = "Class · Money · Imported";
        assert!(h.get_by_label(money_said).is_focused(), "{theme:?}: focused");
        let stop = h.get_by_label(money_said).accesskit_node().id();
        gate.store(false, Ordering::SeqCst);
        // Address is added and the selection it makes let go, so nothing selected since takes the
        // result's place (399-D).
        let sales = named(&h, archforge_uml::PACKAGE, "Sales");
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute("uml.class.add", &json!({ "package": sales.to_string(), "name": "Address" })).unwrap();
        s.execute("view.select", &json!({ "ids": [] })).unwrap();
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { .. }), "{theme:?}: updating");
        gate.store(true, Ordering::SeqCst);
        answered(&mut h);
        let (again, moved) = card_key(&h, "Money");
        assert_eq!((again, moved == place), (money.clone(), false), "{theme:?}: Money's place moved");
        assert_eq!(scene(&h).1.as_ref(), Some(&money), "{theme:?}: still selected");
        assert!(h.get_by_label(money_said).is_focused(), "{theme:?}: still focused");
        assert_eq!(h.get_by_label(money_said).accesskit_node().id(), stop, "{theme:?}: the same stop for a screen reader");
        let (now, _) = scene(&h);
        let keys: Vec<Key> = now.cards().into_iter().map(|c| c.key).chain(now.lines().into_iter().map(|l| l.key)).collect();
        let at = keys.iter().position(|k| *k == money).unwrap();
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        assert_eq!(scene(&h).1.as_ref(), Some(&keys[at + 1]), "{theme:?}: Tab moves on from Money");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        for _ in 0..5 {
            h.run();
        }
        assert!(stops_said(&h).iter().all(|s| !s.2), "{theme:?}: Escape lets the focus go, and it stays let go");
    }
}

/// 399-C2 with 399-F: the keyboard's stops are a tab's own. Sales detail, a second diagram of Sales,
/// shows Sales's Effective contents with nothing selected; on Sales's own tab Tab reaches the first
/// result and Down the next, Invoice, which a screen reader is told is selected in that very frame;
/// Sales detail then shown with no click, as finding it or the Diagrams panel's keyboard opens it
/// (`canvas::open`), has nothing in focus and nothing selected, as the user left it.
#[test]
fn the_keyboard_focus_never_carries_into_another_tab() {
    let theme = ThemeKind::Light;
    let (mut h, sales_d) = invoice_is_a_document(theme);
    let sales = named(&h, archforge_uml::PACKAGE, "Sales");
    let detail =
        made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales detail" }));
    archforge_ui_egui::canvas::open(h.state_mut(), detail);
    h.run();
    toggle(&mut h);
    fitted(&mut h);
    assert_eq!(selected(&h), None, "nothing selected on Sales detail");
    archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
    h.run();
    toggle(&mut h);
    fitted(&mut h);
    let results = results_in_turn(&h);
    assert!(results[1].1.contains("Invoice"), "Invoice the second stop: {results:?}");
    tab_into_the_scene(&mut h, theme);
    focused_and_selected(&h, &results, 0, "the first result in focus");
    // The press alone, one frame: Invoice is said selected in the frame it is picked.
    h.key_down(egui::Key::ArrowDown);
    h.step();
    let said: Vec<(bool, bool)> = stops_said(&h).into_iter().map(|(_, selected, focused)| (selected, focused)).collect();
    let want: Vec<(bool, bool)> = (0..results.len()).map(|i| (i == 1, i == 1)).collect();
    assert_eq!(said, want, "Invoice in focus, and said selected in the frame it is picked");
    h.key_up(egui::Key::ArrowDown);
    h.run();
    focused_and_selected(&h, &results, 1, "Invoice in focus on Sales");
    archforge_ui_egui::canvas::open(h.state_mut(), detail);
    for _ in 0..5 {
        h.run();
    }
    assert_eq!(h.state().canvas.active, Some(detail), "Sales detail shown");
    assert!(effective(&h, detail), "with its Effective contents");
    assert_eq!(selected(&h), None, "nothing selected on Sales detail");
    assert!(stops_said(&h).iter().all(|s| !s.1 && !s.2), "no stop in focus or said selected: {:?}", stops_said(&h));
}

/// Sales's tab showing its Effective contents with the keyboard on Order's card, then Invoice
/// renamed Bill, so the tab updates on a request held until the gate opens, its job heeding no
/// cancel, so it answers late whatever happens meanwhile. Gives the harness, Sales's diagram, the
/// gate and the revisions the jobs answered at.
fn updating_with_the_keyboard_on_order() -> (Harness<'static, Shell>, Uuid, Arc<AtomicBool>, Arc<Mutex<Vec<Inspected>>>) {
    let (mut h, _, sales_d, _) = sales_open(ThemeKind::Light);
    let (gate, answered_at) = gated(&mut h, false);
    gate.store(true, Ordering::SeqCst);
    toggle(&mut h);
    fitted(&mut h);
    let (order, _) = card_key(&h, "Order");
    let mut tabs = 0;
    while scene(&h).1.as_ref() != Some(&order) {
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
        tabs += 1;
        assert!(tabs < 400, "Tab never reached Order");
    }
    assert!(h.get_by_label("Class · Order · Local").is_focused(), "focused");
    gate.store(false, Ordering::SeqCst);
    let invoice = named(&h, archforge_uml::CLASS, "Invoice");
    archforge_ui_egui::testing::run(h.state_mut(), "uml.class.rename", json!({ "class": invoice.to_string(), "name": "Bill" })).unwrap();
    h.run();
    assert!(matches!(reading(&h), Standing::Updating { .. }), "updating");
    picked_up(&mut h);
    (h, sales_d, gate, answered_at)
}

/// 399-F ("Background calculation"), Decision 7: a result that comes once its tab left Effective
/// contents, once the tab closed or once its project closed opens nothing and takes no focus. Left:
/// the tab stays on the authored diagram, the tabs, the one shown and the focus as they were, and
/// entering again selects nothing and leaves the focus where it was. Closed: no tab comes back.
/// The project closed: nothing opens.
#[test]
fn a_result_that_comes_after_its_tab_left_or_closed_or_its_project_closed_opens_nothing() {
    let focused = |h: &Harness<'static, Shell>| h.ctx.memory(|m| m.focused());
    let strip = |h: &Harness<'static, Shell>| (h.state().canvas.tabs.clone(), h.state().canvas.active, focused(h));
    let late = |h: &mut Harness<'static, Shell>, gate: &AtomicBool, answered_at: &Mutex<Vec<Inspected>>| {
        gate.store(true, Ordering::SeqCst);
        until(h, "the late result", |_| answered_at.lock().unwrap().len() == 2);
        rest(h);
    };
    {
        let (mut h, sales_d, gate, answered_at) = updating_with_the_keyboard_on_order();
        toggle(&mut h);
        let before = strip(&h);
        late(&mut h, &gate, &answered_at);
        assert!(!effective(&h, sales_d), "left: still the authored diagram");
        assert_eq!(strip(&h), before, "left: the tabs, the one shown and the focus as they were");
        toggle(&mut h);
        answered(&mut h);
        assert_eq!((scene(&h).1, focused(&h)), (None, before.2), "entered again: nothing selected, the focus not taken");
    }
    {
        let (mut h, sales_d, gate, answered_at) = updating_with_the_keyboard_on_order();
        let first = named(&h, archforge_diagram::DIAGRAM, "First");
        archforge_ui_egui::canvas::open(h.state_mut(), first);
        archforge_ui_egui::canvas::open(h.state_mut(), sales_d);
        h.run();
        archforge_ui_egui::canvas::close_tab(h.state_mut(), sales_d);
        h.run();
        let before = strip(&h);
        assert_eq!((before.0.clone(), before.1), (vec![first], Some(first)), "closed");
        late(&mut h, &gate, &answered_at);
        assert_eq!(strip(&h), before, "closed: no tab back, the focus as it was");
        assert!(!h.state().canvas.effective.contains_key(&sales_d), "closed: nothing kept for it");
    }
    {
        let (mut h, _, gate, answered_at) = updating_with_the_keyboard_on_order();
        let host = Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        h.state_mut().session.as_mut().unwrap().mark_saved().unwrap();
        h.run();
        h.state_mut().close_project();
        h.run();
        host.closings.lock().unwrap().remove(0).send(Ok(())).unwrap();
        h.run();
        assert!(h.state().session.is_none(), "the project closed");
        let before = (h.state().active, focused(&h));
        late(&mut h, &gate, &answered_at);
        assert_eq!((h.state().session.is_none(), h.state().active, focused(&h)), (true, before.0, before.1), "the project closed: nothing opens");
    }
}

/// 399-F (Q9, after 399-A): a tab put in a deleted default's place cancels the request of the tab
/// it replaces as a tab closing does, there and then. Sales's own diagram, showing its Effective
/// contents while they update, deleted with Sales detail as its replacement: Sales detail takes
/// Sales's tab and Sales's request is cancelled, not left to lapse once the revision moved on.
#[test]
fn a_default_deleted_for_its_replacement_cancels_its_tabs_request() {
    let (mut h, sales, sales_d, _) = sales_open(ThemeKind::Light);
    let detail =
        made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales detail" }));
    gated(&mut h, true);
    toggle(&mut h);
    let request = request_held(&h);
    archforge_ui_egui::diagram_delete::open(h.state_mut(), sales_d);
    h.run();
    for part in ["replacement", "replacement.0", "confirm"] {
        let at = rect_of(&h, &format!("workspace.diagrams.delete.default.{part}")).center();
        click(&mut h, at);
    }
    assert_eq!((h.state().canvas.tabs.clone(), h.state().canvas.active), (vec![detail], Some(detail)), "Sales detail in Sales's place");
    let progress = uml_of(h.state()).effective.progress(request);
    assert!(matches!(progress, Progress::Failed(Failure::Cancelled)), "its request cancelled, not {progress:?}");
}

/// 399-F: a project parked while its tab updates calls off the request, and showing the project
/// again asks again rather than say the calculation stopped. Home shown while Sales's tab updates,
/// then Sales's project again: the tab still updates, with no Try again, on a request of its own,
/// and publishes once that answers.
#[test]
fn a_project_shown_again_asks_again_for_what_its_tab_was_updating() {
    let (mut h, _, sales_d, _) = sales_open(ThemeKind::Light);
    let (gate, _) = gated(&mut h, true);
    toggle(&mut h);
    let first = request_held(&h);
    h.state_mut().go_home();
    h.run();
    assert!(h.state().session.is_none(), "parked");
    h.state_mut().activate(0);
    h.run();
    assert!(effective(&h, sales_d), "Sales's tab shows Effective contents still");
    assert!(matches!(reading(&h), Standing::Updating { .. }), "updating, not stopped: {:?}", reading(&h));
    assert_eq!(said(&h), vec![REFRESHING], "no Try again");
    assert_ne!(request_held(&h), first, "asked again");
    gate.store(true, Ordering::SeqCst);
    answered(&mut h);
    assert!(matches!(reading(&h), Standing::Published { drawing: Drawing::Scene(_), .. }), "published: {:?}", reading(&h));
}

/// 399-E1 with 399-F, in light and dark (design E4): while a change updates the tab, the last scene
/// stays drawn at 40 %, its cards' fill and its line alike, and the words that say it is refreshing
/// sit on a panel of their own over it, in the canvas's full surface, so they never read as part
/// of the scene. Words said with no scene under them, as on entering, have no panel. Once the next
/// result is published, its scene is drawn at full strength, with nothing said over it.
#[test]
fn a_change_dims_the_last_scene_under_the_refreshing_words_on_their_panel() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = invoice_is_a_document(theme);
        let palette = archforge_ui_egui::ux::palette(theme == ThemeKind::Dark);
        let (ink, surface) = (egui::Color32::from(palette.text_secondary), egui::Color32::from(palette.surface));
        let panel = |h: &Harness<'static, Shell>| {
            let heading = text_boxes(h).into_iter().find(|(t, _)| t == UPDATING[0]).map(|(_, r)| r).expect("the refreshing words");
            rect_shapes(h).into_iter().any(|(r, fill, _)| fill == surface && r.contains_rect(heading.expand(4.0)))
        };
        let (gate, _) = gated(&mut h, true);
        toggle(&mut h);
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: None }), "{theme:?}: entering, {:?}", reading(&h));
        assert!(!panel(&h), "{theme:?}: no panel with no scene under the words");
        gate.store(true, Ordering::SeqCst);
        fitted(&mut h);
        let invoice = card_on_screen(&h, "Invoice");
        let (_, [_, middle, _]) = line_on_screen(&h);
        gate.store(false, Ordering::SeqCst);
        let sales = named(&h, archforge_uml::PACKAGE, "Sales");
        archforge_ui_egui::testing::run(h.state_mut(), "uml.class.add", json!({ "package": sales.to_string(), "name": "Address" })).unwrap();
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating over the last scene, {:?}", reading(&h));
        let dimmed =
            rect_shapes(&h).iter().any(|(r, fill, _)| *fill == surface.gamma_multiply(0.4) && (r.center() - invoice.center()).length() < 1.0);
        assert!(dimmed, "{theme:?}: Invoice's card at 40 %");
        assert!(stroked_at(&h, middle, Some(ink.gamma_multiply(0.4))).contains(&false), "{theme:?}: the line at 40 %");
        assert!(stroked_at(&h, middle, Some(ink)).is_empty(), "{theme:?}: never at its full ink");
        assert!(panel(&h), "{theme:?}: the words on a panel of their own");
        gate.store(true, Ordering::SeqCst);
        answered(&mut h);
        assert!(said(&h).is_empty() && !painted(&h).iter().any(|t| t == UPDATING[0]), "{theme:?}: nothing said over the result published");
        let invoice = card_on_screen(&h, "Invoice");
        let (_, [_, middle, _]) = line_on_screen(&h);
        let full = rect_shapes(&h).iter().any(|(r, fill, _)| *fill == surface && (r.center() - invoice.center()).length() < 1.0);
        assert!(full, "{theme:?}: Invoice's card at full strength once published");
        assert!(stroked_at(&h, middle, Some(ink)).contains(&false), "{theme:?}: the line at its full ink");
        assert!(stroked_at(&h, middle, Some(ink.gamma_multiply(0.4))).is_empty(), "{theme:?}: and no longer at 40 %");
    }
}

/// 399-F (Fit::Stale), in light and dark: View ▸ Whole diagram taken while a change updates fits the
/// last scene, dimmed, and the next result published is fitted again, unless the view moved
/// meanwhile. Address added to Sales grows the scene: with the view left as the fit made it, the
/// result with Address is fitted as View ▸ Whole diagram fits it afterwards; with the view moved
/// after the fit, it stays where it was moved.
#[test]
fn whole_diagram_while_updating_fits_the_next_result_unless_the_view_moved() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for moved in [false, true] {
            let (mut h, _) = whole_package(theme);
            let (gate, _) = gated(&mut h, true);
            gate.store(true, Ordering::SeqCst);
            toggle(&mut h);
            fitted(&mut h);
            set_view(&mut h, (egui::vec2(-4000.0, -3000.0), 1.0));
            gate.store(false, Ordering::SeqCst);
            let sales = named(&h, archforge_uml::PACKAGE, "Sales");
            for name in ["Address", "Shipment", "Carrier", "Route", "Depot", "Parcel"] {
                archforge_ui_egui::testing::run(h.state_mut(), "uml.class.add", json!({ "package": sales.to_string(), "name": name })).unwrap();
            }
            h.run();
            archforge_ui_egui::actions::run(h.state_mut(), "view.whole");
            h.run();
            h.run();
            let tab = h.state().canvas.active.unwrap();
            let stale = view(&h);
            let fit = |h: &Harness<'static, Shell>| match &h.state().canvas.effective[&tab].showing {
                Showing::Effective { fit, .. } => *fit,
                Showing::Authored { .. } => panic!("left"),
            };
            assert_eq!(fit(&h), Fit::Stale { pan: stale.0, zoom: stale.1 }, "{theme:?}: the last scene fitted while updating");
            let left = (stale.0 + egui::vec2(35.0, -20.0), stale.1);
            if moved {
                set_view(&mut h, left);
            }
            gate.store(true, Ordering::SeqCst);
            answered(&mut h);
            let texts = fitted(&mut h);
            assert_eq!(fit(&h), Fit::Kept, "{theme:?}: settled");
            if moved {
                assert_eq!(view(&h), left, "{theme:?}: the view moved after the fit stays");
            } else {
                assert_ne!(view(&h), stale, "{theme:?}: fitted again to the result published");
                boxed(&texts, "Address");
                let now = view(&h);
                archforge_ui_egui::actions::run(h.state_mut(), "view.whole");
                fitted(&mut h);
                let (pan, zoom) = view(&h);
                assert!((pan - now.0).length() < 0.5 && (zoom - now.1).abs() < 1e-4, "{theme:?}: as View ▸ Whole diagram fits it, {now:?}");
            }
        }
    }
}

/// 399-E2, in light and dark (FigCraft E2): Properties says what each source alone gives a row
/// whose type no rule settles, under that row. Sales merging Shared ([`merging_sales`]), Order
/// selected: under Sales's own Order, `amount` is "Type unresolved" and that source gives no type;
/// under Shared's merged Order, it gives Lib's Money, by the path the result read. `note`, which no
/// source types, is an absent type, said with no alternative. A screen reader hears each
/// alternative after its row.
#[test]
fn properties_says_what_each_source_gives_a_type_no_rule_settles() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = merging_sales(theme, false);
        let root = root_name(&h);
        inspecting(&mut h);
        answered(&mut h);
        pick_card(&mut h, "Order");
        let given = |origin: &str| {
            let sources = inspected(&h, 1).sources.sources;
            sources.into_iter().find(|s| s.origin == origin).unwrap_or_else(|| panic!("{theme:?}: no {origin} source")).contributions
        };
        let amount = |alternative: &str| Contribution { text: "amount : Type unresolved".into(), alternative: Some(alternative.into()) };
        let note = Contribution { text: "note".into(), alternative: None };
        let money = format!("This source gives {root} › Lib › Money");
        assert_eq!(given("Local"), vec![amount("This source gives no type"), note.clone()], "{theme:?}: Sales's own Order");
        assert_eq!(given("Merged"), vec![amount(&money), note], "{theme:?}: Shared's merged Order");
        assert!(painted_in_turn(&h, &["amount : Type unresolved", "This source gives no type", "note"]), "{theme:?}: {:?}", painted(&h));
        assert!(painted_in_turn(&h, &["amount : Type unresolved", &money, "note"]), "{theme:?}: {:?}", painted(&h));
        let label = format!("Merged · {root} › Shared › Order");
        let said = h.get_by_label(&label).accesskit_node().description().map(|d| d.to_string());
        assert_eq!(said, Some(format!("amount : Type unresolved\n{money}\nnote")), "{theme:?}: said whole");
    }
}

/// The attribute named `name` that the class `class` owns.
fn attribute_of(h: &Harness<'static, Shell>, class: Uuid, name: &str) -> Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let class = st.by_uuid(class).unwrap();
    let held = |o: &archforge_mof::Obj| st.container(*o).ok().flatten().is_some_and(|(holder, _)| holder == class);
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PROPERTY) && archforge_core::name_of(st, *o) == name && held(o));
    st.uuid(o.unwrap_or_else(|| panic!("no attribute {name}"))).unwrap()
}

/// 399-E2 with 399-F, in light and dark (Decision 13): what Properties says each source alone gives
/// a type no rule settles is the published result's own, never an earlier one's. Sales merging
/// Shared ([`merging_sales`]) with Cash in Lib too, Order selected: Shared's Order gives `amount`
/// Lib's Money. Shared's `amount` typed Cash instead: while the tab updates over the dimmed last
/// scene, Properties lists no result and says no alternative, and the band says the findings are
/// pending, none of the last result's as current; once the next result publishes, Order, kept by
/// its counterpart, says Shared's Order gives Cash, and Money no more. Sales's own `amount` typed
/// Cash too: a rule settles it, and neither source says anything under `amount : Cash`.
#[test]
fn the_alternatives_properties_shows_follow_the_counterpart_into_the_next_result() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = merging_sales(theme, false);
        let lib = named(&h, archforge_uml::PACKAGE, "Lib");
        let cash = made(&mut h, "uml.data-type.add", json!({ "package": lib.to_string(), "name": "Cash" })).to_string();
        let (gate, _) = gated(&mut h, true);
        gate.store(true, Ordering::SeqCst);
        let root = root_name(&h);
        inspecting(&mut h);
        answered(&mut h);
        let order = pick_card(&mut h, "Order");
        let gives = |ty: &str| format!("This source gives {root} › Lib › {ty}");
        let given = |h: &Harness<'static, Shell>, origin: &str| {
            let sources = inspected(h, 1).sources.sources;
            sources.into_iter().find(|s| s.origin == origin).unwrap_or_else(|| panic!("{theme:?}: no {origin} source")).contributions
        };
        assert!(painted_in_turn(&h, &["amount : Type unresolved", &gives("Money"), "note"]), "{theme:?}: {:?}", painted(&h));
        let (theirs, ours) =
            (attribute_of(&h, class_in(&h, "Shared", "Order"), "amount"), attribute_of(&h, class_in(&h, "Sales", "Order"), "amount"));
        gate.store(false, Ordering::SeqCst);
        archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.set", json!({ "attribute": theirs.to_string(), "type": cash })).unwrap();
        h.run();
        h.run();
        assert!(matches!(reading(&h), Standing::Updating { last: Some(_) }), "{theme:?}: updating, {:?}", reading(&h));
        assert!(painted_has(&h, "Select a result to see its sources."), "{theme:?}: no result listed: {:?}", painted(&h));
        assert!(!painted_has(&h, "This source gives"), "{theme:?}: no alternative while updating: {:?}", painted(&h));
        verified_said(&h, "Refreshing · Findings pending");
        let stale = ["Not fully verified", "Type unresolved for"];
        assert!(!stale.iter().any(|t| painted_has(&h, t)), "{theme:?}: the last result's findings not as current: {:?}", painted(&h));
        gate.store(true, Ordering::SeqCst);
        answered(&mut h);
        assert_eq!(scene(&h).1.as_ref(), Some(&order), "{theme:?}: Order kept by its counterpart");
        let amount = Contribution { text: "amount : Type unresolved".into(), alternative: Some(gives("Cash")) };
        let note = Contribution { text: "note".into(), alternative: None };
        assert_eq!(given(&h, "Merged"), vec![amount, note.clone()], "{theme:?}: Shared's Order gives Cash now");
        assert!(painted_in_turn(&h, &["amount : Type unresolved", &gives("Cash"), "note"]), "{theme:?}: {:?}", painted(&h));
        assert!(!painted_has(&h, &gives("Money")), "{theme:?}: Money no more: {:?}", painted(&h));
        archforge_ui_egui::testing::run(h.state_mut(), "uml.attribute.set", json!({ "attribute": ours.to_string(), "type": cash })).unwrap();
        h.run();
        answered(&mut h);
        assert_eq!(scene(&h).1.as_ref(), Some(&order), "{theme:?}: Order kept again");
        let settled = vec![Contribution { text: "amount : Cash".into(), alternative: None }, note];
        for origin in ["Local", "Merged"] {
            assert_eq!(given(&h, origin), settled, "{theme:?}: {origin}: settled, nothing under it");
        }
        assert!(!painted_has(&h, "This source gives"), "{theme:?}: {:?}", painted(&h));
    }
}

const REVISION: &str = "workspace.canvas.effective.revision";
/// The date the version c1 is picked with, as the version list names it.
const DATE: &str = "7 Nov 12:40";

/// The fixture of [`shared_placed`] kept as the version c1, which then shows, picked as the version
/// of [`DATE`], on Sales's diagram (399-J): gives the harness, Sales's diagram, Shared's diagram and
/// Shared's Order, which the version holds by the same ids.
fn viewing_shared_placed(theme: ThemeKind) -> (Harness<'static, Shell>, Uuid, Uuid, Uuid) {
    let (mut h, sales_d, shared_d, order) = shared_placed(theme);
    let host = Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let rows = rows_now(&h);
    assert!(archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), DATE.into()));
    h.run_steps(3);
    answer_read(&mut h, &host, Ok(rows));
    assert_eq!((h.state().viewing(), h.state().canvas.active), (Some("c1"), Some(sales_d)), "the version shows Sales's diagram");
    (h, sales_d, shared_d, order)
}

/// 399-J, in light and dark (FigCraft E10): Effective contents on a version shown say which version,
/// that it is read only and that its sources stay in it, in the scope sentence's place, under the
/// heading and the path, which stay, and the band's status says it to a screen reader with them;
/// how far the result is verified stays under it. The version shown with no date says an earlier
/// version.
#[test]
fn the_band_names_the_version_shown_and_says_it_is_read_only() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, ..) = viewing_shared_placed(theme);
        toggle(&mut h);
        let texts = published(&mut h);
        assert_eq!(band_path(&texts), sales_path(&h), "{theme:?}: the heading over the path");
        assert!(texts.contains(&"Version of 7 Nov 12:40 · Read only · Sources stay in this version.".to_string()), "{theme:?}: {texts:?}");
        assert!(!texts.iter().any(|t| t.starts_with("Includes available elements")), "{theme:?}: in the scope sentence's place");
        let recorded = ids(&h);
        assert!(recorded.contains(&REVISION.to_string()) && !recorded.contains(&SCOPE.to_string()), "{theme:?}");
        let said = format!("{HEADING} · {} · Version of 7 Nov 12:40 · Read only · Sources stay in this version.", sales_path(&h));
        h.get_by_label(&said);
        // How far the result is verified stays its own status, under the version's line (399-E2).
        let (line, checked) = (rect_of(&h, REVISION), rect_of(&h, VERIFICATION));
        assert!(checked.top() >= line.bottom(), "{theme:?}: verified under the version's line");
    }
    let (mut h, sales_d, ..) = shared_placed(ThemeKind::Light);
    let host = Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let rows = rows_now(&h);
    start_viewing(&mut h, "c1");
    answer_read(&mut h, &host, Ok(rows));
    assert_eq!(h.state().canvas.active, Some(sales_d));
    toggle(&mut h);
    let texts = published(&mut h);
    assert!(texts.contains(&"An earlier version · Read only · Sources stay in this version.".to_string()), "{texts:?}");
}

/// 399-J, in light and dark (FigCraft E11, Decisions 22 and 23): on a version shown, a source opens
/// in the version's own tabs, read only, never in current work. Each source of Order offers Open
/// read-only source; Shared's opens Shared's diagram of the version in a tab of its own, Order
/// selected, the version still shown, under the sentence that names the version and that Sales
/// remains open in Effective contents. Delete and Properties' name change nothing there. Return to
/// Effective contents shows Sales's result again, Order still selected; Sales's own Order, which
/// only Sales's diagram shows, offers Leave Effective contents, which shows it there, in the version.
/// Back on current work its tabs are as they were: Sales's on its authored diagram, no tab of
/// Shared's and no way back.
#[test]
fn a_versions_sources_open_read_only_in_the_version() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, order) = viewing_shared_placed(theme);
        let sales_order = class_in(&h, "Sales", "Order");
        inspecting(&mut h);
        let result = pick_card(&mut h, "Order");
        assert_eq!(h.query_all_by_label("Open read-only source").count(), 2, "{theme:?}: each source opens read only");
        assert!(h.query_by_label("Open editable source").is_none(), "{theme:?}");
        let rows = rows_now(&h);
        open_source(&mut h, order);
        assert_eq!((h.state().viewing(), h.state().canvas.active), (Some("c1"), Some(shared_d)), "{theme:?}: the version's Shared tab");
        assert_eq!(selection(&h), vec![order], "{theme:?}: Shared's Order selected");
        assert!(effective(&h, sales_d), "{theme:?}: Sales's tab still shows the result");
        let said = "Version of 7 Nov 12:40 · Read only · Sales remains open in Effective contents.";
        assert!(painted(&h).contains(&said.to_string()), "{theme:?}: {:?}", painted(&h));
        read_out(&h, said, RETAINED);
        h.get_by_label("Return to Effective contents · Sales");
        let st = h.state().session.as_ref().unwrap().doc();
        let node = archforge_diagram::views_of(st, st.by_uuid(order).unwrap()).2.into_iter().find(|n| st.is_alive(*n)).unwrap();
        let node = st.uuid(node).unwrap();
        let at = rect_of(&h, &format!("workspace.canvas.node.{node}")).center();
        click(&mut h, at);
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        let (at, focus) = (rect_of(&h, "workspace.properties.name").center(), h.ctx.memory(|m| m.focused()));
        click(&mut h, at);
        assert_eq!(h.ctx.memory(|m| m.focused()), focus, "{theme:?}: the name takes no typing");
        assert_eq!(rows_now(&h).as_ref(), rows.as_ref(), "{theme:?}: the source stays read only");
        let at = rect_of(&h, RETURN).center();
        click(&mut h, at);
        h.run();
        assert_eq!((h.state().viewing(), h.state().canvas.active), (Some("c1"), Some(sales_d)), "{theme:?}: back on the result");
        assert_eq!(scene(&h).1, Some(result), "{theme:?}: Order still selected");
        open_source(&mut h, sales_order);
        let at = rect_of(&h, LEAVE).center();
        click(&mut h, at);
        h.run();
        assert_eq!((h.state().viewing(), effective(&h, sales_d)), (Some("c1"), false), "{theme:?}: left in the version");
        assert_eq!(selection(&h), vec![sales_order], "{theme:?}: Sales's Order selected there");
        assert!(h.state_mut().back_to_current_work());
        h.run();
        let s = h.state();
        assert_eq!((s.canvas.active, s.canvas.tabs.contains(&shared_d)), (Some(sales_d), false), "{theme:?}: current work's tabs");
        assert!(!effective(&h, sales_d) && !ids(&h).contains(&RETURN.to_string()), "{theme:?}");
    }
}

/// 399-J, in light and dark (FigCraft E11): on a version shown, Properties on the tab a source
/// opened in says under the source's name what it is, which version and that it is read only, and
/// nothing of where edits go, as none do; the sentence under the path stays the one that names the
/// tab Return goes back to. Back on the result, Properties' caption is the result's again.
#[test]
fn a_versions_source_says_in_properties_which_version_it_is_read_from() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, order) = viewing_shared_placed(theme);
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        open_source(&mut h, order);
        h.run();
        let caption = format!("Class · Version of {DATE} · Read only");
        assert!(painted_in_turn(&h, &["Order", &caption]), "{theme:?}: {:?}", painted(&h));
        assert!(!painted(&h).iter().any(|t| t.starts_with("Changes here update")), "{theme:?}: no edits go anywhere");
        let said = format!("Version of {DATE} · Read only · Sales remains open in Effective contents.");
        assert!(painted(&h).contains(&said), "{theme:?}: the sentence naming the tab Return goes back to");
        let at = rect_of(&h, RETURN).center();
        click(&mut h, at);
        h.run();
        assert!(painted_in_turn(&h, &["Order", "Effective result · Read only"]), "{theme:?}: {:?}", painted(&h));
    }
}

/// 399-J with 399-I, in light and dark (FigCraft E11, E12): on a version shown, the chooser offers
/// the diagrams of that version alone. The E12 fixture is kept as the version c1; current work then
/// places Shared's Order on a third diagram, Later detail. In the version, Open read-only source on
/// Shared's Order opens the chooser among Shared details and Integration detail, exactly those, in
/// that order. Picking Shared details opens it in the version's own tab, read only: Order selected,
/// the sentence under the path naming the version, Delete and Properties' name changing nothing.
/// Back on current work none of it shows: no chooser, no tab of Shared details, Sales's tab as it was.
#[test]
fn a_versions_chooser_offers_only_the_versions_diagrams() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, [(details, _), (integration, _)], order) = several_show(theme);
        toggle(&mut h);
        let host = Arc::new(SavingHost::default());
        h.state_mut().services.projects = Some(host.clone());
        let kept = rows_now(&h);
        let root = {
            let st = h.state().session.as_ref().unwrap().doc();
            st.uuid(archforge_uml::commands::root_package(st).unwrap()).unwrap()
        };
        let later =
            made(&mut h, "diagram.add", json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Later detail" }));
        place(&mut h, later, order);
        h.run();
        let tabs = h.state().canvas.tabs.clone();
        assert!(archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), DATE.into()));
        h.run_steps(3);
        answer_read(&mut h, &host, Ok(kept.clone()));
        assert_eq!((h.state().viewing(), h.state().canvas.active), (Some("c1"), Some(sales_d)), "{theme:?}: the version on Sales");
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        assert_eq!(kind_of(&h, &format!("{SOURCE}.{order}.open")), "button", "{theme:?}");
        assert!(h.query_by_label("Open editable source").is_none(), "{theme:?}: each source opens read only");
        assert!(h.query_all_by_label("Open read-only source").count() > 0, "{theme:?}");
        open_source(&mut h, order);
        let rows: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with(&format!("{CHOOSER}.row."))).collect();
        assert_eq!(rows, [details, integration].map(choice_row).to_vec(), "{theme:?}: the version's two diagrams, not Later detail");
        let at = rect_of(&h, &choice_row(details)).center();
        click(&mut h, at);
        h.run();
        assert_eq!((h.state().viewing(), h.state().canvas.active), (Some("c1"), Some(details)), "{theme:?}: the version's tab");
        assert_eq!(selection(&h), vec![order], "{theme:?}: Shared's Order selected");
        assert!(!choosing(&h) && effective(&h, sales_d), "{theme:?}: the chooser goes, Sales's tab keeps the result");
        let said = painted(&h);
        assert!(
            said.iter().any(|t| t.starts_with("Version of 7 Nov 12:40 · Read only · ") && t.ends_with("remains open in Effective contents.")),
            "{theme:?}: {said:?}"
        );
        let st = h.state().session.as_ref().unwrap().doc();
        let node = archforge_diagram::views_of(st, st.by_uuid(order).unwrap())
            .2
            .into_iter()
            .find(|n| st.is_alive(*n) && archforge_diagram::diagram_of(st, *n).and_then(|d| st.uuid(d).ok()) == Some(details))
            .unwrap();
        let node = st.uuid(node).unwrap();
        let at = rect_of(&h, &format!("workspace.canvas.node.{node}")).center();
        click(&mut h, at);
        key(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
        let (at, focus) = (rect_of(&h, "workspace.properties.name").center(), h.ctx.memory(|m| m.focused()));
        click(&mut h, at);
        assert_eq!(h.ctx.memory(|m| m.focused()), focus, "{theme:?}: the name takes no typing");
        assert_eq!(rows_now(&h).as_ref(), kept.as_ref(), "{theme:?}: the version stays as kept");
        assert!(h.state_mut().back_to_current_work());
        h.run();
        let s = h.state();
        assert_eq!((s.canvas.active, &s.canvas.tabs), (Some(sales_d), &tabs), "{theme:?}: current work's tabs, no Shared details");
        assert!(!choosing(&h) && !effective(&h, sales_d), "{theme:?}: as current work left it");
    }
}

/// 399-J: a version's result is kept by its commit, never by the session's history, which each
/// viewing numbers anew, and is never shared with current work's, though both hold the same model;
/// leaving the version drops what its tabs showed. Counted by the jobs UML's worker runs: Sales's
/// result on current work is one; the version opens on Sales's authored diagram, and its result is
/// another; back on current work, Sales's tab shows current work's result as it was left, and
/// entering again shows it with no job; the version shown again opens on its authored diagram, and
/// its own result shows again with no job, the tab having asked at the new viewing's revision, as
/// every tab follows its revision (399-F), and not asking again.
#[test]
fn a_versions_result_is_kept_by_its_commit_apart_from_current_works() {
    let (mut h, sales_d) = whole_package(ThemeKind::Light);
    let jobs = Arc::new(AtomicU8::new(0));
    let counted = Arc::clone(&jobs);
    uml_of_mut(h.state_mut()).effective = Worker::new(move |job, cancel| {
        counted.fetch_add(1, Ordering::SeqCst);
        resolve_frozen(&archforge_notations::NOTATIONS, job, cancel)
    });
    let host = Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let rows = rows_now(&h);
    let view = |h: &mut Harness<'static, Shell>| {
        assert!(archforge_ui_egui::testing::view_version(h.state_mut(), "c1".into(), DATE.into()));
        h.run_steps(3);
        // A version read before is built again from the copy the project keeps, with no read of the host.
        if !host.reads.lock().unwrap().is_empty() {
            answer_read(h, &host, Ok(rows.clone()));
        }
        for _ in 0..2000 {
            if h.state().viewing().is_some() {
                break;
            }
            h.run();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!((h.state().viewing(), h.state().canvas.active), (Some("c1"), Some(sales_d)));
        assert!(!effective(h, sales_d), "the version opens on the authored diagram");
        h.state().session.as_ref().unwrap().token().history
    };
    let shown = |h: &mut Harness<'static, Shell>| {
        toggle(h);
        published(h);
        scene(h).0
    };
    let working = shown(&mut h);
    assert_eq!(jobs.load(Ordering::SeqCst), 1, "current work's");
    let first = view(&mut h);
    let version = shown(&mut h);
    assert_eq!(jobs.load(Ordering::SeqCst), 2, "the version's own, though the model is the same");
    assert!(!Arc::ptr_eq(&version, &working));
    assert!(h.state_mut().back_to_current_work());
    h.run_steps(3);
    assert!(effective(&h, sales_d) && Arc::ptr_eq(&scene(&h).0, &working), "current work's result as it was left");
    toggle(&mut h);
    let again = shown(&mut h);
    assert!(Arc::ptr_eq(&again, &working) && jobs.load(Ordering::SeqCst) == 2, "current work's own, kept");
    toggle(&mut h);
    let second = view(&mut h);
    assert_ne!(first, second, "each viewing numbers its history anew");
    let reread = shown(&mut h);
    assert!(Arc::ptr_eq(&reread, &version) && jobs.load(Ordering::SeqCst) == 2, "kept by its commit");
    // The tab asked at this viewing's revision (399-F), which no result was resolved at, and the
    // commit's result answered it; with the revision unchanged it never asks again.
    let asked = |h: &Harness<'static, Shell>| match h.state().canvas.effective.get(&sales_d).map(|v| &v.showing) {
        Some(Showing::Effective { revision, request: Some(request), .. }) => (revision.history, *request),
        other => panic!("not asked: {other:?}"),
    };
    let (at, request) = asked(&h);
    assert_eq!(at, second, "asked at this viewing's revision");
    h.run_steps(5);
    assert_eq!(asked(&h), (second, request), "and not again");
    assert!(Arc::ptr_eq(&scene(&h).0, &version) && jobs.load(Ordering::SeqCst) == 2, "still the commit's result");
}

/// 399-J ("Background calculation": obsolete work is cancelled after leaving the view): a version
/// left while its tab updates calls off the tab's request within the frames leaving it draws, and
/// its job stops, freeing the worker's lane, though nothing shown next shows Effective contents.
/// Stepping from c1 to c2 calls off c1's; Back to current work calls off c2's, current work showing
/// Sales's authored diagram; c1 shown again asks again on entering, and publishes.
#[test]
fn leaving_a_version_calls_off_its_tabs_request_and_frees_the_worker() {
    let (mut h, sales_d, _, _) = shared_placed(ThemeKind::Light);
    let host = Arc::new(SavingHost::default());
    h.state_mut().services.projects = Some(host.clone());
    let rows = rows_now(&h);
    let (gate, _) = gated(&mut h, true);
    let show = |h: &mut Harness<'static, Shell>, commit: &str| {
        assert!(archforge_ui_egui::testing::view_version(h.state_mut(), commit.into(), DATE.into()));
        h.run_steps(3);
        // A version read before is built again from the copy the project keeps, with no read of the host.
        if !host.reads.lock().unwrap().is_empty() {
            answer_read(h, &host, Ok(rows.clone()));
        }
        until(h, "the version shown", |h| h.state().viewing() == Some(commit));
        assert_eq!(h.state().canvas.active, Some(sales_d), "{commit} opens on Sales's diagram");
        assert!(!effective(h, sales_d), "{commit} opens on the authored diagram");
    };
    let enter = |h: &mut Harness<'static, Shell>| {
        toggle(h);
        let request = request_held(h);
        picked_up(h);
        request
    };
    let called_off = |h: &Harness<'static, Shell>, request: u64, what: &str| {
        let progress = uml_of(h.state()).effective.progress(request);
        assert!(matches!(progress, Progress::Failed(Failure::Cancelled | Failure::Expired)), "{what}: called off, not {progress:?}");
        // With no frame drawn: the gate is shut, so only the job's cancel flag ends it.
        for _ in 0..2000 {
            let counts = uml_of(h.state()).effective.counts();
            if counts.queued + counts.running == 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("{what}: the job kept the worker's lane");
    };
    show(&mut h, "c1");
    let first = enter(&mut h);
    show(&mut h, "c2");
    called_off(&h, first, "stepped from c1 to c2");
    let second = enter(&mut h);
    let at = rect_of(&h, "workspace.banner.back").center();
    click(&mut h, at);
    assert_eq!(h.state().viewing(), None, "back on current work");
    called_off(&h, second, "left c2");
    assert!(!effective(&h, sales_d), "current work shows Sales's authored diagram");
    show(&mut h, "c1");
    let again = enter(&mut h);
    assert_ne!(again, first, "c1 asks again");
    assert_eq!(uml_of(h.state()).effective.progress(again), Progress::Pending, "its own request pending");
    gate.store(true, Ordering::SeqCst);
    published(&mut h);
}

/// The rows of the card named `name` in `scene`, in the card's order.
fn rows_on(scene: &Arc<dyn Arranged>, name: &str) -> Vec<String> {
    let cards = scene.cards();
    let card = cards.iter().find(|c| c.card.title.text() == name).unwrap_or_else(|| panic!("no card {name}"));
    card.card.compartments.iter().flatten().map(|r| r.text.clone()).collect()
}

/// How the view of the tab `tab`, which shows Effective contents, stands to its scenes.
fn fit_of(h: &Harness<'static, Shell>, tab: Uuid) -> Fit {
    match &h.state().canvas.effective[&tab].showing {
        Showing::Effective { fit, .. } => *fit,
        Showing::Authored { .. } => panic!("the tab shows the authored diagram"),
    }
}

/// The node that shows `element` on the diagram `d`.
fn node_on_diagram(h: &Harness<'static, Shell>, element: Uuid, d: Uuid) -> Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let on = |n: &archforge_mof::Obj| archforge_diagram::diagram_of(st, *n).and_then(|on| st.uuid(on).ok()) == Some(d);
    let nodes = archforge_diagram::views_of(st, st.by_uuid(element).unwrap()).2;
    st.uuid(nodes.into_iter().find(on).unwrap_or_else(|| panic!("{element} not on {d}"))).unwrap()
}

/// 399-K, in light and dark (Decision 8, layout case 1): the result is laid out anew, never on the
/// authored places, and the authored diagram stays exactly as stored. Sales's diagram holds Order
/// and Invoice, joined by a line with two waypoints; the result adds Money, imported, and Shared's
/// id on Order. The result's Order is not where its authored card is, and the model's rows (each
/// node's place and size, the line's waypoints, every appearance setting) and the history are the
/// same while the result shows and after leaving.
#[test]
fn the_result_is_laid_out_anew_and_the_authored_layout_never_moves() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d) = whole_package(theme);
        let [order, invoice] = ["Order", "Invoice"].map(|name| class_in(&h, "Sales", name));
        let at = json!({ "diagram": sales_d.to_string(), "element": invoice.to_string(), "x": 480, "y": 160, "width": 200, "height": 120 });
        made(&mut h, "diagram.place", at);
        let line = made(&mut h, "uml.association.add", json!({ "from": order.to_string(), "to": invoice.to_string() }));
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute("diagram.connect-all", &json!({ "diagram": sales_d.to_string() })).unwrap();
        let edge = s.doc().uuid(archforge_diagram::views_of(s.doc(), s.doc().by_uuid(line).unwrap()).1[0]).unwrap();
        let route = json!({ "edge": edge.to_string(), "points": [{ "x": 400, "y": 120 }, { "x": 560, "y": 120 }] });
        s.execute("diagram.route", &route).unwrap();
        h.run();
        let (waypoints, placed) = {
            let st = h.state().session.as_ref().unwrap().doc();
            let card = st.by_uuid(node_on_diagram(&h, order, sales_d)).unwrap();
            (st.list(st.by_uuid(edge).unwrap(), archforge_diagram::edge::WAYPOINT).unwrap().len(), archforge_diagram::grid::bounds_of(st, card))
        };
        assert_eq!(waypoints, 2, "{theme:?}: the line routed");
        let before = (history(&h), rows_now(&h));
        toggle(&mut h);
        let texts = fitted(&mut h);
        for added in ["Money", "+ id : Integer"] {
            boxed(&texts, added);
        }
        let (scene, _) = scene(&h);
        let place = scene.cards().into_iter().find(|c| c.card.title.text() == "Order").unwrap().place;
        assert_ne!((place.x, place.y), (placed.x, placed.y), "{theme:?}: Order laid out anew, not at its authored place");
        assert_eq!((history(&h), rows_now(&h)), before, "{theme:?}: the authored diagram as stored while the result shows");
        toggle(&mut h);
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!((history(&h), rows_now(&h)), before, "{theme:?}: and after leaving");
    }
}

/// 399-K, in light and dark (Decision 8, layout case 3): leaving Effective contents after an edit
/// made through a source link keeps the edit and shows the authored diagram as it is now, never a
/// copy kept from entering. Sales's Order is on Shared's diagram too, and its card on Sales's
/// diagram is selected when Effective contents are entered. Open editable source on Sales's Order
/// goes to Shared's diagram, where Order gains note : String, and Return shows the result with it.
/// Leaving puts back the authored pan and zoom and Order's card, still selected, now drawn with the
/// row; the model and the history are as the edit left them. Entering again shows the effective
/// pan and zoom left: they outlast the round trip.
#[test]
fn leaving_after_an_edit_through_a_source_keeps_the_edit() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, _) = shared_placed(theme);
        let order = class_in(&h, "Sales", "Order");
        let at = json!({ "diagram": shared_d.to_string(), "element": order.to_string(), "x": 420, "y": 160, "width": 200, "height": 120 });
        made(&mut h, "diagram.place", at);
        h.run();
        let card = node_on_diagram(&h, order, sales_d);
        select(&mut h, &[card]);
        let authored = (egui::vec2(40.0, 30.0), 1.25);
        set_view(&mut h, authored);
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        let left = (egui::vec2(37.0, -21.0), 0.8);
        set_view(&mut h, left);
        let (old, _) = scene(&h);
        open_source(&mut h, order);
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}: Sales's Order on Shared's diagram");
        made(&mut h, "uml.attribute.add", json!({ "class": order.to_string(), "name": "note", "type": "String" }));
        h.run();
        let edited = (history_now(&h), rows_now(&h));
        let at = rect_of(&h, RETURN).center();
        click(&mut h, at);
        until(
            &mut h,
            "the result the edit made",
            |h| matches!(reading(h), Standing::Published { drawing: Drawing::Scene(ref s), .. } if !Arc::ptr_eq(s, &old)),
        );
        assert!(rows_on(&scene(&h).0, "Order").contains(&"+ note : String".to_string()), "{theme:?}: the result has the edit");
        toggle(&mut h);
        assert!(!effective(&h, sales_d), "{theme:?}: left");
        assert_eq!((view(&h), selection(&h)), (authored, vec![card]), "{theme:?}: the authored view back, Order's card still selected");
        let canvas = rect_of(&h, "workspace.canvas");
        let drawn: Vec<String> = text_boxes(&h).into_iter().filter(|(_, r)| canvas.contains_rect(*r)).map(|(t, _)| t).collect();
        assert!(drawn.iter().any(|t| t == "+ note : String"), "{theme:?}: Order's card drawn as it is now, {drawn:?}");
        assert!(history_now(&h) == edited.0 && rows_now(&h) == edited.1, "{theme:?}: the edit kept, nothing put back");
        toggle(&mut h);
        fitted(&mut h);
        assert_eq!(view(&h), left, "{theme:?}: the effective view as it was left");
    }
}

/// 399-K, in light and dark (Decision 7 journey 3, Decision 22: edit, undo, return): an edit made on
/// the tab an editable source was opened on, then undone there, brings the revision's number back,
/// and Return to Effective contents asks for the result again all the same: an Undo is a change of
/// revision, never a reuse by a number that came back. Sales's tab shows updating over the result
/// read before, then the result the Undo left, Order's rows as they were, at the pan and zoom it
/// was left with and never fitted again, with Order still selected, the band keeping Sales's path
/// and scope.
#[test]
fn return_after_an_edit_and_its_undo_shows_the_revision_the_undo_left() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, order) = shared_placed(theme);
        let (gate, _) = gated(&mut h, true);
        gate.store(true, Ordering::SeqCst);
        inspecting(&mut h);
        let result = pick_card(&mut h, "Order");
        let left = (egui::vec2(37.0, -21.0), 0.8);
        set_view(&mut h, left);
        let (old, _) = scene(&h);
        let (rows, read_at) = (rows_on(&old, "Order"), shown_now(&h));
        gate.store(false, Ordering::SeqCst);
        open_source(&mut h, order);
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}: on Shared's diagram");
        made(&mut h, "uml.attribute.add", json!({ "class": order.to_string(), "name": "note", "type": "String" }));
        h.run();
        archforge_ui_egui::actions::run(h.state_mut(), archforge_ui_egui::actions::UNDO);
        h.run();
        assert_eq!(shown_now(&h), read_at, "{theme:?}: the Undo brings the revision's number back");
        let at = rect_of(&h, RETURN).center();
        click(&mut h, at);
        h.run();
        assert_eq!(h.state().canvas.active, Some(sales_d), "{theme:?}: back on Sales's tab");
        let updating = matches!(reading(&h), Standing::Updating { last: Some(ref s) } if Arc::ptr_eq(s, &old));
        assert!(updating, "{theme:?}: updating over the result read before the edit, {:?}", reading(&h));
        let pending = uml_of(h.state()).effective.pending(Requester::View).map(|(_, c)| c.inspected.clone());
        assert_eq!(pending, Some(shown_now(&h)), "{theme:?}: asked again, at the revision the Undo left");
        assert_eq!(view(&h), left, "{theme:?}: as it was left while it updates");
        gate.store(true, Ordering::SeqCst);
        until(
            &mut h,
            "the result the Undo left",
            |h| matches!(reading(h), Standing::Published { drawing: Drawing::Scene(ref s), .. } if !Arc::ptr_eq(s, &old)),
        );
        h.run();
        let (now, selected) = scene(&h);
        assert_eq!(rows_on(&now, "Order"), rows, "{theme:?}: Order as it was before the edit");
        assert_eq!((view(&h), fit_of(&h, sales_d)), (left, Fit::Kept), "{theme:?}: the view as it was left, never fitted again");
        assert_eq!(selected, Some(result), "{theme:?}: Order still selected");
        let texts = painted(&h);
        assert_eq!(band_path(&texts), sales_path(&h), "{theme:?}: the band's path");
        assert!(texts.iter().any(|t| t == "Includes available elements not placed on Sales"), "{theme:?}: the scope");
    }
}

/// The texts the last frame painted cut short, each as it was laid out whole.
pub(crate) fn cut_short(h: &Harness<'static, Shell>) -> Vec<String> {
    /// Collects the texts of `s` and of the shapes it holds that were cut short into `out`.
    fn walk(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) if t.galley.elided => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

/// The window at `size`, with Models folded away or not, as the workspace's columns then stand.
fn sized(h: &mut Harness<'static, Shell>, size: egui::Vec2, folded: bool) {
    h.set_size(size);
    h.state_mut().state.explorer_collapsed = folded;
    for _ in 0..3 {
        h.run();
    }
}

/// The automation id of what has the keyboard's focus, or what a screen reader names it for a stop
/// recorded under none, with the name a screen reader gives it; none with nothing in focus.
fn in_focus(h: &Harness<'static, Shell>) -> Option<(String, String)> {
    let focused = h.ctx.memory(|m| m.focused())?;
    let node = h.query_by(|n| n.is_focused())?;
    let name = node.accesskit_node().label().unwrap_or_default().to_string();
    let id = h.state().widgets().iter().find(|w| archforge_shell_api::widgets::egui_id(&w.id) == focused).map(|w| w.id.clone());
    Some((id.unwrap_or_else(|| format!("unrecorded: {name}")), name))
}

/// Presses Tab until `stop` says the keyboard's focus is where it should be, at most `most` times;
/// gives what each press reached, by [`in_focus`].
fn tab_until(h: &mut Harness<'static, Shell>, most: usize, stop: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut reached = Vec::new();
    for _ in 0..most {
        key(h, egui::Key::Tab, egui::Modifiers::NONE);
        let Some((id, name)) = in_focus(h) else { continue };
        let done = stop(&id);
        reached.push((id, name));
        if done {
            return reached;
        }
    }
    panic!("Tab never got there: {reached:?}");
}

/// 399-L, in light and dark (FigCraft E9): in a window of 1024 × 768, Models folded away as E9 has
/// it, the band keeps its heading whole and wraps Sales's long path onto lines of its own, whole,
/// the package's name at its end, never cut; at 900 wide, Models open, the heading wraps whole too,
/// where it was cut. Properties lists Order's eleven sources, more than its body shows: Tab from
/// Properties' own control reaches each source's Open editable source in turn, named, each brought
/// into view as it is reached, beside its source, the body scrolling under them.
#[test]
fn at_1024_by_768_the_band_wraps_whole_and_the_sources_scroll_to_their_actions() {
    let long = "Sales, international fulfilment and returns coordination";
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales, _, _) = sales_open(theme);
        made(&mut h, "uml.package.rename", json!({ "package": sales.to_string(), "name": long }));
        for i in 1..=10 {
            let region = made(&mut h, "uml.package.add", json!({ "name": format!("Region {i}") }));
            made(&mut h, "uml.class.add", json!({ "package": region.to_string(), "name": "Order" }));
            let merge = json!({ "receiving_package": sales.to_string(), "merged_package": region.to_string(), "expected_revision": expected(&h) });
            made(&mut h, "uml.package-merge.add", merge);
        }
        sized(&mut h, egui::vec2(1024.0, 768.0), true);
        inspecting(&mut h);
        let path = format!("{} › {long}", root_name(&h));
        let texts = text_boxes(&h);
        let band = rect_of(&h, STATUS);
        let (_, heading) = texts.iter().find(|(t, _)| t == HEADING).unwrap_or_else(|| panic!("{theme:?}: the heading painted"));
        let (_, at) = texts.iter().find(|(t, _)| *t == path).unwrap_or_else(|| panic!("{theme:?}: the whole path painted"));
        assert!(at.height() > 1.5 * heading.height() && band.contains_rect(*at), "{theme:?}: on lines of its own in the band: {at:?} {band:?}");
        assert!(band.contains_rect(*heading), "{theme:?}: the heading in the band");
        let cut = cut_short(&h);
        assert!(!cut.iter().any(|t| t == HEADING || t == &path), "{theme:?}: neither cut: {cut:?}");
        let order = pick_card(&mut h, "Order");
        let body = h.state().panels.body.expect("Properties shows");
        assert_eq!(h.state().panels.scroll, 0.0, "{theme:?}");
        let opens: Vec<String> = ids(&h).into_iter().filter(|i| i.starts_with(SOURCE) && i.ends_with(".open")).collect();
        let total = inspected(&h, 1).sources.total;
        assert!(total == 11 && opens.len() < total, "{theme:?}: more sources than the body shows: {opens:?}");
        // From Properties' own control before its body; Tab through the scene picks each result.
        h.ctx.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id("workspace.panel.collapse")));
        h.run();
        let mut reached = Vec::new();
        while reached.len() < total {
            let at = tab_until(&mut h, 80, |id| id.starts_with(SOURCE) && id.ends_with(".open") && !reached.iter().any(|r: &String| r == id));
            let (open, name) = at.last().unwrap().clone();
            assert_eq!(name, "Open editable source", "{theme:?}: named");
            let button = rect_of(&h, &open);
            assert!(body.contains_rect(button), "{theme:?}: {open} brought into view: {button:?} in {body:?}");
            let row = rect_of(&h, open.trim_end_matches(".open"));
            assert!(row.left() < button.left() && row.top() <= button.top(), "{theme:?}: beside its source");
            reached.push(open);
            assert_eq!(selected(&h).as_ref(), Some(&order), "{theme:?}: Order still selected");
        }
        assert!(h.state().panels.scroll > 0.0, "{theme:?}: the body scrolled to the last");
        assert!(!cut_short(&h).iter().any(|t| t.contains("Region")), "{theme:?}: no source path cut");
        let (mut h, ..) = sales_open(theme);
        sized(&mut h, egui::vec2(900.0, 768.0), false);
        toggle(&mut h);
        fitted(&mut h);
        let texts = text_boxes(&h);
        let (_, heading) = texts.iter().find(|(t, _)| t == HEADING).unwrap_or_else(|| panic!("{theme:?}: the heading painted"));
        assert!(rect_of(&h, STATUS).contains_rect(*heading), "{theme:?}: 900 wide, the heading in the band");
        assert!(!cut_short(&h).iter().any(|t| t == HEADING), "{theme:?}: 900 wide, the heading whole");
    }
}

/// AR-893, in light and dark (FigCraft E9): in a window of 1024 × 768, Models folded away and
/// Properties shown as E9 has them, the whole package's cards wrap into rows as wide as the canvas
/// lets them and are fitted at 100 % or more: Order and Invoice side by side, Money under them,
/// every card's name painted whole in view, under the band and above the toolbar. At 1440 × 900
/// they keep the one row they were arranged in, at 100 %.
#[test]
fn at_1024_by_768_the_cards_wrap_into_rows_at_a_readable_zoom() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        for (size, wrapped) in [(egui::vec2(1024.0, 768.0), true), (egui::vec2(1440.0, 900.0), false)] {
            let (mut h, _) = whole_package(theme);
            sized(&mut h, size, true);
            inspecting(&mut h);
            assert!(view(&h).1 >= 1.0, "{size:?} {theme:?}: fitted at {}", view(&h).1);
            let canvas = rect_of(&h, "workspace.canvas");
            let band = rect_of(&h, STATUS).union(rect_of(&h, SCOPE)).bottom();
            let foot = rect_of(&h, "workspace.tools.select").top();
            let texts = text_boxes(&h);
            let [order, invoice, money] = ["Order", "Invoice", "Money"].map(|name| *boxed(&texts, name));
            for (name, at) in [("Order", order), ("Invoice", invoice), ("Money", money)] {
                assert!(canvas.contains_rect(at), "{size:?} {theme:?}: {name} in view: {at:?} {canvas:?}");
                assert!(at.top() > band && at.bottom() < foot, "{size:?} {theme:?}: {name} between the band and the toolbar: {at:?}");
            }
            assert!((order.top() - invoice.top()).abs() < 0.5 && order.right() < invoice.left(), "{size:?} {theme:?}: Order, then Invoice");
            if wrapped {
                assert!(money.top() > order.bottom() && money.left() < invoice.left(), "{size:?} {theme:?}: Money on the next row");
            } else {
                assert!((money.top() - order.top()).abs() < 0.5 && invoice.right() < money.left(), "{size:?} {theme:?}: one row");
            }
        }
    }
}

/// AR-879, in light and dark (FigCraft E9): in a window of 1024 × 768 with Models open, Properties
/// keeps its place beside it. Order's result selected, each of its two sources has its Open
/// editable source on screen in Properties' body, right of the canvas, with Models' tree left of it.
#[test]
fn at_1024_by_768_models_open_keeps_the_sources_and_their_actions_in_properties() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = whole_package(theme);
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
        sized(&mut h, egui::vec2(1024.0, 768.0), false);
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        let found = ids(&h);
        assert!(found.iter().any(|i| i == "workspace.explorer.filter"), "{theme:?}: Models shows");
        assert!(found.iter().any(|i| i == "workspace.panel.collapse"), "{theme:?}: Properties shows beside it");
        let opens: Vec<String> = found.into_iter().filter(|i| i.starts_with(SOURCE) && i.ends_with(".open")).collect();
        assert_eq!(opens.len(), inspected(&h, 1).sources.total, "{theme:?}: an Open editable source for each source: {opens:?}");
        let (body, window, canvas) = (h.state().panels.body.unwrap(), h.ctx.content_rect(), rect_of(&h, "workspace.canvas"));
        let filter = rect_of(&h, "workspace.explorer.filter");
        assert!(filter.right() <= canvas.left(), "{theme:?}: Models left of the canvas: {filter:?} {canvas:?}");
        for open in &opens {
            let at = rect_of(&h, open);
            assert!(body.contains_rect(at) && window.contains_rect(at), "{theme:?}: {open} on screen: {at:?} in {body:?}");
            assert!(canvas.right() <= at.left(), "{theme:?}: right of the canvas");
        }
    }
}

/// AR-903, in light and dark (FigCraft E9): in a window of 1024 × 768 with Models and Properties
/// both open, the canvas at its least width, the band says all it says at full width. Sales merging
/// Shared leaves `amount`'s type unsettled: the scope sentence, how far the result is verified and
/// that line are each painted whole in the canvas, wrapped onto as many rows as they take, none cut.
/// The band grows to hold them and the room it makes grows with it: the scene is fitted under it,
/// and with Sales's Order opened as a source the Leave offer shows under it and the scene under the
/// offer.
#[test]
fn at_the_canvas_least_width_the_band_says_all_it_says_at_full_width() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = merging_sales(theme, false);
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
        sized(&mut h, egui::vec2(1024.0, 768.0), false);
        inspecting(&mut h);
        let canvas = rect_of(&h, "workspace.canvas");
        assert!(canvas.width() <= 330.0, "{theme:?}: the canvas at its least width: {canvas:?}");
        let (texts, cut) = (text_boxes(&h), cut_short(&h));
        let amount = amount_unresolved(&h);
        let said = ["Includes available elements not placed on ", "Not fully verified · 1 unresolved check", &amount];
        for want in said {
            let (text, at) = texts.iter().find(|(t, _)| t.starts_with(want)).unwrap_or_else(|| panic!("{theme:?}: {want} painted"));
            assert!(!cut.contains(text), "{theme:?}: {text} cut short: {cut:?}");
            assert!(canvas.contains_rect(*at), "{theme:?}: {text} in the canvas: {at:?} {canvas:?}");
        }
        let band = |h: &Harness<'static, Shell>| [STATUS, SCOPE, VERIFICATION].map(|id| rect_of(h, id).bottom()).into_iter().fold(f32::MIN, f32::max);
        let below = band(&h);
        let cards: Vec<_> = scene(&h).0.cards().iter().map(|c| card_on_screen(&h, &c.card.title.text())).collect();
        assert!(cards.iter().all(|c| c.top() > below), "{theme:?}: the scene fitted under the band: {cards:?} {below}");
        // Order picked by its header, which shows at 100 % where its middle may lie under the
        // toolbar.
        let head = card_on_screen(&h, "Order");
        click(&mut h, egui::pos2(head.center().x, head.top() + 20.0));
        assert_eq!(scene(&h).1, Some(card_key(&h, "Order").0), "{theme:?}: Order selected");
        let order = class_in(&h, "Sales", "Order");
        open_source(&mut h, order);
        h.run();
        let (offer, below) = (rect_of(&h, "workspace.canvas.effective.leave.said").union(rect_of(&h, LEAVE)), band(&h));
        assert!(offer.top() > below, "{theme:?}: the Leave offer under the band: {offer:?} {below}");
        let cards: Vec<_> = scene(&h).0.cards().iter().map(|c| card_on_screen(&h, &c.card.title.text())).collect();
        assert!(cards.iter().all(|c| c.top() > offer.bottom()), "{theme:?}: the scene under the offer: {cards:?} {offer:?}");
    }
}

/// AR-908, in light and dark (FigCraft E7): in a window of 1024 × 768 with Models and Properties
/// both open, the canvas at its least width, Shared's tab opened from Sales's result shows Return to
/// Effective contents, the toggle and the path bar apart, all three in the canvas, no two of their
/// rectangles meeting: the path, with no room for it beside the other two, goes under them, and the
/// sentence that Sales remains open under it. A press on each control takes it: Return shows
/// Sales's result again, and the toggle on Shared's tab shows Shared's own Effective contents.
#[test]
fn at_the_canvas_least_width_return_the_toggle_and_the_path_stand_apart() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d, shared_d, order) = shared_placed(theme);
        h.state_mut().state.show_explorer(archforge_shell_api::state::Explorer::Models);
        sized(&mut h, egui::vec2(1024.0, 768.0), false);
        inspecting(&mut h);
        let canvas = rect_of(&h, "workspace.canvas");
        assert!(canvas.width() <= 330.0, "{theme:?}: the canvas at its least width: {canvas:?}");
        // Order picked by its header, which shows at 100 % where its middle may lie under the
        // toolbar.
        let head = card_on_screen(&h, "Order");
        click(&mut h, egui::pos2(head.center().x, head.top() + 20.0));
        open_source(&mut h, order);
        h.run();
        assert_eq!(h.state().canvas.active, Some(shared_d), "{theme:?}: Shared's diagram");
        let (back, on, path, said) = (rect_of(&h, RETURN), rect_of(&h, TOGGLE), rect_of(&h, "workspace.canvas.path"), rect_of(&h, RETAINED));
        for (a, b) in [(back, on), (back, path), (on, path)] {
            assert!(!a.intersects(b), "{theme:?}: Return, the toggle and the path apart: {back:?} {on:?} {path:?}");
        }
        assert!([back, on, path].iter().all(|c| canvas.contains_rect(*c)), "{theme:?}: all in the canvas: {back:?} {on:?} {path:?} {canvas:?}");
        assert!(path.top() > back.bottom().max(on.bottom()), "{theme:?}: the path under Return and the toggle: {path:?}");
        assert!(said.top() > path.bottom(), "{theme:?}: the sentence under the path: {said:?} {path:?}");
        click(&mut h, back.center());
        h.run();
        assert_eq!(h.state().canvas.active, Some(sales_d), "{theme:?}: Return pressed, back on the result");
        let at = rect_of(&h, &format!("workspace.tabs.{shared_d}")).center();
        click(&mut h, at);
        h.run();
        assert_eq!((h.state().canvas.active, rect_of(&h, TOGGLE)), (Some(shared_d), on), "{theme:?}: the toggle where it was");
        click(&mut h, on.center());
        h.run();
        assert!(effective(&h, shared_d), "{theme:?}: the toggle pressed, Shared's Effective contents");
    }
}

/// AR-879, in light and dark (Decision 23): in a window of 1024 × 768 with Models folded, Open
/// editable source on Shared's Order, which no diagram shows, unfolds Models and keeps Properties
/// beside it: the source's row in Models, left of the canvas, and its own Properties, right of it,
/// both on screen, and the canvas says why.
#[test]
fn at_1024_by_768_a_source_no_diagram_shows_ends_in_models_and_properties_both() {
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = whole_package(theme);
        let order = class_in(&h, "Shared", "Order");
        sized(&mut h, egui::vec2(1024.0, 768.0), true);
        inspecting(&mut h);
        pick_card(&mut h, "Order");
        open_source(&mut h, order);
        h.run();
        assert_eq!(selection(&h), vec![order], "{theme:?}: Shared's Order selected");
        let found = ids(&h);
        let row = format!("workspace.explorer.row.{order}");
        assert!(found.contains(&row), "{theme:?}: its row shown in Models");
        assert!(found.iter().any(|i| i == "workspace.properties.name"), "{theme:?}: its own Properties shown");
        let (window, canvas) = (h.ctx.content_rect(), rect_of(&h, "workspace.canvas"));
        let (row, name) = (rect_of(&h, &row), rect_of(&h, "workspace.properties.name"));
        assert!(window.contains_rect(row) && window.contains_rect(name), "{theme:?}: both on screen: {row:?} {name:?}");
        assert!(row.right() <= canvas.left() && canvas.right() <= name.left(), "{theme:?}: Models, the canvas, Properties");
        assert!(painted(&h).contains(&NO_DIAGRAM.to_string()), "{theme:?}: the canvas says why");
    }
}

/// 399-L, in light and dark: the keyboard's way through Effective contents, each stop named. Tab
/// goes from the tab's header to the toggle, then to the band, named by what it shows and over
/// which path, then to each result in the scene in turn, never to the canvas itself, then on
/// through the canvas's tools to Properties. There Money, the last result reached and so the one
/// selected, lists its source with Open editable source, which the keyboard reaches before the
/// source's row and which says which source it opens: Imported, and its path. Enter there opens
/// Finance's diagram, which shows Money, in a tab of its own; Tab there reaches Return to Effective
/// contents next after the toggle, named for Sales, and Enter on it shows Sales's result again,
/// Money still selected.
#[test]
fn the_keyboard_goes_from_the_toggle_to_the_band_the_results_the_sources_and_back() {
    use egui::{Key, Modifiers as M};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, sales_d) = whole_package(theme);
        let finance = named(&h, archforge_uml::PACKAGE, "Finance");
        let finance_d = own_diagram(h.state_mut().session.as_mut().unwrap(), finance);
        let money = class_in(&h, "Finance", "Money");
        place(&mut h, finance_d, money);
        h.run();
        inspecting(&mut h);
        let results = results_in_turn(&h);
        let close = archforge_shell_api::widgets::egui_id(&format!("workspace.tabs.{sales_d}.close"));
        h.ctx.memory_mut(|m| m.request_focus(close));
        h.run();
        let open = format!("{SOURCE}.{money}.open");
        let reached = tab_until(&mut h, 40, |id| id == open);
        let status = format!("{HEADING} · {}", sales_path(&h));
        let first = [(TOGGLE.to_string(), "Effective contents".to_string()), (STATUS.to_string(), status)];
        assert_eq!(reached[..2], first, "{theme:?}: from the tab's header to the toggle, then the band");
        let stops: Vec<(String, String)> = results.iter().map(|(key, name)| (format!("{RESULT}.{sales_d}.{key}"), name.clone())).collect();
        assert_eq!(reached[2..2 + stops.len()], stops[..], "{theme:?}: then each result in turn");
        assert!(reached.iter().all(|(id, name)| id != "workspace.canvas" && !name.is_empty()), "{theme:?}: each named: {reached:?}");
        assert_eq!(reached.last().unwrap().1, "Open editable source", "{theme:?}");
        // Reached before its row, it says which source it opens.
        let said = h.query_by(|n| n.is_focused()).and_then(|n| n.accesskit_node().description().map(|d| d.to_string()));
        assert_eq!(said, Some(format!("Imported · {} › Finance › Money", root_name(&h))), "{theme:?}: described by its source");
        assert_eq!(selected(&h).as_ref(), Some(&results.last().unwrap().0), "{theme:?}: Money selected");
        key(&mut h, Key::Enter, M::NONE);
        h.run();
        assert_eq!((h.state().canvas.active, selection(&h)), (Some(finance_d), vec![money]), "{theme:?}: Money's diagram");
        let reached = tab_until(&mut h, 80, |id| id == RETURN);
        let [.., before, back] = &reached[..] else { panic!("{theme:?}: {reached:?}") };
        assert_eq!((&before.0[..], &back.1[..]), (TOGGLE, "Return to Effective contents · Sales"), "{theme:?}");
        key(&mut h, Key::Enter, M::NONE);
        h.run();
        assert_eq!(h.state().canvas.active, Some(sales_d), "{theme:?}: back on the result");
        assert_eq!(selected(&h).as_ref(), Some(&results.last().unwrap().0), "{theme:?}: Money still selected");
    }
}

/// 399-L, in light and dark: Escape lets go of the result selected, picked by a click or reached by
/// Tab: nothing is selected in the scene and Properties says how to see a result's sources; the
/// authored selection set aside stays as it was, and nothing is refused.
#[test]
fn escape_lets_go_of_the_result_selected() {
    let hint = "Select a result to see its sources.".to_string();
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = whole_package(theme);
        inspecting(&mut h);
        let authored = authored_selection(&h);
        pick_card(&mut h, "Order");
        assert!(!painted(&h).contains(&hint), "{theme:?}");
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!((selected(&h), painted(&h).contains(&hint)), (None, true), "{theme:?}: let go after a click");
        assert_eq!((authored_selection(&h), h.state().canvas.notice.clone()), (authored.clone(), None), "{theme:?}");
        tab_into_the_scene(&mut h, theme);
        key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
        assert_eq!((selected(&h), painted(&h).contains(&hint)), (None, true), "{theme:?}: let go after Tab");
        assert_eq!((authored_selection(&h), h.state().canvas.notice.clone()), (authored, None), "{theme:?}");
    }
}

/// 399-L, in light and dark: ⌥⌘G, which groups generalizations into a set on an authored diagram,
/// is refused on Effective contents in the read-only sentence, as every other key that would change
/// the model is, with a result selected or none, and with a result's stop or the band in the
/// keyboard's focus, where Delete, Backspace, ⌘Enter and ⇧⌘Enter are refused too; none of it
/// changes anything.
#[test]
fn a_notations_own_chord_is_refused_on_effective_contents() {
    use egui::{Key, Modifiers as M};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _) = whole_package(theme);
        inspecting(&mut h);
        let before = history(&h);
        pick_card(&mut h, "Invoice");
        for what in ["Invoice selected", "nothing selected"] {
            key(&mut h, Key::G, M::COMMAND | M::ALT);
            assert_eq!((h.state().canvas.notice.as_deref(), history(&h)), (Some(READ_ONLY), before.clone()), "{theme:?}: {what}");
            h.state_mut().canvas.notice = None;
            key(&mut h, Key::Escape, M::NONE);
        }
        tab_into_the_scene(&mut h, theme);
        let stop = h.ctx.memory(|m| m.focused()).expect("a result's stop in focus");
        let band = archforge_shell_api::widgets::egui_id(STATUS);
        let keys = [
            (Key::G, M::COMMAND | M::ALT),
            (Key::Delete, M::NONE),
            (Key::Backspace, M::NONE),
            (Key::Enter, M::COMMAND),
            (Key::Enter, M::COMMAND | M::SHIFT),
        ];
        for ((what, focus), (k, m)) in [("a result's stop", stop), ("the band", band)].into_iter().flat_map(|stop| keys.map(|key| (stop, key))) {
            h.ctx.memory_mut(|mem| mem.request_focus(focus));
            h.run();
            key(&mut h, k, m);
            assert_eq!(h.ctx.memory(|mem| mem.focused()), Some(focus), "{theme:?}: {what} kept the focus");
            assert_eq!((h.state().canvas.notice.as_deref(), history(&h)), (Some(READ_ONLY), before.clone()), "{theme:?}: {m:?} {k:?} on {what}");
            h.state_mut().canvas.notice = None;
        }
    }
}

/// 399-L, in light and dark: a line of what the result leaves unsettled too long for its three rows
/// in the band at its widest is cut there, and says itself whole on hover. Sales merging Shared, Shared and Lib
/// named at length, leaves `amount`'s type unsettled.
#[test]
fn an_unsettled_line_cut_in_the_band_says_itself_whole_on_hover() {
    let (shared, lib) =
        ("Shared order fulfilment, settlement and reconciliation records", "Library of monetary, currency and accounting value types");
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _) = merging_sales(theme, false);
        for (was, name) in [("Shared", shared), ("Lib", lib)] {
            let package = named(&h, archforge_uml::PACKAGE, was);
            made(&mut h, "uml.package.rename", json!({ "package": package.to_string(), "name": name }));
        }
        sized(&mut h, egui::vec2(1600.0, 900.0), true);
        toggle(&mut h);
        answered(&mut h);
        assert_eq!(rect_of(&h, STATUS).width(), 520.0 - 24.0, "{theme:?}: the band at its widest");
        let model = root_name(&h);
        let line = format!(
            "Type unresolved for {model} › Sales › Order › amount: none in {model} › Sales › Order; {model} › {lib} › Money in {model} › {shared} › Order"
        );
        assert!(cut_short(&h).contains(&line), "{theme:?}: cut at its third row: {:?}", cut_short(&h));
        let at = text_boxes(&h).into_iter().find(|(t, _)| *t == line).map(|(_, r)| r).expect("painted");
        let whole =
            |h: &Harness<'static, Shell>| painted(h).iter().filter(|t| **t == line).count() - cut_short(h).iter().filter(|t| **t == line).count();
        assert_eq!(whole(&h), 0, "{theme:?}: nowhere whole before");
        h.event(egui::Event::PointerMoved(at.center()));
        for _ in 0..40 {
            h.step();
        }
        assert_eq!(whole(&h), 1, "{theme:?}: whole on hover");
    }
}

/// 399-L, in light and dark: no overlay is left catching the canvas's keys once the chooser closes.
/// Opened by a click and closed by Escape, it leaves Order's result selected; then Delete is refused
/// as on any result, Escape lets go of the result, and Tab reaches the scene's results again.
#[test]
fn once_the_chooser_closes_the_canvas_has_its_keys_again() {
    use egui::{Key, Modifiers as M};
    for theme in [ThemeKind::Light, ThemeKind::Dark] {
        let (mut h, _, _, order) = several_show(theme);
        let result = scene(&h).1;
        open_source(&mut h, order);
        assert!(choosing(&h), "{theme:?}");
        key(&mut h, Key::Escape, M::NONE);
        assert_eq!((choosing(&h), scene(&h).1), (false, result), "{theme:?}: closed, the result kept");
        key(&mut h, Key::Delete, M::NONE);
        assert_eq!(h.state().canvas.notice.as_deref(), Some(READ_ONLY), "{theme:?}: Delete reaches the canvas");
        key(&mut h, Key::Escape, M::NONE);
        assert_eq!(selected(&h), None, "{theme:?}: Escape reaches the canvas");
        tab_into_the_scene(&mut h, theme);
        assert!(!choosing(&h), "{theme:?}");
    }
}

/// 399-L: a path reads by its names, each whole, joined by ` › ` as every path is, never split where
/// a name holds `::`: Sales named Sales::EU shows so on the band's path, and in the path of Order's
/// source in Properties, as a screen reader is told it too.
#[test]
fn a_name_holding_colons_stays_whole_in_each_path() {
    let (mut h, sales, _, _) = sales_open(ThemeKind::Light);
    made(&mut h, "uml.package.rename", json!({ "package": sales.to_string(), "name": "Sales::EU" }));
    inspecting(&mut h);
    let root = root_name(&h);
    assert_eq!(band_path(&painted(&h)), format!("{root} › Sales::EU"), "the band's path");
    pick_card(&mut h, "Order");
    let path = format!("{root} › Sales::EU › Order");
    assert!(painted(&h).contains(&path), "the source's path: {:?}", painted(&h));
    h.get_by_label(&format!("Local · {path}"));
}

/// A note left open on another diagram is not drawn while the tab shows Effective contents, so it
/// takes no Escape there: the key gives up the attribute begun in Properties (AR-1022).
#[test]
fn a_note_open_on_another_diagram_takes_no_escape_from_properties() {
    let (mut h, _, sales_d, [card, _]) = sales_open(ThemeKind::Light);
    let (order, _) = shown_by(&h, card);
    toggle(&mut h);
    rest(&mut h);
    let pkg = made(&mut h, "uml.package.add", json!({ "name": "Other" }));
    let kind = archforge_uml::STRUCTURE_DIAGRAM;
    let other = made(&mut h, "diagram.add", json!({ "kind": kind, "element": pkg.to_string(), "name": "Other" }));
    let note = made(&mut h, "diagram.note", json!({ "diagram": other.to_string(), "text": "Sundays", "x": 60, "y": 60 }));
    archforge_ui_egui::canvas::open(h.state_mut(), other);
    h.run();
    rest(&mut h);
    let at = rect_of(&h, &format!("workspace.canvas.node.{note}")).center();
    double_click(&mut h, at);
    key(&mut h, egui::Key::A, egui::Modifiers::COMMAND);
    key(&mut h, egui::Key::Backspace, egui::Modifiers::NONE);
    let tab = rect_of(&h, &format!("workspace.tabs.{sales_d}")).center();
    click(&mut h, tab);
    rest(&mut h);
    assert!(effective(&h, sales_d) && h.state().canvas.note_edit.is_some(), "the refused note is still open, elsewhere");
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    select(&mut h, &[order]);
    let at = reached_in_properties(&mut h, "workspace.properties.attributes.add");
    click(&mut h, at);
    let open = |h: &Harness<'static, Shell>| uml_of(h.state()).member.is_some();
    assert!(open(&h));
    key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!open(&h));
}
