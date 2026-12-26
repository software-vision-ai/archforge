//! What the app's window tests and its screenshot tool (`offscreen` and the `snapshot` example)
//! reach in the shell, behind the `testing` feature: the window in a harness with its click and its
//! automation ids, the narrow context over a shell, the shell's parts those tests and the tool read
//! or set, and the steps of its own they call, among them those that take the shell's own screens
//! to what a picture shows. With these, the crate's other public items, `chat_fixture` and the
//! shell's interfaces, a test that drives the whole window, and the tool, can be built outside the
//! crate. Here too are the words the shell hands its lookups through a table rather than as a
//! literal, which the app's tests across every catalogue read.
//!
//! Each item hands over to the shell's own code unchanged and decides nothing of its own. Where an
//! item draws, the shell's own drawing paints: `harness` and `click` run the window's frames, and
//! the four that draw alone (`drawn_alone_at`, `recorded_alone`, `overlaid_alone`, `badge_alone`)
//! make a frame of their own with the window's fonts, let the shell's code paint one part into it
//! and give back what it painted and recorded. What a notation's screens reach is not here.

use archforge_mof::rows::Rows;
use archforge_mof::{Obj, Store, Uuid};
use archforge_notations::Session;
use archforge_notations::differences::Difference;
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::kinds::{DiagramKind, ModelRow};
use archforge_shell_api::notation_ui::{NotationStates, NotationUi, Row};
use archforge_shell_api::screens::ScreensRegistry;
use egui_kittest::Harness;
use serde_json::Value;

use crate::chat_words::Clock;
use crate::explorer::Rename;
use crate::hold::HoldRefused;
use crate::leaving::Leaving;
use crate::new_project::Dialog;
use crate::project_search::Entry;
use crate::theme::ThemeKind;
use crate::ux::Colour;
use crate::{BranchEntry, CreateError, Services, Shell, VersionEntry, VersionsPage, widgets};

/// The whole window in a harness at the design's frame size, in English and the appearance
/// `theme`, its shell given the notations `notations` and their screens `screens` and no host
/// services, drawn once.
pub fn harness(notations: &'static archforge_notations::Notations, screens: &'static ScreensRegistry, theme: ThemeKind) -> Harness<'static, Shell> {
    crate::i18n::set_language("en");
    let mut shell = Shell::new(Services { ..Services::default() }, notations, screens);
    shell.state.theme = theme;
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    h
}

/// A click of the primary button at `at`, pointer moved there first, and the frames it starts.
pub fn click(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
}

/// The automation ids of the controls the last frame drew, in the order drawn.
pub fn ids(h: &Harness<'static, Shell>) -> Vec<String> {
    h.state().widgets().iter().map(|w| w.id.clone()).collect()
}

/// The name a screen reader says for `node`, as AccessKit gives it the system's: a text's is its
/// words, any other's its label or a field's placeholder.
fn name_of(node: &egui_kittest::kittest::AccessKitNode<'_>) -> Option<String> {
    let name = if node.label_comes_from_value() { node.value() } else { node.label().or_else(|| node.data().placeholder().map(str::to_string)) };
    name.filter(|name| !name.trim().is_empty())
}

/// What a screen reader says of the control `id` in the last frame: its name, whether it is off, and
/// its description, which says why; none when it finds no such control.
pub fn said(h: &Harness<'static, Shell>, id: &str) -> Option<(String, bool, String)> {
    use egui_kittest::kittest::NodeT as _;
    let id = widgets::egui_id(id).accesskit_id();
    let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id)?;
    let node = node.accesskit_node();
    Some((name_of(&node).unwrap_or_default(), node.is_disabled(), node.data().description().unwrap_or_default().to_string()))
}

/// The controls of the last frame that a screen reader finds and cannot say, each by its automation
/// id, or by its role and place where the shell records none: what takes the focus or a click in the
/// accessibility tree, or is recorded and in it, and has no name. What has a name, or is recorded, and
/// no place on the screen is among them too: a screen reader finds nothing under the pointer there;
/// and what takes the focus while it is kept from a screen reader, as a dialog's veil, where Tab would
/// stop on nothing.
///
/// So is what takes the focus or a click, or is recorded, and has no role: a screen reader says its name
/// and not what it is (AR-1020).
///
/// So is a recorded tab, switch, check or choice that a screen reader says as a button, as it does
/// not say whether it is on in the way of its kind (AR-1021).
///
/// Three things without a name are none of these: a surface the shell keeps from a screen reader, such
/// as a dialog's veil ([`widgets::unspoken`]), as long as it is no recorded control; the toolkit's own
/// scroll bar, which is said by its role; and an empty text of no width, which the Markdown preview
/// ends some paragraphs with and nobody can point at.
pub fn unnamed(h: &Harness<'static, Shell>) -> Vec<String> {
    use egui::accesskit::{Action, Role};
    use egui_kittest::kittest::NodeT as _;
    let recorded: std::collections::HashMap<_, &str> =
        h.state().widgets().iter().map(|w| (widgets::egui_id(&w.id).accesskit_id(), w.id.as_str())).collect();
    let stateful: std::collections::HashSet<_> = h
        .state()
        .widgets()
        .iter()
        .filter(|w| ["tab", "toggle", "check", "radio", "option"].contains(&w.kind))
        .map(|w| widgets::egui_id(&w.id).accesskit_id())
        .collect();
    let mut found = Vec::new();
    for node in h.root().children_recursive() {
        let node = node.accesskit_node();
        let (data, id) = (node.data(), recorded.get(&node.locate().0));
        let reached = !node.is_hidden() && (data.supports_action(Action::Focus) || data.supports_action(Action::Click));
        let empty_text = id.is_none() && node.role() == Role::Label && data.bounds().is_some_and(|b| b.width() <= 0.0);
        if !node.is_hidden() && data.bounds().is_none() && (id.is_some() || name_of(&node).is_some()) {
            let what = id.map_or_else(|| format!("{:?} {:?}", node.role(), name_of(&node).unwrap_or_default()), |id| (*id).to_string());
            found.push(format!("{what}, nowhere on the screen"));
        }
        if node.is_hidden() && data.supports_action(Action::Focus) {
            let what = id.map_or_else(|| format!("{:?} at {:?}", node.role(), data.bounds()), |id| (*id).to_string());
            found.push(format!("{what}, which takes the focus unseen"));
        }
        if !node.is_hidden() && node.role() == Role::Unknown && (id.is_some() || reached) {
            let what = id.map_or_else(|| format!("{:?} at {:?}", name_of(&node).unwrap_or_default(), data.bounds()), |id| (*id).to_string());
            found.push(format!("{what}, with no role"));
        }
        if stateful.contains(&node.locate().0) && node.role() == Role::Button {
            let what = id.map_or_else(|| format!("{:?}", node.role()), |id| (*id).to_string());
            found.push(format!("{what}, which says not whether it is on"));
        }
        if (id.is_none() && !reached) || name_of(&node).is_some() || node.role() == Role::ScrollBar || empty_text {
            continue;
        }
        found.push(id.map_or_else(|| format!("{:?} at {:?}", node.role(), data.bounds()), |id| (*id).to_string()));
    }
    found
}

/// Runs `f` with the narrow context over `shell`'s parts, then carries out the requests `f` made,
/// and gives what `f` gave: how a notation's screens are opened from outside the shell.
pub fn cx<R>(shell: &mut Shell, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
    shell.cx(f)
}

/// Makes the session of the project open in `shell`, once per project, as the first frame does.
pub fn adopt_project(shell: &mut Shell) {
    shell.adopt_project();
}

/// The read-only twin of the narrow context over `shell`'s parts.
pub fn cx_ref(shell: &Shell) -> CtxRef<'_> {
    shell.cx_ref()
}

/// What the notations keep between frames in `shell`, to read; [`notation_states`] gives them to
/// change.
pub fn notation_states_of(shell: &Shell) -> &NotationStates {
    &shell.notation_states
}

/// What the notations keep between frames in `shell`, each notation's state by its own type, to
/// change; [`notation_states_of`] reads them.
pub fn notation_states(shell: &mut Shell) -> &mut NotationStates {
    &mut shell.notation_states
}

/// The notations' screens `shell` asks, in the order it was given them.
pub fn notation_uis(shell: &Shell) -> &'static [&'static dyn NotationUi] {
    shell.notation_uis
}

/// The diagram kinds `shell` knows, in the order it was given them.
pub fn kinds(shell: &Shell) -> &'static [&'static dyn DiagramKind] {
    shell.kinds
}

/// Where the last frame drew each control of `shell`, by automation id.
pub fn registry(shell: &Shell) -> &widgets::Registry {
    &shell.registry
}

/// The menu of the bar open in `shell`, if any.
pub fn open_menu(shell: &Shell) -> Option<&'static str> {
    shell.menu_bar.open
}

/// The row of the bar's open menu the keys are on, if any.
pub fn menu_row(shell: &Shell) -> Option<&'static str> {
    shell.menu_bar.row
}

/// Every Model menu row of the kinds `kinds`, each with the kind it is of, then the shared ones, as
/// the table of actions finds them.
pub fn model_rows(kinds: &[&'static dyn DiagramKind]) -> Vec<(Option<&'static str>, &'static ModelRow)> {
    crate::model_menu::rows(kinds).collect()
}

/// The rows the Model menu can show at once, one list per kind of `kinds`.
pub fn model_menus(kinds: &[&'static dyn DiagramKind]) -> Vec<Vec<&'static str>> {
    crate::model_menu::every_menu(kinds)
}

/// The classes that get a kind word of their own among the notations `uis`: those each creates.
pub fn kind_classes(uis: &[&'static dyn NotationUi]) -> Vec<archforge_mof::ClassId> {
    crate::model_words::kinds(uis)
}

/// Gives `shell` the notations `uis` in place of its screens parts', for the tests of what the
/// shell asks the notations it holds.
pub fn set_notation_uis(shell: &mut Shell, uis: &'static [&'static dyn NotationUi]) {
    shell.notation_uis = uis;
}

/// The Diagrams explorer's rows of `shell` with its groups made of `kinds`, within `visits` visits
/// when given: each row's depth, name and count, and whether the walk stopped short.
pub fn diagram_rows(shell: &Shell, kinds: &[&'static dyn DiagramKind], visits: Option<usize>) -> (Vec<(u8, String, usize)>, bool) {
    let Some(session) = shell.session.as_ref() else { return (Vec::new(), false) };
    let tree = match visits {
        Some(visits) => crate::diagrams::rows_within(session.doc(), &shell.diagrams, kinds, visits),
        None => crate::diagrams::rows(session.doc(), &shell.diagrams, kinds),
    };
    (tree.rows.into_iter().map(|r| (r.depth, r.label, r.count)).collect(), tree.cut)
}

/// The inline editor the bar holds the keyboard for, if any.
pub fn menu_held(shell: &Shell) -> Option<egui::Id> {
    shell.menu_bar.held
}

/// The Chat conversations `shell` lets go of, with their labels, until each has ended.
pub fn letting_go(shell: &mut Shell) -> &mut Vec<(String, Option<String>)> {
    &mut shell.chats.letting_go
}

/// Whether the Versions explorer's comparison of current work is on its way.
pub fn comparing(shell: &Shell) -> bool {
    shell.versions.comparing.is_some()
}

/// Whether the read of a changed element's two sides is on its way.
pub fn reading_element(shell: &Shell) -> bool {
    shell.versions.element_reading.is_some()
}

/// The change whose element the centre shows, if one is open.
pub fn opened_change(shell: &Shell) -> Option<&Difference> {
    shell.versions.element.as_ref().map(|opened| &opened.row)
}

/// Whether the centre holds a version's details.
pub fn details_open(shell: &Shell) -> bool {
    shell.versions.details.is_some()
}

/// What the Compare page last found: the two sides it compared (each a version's commit, or none
/// for current work) and their changes, or why they could not be told.
pub fn compare_found(shell: &Shell) -> Option<(&(Option<String>, Option<String>), Result<&[Difference], &str>)> {
    let (key, found, _) = shell.versions.compare_results.found.as_ref()?;
    Some((&key.sides, found.as_ref().map(|changes| changes.as_slice()).map_err(String::as_str)))
}

/// The branches the Versions explorer has read, if any.
pub fn branches(shell: &Shell) -> Option<&[BranchEntry]> {
    shell.versions.branches.as_deref()
}

/// Whether Start a branch here… is offered for the version `commit`.
pub fn branch_offered_at(shell: &Shell, commit: &str) -> bool {
    crate::branch_ask::offered_at(shell, commit)
}

/// Whether the project shown holds unsaved work.
pub fn shown_unsaved(shell: &Shell) -> bool {
    shell.shown_unsaved()
}

/// Why the Model menu's rows are off, in words: the first thing that keeps them off.
pub fn why_model_menu_off(shell: &Shell) -> String {
    crate::model_menu::why_off(shell)
}

/// What a control that is off says while `shell` shows what it shows.
pub fn off_words(shell: &Shell) -> String {
    crate::home::off_words(shell)
}

/// The Models tree's rows for `store`, by the notations `uis`, with the rows opened and the filter
/// of `state`.
pub fn models_rows(uis: &[&'static dyn NotationUi], store: &Store, state: &crate::explorer::State) -> Vec<Row> {
    crate::explorer::rows(uis, store, state)
}

/// The cards of an Effective contents `scene` where the canvas `canvas` shows them, its
/// arrangement wrapped into rows as wide as the canvas (AR-893), read from the scene afresh.
pub fn effective_cards(
    scene: &std::sync::Arc<dyn archforge_shell_api::effective::Arranged>,
    canvas: egui::Rect,
) -> Vec<archforge_shell_api::effective::ResultCard> {
    crate::effective_view::flowed(&mut None, scene, canvas).cards.clone()
}

/// Opens New diagram on the kind `kind`, as the `+` of its group in the Diagrams explorer does.
pub fn open_new_diagram(shell: &mut Shell, kind: &str) {
    let of = shell.kinds.iter().copied().find(|k| k.kind() == kind);
    crate::diagrams::open_new_of(shell, of);
}

/// Takes the nodes `nodes` off the diagram shown, their elements kept in the model.
pub fn unplace(shell: &mut Shell, nodes: Vec<Uuid>) {
    crate::editing::unplace(shell, nodes);
}

/// The description of the element `obj` as its notation keeps it, or nothing.
pub fn description_now(shell: &Shell, obj: Obj) -> String {
    crate::panels::description_now(shell, obj)
}

/// What the skill `s` aims at in a project seen through `view`, as the Skills panel says it, by the
/// notations `uis`.
pub fn skill_target_word(view: &archforge_diagram::ProjectView, uis: &[&'static dyn NotationUi], store: &Store, s: Obj) -> String {
    crate::panels::target_word(view, uis, store, s)
}

/// The search's index of the diagrams and elements of `store`, by the kinds `kinds` and the
/// notations `uis`.
pub fn search_index(kinds: &[&'static dyn DiagramKind], uis: &[&'static dyn NotationUi], store: &Store) -> Vec<Entry> {
    crate::project_search::index(kinds, uis, store)
}

/// Whether the index `shell` holds now lists `label`, the index left as it is.
pub fn search_holds(shell: &Shell, label: &str) -> bool {
    shell.home_search.index.iter().any(|e| e.label == label)
}

/// What the search finds in `index` for `query`: the diagrams, then the elements.
pub fn search_hits<'a>(index: &'a [Entry], query: &str) -> (Vec<&'a Entry>, Vec<&'a Entry>) {
    crate::project_search::hits(index, query)
}

/// Whether a request `method` with `params` from the token of `origin`, in the name of the
/// conversation `conversation`, may go on in `shell`; the refusal in words when not.
pub fn chat_gate(shell: &Shell, origin: Option<&str>, conversation: Option<&str>, method: &str, params: &Value) -> Result<(), String> {
    crate::chat_panel::gate(shell, origin, conversation, method, params)
}

/// A name just made for the element `target`, selected whole so typing replaces it.
pub fn fresh_rename(target: Uuid, text: String) -> Rename {
    Rename::fresh(target, text)
}

/// A session of `rows` as `shell` builds one to take the place of its own.
pub fn build_session(shell: &Shell, rows: &Rows) -> Result<Session, String> {
    shell.build(rows)
}

/// `session` takes the place of `shell`'s session, `repaired` when building it changed the model.
pub fn install_session(shell: &mut Shell, session: Session, repaired: bool) {
    shell.install(session, repaired);
}

/// Whether `shell` lets current work be left for `then`, or what stops it; the proof the shell
/// makes when it does stays inside the shell.
pub fn clear_to_leave(shell: &mut Shell, then: Option<Leaving>) -> Result<(), HoldRefused> {
    shell.clear_to_leave(then).map(|_| ())
}

/// Whether `shell`'s replacement is still waiting for its comparison off the frame, which a test
/// waits out before it counts the frames that follow.
pub fn replacement_comparing(shell: &mut Shell) -> bool {
    shell.comparing()
}

/// Every word a module of the shell hands `tr` through a table rather than as a literal, which a
/// scan of the source cannot find, each list with the name of the module that says it (its file,
/// `src/<name>.rs`): the start cards' texts (`home`), then each module's own list of them.
pub fn word_lists() -> Vec<(&'static str, Vec<&'static str>)> {
    macro_rules! lists {
        ($($name:ident),* $(,)?) => {
            [$((stringify!($name), crate::$name::texts().into_iter().collect::<Vec<&'static str>>())),*]
        };
    }
    let mut all = vec![("home", crate::home::start_texts().collect())];
    all.extend(lists!(workspace, panels, chat_view, appearance, skill_tab, canvas));
    all.extend(lists!(editing, settings_agents));
    all
}

/// Every key the labels for what the metamodel names look up for the notations `uis` among the
/// composition `notations`, each with the index of the metamodel that names it.
pub fn model_words(notations: &archforge_notations::Notations, uis: &[&'static dyn NotationUi]) -> Vec<(u16, String)> {
    crate::model_words::texts(notations, uis)
}

/// The keys of the in-window menu bar's access letters, with the diagram kinds `kinds`: each
/// title's and each row's, once.
pub fn access_keys(kinds: &[&'static dyn DiagramKind]) -> Vec<String> {
    crate::menu_bar::access_keys(kinds)
}

/// The texts the last frame of `h` painted, in order.
fn painted_texts<S>(h: &Harness<'_, S>) -> Vec<String> {
    /// Collects the texts of `s` and of the shapes it holds into `out`.
    fn walk(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

/// What the canvas's own drawing paints and records of the diagram `d` of `session`, with no shell
/// anywhere, as `kind` draws its own figures and `kinds` are asked after it for a card they draw
/// themselves, over an area `width` wide, `overrides` as a drag's preview and `problems` badged:
/// the texts, each id recorded with its rectangle, and how many badges it gave back.
pub fn drawn_alone_at(
    session: &Session,
    d: &str,
    (kind, kinds): (Option<&'static dyn DiagramKind>, &'static [&'static dyn DiagramKind]),
    dark: bool,
    width: f32,
    overrides: &std::collections::BTreeMap<Uuid, egui::Rect>,
    problems: &std::collections::BTreeMap<Obj, Vec<String>>,
) -> (Vec<String>, Vec<(String, egui::Rect)>, usize) {
    let store = session.doc();
    let Some(diagram) = Uuid::parse(d).and_then(|id| store.by_uuid(id)) else { return (Vec::new(), Vec::new(), 0) };
    let grid = crate::canvas::grid(store, session.view(), diagram);
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 700.0));
    let view = crate::canvas::View { origin: area.min, pan: egui::Vec2::ZERO, zoom: 1.0 };
    let badges = std::cell::Cell::new(0);
    let recorded = std::cell::RefCell::new(widgets::Registry::default());
    let mut h = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui(|ui| {
        // The window's fonts are the context's, in place a pass later; nothing else is shared.
        if !ui.ctx().fonts(|f| f.definitions().families.contains_key(&egui::FontFamily::Name("ux-regular".into()))) {
            ui.ctx().set_fonts(crate::fonts::definitions());
            return;
        }
        let scene = crate::canvas::Scene {
            p: crate::ux::palette(dark),
            store,
            notations: session.view(),
            kind,
            kinds,
            diagram,
            view: &view,
            grid: &grid,
            area,
        };
        let live = crate::canvas::Live {
            selection: &[],
            overrides,
            key_status: false,
            looking_only: false,
            renaming: None,
            problems,
            hovered: None,
            end_drag: None,
            segment_drag: None,
            draft: None,
            rename_text: None,
            label_drag: None,
        };
        recorded.borrow_mut().begin_frame();
        let drawn = crate::canvas::draw_scene(ui, &ui.painter().with_clip_rect(area), &scene, live, &mut recorded.borrow_mut());
        badges.set(drawn.badges.len());
    });
    h.run();
    let texts = painted_texts(&h);
    drop(h);
    let at = |r: [f32; 4]| egui::Rect::from_min_max(egui::pos2(r[0], r[1]), egui::pos2(r[2], r[3]));
    let ids = recorded.borrow().entries().iter().map(|e| (e.id.clone(), at(e.rect))).collect();
    (texts, ids, badges.get())
}

/// What `draw` records in `shell`'s registry when it draws once with the window's fonts in a context
/// of its own, away from any window: the ids, in order. The window's own registry is set aside
/// meanwhile and put back.
pub fn recorded_alone(shell: &mut Shell, mut draw: impl FnMut(&mut Shell, &egui::Ui)) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut ids = Vec::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            // The window's fonts are the context's, in place a pass later.
            if !ui.ctx().fonts(|f| f.definitions().families.contains_key(&egui::FontFamily::Name("ux-regular".into()))) {
                ui.ctx().set_fonts(crate::fonts::definitions());
                return;
            }
            let kept = std::mem::take(&mut shell.registry);
            draw(shell, ui);
            ids = std::mem::replace(&mut shell.registry, kept).entries().iter().map(|e| e.id.clone()).collect();
        });
        // Nothing is shown: the fonts' textures go unused.
        out.textures_delta.clear();
    }
    ids
}

/// What `notation` draws over the canvas at `r` of `shell`'s open diagram at `layer`, alone in a
/// frame of its own, in the appearance `dark`: how many shapes it painted and the ids it recorded.
pub fn overlaid_alone(
    shell: &mut Shell,
    notation: &dyn NotationUi,
    layer: archforge_shell_api::notation_ui::Layer,
    r: egui::Rect,
    dark: bool,
) -> (usize, Vec<String>) {
    let view = crate::canvas::View { origin: r.min, pan: shell.canvas.pan, zoom: shell.canvas.zoom };
    let Some(d) = shell.session.as_ref().zip(shell.canvas.active).and_then(|(s, id)| s.doc().by_uuid(id)) else { return (0, Vec::new()) };
    let overrides = std::collections::BTreeMap::new();
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::fonts::definitions());
    // The fonts are in place a pass later; that pass draws nothing.
    let mut warm = ctx.run_ui(egui::RawInput::default(), |_| {});
    warm.textures_delta.clear();
    // Both of the registry's frames emptied, so only what this one records is read.
    shell.registry.begin_frame();
    shell.registry.begin_frame();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1600.0, 1000.0));
    let mut out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |ui| {
        let on = archforge_shell_api::notation_ui::Overlaid { p: crate::ux::palette(dark), r, view, d, overrides: &overrides };
        shell.cx(|cx| notation.canvas_overlay(cx, ui, layer, &on));
    });
    out.textures_delta.clear();
    (out.shapes.len(), shell.widgets().iter().map(|w| w.id.clone()).collect())
}

/// The texts the canvas's problem badge of `element` paints, drawn alone in a frame of its own in
/// `shell`'s appearance, offering a way out or not as `resolvable` says.
pub fn badge_alone(shell: &mut Shell, element: Uuid, resolvable: bool) -> Vec<String> {
    /// Collects the texts of `s` and of the shapes it holds into `out`.
    fn walk(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::fonts::definitions());
    // The fonts are in place a pass later; that pass draws nothing.
    let mut warm = ctx.run_ui(egui::RawInput::default(), |_| {});
    warm.textures_delta.clear();
    let p = crate::ux::palette(shell.state.theme == ThemeKind::Dark);
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        crate::canvas::badge(shell, ui, p, egui::pos2(100.0, 100.0), element, element, &["A problem".to_string()], resolvable);
    });
    out.textures_delta.clear();
    let mut texts = Vec::new();
    out.shapes.iter().for_each(|c| walk(&c.shape, &mut texts));
    texts
}

/// The menus of the shell's own in its one menu slot: Home's sort, recent and pinned menus and the
/// branch menu of the versions.
pub fn shell_menus() -> [archforge_shell_api::notation_ui::MenuId; 4] {
    [crate::home::RECENT_SORT, crate::home::RECENT, crate::home::PINNED, crate::versions::BRANCH_MENU]
}

/// Lets `shell`'s notations drop what their store no longer has, as the shell asks them each frame.
pub fn retain_valid(shell: &mut Shell) {
    if let Some(session) = shell.session.as_ref() {
        shell.notation_states.retain_valid(session.doc(), &shell.canvas);
    }
}

/// Runs the command `id` with `params` on the open project's session through the narrow context
/// ([`cx`]), and gives its answer, or its refusal as the panel says it.
pub fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    crate::panels::run(shell, id, params)
}

/// The time now, in seconds since 1970, as Home's recent list records it.
pub fn now() -> u64 {
    crate::home::now()
}

/// Opens the search with `query` typed, over the open project or on Home.
pub fn open_home_search(shell: &mut Shell, query: &str) {
    crate::home_search::open_with(shell, query);
}

/// Shows `error` as the New project dialog's last creation's failure.
pub fn show_create_failure(dialog: &mut Dialog, error: CreateError) {
    dialog.show_failure(error);
}

/// The canvas's zoom range: its smallest and its largest zoom.
pub const ZOOM_RANGE: (f32, f32) = crate::canvas::ZOOM_RANGE;

/// The diagram the canvas shows, when the store still has it.
pub fn active_diagram(shell: &Shell) -> Option<Obj> {
    crate::canvas::active_diagram(shell)
}

/// A colour `#rrggbb` as the canvas draws it, or none for anything else.
pub fn colour(hex: &str) -> Option<Colour> {
    crate::canvas::colour(hex)
}

/// The step of a frame for deleting conversations: the project's answers to deletions and
/// restorations taken in, a toast whose time is up closed.
pub fn chat_delete_frame(shell: &mut Shell) {
    crate::chat_delete::frame(shell);
}

/// Opens the version chip's list when it can be asked for; a list already open stays as it is.
pub fn open_version_list(shell: &mut Shell) {
    crate::version_chip::open(shell);
}

/// Shows the version `hash`, read `label`, and gives whether it is on its way; a refusal is said
/// as the toast above the toolbar.
pub fn view_version(shell: &mut Shell, hash: String, label: String) -> bool {
    crate::version_chip::view(shell, hash, label)
}

/// A stored time, RFC 3339 in UTC, as the version list says it, local by `clock`.
pub fn version_when(date: &str, clock: Clock) -> String {
    crate::version_chip::when(date, clock)
}

/// A version as a select or a link names it: its date, then what it was described as.
pub fn version_dated(entry: &VersionEntry, clock: Clock) -> String {
    crate::versions::dated(entry, clock)
}

/// Selects the version `entry` and opens its details in the Versions explorer.
pub fn open_version_details(shell: &mut Shell, entry: VersionEntry) {
    crate::version_details::open(shell, entry);
}

/// Compare… from the menu: the Compare page of a version against current work.
pub fn compare_from_menu(shell: &mut Shell) {
    crate::version_details::compare_from_menu(shell);
}

/// Whether the Compare page is open over a version's details.
pub fn compare_open(shell: &Shell) -> bool {
    crate::version_details::compare_open(shell)
}

/// Opens the change `row` in place of a version's details.
pub fn open_change(shell: &mut Shell, row: Difference) {
    crate::change_view::open(shell, row);
}

/// Asks whether to restore a version, given as its commit, when it was saved and what it is
/// called.
pub fn ask_restore(shell: &mut Shell, asked: (String, String, String)) {
    crate::restore_ask::ask(shell, asked);
}

/// The versions the Versions explorer has read, if any.
pub fn versions_page(shell: &Shell) -> Option<&VersionsPage> {
    shell.versions.page.as_ref()
}

/// The changes of current work the Versions explorer shows, from its last comparison.
pub fn changes(shell: &Shell) -> &[Difference] {
    &shell.versions.changes
}

/// Whether a comparison of what is shown now has finished, and none is on its way.
pub fn changes_settled(shell: &Shell) -> bool {
    crate::versions::settled(shell)
}

/// Whether a read of versions, of their steps or of a version to show, or a comparison of one, is
/// still on its way.
pub fn reading_versions(shell: &Shell) -> bool {
    let v = &shell.versions;
    v.reading.is_some()
        || v.element_reading.is_some()
        || v.details_comparing.is_some()
        || v.details_reading.is_some()
        || v.compare_results.reading.is_some()
        || v.compare_results.comparing.is_some()
        || shell.version_list.steps.reading.is_some()
        || shell.loads.waiting()
}
