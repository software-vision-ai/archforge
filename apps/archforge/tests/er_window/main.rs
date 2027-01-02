#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use egui_kittest::Harness;

use archforge_er_ui::snapshot::{
    er_checks, er_connect, er_indexes, er_keys, er_kind, er_objects, er_place, er_relation, er_said, er_state, er_table, er_types, er_ui,
};
use archforge_ui_egui::testing::{a_while_later, click, ids};
use archforge_ui_egui::theme::ThemeKind;
use archforge_ui_egui::{Picked, Services, Shell};
use archforge_uml_ui::snapshot::{
    uml_classifier, uml_inline, uml_nary, uml_package_nav, uml_panel, uml_profiles, uml_relate, uml_sets, uml_state, uml_stereotypes, uml_templates,
    uml_ui,
};

static SCREENS: archforge_shell_api::screens::ScreensRegistry =
    archforge_shell_api::screens::ScreensRegistry::new(&[archforge_er_ui::ER, archforge_uml_ui::UML]);

fn problems_all(
    uis: &[&'static dyn archforge_shell_api::notation_ui::NotationUi],
    store: &archforge_mof::Store,
) -> Vec<archforge_shell_api::notation_ui::Problem> {
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let history = u64::MAX - CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut out = Vec::new();
    for ui in uis {
        ui.problems(uis, store, archforge_engine::Revision { history, revision: 0 }, &mut out);
    }
    out
}

fn problems_by_element(
    uis: &[&'static dyn archforge_shell_api::notation_ui::NotationUi],
    store: &archforge_mof::Store,
) -> std::collections::BTreeMap<archforge_mof::Obj, Vec<String>> {
    let mut out: std::collections::BTreeMap<archforge_mof::Obj, Vec<String>> = std::collections::BTreeMap::new();
    for p in problems_all(uis, store) {
        out.entry(p.element).or_default().push(p.text);
    }
    out
}

fn canvas_words() -> impl Iterator<Item = &'static str> {
    archforge_ui_egui::testing::word_lists().into_iter().find(|(name, _)| *name == "canvas").map(|(_, words)| words).unwrap_or_default().into_iter()
}

mod canvas;
mod edits_in_properties;
mod escape;
mod model_menu;
mod notations;
mod properties;
mod spoken;
mod undo_in_names;
mod words;

fn er_of(shell: &Shell) -> &er_state::ErState {
    er_state::er(archforge_ui_egui::testing::notation_states_of(shell)).expect("the shell's notations hold ER")
}

fn er_of_mut(shell: &mut Shell) -> &mut er_state::ErState {
    er_state::er_mut(archforge_ui_egui::testing::notation_states(shell)).expect("the shell's notations hold ER")
}

fn uml_of(shell: &Shell) -> &uml_state::UmlState {
    uml_state::uml(archforge_ui_egui::testing::notation_states_of(shell)).expect("the shell's notations hold UML")
}

fn uml_of_mut(shell: &mut Shell) -> &mut uml_state::UmlState {
    uml_state::uml_mut(archforge_ui_egui::testing::notation_states(shell)).expect("the shell's notations hold UML")
}

fn harness(theme: ThemeKind) -> Harness<'static, Shell> {
    archforge_ui_egui::testing::harness(&archforge_notations::NOTATIONS, &SCREENS, theme)
}

struct SaveAnswer(std::sync::mpsc::Sender<Result<archforge_ui_egui::Saved, archforge_ui_egui::SaveError>>);

impl SaveAnswer {
    fn send(
        &self,
        answer: Result<bool, archforge_ui_egui::SaveError>,
    ) -> Result<(), std::sync::mpsc::SendError<Result<archforge_ui_egui::Saved, archforge_ui_egui::SaveError>>> {
        self.0.send(
            answer
                .map(|made| if made { archforge_ui_egui::Saved::Version { hash: Some("abc".into()) } } else { archforge_ui_egui::Saved::NothingNew }),
        )
    }
}

#[derive(Default)]
struct SavingHost {
    version_limits: std::sync::Mutex<Vec<usize>>,
    written: std::sync::Mutex<Vec<(std::path::PathBuf, archforge_mof::rows::Rows)>>,
    saves: std::sync::Mutex<Vec<SaveAnswer>>,
    write_error: std::sync::Mutex<Option<String>>,
    descriptions: std::sync::Mutex<Vec<Option<String>>>,
    saved_by: std::sync::Mutex<Vec<archforge_ui_egui::SavedBy>>,
    opens: std::sync::Mutex<Vec<(std::path::PathBuf, std::sync::mpsc::Sender<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>>)>>,
    opened_on: std::sync::Mutex<Vec<Option<String>>>,
    closed: std::sync::Mutex<Vec<std::path::PathBuf>>,
    closings: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<(), String>>>>,
    discarded: std::sync::Mutex<Vec<std::path::PathBuf>>,
    unwritten: std::sync::Mutex<Vec<std::path::PathBuf>>,
    branch_deletes: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<Vec<archforge_mof::Uuid>, archforge_ui_egui::BranchNotDeleted>>>>,
    branch_makes: std::sync::Mutex<Vec<(String, std::sync::mpsc::Sender<Result<(), archforge_ui_egui::BranchRefused>>)>>,
    branch_starts: std::sync::Mutex<Vec<Option<String>>>,
    branch_renames: std::sync::Mutex<Vec<(String, String, std::sync::mpsc::Sender<Result<(), archforge_ui_egui::BranchRefused>>)>>,
    branch_counts: std::sync::Mutex<Vec<(String, std::sync::mpsc::Sender<Result<archforge_ui_egui::BranchCounts, String>>)>>,
    reads: std::sync::Mutex<Vec<(String, ReadAnswer)>>,
    branch_version_reads: std::sync::Mutex<Vec<(String, String)>>,
    version_reads: std::sync::Mutex<Vec<std::sync::mpsc::Sender<Result<archforge_ui_egui::VersionsPage, String>>>>,
    version_asks: std::sync::Mutex<Vec<Option<String>>>,
    branch_now: std::sync::Mutex<Option<String>>,
    branch_list: std::sync::Mutex<Option<Result<Vec<archforge_ui_egui::BranchEntry>, String>>>,
    branch_cut: std::sync::Mutex<bool>,
    branch_held: std::sync::Mutex<Option<Vec<std::sync::mpsc::Sender<Result<(Vec<archforge_ui_egui::BranchEntry>, bool), String>>>>>,
    branch_reads: std::sync::Mutex<usize>,
    restores: std::sync::Mutex<Vec<RestoreEnds>>,
    restore_dates: std::sync::Mutex<Vec<(String, String)>>,
    switches: std::sync::Mutex<Vec<SwitchEnds>>,
    switch_refused: std::sync::Mutex<Option<String>>,
}

#[expect(dead_code, reason = "the host keeps each branch switch's ends; no test here answers a switch")]
struct SwitchEnds {
    branch: String,
    check: ReadAnswer,
    unsaved: std::sync::Arc<std::sync::atomic::AtomicBool>,
    moved: RestoreEnds,
}

type RestoreEnds = (std::sync::mpsc::Sender<Result<(), archforge_ui_egui::replace::JobFailure>>, std::sync::mpsc::Sender<Result<bool, String>>);

type ReadAnswer = std::sync::mpsc::Sender<archforge_ui_egui::VersionRead>;

impl archforge_ui_egui::ProjectHost for SavingHost {
    fn restore_job(
        &self,
        _project: &std::path::Path,
        _commit: String,
        (saved_at, before_at): (String, String),
        _by: archforge_ui_egui::SavedBy,
        _repair: archforge_ui_egui::Repair,
    ) -> archforge_ui_egui::replace::Job {
        let (answer, answers) = std::sync::mpsc::channel();
        let (reading, readings) = std::sync::mpsc::channel();
        self.restore_dates.lock().unwrap().push((saved_at, before_at));
        self.restores.lock().unwrap().push((answer, reading));
        archforge_ui_egui::replace::Job { run: Box::new(move || answers), read_back: Box::new(move || readings) }
    }

    fn current_branch(&self, _project: &std::path::Path) -> Option<String> {
        self.branch_now.lock().unwrap().clone()
    }

    fn branches(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(Vec<archforge_ui_egui::BranchEntry>, bool), String>> {
        *self.branch_reads.lock().unwrap() += 1;
        let (tx, rx) = std::sync::mpsc::channel();
        if let Some(held) = self.branch_held.lock().unwrap().as_mut() {
            held.push(tx);
            return rx;
        }
        let listed = self.branch_list.lock().unwrap().clone().unwrap_or(Ok(Vec::new()));
        let _ = tx.send(listed.map(|l| (l, *self.branch_cut.lock().unwrap())));
        rx
    }

    fn begin_branch_switch(&self, _project: &std::path::Path, branch: String) -> Result<archforge_ui_egui::BranchSwitch, String> {
        if let Some(why) = self.switch_refused.lock().unwrap().take() {
            return Err(why);
        }
        let (check, read) = std::sync::mpsc::channel();
        let unsaved = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (answer, answers) = std::sync::mpsc::channel();
        let (reading, readings) = std::sync::mpsc::channel();
        self.switches.lock().unwrap().push(SwitchEnds { branch, check, unsaved: unsaved.clone(), moved: (answer, reading) });
        Ok(archforge_ui_egui::BranchSwitch {
            read,
            unsaved,
            job: archforge_ui_egui::replace::Job { run: Box::new(move || answers), read_back: Box::new(move || readings) },
        })
    }

    fn read_version(&self, _project: &std::path::Path, commit: String) -> std::sync::mpsc::Receiver<archforge_ui_egui::VersionRead> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.reads.lock().unwrap().push((commit, tx));
        rx
    }

    fn read_branch_version(
        &self,
        project: &std::path::Path,
        branch: &str,
        commit: String,
    ) -> std::sync::mpsc::Receiver<archforge_ui_egui::VersionRead> {
        self.branch_version_reads.lock().unwrap().push((branch.to_string(), commit.clone()));
        self.read_version(project, commit)
    }

    fn create(
        &self,
        _folder: &std::path::Path,
        _name: &str,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        std::sync::mpsc::channel().1
    }

    fn versions(
        &self,
        _project: &std::path::Path,
        after: Option<String>,
        limit: usize,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::VersionsPage, String>> {
        self.version_asks.lock().unwrap().push(after);
        let (tx, rx) = std::sync::mpsc::channel();
        self.version_limits.lock().unwrap().push(limit);
        self.version_reads.lock().unwrap().push(tx);
        rx
    }

    fn delete_branch(
        &self,
        _path: &std::path::Path,
        _branch: &str,
    ) -> std::sync::mpsc::Receiver<Result<Vec<archforge_mof::Uuid>, archforge_ui_egui::BranchNotDeleted>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_deletes.lock().unwrap().push(tx);
        rx
    }

    fn branch_name(&self, typed: &str) -> Result<String, String> {
        Some(typed.trim().to_lowercase().replace(' ', "-")).filter(|s| !s.is_empty()).ok_or_else(|| archforge_ui_egui::i18n::tr("Enter a name."))
    }

    fn create_branch(
        &self,
        _path: &std::path::Path,
        name: &str,
        start: Option<&str>,
    ) -> std::sync::mpsc::Receiver<Result<(), archforge_ui_egui::BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_starts.lock().unwrap().push(start.map(str::to_string));
        self.branch_makes.lock().unwrap().push((name.to_string(), tx));
        rx
    }

    fn branch_counts(&self, _path: &std::path::Path, branch: &str) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::BranchCounts, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_counts.lock().unwrap().push((branch.to_string(), tx));
        rx
    }

    fn rename_branch(
        &self,
        _path: &std::path::Path,
        from: &str,
        to: &str,
    ) -> std::sync::mpsc::Receiver<Result<(), archforge_ui_egui::BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.branch_renames.lock().unwrap().push((from.to_string(), to.to_string(), tx));
        rx
    }

    fn open(&self, path: &std::path::Path) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.opens.lock().unwrap().push((path.to_path_buf(), tx));
        rx
    }

    fn open_on(
        &self,
        path: &std::path::Path,
        branch: Option<&str>,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Opened, archforge_ui_egui::CreateError>> {
        self.opened_on.lock().unwrap().push(branch.map(str::to_string));
        self.open(path)
    }

    fn write(&self, project: &std::path::Path, rows: archforge_mof::rows::Rows) {
        self.written.lock().unwrap().push((project.to_path_buf(), rows));
    }

    fn write_model(&self, project: &std::path::Path, model: archforge_mof::Frozen, notations: &'static archforge_notations::Notations) {
        let (tables, junctions) = notations.storage();
        let rows = std::thread::spawn(move || model.rows(&tables, &junctions)).join().unwrap().unwrap();
        self.write(project, rows);
    }

    fn writing(&self, _project: &std::path::Path) -> archforge_ui_egui::Writing {
        archforge_ui_egui::Writing { pending: false, error: self.write_error.lock().unwrap().clone().map(archforge_ui_egui::WriteError::Failed) }
    }

    fn close(&self, project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.closed.lock().unwrap().push(project.to_path_buf());
        let (tx, rx) = std::sync::mpsc::channel();
        self.closings.lock().unwrap().push(tx);
        rx
    }

    fn discard_and_close(&self, project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.discarded.lock().unwrap().push(project.to_path_buf());
        let (tx, rx) = std::sync::mpsc::channel();
        self.closings.lock().unwrap().push(tx);
        rx
    }

    fn close_without_writing(&self, project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        self.unwritten.lock().unwrap().push(project.to_path_buf());
        let (tx, rx) = std::sync::mpsc::channel();
        self.closings.lock().unwrap().push(tx);
        rx
    }

    fn save(
        &self,
        project: &std::path::Path,
        description: Option<String>,
        by: archforge_ui_egui::SavedBy,
    ) -> std::sync::mpsc::Receiver<Result<archforge_ui_egui::Saved, archforge_ui_egui::SaveError>> {
        assert_eq!(project, std::path::Path::new("/tmp/Commerce platform.archforge"), "the save names the open project");
        self.descriptions.lock().unwrap().push(description);
        self.saved_by.lock().unwrap().push(by);
        let (tx, rx) = std::sync::mpsc::channel();
        self.saves.lock().unwrap().push(SaveAnswer(tx));
        rx
    }
}

fn saving_harness(opened: Option<archforge_ui_egui::Opened>, picked: Option<&str>) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>) {
    archforge_ui_egui::i18n::set_language("en");
    let host = std::sync::Arc::new(SavingHost::default());
    let picked = picked.map(std::path::PathBuf::from);
    let services = Services {
        projects: Some(host.clone()),
        ids: Some(test_ids()),
        pick_project: Some(std::sync::Arc::new(move |_| Picked::at_once(picked.clone()))),
        ..Services::default()
    };
    let mut shell = Shell::new(services, &archforge_notations::NOTATIONS, &SCREENS);
    if let Some(opened) = opened {
        shell.open_project(opened);
    }
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1120.0)).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run_steps(4);
    (h, host)
}

fn commerce() -> archforge_ui_egui::Opened {
    archforge_ui_egui::Opened { name: "Commerce platform".into(), path: "/tmp/Commerce platform.archforge".into(), ..Default::default() }
}

fn dirty(h: &Harness<'static, Shell>) -> bool {
    h.state().session.as_ref().unwrap().is_dirty()
}

fn described_project(theme: ThemeKind) -> (Harness<'static, Shell>, std::sync::Arc<SavingHost>, archforge_mof::Uuid, archforge_mof::Uuid) {
    let (mut h, host) = saving_harness(Some(commerce()), None);
    h.state_mut().state.theme = theme;
    let (class, table) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
        let pkg = id(s.execute("uml.package.add", &serde_json::json!({ "name": "sales" })).unwrap().value);
        let class = id(s.execute("uml.class.add", &serde_json::json!({ "package": pkg.to_string(), "name": "Order" })).unwrap().value);
        let schema = id(s.execute("er.schema.add", &serde_json::json!({ "name": "shop" })).unwrap().value);
        let table = id(s.execute("er.entity.add", &serde_json::json!({ "schema": schema.to_string(), "name": "customer" })).unwrap().value);
        (class, table)
    };
    h.run_steps(2);
    h.state_mut().save();
    host.saves.lock().unwrap().pop().unwrap().send(Ok(true)).unwrap();
    h.run_steps(2);
    assert!(!dirty(&h), "saved before the description is typed");
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    (h, host, class, table)
}

fn workspace_harness(theme: ThemeKind, size: egui::Vec2) -> Harness<'static, Shell> {
    archforge_ui_egui::i18n::set_language("en");
    let mut shell = Shell::new(Services { ids: Some(test_ids()), ..Services::default() }, &archforge_notations::NOTATIONS, &SCREENS);
    shell.state.theme = theme;
    shell.open_project(archforge_ui_egui::Opened {
        name: "Commerce platform".into(),
        path: "/tmp/Commerce platform.archforge".into(),
        ..Default::default()
    });
    let mut h = Harness::builder().with_size(size).with_step_dt(1.0 / 60.0).with_max_steps(32).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    h
}

fn test_ids() -> std::sync::Arc<dyn Fn() -> archforge_mof::Uuid + Send + Sync> {
    let n = std::sync::atomic::AtomicU64::new(0);
    std::sync::Arc::new(move || {
        let i = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        let mut r = [0u8; 10];
        r[2..].copy_from_slice(&i.to_be_bytes());
        archforge_mof::Uuid::v7(1_761_670_800_000, r)
    })
}

fn rect_of(h: &Harness<'static, Shell>, id: &str) -> egui::Rect {
    let w = h.state().widgets().iter().find(|w| w.id == id).unwrap_or_else(|| panic!("no control {id}"));
    egui::Rect::from_min_max(egui::pos2(w.rect[0], w.rect[1]), egui::pos2(w.rect[2], w.rect[3]))
}

fn menu_harness(theme: ThemeKind, project: bool) -> Harness<'static, Shell> {
    let mut h = if project { workspace_harness(theme, egui::vec2(1600.0, 1000.0)) } else { harness(theme) };
    h.state_mut().in_window_menu = true;
    h.run();
    h
}

fn click_menu(h: &mut Harness<'static, Shell>, id: &str) {
    let at = rect_of(h, id).center();
    click(h, at);
}

fn menu_ids(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h).into_iter().filter(|i| i.starts_with("strip.menu.")).collect()
}

fn key(h: &mut Harness<'static, Shell>, key: egui::Key, modifiers: egui::Modifiers) {
    h.key_down_modifiers(modifiers, key);
    h.key_up_modifiers(modifiers, key);
    h.run();
}

const NOT_ALONE: [egui::Modifiers; 5] = [
    egui::Modifiers::SHIFT,
    egui::Modifiers::ALT,
    egui::Modifiers::CTRL,
    egui::Modifiers::MAC_CMD.plus(egui::Modifiers::COMMAND),
    egui::Modifiers::CTRL.plus(egui::Modifiers::COMMAND),
];

fn schema_names(h: &Harness<'static, Shell>) -> Vec<String> {
    let s = h.state().session.as_ref().unwrap();
    let st = s.doc();
    st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_er::SCHEMA)).map(|o| archforge_core::name_of(st, o)).collect()
}

fn reached_in_properties(h: &mut Harness<'static, Shell>, id: &str) -> egui::Pos2 {
    let mut down = true;
    for _ in 0..120 {
        let body = h.state().panels.body.expect("the Properties body");
        let at = h.state().widgets().iter().find(|w| w.id == id).map(|w| egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0));
        if let Some(at) = at.filter(|at| body.contains(*at)) {
            return at;
        }
        let before = h.state().panels.scroll;
        h.event(egui::Event::PointerMoved(body.center()));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, if down { -120.0 } else { 120.0 }),
            modifiers: egui::Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
        });
        h.run();
        if (h.state().panels.scroll - before).abs() < 0.5 {
            assert!(down, "no control {id} in reach of the wheel in Properties");
            down = false;
        }
    }
    panic!("no control {id} in reach of the wheel in Properties");
}

fn in_view(h: &Harness<'static, Shell>, id: &str) -> Option<egui::Pos2> {
    let body = h.state().panels.body?;
    let w = h.state().widgets().iter().find(|w| w.id == id)?;
    Some(egui::pos2((w.rect[0] + w.rect[2]) / 2.0, (w.rect[1] + w.rect[3]) / 2.0)).filter(|at| body.contains(*at))
}

fn wheel_properties(h: &mut Harness<'static, Shell>, dy: f32) {
    let body = h.state().panels.body.expect("the Properties body");
    h.event(egui::Event::PointerMoved(body.center()));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, dy),
        modifiers: egui::Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    h.run();
}

fn table_harness() -> (Harness<'static, Shell>, String) {
    table_harness_in(ThemeKind::Light)
}

fn table_harness_in(theme: ThemeKind) -> (Harness<'static, Shell>, String) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1120.0));
    let (schema, customer) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let schema = id(s.execute("er.schema.add", &serde_json::json!({ "name": "Shop" })).unwrap().value);
        let customer = id(s.execute("er.entity.add", &serde_json::json!({ "schema": schema, "name": "Customer" })).unwrap().value);
        s.execute("er.attribute.add", &serde_json::json!({ "entity": customer, "name": "customer_id", "type": "BIGINT", "primary_key": true }))
            .unwrap();
        s.execute("er.attribute.add", &serde_json::json!({ "entity": customer, "name": "email", "type": "TEXT" })).unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [customer] })).unwrap();
        (schema, customer)
    };
    let _ = schema;
    h.run();
    (h, customer)
}

fn diagram_harness() -> (Harness<'static, Shell>, String, String) {
    diagram_harness_in(ThemeKind::Light)
}

fn diagram_harness_in(theme: ThemeKind) -> (Harness<'static, Shell>, String, String) {
    let (mut h, customer) = table_harness_in(theme);
    let diagram = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let st = s.doc();
        let schema = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::SCHEMA)).unwrap()).unwrap().to_string();
        let order = id(s.execute("er.entity.add", &serde_json::json!({ "schema": schema, "name": "Order" })).unwrap().value);
        s.execute("er.attribute.add", &serde_json::json!({ "entity": order, "name": "order_id", "type": "BIGINT", "primary_key": true })).unwrap();
        let places = id(s
            .execute("er.relationship.add", &serde_json::json!({ "from": customer, "to": order, "name": "places", "create_foreign_key": true }))
            .unwrap()
            .value);
        let diagram = id(s
            .execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop schema" }))
            .unwrap()
            .value);
        let c = id(s
            .execute(
                "diagram.place",
                &serde_json::json!({ "diagram": diagram, "element": customer, "x": 100, "y": 100, "width": 240, "height": 166 }),
            )
            .unwrap()
            .value);
        let o = id(s
            .execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": order, "x": 500, "y": 100, "width": 240, "height": 166 }))
            .unwrap()
            .value);
        let edge =
            id(s.execute("diagram.connect", &serde_json::json!({ "diagram": diagram, "element": places, "source": c, "target": o })).unwrap().value);
        s.execute("diagram.label", &serde_json::json!({ "edge": edge, "kind": "name", "at": "middle" })).unwrap();
        diagram
    };
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagram).unwrap());
    h.run();
    (h, customer, diagram)
}

fn read_out(h: &Harness<'static, Shell>, words: &str, id: &str) {
    use egui_kittest::kittest::{NodeT, Queryable};
    let status = h.get_by_label(words).accesskit_node();
    assert_eq!((status.role(), status.live()), (egui::accesskit::Role::Status, egui::accesskit::Live::Polite), "{words}: read out");
    assert!(ids(h).iter().any(|i| i == id), "{words}: recorded as {id}");
}

fn drag(h: &mut Harness<'static, Shell>, from: egui::Pos2, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.event(egui::Event::PointerButton { pos: from, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run();
    h.event(egui::Event::PointerMoved(to));
    h.run();
    h.event(egui::Event::PointerButton { pos: to, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run();
}

fn selected_name(h: &Harness<'static, Shell>) -> String {
    let s = h.state().session.as_ref().unwrap();
    let st = s.doc();
    let o = s.view().selection.first().copied().unwrap();
    if st.class_of(o).ok() == Some(archforge_diagram::DIAGRAM) {
        archforge_ui_egui::diagrams::diagram_name(st, o)
    } else {
        archforge_core::name_of(st, o)
    }
}

fn node_ids(h: &Harness<'static, Shell>) -> Vec<String> {
    ids(h).iter().filter(|i| i.starts_with("workspace.canvas.node.")).cloned().collect()
}

fn node_bounds(h: &Harness<'static, Shell>, node: &str) -> archforge_diagram::Rect {
    let st = h.state().session.as_ref().unwrap().doc();
    let n = st.by_uuid(archforge_mof::Uuid::parse(node).unwrap()).unwrap();
    archforge_diagram::grid::bounds_of(st, n)
}

fn right_click(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run();
}

fn double_click(h: &mut Harness<'static, Shell>, at: egui::Pos2) {
    h.event(egui::Event::PointerMoved(at));
    for _ in 0..2 {
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
        }
        h.step();
    }
    h.run();
}

fn two_tables_harness() -> (Harness<'static, Shell>, String, String) {
    let (mut h, customer) = table_harness();
    let (order, diagram) = {
        let s = h.state_mut().session.as_mut().unwrap();
        let id = |v: serde_json::Value| v["id"].as_str().unwrap().to_string();
        let st = s.doc();
        let schema = st.uuid(st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::SCHEMA)).unwrap()).unwrap().to_string();
        let order = id(s.execute("er.entity.add", &serde_json::json!({ "schema": schema, "name": "Order" })).unwrap().value);
        s.execute("er.attribute.add", &serde_json::json!({ "entity": order, "name": "order_id", "type": "BIGINT", "primary_key": true })).unwrap();
        let diagram = id(s
            .execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema, "name": "Shop schema" }))
            .unwrap()
            .value);
        s.execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": customer, "x": 100, "y": 100, "width": 240, "height": 166 }))
            .unwrap();
        s.execute("diagram.place", &serde_json::json!({ "diagram": diagram, "element": order, "x": 500, "y": 100, "width": 240, "height": 166 }))
            .unwrap();
        (order, diagram)
    };
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&diagram).unwrap());
    h.run();
    (h, customer, order)
}

fn relationships(h: &Harness<'static, Shell>) -> Vec<archforge_mof::Obj> {
    let st = h.state().session.as_ref().unwrap().doc();
    st.alive().filter(|o| st.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).collect()
}

fn relationship_harness() -> (Harness<'static, Shell>, archforge_mof::Obj) {
    let (mut h, _customer, _diagram) = diagram_harness();
    let rel = {
        let s = h.state_mut().session.as_mut().unwrap();
        let st = s.doc();
        let rel = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_er::RELATIONSHIP)).unwrap();
        let id = st.uuid(rel).unwrap().to_string();
        s.execute("view.select", &serde_json::json!({ "ids": [id] })).unwrap();
        rel
    };
    h.run();
    (h, rel)
}

fn fk_of(h: &Harness<'static, Shell>, rel: archforge_mof::Obj) -> Option<archforge_mof::Obj> {
    let st = h.state().session.as_ref().unwrap().doc();
    st.referrers(rel).into_iter().find(|(_, p)| *p == archforge_er::foreign_key::RELATIONSHIP).map(|(f, _)| f)
}

fn give_email(h: &mut Harness<'static, Shell>, steps: &[(&str, serde_json::Value)]) {
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let email = st.uuid(st.alive().find(|o| archforge_core::name_of(st, *o) == "email").unwrap()).unwrap().to_string();
    for (cmd, params) in steps {
        let mut params = params.clone();
        params["attribute"] = serde_json::json!(email);
        s.execute(cmd, &params).unwrap();
    }
}

fn apply_email_edit(
    h: &mut Harness<'static, Shell>,
    steps: &[(&str, serde_json::Value)],
    generation: usize,
    change: impl FnOnce(&mut er_table::ColumnEdit),
) -> (archforge_mof::Obj, Option<String>) {
    give_email(h, steps);
    h.run();
    let rows: Vec<String> = ids(h).into_iter().filter(|i| i.starts_with("workspace.properties.column.0") && !i.ends_with(".edit")).collect();
    let at = rect_of(h, &format!("{}.edit", rows[1])).center();
    click(h, at);
    let at = rect_of(h, "workspace.properties.column.generation").center();
    click(h, at);
    let at = rect_of(h, &format!("workspace.properties.column.generation.{generation}")).center();
    click(h, at);
    change(er_of_mut(h.state_mut()).column.as_mut().unwrap());
    h.run();
    let at = rect_of(h, "workspace.properties.column.apply").center();
    click(h, at);
    let refused = er_of(h.state()).column.as_ref().map(|c| c.refused.clone().unwrap_or_else(|| "the editor stayed open".into()));
    let st = h.state().session.as_ref().unwrap().doc();
    (st.alive().find(|o| archforge_core::name_of(st, *o) == "email").unwrap(), refused)
}

fn painted<S>(h: &Harness<'_, S>) -> Vec<String> {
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

fn in_both_appearances(check: impl Fn(ThemeKind)) {
    [ThemeKind::Light, ThemeKind::Dark].into_iter().for_each(check);
}

fn menu_drawn(h: &Harness<'static, Shell>) -> Vec<(String, f32)> {
    let mut rows: Vec<(String, egui::Rect)> = ids(h)
        .into_iter()
        .filter_map(|i| i.strip_prefix("workspace.canvas.menu.").map(str::to_string))
        .map(|key| {
            let r = rect_of(h, &format!("workspace.canvas.menu.{key}"));
            (key, r)
        })
        .collect();
    rows.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    let mut above = None;
    rows.into_iter()
        .map(|(key, r)| {
            let gap = above.map_or(0.0, |b: f32| (r.top() - b).round());
            above = Some(r.bottom());
            (key, gap)
        })
        .collect()
}

fn class_diagram_shown(h: &Harness<'static, Shell>) -> (String, Vec<String>) {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.expect("a diagram is open")).unwrap();
    let kind = st.get(d, archforge_diagram::diagram::KIND).unwrap().as_str().unwrap().to_string();
    let classes = st
        .list(d, archforge_diagram::diagram::NODE)
        .unwrap()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter_map(|n| st.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref())
        .map(|e| archforge_core::name_of(st, e))
        .collect();
    (kind, classes)
}

fn harness_over(shell: Shell) -> Harness<'static, Shell> {
    let mut h = Harness::builder().with_size(egui::vec2(1600.0, 1000.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, shell: &mut Shell| {
            shell.logic(ui.ctx());
            shell.ui(ui);
        },
        shell,
    );
    h.run();
    h
}

fn related_sample_in(theme: ThemeKind, size: egui::Vec2) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>) {
    let mut h = workspace_harness(theme, size);
    archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(h.state().canvas.active.unwrap()).unwrap();
    let nodes = st
        .list(d, archforge_diagram::diagram::NODE)
        .unwrap()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter_map(|n| {
            let c = st.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref()?;
            Some((archforge_core::name_of(st, c), st.uuid(n).ok()?.to_string()))
        })
        .collect();
    (h, nodes)
}

fn named(h: &Harness<'static, Shell>, class: archforge_mof::ClassId, name: &str) -> archforge_mof::Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(class) && archforge_core::name_of(st, *o) == name).expect(name);
    st.uuid(o).unwrap()
}

fn sample_with_a_set_and_a_rule(theme: ThemeKind) -> (Harness<'static, Shell>, [String; 3], String) {
    let (mut h, _) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let (gens, payment) = archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::put_payment_kinds).unwrap();
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("uml.generalization-set.add", &serde_json::json!({ "generalizations": [gens[1]], "name": "Kinds" })).unwrap();
    let rule = serde_json::json!({ "context": payment, "name": "settled", "expression": "x", "constrained": [gens[1], payment] });
    s.execute("uml.constraint.add", &rule).unwrap();
    h.run();
    (h, gens, payment)
}

fn literal_names(h: &Harness<'static, Shell>, enumeration: archforge_mof::Uuid) -> Vec<String> {
    let st = h.state().session.as_ref().unwrap().doc();
    archforge_uml::commands::literals(st, st.by_uuid(enumeration).unwrap()).into_iter().map(|l| archforge_core::name_of(st, l)).collect()
}

fn literal_sample(
    theme: ThemeKind,
    literals: &[&str],
) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>, archforge_mof::Uuid, String) {
    let (mut h, nodes, [status_node, _]) = enumeration_sample(theme);
    let status = named(&h, archforge_uml::ENUMERATION, "OrderStatus");
    if !literals.is_empty() {
        archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_ui::put_literals(cx, status, literals)).unwrap();
    }
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [status.to_string()] })).unwrap();
    h.run();
    assert!(h.state().canvas.zoom >= archforge_shell_api::canvas::DETAIL_ZOOM, "the cards show their rows");
    (h, nodes, status, status_node)
}

fn enumeration_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<String, String>, [String; 2]) {
    let (mut h, nodes) = related_sample_in(theme, egui::vec2(1600.0, 1000.0));
    let d = h.state().canvas.active.unwrap().to_string();
    let s = h.state_mut().session.as_mut().unwrap();
    let st = s.doc();
    let commerce =
        st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_uml::PACKAGE) && archforge_core::name_of(st, *o) == "Commerce").unwrap();
    let commerce = st.uuid(commerce).unwrap().to_string();
    let mut place = |name: &str, x: i32| {
        let id = s.execute("uml.enumeration.add", &serde_json::json!({ "package": commerce, "name": name })).unwrap().value["id"]
            .as_str()
            .unwrap()
            .to_string();
        let n =
            s.execute("diagram.place", &serde_json::json!({ "diagram": d, "element": id, "x": x, "y": 1000, "width": 290, "height": 136 })).unwrap();
        n.value["id"].as_str().unwrap().to_string()
    };
    let enumerations = [place("OrderStatus", 560), place("ClosingStatus", 1040)];
    h.state_mut().canvas.fit_pending = true;
    h.run();
    (h, nodes, enumerations)
}

fn asked_diagrams(h: &mut Harness<'static, Shell>) -> (usize, Vec<String>) {
    h.run();
    let asked = h.state().explorer.delete.clone().expect("the dialog asks");
    let said = painted(h).into_iter().filter(|t| t.starts_with("It disappears from")).collect();
    let at = rect_of(h, "workspace.explorer.delete.cancel").center();
    a_while_later(h);
    click(h, at);
    assert!(h.state().explorer.delete.is_none());
    (asked.diagrams, said)
}

fn select_named(h: &mut Harness<'static, Shell>, class: archforge_mof::ClassId, name: &str) -> archforge_mof::Uuid {
    let st = h.state().session.as_ref().unwrap().doc();
    let o = st.alive().find(|o| st.class_of(*o).ok() == Some(class) && archforge_core::name_of(st, *o) == name).unwrap();
    let id = st.uuid(o).unwrap();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [id.to_string()] })).unwrap();
    h.run();
    id
}

fn modifiers_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1400.0));
    let mut ids = std::collections::BTreeMap::new();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let pkg = run("uml.package.add", serde_json::json!({ "name": "Shop" }));
        let d = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": "Shop" }));
        let item = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Item" }));
        let order = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Order" }));
        run("uml.generalization.add", serde_json::json!({ "specific": order, "general": item }));
        let status = run("uml.enumeration.add", serde_json::json!({ "package": pkg, "name": "Status" }));
        for l in ["Placed", "Paid"] {
            run("uml.literal.add", serde_json::json!({ "enumeration": status, "name": l }));
        }
        let parts = run("uml.attribute.add", serde_json::json!({ "class": item, "name": "parts", "type": item, "multiplicity": "*" }));
        let lines = run("uml.attribute.add", serde_json::json!({ "class": order, "name": "lines", "type": item, "multiplicity": "*" }));
        let st = run("uml.attribute.add", serde_json::json!({ "class": order, "name": "status", "type": status }));
        let holds = run("uml.association.add", serde_json::json!({ "from": order, "to": item }));
        run("uml.association.set-end", serde_json::json!({ "association": holds, "end": 1, "role": "items", "multiplicity": "*" }));
        for (element, x, y) in [(&item, 80, 80), (&order, 80, 420), (&status, 520, 80)] {
            run("diagram.place", serde_json::json!({ "diagram": d, "element": element, "x": x, "y": y, "width": 260, "height": 160 }));
        }
        run("diagram.connect-all", serde_json::json!({ "diagram": d }));
        for (k, v) in [
            ("Item", item),
            ("Order", order.clone()),
            ("Status", status),
            ("parts", parts),
            ("lines", lines),
            ("status", st),
            ("holds", holds),
            ("diagram", d),
        ] {
            ids.insert(k, v);
        }
    }
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&ids["diagram"]).unwrap());
    h.run();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [ids["Order"]] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, ids)
}

fn painted_has(h: &Harness<'static, Shell>, text: &str) -> bool {
    painted(h).iter().any(|t| t.contains(text))
}

fn nary_sample(theme: ThemeKind, drawn: bool) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    nary_sample_in(theme, drawn, egui::vec2(1600.0, 1200.0))
}

fn nary_sample_in(theme: ThemeKind, drawn: bool, size: egui::Vec2) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, size);
    archforge_ui_egui::testing::cx(h.state_mut(), uml_ui::open_sample).unwrap();
    h.run();
    let ids = archforge_ui_egui::testing::cx(h.state_mut(), |cx| uml_nary::put_recommends(cx, drawn)).unwrap();
    h.state_mut().canvas.fit_pending = false;
    h.state_mut().canvas.zoom = 1.0;
    h.state_mut().canvas.pan = egui::vec2(20.0, 30.0);
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, ids)
}

fn pressed_with<R>(
    shell: &Shell,
    node: Option<archforge_mof::Obj>,
    line: Option<archforge_mof::Obj>,
    clicked: bool,
    ask: impl FnOnce(&archforge_shell_api::kinds::Press<'_>) -> R,
) -> R {
    let s = shell.session.as_ref().unwrap();
    let store = s.doc();
    let d = store.by_uuid(shell.canvas.active.unwrap()).unwrap();
    let selection = s.view().selection.clone();
    let node_at = move |_| node;
    let line_at = move |_| line;
    let at = Some(PRESSED_AT);
    ask(&archforge_shell_api::kinds::Press {
        at,
        clicked,
        double: false,
        store,
        notations: s.view(),
        d,
        selection: &selection,
        node_at: &node_at,
        line_at: &line_at,
    })
}

const PRESSED_AT: egui::Pos2 = egui::pos2(300.0, 200.0);

fn answered(action: Option<archforge_shell_api::editing::Action>) -> (&'static str, Option<Box<dyn FnOnce(&mut archforge_shell_api::cx::Ctx)>>) {
    match action {
        None => ("none", None),
        Some(archforge_shell_api::editing::Action::Nothing) => ("nothing", None),
        Some(archforge_shell_api::editing::Action::Own(run)) => ("own", Some(run)),
        Some(_) => ("shared", None),
    }
}

fn node_here(shell: &Shell, id: &str) -> archforge_mof::Obj {
    let st = shell.session.as_ref().unwrap().doc();
    let d = st.by_uuid(shell.canvas.active.unwrap()).unwrap();
    let e = st.by_uuid(archforge_mof::Uuid::parse(id).unwrap()).unwrap();
    archforge_diagram::views_of(st, e).2.into_iter().find(|n| archforge_diagram::diagram_of(st, *n) == Some(d)).unwrap()
}

fn keyed_alone(shell: &mut Shell, keys: &[egui::Key], modifiers: egui::Modifiers, mut read: impl FnMut(&mut Shell, &egui::Ui) -> bool) -> bool {
    let events = keys.iter().map(|key| egui::Event::Key { key: *key, physical_key: None, pressed: true, repeat: false, modifiers }).collect();
    let mut took = false;
    let mut out = egui::Context::default().run_ui(egui::RawInput { events, ..Default::default() }, |ui| took = read(shell, ui));
    out.textures_delta.clear();
    took
}

fn diagram_rows(h: &Harness<'static, Shell>) -> Vec<(u8, String, usize)> {
    archforge_ui_egui::testing::diagram_rows(h.state(), archforge_ui_egui::testing::kinds(h.state()), None).0
}

fn deletable_diagrams(theme: ThemeKind) -> (Harness<'static, Shell>, [archforge_mof::Uuid; 4]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let made = {
        let s = h.state_mut().session.as_mut().unwrap();
        let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
        let default = own_diagram(s, sales);
        let order = id(s.execute("uml.class.add", &serde_json::json!({ "package": sales.to_string(), "name": "Order" })).unwrap().value);
        let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales details" });
        let details = id(s.execute("diagram.add", &p).unwrap().value);
        let place = serde_json::json!({ "diagram": details.to_string(), "element": order.to_string(), "x": 0, "y": 0, "width": 240, "height": 72 });
        s.execute("diagram.place", &place).unwrap();
        let schema = id(s.execute("er.schema.add", &serde_json::json!({ "name": "Shop" })).unwrap().value);
        let shop = id(s
            .execute("diagram.add", &serde_json::json!({ "kind": archforge_er::DIAGRAM_KIND, "element": schema.to_string(), "name": "Shop" }))
            .unwrap()
            .value);
        [order, default, details, shop]
    };
    archforge_ui_egui::canvas::open(h.state_mut(), made[1]);
    archforge_ui_egui::canvas::open(h.state_mut(), made[2]);
    let at = rect_of(&h, "workspace.explorers.diagrams").center();
    click(&mut h, at);
    (h, made)
}

struct WordsUi;

const WORDED_ASSOCIATION: &str = "a worded association";

const WORDED_LITERALS: &str = "The words want a literal.";

static WORDED_CATALOGUES: &[archforge_ui_egui::i18n::Rows] = &[
    archforge_ui_egui::i18n::Rows { code: "en", catalogue: "words/en.tsv", text: "str\t\tA worded row\tA worded row\n" },
    archforge_ui_egui::i18n::Rows { code: "de", catalogue: "words/de.tsv", text: "str\t\tA worded row\tEine Wortzeile\n" },
    archforge_ui_egui::i18n::Rows { code: "es", catalogue: "words/es.tsv", text: "str\t\tA worded row\tA worded row\n" },
    archforge_ui_egui::i18n::Rows { code: "fr", catalogue: "words/fr.tsv", text: "str\t\tA worded row\tA worded row\n" },
    archforge_ui_egui::i18n::Rows { code: "pt-PT", catalogue: "words/pt-PT.tsv", text: "str\t\tA worded row\tA worded row\n" },
    archforge_ui_egui::i18n::Rows { code: "ja", catalogue: "words/ja.tsv", text: "str\t\tA worded row\tA worded row\n" },
    archforge_ui_egui::i18n::Rows { code: "zh-Hans", catalogue: "words/zh-Hans.tsv", text: "str\t\tA worded row\tA worded row\n" },
];

impl archforge_shell_api::notation_ui::NotationUi for WordsUi {
    fn metamodel(&self) -> u16 {
        u16::MAX
    }
    fn is_top(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> bool {
        false
    }
    fn tree(
        &self,
        _: &archforge_mof::Store,
        _: archforge_mof::Obj,
        _: &archforge_shell_api::notation_ui::Tree<'_>,
    ) -> Vec<archforge_ui_egui::explorer::Row> {
        Vec::new()
    }
    fn offers(&self, _: &archforge_mof::Store, _: Option<archforge_mof::Obj>) -> Vec<archforge_shell_api::notation_ui::Offer> {
        Vec::new()
    }
    fn add(
        &self,
        _: &mut archforge_shell_api::cx::Ctx,
        _: &str,
        _: Option<archforge_mof::Obj>,
    ) -> Option<Result<archforge_shell_api::notation_ui::Added, String>> {
        None
    }
    fn rename(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<(&'static str, &'static str)> {
        None
    }
    fn before_removal(&self, _: &archforge_mof::Store, _: &archforge_shell_api::explorer::Taken) -> archforge_shell_api::notation_ui::Removal {
        archforge_shell_api::notation_ui::Removal::default()
    }
    fn removed_text(&self, what: &str, _: &archforge_shell_api::notation_ui::Removal) -> String {
        what.to_string()
    }
    fn foldable(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Vec<archforge_mof::Obj> {
        Vec::new()
    }
    fn parents(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Vec<archforge_mof::Obj> {
        Vec::new()
    }
    fn entry(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<archforge_shell_api::notation_ui::Entry> {
        None
    }
    fn words(&self, _: &archforge_mof::Store, _: archforge_mof::Obj) -> Option<archforge_shell_api::notation_ui::Words> {
        None
    }
    fn body(
        &self,
        _: &mut archforge_shell_api::cx::Ctx,
        _: &mut egui::Ui,
        _: &archforge_ui_egui::ux::Palette,
        _: egui::Rect,
        _: f32,
        _: &archforge_shell_api::notation_ui::Subject,
    ) {
    }
    fn catalogues(&self) -> &'static [archforge_ui_egui::i18n::Rows] {
        WORDED_CATALOGUES
    }
    fn created_classes(&self) -> &'static [archforge_mof::ClassId] {
        &[]
    }
    fn name_limit(&self) -> usize {
        0
    }
    fn description_limit(&self) -> usize {
        0
    }
    fn canvas_delete(&self, _: &mut archforge_shell_api::cx::Ctx, _: bool) -> bool {
        false
    }
    fn canvas_overlay(
        &self,
        _: &mut archforge_shell_api::cx::Ctx,
        _: &mut egui::Ui,
        _: archforge_shell_api::notation_ui::Layer,
        _: &archforge_shell_api::notation_ui::Overlaid<'_>,
    ) {
    }
    fn new_state(&self) -> Box<dyn archforge_shell_api::notation_ui::NotationState> {
        Box::new(WordsState)
    }
    fn said(&self, _: &[&'static dyn archforge_shell_api::notation_ui::NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
        matches!(reason, archforge_engine::Reason::TooFew { kind: "enum literal", min: 1 }).then(|| WORDED_LITERALS.to_string())
    }
    fn a_kind(&self, kind: &str) -> Option<String> {
        (kind == "association").then(|| WORDED_ASSOCIATION.to_string())
    }
    fn open_repair(&self, store: &mut archforge_mof::Store) {
        let _ = store.create(archforge_core::TAG);
    }
}

static WORDS_UIS: &[&dyn archforge_shell_api::notation_ui::NotationUi] = &[&WordsUi, &er_ui::ErUi, &uml_ui::UmlUi];

fn related_tables(order_at: (f64, f64)) -> (Harness<'static, Shell>, archforge_mof::Obj, archforge_mof::Obj, archforge_mof::Obj, archforge_mof::Obj) {
    let (mut h, customer, order) = two_tables_harness();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        s.execute(
            "er.relationship.add",
            &serde_json::json!({ "from": customer, "to": order, "name": "places", "from_end": "exactly-one", "to_end": "zero-or-more" }),
        )
        .unwrap();
        let st = s.doc();
        let d = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).unwrap();
        let did = st.uuid(d).unwrap().to_string();
        s.execute("diagram.connect-all", &serde_json::json!({ "diagram": did })).unwrap();
        let st = s.doc();
        let order_obj = st.by_uuid(archforge_mof::Uuid::parse(&order).unwrap()).unwrap();
        let order_node = archforge_diagram::views_of(st, order_obj).2[0];
        let (x, y) = (archforge_diagram::grid::bounds_of(st, order_node).x, archforge_diagram::grid::bounds_of(st, order_node).y);
        let node_id = st.uuid(order_node).unwrap().to_string();
        s.execute("diagram.move", &serde_json::json!({ "nodes": [node_id], "dx": order_at.0 - x, "dy": order_at.1 - y })).unwrap();
        s.execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    }
    h.run();
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).unwrap();
    let e = st.list(d, archforge_diagram::diagram::EDGE).unwrap()[0].as_ref().unwrap();
    let nodes: Vec<archforge_mof::Obj> = st.list(d, archforge_diagram::diagram::NODE).unwrap().iter().filter_map(|v| v.as_ref()).collect();
    (h, d, e, nodes[0], nodes[1])
}

fn own_diagram(s: &mut archforge_notations::Session, package: archforge_mof::Uuid) -> archforge_mof::Uuid {
    let st = s.doc();
    let name = archforge_core::name_of(st, st.by_uuid(package).unwrap());
    let kept: Vec<String> = s.view().selection.iter().map(|o| st.uuid(*o).unwrap().to_string()).collect();
    let p = serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package.to_string(), "name": name });
    let d = archforge_mof::Uuid::parse(s.execute("diagram.add", &p).unwrap().value["id"].as_str().unwrap()).unwrap();
    s.execute("view.select", &serde_json::json!({ "ids": kept })).unwrap();
    d
}

fn merge_violation(rule: &'static str, route: &[&str], omitted: usize) -> archforge_engine::Reason {
    let route = route.iter().map(|p| (*p).into()).collect();
    archforge_engine::Reason::MergeViolation(Box::new(archforge_engine::MergeViolation { rule, route, omitted }))
}

fn every_reason() -> Vec<archforge_engine::Reason> {
    use archforge_diagram::commands::{ARRANGED, DIAGRAM_ELEMENT, NOTE, NOTE_LINK, STYLED};
    use archforge_diagram::project::{ELEMENT, NOTATION_ELEMENT};
    use archforge_engine::{
        Accepted, BindingFault, CommonSubject, DefaultKind, End, EndMisfit, GenerationRule, InUse, InclusionRule, Instance, LiteralValued,
        MappingRule, MultiplicityFault, NoProperty, NotOneOf, ObjectsName, Parameter, ParticipationRule, Reason, Revision, SequenceRule, SizeRule,
        SlotNames, SlotRule, SubjectDepicted, TargetRule, TypeInUse, Unextended, Used, ValueMisfit, Values, WordPlace,
    };
    let named = [
        "class|association class|interface|enumeration|data type|primitive type|built-in type|package|profile|stereotype|applied stereotype",
        "metaclass|element|attribute|operation|literal|object|link|end|link end|qualifier|property|subsetted property|redefined property",
        "template parameter|parameter|classifier",
        "generalization|generalization set|realization|binding|association|association end|dependency|include|constraint|constrained element",
        "UML structure diagram|schema|table|column|relationship|domain|enum type|enum literal|sequence|view|key|primary key|unique constraint",
        "foreign key|foreign key column|check|index|index column|subtype|key column|skill|diagram|node|edge|label|waypoint|nesting level",
        "type|size|default|collation|width|height|fill|stroke|text|x|y|ER|UML",
    ];
    let constants = [NOTE, NOTE_LINK, DIAGRAM_ELEMENT, STYLED, ARRANGED, ELEMENT, NOTATION_ELEMENT];
    let words: Vec<&'static str> = named.into_iter().flat_map(|line| line.split('|')).chain(constants).collect();
    let name = || String::from("Order");
    let param = |kind: &'static str| {
        Box::new(Parameter { name: "T".into(), kind, constraint: None, template: "List".into(), bound: "Orders".into(), argument: "Order".into() })
    };
    let revision = Revision { history: 1, revision: 2 };
    let mut out = Vec::new();
    for &w in &words {
        out.extend([
            Reason::NameTaken { kind: w, name: name() },
            Reason::DependsOnItself { kind: w },
            Reason::HoldsBuiltInName { kind: w, name: name() },
            Reason::OwnPackageTaken { kind: w, name: name() },
            Reason::TypesNoStereotypeProperty { name: name(), kind: w },
            Reason::SpecializesOnlyItsKind { kind: w },
            Reason::OnlyItsKindSpecializes { kind: w },
            Reason::SpecializesNothing { kind: w },
            Reason::NothingSpecializes { kind: w },
            Reason::Again { relationship: w },
            Reason::Cycle { relationship: w },
            Reason::KindsDiffer { relationship: w },
            Reason::KindNotSupported { kind: w },
            Reason::BuiltInTaken { kind: w, name: name() },
            Reason::NamedTwice { kind: w, name: name() },
            Reason::NamesExpected { kind: w },
            Reason::ItemsExpected { kind: w },
            Reason::NotA { kind: w, name: name() },
            Reason::NotAnObject { name: name().into(), kind: w },
            Reason::ClassifiesNoObject { name: name().into(), kind: w },
            Reason::IdEmpty { kind: w },
            Reason::NoPlace { kind: w, at: 9, last: 2 },
            Reason::CoordinateNotANumber { axis: w },
            Reason::CoordinateTooFar { axis: w },
            Reason::IdsExpected { kind: w },
            Reason::SizeOutOfRange { side: w },
            Reason::Labelled { slot: w },
            Reason::NotAColour { part: w },
            Reason::NotRemovable { notation: w },
            Reason::NotDescribable { notation: w },
            Reason::SchemasDiffer { relationship: w },
            Reason::WouldBreak { kind: w, name: "pk".into(), why: Box::new(Reason::NameEmpty) },
            Reason::TooDeep { kind: w, max: 32 },
            Reason::DomainGives { what: w },
            Reason::EnumTypeTakesNo { what: w },
            Reason::Unextended(Box::new(Unextended { stereotype: "Entity".into(), metaclass: w, extends: vec!["Class".into()] })),
            Reason::NeedsArgument(Box::new([*param(w)])),
            Reason::Misfit(param(w)),
            Reason::DefaultMisfit(param(w)),
            Reason::NeedsDefault(param(w)),
            Reason::WouldNotFit(param(w)),
            Reason::ParameterInUse(param(w)),
            Reason::DefaultWouldNotFit(param(w)),
            Reason::ArgumentInUse(param(w)),
            Reason::DefaultInUse(param(w)),
            Reason::LastParameter(param(w)),
        ]);
        for min in 1..=3 {
            out.push(Reason::TooFew { kind: w, min });
        }
        out.push(Reason::TooMany { kind: w, max: 32 });
        for &other in &words {
            out.push(Reason::CannotSpecialize { kind: w, general: other });
            out.push(Reason::Itself { relationship: w, kind: other });
            for end in [End::Source, End::Target, End::Any] {
                out.push(Reason::WrongEnd { relationship: w, end, kind: other });
            }
        }
    }
    let faults = [BindingFault::Missing, BindingFault::Duplicate, BindingFault::DeadTarget, BindingFault::WrongKind, BindingFault::WrongOwner];
    for fault in faults.into_iter().map(Some).chain([None]) {
        out.extend([true, false].map(|own| Reason::ParentDefaultUnsound { parent: "Sales".into(), fault, own }));
        out.extend([true, false].map(|own| Reason::DefaultDiagramOf { package: "Sales".into(), fault, own }));
        out.extend(fault.into_iter().flat_map(|fault| [true, false].map(|own| Reason::InvalidBinding { fault, own })));
    }
    for kind in [
        DefaultKind::Integer,
        DefaultKind::Real,
        DefaultKind::Boolean,
        DefaultKind::UnlimitedNatural,
        DefaultKind::Literal("Colour".into()),
        DefaultKind::Text,
    ] {
        out.push(Reason::DefaultUnread { value: "x".into(), kind });
    }
    for fault in
        [MultiplicityFault::Malformed, MultiplicityFault::TooLarge { max: 9 }, MultiplicityFault::LowerMany, MultiplicityFault::Reversed { lower: 2 }]
    {
        out.push(Reason::MultiplicityUnread(fault));
    }
    for what in [WordPlace::DiagramKind, WordPlace::TextSlot, WordPlace::IndexDirection, WordPlace::IndexNulls] {
        for known in [Vec::new(), vec!["asc".to_string()]] {
            out.push(Reason::NotOneOf(Box::new(NotOneOf { what, word: "sideways".into(), known })));
        }
    }
    let rules = [TargetRule::NotAProperty, TargetRule::Unnamed, TargetRule::SameName, TargetRule::Leaf];
    out.extend(rules.into_iter().flat_map(|rule| [false, true].map(|redefining| Reason::TargetBreaks { name: "n".into(), rule, redefining })));
    let misfits = [
        ValueMisfit::TooMany { max: 256 },
        ValueMisfit::Empty,
        ValueMisfit::TooLong { max: 64 },
        ValueMisfit::Unread { value: "x".into(), accepted: Accepted::Integer },
        ValueMisfit::Count { given: 3, lower: 1, upper: Some(2) },
        ValueMisfit::Twice { value: "x".into() },
        ValueMisfit::Missing,
        ValueMisfit::NullAmongValues,
        ValueMisfit::NoObject { value: "x".into() },
        ValueMisfit::SeveralObjects { name: "jim".into(), count: 2 },
        ValueMisfit::NotAnObject { name: "Person".into(), kind: "class" },
        ValueMisfit::NoInstance { object: "rex".into(), ty: "Person".into() },
    ];
    out.extend(misfits.into_iter().map(|misfit| Reason::Values(Box::new(Values { property: "tags".into(), misfit }))));
    let used = [Used::Element("Order".into()), Used::Moved("Order".into()), Used::AppliedProfiles { package: "Sales".into() }];
    out.extend(used.into_iter().map(|what| Reason::InUse(Box::new(InUse { what, uses: vec![("Entity".into(), vec!["Order".into()], 1)] }))));
    out.extend([
        Reason::PackageIntoItself,
        Reason::RootPackageStays,
        Reason::TypesPackageKept,
        Reason::TypesPackageExists,
        Reason::NameEmpty,
        Reason::NameNotText,
        Reason::TextEmpty,
        Reason::TooLong { max: 64 },
        Reason::ControlCharacter,
        Reason::EdgeSpace,
        Reason::Final { name: name() },
        Reason::ParentsDiffer(Box::new([("Car".into(), "Vehicle".into()), ("Boat".into(), "Thing".into())])),
        Reason::OtherEndAggregates,
        Reason::WholeAllowsMany,
        Reason::WholeAllowsOne,
        Reason::WholeNavigable,
        Reason::NaryAggregates,
        Reason::Participation(ParticipationRule::ActorPartner),
        Reason::Participation(ParticipationRule::OnlyActorWithGoal),
        Reason::Participation(ParticipationRule::TwoEnds),
        Reason::Participation(ParticipationRule::KeepsKind),
        Reason::Participation(ParticipationRule::Plain),
        Reason::CommonSubject(Box::new(CommonSubject { goal: "Lend".into(), other: Some("Renew".into()), subject: "Desk".into() })),
        Reason::CommonSubject(Box::new(CommonSubject { goal: "Lend".into(), other: None, subject: "Desk".into() })),
        Reason::SubjectDepicted(Box::new(SubjectDepicted {
            goal: "Lend".into(),
            subject: "Desk".into(),
            diagrams: Box::new(["At home".into(), "At work".into()]),
            omitted: 2,
        })),
        Reason::Inclusion(Box::new(InclusionRule::Again { including: "Lend".into(), included: "Renew".into() })),
        Reason::Inclusion(Box::new(InclusionRule::Circle { included: "Lend".into(), through: Box::new([]), omitted: 0, including: "Renew".into() })),
        Reason::Inclusion(Box::new(InclusionRule::Circle {
            included: "Lend".into(),
            through: Box::new(["Find".into(), "Scan".into(), "Sort".into()]),
            omitted: 2,
            including: "Renew".into(),
        })),
        Reason::TypeInUse(Box::new(TypeInUse { name: "money".into(), columns: vec!["price".into()], count: 1 })),
        Reason::UmlOwn { metaclass: None },
        Reason::UmlOwn { metaclass: Some("Class".into()) },
        Reason::ProfileApplied { package: "Sales".into(), profile: "Persistence".into() },
        Reason::ProfileNotApplied { package: "Sales".into(), profile: "Persistence".into() },
        Reason::MetaclassNotExtendable { name: "Actor".into() },
        Reason::NotAMetaclass { name: "Thing".into() },
        Reason::ExtensionEnd { name: "base_Class".into() },
        Reason::ValuesSet { name: "table".into(), elements: 2 },
        Reason::ObjectsSet { name: "age".into(), objects: Box::new(["alice".into(), "bob".into()]), count: 2, kind: Instance::Object },
        Reason::ObjectsSet { name: "age".into(), objects: Box::new([]), count: 3, kind: Instance::Object },
        Reason::ObjectsSet { name: "code".into(), objects: Box::new(["Active".into()]), count: 1, kind: Instance::Literal },
        Reason::ObjectsSet { name: "code".into(), objects: Box::new([]), count: 3, kind: Instance::Literal },
        Reason::ObjectsSet { name: "son".into(), objects: Box::new([]), count: 2, kind: Instance::Link },
        Reason::ObjectsClassified { name: "Person".into(), objects: Box::new(["alice".into(), "bob".into()]), count: 2, kind: Instance::Object },
        Reason::ObjectsClassified { name: "Person".into(), objects: Box::new([]), count: 3, kind: Instance::Object },
        Reason::ObjectsClassified { name: "parenthood".into(), objects: Box::new([]), count: 1, kind: Instance::Link },
        Reason::EndCount { association: "parenthood".into(), ends: 2, given: 1 },
        Reason::EndMisfit(Box::new(EndMisfit { object: "rex".into(), end: "son".into(), ty: "Person".into() })),
        Reason::SlotNames(Box::new(SlotNames { slot: "rex.owner".into(), object: "jim".into(), ty: "Person".into() })),
        Reason::SpecificationUnfit { value: "abc".into(), classifiers: Box::new(["Integer".into()]), kept: false },
        Reason::SpecificationUnfit { value: "abc".into(), classifiers: Box::new(["Integer".into(), "Boolean".into()]), kept: true },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::NotItsFeature },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::SharedName },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::HasSeveral },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::HasNone },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::HasNoneToShow },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::NoPath },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::LineEnd },
        Reason::SlotRefused { object: "don".into(), feature: "age".into(), why: SlotRule::NotItsValue },
        Reason::ObjectsName(Box::new(ObjectsName {
            named: "Active".into(),
            property: "status".into(),
            objects: Box::new(["alice".into()]),
            count: 1,
            kind: Instance::Object,
        })),
        Reason::ObjectsName(Box::new(ObjectsName {
            named: "Active".into(),
            property: "status".into(),
            objects: Box::new([]),
            count: 3,
            kind: Instance::Object,
        })),
        Reason::ObjectsName(Box::new(ObjectsName {
            named: "Retired".into(),
            property: "next".into(),
            objects: Box::new(["Active".into()]),
            count: 1,
            kind: Instance::Literal,
        })),
        Reason::ObjectsName(Box::new(ObjectsName {
            named: "Retired".into(),
            property: "next".into(),
            objects: Box::new([]),
            count: 3,
            kind: Instance::Literal,
        })),
        Reason::InNoProfile,
        Reason::LiteralName { name: "".into(), why: Box::new(Reason::NameEmpty) },
        Reason::LiteralName { name: " a".into(), why: Box::new(Reason::EdgeSpace) },
        Reason::IsApplication,
        Reason::NotInModel,
        Reason::InProfile { name: name() },
        Reason::TakesNoStereotype { name: name() },
        Reason::StereotypeApplied { stereotype: "Entity".into(), element: "Order".into() },
        Reason::ProfileOutOfScope { profile: "Persistence".into(), package: "Sales".into() },
        Reason::NotApplied { stereotype: "Entity".into(), element: "Order".into() },
        Reason::NoProperty(Box::new(NoProperty { stereotype: "Entity".into(), name: "table".into(), has: vec!["schema".into()] })),
        Reason::NoProperties { stereotype: "Entity".into(), name: "table".into() },
        Reason::ValuesExpected,
        Reason::Gone,
        Reason::ParameterElement { name: "T".into(), template: "List".into() },
        Reason::RootPackageKept,
        Reason::BuiltInKept { name: "Integer".into() },
        Reason::NameReserved { name: "Integer".into() },
        Reason::ExtensionName { name: "base_Class".into() },
        Reason::NoExpression,
        Reason::NotAContext,
        Reason::NotConstrainable,
        Reason::BracesNoElement,
        Reason::NoContext,
        Reason::OneCoordinate,
        Reason::TakesNoDescription,
        Reason::TooManyComments { max: 64 },
        Reason::NotAnItemKey { key: "colour".into() },
        Reason::UnknownKey { key: "expresion".into(), takes: &["expression", "name"] },
        Reason::UnknownKey { key: String::new(), takes: &["expression", "name"] },
        Reason::NoElement { id: "1234".into() },
        Reason::BuiltInNotLeaf { name: "Integer".into() },
        Reason::Redefined(Box::new(["size".into()])),
        Reason::ValuesMisfit { name: "tags".into(), elements: 2, bounds: "1..2".into() },
        Reason::ValuesRepeat { name: "tags".into(), elements: 2 },
        Reason::LiteralValued(Box::new(LiteralValued {
            literal: "Red".into(),
            property: "colour".into(),
            stereotype: "Painted".into(),
            element: "Car".into(),
        })),
        Reason::DefaultTooLong { max: 256 },
        Reason::DefaultPastLimit { value: "9".into(), limit: archforge_engine::WholeLimit::IntegerMax { max: 2 } },
        Reason::DefaultUnfit { value: "x".into(), ty: None },
        Reason::DefaultUnfit { value: "x".into(), ty: Some("Integer".into()) },
        Reason::NotShown { name: name() },
        Reason::NotOnDiagram { name: "don".into(), diagram: "Family".into() },
        Reason::OutsideDiagram { name: name() },
        Reason::ShownAlready { name: name() },
        Reason::OtherDiagram,
        Reason::ShowsElement,
        Reason::StraightLink,
        Reason::NoRelationship,
        Reason::LacksEnd,
        Reason::NotAtEnd { end: End::Source },
        Reason::NotAtEnd { end: End::Target },
        Reason::NotLinkable,
        Reason::TargetOtherDiagram,
        Reason::LinkUnlabelled,
        Reason::ArrangedTooFar,
        Reason::ElementNotRemovable { name: name() },
        Reason::RemovedWhereEdited,
        Reason::SubtypeKeyPart,
        Reason::NotAPlainWord,
        Reason::NotColumnOf { column: "c".into(), table: "t".into() },
        Reason::NullableKeyColumn { name: "c".into() },
        Reason::ColumnCount { columns: 1, table: "t".into(), key: 2 },
        Reason::TypesDiffer { column: "a".into(), target: "b".into(), types: Box::new([Some("TEXT".into()), None]) },
        Reason::KeyInUse { foreign_key: "fk".into(), table: "t".into() },
        Reason::NoPrimaryKey { table: "t".into() },
        Reason::KeyNotOf { table: "t".into() },
        Reason::NoKeyColumns { table: "t".into() },
        Reason::IdentifyingCycle { child: "a".into(), parent: "b".into() },
        Reason::SetNullNotNullable { column: "c".into() },
        Reason::RelationshipNotJoining { table: "a".into(), references: "b".into() },
        Reason::IdentifyingOutsideKey { column: "c".into() },
        Reason::HasSupertype { table: "t".into() },
        Reason::InSubtypeKey,
        Reason::IdentifyingWithoutForeignKey,
        Reason::KeyWithoutForeignKey,
        Reason::ManyToManyForeignKey,
        Reason::RoleNeeded,
        Reason::RoleWithoutLetter,
        Reason::Mapping(MappingRule::NotManyToMany),
        Reason::Mapping(MappingRule::KeysInPrimaryKey { table: "t".into(), keys: 1 }),
        Reason::Sequence(SequenceRule::IncrementZero),
        Reason::Sequence(SequenceRule::StartBelow { start: 0, minimum: 1 }),
        Reason::ColumnOfOtherSchema { column: "c".into() },
        Reason::InNoTable { column: "c".into() },
        Reason::NotIntegerType { column: "c".into(), ty: "".into() },
        Reason::NotIntegerType { column: "c".into(), ty: "TEXT".into() },
        Reason::Generation(GenerationRule::ComputedNeedsExpression),
        Reason::NotNullable,
        Reason::AttributeAndExpression { column: "c".into() },
        Reason::NoAttributeNorExpression,
        Reason::SizeMisfit { rule: SizeRule::OutOfRange, ty: "VARCHAR".into(), value: 0 },
        Reason::SizeInTypeName,
        Reason::DomainAndEnum,
        Reason::FollowsNoColumn { name: "n".into() },
        Reason::PastLastColumn { columns: 3 },
        Reason::StaleRevision { expected: Some(revision), current: revision },
        Reason::StaleRevision { expected: None, current: revision },
        Reason::ConnectionExists { relationship: "dependency", existing: "uses".into() },
        Reason::ConnectionExists { relationship: "package import", existing: "uses".into() },
        Reason::ConnectionExists { relationship: "package access", existing: "uses".into() },
        Reason::WrongEnd { relationship: "package merge", end: End::Source, kind: "class" },
        Reason::WrongEnd { relationship: "package merge", end: End::Target, kind: "class" },
        Reason::SameKind { relationship: "dependency" },
        Reason::SameKind { relationship: "package import" },
        Reason::SameKind { relationship: "package merge" },
        Reason::VisibilityNeeded,
        Reason::InvalidLabelSlot { slot: "colour".into(), diagram: "Sales overview".into() },
        Reason::DuplicateAppearanceIntegrity { diagram: "Sales overview".into(), edges: Box::new(["e1".into(), "e2".into()]) },
        Reason::UnsupportedReferenceMapping { referrer: "Audit trail".into(), field: "supplier".into() },
        Reason::InapplicableStereotype { stereotype: "Legacy".into(), metaclass: "PackageImport".into() },
        Reason::ConflictingStereotype { stereotype: "Tracked".into(), property: "level".into() },
        Reason::StaleChoice { candidates: Box::new([]) },
        Reason::StaleChoice { candidates: Box::new(["uses".into()]) },
        Reason::SurvivorNeeded { candidates: Box::new(["uses".into()]) },
        Reason::ReviewRequired,
        Reason::PreviewSpent { old: "d-1".into(), new: "i-1".into() },
        Reason::PreviewTokenMissing,
        Reason::PreviewUnverifiable,
        merge_violation("merge.general.C1", &["Sales", "Shared", "Sales"], 0),
        merge_violation("merge.general.C1", &["Sales", "Shared", "Sales"], 3),
        merge_violation("merge.general.C2", &["Sales::Orders", "Sales"], 0),
        merge_violation("merge.general.C3", &["Sales", "Sales::Orders"], 0),
        Reason::ResourceLimit(Box::new(archforge_engine::ResourceLimit { resource: "depth", attempted: 257, cap: 256 })),
        Reason::ResourceLimit(Box::new(archforge_engine::ResourceLimit { resource: "work", attempted: 2_000_001, cap: 2_000_000 })),
        Reason::NotOwnDiagram { diagram: "Main".into(), package: "Sales".into(), own: true },
        Reason::NotOwnDiagram { diagram: "Main".into(), package: "Sales".into(), own: false },
        Reason::NoDiagramYet { package: "Sales".into() },
        Reason::ReplacementIsRemoved,
        Reason::ReplacementNotNeeded { diagram: "Main".into() },
        Reason::OneReplacement,
        Reason::NotReplacement { diagram: "Main".into(), package: "Sales".into() },
    ]);
    out
}

fn headings(h: &Harness<'static, Shell>) -> Vec<String> {
    use egui_kittest::kittest::{NodeT, Queryable};
    h.query_all_by_role(egui::accesskit::Role::Heading).filter_map(|n| n.accesskit_node().label()).collect()
}

fn painted_at(h: &Harness<'static, Shell>, words: &str) -> Option<egui::Rect> {
    fn walk(s: &egui::Shape, words: &str) -> Option<egui::Rect> {
        match s {
            egui::Shape::Text(t) if t.galley.text() == words => Some(egui::Rect::from_min_size(t.pos, t.galley.size())),
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, words)),
            _ => None,
        }
    }
    h.output().shapes.iter().find_map(|c| walk(&c.shape, words))
}

fn drawn_alone(
    session: &archforge_notations::Session,
    d: &str,
    kind: Option<&'static dyn archforge_shell_api::kinds::DiagramKind>,
    dark: bool,
    width: f32,
    overrides: &std::collections::BTreeMap<archforge_mof::Uuid, egui::Rect>,
    problems: &std::collections::BTreeMap<archforge_mof::Obj, Vec<String>>,
) -> (Vec<String>, Vec<String>, usize) {
    let (texts, recorded, badges) = archforge_ui_egui::testing::drawn_alone_at(session, d, (kind, SCREENS.kinds()), dark, width, overrides, problems);
    (texts, recorded.into_iter().map(|(id, _)| id).collect(), badges)
}

const CANVAS: egui::Rect = egui::Rect { min: egui::pos2(0.0, 0.0), max: egui::pos2(1200.0, 800.0) };

fn reviews(theme: ThemeKind) -> Reviews {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let s = h.state_mut().session.as_mut().unwrap();
    let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
    let package = run("uml.package.add", serde_json::json!({ "name": "Reviews" }));
    let diagram = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": "Reviews" }));
    let (mut ids, mut nodes) = (std::collections::BTreeMap::new(), std::collections::BTreeMap::new());
    for (name, cmd, x, y) in [
        ("Customer", "uml.class.add", 80, 520),
        ("Product", "uml.class.add", 760, 520),
        ("Store", "uml.class.add", 80, 860),
        ("Rated", "uml.interface.add", 760, 860),
    ] {
        let id = run(cmd, serde_json::json!({ "package": package, "name": name }));
        let node = run("diagram.place", serde_json::json!({ "diagram": diagram, "element": id, "x": x, "y": y, "width": 240, "height": 136 }));
        ids.insert(name, id);
        nodes.insert(name, node);
    }
    let d = archforge_mof::Uuid::parse(&diagram).unwrap();
    archforge_ui_egui::canvas::open(h.state_mut(), d);
    h.state_mut().canvas.fit_pending = true;
    h.run();
    Reviews { h, package, diagram, ids, nodes }
}

struct Reviews {
    h: Harness<'static, Shell>,
    package: String,
    diagram: String,
    ids: std::collections::BTreeMap<&'static str, String>,
    nodes: std::collections::BTreeMap<&'static str, String>,
}

impl Reviews {
    fn review(&mut self) -> (String, String, String) {
        let (customer, product) = (self.ids["Customer"].clone(), self.ids["Product"].clone());
        let (from, to, d) = (self.nodes["Customer"].clone(), self.nodes["Product"].clone(), self.diagram.clone());
        let s = self.h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let ac = run("uml.association-class.add", serde_json::json!({ "from": customer, "to": product, "name": "Review" }));
        run("uml.attribute.add", serde_json::json!({ "class": ac, "name": "stars", "type": "Integer" }));
        let edge = run("diagram.connect", serde_json::json!({ "diagram": d, "element": ac, "source": from, "target": to }));
        let card = run("diagram.place", serde_json::json!({ "diagram": d, "element": ac, "x": 420, "y": 200, "width": 240, "height": 136 }));
        self.h.run();
        (ac, edge, card)
    }
}

fn alive_in(h: &Harness<'static, Shell>, id: archforge_mof::Uuid) -> bool {
    let st = h.state().session.as_ref().unwrap().doc();
    st.by_uuid(id).is_some_and(|o| st.is_alive(o))
}

fn boxes_of(h: &Harness<'static, Shell>, d: archforge_mof::Uuid) -> usize {
    let st = h.state().session.as_ref().unwrap().doc();
    st.list(st.by_uuid(d).unwrap(), archforge_diagram::diagram::NODE).unwrap().len()
}

fn badge_texts(shell: &mut Shell, element: archforge_mof::Uuid, resolvable: bool) -> Vec<String> {
    archforge_ui_egui::testing::badge_alone(shell, element, resolvable)
}

fn first_and_sales(h: &mut Harness<'static, Shell>) -> (String, archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid) {
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let s = h.state_mut().session.as_mut().unwrap();
    let root = id(s.execute("uml.model.root", &serde_json::json!({})).unwrap().value).to_string();
    let first = id(s
        .execute("diagram.add", &serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root, "name": "First" }))
        .unwrap()
        .value);
    let sales = id(s.execute("uml.package.add", &serde_json::json!({ "name": "Sales" })).unwrap().value);
    let p = serde_json::json!({ "diagram": first.to_string(), "element": sales.to_string(), "x": 200, "y": 160, "width": 240, "height": 148 });
    s.execute("diagram.place", &p).unwrap();
    let sales_d = own_diagram(s, sales);
    (root, first, sales, sales_d)
}

fn package_preview_harness(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid, archforge_mof::Uuid, [archforge_mof::Uuid; 2]) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1000.0));
    let id = |v: serde_json::Value| archforge_mof::Uuid::parse(v["id"].as_str().unwrap()).unwrap();
    let ids = {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |c: &str, p: serde_json::Value| id(s.execute(c, &p).unwrap().value);
        let root = run("uml.model.root", serde_json::json!({}));
        let top = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": root.to_string(), "name": "Top" }));
        let sales = run("uml.package.add", serde_json::json!({ "name": "Sales" }));
        let card = run(
            "diagram.place",
            serde_json::json!({ "diagram": top.to_string(), "element": sales.to_string(), "x": 200, "y": 160, "width": 240, "height": 148 }),
        );
        let own = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": sales.to_string(), "name": "Sales" }));
        let order = run("uml.class.add", serde_json::json!({ "package": sales.to_string(), "name": "Order" }));
        let line = run("uml.class.add", serde_json::json!({ "package": sales.to_string(), "name": "OrderLine" }));
        run("uml.association.add", serde_json::json!({ "from": order.to_string(), "to": line.to_string() }));
        let a = run("diagram.place", serde_json::json!({ "diagram": own.to_string(), "element": order.to_string(), "x": 0, "y": 0 }));
        let b = run("diagram.place", serde_json::json!({ "diagram": own.to_string(), "element": line.to_string(), "x": 400, "y": 0 }));
        (top, sales, card, own, [a, b])
    };
    let (top, sales, card, own, classes) = ids;
    if let Some(s) = h.state_mut().session.as_mut() {
        let _ = s.execute("diagram.connect-all", &serde_json::json!({ "diagram": own.to_string() }));
    }
    archforge_ui_egui::canvas::open(h.state_mut(), top);
    h.state_mut().canvas.fit_pending = false;
    h.state_mut().canvas.zoom = 1.0;
    h.state_mut().canvas.pan = egui::Vec2::ZERO;
    h.run();
    (h, top, sales, card, own, classes)
}

fn binding_sample(
    theme: ThemeKind,
) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>, (archforge_mof::Uuid, archforge_mof::Uuid)) {
    let (mut h, mut made) = templates_sample(theme);
    let repo = made["Repository"].clone();
    let s = h.state_mut().session.as_mut().unwrap();
    s.execute("uml.template-parameter.add", &serde_json::json!({ "classifier": repo, "name": "T" })).unwrap();
    s.execute("uml.template-parameter.add", &serde_json::json!({ "classifier": repo, "name": "Key", "kind": "data-type", "default": "Integer" }))
        .unwrap();
    let st = s.doc();
    let pkg = archforge_uml::commands::package_of(st, st.by_uuid(archforge_mof::Uuid::parse(&repo).unwrap()).unwrap()).unwrap();
    let pkg = st.uuid(pkg).unwrap().to_string();
    let bound = s.execute("uml.class.add", &serde_json::json!({ "package": pkg, "name": "OrderRepository" })).unwrap().value["id"]
        .as_str()
        .unwrap()
        .to_string();
    s.execute("diagram.place", &serde_json::json!({ "diagram": made["diagram"], "element": bound, "x": 200, "y": 600 })).unwrap();
    s.execute("view.select", &serde_json::json!({ "ids": [] })).unwrap();
    made.insert("OrderRepository", bound.clone());
    h.run();
    let nodes = (
        archforge_mof::Uuid::parse(&node_on(&h, &bound, &made["diagram"])).unwrap(),
        archforge_mof::Uuid::parse(&node_on(&h, &repo, &made["diagram"])).unwrap(),
    );
    (h, made, nodes)
}

fn templates_sample(theme: ThemeKind) -> (Harness<'static, Shell>, std::collections::BTreeMap<&'static str, String>) {
    let mut h = workspace_harness(theme, egui::vec2(1600.0, 1500.0));
    let mut made = std::collections::BTreeMap::new();
    {
        let s = h.state_mut().session.as_mut().unwrap();
        let mut run = |cmd: &str, p: serde_json::Value| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let pkg = run("uml.package.add", serde_json::json!({ "name": "Shop" }));
        let repo = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Repository" }));
        let order = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Order" }));
        let entity = run("uml.class.add", serde_json::json!({ "package": pkg, "name": "Entity" }));
        run("uml.generalization.add", serde_json::json!({ "specific": order, "general": entity }));
        let mut diagrams = Vec::new();
        for (name, x) in [("Shop", 200), ("Overview", 500)] {
            let d = run("diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg, "name": name }));
            run("diagram.place", serde_json::json!({ "diagram": d, "element": repo, "x": x, "y": 200 }));
            diagrams.push(d);
        }
        for (k, v) in [("Repository", repo), ("Order", order), ("Entity", entity), ("diagram", diagrams[0].clone()), ("second", diagrams[1].clone())]
        {
            made.insert(k, v);
        }
    }
    archforge_ui_egui::canvas::open(h.state_mut(), archforge_mof::Uuid::parse(&made["diagram"]).unwrap());
    h.run();
    h.state_mut().session.as_mut().unwrap().execute("view.select", &serde_json::json!({ "ids": [made["Repository"]] })).unwrap();
    h.state_mut().state.show_panel(archforge_shell_api::state::Panel::Properties);
    h.run();
    (h, made)
}

fn node_on(h: &Harness<'static, Shell>, element: &str, d: &str) -> String {
    let st = h.state().session.as_ref().unwrap().doc();
    let d = st.by_uuid(archforge_mof::Uuid::parse(d).unwrap()).unwrap();
    let n = archforge_diagram::views_of(st, st.by_uuid(archforge_mof::Uuid::parse(element).unwrap()).unwrap())
        .2
        .into_iter()
        .find(|n| archforge_diagram::diagram_of(st, *n) == Some(d))
        .unwrap();
    st.uuid(n).unwrap().to_string()
}

fn arm_nary(h: &mut Harness<'static, Shell>) {
    let at = rect_of(h, "workspace.tools.relationship-kinds").center();
    click(h, at);
    let at = rect_of(h, "workspace.relate.n-ary").center();
    click(h, at);
}

fn card(h: &Harness<'static, Shell>, node: &str) -> egui::Pos2 {
    rect_of(h, &format!("workspace.canvas.node.{node}")).center()
}

struct WordsState;

impl archforge_shell_api::notation_ui::NotationState for WordsState {}

static ER_ALONE: &[&dyn archforge_shell_api::notation_ui::NotationUi] = &[archforge_er_ui::ER.ui];

fn overlaid(
    h: &mut Harness<'static, Shell>,
    notation: &dyn archforge_shell_api::notation_ui::NotationUi,
    layer: archforge_shell_api::notation_ui::Layer,
) -> (usize, Vec<String>) {
    let r = rect_of(h, "workspace.canvas");
    let dark = h.state().state.theme == ThemeKind::Dark;
    let drawn = archforge_ui_egui::testing::overlaid_alone(h.state_mut(), notation, layer, r, dark);
    h.run();
    drawn
}

fn painted_times(h: &Harness<'static, Shell>, text: &str) -> usize {
    painted(h).iter().filter(|t| t.as_str() == text).count()
}
