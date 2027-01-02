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

pub fn click(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
}

pub fn a_while_later(h: &mut Harness<'static, Shell>) {
    let now = h.ctx.input(|i| i.time);
    h.input_mut().time = Some(now + 1.0);
    h.step();
    h.input_mut().time = None;
}

pub fn ids(h: &Harness<'static, Shell>) -> Vec<String> {
    h.state().widgets().iter().map(|w| w.id.clone()).collect()
}

fn name_of(node: &egui_kittest::kittest::AccessKitNode<'_>) -> Option<String> {
    let name = if node.label_comes_from_value() { node.value() } else { node.label().or_else(|| node.data().placeholder().map(str::to_string)) };
    name.filter(|name| !name.trim().is_empty())
}

pub fn said(h: &Harness<'static, Shell>, id: &str) -> Option<(String, bool, String)> {
    use egui_kittest::kittest::NodeT as _;
    let id = widgets::egui_id(id).accesskit_id();
    let node = h.root().children_recursive().find(|n| n.accesskit_node().locate().0 == id)?;
    let node = node.accesskit_node();
    Some((name_of(&node).unwrap_or_default(), node.is_disabled(), node.data().description().unwrap_or_default().to_string()))
}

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

pub fn cx<R>(shell: &mut Shell, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
    shell.cx(f)
}

pub fn adopt_project(shell: &mut Shell) {
    shell.adopt_project();
}

pub fn cx_ref(shell: &Shell) -> CtxRef<'_> {
    shell.cx_ref()
}

pub fn notation_states_of(shell: &Shell) -> &NotationStates {
    &shell.notation_states
}

pub fn notation_states(shell: &mut Shell) -> &mut NotationStates {
    &mut shell.notation_states
}

pub fn notation_uis(shell: &Shell) -> &'static [&'static dyn NotationUi] {
    shell.notation_uis
}

pub fn kinds(shell: &Shell) -> &'static [&'static dyn DiagramKind] {
    shell.kinds
}

pub fn registry(shell: &Shell) -> &widgets::Registry {
    &shell.registry
}

pub fn open_menu(shell: &Shell) -> Option<&'static str> {
    shell.menu_bar.open
}

pub fn menu_row(shell: &Shell) -> Option<&'static str> {
    shell.menu_bar.row
}

pub fn model_rows(kinds: &[&'static dyn DiagramKind]) -> Vec<(Option<&'static str>, &'static ModelRow)> {
    crate::model_menu::rows(kinds).collect()
}

pub fn model_menus(kinds: &[&'static dyn DiagramKind]) -> Vec<Vec<&'static str>> {
    crate::model_menu::every_menu(kinds)
}

pub fn kind_classes(uis: &[&'static dyn NotationUi]) -> Vec<archforge_mof::ClassId> {
    crate::model_words::kinds(uis)
}

pub fn set_notation_uis(shell: &mut Shell, uis: &'static [&'static dyn NotationUi]) {
    shell.notation_uis = uis;
}

pub fn diagram_rows(shell: &Shell, kinds: &[&'static dyn DiagramKind], visits: Option<usize>) -> (Vec<(u8, String, usize)>, bool) {
    let Some(session) = shell.session.as_ref() else { return (Vec::new(), false) };
    let tree = match visits {
        Some(visits) => crate::diagrams::rows_within(session.doc(), &shell.diagrams, kinds, visits),
        None => crate::diagrams::rows(session.doc(), &shell.diagrams, kinds),
    };
    (tree.rows.into_iter().map(|r| (r.depth, r.label, r.count)).collect(), tree.cut)
}

pub fn menu_held(shell: &Shell) -> Option<egui::Id> {
    shell.menu_bar.held
}

pub fn letting_go(shell: &mut Shell) -> &mut Vec<(String, Option<String>)> {
    &mut shell.chats.letting_go
}

pub fn comparing(shell: &Shell) -> bool {
    shell.versions.comparing.is_some()
}

pub fn reading_element(shell: &Shell) -> bool {
    shell.versions.element_reading.is_some()
}

pub fn opened_change(shell: &Shell) -> Option<&Difference> {
    shell.versions.element.as_ref().map(|opened| &opened.row)
}

pub fn details_open(shell: &Shell) -> bool {
    shell.versions.details.is_some()
}

pub fn compare_found(shell: &Shell) -> Option<(&(Option<String>, Option<String>), Result<&[Difference], &str>)> {
    let (key, found, _) = shell.versions.compare_results.found.as_ref()?;
    Some((&key.sides, found.as_ref().map(|changes| changes.as_slice()).map_err(String::as_str)))
}

pub fn branches(shell: &Shell) -> Option<&[BranchEntry]> {
    shell.versions.branches.as_deref()
}

pub fn branch_offered_at(shell: &Shell, commit: &str) -> bool {
    crate::branch_ask::offered_at(shell, commit)
}

pub fn shown_unsaved(shell: &Shell) -> bool {
    shell.shown_unsaved()
}

pub fn why_model_menu_off(shell: &Shell) -> String {
    crate::model_menu::why_off(shell)
}

pub fn off_words(shell: &Shell) -> String {
    crate::home::off_words(shell)
}

pub fn models_rows(uis: &[&'static dyn NotationUi], store: &Store, state: &crate::explorer::State) -> Vec<Row> {
    crate::explorer::rows(uis, store, state)
}

pub fn effective_cards(
    scene: &std::sync::Arc<dyn archforge_shell_api::effective::Arranged>,
    canvas: egui::Rect,
) -> Vec<archforge_shell_api::effective::ResultCard> {
    crate::effective_view::flowed(&mut None, scene, canvas).cards.clone()
}

pub fn open_new_diagram(shell: &mut Shell, kind: &str) {
    let of = shell.kinds.iter().copied().find(|k| k.kind() == kind);
    crate::diagrams::open_new_of(shell, of);
}

pub fn unplace(shell: &mut Shell, nodes: Vec<Uuid>) {
    crate::editing::unplace(shell, nodes);
}

pub fn description_now(shell: &Shell, obj: Obj) -> String {
    crate::panels::description_now(shell, obj)
}

pub fn skill_target_word(view: &archforge_diagram::ProjectView, uis: &[&'static dyn NotationUi], store: &Store, s: Obj) -> String {
    crate::panels::target_word(view, uis, store, s)
}

pub fn search_index(kinds: &[&'static dyn DiagramKind], uis: &[&'static dyn NotationUi], store: &Store) -> Vec<Entry> {
    crate::project_search::index(kinds, uis, store)
}

pub fn search_holds(shell: &Shell, label: &str) -> bool {
    shell.home_search.index.iter().any(|e| e.label == label)
}

pub fn search_hits<'a>(index: &'a [Entry], query: &str) -> (Vec<&'a Entry>, Vec<&'a Entry>) {
    crate::project_search::hits(index, query)
}

pub fn chat_gate(shell: &Shell, origin: Option<&str>, conversation: Option<&str>, method: &str, params: &Value) -> Result<(), String> {
    crate::chat_panel::gate(shell, origin, conversation, method, params)
}

pub fn fresh_rename(target: Uuid, text: String) -> Rename {
    Rename::fresh(target, text)
}

pub fn build_session(shell: &Shell, rows: &Rows) -> Result<Session, String> {
    shell.build(rows)
}

pub fn install_session(shell: &mut Shell, session: Session, repaired: bool) {
    shell.install(session, repaired);
}

pub fn clear_to_leave(shell: &mut Shell, then: Option<Leaving>) -> Result<(), HoldRefused> {
    shell.clear_to_leave(then).map(|_| ())
}

pub fn replacement_comparing(shell: &mut Shell) -> bool {
    shell.comparing()
}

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

pub fn model_words(notations: &archforge_notations::Notations, uis: &[&'static dyn NotationUi]) -> Vec<(u16, String)> {
    crate::model_words::texts(notations, uis)
}

pub fn access_keys(kinds: &[&'static dyn DiagramKind]) -> Vec<String> {
    crate::menu_bar::access_keys(kinds)
}

fn painted_texts<S>(h: &Harness<'_, S>) -> Vec<String> {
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

pub fn recorded_alone(shell: &mut Shell, mut draw: impl FnMut(&mut Shell, &egui::Ui)) -> Vec<String> {
    let ctx = egui::Context::default();
    let mut ids = Vec::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            if !ui.ctx().fonts(|f| f.definitions().families.contains_key(&egui::FontFamily::Name("ux-regular".into()))) {
                ui.ctx().set_fonts(crate::fonts::definitions());
                return;
            }
            let kept = std::mem::take(&mut shell.registry);
            draw(shell, ui);
            ids = std::mem::replace(&mut shell.registry, kept).entries().iter().map(|e| e.id.clone()).collect();
        });
        out.textures_delta.clear();
    }
    ids
}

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
    let mut warm = ctx.run_ui(egui::RawInput::default(), |_| {});
    warm.textures_delta.clear();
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

pub fn badge_alone(shell: &mut Shell, element: Uuid, resolvable: bool) -> Vec<String> {
    fn walk(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let ctx = egui::Context::default();
    ctx.set_fonts(crate::fonts::definitions());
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

pub fn shell_menus() -> [archforge_shell_api::notation_ui::MenuId; 4] {
    [crate::home::RECENT_SORT, crate::home::RECENT, crate::home::PINNED, crate::versions::BRANCH_MENU]
}

pub fn retain_valid(shell: &mut Shell) {
    if let Some(session) = shell.session.as_ref() {
        shell.notation_states.retain_valid(session.doc(), &shell.canvas);
    }
}

pub fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    crate::panels::run(shell, id, params)
}

pub fn now() -> u64 {
    crate::home::now()
}

pub fn open_home_search(shell: &mut Shell, query: &str) {
    crate::home_search::open_with(shell, query);
}

pub fn show_create_failure(dialog: &mut Dialog, error: CreateError) {
    dialog.show_failure(error);
}

pub const ZOOM_RANGE: (f32, f32) = crate::canvas::ZOOM_RANGE;

pub fn active_diagram(shell: &Shell) -> Option<Obj> {
    crate::canvas::active_diagram(shell)
}

pub fn colour(hex: &str) -> Option<Colour> {
    crate::canvas::colour(hex)
}

pub fn chat_delete_frame(shell: &mut Shell) {
    crate::chat_delete::frame(shell);
}

pub fn open_version_list(shell: &mut Shell) {
    crate::version_chip::open(shell);
}

pub fn view_version(shell: &mut Shell, hash: String, label: String) -> bool {
    crate::version_chip::view(shell, hash, label)
}

pub fn version_when(date: &str, clock: Clock) -> String {
    crate::version_chip::when(date, clock)
}

pub fn version_dated(entry: &VersionEntry, clock: Clock) -> String {
    crate::versions::dated(entry, clock)
}

pub fn open_version_details(shell: &mut Shell, entry: VersionEntry) {
    crate::version_details::open(shell, entry);
}

pub fn compare_from_menu(shell: &mut Shell) {
    crate::version_details::compare_from_menu(shell);
}

pub fn compare_open(shell: &Shell) -> bool {
    crate::version_details::compare_open(shell)
}

pub fn open_change(shell: &mut Shell, row: Difference) {
    crate::change_view::open(shell, row);
}

pub fn ask_restore(shell: &mut Shell, asked: (String, String, String)) {
    crate::restore_ask::ask(shell, asked);
}

pub fn versions_page(shell: &Shell) -> Option<&VersionsPage> {
    shell.versions.page.as_ref()
}

pub fn changes(shell: &Shell) -> &[Difference] {
    &shell.versions.changes
}

pub fn changes_settled(shell: &Shell) -> bool {
    crate::versions::settled(shell)
}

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
